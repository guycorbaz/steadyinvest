//! "Update now" (epic 4, story 1), against a stand-in for EODHD. The failures of EODHD come from
//! constructed answers (`fixtures/eodhd-*-constructed.json`); no test reaches the real service.

mod common;

use common::eodhd::{Here, Seen, bars, closes, fundamentals, here};
use common::{PASSWORD, caller, sign_in};
use jiff::SignedDuration;
use std::time::Duration;
use steadyinvest_services::{
    AccessLevel, CUT_PAUSE, Clock, Covers, EODHD_PAUSE, Fact, OneUpdate, ProviderRefusal, Refusal,
    RunLine, Services, StudyRequest, study_json,
};

/// The pause of a run while no administrator saved one (E04-REQ-100).
const RUN_PAUSE: Duration = Duration::from_secs(5);

/// Each failed security of a run with its cause.
fn failed(run: &RunLine) -> Vec<(&str, &str)> {
    let mut all: Vec<_> = run
        .failed
        .iter()
        .map(|f| (f.symbol.as_str(), f.cause.as_str()))
        .collect();
    // The same cause in two phases is one line of the page.
    all.dedup();
    all
}

async fn prices(here: &Here, ticker: &str) -> Vec<Fact> {
    let mut facts = here.services.facts(&here.anna, ticker).await.unwrap();
    facts.retain(|f| f.kind == "price");
    facts
}

fn limit(refused: Result<steadyinvest_services::Company, Refusal>) -> bool {
    let limit = ProviderRefusal::Limit;
    matches!(refused, Err(Refusal::ProviderRefused(r)) if r == limit)
}

/// E04-REQ-01, 04, 05, 09, 19 and 21 — the new closes as traded, the corrected one beside the
/// earlier, and the newest on the watchlist and in the verdict bar.
#[tokio::test]
async fn an_update_stores_the_new_closes_and_the_pages_follow() {
    let here = here().await.with_key().await;
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    let request = StudyRequest {
        ticker: "NESN.SW".to_string(),
        empty: false,
        currency: None,
        company_name: None,
    };
    let study = here.services.create_study(&here.anna, &request).await;
    let study = study.unwrap().id;
    let before = here.eodhd.seen().len();
    // The latest stored close comes again, corrected, then three new sessions.
    let answer = [
        ("2026-12-17", "84.55"),
        ("2026-12-18", "85.10"),
        ("2026-12-21", "85.1250"),
        ("2026-12-22", "86.40"),
    ];
    here.eodhd.serve_prices("NESN.SW", closes(&answer));
    let run = here.update().await;
    assert_eq!((run.updated, run.calls, run.stop.as_deref()), (1, 2, None));
    assert_eq!((run.kind.as_str(), failed(&run)), ("manual", vec![]));
    assert_eq!(run.started_at, here.clock.now());
    assert_eq!(run.ended_at, Some(here.clock.now()));

    let asked = &here.eodhd.seen()[before..];
    let paths: Vec<_> = asked.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(paths, ["splits/NESN.SW", "eod/NESN.SW"]);
    // No run stored a close yet: ten years back, past the one session of the fetch (E04-REQ-06).
    assert_eq!(asked[1].from.as_deref(), Some("2017-03-14"));
    let stored = prices(&here, "NESN.SW").await;
    let stored: Vec<_> = stored
        .iter()
        .map(|f| (f.period.as_str(), f.revision, f.value.to_string()))
        .collect();
    let expected = [
        ("2026-12-17", 1, "84.50"),
        ("2026-12-17", 2, "84.55"),
        ("2026-12-18", 1, "85.10"),
        ("2026-12-21", 1, "85.1250"),
        ("2026-12-22", 1, "86.40"),
    ]
    .map(|(day, revision, value)| (day, revision, value.to_string()));
    assert_eq!(stored, expected);

    let line = here.services.watchlist(&here.anna).await.unwrap().remove(0);
    let price = line.price.unwrap();
    assert_eq!(price.session_date, "2026-12-22");
    assert_eq!(price.value.to_string(), "86.40");
    let shown = study_json(&here.services.study(&here.anna, study).await.unwrap());
    assert_eq!(shown["price"]["date"], "2026-12-22");
    assert_eq!(shown["price"]["value"], "86.40");

    // The same answer again adds nothing, and the request starts at the newest session.
    here.update().await;
    assert_eq!(prices(&here, "NESN.SW").await.len(), 5);
    let last = here.eodhd.seen().pop().unwrap();
    assert_eq!(last.from.as_deref(), Some("2026-12-22"));
    here.db.remove().await;
}

/// E04-REQ-06 — a run whose answer holds only what a fetch stored writes no row, and still starts
/// the security: the next run asks from the latest stored session, not 10 years again (review of
/// PR #329).
#[tokio::test]
async fn a_run_that_stores_nothing_new_still_starts_its_security() {
    let here = here().await.with_key().await;
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    here.services.follow(&here.anna, "NESN.SW").await.unwrap();
    // A price phase that fails starts nothing.
    here.eodhd.fail("NESN.SW", Some(500));
    here.update().await;
    here.eodhd.fail("NESN.SW", None);
    here.eodhd
        .serve_prices("NESN.SW", closes(&[("2026-12-17", "84.50")]));
    let run = here.update().await;
    assert_eq!((run.updated, failed(&run)), (1, vec![]));
    let asked = here.eodhd.seen().pop().unwrap();
    assert_eq!(asked.from.as_deref(), Some("2017-03-14"));
    assert_eq!(prices(&here, "NESN.SW").await.len(), 1, "no new row");
    here.update().await;
    let asked = here.eodhd.seen().pop().unwrap();
    assert_eq!(asked.from.as_deref(), Some("2026-12-17"));
    here.db.remove().await;
}

