//! E03-REQ-106 to 114 — notes and concerns without the lock, corrections and withdrawals as new
//! records, the history of a study and an earlier revision with its verdict. Studies are typed by
//! hand on empty studies; no test reaches EODHD.

mod common;

use common::eodhd::{Here, here};
use jiff::SignedDuration;
use serde_json::Value;
use steadyinvest_services::{
    AccessLevel, Caller, Clock, Entry, HistoryItem, LockTaken, NoteView, Refusal, StudyRequest,
    notes_json, study_json,
};
use uuid::Uuid;

async fn hand(here: &Here, who: &Caller, ticker: &str) -> Uuid {
    let request = StudyRequest {
        ticker: ticker.to_string(),
        empty: true,
        currency: Some("CHF".to_string()),
        company_name: None,
    };
    here.services.create_study(who, &request).await.unwrap().id
}

fn judgment(field: &str, value: &str) -> Entry {
    Entry::Judgment {
        field: field.to_string(),
        value: Some(value.to_string()),
    }
}

/// One entry of the holder on the version it holds; gives the study.
async fn enter(here: &Here, who: &Caller, id: Uuid, lock: &mut LockTaken, entry: Entry) -> Value {
    let view = here
        .services
        .enter(who, id, lock.token, lock.version, &entry)
        .await
        .unwrap();
    lock.version = view.stored.revision.number;
    study_json(&view)
}

/// Five complete years, all checked, the four judgments, a price and a rationale: nothing blocks
/// the validation.
async fn complete(here: &Here, who: &Caller, id: Uuid, lock: &mut LockTaken) {
    let years = [2020, 2021, 2022, 2023, 2024];
    for (figure, values) in [
        ("sales", ["100", "110", "121", "133", "146"]),
        ("eps", ["4", "4.4", "4.8", "5.3", "5.8"]),
        ("high_price", ["80", "90", "95", "100", "110"]),
        ("low_price", ["50", "55", "60", "65", "70"]),
    ] {
        for (year, value) in years.iter().zip(values) {
            let typed = Entry::Figure {
                figure: figure.to_string(),
                year: *year,
                value: Some(value.to_string()),
            };
            enter(here, who, id, lock, typed).await;
            let checked = Entry::Check {
                figure: figure.to_string(),
                year: *year,
                checked: true,
            };
            enter(here, who, id, lock, checked).await;
        }
    }
    for (field, value) in [
        ("judged_avg_high_pe", "20"),
        ("judged_avg_low_pe", "10"),
        ("estimated_high_eps", "10"),
        ("estimated_low_eps", "5"),
    ] {
        enter(here, who, id, lock, judgment(field, value)).await;
    }
    let price = Entry::Price {
        value: "100".to_string(),
    };
    enter(here, who, id, lock, price).await;
    let rationale = Entry::Rationale {
        text: "Steady brand.".to_string(),
    };
    enter(here, who, id, lock, rationale).await;
}

fn find(notes: &[NoteView], id: Uuid) -> &NoteView {
    notes.iter().find(|n| n.note.id == id).unwrap()
}

/// The note added last.
fn last(notes: &[NoteView]) -> &NoteView {
    notes.last().unwrap()
}

