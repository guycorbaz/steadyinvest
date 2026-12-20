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

/// The pause after a request that this side gave up: the provider may still be at work on it, and
/// nothing says when it ends.
pub const CUT_PAUSE: Duration = Duration::from_secs(10);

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
pub fn wait_before(last: Instant, now: Instant, pause: Duration) -> Duration {
    (last + pause).saturating_duration_since(now)
}

/// The end of a request, and the pause that it asks of the next one.
#[derive(Clone, Copy)]
struct End {
    at: Instant,
    pause: Duration,
}

/// The line of requests to one provider.
pub struct Pacer {
    pause: Duration,
    clock: Arc<dyn PaceClock>,
    /// Held for the whole request: the next one waits for it to end.
    turn: tokio::sync::Mutex<()>,
    /// The end of the last request. A new line starts as if one had just been cut: the server before
    /// this one may have stopped in the middle of it.
    last: Mutex<End>,
}

/// Records the end of a request, even one dropped half-way (a client gone, a time limit): the
/// provider may have seen it.
struct Ended<'a> {
    clock: &'a dyn PaceClock,
    last: &'a Mutex<End>,
    pause: Duration,
}

impl Drop for Ended<'_> {
    fn drop(&mut self) {
        let now = self.clock.now();
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = End {
            at: now,
            pause: self.pause,
        };
    }
}

impl Pacer {
    pub fn new(pause: Duration, clock: Arc<dyn PaceClock>) -> Self {
        let last = End {
            at: clock.now(),
            pause: CUT_PAUSE,
        };
        Self {
            pause,
            clock,
            turn: tokio::sync::Mutex::new(()),
            last: Mutex::new(last),
        }
    }

    /// The pacer of EODHD, on the server's clock.
    pub fn eodhd() -> Self {
        Self::new(EODHD_PAUSE, Arc::new(TokioClock))
    }

    /// Run `request` when its turn comes.
    pub async fn paced<T>(&self, request: impl Future<Output = T>) -> T {
        let admitted = async { Ok::<_, std::convert::Infallible>(()) };
        match self
            .paced_when(admitted, async { Ok(request.await) }, |_| false)
            .await
        {
            Ok(done) => done,
        }
    }

    /// Ask `admitted` when the turn comes, and run `request` only if it agrees. A request that is
    /// not admitted never leaves: it asks no pause of the next one. The question is asked inside
    /// the turn, so that what the previous request learned counts (E04-REQ-12, E04-REQ-14).
    /// `cut` tells a failure of this side's own time limit: the next request then waits
    /// [`CUT_PAUSE`], as it does after a request dropped half-way.
    pub async fn paced_when<T, E>(
        &self,
        admitted: impl Future<Output = Result<(), E>>,
        request: impl Future<Output = Result<T, E>>,
        cut: impl Fn(&E) -> bool,
    ) -> Result<T, E> {
        self.paced_after(None, admitted, request, cut).await
    }

    /// The same, for a request that asks a pause of its own, such as one of a run (E04-REQ-100):
    /// it leaves at least `own` after the end of the previous request, whoever sent it, and never
    /// sooner than the line asks. It waits out of the turn, so that a request with the pause of the
    /// line, such as a member's fetch, goes between two of them; it then waits its whole pause
    /// again after that one.
    pub async fn paced_after<T, E>(
        &self,
        own: Option<Duration>,
        admitted: impl Future<Output = Result<(), E>>,
        request: impl Future<Output = Result<T, E>>,
        cut: impl Fn(&E) -> bool,
    ) -> Result<T, E> {
        let _turn = loop {
            let turn = self.turn.lock().await;
            let last = *self.last.lock().unwrap_or_else(|e| e.into_inner());
            let pause = own.map_or(last.pause, |own| own.max(last.pause));
            let wait = wait_before(last.at, self.clock.now(), pause);
            if wait.is_zero() {
                break turn;
            }
            if own.is_some() {
                drop(turn);
                self.clock.sleep(wait).await;
                continue;
            }
            self.clock.sleep(wait).await;
            break turn;
        };
        admitted.await?;
        let mut ended = Ended {
            clock: self.clock.as_ref(),
            last: &self.last,
            pause: CUT_PAUSE, // until it ends by itself
        };
        let _ = DEPARTED.try_with(|d| d.store(true, Ordering::SeqCst));
        let answer = request.await;
        if !answer.as_ref().is_err_and(cut) {
            ended.pause = self.pause;
        }
        answer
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
    fn a_request_waits_for_the_rest_of_the_pause() {
        let now = Instant::now();
        let second = Duration::from_secs(1);
        assert_eq!(wait_before(now, now, second), second);
        let later = now + Duration::from_millis(300);
        assert_eq!(wait_before(now, later, second), Duration::from_millis(700));
        assert_eq!(wait_before(now, now + second * 2, second), Duration::ZERO);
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
            pacer.paced_when(async { Err("no") }, async { unreachable!() }, |_| false),
        )
        .await;
        assert_eq!(refused, Err("no"));
        assert!(!departed.load(Ordering::SeqCst));
        pacer.paced(async {}).await;
        assert_eq!(clock.at(), CUT_PAUSE, "the pause of a new line, once");
    }

