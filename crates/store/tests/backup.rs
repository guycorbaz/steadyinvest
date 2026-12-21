//! Backups with the tools of PostgreSQL, on a real database.

use jiff::Timestamp;
use std::os::unix::fs::PermissionsExt;
use steadyinvest_store::testing::TestDatabase;
use steadyinvest_store::{
    BackupError, Backups, Kind, NewMember, Store, StoreError, latest_structure,
};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

async fn kinds(store: &Store) -> String {
    let last = store.last_backup_run(None, Timestamp::now()).await.unwrap();
    last.map_or("none".to_string(), |r| r.kind)
}

/// Something to find again.
async fn mark(store: &Store, kind: &str) {
    let mark = steadyinvest_store::BackupRun {
        kind: kind.to_string(),
        at: Timestamp::now(),
        result: Ok("file".to_string()),
    };
    store.add_backup_run(&mark).await.unwrap();
}

/// Anna, as the data that a restore must bring back.
async fn anna(store: &Store) {
    let new = NewMember {
        id: uuid::Uuid::now_v7(),
        name: "Anna".to_string(),
        name_key: "anna".to_string(),
        password_hash: "x".to_string(),
        access_level: "administrator",
        language: "en",
    };
    assert!(
        store
            .add_first_member(&new, b"t", Timestamp::now())
            .await
            .unwrap()
    );
}

/// E02-REQ-28, also for a database owner who is not a superuser, and twice in a row. The record of
/// past backups stays out: it would name files of another machine.
#[tokio::test]
async fn a_backup_restores_into_an_empty_database_and_over_a_full_one() {
    let mut from = TestDatabase::create().await;
    from.give_to_plain_owner().await;
    let store = from.store().await;
    anna(&store).await;
    mark(&store, "first").await;
    let now = at("2027-03-14T02:00:03.5Z");
    let file = from
        .backups()
        .write(Kind::Nightly, latest_structure(), now)
        .await
        .unwrap();
    assert_eq!(file.name, "steadyinvest-20270314-020003-nightly.backup");
    mark(&store, "second").await;

    let to = TestDatabase::create().await;
    let copy = to.folder.join("copy (1).backup");
    std::fs::copy(from.folder.join(&file.name), copy).unwrap();
    let backups = to.backups();
    let content = backups.check("copy (1).backup").await.unwrap();
    assert_eq!(content.structure, latest_structure());
    assert_eq!(content.at, now);
    for _ in 0..2 {
        backups.restore("copy (1).backup", &content).await.unwrap();
        let restored = to.store().await;
        assert!(restored.has_members().await.unwrap());
        assert_eq!(kinds(&restored).await, "none");
        mark(&restored, "third").await;
        restored.close().await;
        // What was restored can be saved again.
        let again = backups
            .write(Kind::Requested, latest_structure(), now)
            .await
            .unwrap();
        backups.check(&again.name).await.unwrap();
    }

    // Over its own full database, for the plain owner.
    let own = from.backups();
    let content = own.check(&file.name).await.unwrap();
    assert!(matches!(
        own.restore(&file.name, &content).await,
        Err(BackupError::InUse)
    ));
    store.close().await;
    own.restore(&file.name, &content).await.unwrap();
    let restored = from.store().await;
    assert!(restored.has_members().await.unwrap());
    assert_eq!(kinds(&restored).await, "none");
    from.remove().await;
    to.remove().await;
}

/// E02-REQ-29
#[tokio::test]
async fn a_damaged_or_newer_backup_is_refused() {
    let db = TestDatabase::create().await;
    db.store().await.close().await;
    let backups = db.backups();
    let now = at("2027-03-14T02:00:00Z");
    let newer = backups
        .write(Kind::Requested, latest_structure() + 1, now)
        .await
        .unwrap();
    assert!(matches!(
        backups.check(&newer.name).await,
        Err(BackupError::Newer)
    ));
    let good = backups
        .write(Kind::Requested, latest_structure(), now)
        .await
        .unwrap();
    assert_ne!(good.name, newer.name, "two backups in one second");
    let whole = std::fs::read(db.folder.join(&good.name)).unwrap();
    let middle = whole.len() / 2;
    let changed_at = |place: usize| {
        let mut changed = whole.clone();
        changed[place] ^= 1;
        changed
    };
    let structure = whole.windows(10).rposition(|w| w == b"structure=").unwrap();
    for (what, bytes) in [
        ("empty", vec![]),
        ("cut in the middle", whole[..middle].to_vec()),
        ("cut at the end", whole[..whole.len() - 1].to_vec()),
        ("without its start", whole[1..].to_vec()),
        ("one bit of the data", changed_at(middle)),
        ("one bit of the last line", changed_at(structure + 10)),
        ("another file", b"hello".to_vec()),
    ] {
        std::fs::write(db.folder.join("wrong"), bytes).unwrap();
        let refused = backups.check("wrong").await;
        assert!(matches!(refused, Err(BackupError::Damaged)), "{what}");
    }
    assert!(matches!(
        backups.check("absent").await,
        Err(BackupError::File(_))
    ));
    db.remove().await;
}

