//! An update of the server keeps what the members wrote: a filled database goes through the
//! migrations of epic 4, and each earlier column keeps its values.

use steadyinvest_store::testing::TestDatabase;

/// Accounts, as the version with structure 3 wrote them.
const ACCOUNTS: [&str; 6] = [
    "INSERT INTO members (id, name, name_key, password_hash, access_level, language, created_at, \
       password_temporary, closed_at) VALUES \
     ('00000000-0000-7000-8000-000000000001', 'Anna', 'anna', 'x', 'administrator', 'fr', \
       '2026-12-01T08:00Z', false, NULL), \
     ('00000000-0000-7000-8000-000000000002', 'Bob', 'bob', 'y', 'studies', 'en', \
       '2026-12-02T08:00Z', true, '2026-12-03T08:00Z')",
    "INSERT INTO sessions VALUES \
     ('\\x01', '00000000-0000-7000-8000-000000000001', '2026-12-01T08:00Z', '2026-12-01T09:00Z')",
    "INSERT INTO sign_in_failures VALUES (gen_random_uuid(), 'bob', '2026-12-02T08:00Z')",
    "INSERT INTO account_events VALUES (gen_random_uuid(), \
     '00000000-0000-7000-8000-000000000002', NULL, 'created', '2026-12-02T08:00Z', 'studies')",
    "INSERT INTO mail_settings VALUES (gen_random_uuid(), 'smtp.example.org', 587, 'starttls', \
     NULL, 'club@example.org', '00000000-0000-7000-8000-000000000001', '2026-12-02T08:00Z')",
    "INSERT INTO backup_runs VALUES \
     (gen_random_uuid(), 'nightly', '2026-12-02T02:00Z', NULL, 'no space')",
];

/// Studies, as the version with structure 9 wrote them.
const STUDIES: [&str; 15] = [
    "INSERT INTO securities VALUES \
     ('00000000-0000-7000-8000-000000000011', 'NESN.SW', '2026-12-10T08:00Z')",
    "INSERT INTO security_profiles VALUES (gen_random_uuid(), \
     '00000000-0000-7000-8000-000000000011', 'Example Foods SA', 'SW', 'CHF', 'CHF', 'eodhd', \
     '2026-12-10T08:00Z', NULL)",
    "INSERT INTO facts VALUES \
     ('00000000-0000-7000-8000-000000000021', '00000000-0000-7000-8000-000000000011', 'price', \
       '2026-12-09', 1, 84.50, 'CHF', 'eodhd', '2026-12-10T08:00Z', \
       '00000000-0000-7000-8000-000000000001'), \
     ('00000000-0000-7000-8000-000000000022', '00000000-0000-7000-8000-000000000011', 'eps', \
       '2025', 2, 4.1200, 'CHF', 'typed', '2026-12-10T08:00Z', NULL)",
    "INSERT INTO watchlist_events VALUES (gen_random_uuid(), \
     '00000000-0000-7000-8000-000000000011', '00000000-0000-7000-8000-000000000001', 'follow', \
     '2026-12-10T08:00Z')",
    "INSERT INTO studies VALUES ('00000000-0000-7000-8000-000000000031', \
     '00000000-0000-7000-8000-000000000011', 'Example Foods SA', 'CHF', 'CHF', \
     '00000000-0000-7000-8000-000000000001', '2026-12-10T08:00Z')",
    "INSERT INTO study_edit_sessions VALUES ('00000000-0000-7000-8000-000000000041', \
     '00000000-0000-7000-8000-000000000031', '00000000-0000-7000-8000-000000000001', \
     gen_random_uuid(), '2026-12-10T08:00Z')",
    "INSERT INTO study_edit_session_ends VALUES ('00000000-0000-7000-8000-000000000041', \
     '2026-12-10T09:00Z', 'idle', NULL)",
    "INSERT INTO study_edit_activity VALUES \
     ('00000000-0000-7000-8000-000000000041', '2026-12-10T08:30Z')",
    "INSERT INTO study_revisions VALUES ('00000000-0000-7000-8000-000000000051', \
     '00000000-0000-7000-8000-000000000031', 1, 'validation', '{\"growth\": \"7.50\"}', 'Steady.', \
     '00000000-0000-7000-8000-000000000001', '2026-12-10T08:40Z', \
     '00000000-0000-7000-8000-000000000041', 'validation', NULL, '{}')",
    "INSERT INTO study_revision_facts VALUES ('00000000-0000-7000-8000-000000000051', \
     '00000000-0000-7000-8000-000000000022', 'validated')",
    "INSERT INTO study_folds VALUES ('00000000-0000-7000-8000-000000000001', \
     '00000000-0000-7000-8000-000000000031', 2, true)",
    "INSERT INTO study_validations VALUES \
     ('00000000-0000-7000-8000-000000000051', '{\"zone\": \"hold\"}')",
    "INSERT INTO study_notes VALUES ('00000000-0000-7000-8000-000000000061', \
     '00000000-0000-7000-8000-000000000031', '00000000-0000-7000-8000-000000000001', \
     '2026-12-10T08:50Z', 'A concern.', true, NULL)",
    "INSERT INTO study_concern_withdrawals VALUES ('00000000-0000-7000-8000-000000000061', \
     '00000000-0000-7000-8000-000000000001', '2026-12-10T08:55Z')",
    "UPDATE members SET number_format = 'space' WHERE name = 'Bob'",
];

#[tokio::test]
async fn a_filled_database_keeps_every_value_through_the_migrations() {
    let db = TestDatabase::create().await;
    db.migrate_up_to(3).await;
    for statement in ACCOUNTS {
        db.run_as_owner(statement).await;
    }
    let digests = async |tables: &[String]| {
        let mut all = Vec::new();
        for table in tables {
            all.push((table.clone(), db.digest(table).await));
        }
        all
    };
    let accounts = digests(&db.tables_as_they_are().await).await;
    db.migrate_up_to(9).await;
    let tables: Vec<String> = accounts.iter().map(|(t, _)| t.clone()).collect();
    assert_eq!(digests(&tables).await, accounts);

    for statement in STUDIES {
        db.run_as_owner(statement).await;
    }
    let before = digests(&db.tables_as_they_are().await).await;
    for (table, digest) in &before {
        assert!(!digest.starts_with("0:"), "{table} holds something");
    }
    // The start of the server: the backup before the migration, then the structures of epic 4.
    let store = db.store().await;
    let tables: Vec<String> = before.iter().map(|(t, _)| t.clone()).collect();
    assert_eq!(digests(&tables).await, before);
    // What was there belongs to no run, and the first update starts at its price.
    let run = store.run_as_application("SELECT FROM facts WHERE run_id IS NOT NULL");
    assert_eq!(run.await.unwrap(), 0);
    let found = store.job().securities_to_update().await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].since.as_deref(), Some("2026-12-09"));
    assert!(found[0].fetched);
    db.remove().await;
}