/// E03-REQ-106, INV-3 — while Bob edits, Carl adds a note: stored with Carl and the time; Bob
/// keeps the lock and the version, and his next entry is saved. A read-only member is refused.
#[tokio::test]
async fn a_note_needs_no_lock_and_never_changes_the_study() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let id = hand(&here, &bob, "NOTE.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    enter(
        &here,
        &bob,
        id,
        &mut lock,
        judgment("judged_avg_high_pe", "20"),
    )
    .await;
    let version = lock.version;

    here.clock.advance(SignedDuration::from_mins(1));
    let notes = here
        .services
        .add_note(
            &carl,
            id,
            "  Margins look thin.\r\nWatch 2025.  ",
            false,
            None,
        )
        .await
        .unwrap();
    let note = last(&notes);
    assert_eq!(note.note.author, "Carl");
    assert_eq!(note.note.at, here.clock.now());
    assert_eq!(note.note.text, "Margins look thin.\nWatch 2025.");
    assert!(!note.note.concern && note.can_correct && !note.can_withdraw);

    // The study did not change: same version, Bob still edits and saves on it.
    let state = here.services.lock_state(&bob, id, None).await.unwrap();
    assert_eq!(state.version, version);
    assert!(state.holder.unwrap().you);
    enter(
        &here,
        &bob,
        id,
        &mut lock,
        judgment("judged_avg_low_pe", "10"),
    )
    .await;
    assert_eq!(lock.version, version + 1);

    // Bob reads Carl's note but may not correct it.
    let read = here.services.study(&bob, id).await.unwrap();
    assert_eq!(read.notes.len(), 1);
    assert!(!read.notes[0].can_correct);

    // Read-only: refused, and nothing is offered.
    let refused = here
        .services
        .add_note(&rita, id, "Hello", false, None)
        .await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
    let seen = here.services.study(&rita, id).await.unwrap();
    assert!(!seen.notes[0].can_correct && !seen.notes[0].can_withdraw);

    // An empty note, or one for no study.
    let empty = here.services.add_note(&carl, id, " \n ", false, None).await;
    assert!(matches!(empty, Err(Refusal::EmptyNote)), "{empty:?}");
    let nowhere = here
        .services
        .add_note(&carl, Uuid::now_v7(), "Hello", false, None)
        .await;
    assert!(matches!(nowhere, Err(Refusal::UnknownStudy)), "{nowhere:?}");
    here.db.remove().await;
}

/// E03-REQ-107, 108 — "Correct" writes a new note that names the earlier one, which stays; only
/// its author corrects it, once. Correcting an open concern withdraws it, with a record.
#[tokio::test]
async fn a_correction_is_a_new_note_that_names_the_earlier_one() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "NOTE.SW").await;
    let notes = here
        .services
        .add_note(&carl, id, "Debt is hihg.", true, None)
        .await
        .unwrap();
    let first = last(&notes).note.id;

    let refused = here
        .services
        .add_note(&bob, id, "Not mine.", false, Some(first))
        .await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
    let unknown = here
        .services
        .add_note(&carl, id, "Nothing.", false, Some(Uuid::now_v7()))
        .await;
    assert!(matches!(unknown, Err(Refusal::UnknownNote)), "{unknown:?}");

    here.clock.advance(SignedDuration::from_mins(2));
    let notes = here
        .services
        .add_note(&carl, id, "Debt is high.", true, Some(first))
        .await
        .unwrap();
    assert_eq!(notes.len(), 2);
    let earlier = find(&notes, first);
    let correction = last(&notes);
    assert_eq!(earlier.note.text, "Debt is hihg.", "the earlier note stays");
    assert_eq!(earlier.corrected_by, Some(correction.note.id));
    assert_eq!(correction.note.corrects, Some(first));
    assert!(!earlier.can_correct && correction.can_correct);
    // The corrected concern is withdrawn by its author; the correction is the open one.
    let withdrawal = earlier.note.withdrawal.as_ref().unwrap();
    assert_eq!(
        (withdrawal.by.as_str(), withdrawal.at),
        ("Carl", here.clock.now())
    );
    assert!(!earlier.open_concern() && correction.open_concern());

    let again = here
        .services
        .add_note(&carl, id, "Twice.", false, Some(first))
        .await;
    assert!(matches!(again, Err(Refusal::NoteCorrected)), "{again:?}");
    here.db.remove().await;
}

