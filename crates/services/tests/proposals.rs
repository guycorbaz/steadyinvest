//! Candidates proposed by agents, the members' decisions, and the run that describes an accepted
//! symbol (epic 7, story 4), against the stand-in for EODHD. No test reaches the real service.

mod common;

use common::eodhd::{Here, bars, fundamentals, here};
use serde_json::{Map, Value, json};
use steadyinvest_services::{
    AccessLevel, AgentCall, AgentFunction, AgentReading, Caller, Clock, OPEN_PROPOSALS_MAX,
    ProposalDecision, Refusal, StudyRequest,
};
use uuid::Uuid;

/// The key of a member of this level, and the agent that it lets in.
async fn agent(here: &Here, name: &str, level: AccessLevel) -> (Caller, Caller) {
    let member = here.member(name, level).await;
    let key = here
        .services
        .create_agent_key(&here.anna, &format!("Agent of {name}"), member.member().id)
        .await
        .unwrap();
    let arrival = here.services.agent_arrives(Some(&key.value)).await.unwrap();
    (member, arrival.caller.unwrap())
}

fn body(symbol: &str) -> Map<String, Value> {
    let value = json!({
        "symbol": symbol,
        "company_name": "Roche Holding AG",
        "text": "Research in pharmaceuticals and diagnostics.",
        "links": ["https://www.roche.com/", "https://example.org/report"],
    });
    match value {
        Value::Object(map) => map,
        _ => unreachable!(),
    }
}

async fn propose(here: &Here, agent: &Caller, body: &Map<String, Value>) -> Result<Value, Refusal> {
    let call = AgentFunction::ProposeCandidate.call(body)?;
    let read = here.services.agent_call(agent, call).await?;
    assert!(read.recorded());
    Ok(serde_json::to_value(&read).unwrap())
}

async fn mine(here: &Here, agent: &Caller) -> Value {
    let read = here
        .services
        .agent_call(agent, AgentCall::ListMyProposals)
        .await
        .unwrap();
    assert!(matches!(read, AgentReading::Proposals(_)));
    serde_json::to_value(&read).unwrap()["proposals"].clone()
}

/// The lines of the log of every key, newest first.
async fn log(here: &Here) -> Vec<String> {
    let keys = here.services.agent_keys(&here.anna).await.unwrap().keys;
    keys.iter()
        .flat_map(|k| k.requests.iter())
        .map(|r| {
            let function = r.function.as_deref().unwrap_or("-");
            format!("{function} {}", r.status)
        })
        .collect()
}

