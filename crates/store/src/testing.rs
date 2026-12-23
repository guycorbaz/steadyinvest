//! A throwaway database for each test.

use crate::{Access, Backups, JobStore, MIGRATIONS, Store};
use jiff::Timestamp;
use sqlx::migrate::Migrator;
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection, PgPool};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub struct TestDatabase {
    pub access: Access,
    /// The backup folder, removed with the database.
    pub folder: PathBuf,
    /// An empty folder, for what a server keeps outside the database.
    pub private_folder: PathBuf,
    server: Access,
    /// The store of `shared_store`, opened once.
    shared: tokio::sync::Mutex<Option<Store>>,
}

impl TestDatabase {
    /// A new empty database on the PostgreSQL server of the tests. `just test-db` starts one at the
    /// default address; the two variables point to another.
    ///
    /// # Panics
    /// When that server does not answer. A test that cannot run must not look passed.
    pub async fn create() -> Self {
        let var = |name: &str, default: &str| std::env::var(name).unwrap_or(default.to_string());
        let server = Access {
            host: "127.0.0.1".to_string(),
            port: var("STEADYINVEST_TEST_DATABASE_PORT", "55432")
                .parse()
                .expect("STEADYINVEST_TEST_DATABASE_PORT is a port number"),
            database: "postgres".to_string(),
            user: "postgres".to_string(),
            password: var("STEADYINVEST_TEST_DATABASE_PASSWORD", "steadyinvest-test"),
        };
        let database = format!("test_{}", Uuid::new_v4().simple());
        let mut db = PgConnection::connect_with(&server.options())
            .await
            .expect("the PostgreSQL server of the tests answers (start it with `just test-db`)");
        db.execute(AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .await
            .expect("create the test database");
        let access = Access {
            database,
            ..server.clone()
        };
        let name = format!("steadyinvest-{}", access.database);
        let folder = std::env::temp_dir().join(&name);
        let private_folder = std::env::temp_dir().join(name + "-private");
        std::fs::create_dir(&folder).expect("create the backup folder");
        std::fs::create_dir(&private_folder).expect("create the private folder");
        Self {
            access,
            folder,
            private_folder,
            server,
            shared: tokio::sync::Mutex::new(None),
        }
    }

    /// Hand the database over to a user who is not a superuser but may create roles, as on a
    /// PostgreSQL that the installation shares with others.
    pub async fn give_to_plain_owner(&mut self) {
        let name = self.access.database.clone();
        let mut db = PgConnection::connect_with(&self.server.options())
            .await
            .expect("the PostgreSQL server of the tests answers");
        for statement in [
            format!("CREATE ROLE {name}_owner LOGIN CREATEROLE PASSWORD 'plain'"),
            format!("ALTER DATABASE {name} OWNER TO {name}_owner"),
        ] {
            db.execute(AssertSqlSafe(statement))
                .await
                .expect("create a plain owner");
        }
        self.access.user = format!("{name}_owner");
        self.access.password = "plain".to_string();
    }

    /// With the PostgreSQL tools of the version that the tests use: `docker/postgres-tools`, or the
    /// folder that a variable names.
    pub fn backups(&self) -> Backups {
        let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docker/postgres-tools");
        let tools = std::env::var("STEADYINVEST_TEST_POSTGRES_TOOLS").map_or(own, PathBuf::from);
        Backups {
            folder: self.folder.clone(),
            tools: Some(tools),
            access: self.access.clone(),
        }
    }

    /// A full start of the store: it gives the application role a new password, so a store opened
    /// before can no longer open new connections. Several services over one database, as in one
    /// running server, use `shared_store`.
    pub async fn store(&self) -> Store {
        let opened = Store::open(&self.access, &self.backups(), Timestamp::now()).await;
        opened.expect("open the store").0
    }

    /// The store of this database, opened once and then shared: what a running server and every
    /// command of its tests use. Opening again would replace the role password under the pool of
    /// the first store, which then fails as soon as it needs one more connection ("password
    /// authentication failed", seen once in CI on PR #315).
    ///
    /// The same holds after a test that restarts with `store()`: the shared store, and every
    /// service built on it, is stale from then on. Such a test uses only the restarted store, and
    /// never calls `shared_store` again.
    pub async fn shared_store(&self) -> Store {
        // Held while opening: two first calls at once must not open twice.
        let mut shared = self.shared.lock().await;
        if shared.is_none() {
            *shared = Some(self.store().await);
        }
        shared.clone().expect("opened above")
    }

    /// Give the database the structure that an earlier version left.
    pub async fn migrate_up_to(&self, version: i64) {
        let mut db = PgConnection::connect_with(&self.access.options())
            .await
            .expect("the test database answers");
        let known = MIGRATIONS.iter().filter(|m| m.version <= version);
        let earlier = Migrator {
            migrations: known.cloned().collect::<Vec<_>>().into(),
            ..Migrator::DEFAULT
        };
        earlier.run(&mut db).await.expect("apply the migrations");
    }

    /// Run one statement as the owner.
    pub async fn run_as_owner(&self, statement: &str) {
        let mut db = PgConnection::connect_with(&self.access.options())
            .await
            .expect("the test database answers");
        db.execute(AssertSqlSafe(statement.to_string()))
            .await
            .expect(statement);
    }

    /// Hold a table in an owner session that locks it against every other one, until `release`:
    /// a statement of the server on that table then waits for the database, however fast it is.
    pub async fn hold_table(&self, table: &str) -> HeldTable {
        let mut db = PgConnection::connect_with(&self.access.options())
            .await
            .expect("the test database answers");
        for statement in [
            "BEGIN".to_string(),
            format!("LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE"),
        ] {
            db.execute(AssertSqlSafe(statement))
                .await
                .expect("lock the table");
        }
        HeldTable {
            db,
            table: table.to_string(),
        }
    }

    /// A fingerprint of every row of a table: two equal ones hold the same rows.
    pub async fn digest(&self, table: &str) -> String {
        let mut db = PgConnection::connect_with(&self.access.options())
            .await
            .expect("the test database answers");
        let statement = format!(
            "SELECT count(*) || ':' || md5(coalesce(string_agg(t::text, '|' ORDER BY t::text), '')) \
             FROM {table} t"
        );
        sqlx::query_scalar(AssertSqlSafe(statement))
            .fetch_one(&mut db)
            .await
            .expect(table)
    }

    /// The texts of one column that a query of the owner gives, in its order.
    pub async fn texts(&self, query: &str) -> Vec<String> {
        let mut db = PgConnection::connect_with(&self.access.options())
            .await
            .expect("the test database answers");
        sqlx::query_scalar(AssertSqlSafe(query.to_string()))
            .fetch_all(&mut db)
            .await
            .expect(query)
    }

    /// The tables of the database with their columns, as `digest` reads them: a later structure may
    /// add a column, and what was there must stay.
    pub async fn tables_as_they_are(&self) -> Vec<String> {
        let mut db = PgConnection::connect_with(&self.access.options())
            .await
            .expect("the test database answers");
        sqlx::query_scalar(
            "SELECT '(SELECT ' || string_agg(quote_ident(column_name), ', ' \
               ORDER BY ordinal_position) || ' FROM ' || quote_ident(table_name) || ')' \
             FROM information_schema.columns WHERE table_schema = 'public' \
             AND table_name <> '_sqlx_migrations' GROUP BY table_name ORDER BY table_name",
        )
        .fetch_all(&mut db)
        .await
        .expect("read the tables")
    }

    /// Remove the database, its role and the folders. A failed test leaves them for a look.
    pub async fn remove(self) {
        std::fs::remove_dir_all(&self.folder).expect("remove the backup folder");
        std::fs::remove_dir_all(&self.private_folder).expect("remove the private folder");
        let name = &self.access.database;
        let mut db = PgConnection::connect_with(&self.server.options())
            .await
            .expect("the PostgreSQL server of the tests answers");
        for statement in [
            format!("DROP DATABASE {name} WITH (FORCE)"),
            format!("DROP ROLE IF EXISTS {name}_app"),
            format!("DROP ROLE IF EXISTS {name}_job"),
            format!("DROP ROLE IF EXISTS {name}_owner"),
        ] {
            db.execute(AssertSqlSafe(statement))
                .await
                .expect("remove the test database");
        }
    }
}

/// A table that an owner session holds locked, in an open transaction.
pub struct HeldTable {
    db: PgConnection,
    table: String,
}

impl HeldTable {
    /// Whether another session waits for the table.
    pub async fn waited_for(&mut self) -> bool {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM pg_locks WHERE relation = $1::regclass AND NOT granted)",
        )
        .bind(&self.table)
        .fetch_one(&mut self.db)
        .await
        .expect("read the locks")
    }

    /// End the transaction: the table is free again.
    pub async fn release(mut self) {
        self.db
            .execute("ROLLBACK")
            .await
            .expect("end the transaction");
        self.db.close().await.expect("close the session");
    }
}