/// E04-REQ-06 — and a security hidden on the watchlist stays in the runs through its study.
#[tokio::test]
async fn a_security_without_a_close_gets_those_of_ten_years() {
    let here = here().await.with_key().await;
    here.empty_study("HAND.SW").await;
    here.services
        .stop_following(&here.anna, "HAND.SW")
        .await
        .unwrap();
    let answer = [("2017-03-14", "40"), ("2027-03-12", "61")];
    here.eodhd.serve_prices("HAND.SW", closes(&answer));
    let run = here.update().await;
    assert_eq!((run.updated, run.calls), (1, 2));
    let seen = here.eodhd.seen();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[1].path, "eod/HAND.SW");
    assert_eq!(seen[1].from.as_deref(), Some("2017-03-14"));
    let stored = prices(&here, "HAND.SW").await;
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[1].currency, "CHF");
    here.db.remove().await;
}

/// AD-11 — after a fetch, a line of London without a hundredths code is quoted in the major unit.
#[tokio::test]
async fn a_london_line_in_dollars_is_updated_once_a_fetch_described_it() {
    let here = here().await.with_key().await;
    let mut company = fundamentals("Example Dollar Line", "USD", "900");
    company["General"]["CurrencyCode"] = serde_json::json!("USD");
    here.eodhd.serve("USDL.LSE", company, bars("84.50"));
    here.services.look_up(&here.anna, "USDL.LSE").await.unwrap();
    here.services.follow(&here.anna, "USDL.LSE").await.unwrap();
    let answer = closes(&[("2027-03-12", "90.10")]);
    here.eodhd.serve_prices("USDL.LSE", answer);
    let run = here.update().await;
    assert_eq!((failed(&run), run.updated), (vec![], 1));
    let last = prices(&here, "USDL.LSE").await.pop().unwrap();
    assert_eq!(
        (last.value.to_string(), last.currency),
        ("90.10".into(), "USD".into())
    );
    here.db.remove().await;
}

/// Prices in hundredths whose unit no fetch has learned are not asked for; an answer without any
/// close names itself.
#[tokio::test]
async fn a_close_that_cannot_be_placed_is_absent_and_named() {
    let here = here().await.with_key().await;
    here.empty_study("HAND.LSE").await;
    here.empty_study("NONE.SW").await;
    here.eodhd.serve_splits("HAND.LSE", &[]);
    here.eodhd.serve_prices("NONE.SW", closes(&[]));
    let run = here.update().await;
    assert_eq!(
        failed(&run),
        [("HAND.LSE", "no_unit"), ("NONE.SW", "no_close")]
    );
    assert_eq!((run.updated, run.calls, run.stop), (0, 3, None));
    here.db.remove().await;
}

/// E04-REQ-07, E04-REQ-08 — one line for a run and a member.
#[tokio::test]
async fn a_run_and_a_member_share_one_paced_line() {
    let here = here().await.with_key().await;
    for code in ["A", "B", "C", "D", "E"] {
        let ticker = format!("{code}.SW");
        here.empty_study(&ticker).await;
        let bars = closes(&[("2027-03-12", "50")]);
        here.eodhd.serve_prices(&ticker, bars);
    }
    let answer_time = Duration::from_millis(400);
    here.eodhd.take_time(answer_time);
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let (_, run) = here.services.start_update(&here.anna).await.unwrap();
    while here.eodhd.seen().is_empty() {
        tokio::task::yield_now().await;
    }
    here.services.look_up(&bob, "NESN.SW").await.unwrap();
    run.await.unwrap();
    let seen = here.eodhd.seen();
    assert_eq!(seen.len(), 13, "10 of the run, 3 of the member");
    let member = seen.iter().position(|s| s.path.ends_with("NESN.SW"));
    let last = seen.iter().rposition(|s| !s.path.ends_with("NESN.SW"));
    assert!(member < last, "the member came during the run: {seen:?}");
    assert!(seen.iter().all(|s| s.under_way == 1), "{seen:?}");
    // A run request waits 5 s after the end of any request; the member's, the pause of the line:
    // it goes between two run requests (E04-REQ-100).
    let of_member = |s: &Seen| s.path.ends_with("NESN.SW");
    for pair in seen.windows(2) {
        assert_eq!(pair[0].ended, pair[0].started + answer_time);
        let pause = if of_member(&pair[1]) {
            EODHD_PAUSE
        } else {
            RUN_PAUSE
        };
        assert!(pair[1].started >= pair[0].ended + pause, "{seen:?}");
    }
    let first = member.unwrap();
    assert!(first > 0 && !of_member(&seen[first - 1]));
    assert!(
        seen[first].started < seen[first - 1].ended + RUN_PAUSE,
        "the member waits for neither the run nor its pause: {seen:?}"
    );
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert_eq!(state.calls_today, 10 + 12);
    assert_eq!(
        state.runs[0].calls, 10,
        "the calls of the member are not its"
    );
    here.db.remove().await;
}

