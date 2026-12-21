//! A new split suspends its security until a member decides (epic 4, story 2). Every split feed
//! here is constructed; no test reaches EODHD.

mod common;

use common::eodhd::{Eodhd, Here, KEY, SetPaceClock, bars, closes, fundamentals, here};
use common::{SetClock, caller, set_up};
use jiff::SignedDuration;
use std::sync::Arc;
use steadyinvest_ingestion::pace::{EODHD_PAUSE, Pacer};
use steadyinvest_services::{
    AccessLevel, Blocker, Clock, Entry, Fact, OneUpdate, PriceAlerts, Refusal, Services,
    SplitState, StudyRequest, study_json,
};
use steadyinvest_store::FeedSplit;
use steadyinvest_store::testing::TestDatabase;

const NESN: &str = "NESN.SW";

async fn facts(here: &Here, kind: &str) -> Vec<(String, i32, String)> {
    let all: Vec<Fact> = here.services.facts(&here.anna, NESN).await.unwrap();
    all.into_iter()
        .filter(|f| f.kind == kind)
        .map(|f| (f.period, f.revision, f.value.normalize().to_string()))
        .collect()
}

/// `2:1`, new shares first.
fn split_ratio(split: &FeedSplit) -> String {
    let (new, old) = (split.new_shares.normalize(), split.old_shares.normalize());
    format!("{new}:{old}")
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
    assert_eq!(state.open_splits.len(), 1);
    assert_eq!(state.open_splits[0].symbol, NESN);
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
        "INSERT INTO split_decisions SELECT gen_random_uuid(), '{id}', 'confirmed', true, id, now() \
         FROM members LIMIT 1"
    );
    here.db.run_as_owner(&confirm).await;
    here.services.look_up(&here.anna, NESN).await.unwrap();
    let last = facts(&here, "high_price").await.pop().unwrap();
    assert_eq!(last, ("2026".to_string(), 2, "85.5721".to_string()));
    here.db.remove().await;
}

/// A split announced for a later day is shown and suspends nothing: the verdict, the validation and
/// the alerts follow from its day (UTC) on, without another request. Until then it is not rejected.
#[tokio::test]
async fn an_announced_split_suspends_from_its_day_on() {
    let here = here().await.with_key().await;
    here.eodhd.serve_splits(NESN, &[("2027-03-16", "4/1")]);
    here.services.look_up(&here.anna, NESN).await.unwrap();
    let request = StudyRequest {
        ticker: NESN.to_string(),
        ..Default::default()
    };
    let study = here.services.create_study(&here.anna, &request).await;
    let study = study.unwrap().id;
    let suspends = async || {
        let view = here.services.study(&here.anna, study).await.unwrap();
        let blocked = steadyinvest_services::blockers(&view);
        let blocked = matches!(blocked[0], Blocker::WaitingSplit { .. });
        let reasons = view.integrity.unwrap().reasons;
        assert_eq!(reasons.contains(&"waiting_split"), blocked);
        assert_eq!(!waiting(&here, NESN).await.is_empty(), blocked);
        blocked
    };
    assert!(!suspends().await);
    let open = here.services.open_splits(&here.anna).await.unwrap();
    assert_eq!((open.len(), open[0].state), (1, SplitState::Announced));
    let early = here.services.reject_split(&here.anna, open[0].id).await;
    assert!(matches!(early, Err(Refusal::AnnouncedSplit)));
    assert_eq!(facts(&here, "high_price").await[0].2, "96");

    here.clock.advance(SignedDuration::from_hours(39)); // 2027-03-15 23:00 UTC
    assert!(!suspends().await);
    here.clock.advance(SignedDuration::from_hours(1));
    assert!(suspends().await);
    here.services
        .reject_split(&here.anna, open[0].id)
        .await
        .unwrap();
    assert!(!suspends().await);
    here.db.remove().await;
}

/// A study typed and validated before a split, whose first run comes after it: the split is in the
/// first feed, and the typed figures are on the old shares. It waits. One older than them is
/// history.
#[tokio::test]
async fn a_split_between_the_typed_study_and_its_first_run_waits() {
    let here = here().await.with_key().await;
    here.empty_study("HAND.SW").await; // on 2027-03-14
    here.clock.advance(SignedDuration::from_hours(19 * 24));
    here.eodhd
        .serve_prices("HAND.SW", closes(&[("2027-04-01", "50")]));
    let feed = [("2020-08-31", "4/1"), ("2027-03-23", "2/1")];
    here.eodhd.serve_splits("HAND.SW", &feed);
    here.update().await;
    assert_eq!(waiting(&here, "HAND.SW").await, [is("2027-03-23", "2:1")]);
    let stored = here.services.splits(&here.anna, "HAND.SW").await.unwrap();
    assert_eq!(stored[0].state, SplitState::History);
    here.db.remove().await;
}

