//! The scheduled run on the set clock (epic 4, story 3): off until a time is saved, once for each
//! day of the installation's zone, the same run as "Update now". No real sleep.

mod common;

use common::eodhd::{Here, here};
use jiff::{SignedDuration, Timestamp};
use steadyinvest_services::{AccessLevel, Clock, Refusal, Services};

/// Set the clock to this moment.
fn set(here: &Here, at: &str) {
    let now = here.clock.now();
    let to: Timestamp = at.parse().unwrap();
    here.clock.advance(to.duration_since(now));
}

/// Ask as the loop of the server does, and let a run that starts end.
async fn tick(services: &Services) -> bool {
    match services.scheduled_update().await.unwrap() {
        Some((_, run)) => {
            run.await.unwrap();
            true
        }
        None => false,
    }
}

/// Ask every `step` from `from` to `to`; the moments at which a run started.
async fn ticks(here: &Here, from: &str, to: &str, step: SignedDuration) -> Vec<Timestamp> {
    set(here, from);
    let end: Timestamp = to.parse().unwrap();
    let mut started = Vec::new();
    while here.clock.now() <= end {
        if tick(&here.services).await {
            started.push(here.clock.now());
        }
        here.clock.advance(step);
    }
    started
}

async fn scheduled(here: &Here) -> Vec<(String, Timestamp)> {
    let runs = here.services.update_state(&here.anna).await.unwrap().runs;
    let mut found: Vec<_> = runs
        .into_iter()
        .filter(|r| r.kind == "scheduled")
        .map(|r| (r.kind, r.started_at))
        .collect();
    found.reverse();
    found
}

async fn save(here: &Here, time: Option<&str>, zone: &str) {
    let saved = here.services.save_schedule(&here.anna, time, zone).await;
    saved.unwrap();
}

const TEN_MINUTES: SignedDuration = SignedDuration::from_mins(10);

/// E04-REQ-33 — nothing runs before an administrator saves a time.
#[tokio::test]
async fn a_fresh_installation_starts_no_scheduled_run() {
    let here = here().await;
    let started = ticks(
        &here,
        "2027-01-14T12:00:00Z",
        "2027-01-15T12:00:00Z",
        TEN_MINUTES,
    )
    .await;
    assert_eq!(started, []);
    assert!(
        here.services
            .update_state(&here.anna)
            .await
            .unwrap()
            .runs
            .is_empty()
    );
    let view = here.services.schedule(&here.anna).await.unwrap();
    assert_eq!(
        (view.time, view.zone.as_str(), view.next),
        (None, "Europe/Zurich", None)
    );
    here.db.remove().await;
}

