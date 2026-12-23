//! A member deletes a study completely (epic shared-studies, story 16, E03-REQ-205 to 216, owner
//! decisions of 2026-12-23). Studies are typed by hand on empty studies, NESN.SW comes from the
//! stand-in; no test reaches EODHD.

mod common;

use common::eodhd::{Here, here};
use serde_json::{Map, Value, json};
use steadyinvest_services::{
    AccessLevel, AgentFunction, Caller, CashRequest, Clock, Entry, LockTaken, ProposalDecision,
    Refusal, StudyRequest, study_json,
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

async fn enter(here: &Here, who: &Caller, id: Uuid, lock: &mut LockTaken, entry: Entry) {
    let view = here
        .services
        .enter(who, id, lock.token, lock.version, &entry)
        .await
        .unwrap();
    lock.version = view.stored.revision.number;
}

fn judgment(field: &str, value: &str) -> Entry {
    Entry::Judgment {
        field: field.to_string(),
        value: Some(value.to_string()),
    }
}

/// Five complete years, the four judgments, a price and a rationale, validated by `who`, who keeps
/// the lock.
async fn validated(here: &Here, who: &Caller, id: Uuid) -> LockTaken {
    let mut lock = here.services.take_lock(who, id).await.unwrap();
    for (figure, values) in [
        ("sales", ["100", "110", "121", "133", "146"]),
        ("eps", ["4", "4.4", "4.8", "5.3", "5.8"]),
        ("high_price", ["80", "90", "95", "100", "110"]),
        ("low_price", ["50", "55", "60", "65", "70"]),
    ] {
        for (year, value) in (2020..).zip(values) {
            let figure = figure.to_string();
            let typed = Entry::Figure {
                figure: figure.clone(),
                year,
                value: Some(value.to_string()),
            };
            enter(here, who, id, &mut lock, typed).await;
            let check = Entry::Check {
                figure,
                year,
                checked: true,
            };
            enter(here, who, id, &mut lock, check).await;
        }
    }
    for (field, value) in [
        ("judged_avg_high_pe", "20"),
        ("judged_avg_low_pe", "10"),
        ("estimated_high_eps", "10"),
        ("estimated_low_eps", "5"),
    ] {
        enter(here, who, id, &mut lock, judgment(field, value)).await;
    }
    let price = Entry::Price {
        value: "100".to_string(),
    };
    enter(here, who, id, &mut lock, price).await;
    let rationale = Entry::Rationale {
        text: "Steady brand.".to_string(),
    };
    enter(here, who, id, &mut lock, rationale).await;
    let view = here
        .services
        .validate(who, id, lock.token, lock.version)
        .await
        .unwrap();
    lock.version = view.stored.revision.number;
    lock
}

/// The key of a member, and the agent that it lets in.
async fn agent(here: &Here, member: &Caller) -> Caller {
    let made = here
        .services
        .create_agent_key(&here.anna, "Claude", member.member().id)
        .await
        .unwrap();
    let arrival = here
        .services
        .agent_arrives(Some(&made.value))
        .await
        .unwrap();
    arrival.caller.unwrap()
}

async fn propose(here: &Here, agent: &Caller, study: Uuid, version: i32, field: &str) -> Uuid {
    let Value::Object(body) = json!({
        "study": study.to_string(),
        "study_version": version,
        "field": field,
        "value": "12",
        "text": "The P/E stayed between 10 and 14.",
        "links": ["https://example.org/report"],
    }) else {
        unreachable!()
    };
    let body: Map<String, Value> = body;
    let call = AgentFunction::ProposeJudgment.call(&body).unwrap();
    let read = here.services.agent_call(agent, call).await.unwrap();
    let read = serde_json::to_value(&read).unwrap();
    read["id"].as_str().unwrap().parse().unwrap()
}

async fn count(here: &Here, query: &str) -> i64 {
    let query = format!("SELECT ({query})::text");
    here.db.texts(&query).await[0].parse().unwrap()
}

async fn may_delete(here: &Here, who: &Caller, id: Uuid) -> bool {
    let view = here.services.study(who, id).await.unwrap();
    study_json(&view)["may_delete"].as_bool().unwrap()
}

/// Every table that names a study, directly or through a table that does, as the foreign keys of
/// the database say: a later table that names one must be added to the function `delete_study`.
async fn tables_of_a_study(here: &Here) -> Vec<String> {
    here.db
        .texts(
            "WITH RECURSIVE named(t) AS ( \
               SELECT 'studies'::regclass \
               UNION SELECT c.conrelid::regclass FROM pg_constraint c JOIN named n \
                 ON c.confrelid = n.t WHERE c.contype = 'f' AND c.conrelid <> c.confrelid \
                 AND c.conrelid <> 'study_deletions'::regclass) \
             SELECT t::text FROM named ORDER BY 1",
        )
        .await
}

const STUDY_TABLES: [&str; 16] = [
    "judgment_decisions",
    "judgment_proposals",
    "studies",
    "study_archive_events",
    "study_concern_withdrawals",
    "study_edit_activity",
    "study_edit_session_ends",
    "study_edit_sessions",
    "study_fact_decisions",
    "study_folds",
    "study_notes",
    "study_revision_facts",
    "study_revisions",
    "study_validations",
    "validation_migration_confirmations",
    "validation_migrations",
];

/// The rows of each table of a study that belong to the study `id`, through their parents.
fn rows_of(id: Uuid) -> Vec<(&'static str, String)> {
    let revisions = format!("SELECT id FROM study_revisions WHERE study_id = '{id}'");
    let notes = format!("SELECT id FROM study_notes WHERE study_id = '{id}'");
    let proposals = format!("SELECT id FROM judgment_proposals WHERE study_id = '{id}'");
    let sessions = format!("SELECT id FROM study_edit_sessions WHERE study_id = '{id}'");
    vec![
        (
            "judgment_decisions",
            format!(
                "SELECT count(*) FROM judgment_decisions WHERE proposal_id IN ({proposals}) \
                 OR revision_id IN ({revisions})"
            ),
        ),
        (
            "judgment_proposals",
            format!("SELECT count(*) FROM ({proposals}) x"),
        ),
        (
            "studies",
            format!("SELECT count(*) FROM studies WHERE id = '{id}'"),
        ),
        (
            "study_archive_events",
            format!("SELECT count(*) FROM study_archive_events WHERE study_id = '{id}'"),
        ),
        (
            "study_concern_withdrawals",
            format!("SELECT count(*) FROM study_concern_withdrawals WHERE note_id IN ({notes})"),
        ),
        (
            "study_edit_activity",
            format!("SELECT count(*) FROM study_edit_activity WHERE session_id IN ({sessions})"),
        ),
        (
            "study_edit_session_ends",
            format!(
                "SELECT count(*) FROM study_edit_session_ends WHERE session_id IN ({sessions})"
            ),
        ),
        (
            "study_edit_sessions",
            format!("SELECT count(*) FROM ({sessions}) x"),
        ),
        (
            "study_fact_decisions",
            format!("SELECT count(*) FROM study_fact_decisions WHERE revision_id IN ({revisions})"),
        ),
        (
            "study_folds",
            format!("SELECT count(*) FROM study_folds WHERE study_id = '{id}'"),
        ),
        ("study_notes", format!("SELECT count(*) FROM ({notes}) x")),
        (
            "study_revision_facts",
            format!("SELECT count(*) FROM study_revision_facts WHERE revision_id IN ({revisions})"),
        ),
        (
            "study_revisions",
            format!("SELECT count(*) FROM ({revisions}) x"),
        ),
        (
            "study_validations",
            format!("SELECT count(*) FROM study_validations WHERE revision_id IN ({revisions})"),
        ),
        (
            "validation_migrations",
            format!(
                "SELECT count(*) FROM validation_migrations WHERE revision_id IN ({revisions})"
            ),
        ),
        (
            "validation_migration_confirmations",
            format!(
                "SELECT count(*) FROM validation_migration_confirmations WHERE migration_id IN \
                 (SELECT id FROM validation_migrations WHERE revision_id IN ({revisions}))"
            ),
        ),
    ]
}

/// E03-REQ-205, 206, 209 to 212, 215 — a study with every kind of record is deleted by an
/// administrator: no row of any table names it, the other study keeps all of its own, the security
/// keeps its facts and its watchlist row, one line of the log says who, when and why, and a study
/// of the security can be created again. Its creator may not delete it once validated.
#[tokio::test]
async fn a_deleted_study_leaves_no_row_behind_and_the_security_keeps_its_data() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let ben = here.member("Ben", AccessLevel::Studies).await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let claude = agent(&here, &bob).await;
    assert_eq!(tables_of_a_study(&here).await, STUDY_TABLES);

    let id = hand(&here, &bob, "DEL.SW").await;
    let kept = hand(&here, &bob, "KEEP.SW").await;
    here.services
        .add_note(&ben, kept, "Kept.", true, None)
        .await
        .unwrap();
    // Revisions, the facts they use, a validation; activity of the session; folds.
    let mut lock = validated(&here, &bob, id).await;
    // Past the gap after the last entry, the signal is recorded (E03-REQ-54).
    here.clock.advance(jiff::SignedDuration::from_mins(2));
    here.services.signal(&bob, id, lock.token).await.unwrap();
    here.services.fold(&bob, id, 1, true).await.unwrap();
    here.services.fold(&ben, id, 2, true).await.unwrap();
    // A proposal accepted, one rejected, one waiting.
    for field in [
        "judged_avg_high_pe",
        "judged_avg_low_pe",
        "projected_sales_growth_pct",
    ] {
        propose(&here, &claude, id, lock.version, field).await;
    }
    let proposals = here
        .services
        .study_judgment_proposals(&bob, id)
        .await
        .unwrap();
    let view = here
        .services
        .accept_judgment_proposal(&bob, id, proposals[0].id, lock.token, lock.version)
        .await
        .unwrap();
    lock.version = view.stored.revision.number;
    here.services
        .decide_proposal(&bob, proposals[1].id, ProposalDecision::Reject)
        .await
        .unwrap();
    here.services.end_lock(&bob, id, lock.token).await.unwrap();
    // A note, its correction, a concern withdrawn.
    let notes = here
        .services
        .add_note(&ben, id, "Margins fall.", true, None)
        .await
        .unwrap();
    let first = notes[0].note.id;
    here.services
        .add_note(&ben, id, "Margins fall a little.", false, Some(first))
        .await
        .unwrap();
    let notes = here
        .services
        .add_note(&ben, id, "Debt rises.", true, None)
        .await
        .unwrap();
    let concern = notes.last().unwrap().note.id;
    here.services
        .withdraw_concern(&ben, id, concern)
        .await
        .unwrap();
    // A decision of the review of new data, as the review records it.
    here.db
        .run_as_owner(&format!(
            "INSERT INTO study_fact_decisions SELECT r.id, f.fact_id, 'declined', NULL \
             FROM study_revisions r JOIN study_revision_facts f ON f.revision_id = r.id \
             WHERE r.study_id = '{id}' ORDER BY r.number DESC LIMIT 1"
        ))
        .await;
    // E01-REQ-44 — its validation read again under the current method, and confirmed.
    here.db
        .run_as_owner(&format!(
            "INSERT INTO validation_migrations (id, revision_id, method_version, verdict, \
             range_moved, migrated_at) SELECT gen_random_uuid(), v.revision_id, \
             'ssg-9.9.9', v.verdict, true, now() FROM study_validations v \
             JOIN study_revisions r ON r.id = v.revision_id WHERE r.study_id = '{id}'"
        ))
        .await;
    here.db
        .run_as_owner(&format!(
            "INSERT INTO validation_migration_confirmations SELECT g.id, r.author_id, now() \
             FROM validation_migrations g JOIN study_revisions r ON r.id = g.revision_id \
             WHERE r.study_id = '{id}'"
        ))
        .await;
    // Archived, brought back, archived again: an archived study is deleted too.
    here.services
        .archive_study(&ben, id, Some("Not followed"))
        .await
        .unwrap();
    here.services.bring_back_study(&ben, id).await.unwrap();
    here.services.archive_study(&ben, id, None).await.unwrap();
    // Followed by Ben: a studied security that is not archived is listed without it.
    here.services.follow(&ben, "DEL.SW").await.unwrap();
    for (table, rows) in rows_of(id) {
        assert!(
            count(&here, &rows).await > 0,
            "nothing to delete in {table}"
        );
    }
    let mut of_kept = Vec::new();
    for (_, rows) in rows_of(kept) {
        of_kept.push(count(&here, &rows).await);
    }
    let security = [
        "securities",
        "facts",
        "security_profiles",
        "watchlist_events",
        "candidate_proposals",
        "splits",
        "split_decisions",
        "portfolio_entries",
    ];
    let mut before = Vec::new();
    for table in security {
        before.push(here.db.digest(table).await);
    }

    // E03-REQ-206 — read-only, a key, the creator once it is validated, another member.
    assert!(!may_delete(&here, &bob, id).await);
    assert!(!may_delete(&here, &ben, id).await);
    assert!(!may_delete(&here, &rita, id).await);
    assert!(may_delete(&here, &here.anna, id).await);
    for who in [&rita, &claude] {
        assert!(matches!(
            here.services
                .delete_study(who, id, "DEL.SW", "Mistake")
                .await,
            Err(Refusal::NotAllowed)
        ));
    }
    for who in [&bob, &ben] {
        assert!(matches!(
            here.services
                .delete_study(who, id, "DEL.SW", "Mistake")
                .await,
            Err(Refusal::StudyDeletionNotAllowed)
        ));
    }
    // E03-REQ-209, 210 — the symbol typed again, and a reason of 1 to 500 characters.
    match here
        .services
        .delete_study(&here.anna, id, "DEL.S", "Mistake")
        .await
    {
        Err(Refusal::DeletionSymbolMismatch { symbol }) => assert_eq!(symbol, "DEL.SW"),
        other => panic!("{other:?}"),
    }
    for reason in [" \n ".to_string(), "x".repeat(501), "a\u{1b}b".to_string()] {
        assert!(matches!(
            here.services
                .delete_study(&here.anna, id, "DEL.SW", &reason)
                .await,
            Err(Refusal::InvalidReason { max: 500 })
        ));
    }
    assert_eq!(count(&here, &rows_of(id)[2].1).await, 1);

    let symbol = here
        .services
        .delete_study(&here.anna, id, " del.sw ", "  Created by mistake\n")
        .await
        .unwrap();
    assert_eq!(symbol, "DEL.SW");
    for (table, rows) in rows_of(id) {
        assert_eq!(count(&here, &rows).await, 0, "{table}");
    }
    // Nothing else: every row of the tables of a study is the other study's.
    for ((table, rows), was) in rows_of(kept).into_iter().zip(of_kept) {
        assert_eq!(count(&here, &rows).await, was, "{table}");
        let all = count(&here, &format!("SELECT count(*) FROM {table}")).await;
        assert_eq!(all, was, "{table} holds rows of no study");
    }
    let mut after = Vec::new();
    for table in security {
        after.push(here.db.digest(table).await);
    }
    assert_eq!(before, after);
    assert!(matches!(
        here.services.study(&here.anna, id).await,
        Err(Refusal::UnknownStudy)
    ));
    assert!(matches!(
        here.services
            .delete_study(&here.anna, id, "DEL.SW", "Again")
            .await,
        Err(Refusal::UnknownStudy)
    ));
    // E03-REQ-212 — followed by Ben, the security stays on the watchlist, without a study.
    let lines = here.services.watchlist(&ben).await.unwrap();
    let line = lines.iter().find(|l| l.symbol == "DEL.SW").unwrap();
    assert_eq!(line.study, None);

    // E03-REQ-211 — one line: the symbol, the member, the moment, the reason; nothing else.
    let log = here.services.log(&here.anna).await.unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].symbol, "DEL.SW");
    assert_eq!(log[0].by, "Anna");
    assert_eq!(log[0].reason, "Created by mistake");
    assert_eq!(log[0].at, here.clock.now());
    for who in [&bob, &rita, &claude] {
        assert!(matches!(
            here.services.log(who).await,
            Err(Refusal::NotAllowed)
        ));
    }
    let json = steadyinvest_services::log_json(&log);
    assert_eq!(json["lines"][0]["kind"], "study_deleted");

    // A study of the security can be made again.
    let again = hand(&here, &bob, "DEL.SW").await;
    assert_ne!(again, id);
    here.db.remove().await;
}