/// E04-REQ-100, 101 — a saved pause is used by the next run and kept over a restart; one out of its
/// bounds is refused, and only an administrator saves one.
#[tokio::test]
async fn a_saved_run_pause_is_used_by_the_next_run_and_kept() {
    let here = here().await.with_key().await;
    for code in ["A", "B"] {
        let ticker = format!("{code}.SW");
        here.empty_study(&ticker).await;
        here.eodhd
            .serve_prices(&ticker, closes(&[("2027-03-12", "50")]));
    }
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert_eq!((state.run_pause, state.securities), (5, 2), "the default");
    for wrong in [0, 61, -5, i64::MAX] {
        let refused = here.services.save_run_pause(&here.anna, wrong).await;
        assert!(
            matches!(refused, Err(Refusal::InvalidRunPause { min: 1, max: 60 })),
            "{wrong}: {refused:?}"
        );
    }
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let refused = here.services.save_run_pause(&bob, 2).await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)));
    here.services.save_run_pause(&here.anna, 12).await.unwrap();
    here.update().await;
    let seen = here.eodhd.seen();
    assert_eq!(seen.len(), 4);
    for pair in seen.windows(2) {
        assert!(
            pair[1].started >= pair[0].ended + Duration::from_secs(12),
            "{seen:?}"
        );
    }
    // Another server on the same database: the pause is kept.
    let again = Services::new(
        here.db.shared_store().await,
        here.clock.clone(),
        here.db.private_folder.clone(),
        &here.eodhd.address,
    )
    .unwrap();
    let state = again.update_state(&here.anna).await.unwrap();
    assert_eq!(state.run_pause, 12);
    here.db.remove().await;
}

/// E04-REQ-08 — a member who leaves during a request: EODHD may still be at work on it, so the run
/// waits longer, and goes on.
#[tokio::test]
async fn a_member_who_leaves_holds_the_line_for_a_longer_pause() {
    let here = here().await.with_key().await;
    for ticker in ["A.SW", "B.SW", "C.SW", "D.SW", "E.SW"] {
        here.empty_study(ticker).await;
        let bars = closes(&[("2027-03-12", "50")]);
        here.eodhd.serve_prices(ticker, bars);
    }
    here.eodhd.hold("NESN.SW");
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let (_, run) = here.services.start_update(&here.anna).await.unwrap();
    let services = here.services.clone();
    let fetch = tokio::spawn(async move { services.look_up(&bob, "NESN.SW").await });
    while here.eodhd.count("fundamentals") == 0 {
        tokio::task::yield_now().await;
    }
    fetch.abort();
    assert!(fetch.await.unwrap_err().is_cancelled());
    run.await.unwrap();
    let seen = here.eodhd.seen();
    let cut = seen
        .iter()
        .position(|s| s.path.ends_with("NESN.SW"))
        .unwrap();
    assert!(cut + 1 < seen.len(), "the run was going: {seen:?}");
    assert!(
        seen[cut + 1].started >= seen[cut].ended + CUT_PAUSE,
        "{seen:?}"
    );
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert_eq!((state.runs[0].updated, state.calls_today), (5, 10 + 10));
    here.db.remove().await;
}

/// A redirect is an answer: followed, it would leave the line unpaced, uncounted and with the key.
#[tokio::test]
async fn a_redirect_is_not_followed() {
    let here = here().await.with_key().await;
    here.empty_study("A.SW").await;
    here.eodhd.serve_splits("A.SW", &[]);
    here.eodhd.fail("A.SW", Some(302));
    let run = here.update().await;
    assert_eq!(failed(&run), [("A.SW", "provider_error")]);
    assert_eq!(run.calls, 2);
    let seen = here.eodhd.seen();
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert_eq!(seen[1].path, "eod/A.SW");
    here.db.remove().await;
}

/// E04-REQ-02, and the end of a run with its server: what it stored stays, the cause is recorded.
#[tokio::test]
async fn a_second_run_is_refused_and_a_stop_ends_the_first() {
    let here = here().await.with_key().await;
    for ticker in ["A.SW", "B.SW"] {
        here.empty_study(ticker).await;
        let bars = closes(&[("2027-03-12", "50")]);
        here.eodhd.serve_prices(ticker, bars);
    }
    here.pace.stick_after(2); // the price of B.SW waits in line for ever
    let (id, run) = here.services.start_update(&here.anna).await.unwrap();
    let state = async || here.services.update_state(&here.anna).await.unwrap();
    while state().await.runs[0].updated == 0 {
        tokio::task::yield_now().await;
    }
    let again = here.services.start_update(&here.anna).await;
    let manual = Some("manual");
    let refused =
        matches!(again, Err(Refusal::RunGoing { kind, covers: Covers::No }) if kind == manual);
    assert!(refused, "{again:?}");
    let going = state().await;
    assert!(going.running);
    assert_eq!(going.runs.len(), 1);
    assert_eq!((going.runs[0].id, &going.runs[0].stop), (id, &None));

    assert!(here.services.end_updates(Duration::from_secs(5)).await);
    run.await.unwrap();
    let ended = state().await;
    assert!(!ended.running);
    let run = &ended.runs[0];
    assert_eq!(run.stop.as_deref(), Some("server_stopped"));
    assert!(run.ended_at.is_some());
    assert_eq!((run.updated, run.calls), (1, 3));
    assert!(run.failed.is_empty(), "B.SW has no result: {run:?}");
    assert_eq!(prices(&here, "A.SW").await.len(), 1);
    let again = here.services.start_update(&here.anna).await;
    assert!(again.is_err(), "no run starts in a server that stops");
    here.db.remove().await;
}

