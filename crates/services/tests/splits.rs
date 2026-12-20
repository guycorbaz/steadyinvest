//! A new split suspends its security until a member decides (epic 4, story 2). Every split feed
//! here is constructed; no test reaches EODHD.

mod common;

use common::eodhd::{Here, bars, closes, fundamentals, here};
use jiff::SignedDuration;
use steadyinvest_services::{
    AccessLevel, Blocker, Clock, Entry, Fact, PriceAlerts, Refusal, SplitState, split_ratio,
    study_json,
};

const NESN: &str = "NESN.SW";

async fn facts(here: &Here, kind: &str) -> Vec<(String, i32, String)> {
    let all: Vec<Fact> = here.services.facts(&here.anna, NESN).await.unwrap();
    all.into_iter()
        .filter(|f| f.kind == kind)
        .map(|f| (f.period, f.revision, f.value.normalize().to_string()))
        .collect()
}

async fn waiting(here: &Here, ticker: &str) -> Vec<(String, String)> {
    match here.services.price_alerts(&here.anna, ticker).await {
        Ok(PriceAlerts::Active) => Vec::new(),
        Ok(PriceAlerts::Suspended(splits)) => splits
            .iter()
            .map(|w| (w.split.date.to_string(), split_ratio(&w.split)))
            .collect(),
        Err(e) => panic!("{e}"),
    }
}

fn is(date: &str, ratio: &str) -> (String, String) {
    (date.to_string(), ratio.to_string())
}

/// E04-REQ-22 to 24, 28 and 32 — old splits are history; a new one waits from its run on, changes
/// no price, and ends with the rejection of a member.
#[tokio::test]
async fn a_new_split_waits_until_a_member_rejects_it() {
    let here = here().await.with_key().await;
    let old = [
        ("2001-06-11", "10.000000/1.000000"),
        ("2008-06-30", "10.000000/1.000000"),
        ("2024-06-01", "2.000000/1.000000"),
    ];
    here.eodhd.serve_splits(NESN, &old);
    here.services.look_up(&here.anna, NESN).await.unwrap();
    here.services.follow(&here.anna, NESN).await.unwrap();
    let stored = here.services.splits(&here.anna, NESN).await.unwrap();
    assert_eq!(stored.len(), 3);
    assert!(stored.iter().all(|s| s.state == SplitState::History));
    assert!(waiting(&here, NESN).await.is_empty());
    let highs = facts(&here, "high_price").await;

    here.clock.advance(SignedDuration::from_hours(48));
    let seen = here.clock.now();
    let mut now = old.to_vec();
    now.push(("2027-03-16", "2.000000/1.000000"));
    here.eodhd.serve_splits(NESN, &now);
    here.eodhd
        .serve_prices(NESN, closes(&[("2027-03-15", "84"), ("2027-03-16", "42")]));
    let before = here.eodhd.count("splits");
    let run = here.update().await;
    assert_eq!((run.updated, run.failed.len(), run.calls), (1, 0, 2));
    assert_eq!(here.eodhd.count("splits"), before + 1);
    assert_eq!(waiting(&here, NESN).await, [is("2027-03-16", "2:1")]);
    let entry = here.services.splits(&here.anna, NESN).await.unwrap().pop();
    let entry = entry.unwrap();
    assert_eq!(
        (entry.first_seen_at, entry.state),
        (seen, SplitState::Waiting)
    );
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert_eq!(state.waiting_splits.len(), 1);
    assert_eq!(state.waiting_splits[0].symbol, NESN);
    assert_eq!(
        facts(&here, "high_price").await,
        highs,
        "nothing is rescaled"
    );
    let prices = facts(&here, "price").await;
    assert_eq!(prices.last().unwrap().2, "42", "a close stays as traded");

    let chloe = here.member("Chloe", AccessLevel::ReadOnly).await;
    let refused = here.services.reject_split(&chloe, entry.id).await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)));
    assert_eq!(waiting(&here, NESN).await.len(), 1);

    here.clock.advance(SignedDuration::from_mins(5));
    let bob = here.member("Bob", AccessLevel::Studies).await;
    here.services.reject_split(&bob, entry.id).await.unwrap();
    assert!(waiting(&here, NESN).await.is_empty());
    let entry = here.services.splits(&here.anna, NESN).await.unwrap().pop();
    let entry = entry.unwrap();
    assert_eq!(entry.state, SplitState::Rejected);
    assert_eq!(entry.decided, Some(("Bob".to_string(), here.clock.now())));
    assert_eq!(facts(&here, "high_price").await, highs);
    assert_eq!(facts(&here, "price").await, prices);
    let again = here.services.reject_split(&bob, entry.id).await;
    assert!(matches!(again, Err(Refusal::NoWaitingSplit)));

    // It stays in the feed: neither a run nor a fetch makes it wait again.
    here.update().await;
    here.services.look_up(&here.anna, NESN).await.unwrap();
    assert!(waiting(&here, NESN).await.is_empty());
    here.db.remove().await;
}