/// E03-REQ-206, 213 — a studies member deletes a draft of their own, not another's; an
/// administrator deletes any; the page is told who may.
#[tokio::test]
async fn a_member_deletes_their_own_draft_and_an_administrator_any_study() {
    let here = here().await;
    let ben = here.member("Ben", AccessLevel::Studies).await;
    let own = hand(&here, &ben, "BEN.SW").await;
    let annas = hand(&here, &here.anna, "ANNA.SW").await;
    let other = hand(&here, &ben, "OTHER.SW").await;
    assert!(may_delete(&here, &ben, own).await);
    assert!(!may_delete(&here, &ben, annas).await);
    assert!(may_delete(&here, &here.anna, other).await);
    assert!(matches!(
        here.services
            .delete_study(&ben, annas, "ANNA.SW", "Mistake")
            .await,
        Err(Refusal::StudyDeletionNotAllowed)
    ));
    here.services
        .delete_study(&ben, own, "BEN.SW", "Mistake")
        .await
        .unwrap();
    here.services
        .delete_study(&here.anna, other, "OTHER.SW", "Duplicate")
        .await
        .unwrap();
    let log = here.services.log(&here.anna).await.unwrap();
    let lines: Vec<(&str, &str)> = log
        .iter()
        .map(|l| (l.symbol.as_str(), l.by.as_str()))
        .collect();
    assert_eq!(lines, [("OTHER.SW", "Anna"), ("BEN.SW", "Ben")]);
    here.db.remove().await;
}