/// A run that died with its server shows so, without an end, and the next one starts.
#[tokio::test]
async fn a_run_cut_with_its_server_is_shown_as_stopped() {
    let here = here().await.with_key().await;
    let store = here.db.shared_store().await;
    let now = here.clock.now();
    let died = store.job().start_run("manual", None, now).await.unwrap();
    drop(died);
    here.clock.advance(SignedDuration::from_mins(1));
    while store.run_going().await.unwrap() {
        tokio::task::yield_now().await;
    }
    here.update().await;
    let state = here.services.update_state(&here.anna).await.unwrap();
    let shown: Vec<_> = state
        .runs
        .iter()
        .map(|r| (r.ended_at.is_some(), r.stop.as_deref()))
        .collect();
    assert_eq!(shown, [(true, None), (false, Some("server_stopped"))]);

    // A clock set back: the run going is the last of the list, and still the one going.
    for ticker in ["A.SW", "B.SW"] {
        here.empty_study(ticker).await;
        let bars = closes(&[("2027-03-12", "50")]);
        here.eodhd.serve_prices(ticker, bars);
    }
    here.pace.stick();
    here.clock.advance(SignedDuration::from_mins(-5));
    let (id, _run) = here.services.start_update(&here.anna).await.unwrap();
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert!(state.running);
    assert_eq!((state.runs[2].id, &state.runs[2].stop), (id, &None));
    assert_eq!(state.runs[1].stop.as_deref(), Some("server_stopped"));
    assert!(here.services.end_updates(Duration::from_secs(5)).await);
    here.db.remove().await;
}

/// E04-REQ-09, E04-REQ-19 — a failed request goes out once; the other securities are updated.
#[tokio::test]
async fn a_failed_request_is_not_sent_again_in_the_run() {
    let here = here().await.with_key().await;
    for ticker in ["A.SW", "B.SW", "C.SW", "D.SW"] {
        here.empty_study(ticker).await;
        let bars = closes(&[("2027-03-12", "50")]);
        here.eodhd.serve_prices(ticker, bars);
    }
    // The stand-in does not know it: its price is not asked.
    here.empty_study("ZERO.SW").await;
    here.eodhd.fail("B.SW", Some(500));
    here.eodhd
        .serve_prices("C.SW", serde_json::json!("no list"));
    let run = here.update().await;
    assert_eq!((run.updated, run.calls, run.stop.as_deref()), (2, 9, None));
    assert_eq!(
        failed(&run),
        [
            ("B.SW", "provider_error"),
            ("C.SW", "unreadable_answer"),
            ("ZERO.SW", "unknown_ticker")
        ]
    );
    assert_eq!(here.eodhd.seen().len(), 9);
    here.db.remove().await;
}

/// E04-REQ-10, 11 and 12 — a budget of 15: 10 for the fundamentals, 1 for a failed price request,
/// 3 for the split feeds, 1 for a price; the next one does not leave, for the run or for a member.
#[tokio::test]
async fn nothing_leaves_past_the_daily_budget() {
    let here = here().await.with_key().await;
    let state = async || here.services.update_state(&here.anna).await.unwrap();
    assert_eq!(
        (state().await.budget, state().await.calls_today),
        (10_000, 0)
    );
    here.services
        .save_daily_budget(&here.anna, 15)
        .await
        .unwrap();
    here.eodhd.fail("NESN.SW", Some(500));
    let refused = here.services.look_up(&here.anna, "NESN.SW").await;
    assert!(matches!(refused, Err(Refusal::ProviderUnreachable)));
    assert_eq!(state().await.calls_today, 11);

    for ticker in ["A.SW", "B.SW", "C.SW"] {
        here.empty_study(ticker).await;
        let bars = closes(&[("2027-03-12", "50")]);
        here.eodhd.serve_prices(ticker, bars);
    }
    let run = here.update().await;
    assert_eq!((run.updated, run.calls), (1, 4));
    assert_eq!(run.stop.as_deref(), Some("budget_reached"));
    let left = [("B.SW", "budget_reached"), ("C.SW", "budget_reached")];
    assert_eq!(failed(&run), left, "each security has its result");
    assert_eq!((state().await.budget, state().await.calls_today), (15, 15));
    let seen = here.eodhd.seen().len();
    assert_eq!(seen, 6);
    let refused = here.services.look_up(&here.anna, "NESN.SW").await;
    assert!(matches!(refused, Err(Refusal::BudgetReached)));
    assert_eq!(here.eodhd.seen().len(), seen);

    // A larger budget applies at once; so does the next day.
    here.services
        .save_daily_budget(&here.anna, 16)
        .await
        .unwrap();
    let run = here.update().await;
    assert_eq!(run.calls, 1);
    assert_eq!(run.updated, 0, "its one request read a split feed");
    let reached = ["A.SW", "B.SW", "C.SW"].map(|t| (t, "budget_reached"));
    assert_eq!(failed(&run), reached);
    here.clock.advance(SignedDuration::from_hours(16));
    assert_eq!(state().await.calls_today, 0);
    assert_eq!(here.update().await.updated, 3);
    for bad in [0, -1, 1_000_001, i64::MAX] {
        let refused = here.services.save_daily_budget(&here.anna, bad).await;
        assert!(matches!(refused, Err(Refusal::InvalidBudget { .. })));
    }
    here.db.remove().await;
}

/// E04-REQ-12 — a company costs 12 calls: with fewer left, its first request does not leave.
#[tokio::test]
async fn a_fetch_that_does_not_fit_in_the_budget_sends_nothing() {
    let here = here().await.with_key().await;
    let budget = async |calls| {
        let saved = here.services.save_daily_budget(&here.anna, calls).await;
        saved.unwrap();
        here.services.look_up(&here.anna, "NESN.SW").await
    };
    assert!(matches!(budget(11).await, Err(Refusal::BudgetReached)));
    assert_eq!(here.eodhd.seen().len(), 0);
    budget(12).await.unwrap();
    assert_eq!(here.eodhd.seen().len(), 3);
    assert!(matches!(budget(23).await, Err(Refusal::BudgetReached)));
    assert_eq!(here.eodhd.seen().len(), 3);
    here.db.remove().await;
}