/// E07-REQ-44, 45, 46, 47, 48, 12 — a proposal is stored with its key and moment, and its line in
/// the log; every bad body is refused and stores nothing; no request reaches EODHD.
#[tokio::test]
async fn a_proposal_is_stored_with_its_key_and_every_bad_one_is_refused() {
    let here = here().await.with_key().await;
    let (_, ben) = agent(&here, "Ben", AccessLevel::Studies).await;
    let (_, cleo) = agent(&here, "Cleo", AccessLevel::ReadOnly).await;
    let before = here.eodhd.seen().len();

    let answer = propose(&here, &ben, &body(" rog.sw ")).await.unwrap();
    assert_eq!(answer["symbol"], "ROG.SW");
    assert_eq!(answer["state"], "open");
    assert_eq!(answer["proposed_at"], here.clock.now().to_string());
    let page = here.services.proposals(&here.anna).await.unwrap();
    assert!(page.may_decide);
    let stored = &page.lines[0];
    assert_eq!(
        (stored.key_name.as_str(), stored.symbol.as_str()),
        ("Agent of Ben", "ROG.SW")
    );
    assert_eq!(stored.proposed_at, here.clock.now());
    assert_eq!(stored.links.len(), 2);
    assert!(stored.decision.is_none() && !stored.listed);
    assert_eq!(log(&here).await, ["propose_candidate 200"]);

    let refused = |b: Map<String, Value>| {
        let here = &here;
        let ben = ben.clone();
        async move {
            match propose(here, &ben, &b).await {
                Err(Refusal::InvalidInput { name }) => name.to_string(),
                Err(Refusal::UnknownInput { name }) => name,
                other => panic!("{other:?}"),
            }
        }
    };
    let with = |name: &str, value: Value| {
        let mut b = body("NOVN.SW");
        b.insert(name.to_string(), value);
        b
    };
    // E07-REQ-45 — no figure: an extra field is refused, never stripped.
    assert_eq!(refused(with("price", json!("120.5"))).await, "price");
    assert_eq!(refused(with("pe", json!(14.2))).await, "pe");
    assert_eq!(refused(with("symbol", json!(12))).await, "symbol");
    assert_eq!(
        refused(with("company_name", json!(null))).await,
        "company_name"
    );
    assert_eq!(
        refused(with("links", json!("https://a.org/"))).await,
        "links"
    );
    assert_eq!(refused(with("links", json!([1, 2]))).await, "links");
    // E07-REQ-46, 47
    assert_eq!(refused(with("symbol", json!("rog sw"))).await, "symbol");
    assert_eq!(
        refused(with("company_name", json!(""))).await,
        "company_name"
    );
    assert_eq!(
        refused(with("company_name", json!("a".repeat(201)))).await,
        "company_name"
    );
    assert_eq!(refused(with("text", json!("a".repeat(4001)))).await, "text");
    let eleven: Vec<String> = (0..11).map(|i| format!("https://a.org/{i}")).collect();
    assert_eq!(refused(with("links", json!(eleven))).await, "links");
    assert_eq!(
        refused(with("links", json!(["javascript:alert(1)"]))).await,
        "links"
    );
    let mut missing = body("NOVN.SW");
    missing.remove("text");
    assert_eq!(refused(missing).await, "text");

    // E07-REQ-12 — the key of a read-only member proposes nothing.
    assert!(matches!(
        propose(&here, &cleo, &body("NOVN.SW")).await,
        Err(Refusal::NotAllowed)
    ));
    assert_eq!(
        here.services
            .proposals(&here.anna)
            .await
            .unwrap()
            .lines
            .len(),
        1
    );
    // A refusal leaves no line here: the gate writes it (server tests).
    assert_eq!(log(&here).await.len(), 1);
    assert_eq!(here.eodhd.seen().len(), before, "no request to EODHD");
    here.db.remove().await;
}

/// E07-REQ-49, 50 — 50 open proposals for each key, one open proposal of a symbol; a decided one
/// frees its place, and another key may propose the same symbol.
#[tokio::test]
async fn a_key_holds_fifty_open_proposals_and_one_of_each_symbol() {
    let here = here().await;
    let (_, ben) = agent(&here, "Ben", AccessLevel::Studies).await;
    let (_, dora) = agent(&here, "Dora", AccessLevel::Administrator).await;
    propose(&here, &ben, &body("ROG.SW")).await.unwrap();
    assert!(matches!(
        propose(&here, &ben, &body("rog.sw")).await,
        Err(Refusal::AlreadyProposed)
    ));
    propose(&here, &dora, &body("ROG.SW")).await.unwrap();
    for i in 1..OPEN_PROPOSALS_MAX {
        propose(&here, &ben, &body(&format!("C{i}.SW")))
            .await
            .unwrap();
    }
    assert!(matches!(
        propose(&here, &ben, &body("LAST.SW")).await,
        Err(Refusal::TooManyOpenProposals { max: 50 })
    ));
    let page = here.services.proposals(&here.anna).await.unwrap().lines;
    let first = page
        .iter()
        .find(|p| p.symbol == "ROG.SW" && p.key_name == "Agent of Ben");
    here.services
        .decide_proposal(&here.anna, first.unwrap().id, ProposalDecision::Reject)
        .await
        .unwrap();
    // Decided: the symbol may be proposed again, and the place is free; only that one.
    propose(&here, &ben, &body("ROG.SW")).await.unwrap();
    assert!(matches!(
        propose(&here, &ben, &body("LAST.SW")).await,
        Err(Refusal::TooManyOpenProposals { max: 50 })
    ));
    // 50 of Ben open, his decided one, and Dora's.
    assert_eq!(
        here.services
            .proposals(&here.anna)
            .await
            .unwrap()
            .lines
            .len(),
        52
    );
    here.db.remove().await;
}

