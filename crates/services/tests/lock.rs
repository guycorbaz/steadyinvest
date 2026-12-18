//! E03-REQ-52 to 66 — one editor at a time: the input that keeps a lock, its end after 15 minutes
//! without input on the server's clock, the end of a lock by an administrator, a second tab, and
//! the lock state that open pages ask for. No test reaches EODHD.

mod common;

use common::eodhd::{Here, here};
use jiff::{SignedDuration, Timestamp};
use steadyinvest_services::{
    AccessLevel, Caller, Clock, Entry, IDLE, LockTaken, LockView, Refusal, StudyRequest, study_json,
};
use uuid::Uuid;

async fn fetched(here: &Here, bob: &Caller) -> Uuid {
    here.services.look_up(bob, "NESN.SW").await.unwrap();
    let request = StudyRequest {
        ticker: "NESN.SW".to_string(),
        ..Default::default()
    };
    here.services.create_study(bob, &request).await.unwrap().id
}

fn judgment(field: &str, value: &str) -> Entry {
    Entry::Judgment {
        field: field.to_string(),
        value: Some(value.to_string()),
    }
}

const FIELDS: [&str; 5] = [
    "judged_avg_high_pe",
    "judged_avg_low_pe",
    "estimated_high_eps",
    "estimated_low_eps",
    "projected_sales_growth_pct",
];

/// Five confirmed entries, one each minute; gives the lock with the version after them.
async fn five_entries(here: &Here, bob: &Caller, id: Uuid, mut lock: LockTaken) -> LockTaken {
    for (n, field) in FIELDS.iter().enumerate() {
        here.clock.advance(SignedDuration::from_mins(1));
        let value = (20 + n).to_string();
        let view = here
            .services
            .enter(bob, id, lock.token, lock.version, &judgment(field, &value))
            .await
            .unwrap();
        lock.version = view.stored.revision.number;
    }
    lock
}

async fn state(here: &Here, who: &Caller, id: Uuid, session: Option<Uuid>) -> LockView {
    here.services.lock_state(who, id, session).await.unwrap()
}

fn mins(n: i64) -> SignedDuration {
    SignedDuration::from_mins(n)
}

/// Done when, E03-REQ-55, E03-REQ-57, E03-REQ-58 — five entries, then only the poll: the lock ends
/// 15 minutes after the last entry, by nobody, and every entry is still there.
#[tokio::test]
async fn an_idle_lock_ends_after_15_minutes_without_input_and_keeps_every_entry() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let id = fetched(&here, &bob).await;
    let lock = here.services.take_lock(&bob, id).await.unwrap();
    let lock = five_entries(&here, &bob, id, lock).await;
    let last_entry = here.clock.now();

    // The poll of both pages, every 5 seconds for 14:55, is never input.
    for _ in 0..179 {
        here.clock.advance(SignedDuration::from_secs(5));
        let mine = state(&here, &bob, id, Some(lock.session)).await;
        let holder = mine.holder.expect("still held");
        assert_eq!(holder.last_input, Some(last_entry));
        assert_eq!(holder.ends_at, Some(last_entry + IDLE));
        assert!(mine.ended.is_none());
        state(&here, &carl, id, None).await;
    }
    here.clock.advance(SignedDuration::from_secs(5));
    assert_eq!(here.clock.now(), last_entry + IDLE);
    let mine = state(&here, &bob, id, Some(lock.session)).await;
    assert!(mine.holder.is_none());
    let ended = mine.ended.expect("ended");
    assert_eq!(
        (ended.at, ended.reason.as_str(), ended.by),
        (last_entry + IDLE, "idle", None)
    );

    // Nothing more is saved with that lock, and every confirmed entry is there.
    let late = here
        .services
        .enter(
            &bob,
            id,
            lock.token,
            lock.version,
            &judgment("judged_avg_high_pe", "1"),
        )
        .await;
    assert!(matches!(late, Err(Refusal::NoLock)), "{late:?}");
    let read = study_json(&here.services.study(&carl, id).await.unwrap());
    for (n, field) in FIELDS.iter().enumerate() {
        assert_eq!(read["judgment"]["values"][field], (20 + n).to_string());
    }
    assert!(read["editor"].is_null());
    // Another member may take it now.
    here.services.take_lock(&carl, id).await.unwrap();
    let sessions = here
        .db
        .shared_store()
        .await
        .edit_sessions(id)
        .await
        .unwrap();
    assert_eq!(sessions[0].reason.as_deref(), Some("idle"));
    assert_eq!(sessions[0].ended_at, Some(last_entry + IDLE));
    here.db.remove().await;
}

