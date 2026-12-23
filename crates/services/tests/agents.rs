//! The keys of the agents (epic 7, story 1), on a real PostgreSQL.

mod common;

use common::{caller, installation, member, set_up};
use jiff::SignedDuration;
use steadyinvest_services::{
    AccessLevel, AgentAnswer, AgentFunction, Caller, KEY_MARK, NewKey, REQUESTS_KEPT,
    REQUESTS_SHOWN, Refusal, Services,
};
use uuid::Uuid;

async fn id_of(services: &Services, by: &Caller, name: &str) -> Uuid {
    let listed = services.members(by).await.unwrap();
    listed
        .iter()
        .find(|l| l.member.name == name)
        .unwrap()
        .member
        .id
}

/// Ben, who works on studies, and a key tied to him.
async fn ben_with_key(services: &Services) -> (Caller, Uuid, NewKey) {
    let anna = caller(services, &set_up(services).await).await;
    member(services, &anna, "Ben", AccessLevel::Studies).await;
    let ben = id_of(services, &anna, "Ben").await;
    let key = services
        .create_agent_key(&anna, " Claude  laptop ", ben)
        .await
        .unwrap();
    (anna, ben, key)
}

async fn arrives(services: &Services, value: &str) -> Result<Caller, Refusal> {
    services.agent_arrives(Some(value)).await.unwrap().caller
}

/// E07-REQ-01, 03, 04, 05 and 21
#[tokio::test]
async fn an_administrator_creates_a_key_that_only_its_hash_remembers() {
    let (db, services, clock) = installation().await;
    let (anna, ben, key) = ben_with_key(&services).await;
    assert_eq!(key.name, "Claude laptop");
    assert!(key.value.starts_with(KEY_MARK));
    assert_eq!(key.value.len(), KEY_MARK.len() + 32 + 1 + 64);

    let refused = async |name: &str, member| {
        services
            .create_agent_key(&anna, name, member)
            .await
            .unwrap_err()
    };
    for bad in ["", "  ", &"x".repeat(61)] {
        assert!(matches!(
            refused(bad, ben).await,
            Refusal::InvalidName { max: 60 }
        ));
    }
    assert!(matches!(
        refused("CLAUDE laptop", ben).await,
        Refusal::KeyNameTaken
    ));
    assert!(matches!(
        refused("Other", Uuid::now_v7()).await,
        Refusal::UnknownMember
    ));

    let keys = services.agent_keys(&anna).await.unwrap().keys;
    assert_eq!(keys.len(), 1, "the refused ones are not stored");
    let line = &keys[0];
    assert_eq!(line.name, "Claude laptop");
    assert_eq!(line.member.name, "Ben");
    assert_eq!(line.created_by, "Anna");
    assert_eq!(
        line.created_at,
        steadyinvest_services::Clock::now(clock.as_ref())
    );
    assert!(line.revoked.is_none() && line.requests.is_empty());

    // Another key is another secret.
    let other = services
        .create_agent_key(&anna, "Script", ben)
        .await
        .unwrap();
    assert_ne!(other.value[46..], key.value[46..]);

    // Below the administrator level, no command (E07-REQ-21).
    let session = common::sign_in(&services, "Ben", common::PASSWORD)
        .await
        .unwrap();
    let ben_himself = caller(&services, &session).await;
    let id = line.id;
    for refused in [
        services.agent_keys(&ben_himself).await.err(),
        services
            .create_agent_key(&ben_himself, "Mine", ben)
            .await
            .err(),
        services.revoke_agent_key(&ben_himself, id).await.err(),
    ] {
        assert!(matches!(refused, Some(Refusal::NotAllowed)));
    }
    assert_eq!(services.agent_keys(&anna).await.unwrap().keys.len(), 2);
    db.remove().await;
}

