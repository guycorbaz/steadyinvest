//! E02-REQ-05 — the application role reads and adds history, and cannot change it. AD-7 — the role
//! of the job writes facts, splits, rates, runs, the call count and the profile of a security that a
//! run describes (E07-REQ-58), and nothing else.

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
        "UPDATE study_archive_events SET archived = false",
        "DELETE FROM study_archive_events",
        "UPDATE securities SET symbol = 'other'",
        "UPDATE provider_calls SET calls = 1",
        "DELETE FROM provider_stops",
        "DELETE FROM runs",
        "UPDATE splits SET new_shares = 1",
        "DELETE FROM splits",
        "UPDATE split_decisions SET kind = 'confirmed'",
        "DELETE FROM split_decisions",
        "UPDATE split_listings SET listed = true",
        "DELETE FROM split_listings",
        "DELETE FROM split_feeds",
        "UPDATE update_schedules SET time_zone = 'UTC'",
        "DELETE FROM update_schedules",
        "UPDATE provider_run_pauses SET seconds = 1",
        "DELETE FROM provider_run_pauses",
        "UPDATE runs SET scheduled_for = NULL",
        "UPDATE exchange_rates SET rate = 1",
        "DELETE FROM exchange_rates",
        "UPDATE rate_results SET cause = NULL",
        "DELETE FROM rate_results",
        "UPDATE run_results SET first_session = NULL",
        "UPDATE statement_frequencies SET daily = true",
        "UPDATE study_fact_decisions SET decision = 'applied'",
        "DELETE FROM study_fact_decisions",
        "DELETE FROM statement_frequencies",
        "UPDATE interim_periods SET months = 3",
        "DELETE FROM interim_periods",
        "UPDATE agent_keys SET member_id = author_id",
        "DELETE FROM agent_keys",
        "UPDATE agent_key_revocations SET revoked_at = now()",
        "DELETE FROM agent_key_revocations",
        "UPDATE agent_requests SET status = 200",
        "UPDATE candidate_proposals SET body = 'other'",
        "DELETE FROM candidate_proposals",
        "UPDATE proposal_decisions SET kind = 'accepted'",
        "DELETE FROM proposal_decisions",
        "UPDATE judgment_proposals SET value = 1",
        "DELETE FROM judgment_proposals",
        "UPDATE judgment_decisions SET kind = 'accepted'",
        "DELETE FROM judgment_decisions",
        "UPDATE bank_accounts SET currency = 'EUR'",
        "DELETE FROM bank_accounts",
        "UPDATE bank_account_names SET name = 'other'",
        "DELETE FROM bank_account_names",
        "UPDATE portfolio_entries SET amount = 1",
        "DELETE FROM portfolio_entries",
        "UPDATE portfolio_commands SET entry_numbers = '{}'",
        "DELETE FROM portfolio_commands",
        "UPDATE portfolio_split_rescales SET quantity_after = 1",
        "DELETE FROM portfolio_split_rescales",
        "UPDATE portfolio_held SET held = true",
        "DELETE FROM portfolio_held",
        // E03-REQ-211, 215 — the log of the deletions: only the function adds to it.
        "INSERT INTO study_deletions SELECT gen_random_uuid(), id, symbol, \
         (SELECT id FROM members LIMIT 1), now(), 'x' FROM securities",
        "UPDATE study_deletions SET reason = 'other'",
        "DELETE FROM study_deletions",
        // E01-REQ-36, 41 — a migration and its confirmation are history.
        "UPDATE validation_migrations SET range_moved = false",
        "DELETE FROM validation_migrations",
        "UPDATE validation_migration_confirmations SET confirmed_at = now()",
        "DELETE FROM validation_migration_confirmations",
        "TRUNCATE studies CASCADE",
        "DELETE FROM studies",
        "ALTER FUNCTION delete_study(uuid, uuid, uuid, text, timestamptz) SECURITY INVOKER",
        "CREATE OR REPLACE FUNCTION delete_study(uuid, uuid, uuid, text, timestamptz) \
         RETURNS boolean LANGUAGE sql AS 'SELECT true'",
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
        ["agent_requests", "sessions", "sign_in_failures"]
    );
    // E03-REQ-215 — its one way around them: the function that deletes a whole study.
    assert_eq!(store.ways_around().await, ["function delete_study"]);
    db.remove().await;
}

