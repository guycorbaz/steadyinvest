//! Use cases and permissions. Every entry point of the server calls this layer.

mod access;
mod accounts;
mod agent_reads;
mod agents;
mod archives;
mod backups;
mod calls;
mod clock;
mod days;
mod deletions;
mod entry;
mod form;
mod history;
mod holdings;
mod mail;
mod members;
mod method_rules;
mod new_data;
mod notes;
mod pdf;
pub mod plausibility;
mod portfolio;
mod proposals;
mod provider;
mod rereading;
mod rescale;
mod review;
mod schedule;
mod secret;
mod secrets;
mod splits;
mod stops;
mod studies;
mod texts;
mod updates;
mod validation;
mod valuation;

pub use access::{AccessLevel, Agent, Caller, Permission};
pub use accounts::{ChartAxes, Language, Member, NumberFormat, SESSION_DAYS, Session, SetupCode};
pub use agent_reads::{NotesAnswer, StudiesAnswer, StudyAnswer};
pub use agents::{
    AgentAnswer, AgentArrival, AgentCall, AgentFunction, AgentInput, AgentKeys, AgentReading,
    InputKind, KEY_MARK, ListedKey, NewKey, REQUESTS_A_MINUTE, REQUESTS_KEPT, REQUESTS_SHOWN,
    Schemas, WhoAmI,
};
pub use archives::ARCHIVE_REASON_MAX;
pub use backups::{BackupState, NIGHTLY_KEPT, STOPPED, StartedBackup};
pub use calls::DEFAULT_DAILY_BUDGET;
pub use clock::{Clock, SystemClock};
pub use days::{DEFAULT_ZONE, Days, arrival, day_of, last_arrival, next_arrival};
pub use deletions::log_json;
pub use entry::{
    Basis, Entry, IDLE, JudgmentDetails, LockHolder, LockTaken, LockView, RATIONALE_MAX,
    SIGNAL_GAP, lock_json,
};
pub use form::{
    archiving_json, at_price_json, history_json, notes_json, study_json, verdict_position,
    verdict_ratio,
};
pub use history::{GainNow, History, Point, Rate, Skipped};
pub use mail::{MailSettings, MailState};
pub use members::{ListedMember, NewAccount};
pub use method_rules::{MethodRules, agent_rules};
pub use new_data::{NewData, StudyResults, WaitingFact, new_data};
pub use notes::{HistoryItem, NOTE_MAX, NoteView};
pub use pdf::StudyDocument;
pub use portfolio::{
    AccountView, BANK_ACCOUNT_NAME_MAX, CASH_DECIMALS, CashRequest, DESCRIPTION_MAX, HeldClose,
    HoldingView, Incomplete, NamedMember, PortfolioView, QUANTITY_DECIMALS, REASON_MAX,
    StopPreview, StopView, Totals, TradePreview, portfolio_json, recorded_json, stop_preview_json,
    trade_preview_json,
};
pub use proposals::{
    COMPANY_NAME_MAX, Candidate, DecisionDone, JudgmentProposal, LINK_MAX, LINKS_MAX,
    OPEN_PROPOSALS_MAX, ProposalDecision, ProposalLine, ProposalsAnswer, ProposalsPage,
    ProposedAnswer, ProposedJudgmentAnswer, TEXT_MAX,
};
pub use provider::{Company, ProviderRefusal, ProviderState, Watched, WatchedLine};
pub use rereading::{Rereadings, other_changes, range_moved};
pub use rescale::{PER_SHARE_JUDGMENTS, PER_SHARE_KINDS, rescale};
pub use review::{Review, used_judgments};
pub use schedule::{SUGGESTED_TIME, ScheduleView};
pub use splits::{
    PriceAlerts, RescaledValue, SplitQuestion, open_splits_json, split_question_json,
};
pub use steadyinvest_ingestion::adapters::eodhd::EODHD_ADDRESS;
pub use steadyinvest_ingestion::{CUT_PAUSE, EODHD_PAUSE, PaceClock};
pub use steadyinvest_mail::{Encryption, Fault, MailError};
pub use steadyinvest_store::{
    Access, AgentRequest, BackupError, BackupFile, BackupRun, Backups, CandidateLine, Decision,
    Fact, FailedRate, FailedSecurity, JudgmentLine, Kind, Price, Profile, RunLine, SplitState,
    Store, StoreError, StoredRate, StoredSplit, StoredStudy, StudyLine, WatchLine,
};
pub use stops::{STOP_DECIMALS, StandingStop, StopAct, StopClose};
pub use studies::{
    AtPrice, CellView, Figures, Integrity, LatestPrice, ListedStudy, Opened, PRICE_STALE_DAYS,
    SECTIONS, StudyRequest, StudyView, YearView, figures, range_pct, session_is_stale,
};
pub use texts::refusal_sentence;
pub use updates::{
    Cause, Covers, DAILY_BUDGET_MAX, DEFAULT_RUN_PAUSE, LastUpdate, NOT_FOUND_RUNS, OneUpdate,
    RUN_PAUSE_MAX, RUN_PAUSE_MIN, RUNS_SHOWN, RateLine, RunKind, RunTask, STATEMENTS_EVERY_DAYS,
    UpdateFailure, UpdateState,
};
pub use validation::{Blocker, RereadingView, StudyState, ValidationView, blockers};