/// E04-REQ-25 and 26 — entries as ABB and TSMC have them wait; in a member's fetch, the history
/// rebases the yearly prices, and neither a waiting nor a rejected split does.
#[tokio::test]
async fn only_accepted_splits_rebase_the_yearly_prices() {
    let here = here().await.with_key().await;
    let history = ("2024-06-01", "2.000000/1.000000");
    here.eodhd.serve_splits(NESN, &[history]);
    here.services.look_up(&here.anna, NESN).await.unwrap();
    let year = |year: &str, value: &str| (year.to_string(), 1, value.to_string());
    let highs = [year("2023", "48"), year("2024", "101"), year("2026", "86")];
    let lows = [year("2023", "43"), year("2024", "45.5"), year("2026", "84")];
    assert_eq!(facts(&here, "high_price").await, highs);
    assert_eq!(facts(&here, "low_price").await, lows);

    here.clock.advance(SignedDuration::from_hours(48));
    let feed = [
        history,
        ("2027-03-14", "1.036000/1.000000"),
        ("2027-03-15", "1.005000/1.000000"),
    ];
    here.eodhd.serve_splits(NESN, &feed);
    let calls = here.eodhd.seen().len();
    here.services.look_up(&here.anna, NESN).await.unwrap();
    assert_eq!(here.eodhd.seen().len(), calls + 3, "no request more");
    let both = [is("2027-03-14", "1.036:1"), is("2027-03-15", "1.005:1")];
    assert_eq!(waiting(&here, NESN).await, both);
    let id = here.services.splits(&here.anna, NESN).await.unwrap()[1].id;
    here.services.reject_split(&here.anna, id).await.unwrap();
    here.services.look_up(&here.anna, NESN).await.unwrap();
    assert_eq!(waiting(&here, NESN).await, both[1..]);
    assert_eq!(facts(&here, "high_price").await, highs);
    assert_eq!(facts(&here, "low_price").await, lows);
    assert_eq!(facts(&here, "price").await.len(), 1);

    // Once confirmed (story 8 writes this record), it rebases.
    let id = here.services.splits(&here.anna, NESN).await.unwrap()[2].id;
    let confirm = format!(
        "INSERT INTO split_decisions SELECT '{id}', 'confirmed', id, now() FROM members LIMIT 1"
    );
    here.db.run_as_owner(&confirm).await;
    here.services.look_up(&here.anna, NESN).await.unwrap();
    let last = facts(&here, "high_price").await.pop().unwrap();
    assert_eq!(last, ("2026".to_string(), 2, "85.5721".to_string()));
    here.db.remove().await;
}

/// A split announced for a later day waits, and no longer refuses the fetch of a member.
#[tokio::test]
async fn an_announced_split_waits_and_rebases_nothing() {
    let here = here().await.with_key().await;
    here.eodhd.serve_splits(NESN, &[("2027-06-01", "4/1")]);
    here.services.look_up(&here.anna, NESN).await.unwrap();
    assert_eq!(waiting(&here, NESN).await, [is("2027-06-01", "4:1")]);
    assert_eq!(facts(&here, "high_price").await[0].2, "96");
    here.db.remove().await;
}

/// A security that no fetch described: the first split feed that a run reads is its history.
#[tokio::test]
async fn the_first_feed_of_a_typed_study_is_history() {
    let here = here().await.with_key().await;
    here.empty_study("HAND.SW").await;
    here.eodhd
        .serve_prices("HAND.SW", closes(&[("2027-03-12", "50")]));
    here.eodhd.serve_splits("HAND.SW", &[("2020-08-31", "4/1")]);
    here.update().await;
    assert!(waiting(&here, "HAND.SW").await.is_empty());
    here.clock.advance(SignedDuration::from_hours(72));
    let feed = [("2020-08-31", "4/1"), ("2027-03-16", "2/1")];
    here.eodhd.serve_splits("HAND.SW", &feed);
    here.update().await;
    assert_eq!(waiting(&here, "HAND.SW").await, [is("2027-03-16", "2:1")]);
    here.db.remove().await;
}

