//! The application role and its rights.

use crate::StoreError;
use sqlx::{AssertSqlSafe, Connection, PgConnection};

/// What the application may do beyond reading and adding records. A table that is not listed is
/// history: a new table is protected until someone lists it here.
const CHANGEABLE: [(&str, &str); 4] = [
    ("members", "UPDATE"),
    ("sessions", "UPDATE, DELETE"),
    ("sign_in_failures", "DELETE"),
    // A member's preference, not a record.
    ("study_folds", "UPDATE"),
];

/// Create the application role if needed, give it its rights and a new password.
///
/// The password lives in the memory of this server only, so the administrator has one database
/// password to look after and not two. Every start replaces it.
pub(crate) async fn prepare(
    owner: &mut PgConnection,
    database: &str,
) -> Result<(String, String), StoreError> {
    let role = format!("{database}_app");
    let mut random = [0u8; 32];
    getrandom::fill(&mut random).map_err(StoreError::Random)?;
    let password: String = random.iter().map(|b| format!("{b:02x}")).collect();

    let mut tx = owner.begin().await?;
    // Roles belong to the whole PostgreSQL server: one preparation at a time.
    sqlx::query("SELECT pg_advisory_xact_lock(7305811)")
        .execute(&mut *tx)
        .await?;
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM pg_roles WHERE rolname = $1)")
            .bind(&role)
            .fetch_one(&mut *tx)
            .await?;
    // A new role has no other right. One that exists keeps what an administrator gave it: only a
    // superuser could take that back.
    // PostgreSQL quotes the names and the password itself: these statements take no parameters.
    let verb = if exists { "ALTER" } else { "CREATE" };
    let set_password: String = sqlx::query_scalar(
        "SELECT format('%s ROLE %I LOGIN PASSWORD %L', \
         $1, $2, $3)",
    )
    .bind(verb)
    .bind(&role)
    .bind(&password)
    .fetch_one(&mut *tx)
    .await?;
    let (quoted, database): (String, String) =
        sqlx::query_as("SELECT quote_ident($1), quote_ident($2)")
            .bind(&role)
            .bind(database)
            .fetch_one(&mut *tx)
            .await?;
    let mut statements = vec![
        set_password,
        // Without this, every role of the PostgreSQL server may connect and create temporary tables.
        format!("REVOKE ALL ON DATABASE {database} FROM PUBLIC"),
        format!("REVOKE ALL ON DATABASE {database} FROM {quoted}"),
        format!("GRANT CONNECT ON DATABASE {database} TO {quoted}"),
        format!("REVOKE ALL ON ALL TABLES IN SCHEMA public FROM {quoted}"),
        format!("GRANT USAGE ON SCHEMA public TO {quoted}"),
        format!("GRANT SELECT, INSERT ON ALL TABLES IN SCHEMA public TO {quoted}"),
        format!("REVOKE INSERT ON _sqlx_migrations FROM {quoted}"),
    ];
    for (table, rights) in CHANGEABLE {
        statements.push(format!("GRANT {rights} ON {table} TO {quoted}"));
    }
    for statement in statements {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok((role, password))
}
