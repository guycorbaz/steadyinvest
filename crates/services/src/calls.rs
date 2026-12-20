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
#[derive(Clone)]
enum Payer {
    Member(Store),
    Run(JobStore, Uuid),
}

/// The provider said during this day that the limit of the account is reached.
#[derive(Clone, Copy)]
pub(crate) struct Stop {
    day: Date,
    at: Timestamp,
    /// Until then, only this memory holds it.
    recorded: bool,
}

pub(crate) struct Meter {
    payer: Payer,
    clock: Arc<dyn Clock>,
    stopped: StoppedDay,
    /// The day of the last request counted here: its answer speaks of that day, also when it
    /// arrives after midnight.
    asked: Mutex<Option<Date>>,
    /// A run's pause between two requests (E04-REQ-100); none for members.
    pause: Option<std::time::Duration>,
}

/// The last stop, in this server's memory too: a database that refuses its record must not let the
/// next request leave.
pub(crate) type StoppedDay = Arc<Mutex<Option<Stop>>>;

impl Meter {
    pub(crate) fn of_members(store: Store, clock: Arc<dyn Clock>, stopped: StoppedDay) -> Self {
        Self {
            payer: Payer::Member(store),
            clock,
            stopped,
            asked: Mutex::default(),
            pause: None,
        }
    }

    pub(crate) fn of_run(
        job: JobStore,
        run: Uuid,
        clock: Arc<dyn Clock>,
        stopped: StoppedDay,
        pause: std::time::Duration,
    ) -> Self {
        Self {
            payer: Payer::Run(job, run),
            clock,
            stopped,
            asked: Mutex::default(),
            pause: Some(pause),
        }
    }

    async fn count(&self, calls: u32, then: u32) -> Result<Admission, StoreError> {
        let at = self.clock.now();
        let day = provider_day(at);
        let stop = *self.stopped.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(stop) = stop.filter(|s| s.day == day) {
            if !stop.recorded {
                self.record(stop).await;
            }
            return Ok(Admission::Stopped);
        }
        *self.asked.lock().unwrap_or_else(PoisonError::into_inner) = Some(day);
        let call = Call {
            day,
            calls: i32::try_from(calls).unwrap_or(i32::MAX),
            then: i32::try_from(then).unwrap_or(i32::MAX),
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
        let stop = Stop {
            day,
            at,
            recorded: false,
        };
        *self.stopped.lock().unwrap_or_else(PoisonError::into_inner) = Some(stop);
        tracing::warn!(%day, "EODHD says that the limit of the account is reached: no request before the next day");
        self.record(stop).await;
    }

    /// Write the stop, in a task of its own: the request that learned of it may be given up at any
    /// moment, and a restart must still find it.
    async fn record(&self, stop: Stop) {
        let (payer, stopped) = (self.payer.clone(), self.stopped.clone());
        let writing = tokio::spawn(async move {
            let recorded = match &payer {
                Payer::Member(store) => store.stop_calls(stop.day, stop.at).await,
                Payer::Run(job, _) => job.stop_calls(stop.day, stop.at).await,
            };
            match recorded {
                Ok(()) => {
                    let mut held = stopped.lock().unwrap_or_else(PoisonError::into_inner);
                    if let Some(held) = held.as_mut().filter(|s| s.day == stop.day) {
                        held.recorded = true;
                    }
                }
                // The next request that asks to leave tries again.
                Err(e) => tracing::error!(error = %e, "the limit of the account is not recorded"),
            }
        });
        let _ = writing.await;
    }
}

impl CallMeter for Meter {
    fn admit(&self, calls: u32, then: u32) -> Answer<'_, Result<(), ProviderError>> {
        Box::pin(async move {
            match self.count(calls, then).await {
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

    fn pause(&self) -> Option<std::time::Duration> {
        self.pause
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
        meter.admit(1, 0).await.unwrap();
        *watch.0.lock().unwrap() = at("2027-03-15T00:00:01Z");
        meter.limit_reached().await;
        meter.admit(1, 0).await.unwrap();
        for (day, stopped) in [("2027-03-14", true), ("2027-03-15", false)] {
            let calls = store.day_of_calls(day.parse().unwrap(), 10).await.unwrap();
            assert_eq!((calls.used, calls.stopped), (1, stopped), "{day}");
        }
        db.remove().await;
    }

    /// E04-REQ-14, E04-REQ-15 — a member who leaves, or a database that refuses the record, loses
    /// no stop.
    #[tokio::test]
    async fn a_stop_is_recorded_when_its_request_is_given_up_or_the_database_refuses_it() {
        let db = TestDatabase::create().await;
        let store = db.store().await;
        let day: Date = "2027-03-14".parse().unwrap();
        let now = "2027-03-14T10:00:00Z".parse().unwrap();
        let watch = Arc::new(Watch(Mutex::new(now)));
        let stopped = async || store.day_of_calls(day, 10).await.unwrap().stopped;
        let meter = || Meter::of_members(store.clone(), watch.clone(), StoppedDay::default());

        // The database refuses: memory holds the stop, and the next question writes it.
        let app = format!("{}_app", db.access.database);
        db.run_as_owner(&format!("REVOKE INSERT ON provider_stops FROM {app}"))
            .await;
        let refused = meter();
        refused.admit(1, 0).await.unwrap();
        refused.limit_reached().await;
        assert!(!stopped().await);
        assert!(refused.admit(1, 0).await.is_err());
        db.run_as_owner(&format!("GRANT INSERT ON provider_stops TO {app}"))
            .await;
        assert!(refused.admit(1, 0).await.is_err());
        assert!(stopped().await);

        // Given up as soon as the stop is known.
        db.run_as_owner("DELETE FROM provider_stops").await;
        let left = meter();
        left.admit(1, 0).await.unwrap();
        tokio::select! {
            biased;
            () = left.limit_reached() => panic!("the record takes a moment"),
            () = std::future::ready(()) => {}
        }
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            while !stopped().await {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the stop is recorded");
        assert!(left.admit(1, 0).await.is_err());
        db.remove().await;
    }
}