/// Note of story 1 — the proposal and its line in one transaction: without the line, no proposal,
/// and the agent learns that it failed.
#[tokio::test]
async fn without_its_line_a_proposal_is_not_stored() {
    let here = here().await;
    let (_, ben) = agent(&here, "Ben", AccessLevel::Studies).await;
    let role = format!("{}_app", here.db.access.database);
    here.db
        .run_as_owner(&format!("REVOKE INSERT ON agent_requests FROM {role}"))
        .await;
    assert!(matches!(
        propose(&here, &ben, &body("ROG.SW")).await,
        Err(Refusal::Store(_))
    ));
    assert!(
        here.services
            .proposals(&here.anna)
            .await
            .unwrap()
            .lines
            .is_empty()
    );
    here.db.remove().await;
}

/// E07-REQ-56, 57, 59, 60, 61, 62, 63, 64, 48 — a decision names its author; accepting puts the
/// symbol alone on the watchlist, creates no study and asks EODHD nothing.
#[tokio::test]
async fn members_decide_and_the_agent_reads_what_they_decided() {
    let here = here().await.with_key().await;
    let (ben, ben_agent) = agent(&here, "Ben", AccessLevel::Studies).await;
    let (cleo, _) = agent(&here, "Cleo", AccessLevel::ReadOnly).await;
    let mut accepted = body("NEWCO.US");
    accepted.insert("company_name".into(), json!("A name the agent chose"));
    propose(&here, &ben_agent, &accepted).await.unwrap();
    propose(&here, &ben_agent, &body("OLD.SW")).await.unwrap();
    let page = here.services.proposals(&cleo).await.unwrap();
    assert!(
        !page.may_decide,
        "E07-REQ-63: no buttons for a read-only member"
    );
    let id = |symbol: &str| page.lines.iter().find(|p| p.symbol == symbol).unwrap().id;
    let (newco, old) = (id("NEWCO.US"), id("OLD.SW"));
    let before = here.eodhd.seen().len();

    for decision in [ProposalDecision::Accept, ProposalDecision::Reject] {
        assert!(matches!(
            here.services.decide_proposal(&cleo, newco, decision).await,
            Err(Refusal::NotAllowed)
        ));
    }
    assert!(matches!(
        here.services
            .decide_proposal(&ben, Uuid::now_v7(), ProposalDecision::Reject)
            .await,
        Err(Refusal::UnknownProposal)
    ));
    let done = here
        .services
        .decide_proposal(&ben, newco, ProposalDecision::Accept)
        .await
        .unwrap();
    assert_eq!(
        (done.symbol.as_str(), done.listed_before),
        ("NEWCO.US", false)
    );
    match here
        .services
        .decide_proposal(&here.anna, newco, ProposalDecision::Reject)
        .await
    {
        Err(Refusal::AlreadyDecided { by, accepted }) => {
            assert_eq!((by.as_str(), accepted), ("Ben", true));
        }
        other => panic!("{other:?}"),
    }
    here.services
        .decide_proposal(&here.anna, old, ProposalDecision::Reject)
        .await
        .unwrap();
    assert_eq!(here.eodhd.seen().len(), before, "E07-REQ-48");

    // E07-REQ-56, 57, 59
    let line = here.services.watchlist(&here.anna).await.unwrap();
    let line = line.iter().find(|l| l.symbol == "NEWCO.US").unwrap();
    assert_eq!(line.followed_by, "Ben");
    assert_eq!(line.followed_at, here.clock.now());
    assert!(
        line.profile.is_none(),
        "by its symbol alone, without the agent's name"
    );
    assert!(line.study.is_none() && line.price.is_none());
    assert!(here.services.studies(&here.anna).await.unwrap().is_empty());
    // E03-REQ-202 — no fetch described it yet: the creation from its row has nothing to build
    // on, and asks EODHD nothing.
    let from_row = StudyRequest {
        ticker: "NEWCO.US".to_string(),
        ..Default::default()
    };
    assert!(matches!(
        here.services.create_study(&ben, &from_row).await,
        Err(Refusal::UnknownSecurity)
    ));
    assert_eq!(here.eodhd.seen().len(), before);
    assert!(
        here.services
            .facts(&here.anna, "NEWCO.US")
            .await
            .unwrap()
            .is_empty()
    );

    // E07-REQ-61 — the page shows each decision with its author and date, decided ones last.
    let page = here.services.proposals(&here.anna).await.unwrap().lines;
    let decided: Vec<_> = page
        .iter()
        .map(|p| {
            let d = p.decision.as_ref().unwrap();
            (p.symbol.as_str(), d.kind.as_str(), d.by.as_str(), d.at)
        })
        .collect();
    let now = here.clock.now();
    assert!(decided.contains(&("NEWCO.US", "accepted", "Ben", now)));
    assert!(decided.contains(&("OLD.SW", "rejected", "Anna", now)));
    assert!(page.iter().find(|p| p.symbol == "NEWCO.US").unwrap().listed);

    // E07-REQ-64
    let mine = mine(&here, &ben_agent).await;
    let newco = mine
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["symbol"] == "NEWCO.US")
        .unwrap();
    assert_eq!(newco["state"], "accepted");
    assert_eq!(newco["decided_by"], "Ben");
    assert_eq!(newco["decided_at"], now.to_string());
    assert_eq!(newco["company_name"], "A name the agent chose");
    let old = mine
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["symbol"] == "OLD.SW")
        .unwrap();
    assert_eq!(old["state"], "rejected");

    // A symbol already on the watchlist: the decision is recorded, the watchlist unchanged.
    propose(&here, &ben_agent, &body("NEWCO.US")).await.unwrap();
    let again = here.services.proposals(&here.anna).await.unwrap().lines[0].id;
    let done = here
        .services
        .decide_proposal(&here.anna, again, ProposalDecision::Accept)
        .await
        .unwrap();
    assert!(done.listed_before);
    let history = here
        .services
        .watchlist_history(&here.anna, "NEWCO.US")
        .await
        .unwrap();
    assert_eq!(history.len(), 1);
    here.db.remove().await;
}

