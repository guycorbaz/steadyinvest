//! The run that updates the facts from the provider: its phases, its log and the daily budget
//! (epic 4). A run works under the PostgreSQL role of the job, which cannot write a study (AD-7).

use crate::calls::{DEFAULT_DAILY_BUDGET, Meter, provider_day};
use crate::provider::without_key;
use crate::{Caller, Permission, Refusal, Services};
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use rust_decimal::Decimal;
use std::collections::BTreeSet;
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use steadyinvest_ingestion::{
    IngestionError, InterimPeriod, PeriodCheck, Provider, ProviderError, SessionClose, ToCheck,
    fetch_closes, fetch_company, fetch_rate_closes, fetch_splits, fetch_statements, subunit_major,
};
use steadyinvest_store::{
    JobStore, NewFact, NewInterim, OpenSplit, Profile, RATE_QUOTE, RunLine, RunOutcome,
    RunSecurity, StartedRun, StoreError, StoredRate,
};
use tokio::task::JoinHandle;
use uuid::Uuid;

/// The largest daily budget: far above what an account of EODHD allows.
pub const DAILY_BUDGET_MAX: i32 = 1_000_000;
/// The pause of a run between two EODHD requests while no administrator saved one, in seconds: a
/// run never sends a long train of requests at the pace of a member's fetch (E04-REQ-100; lead at
/// the owner's request, 2026-12-20, owner to confirm the default).
pub const DEFAULT_RUN_PAUSE: i32 = 5;
/// The bounds of the run pause that an administrator may save, in seconds.
pub const RUN_PAUSE_MIN: i32 = 1;
pub const RUN_PAUSE_MAX: i32 = 60;
/// The runs that the page shows (E04-REQ-20). The log keeps all of them.
pub const RUNS_SHOWN: i64 = 30;
/// A security without a stored close gets those of this many years (E04-REQ-06).
const FIRST_YEARS: i64 = 10;
/// How long a member's page waits for a run of one security: shorter than the 30 seconds the
/// server gives a request (`server::routes::REQUEST_WAIT`), like a member's fetch.
pub(crate) const ONE_WAIT: Duration = Duration::from_secs(25);
/// The task of a run: it gives the cause of a stop before the end, if any.
pub type RunTask = JoinHandle<Option<Cause>>;
/// So many answers 403 in a row say that the key, not a security, is refused, or on the split feeds
/// that the subscription leaves them out (epic Notes, 2026-12-20).
const REFUSED_IN_A_ROW: u32 = 3;

/// What started a run, and over which securities (E04-REQ-107).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKind {
    /// An administrator chose "Update now": every followed or studied security. The page calls it
    /// "all"; the stored code stays `manual`.
    Manual,
    /// An administrator ticked securities on the watchlist (E04-REQ-102).
    Selection,
    /// A member chose "Update" on a watchlist line, or "Refresh price" in a study (E04-REQ-103,
    /// 105).
    One,
    /// The update time of a day arrived (E04-REQ-36).
    Scheduled,
}

impl RunKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Selection => "selection",
            Self::One => "one",
            Self::Scheduled => "scheduled",
        }
    }
}

/// How a run of one security went, as the member's page says it (E04-REQ-106).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OneUpdate {
    /// Its split feed and its prices were read.
    Done,
    /// The code of the cause that kept it from being updated; `splits` when its split feed could
    /// not be read, so that no price was asked.
    Failed { splits: bool, cause: String },
    /// Still going when the server stopped waiting: the run goes on, and the log shows its end.
    Going,
}

/// Whether the run going covers the one security that a refused run of one asked for (lead,
/// 2026-12-21, after the review of PR #329). Only a run of one is told: a selection of several may
/// overlap the run going in part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Covers {
    /// The run going is of a selection or of one security, and that security is among them.
    Yes,
    /// The run going is of every followed or studied security: it covers this one unless the
    /// security was added after it read the split feeds, which gives it no price.
    Maybe,
    /// Nothing to say: another security, or the refused run was not of one security.
    No,
}

impl Covers {
    pub fn code(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::Maybe => "maybe",
            Self::No => "no",
        }
    }
}

/// The phases of a run (AD-12). Each commits its own results, security by security.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Splits,
    Prices,
    Rates,
    Statements,
}

impl Phase {
    /// The fixed order (E04-REQ-03): splits before the prices that they rescale, and the statements
    /// last, because a waiting split holds them.
    pub(crate) const ORDER: [Self; 4] = [Self::Splits, Self::Prices, Self::Rates, Self::Statements];

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Splits => "splits",
            Self::Prices => "prices",
            Self::Rates => "rates",
            Self::Statements => "statements",
        }
    }
}

/// Why a security was not updated, or why a run stopped. The page holds the words of each code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    NoKey,
    KeyRefused,
    /// The key is good, and the subscription does not cover this security (an answer 403).
    NotInPlan,
    /// Three split feeds in a row refused with an answer 403: the subscription covers no split
    /// feed, whatever the key (lead, 2026-12-20). An answer 401 stays `KeyRefused`.
    SplitsNotInPlan,
    /// Three rates in a row refused with an answer 403: the subscription covers no exchange rate.
    /// It ends the rates phase only; the key still serves prices and statements.
    RatesNotInPlan,
    /// Three statements in a row refused with an answer 403: the subscription covers no
    /// fundamentals. It ends the statements phase only.
    StatementsNotInPlan,
    UnknownTicker,
    LimitReached,
    BudgetReached,
    Network,
    /// EODHD answered with a failure of its own servers (a status 500 or above), or with a status
    /// that this side does not follow (a redirect).
    ProviderError,
    /// EODHD refused the request with another status without a meaning here (a 4xx).
    ProviderRefused,
    UnreadableAnswer,
    /// The provider knows the ticker and gives no close.
    NoClose,
    /// A venue that quotes in hundredths, for a security that no fetch described: its closes could
    /// be stored 100 times too high (AD-11).
    NoUnit,
    /// The server or its database failed; the log gives the reason.
    Server,
    ServerStopped,
}

impl Cause {
    pub const ALL: [Self; 17] = [
        Self::NoKey,
        Self::KeyRefused,
        Self::NotInPlan,
        Self::SplitsNotInPlan,
        Self::RatesNotInPlan,
        Self::StatementsNotInPlan,
        Self::UnknownTicker,
        Self::LimitReached,
        Self::BudgetReached,
        Self::Network,
        Self::ProviderError,
        Self::ProviderRefused,
        Self::UnreadableAnswer,
        Self::NoClose,
        Self::NoUnit,
        Self::Server,
        Self::ServerStopped,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::NoKey => "no_key",
            Self::KeyRefused => "key_refused",
            Self::NotInPlan => "not_in_plan",
            Self::SplitsNotInPlan => "splits_not_in_plan",
            Self::RatesNotInPlan => "rates_not_in_plan",
            Self::StatementsNotInPlan => "statements_not_in_plan",
            Self::UnknownTicker => "unknown_ticker",
            Self::LimitReached => "limit_reached",
            Self::BudgetReached => "budget_reached",
            Self::Network => "network",
            Self::ProviderError => "provider_error",
            Self::ProviderRefused => "provider_refused",
            Self::UnreadableAnswer => "unreadable_answer",
            Self::NoClose => "no_close",
            Self::NoUnit => "no_unit",
            Self::Server => "server",
            Self::ServerStopped => "server_stopped",
        }
    }

    /// Whether the next security would meet the same cause: the run stops.
    fn stops_the_run(self) -> bool {
        match self {
            Self::NoKey
            | Self::KeyRefused
            | Self::SplitsNotInPlan
            | Self::LimitReached
            | Self::BudgetReached
            | Self::Server
            | Self::ServerStopped => true,
            Self::NotInPlan
            | Self::RatesNotInPlan
            | Self::StatementsNotInPlan
            | Self::UnknownTicker
            | Self::Network
            | Self::ProviderError
            | Self::ProviderRefused
            | Self::UnreadableAnswer
            | Self::NoClose
            | Self::NoUnit => false,
        }
    }

    /// Whether the cause is an answer of EODHD about the security itself: a run that stopped
    /// before it, an EODHD that did not answer or a failure of this side say nothing of the ticker
    /// (E04-REQ-47).
    fn answers_for_the_ticker(self) -> bool {
        match self {
            Self::UnknownTicker
            | Self::NotInPlan
            | Self::ProviderError
            | Self::ProviderRefused
            | Self::UnreadableAnswer
            | Self::NoClose => true,
            Self::NoKey
            | Self::KeyRefused
            | Self::SplitsNotInPlan
            | Self::RatesNotInPlan
            | Self::StatementsNotInPlan
            | Self::LimitReached
            | Self::BudgetReached
            | Self::Network
            | Self::NoUnit
            | Self::Server
            | Self::ServerStopped => false,
        }
    }

    /// Whether a failed statements request still counts as their weekly reading (E04-REQ-61): a
    /// lasting answer about the ticker (unknown, not in the plan, another 4xx refusal, unreadable,
    /// no data) costs its 11 calls once a week. A failure of EODHD's own servers (`provider_error`,
    /// a status 500 or above) says nothing lasting: the statements are asked again at the next
    /// run, as after a network failure (reviews of PR #333, B10, and #334, point 5).
    fn answers_for_the_statements(self) -> bool {
        self.answers_for_the_ticker() && self != Self::ProviderError
    }

    fn of(error: &IngestionError) -> Self {
        let IngestionError::Provider(error) = error else {
            return Self::UnreadableAnswer;
        };
        match error.root_cause() {
            ProviderError::InvalidOrAbsentKey => Self::KeyRefused,
            ProviderError::Forbidden { .. } => Self::NotInPlan,
            ProviderError::Quota { .. } => Self::LimitReached,
            ProviderError::Budget => Self::BudgetReached,
            ProviderError::TickerNotFound { .. } => Self::UnknownTicker,
            ProviderError::Network { .. } | ProviderError::TimedOut => Self::Network,
            // A refusal of the request (4xx) is lasting; a failure of its servers (5xx), or an
            // answer this side does not follow (a redirect), is not.
            ProviderError::Status { status } if (400..500).contains(status) => {
                Self::ProviderRefused
            }
            ProviderError::Status { .. } => Self::ProviderError,
            ProviderError::NotCounted { .. } => Self::Server,
            ProviderError::Parse { .. }
            | ProviderError::Unsupported { .. }
            | ProviderError::SplitHistory { .. } => Self::UnreadableAnswer,
        }
    }
}