    /// The server before this one may have stopped in the middle of a request.
    #[tokio::test]
    async fn the_first_request_of_a_line_waits_the_long_pause() {
        let clock = SetClock::new();
        Pacer::new(EODHD_PAUSE, clock.clone()).paced(async {}).await;
        assert_eq!(clock.at(), CUT_PAUSE);
    }

    /// A failure of this side's time limit is a cut; any other one is an end.
    #[tokio::test]
    async fn a_request_past_its_time_limit_asks_the_long_pause() {
        let clock = SetClock::new();
        let pacer = Pacer::new(EODHD_PAUSE, clock.clone());
        for (failure, pause) in [("late", CUT_PAUSE), ("refused", EODHD_PAUSE)] {
            let failed: Result<(), &str> = pacer
                .paced_when(async { Ok(()) }, async { Err(failure) }, |e| *e == "late")
                .await;
            assert_eq!(failed, Err(failure));
            let before = clock.at();
            pacer.paced(async {}).await;
            assert_eq!(clock.at() - before, pause, "{failure}");
        }
    }

    /// A request dropped half-way still counts: the provider may be at work on it.
    #[tokio::test]
    async fn a_dropped_request_still_counts_for_the_pause() {
        let clock = SetClock::new();
        let pacer = Pacer::new(EODHD_PAUSE, clock.clone());
        clock.advance(CUT_PAUSE); // the pause of a new line is over
        tokio::select! {
            biased;
            () = pacer.paced(std::future::pending::<()>()) => unreachable!(),
            () = std::future::ready(()) => {}
        }
        let before = clock.at();
        pacer.paced(async {}).await;
        assert_eq!(clock.at() - before, CUT_PAUSE);
    }

