//! A failed update keeps the last dated values and says why (epic 4, story 4), against the
//! stand-in for EODHD. The failures come from constructed answers (`fixtures/eodhd-*-constructed.json`)
//! and from the stand-in itself (an unknown ticker, a closed connection); no test reaches the real
//! service.

mod common;

use common::eodhd::{Here, bars, closes, fundamentals, here};
use jiff::SignedDuration;
use std::collections::HashMap;
use std::time::Duration;
use steadyinvest_services::{
    AccessLevel, Clock, Covers, LastUpdate, NOT_FOUND_RUNS, Refusal, RunLine, UpdateFailure,
    study_json,
};
use uuid::Uuid;

/// Each failed security of a run with its cause, once.
fn failed(run: &RunLine) -> Vec<(&str, &str)> {
    let mut all: Vec<_> = run
        .failed
        .iter()
        .map(|f| (f.symbol.as_str(), f.cause.as_str()))
        .collect();
    all.dedup();
    all
}

fn failure(cause: &str, splits: bool) -> Option<UpdateFailure> {
    let cause = cause.to_string();
    Some(UpdateFailure { cause, splits })
}

async fn updates(here: &Here) -> HashMap<String, LastUpdate> {
    here.services.last_updates(&here.anna).await.unwrap()
}

/// The session and the value of the price that the watchlist shows for `symbol`.
async fn shown_price(here: &Here, symbol: &str) -> (String, String) {
    let lines = here.services.watchlist(&here.anna).await.unwrap();
    let line = lines.into_iter().find(|l| l.symbol == symbol).unwrap();
    let price = line.price.unwrap();
    (price.session_date, price.value.to_string())
}

/// The requests that the stand-in received since `before`.
fn asked(here: &Here, before: usize) -> Vec<String> {
    let seen = here.eodhd.seen();
    seen[before..].iter().map(|s| s.path.clone()).collect()
}

/// E04-REQ-40, 41, 42, 43, 46 — an unknown ticker, an answer 403, a closed connection and an
/// answer that does not read: each security keeps its last price with its date and bears its
/// cause, the others update; the next run asks them again, and an update clears the cause.
#[tokio::test]
async fn failed_securities_keep_their_values_and_say_why() {
    let here = here().await.with_key().await;
    let mut studies = HashMap::new();
    let all = ["A.SW", "B.SW", "C.SW", "D.SW", "E.SW"];
    for ticker in all {
        studies.insert(ticker, here.empty_study(ticker).await);
        let bars = closes(&[("2027-03-12", "50")]);
        here.eodhd.serve_prices(ticker, bars);
    }
    assert_eq!(here.update().await.updated, 5);
    assert!(updates(&here).await.values().all(|u| u.failed.is_none()));

    here.clock.advance(SignedDuration::from_hours(24));
    for ticker in all {
        let bars = closes(&[("2027-03-12", "50"), ("2027-03-15", "51")]);
        here.eodhd.serve_prices(ticker, bars);
    }
    here.eodhd.know("A.SW", None);
    here.eodhd.fail("B.SW", Some(403));
    here.eodhd.drop_connection("C.SW");
    here.eodhd.fail_unreadable("D.SW");
    let run = here.update().await;
    let causes = [
        ("A.SW", "unknown_ticker"),
        ("B.SW", "not_in_plan"),
        ("C.SW", "network"),
        ("D.SW", "unreadable_answer"),
    ];
    assert_eq!(failed(&run), causes);
    assert_eq!((run.updated, run.stop.as_deref()), (1, None));
    for ticker in ["A.SW", "B.SW", "C.SW", "D.SW"] {
        let kept = ("2027-03-12".to_string(), "50".to_string());
        assert_eq!(shown_price(&here, ticker).await, kept, "{ticker}");
    }
    let moved = ("2027-03-15".to_string(), "51".to_string());
    assert_eq!(shown_price(&here, "E.SW").await, moved);

    let seen = updates(&here).await;
    assert_eq!(seen["A.SW"].failed, failure("unknown_ticker", true));
    assert_eq!(seen["B.SW"].failed, failure("not_in_plan", false));
    assert_eq!(seen["C.SW"].failed, failure("network", false));
    assert_eq!(seen["D.SW"].failed, failure("unreadable_answer", false));
    assert_eq!(seen["E.SW"].failed, None);
    assert!(seen.values().all(|u| u.not_found_since.is_none()));
    // A read-only member reads them too; the study of C says it beside its price.
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let read = here.services.last_updates(&rita).await.unwrap();
    assert_eq!(read["C.SW"].failed, failure("network", false));
    let view = here.services.study(&rita, studies["C.SW"]).await.unwrap();
    let json = study_json(&view);
    assert_eq!(json["price"]["date"], "2027-03-12");
    let cause = serde_json::json!({ "cause": "network", "splits": false });
    assert_eq!(json["last_update"], cause);
    let view = here.services.study(&rita, studies["E.SW"]).await.unwrap();
    assert_eq!(study_json(&view)["last_update"], serde_json::Value::Null);

    // E04-REQ-46 — the next run asks each of them again.
    let before = here.eodhd.seen().len();
    here.update().await;
    let paths = asked(&here, before);
    for ticker in ["A.SW", "B.SW", "C.SW", "D.SW"] {
        assert!(paths.contains(&format!("splits/{ticker}")), "{ticker}");
    }
    // EODHD answers again: the next run updates them and the causes go.
    let bars = closes(&[("2027-03-12", "50"), ("2027-03-15", "51")]);
    here.eodhd.know("A.SW", Some(bars));
    here.eodhd.fail("B.SW", None);
    here.eodhd.reconnect("C.SW");
    here.eodhd.fail("D.SW", None);
    let run = here.update().await;
    assert_eq!((run.updated, failed(&run)), (5, vec![]));
    assert!(updates(&here).await.values().all(|u| u.failed.is_none()));
    assert_eq!(shown_price(&here, "C.SW").await, moved);
    here.db.remove().await;
}