/// E03-REQ-57 — a release seen late is recorded at the time it happened, never at the time it was
/// seen; and an entry after the idle time does not keep the lock alive.
#[tokio::test]
async fn a_release_seen_late_ends_at_the_last_input_plus_15_minutes() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = fetched(&here, &bob).await;
    let lock = here.services.take_lock(&bob, id).await.unwrap();
    let started = here.clock.now();
    here.clock.advance(mins(40));
    let refused = here
        .services
        .enter(
            &bob,
            id,
            lock.token,
            lock.version,
            &judgment("judged_avg_low_pe", "9"),
        )
        .await;
    assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    let sessions = here
        .db
        .shared_store()
        .await
        .edit_sessions(id)
        .await
        .unwrap();
    assert_eq!(sessions[0].ended_at, Some(started + IDLE));
    assert_eq!(sessions[0].reason.as_deref(), Some("idle"));
    // The signal of a lock that ended is refused too.
    let signal = here.services.signal(&bob, id, lock.token).await;
    assert!(matches!(signal, Err(Refusal::NoLock)), "{signal:?}");
    here.db.remove().await;
}

/// E03-REQ-54, E03-REQ-55, E03-REQ-56 — signals keep the lock while keys are typed; one closer
/// than 15 seconds to the last input adds nothing; "Keep editing" moves the end; then only polls.
#[tokio::test]
async fn activity_signals_keep_the_lock_and_move_its_end() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = fetched(&here, &bob).await;
    let lock = here.services.take_lock(&bob, id).await.unwrap();
    let start = here.clock.now();

    // Keys typed for 14 minutes without a confirmed entry: a signal every 30 seconds.
    for _ in 0..28 {
        here.clock.advance(SignedDuration::from_secs(30));
        here.services.signal(&bob, id, lock.token).await.unwrap();
    }
    assert_eq!(here.clock.now(), start + mins(14));
    let mine = state(&here, &bob, id, Some(lock.session)).await;
    let holder = mine.holder.expect("kept by the signals");
    assert_eq!(holder.last_input, Some(start + mins(14)));
    // A page that sends too often: the input stays at the last one counted.
    here.clock.advance(SignedDuration::from_secs(10));
    here.services.signal(&bob, id, lock.token).await.unwrap();
    let holder = state(&here, &bob, id, None).await.holder.unwrap();
    assert_eq!(holder.last_input, Some(start + mins(14)));

    // E03-REQ-56 — two minutes before the end, the holder's page has the end time.
    let last = start + mins(14);
    here.clock.advance(mins(13) - SignedDuration::from_secs(10));
    let mine = state(&here, &bob, id, None).await;
    let ends = mine.holder.unwrap().ends_at.unwrap();
    assert_eq!(ends, last + IDLE);
    assert_eq!(ends.duration_since(mine.now), mins(2));
    // "Keep editing" is a signal: the end moves 15 minutes on.
    here.services.signal(&bob, id, lock.token).await.unwrap();
    let kept = here.clock.now();
    let mine = state(&here, &bob, id, None).await;
    assert_eq!(mine.holder.unwrap().ends_at, Some(kept + IDLE));
    // Then only the poll.
    here.clock.advance(IDLE - SignedDuration::from_secs(1));
    assert!(state(&here, &bob, id, None).await.holder.is_some());
    here.clock.advance(SignedDuration::from_secs(1));
    let mine = state(&here, &bob, id, Some(lock.session)).await;
    assert!(mine.holder.is_none());
    assert_eq!(mine.ended.unwrap().at, kept + IDLE);
    // Another member's token, or a wrong one, sends no signal.
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let lock = here.services.take_lock(&bob, id).await.unwrap();
    for (who, token) in [(&carl, lock.token), (&bob, Uuid::new_v4())] {
        let refused = here.services.signal(who, id, token).await;
        assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    }
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let refused = here.services.signal(&rita, id, lock.token).await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
    here.db.remove().await;
}

