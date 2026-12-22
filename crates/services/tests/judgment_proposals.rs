//! Judgment values proposed by agents, accepted by the lock holder or rejected (epic 7, story 5).
//! Studies are typed by hand on empty studies; no test reaches EODHD.

mod common;

use common::eodhd::{Here, here};
use serde_json::{Map, Value, json};
use steadyinvest_services::{
    AccessLevel, AgentCall, AgentFunction, AgentReading, Caller, Entry, HistoryItem, LockTaken,
    OPEN_PROPOSALS_MAX, ProposalDecision, Refusal, StudyRequest, study_json,
};
use uuid::Uuid;

/// The key of a member of this level, and the agent that it lets in.
async fn agent(here: &Here, key: &str, name: &str, level: AccessLevel) -> (Caller, Caller) {
    let member = here.member(name, level).await;
    let made = here
        .services
        .create_agent_key(&here.anna, key, member.member().id)
        .await
        .unwrap();
    let arrival = here
        .services
        .agent_arrives(Some(&made.value))
        .await
        .unwrap();
    (member, arrival.caller.unwrap())
}

async fn study(here: &Here, who: &Caller, ticker: &str) -> Uuid {
    let request = StudyRequest {
        ticker: ticker.to_string(),
        empty: true,
        currency: Some("CHF".to_string()),
        company_name: None,
    };
    here.services.create_study(who, &request).await.unwrap().id
}

fn judgment(field: &str, value: &str) -> Entry {
    Entry::Judgment {
        field: field.to_string(),
        value: Some(value.to_string()),
    }
}

/// Enter one value with the lock, and give the lock back at the new version.
async fn enter(here: &Here, who: &Caller, id: Uuid, lock: &mut LockTaken, entry: Entry) -> Value {
    let view = here
        .services
        .enter(who, id, lock.token, lock.version, &entry)
        .await
        .unwrap();
    lock.version = view.stored.revision.number;
    study_json(&view)
}

fn body(study: Uuid, version: i32, field: &str, value: &str) -> Map<String, Value> {
    match json!({
        "study": study.to_string(),
        "study_version": version,
        "field": field,
        "value": value,
        "text": "The P/E stayed between 10 and 14 for ten years.\n<b>bold</b>",
        "links": ["https://example.org/report"],
    }) {
        Value::Object(map) => map,
        _ => unreachable!(),
    }
}

async fn propose(here: &Here, agent: &Caller, body: &Map<String, Value>) -> Result<Value, Refusal> {
    let call = AgentFunction::ProposeJudgment.call(body)?;
    let read = here.services.agent_call(agent, call).await?;
    assert!(read.recorded());
    Ok(serde_json::to_value(&read).unwrap())
}

/// The tables of a study and its decisions, to show that nothing moved.
async fn study_tables(here: &Here) -> Vec<String> {
    let mut rows = Vec::new();
    for table in [
        "study_revisions",
        "study_revision_facts",
        "study_edit_sessions",
        "study_edit_session_ends",
        "study_validations",
        "facts",
        "judgment_decisions",
    ] {
        rows.push(here.db.digest(table).await);
    }
    rows
}

