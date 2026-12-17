//! Use cases and permissions. Every entry point of the server calls this layer.

mod access;
mod accounts;
mod clock;
mod secret;

pub use access::{AccessLevel, Caller, Permission};
pub use accounts::{Language, Member, SESSION_DAYS, Session, SetupCode};
pub use clock::{Clock, SystemClock};
pub use steadyinvest_store::{Access, Store, StoreError};

use std::sync::Arc;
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
}

/// About half a second of work.
const SIGN_IN_QUEUE: usize = 20;

impl Services {
    pub fn new(store: Store, clock: Arc<dyn Clock>) -> Result<Self, Refusal> {
        Ok(Self {
            store,
            clock,
            setup_code: Arc::new(SetupCode::random()?),
            password_slots: Arc::new(Semaphore::new(2)),
            sign_in_queue: Arc::new(Semaphore::new(SIGN_IN_QUEUE)),
        })
    }

    pub async fn database_answers(&self) -> bool {
        self.store.answers().await
    }
}
