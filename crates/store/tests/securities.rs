//! E03-REQ-09 to 15 — facts with their description and revisions, and the watchlist.

use jiff::{SignedDuration, Timestamp};
use rust_decimal::Decimal;
use steadyinvest_store::testing::TestDatabase;
use steadyinvest_store::{NewFact, NewMember, Profile, Store, WatchChange};
use uuid::Uuid;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn profile() -> Profile {
    Profile {
        name: Some("Example Foods SA".to_string()),
        exchange: Some("SW".to_string()),
        quote_currency: "CHF".to_string(),
        statement_currency: Some("CHF".to_string()),
        provider: "eodhd".to_string(),
    }
}

fn fact(kind: &str, period: &str, value: &str) -> NewFact {
    NewFact {
        kind: kind.to_string(),
        period: period.to_string(),
        value: Decimal::from_str_exact(value).unwrap(),
        currency: "CHF".to_string(),
    }
}

async fn anna(store: &Store) -> Uuid {
    let id = Uuid::now_v7();
    let new = NewMember {
        id,
        name: "Anna".to_string(),
        name_key: "anna".to_string(),
        password_hash: "x".to_string(),
        access_level: "studies",
        language: "en",
    };
    assert!(
        store
            .add_first_member(&new, b"t", at("2027-03-14T08:00:00Z"))
            .await
            .unwrap()
    );
    id
}

#[tokio::test]
async fn a_changed_value_adds_a_revision_and_keeps_the_earlier_one() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let first = at("2027-03-14T08:00:00Z");
    let facts = [
        fact("sales", "2025", "91354.0"),
        fact("eps", "2025", "4.38"),
        fact("price", "2027-03-12", "84.50"),
    ];
    store
        .record_fetch("NESN.SW", &profile(), &facts, first)
        .await
        .unwrap();
    let later = first + SignedDuration::from_hours(24);
    let again = [
        fact("sales", "2025", "91354"), // the same value, written otherwise
        fact("eps", "2025", "4.41"),
        fact("price", "2027-03-12", "84.50"),
    ];
    store
        .record_fetch("NESN.SW", &profile(), &again, later)
        .await
        .unwrap();
    let stored = store.facts("NESN.SW").await.unwrap();
    let eps: Vec<_> = stored.iter().filter(|f| f.kind == "eps").collect();
    assert_eq!(eps.len(), 2);
    assert_eq!(
        (eps[0].revision, eps[0].value.to_string()),
        (1, "4.38".into())
    );
    assert_eq!(
        (eps[1].revision, eps[1].value.to_string()),
        (2, "4.41".into())
    );
    assert_eq!(eps[0].first_seen_at, first);
    assert_eq!(eps[1].first_seen_at, later);
    assert_eq!(stored.len(), 4, "{stored:?}");
    for f in &stored {
        assert_eq!((f.currency.as_str(), f.provider.as_str()), ("CHF", "eodhd"));
    }
    db.remove().await;
}

#[tokio::test]
async fn the_watchlist_keeps_who_added_and_who_removed() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let anna = anna(&store).await;
    let now = at("2027-03-14T09:00:00Z");
    assert_eq!(
        store.watch("NESN.SW", anna, true, now).await.unwrap(),
        WatchChange::UnknownSecurity
    );
    let facts = [
        fact("price", "2027-03-12", "84.50"),
        fact("price", "2027-03-11", "83"),
    ];
    store
        .record_fetch("NESN.SW", &profile(), &facts, now)
        .await
        .unwrap();
    assert!(store.watchlist().await.unwrap().is_empty());
    assert_eq!(
        store.watch("NESN.SW", anna, true, now).await.unwrap(),
        WatchChange::Done
    );
    assert_eq!(
        store.watch("NESN.SW", anna, true, now).await.unwrap(),
        WatchChange::Unchanged
    );
    let lines = store.watchlist().await.unwrap();
    assert_eq!(lines.len(), 1);
    let line = &lines[0];
    assert_eq!(line.symbol, "NESN.SW");
    assert_eq!(line.profile, Some(profile()));
    let price = line.price.as_ref().unwrap();
    assert_eq!(
        (price.value.to_string(), price.session_date.as_str()),
        ("84.50".to_string(), "2027-03-12")
    );
    assert_eq!((line.followed_by.as_str(), line.followed_at), ("Anna", now));

    let later = now + SignedDuration::from_hours(1);
    assert_eq!(
        store.watch("NESN.SW", anna, false, later).await.unwrap(),
        WatchChange::Done
    );
    assert!(store.watchlist().await.unwrap().is_empty());
    assert_eq!(store.facts("NESN.SW").await.unwrap().len(), 2, "facts stay");
    db.remove().await;
}

/// AD-10 — exact numbers: no column holds a floating point number.
#[tokio::test]
async fn no_column_holds_a_floating_point_number() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    assert_eq!(store.float_columns().await, Vec::<String>::new());
    db.remove().await;
}