impl Store {
    /// Run one statement as the application role.
    pub async fn run_as_application(&self, statement: &str) -> Result<u64, sqlx::Error> {
        run(&self.pool, statement).await
    }

    /// The columns of type `real` or `double precision`, as `table.column`.
    pub async fn float_columns(&self) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT (table_name || '.' || column_name)::text FROM information_schema.columns \
             WHERE table_schema = 'public' AND data_type IN ('real', 'double precision') ORDER BY 1",
        )
        .fetch_all(&self.pool)
        .await
        .expect("read the columns")
    }

    /// What gives the application role more than its rights on the tables: nothing.
    pub async fn ways_around(&self) -> Vec<String> {
        ways_around(&self.pool).await
    }

    /// The tables on which the application role holds a right.
    pub async fn tables_with_right(&self, right: &str) -> Vec<String> {
        tables_with_right(&self.pool, right).await
    }
}

impl JobStore {
    /// Run one statement as the role of the job.
    pub async fn run_as_job(&self, statement: &str) -> Result<u64, sqlx::Error> {
        run(&self.pool, statement).await
    }

    /// What gives the role of the job more than its rights on the tables: nothing.
    pub async fn ways_around(&self) -> Vec<String> {
        ways_around(&self.pool).await
    }

    /// The tables on which the role of the job holds a right.
    pub async fn tables_with_right(&self, right: &str) -> Vec<String> {
        tables_with_right(&self.pool, right).await
    }
}