/// So many runs in a row in which EODHD did not know a ticker mark it "not found" (E04-REQ-47).
pub const NOT_FOUND_RUNS: usize = 7;

/// Why the last update of a security failed (E04-REQ-41).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateFailure {
    /// The code of the cause, as in the run log.
    pub cause: String,
    /// The split feed failed, so that no price was asked.
    pub splits: bool,
}

/// How the last updates of a security went, as the watchlist and the study say it (E04-REQ-42,
/// 43, 49). Computed from the run log, never written on the security.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LastUpdate {
    /// The last run that reached it failed for it; none when it went through, or when no run
    /// reached it since its latest fetch by a member.
    pub failed: Option<UpdateFailure>,
    /// Marked "not found" since the start of the first of the runs in a row that did not know it.
    pub not_found_since: Option<Timestamp>,
}

/// PURE (E04-REQ-41, 47): the last update of a security from its recent runs, newest first.
///
/// A run counts when it recorded a cause for it or read its prices: one cut with its server, after
/// the split feed and before the prices, says nothing. The first cause in the order of the phases
/// is the cause of the run: the split feed comes first, and without it no price is asked.
///
/// "Not found" counts the runs whose cause is an answer of EODHD about this ticker: "unknown
/// ticker" adds one, any other answer, or an update, ends the row. A run that stopped before the
/// security (no key, key refused, limits, budget), or that EODHD did not answer (network), or that
/// failed on this side, neither adds nor ends it.
pub(crate) fn last_update(runs: &[RunOutcome]) -> LastUpdate {
    let counted: Vec<(Timestamp, Option<UpdateFailure>)> = runs
        .iter()
        .filter_map(|run| {
            let found = [Phase::Splits, Phase::Prices].iter().find_map(|phase| {
                let (_, cause) = run.results.iter().find(|r| r.0 == phase.code())?;
                let cause = cause.clone()?;
                let splits = *phase == Phase::Splits;
                Some(UpdateFailure { cause, splits })
            });
            match found {
                Some(failure) => Some((run.started_at, Some(failure))),
                None => run
                    .results
                    .iter()
                    .any(|r| r.0 == Phase::Prices.code())
                    .then_some((run.started_at, None)),
            }
        })
        .collect();
    let failed = counted.first().and_then(|(_, failure)| failure.clone());
    let (mut row, mut since) = (0, None);
    for (at, failure) in &counted {
        let Some(failure) = failure else { break };
        match Cause::ALL.iter().find(|c| c.code() == failure.cause) {
            Some(Cause::UnknownTicker) => {
                row += 1;
                since = Some(*at);
            }
            Some(cause) if !cause.answers_for_the_ticker() => {}
            _ => break,
        }
    }
    LastUpdate {
        failed,
        not_found_since: since.filter(|_| row >= NOT_FOUND_RUNS),
    }
}

/// The first and the last session that one answer brought: those after the latest session stored
/// before it, all of them when none was (E04-REQ-60).
type Brought = Option<(Date, Date)>;

/// PURE: the sessions of an answer, oldest first, that come after `stored` (E04-REQ-57, 60).
fn brought(closes: &[SessionClose], stored: Option<Date>) -> Brought {
    let mut new = closes
        .iter()
        .map(|c| c.session)
        .filter(|s| stored.is_none_or(|stored| *s > stored));
    let first = new.next()?;
    Some((first, new.next_back().unwrap_or(first)))
}

/// PURE: the currencies whose rate to CHF a run asks for, from the quote and statement currencies
/// of its securities (E04-REQ-53). A code in hundredths gives its main currency (GBX, GBp: GBP;
/// ZAc: ZAR; ILA: ILS), CHF is left out, and a code that is not three capital letters is no
/// currency that EODHD could quote.
pub(crate) fn currencies_in_use<'a>(codes: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let currencies: BTreeSet<String> = codes
        .into_iter()
        .map(|code| subunit_major(code).unwrap_or(code.trim()))
        .filter(|code| code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()))
        .filter(|code| *code != RATE_QUOTE)
        .map(str::to_string)
        .collect();
    currencies.into_iter().collect()
}

/// So many days after their last fetch, the statements of a security are fetched again
/// (E04-REQ-61; epic Notes, owner to confirm).
pub const STATEMENTS_EVERY_DAYS: i32 = 7;

/// PURE (E04-REQ-61): whether the statements of a security are due, from the moment of their last
/// fetch, in days of the installation's zone: 7 days or more after it, or never fetched.
pub(crate) fn statements_due(last: Option<Timestamp>, now: Timestamp, days: &crate::Days) -> bool {
    last.is_none_or(|last| {
        let since = days.of(now) - days.of(last);
        since.get_days() >= STATEMENTS_EVERY_DAYS
    })
}

/// Why the statements of a security were not stored: the database, or the answer.
enum NotStored {
    Database(StoreError),
    Cause(Cause),
}

impl From<StoreError> for NotStored {
    fn from(e: StoreError) -> Self {
        Self::Database(e)
    }
}

/// An interim period as the store keeps it, with the code of its check (AD-4).
fn interim(period: &InterimPeriod) -> NewInterim {
    let measure = match period.check {
        PeriodCheck::Confirmed => "confirmed",
        PeriodCheck::SameRhythm => "same_rhythm",
        PeriodCheck::ToCheck(ToCheck::DoesNotAddUp) => "does_not_add_up",
        PeriodCheck::ToCheck(ToCheck::UnknownRhythm) => "unknown_rhythm",
        PeriodCheck::ToCheck(ToCheck::OtherCurrency) => "other_currency",
        PeriodCheck::ToCheck(ToCheck::LooksCumulative) => "looks_cumulative",
    };
    NewInterim {
        start: period.start,
        end: period.end,
        months: i32::try_from(period.months).unwrap_or(i32::MAX),
        sales: period.sales,
        net_profit: period.net_profit,
        shares: period.shares,
        currency: period.currency.clone(),
        measure: measure.to_string(),
        fiscal_year: period.fiscal_year,
    }
}

/// A currency in use and its latest stored rate to CHF, if any (E04-REQ-54).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLine {
    pub currency: String,
    /// None while no run stored a rate of it: absent, never zero.
    pub latest: Option<StoredRate>,
}

/// What the "Data provider" page shows of the updates (E04-REQ-20).
#[derive(Debug, Clone)]
pub struct UpdateState {
    pub budget: i32,
    /// The pause of a run between two requests, in seconds (E04-REQ-100).
    pub run_pause: i32,
    /// The securities of the next run: with the pause, the length of a run (E04-REQ-101).
    pub securities: usize,
    /// The currencies in use, each with its latest rate (E04-REQ-54); one request each in a run.
    pub rates: Vec<RateLine>,
    /// The statements are fetched at every run, not once a week (E04-REQ-62).
    pub statements_daily: bool,
    /// The calls of this provider day, of runs and members together.
    pub calls_today: i64,
    /// The provider said today that the limit of the account is reached.
    pub limit_reached: bool,
    pub running: bool,
    /// The latest first.
    pub runs: Vec<RunLine>,
    /// Of every followed or studied security (E04-REQ-29).
    pub open_splits: Vec<OpenSplit>,
}