/// E04-REQ-35, 36, 38 — 06:00 in Zurich is 05:00 UTC in winter: one run, the same as "Update now",
/// and no second one when the clock goes back an hour or the loop asks again.
#[tokio::test]
async fn the_run_starts_at_the_update_time_of_the_zone_once_a_day() {
    let here = here().await;
    set(&here, "2027-01-14T12:00:00Z");
    assert!(!tick(&here.services).await, "the loop starts watching");
    save(&here, Some("06:00"), "Europe/Zurich").await;
    let view = here.services.schedule(&here.anna).await.unwrap();
    assert_eq!(
        view.time.map(|t| t.to_string()).as_deref(),
        Some("06:00:00")
    );
    let next = view.next.unwrap();
    assert_eq!(
        (next.0.to_string(), next.1.to_string()),
        ("2027-01-15".into(), "06:00:00".into())
    );

    set(&here, "2027-01-15T04:59:59Z");
    assert!(!tick(&here.services).await);
    here.clock.advance(SignedDuration::from_secs(1));
    assert!(tick(&here.services).await, "05:00 UTC is 06:00 in Zurich");
    assert!(!tick(&here.services).await, "once");
    let runs = here.services.update_state(&here.anna).await.unwrap().runs;
    assert_eq!(runs[0].kind, "scheduled");
    assert_eq!(
        runs[0].stop.as_deref(),
        Some("no_key"),
        "the run of story 1"
    );
    // A clock set back an hour, then forward again: the day is served.
    here.clock.advance(SignedDuration::from_hours(-1));
    let again = ticks(
        &here,
        "2027-01-15T04:30:00Z",
        "2027-01-15T06:00:00Z",
        TEN_MINUTES,
    )
    .await;
    assert_eq!(again, []);
    let next = here
        .services
        .schedule(&here.anna)
        .await
        .unwrap()
        .next
        .unwrap();
    assert_eq!(next.0.to_string(), "2027-01-16");
    // A time moved later on a day already served brings no second run that day.
    save(&here, Some("08:00"), "Europe/Zurich").await;
    let next = here
        .services
        .schedule(&here.anna)
        .await
        .unwrap()
        .next
        .unwrap();
    assert_eq!(
        (next.0.to_string(), next.1.to_string()),
        ("2027-01-16".into(), "08:00:00".into())
    );
    let later = ticks(
        &here,
        "2027-01-15T06:00:00Z",
        "2027-01-15T23:00:00Z",
        TEN_MINUTES,
    )
    .await;
    assert_eq!(later, []);
    // A clock that jumps three days forward runs once, for the day it lands on.
    let jumped = ticks(
        &here,
        "2027-01-18T09:00:00Z",
        "2027-01-18T10:00:00Z",
        TEN_MINUTES,
    )
    .await;
    assert_eq!(
        jumped,
        ["2027-01-18T09:00:00Z".parse::<Timestamp>().unwrap()]
    );
    assert_eq!(scheduled(&here).await.len(), 2);
    here.db.remove().await;
}

/// E04-REQ-36 — 02:30 on the night the clocks go forward arrives as 03:30, on the night the hour
/// repeats the first time: exactly one run each night, never two, never none.
#[tokio::test]
async fn a_change_of_the_clocks_gives_one_run_each_night() {
    let here = here().await;
    set(&here, "2027-03-27T12:00:00Z");
    tick(&here.services).await;
    save(&here, Some("02:30"), "Europe/Zurich").await;
    let spring = ticks(
        &here,
        "2027-03-27T22:00:00Z",
        "2027-03-28T05:00:00Z",
        TEN_MINUTES,
    )
    .await;
    assert_eq!(
        spring,
        ["2027-03-28T01:30:00Z".parse::<Timestamp>().unwrap()]
    );

    // The clock jumps to the eve, whose run it gives at once; then the night of the repeated hour.
    let eve = ticks(
        &here,
        "2027-10-30T12:00:00Z",
        "2027-10-30T12:00:00Z",
        TEN_MINUTES,
    )
    .await;
    assert_eq!(eve.len(), 1);
    let autumn = ticks(
        &here,
        "2027-10-30T21:00:00Z",
        "2027-10-31T05:00:00Z",
        TEN_MINUTES,
    )
    .await;
    assert_eq!(
        autumn,
        ["2027-10-31T00:30:00Z".parse::<Timestamp>().unwrap()]
    );
    assert_eq!(scheduled(&here).await.len(), 3);
    here.db.remove().await;
}

