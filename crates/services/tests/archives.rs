//! A member archives a study and brings it back (epic shared-studies, story 14, E03-REQ-187 to
//! 199). EODHD is the stand-in; no test reaches the real service.

mod common;

use common::eodhd::{Here, here};
use serde_json::{Map, Value, json};
use steadyinvest_services::{
    AccessLevel, AgentFunction, Caller, CashRequest, Entry, HistoryItem, Refusal, StudyRequest,
    study_json,
};
use uuid::Uuid;

const NESN: &str = "NESN.SW";

/// NESN.SW fetched and studied by Anna.
async fn studied() -> (Here, Uuid) {
    let here = here().await.with_key().await;
    here.services.look_up(&here.anna, NESN).await.unwrap();
    let request = StudyRequest {
        ticker: NESN.to_string(),
        ..Default::default()
    };
    let id = here
        .services
        .create_study(&here.anna, &request)
        .await
        .unwrap()
        .id;
    (here, id)
}

async fn account(here: &Here) -> Uuid {
    here.services
        .create_bank_account(&here.anna, Uuid::now_v7(), "UBS CHF", "CHF")
        .await
        .unwrap()
        .bank_account
        .unwrap()
}

fn trade(kind: &str, account: Uuid, date: &str, quantity: &str, settled: &str) -> CashRequest {
    CashRequest {
        kind: kind.to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        amount: settled.to_string(),
        security: Some(NESN.to_string()),
        quantity: Some(quantity.to_string()),
        price: Some("90.00".to_string()),
        fees: Some("0.00".to_string()),
        ..CashRequest::default()
    }
}

fn opening(account: Uuid, quantity: &str, cost: &str) -> CashRequest {
    CashRequest {
        kind: "opening_holding".to_string(),
        date: "2027-01-01".to_string(),
        bank_account: Some(account),
        security: Some(NESN.to_string()),
        quantity: Some(quantity.to_string()),
        cost: Some(cost.to_string()),
        cost_chf: Some(cost.to_string()),
        ..CashRequest::default()
    }
}

async fn record(here: &Here, request: &CashRequest) -> Result<i32, Refusal> {
    let done = here
        .services
        .record_entry(&here.anna, Uuid::now_v7(), request)
        .await?;
    Ok(done.entries[0])
}

async fn entry_id(here: &Here, number: i32) -> Uuid {
    let page = here.services.portfolio(&here.anna).await.unwrap();
    page.entries.iter().find(|e| e.number == number).unwrap().id
}

async fn archived(here: &Here, id: Uuid) -> Option<Value> {
    let study = study_json(&here.services.study(&here.anna, id).await.unwrap());
    Some(study["archived"].clone()).filter(|a| !a.is_null())
}

/// A run of all asks the stand-in for the prices of NESN.SW.
async fn in_runs(here: &Here) -> bool {
    let before = here.eodhd.seen().len();
    here.update().await;
    here.eodhd.seen()[before..]
        .iter()
        .any(|s| s.path == format!("eod/{NESN}"))
}

async fn on_watchlist(here: &Here) -> bool {
    let lines = here.services.watchlist(&here.anna).await.unwrap();
    lines.iter().any(|l| l.symbol == NESN)
}

/// The latest archiving or bringing back in the history of the study.
async fn last_archive_event(here: &Here, id: Uuid) -> steadyinvest_store::ArchiveEvent {
    let history = here.services.history(&here.anna, id).await.unwrap();
    history
        .into_iter()
        .find_map(|item| match item {
            HistoryItem::Archive(a) => Some(a),
            _ => None,
        })
        .expect("an archiving in the history")
}