/// A history split that the provider moves or withdraws: the yearly prices stay as they are stored,
/// the next fetch goes on using it once, and the security is suspended until a member decides.
#[tokio::test]
async fn a_moved_or_withdrawn_history_split_is_never_used_in_silence_nor_twice() {
    let here = here().await.with_key().await;
    here.eodhd.serve_splits(NESN, &[("2024-06-01", "2/1")]);
    here.services.look_up(&here.anna, NESN).await.unwrap();
    let highs = facts(&here, "high_price").await;
    assert_eq!(highs[0].2, "48");

    here.clock.advance(SignedDuration::from_hours(24));
    here.eodhd.serve_splits(NESN, &[("2024-06-03", "2/1")]);
    here.services.look_up(&here.anna, NESN).await.unwrap();
    assert_eq!(facts(&here, "high_price").await, highs, "once, not twice");
    let dates = [is("2024-06-01", "2:1"), is("2024-06-03", "2:1")];
    assert_eq!(waiting(&here, NESN).await, dates);
    let open = here.services.open_splits(&here.anna).await.unwrap();
    assert!(open.is_empty(), "neither followed nor studied");
    here.services.follow(&here.anna, NESN).await.unwrap();
    let open = here.services.open_splits(&here.anna).await.unwrap();
    let states: Vec<_> = open.iter().map(|o| (o.state, o.in_use)).collect();
    let pair = [(SplitState::Unlisted, true), (SplitState::Waiting, false)];
    assert_eq!(states, pair);

    // The old date cannot be rejected: the stored highs and lows rest on it, and the next fetch
    // goes on using it, once (lead, 2026-12-20).
    let refused = here.services.reject_split(&here.anna, open[0].id).await;
    assert!(matches!(refused, Err(Refusal::SplitInUse)), "{refused:?}");
    here.clock.advance(SignedDuration::from_hours(24));
    here.services.look_up(&here.anna, NESN).await.unwrap();
    assert_eq!(facts(&here, "high_price").await, highs, "once, not twice");
    assert_eq!(waiting(&here, NESN).await, dates, "both wait still");

    // Kept as it is, the old date stays in use: the new one is replaced, waits no more and cannot
    // be confirmed beside it (lead, 2026-12-20; review of #335).
    here.services
        .confirm_split(&here.anna, open[0].id)
        .await
        .unwrap();
    assert!(
        here.services
            .open_splits(&here.anna)
            .await
            .unwrap()
            .is_empty()
    );
    let refused = here.services.confirm_split(&here.anna, open[1].id).await;
    assert!(
        matches!(&refused, Err(Refusal::NoWaitingSplit)),
        "{refused:?}"
    );
    here.db.remove().await;
}

/// The price of a security waits for its split feed: without it, its price request is not sent and
/// its last values stay. The cause is that of the feed.
#[tokio::test]
async fn a_failed_split_feed_leaves_its_price_out() {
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
    assert_eq!((run.updated, run.calls, run.stop), (3, 5 + 3, None));
    for (ticker, count) in tickers.into_iter().zip([0, 0, 1, 1, 1]) {
        let facts = here.services.facts(&here.anna, ticker).await.unwrap();
        assert_eq!(facts.len(), count, "{ticker}");
    }
    here.db.remove().await;
}

/// A refused key, a reached limit and three refusals in a row stop the run in the split feeds: no
/// price request leaves after them, and each security has its cause. Three answers 403 there say
/// that the subscription leaves the split feeds out, not that the key is refused.
#[tokio::test]
async fn a_refusal_on_the_split_feeds_stops_the_run_before_any_price() {
    let cases = [
        (401, "key_refused"),
        (402, "limit_reached"),
        (429, "limit_reached"),
        (403, "splits_not_in_plan"),
    ];
    for (status, stop) in cases {
        let here = here().await.with_key().await;
        for ticker in ["A.SW", "B.SW", "C.SW", "D.SW", "E.SW"] {
            here.empty_study(ticker).await;
            here.eodhd
                .serve_prices(ticker, closes(&[("2027-03-12", "50")]));
        }
        let refused: &[&str] = if status == 403 {
            &["B.SW", "C.SW", "D.SW"]
        } else {
            &["B.SW"]
        };
        for ticker in refused {
            here.eodhd.fail_splits(ticker, status);
        }
        let run = here.update().await;
        assert_eq!(run.stop.as_deref(), Some(stop), "{status}");
        assert_eq!((run.updated, here.eodhd.count("eod")), (0, 0), "{status}");
        assert_eq!(here.eodhd.count("splits"), 1 + refused.len(), "{status}");
        let failed: Vec<_> = run
            .failed
            .iter()
            .map(|f| (f.symbol.as_str(), f.phase.as_str(), f.cause.as_str()))
            .collect();
        let of = |ticker| match ticker {
            "A.SW" => ("A.SW", "prices", stop),
            t if status == 403 && refused.contains(&t) => (t, "splits", "not_in_plan"),
            t => (t, "splits", stop),
        };
        assert_eq!(failed, ["A.SW", "B.SW", "C.SW", "D.SW", "E.SW"].map(of));
        here.db.remove().await;
    }
}

