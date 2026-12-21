//! Accounts that an administrator manages, on a real PostgreSQL.

mod common;

use common::{PASSWORD, caller, installation, member, set_up, sign_in};
use std::sync::Arc;
use steadyinvest_services::{AccessLevel, Refusal, Services, SystemClock};
use steadyinvest_store::Store;

/// E02-REQ-15 and 20
#[tokio::test]
async fn a_new_member_replaces_the_temporary_password_before_anything_else() {
    let (db, services, _) = installation().await;
    let anna = caller(&services, &set_up(&services).await).await;
    let new = services
        .create_member(&anna, " Ben  Roy ", AccessLevel::Administrator)
        .await
        .unwrap();
    assert_eq!(new.member.name, "Ben Roy");
    let temporary = new.temporary_password;

    // Typed by hand: neither case nor hyphens matter.
    let typed = temporary.to_lowercase().replace('-', " ");
    sign_in(&services, "ben roy", &typed).await.unwrap();
    let token = sign_in(&services, "ben roy", &temporary).await.unwrap();
    let ben = caller(&services, &token).await;
    assert!(matches!(
        services.members(&ben).await,
        Err(Refusal::PasswordChangeNeeded)
    ));
    let change = async |new: &str| {
        services
            .change_password(&ben, &token, None, new.to_string())
            .await
    };
    for same in [&temporary, &typed] {
        assert!(matches!(change(same).await, Err(Refusal::SamePassword)));
    }
    // Others who try this name do not keep Ben from going on.
    for _ in 0..10 {
        let _ = sign_in(&services, "Ben Roy", "wrong").await;
    }
    assert!(matches!(
        change("short").await,
        Err(Refusal::PasswordTooShort { .. })
    ));
    change(PASSWORD).await.unwrap();
    let ben = caller(&services, &token).await;
    assert_eq!(services.members(&ben).await.unwrap().len(), 2);
    assert!(sign_in(&services, "Ben Roy", &temporary).await.is_err());
    sign_in(&services, "Ben Roy", PASSWORD).await.unwrap();

    for taken in ["ben roy", "ANNA"] {
        assert!(matches!(
            services
                .create_member(&anna, taken, AccessLevel::ReadOnly)
                .await,
            Err(Refusal::NameTaken)
        ));
    }
    db.remove().await;
}

/// E02-REQ-18
#[tokio::test]
async fn closing_an_account_ends_its_sessions_and_keeps_its_name() {
    let (db, services, _) = installation().await;
    let anna = caller(&services, &set_up(&services).await).await;
    let token = member(&services, &anna, "Ben", AccessLevel::Studies).await;
    let id = services.members(&anna).await.unwrap()[1].member.id;
    services.close_member(&anna, id).await.unwrap();

    assert!(services.session(&token).await.unwrap().is_none());
    assert!(matches!(
        sign_in(&services, "Ben", PASSWORD).await,
        Err(Refusal::WrongSignIn)
    ));
    let listed = services.members(&anna).await.unwrap();
    assert_eq!(
        (listed[1].member.name.as_str(), listed[1].closed),
        ("Ben", true)
    );
    assert!(matches!(
        services
            .create_member(&anna, "Ben", AccessLevel::Studies)
            .await,
        Err(Refusal::NameTaken)
    ));
    // Nothing more happens to a closed account.
    assert!(matches!(
        services.close_member(&anna, id).await,
        Err(Refusal::UnknownMember)
    ));
    assert!(matches!(
        services.reset_password(&anna, id).await,
        Err(Refusal::UnknownMember)
    ));
    assert!(matches!(
        services
            .set_access_level(&anna, id, AccessLevel::Administrator)
            .await,
        Err(Refusal::UnknownMember)
    ));
    db.remove().await;
}

