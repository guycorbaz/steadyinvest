//! One provider request at a time, with a pause between two (E03-REQ-08).
//!
//! The owner's EODHD account must never see a burst: every request of the server passes one
//! [`Pacer`]. It holds the requests in line, lets one through at a time, and starts the next one
//! no sooner than the pause after the END of the previous one. The decision is the pure
//! [`wait_before`]; the clock that reads the time and sleeps is a parameter, so a test sets it.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The pause between two EODHD requests: at least one second (epic Notes, owner 2026-12-17).
pub const EODHD_PAUSE: Duration = Duration::from_secs(1);

tokio::task_local! {
    /// Set once a request of the work under [`watch_departures`] has left the line.
    static DEPARTED: Arc<AtomicBool>;
}

/// Run `work`, and tell through `departed` whether one of ITS requests has left the line: a
/// caller that gives up can then say whether it waited in line or for the provider. The flag
/// belongs to this work alone, never to the requests of others.
pub async fn watch_departures<F: Future>(departed: Arc<AtomicBool>, work: F) -> F::Output {
    DEPARTED.scope(departed, work).await
}

/// The time of the pacer: real for the server, set by a test.
pub trait PaceClock: Send + Sync {
    fn now(&self) -> Instant;
    fn sleep(&self, wait: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

/// The clock of the server.
pub struct TokioClock;

impl PaceClock for TokioClock {
    fn now(&self) -> Instant {
        tokio::time::Instant::now().into_std()
    }

    fn sleep(&self, wait: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(tokio::time::sleep(wait))
    }
}

/// PURE: how long the next request waits, when the previous one ended at `last`.
pub fn wait_before(last: Option<Instant>, now: Instant, pause: Duration) -> Duration {
    last.map_or(Duration::ZERO, |last| {
        (last + pause).saturating_duration_since(now)
    })
}

/// The line of requests to one provider.
pub struct Pacer {
    pause: Duration,
    clock: Arc<dyn PaceClock>,
    /// Held for the whole request: the next one waits for it to end.
    turn: tokio::sync::Mutex<()>,
    /// When the last request ended.
    last: Arc<Mutex<Option<Instant>>>,
}

/// Records the end of a request, even one dropped half-way (a client gone, a time limit): the
/// provider may have seen it.
struct Ended<'a> {
    clock: &'a dyn PaceClock,
    last: &'a Mutex<Option<Instant>>,
}

impl Drop for Ended<'_> {
    fn drop(&mut self) {
        let now = self.clock.now();
        if let Ok(mut last) = self.last.lock() {
            *last = Some(now);
        }
    }
}

impl Pacer {
    pub fn new(pause: Duration, clock: Arc<dyn PaceClock>) -> Self {
        Self {
            pause,
            clock,
            turn: tokio::sync::Mutex::new(()),
            last: Arc::default(),
        }
    }

    /// The pacer of EODHD, on the server's clock.
    pub fn eodhd() -> Self {
        Self::new(EODHD_PAUSE, Arc::new(TokioClock))
    }

    /// Run `request` when its turn comes.
    pub async fn paced<T>(&self, request: impl Future<Output = T>) -> T {
        let admitted = async { Ok::<_, std::convert::Infallible>(()) };
        match self.paced_when(admitted, async { Ok(request.await) }).await {
            Ok(done) => done,
        }
    }

