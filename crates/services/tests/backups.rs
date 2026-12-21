//! Backups each night and on demand, with a set clock.

mod common;

use common::{PASSWORD, caller, installation, member, set_up, sign_in};
use jiff::SignedDuration;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;
use steadyinvest_services::{
    AccessLevel, Backups, Encryption, Kind, MailSettings, Refusal, STOPPED, Services,
};
use steadyinvest_store::testing::TestDatabase;

/// 31 nights would take long with the real tool; `store` tests that one.
fn quick(real: Backups) -> Backups {
    let tools = real.folder.join("tools");
    std::fs::create_dir(&tools).unwrap();
    let tool = tools.join("pg_dump");
    std::fs::write(&tool, "#!/bin/sh\necho data\n").unwrap();
    std::fs::set_permissions(&tool, PermissionsExt::from_mode(0o755)).unwrap();
    Backups {
        tools: Some(tools),
        ..real
    }
}

/// A pg_dump that waits until the test creates the file given with it.
fn waiting(real: Backups) -> (Backups, PathBuf) {
    let backups = quick(real);
    let go = backups.folder.join("go");
    let tool = backups.tools.clone().unwrap().join("pg_dump");
    let script = format!(
        "#!/bin/sh\nwhile [ ! -e '{}' ]; do sleep 0.05; done\necho data\n",
        go.display()
    );
    std::fs::write(&tool, script).unwrap();
    (backups, go)
}

/// E02-REQ-25 and 36
#[tokio::test]
async fn thirty_nights_are_kept_and_requested_backups_stay() {
    let (db, services, clock) = installation().await;
    let backups = quick(db.backups());
    let services = services.with_backups(backups.clone());
    assert!(
        services.nightly_backup().await.unwrap().is_none(),
        "nothing to save yet"
    );
    let anna = caller(&services, &set_up(&services).await).await;

    // The clock starts at 08:00: the last night is made up for, once.
    let first = services.nightly_backup().await.unwrap().unwrap();
    assert!(services.nightly_backup().await.unwrap().is_none());
    let requested = services.request_backup(&anna).await.unwrap();
    for _ in 0..30 {
        // 00:00 UTC: before 03:00 in Zurich, in winter and in summer (E04-REQ-39).
        clock.advance(SignedDuration::from_hours(16));
        assert!(services.nightly_backup().await.unwrap().is_none());
        clock.advance(SignedDuration::from_hours(8));
        services.nightly_backup().await.unwrap().unwrap();
    }
    let files = backups.list().await.unwrap();
    let nightly: Vec<_> = files.iter().filter(|f| f.kind == Kind::Nightly).collect();
    assert_eq!(nightly.len(), 30);
    assert!(!files.contains(&first), "the oldest is gone");
    assert!(files.contains(&requested));
    db.remove().await;
}

/// E04-REQ-39 — the nightly backup is due at 03:00 in the installation's zone: Europe/Zurich
/// until an administrator saves one, then the saved zone.
#[tokio::test]
async fn the_nightly_backup_follows_the_installation_zone() {
    let (db, services, clock) = installation().await;
    let services = services.with_backups(quick(db.backups()));
    let anna = caller(&services, &set_up(&services).await).await;
    // 08:00 UTC on 14.03.2027: the night is made up for.
    services.nightly_backup().await.unwrap().unwrap();
    // 03:00 in Tokyo is 18:00 UTC; Zurich waits until 02:00 UTC.
    clock.advance(SignedDuration::from_hours(10));
    assert!(services.nightly_backup().await.unwrap().is_none());
    services
        .save_schedule(&anna, None, "Asia/Tokyo")
        .await
        .unwrap();
    assert!(services.nightly_backup().await.unwrap().is_some());
    assert!(services.nightly_backup().await.unwrap().is_none());
    // Back to Zurich: the backup of 18:00 UTC serves its night there too, until 02:00 UTC.
    services
        .save_schedule(&anna, None, "Europe/Zurich")
        .await
        .unwrap();
    clock.advance(SignedDuration::from_hours(7)); // 01:00 UTC
    assert!(services.nightly_backup().await.unwrap().is_none());
    clock.advance(SignedDuration::from_hours(1));
    assert!(services.nightly_backup().await.unwrap().is_some());
    db.remove().await;
}