/// E04-REQ-02, 36 — a run going at the update time: the scheduled run starts once it has ended,
/// under the same one-run-at-a-time rule.
#[tokio::test]
async fn a_run_going_at_the_update_time_delays_the_scheduled_one() {
    let here = here().await;
    set(&here, "2027-01-14T12:00:00Z");
    tick(&here.services).await;
    save(&here, Some("06:00"), "Europe/Zurich").await;
    set(&here, "2027-01-15T04:00:00Z");
    // A run of another server, or one that this server holds: the same lock.
    let job = here.db.shared_store().await.job().clone();
    let going = job
        .start_run("manual", None, here.clock.now())
        .await
        .unwrap()
        .unwrap();
    let waiting = ticks(
        &here,
        "2027-01-15T05:00:00Z",
        "2027-01-15T05:30:00Z",
        TEN_MINUTES,
    )
    .await;
    assert_eq!(waiting, []);
    // The next run is still today's: it starts once the other ends.
    let next = here.services.schedule(&here.anna).await.unwrap().next;
    let next = next.map(|(day, time)| (day.to_string(), time.to_string()));
    assert_eq!(next, Some(("2027-01-15".into(), "06:00:00".into())));
    job.end_run(going, None, here.clock.now()).await.unwrap();
    assert!(tick(&here.services).await, "once the other has ended");
    assert!(!tick(&here.services).await);
    assert_eq!(scheduled(&here).await.len(), 1);
    here.db.remove().await;
}

/// E04-REQ-37 — off before the update time: no run, and the page says "Off". Off while a run goes:
/// that run ends as it would, and none follows.
#[tokio::test]
async fn scheduling_turned_off_starts_no_further_run() {
    let here = here().await.with_key().await;
    set(&here, "2027-01-14T12:00:00Z");
    tick(&here.services).await;
    save(&here, Some("06:00"), "Europe/Zurich").await;
    set(&here, "2027-01-15T05:00:00Z");
    let (_, run) = here.services.scheduled_update().await.unwrap().unwrap();
    save(&here, None, "Europe/Zurich").await;
    run.await.unwrap();
    let runs = here.services.update_state(&here.anna).await.unwrap().runs;
    assert_eq!(
        (runs[0].kind.as_str(), runs[0].stop.as_deref()),
        ("scheduled", None)
    );
    let view = here.services.schedule(&here.anna).await.unwrap();
    assert_eq!(
        (view.time, view.next, view.zone.as_str()),
        (None, None, "Europe/Zurich")
    );
    let none = ticks(
        &here,
        "2027-01-16T04:00:00Z",
        "2027-01-17T06:00:00Z",
        TEN_MINUTES,
    )
    .await;
    assert_eq!(none, []);
    here.db.remove().await;
}

/// A time saved after its arrival waits for the next day; a server that was stopped at the update
/// time does not start it on its own start: story 5 catches up (E04-REQ-56).
#[tokio::test]
async fn a_time_that_arrived_before_the_save_or_the_start_waits_for_the_next_day() {
    let here = here().await;
    set(&here, "2027-01-15T07:00:00Z");
    tick(&here.services).await;
    save(&here, Some("06:00"), "Europe/Zurich").await;
    assert!(!tick(&here.services).await, "06:00 had passed");
    let next = here
        .services
        .schedule(&here.anna)
        .await
        .unwrap()
        .next
        .unwrap();
    assert_eq!(next.0.to_string(), "2027-01-16");

    // Another server on the same database starts after the next 06:00.
    let other = Services::new(
        here.db.shared_store().await,
        here.clock.clone(),
        here.db.private_folder.clone(),
    )
    .unwrap();
    set(&here, "2027-01-16T05:30:00Z");
    assert!(!tick(&other).await, "it did not watch 06:00 arrive");
    set(&here, "2027-01-17T05:00:00Z");
    assert!(tick(&other).await);
    assert_eq!(scheduled(&here).await.len(), 1);
    here.db.remove().await;
}

/// E04-REQ-35 — the zone counts the days and the time: 06:00 in New York is 11:00 UTC in winter.
#[tokio::test]
async fn another_zone_moves_the_run() {
    let here = here().await;
    set(&here, "2027-01-14T12:00:00Z");
    tick(&here.services).await;
    save(&here, Some("06:00"), "America/New_York").await;
    let started = ticks(
        &here,
        "2027-01-15T04:00:00Z",
        "2027-01-15T12:00:00Z",
        TEN_MINUTES,
    )
    .await;
    assert_eq!(
        started,
        ["2027-01-15T11:00:00Z".parse::<Timestamp>().unwrap()]
    );
    here.db.remove().await;
}