/// E03-REQ-208 — under another member's edit hand, the deletion is refused with their name; under
/// the caller's own, it goes on, and the hand goes with the study.
#[tokio::test]
async fn another_members_edit_hand_keeps_the_study() {
    let here = here().await;
    let ben = here.member("Ben", AccessLevel::Studies).await;
    let id = hand(&here, &here.anna, "HAND.SW").await;
    let lock = here.services.take_lock(&ben, id).await.unwrap();
    match here
        .services
        .delete_study(&here.anna, id, "HAND.SW", "Mistake")
        .await
    {
        Err(Refusal::DeletionLocked { by }) => assert_eq!(by, "Ben"),
        other => panic!("{other:?}"),
    }
    here.services.end_lock(&ben, id, lock.token).await.unwrap();
    let own = here.services.take_lock(&here.anna, id).await.unwrap();
    here.services
        .delete_study(&here.anna, id, "HAND.SW", "Mistake")
        .await
        .unwrap();
    // Ben's page, which still names the study, finds it gone.
    assert!(matches!(
        here.services.take_lock(&ben, id).await,
        Err(Refusal::UnknownStudy)
    ));
    assert!(matches!(
        here.services.signal(&here.anna, id, own.token).await,
        Err(Refusal::UnknownStudy | Refusal::NoLock)
    ));
    here.db.remove().await;
}

