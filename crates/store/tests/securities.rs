//! E03-REQ-09 to 15 — facts with their description and revisions, and the watchlist.

use jiff::{SignedDuration, Timestamp};
use rust_decimal::Decimal;
use steadyinvest_store::testing::TestDatabase;
use steadyinvest_store::{Creation, NewFact, NewMember, NewStudy, Profile, Store, WatchChange};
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
        listing_subunit: None,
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
        .record_fetch("NESN.SW", &profile(), &facts, None, first)
        .await
        .unwrap();
    let later = first + SignedDuration::from_hours(24);
    let again = [
        fact("sales", "2025", "91354"), // the same value, written otherwise
        fact("eps", "2025", "4.41"),
        fact("price", "2027-03-12", "84.50"),
    ];
    store
        .record_fetch("NESN.SW", &profile(), &again, None, later)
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
        .record_fetch("NESN.SW", &profile(), &facts, Some(anna), now)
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

fn new_study(symbol: &str, from_facts: bool) -> NewStudy<'_> {
    NewStudy {
        symbol,
        from_facts,
        quote_currency: None,
        company_name: None,
        judgment: "{}",
    }
}

/// E03-REQ-16, 17, 25, 26, 12 and 15 — one study per security, the facts it uses, and its line on
/// the watchlist.
#[tokio::test]
async fn a_study_uses_the_facts_of_its_creation_and_stays_on_the_watchlist() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let anna = anna(&store).await;
    let now = at("2027-03-14T09:00:00Z");
    assert_eq!(
        store
            .create_study(&new_study("NESN.SW", true), anna, now)
            .await
            .unwrap(),
        Creation::UnknownSecurity
    );
    let facts = [
        fact("sales", "2025", "100"),
        fact("eps", "2025", "4"),
        fact("price", "2027-03-12", "84.50"),
    ];
    store
        .record_fetch("NESN.SW", &profile(), &facts, Some(anna), now)
        .await
        .unwrap();
    let Creation::Created(id) = store
        .create_study(&new_study("NESN.SW", true), anna, now)
        .await
        .unwrap()
    else {
        panic!("not created");
    };
    assert_eq!(
        store
            .create_study(&new_study("NESN.SW", false), anna, now)
            .await
            .unwrap(),
        Creation::Existing(id)
    );
    let later = now + SignedDuration::from_hours(1);
    let again = [
        fact("sales", "2025", "110"),
        fact("price", "2027-03-13", "85"),
    ];
    store
        .record_fetch("NESN.SW", &profile(), &again, Some(anna), later)
        .await
        .unwrap();
    let study = store.study(id).await.unwrap().unwrap();
    let used: Vec<_> = study
        .facts
        .iter()
        .filter(|f| study.used.contains(&f.id))
        .map(|f| (f.kind.as_str(), f.revision))
        .collect();
    assert_eq!(used, [("eps", 1), ("sales", 1)], "price is not pinned");
    assert_eq!(study.revision.number, 1);
    assert_eq!(study.created_by, "Anna");
    assert_eq!(study.facts[0].author.as_deref(), Some("Anna"));

    assert_eq!(
        store
            .add_study_revision(id, "judgment", "{\"a\": 1}", None, anna, later)
            .await
            .unwrap(),
        Some(2)
    );
    let study = store.study(id).await.unwrap().unwrap();
    assert_eq!((study.revision.number, study.used.len()), (2, 2));
    assert_eq!(study.revision.judgment, "{\"a\": 1}");

    // Studied, so listed; removing it there leaves the study as it was.
    let lines = store.watchlist().await.unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(
        (lines[0].study, lines[0].followed_by.as_str()),
        (Some(id), "Anna")
    );
    assert_eq!(
        store.watch("NESN.SW", anna, true, later).await.unwrap(),
        WatchChange::Unchanged
    );
    assert_eq!(
        store.watch("NESN.SW", anna, false, later).await.unwrap(),
        WatchChange::Done
    );
    assert!(store.watchlist().await.unwrap().is_empty());
    assert_eq!(store.study(id).await.unwrap().unwrap(), study);
    db.remove().await;
}

/// E03-REQ-19 — an empty study of a security that no fetch brought needs its currency.
#[tokio::test]
async fn an_empty_study_needs_a_currency_when_nothing_describes_the_security() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let anna = anna(&store).await;
    let now = at("2027-03-14T09:00:00Z");
    assert_eq!(
        store
            .create_study(&new_study("ABC.SW", false), anna, now)
            .await
            .unwrap(),
        Creation::NoCurrency
    );
    let new = NewStudy {
        quote_currency: Some("CHF"),
        company_name: Some("Example"),
        ..new_study("ABC.SW", false)
    };
    let Creation::Created(id) = store.create_study(&new, anna, now).await.unwrap() else {
        panic!("not created");
    };
    let study = store.study(id).await.unwrap().unwrap();
    assert_eq!(
        (study.quote_currency.as_str(), study.company_name.as_deref()),
        ("CHF", Some("Example"))
    );
    assert!(study.used.is_empty() && study.facts.is_empty());
    assert_eq!(store.studies().await.unwrap().len(), 1);
    store.set_fold(anna, id, 3, true).await.unwrap();
    store.set_fold(anna, id, 1, true).await.unwrap();
    store.set_fold(anna, id, 1, false).await.unwrap();
    assert_eq!(store.folded(anna, id).await.unwrap(), [3]);
    db.remove().await;
}

#[tokio::test]
async fn a_study_created_after_a_removal_lists_the_security_again() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let anna = anna(&store).await;
    let now = at("2027-03-14T09:00:00Z");
    let hour = SignedDuration::from_hours(1);
    store
        .record_fetch("NESN.SW", &profile(), &[], Some(anna), now)
        .await
        .unwrap();
    let watch = |follow, at| store.watch("NESN.SW", anna, follow, at);
    assert_eq!(watch(true, now).await.unwrap(), WatchChange::Done);
    assert_eq!(watch(false, now + hour).await.unwrap(), WatchChange::Done);
    assert!(store.watchlist().await.unwrap().is_empty());
    let new = NewStudy {
        quote_currency: Some("CHF"),
        ..new_study("NESN.SW", false)
    };
    let created = store
        .create_study(&new, anna, now + hour * 2)
        .await
        .unwrap();
    assert!(matches!(created, Creation::Created(_)));
    assert_eq!(store.watchlist().await.unwrap().len(), 1);
    // Listed: following again changes nothing; a removal after the study hides it.
    assert_eq!(
        watch(true, now + hour * 3).await.unwrap(),
        WatchChange::Unchanged
    );
    assert_eq!(
        watch(false, now + hour * 4).await.unwrap(),
        WatchChange::Done
    );
    assert!(store.watchlist().await.unwrap().is_empty());
    db.remove().await;
}