/// E03-REQ-61, E03-REQ-62, E03-REQ-63 — an administrator sees the holder's last input, ends the
/// session they confirmed and is named to the former holder; a studies member cannot.
#[tokio::test]
async fn an_administrator_ends_a_lock_and_the_former_holder_learns_who() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let id = fetched(&here, &bob).await;
    let lock = here.services.take_lock(&bob, id).await.unwrap();
    let lock = five_entries(&here, &bob, id, lock).await;
    let last = here.clock.now();
    here.clock.advance(mins(3));

    // What each level sees of the lock.
    let admin = state(&here, &here.anna, id, None).await.holder.unwrap();
    assert_eq!(
        (
            admin.name.as_str(),
            admin.you,
            admin.last_input,
            admin.session
        ),
        ("Bob", false, Some(last), Some(lock.session))
    );
    assert_eq!(admin.ends_at, None);
    for reader in [&carl, &rita] {
        let seen = state(&here, reader, id, None).await.holder.unwrap();
        assert_eq!(
            (seen.last_input, seen.session, seen.ends_at),
            (None, None, None)
        );
        assert_eq!(seen.since, lock_start(&here, id).await);
    }

    // A studies member may not end it; nor may anyone name another session.
    let refused = here.services.end_lock_of(&carl, id, lock.session).await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
    let refused = here
        .services
        .end_lock_of(&here.anna, id, Uuid::new_v4())
        .await;
    assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    assert!(state(&here, &bob, id, None).await.holder.is_some());

    let holder = here
        .services
        .end_lock_of(&here.anna, id, lock.session)
        .await
        .unwrap();
    assert_eq!(holder, "Bob");
    let ended_at = here.clock.now();
    let mine = state(&here, &bob, id, Some(lock.session)).await;
    assert!(mine.holder.is_none());
    let ended = mine.ended.unwrap();
    assert_eq!(
        (ended.at, ended.reason.as_str(), ended.by.as_deref()),
        (ended_at, "administrator", Some("Anna"))
    );
    // Only its own member learns how a session ended.
    assert!(
        state(&here, &carl, id, Some(lock.session))
            .await
            .ended
            .is_none()
    );
    let late = here
        .services
        .enter(
            &bob,
            id,
            lock.token,
            lock.version,
            &judgment("judged_avg_high_pe", "1"),
        )
        .await;
    assert!(matches!(late, Err(Refusal::NoLock)), "{late:?}");
    // Ended once: a second confirmation finds nothing to end.
    let again = here
        .services
        .end_lock_of(&here.anna, id, lock.session)
        .await;
    assert!(matches!(again, Err(Refusal::NoLock)), "{again:?}");
    let sessions = here
        .db
        .shared_store()
        .await
        .edit_sessions(id)
        .await
        .unwrap();
    assert_eq!(sessions[0].reason.as_deref(), Some("administrator"));
    here.db.remove().await;
}

async fn lock_start(here: &Here, id: Uuid) -> Timestamp {
    let sessions = here
        .db
        .shared_store()
        .await
        .edit_sessions(id)
        .await
        .unwrap();
    sessions.last().unwrap().started_at
}