/// E04-REQ-104, 105 — "Refresh price" is a run of one security under the rules of every run: the
/// split feed first, the budget request by request, no price without the feed; a new split waits
/// even when the price then fails.
#[tokio::test]
async fn refreshing_a_price_reads_the_split_feed_first() {
    let here = here().await.with_key().await;
    let study = here.empty_study("HAND.SW").await;
    here.eodhd
        .serve_prices("HAND.SW", closes(&[("2027-03-12", "50")]));
    let refresh = async || {
        here.services
            .refresh_price(&here.anna, study)
            .await
            .unwrap()
    };
    let failed = |splits, cause: &str| OneUpdate::Failed {
        splits,
        cause: cause.to_string(),
    };
    let paths = || -> Vec<String> { here.eodhd.seen().into_iter().map(|s| s.path).collect() };
    let save = |calls| here.services.save_daily_budget(&here.anna, calls);
    // Room for the split feed alone: the run stops before the price.
    save(1).await.unwrap();
    assert_eq!(refresh().await, failed(false, "budget_reached"));
    assert_eq!(paths(), ["splits/HAND.SW"]);
    save(10_000).await.unwrap();

    here.eodhd.fail_splits("HAND.SW", 500);
    assert_eq!(refresh().await, failed(true, "provider_error"));
    assert_eq!(paths(), ["splits/HAND.SW", "splits/HAND.SW"]);
    assert!(facts_of(&here, "HAND.SW").await.is_empty());

    here.eodhd.answer_splits("HAND.SW");
    here.eodhd.fail("HAND.SW", Some(500));
    here.eodhd.serve_splits("HAND.SW", &[("2027-03-14", "2/1")]);
    assert_eq!(refresh().await, failed(false, "provider_error"));
    assert_eq!(waiting(&here, "HAND.SW").await, [is("2027-03-14", "2:1")]);
    assert!(facts_of(&here, "HAND.SW").await.is_empty());

    here.eodhd.fail("HAND.SW", None);
    // The server has just started: its first pause, then the pause of a run, far within the 25
    // seconds that a member waits.
    let started = here.pace.at();
    let restarted = here
        .services
        .clone()
        .with_eodhd_at(&here.eodhd.address, here.pace.clone());
    let refreshed = restarted.refresh_price(&here.anna, study).await.unwrap();
    assert_eq!(refreshed, OneUpdate::Done);
    assert_eq!((here.pace.at() - started).as_secs(), 10 + 5);
    assert_eq!(facts_of(&here, "HAND.SW").await.len(), 1);
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert_eq!(state.calls_today, 1 + 1 + 2 + 2);
    let kinds: Vec<_> = state.runs.iter().map(|r| r.kind.as_str()).collect();
    assert_eq!(kinds, ["one"; 4]);
    here.db.remove().await;
}

async fn facts_of(here: &Here, ticker: &str) -> Vec<Fact> {
    here.services.facts(&here.anna, ticker).await.unwrap()
}