/// E07-REQ-65, 68, 12 — a proposal is stored with the revision the agent read and the value then,
/// one line in the log; the study, its lock and its validation do not move. A read-only key
/// proposes nothing.
#[tokio::test]
async fn a_judgment_proposal_is_stored_and_the_study_does_not_move() {
    let here = here().await;
    let (bob, claude) = agent(&here, "Claude laptop", "Bob", AccessLevel::Studies).await;
    let (_, reader) = agent(&here, "Reader", "Rita", AccessLevel::ReadOnly).await;
    let id = study(&here, &bob, "PROP.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    enter(
        &here,
        &bob,
        id,
        &mut lock,
        judgment("judged_avg_high_pe", "18"),
    )
    .await;
    let before = study_tables(&here).await;
    let lock_before = here.services.lock_state(&bob, id, None).await.unwrap();

    let answer = propose(
        &here,
        &claude,
        &body(id, lock.version, "judged_avg_high_pe", "12"),
    )
    .await
    .unwrap();
    assert_eq!(answer["state"], "open");
    assert_eq!(answer["judgment"], "judged_avg_high_pe");
    assert_eq!(answer["value"], "12");
    assert_eq!(answer["unit"], "multiple");
    assert_eq!(answer["currency"], Value::Null);
    assert_eq!(answer["study_version"], lock.version);
    assert_eq!(answer["value_then"], "18");
    assert_eq!(study_tables(&here).await, before, "the study is untouched");
    let lock_after = here.services.lock_state(&bob, id, None).await.unwrap();
    assert_eq!(lock_after.version, lock_before.version);
    assert_eq!(lock_after.holder, lock_before.holder);
    assert_eq!(lock_after.proposals.len(), 1, "the poll names it");

    // The page of the study and the Proposals page.
    let open = here
        .services
        .study_judgment_proposals(&bob, id)
        .await
        .unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].key_name, "Claude laptop");
    assert_eq!(open[0].value_now.as_deref(), Some("18"));
    assert_eq!(
        open[0].text,
        "The P/E stayed between 10 and 14 for ten years.\n<b>bold</b>"
    );
    let page = here.services.proposals(&here.anna).await.unwrap();
    assert_eq!(page.judgments.len(), 1);
    assert_eq!(page.judgments[0].symbol, "PROP.SW");
    // A key reads its own, never the page of a study.
    assert!(matches!(
        here.services.study_judgment_proposals(&claude, id).await,
        Err(Refusal::NotAllowed)
    ));
    let mine = here
        .services
        .agent_call(&claude, AgentCall::ListMyProposals)
        .await
        .unwrap();
    let mine = serde_json::to_value(&mine).unwrap();
    assert_eq!(mine["proposals"][0]["kind"], "judgment");
    assert_eq!(mine["proposals"][0]["study"], id.to_string());
    assert_eq!(mine["proposals"][0]["value"], "12");

    // E07-REQ-12
    let refused = propose(&here, &reader, &body(id, 1, "judged_avg_low_pe", "8")).await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
    assert_eq!(
        here.services
            .proposals(&here.anna)
            .await
            .unwrap()
            .judgments
            .len(),
        1
    );
    here.db.remove().await;
}

