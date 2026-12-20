//! The run that updates the facts from the provider: its phases, its log and the daily budget
//! (epic 4). A run works under the PostgreSQL role of the job, which cannot write a study (AD-7).

use crate::calls::{DEFAULT_DAILY_BUDGET, Meter, provider_day};
use crate::provider::without_key;
use crate::{Caller, Permission, Refusal, Services};
use jiff::ToSpan;
use jiff::civil::Date;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use steadyinvest_ingestion::{IngestionError, Provider, ProviderError, fetch_closes};
use steadyinvest_store::{JobStore, NewFact, RunLine, RunSecurity, StartedRun, StoreError};
use tokio::task::JoinHandle;
use uuid::Uuid;

/// The largest daily budget: far above what an account of EODHD allows.
pub const DAILY_BUDGET_MAX: i32 = 1_000_000;
/// The runs that the page shows (E04-REQ-20). The log keeps all of them.
pub const RUNS_SHOWN: i64 = 30;
/// A security without a stored close gets those of this many years (E04-REQ-06).
const FIRST_YEARS: i64 = 10;

/// What started a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKind {
    /// An administrator chose "Update now".
    Manual,
}

impl RunKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Manual => "manual",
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
    UnknownTicker,
    LimitReached,
    BudgetReached,
    Network,
    ProviderError,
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
    pub const ALL: [Self; 12] = [
        Self::NoKey,
        Self::KeyRefused,
        Self::UnknownTicker,
        Self::LimitReached,
        Self::BudgetReached,
        Self::Network,
        Self::ProviderError,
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
            Self::UnknownTicker => "unknown_ticker",
            Self::LimitReached => "limit_reached",
            Self::BudgetReached => "budget_reached",
            Self::Network => "network",
            Self::ProviderError => "provider_error",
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
            | Self::LimitReached
            | Self::BudgetReached
            | Self::Server
            | Self::ServerStopped => true,
            Self::UnknownTicker
            | Self::Network
            | Self::ProviderError
            | Self::UnreadableAnswer
            | Self::NoClose
            | Self::NoUnit => false,
        }
    }

    fn of(error: &IngestionError) -> Self {
        let IngestionError::Provider(error) = error else {
            return Self::UnreadableAnswer;
        };
        match error.root_cause() {
            ProviderError::InvalidOrAbsentKey | ProviderError::Forbidden { .. } => Self::KeyRefused,
            ProviderError::Quota { .. } => Self::LimitReached,
            ProviderError::Budget => Self::BudgetReached,
            ProviderError::TickerNotFound { .. } => Self::UnknownTicker,
            ProviderError::Network { .. } => Self::Network,
            ProviderError::Status { .. } => Self::ProviderError,
            ProviderError::NotCounted { .. } => Self::Server,
            ProviderError::Parse { .. }
            | ProviderError::Unsupported { .. }
            | ProviderError::SplitHistory { .. } => Self::UnreadableAnswer,
        }
    }
}

/// What the "Data provider" page shows of the updates (E04-REQ-20).
#[derive(Debug, Clone)]
pub struct UpdateState {
    pub budget: i32,
    /// The calls of this provider day, of runs and members together.
    pub calls_today: i64,
    /// The provider said today that the limit of the account is reached.
    pub limit_reached: bool,
    pub running: bool,
    /// The latest first.
    pub runs: Vec<RunLine>,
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

/// A failure of this server: the log has the detail, the run log the code.
fn own_failure(run: Uuid) -> impl Fn(StoreError) -> Cause {
    move |e| {
        tracing::error!(%run, error = %e, "the database refuses the work of a run");
        Cause::Server
    }
}

/// A run at work.
struct Work {
    run: Uuid,
    job: JobStore,
    /// In the one line of the server, counting for this run.
    provider: Provider,
    key: Result<String, Cause>,
    services: Services,
}

impl Phases for Work {
    async fn work(&self, phase: Phase) -> Result<(), Cause> {
        match phase {
            Phase::Prices => self.each_security(phase).await,
            // The places of the next stories: splits (2), rates (5), statements (6).
            Phase::Splits | Phase::Rates | Phase::Statements => Ok(()),
        }
    }
}

impl Work {
    /// What a phase does for one security.
    async fn update(&self, phase: Phase, security: &RunSecurity) -> Result<(), Cause> {
        match phase {
            Phase::Prices => self.store_closes(security).await,
            Phase::Splits | Phase::Rates | Phase::Statements => Ok(()),
        }
    }

    /// Do the phase for each security, and record its result before the next one. Once a cause stops
    /// the run, the securities left get that cause. A server that stops, or a database that fails, leaves
    /// them without a result: the cause is then that of the run alone.
    async fn each_security(&self, phase: Phase) -> Result<(), Cause> {
        let failure = own_failure(self.run);
        let securities = self.job.securities_to_update().await.map_err(&failure)?;
        // Without a key, no security is worth a start, and a run of none says so too.
        let mut done = self.key.as_ref().map(|_| ()).map_err(|cause| *cause);
        for security in &securities {
            let result = match done {
                Ok(()) => self.update(phase, security).await,
                stopped => stopped,
            };
            let cause = result.err();
            let now = self.services.clock.now();
            self.job
                .record_result(
                    self.run,
                    phase.code(),
                    security.id,
                    cause.map(Cause::code),
                    now,
                )
                .await
                .map_err(&failure)?;
            if let Some(cause) = cause.filter(|c| c.stops_the_run()) {
                done = Err(cause);
            }
        }
        done
    }