    /// Ask `admitted` when the turn comes, and run `request` only if it agrees. A request that is
    /// not admitted never leaves: it asks no pause of the next one. The question is asked inside
    /// the turn, so that what the previous request learned counts (E04-REQ-12, E04-REQ-14).
    pub async fn paced_when<T, E>(
        &self,
        admitted: impl Future<Output = Result<(), E>>,
        request: impl Future<Output = Result<T, E>>,
    ) -> Result<T, E> {
        let _turn = self.turn.lock().await;
        let last = *self.last.lock().unwrap_or_else(|e| e.into_inner());
        let wait = wait_before(last, self.clock.now(), self.pause);
        if !wait.is_zero() {
            self.clock.sleep(wait).await;
        }
        admitted.await?;
        let _ended = Ended {
            clock: self.clock.as_ref(),
            last: &self.last,
        };
        let _ = DEPARTED.try_with(|d| d.store(true, Ordering::SeqCst));
        request.await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Time that moves only when someone sleeps.
    struct SetClock {
        start: Instant,
        offset: Mutex<Duration>,
    }

    impl SetClock {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                start: Instant::now(),
                offset: Mutex::default(),
            })
        }

        fn at(&self) -> Duration {
            *self.offset.lock().unwrap()
        }

        fn advance(&self, by: Duration) {
            *self.offset.lock().unwrap() += by;
        }
    }

    impl PaceClock for SetClock {
        fn now(&self) -> Instant {
            self.start + self.at()
        }

        fn sleep(&self, wait: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
            self.advance(wait);
            Box::pin(tokio::task::yield_now())
        }
    }

    #[test]
    fn the_first_request_goes_at_once_and_the_next_waits_for_the_rest_of_the_pause() {
        let now = Instant::now();
        let second = Duration::from_secs(1);
        assert_eq!(wait_before(None, now, second), Duration::ZERO);
        assert_eq!(wait_before(Some(now), now, second), second);
        let later = now + Duration::from_millis(300);
        assert_eq!(
            wait_before(Some(now), later, second),
            Duration::from_millis(700)
        );
        assert_eq!(
            wait_before(Some(now), now + second * 2, second),
            Duration::ZERO
        );
    }

    /// E03-REQ-08 — two members ask at the same moment, each for three requests.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn requests_leave_one_at_a_time_with_the_pause_between_them() {
        let clock = SetClock::new();
        let pacer = Arc::new(Pacer::new(EODHD_PAUSE, clock.clone()));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let member = |name: &'static str| {
            let (pacer, clock, seen) = (pacer.clone(), clock.clone(), seen.clone());
            tokio::spawn(async move {
                for _ in 0..3 {
                    pacer
                        .paced(async {
                            let start = clock.at();
                            tokio::task::yield_now().await; // the other member may run here
                            clock.advance(Duration::from_millis(250)); // the answer takes time
                            seen.lock().unwrap().push((name, start, clock.at()));
                        })
                        .await;
                }
            })
        };
        let (a, b) = (member("a"), member("b"));
        a.await.unwrap();
        b.await.unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 6);
        for pair in seen.windows(2) {
            let (_, _, ended) = pair[0];
            let (_, started, _) = pair[1];
            assert!(started >= ended + EODHD_PAUSE, "{seen:?}");
        }
    }

    /// Only the work's own requests mark it as departed, not those of a member ahead in line.
    #[tokio::test]
    async fn a_work_is_departed_once_its_own_request_leaves() {
        let clock = SetClock::new();
        let pacer = Pacer::new(EODHD_PAUSE, clock);
        let (ahead, mine) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        watch_departures(ahead.clone(), pacer.paced(async {})).await;
        assert!(ahead.load(Ordering::SeqCst));
        assert!(!mine.load(Ordering::SeqCst));
        watch_departures(mine.clone(), pacer.paced(async {})).await;
        assert!(mine.load(Ordering::SeqCst));
    }

    /// A request that is not admitted does not leave, and the next one need not wait for it.
    #[tokio::test]
    async fn a_request_that_is_not_admitted_never_leaves() {
        let clock = SetClock::new();
        let pacer = Pacer::new(EODHD_PAUSE, clock.clone());
        let departed = Arc::new(AtomicBool::new(false));
        let refused: Result<(), &str> = watch_departures(
            departed.clone(),
            pacer.paced_when(async { Err("no") }, async { unreachable!() }),
        )
        .await;
        assert_eq!(refused, Err("no"));
        assert!(!departed.load(Ordering::SeqCst));
        pacer.paced(async {}).await;
        assert_eq!(clock.at(), Duration::ZERO);
    }

    /// A request dropped half-way still counts: the provider may have seen it.
    #[tokio::test]
    async fn a_dropped_request_still_counts_for_the_pause() {
        let clock = SetClock::new();
        let pacer = Pacer::new(EODHD_PAUSE, clock.clone());
        tokio::select! {
            biased;
            () = pacer.paced(std::future::pending::<()>()) => unreachable!(),
            () = std::future::ready(()) => {}
        }
        let before = clock.at();
        pacer.paced(async {}).await;
        assert_eq!(clock.at() - before, EODHD_PAUSE);
    }
}