/// E07-REQ-66, 67 — a field that is not one of the eight numeric judgments, a value that the study
/// page would not take or that leaves the judgment's range, another unit, another revision: refused
/// by name, nothing stored. At the limits, accepted.
#[tokio::test]
async fn every_bad_judgment_proposal_is_refused_by_name() {
    let here = here().await;
    let (bob, claude) = agent(&here, "Claude laptop", "Bob", AccessLevel::Studies).await;
    let id = study(&here, &bob, "BAD.SW").await;
    let refused = |b: Map<String, Value>| {
        let here = &here;
        let claude = claude.clone();
        async move {
            match propose(here, &claude, &b).await {
                Err(Refusal::InvalidInput { name }) => name.to_string(),
                Err(Refusal::UnknownInput { name }) => name,
                other => panic!("{other:?}"),
            }
        }
    };
    let with = |field: &str, value: &str, extra: &[(&str, Value)]| {
        let mut b = body(id, 1, field, value);
        for (name, v) in extra {
            b.insert(name.to_string(), v.clone());
        }
        b
    };
    // E07-REQ-66
    for field in [
        "current_price",
        "rationale",
        "forecast_low_option",
        "excluded_years",
        // E01-REQ-22 — the starting point of the projections is a member's judgment only.
        "projection_start",
        "",
    ] {
        assert_eq!(refused(with(field, "12", &[])).await, "field", "{field}");
    }
    // E07-REQ-67 — what the page would not send.
    for value in ["abc", "1e3", "12,5", "", "12.", ".5", "+1", "NaN", "1'234"] {
        assert_eq!(
            refused(with("judged_avg_high_pe", value, &[])).await,
            "value",
            "{value}"
        );
    }
    assert_eq!(
        refused(with("judged_avg_high_pe", "12", &[("value", json!(12))])).await,
        "value"
    );
    // The range of each judgment.
    for (field, value, currency) in [
        ("judged_avg_high_pe", "-3", None),
        ("judged_avg_low_pe", "0", None),
        ("projected_sales_growth_pct", "-100", None),
        ("projected_eps_growth_pct", "-150", None),
        ("recent_severe_low", "0", Some("CHF")),
        ("present_full_year_dividend", "-1", Some("CHF")),
    ] {
        let extra: Vec<(&str, Value)> = currency
            .map(|c| ("currency", json!(c)))
            .into_iter()
            .collect();
        assert_eq!(
            refused(with(field, value, &extra)).await,
            "value",
            "{field} {value}"
        );
    }
    // The unit: the currency of the study for a per-share value, none for a ratio or a growth.
    assert_eq!(
        refused(with("estimated_high_eps", "5", &[])).await,
        "currency"
    );
    assert_eq!(
        refused(with(
            "estimated_high_eps",
            "5",
            &[("currency", json!("USD"))]
        ))
        .await,
        "currency"
    );
    assert_eq!(
        refused(with(
            "judged_avg_high_pe",
            "12",
            &[("currency", json!("CHF"))]
        ))
        .await,
        "currency"
    );
    // The revision read: one of the study's.
    for version in [json!(0), json!(2), json!("1"), json!(1.5)] {
        assert_eq!(
            refused(with(
                "judged_avg_high_pe",
                "12",
                &[("study_version", version)]
            ))
            .await,
            "study_version"
        );
    }
    // Text and links as for a candidate; anything else is refused, never stripped.
    assert_eq!(
        refused(with("judged_avg_high_pe", "12", &[("text", json!(""))])).await,
        "text"
    );
    assert_eq!(
        refused(with(
            "judged_avg_high_pe",
            "12",
            &[("links", json!(["javascript:x"]))]
        ))
        .await,
        "links"
    );
    let eleven: Vec<String> = (0..11).map(|i| format!("https://a.org/{i}")).collect();
    assert_eq!(
        refused(with(
            "judged_avg_high_pe",
            "12",
            &[("links", json!(eleven))]
        ))
        .await,
        "links"
    );
    assert_eq!(
        refused(with(
            "judged_avg_high_pe",
            "12",
            &[("rationale", json!("x"))]
        ))
        .await,
        "rationale"
    );
    // An unknown study.
    let mut unknown = body(Uuid::now_v7(), 1, "judged_avg_high_pe", "12");
    unknown.remove("links");
    assert!(matches!(
        propose(&here, &claude, &unknown).await,
        Err(Refusal::NotFound)
    ));
    assert!(
        here.services
            .proposals(&here.anna)
            .await
            .unwrap()
            .judgments
            .is_empty(),
        "nothing stored"
    );

    // At the limits; links and a null currency may be left out.
    for (field, value, currency) in [
        ("projected_sales_growth_pct", "-99.9", None),
        ("present_full_year_dividend", "0", Some("CHF")),
        ("estimated_low_eps", "-2.5", Some("CHF")),
        ("recent_severe_low", "0.01", Some("CHF")),
        ("judged_avg_low_pe", "123456789012345.1234567890", None),
    ] {
        let mut b = body(id, 1, field, value);
        b.remove("links");
        b.insert(
            "currency".to_string(),
            currency.map_or(Value::Null, |c| json!(c)),
        );
        propose(&here, &claude, &b).await.unwrap();
    }
    here.db.remove().await;
}

/// The limit of 50 open proposals is shared with the candidates; one open proposal per key, study
/// and judgment; a decided one frees its place.
#[tokio::test]
async fn the_open_limit_is_shared_and_one_judgment_is_proposed_once() {
    let here = here().await;
    let (bob, claude) = agent(&here, "Claude laptop", "Bob", AccessLevel::Studies).await;
    let (_, other) = agent(&here, "Other", "Olga", AccessLevel::Studies).await;
    let id = study(&here, &bob, "LIMIT.SW").await;
    let first = propose(&here, &claude, &body(id, 1, "judged_avg_high_pe", "12"))
        .await
        .unwrap();
    assert!(matches!(
        propose(&here, &claude, &body(id, 1, "judged_avg_high_pe", "13")).await,
        Err(Refusal::AlreadyProposed)
    ));
    // Another key may propose the same judgment.
    propose(&here, &other, &body(id, 1, "judged_avg_high_pe", "13"))
        .await
        .unwrap();
    for i in 0..OPEN_PROPOSALS_MAX - 1 {
        let candidate = json!({
            "symbol": format!("C{i}.SW"),
            "company_name": "A company",
            "text": "A text.",
            "links": ["https://example.org/"],
        });
        let call = AgentFunction::ProposeCandidate
            .call(candidate.as_object().unwrap())
            .unwrap();
        here.services.agent_call(&claude, call).await.unwrap();
    }
    assert!(matches!(
        propose(&here, &claude, &body(id, 1, "judged_avg_low_pe", "8")).await,
        Err(Refusal::TooManyOpenProposals { max: 50 })
    ));
    // A rejection frees a place.
    let first: Uuid = first["id"].as_str().unwrap().parse().unwrap();
    here.services
        .decide_proposal(&bob, first, ProposalDecision::Reject)
        .await
        .unwrap();
    propose(&here, &claude, &body(id, 1, "judged_avg_low_pe", "8"))
        .await
        .unwrap();
    here.db.remove().await;
}