/// E03-REQ-207 — while the portfolio holds the security, its study stays; sold out, it goes, and
/// the portfolio keeps its entries.
#[tokio::test]
async fn a_held_security_keeps_its_study_and_a_sold_one_does_not() {
    let here = here().await.with_key().await;
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    let request = StudyRequest {
        ticker: "NESN.SW".to_string(),
        ..Default::default()
    };
    let id = here
        .services
        .create_study(&here.anna, &request)
        .await
        .unwrap()
        .id;
    let account = here
        .services
        .create_bank_account(&here.anna, Uuid::now_v7(), "UBS CHF", "CHF")
        .await
        .unwrap()
        .bank_account
        .unwrap();
    let trade = |kind: &str, date: &str| CashRequest {
        kind: kind.to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        amount: "900.00".to_string(),
        security: Some("NESN.SW".to_string()),
        quantity: Some("10".to_string()),
        price: Some("90.00".to_string()),
        fees: Some("0.00".to_string()),
        ..CashRequest::default()
    };
    here.services
        .record_entry(&here.anna, Uuid::now_v7(), &trade("buy", "2027-03-02"))
        .await
        .unwrap();
    assert!(matches!(
        here.services
            .delete_study(&here.anna, id, "NESN.SW", "Mistake")
            .await,
        Err(Refusal::SecurityHeldDeletion)
    ));
    // The database refuses it too, on its own.
    let statement = delete_as(id, here.anna.member().id);
    assert_eq!(refused_by_the_database(&here, &statement).await, "SD003");
    here.services
        .record_entry(&here.anna, Uuid::now_v7(), &trade("sell", "2027-03-03"))
        .await
        .unwrap();
    let entries = here.db.digest("portfolio_entries").await;
    here.services
        .delete_study(&here.anna, id, "NESN.SW", "Mistake")
        .await
        .unwrap();
    assert_eq!(here.db.digest("portfolio_entries").await, entries);
    here.db.remove().await;
}