/// E07-REQ-06, 07 — at the very next request; the first revocation stays; the name stays taken.
#[tokio::test]
async fn a_revoked_key_fails_at_its_next_request() {
    let (db, services, clock) = installation().await;
    let (anna, ben, key) = ben_with_key(&services).await;
    arrives(&services, &key.value).await.unwrap();
    let id = services.agent_keys(&anna).await.unwrap().keys[0].id;
    let revoked_at = steadyinvest_services::Clock::now(clock.as_ref());
    services.revoke_agent_key(&anna, id).await.unwrap();
    let arrival = services.agent_arrives(Some(&key.value)).await.unwrap();
    assert!(matches!(arrival.caller, Err(Refusal::KeyRevoked)));
    assert_eq!(arrival.key, Some(id), "its line in the log names it");

    clock.advance(SignedDuration::from_mins(5));
    for unknown in [id, Uuid::now_v7()] {
        assert!(matches!(
            services.revoke_agent_key(&anna, unknown).await,
            Err(Refusal::UnknownKey)
        ));
    }
    let keys = services.agent_keys(&anna).await.unwrap().keys;
    assert_eq!(keys[0].revoked, Some(("Anna".to_string(), revoked_at)));
    assert!(matches!(
        services.create_agent_key(&anna, "Claude laptop", ben).await,
        Err(Refusal::KeyNameTaken)
    ));

    // The identifier of a key is no secret: with it alone, nobody learns that it is revoked.
    let guessed = format!("{}{}", &key.value[..46], "0".repeat(64));
    let arrival = services.agent_arrives(Some(&guessed)).await.unwrap();
    assert!(matches!(arrival.caller, Err(Refusal::SessionEnded)));
    assert_eq!(arrival.key, None);
    db.remove().await;
}

/// E07-REQ-09, 10 and 20 — the member as they are at the moment of the request.
#[tokio::test]
async fn a_key_follows_its_member_at_once() {
    let (db, services, _) = installation().await;
    let (anna, ben, key) = ben_with_key(&services).await;
    let me = async || {
        let agent = arrives(&services, &key.value).await.unwrap();
        services.who_am_i(&agent).unwrap()
    };
    let first = me().await;
    assert_eq!((&*first.key, &*first.member), ("Claude laptop", "Ben"));
    assert_eq!(first.access_level, AccessLevel::Studies);
    // E07-REQ-22 to 27 — every function reads, at every level; E07-REQ-12 — proposing needs the
    // studies level.
    let all = [
        "who_am_i",
        "list_studies",
        "read_study",
        "read_notes",
        "read_method_rules",
        "propose_candidate",
        "propose_judgment",
        "list_my_proposals",
    ];
    assert_eq!(first.functions, all);
    for level in [AccessLevel::ReadOnly, AccessLevel::Administrator] {
        services.set_access_level(&anna, ben, level).await.unwrap();
        let now = me().await;
        assert_eq!(now.access_level, level);
        let mut expected = all.to_vec();
        if level == AccessLevel::ReadOnly {
            expected.retain(|f| !f.starts_with("propose_"));
        }
        assert_eq!(now.functions, expected);
    }

    services.reset_password(&anna, ben).await.unwrap();
    assert!(matches!(
        arrives(&services, &key.value).await,
        Err(Refusal::PasswordChangeNeeded)
    ));
    services.close_member(&anna, ben).await.unwrap();
    assert!(matches!(
        arrives(&services, &key.value).await,
        Err(Refusal::MemberClosed)
    ));
    assert!(matches!(
        services.create_agent_key(&anna, "Another", ben).await,
        Err(Refusal::UnknownMember)
    ));
    // Signed in, one is no agent.
    assert!(matches!(services.who_am_i(&anna), Err(Refusal::NotAllowed)));
    db.remove().await;
}