/// A split feed that fails names its cause and leaves the prices going; three answers 403 in a row
/// end the feeds, not the run.
#[tokio::test]
async fn a_failed_split_feed_leaves_the_prices_going() {
    let here = here().await.with_key().await;
    let tickers = ["A.SW", "B.SW", "C.SW", "D.SW", "E.SW"];
    for ticker in tickers {
        here.empty_study(ticker).await;
        here.eodhd
            .serve_prices(ticker, closes(&[("2027-03-12", "50")]));
    }
    here.eodhd.serve_splits("A.SW", &[("2027-03-12", "zero/1")]);
    here.eodhd.fail_splits("B.SW", 500);
    let run = here.update().await;
    let failed: Vec<_> = run
        .failed
        .iter()
        .map(|f| (f.symbol.as_str(), f.phase.as_str(), f.cause.as_str()))
        .collect();
    let expected = [
        ("A.SW", "splits", "unreadable_answer"),
        ("B.SW", "splits", "provider_error"),
    ];
    assert_eq!(failed, expected);
    assert_eq!((run.updated, run.calls, run.stop), (3, 10, None));
    for ticker in tickers {
        assert_eq!(
            here.services.facts(&here.anna, ticker).await.unwrap().len(),
            1
        );
    }

    for ticker in ["A.SW", "B.SW", "C.SW"] {
        here.eodhd.fail_splits(ticker, 403);
    }
    let run = here.update().await;
    assert_eq!((run.updated, run.calls, run.stop), (0, 3 + 5, None));
    let causes: Vec<_> = run.failed.iter().map(|f| f.cause.as_str()).collect();
    assert_eq!(causes, ["not_in_plan"; 5]);
    here.db.remove().await;
}

/// E04-REQ-29 to 31 — the study bears the split, its verdict and its blockers name it; the
/// security on the watchlist too. Both stay readable.
#[tokio::test]
async fn the_study_names_its_waiting_split() {
    let here = here().await.with_key().await;
    here.eodhd.serve(
        "ABCD.SW",
        fundamentals("Example Parts SA", "CHF", "900"),
        bars("84.50"),
    );
    here.services.look_up(&here.anna, "ABCD.SW").await.unwrap();
    let request = steadyinvest_services::StudyRequest {
        ticker: "ABCD.SW".to_string(),
        ..Default::default()
    };
    let study = here.services.create_study(&here.anna, &request).await;
    let study = study.unwrap().id;
    here.eodhd.serve_splits("ABCD.SW", &[("2027-03-14", "2/1")]);
    here.update().await;
    let view = here.services.study(&here.anna, study).await.unwrap();
    let shown = study_json(&view);
    assert_eq!(shown["waiting_splits"][0]["ratio"], "2:1");
    assert_eq!(shown["waiting_splits"][0]["date"], "2027-03-14");
    assert_eq!(shown["waiting_splits"][0]["study"], study.to_string());
    assert_eq!(
        shown["blockers"][0],
        serde_json::json!({ "kind": "waiting_split", "date": "2027-03-14", "ratio": "2:1" })
    );
    let named = Blocker::WaitingSplit {
        date: "2027-03-14".to_string(),
        ratio: "2:1".to_string(),
    };
    assert_eq!(steadyinvest_services::blockers(&view)[0], named);
    let integrity = view.integrity.unwrap();
    assert!(!integrity.full);
    assert_eq!(integrity.reasons[0], "waiting_split");
    // The verdict of a dragged line bears it too.
    let lock = here.services.take_lock(&here.anna, study).await.unwrap();
    let line = Entry::Judgment {
        field: "projected_eps_growth_pct".to_string(),
        value: Some("5".to_string()),
    };
    let dragged = here
        .services
        .preview(&here.anna, study, lock.token, lock.version, &line)
        .await
        .unwrap();
    assert_eq!(dragged.waiting_splits.len(), 1);
    assert_eq!(dragged.integrity.unwrap().reasons[0], "waiting_split");
    // An earlier revision is read as it was.
    let earlier = here.services.revision(&here.anna, study, 1).await.unwrap();
    assert!(earlier.waiting_splits.is_empty());
    here.db.remove().await;
}