/// E04-REQ-13 — an answer 403 speaks of one security, three in a row of the key.
#[tokio::test]
async fn a_security_outside_the_subscription_leaves_the_run_going() {
    let here = here().await.with_key().await;
    let tickers = ["A.SW", "B.SW", "C.SW", "D.SW", "E.SW", "F.SW", "G.SW"];
    for ticker in tickers {
        here.empty_study(ticker).await;
        let bars = closes(&[("2027-03-12", "50")]);
        here.eodhd.serve_prices(ticker, bars);
    }
    // Four of them, never three in a row.
    for ticker in ["A.SW", "B.SW", "D.SW", "E.SW"] {
        here.eodhd.fail(ticker, Some(403));
    }
    let run = here.update().await;
    assert_eq!((run.updated, run.calls, run.stop.as_deref()), (3, 14, None));
    let outside = ["A.SW", "B.SW", "D.SW", "E.SW"].map(|t| (t, "not_in_plan"));
    assert_eq!(failed(&run), outside);

    here.eodhd.fail("C.SW", Some(403));
    let run = here.update().await;
    assert_eq!(
        (run.updated, run.calls),
        (0, 7 + 3),
        "the three are counted"
    );
    assert_eq!(run.stop.as_deref(), Some("key_refused"));
    let causes: Vec<_> = failed(&run).into_iter().map(|(_, cause)| cause).collect();
    let expected = [vec!["not_in_plan"; 3], vec!["key_refused"; 4]].concat();
    assert_eq!(causes, expected);
    here.db.remove().await;
}

/// E04-REQ-13 — without an answer of EODHD, nothing is said of the key: a failure of the network
/// neither adds to the answers 403 in a row nor starts them again.
#[tokio::test]
async fn a_failure_of_the_network_leaves_the_count_of_refusals_as_it_is() {
    let here = here().await.with_key().await;
    for ticker in ["A.SW", "B.SW", "C.SW", "D.SW", "E.SW", "F.SW"] {
        here.empty_study(ticker).await;
        let bars = closes(&[("2027-03-12", "50")]);
        here.eodhd.serve_prices(ticker, bars);
    }
    for ticker in ["A.SW", "B.SW"] {
        here.eodhd.fail(ticker, Some(403));
    }
    here.eodhd.drop_connection("C.SW");
    let run = here.update().await;
    let first = [
        ("A.SW", "not_in_plan"),
        ("B.SW", "not_in_plan"),
        ("C.SW", "network"),
    ];
    assert_eq!(failed(&run), first, "two and a failure are not three");
    assert_eq!((run.updated, run.stop.as_deref()), (3, None));

    here.eodhd.fail("D.SW", Some(403));
    let run = here.update().await;
    assert_eq!(run.stop.as_deref(), Some("key_refused"));
    let causes = [
        &first[..],
        &[
            ("D.SW", "not_in_plan"),
            ("E.SW", "key_refused"),
            ("F.SW", "key_refused"),
        ],
    ];
    assert_eq!(failed(&run), causes.concat());
    here.db.remove().await;
}

/// E04-REQ-13
#[tokio::test]
async fn a_refused_key_stops_the_run() {
    let here = here().await.with_key().await;
    for ticker in ["A.SW", "B.SW", "C.SW"] {
        here.empty_study(ticker).await;
        let bars = closes(&[("2027-03-12", "50")]);
        here.eodhd.serve_prices(ticker, bars);
    }
    here.eodhd.fail("B.SW", Some(401));
    let run = here.update().await;
    assert_eq!(run.stop.as_deref(), Some("key_refused"));
    assert_eq!((run.updated, run.calls), (1, 5));
    let left = [("B.SW", "key_refused"), ("C.SW", "key_refused")];
    assert_eq!(failed(&run), left);
    assert_eq!(here.eodhd.seen().len(), 5);
    here.db.remove().await;
}

/// Without a key, the run says so and sends nothing.
#[tokio::test]
async fn a_run_without_a_key_sends_nothing() {
    let here = here().await;
    here.empty_study("A.SW").await;
    let run = here.update().await;
    assert_eq!(run.stop.as_deref(), Some("no_key"));
    assert_eq!((run.updated, run.calls), (0, 0));
    assert_eq!(here.eodhd.seen().len(), 0);
    here.db.remove().await;
}

/// E04-REQ-14, E04-REQ-15 — no request before the next provider day, from the run or a member,
/// whatever the retry delay says, and after a restart neither; the count stays too.
#[tokio::test]
async fn a_reached_limit_stops_every_request_until_the_next_day() {
    for status in [429, 402] {
        let here = here().await.with_key().await;
        for ticker in ["A.SW", "B.SW"] {
            here.empty_study(ticker).await;
            let bars = closes(&[("2027-03-12", "50")]);
            here.eodhd.serve_prices(ticker, bars);
        }
        here.db
            .run_as_owner(
                "INSERT INTO provider_calls SELECT gen_random_uuid(), '2027-03-14', 12, NULL, \
                 now() FROM generate_series(1, 3)",
            )
            .await;
        here.eodhd.fail("A.SW", Some(status));
        let run = here.update().await;
        assert_eq!(run.stop.as_deref(), Some("limit_reached"), "{status}");
        assert_eq!((run.updated, run.calls), (0, 3));
        here.eodhd.fail("A.SW", None);
        // Longer than the Retry-After of the answer.
        here.clock.advance(SignedDuration::from_mins(5));
        assert!(limit(here.services.look_up(&here.anna, "NESN.SW").await));

        // A new server on the same database.
        let services = Services::new(
            here.db.store().await,
            here.clock.clone(),
            here.db.private_folder.clone(),
            &here.eodhd.address,
        )
        .unwrap()
        .with_eodhd_at(&here.eodhd.address, here.pace.clone());
        let anna = sign_in(&services, "Anna", PASSWORD).await.unwrap();
        let anna = caller(&services, &anna).await;
        assert!(limit(services.look_up(&anna, "NESN.SW").await));
        let (_, run) = services.start_update(&anna).await.unwrap();
        run.await.unwrap();
        let state = services.update_state(&anna).await.unwrap();
        assert_eq!((state.calls_today, state.limit_reached), (39, true));
        assert_eq!(state.runs[0].stop.as_deref(), Some("limit_reached"));
        assert_eq!(here.eodhd.seen().len(), 3);

        // Midnight in universal time.
        here.clock
            .advance(SignedDuration::from_hours(16) - SignedDuration::from_mins(5));
        services.look_up(&anna, "NESN.SW").await.unwrap();
        let state = services.update_state(&anna).await.unwrap();
        assert_eq!((state.calls_today, state.limit_reached), (12, false));
        here.db.remove().await;
    }
}