/// E07-REQ-71, 72, 73 — only the lock holder accepts: another member, a key, or the Proposals page
/// changes nothing. The value is then the member's entry in a new revision, with the member as its
/// basis and no mark of an AI, and the history names the agent.
#[tokio::test]
async fn only_the_lock_holder_accepts_and_the_history_names_the_agent() {
    let here = here().await;
    let (bob, claude) = agent(&here, "Claude laptop", "Bob", AccessLevel::Studies).await;
    let cleo = here.member("Cleo", AccessLevel::Studies).await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let id = study(&here, &bob, "ACCEPT.SW").await;
    let answer = propose(&here, &claude, &body(id, 1, "judged_avg_high_pe", "12"))
        .await
        .unwrap();
    let proposal: Uuid = answer["id"].as_str().unwrap().parse().unwrap();
    let elsewhere = study(&here, &bob, "OTHER.SW").await;
    let lock = here.services.take_lock(&cleo, id).await.unwrap();
    let before = study_tables(&here).await;

    // E07-REQ-71 — Bob without the lock; Bob with Cleo's token; the Proposals page; a key; a
    // read-only member.
    let bobs = here
        .services
        .accept_judgment_proposal(&bob, id, proposal, Uuid::now_v7(), lock.version)
        .await;
    assert!(matches!(bobs, Err(Refusal::NoLock)), "{bobs:?}");
    let stolen = here
        .services
        .accept_judgment_proposal(&bob, id, proposal, lock.token, lock.version)
        .await;
    assert!(matches!(stolen, Err(Refusal::NoLock)), "{stolen:?}");
    let page = here
        .services
        .decide_proposal(&cleo, proposal, ProposalDecision::Accept)
        .await;
    assert!(matches!(page, Err(Refusal::NoLock)), "{page:?}");
    for who in [&claude, &rita] {
        let refused = here
            .services
            .accept_judgment_proposal(who, id, proposal, lock.token, lock.version)
            .await;
        assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
    }
    // Another study's address.
    assert!(matches!(
        here.services
            .accept_judgment_proposal(&cleo, elsewhere, proposal, lock.token, lock.version)
            .await,
        Err(Refusal::UnknownProposal)
    ));
    assert_eq!(study_tables(&here).await, before, "nothing changed");

    // E07-REQ-72
    let view = here
        .services
        .accept_judgment_proposal(&cleo, id, proposal, lock.token, lock.version)
        .await
        .unwrap();
    assert_eq!(view.stored.revision.number, lock.version + 1);
    assert_eq!(view.stored.revision.author, "Cleo");
    let study = study_json(&view);
    assert_eq!(study["judgment"]["values"]["judged_avg_high_pe"], "12");
    let basis = &view.bases["judged_avg_high_pe"];
    assert_eq!(basis.author, "Cleo");
    assert!(view.judgment.ai_placed.judged_avg_high_pe.is_none());
    // E07-REQ-73
    let history = here.services.history(&cleo, id).await.unwrap();
    let HistoryItem::Revision(line) = &history[0] else {
        panic!("{history:?}")
    };
    assert_eq!(line.author, "Cleo");
    assert_eq!(line.target.as_deref(), Some("judgment:judged_avg_high_pe"));
    assert_eq!(line.proposed_by.as_deref(), Some("Claude laptop"));
    let json = steadyinvest_services::history_json(&history);
    assert_eq!(json[0]["proposed_by"], "Claude laptop");
    // Decided once: by Cleo, in that revision.
    let page = here.services.proposals(&bob).await.unwrap();
    let decided = &page.judgments[0];
    assert_eq!(decided.decision.as_ref().unwrap().by, "Cleo");
    assert_eq!(decided.accepted_revision, Some(lock.version + 1));
    let again = here
        .services
        .accept_judgment_proposal(&cleo, id, proposal, lock.token, lock.version + 1)
        .await;
    assert!(
        matches!(&again, Err(Refusal::AlreadyDecided { by, accepted: true }) if by == "Cleo"),
        "{again:?}"
    );
    assert!(matches!(
        here.services
            .decide_proposal(&bob, proposal, ProposalDecision::Reject)
            .await,
        Err(Refusal::AlreadyDecided { .. })
    ));
    // Undo takes the value back, as for a typed one; the decision stays (INV-4).
    let undone = here
        .services
        .undo(&cleo, id, lock.token, lock.version + 1)
        .await
        .unwrap();
    assert_eq!(
        study_json(&undone)["judgment"]["values"]["judged_avg_high_pe"],
        Value::Null
    );
    assert!(
        here.services.proposals(&bob).await.unwrap().judgments[0]
            .decision
            .is_some()
    );
    here.db.remove().await;
}

