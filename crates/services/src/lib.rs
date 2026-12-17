//! Use cases and permissions. Every entry point of the server calls this layer.

mod access;
mod accounts;
mod backups;
mod clock;
mod mail;
mod members;
mod secret;
mod secrets;
mod texts;

pub use access::{AccessLevel, Caller, Permission};
pub use accounts::{Language, Member, SESSION_DAYS, Session, SetupCode};
pub use backups::{BackupState, NIGHTLY_KEPT};
pub use clock::{Clock, SystemClock};
pub use mail::{MailSettings, MailState};
pub use members::{ListedMember, NewAccount};
pub use steadyinvest_mail::{Encryption, Fault, MailError};
pub use steadyinvest_store::{
    Access, BackupError, BackupFile, BackupRun, Backups, Kind, Store, StoreError,
};

use secrets::SmtpSecret;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::Semaphore;

/// Why a command was refused. The web application holds the sentence of each code.
#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    /// Wrong name or wrong password: the answer does not say which.
    #[error("wrong name or password")]
    WrongSignIn,
    #[error("too many attempts for this name")]
    TooManyAttempts { minutes: i64 },
    /// Too many people sign in at this moment.
    #[error("too many sign-ins at once")]
    Busy,
    #[error("wrong setup code")]
    WrongSetupCode,
    #[error("the installation already has an administrator")]
    AlreadySetUp,
    #[error("the name is empty or too long")]
    InvalidName { max: usize },
    #[error("the password is too short")]
    PasswordTooShort { min: usize },
    #[error("the password is too long")]
    PasswordTooLong { max: usize },
    #[error("the access level does not allow this")]
    NotAllowed,
    /// The password is a temporary one: nothing else is open before it is replaced.
    #[error("the password must be changed first")]
    PasswordChangeNeeded,
    #[error("the session has ended")]
    SessionEnded,
    #[error("the present password is wrong")]
    WrongPassword,
    #[error("the new password is the temporary one")]
    SamePassword,
    #[error("an account has this name")]
    NameTaken,
    #[error("no open account")]
    UnknownMember,
    #[error("the only administrator")]
    LastAdministrator,
    #[error("not the address of a server")]
    InvalidServer,
    #[error("not an e-mail address")]
    InvalidAddress,
    #[error("no e-mail settings")]
    NoMailSettings,
    #[error("no password for this SMTP server and user")]
    NoMailPassword,
    #[error("the private folder of the server cannot be used: {0}")]
    PrivateFolder(String),
    #[error("a backup is running")]
    BackupRunning,
    #[error("no such backup")]
    UnknownBackup,
    #[error(transparent)]
    Backup(#[from] BackupError),
    #[error(transparent)]
    Mail(#[from] MailError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("internal: {0}")]
    Internal(String),
}

/// The use cases, with the storage and the clock they work on.
#[derive(Clone)]
pub struct Services {
    store: Store,
    clock: Arc<dyn Clock>,
    setup_code: Arc<SetupCode>,
    /// Reading a password takes memory and time on purpose: two at once are enough for a group.
    password_slots: Arc<Semaphore>,
    /// Those who may wait for a slot. Beyond them the answer is "busy" at once, so that a flood of
    /// attempts neither piles up nor fills the database.
    sign_in_queue: Arc<Semaphore>,
    /// Never in the database.
    smtp_secret: SmtpSecret,
    one_mail_change: Arc<Semaphore>,
    backups: Option<Backups>,
    one_backup: Arc<Semaphore>,
    last_run: Arc<Mutex<Option<BackupRun>>>,
}

/// About half a second of work.
const SIGN_IN_QUEUE: usize = 20;

impl Services {
    /// The private folder belongs to the server alone. It holds the SMTP password.
    pub fn new(
        store: Store,
        clock: Arc<dyn Clock>,
        private_folder: PathBuf,
    ) -> Result<Self, Refusal> {
        Ok(Self {
            store,
            clock,
            setup_code: Arc::new(SetupCode::random()?),
            password_slots: Arc::new(Semaphore::new(2)),
            sign_in_queue: Arc::new(Semaphore::new(SIGN_IN_QUEUE)),
            smtp_secret: SmtpSecret::new(private_folder),
            one_mail_change: Arc::new(Semaphore::new(1)),
            backups: None,
            one_backup: Arc::new(Semaphore::new(1)),
            last_run: Arc::default(),
        })
    }

    pub fn with_backups(self, backups: Backups) -> Self {
        Self {
            backups: Some(backups),
            ..self
        }
    }

    pub async fn database_answers(&self) -> bool {
        self.store.answers().await
    }
}