/// A revoked key keeps its proposals on the page, with its name and the mention "revoked".
#[tokio::test]
async fn the_proposals_of_a_revoked_key_stay() {
    let here = here().await;
    let (_, ben) = agent(&here, "Ben", AccessLevel::Studies).await;
    propose(&here, &ben, &body("ROG.SW")).await.unwrap();
    let key = here.services.agent_keys(&here.anna).await.unwrap().keys[0].id;
    here.services
        .revoke_agent_key(&here.anna, key)
        .await
        .unwrap();
    let page = here.services.proposals(&here.anna).await.unwrap().lines;
    assert_eq!(page.len(), 1);
    assert!(page[0].key_revoked);
    assert_eq!(page[0].key_name, "Agent of Ben");
    here.db.remove().await;
}

/// E07-REQ-58, 85 — the next run describes an accepted symbol with the requests of "Fetch the
/// company" (12 calls), then reads its prices; its statements are not asked twice. A symbol that
/// EODHD does not know gets "unknown ticker", then "not found" after seven runs.
#[tokio::test]
async fn the_next_run_describes_an_accepted_symbol_or_reports_it_unknown() {
    let here = here().await.with_key().await;
    let (ben, ben_agent) = agent(&here, "Ben", AccessLevel::Studies).await;
    here.eodhd.serve(
        "NEWCO.US",
        fundamentals("NewCo Inc", "CHF", "700"),
        bars("42.50"),
    );
    for symbol in ["NEWCO.US", "NOPE.US"] {
        propose(&here, &ben_agent, &body(symbol)).await.unwrap();
    }
    for line in here.services.proposals(&here.anna).await.unwrap().lines {
        here.services
            .decide_proposal(&ben, line.id, ProposalDecision::Accept)
            .await
            .unwrap();
    }
    let before = here.eodhd.seen().len();
    let run = here.update().await;
    let asked: Vec<String> = here.eodhd.seen()[before..]
        .iter()
        .map(|s| s.path.clone())
        .collect();
    let newco: Vec<&str> = asked
        .iter()
        .filter(|p| p.ends_with("/NEWCO.US"))
        .map(String::as_str)
        .collect();
    // The description (fundamentals, daily prices, split feed), then the prices of the run.
    assert_eq!(
        newco,
        [
            "fundamentals/NEWCO.US",
            "eod/NEWCO.US",
            "splits/NEWCO.US",
            "eod/NEWCO.US"
        ]
    );
    // 12 for the description, 1 for the prices; for NOPE.US, 10 for its refused fundamentals.
    assert_eq!(run.calls, 23, "{asked:?}");
    assert_eq!(run.updated, 1);
    let failed: Vec<_> = run
        .failed
        .iter()
        .map(|f| (f.symbol.as_str(), f.cause.as_str()))
        .collect();
    assert!(
        failed.contains(&("NOPE.US", "unknown_ticker")),
        "{failed:?}"
    );
    assert!(!failed.iter().any(|f| f.0 == "NEWCO.US"), "{failed:?}");

    let line = here.services.watchlist(&here.anna).await.unwrap();
    let line = line.iter().find(|l| l.symbol == "NEWCO.US").unwrap();
    let profile = line.profile.as_ref().unwrap();
    assert_eq!(profile.name.as_deref(), Some("NewCo Inc"));
    assert_eq!(line.price.as_ref().unwrap().value.to_string(), "42.50");
    let facts = here.services.facts(&here.anna, "NEWCO.US").await.unwrap();
    assert!(facts.iter().any(|f| f.kind == "sales"));
    assert!(here.services.studies(&here.anna).await.unwrap().is_empty());

    // The next run asks its split feed and prices only: its statements were read with it.
    let before = here.eodhd.seen().len();
    here.update().await;
    let asked: Vec<String> = here.eodhd.seen()[before..]
        .iter()
        .map(|s| s.path.clone())
        .filter(|p| p.ends_with("/NEWCO.US"))
        .collect();
    assert_eq!(asked, ["splits/NEWCO.US", "eod/NEWCO.US"]);

    // E07-REQ-85 — seven runs in a row that do not know it: "not found".
    for _ in 0..5 {
        here.update().await;
    }
    let watched = here.services.watched(&here.anna).await.unwrap();
    let nope = watched
        .lines
        .iter()
        .find(|l| l.line.symbol == "NOPE.US")
        .unwrap();
    assert_eq!(
        nope.last_update.failed.as_ref().map(|f| f.cause.as_str()),
        Some("unknown_ticker")
    );
    assert!(nope.last_update.not_found_since.is_some());
    // Marked "not found", the runs of all ask it no more.
    let before = here.eodhd.seen().len();
    here.update().await;
    assert!(
        !here.eodhd.seen()[before..]
            .iter()
            .any(|s| s.path.ends_with("/NOPE.US"))
    );
    here.db.remove().await;
}