/// What a run does in each phase: the real work, or a stub in a test.
pub(crate) trait Phases: Sync {
    fn work(&self, phase: Phase) -> impl Future<Output = Result<(), Cause>> + Send;
}

/// One phase after the other. A cause that stops the run leaves the later phases out.
async fn in_order(phases: &impl Phases) -> Result<(), Cause> {
    for phase in Phase::ORDER {
        phases.work(phase).await?;
    }
    Ok(())
}

/// Whether the ticker of `symbol` is marked "not found" (E04-REQ-47).
fn not_found(outcomes: &HashMap<String, Vec<RunOutcome>>, symbol: &str) -> bool {
    outcomes
        .get(symbol)
        .is_some_and(|runs| last_update(runs).not_found_since.is_some())
}

/// A failure of this server: the log has the detail, the run log the code.
fn own_failure(run: Uuid) -> impl Fn(StoreError) -> Cause {
    move |e| {
        tracing::error!(%run, error = %e, "the database refuses the work of a run");
        Cause::Server
    }
}

/// The run of this server, and the ends that its database refused.
#[derive(Default)]
pub(crate) struct RunPlace {
    pub(crate) going: Option<Uuid>,
    /// The kind of the run going and its securities (`None`: every followed or studied one), for
    /// the refusal of another run.
    going_what: Option<(RunKind, Option<HashSet<Uuid>>)>,
    unwritten: Vec<End>,
}

struct End {
    run: Uuid,
    /// None: the run did all its work.
    stop: Option<Cause>,
    at: Timestamp,
}

/// A run at work.
struct Work {
    run: Uuid,
    /// The securities of a selection or of one security; `None` for every followed or studied one.
    only: Option<HashSet<Uuid>>,
    job: JobStore,
    /// In the one line of the server, counting for this run.
    provider: Provider,
    key: Result<String, Cause>,
    services: Services,
    /// The securities that this run described (E07-REQ-58): their statements came with the
    /// description, and are not asked a second time.
    described: Mutex<HashSet<Uuid>>,
}

impl Phases for Work {
    async fn work(&self, phase: Phase) -> Result<(), Cause> {
        match phase {
            Phase::Splits => {
                let done = self.each_security(phase).await;
                if let Err(cause) = done {
                    self.leave(Phase::Prices, cause).await;
                }
                done
            }
            Phase::Prices => self.each_security(phase).await,
            Phase::Rates => self.each_rate().await,
            Phase::Statements => self.each_security(phase).await,
        }
    }
}

impl Work {
    /// What a phase does for one security, and the sessions it brought.
    async fn update(&self, phase: Phase, security: &RunSecurity) -> Result<Brought, Cause> {
        match phase {
            Phase::Splits => self.store_splits(security).await.map(|()| None),
            Phase::Prices => self.store_closes(security).await,
            Phase::Statements if self.was_described(security) => Ok(None),
            Phase::Statements => self.store_statements(security).await.map(|()| None),
            Phase::Rates => Ok(None),
        }
    }

    /// The securities of a phase. A price or a statement may be on the shares of a new split: it is
    /// asked only once this run has read the split feed of its security, and the cause of that feed
    /// speaks for those left out. The statements phase leaves out the suspended ones too
    /// (E04-REQ-27), those that no fetch described, and those whose statements are not due
    /// (E04-REQ-61, 62).
    async fn securities_of(&self, phase: Phase) -> Result<Vec<RunSecurity>, Cause> {
        let failure = own_failure(self.run);
        let mut securities = self.job.securities_to_update().await.map_err(&failure)?;
        match &self.only {
            Some(only) => securities.retain(|s| only.contains(&s.id)),
            // A ticker that EODHD did not know on the last runs is asked no more by the runs of
            // all, until a member fetches it; one that a member updates or selects is asked
            // (E04-REQ-46 to 48).
            None => {
                let outcomes = self.job.recent_outcomes().await.map_err(&failure)?;
                securities.retain(|s| !not_found(&outcomes, &s.symbol));
            }
        }
        if matches!(phase, Phase::Prices | Phase::Statements) {
            let read = Phase::Splits.code();
            let read = self
                .job
                .securities_done(self.run, read)
                .await
                .map_err(&failure)?;
            securities.retain(|s| read.contains(&s.id));
        }
        if phase == Phase::Statements {
            let now = self.services.clock.now();
            let held = self.job.securities_held(now).await.map_err(&failure)?;
            securities.retain(|s| !held.contains(&s.id));
            // A security that no fetch described has its figures typed by hand: the run writes no
            // profile, and its statements stay with the members.
            securities.retain(|s| s.fetched);
            if !self.job.statements_daily().await.map_err(&failure)? {
                let answered: Vec<&str> = Cause::ALL
                    .into_iter()
                    .filter(|c| c.answers_for_the_statements())
                    .map(Cause::code)
                    .collect();
                let fetched = self
                    .job
                    .statements_fetched(&answered)
                    .await
                    .map_err(&failure)?;
                let days = self.services.days().await.map_err(|e| {
                    tracing::error!(run = %self.run, error = %e, "the days of a run cannot be read");
                    Cause::Server
                })?;
                securities.retain(|s| statements_due(fetched.get(&s.id).copied(), now, &days));
            }
        }
        Ok(securities)
    }

    /// The run stops before this phase: each security that it would have served bears the cause, so
    /// that none passes for updated. A server that stops or fails leaves them without a result.
    async fn leave(&self, phase: Phase, cause: Cause) {
        if matches!(cause, Cause::Server | Cause::ServerStopped) {
            return;
        }
        let Ok(securities) = self.securities_of(phase).await else {
            return;
        };
        let now = self.services.clock.now();
        for security in securities {
            let (code, why) = (phase.code(), Some(cause.code()));
            let recorded = self
                .job
                .record_result(self.run, code, security.id, why, now);
            if let Err(e) = recorded.await {
                own_failure(self.run)(e);
                return;
            }
        }
    }

    /// Do the phase for each security, and record its result before the next one. Once a cause stops
    /// the run, the securities left get that cause. A server that stops, or a database that fails, leaves
    /// them without a result: the cause is then that of the run alone. Three statements refused in a
    /// row as outside the subscription end that phase alone: the securities left bear
    /// `statements_not_in_plan`, and the run goes on.
    async fn each_security(&self, phase: Phase) -> Result<(), Cause> {
        let failure = own_failure(self.run);
        let securities = self.securities_of(phase).await?;
        let mut refused = 0;
        // Without a key, no security is worth a start, and a run of none says so too.
        let mut done = self.key.as_ref().map(|_| ()).map_err(|cause| *cause);
        let mut phase_ended = None;
        for security in &securities {
            let result = match (done, phase_ended) {
                (Err(cause), _) | (Ok(()), Some(cause)) => Err(cause),
                (Ok(()), None) => self.update(phase, security).await,
            };
            let (brought, cause) = match result {
                Ok(brought) => (brought, None),
                Err(cause) => (None, Some(cause)),
            };
            let now = self.services.clock.now();
            self.job
                .record_result_with(
                    self.run,
                    phase.code(),
                    security.id,
                    cause.map(Cause::code),
                    brought,
                    now,
                )
                .await
                .map_err(&failure)?;
            refused = match cause {
                Some(Cause::NotInPlan) => refused + 1,
                // EODHD did not answer, which says nothing of the key.
                Some(Cause::NoUnit | Cause::Network) => refused,
                _ => 0,
            };
            if let Some(cause) = cause.filter(|c| c.stops_the_run()) {
                done = Err(cause);
            } else if refused == REFUSED_IN_A_ROW {
                // On the split feeds, the subscription leaves them out; on prices, the key is
                // refused (lead, 2026-12-20); on statements, the subscription leaves the
                // fundamentals out, and the prices stay.
                match phase {
                    Phase::Splits => done = Err(Cause::SplitsNotInPlan),
                    Phase::Statements => phase_ended = Some(Cause::StatementsNotInPlan),
                    Phase::Prices | Phase::Rates => done = Err(Cause::KeyRefused),
                }
            }
        }
        done
    }

    fn was_described(&self, security: &RunSecurity) -> bool {
        let described = self
            .described
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        described.contains(&security.id)
    }

