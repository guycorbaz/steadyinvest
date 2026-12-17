//! PostgreSQL storage. This is the only crate that contains SQL.
//!
//! The server holds two accesses. The **owner** of the database applies the migrations and gives the
//! rights; the **application** role does everything else and cannot change or delete history.

mod accounts;
mod mail;
mod members;
mod rights;
#[cfg(feature = "testing")]
pub mod testing;

pub use accounts::{Member, NewMember};
pub use mail::MailSettings;
pub use members::Change;

use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions};
use sqlx::{ConnectOptions, Connection, PgConnection};
use std::time::Duration;
use tokio::time::timeout;

/// How long one connection may take. A paused database accepts it and then says nothing.
const CONNECT_WAIT: Duration = Duration::from_secs(10);

/// How to reach the database as its owner.
#[derive(Clone)]
pub struct Access {
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    pub password: String,
}

impl Access {
    /// Statements are not logged: one of them sets a password.
    fn options(&self) -> PgConnectOptions {
        PgConnectOptions::new()
            .host(&self.host)
            .port(self.port)
            .database(&self.database)
            .username(&self.user)
            .password(&self.password)
            .application_name("steadyinvest")
            .disable_statement_logging()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("database structure: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("no random numbers: {0}")]
    Random(getrandom::Error),
}

impl StoreError {
    /// PostgreSQL refuses the user or the password.
    pub fn is_wrong_access(&self) -> bool {
        matches!(self, Self::Database(sqlx::Error::Database(e))
            if matches!(e.code().as_deref(), Some("28P01" | "28000")))
    }

    /// The database does not answer yet. It may still be starting.
    pub fn is_unreachable(&self) -> bool {
        match self {
            Self::Database(sqlx::Error::Io(_) | sqlx::Error::PoolTimedOut) => true,
            // 57P03: "the database system is starting up".
            Self::Database(sqlx::Error::Database(e)) => e.code().as_deref() == Some("57P03"),
            _ => false,
        }
    }
}

/// The database, reached as the application role.
#[derive(Clone)]
pub struct Store {
    pool: PgPool,
}

impl Store {
    /// Apply the migrations, set the rights, then connect as the application role.
    pub async fn open(access: &Access) -> Result<Self, StoreError> {
        let mut owner = timeout(CONNECT_WAIT, PgConnection::connect_with(&access.options()))
            .await
            .map_err(|_| sqlx::Error::PoolTimedOut)??;
        sqlx::migrate!().run(&mut owner).await?;
        let (user, password) = rights::prepare(&mut owner, &access.database).await?;
        owner.close().await?;
        let pool = PgPoolOptions::new()
            .max_connections(8)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(access.options().username(&user).password(&password))
            .await?;
        Ok(Self { pool })
    }

    /// Connect beside a running server, as the owner, for a command on the machine. It prepares
    /// nothing: a new password of the application role would lock that server out.
    pub async fn beside(access: &Access) -> Result<Self, StoreError> {
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(CONNECT_WAIT)
            .connect_with(access.options())
            .await?;
        Ok(Self { pool })
    }

    /// Whether the database answers.
    pub async fn answers(&self) -> bool {
        sqlx::query("SELECT 1").execute(&self.pool).await.is_ok()
    }
}