/// E02-REQ-30 and 36
#[tokio::test]
async fn a_failure_is_shown_with_its_reason_and_tried_again_after_an_hour() {
    let (db, services, clock) = installation().await;
    let services = services.with_backups(quick(db.backups()));
    let anna = caller(&services, &set_up(&services).await).await;
    assert!(services.backup_state(&anna).await.unwrap().last.is_none());
    let mode = |mode| {
        std::fs::set_permissions(&db.folder, PermissionsExt::from_mode(mode)).unwrap();
    };
    mode(0o555);
    assert!(matches!(
        services.nightly_backup().await,
        Err(Refusal::Backup(_))
    ));
    assert!(
        services.nightly_backup().await.unwrap().is_none(),
        "not every minute"
    );
    assert!(matches!(
        services.request_backup(&anna).await,
        Err(Refusal::Backup(_))
    ));
    let state = services.backup_state(&anna).await.unwrap();
    let reason = state.last.unwrap().result.unwrap_err();
    assert!(reason.contains("ermission"), "{reason}");
    assert!(state.files.unwrap().is_empty());
    mode(0o755);
    clock.advance(SignedDuration::from_hours(1));
    let file = services.nightly_backup().await.unwrap().unwrap();
    let state = services.backup_state(&anna).await.unwrap();
    assert_eq!(state.last.unwrap().result, Ok(file.name));
    db.remove().await;
}

/// E02-REQ-25 (secrets) and 37
#[tokio::test]
async fn only_an_administrator_takes_a_listed_file_and_it_holds_no_secret() {
    let (db, services, _) = installation().await;
    let smtp = "smtp-s3cret-of-the-club";
    let services: Services = services.with_backups(db.backups());
    let anna = caller(&services, &set_up(&services).await).await;
    let token = member(&services, &anna, "Ben", AccessLevel::Studies).await;
    let ben = caller(&services, &token).await;
    let settings = MailSettings {
        host: "mail.example.org".to_string(),
        port: 587,
        encryption: Encryption::StartTls,
        user: Some("club".to_string()),
        sender: "club@example.org".to_string(),
    };
    services
        .save_mail_settings(&anna, settings, Some(smtp.to_string()))
        .await
        .unwrap();
    let file = services.request_backup(&anna).await.unwrap();
    for refused in [
        services.request_backup(&ben).await.err(),
        services.backup_state(&ben).await.err(),
        services.backup_path(&ben, &file.name).await.err(),
    ] {
        assert!(matches!(refused, Some(Refusal::NotAllowed)));
    }
    std::fs::write(db.folder.join("other"), "x").unwrap();
    for name in ["other", "", "..", "../other", &format!("./{}", file.name)] {
        assert!(matches!(
            services.backup_path(&anna, name).await,
            Err(Refusal::UnknownBackup)
        ));
    }
    let path = services.backup_path(&anna, &file.name).await.unwrap();

    // Read as PostgreSQL would, since the file is compressed.
    let script = std::process::Command::new(db.backups().tools.unwrap().join("pg_restore"))
        .args(["--file=-"])
        .stdin(std::fs::File::open(path).unwrap())
        .output()
        .unwrap();
    let script = String::from_utf8(script.stdout).unwrap();
    assert!(script.contains("Anna") && script.contains("account_events"));
    assert!(script.contains("mail.example.org"));
    assert!(!script.contains(smtp) && !script.contains(PASSWORD));
    let after = script.split("COPY public.sessions ").nth(1);
    assert!(after.is_none(), "sessions stay out");
    db.remove().await;
}