use secrets::{ProviderKey, SmtpSecret};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use steadyinvest_ingestion::Pacer;
use steadyinvest_ingestion::adapters::eodhd::EodhdProvider;
use tokio::sync::{Semaphore, watch};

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
    #[error("the key of the data provider holds other characters")]
    InvalidProviderKey,
    #[error("no key of the data provider")]
    NoProviderKey,
    #[error("not a ticker with its exchange suffix")]
    InvalidTicker,
    #[error("the data provider does not know this ticker")]
    UnknownTicker,
    /// Its details are in the log, without the key.
    #[error("the data provider refuses the request")]
    ProviderRefused(ProviderRefusal),
    /// The request would pass the daily budget: it was not sent (E04-REQ-12).
    #[error("the daily call budget is reached")]
    BudgetReached,
    /// A run asked for by hand while the calls of the provider day reach the budget: none is
    /// created (E04-REQ-115). The calls used and the budget.
    #[error("the daily call budget is reached: {used} calls of {budget}")]
    DailyBudgetReached { used: i64, budget: i32 },
    #[error("not a daily call budget")]
    InvalidBudget { max: i32 },
    #[error("not a pause of a run")]
    InvalidRunPause { min: i32, max: i32 },
    /// The kind of the run going (`manual`, `selection`, `one`, `scheduled`) when this server
    /// knows it, and, for a run of one security asked for, whether that run covers it.
    #[error("a run is going")]
    RunGoing {
        kind: Option<&'static str>,
        covers: Covers,
    },
    /// A selection to update that names no security (E04-REQ-109).
    #[error("no security selected")]
    EmptySelection,
    /// Not hours and minutes of a day, such as 06:00.
    #[error("not a time of day")]
    InvalidTime,
    /// Not a name of the time zone database, such as Europe/Zurich.
    #[error("not a time zone")]
    InvalidTimeZone,
    /// Decided already, replaced by a correction of the feed, or never waiting (E04-REQ-32).
    #[error("no waiting split")]
    NoWaitingSplit,
    /// The split applies from a later day: there is nothing to decide before it.
    #[error("the split is only announced")]
    AnnouncedSplit,
    /// No longer listed, and the stored figures rest on it: it waits until a member can keep it
    /// (story 8; lead, 2026-12-20).
    #[error("the split is in use")]
    SplitInUse,
    /// Another entry of the same ratio, near enough to be the same split, is kept or confirmed and
    /// in use: both would rescale the same figures (lead, 2026-12-20). Its date, and its ratio as
    /// `new:old`.
    #[error("another split of the same ratio is in use")]
    SplitBesideAnother { date: String, ratio: String },
    /// The latest year that the study uses has the same EPS in the fetched statements: the
    /// provider has not divided its per-share figures by the split yet (E04-REQ-88).
    #[error("the provider has not restated the figures yet")]
    SplitNotRestated,
    /// A value waits beside a per-share figure that the study uses: it is reviewed first (review
    /// of #335).
    #[error("new data of the study waits: review it first")]
    SplitReviewFirst,
    /// A per-share figure that the study takes from the provider is not in the fetched statements:
    /// it would stay on the old shares (story 8).
    #[error("a figure in use is missing from the statements")]
    SplitFigureMissing { figure: &'static str, year: i32 },
    /// The splits of the security changed between the question and the confirmation.
    #[error("the splits of the security changed")]
    SplitChanged,
    #[error("the data provider does not answer")]
    ProviderUnreachable,
    /// The fetches of other members came first, and the limit of a request passed in line.
    #[error("other fetches from the data provider are under way")]
    ProviderBusy,
    #[error("the answer of the data provider cannot be used")]
    ProviderAnswer,
    #[error("no fetch brought this security")]
    UnknownSecurity,
    /// Neither followed nor studied: no run serves it (E04-REQ-109).
    #[error("no run serves this security")]
    NotFollowed,
    #[error("no such study")]
    UnknownStudy,
    /// What an agent asks for does not exist, whatever it is (E07-REQ-32).
    #[error("nothing under this address")]
    NotFound,
    /// An agent gave no value, or an unreadable one, for this input.
    #[error("the input {name} cannot be read")]
    InvalidInput { name: &'static str },
    /// An agent gave an input that the function does not take, such as a figure beside a candidate
    /// (E07-REQ-45): refused, never ignored.
    #[error("the function takes no input {name}")]
    UnknownInput { name: String },
    /// The key holds the open proposals that it may hold (E07-REQ-49).
    #[error("too many open proposals")]
    TooManyOpenProposals { max: i64 },
    /// The key holds an open proposal of this symbol (E07-REQ-50).
    #[error("an open proposal of this symbol")]
    AlreadyProposed,
    #[error("no such proposal")]
    UnknownProposal,
    /// A member decided first (E07-REQ-62): their name, and whether they accepted.
    #[error("the proposal is decided already")]
    AlreadyDecided { by: String, accepted: bool },
    #[error("no such section")]
    UnknownSection,
    /// E05-REQ-03 — empty, or longer than `max` characters.
    #[error("not a name of a bank account")]
    InvalidBankAccountName { max: usize },
    /// E05-REQ-03 — another bank account uses this name now.
    #[error("another bank account has this name")]
    BankAccountNameTaken,
    /// E05-REQ-04 — not an active ISO 4217 code in three capital letters.
    #[error("not an active ISO 4217 currency code")]
    InvalidBankAccountCurrency,
    #[error("no such bank account")]
    UnknownBankAccount,
    /// The portfolio holds several bank accounts, or none, and the entry names none (E05-REQ-06).
    #[error("the entry names no bank account")]
    BankAccountNeeded,
    /// E05-REQ-11 — not above zero, or more decimals than cash has.
    #[error("not an amount")]
    InvalidAmount { decimals: u32 },
    #[error("not a day")]
    InvalidDate,
    /// E05-REQ-12 — dated after today in the installation's time zone, which it names.
    #[error("dated after today")]
    FutureDate { today: String },
    /// Several members are open and the entry names none (E05-REQ-10).
    #[error("the entry names no member")]
    MemberNeeded,
    /// E05-REQ-09 — not a member account.
    #[error("not a member account")]
    UnknownContributor,
    /// A transfer that leaves and reaches one bank account.
    #[error("a transfer between one bank account")]
    SameBankAccount,
    /// E05-REQ-14
    #[error("the amounts of a transfer in one currency differ")]
    TransferAmountsDiffer,
    /// E05-REQ-19 — empty, or longer than `max` characters.
    #[error("no reason, or too long")]
    InvalidReason { max: usize },
    #[error("no such entry")]
    UnknownEntry,
    /// E05-REQ-20 — corrected or cancelled already: by whom, when, and whether it was corrected.
    #[error("the entry is corrected or cancelled already")]
    AlreadyReversed {
        by: String,
        at: String,
        corrected: bool,
    },
    /// A replacement keeps the kind of the entry it corrects.
    #[error("the replacement is of another kind")]
    EntryKindDiffers,
    /// E05-REQ-29 — not above zero, or more decimals than a quantity has.
    #[error("not a quantity")]
    InvalidQuantity { decimals: u32 },
    /// E05-REQ-29 — not above zero.
    #[error("not a price")]
    InvalidPrice,
    /// E05-REQ-29 — below zero, or more decimals than cash has.
    #[error("not an amount of fees")]
    InvalidFees { decimals: u32 },
    /// E05-REQ-36 — a typed rate that is not above zero.
    #[error("not a rate")]
    InvalidRate,
    /// E05-REQ-36 — no stored rate to CHF of this currency on this day or the 7 before: the member
    /// types it.
    #[error("no stored rate for the trade date")]
    RateNeeded { currency: String, date: String },
    /// A typed rate, while a stored one now applies (a run brought it meanwhile).
    #[error("a stored rate applies")]
    RateStored { rate: String, session: String },
    /// The settled amount leaves nothing for the shares once the fees are taken.
    #[error("the settled amount leaves nothing for the shares")]
    SettledTooSmall,
    /// E05-REQ-33 — in the quote currency, the settled amount is the quantity × the price plus the
    /// fees (minus them when shares are sold), to the cent: the amount that it should be.
    #[error("the settled amount differs from the shares and the fees")]
    SettledDiffers { proposed: String },
    /// E05-REQ-33 — a security whose quote currency changed while shares bought in the former one
    /// are still held: one average cost cannot mix two currencies.
    #[error("the holding is in another quote currency")]
    QuoteCurrencyChanged { currency: String },
    /// E05-REQ-33 — a change, often a correction or a cancellation, that would leave shares of one
    /// security in two quote currencies at the end of a day: the day and the currencies.
    #[error("shares in two quote currencies")]
    QuoteCurrenciesMixed { on: String, currencies: String },
    /// E05-REQ-45 — a total cost of an opening holding not above zero, or with more decimals than
    /// cash has.
    #[error("not a cost")]
    InvalidCost { decimals: u32 },
    /// E05-REQ-42 — an opening holding quoted in CHF whose two costs differ: they are one amount.
    #[error("the costs in the quote currency and in CHF differ")]
    OpeningCostsDiffer,
    /// E05-REQ-32 — a security's quantity in a bank account would fall below zero: the day, and
    /// what the account held on that day before its sells.
    #[error("more than held")]
    MoreThanHeld { on: String, held: String },
    /// E05-REQ-32, 82 — the same while a split of the security waits: the change holds with it or
    /// without it, not in both readings. That split, which a member decides first (M3 of the
    /// review of #375).
    #[error("more than held while a split waits")]
    MoreThanHeldSplitWaiting {
        on: String,
        held: String,
        split_date: String,
        ratio: String,
    },
    /// E05-REQ-32, 79 — a confirmation that would leave a bank account below zero at the end of a
    /// day: its name, the day and the shares it would lack then. The member corrects the entry
    /// first (lead decision 2026-12-23).
    #[error("a bank account would fall below zero")]
    SplitLeavesBelowZero {
        account: String,
        on: String,
        missing: String,
    },
    /// E05-REQ-61 — a dividend names a security that its bank account did not hold before its pay
    /// date, or a change would take away the purchase that a dividend needs: its symbol and day.
    #[error("not held before the pay date")]
    NotHeld { symbol: String, on: String },
    /// E05-REQ-56 — a gross dividend not above zero, or with more decimals than cash has.
    #[error("not a gross amount")]
    InvalidGross { decimals: u32 },
    /// E05-REQ-57 — the tax withheld left empty (no rate fills it), below zero, with more decimals
    /// than cash has, or above the gross amount.
    #[error("not a tax withheld")]
    InvalidWithheld { decimals: u32 },
    /// E05-REQ-58, 66 — a country not given as two letters (ISO 3166).
    #[error("not a country code")]
    InvalidCountry,
    /// E05-REQ-59 — an ex-dividend date after the pay date.
    #[error("ex-dividend date after the pay date")]
    ExDateAfterPayDate,
    /// E05-REQ-64, 65 — what a fee or other income is for: 1 to `max` characters.
    #[error("not a description")]
    InvalidDescription { max: usize },
    /// E05-REQ-57 — the dividend is paid in the bank account's currency, and the settled amount
    /// is above the gross amount less the tax withheld: that maximum.
    #[error("settled above the net dividend")]
    SettledAboveNet { max: String },
    /// E05-REQ-61 — a cancellation or a correction of a buy or an opening holding would leave a
    /// standing dividend without the purchase it needs: that dividend's symbol and pay date.
    #[error("a dividend needs this purchase")]
    PurchaseNeeded { symbol: String, on: String },
    /// E05-REQ-66 — a dividend that a standing withholding refund names is cancelled only after
    /// that refund: its number.
    #[error("a refund names this dividend")]
    DividendRefunded { number: i32 },
    /// E05-REQ-66 — a withholding refund names an entry that is not a dividend.
    #[error("not a dividend")]
    UnknownDividend,
    /// E05-REQ-68 — a stop's percentage not above 0 and below 100, or with more than `decimals`.
    #[error("not a stop percentage")]
    InvalidStopPercentage { decimals: u32 },
    /// E05-REQ-67 — a trailing stop is set only on a security that the bank accounts hold now.
    #[error("the security is not held")]
    NotHeldNow,
    /// E05-REQ-72 — a removal of a stop where none stands.
    #[error("no stop stands")]
    NoStop,
    /// A stop is changed or removed by a new entry, never corrected or cancelled (INV-4).
    #[error("a stop is not corrected or cancelled")]
    StopNotReversible,
    /// A change of a stop to the percentage that stands: nothing would change.
    #[error("nothing would change")]
    NoChange,
    /// The command key came before from another member, or for another command.
    #[error("the command key is used")]
    CommandKeyUsed,
    #[error("not a currency code")]
    InvalidCurrency,
    /// Another member holds the lock of the study (E03-REQ-31).
    #[error("another member edits this study")]
    StudyLocked { by: String, since: String },
    /// The change comes without the valid lock (E03-REQ-32, INV-3).
    #[error("the lock of the study is not held with this token")]
    NoLock,
    /// The change names an earlier version of the study (E03-REQ-33).
    #[error("the study changed since this version")]
    StaleVersion,
    /// The entry names no figure, judgment or cell of the study.
    #[error("not an entry of this study")]
    InvalidEntry,
    /// A figure that is not a decimal number.
    #[error("not a number")]
    InvalidNumber,
    #[error("the rationale is too long")]
    RationaleTooLong { max: usize },
    /// No own entry of the editing session is left to undo (E03-REQ-67).
    #[error("nothing to undo")]
    NothingToUndo,
    /// "Accept" on a growth without a line: there is no proposal to accept (E03-REQ-75).
    #[error("no proposal")]
    NoProposal,
    /// The line names a fact revision that no longer waits beside the study: applied, declined,
    /// or followed by a newer one, which the member has not seen (E04-REQ-74, 75).
    #[error("the value no longer waits")]
    NotWaiting,
    /// A split of the security awaits a member: its new data are applied or declined once it is
    /// decided, so that per-share figures of two share bases never meet.
    #[error("a split of the security awaits a member")]
    SplitWaiting,
    /// "Confirm" while a line of new data still waits (E04-REQ-76).
    #[error("new data still wait")]
    NewDataWaiting,
    /// "Confirm" on a judgment that awaits no confirmation, or that is empty (E04-REQ-76); or on
    /// a validation read again whose range awaits none (E01-REQ-41).
    #[error("nothing to confirm")]
    NothingToConfirm,
    /// A ✓ cell is protected: its figure is typed or cleared only once the ✓ is cleared (E03-REQ-40).
    #[error("the figure is checked")]
    CheckedCell,
    /// A figure typed for a year before the ten fiscal years that the study shows (review pass 2
    /// of story 3.10): it would be stored and never seen.
    #[error("the year is before the ten fiscal years of the study")]
    OutsideWindow,
    /// A note without text (E03-REQ-106).
    #[error("the note is empty")]
    EmptyNote,
    #[error("the note is too long")]
    NoteTooLong { max: usize },
    #[error("no such note")]
    UnknownNote,
    /// A note is corrected once, by the next one (E03-REQ-108).
    #[error("the note has a correction already")]
    NoteCorrected,
    /// Not a concern, or withdrawn already (E03-REQ-110).
    #[error("no open concern")]
    NoOpenConcern,
    #[error("no such revision")]
    UnknownRevision,
    /// The study is archived: read only, notes aside, until it is brought back (E03-REQ-192).
    #[error("the study is archived")]
    StudyArchived,
    /// Not archived: there is nothing to bring back.
    #[error("the study is not archived")]
    NotArchived,
    /// The portfolio holds the study's security (E03-REQ-188).
    #[error("the portfolio holds the security")]
    SecurityHeld,
    /// A member holds the edit lock of the study (E03-REQ-189): their name.
    #[error("a member edits the study")]
    ArchiveLocked { by: String },
    #[error("the reason is too long")]
    ArchiveReasonTooLong { max: usize },
    /// E03-REQ-206 — validated once, or created by another member: an administrator's.
    #[error("only an administrator may delete this study")]
    StudyDeletionNotAllowed,
    /// E03-REQ-207 — the portfolio holds the study's security now.
    #[error("the portfolio holds the security")]
    SecurityHeldDeletion,
    /// E03-REQ-208 — another member holds the edit lock of the study: their name.
    #[error("a member edits the study")]
    DeletionLocked { by: String },
    /// E03-REQ-209 — the symbol typed again is not the study's: the study's.
    #[error("the symbol typed is not the study's")]
    DeletionSymbolMismatch { symbol: String },
    /// E03-REQ-197 — the entry makes held a security whose study is archived: it is recorded only
    /// with the member's confirmation. The symbols.
    #[error("the study of the security is archived")]
    StudyArchivedConfirm { symbols: String },
    #[error("something blocks the validation")]
    ValidationBlocked(Vec<Blocker>),
    /// The request carries a key that an administrator revoked (E07-REQ-07).
    #[error("the key is revoked")]
    KeyRevoked,
    /// The account of the key's member is closed (E07-REQ-10).
    #[error("the account of the key's member is closed")]
    MemberClosed,
    /// More requests with one key than one minute allows (E07-REQ-16). When the next one is served.
    #[error("too many requests with this key")]
    TooManyRequests { seconds: i64 },
    #[error("a key has this name")]
    KeyNameTaken,
    #[error("no active key")]
    UnknownKey,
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
    provider_key: ProviderKey,
    one_secret_change: Arc<Semaphore>,
    /// Every EODHD request of the server, in one line (E03-REQ-08). A request leaves only through
    /// `provider_for_members` or the run, which count it.
    eodhd: EodhdProvider,
    stopped_day: calls::StoppedDay,
    one_run: Arc<Semaphore>,
    run_place: Arc<tokio::sync::Mutex<updates::RunPlace>>,
    /// How long a member's page waits for a run of one security (E04-REQ-106).
    one_wait: std::time::Duration,
    /// True once the server stops: a run under way then ends.
    stopping: Arc<watch::Sender<bool>>,
    /// The saved zone last found unknown to this server, said once in the log.
    unknown_zone: Arc<Mutex<Option<String>>>,
    /// The requests of the agents in the last minute.
    pace: Arc<Mutex<agents::Pace>>,
    /// The requests recorded since the start, by key: the log is purged now and then.
    recorded: Arc<Mutex<HashMap<Option<uuid::Uuid>, u64>>>,
    backups: Option<Backups>,
    one_backup: Arc<Semaphore>,
    last_run: Arc<Mutex<Option<BackupRun>>>,
    /// The backup being written, with the reason it would have if the server stopped now.
    current_run: Arc<Mutex<Option<BackupRun>>>,
}

/// About half a second of work.
const SIGN_IN_QUEUE: usize = 20;

impl Services {
    /// The private folder belongs to the server alone. It holds the SMTP password and the key of
    /// the data provider. `eodhd_address` is the base address of EODHD: the server's setting, a
    /// stand-in, or a closed port in a test; there is no default.
    pub fn new(
        store: Store,
        clock: Arc<dyn Clock>,
        private_folder: PathBuf,
        eodhd_address: &str,
    ) -> Result<Self, Refusal> {
        // Before any HTTPS request to the provider.
        steadyinvest_ingestion::install_crypto_provider();
        Ok(Self {
            store,
            clock,
            setup_code: Arc::new(SetupCode::random()?),
            password_slots: Arc::new(Semaphore::new(2)),
            sign_in_queue: Arc::new(Semaphore::new(SIGN_IN_QUEUE)),
            smtp_secret: SmtpSecret::new(private_folder.clone()),
            provider_key: ProviderKey::new(private_folder),
            one_secret_change: Arc::new(Semaphore::new(1)),
            eodhd: EodhdProvider::with_base_url(eodhd_address),
            stopped_day: Arc::default(),
            one_run: Arc::new(Semaphore::new(1)),
            run_place: Arc::default(),
            one_wait: updates::ONE_WAIT,
            stopping: Arc::new(watch::Sender::new(false)),
            unknown_zone: Arc::default(),
            pace: Arc::default(),
            recorded: Arc::default(),
            backups: None,
            one_backup: Arc::new(Semaphore::new(1)),
            last_run: Arc::default(),
            current_run: Arc::default(),
        })
    }

    pub fn with_backups(self, backups: Backups) -> Self {
        Self {
            backups: Some(backups),
            ..self
        }
    }

    /// EODHD at another address, with a pacer on another clock: for the tests.
    pub fn with_eodhd_at(self, address: &str, clock: Arc<dyn PaceClock>) -> Self {
        let pacer = Arc::new(Pacer::new(EODHD_PAUSE, clock));
        Self {
            eodhd: EodhdProvider::with_base_url(address).with_pacer(pacer),
            ..self
        }
    }

    /// A shorter wait for a run of one security: for the tests.
    pub fn with_one_wait(self, one_wait: std::time::Duration) -> Self {
        Self { one_wait, ..self }
    }

    pub async fn database_answers(&self) -> bool {
        self.store.answers().await
    }
}