/// Beyond the criteria (high risk): whatever an agent sends, nothing but a symbol reaches the
/// watchlist, and no figure, markup or name of the agent a study or the facts. Bodies are made by a
/// fixed generator, so that a failure comes back the same.
#[tokio::test]
async fn no_body_puts_a_figure_or_markup_on_the_watchlist_or_in_a_study() {
    let here = here().await;
    let (ben, ben_agent) = agent(&here, "Ben", AccessLevel::Studies).await;
    let mut seed: u64 = 0x5eed;
    let mut next = move |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % n
    };
    let names = [
        "price", "pe", "eps", "growth", "value", "sales", "symbol2", "Price",
    ];
    let values = [
        json!(12.5),
        json!("12.5"),
        json!(-1),
        json!(1e9),
        json!([1, 2]),
        json!({ "v": 3 }),
        json!(null),
        json!(true),
    ];
    let texts = [
        "<script>alert(1)</script>",
        "**bold** and [a link](javascript:alert(1))",
        "<img src=x onerror=alert(1)>",
        "P/E of 12.5, price 120 CHF",
        "Plain words.",
    ];
    let mut stored = 0;
    for i in 0..120 {
        let mut b = body(&format!("FZ{i}.SW"));
        b.insert(
            "text".into(),
            json!(texts[next(texts.len() as u64) as usize]),
        );
        b.insert(
            "company_name".into(),
            json!(format!(
                "<b>{}</b>",
                texts[next(texts.len() as u64) as usize]
            )),
        );
        let extra = next(3) > 0;
        if extra {
            let name = names[next(names.len() as u64) as usize];
            b.insert(
                name.into(),
                values[next(values.len() as u64) as usize].clone(),
            );
        }
        match propose(&here, &ben_agent, &b).await {
            Ok(_) => {
                assert!(!extra, "{b:?}");
                stored += 1;
            }
            Err(Refusal::UnknownInput { .. }) => assert!(extra),
            Err(other) => panic!("{other:?} for {b:?}"),
        }
        if stored == OPEN_PROPOSALS_MAX {
            break;
        }
    }
    assert!(stored > 10, "{stored}");
    for line in here.services.proposals(&here.anna).await.unwrap().lines {
        here.services
            .decide_proposal(&ben, line.id, ProposalDecision::Accept)
            .await
            .unwrap();
        let symbol = &line.symbol;
        assert!(
            here.services
                .facts(&here.anna, symbol)
                .await
                .unwrap()
                .is_empty()
        );
    }
    for line in here.services.watchlist(&here.anna).await.unwrap() {
        assert!(line.profile.is_none() && line.price.is_none() && line.study.is_none());
    }
    assert!(here.services.studies(&here.anna).await.unwrap().is_empty());
    here.db.remove().await;
}