async fn run(pool: &PgPool, statement: &str) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query(AssertSqlSafe(statement.to_string()))
        .execute(pool)
        .await?
        .rows_affected())
}

/// Every relation that holds rows or shows them, in every schema that is not PostgreSQL's own: a
/// view gives what its table refuses, a partitioned table is not an ordinary one, and a right may
/// be on one column. Outside `public`, the name bears its schema.
async fn tables_with_right(pool: &PgPool, right: &str) -> Vec<String> {
    let of_columns = matches!(right, "SELECT" | "INSERT" | "UPDATE" | "REFERENCES");
    sqlx::query_scalar(
        "SELECT CASE WHEN n.nspname = 'public' THEN c.relname::text \
           ELSE n.nspname || '.' || c.relname END \
         FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
         WHERE n.nspname NOT LIKE 'pg\\_%' AND n.nspname <> 'information_schema' \
         AND CASE WHEN c.relkind NOT IN ('r', 'p', 'v', 'm', 'f') THEN false \
           WHEN has_table_privilege(c.oid, $1) THEN true \
           WHEN $2 THEN has_any_column_privilege(c.oid, CASE WHEN $2 THEN $1 ELSE 'SELECT' END) \
           ELSE false END \
         ORDER BY 1",
    )
    .bind(right)
    .bind(of_columns)
    .fetch_all(pool)
    .await
    .expect("read the rights")
}

/// The ways around the rights on tables: a sequence that the role may move, a function that runs
/// with the rights of its owner, the membership of another role, an attribute that lifts limits.
async fn ways_around(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT 'sequence ' || c.relname FROM pg_class c \
           WHERE CASE WHEN c.relkind = 'S' THEN has_sequence_privilege(c.oid, 'USAGE, UPDATE') \
             ELSE false END \
         UNION ALL SELECT 'function ' || p.proname FROM pg_proc p \
           JOIN pg_namespace n ON n.oid = p.pronamespace \
           WHERE p.prosecdef AND n.nspname NOT IN ('pg_catalog', 'information_schema') \
           AND has_function_privilege(p.oid, 'EXECUTE') \
         UNION ALL SELECT 'member of ' || pg_get_userbyid(m.roleid) FROM pg_auth_members m \
           WHERE pg_get_userbyid(m.member) = current_user \
         UNION ALL SELECT 'attribute of ' || rolname FROM pg_roles WHERE rolname = current_user \
           AND (rolsuper OR rolcreaterole OR rolcreatedb OR rolreplication OR rolbypassrls) \
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .expect("read the ways around the rights")
}

impl crate::Store {
    /// Whether a run is going, of this server or another one.
    pub async fn run_going(&self) -> Result<bool, crate::StoreError> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM pg_locks l JOIN pg_database d ON d.oid = l.database \
             WHERE d.datname = current_database() AND l.locktype = 'advisory' \
             AND l.classid = $1::bigint::oid AND l.objid = $2::bigint::oid \
             AND l.objsubid = 2 AND l.granted)",
        )
        .bind(i64::from(crate::updates::LOCK_RUN.0))
        .bind(i64::from(crate::updates::LOCK_RUN.1))
        .fetch_one(&self.pool)
        .await?)
    }
}
