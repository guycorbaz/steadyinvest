//! The scheduled run on the set clock (epic 4, story 3): off until a time is saved, once for each
//! day of the installation's zone, the same run as "Update now". No real sleep.

mod common;

use common::eodhd::{Here, bars, closes, fundamentals, here};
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

/// A time saved after its arrival waits for the next day.
#[tokio::test]
async fn a_time_that_arrived_before_the_save_waits_for_the_next_day() {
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
    set(&here, "2027-01-16T05:00:00Z");
    assert!(tick(&here.services).await);
    assert_eq!(scheduled(&here).await.len(), 1);
    here.db.remove().await;
}

/// Another server on the same database, with the stand-in and the key of this one.
async fn other_server(here: &Here) -> Services {
    let other = Services::new(
        here.db.shared_store().await,
        here.clock.clone(),
        here.db.private_folder.clone(),
        &here.eodhd.address,
    )
    .unwrap();
    other.with_eodhd_at(&here.eodhd.address, here.pace.clone())
}

/// E04-REQ-56, 57, 58, 60 — a server stopped for three days starts after the update time: one run
/// at once, one request for each security and each rate from its latest stored session, the
/// sessions stored oldest first, and the log names the first and the last session it brought. It
/// runs once, also when a second server starts beside it.
#[tokio::test]
async fn a_server_stopped_for_three_days_catches_up_at_once() {
    let here = here().await.with_key().await;
    set(&here, "2027-01-14T12:00:00Z");
    let mut company = fundamentals("Example Pharma SA", "USD", "900");
    company["General"]["CurrencyCode"] = serde_json::json!("CHF");
    here.eodhd.serve("NOVN.SW", company, bars("84.50"));
    here.services.look_up(&here.anna, "NOVN.SW").await.unwrap();
    here.services.follow(&here.anna, "NOVN.SW").await.unwrap();
    save(&here, Some("06:00"), "Europe/Zurich").await;
    let before = [("2027-01-13", "84.00"), ("2027-01-14", "84.50")];
    here.eodhd.serve_prices("NOVN.SW", closes(&before));
    let rates = [("2027-01-13", "0.9010"), ("2027-01-14", "0.9020")];
    here.eodhd.serve_prices("USDCHF.FOREX", closes(&rates));
    set(&here, "2027-01-15T05:00:00Z");
    assert!(tick(&here.services).await, "the run of the 15th");

    // The server stops; the stand-in has three sessions more, in no order.
    let missed = [
        ("2027-01-14", "84.50"),
        ("2027-01-19", "86.00"),
        ("2027-01-15", "85.00"),
        ("2027-01-18", "85.50"),
    ];
    here.eodhd.serve_prices("NOVN.SW", closes(&missed));
    let missed = [
        ("2027-01-14", "0.9020"),
        ("2027-01-15", "0.9030"),
        ("2027-01-18", "0.9040"),
        ("2027-01-19", "0.9050"),
    ];
    here.eodhd.serve_prices("USDCHF.FOREX", closes(&missed));
    set(&here, "2027-01-19T08:00:00Z");
    let (first, second) = (other_server(&here).await, other_server(&here).await);
    let seen = here.eodhd.seen().len();
    // Both start: one run, whichever wins the lock.
    let (a, b) = tokio::join!(first.scheduled_update(), second.scheduled_update());
    let started: Vec<_> = [a.unwrap(), b.unwrap()].into_iter().flatten().collect();
    assert_eq!(started.len(), 1, "one run at once");
    for (_, run) in started {
        run.await.unwrap();
    }
    assert!(!tick(&first).await, "the day is served");
    assert!(!tick(&second).await);
    let asked: Vec<_> = here.eodhd.seen()[seen..]
        .iter()
        .map(|s| (s.path.clone(), s.from.clone()))
        .collect();
    let from = Some("2027-01-14".to_string());
    assert_eq!(
        asked,
        [
            ("splits/NOVN.SW".to_string(), Some("1900-01-01".to_string())),
            ("eod/NOVN.SW".to_string(), from.clone()),
            ("eod/USDCHF.FOREX".to_string(), from),
        ]
    );
    let runs = here.services.update_state(&here.anna).await.unwrap().runs;
    assert_eq!(
        (runs[0].kind.as_str(), runs[0].stop.as_deref()),
        ("scheduled", None)
    );
    let (first, last) = runs[0].sessions.unwrap();
    assert_eq!(
        (first.to_string(), last.to_string()),
        ("2027-01-15".into(), "2027-01-19".into())
    );
    let store = here.db.shared_store().await;
    for (table, kind) in [("facts", "kind = 'price'"), ("exchange_rates", "true")] {
        let disorder = format!(
            "SELECT FROM (SELECT {period}, lag({period}) OVER (ORDER BY id) AS before \
             FROM {table} WHERE run_id = '{run}' AND {kind}) x WHERE before >= {period}",
            period = if table == "facts" {
                "period::date"
            } else {
                "session_date"
            },
            run = runs[0].id,
        );
        assert_eq!(
            store.run_as_application(&disorder).await.unwrap(),
            0,
            "{table}"
        );
    }
    let brought = format!(
        "SELECT FROM exchange_rates WHERE run_id = '{}' AND revision = 1",
        runs[0].id
    );
    assert_eq!(store.run_as_application(&brought).await.unwrap(), 3);
    here.db.remove().await;
}