/// E07-REQ-11, INV-13 — the key of an administrator, on the commands themselves.
#[tokio::test]
async fn the_key_of_an_administrator_administers_nothing_and_writes_nothing() {
    let (db, services, _) = installation().await;
    let anna = caller(&services, &set_up(&services).await).await;
    let own = anna.member().id;
    let key = services
        .create_agent_key(&anna, "Claude", own)
        .await
        .unwrap();
    let agent = arrives(&services, &key.value).await.unwrap();
    let id = services.agent_keys(&anna).await.unwrap().keys[0].id;
    for (command, refused) in [
        ("members", services.members(&agent).await.err()),
        (
            "create_member",
            services
                .create_member(&agent, "Eve", AccessLevel::ReadOnly)
                .await
                .err(),
        ),
        (
            "close_member",
            services.close_member(&agent, own).await.err(),
        ),
        (
            "reset_password",
            services.reset_password(&agent, own).await.err(),
        ),
        ("agent_keys", services.agent_keys(&agent).await.err()),
        (
            "create_agent_key",
            services.create_agent_key(&agent, "More", own).await.err(),
        ),
        (
            "revoke_agent_key",
            services.revoke_agent_key(&agent, id).await.err(),
        ),
        ("backup_state", services.backup_state(&agent).await.err()),
        ("mail_state", services.mail_state(&agent).await.err()),
        (
            "save_provider_key",
            services.save_provider_key(&agent, "abc").await.err(),
        ),
        ("start_update", services.start_update(&agent).await.err()),
        ("follow", services.follow(&agent, "NESN.SW").await.err()),
        // E07-REQ-63, INV-13 — no key accepts or rejects, nor reads every proposal.
        (
            "accept",
            services
                .decide_proposal(&agent, own, steadyinvest_services::ProposalDecision::Accept)
                .await
                .err(),
        ),
        (
            "reject",
            services
                .decide_proposal(&agent, own, steadyinvest_services::ProposalDecision::Reject)
                .await
                .err(),
        ),
        ("proposals", services.proposals(&agent).await.err()),
        // Story 5, INV-13 — no key accepts a judgment value nor reads those of a study's page.
        (
            "accept_judgment_proposal",
            services
                .accept_judgment_proposal(&agent, own, own, own, 1)
                .await
                .err(),
        ),
        (
            "study_judgment_proposals",
            services.study_judgment_proposals(&agent, own).await.err(),
        ),
        ("take_lock", services.take_lock(&agent, own).await.err()),
        ("fold", services.fold(&agent, own, 1, true).await.err()),
        // E03-REQ-214 — no key deletes a study, nor reads the log of the deletions.
        (
            "delete_study",
            services
                .delete_study(&agent, own, "NESN.SW", "Mistake")
                .await
                .err(),
        ),
        ("log", services.log(&agent).await.err()),
        (
            "add_note",
            services
                .add_note(&agent, own, "A note", false, None)
                .await
                .err(),
        ),
        (
            "set_language",
            services
                .set_language(&agent, steadyinvest_services::Language::French)
                .await
                .err(),
        ),
    ] {
        assert!(matches!(refused, Some(Refusal::NotAllowed)), "{command}");
    }
    // It reads, as its member does.
    assert!(services.studies(&agent).await.unwrap().is_empty());
    db.remove().await;
}

/// E07-REQ-16 — with a set clock.
#[tokio::test]
async fn the_sixty_first_request_of_a_minute_is_refused() {
    let (db, services, clock) = installation().await;
    let (anna, ben, key) = ben_with_key(&services).await;
    for _ in 0..60 {
        arrives(&services, &key.value).await.unwrap();
    }
    clock.advance(SignedDuration::from_secs(20));
    assert!(matches!(
        arrives(&services, &key.value).await,
        Err(Refusal::TooManyRequests { seconds: 40 })
    ));
    // Another key of the same member has its own pace.
    let other = services
        .create_agent_key(&anna, "Script", ben)
        .await
        .unwrap();
    arrives(&services, &other.value).await.unwrap();
    clock.advance(SignedDuration::from_secs(40));
    arrives(&services, &key.value).await.unwrap();
    db.remove().await;
}

/// A clock that moves at each reading, as a real one does.
struct Moving(std::sync::Mutex<jiff::Timestamp>);

impl steadyinvest_services::Clock for Moving {
    fn now(&self) -> jiff::Timestamp {
        let mut now = self.0.lock().unwrap();
        *now += SignedDuration::from_micros(1);
        *now
    }
}