/// Levels, and what is not a time or a zone: refused, nothing saved.
#[tokio::test]
async fn only_an_administrator_saves_a_valid_schedule() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let refused = here
        .services
        .save_schedule(&bob, Some("06:00"), "Europe/Zurich")
        .await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
    assert!(matches!(
        here.services.schedule(&bob).await,
        Err(Refusal::NotAllowed)
    ));
    for time in ["25:00", "6:00", "06:00:00", ""] {
        let refused = here
            .services
            .save_schedule(&here.anna, Some(time), "Europe/Zurich");
        assert!(matches!(refused.await, Err(Refusal::InvalidTime)), "{time}");
    }
    for zone in ["Mars/Olympus", "", "+01:00"] {
        let refused = here.services.save_schedule(&here.anna, Some("06:00"), zone);
        assert!(
            matches!(refused.await, Err(Refusal::InvalidTimeZone)),
            "{zone}"
        );
    }
    let view = here.services.schedule(&here.anna).await.unwrap();
    assert_eq!((view.time, view.zone.as_str()), (None, "Europe/Zurich"));
    here.db.remove().await;
}

/// Saved again unchanged while a run holds the line at the update time: today's run is not put
/// off to tomorrow, as a time saved anew would be (review of PR #328).
#[tokio::test]
async fn a_schedule_saved_again_unchanged_keeps_the_run_of_the_day() {
    let here = here().await;
    set(&here, "2027-01-14T12:00:00Z");
    tick(&here.services).await;
    save(&here, Some("06:00"), "Europe/Zurich").await;
    set(&here, "2027-01-15T04:00:00Z");
    let job = here.db.shared_store().await.job().clone();
    let going = job
        .start_run("manual", None, here.clock.now())
        .await
        .unwrap()
        .unwrap();
    set(&here, "2027-01-15T05:00:00Z");
    assert!(!tick(&here.services).await, "the line is held");
    set(&here, "2027-01-15T05:20:00Z");
    save(&here, Some("06:00"), "Europe/Zurich").await;
    job.end_run(going, None, here.clock.now()).await.unwrap();
    assert!(tick(&here.services).await, "06:00 of today still counts");
    assert_eq!(scheduled(&here).await.len(), 1);
    // Changed, it counts from its next arrival.
    save(&here, Some("06:10"), "Europe/Zurich").await;
    let view = here.services.schedule(&here.anna).await.unwrap();
    assert_eq!(view.next.unwrap().0.to_string(), "2027-01-16");
    here.db.remove().await;
}

/// A saved zone that this server no longer knows: no scheduled run, the page is told, and the days
/// are still counted (in Europe/Zurich).
#[tokio::test]
async fn an_unknown_saved_zone_starts_nothing_and_is_named() {
    let here = here().await;
    set(&here, "2027-01-14T12:00:00Z");
    tick(&here.services).await;
    here.db
        .run_as_owner(
            "INSERT INTO update_schedules (id, update_time, time_zone, author_id, saved_at) \
             SELECT gen_random_uuid(), '06:00', 'Mars/Olympus', id, '2027-01-14T12:00:00Z' \
             FROM members LIMIT 1",
        )
        .await;
    let view = here.services.schedule(&here.anna).await.unwrap();
    assert_eq!(
        (view.zone.as_str(), view.zone_known, view.next),
        ("Mars/Olympus", false, None)
    );
    let none = ticks(
        &here,
        "2027-01-15T04:00:00Z",
        "2027-01-15T06:00:00Z",
        TEN_MINUTES,
    )
    .await;
    assert_eq!(none, []);
    let today = here.services.today().await.unwrap();
    assert_eq!(today.to_string(), "2027-01-15");
    save(&here, Some("06:00"), "Europe/Zurich").await;
    assert!(here.services.schedule(&here.anna).await.unwrap().zone_known);
    here.db.remove().await;
}