/// E04-REQ-56 — a scheduled run cut with its server, without an end or stopped with it, did not
/// serve its day: the next start runs it. One that ended, also on a stop of the provider, did.
#[tokio::test]
async fn a_scheduled_run_cut_with_its_server_runs_again_at_the_start() {
    let here = here().await;
    set(&here, "2027-01-14T12:00:00Z");
    save(&here, Some("06:00"), "Europe/Zurich").await;
    let job = here.db.shared_store().await.job().clone();
    let day = |text: &str| text.parse::<jiff::civil::Date>().unwrap();
    for (date, at, stop, again) in [
        ("2027-01-15", "2027-01-15T05:00:00Z", None, true),
        (
            "2027-01-16",
            "2027-01-16T05:00:00Z",
            Some("server_stopped"),
            true,
        ),
        (
            "2027-01-17",
            "2027-01-17T05:00:00Z",
            Some("budget_reached"),
            false,
        ),
        ("2027-01-18", "2027-01-18T05:00:00Z", Some("server"), false),
    ] {
        set(&here, at);
        let now = here.clock.now();
        let cut = job.start_run_for("scheduled", None, Some(day(date)), now);
        let cut = cut.await.unwrap().expect("the place is free");
        match stop {
            // Its server died: the connection of the lock goes with it.
            None => drop(cut),
            Some(stop) => job.end_run(cut, Some(stop), now).await.unwrap(),
        }
        let store = here.db.shared_store().await;
        while store.run_going().await.unwrap() {
            tokio::task::yield_now().await;
        }
        here.clock.advance(SignedDuration::from_hours(2));
        let other = other_server(&here).await;
        assert_eq!(tick(&other).await, again, "{date}");
        assert!(!tick(&other).await, "{date}: once");
    }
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

/// E04-REQ-116 — with the calls of the day at the budget, the scheduled run still starts, where a
/// run asked by hand is refused (E04-REQ-115), and it ends as `budget_reached` in the log.
#[tokio::test]
async fn a_scheduled_run_starts_with_the_budget_spent_and_ends_as_budget_reached() {
    let here = here().await.with_key().await;
    here.empty_study("A.SW").await;
    here.eodhd
        .serve_prices("A.SW", closes(&[("2027-01-13", "50")]));
    set(&here, "2027-01-14T12:00:00Z");
    save(&here, Some("06:00"), "Europe/Zurich").await;
    set(&here, "2027-01-15T04:00:00Z");
    here.services.update_one(&here.anna, "A.SW").await.unwrap();
    let used = here
        .services
        .update_state(&here.anna)
        .await
        .unwrap()
        .calls_today;
    here.services
        .save_daily_budget(&here.anna, used)
        .await
        .unwrap();
    let refused = here.services.start_update(&here.anna).await;
    assert!(
        matches!(refused, Err(Refusal::DailyBudgetReached { .. })),
        "{:?}",
        refused.err()
    );

    set(&here, "2027-01-15T05:00:00Z");
    assert!(tick(&here.services).await, "it starts");
    let runs = here.services.update_state(&here.anna).await.unwrap().runs;
    assert_eq!(
        (runs[0].kind.as_str(), runs[0].stop.as_deref()),
        ("scheduled", Some("budget_reached"))
    );
    here.db.remove().await;
}