/// The SQLSTATE with which the database refused a statement of the application role.
async fn refused_by_the_database(here: &Here, statement: &str) -> String {
    let store = here.db.shared_store().await;
    let error = store.run_as_application(statement).await.unwrap_err();
    let code = error.as_database_error().and_then(|e| e.code());
    code.map(|c| c.into_owned()).unwrap_or_default()
}

fn delete_as(id: Uuid, member: Uuid) -> String {
    format!("SELECT delete_study('{id}', gen_random_uuid(), '{member}', 'Mistake', now())")
}

/// E03-REQ-206 to 208 — the function that deletes makes the server's checks again: the
/// application role alone, under a studies member's id, deletes no validated study, none of
/// another member, none under another member's edit hand. A refusal of the database reaches the
/// member as the server's own.
#[tokio::test]
async fn the_database_keeps_a_study_that_the_rules_keep() {
    let here = here().await;
    let ben = here.member("Ben", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::Administrator).await;
    let validated_id = hand(&here, &ben, "VAL.SW").await;
    let lock = validated(&here, &ben, validated_id).await;
    let annas = hand(&here, &here.anna, "ANNA.SW").await;
    let (ben_id, anna_id) = (ben.member().id, here.anna.member().id);

    for statement in [delete_as(validated_id, ben_id), delete_as(annas, ben_id)] {
        assert_eq!(refused_by_the_database(&here, &statement).await, "SD001");
    }
    // An administrator, under Ben's edit hand.
    let statement = delete_as(validated_id, anna_id);
    assert_eq!(refused_by_the_database(&here, &statement).await, "SD002");
    here.services
        .end_lock(&ben, validated_id, lock.token)
        .await
        .unwrap();
    // A closed account deletes nothing, even its own draft.
    let draft = hand(&here, &ben, "DRAFT.SW").await;
    here.services
        .close_member(&here.anna, ben_id)
        .await
        .unwrap();
    let statement = delete_as(draft, ben_id);
    assert_eq!(refused_by_the_database(&here, &statement).await, "SD001");

    // Carl's page still says administrator; the database reads his level now.
    here.services
        .set_access_level(&here.anna, carl.member().id, AccessLevel::Studies)
        .await
        .unwrap();
    assert!(matches!(
        here.services
            .delete_study(&carl, validated_id, "VAL.SW", "Mistake")
            .await,
        Err(Refusal::StudyDeletionNotAllowed)
    ));
    assert_eq!(count(&here, "SELECT count(*) FROM studies").await, 3);
    assert_eq!(
        count(&here, "SELECT count(*) FROM study_deletions").await,
        0
    );
    here.db.remove().await;
}

