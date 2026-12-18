//! E03-REQ-106 to 116 — notes of a study and its earlier revisions, at the store.

use jiff::{SignedDuration, Timestamp};
use rust_decimal::Decimal;
use steadyinvest_store::testing::TestDatabase;
use steadyinvest_store::{
    Creation, NewFact, NewMember, NewNote, NewStudy, NoteAdded, Profile, Store,
};
use uuid::Uuid;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn profile(exchange: &str) -> Profile {
    Profile {
        name: Some("Example Foods SA".to_string()),
        exchange: Some(exchange.to_string()),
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

/// Anna, and a study of a security fetched with `profile("SW")`.
async fn study(store: &Store, now: Timestamp) -> (Uuid, Uuid) {
    let anna = Uuid::now_v7();
    let new = NewMember {
        id: anna,
        name: "Anna".to_string(),
        name_key: "anna".to_string(),
        password_hash: "x".to_string(),
        access_level: "studies",
        language: "en",
    };
    assert!(store.add_first_member(&new, b"t", now).await.unwrap());
    let facts = [fact("sales", "2025", "100"), fact("eps", "2025", "4")];
    store
        .record_fetch("NESN.SW", &profile("SW"), &facts, Some(anna), now)
        .await
        .unwrap();
    let new_study = NewStudy {
        symbol: "NESN.SW",
        from_facts: true,
        quote_currency: None,
        company_name: None,
        judgment: "{}",
    };
    let Creation::Created(id) = store.create_study(&new_study, anna, now).await.unwrap() else {
        panic!("not created");
    };
    (anna, id)
}

/// E03-REQ-114 — an earlier revision reads with the profile seen when it was written, not today's.
#[tokio::test]
async fn an_earlier_revision_reads_with_the_profile_of_then() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let now = at("2027-03-14T09:00:00Z");
    let (anna, id) = study(&store, now).await;
    let later = now + SignedDuration::from_hours(1);
    store
        .record_fetch("NESN.SW", &profile("VX"), &[], Some(anna), later)
        .await
        .unwrap();
    assert_eq!(
        store
            .study_at(id, 1)
            .await
            .unwrap()
            .unwrap()
            .exchange
            .as_deref(),
        Some("SW")
    );
    assert_eq!(
        store.study(id).await.unwrap().unwrap().exchange.as_deref(),
        Some("VX")
    );
    assert!(store.study_at(id, 2).await.unwrap().is_none());
    db.remove().await;
}

/// E03-REQ-108 — a note is corrected once: a second correction of it adds nothing.
#[tokio::test]
async fn a_note_is_corrected_only_once() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let now = at("2027-03-14T09:00:00Z");
    let (anna, id) = study(&store, now).await;
    let first = NewNote {
        text: "Margins look high.",
        concern: false,
        corrects: None,
        withdraw_corrected: false,
    };
    let NoteAdded::Added(earlier) = store.add_note(id, anna, &first, now).await.unwrap() else {
        panic!("not added");
    };
    let correction = NewNote {
        text: "Margins look normal.",
        corrects: Some(earlier),
        ..first
    };
    assert!(matches!(
        store.add_note(id, anna, &correction, now).await.unwrap(),
        NoteAdded::Added(_)
    ));
    assert_eq!(
        store.add_note(id, anna, &correction, now).await.unwrap(),
        NoteAdded::AlreadyCorrected
    );
    let notes = store.notes(id).await.unwrap();
    let corrections = notes.iter().filter(|n| n.corrects == Some(earlier)).count();
    assert_eq!((notes.len(), corrections), (2, 1));
    db.remove().await;
}