/// E04-REQ-45 — without a key, the run sends nothing and each security bears "no key".
#[tokio::test]
async fn without_a_key_each_security_bears_no_key() {
    let here = here().await;
    here.empty_study("A.SW").await;
    let run = here.update().await;
    assert_eq!(run.stop.as_deref(), Some("no_key"));
    assert!(here.eodhd.seen().is_empty());
    assert_eq!(updates(&here).await["A.SW"].failed, failure("no_key", true));
    here.db.remove().await;
}

/// E04-REQ-47, 48, 49 — a ticker that EODHD does not know on seven runs in a row is marked "not
/// found" since the first of them and left out of the runs of all; a run that stopped before it
/// does not count. A member's "Update" still asks it; a member's fetch brings it back.
#[tokio::test]
async fn an_unknown_ticker_on_seven_runs_is_marked_not_found() {
    let here = here().await.with_key().await;
    here.empty_study("A.SW").await;
    here.empty_study("B.SW").await;
    here.eodhd
        .serve_prices("B.SW", closes(&[("2027-03-12", "50")]));
    let first = here.clock.now();
    let next = |here: &Here| here.clock.advance(SignedDuration::from_hours(1));
    for _ in 0..3 {
        assert_eq!(failed(&here.update().await), [("A.SW", "unknown_ticker")]);
        next(&here);
    }
    // A reached limit stops the run before A: neither a run in a row nor the end of the row.
    here.eodhd.fail_splits("A.SW", 429);
    let stopped = here.update().await;
    assert_eq!(stopped.stop.as_deref(), Some("limit_reached"));
    here.eodhd.answer_splits("A.SW");
    here.clock.advance(SignedDuration::from_hours(24));
    for _ in 0..NOT_FOUND_RUNS - 4 {
        here.update().await;
        next(&here);
    }
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert_eq!(state.securities, 2);
    assert_eq!(updates(&here).await["A.SW"].not_found_since, None);

    here.update().await;
    next(&here);
    let seen = updates(&here).await;
    assert_eq!(seen["A.SW"].not_found_since, Some(first));
    assert_eq!(seen["A.SW"].failed, failure("unknown_ticker", true));
    assert_eq!(seen["B.SW"].not_found_since, None);
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert_eq!(state.securities, 1, "the length of a run leaves it out");

    // Run 8 asks B alone.
    let before = here.eodhd.seen().len();
    let run = here.update().await;
    assert_eq!((run.updated, failed(&run)), (1, vec![]));
    assert_eq!(asked(&here, before), ["splits/B.SW", "eod/B.SW"]);
    // A member's "Update" asks it: still unknown, still marked.
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let before = here.eodhd.seen().len();
    here.services.update_one(&bob, "A.SW").await.unwrap();
    assert_eq!(asked(&here, before), ["splits/A.SW"]);
    assert_eq!(updates(&here).await["A.SW"].not_found_since, Some(first));

    // A member fetches it: the mark goes, and the runs of all ask it again.
    next(&here);
    let fundamentals = fundamentals("Example Foods SA", "CHF", "900");
    here.eodhd.serve("A.SW", fundamentals, bars("84.50"));
    here.services.look_up(&bob, "A.SW").await.unwrap();
    assert_eq!(
        updates(&here)
            .await
            .get("A.SW")
            .cloned()
            .unwrap_or_default(),
        LastUpdate::default()
    );
    next(&here);
    let before = here.eodhd.seen().len();
    let run = here.update().await;
    assert_eq!((run.updated, failed(&run)), (2, vec![]));
    assert!(asked(&here, before).contains(&"eod/A.SW".to_string()));
    here.db.remove().await;
}