    /// Read the split feed of one security with one request, and record its new entries
    /// (E04-REQ-22 to 25). A security that neither a fetch nor a study described is described
    /// first, and its feed comes with it (E07-REQ-58).
    async fn store_splits(&self, security: &RunSecurity) -> Result<(), Cause> {
        if security.quote_currency.is_none() {
            return self.describe(security).await;
        }
        let key = self.key.as_ref().map_err(|cause| *cause)?;
        let symbol = &security.symbol;
        let feed = fetch_splits(&self.provider, symbol, Some(key))
            .await
            .map_err(|e| self.not_updated(symbol, key, &e))?;
        let feed = crate::splits::to_store(&feed);
        let now = self.services.clock.now();
        self.job
            .record_splits(self.run, symbol, &feed, self.provider.tag(), now)
            .await
            .map_err(own_failure(self.run))?;
        Ok(())
    }

    /// Describe a followed security that no fetch described, such as an accepted candidate, with
    /// the requests of "Fetch the company": fundamentals, daily prices and split feed, 12 calls in
    /// the paced line and the budget of the run (E07-REQ-58). The job stores the feed, the profile,
    /// the yearly facts and the interim periods; no price: the prices phase stores the closes as
    /// traded. A symbol that EODHD does not know gets `unknown_ticker` (E07-REQ-85).
    async fn describe(&self, security: &RunSecurity) -> Result<(), Cause> {
        let key = self.key.as_ref().map_err(|cause| *cause)?;
        let symbol = &security.symbol;
        let company = fetch_company(&self.provider, symbol, Some(key))
            .await
            .map_err(|e| self.not_updated(symbol, key, &e))?;
        let feed = crate::splits::to_store(company.splits());
        let now = self.services.clock.now();
        let today = provider_day(now);
        let figures = |accepted: &[steadyinvest_store::FeedSplit]| {
            let fetched = company
                .canonical(&crate::splits::from_store(accepted), today)
                .map_err(|e| NotStored::Cause(self.not_updated(symbol, key, &e)))?;
            let profile = Profile {
                name: fetched.company.name.clone(),
                exchange: fetched.company.exchange.clone(),
                quote_currency: fetched.native_currency.clone(),
                statement_currency: fetched.statement_currency.clone(),
                provider: fetched.provider.to_string(),
                listing_subunit: fetched.listing_subunit.clone(),
            };
            let facts = crate::provider::facts(&fetched)
                .into_iter()
                .filter(|f| f.kind != "price")
                .collect();
            let interims = fetched.interim.iter().map(interim).collect();
            Ok::<_, NotStored>((profile, facts, interims))
        };
        let tag = company.provider();
        match self
            .job
            .record_description(self.run, symbol, &feed, tag, now, figures)
            .await
        {
            Ok(true) => {
                let mut described = self
                    .described
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                described.insert(security.id);
                Ok(())
            }
            // Gone between the list and now: only a failure of this side does that.
            Ok(false) => Err(Cause::Server),
            Err(NotStored::Database(e)) => Err(own_failure(self.run)(e)),
            Err(NotStored::Cause(cause)) => Err(cause),
        }
    }

    /// The cause of a failed request, after its details went to the log without the key.
    fn not_updated(&self, symbol: &str, key: &str, error: &IngestionError) -> Cause {
        let cause = Cause::of(error);
        tracing::warn!(
            run = %self.run,
            ticker = symbol,
            cause = cause.code(),
            error = without_key(&error.to_string(), key),
            "a security is not updated"
        );
        cause
    }

    /// Fetch the closes of one security with one request, never sent again in this run
    /// (E04-REQ-09), and store them as traded, oldest first (E04-REQ-04 to 06, 57, 58).
    async fn store_closes(&self, security: &RunSecurity) -> Result<Brought, Cause> {
        let key = self.key.as_ref().map_err(|cause| *cause)?;
        let symbol = &security.symbol;
        // Described by the splits phase of this run, which the list of this phase read again.
        let Some(quote_currency) = security.quote_currency.clone() else {
            return Err(Cause::Server);
        };
        let subunit = security.listing_subunit.as_deref();
        if !security.fetched && steadyinvest_ingestion::ticker::hundredths_venue(symbol) {
            return Err(Cause::NoUnit);
        }
        let today = provider_day(self.services.clock.now());
        let stored = security.since.as_deref();
        let since = stored.and_then(|s| Date::strptime("%Y-%m-%d", s).ok());
        let from = since.unwrap_or_else(|| today.saturating_sub(FIRST_YEARS.years()));
        let closes = fetch_closes(&self.provider, symbol, Some(key), subunit, from)
            .await
            .map_err(|e| self.not_updated(symbol, key, &e))?;
        if closes.is_empty() {
            return Err(Cause::NoClose);
        }
        // The sessions that a member's fetch stored before this run are not brought by it.
        let latest = security.latest.as_deref();
        let latest = latest.and_then(|s| Date::strptime("%Y-%m-%d", s).ok());
        let brought = brought(&closes, latest);
        let facts: Vec<NewFact> = closes
            .into_iter()
            .map(|c| NewFact {
                kind: "price".to_string(),
                period: c.session.to_string(),
                value: c.close,
                currency: quote_currency.clone(),
            })
            .collect();
        let now = self.services.clock.now();
        self.job
            .record_facts(self.run, symbol, &facts, self.provider.tag(), now)
            .await
            .map_err(own_failure(self.run))?;
        Ok(brought)
    }

    /// Fetch the statements of one security, fundamentals then daily prices, never sent again in
    /// this run, and store each yearly figure and interim period that changed as a revision
    /// (E04-REQ-61, 63, 64). The yearly highs and lows are rebased only by the splits stored as
    /// history or confirmed (E04-REQ-26). No price is stored here: the prices phase stores the
    /// closes as traded. Trailing EPS follows the market (E03-REQ-26).
    async fn store_statements(&self, security: &RunSecurity) -> Result<(), Cause> {
        let key = self.key.as_ref().map_err(|cause| *cause)?;
        let symbol = &security.symbol;
        let company = fetch_statements(&self.provider, symbol, Some(key))
            .await
            .map_err(|e| self.not_updated(symbol, key, &e))?;
        let now = self.services.clock.now();
        // The splits count from their date in universal time, as in a member's fetch.
        let today = provider_day(now);
        let figures = |accepted: &[steadyinvest_store::FeedSplit]| {
            let fetched = company
                .canonical(&crate::splits::from_store(accepted), today)
                .map_err(|e| NotStored::Cause(self.not_updated(symbol, key, &e)))?;
            let facts = crate::provider::facts(&fetched)
                .into_iter()
                .filter(|f| f.kind != "price")
                .collect();
            let interims = fetched.interim.iter().map(interim).collect();
            Ok::<_, NotStored>((facts, interims))
        };
        let tag = company.provider();
        match self
            .job
            .record_statements(self.run, symbol, tag, now, figures)
            .await
        {
            Ok(_) => Ok(()),
            Err(NotStored::Database(e)) => Err(own_failure(self.run)(e)),
            Err(NotStored::Cause(cause)) => Err(cause),
        }
    }

    /// The currencies of this run: those of every followed or studied security, or of its
    /// selection (E04-REQ-53), and those of the bank accounts, whatever the run (E05-REQ-41). A
    /// security marked "not found" is still followed: its currencies count.
    async fn currencies(&self) -> Result<Vec<String>, StoreError> {
        let codes = self.job.currencies_of_securities().await?;
        let accounts = self.job.currencies_of_bank_accounts().await?;
        let only = self.only.as_ref();
        let codes = codes
            .iter()
            .filter(|(id, _)| only.is_none_or(|only| only.contains(id)))
            .map(|(_, code)| code.as_str())
            .chain(accounts.iter().map(String::as_str));
        Ok(currencies_in_use(codes))
    }

    /// The rates phase (E04-REQ-52, 55): one request for each currency in use, from its latest
    /// stored session, under every rule of the run. A failed rate keeps the last one stored and
    /// records its cause; a cause that stops the run gives its cause to the currencies left. Three
    /// rates refused in a row as outside the subscription end this phase alone: the currencies
    /// left bear `rates_not_in_plan`, and the run goes on to the statements.
    async fn each_rate(&self) -> Result<(), Cause> {
        let failure = own_failure(self.run);
        let currencies = self.currencies().await.map_err(&failure)?;
        let stored: HashMap<String, Date> = self
            .job
            .latest_rates()
            .await
            .map_err(&failure)?
            .into_iter()
            .map(|r| (r.currency, r.session))
            .collect();
        let mut refused = 0;
        let mut done = self.key.as_ref().map(|_| ()).map_err(|cause| *cause);
        let mut phase_ended = None;
        for currency in &currencies {
            let result = match (done, phase_ended) {
                (Err(cause), _) | (Ok(()), Some(cause)) => Err(cause),
                (Ok(()), None) => {
                    self.store_rates(currency, stored.get(currency).copied())
                        .await
                }
            };
            let (brought, cause) = match result {
                Ok(brought) => (brought, None),
                Err(cause) => (None, Some(cause)),
            };
            let now = self.services.clock.now();
            self.job
                .record_rate_result(self.run, currency, cause.map(Cause::code), brought, now)
                .await
                .map_err(&failure)?;
            refused = match cause {
                Some(Cause::NotInPlan) => refused + 1,
                Some(Cause::Network) => refused,
                _ => 0,
            };
            if let Some(cause) = cause.filter(|c| c.stops_the_run()) {
                done = Err(cause);
            } else if refused == REFUSED_IN_A_ROW {
                phase_ended = Some(Cause::RatesNotInPlan);
            }
        }
        done
    }