/// E07-REQ-62 — two members decide at the same moment: the first decision recorded wins, the other
/// is refused with its author, and the watchlist gains one line, whatever the order.
#[tokio::test]
async fn two_members_deciding_at_once_make_one_decision() {
    let here = here().await;
    let (ben, ben_agent) = agent(&here, "Ben", AccessLevel::Studies).await;
    for round in 0..10 {
        let symbol = format!("RACE{round}.US");
        propose(&here, &ben_agent, &body(&symbol)).await.unwrap();
        let page = here.services.proposals(&here.anna).await.unwrap().lines;
        let id = page.iter().find(|p| p.symbol == symbol).unwrap().id;
        // Both accept in even rounds; one accepts and one rejects in odd ones.
        let second = if round % 2 == 0 {
            ProposalDecision::Accept
        } else {
            ProposalDecision::Reject
        };
        let (a, b) = tokio::join!(
            here.services
                .decide_proposal(&here.anna, id, ProposalDecision::Accept),
            here.services.decide_proposal(&ben, id, second),
        );
        let (won, lost) = match (&a, &b) {
            (Ok(_), Err(_)) => ("Anna", b.unwrap_err()),
            (Err(_), Ok(_)) => ("Ben", a.unwrap_err()),
            other => panic!("round {round}: {other:?}"),
        };
        match lost {
            Refusal::AlreadyDecided { by, .. } => assert_eq!(by, won, "round {round}"),
            other => panic!("round {round}: {other:?}"),
        }
        let page = here.services.proposals(&here.anna).await.unwrap().lines;
        let line = page.iter().find(|p| p.symbol == symbol).unwrap();
        assert_eq!(line.decision.as_ref().unwrap().by, won);
        let history = here
            .services
            .watchlist_history(&here.anna, &symbol)
            .await
            .unwrap();
        let accepted = line.decision.as_ref().unwrap().kind == "accepted";
        assert_eq!(history.len(), usize::from(accepted), "round {round}");
    }
    here.db.remove().await;
}