/// E07-REQ-72 — a proposal made on a revision that changed since: both values are shown; the
/// acceptance is made on the current version, never on the one the agent read, and a page that did
/// not see the newer version is refused.
#[tokio::test]
async fn a_proposal_on_an_older_revision_shows_both_values() {
    let here = here().await;
    let (bob, claude) = agent(&here, "Claude laptop", "Bob", AccessLevel::Studies).await;
    let id = study(&here, &bob, "OLDER.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    enter(
        &here,
        &bob,
        id,
        &mut lock,
        judgment("judged_avg_high_pe", "18"),
    )
    .await;
    let read = lock.version;
    let answer = propose(&here, &claude, &body(id, read, "judged_avg_high_pe", "12"))
        .await
        .unwrap();
    let proposal: Uuid = answer["id"].as_str().unwrap().parse().unwrap();
    enter(
        &here,
        &bob,
        id,
        &mut lock,
        judgment("judged_avg_high_pe", "20"),
    )
    .await;
    let open = here
        .services
        .study_judgment_proposals(&bob, id)
        .await
        .unwrap();
    assert_eq!(open[0].study_version, read);
    assert_eq!(
        open[0].value_then.map(|v| v.to_string()).as_deref(),
        Some("18")
    );
    assert_eq!(open[0].value_now.as_deref(), Some("20"));
    assert_eq!(open[0].version_now, lock.version);
    let stale = here
        .services
        .accept_judgment_proposal(&bob, id, proposal, lock.token, read)
        .await;
    assert!(matches!(stale, Err(Refusal::StaleVersion)), "{stale:?}");
    let view = here
        .services
        .accept_judgment_proposal(&bob, id, proposal, lock.token, lock.version)
        .await
        .unwrap();
    assert_eq!(view.stored.revision.number, lock.version + 1);
    assert_eq!(
        study_json(&view)["judgment"]["values"]["judged_avg_high_pe"],
        "12"
    );
    here.db.remove().await;
}