    /// Fetch the closing rates to CHF of one currency with one request, from its latest stored
    /// session or 10 years back, and store them oldest first (E04-REQ-52, 57, 58).
    async fn store_rates(&self, currency: &str, stored: Option<Date>) -> Result<Brought, Cause> {
        let key = self.key.as_ref().map_err(|cause| *cause)?;
        let today = provider_day(self.services.clock.now());
        let from = stored.unwrap_or_else(|| today.saturating_sub(FIRST_YEARS.years()));
        let closes = fetch_rate_closes(&self.provider, currency, Some(key), from)
            .await
            .map_err(|e| {
                let cause = Cause::of(&e);
                tracing::warn!(
                    run = %self.run,
                    currency,
                    cause = cause.code(),
                    error = without_key(&e.to_string(), key),
                    "a rate to CHF is not updated"
                );
                cause
            })?;
        if closes.is_empty() {
            return Err(Cause::NoClose);
        }
        let brought = brought(&closes, stored);
        let rates: Vec<(Date, Decimal)> = closes.iter().map(|c| (c.session, c.close)).collect();
        let now = self.services.clock.now();
        self.job
            .record_rates(self.run, currency, &rates, self.provider.tag(), now)
            .await
            .map_err(own_failure(self.run))?;
        Ok(brought)
    }
}

impl Services {
    /// The provider for the requests of members, counted for nobody's run.
    pub(crate) fn provider_for_members(&self) -> Provider {
        let meter = Meter::of_members(
            self.store.clone(),
            self.clock.clone(),
            self.stopped_day.clone(),
        );
        Provider::Eodhd(self.eodhd.clone().with_meter(Arc::new(meter)))
    }

    /// The same line, counting for a run under the role of the job.
    fn provider_for_run(&self, run: Uuid, pause: Duration) -> Provider {
        let meter = Meter::of_run(
            self.store.job().clone(),
            run,
            self.clock.clone(),
            self.stopped_day.clone(),
            pause,
        );
        Provider::Eodhd(self.eodhd.clone().with_meter(Arc::new(meter)))
    }

    pub async fn update_state(&self, caller: &Caller) -> Result<UpdateState, Refusal> {
        caller.allowed(Permission::ManageProvider)?;
        let day = provider_day(self.clock.now());
        let calls = self.store.day_of_calls(day, DEFAULT_DAILY_BUDGET).await?;
        // Held while the log is read: no run starts or ends between the two.
        let mut place = self.run_place.lock().await;
        self.write_ends(&mut place).await;
        let mut runs = self.store.last_runs(RUNS_SHOWN).await?;
        for run in runs.iter_mut().filter(|r| r.ended_at.is_none()) {
            if place.going == Some(run.id) {
                continue;
            }
            // Without an end, it was cut with its server, unless this one still holds the end.
            let stop = match place.unwritten.iter().find(|e| e.run == run.id) {
                Some(end) => {
                    run.ended_at = Some(end.at);
                    end.stop
                }
                None => Some(Cause::ServerStopped),
            };
            run.stop = stop.map(|cause| cause.code().to_string());
        }
        let running = place.going.is_some();
        drop(place);
        Ok(UpdateState {
            budget: calls.budget,
            calls_today: calls.used,
            limit_reached: calls.stopped,
            running,
            runs,
            open_splits: self.store.open_splits(None, self.clock.now()).await?,
            run_pause: self.run_pause().await?,
            securities: self.securities_of_all().await?,
            rates: self.rates_in_use().await?,
            statements_daily: self.store.statements_daily().await?,
        })
    }

    /// Each currency in use with its latest stored rate (E04-REQ-53, 54), those of the bank
    /// accounts included (E05-REQ-41).
    async fn rates_in_use(&self) -> Result<Vec<RateLine>, Refusal> {
        let codes = self.store.job().currencies_of_securities().await?;
        let accounts = self.store.job().currencies_of_bank_accounts().await?;
        let mut stored = self.store.latest_rates().await?;
        let currencies = currencies_in_use(
            codes
                .iter()
                .map(|(_, code)| code.as_str())
                .chain(accounts.iter().map(String::as_str)),
        );
        Ok(currencies
            .into_iter()
            .map(|currency| {
                let found = stored.iter().position(|r| r.currency == currency);
                RateLine {
                    latest: found.map(|i| stored.swap_remove(i)),
                    currency,
                }
            })
            .collect())
    }

    /// How many securities a run of all serves: the followed or studied ones, but those marked
    /// "not found" (E04-REQ-47, 101).
    async fn securities_of_all(&self) -> Result<usize, Refusal> {
        let job = self.store.job();
        let outcomes = job.recent_outcomes().await?;
        let securities = job.securities_to_update().await?;
        Ok(securities
            .iter()
            .filter(|s| !not_found(&outcomes, &s.symbol))
            .count())
    }