/// Only an administrator starts a run, saves the budget or reads the log.
#[tokio::test]
async fn the_other_levels_start_nothing() {
    let here = here().await.with_key().await;
    here.empty_study("A.SW").await;
    for level in [AccessLevel::ReadOnly, AccessLevel::Studies] {
        let who = here.member(level.code(), level).await;
        let services = &here.services;
        let started = services.start_update(&who).await;
        assert!(matches!(started, Err(Refusal::NotAllowed)));
        let saved = services.save_daily_budget(&who, 5).await;
        assert!(matches!(saved, Err(Refusal::NotAllowed)));
        let read = services.update_state(&who).await;
        assert!(matches!(read, Err(Refusal::NotAllowed)));
    }
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert_eq!((state.budget, state.runs.len()), (10_000, 0));
    assert_eq!(here.eodhd.seen().len(), 0);
    here.db.remove().await;
}

/// Three empty studies with a close to fetch each, followed by Anna.
async fn three(here: &Here) {
    for ticker in ["A.SW", "B.SW", "C.SW"] {
        here.empty_study(ticker).await;
        here.eodhd
            .serve_prices(ticker, closes(&[("2027-03-12", "50")]));
    }
}

fn not_updated(splits: bool, cause: &str) -> OneUpdate {
    let cause = cause.to_string();
    OneUpdate::Failed { splits, cause }
}

fn tickers(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

/// E04-REQ-102, 104 — the selection alone, split feeds before prices, each request after the pause
/// of a run.
#[tokio::test]
async fn an_administrator_updates_the_selection_alone() {
    let here = here().await.with_key().await;
    three(&here).await;
    let selection = tickers(&["a.sw", "B.SW", "A.SW"]);
    let (id, run) = here
        .services
        .update_selection(&here.anna, &selection)
        .await
        .unwrap();
    assert_eq!(run.await.unwrap(), None);
    let seen = here.eodhd.seen();
    let paths: Vec<_> = seen.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        paths,
        ["splits/A.SW", "splits/B.SW", "eod/A.SW", "eod/B.SW"]
    );
    for two in seen.windows(2) {
        assert!(two[1].started - two[0].ended >= RUN_PAUSE, "{two:?}");
    }
    let run = here.services.update_state(&here.anna).await.unwrap().runs;
    assert_eq!(run[0].id, id);
    assert_eq!((run[0].kind.as_str(), run[0].updated), ("selection", 2));
    assert_eq!(run[0].calls, 4);
    assert!(prices(&here, "C.SW").await.is_empty());
    here.db.remove().await;
}

/// E04-REQ-103, 106 — a studies member updates one security from its line: its split feed, then its
/// price, and the page learns that it is done. Fetching a company starts no run.
#[tokio::test]
async fn a_member_updates_one_security() {
    let here = here().await.with_key().await;
    three(&here).await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    here.services.look_up(&bob, "NESN.SW").await.unwrap();
    assert!(
        here.services
            .update_state(&here.anna)
            .await
            .unwrap()
            .runs
            .is_empty()
    );
    let before = here.eodhd.seen().len();
    let done = here.services.update_one(&bob, "b.sw").await.unwrap();
    assert_eq!(done, OneUpdate::Done);
    let paths: Vec<_> = here.eodhd.seen()[before..]
        .iter()
        .map(|s| s.path.clone())
        .collect();
    assert_eq!(paths, ["splits/B.SW", "eod/B.SW"]);
    let runs = here.services.update_state(&here.anna).await.unwrap().runs;
    assert_eq!(runs.len(), 1);
    assert_eq!((runs[0].kind.as_str(), runs[0].updated), ("one", 1));
    assert_eq!(prices(&here, "B.SW").await.len(), 1);
    assert!(prices(&here, "A.SW").await.is_empty());

    // The owner's case: right after a fetch, the closes of the last 10 years, in one request
    // (E04-REQ-06; lead, 2026-12-21).
    here.services.follow(&bob, "NESN.SW").await.unwrap();
    let done = here.services.update_one(&bob, "NESN.SW").await.unwrap();
    assert_eq!(done, OneUpdate::Done);
    let last = here.eodhd.seen().pop().unwrap();
    assert_eq!(last.path, "eod/NESN.SW");
    assert_eq!(last.from.as_deref(), Some("2017-03-14"));

    // The split feed fails: no price is asked, and the cause says why.
    here.eodhd.fail_splits("A.SW", 500);
    let done = here.services.update_one(&bob, "A.SW").await.unwrap();
    assert_eq!(done, not_updated(true, "provider_error"));
    assert_eq!(here.eodhd.count("eod/A.SW"), 0);
    here.db.remove().await;
}