    /// Fetch the closes of one security with one request, never sent again in this run
    /// (E04-REQ-09), and store them as traded (E04-REQ-04 to 06).
    async fn store_closes(&self, security: &RunSecurity) -> Result<(), Cause> {
        let key = self.key.as_ref().map_err(|cause| *cause)?;
        let symbol = &security.symbol;
        let subunit = security.listing_subunit.as_deref();
        if subunit.is_none() && steadyinvest_ingestion::ticker::hundredths_venue(symbol) {
            return Err(Cause::NoUnit);
        }
        let today = provider_day(self.services.clock.now());
        let stored = security.since.as_deref();
        let since = stored.and_then(|s| Date::strptime("%Y-%m-%d", s).ok());
        let from = since.unwrap_or_else(|| today.saturating_sub(FIRST_YEARS.years()));
        let closes = fetch_closes(&self.provider, symbol, Some(key), subunit, from)
            .await
            .map_err(|e| {
                let cause = Cause::of(&e);
                tracing::warn!(
                    run = %self.run,
                    ticker = symbol,
                    cause = cause.code(),
                    error = without_key(&e.to_string(), key),
                    "a security is not updated"
                );
                cause
            })?;
        if closes.is_empty() {
            return Err(Cause::NoClose);
        }
        let facts: Vec<NewFact> = closes
            .into_iter()
            .map(|c| NewFact {
                kind: "price".to_string(),
                period: c.session.to_string(),
                value: c.close,
                currency: security.quote_currency.clone(),
            })
            .collect();
        let now = self.services.clock.now();
        self.job
            .record_facts(self.run, symbol, &facts, self.provider.tag(), now)
            .await
            .map_err(own_failure(self.run))?;
        Ok(())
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
    fn provider_for_run(&self, run: Uuid) -> Provider {
        let meter = Meter::of_run(
            self.store.job().clone(),
            run,
            self.clock.clone(),
            self.stopped_day.clone(),
        );
        Provider::Eodhd(self.eodhd.clone().with_meter(Arc::new(meter)))
    }

    pub async fn update_state(&self, caller: &Caller) -> Result<UpdateState, Refusal> {
        caller.allowed(Permission::ManageProvider)?;
        let day = provider_day(self.clock.now());
        let calls = self.store.day_of_calls(day, DEFAULT_DAILY_BUDGET).await?;
        // Held while the log is read: no run starts or ends between the two.
        let going = self.going.lock().await;
        // A run that panicked freed its place and left its identifier.
        let going_run = going.filter(|_| self.one_run.available_permits() == 0);
        let mut runs = self.store.last_runs(RUNS_SHOWN).await?;
        drop(going);
        for run in &mut runs {
            // A run without an end that is not the one going was cut with its server.
            if run.ended_at.is_none() && going_run != Some(run.id) {
                run.stop = Some(Cause::ServerStopped.code().to_string());
            }
        }
        Ok(UpdateState {
            budget: calls.budget,
            calls_today: calls.used,
            limit_reached: calls.stopped,
            running: going_run.is_some(),
            runs,
        })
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
    pub async fn start_update(&self, caller: &Caller) -> Result<(Uuid, JoinHandle<()>), Refusal> {
        let member = caller.allowed(Permission::ManageProvider)?.id;
        self.start_run(RunKind::Manual, Some(member)).await
    }

    async fn start_run(
        &self,
        kind: RunKind,
        member: Option<Uuid>,
    ) -> Result<(Uuid, JoinHandle<()>), Refusal> {
        let one = Arc::clone(&self.one_run)
            .try_acquire_owned()
            .map_err(|_| Refusal::RunGoing)?;
        let now = self.clock.now();
        let mut going = self.going.lock().await;
        let started = self.store.job().start_run(kind.code(), member, now).await?;
        let started = started.ok_or(Refusal::RunGoing)?;
        let id = started.id;
        *going = Some(id);
        drop(going);
        let services = self.clone();
        let task = tokio::spawn(async move {
            services.run(started).await;
            drop(one);
        });
        Ok((id, task))
    }

    async fn run(&self, started: StartedRun) {
        let run = started.id;
        tracing::info!(%run, "an update starts");
        let key = self.provider_key().map_err(|e| match e {
            Refusal::NoProviderKey => Cause::NoKey,
            e => {
                tracing::error!(%run, error = %e, "the key of the data provider cannot be read");
                Cause::Server
            }
        });
        let work = Work {
            run,
            job: self.store.job().clone(),
            provider: self.provider_for_run(run),
            key,
            services: self.clone(),
        };
        let mut stopping = self.stopping.subscribe();
        let done = tokio::select! {
            biased;
            // A request cut here is counted, and the pause after it holds.
            _ = stopping.wait_for(|stopping| *stopping) => Err(Cause::ServerStopped),
            done = in_order(&work) => done,
        };
        let stop = done.err().map(Cause::code);
        let now = self.clock.now();
        let mut going = self.going.lock().await;
        *going = None;
        match self.store.job().end_run(started, stop, now).await {
            Ok(()) => tracing::info!(%run, stop, "the update has ended"),
            Err(e) => tracing::error!(%run, error = %e, "the end of the update is not recorded"),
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
    use super::*;
    use crate::{Clock, SystemClock};
    use steadyinvest_store::testing::TestDatabase;
    use steadyinvest_store::{Profile, Store};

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

    #[test]
    fn each_cause_has_its_own_code() {
        let codes: std::collections::BTreeSet<_> = Cause::ALL.iter().map(|c| c.code()).collect();
        assert_eq!(codes.len(), Cause::ALL.len());
    }
}
