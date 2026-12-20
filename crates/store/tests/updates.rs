//! The log of the runs, the count of the calls and the sessions a run starts from (epic 4, story 1).

use jiff::Timestamp;
use jiff::civil::date;
use rust_decimal::Decimal;
use steadyinvest_store::testing::TestDatabase;
use steadyinvest_store::{Admission, Call, NewFact, NewMember, Profile, Store};
use uuid::Uuid;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn price(session: &str, value: &str) -> NewFact {
    NewFact {
        kind: "price".to_string(),
        period: session.to_string(),
        value: Decimal::from_str_exact(value).unwrap(),
        currency: "CHF".to_string(),
    }
}

fn profile() -> Profile {
    Profile {
        name: None,
        exchange: None,
        quote_currency: "CHF".to_string(),
        statement_currency: None,
        provider: "eodhd".to_string(),
        listing_subunit: None,
    }
}

async fn anna(store: &Store) -> Uuid {
    let id = Uuid::now_v7();
    let new = NewMember {
        id,
        name: "Anna".to_string(),
        name_key: "anna".to_string(),
        password_hash: "x".to_string(),
        access_level: "administrator",
        language: "en",
    };
    let now = at("2027-03-14T08:00:00Z");
    assert!(store.add_first_member(&new, b"t", now).await.unwrap());
    id
}

/// E04-REQ-02 — one run in the whole database, whoever starts it; the end frees the place.
#[tokio::test]
async fn a_second_run_starts_only_after_the_end_of_the_first() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let now = at("2027-03-14T08:00:00Z");
    assert!(!store.run_going().await.unwrap());
    let first = store.job().start_run("manual", None, now).await.unwrap();
    let first = first.unwrap();
    assert!(store.run_going().await.unwrap());
    let second = store.job().start_run("manual", None, now).await.unwrap();
    assert!(second.is_none());
    let id = first.id;
    let end = at("2027-03-14T08:01:00Z");
    let stop = Some("key_refused");
    store.job().end_run(first, stop, end).await.unwrap();
    assert!(!store.run_going().await.unwrap());
    let runs = store.last_runs(30).await.unwrap();
    assert_eq!(runs.len(), 1, "the refused one left nothing");
    assert_eq!((runs[0].id, runs[0].ended_at), (id, Some(end)));
    assert_eq!(runs[0].stop.as_deref(), stop);

    // A run that dies with its server frees the place too, and stays without an end.
    let died = store.job().start_run("manual", None, end).await.unwrap();
    drop(died.unwrap());
    let mut next = None;
    while next.is_none() {
        next = store.job().start_run("manual", None, end).await.unwrap();
    }
    db.remove().await;
}

/// E04-REQ-04, E04-REQ-06 — from the latest session that a run stored; before the first run, from
/// the first that a fetch stored, so that no hole stays behind a member's "Refresh price". A typed
/// price is no close.
#[tokio::test]
async fn a_security_starts_where_the_last_run_ended() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let now = at("2027-03-14T08:00:00Z");
    let anna = anna(&store).await;
    let since = async || {
        let all = store.job().securities_to_update().await.unwrap();
        assert!(all.len() <= 1, "{all:?}");
        all.into_iter().next().map(|s| s.since)
    };
    let fetched = async |fact: NewFact| {
        let facts = [fact];
        store
            .record_fetch("NESN.SW", &profile(), &facts, Some(anna), now)
            .await
            .unwrap();
    };
    store
        .record_fetch("NESN.SW", &profile(), &[], Some(anna), now)
        .await
        .unwrap();
    assert_eq!(since().await, None, "nobody follows it");
    store.watch("NESN.SW", anna, true, now).await.unwrap();
    let typed = [price("2027-03-13", "80")];
    store
        .record_facts("NESN.SW", &typed, "member", Some(anna), now)
        .await
        .unwrap();
    assert_eq!(since().await, Some(None));
    fetched(price("2027-03-01", "84")).await;
    fetched(price("2027-03-10", "85")).await;
    // The closes of a fetch do not count: until a run stores one, a run reaches 10 years back
    // (E04-REQ-06; lead, 2026-12-21).
    assert_eq!(since().await, Some(None));

    let run = store.job().start_run("manual", None, now).await.unwrap();
    let run = run.unwrap();
    let closes = ["2027-03-01", "2027-03-02", "2027-03-03"].map(|day| price(day, "84"));
    let stored = store
        .job()
        .record_facts(run.id, "NESN.SW", &closes, "eodhd", now)
        .await;
    assert!(stored.unwrap());
    assert_eq!(since().await, Some(Some("2027-03-03".to_string())));
    db.remove().await;
}

/// E04-REQ-10, 11, 12 and 15 — one count for runs and members, kept by the database.
#[tokio::test]
async fn the_budget_holds_for_runs_and_members_together() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let now = at("2027-03-14T08:00:00Z");
    let anna = anna(&store).await;
    let today = date(2027, 3, 14);
    let call = |calls, run| Call {
        then: 0,
        day: today,
        calls,
        run,
        at: now,
        default_budget: 20,
    };
    let run = store.job().start_run("manual", None, now).await.unwrap();
    let run = run.unwrap();
    let of_run = call(10, Some(run.id));
    let job = store.job();
    assert_eq!(job.admit_call(&of_run).await.unwrap(), Admission::Counted);
    store.save_daily_budget(12, anna, now).await.unwrap();
    let one = call(1, None);
    for expected in [
        Admission::Counted,
        Admission::Counted,
        Admission::OverBudget,
    ] {
        assert_eq!(store.admit_call(&one).await.unwrap(), expected);
    }
    let refused = job.admit_call(&call(1, Some(run.id))).await.unwrap();
    assert_eq!(refused, Admission::OverBudget);
    let day = store.day_of_calls(today, 20).await.unwrap();
    assert_eq!((day.budget, day.used, day.stopped), (12, 12, false));

    // The next day counts from zero. A stop holds for its day alone.
    let tomorrow = Call {
        day: date(2027, 3, 15),
        ..one
    };
    assert_eq!(
        store.admit_call(&tomorrow).await.unwrap(),
        Admission::Counted
    );
    job.stop_calls(tomorrow.day, now).await.unwrap();
    store.stop_calls(tomorrow.day, now).await.unwrap();
    assert_eq!(
        store.admit_call(&tomorrow).await.unwrap(),
        Admission::Stopped
    );
    let restarted = db.store().await;
    let kept = restarted.day_of_calls(tomorrow.day, 20).await.unwrap();
    assert_eq!((kept.used, kept.stopped), (1, true));
    db.remove().await;
}