/// An installation of before this story: its facts are those that its own fetch stored, through the
/// same mapping, with every split of the feed (constructed answers). After the update, a fetch with
/// the same feed changes no fact; the splits dated before the first figure are history. A split
/// dated since then waits: a later fetch of that server may have used it, so the next fetch gives
/// its yearly prices back as the provider serves them, under a hatched verdict.
#[tokio::test]
async fn the_facts_of_an_existing_installation_survive_the_update() {
    use steadyinvest_ingestion::adapters::eodhd::EodhdProvider;
    use steadyinvest_ingestion::{Provider, fetch_canonical};
    let db = TestDatabase::create().await;
    db.migrate_up_to(9).await;
    let pace = SetPaceClock::new();
    let eodhd = Eodhd::start(pace.clone()).await;
    eodhd.serve(
        NESN,
        fundamentals("Example Foods SA", "CHF", "900"),
        bars("84.50"),
    );
    let old = [("2008-06-30", "10/1"), ("2024-06-01", "2/1")];
    eodhd.serve_splits(NESN, &old);
    steadyinvest_ingestion::install_crypto_provider();
    let pacer = Arc::new(Pacer::new(EODHD_PAUSE, pace.clone()));
    let before = EodhdProvider::with_base_url(&eodhd.address).with_pacer(pacer);
    let before = Provider::Eodhd(before);
    let fetched = fetch_canonical(&before, NESN, Some(KEY)).await.unwrap();
    let mut statements = vec![format!(
        "INSERT INTO securities VALUES (gen_random_uuid(), '{NESN}', '2027-03-10T08:00Z')"
    )];
    for year in &fetched.canonical.years {
        for (kind, value) in [
            ("sales", year.sales),
            ("eps", year.eps),
            ("high_price", year.high_price),
            ("low_price", year.low_price),
            ("dividend_per_share", year.dividend_per_share),
            ("pre_tax_profit", year.pre_tax_profit),
            ("book_value_per_share", year.book_value_per_share),
        ] {
            if let Some(value) = value {
                statements.push(format!(
                    "INSERT INTO facts SELECT gen_random_uuid(), id, '{kind}', '{}', 1, {value}, \
                     'CHF', 'eodhd', '2027-03-10T08:00Z', NULL FROM securities",
                    year.year
                ));
            }
        }
    }
    for statement in &statements {
        db.run_as_owner(statement).await;
    }

    // The update of the server.
    let clock = Arc::new(SetClock::at("2027-03-14T08:00:00Z"));
    let services = Services::new(
        db.shared_store().await,
        clock.clone(),
        db.private_folder.clone(),
        &eodhd.address,
    );
    let services = services.unwrap().with_eodhd_at(&eodhd.address, pace);
    let anna = caller(&services, &set_up(&services).await).await;
    services.save_provider_key(&anna, KEY).await.unwrap();
    let yearly = async || {
        let mut all = services.facts(&anna, NESN).await.unwrap();
        all.retain(|f| f.period.len() == 4);
        all
    };
    let held = yearly().await;
    assert_eq!(held.len(), statements.len() - 1);
    let high = |facts: &[Fact]| {
        let mut highs = facts.iter().filter(|f| f.kind == "high_price");
        let of = highs.rfind(|f| f.period == "2023").unwrap();
        (of.revision, of.value.normalize().to_string())
    };
    assert_eq!(high(&held), (1, "48".to_string()));
    services.look_up(&anna, NESN).await.unwrap();
    assert_eq!(yearly().await, held, "no new revision");
    let states = services.splits(&anna, NESN).await.unwrap();
    assert!(states.iter().all(|s| s.state == SplitState::History));

    // Another installation, whose last fetch used a split dated after its first one.
    db.run_as_owner("DELETE FROM splits").await;
    db.run_as_owner("DELETE FROM split_feeds").await;
    let mut since = old.to_vec();
    since.push(("2027-03-12", "4/1"));
    eodhd.serve_splits(NESN, &since);
    db.run_as_owner("UPDATE facts SET value = value / 4 WHERE kind IN ('high_price', 'low_price')")
        .await;
    services.look_up(&anna, NESN).await.unwrap();
    assert_eq!(high(&yearly().await), (2, "48".to_string()));
    let alerts = services.price_alerts(&anna, NESN).await.unwrap();
    let PriceAlerts::Suspended(open) = alerts else {
        panic!("it waits");
    };
    assert_eq!(open[0].split.date.to_string(), "2027-03-12");
    db.remove().await;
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
    let request = StudyRequest {
        ticker: "ABCD.SW".to_string(),
        ..Default::default()
    };
    let study = here.services.create_study(&here.anna, &request).await;
    let study = study.unwrap().id;
    here.eodhd.serve_splits("ABCD.SW", &[("2027-03-14", "2/1")]);
    here.update().await;
    let view = here.services.study(&here.anna, study).await.unwrap();
    let shown = study_json(&view);
    let id = view.open_splits[0].id;
    let split = serde_json::json!({ "id": id, "symbol": "ABCD.SW", "study": study,
        "date": "2027-03-14", "new_shares": "2", "old_shares": "1", "state": "waiting",
        "in_use": false, "keeps": false });
    assert_eq!(shown["open_splits"], serde_json::json!([split]));
    let lock = here.services.lock_state(&here.anna, study, None).await;
    assert_eq!(
        steadyinvest_services::lock_json(&lock.unwrap())["open_splits"],
        shown["open_splits"],
        "an open page learns of it"
    );
    assert_eq!(
        shown["blockers"][0],
        serde_json::json!({ "kind": "waiting_split", "date": "2027-03-14", "new_shares": "2",
            "old_shares": "1" })
    );
    let named = Blocker::WaitingSplit {
        date: "2027-03-14".to_string(),
        new: "2".to_string(),
        old: "1".to_string(),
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
    assert_eq!(dragged.open_splits.len(), 1);
    assert_eq!(dragged.integrity.unwrap().reasons[0], "waiting_split");
    // An earlier revision is read as it was.
    let earlier = here.services.revision(&here.anna, study, 1).await.unwrap();
    assert!(earlier.open_splits.is_empty());
    here.db.remove().await;
}
