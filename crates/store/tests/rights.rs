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
        ["members", "sessions"]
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
    let wrong = Store::open(&db.access).await.err().unwrap();
    assert!(
        wrong.is_wrong_access() && !wrong.is_unreachable(),
        "{wrong}"
    );
    db.access.password = good;
    let port = std::mem::replace(&mut db.access.port, 1);
    let absent = Store::open(&db.access).await.err().unwrap();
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