/// A restore that fails in the middle leaves the present data.
#[tokio::test]
async fn a_failed_restore_changes_nothing() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    mark(&store, "before").await;
    let backups = db.backups();
    let file = backups
        .write(Kind::Requested, latest_structure(), Timestamp::now())
        .await
        .unwrap();
    mark(&store, "present").await;
    store.close().await;
    let content = backups.check(&file.name).await.unwrap();

    let tools = db.folder.join("tools");
    std::fs::create_dir(&tools).unwrap();
    let real = backups.tools.clone().unwrap();
    for (tool, script) in [
        // Half of the script, then a failure; a failure of PostgreSQL; a tool that says nothing.
        (
            "pg_restore",
            "echo 'CREATE TABLE half (a int);'; echo no memory >&2; exit 1",
        ),
        ("pg_restore", "echo 'SELECT wrong;'; cat >/dev/null"),
        ("psql", "exit 3"),
    ] {
        for name in ["pg_restore", "psql"] {
            let path = tools.join(name);
            let _ = std::fs::remove_file(&path);
            let script = if name == tool {
                format!("#!/bin/sh\n{script}\n")
            } else {
                format!("#!/bin/sh\nexec '{}' \"$@\"\n", real.join(name).display())
            };
            std::fs::write(&path, script).unwrap();
            std::fs::set_permissions(&path, PermissionsExt::from_mode(0o755)).unwrap();
        }
        let broken = Backups {
            tools: Some(tools.clone()),
            ..backups.clone()
        };
        let failed = broken.restore(&file.name, &content).await;
        assert!(matches!(failed, Err(BackupError::Tool(_))), "{failed:?}");
        let store = db.store().await;
        assert_eq!(kinds(&store).await, "present", "{tool}: {failed:?}");
        store.close().await;
    }
    db.remove().await;
}

/// E02-REQ-26 and 27
#[tokio::test]
async fn an_older_database_is_saved_before_it_changes_or_stays_as_it_is() {
    let db = TestDatabase::create().await;
    db.migrate_up_to(1).await;
    let backups = db.backups();
    let now = at("2027-03-14T09:00:00Z");
    let open = async |backups: &Backups| Store::open(&db.access, backups, now).await;

    let nowhere = Backups {
        folder: db.folder.join("absent"),
        ..backups.clone()
    };
    std::fs::create_dir(db.folder.join("read-only")).unwrap();
    let read_only = Backups {
        folder: db.folder.join("read-only"),
        ..backups.clone()
    };
    std::fs::set_permissions(&read_only.folder, PermissionsExt::from_mode(0o555)).unwrap();
    let without_tools = Backups {
        tools: Some(db.folder.clone()),
        ..backups.clone()
    };
    for broken in [nowhere, read_only, without_tools] {
        let refused = open(&broken).await.err().unwrap();
        assert!(matches!(refused, StoreError::Backup(_)), "{refused}");
        assert_eq!(backups.present_structure().await.unwrap(), Some(1));
    }
    assert!(backups.list().await.unwrap().is_empty());

    let (store, file) = open(&backups).await.unwrap();
    let file = file.expect("a backup");
    assert_eq!(file.kind, Kind::BeforeUpdate);
    assert_eq!(backups.check(&file.name).await.unwrap().structure, 1);
    store.close().await;
    let (store, none) = open(&backups).await.unwrap();
    assert!(none.is_none(), "nothing left to change");
    store.close().await;

    // The way back: the older structure returns, and the next start updates it again.
    let content = backups.check(&file.name).await.unwrap();
    backups.restore(&file.name, &content).await.unwrap();
    assert_eq!(backups.present_structure().await.unwrap(), Some(1));
    let (store, again) = open(&backups).await.unwrap();
    assert!(again.is_some());
    store.close().await;
    db.remove().await;
}