/// E03-REQ-109, 110, 112 — a concern stands beside the verdict, never blocks the validation, and
/// its author withdraws it: a record, the note stays. Nobody else may.
#[tokio::test]
async fn a_concern_does_not_block_and_its_author_withdraws_it() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "NOTE.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    complete(&here, &bob, id, &mut lock).await;

    let notes = here
        .services
        .add_note(&carl, id, "The price range is wide.", true, None)
        .await
        .unwrap();
    let concern = last(&notes).note.id;
    assert!(last(&notes).can_withdraw);
    let json = study_json(&here.services.study(&bob, id).await.unwrap());
    assert_eq!(json["notes"][0]["concern"], true);
    assert_eq!(json["notes"][0]["withdrawal"], Value::Null);
    assert_eq!(
        json["notes"][0]["can_withdraw"], false,
        "Bob is not the author"
    );

    // E03-REQ-112 — the validation is accepted while the concern is open.
    let validated = here
        .services
        .validate(&bob, id, lock.token, lock.version)
        .await
        .unwrap();
    assert_eq!(validated.state().code(), "validated");
    assert!(validated.notes[0].open_concern());

    let refused = here.services.withdraw_concern(&bob, id, concern).await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
    here.clock.advance(SignedDuration::from_mins(3));
    let notes = here
        .services
        .withdraw_concern(&carl, id, concern)
        .await
        .unwrap();
    let note = find(&notes, concern);
    assert_eq!(note.note.text, "The price range is wide.");
    let w = note.note.withdrawal.as_ref().unwrap();
    assert_eq!((w.by.as_str(), w.at), ("Carl", here.clock.now()));
    assert!(!note.open_concern() && !note.can_withdraw);
    let again = here.services.withdraw_concern(&carl, id, concern).await;
    assert!(matches!(again, Err(Refusal::NoOpenConcern)), "{again:?}");

    // A plain note is no concern.
    let notes = here
        .services
        .add_note(&carl, id, "Plain.", false, None)
        .await
        .unwrap();
    let plain = last(&notes).note.id;
    let not = here.services.withdraw_concern(&carl, id, plain).await;
    assert!(matches!(not, Err(Refusal::NoOpenConcern)), "{not:?}");
    let json = notes_json(&notes);
    assert_eq!(json[0]["withdrawal"]["for_closed_account"], false);
    here.db.remove().await;
}

/// E03-REQ-111 — the author's account is closed: an administrator withdraws the concern, and the
/// record names that administrator; another member is refused.
#[tokio::test]
async fn an_administrator_withdraws_the_concern_of_a_closed_account() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "NOTE.SW").await;
    let notes = here
        .services
        .add_note(&carl, id, "Too dear.", true, None)
        .await
        .unwrap();
    let concern = last(&notes).note.id;
    // While Carl's account is open, the administrator may not.
    let early = here
        .services
        .withdraw_concern(&here.anna, id, concern)
        .await;
    assert!(matches!(early, Err(Refusal::NotAllowed)), "{early:?}");

    let listed = here.services.members(&here.anna).await.unwrap();
    let carl_id = listed
        .iter()
        .find(|m| m.member.name == "Carl")
        .unwrap()
        .member
        .id;
    here.services
        .close_member(&here.anna, carl_id)
        .await
        .unwrap();
    let other = here.services.withdraw_concern(&bob, id, concern).await;
    assert!(matches!(other, Err(Refusal::NotAllowed)), "{other:?}");
    let offered = here.services.study(&here.anna, id).await.unwrap();
    assert!(offered.notes[0].can_withdraw);

    let notes = here
        .services
        .withdraw_concern(&here.anna, id, concern)
        .await
        .unwrap();
    let w = find(&notes, concern).note.withdrawal.as_ref().unwrap();
    assert_eq!(w.by, "Anna");
    assert_eq!(
        notes_json(&notes)[0]["withdrawal"]["for_closed_account"],
        true
    );
    here.db.remove().await;
}