/// A full database refuses the record of a backup that was written.
#[tokio::test]
async fn a_lost_record_neither_repeats_the_night_nor_removes_the_others() {
    let (db, services, clock) = installation().await;
    let backups = quick(db.backups());
    let services = services.with_backups(backups.clone());
    let anna = caller(&services, &set_up(&services).await).await;
    for _ in 0..29 {
        services.nightly_backup().await.unwrap().unwrap();
        clock.advance(SignedDuration::from_hours(24));
    }
    db.run_as_owner("ALTER TABLE backup_runs ADD CHECK (false) NOT VALID")
        .await;
    let written = services.nightly_backup().await.unwrap().unwrap();
    // The second one starts again and remembers nothing. Both answer at once over one store:
    // what they remember is in memory, not in the store.
    let again = Services::new(
        db.shared_store().await,
        clock.clone(),
        db.private_folder.clone(),
        common::NOWHERE,
    )
    .unwrap();
    let again = again.with_backups(backups.clone());
    for services in [&services, &again] {
        clock.advance(SignedDuration::from_mins(1));
        assert!(services.nightly_backup().await.unwrap().is_none());
        let last = services.backup_state(&anna).await.unwrap().last.unwrap();
        assert_eq!(last.result, Ok(written.name.clone()));
    }
    assert_eq!(backups.list().await.unwrap().len(), 30);

    // A failure that cannot be recorded either is shown all the same.
    std::fs::remove_file(db.folder.join("tools/pg_dump")).unwrap();
    assert!(services.request_backup(&anna).await.is_err());
    let last = services.backup_state(&anna).await.unwrap().last.unwrap();
    assert!(last.result.is_err());
    db.remove().await;
}

#[tokio::test]
async fn a_run_of_a_wrong_clock_in_the_future_stops_nothing() {
    let (db, services, _) = installation().await;
    let services = services.with_backups(quick(db.backups()));
    let anna = caller(&services, &set_up(&services).await).await;
    db.run_as_owner(
        "INSERT INTO backup_runs VALUES (gen_random_uuid(), 'nightly', '2136-01-01', 'x', NULL)",
    )
    .await;
    for day in 1..=30 {
        let name = format!("steadyinvest-213601{day:02}-020000-nightly.backup");
        std::fs::write(db.folder.join(name), "x").unwrap();
    }
    assert!(services.backup_state(&anna).await.unwrap().last.is_none());
    let written = services.nightly_backup().await.unwrap().unwrap();
    assert!(db.folder.join(written.name).exists());
    db.remove().await;
}

/// E02-REQ-36 — the start answers before the backup ends; the state says that one runs, then gives
/// its result under the moment of the start.
#[tokio::test]
async fn a_requested_backup_starts_at_once_and_ends_under_its_moment() {
    let (db, services, _) = installation().await;
    let (backups, go) = waiting(db.backups());
    let services = services.with_backups(backups);
    let anna = caller(&services, &set_up(&services).await).await;
    assert!(!services.backup_state(&anna).await.unwrap().running);

    let (at, work) = services.start_backup(&anna).unwrap();
    assert!(services.backup_state(&anna).await.unwrap().running);
    assert!(matches!(
        services.start_backup(&anna),
        Err(Refusal::BackupRunning)
    ));
    std::fs::write(&go, "").unwrap();
    let file = work.await.unwrap().unwrap();
    let state = services.backup_state(&anna).await.unwrap();
    assert!(!state.running);
    let last = state.last.unwrap();
    assert_eq!((last.at, last.result), (at, Ok(file.name)));
    db.remove().await;
}