/// E04-REQ-104 — the provider-day stop and the budget hold a run of one or of a selection as any
/// other.
#[tokio::test]
async fn a_reached_limit_or_budget_stops_one_and_a_selection() {
    let here = here().await.with_key().await;
    three(&here).await;
    here.eodhd.fail("A.SW", Some(429));
    let (_, run) = here
        .services
        .update_selection(&here.anna, &tickers(&["A.SW", "B.SW"]))
        .await
        .unwrap();
    assert_eq!(run.await.unwrap().map(|c| c.code()), Some("limit_reached"));
    let sent = here.eodhd.seen().len();
    let done = here.services.update_one(&here.anna, "C.SW").await.unwrap();
    assert_eq!(done, not_updated(true, "limit_reached"));
    assert_eq!(here.eodhd.seen().len(), sent, "nothing more leaves today");

    // The next provider day, a budget with room for one request.
    here.clock.advance(SignedDuration::from_hours(24));
    here.services
        .save_daily_budget(&here.anna, 1)
        .await
        .unwrap();
    let done = here.services.update_one(&here.anna, "C.SW").await.unwrap();
    assert_eq!(done, not_updated(false, "budget_reached"));
    assert_eq!(here.eodhd.seen().len(), sent + 1, "the split feed alone");
    let runs = here.services.update_state(&here.anna).await.unwrap().runs;
    let stops: Vec<_> = runs
        .iter()
        .map(|r| (r.kind.as_str(), r.stop.as_deref()))
        .collect();
    assert_eq!(
        stops,
        [
            ("one", Some("budget_reached")),
            ("one", Some("limit_reached")),
            ("selection", Some("limit_reached"))
        ]
    );
    here.db.remove().await;
}

/// E04-REQ-115 — with the calls of the provider day at the budget, "Update now", a selection, one
/// security and "Refresh price" are refused at once with the count, and no run is created. The
/// level is checked first: a read-only member and a studies member asking for all learn nothing
/// of the budget. The scheduled run keeps starting (E04-REQ-116, `schedule.rs`).
#[tokio::test]
async fn a_spent_budget_refuses_a_run_by_hand_before_it_starts() {
    let here = here().await.with_key().await;
    let mut studies = Vec::new();
    for ticker in ["A.SW", "B.SW"] {
        studies.push(here.empty_study(ticker).await);
        here.eodhd
            .serve_prices(ticker, closes(&[("2027-03-12", "50")]));
    }
    let done = here.services.update_one(&here.anna, "A.SW").await.unwrap();
    assert_eq!(done, OneUpdate::Done);
    let used = here
        .services
        .update_state(&here.anna)
        .await
        .unwrap()
        .calls_today;
    let budget = i32::try_from(used).unwrap();
    here.services
        .save_daily_budget(&here.anna, i64::from(budget))
        .await
        .unwrap();
    let sent = here.eodhd.seen().len();
    let spent = |refused: &Refusal| {
        matches!(refused, Refusal::DailyBudgetReached { used: u, budget: b }
            if *u == used && *b == budget)
    };
    let all = here.services.start_update(&here.anna).await;
    assert!(spent(all.as_ref().err().unwrap()), "{:?}", all.err());
    let selection = here
        .services
        .update_selection(&here.anna, &tickers(&["A.SW", "B.SW"]))
        .await;
    assert!(spent(selection.as_ref().err().unwrap()));
    let one = here.services.update_one(&here.anna, "B.SW").await;
    assert!(spent(one.as_ref().err().unwrap()), "{one:?}");
    let refresh = here.services.refresh_price(&here.anna, studies[1]).await;
    assert!(spent(refresh.as_ref().err().unwrap()), "{refresh:?}");

    let bob = here.member("Bob", AccessLevel::Studies).await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let one = here.services.update_one(&bob, "B.SW").await;
    assert!(
        spent(one.as_ref().err().unwrap()),
        "a studies member may ask"
    );
    let all = here.services.start_update(&bob).await;
    assert!(matches!(all, Err(Refusal::NotAllowed)), "{:?}", all.err());
    let one = here.services.update_one(&rita, "B.SW").await;
    assert!(matches!(one, Err(Refusal::NotAllowed)), "{one:?}");
    let refresh = here.services.refresh_price(&rita, studies[1]).await;
    assert!(matches!(refresh, Err(Refusal::NotAllowed)), "{refresh:?}");

    let runs = here.services.update_state(&here.anna).await.unwrap().runs;
    assert_eq!(runs.len(), 1, "no run was created");
    assert_eq!(here.eodhd.seen().len(), sent);
    // A larger budget lets the next run start.
    here.services
        .save_daily_budget(&here.anna, i64::from(budget) + 2)
        .await
        .unwrap();
    let done = here.services.update_one(&here.anna, "B.SW").await.unwrap();
    assert_eq!(done, OneUpdate::Done);
    here.db.remove().await;
}

/// E04-REQ-104 — while a run goes, one security, a selection and "Refresh price" are refused as a
/// second run.
#[tokio::test]
async fn one_or_a_selection_waits_for_the_run_going() {
    let here = here().await.with_key().await;
    three(&here).await;
    let study = here.services.studies(&here.anna).await.unwrap()[0].line.id;
    here.pace.stick_after(1);
    let (_, run) = here.services.start_update(&here.anna).await.unwrap();
    while here.eodhd.seen().is_empty() {
        tokio::task::yield_now().await;
    }
    let services = &here.services;
    let one = services.update_one(&here.anna, "A.SW").await;
    // The run of all may cover a security: one added after it read the split feeds gets no price
    // from it. Only a run of one is told (lead, 2026-12-21; review of PR #329).
    let going = |r: &Result<(), Refusal>, covers: Covers| matches!(r, Err(Refusal::RunGoing { kind: Some("manual"), covers: c }) if *c == covers);
    assert!(going(&one.map(drop), Covers::Maybe));
    let a = tickers(&["A.SW"]);
    let selection = services.update_selection(&here.anna, &a).await;
    assert!(going(&selection.map(drop), Covers::No));
    let refreshed = services.refresh_price(&here.anna, study).await;
    assert!(going(&refreshed.map(drop), Covers::Maybe));
    assert_eq!(
        services.update_state(&here.anna).await.unwrap().runs.len(),
        1
    );
    assert!(services.end_updates(Duration::from_secs(5)).await);
    run.await.unwrap();
    here.db.remove().await;
}