/// E03-REQ-113, 114 — the history lists entries, a note, a validation and a withdrawal, newest
/// first, with who and when; an earlier revision reads as it was, with its verdict.
#[tokio::test]
async fn the_history_lists_every_change_and_an_earlier_revision_reads_as_it_was() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let id = hand(&here, &bob, "NOTE.SW").await;
    here.clock.advance(SignedDuration::from_mins(1));
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    complete(&here, &bob, id, &mut lock).await;
    let before = lock.version;
    let verdict_before =
        study_json(&here.services.study(&bob, id).await.unwrap())["verdict"].clone();

    here.clock.advance(SignedDuration::from_mins(1));
    let notes = here
        .services
        .add_note(&carl, id, "Check the debt.", true, None)
        .await
        .unwrap();
    let concern = last(&notes).note.id;
    here.clock.advance(SignedDuration::from_mins(1));
    here.services
        .validate(&bob, id, lock.token, lock.version)
        .await
        .unwrap();
    lock.version += 1;
    here.clock.advance(SignedDuration::from_mins(1));
    enter(
        &here,
        &bob,
        id,
        &mut lock,
        judgment("judged_avg_high_pe", "25"),
    )
    .await;
    here.clock.advance(SignedDuration::from_mins(1));
    here.services
        .withdraw_concern(&carl, id, concern)
        .await
        .unwrap();

    let history = here.services.history(&rita, id).await.unwrap();
    let head: Vec<String> = history
        .iter()
        .take(4)
        .map(|item| match item {
            HistoryItem::Revision(r) => format!(
                "{} {} {}",
                r.kind,
                r.target.as_deref().unwrap_or("-"),
                r.author
            ),
            HistoryItem::Note {
                author, concern, ..
            } => format!("note {concern} {author}"),
            HistoryItem::Withdrawal { by, author, .. } => format!("withdrawal {by} {author}"),
            HistoryItem::Archive(a) => format!("archive {} {}", a.archived, a.by),
            HistoryItem::Rereading(r) => format!("rereading {}", r.method_version),
            HistoryItem::RereadingConfirmed { by, .. } => format!("rereading confirmed {by}"),
        })
        .collect();
    assert_eq!(
        head,
        [
            "withdrawal Carl Carl",
            "entry judgment:judged_avg_high_pe Bob",
            "validation validation Bob",
            "note true Carl",
        ]
    );
    // Every revision is there, the first one last.
    let revisions = history
        .iter()
        .filter(|i| matches!(i, HistoryItem::Revision(_)))
        .count();
    assert_eq!(revisions as i32, lock.version);
    match history.last().unwrap() {
        HistoryItem::Revision(r) => assert_eq!((r.number, r.kind.as_str()), (1, "created")),
        other => panic!("{other:?}"),
    }

    // E03-REQ-114 — the revision before the validation: its judgments and its verdict, a draft
    // then, nobody editing, no notes.
    let old = here.services.revision(&rita, id, before).await.unwrap();
    let json = study_json(&old);
    assert_eq!(json["version"], before);
    assert_eq!(json["judgment"]["values"]["judged_avg_high_pe"], "20");
    assert_eq!(json["state"], "draft");
    assert_eq!(json["editor"], Value::Null);
    assert_eq!(json["verdict"], verdict_before);
    assert_eq!(json["notes"], serde_json::json!([]));
    // The validation revision reads as validated.
    let validated = here.services.revision(&rita, id, before + 1).await.unwrap();
    assert_eq!(study_json(&validated)["state"], "validated");
    // The first revision: an empty study, no price yet.
    let first = study_json(&here.services.revision(&rita, id, 1).await.unwrap());
    assert_eq!(first["price"], Value::Null);
    assert_eq!(first["years"], serde_json::json!([]));

    let none = here.services.revision(&rita, id, 999).await;
    assert!(matches!(none, Err(Refusal::UnknownRevision)), "{none:?}");
    let nowhere = here.services.revision(&rita, Uuid::now_v7(), 1).await;
    assert!(matches!(nowhere, Err(Refusal::UnknownStudy)), "{nowhere:?}");
    here.db.remove().await;
}

/// E03-REQ-20 — the list counts the notes of each study, corrections included.
#[tokio::test]
async fn the_list_counts_the_notes() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "NOTE.SW").await;
    hand(&here, &bob, "NONE.SW").await;
    let notes = here
        .services
        .add_note(&bob, id, "One.", false, None)
        .await
        .unwrap();
    here.services
        .add_note(&bob, id, "One, again.", false, Some(last(&notes).note.id))
        .await
        .unwrap();
    let lines = here.services.studies(&bob).await.unwrap();
    let count = |symbol: &str| {
        lines
            .iter()
            .find(|l| l.line.symbol == symbol)
            .unwrap()
            .line
            .notes
    };
    assert_eq!((count("NOTE.SW"), count("NONE.SW")), (2, 0));
    here.db.remove().await;
}