/// E07-REQ-74 — on a validated study, accepting is typing: the study is then "changed", with the
/// same state, verdict and blockers as a twin study where the member typed the value. A value that
/// is in use already records the decision and adds no revision.
#[tokio::test]
async fn accepting_on_a_validated_study_is_typing() {
    let here = here().await;
    let (bob, claude) = agent(&here, "Claude laptop", "Bob", AccessLevel::Studies).await;
    let mut results = Vec::new();
    for (ticker, accept) in [("TYPED.SW", false), ("AGENT.SW", true)] {
        let id = study(&here, &bob, ticker).await;
        let mut lock = here.services.take_lock(&bob, id).await.unwrap();
        for (figure, values) in [
            ("sales", ["100", "110", "121", "133", "146"]),
            ("eps", ["4", "4.4", "4.8", "5.3", "5.8"]),
            ("high_price", ["80", "90", "95", "100", "110"]),
            ("low_price", ["50", "55", "60", "65", "70"]),
        ] {
            for (year, value) in (2020..=2024).zip(values) {
                let figure = figure.to_string();
                let value = Some(value.to_string());
                enter(
                    &here,
                    &bob,
                    id,
                    &mut lock,
                    Entry::Figure {
                        figure: figure.clone(),
                        year,
                        value,
                    },
                )
                .await;
                let check = Entry::Check {
                    figure,
                    year,
                    checked: true,
                };
                enter(&here, &bob, id, &mut lock, check).await;
            }
        }
        for (field, value) in [
            ("judged_avg_high_pe", "20"),
            ("judged_avg_low_pe", "10"),
            ("estimated_high_eps", "10"),
            ("estimated_low_eps", "5"),
        ] {
            enter(&here, &bob, id, &mut lock, judgment(field, value)).await;
        }
        enter(
            &here,
            &bob,
            id,
            &mut lock,
            Entry::Price {
                value: "100".to_string(),
            },
        )
        .await;
        let rationale = Entry::Rationale {
            text: "Steady brand.".to_string(),
        };
        enter(&here, &bob, id, &mut lock, rationale).await;
        let view = here
            .services
            .validate(&bob, id, lock.token, lock.version)
            .await
            .unwrap();
        lock.version = view.stored.revision.number;
        assert_eq!(study_json(&view)["state"], "validated");

        // The same value as in use: the decision alone.
        let same = propose(
            &here,
            &claude,
            &body(id, lock.version, "judged_avg_high_pe", "20.0"),
        )
        .await
        .unwrap();
        let same: Uuid = same["id"].as_str().unwrap().parse().unwrap();
        let view = here
            .services
            .accept_judgment_proposal(&bob, id, same, lock.token, lock.version)
            .await
            .unwrap();
        assert_eq!(view.stored.revision.number, lock.version, "no revision");
        assert_eq!(study_json(&view)["state"], "validated");

        let view = if accept {
            let answer = propose(
                &here,
                &claude,
                &body(id, lock.version, "judged_avg_high_pe", "24"),
            )
            .await
            .unwrap();
            let proposal: Uuid = answer["id"].as_str().unwrap().parse().unwrap();
            here.services
                .accept_judgment_proposal(&bob, id, proposal, lock.token, lock.version)
                .await
                .unwrap()
        } else {
            here.services
                .enter(
                    &bob,
                    id,
                    lock.token,
                    lock.version,
                    &judgment("judged_avg_high_pe", "24"),
                )
                .await
                .unwrap()
        };
        let study = study_json(&view);
        assert_eq!(study["state"], "changed");
        results.push(json!({
            "state": study["state"],
            "verdict": study["verdict"],
            "blockers": study["blockers"],
            "judgment": study["judgment"]["values"],
        }));
    }
    assert_eq!(results[0], results[1]);
    here.db.remove().await;
}

/// E07-REQ-75 — any member who works on studies rejects without the lock, which another member
/// holds; the study does not move. A read-only member cannot.
#[tokio::test]
async fn a_studies_member_rejects_without_the_lock() {
    let here = here().await;
    let (bob, claude) = agent(&here, "Claude laptop", "Bob", AccessLevel::Studies).await;
    let cleo = here.member("Cleo", AccessLevel::Studies).await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let id = study(&here, &bob, "REJECT.SW").await;
    let answer = propose(&here, &claude, &body(id, 1, "judged_avg_high_pe", "12"))
        .await
        .unwrap();
    let proposal: Uuid = answer["id"].as_str().unwrap().parse().unwrap();
    here.services.take_lock(&cleo, id).await.unwrap();
    let before = study_tables(&here).await;
    assert!(matches!(
        here.services
            .decide_proposal(&rita, proposal, ProposalDecision::Reject)
            .await,
        Err(Refusal::NotAllowed)
    ));
    let done = here
        .services
        .decide_proposal(&bob, proposal, ProposalDecision::Reject)
        .await
        .unwrap();
    assert_eq!(done.symbol, "REJECT.SW");
    let mut after = study_tables(&here).await;
    // Only the decision is new.
    assert_ne!(after.pop(), before.last().cloned());
    assert_eq!(after, before[..before.len() - 1]);
    let page = here.services.proposals(&cleo).await.unwrap();
    let decision = page.judgments[0].decision.as_ref().unwrap();
    assert_eq!(
        (decision.kind.as_str(), decision.by.as_str()),
        ("rejected", "Bob")
    );
    assert!(
        here.services
            .study_judgment_proposals(&cleo, id)
            .await
            .unwrap()
            .is_empty()
    );
    let mine = here
        .services
        .agent_call(&claude, AgentCall::ListMyProposals)
        .await
        .unwrap();
    let mine = serde_json::to_value(&mine).unwrap();
    assert_eq!(mine["proposals"][0]["state"], "rejected");
    assert_eq!(mine["proposals"][0]["decided_by"], "Bob");
    here.db.remove().await;
}

/// A fixed-seed generator: the same numbers at every run.
struct Seed(u64);

impl Seed {
    fn next(&mut self, below: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 33) as usize) % below
    }
}