/// Wait until this many sessions of the test database wait for a lock.
async fn waiting(here: &Here, sessions: i64) {
    let query = "SELECT count(*) FROM pg_stat_activity \
                 WHERE datname = current_database() AND wait_event_type = 'Lock'";
    for _ in 0..3000 {
        if count(here, query).await >= sessions {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("{sessions} sessions never waited");
}

/// Run `write` while a deletion of the study is under way: the deletion holds the rows of the
/// study and waits for its log, the write starts and waits for the deletion, then both go on.
async fn during_a_deletion<F, T>(
    here: &Here,
    id: Uuid,
    symbol: &str,
    write: impl FnOnce() -> F,
) -> T
where
    F: Future<Output = T>,
{
    let held = here.db.hold_table("study_deletions").await;
    let deletion = here
        .services
        .delete_study(&here.anna, id, symbol, "Mistake");
    let then_write = async {
        waiting(here, 1).await;
        let (written, ()) = tokio::join!(write(), async {
            waiting(here, 2).await;
            held.release().await;
        });
        written
    };
    let (deleted, written) = tokio::join!(deletion, then_write);
    assert_eq!(deleted.unwrap(), symbol);
    written
}

/// E03-REQ-205 — a note, a withdrawal or a proposal that comes while the study is being deleted
/// finds it unknown, as one that comes after: never a failure of the server.
#[tokio::test]
async fn a_write_that_races_a_deletion_finds_the_study_unknown() {
    let here = here().await;
    let ben = here.member("Ben", AccessLevel::Studies).await;

    let id = hand(&here, &here.anna, "NOTE.SW").await;
    let written = during_a_deletion(&here, id, "NOTE.SW", || {
        here.services.add_note(&ben, id, "Late.", false, None)
    })
    .await;
    assert!(
        matches!(written, Err(Refusal::UnknownStudy)),
        "{:?}",
        written.err()
    );

    let id = hand(&here, &here.anna, "WITH.SW").await;
    let notes = here
        .services
        .add_note(&ben, id, "Debt rises.", true, None)
        .await
        .unwrap();
    let concern = notes[0].note.id;
    let written = during_a_deletion(&here, id, "WITH.SW", || {
        here.services.withdraw_concern(&ben, id, concern)
    })
    .await;
    assert!(
        matches!(written, Err(Refusal::UnknownStudy)),
        "{:?}",
        written.err()
    );

    let claude = agent(&here, &here.anna).await;
    let id = hand(&here, &here.anna, "PROP.SW").await;
    let version = here
        .services
        .study(&here.anna, id)
        .await
        .unwrap()
        .stored
        .revision
        .number;
    let Value::Object(body) = json!({
        "study": id.to_string(),
        "study_version": version,
        "field": "judged_avg_high_pe",
        "value": "12",
        "text": "The P/E stayed between 10 and 14.",
        "links": ["https://example.org/report"],
    }) else {
        unreachable!()
    };
    let call = AgentFunction::ProposeJudgment.call(&body).unwrap();
    let written = during_a_deletion(&here, id, "PROP.SW", || {
        here.services.agent_call(&claude, call)
    })
    .await;
    // An agent is told "not found" of a study that is unknown, as of any other.
    assert!(
        matches!(written, Err(Refusal::NotFound)),
        "{:?}",
        written.err()
    );
    assert_eq!(count(&here, "SELECT count(*) FROM studies").await, 0);
    here.db.remove().await;
}
