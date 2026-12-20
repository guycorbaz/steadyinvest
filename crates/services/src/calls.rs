//! The count of the calls to EODHD, asked before each request leaves (E04-REQ-10 to 15). Members'
//! fetches and runs share one count, one budget and one stop.

use crate::Clock;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use std::sync::{Arc, Mutex, PoisonError};
use steadyinvest_ingestion::meter::Answer;
use steadyinvest_ingestion::{CallMeter, ProviderError};
use steadyinvest_store::{Admission, Call, JobStore, Store, StoreError};
use uuid::Uuid;

/// While no administrator saved a budget (AD-12).
pub const DEFAULT_DAILY_BUDGET: i32 = 10_000;

/// The provider's day: EODHD starts its count again at midnight in universal time.
pub(crate) fn provider_day(now: Timestamp) -> Date {
    TimeZone::UTC.to_datetime(now).date()
}

/// Under which role, and for whom, the calls are counted.
enum Payer {
    Member(Store),
    Run(JobStore, Uuid),
}

pub(crate) struct Meter {
    payer: Payer,
    clock: Arc<dyn Clock>,
    stopped: StoppedDay,
    /// The day of the last request counted here: its answer speaks of that day, also when it
    /// arrives after midnight.
    asked: Mutex<Option<Date>>,
}

/// The day of the last stop, in this server's memory too: a database that refuses its record must
/// not let the next request leave.
pub(crate) type StoppedDay = Arc<Mutex<Option<Date>>>;

impl Meter {
    pub(crate) fn of_members(store: Store, clock: Arc<dyn Clock>, stopped: StoppedDay) -> Self {
        Self {
            payer: Payer::Member(store),
            clock,
            stopped,
            asked: Mutex::default(),
        }
    }

    pub(crate) fn of_run(
        job: JobStore,
        run: Uuid,
        clock: Arc<dyn Clock>,
        stopped: StoppedDay,
    ) -> Self {
        Self {
            payer: Payer::Run(job, run),
            clock,
            stopped,
            asked: Mutex::default(),
        }
    }

    async fn count(&self, calls: u32) -> Result<Admission, StoreError> {
        let at = self.clock.now();
        let day = provider_day(at);
        if *self.stopped.lock().unwrap_or_else(PoisonError::into_inner) == Some(day) {
            return Ok(Admission::Stopped);
        }
        *self.asked.lock().unwrap_or_else(PoisonError::into_inner) = Some(day);
        let call = Call {
            day,
            calls: i32::try_from(calls).unwrap_or(i32::MAX),
            run: match &self.payer {
                Payer::Member(_) => None,
                Payer::Run(_, run) => Some(*run),
            },
            at,
            default_budget: DEFAULT_DAILY_BUDGET,
        };
        match &self.payer {
            Payer::Member(store) => store.admit_call(&call).await,
            Payer::Run(job, _) => job.admit_call(&call).await,
        }
    }

    async fn stop(&self) {
        let at = self.clock.now();
        let asked = *self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        let day = asked.unwrap_or_else(|| provider_day(at));
        *self.stopped.lock().unwrap_or_else(PoisonError::into_inner) = Some(day);
        tracing::warn!(%day, "EODHD says that the limit of the account is reached: no request before the next day");
        let recorded = match &self.payer {
            Payer::Member(store) => store.stop_calls(day, at).await,
            Payer::Run(job, _) => job.stop_calls(day, at).await,
        };
        if let Err(e) = recorded {
            tracing::error!(error = %e, "the limit of the account is not recorded");
        }
    }
}

impl CallMeter for Meter {
    fn admit(&self, calls: u32) -> Answer<'_, Result<(), ProviderError>> {
        Box::pin(async move {
            match self.count(calls).await {
                Ok(Admission::Counted) => Ok(()),
                Ok(Admission::OverBudget) => Err(ProviderError::Budget),
                Ok(Admission::Stopped) => Err(ProviderError::Quota {
                    retry_after_secs: None,
                }),
                Err(e) => Err(ProviderError::NotCounted {
                    detail: e.to_string(),
                }),
            }
        })
    }

    fn limit_reached(&self) -> Answer<'_, ()> {
        Box::pin(self.stop())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use steadyinvest_store::testing::TestDatabase;

    struct Watch(Mutex<Timestamp>);

    impl Clock for Watch {
        fn now(&self) -> Timestamp {
            *self.0.lock().unwrap()
        }
    }

    /// E04-REQ-14 — the limit is that of the day on which the request left.
    #[tokio::test]
    async fn a_limit_that_arrives_after_midnight_stops_the_day_before() {
        let db = TestDatabase::create().await;
        let store = db.store().await;
        let at = |text: &str| text.parse::<Timestamp>().unwrap();
        let watch = Arc::new(Watch(Mutex::new(at("2027-03-14T23:59:59Z"))));
        let meter = Meter::of_members(store.clone(), watch.clone(), StoppedDay::default());
        meter.admit(1).await.unwrap();
        *watch.0.lock().unwrap() = at("2027-03-15T00:00:01Z");
        meter.limit_reached().await;
        meter.admit(1).await.unwrap();
        for (day, stopped) in [("2027-03-14", true), ("2027-03-15", false)] {
            let calls = store.day_of_calls(day.parse().unwrap(), 10).await.unwrap();
            assert_eq!((calls.used, calls.stopped), (1, stopped), "{day}");
        }
        db.remove().await;
    }
}