/// E04-REQ-16, E04-REQ-17 — the list is the whole of it: a new table is refused until it is listed.
#[tokio::test]
async fn the_job_writes_facts_runs_and_calls_and_nothing_else() {
    const WRITABLE: [&str; 13] = [
        "exchange_rates",
        "facts",
        "interim_periods",
        "provider_calls",
        "provider_stops",
        "rate_results",
        "run_ends",
        "run_results",
        "runs",
        "security_profiles",
        "split_feeds",
        "split_listings",
        "splits",
    ];
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let job = store.job();
    assert_eq!(job.tables_with_right("INSERT").await, WRITABLE);
    for right in ["UPDATE", "DELETE", "TRUNCATE"] {
        assert_eq!(job.tables_with_right(right).await, [""; 0], "{right}");
    }
    assert_eq!(job.ways_around().await, [""; 0]);
    let refused = async |statement: &str| {
        let refused = job.run_as_job(statement).await.expect_err(statement);
        let code = refused.as_database_error().and_then(|e| e.code());
        assert_eq!(code.as_deref(), Some("42501"), "{statement}: {refused}");
    };
    // PostgreSQL itself accepts or refuses each table, whatever the lists above say.
    for table in store.tables_with_right("SELECT").await {
        let statement = format!("INSERT INTO {table} SELECT * FROM {table}");
        if WRITABLE.contains(&table.as_str()) {
            job.run_as_job(&statement).await.expect(&statement);
        } else if table == "held_securities" || table == "archived_studies" {
            // A view that nobody writes to: PostgreSQL refuses it before it checks the rights.
            job.run_as_job(&statement).await.expect_err(&statement);
        } else {
            refused(&statement).await;
        }
    }
    // E05-REQ-40, 91, 92 — of the portfolio, the job reads which securities are held, and only
    // that: the view shows one column.
    job.run_as_job("SELECT security_id FROM held_securities")
        .await
        .expect("the job reads the held securities");
    for column in ["quantity", "amount", "price", "bank_account_id"] {
        let statement = format!("SELECT {column} FROM held_securities");
        job.run_as_job(&statement).await.expect_err(&statement);
    }
    for statement in [
        "SELECT FROM portfolio_entries",
        "SELECT FROM portfolio_commands",
        "SELECT FROM portfolio_split_rescales",
        "SELECT FROM portfolio_held",
    ] {
        refused(statement).await;
    }
    for statement in [
        "UPDATE studies SET company_name = 'other'",
        "UPDATE study_revisions SET judgment = '{}'",
        "DELETE FROM study_revision_facts",
        "INSERT INTO study_validations VALUES (gen_random_uuid(), '{}')",
        "UPDATE study_edit_sessions SET token = gen_random_uuid()",
        "INSERT INTO study_edit_session_ends VALUES (gen_random_uuid(), now(), 'idle', NULL)",
        "INSERT INTO study_notes VALUES \
         (gen_random_uuid(), gen_random_uuid(), gen_random_uuid(), now(), 'x', true, NULL)",
        "INSERT INTO study_concern_withdrawals VALUES (gen_random_uuid(), gen_random_uuid(), now())",
        "INSERT INTO watchlist_events VALUES \
         (gen_random_uuid(), gen_random_uuid(), gen_random_uuid(), 'remove', now())",
        "UPDATE members SET access_level = 'administrator'",
        "INSERT INTO sessions VALUES ('x', gen_random_uuid(), now(), now())",
        "INSERT INTO provider_budgets VALUES (gen_random_uuid(), 9, gen_random_uuid(), now())",
        "INSERT INTO update_schedules VALUES \
         (gen_random_uuid(), '06:00', 'Europe/Zurich', gen_random_uuid(), now())",
        "UPDATE runs SET scheduled_for = NULL",
        "INSERT INTO provider_run_pauses VALUES (gen_random_uuid(), 9, gen_random_uuid(), now())",
        "INSERT INTO split_decisions VALUES (gen_random_uuid(), gen_random_uuid(), 'rejected', true, gen_random_uuid(), now())",
        "UPDATE splits SET history = true",
        "DELETE FROM splits",
        "UPDATE facts SET value = 0",
        "DELETE FROM facts",
        "UPDATE exchange_rates SET rate = 1",
        "DELETE FROM exchange_rates",
        "UPDATE rate_results SET cause = NULL",
        "DELETE FROM rate_results",
        "UPDATE provider_calls SET calls = 1",
        "DELETE FROM provider_stops",
        "INSERT INTO statement_frequencies VALUES (gen_random_uuid(), true, gen_random_uuid(), now())",
        "INSERT INTO study_fact_decisions VALUES \
         (gen_random_uuid(), gen_random_uuid(), 'declined', NULL)",
        "UPDATE study_fact_decisions SET decision = 'applied'",
        "UPDATE interim_periods SET measure = 'confirmed'",
        "DELETE FROM interim_periods",
        "SELECT password_hash FROM members",
        "SELECT token_hash FROM sessions",
        "SELECT key_hash FROM agent_keys",
        "SELECT FROM agent_key_revocations",
        "SELECT FROM agent_requests",
        "INSERT INTO agent_requests VALUES (gen_random_uuid(), NULL, NULL, now(), 200, NULL)",
        "SELECT FROM candidate_proposals",
        "SELECT FROM proposal_decisions",
        "INSERT INTO candidate_proposals SELECT * FROM candidate_proposals",
        "INSERT INTO proposal_decisions SELECT * FROM proposal_decisions",
        "SELECT FROM judgment_proposals",
        "SELECT FROM judgment_decisions",
        "INSERT INTO judgment_proposals SELECT * FROM judgment_proposals",
        "INSERT INTO judgment_decisions SELECT * FROM judgment_decisions",
        // E05-REQ-41 — the currencies of the bank accounts, and nothing else of the portfolio.
        "SELECT FROM bank_account_names",
        "SELECT FROM portfolio_entries",
        "SELECT FROM portfolio_commands",
        // E03-REQ-195 — which studies are archived, never who archived them or why.
        "SELECT FROM study_archive_events",
        // E03-REQ-211, 215 — neither the log of the deletions nor the function that deletes.
        "SELECT FROM study_deletions",
        // E01-REQ-44 — the job neither reads nor writes the migrations of the validations.
        "SELECT FROM validation_migrations",
        "SELECT FROM validation_migration_confirmations",
        "INSERT INTO validation_migrations SELECT * FROM validation_migrations",
        "INSERT INTO validation_migration_confirmations \
         SELECT * FROM validation_migration_confirmations",
        "SELECT delete_study(gen_random_uuid(), gen_random_uuid(), gen_random_uuid(), 'x', now())",
        "INSERT INTO bank_accounts SELECT * FROM bank_accounts",
        "INSERT INTO securities VALUES (gen_random_uuid(), 'X.SW', now())",
        "UPDATE security_profiles SET name = 'other'",
        "DELETE FROM security_profiles",
        "CREATE TABLE mine (a int)",
        "CREATE TEMPORARY TABLE mine (a int)",
    ] {
        refused(statement).await;
    }
    db.remove().await;
}

