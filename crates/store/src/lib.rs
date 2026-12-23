//! PostgreSQL storage. This is the only crate that contains SQL.
//!
//! The server holds two accesses. The **owner** of the database applies the migrations and gives the
//! rights; the **application** role does everything else and cannot change or delete history.

mod accounts;
mod agents;
mod archives;
mod backup;
mod calls;
mod deletions;
mod mail;
mod members;
mod notes;
mod portfolio;
mod proposals;
mod rereadings;
mod rights;
mod runs;
mod schedule;
mod securities;
mod splits;
mod studies;
#[cfg(feature = "testing")]
pub mod testing;
mod updates;

pub use accounts::{Member, NewMember};
pub use agents::{AgentRequest, FoundKey, KeyChange, KeyLine, NewAgentKey};
pub use archives::{ArchiveEvent, Archived, Archiving, BroughtBack};
pub use backup::{BackupError, BackupFile, Backups, Content, Kind};
pub use calls::{Admission, Call, DayOfCalls};
pub use deletions::{Deleted, Deleter, DeletionLine, may_delete};
pub use mail::MailSettings;
pub use members::Change;
pub use notes::{NewNote, Note, NoteAdded, RevisionLine, Withdrawal};
pub use portfolio::{
    BankAccountLine, BankAccountName, CashEntry, CashKind, DividendFacts, IncomeEntry, IncomeKind,
    IncomeLine, OpeningHolding, PortfolioCommand, PortfolioEntry, PortfolioEntryLine,
    PortfolioOutcome, Recorded, Refund, SplitRescaleLine, StopLine, TradeEntry, TradeKind,
    TradeLine, TradeRate, TradeSecurity,
};
pub use proposals::{
    CandidateAdded, CandidateLine, Decided, Decision, JudgmentAdded, JudgmentDecided,
    JudgmentFilter, JudgmentLine, NewCandidate, NewJudgmentProposal,
};
pub use rereadings::{NewRereading, Rereading, RereadingLine, ToReread};
pub use runs::BackupRun;
pub use schedule::SavedSchedule;
pub use securities::{Fact, NewFact, Price, Profile, WatchChange, WatchLine};
pub use splits::{
    Confirmation, Factor, FeedSplit, HoldingsRescale, MOVED_WITHIN_DAYS, OpenSplit, Rejection,
    RescaledHolding, SPLIT_RESCALE, SplitConfirmation, SplitPlan, SplitState, StoredSplit,
    StudyRescale, none_left, shares_of, units_per_share,
};
pub use studies::{
    AdminEnd, Creation, DecisionLine, EditSession, Editor, FactDecision, KnownSplits, LockState,
    LockTaking, LockTime, NewEntry, NewStudy, Pinned, ReviewRecord, ReviewRevision, Revision,
    RevisionState, STATEMENT_KINDS, SessionEnd, SessionRevision, Signal, SplitRevision,
    StoredStudy, StudyFacts, StudyLine, TYPED, Validation, Written, YEARLY_KINDS, YearlyFact,
};
pub use updates::{
    FailedRate, FailedSecurity, JobStore, NewInterim, RATE_QUOTE, RunLine, RunOutcome, RunSecurity,
    StartedRun, StoredInterim, StoredRate,
};

use jiff::Timestamp;
use sqlx::migrate::Migrator;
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
    /// Nothing was migrated.
    #[error("no backup before the update, so the database stays as it is: {0}")]
    Backup(#[from] BackupError),
    #[error("no random numbers: {0}")]
    Random(getrandom::Error),
}

impl StoreError {
    /// PostgreSQL refuses the user or the password.
    pub fn is_wrong_access(&self) -> bool {
        matches!(self, Self::Database(sqlx::Error::Database(e))
            if matches!(e.code().as_deref(), Some("28P01" | "28000")))
    }

    /// A record names a row that is gone (23503): a write without the lock of the study that
    /// lost the race with its deletion (E03-REQ-205).
    pub fn names_a_deleted_row(&self) -> bool {
        matches!(self, Self::Database(sqlx::Error::Database(e))
            if e.code().as_deref() == Some("23503"))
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

static MIGRATIONS: Migrator = sqlx::migrate!();

/// The structure that this version works with: its last migration.
pub fn latest_structure() -> i64 {
    MIGRATIONS.iter().map(|m| m.version).max().unwrap_or(0)
}

/// The last migration of this database. None: it is empty.
async fn structure(db: &mut PgConnection) -> Result<Option<i64>, sqlx::Error> {
    let there: bool =
        sqlx::query_scalar("SELECT to_regclass('public._sqlx_migrations') IS NOT NULL")
            .fetch_one(&mut *db)
            .await?;
    if !there {
        return Ok(None);
    }
    sqlx::query_scalar("SELECT max(version) FROM public._sqlx_migrations")
        .fetch_one(db)
        .await
}

/// The database, reached as the application role; a run reaches it as the role of the job (AD-7).
#[derive(Clone)]
pub struct Store {
    pool: PgPool,
    job: JobStore,
}

impl Store {
    /// Apply the migrations, set the rights, then connect as the application role. A database that
    /// holds something is saved before its structure changes; that backup comes with the result.
    pub async fn open(
        access: &Access,
        backups: &Backups,
        now: Timestamp,
    ) -> Result<(Self, Option<BackupFile>), StoreError> {
        let mut owner = timeout(CONNECT_WAIT, PgConnection::connect_with(&access.options()))
            .await
            .map_err(|_| sqlx::Error::PoolTimedOut)??;
        let present = structure(&mut owner).await?;
        let backup = match present.filter(|s| *s < latest_structure()) {
            Some(old) => Some(backups.write(Kind::BeforeUpdate, old, now).await?),
            None => None,
        };
        if let Err(e) = MIGRATIONS.run(&mut owner).await {
            // Docker starts the server again and again. A backup of a database that did not change
            // at all is not needed, and one for each start would fill the disk. Each migration is one
            // transaction: the same structure means the same data.
            if let (Some(file), Ok(now)) = (&backup, structure(&mut owner).await)
                && now == present
            {
                let _ = tokio::fs::remove_file(backups.folder.join(&file.name)).await;
            }
            return Err(e.into());
        }
        let roles = rights::prepare(&mut owner, &access.database).await?;
        owner.close().await?;
        let pool = PgPoolOptions::new()
            .max_connections(8)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(roles.application.sign_in(access.options()))
            .await?;
        // Opened at the first run: most of the day, the job does nothing.
        let job = PgPoolOptions::new()
            .max_connections(2)
            .acquire_timeout(Duration::from_secs(5))
            .connect_lazy_with(roles.job.sign_in(access.options()));
        let job = JobStore { pool: job };
        Ok((Self { pool, job }, backup))
    }

    /// Connect beside a running server, as the owner, for a command on the machine. It prepares
    /// nothing: a new password of the application role would lock that server out.
    pub async fn beside(access: &Access) -> Result<Self, StoreError> {
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(CONNECT_WAIT)
            .connect_with(access.options())
            .await?;
        // No run starts beside a server; the role of the job has its password in that server only.
        let job = JobStore { pool: pool.clone() };
        Ok(Self { pool, job })
    }

    /// Give back the connections.
    pub async fn close(self) {
        self.job.pool.close().await;
        self.pool.close().await;
    }

    /// Whether the database answers.
    pub async fn answers(&self) -> bool {
        sqlx::query("SELECT 1").execute(&self.pool).await.is_ok()
    }
}