#[tokio::test]
async fn a_failed_backup_leaves_no_file_and_an_interrupted_one_is_cleared() {
    let db = TestDatabase::create().await;
    let tools = db.folder.join("tools");
    std::fs::create_dir(&tools).unwrap();
    let tool = tools.join("pg_dump");
    std::fs::write(
        &tool,
        "#!/bin/sh\necho half; echo 'disk  error' >&2; exit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&tool, PermissionsExt::from_mode(0o755)).unwrap();
    let backups = Backups {
        tools: Some(tools),
        ..db.backups()
    };
    let failed = backups.write(Kind::Nightly, 1, Timestamp::now()).await;
    assert_eq!(failed.unwrap_err().to_string(), "disk error");
    let left = "steadyinvest-20270314-020000-nightly.backup.partial";
    for name in [left, "notes.partial"] {
        std::fs::write(db.folder.join(name), "x").unwrap();
    }
    assert!(backups.list().await.unwrap().is_empty());
    backups.remove_partial().await.unwrap();
    let names: Vec<_> = std::fs::read_dir(&db.folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n != "tools")
        .collect();
    assert_eq!(names, ["notes.partial"]);
    db.remove().await;
}

/// The dump is larger than the buffers between the tools, so that one that stops blocks the other.
#[tokio::test]
async fn a_large_restore_that_fails_ends_with_the_reason() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    db.run_as_owner(
        "CREATE TABLE a_large (t text); \
         INSERT INTO a_large SELECT md5(i::text) FROM generate_series(1, 100000) i",
    )
    .await;
    mark(&store, "present").await;
    store.close().await;
    let backups = db.backups();
    let file = backups
        .write(Kind::Requested, latest_structure(), Timestamp::now())
        .await
        .unwrap();
    let content = backups.check(&file.name).await.unwrap();
    // PostgreSQL refuses a line before the data.
    let tools = db.folder.join("tools");
    std::fs::create_dir(&tools).unwrap();
    let real = backups.tools.clone().unwrap();
    let real = real.display();
    for (name, script) in [
        ("psql", format!("exec '{real}/psql' \"$@\"")),
        (
            "pg_restore",
            format!("echo 'SELECT wrong;'; exec '{real}/pg_restore' \"$@\""),
        ),
    ] {
        std::fs::write(tools.join(name), format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(tools.join(name), PermissionsExt::from_mode(0o755)).unwrap();
    }
    let broken = Backups {
        tools: Some(tools),
        ..backups.clone()
    };
    let wait = std::time::Duration::from_secs(30);
    let failed = tokio::time::timeout(wait, broken.restore(&file.name, &content)).await;
    let reason = failed.expect("it ends").unwrap_err().to_string();
    assert!(reason.contains("\"wrong\" does not exist"), "{reason}");
    assert!(!reason.contains("NOTICE"), "{reason}");
    assert_eq!(kinds(&db.store().await).await, "present");
    backups.check(&file.name).await.unwrap();
    db.remove().await;
}

#[tokio::test]
async fn the_database_of_another_application_is_not_replaced() {
    let from = TestDatabase::create().await;
    from.store().await.close().await;
    let mut backups = from.backups();
    let file = backups
        .write(Kind::Requested, latest_structure(), Timestamp::now())
        .await
        .unwrap();
    let content = backups.check(&file.name).await.unwrap();
    let other = TestDatabase::create().await;
    other.run_as_owner("CREATE TABLE invoices (a int)").await;
    backups.access = other.access.clone();
    assert!(matches!(
        backups.restore(&file.name, &content).await,
        Err(BackupError::Foreign)
    ));
    other.run_as_owner("SELECT * FROM invoices").await;
    from.remove().await;
    other.remove().await;
}

/// Docker starts the server again and again.
#[tokio::test]
async fn an_update_that_changes_nothing_leaves_no_backup() {
    let db = TestDatabase::create().await;
    let before = latest_structure() - 1;
    db.migrate_up_to(before).await;
    // What the last migration creates, made first so that it is in its way: a table named as its
    // first table or index (tables and indexes share one namespace), or else the column it adds.
    let last =
        std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .max()
            .unwrap();
    let text = std::fs::read_to_string(last).unwrap();
    let at = ["CREATE TABLE ", "CREATE INDEX "]
        .iter()
        .filter_map(|c| text.find(c).map(|i| i + c.len()))
        .min();
    let in_the_way = match at {
        Some(at) => {
            let table = text[at..].split_whitespace().next().unwrap();
            format!("CREATE TABLE {table} (a int)")
        }
        None => {
            let words: Vec<&str> = text.split_whitespace().collect();
            let added = words
                .windows(6)
                .find(|w| w[0] == "ALTER" && w[1] == "TABLE" && w[3] == "ADD" && w[4] == "COLUMN")
                .expect("the last migration creates a table or an index, or adds a column");
            format!("ALTER TABLE {} ADD COLUMN {} int", added[2], added[5])
        }
    };
    db.run_as_owner(&in_the_way).await;
    let backups = db.backups();
    for _ in 0..2 {
        let refused = Store::open(&db.access, &backups, Timestamp::now()).await;
        assert!(refused.is_err());
        assert!(backups.list().await.unwrap().is_empty());
    }
    assert_eq!(backups.present_structure().await.unwrap(), Some(before));
    db.remove().await;
}

/// `Store::open` removes the backup of an update that failed: it relies on this.
#[test]
fn each_migration_is_one_transaction() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    for entry in std::fs::read_dir(folder).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!text.contains("no-transaction"));
    }
}
