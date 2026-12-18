//! E02-REQ-05 — the application role reads and adds history, and cannot change it.

use steadyinvest_store::Store;
use steadyinvest_store::testing::TestDatabase;

#[tokio::test]
async fn the_application_cannot_change_or_delete_history() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    for statement in [
        "UPDATE account_events SET kind = 'other'",
        "DELETE FROM account_events",
        "TRUNCATE account_events",
        "DELETE FROM members",
        "UPDATE facts SET value = 0",
        "DELETE FROM facts",
        "UPDATE security_profiles SET name = 'other'",
        "DELETE FROM watchlist_events",
        "UPDATE studies SET company_name = 'other'",
        "DELETE FROM study_revisions",
        "UPDATE study_revisions SET judgment = '{}'",
        "DELETE FROM study_revision_facts",
        "DELETE FROM study_folds",
        "UPDATE study_revision_facts SET tag = 'validated'",
        "UPDATE study_revisions SET basis = '{}'",
        "UPDATE study_edit_sessions SET token = gen_random_uuid()",
        "DELETE FROM study_edit_sessions",
        "UPDATE study_edit_session_ends SET reason = 'other'",
        "DELETE FROM study_edit_session_ends",
        "UPDATE study_edit_activity SET at = now()",
        "DELETE FROM study_edit_activity",
        "UPDATE study_validations SET verdict = '{}'",
        "DELETE FROM study_validations",
        "UPDATE study_notes SET body = 'other'",
        "DELETE FROM study_notes",
        "UPDATE study_concern_withdrawals SET withdrawn_at = now()",
        "DELETE FROM study_concern_withdrawals",
        "UPDATE securities SET symbol = 'other'",
        "ALTER TABLE account_events DISABLE TRIGGER ALL",
        "CREATE TABLE mine (a int)",
        "CREATE TEMPORARY TABLE mine (a int)",
        "INSERT INTO _sqlx_migrations SELECT * FROM _sqlx_migrations",
    ] {
        let refused = store
            .run_as_application(statement)
            .await
            .expect_err(statement);
        let code = refused.as_database_error().and_then(|e| e.code());
        assert_eq!(code.as_deref(), Some("42501"), "{statement}: {refused}");
    }
    // Every table that can change is listed on purpose; the rest is history.
    assert_eq!(
        store.tables_with_right("UPDATE").await,
        ["members", "sessions", "study_folds"]
    );
    assert_eq!(
        store.tables_with_right("DELETE").await,
        ["sessions", "sign_in_failures"]
    );
    db.remove().await;
}

#[tokio::test]
async fn an_owner_who_is_not_superuser_can_start_the_server_again_and_again() {
    let mut db = TestDatabase::create().await;
    db.give_to_plain_owner().await;
    for _ in 0..3 {
        assert!(db.store().await.answers().await);
    }
    db.remove().await;
}

#[tokio::test]
async fn a_wrong_password_is_told_apart_from_a_database_that_is_absent() {
    let mut db = TestDatabase::create().await;
    let good = db.access.password.clone();
    db.access.password = "wrong".to_string();
    let open = async |db: &TestDatabase| {
        let opened = Store::open(&db.access, &db.backups(), jiff::Timestamp::now()).await;
        opened.err().unwrap()
    };
    let wrong = open(&db).await;
    assert!(
        wrong.is_wrong_access() && !wrong.is_unreachable(),
        "{wrong}"
    );
    db.access.password = good;
    let port = std::mem::replace(&mut db.access.port, 1);
    let absent = open(&db).await;
    assert!(
        absent.is_unreachable() && !absent.is_wrong_access(),
        "{absent}"
    );
    db.access.port = port;
    db.remove().await;
}

#[tokio::test]
async fn a_second_start_keeps_the_data_and_replaces_the_role_password() {
    let db = TestDatabase::create().await;
    let first = db.store().await;
    first
        .run_as_application(
            "INSERT INTO sign_in_failures VALUES (gen_random_uuid(), 'anna', now())",
        )
        .await
        .unwrap();
    let second = db.store().await;
    let kept = second
        .run_as_application("SELECT * FROM sign_in_failures")
        .await
        .unwrap();
    assert_eq!(kept, 1);
    db.remove().await;
}

/// E02-REQ-21 — a command on the machine must not lock the running server out.
#[tokio::test]
async fn a_command_beside_the_server_leaves_its_password_alone() {
    let db = TestDatabase::create().await;
    // Connections that are busy at the same time, so that the server opens new ones.
    let all_open = async |store: &Store| {
        let busy: Vec<_> = (0..8)
            .map(|_| {
                let store = store.clone();
                tokio::spawn(async move { store.run_as_application("SELECT pg_sleep(0.3)").await })
            })
            .collect();
        let mut opened = 0;
        for one in busy {
            opened += usize::from(one.await.unwrap().is_ok());
        }
        opened == 8
    };
    let running = db.store().await;
    Store::beside(&db.access).await.unwrap();
    assert!(all_open(&running).await);
    // What this check is for: a full start replaces the password.
    let running = db.store().await;
    db.store().await;
    assert!(!all_open(&running).await);
    db.remove().await;
}