/// E07-REQ-76, INV-1, INV-13 — every function of the one list, called by the keys of each level,
/// writes nothing but proposals and the log; and a run of random proposals, good and bad, never
/// writes a study revision, a lock, a validation or a decision.
#[tokio::test]
async fn no_agent_function_writes_beyond_proposals() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = study(&here, &bob, "WRITE.SW").await;
    let mut keys = vec![];
    for (i, level) in AccessLevel::ALL.into_iter().enumerate() {
        keys.push(
            agent(&here, &format!("Key {i}"), &format!("Member {i}"), level)
                .await
                .1,
        );
    }
    let tables = here.db.tables_as_they_are().await;
    let written = [
        "agent_requests",
        "candidate_proposals",
        "judgment_proposals",
    ];
    let snapshot = async || {
        let mut all = Vec::new();
        for table in &tables {
            if !written
                .iter()
                .any(|w| table.ends_with(&format!(" FROM {w})")))
            {
                all.push((table.clone(), here.db.digest(table).await));
            }
        }
        all
    };
    let before = snapshot().await;
    let inputs = |function: AgentFunction, i: usize| -> Map<String, Value> {
        let value = match function {
            AgentFunction::ReadStudy | AgentFunction::ReadNotes => json!({ "id": id.to_string() }),
            AgentFunction::ProposeCandidate => json!({
                "symbol": format!("W{i}.SW"),
                "company_name": "A company",
                "text": "A text.",
                "links": ["https://example.org/"],
            }),
            AgentFunction::ProposeJudgment => {
                Value::Object(body(id, 1, "judged_avg_high_pe", &format!("1{i}")))
            }
            _ => json!({}),
        };
        value.as_object().unwrap().clone()
    };
    for (i, key) in keys.iter().enumerate() {
        for function in AgentFunction::ALL {
            let call = function.call(&inputs(function, i)).unwrap();
            let read = here.services.agent_call(key, call).await;
            if i == 0 && function.writes() {
                assert!(matches!(read, Err(Refusal::NotAllowed)), "{function:?}");
            } else {
                assert!(read.is_ok(), "{function:?} {i}: {:?}", read.err());
            }
        }
    }
    let mut seed = Seed(20_261_222);
    let fields = [
        "judged_avg_high_pe",
        "judged_avg_low_pe",
        "estimated_high_eps",
        "estimated_low_eps",
        "projected_sales_growth_pct",
        "projected_eps_growth_pct",
        "recent_severe_low",
        "present_full_year_dividend",
        "rationale",
        "forecast_low_option",
    ];
    let values = [
        "12",
        "-5",
        "0",
        "abc",
        "1e3",
        "99999999999999999",
        "0.5",
        "-100",
        "7.25",
    ];
    let currencies = [Value::Null, json!("CHF"), json!("USD"), json!(3)];
    let versions = [json!(1), json!(0), json!(9), json!(-1)];
    let mut stored = 0;
    for _ in 0..200 {
        let field = fields[seed.next(fields.len())];
        let mut b = body(id, 1, field, values[seed.next(values.len())]);
        b.insert(
            "currency".into(),
            currencies[seed.next(currencies.len())].clone(),
        );
        b.insert(
            "study_version".into(),
            versions[seed.next(versions.len())].clone(),
        );
        let key = &keys[seed.next(keys.len())];
        let read = match AgentFunction::ProposeJudgment.call(&b) {
            Ok(call) => here.services.agent_call(key, call).await,
            Err(refused) => Err(refused),
        };
        if let Ok(AgentReading::ProposedJudgment(_)) = read {
            stored += 1;
        }
    }
    assert!(stored > 0, "some proposals were good");
    assert_eq!(
        snapshot().await,
        before,
        "only proposals and the log were written"
    );
    here.db.remove().await;
}