/// A security whose new split waits for a member is held by the split rule, not failed: its run
/// went through, and the watchlist says nothing of a failure.
#[tokio::test]
async fn a_waiting_split_is_no_failed_update() {
    let here = here().await.with_key().await;
    let study: Uuid = here.empty_study("A.SW").await;
    here.eodhd
        .serve_prices("A.SW", closes(&[("2027-03-12", "50")]));
    here.update().await;
    here.eodhd.serve_splits("A.SW", &[("2027-03-13", "2/1")]);
    let run = here.update().await;
    assert_eq!((run.updated, failed(&run)), (1, vec![]));
    assert_eq!(
        here.services.open_splits(&here.anna).await.unwrap().len(),
        1
    );
    assert_eq!(updates(&here).await["A.SW"].failed, None);
    let view = here.services.study(&here.anna, study).await.unwrap();
    assert_eq!(study_json(&view)["last_update"], serde_json::Value::Null);
    here.db.remove().await;
}

/// E04-REQ-42 — a security fetched by a member, then updated alone while EODHD does not answer:
/// its line says why, until a member fetches it again.
#[tokio::test]
async fn a_fetched_security_updated_alone_says_why() {
    let here = here().await.with_key().await;
    let fundamentals = fundamentals("Example Foods SA", "CHF", "900");
    here.eodhd.serve("A.SW", fundamentals, bars("84.50"));
    here.services.look_up(&here.anna, "A.SW").await.unwrap();
    let request = steadyinvest_services::StudyRequest {
        ticker: "A.SW".to_string(),
        empty: false,
        currency: None,
        company_name: None,
    };
    here.services
        .create_study(&here.anna, &request)
        .await
        .unwrap();
    here.clock.advance(SignedDuration::from_mins(1));
    here.eodhd.drop_connection("A.SW");
    let one = here.services.update_one(&here.anna, "A.SW").await.unwrap();
    assert!(
        matches!(one, steadyinvest_services::OneUpdate::Failed { .. }),
        "{one:?}"
    );
    assert_eq!(
        updates(&here).await["A.SW"].failed,
        failure("network", false)
    );
    // A member fetches it again, the company unchanged: the cause goes all the same.
    here.clock.advance(SignedDuration::from_mins(1));
    here.eodhd.reconnect("A.SW");
    here.services.look_up(&here.anna, "A.SW").await.unwrap();
    assert!(
        !updates(&here).await.contains_key("A.SW"),
        "nothing since the fetch"
    );
    here.db.remove().await;
}

/// E04-REQ-42, 48 — a run that started at 08:00, a member's fetch at 08:10: what the run said
/// before the fetch no longer stands, what it said after it does.
#[tokio::test]
async fn a_fetch_during_a_run_clears_only_what_came_before_it() {
    let here = here().await;
    here.empty_study("A.SW").await;
    here.empty_study("B.SW").await;
    here.db
        .run_as_owner(
            "INSERT INTO runs (id, kind, started_at) \
             VALUES ('00000000-0000-7000-8000-000000000001', 'manual', '2027-03-14T08:00Z'); \
             INSERT INTO security_fetches (id, security_id, fetched_at) \
             SELECT gen_random_uuid(), id, '2027-03-14T08:10Z' FROM securities; \
             INSERT INTO run_results (run_id, phase, security_id, cause, recorded_at) \
             SELECT '00000000-0000-7000-8000-000000000001', 'splits', id, \
               CASE symbol WHEN 'B.SW' THEN 'unknown_ticker' END, '2027-03-14T08:05Z' \
             FROM securities; \
             INSERT INTO run_results (run_id, phase, security_id, cause, recorded_at) \
             SELECT '00000000-0000-7000-8000-000000000001', 'prices', id, 'network', \
               '2027-03-14T08:30Z' FROM securities WHERE symbol = 'A.SW'",
        )
        .await;
    let seen = updates(&here).await;
    assert_eq!(seen["A.SW"].failed, failure("network", false));
    assert!(
        !seen.contains_key("B.SW"),
        "the split feed failed before the fetch"
    );
    here.db.remove().await;
}

/// E04-REQ-48 — a run of all leaves out a ticker marked "not found": "Update" on it, refused while
/// that run goes, says that the run does not cover it.
#[tokio::test]
async fn a_run_of_all_does_not_cover_a_ticker_not_found() {
    let here = here().await.with_key().await;
    here.empty_study("A.SW").await;
    here.empty_study("B.SW").await;
    here.eodhd
        .serve_prices("B.SW", closes(&[("2027-03-12", "50")]));
    for _ in 0..NOT_FOUND_RUNS {
        here.update().await;
        here.clock.advance(SignedDuration::from_hours(1));
    }
    assert!(updates(&here).await["A.SW"].not_found_since.is_some());
    here.pace.stick_after(1);
    let (_, run) = here.services.start_update(&here.anna).await.unwrap();
    while here.eodhd.seen().len() == 7 * 3 {
        tokio::task::yield_now().await;
    }
    let covers = async |ticker: &str| match here.services.update_one(&here.anna, ticker).await {
        Err(Refusal::RunGoing { covers, .. }) => covers,
        other => panic!("{other:?}"),
    };
    assert_eq!(covers("A.SW").await, Covers::No);
    assert_eq!(covers("B.SW").await, Covers::Maybe);
    assert!(here.services.end_updates(Duration::from_secs(5)).await);
    run.await.unwrap();
    here.db.remove().await;
}