    /// The last update of each security, by symbol (E04-REQ-42, 49).
    pub async fn last_updates(
        &self,
        caller: &Caller,
    ) -> Result<HashMap<String, LastUpdate>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        let outcomes = self.store.recent_outcomes(None).await?;
        Ok(outcomes
            .into_iter()
            .map(|(symbol, runs)| (symbol, last_update(&runs)))
            .collect())
    }

    /// The last update of one security.
    pub(crate) async fn last_update_of(&self, symbol: &str) -> Result<LastUpdate, Refusal> {
        let outcomes = self.store.recent_outcomes(Some(symbol)).await?;
        Ok(outcomes
            .get(symbol)
            .map(|runs| last_update(runs))
            .unwrap_or_default())
    }

    /// The pause of a run, in seconds: the saved one, else the default.
    async fn run_pause(&self) -> Result<i32, Refusal> {
        Ok(self.store.run_pause().await?.unwrap_or(DEFAULT_RUN_PAUSE))
    }

    /// The pause applies from the next run on (E04-REQ-100); a member's fetch keeps the pause of
    /// the line.
    pub async fn save_run_pause(&self, caller: &Caller, seconds: i64) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::ManageProvider)?.id;
        let (min, max) = (RUN_PAUSE_MIN, RUN_PAUSE_MAX);
        let seconds = i32::try_from(seconds)
            .ok()
            .filter(|s| (min..=max).contains(s))
            .ok_or(Refusal::InvalidRunPause { min, max })?;
        let now = self.clock.now();
        Ok(self.store.save_run_pause(seconds, member, now).await?)
    }

    /// Daily statements, or once a week (E04-REQ-62); it applies from the next run on.
    pub async fn save_statement_frequency(
        &self,
        caller: &Caller,
        daily: bool,
    ) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::ManageProvider)?.id;
        let now = self.clock.now();
        Ok(self
            .store
            .save_statement_frequency(daily, member, now)
            .await?)
    }

    /// The budget applies from the next request on (E04-REQ-11).
    pub async fn save_daily_budget(&self, caller: &Caller, calls: i64) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::ManageProvider)?.id;
        let max = DAILY_BUDGET_MAX;
        let calls = i32::try_from(calls)
            .ok()
            .filter(|c| (1..=max).contains(c))
            .ok_or(Refusal::InvalidBudget { max })?;
        let now = self.clock.now();
        Ok(self.store.save_daily_budget(calls, member, now).await?)
    }

    /// "Update now" (E04-REQ-01): start a run and give its identifier at once. The run goes on when
    /// the administrator closes the page, and `update_state` shows it under that identifier.
    pub async fn start_update(&self, caller: &Caller) -> Result<(Uuid, RunTask), Refusal> {
        let member = caller.allowed(Permission::ManageProvider)?.id;
        self.refuse_spent_budget().await?;
        self.start_run(RunKind::Manual, Some(member), None, None)
            .await
    }

    /// "Update the selection" (E04-REQ-102): a run over the securities that an administrator ticked
    /// on the watchlist, and no other. Each must be followed or studied (E04-REQ-109).
    pub async fn update_selection(
        &self,
        caller: &Caller,
        tickers: &[String],
    ) -> Result<(Uuid, RunTask), Refusal> {
        let member = caller.allowed(Permission::ManageProvider)?.id;
        let only = self.securities_named(tickers).await?;
        self.refuse_spent_budget().await?;
        let kind = RunKind::Selection;
        self.start_run(kind, Some(member), None, Some(only)).await
    }

    /// "Update" on a watchlist line (E04-REQ-103): a run of that security alone, awaited up to the
    /// wait of a request (E04-REQ-106).
    pub async fn update_one(&self, caller: &Caller, ticker: &str) -> Result<OneUpdate, Refusal> {
        let member = caller.allowed(Permission::UpdateSecurities)?.id;
        let only = self.securities_named(&[ticker.to_string()]).await?;
        self.update_security(member, only).await
    }

    /// The run of kind "one" of a security, and how it went within the wait of a request. "Refresh
    /// price" in a study passes through here too (E04-REQ-105): one security is updated one way.
    pub(crate) async fn update_security(
        &self,
        member: Uuid,
        only: HashSet<Uuid>,
    ) -> Result<OneUpdate, Refusal> {
        let Some(&security) = only.iter().next() else {
            return Err(Refusal::EmptySelection);
        };
        self.refuse_spent_budget().await?;
        let kind = RunKind::One;
        let (run, task) = self.start_run(kind, Some(member), None, Some(only)).await?;
        // The run goes on without the page: a page that goes away, or a wait that ends, stops
        // nothing.
        let Ok(ended) = tokio::time::timeout(self.one_wait, task).await else {
            return Ok(OneUpdate::Going);
        };
        let stop = ended.map_err(|e| Refusal::Internal(format!("the run broke off: {e}")))?;
        let results = self.store.results_of(run, security).await?;
        // The split feed comes first: without it no price was asked. The statements say nothing of
        // the price that the page shows; the run log names their failure.
        let failed = [Phase::Splits, Phase::Prices].iter().find_map(|phase| {
            let cause = results.iter().find(|r| r.0 == phase.code())?.1.clone()?;
            let splits = *phase == Phase::Splits;
            Some(OneUpdate::Failed { splits, cause })
        });
        let priced = results.iter().any(|r| r.0 == Phase::Prices.code());
        Ok(match (failed, priced) {
            (Some(failed), _) => failed,
            (None, true) => OneUpdate::Done,
            // Left without a result: the cause is that of the run, or the security left the runs
            // between the check and the run (no longer followed nor studied).
            (None, false) => match stop {
                Some(cause) => OneUpdate::Failed {
                    splits: false,
                    cause: cause.code().to_string(),
                },
                None => return Err(Refusal::NotFollowed),
            },
        })
    }

    /// A run asked for by hand while the calls of the provider day reach the budget would stop at
    /// its first request: it is refused before it is created, with the count (owner's trial of
    /// 0.1.0-rc.2, E04-REQ-115). The scheduled run does not ask: it starts, and ends as
    /// `budget_reached` in the log (E04-REQ-116). Each request is still admitted on its own
    /// (E04-REQ-12).
    async fn refuse_spent_budget(&self) -> Result<(), Refusal> {
        let day = provider_day(self.clock.now());
        let calls = self.store.day_of_calls(day, DEFAULT_DAILY_BUDGET).await?;
        if calls.used >= i64::from(calls.budget) {
            return Err(Refusal::DailyBudgetReached {
                used: calls.used,
                budget: calls.budget,
            });
        }
        Ok(())
    }

    /// The followed or studied securities of these tickers. None, or one that no run would serve,
    /// starts no run (E04-REQ-109).
    async fn securities_named(&self, tickers: &[String]) -> Result<HashSet<Uuid>, Refusal> {
        if tickers.is_empty() {
            return Err(Refusal::EmptySelection);
        }
        let named = tickers
            .iter()
            .map(|t| crate::provider::checked_ticker(t))
            .collect::<Result<HashSet<_>, _>>()?;
        let served = self.store.job().securities_to_update().await?;
        let found: HashSet<Uuid> = served
            .iter()
            .filter(|s| named.contains(&s.symbol))
            .map(|s| s.id)
            .collect();
        if found.len() != named.len() {
            return Err(Refusal::NotFollowed);
        }
        Ok(found)
    }

    /// Start a run of this kind; a scheduled one names the day of the installation's zone that it
    /// serves, a selection or one security its securities. The same run, line, budget and limits for
    /// all (E04-REQ-36, 104).
    pub(crate) async fn start_run(
        &self,
        kind: RunKind,
        member: Option<Uuid>,
        day: Option<Date>,
        only: Option<HashSet<Uuid>>,
    ) -> Result<(Uuid, RunTask), Refusal> {
        let Ok(one) = Arc::clone(&self.one_run).try_acquire_owned() else {
            let asked = only.as_ref().filter(|_| kind == RunKind::One);
            return Err(self.run_going(asked).await);
        };
        // Read once: a pause saved during the run applies to the next one.
        let pause = self.run_pause().await?;
        let pause = Duration::from_secs(u64::try_from(pause).unwrap_or(5));
        let now = self.clock.now();
        let mut place = self.run_place.lock().await;
        self.write_ends(&mut place).await;
        // A day served already is no run to start either: the scheduler asked before.
        // Another server's run, or the day served: nothing more to say of it.
        let going = Refusal::RunGoing {
            kind: None,
            covers: Covers::No,
        };
        // An end that the database refused may be the end of the day's run: a scheduled run waits
        // until it is written, so that it does not serve the day twice.
        if day.is_some() && !place.unwritten.is_empty() {
            return Err(going);
        }
        let started = self
            .store
            .job()
            .start_run_for(kind.code(), member, day, now);
        let started = started.await?.ok_or(going)?;
        let id = started.id;
        place.going = Some(id);
        place.going_what = Some((kind, only.clone()));
        drop(place);
        let services = self.clone();
        let task = tokio::spawn(async move {
            let work = Work {
                only,
                ..services.work_of(id, pause)
            };
            let stop = services.run(started, work).await;
            drop(one);
            stop
        });
        Ok((id, task))
    }

    /// The refusal of a run while another one goes: the kind of that one and, for a run of one
    /// security (`asked`), whether it covers that security (lead, 2026-12-21).
    async fn run_going(&self, asked: Option<&HashSet<Uuid>>) -> Refusal {
        let place = self.run_place.lock().await;
        let Some((kind, going)) = place.going_what.clone() else {
            // Between the start of a run and its record: its kind is not known yet.
            return Refusal::RunGoing {
                kind: None,
                covers: Covers::No,
            };
        };
        drop(place);
        let covers = match (asked, &going) {
            (None, _) => Covers::No,
            // A run of all leaves out a ticker marked "not found" (E04-REQ-48).
            (Some(asked), None) if self.marked_not_found(asked).await => Covers::No,
            (Some(_), None) => Covers::Maybe,
            (Some(asked), Some(going)) if asked.is_subset(going) => Covers::Yes,
            (Some(_), Some(_)) => Covers::No,
        };
        Refusal::RunGoing {
            kind: Some(kind.code()),
            covers,
        }
    }

    /// Whether one of these securities is marked "not found"; a failure to read says no, and the
    /// refusal then says that the run may cover them.
    async fn marked_not_found(&self, securities: &HashSet<Uuid>) -> bool {
        let job = self.store.job();
        let (Ok(served), Ok(outcomes)) = (
            job.securities_to_update().await,
            job.recent_outcomes().await,
        ) else {
            return false;
        };
        served
            .iter()
            .any(|s| securities.contains(&s.id) && not_found(&outcomes, &s.symbol))
    }

    fn work_of(&self, run: Uuid, pause: Duration) -> Work {
        let key = self.provider_key().map_err(|e| match e {
            Refusal::NoProviderKey => Cause::NoKey,
            e => {
                tracing::error!(%run, error = %e, "the key of the data provider cannot be read");
                Cause::Server
            }
        });
        Work {
            run,
            only: None,
            job: self.store.job().clone(),
            provider: self.provider_for_run(run, pause),
            key,
            services: self.clone(),
            described: Mutex::default(),
        }
    }

    /// Do the work of a run and record its end, also when the work panics. The cause of a stop
    /// before its end, if any.
    async fn run(
        &self,
        started: StartedRun,
        phases: impl Phases + Send + 'static,
    ) -> Option<Cause> {
        let run = started.id;
        tracing::info!(%run, "an update starts");
        let mut work = tokio::spawn(async move { in_order(&phases).await });
        let mut stopping = self.stopping.subscribe();
        let finished = tokio::select! {
            biased;
            _ = stopping.wait_for(|stopping| *stopping) => None,
            done = &mut work => Some(done),
        };
        let done = match finished {
            Some(done) => done.unwrap_or_else(|e| {
                // Only what failed, not the message: it could hold anything.
                tracing::error!(%run, panic = e.is_panic(), "the work of the update broke off");
                Err(Cause::Server)
            }),
            None => {
                // A request cut here is counted.
                work.abort();
                let _ = work.await;
                Err(Cause::ServerStopped)
            }
        };
        let stop = done.err();
        let at = self.clock.now();
        let mut place = self.run_place.lock().await;
        place.going = None;
        place.going_what = None;
        let ended = self.store.job().end_run(started, stop.map(Cause::code), at);
        match ended.await {
            Ok(()) => tracing::info!(%run, stop = stop.map(Cause::code), "the update has ended"),
            Err(e) => {
                tracing::error!(%run, error = %e, "the end of the update is not recorded yet");
                place.unwritten.push(End { run, stop, at });
            }
        }
        stop
    }

    /// Record the ends that the database refused before. Each one stays here until it is written:
    /// the request that writes it may be dropped half-way.
    async fn write_ends(&self, place: &mut RunPlace) {
        let mut next = 0;
        while let Some(End { run, stop, at }) = place.unwritten.get(next) {
            let stop = stop.map(Cause::code);
            match self.store.job().record_end(*run, stop, *at).await {
                Ok(()) => {
                    place.unwritten.remove(next);
                }
                Err(e) => {
                    tracing::error!(%run, error = %e, "the end of the update is not recorded yet");
                    next += 1;
                }
            }
        }
    }

    /// When the server stops: end a run under way between two writes, with its record, at most
    /// `wait`. No run starts afterwards.
    pub async fn end_updates(&self, wait: Duration) -> bool {
        self.stopping.send_replace(true);
        match tokio::time::timeout(wait, self.one_run.acquire()).await {
            Ok(Ok(one)) => {
                one.forget();
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    /// A port where nothing answers: no test reaches EODHD.
    const NOWHERE: &str = "http://127.0.0.1:9";

    use super::*;
    use crate::{Clock, SystemClock};
    use steadyinvest_store::testing::TestDatabase;
    use steadyinvest_store::{FeedSplit, Profile, Store};

    /// Each phase records one result through the job, after it found those of the phases before it
    /// from another connection.
    struct Stub {
        store: Store,
        run: Uuid,
        security: Uuid,
        fails_in: Option<Phase>,
    }

    impl Phases for Stub {
        async fn work(&self, phase: Phase) -> Result<(), Cause> {
            let place = Phase::ORDER.iter().position(|p| *p == phase).unwrap();
            let seen = self.store.last_runs(1).await.unwrap().remove(0);
            let before: Vec<&str> = seen.failed.iter().map(|f| f.phase.as_str()).collect();
            let expected = ["splits", "prices", "rates", "statements"];
            assert_eq!(before, expected[..place], "committed before {phase:?}");
            let now = jiff::Timestamp::now();
            self.store
                .job()
                .record_result(self.run, phase.code(), self.security, Some("stub"), now)
                .await
                .unwrap();
            match self.fails_in {
                Some(failing) if failing == phase => Err(Cause::LimitReached),
                _ => Ok(()),
            }
        }
    }

    /// E04-REQ-03
    #[tokio::test]
    async fn each_phase_commits_before_the_next_in_the_fixed_order() {
        let db = TestDatabase::create().await;
        let store = db.store().await;
        let profile = Profile {
            name: None,
            exchange: None,
            quote_currency: "CHF".to_string(),
            statement_currency: None,
            provider: "eodhd".to_string(),
            listing_subunit: None,
        };
        for (fails_in, phases) in [(None, 4), (Some(Phase::Prices), 2)] {
            let now = SystemClock.now();
            let security = store
                .record_fetch("NESN.SW", &profile, &[], None, now)
                .await
                .unwrap();
            let started = store.job().start_run("manual", None, now).await.unwrap();
            let started = started.unwrap();
            let stub = Stub {
                store: store.clone(),
                run: started.id,
                security,
                fails_in,
            };
            let done = in_order(&stub).await;
            assert_eq!(done.err(), fails_in.map(|_| Cause::LimitReached));
            let run = store.last_runs(1).await.unwrap().remove(0);
            assert_eq!(run.failed.len(), phases);
            store.job().end_run(started, None, now).await.unwrap();
        }
        db.remove().await;
    }

    /// E04-REQ-27 — the statements phase works on the securities without a waiting split alone. The
    /// phase itself, with its request, comes with story 6.
    #[tokio::test]
    async fn a_waiting_split_holds_the_statements_of_its_security_alone() {
        let db = TestDatabase::create().await;
        let store = db.store().await;
        let services = Services::new(
            store.clone(),
            Arc::new(SystemClock),
            db.private_folder.clone(),
            NOWHERE,
        )
        .unwrap();
        let now = SystemClock.now();
        let profile = Profile {
            name: None,
            exchange: None,
            quote_currency: "CHF".to_string(),
            statement_currency: None,
            provider: "eodhd".to_string(),
            listing_subunit: None,
        };
        db.run_as_owner(
            "INSERT INTO members VALUES (gen_random_uuid(), 'Anna', 'anna', 'x', 'studies', 'en', \
             now(), false, NULL)",
        )
        .await;
        // Fetched a week ago: their statements are due.
        let week_ago = now - jiff::SignedDuration::from_hours(7 * 24);
        for symbol in ["FREE.SW", "HELD.SW", "LEFT.SW"] {
            let fetched = store.record_fetch(symbol, &profile, &[], None, week_ago);
            let id = fetched.await.unwrap();
            db.run_as_owner(&format!(
                "INSERT INTO watchlist_events SELECT gen_random_uuid(), '{id}', id, 'follow', \
                 now() FROM members"
            ))
            .await;
        }
        let started = store.job().start_run("manual", None, now).await.unwrap();
        let started = started.unwrap();
        let feed = [FeedSplit {
            date: provider_day(now),
            new_shares: 2.into(),
            old_shares: 1.into(),
        }];
        let recorded = store
            .job()
            .record_splits(started.id, "HELD.SW", &feed, "eodhd", now);
        assert!(recorded.await.unwrap());
        let work = Work {
            key: Ok("key".to_string()),
            ..services.work_of(started.id, Duration::from_secs(5))
        };
        for security in store.job().securities_to_update().await.unwrap() {
            // The feed of LEFT.SW was not read: nothing else is asked for it.
            let cause = (security.symbol == "LEFT.SW").then_some("network");
            store
                .job()
                .record_result(started.id, "splits", security.id, cause, now)
                .await
                .unwrap();
        }
        let symbols = async |phase| {
            let found = work.securities_of(phase).await.unwrap();
            found.into_iter().map(|s| s.symbol).collect::<Vec<_>>()
        };
        assert_eq!(symbols(Phase::Prices).await, ["FREE.SW", "HELD.SW"]);
        assert_eq!(symbols(Phase::Statements).await, ["FREE.SW"]);
        work.each_security(Phase::Statements).await.unwrap();
        let done = store
            .run_as_application("SELECT FROM run_results WHERE phase = 'statements'")
            .await;
        assert_eq!(done.unwrap(), 1, "the held one got no request");
        db.remove().await;
    }

    struct Panics;

    impl Phases for Panics {
        async fn work(&self, phase: Phase) -> Result<(), Cause> {
            panic!("a defect in {phase:?}")
        }
    }

    struct Nothing;

    impl Phases for Nothing {
        async fn work(&self, _: Phase) -> Result<(), Cause> {
            Ok(())
        }
    }

    /// A run that breaks off bears the cause of the server: no server stopped. An end that the
    /// database refuses is kept as it is, and written later.
    #[tokio::test]
    async fn a_run_that_breaks_off_is_recorded_as_a_failure_of_the_server() {
        let db = TestDatabase::create().await;
        let store = db.store().await;
        let clock = Arc::new(SystemClock);
        let services =
            Services::new(store.clone(), clock, db.private_folder.clone(), NOWHERE).unwrap();
        let start = async || {
            let now = SystemClock.now();
            let started = store.job().start_run("manual", None, now).await.unwrap();
            started.expect("the place is free")
        };
        services.run(start().await, Panics).await;
        let run = store.last_runs(1).await.unwrap().remove(0);
        assert_eq!(run.stop.as_deref(), Some("server"));
        assert!(run.ended_at.is_some());

        let job = format!("{}_job", db.access.database);
        db.run_as_owner(&format!("REVOKE INSERT ON run_ends FROM {job}"))
            .await;
        services.run(start().await, Nothing).await;
        services.run(start().await, Panics).await;
        let held = async || {
            let place = services.run_place.lock().await;
            let held = place.unwritten.iter().map(|e| e.stop);
            held.collect::<Vec<_>>()
        };
        assert_eq!(held().await, [None, Some(Cause::Server)]);
        services
            .write_ends(&mut *services.run_place.lock().await)
            .await;
        assert_eq!(held().await, [None, Some(Cause::Server)]);
        assert_eq!(store.last_runs(1).await.unwrap()[0].ended_at, None);
        // A page that goes away while it writes them loses none. The database holds the insert,
        // however fast it answers: a session of the owner keeps the table locked meanwhile.
        {
            let mut held = db.hold_table("run_ends").await;
            {
                let mut place = services.run_place.lock().await;
                let mut writing = std::pin::pin!(services.write_ends(&mut place));
                let waiting = async {
                    loop {
                        let poll = std::future::poll_fn(|cx| {
                            std::task::Poll::Ready(writing.as_mut().poll(cx))
                        });
                        assert!(poll.await.is_pending(), "it waits for the database");
                        if held.waited_for().await {
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                };
                let seen = tokio::time::timeout(Duration::from_secs(10), waiting).await;
                seen.expect("the database shows the insert waiting within 10 s");
            }
            held.release().await;
        }
        assert_eq!(held().await, [None, Some(Cause::Server)]);
        db.run_as_owner(&format!("GRANT INSERT ON run_ends TO {job}"))
            .await;
        services
            .write_ends(&mut *services.run_place.lock().await)
            .await;
        assert_eq!(held().await, []);
        let runs = store.last_runs(2).await.unwrap();
        let stops: Vec<_> = runs.iter().map(|r| r.stop.as_deref()).collect();
        assert_eq!(stops, [Some("server"), None], "the last one first");
        assert!(runs.iter().all(|r| r.ended_at.is_some()));
        db.remove().await;
    }

    /// A scheduled run waits while an end that the database refused is not written: it may be the
    /// end of the day's run, which would else be served twice.
    #[tokio::test]
    async fn a_scheduled_run_waits_for_an_unwritten_end() {
        let db = TestDatabase::create().await;
        let store = db.store().await;
        let clock = Arc::new(SystemClock);
        let services =
            Services::new(store.clone(), clock, db.private_folder.clone(), NOWHERE).unwrap();
        let job = format!("{}_job", db.access.database);
        db.run_as_owner(&format!("REVOKE INSERT ON run_ends FROM {job}"))
            .await;
        let now = SystemClock.now();
        let started = store.job().start_run("manual", None, now).await.unwrap();
        services.run(started.unwrap(), Nothing).await;
        // The connection of its lock is gone once the end failed: only the guard may refuse now.
        while store.run_going().await.unwrap() {
            tokio::task::yield_now().await;
        }
        let day = provider_day(now);
        let refused = services
            .start_run(RunKind::Scheduled, None, Some(day), None)
            .await;
        assert!(matches!(refused, Err(Refusal::RunGoing { .. })), "it waits");
        db.run_as_owner(&format!("GRANT INSERT ON run_ends TO {job}"))
            .await;
        let (_, task) = services
            .start_run(RunKind::Scheduled, None, Some(day), None)
            .await
            .expect("the end is written first, then the run starts");
        task.await.unwrap();
        let runs = store.last_runs(2).await.unwrap();
        assert!(runs.iter().all(|r| r.ended_at.is_some()));
        db.remove().await;
    }

    /// A run of a security for [`last_update`]: its phases with their causes.
    fn outcome(hour: i64, results: &[(&str, Option<&str>)]) -> RunOutcome {
        let start: Timestamp = "2027-03-14T00:00:00Z".parse().unwrap();
        RunOutcome {
            run: Uuid::now_v7(),
            started_at: start + jiff::SignedDuration::from_hours(hour),
            results: results
                .iter()
                .map(|(p, c)| (p.to_string(), c.map(str::to_string)))
                .collect(),
        }
    }

    fn unknown(hour: i64) -> RunOutcome {
        outcome(hour, &[("splits", Some("unknown_ticker"))])
    }

    /// E04-REQ-41, 47 — the cause of the last run that reached the security, and the runs in a
    /// row that did not know it, newest first.
    #[test]
    fn the_last_update_and_the_runs_in_a_row() {
        let at = |hour| Some(outcome(hour, &[]).started_at);
        // Updated: nothing to say.
        let done = outcome(9, &[("splits", None), ("prices", None)]);
        assert_eq!(last_update(&[done]), LastUpdate::default());
        // The split feed comes first; a price failure says the prices.
        let shown = last_update(&[outcome(9, &[("splits", None), ("prices", Some("network"))])]);
        let network = UpdateFailure {
            cause: "network".to_string(),
            splits: false,
        };
        assert_eq!(shown.failed, Some(network.clone()));
        // A run cut after the split feed says nothing: the one before it speaks.
        let cut = outcome(10, &[("splits", None)]);
        let earlier = outcome(9, &[("splits", None), ("prices", Some("network"))]);
        assert_eq!(last_update(&[cut, earlier]).failed, Some(network));

        // Seven runs that did not know it, ten hours apart: marked since the first of them.
        let seven: Vec<_> = (0..7).rev().map(|n| unknown(n * 10)).collect();
        assert_eq!(last_update(&seven).not_found_since, at(0));
        assert_eq!(last_update(&seven[..6]).not_found_since, None);
        // Runs between them that did not reach it, or that EODHD did not answer, are passed
        // over.
        let mut passed = seven.clone();
        for (hour, cause) in [
            (15, "budget_reached"),
            (35, "network"),
            (45, "limit_reached"),
        ] {
            passed.push(outcome(hour, &[("splits", Some(cause))]));
        }
        passed.sort_by_key(|r| std::cmp::Reverse(r.started_at));
        assert_eq!(last_update(&passed).not_found_since, at(0));
        assert_eq!(last_update(&passed[1..]).not_found_since, None, "six");
        // Another answer of EODHD, or an update, ends the row.
        for other in [
            outcome(35, &[("splits", Some("provider_error"))]),
            outcome(35, &[("splits", None), ("prices", None)]),
            outcome(35, &[("splits", None), ("prices", Some("no_close"))]),
        ] {
            let mut row = seven.clone();
            row.insert(3, other);
            assert_eq!(last_update(&row).not_found_since, None);
        }
        // More than seven: still since the first of the row.
        let eight: Vec<_> = (0..8).rev().map(|n| unknown(n * 10)).collect();
        assert_eq!(last_update(&eight).not_found_since, at(0));
    }

    /// E04-REQ-53 — the main currency of a code in hundredths, CHF left out, each currency once,
    /// and nothing that EODHD could not quote.
    #[test]
    fn the_currencies_in_use_are_main_currencies_other_than_chf() {
        let codes = [
            "CHF", "USD", "EUR", "GBX", "GBp", "GBP", "ZAc", "ILA", "USD", " EUR ", "gbx", "",
            "EU", "EUR/",
        ];
        assert_eq!(
            currencies_in_use(codes),
            ["EUR", "GBP", "ILS", "USD", "ZAR"]
        );
        assert_eq!(currencies_in_use(["CHF"]), [""; 0]);
    }

    /// E04-REQ-57, 60 — the sessions an answer brought: those after the latest stored one, all of
    /// them for a first request, none when it repeats the stored one alone.
    #[test]
    fn the_sessions_brought_come_after_the_latest_stored_one() {
        let day = |text: &str| text.parse::<Date>().unwrap();
        let close = |text: &str| SessionClose {
            session: day(text),
            close: Decimal::ONE,
        };
        let answer = [
            close("2027-01-14"),
            close("2027-01-15"),
            close("2027-01-18"),
        ];
        let stored = Some(day("2027-01-14"));
        assert_eq!(
            brought(&answer, stored),
            Some((day("2027-01-15"), day("2027-01-18")))
        );
        assert_eq!(
            brought(&answer, None),
            Some((day("2027-01-14"), day("2027-01-18")))
        );
        assert_eq!(brought(&answer[..1], stored), None);
        assert_eq!(
            brought(&answer[..2], stored),
            Some((day("2027-01-15"), day("2027-01-15")))
        );
        assert_eq!(brought(&[], None), None);
    }

    #[test]
    fn each_cause_has_its_own_code() {
        let codes: std::collections::BTreeSet<_> = Cause::ALL.iter().map(|c| c.code()).collect();
        assert_eq!(codes.len(), Cause::ALL.len());
    }
}