/// E07-REQ-16 — together or one after the other, 60.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn requests_that_arrive_together_share_one_pace() {
    let (db, first, _) = installation().await;
    let (_, _, key) = ben_with_key(&first).await;
    let services = Services::new(
        db.shared_store().await,
        std::sync::Arc::new(Moving(std::sync::Mutex::new(
            "2027-03-14T08:00:00Z".parse().unwrap(),
        ))),
        db.private_folder.clone(),
        common::NOWHERE,
    )
    .unwrap();
    let mut asking = tokio::task::JoinSet::new();
    for i in 0..300 {
        let (services, value) = (services.clone(), key.value.clone());
        asking.spawn(async move {
            // One in three has no key: they have their own pace.
            let value = (i % 3 != 0).then_some(value);
            let arrival = services.agent_arrives(value.as_deref()).await.unwrap();
            (
                arrival.key.is_some(),
                arrival.caller.is_ok(),
                arrival.recorded,
            )
        });
    }
    let all = asking.join_all().await;
    let count = |of: (bool, bool, bool)| all.iter().filter(|a| **a == of).count();
    assert_eq!(count((true, true, true)), 60);
    assert_eq!(count((true, false, true)), 140);
    assert_eq!(count((false, false, true)), 61);
    assert_eq!(count((false, false, false)), 39);
    db.remove().await;
}

/// E07-REQ-17, 18 — the page shows 50 requests a key; the log keeps 10,000 a key, and as many
/// without one.
#[tokio::test]
async fn the_log_shows_the_latest_and_keeps_a_bounded_number() {
    let (db, services, clock) = installation().await;
    let (anna, ben, _) = ben_with_key(&services).await;
    services
        .create_agent_key(&anna, "Quiet", ben)
        .await
        .unwrap();
    let keys = services.agent_keys(&anna).await.unwrap().keys;
    let (busy, quiet) = (keys[0].id, keys[1].id);
    let more = REQUESTS_KEPT + 5;
    for key in [format!("'{busy}'"), "NULL".to_string()] {
        db.run_as_owner(&format!(
            "INSERT INTO agent_requests SELECT gen_random_uuid(), {key}, 'who_am_i', \
             timestamptz '2027-03-13T08:00Z' + n * interval '1 second', 200, NULL \
             FROM generate_series(1, {more}) n"
        ))
        .await;
    }
    let now = steadyinvest_services::Clock::now(clock.as_ref());
    let served = AgentAnswer {
        function: Some(AgentFunction::WhoAmI.name()),
        status: 200,
        refusal: None,
    };
    for key in [Some(quiet), Some(busy), None] {
        services
            .record_agent_request(now, key, served)
            .await
            .unwrap();
    }
    let store = db.shared_store().await;
    let count = async |of: &str| {
        store
            .run_as_application(&format!("SELECT FROM agent_requests WHERE key_id {of}"))
            .await
            .unwrap()
    };
    let kept = u64::try_from(REQUESTS_KEPT).unwrap();
    assert_eq!(count(&format!("= '{busy}'")).await, kept);
    assert_eq!(count("IS NULL").await, kept);
    assert_eq!(count(&format!("= '{quiet}'")).await, 1);

    let refused = AgentAnswer {
        function: None,
        status: 404,
        refusal: Some("not_found"),
    };
    services
        .record_agent_request(now, Some(busy), refused)
        .await
        .unwrap();
    let found = services.agent_keys(&anna).await.unwrap();
    let shown = usize::try_from(REQUESTS_SHOWN).unwrap();
    assert_eq!(found.unknown.len(), shown);
    let requests = &found.keys[0].requests;
    assert_eq!(requests.len(), shown);
    assert_eq!((requests[0].at, requests[0].status), (now, 404));
    assert_eq!(requests[0].refusal.as_deref(), Some("not_found"));
    assert_eq!(requests[0].function, None);
    assert_eq!(requests[1].function.as_deref(), Some("who_am_i"));
    assert!(requests.is_sorted_by(|a, b| a.at >= b.at), "newest first");
    db.remove().await;
}