/// The test above sees what a later structure could open by accident.
#[tokio::test]
async fn the_rights_test_notices_each_way_to_more_rights() {
    let db = TestDatabase::create().await;
    let store = db.store().await;
    let job = store.job();
    let role = format!("{}_job", db.access.database);
    for statement in [
        "CREATE VIEW a_view AS SELECT * FROM study_notes".to_string(),
        "CREATE TABLE a_partitioned (a int) PARTITION BY RANGE (a)".to_string(),
        "CREATE SCHEMA beside".to_string(),
        "CREATE TABLE beside.a_table (a int)".to_string(),
        "CREATE SEQUENCE a_sequence".to_string(),
        "CREATE FUNCTION a_function() RETURNS int LANGUAGE sql SECURITY DEFINER AS 'SELECT 1'"
            .to_string(),
        format!("GRANT UPDATE ON a_view, a_partitioned, beside.a_table TO {role}"),
        format!("GRANT UPDATE (rationale) ON study_revisions TO {role}"),
        format!("GRANT USAGE ON SEQUENCE a_sequence TO {role}"),
        format!("GRANT {0}_app TO {role}", db.access.database),
    ] {
        db.run_as_owner(&statement).await;
    }
    assert_eq!(
        job.tables_with_right("UPDATE").await,
        [
            "a_partitioned",
            "a_view",
            "beside.a_table",
            "members",
            "sessions",
            "study_folds",
            "study_revisions"
        ],
        "its own, and those of the role that it became a member of"
    );
    assert_eq!(
        job.ways_around().await,
        [
            "function a_function".to_string(),
            // Through the application role, that it became a member of.
            "function delete_study".to_string(),
            format!("member of {}_app", db.access.database),
            "sequence a_sequence".to_string(),
        ]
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
