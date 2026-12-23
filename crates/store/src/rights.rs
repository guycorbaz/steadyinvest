//! The two roles of the server and their rights: the application, and the job that updates the
//! facts.

use crate::StoreError;
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, Connection, PgConnection};

/// What the application may do beyond reading and adding records. A table that is not listed is
/// history: a new table is protected until someone lists it here.
const CHANGEABLE: [(&str, &str); 5] = [
    ("members", "UPDATE"),
    ("sessions", "UPDATE, DELETE"),
    ("sign_in_failures", "DELETE"),
    // A member's preference, not a record.
    ("study_folds", "UPDATE"),
    // A log with a bounded size: the older lines go (E07-REQ-17).
    ("agent_requests", "DELETE"),
];

/// What the job may add to, beyond reading (AD-7, E04-REQ-16): a table that is not listed is
/// refused, so a new one stays out of its reach until someone lists it here. It changes and deletes
/// nothing.
const JOB_WRITES: [&str; 13] = [
    "facts",
    // The description of a followed security that no fetch described, which a run asks for
    // as "Fetch the company" does (E07-REQ-58; AD-7 amended by epic 7, story 4).
    "security_profiles",
    // Measured as the statements give them (AD-4).
    "interim_periods",
    // The split feed as it was read, never a decision about it.
    "splits",
    "split_feeds",
    "split_listings",
    "exchange_rates",
    "rate_results",
    "runs",
    "run_results",
    "run_ends",
    // The call count.
    "provider_calls",
    "provider_stops",
];

/// What the job has no reason to read. It reads the currencies of the bank accounts, whose rates
/// every run reads (E05-REQ-41), and the view `held_securities`, which securities the portfolio
/// holds (E05-REQ-40, 91, 92), and nothing else of the portfolio.
const JOB_BLIND: &str = "members, sessions, sign_in_failures, agent_keys, agent_key_revocations, \
                         agent_requests, candidate_proposals, proposal_decisions, \
                         judgment_proposals, judgment_decisions, bank_account_names, \
                         portfolio_entries, portfolio_commands, study_archive_events, \
                         portfolio_split_rescales, portfolio_held, study_deletions, \
                         validation_migrations, validation_migration_confirmations";

/// The one function that the application may run with more rights than its own (E03-REQ-215):
/// it removes one whole study and writes the line of the log. Nobody else may run it.
const DELETE_STUDY: &str = "delete_study(uuid, uuid, uuid, text, timestamptz)";

/// A role with the password that this start gave it.
pub(crate) struct Role {
    name: String,
    password: String,
}

impl Role {
    pub(crate) fn sign_in(&self, options: PgConnectOptions) -> PgConnectOptions {
        options.username(&self.name).password(&self.password)
    }
}

pub(crate) struct Roles {
    pub(crate) application: Role,
    pub(crate) job: Role,
}

/// Create the role if needed and give it a new password.
async fn role(db: &mut PgConnection, name: String) -> Result<Role, StoreError> {
    let mut random = [0u8; 32];
    getrandom::fill(&mut random).map_err(StoreError::Random)?;
    let password: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM pg_roles WHERE rolname = $1)")
            .bind(&name)
            .fetch_one(&mut *db)
            .await?;
    // A new role has no other right. One that exists keeps what an administrator gave it: only a
    // superuser could take that back.
    // PostgreSQL quotes the names and the password itself: these statements take no parameters.
    let verb = if exists { "ALTER" } else { "CREATE" };
    let set_password: String =
        sqlx::query_scalar("SELECT format('%s ROLE %I LOGIN PASSWORD %L', $1, $2, $3)")
            .bind(verb)
            .bind(&name)
            .bind(&password)
            .fetch_one(&mut *db)
            .await?;
    sqlx::query(AssertSqlSafe(set_password)).execute(db).await?;
    Ok(Role { name, password })
}

/// Create both roles if needed, give them their rights and new passwords.
///
/// The passwords live in the memory of this server only, so the administrator has one database
/// password to look after and not three. Every start replaces them.
pub(crate) async fn prepare(owner: &mut PgConnection, database: &str) -> Result<Roles, StoreError> {
    let mut tx = owner.begin().await?;
    // Roles belong to the whole PostgreSQL server: one preparation at a time.
    sqlx::query("SELECT pg_advisory_xact_lock(7305811)")
        .execute(&mut *tx)
        .await?;
    let application = role(&mut tx, format!("{database}_app")).await?;
    let job = role(&mut tx, format!("{database}_job")).await?;
    let (app, worker, database): (String, String, String) =
        sqlx::query_as("SELECT quote_ident($1), quote_ident($2), quote_ident($3)")
            .bind(&application.name)
            .bind(&job.name)
            .bind(database)
            .fetch_one(&mut *tx)
            .await?;
    // Without this, every role of the PostgreSQL server may connect and create temporary tables.
    let mut statements = vec![format!("REVOKE ALL ON DATABASE {database} FROM PUBLIC")];
    for role in [&app, &worker] {
        statements.extend([
            format!("REVOKE ALL ON DATABASE {database} FROM {role}"),
            format!("GRANT CONNECT ON DATABASE {database} TO {role}"),
            format!("REVOKE ALL ON ALL TABLES IN SCHEMA public FROM {role}"),
            format!("GRANT USAGE ON SCHEMA public TO {role}"),
            format!("GRANT SELECT ON ALL TABLES IN SCHEMA public TO {role}"),
        ]);
    }
    statements.extend([
        format!("GRANT INSERT ON ALL TABLES IN SCHEMA public TO {app}"),
        format!("REVOKE INSERT ON _sqlx_migrations FROM {app}"),
        // A view of the portfolio for the job (E05-REQ-40): nobody writes to it.
        format!("REVOKE INSERT ON held_securities FROM {app}"),
        // The studies archived now (E03-REQ-193): a view, read only.
        format!("REVOKE INSERT ON archived_studies FROM {app}"),
        // The log of the deletions: only the function that deletes a study adds to it
        // (E03-REQ-211, 215).
        format!("REVOKE INSERT ON study_deletions FROM {app}"),
        // PostgreSQL lets every role run a function, and a restore without privileges gives that
        // right back: taken from all, then given to the application for the deletion alone.
        // Every function of the schema loses it, not only ours: an extension installed later in
        // `public` (pgcrypto, say) would have its functions refused to both roles until a grant
        // for them is added here.
        "REVOKE ALL ON ALL FUNCTIONS IN SCHEMA public FROM PUBLIC".to_string(),
        format!("REVOKE ALL ON ALL FUNCTIONS IN SCHEMA public FROM {app}, {worker}"),
        format!("GRANT EXECUTE ON FUNCTION {DELETE_STUDY} TO {app}"),
        format!("GRANT INSERT ON {} TO {worker}", JOB_WRITES.join(", ")),
        format!("REVOKE SELECT ON {JOB_BLIND} FROM {worker}"),
    ]);
    for (table, rights) in CHANGEABLE {
        statements.push(format!("GRANT {rights} ON {table} TO {app}"));
    }
    for statement in statements {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Roles { application, job })
}