/// E02-REQ-19
#[tokio::test]
async fn one_administrator_always_remains() {
    let (db, services, _) = installation().await;
    let anna = caller(&services, &set_up(&services).await).await;
    let me = services.members(&anna).await.unwrap()[0].member.id;
    let refused = |r| assert!(matches!(r, Err(Refusal::LastAdministrator)), "{r:?}");
    refused(services.close_member(&anna, me).await);
    refused(
        services
            .set_access_level(&anna, me, AccessLevel::Studies)
            .await,
    );
    services
        .set_access_level(&anna, me, AccessLevel::Administrator)
        .await
        .unwrap();

    // Two administrators who each remove the other at the same moment: one stays.
    let token = member(&services, &anna, "Ben", AccessLevel::Administrator).await;
    let ben = caller(&services, &token).await;
    let other = services.members(&anna).await.unwrap()[1].member.id;
    let (a, b) = tokio::join!(
        services.close_member(&anna, other),
        services.set_access_level(&ben, me, AccessLevel::ReadOnly)
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    assert_eq!(services.administrators().await.unwrap().len(), 1);
    db.remove().await;
}

/// E02-REQ-20
#[tokio::test]
async fn a_reset_ends_the_sessions_and_lifts_the_block() {
    let (db, services, _) = installation().await;
    let anna = caller(&services, &set_up(&services).await).await;
    let token = member(&services, &anna, "Ben", AccessLevel::Studies).await;
    let id = services.members(&anna).await.unwrap()[1].member.id;
    for _ in 0..10 {
        let _ = sign_in(&services, "Ben", "wrong").await;
    }
    let temporary = services.reset_password(&anna, id).await.unwrap();
    assert!(services.session(&token).await.unwrap().is_none());
    assert!(matches!(
        sign_in(&services, "Ben", PASSWORD).await,
        Err(Refusal::WrongSignIn)
    ));
    let token = sign_in(&services, "Ben", &temporary).await.unwrap();
    let Some(steadyinvest_services::Caller::Member(ben)) = services.session(&token).await.unwrap()
    else {
        panic!("a session");
    };
    assert!(ben.must_change_password);
    db.remove().await;
}

#[tokio::test]
async fn changing_ones_own_password_asks_for_the_present_one() {
    let (db, services, _) = installation().await;
    let token = set_up(&services).await;
    let elsewhere = sign_in(&services, "Anna", PASSWORD).await.unwrap();
    let anna = caller(&services, &token).await;
    let new = "another long password";
    for wrong in [None, Some("wrong".to_string())] {
        assert!(matches!(
            services
                .change_password(&anna, &token, wrong, new.to_string())
                .await,
            Err(Refusal::WrongPassword)
        ));
    }
    services
        .change_password(&anna, &token, Some(PASSWORD.to_string()), new.to_string())
        .await
        .unwrap();
    assert!(services.session(&token).await.unwrap().is_some());
    assert!(services.session(&elsewhere).await.unwrap().is_none());
    sign_in(&services, "Anna", new).await.unwrap();
    // A stolen session cannot try passwords without end.
    for _ in 0..10 {
        let _ = services
            .change_password(&anna, &token, Some("wrong".to_string()), new.to_string())
            .await;
    }
    assert!(matches!(
        services
            .change_password(&anna, &token, Some(new.to_string()), PASSWORD.to_string())
            .await,
        Err(Refusal::TooManyAttempts { .. })
    ));
    db.remove().await;
}

/// E02-REQ-21 — beside a running server, which must go on.
#[tokio::test]
async fn the_command_on_the_machine_helps_administrators_only() {
    let (db, services, _) = installation().await;
    let token = set_up(&services).await;
    let anna = caller(&services, &token).await;
    member(&services, &anna, "Ben", AccessLevel::Studies).await;

    let beside = Store::beside(&db.access).await.unwrap();
    let command = Services::new(
        beside,
        Arc::new(SystemClock),
        db.private_folder.clone(),
        common::NOWHERE,
    )
    .unwrap();
    for wrong in ["Ben", "nobody"] {
        assert!(matches!(
            command.reset_administrator(wrong).await,
            Err(Refusal::UnknownMember)
        ));
    }
    let temporary = command.reset_administrator("anna").await.unwrap();
    assert!(services.session(&token).await.unwrap().is_none());
    sign_in(&services, "Anna", &temporary).await.unwrap();
    db.remove().await;
}

/// A command that was under way when its author lost the right does nothing.
#[tokio::test]
async fn an_author_who_lost_the_right_changes_nothing() {
    let (db, services, _) = installation().await;
    let anna = caller(&services, &set_up(&services).await).await;
    let token = member(&services, &anna, "Ben", AccessLevel::Administrator).await;
    let ben = caller(&services, &token).await; // read while Ben is an administrator
    let listed = services.members(&anna).await.unwrap();
    let (me, other) = (listed[0].member.id, listed[1].member.id);
    services
        .set_access_level(&anna, other, AccessLevel::Studies)
        .await
        .unwrap();
    let refused = |done: Option<Refusal>| assert!(matches!(done, Some(Refusal::NotAllowed)));
    let level = AccessLevel::Administrator;
    refused(services.create_member(&ben, "Eve", level).await.err());
    refused(services.set_access_level(&ben, other, level).await.err());
    refused(services.reset_password(&ben, me).await.err());
    refused(services.close_member(&ben, me).await.err());
    assert_eq!(services.members(&anna).await.unwrap().len(), 2);
    db.remove().await;
}