/// E04-REQ-106 — a run of one longer than a member waits: the page learns that it goes on, and the
/// run goes on without the page.
#[tokio::test]
async fn a_long_run_of_one_goes_on() {
    let here = here().await.with_key().await;
    three(&here).await;
    here.pace.stick(); // a request that waits in line waits for ever
    let services = here
        .services
        .clone()
        .with_one_wait(Duration::from_millis(200));
    let done = services.update_one(&here.anna, "A.SW").await.unwrap();
    assert_eq!(done, OneUpdate::Going);
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert!(state.running);
    assert_eq!(state.runs[0].kind, "one");
    assert!(here.services.end_updates(Duration::from_secs(5)).await);
    here.db.remove().await;
}

/// E04-REQ-108, 109 — a read-only member starts no run of any kind, a studies member no selection;
/// a selection that is empty or names a security that no run serves starts nothing.
#[tokio::test]
async fn the_levels_and_a_bad_selection_start_nothing() {
    let here = here().await.with_key().await;
    three(&here).await;
    let study = here.services.studies(&here.anna).await.unwrap()[0].line.id;
    let services = &here.services;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let a = tickers(&["A.SW"]);
    let refused = |r: Result<(), Refusal>| matches!(r, Err(Refusal::NotAllowed));
    assert!(refused(services.update_one(&rita, "A.SW").await.map(drop)));
    assert!(refused(
        services.refresh_price(&rita, study).await.map(drop)
    ));
    assert!(refused(
        services.update_selection(&rita, &a).await.map(drop)
    ));
    assert!(refused(services.start_update(&rita).await.map(drop)));
    assert!(refused(services.update_selection(&bob, &a).await.map(drop)));
    assert!(refused(services.start_update(&bob).await.map(drop)));

    // NESN.SW is fetched and not followed: no run serves it.
    services.look_up(&here.anna, "NESN.SW").await.unwrap();
    let sent = here.eodhd.seen().len();
    for (selection, expected) in [
        (vec![], "EmptySelection"),
        (tickers(&["A.SW", "X.SW"]), "NotFollowed"),
        (tickers(&["NESN.SW"]), "NotFollowed"),
        (tickers(&["A.SW", "bad ticker"]), "InvalidTicker"),
    ] {
        let started = services.update_selection(&here.anna, &selection).await;
        let refusal = format!("{:?}", started.map(|r| r.0).unwrap_err());
        assert_eq!(refusal, expected, "{selection:?}");
    }
    let one = services.update_one(&bob, "NESN.SW").await;
    assert!(matches!(one, Err(Refusal::NotFollowed)), "{one:?}");
    assert!(
        services
            .update_state(&here.anna)
            .await
            .unwrap()
            .runs
            .is_empty()
    );
    assert_eq!(here.eodhd.seen().len(), sent);
    here.db.remove().await;
}

/// E04-REQ-107 — the log gives the kind of each run.
#[tokio::test]
async fn the_log_gives_the_kind_of_each_run() {
    let here = here().await.with_key().await;
    three(&here).await;
    here.update().await;
    let (_, run) = here
        .services
        .update_selection(&here.anna, &tickers(&["A.SW"]))
        .await
        .unwrap();
    run.await.unwrap();
    here.services.update_one(&here.anna, "B.SW").await.unwrap();
    let now = here.clock.now();
    let job = here.db.shared_store().await;
    let started = job.job().start_run("scheduled", None, now).await.unwrap();
    job.job()
        .end_run(started.unwrap(), None, now)
        .await
        .unwrap();
    let runs = here.services.update_state(&here.anna).await.unwrap().runs;
    let mut kinds: Vec<_> = runs.iter().map(|r| r.kind.as_str()).collect();
    kinds.sort_unstable();
    assert_eq!(kinds, ["manual", "one", "scheduled", "selection"]);
    here.db.remove().await;
}

/// A run of some securities going: another one says its kind, and whether it covers the security
/// asked for (lead, 2026-12-21).
#[tokio::test]
async fn a_refused_run_names_the_run_going_and_whether_it_covers_the_security() {
    let here = here().await.with_key().await;
    three(&here).await;
    here.pace.stick();
    let a = tickers(&["A.SW"]);
    let (_, run) = here
        .services
        .update_selection(&here.anna, &a)
        .await
        .unwrap();
    let services = &here.services;
    let going = |r: Result<(), Refusal>| match r {
        Err(Refusal::RunGoing { kind, covers }) => (kind, covers),
        other => panic!("{other:?}"),
    };
    let selection = Some("selection");
    let one = services.update_one(&here.anna, "A.SW").await.map(drop);
    assert_eq!(going(one), (selection, Covers::Yes));
    let other = services.update_one(&here.anna, "B.SW").await.map(drop);
    assert_eq!(going(other), (selection, Covers::No));
    // A selection that overlaps in part is told nothing of it.
    let ab = tickers(&["A.SW", "B.SW"]);
    let overlapping = services.update_selection(&here.anna, &ab).await.map(drop);
    assert_eq!(going(overlapping), (selection, Covers::No));
    let all = services.start_update(&here.anna).await.map(drop);
    assert_eq!(going(all), (selection, Covers::No));
    assert!(services.end_updates(Duration::from_secs(5)).await);
    run.await.unwrap();
    here.db.remove().await;
}