    /// E04-REQ-100 — a run asks 5 s between its requests; a member who asks meanwhile goes between
    /// two of them with the pause of the line, and the run then waits its whole pause again. One
    /// thread, and the member queued on the turn while the run's first request is in flight: the
    /// order never depends on scheduling.
    #[tokio::test]
    async fn a_run_keeps_its_own_pause_and_lets_a_member_through_between_two_requests() {
        let run_pause = Duration::from_secs(5);
        let clock = SetClock::new();
        clock.advance(CUT_PAUSE);
        let pacer = Arc::new(Pacer::new(EODHD_PAUSE, clock.clone()));
        let seen = Arc::new(Mutex::new(Vec::new()));
        // The run's first request says it is in flight, then waits for the gate.
        let (in_flight, flying) = tokio::sync::oneshot::channel::<()>();
        let in_flight = Arc::new(Mutex::new(Some(in_flight)));
        let gate = Arc::new(tokio::sync::Notify::new());
        let request = {
            let (clock, seen, in_flight, gate) =
                (clock.clone(), seen.clone(), in_flight.clone(), gate.clone());
            move |who: &'static str| {
                let (clock, seen, in_flight, gate) =
                    (clock.clone(), seen.clone(), in_flight.clone(), gate.clone());
                async move {
                    let start = clock.at();
                    let first = in_flight.lock().unwrap().take();
                    if let Some(said) = first.filter(|_| who == "run") {
                        said.send(()).unwrap();
                        gate.notified().await;
                    }
                    clock.advance(Duration::from_millis(200));
                    seen.lock().unwrap().push((who, start, clock.at()));
                    Ok::<_, ()>(())
                }
            }
        };
        let run = {
            let (pacer, request) = (pacer.clone(), request.clone());
            tokio::spawn(async move {
                for _ in 0..3 {
                    let admitted = async { Ok(()) };
                    let own = Some(run_pause);
                    pacer
                        .paced_after(own, admitted, request("run"), |_| false)
                        .await
                        .unwrap();
                }
            })
        };
        flying.await.unwrap();
        // The member asks while the run's first request holds the turn: one thread, so once it
        // says it asks, it waits on the turn.
        let (asking, asked) = tokio::sync::oneshot::channel::<()>();
        let member = {
            let pacer = pacer.clone();
            tokio::spawn(async move {
                asking.send(()).unwrap();
                pacer
                    .paced_when(async { Ok(()) }, request("member"), |_| false)
                    .await
                    .unwrap();
            })
        };
        asked.await.unwrap();
        gate.notify_one();
        member.await.unwrap();
        run.await.unwrap();
        let seen = seen.lock().unwrap();
        let order: Vec<_> = seen.iter().map(|s| s.0).collect();
        assert_eq!(order, ["run", "member", "run", "run"], "{seen:?}");
        for pair in seen.windows(2) {
            let ((_, _, ended), (who, started, _)) = (pair[0], pair[1]);
            let pause = if who == "run" { run_pause } else { EODHD_PAUSE };
            assert!(started >= ended + pause, "{seen:?}");
        }
        // The member did not wait for the run: it went after its first request, within its pause.
        assert!(seen[1].1 <= seen[0].2 + run_pause, "{seen:?}");
    }

    /// A set clock whose first sleep, once armed, waits until the test lets it go: a run caught in
    /// its pause.
    struct HeldClock {
        clock: Arc<SetClock>,
        armed: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
        gate: tokio::sync::Notify,
    }

    impl PaceClock for HeldClock {
        fn now(&self) -> Instant {
            self.clock.now()
        }

        fn sleep(&self, wait: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
            let held = self.armed.lock().unwrap().take();
            Box::pin(async move {
                if let Some(said) = held {
                    said.send(()).unwrap();
                    self.gate.notified().await;
                }
                self.clock.advance(wait);
                tokio::task::yield_now().await;
            })
        }
    }

    /// E04-REQ-100 — a member who asks once the run's first request has ended, while the run waits
    /// its pause, goes at once: the run waits out of the turn. A run that held the turn during
    /// its pause fails here.
    #[tokio::test]
    async fn a_member_who_asks_during_the_pause_of_a_run_goes_before_its_next_request() {
        let run_pause = Duration::from_secs(5);
        let set = SetClock::new();
        set.advance(CUT_PAUSE);
        let (pausing, paused) = tokio::sync::oneshot::channel::<()>();
        let clock = Arc::new(HeldClock {
            clock: set.clone(),
            armed: Mutex::new(None),
            gate: tokio::sync::Notify::new(),
        });
        let pacer = Arc::new(Pacer::new(EODHD_PAUSE, clock.clone()));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let request = {
            let (set, seen, clock) = (set.clone(), seen.clone(), clock.clone());
            let pausing = Arc::new(Mutex::new(Some(pausing)));
            move |who: &'static str| {
                let (set, seen, clock, pausing) =
                    (set.clone(), seen.clone(), clock.clone(), pausing.clone());
                async move {
                    let start = set.at();
                    set.advance(Duration::from_millis(200));
                    seen.lock().unwrap().push((who, start, set.at()));
                    // The run's first request has ended: its next sleep is its pause.
                    if who == "run"
                        && let Some(said) = pausing.lock().unwrap().take()
                    {
                        *clock.armed.lock().unwrap() = Some(said);
                    }
                    Ok::<_, ()>(())
                }
            }
        };
        let run = {
            let (pacer, request) = (pacer.clone(), request.clone());
            tokio::spawn(async move {
                for _ in 0..2 {
                    let own = Some(run_pause);
                    pacer
                        .paced_after(own, async { Ok(()) }, request("run"), |_| false)
                        .await
                        .unwrap();
                }
            })
        };
        paused.await.unwrap();
        assert!(
            pacer.turn.try_lock().is_ok(),
            "the run waits out of the turn"
        );
        pacer
            .paced_when(async { Ok(()) }, request("member"), |_| false)
            .await
            .unwrap();
        clock.gate.notify_one();
        run.await.unwrap();
        let seen = seen.lock().unwrap();
        let order: Vec<_> = seen.iter().map(|s| s.0).collect();
        assert_eq!(order, ["run", "member", "run"], "{seen:?}");
        assert!(seen[1].1 >= seen[0].2 + EODHD_PAUSE, "{seen:?}");
        assert!(seen[2].1 >= seen[1].2 + run_pause, "{seen:?}");
    }
}
