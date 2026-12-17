//! A throwaway database for each test.

use crate::{Access, Store};
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection};
use std::path::PathBuf;
use uuid::Uuid;

pub struct TestDatabase {
    pub access: Access,
    /// An empty folder, for what a server keeps outside the database.
    pub private_folder: PathBuf,
    server: Access,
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
        let private_folder = std::env::temp_dir().join(format!("steadyinvest-{}", access.database));
        std::fs::create_dir(&private_folder).expect("create the private folder");
        Self {
            access,
            private_folder,
            server,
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

    pub async fn store(&self) -> Store {
        Store::open(&self.access).await.expect("open the store")
    }

    /// Remove the database, its role and the folder. A failed test leaves them for a look.
    pub async fn remove(self) {
        std::fs::remove_dir_all(&self.private_folder).expect("remove the private folder");
        let name = &self.access.database;
        let mut db = PgConnection::connect_with(&self.server.options())
            .await
            .expect("the PostgreSQL server of the tests answers");
        for statement in [
            format!("DROP DATABASE {name} WITH (FORCE)"),
            format!("DROP ROLE IF EXISTS {name}_app"),
            format!("DROP ROLE IF EXISTS {name}_owner"),
        ] {
            db.execute(AssertSqlSafe(statement))
                .await
                .expect("remove the test database");
        }
    }
}

impl Store {
    /// Run one statement as the application role.
    pub async fn run_as_application(&self, statement: &str) -> Result<u64, sqlx::Error> {
        Ok(sqlx::query(AssertSqlSafe(statement.to_string()))
            .execute(&self.pool)
            .await?
            .rows_affected())
    }

    /// The tables on which the application role holds a right.
    pub async fn tables_with_right(&self, right: &str) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT relname::text FROM pg_class WHERE relnamespace = 'public'::regnamespace \
             AND relkind = 'r' AND has_table_privilege(oid, $1) ORDER BY 1",
        )
        .bind(right)
        .fetch_all(&self.pool)
        .await
        .expect("read the rights")
    }
}