/// E03-REQ-187, 190, 192, 194, 195, E03-REQ-12 amended — an archiving with a reason keeps every
/// revision, validation, note and fact; the study leaves the runs and the watchlist, is read only
/// but takes notes, and comes back as it was.
#[tokio::test]
async fn an_archived_study_keeps_everything_and_comes_back_as_it_was() {
    let (here, id) = studied().await;
    let tables = [
        "study_revisions",
        "study_validations",
        "study_notes",
        "facts",
    ];
    assert!(in_runs(&here).await && on_watchlist(&here).await);
    let mut before = Vec::new();
    for table in tables {
        before.push(here.db.digest(table).await);
    }
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    assert!(matches!(
        here.services.archive_study(&rita, id, None).await,
        Err(Refusal::NotAllowed)
    ));

    here.services
        .archive_study(&here.anna, id, Some("  Plus suivi \r\n"))
        .await
        .unwrap();
    let mut after = Vec::new();
    for table in tables {
        after.push(here.db.digest(table).await);
    }
    assert_eq!(before, after);
    let archiving = archived(&here, id).await.unwrap();
    assert_eq!(archiving["by"], "Anna");
    assert_eq!(archiving["reason"], "Plus suivi");
    let listed = here.services.studies(&here.anna).await.unwrap();
    assert!(listed[0].line.archived.is_some());
    // E03-REQ-195 — neither followed nor held: out of the runs and off the watchlist.
    assert!(!in_runs(&here).await);
    assert!(!on_watchlist(&here).await);
    // Out of the runs, its price is not refreshed either, and the refusal says why.
    assert!(matches!(
        here.services.refresh_price(&here.anna, id).await,
        Err(Refusal::StudyArchived)
    ));
    let event = last_archive_event(&here, id).await;
    assert!(event.archived);
    assert_eq!(event.by, "Anna");
    assert_eq!(event.reason.as_deref(), Some("Plus suivi"));
    assert!(matches!(
        here.services.archive_study(&here.anna, id, None).await,
        Err(Refusal::StudyArchived)
    ));
    // E03-REQ-192 — read only, notes aside.
    assert!(matches!(
        here.services.take_lock(&here.anna, id).await,
        Err(Refusal::StudyArchived)
    ));
    here.services
        .add_note(&here.anna, id, "Archived: the margins fell.", false, None)
        .await
        .unwrap();

    here.services
        .bring_back_study(&here.anna, id)
        .await
        .unwrap();
    assert!(archived(&here, id).await.is_none());
    assert!(in_runs(&here).await && on_watchlist(&here).await);
    let event = last_archive_event(&here, id).await;
    assert!(!event.archived);
    assert_eq!(event.entry, None);
    assert!(matches!(
        here.services.bring_back_study(&here.anna, id).await,
        Err(Refusal::NotArchived)
    ));
    here.services.take_lock(&here.anna, id).await.unwrap();
    here.db.remove().await;
}

/// E03-REQ-195 — a followed security keeps its row and its runs; the row says its study is
/// archived.
#[tokio::test]
async fn a_followed_security_keeps_its_row_when_its_study_is_archived() {
    let here = here().await.with_key().await;
    here.services.look_up(&here.anna, NESN).await.unwrap();
    // Followed first, then studied: following a security that its study lists adds nothing.
    here.services.follow(&here.anna, NESN).await.unwrap();
    let request = StudyRequest {
        ticker: NESN.to_string(),
        ..Default::default()
    };
    let id = here
        .services
        .create_study(&here.anna, &request)
        .await
        .unwrap()
        .id;
    here.services
        .archive_study(&here.anna, id, None)
        .await
        .unwrap();
    assert!(in_runs(&here).await);
    let lines = here.services.watchlist(&here.anna).await.unwrap();
    let line = lines.iter().find(|l| l.symbol == NESN).unwrap();
    assert_eq!(line.study, Some(id));
    assert!(line.study_archived);
    here.db.remove().await;
}

/// E03-REQ-189, 192 — under another member's edit lock, or the caller's own, the archiving is
/// refused with that member's name; once archived, an entry or a validation with an old token is
/// refused as archived.
#[tokio::test]
async fn a_study_under_an_edit_lock_is_not_archived() {
    let (here, id) = studied().await;
    let ben = here.member("Ben", AccessLevel::Studies).await;
    let lock = here.services.take_lock(&ben, id).await.unwrap();
    for who in [&here.anna, &ben] {
        match here.services.archive_study(who, id, None).await {
            Err(Refusal::ArchiveLocked { by }) => assert_eq!(by, "Ben"),
            other => panic!("{other:?}"),
        }
    }
    here.services.end_lock(&ben, id, lock.token).await.unwrap();
    here.services
        .archive_study(&here.anna, id, None)
        .await
        .unwrap();
    let entry = Entry::Judgment {
        field: "judged_avg_high_pe".to_string(),
        value: Some("20".to_string()),
    };
    assert!(matches!(
        here.services
            .enter(&ben, id, lock.token, lock.version, &entry)
            .await,
        Err(Refusal::StudyArchived)
    ));
    assert!(matches!(
        here.services
            .validate(&ben, id, lock.token, lock.version)
            .await,
        Err(Refusal::StudyArchived)
    ));
    here.db.remove().await;
}