/// E03-REQ-60 — the same member in a second tab takes the lock over; the first tab's session ends
/// `replaced` and its token no longer writes.
#[tokio::test]
async fn a_second_tab_takes_the_lock_over() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = fetched(&here, &bob).await;
    let first = here.services.take_lock(&bob, id).await.unwrap();
    // The second tab sees that Bob edits, in a session that is not its own.
    let seen = state(&here, &bob, id, None).await.holder.unwrap();
    assert!(seen.you);
    assert_eq!(seen.session, Some(first.session));
    here.clock.advance(mins(1));
    let second = here.services.take_lock(&bob, id).await.unwrap();
    assert_ne!(first.session, second.session);
    let first_tab = state(&here, &bob, id, Some(first.session)).await;
    assert_eq!(first_tab.holder.unwrap().session, Some(second.session));
    let ended = first_tab.ended.unwrap();
    assert_eq!(
        (ended.reason.as_str(), ended.by.as_deref()),
        ("replaced", Some("Bob"))
    );
    let refused = here
        .services
        .enter(
            &bob,
            id,
            first.token,
            first.version,
            &judgment("judged_avg_high_pe", "1"),
        )
        .await;
    assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    here.services
        .enter(
            &bob,
            id,
            second.token,
            second.version,
            &judgment("judged_avg_high_pe", "1"),
        )
        .await
        .unwrap();
    here.db.remove().await;
}

/// E03-REQ-64, E03-REQ-66 — the lock state gives readers the version and who saved it, and the
/// study they read is unchanged until they read it again.
#[tokio::test]
async fn the_lock_state_gives_the_version_and_who_saved_it() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let id = fetched(&here, &bob).await;
    let read = state(&here, &rita, id, None).await;
    assert_eq!((read.version, read.saved_by.as_str()), (1, "Bob"));
    assert!(read.holder.is_none());
    let lock = here.services.take_lock(&bob, id).await.unwrap();
    here.services
        .enter(
            &bob,
            id,
            lock.token,
            lock.version,
            &judgment("judged_avg_high_pe", "21"),
        )
        .await
        .unwrap();
    let read = state(&here, &rita, id, None).await;
    assert_eq!((read.version, read.saved_by.as_str()), (2, "Bob"));
    assert_eq!(read.now, here.clock.now());
    let unknown = here.services.lock_state(&rita, Uuid::new_v4(), None).await;
    assert!(matches!(unknown, Err(Refusal::UnknownStudy)), "{unknown:?}");
    here.db.remove().await;
}

/// INV-3, story check — two members type at once for a while: the revisions hold only the
/// holder's entries.
#[tokio::test]
async fn two_members_typing_at_once_leave_only_the_holders_entries() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let id = fetched(&here, &bob).await;
    let lock = here.services.take_lock(&bob, id).await.unwrap();
    let carl_tries = async {
        let mut refused = 0;
        for n in 0..60 {
            // Carl takes the lock if he can, and types with whatever he has.
            let token = match here.services.take_lock(&carl, id).await {
                Ok(l) => l.token,
                Err(_) => lock.token,
            };
            let version = state(&here, &carl, id, None).await.version;
            let value = (100 + n).to_string();
            match here
                .services
                .enter(
                    &carl,
                    id,
                    token,
                    version,
                    &judgment("judged_avg_low_pe", &value),
                )
                .await
            {
                Err(Refusal::NoLock | Refusal::StaleVersion) => refused += 1,
                other => panic!("Carl wrote: {other:?}"),
            }
        }
        refused
    };
    let bob_types = async {
        let mut version = lock.version;
        for n in 0..60 {
            here.clock.advance(SignedDuration::from_secs(5));
            let value = (10 + n).to_string();
            let view = here
                .services
                .enter(
                    &bob,
                    id,
                    lock.token,
                    version,
                    &judgment("judged_avg_high_pe", &value),
                )
                .await
                .unwrap();
            version = view.stored.revision.number;
        }
    };
    let (refused, ()) = tokio::join!(carl_tries, bob_types);
    assert_eq!(refused, 60);
    let authors = here
        .db
        .shared_store()
        .await
        .revision_authors(id)
        .await
        .unwrap();
    assert_eq!(authors.len(), 61);
    assert!(authors.iter().all(|(_, name, _)| name == "Bob"));
    here.db.remove().await;
}