/// E07-REQ-72, 75 — the lock holder accepts while another member rejects, at once: one decision
/// wins; a revision exists exactly when the acceptance won.
#[tokio::test]
async fn an_acceptance_and_a_rejection_at_once_make_one_decision() {
    let here = here().await;
    let (bob, claude) = agent(&here, "Claude laptop", "Bob", AccessLevel::Studies).await;
    let cleo = here.member("Cleo", AccessLevel::Studies).await;
    let id = study(&here, &bob, "RACE.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    let mut accepted = 0;
    for round in 0..10 {
        let value = format!("{}", 10 + round);
        let answer = propose(
            &here,
            &claude,
            &body(id, lock.version, "judged_avg_high_pe", &value),
        )
        .await
        .unwrap();
        let proposal: Uuid = answer["id"].as_str().unwrap().parse().unwrap();
        let (accept, reject) = tokio::join!(
            here.services
                .accept_judgment_proposal(&bob, id, proposal, lock.token, lock.version),
            here.services
                .decide_proposal(&cleo, proposal, ProposalDecision::Reject),
        );
        match (accept, reject) {
            (Ok(view), Err(Refusal::AlreadyDecided { accepted: true, .. })) => {
                assert_eq!(view.stored.revision.number, lock.version + 1);
                lock.version += 1;
                accepted += 1;
            }
            (
                Err(Refusal::AlreadyDecided {
                    accepted: false, ..
                }),
                Ok(_),
            ) => {}
            other => panic!("round {round}: {other:?}"),
        }
        let latest = here.services.lock_state(&bob, id, None).await.unwrap();
        assert_eq!(latest.version, lock.version, "round {round}");
    }
    let page = here.services.proposals(&bob).await.unwrap();
    assert_eq!(page.judgments.len(), 10);
    assert!(page.judgments.iter().all(|j| j.decision.is_some()));
    assert_eq!(
        page.judgments
            .iter()
            .filter(|j| j.accepted_revision.is_some())
            .count(),
        accepted
    );
    here.db.remove().await;
}

/// Review of #347 — a study whose currency changed since the proposal (as a look-up at the
/// provider can do) refuses the amount by its currency, and enters nothing.
#[tokio::test]
async fn an_amount_in_a_currency_the_study_left_is_refused() {
    let here = here().await;
    let (bob, claude) = agent(&here, "Claude laptop", "Bob", AccessLevel::Studies).await;
    let id = study(&here, &bob, "CURR.SW").await;
    let mut chf = body(id, 1, "estimated_high_eps", "5");
    chf.insert("currency".to_string(), json!("CHF"));
    let answer = propose(&here, &claude, &chf).await.unwrap();
    let proposal: Uuid = answer["id"].as_str().unwrap().parse().unwrap();
    here.db
        .run_as_owner(&format!(
            "UPDATE studies SET quote_currency = 'USD' WHERE id = '{id}'"
        ))
        .await;
    let lock = here.services.take_lock(&bob, id).await.unwrap();
    let before = study_tables(&here).await;
    let refused = here
        .services
        .accept_judgment_proposal(&bob, id, proposal, lock.token, lock.version)
        .await;
    assert!(
        matches!(refused, Err(Refusal::InvalidInput { name: "currency" })),
        "{refused:?}"
    );
    assert_eq!(study_tables(&here).await, before, "nothing entered");
    here.db.remove().await;
}

/// Review of #347 — a value already in use is accepted as a decision alone, and still only by the
/// lock holder: without the lock nothing is decided.
#[tokio::test]
async fn a_value_in_use_is_accepted_only_under_the_lock() {
    let here = here().await;
    let (bob, claude) = agent(&here, "Claude laptop", "Bob", AccessLevel::Studies).await;
    let cleo = here.member("Cleo", AccessLevel::Studies).await;
    let id = study(&here, &bob, "INUSE.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    enter(
        &here,
        &bob,
        id,
        &mut lock,
        judgment("judged_avg_high_pe", "12"),
    )
    .await;
    let answer = propose(
        &here,
        &claude,
        &body(id, lock.version, "judged_avg_high_pe", "12"),
    )
    .await
    .unwrap();
    let proposal: Uuid = answer["id"].as_str().unwrap().parse().unwrap();
    let before = study_tables(&here).await;
    for token in [Uuid::now_v7(), lock.token] {
        let refused = here
            .services
            .accept_judgment_proposal(&cleo, id, proposal, token, lock.version)
            .await;
        assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    }
    assert_eq!(study_tables(&here).await, before, "no decision");
    let open = here
        .services
        .study_judgment_proposals(&bob, id)
        .await
        .unwrap();
    assert_eq!(open.len(), 1);
    here.services
        .accept_judgment_proposal(&bob, id, proposal, lock.token, lock.version)
        .await
        .unwrap();
    assert!(
        here.services
            .study_judgment_proposals(&bob, id)
            .await
            .unwrap()
            .is_empty()
    );
    here.db.remove().await;
}