/// E03-REQ-188 — a held security's study, by a buy or by an opening holding only, is not archived;
/// sold out to zero, it is.
#[tokio::test]
async fn a_held_security_keeps_its_study_out_of_the_archive() {
    let (here, id) = studied().await;
    let chf = account(&here).await;
    let opened = record(&here, &opening(chf, "10", "800")).await.unwrap();
    assert!(matches!(
        here.services.archive_study(&here.anna, id, None).await,
        Err(Refusal::SecurityHeld)
    ));
    record(&here, &trade("buy", chf, "2027-03-02", "5", "450.00"))
        .await
        .unwrap();
    here.services
        .cancel_entry(
            &here.anna,
            Uuid::now_v7(),
            entry_id(&here, opened).await,
            "typo",
        )
        .await
        .unwrap();
    // Held by the buy alone now.
    assert!(matches!(
        here.services.archive_study(&here.anna, id, None).await,
        Err(Refusal::SecurityHeld)
    ));
    record(&here, &trade("sell", chf, "2027-03-03", "5", "450.00"))
        .await
        .unwrap();
    here.services
        .archive_study(&here.anna, id, None)
        .await
        .unwrap();
    here.db.remove().await;
}

/// E03-REQ-197, 198, owner default Q-D — a buy or an opening holding of a security whose study is
/// archived is refused without the confirmation, and nothing is recorded; confirmed, it is recorded
/// and brings the study back in the same transaction, by the recording member, naming the entry.
/// The cancellation of a sell that makes the security held again is treated as a buy.
#[tokio::test]
async fn a_buy_brings_an_archived_study_back_only_when_confirmed() {
    let (here, id) = studied().await;
    let chf = account(&here).await;
    here.services
        .archive_study(&here.anna, id, None)
        .await
        .unwrap();
    let entries = here.db.digest("portfolio_entries").await;
    for request in [
        trade("buy", chf, "2027-03-02", "10", "900.00"),
        opening(chf, "10", "800"),
    ] {
        match record(&here, &request).await {
            Err(Refusal::StudyArchivedConfirm { symbols }) => assert_eq!(symbols, NESN),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(here.db.digest("portfolio_entries").await, entries);
    assert!(archived(&here, id).await.is_some());

    let ben = here.member("Ben", AccessLevel::Studies).await;
    let buy = CashRequest {
        confirm_archived: true,
        ..trade("buy", chf, "2027-03-02", "10", "900.00")
    };
    let number = here
        .services
        .record_entry(&ben, Uuid::now_v7(), &buy)
        .await
        .unwrap()
        .entries[0];
    assert!(archived(&here, id).await.is_none());
    let event = last_archive_event(&here, id).await;
    assert!(!event.archived);
    assert_eq!(event.by, "Ben");
    assert_eq!(event.entry, Some(number));

    // Q-D — sold out, archived again; cancelling the sell makes it held again.
    let sold = record(&here, &trade("sell", chf, "2027-03-03", "10", "900.00"))
        .await
        .unwrap();
    here.services
        .archive_study(&here.anna, id, None)
        .await
        .unwrap();
    let sell = entry_id(&here, sold).await;
    assert!(matches!(
        here.services
            .cancel_entry(&here.anna, Uuid::now_v7(), sell, "never sold")
            .await,
        Err(Refusal::StudyArchivedConfirm { .. })
    ));
    let done = here
        .services
        .cancel_entry_confirmed(&here.anna, Uuid::now_v7(), sell, "never sold", true)
        .await
        .unwrap();
    assert!(archived(&here, id).await.is_none());
    assert_eq!(
        last_archive_event(&here, id).await.entry,
        Some(done.entries[0])
    );
    // A confirmation on an entry that brings nothing back changes nothing.
    let deposit = CashRequest {
        kind: "deposit".to_string(),
        date: "2027-03-04".to_string(),
        bank_account: Some(chf),
        amount: "100.00".to_string(),
        member: Some(here.anna.member().id),
        confirm_archived: true,
        ..CashRequest::default()
    };
    record(&here, &deposit).await.unwrap();
    here.db.remove().await;
}

/// The key of a member of this level, and the agent that it lets in.
async fn agent(here: &Here, name: &str) -> Caller {
    let member = here.member(name, AccessLevel::Studies).await;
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

async fn ask(
    here: &Here,
    agent: &Caller,
    function: AgentFunction,
    given: Value,
) -> Result<Value, Refusal> {
    let Value::Object(given) = given else {
        unreachable!()
    };
    let given: Map<String, Value> = given;
    let call = function.call(&given)?;
    let read = here.services.agent_call(agent, call).await?;
    Ok(serde_json::to_value(&read).unwrap())
}

/// E03-REQ-191, 196 — list_studies leaves archived studies out unless asked; read_study and
/// read_notes answer and say it is archived; a proposal on it is refused; no function archives,
/// brings back or deletes a study.
#[tokio::test]
async fn agents_see_an_archived_study_only_when_they_ask_and_never_archive() {
    let (here, id) = studied().await;
    let claude = agent(&here, "Bob").await;
    here.services
        .archive_study(&here.anna, id, Some("Plus suivi"))
        .await
        .unwrap();
    let list = ask(&here, &claude, AgentFunction::ListStudies, json!({}))
        .await
        .unwrap();
    assert_eq!(list["studies"], json!([]));
    for include in [json!(true), json!("true")] {
        let list = ask(
            &here,
            &claude,
            AgentFunction::ListStudies,
            json!({ "include_archived": include }),
        )
        .await
        .unwrap();
        assert_eq!(list["studies"][0]["archived"]["reason"], "Plus suivi");
    }
    assert!(matches!(
        ask(
            &here,
            &claude,
            AgentFunction::ListStudies,
            json!({ "include_archived": "yes" })
        )
        .await,
        Err(Refusal::InvalidInput {
            name: "include_archived"
        })
    ));
    let study = ask(
        &here,
        &claude,
        AgentFunction::ReadStudy,
        json!({ "id": id.to_string() }),
    )
    .await
    .unwrap();
    assert_eq!(study["archived"]["by"], "Anna");
    let notes = ask(
        &here,
        &claude,
        AgentFunction::ReadNotes,
        json!({ "id": id.to_string() }),
    )
    .await
    .unwrap();
    assert_eq!(notes["archived"]["by"], "Anna");
    let version = study["last_change"]["revision"].clone();
    let proposal = json!({
        "study": id.to_string(),
        "study_version": version,
        "field": "judged_avg_high_pe",
        "value": "20",
        "text": "The P/E stayed near 20.",
    });
    assert!(matches!(
        ask(&here, &claude, AgentFunction::ProposeJudgment, proposal).await,
        Err(Refusal::StudyArchived)
    ));
    for function in AgentFunction::ALL {
        let name = function.name();
        assert!(
            !["archive", "bring", "delete", "remove"]
                .iter()
                .any(|w| name.contains(w)),
            "{name}"
        );
    }
    here.db.remove().await;
}

/// E03-REQ-192 — a value that an agent proposed before the archiving is not accepted after it.
#[tokio::test]
async fn a_proposal_made_before_the_archiving_is_not_accepted() {
    let (here, id) = studied().await;
    let claude = agent(&here, "Bob").await;
    let study = ask(
        &here,
        &claude,
        AgentFunction::ReadStudy,
        json!({ "id": id.to_string() }),
    )
    .await
    .unwrap();
    let proposal = json!({
        "study": id.to_string(),
        "study_version": study["last_change"]["revision"].clone(),
        "field": "judged_avg_high_pe",
        "value": "20",
        "text": "The P/E stayed near 20.",
    });
    let proposed = ask(&here, &claude, AgentFunction::ProposeJudgment, proposal)
        .await
        .unwrap();
    let proposal: Uuid = proposed["id"].as_str().unwrap().parse().unwrap();
    here.services
        .archive_study(&here.anna, id, None)
        .await
        .unwrap();
    assert!(matches!(
        here.services
            .accept_judgment_proposal(&here.anna, id, proposal, Uuid::now_v7(), 1)
            .await,
        Err(Refusal::StudyArchived)
    ));
    here.db.remove().await;
}

/// E03-REQ-198 — a confirmed opening holding brings the study back, naming the entry.
#[tokio::test]
async fn a_confirmed_opening_holding_brings_the_study_back() {
    let (here, id) = studied().await;
    let chf = account(&here).await;
    here.services
        .archive_study(&here.anna, id, None)
        .await
        .unwrap();
    let request = CashRequest {
        confirm_archived: true,
        ..opening(chf, "10", "800")
    };
    let number = record(&here, &request).await.unwrap();
    assert!(archived(&here, id).await.is_none());
    assert_eq!(last_archive_event(&here, id).await.entry, Some(number));
    here.db.remove().await;
}

/// The latest write decides, whatever moment its command read before waiting for the locks: a
/// bringing back whose moment was read before the archiving it waited for still brings the study
/// back, and the history keeps the order of the writes.
#[tokio::test]
async fn the_latest_write_decides_whatever_moment_it_read() {
    let (here, id) = studied().await;
    here.services
        .archive_study(&here.anna, id, None)
        .await
        .unwrap();
    here.clock.advance(jiff::SignedDuration::from_secs(-60));
    here.services
        .bring_back_study(&here.anna, id)
        .await
        .unwrap();
    assert!(archived(&here, id).await.is_none());
    assert!(!last_archive_event(&here, id).await.archived);
    here.db.remove().await;
}