/// E02-REQ-25 and 28 — on a new machine, a restored backup brings no record of past backups: the
/// night's backup is written that same day, and the page names no file that is not there.
#[tokio::test]
async fn after_a_restore_on_a_new_machine_the_nightly_backup_is_written_that_day() {
    let (db, services, clock) = installation().await;
    let services = services.with_backups(db.backups());
    let anna = caller(&services, &set_up(&services).await).await;
    services.nightly_backup().await.unwrap().unwrap();
    let carried = services.request_backup(&anna).await.unwrap();

    let new = TestDatabase::create().await;
    std::fs::copy(
        db.folder.join(&carried.name),
        new.folder.join("copy.backup"),
    )
    .unwrap();
    let content = new.backups().check("copy.backup").await.unwrap();
    new.backups()
        .restore("copy.backup", &content)
        .await
        .unwrap();
    let restored = Services::new(
        new.shared_store().await,
        clock.clone(),
        new.private_folder.clone(),
        common::NOWHERE,
    )
    .unwrap()
    .with_backups(quick(new.backups()));
    clock.advance(SignedDuration::from_mins(1));
    let token = sign_in(&restored, "Anna", PASSWORD).await.unwrap();
    let anna = caller(&restored, &token).await;
    assert!(restored.backup_state(&anna).await.unwrap().last.is_none());

    let nightly = restored.nightly_backup().await.unwrap();
    let nightly = nightly.expect("the night's backup of the new machine");
    let last = restored.backup_state(&anna).await.unwrap().last.unwrap();
    assert_eq!(last.result, Ok(nightly.name));
    db.remove().await;
    new.remove().await;
}

/// The server stops: a backup that ends in time is waited for; one that does not is recorded as
/// stopped with the server, under its moment, and none starts afterwards.
#[tokio::test]
async fn the_stop_waits_for_a_backup_or_records_it_as_stopped() {
    let (db, services, clock) = installation().await;
    let (backups, go) = waiting(db.backups());
    let services = services.with_backups(backups.clone());
    let anna = caller(&services, &set_up(&services).await).await;

    let (_, work) = services.start_backup(&anna).unwrap();
    std::fs::write(&go, "").unwrap();
    assert!(services.end_backups(Duration::from_secs(60)).await);
    let file = work.await.unwrap().unwrap();
    let last = services.backup_state(&anna).await.unwrap().last.unwrap();
    assert_eq!(last.result, Ok(file.name));
    assert!(matches!(
        services.start_backup(&anna),
        Err(Refusal::BackupRunning)
    ));

    // The next server over the same database, whose backup does not end.
    std::fs::remove_file(&go).unwrap();
    clock.advance(SignedDuration::from_mins(1));
    let services = Services::new(
        db.shared_store().await,
        clock.clone(),
        db.private_folder.clone(),
        common::NOWHERE,
    )
    .unwrap()
    .with_backups(backups);
    let (at, work) = services.start_backup(&anna).unwrap();
    assert!(!services.end_backups(Duration::from_millis(200)).await);
    let last = services.backup_state(&anna).await.unwrap().last.unwrap();
    assert_eq!((last.at, last.result), (at, Err(STOPPED.to_string())));
    // As the end of the server's runtime does.
    work.abort();
    db.remove().await;
}

/// A night that the server's stop cut short is not a failure: the next server does not wait an hour.
#[tokio::test]
async fn a_nightly_backup_cut_by_the_stop_is_written_at_the_next_start() {
    let (db, services, clock) = installation().await;
    let (backups, go) = waiting(db.backups());
    let services = services.with_backups(backups.clone());
    let anna = caller(&services, &set_up(&services).await).await;

    let night = services.clone();
    let work = tokio::spawn(async move { night.nightly_backup().await });
    while !services.backup_state(&anna).await.unwrap().running {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!services.end_backups(Duration::from_millis(200)).await);
    let last = services.backup_state(&anna).await.unwrap().last.unwrap();
    assert_eq!(last.result, Err(STOPPED.to_string()));
    work.abort();

    std::fs::write(&go, "").unwrap();
    clock.advance(SignedDuration::from_mins(1));
    let services = Services::new(
        db.shared_store().await,
        clock.clone(),
        db.private_folder.clone(),
        common::NOWHERE,
    )
    .unwrap()
    .with_backups(backups);
    assert!(services.nightly_backup().await.unwrap().is_some());
    db.remove().await;
}
