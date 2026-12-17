//! The e-mail settings and the test e-mail, with a small SMTP server.

mod common;

use std::os::unix::fs::PermissionsExt;

use common::{caller, installation, set_up};
use steadyinvest_mail::testing::{Answers, TestSmtp};
use steadyinvest_services::{Encryption, Fault, Language, MailSettings, Refusal};

const SMTP_PASSWORD: &str = "smtp-s3cret";

fn settings(port: u16) -> MailSettings {
    MailSettings {
        host: " 127.0.0.1 ".to_string(),
        port,
        encryption: Encryption::None,
        user: Some("club".to_string()),
        sender: "steadyinvest <club@example.org>".to_string(),
    }
}

fn typed(password: &str) -> Option<String> {
    Some(password.to_string())
}

/// E02-REQ-22: the password stays where it was typed for, in a file of the server alone.
#[tokio::test]
async fn the_password_is_kept_for_its_own_server_and_user_only() {
    let (db, services, _) = installation().await;
    let anna = caller(&services, &set_up(&services).await).await;
    let to = "anna@example.org";
    let smtp = TestSmtp::start(Answers::default()).await;
    let save = async |settings, password| {
        let saved = services.save_mail_settings(&anna, settings, password);
        saved.await
    };
    let password_set = async || services.mail_state(&anna).await.unwrap().password_set;

    for none in [None, typed("")] {
        let refused = save(settings(smtp.port), none).await;
        assert!(matches!(refused, Err(Refusal::NoMailPassword)));
    }
    assert!(services.mail_state(&anna).await.unwrap().settings.is_none());
    save(settings(smtp.port), typed("first")).await.unwrap();
    save(settings(smtp.port), typed(SMTP_PASSWORD))
        .await
        .unwrap();
    let file = db.private_folder.join("smtp-password.json");
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let kept = std::fs::read_to_string(&file).unwrap();
    assert!(kept.contains(SMTP_PASSWORD) && !kept.contains("first"));
    assert_eq!(std::fs::read_dir(&db.private_folder).unwrap().count(), 1);

    // Another sender keeps it. Another server, port, encryption or user does not.
    let mut sender = settings(smtp.port);
    sender.sender = "other@example.org".to_string();
    save(sender, None).await.unwrap();
    assert!(password_set().await);
    let mut others = vec![settings(smtp.port); 3];
    others[0].host = "localhost".to_string();
    others[1].encryption = Encryption::Tls;
    others[2].user = Some("other".to_string());
    others.push(settings(1));
    for other in others {
        let refused = save(other, None).await;
        assert!(matches!(refused, Err(Refusal::NoMailPassword)));
    }
    services.send_test_mail(&anna, to).await.unwrap();

    // Another machine after a restore: the settings are there, the password is not.
    std::fs::write(&file, "cut").unwrap();
    assert!(!password_set().await);
    std::fs::remove_file(&file).unwrap();
    assert!(!password_set().await);
    assert!(matches!(
        services.send_test_mail(&anna, to).await,
        Err(Refusal::NoMailPassword)
    ));

    // Without a sign-in, the password goes.
    save(settings(smtp.port), typed(SMTP_PASSWORD))
        .await
        .unwrap();
    let mut open = settings(smtp.port);
    open.user = None;
    std::fs::write(
        db.private_folder.join("smtp-password.new"),
        "left by a crash",
    )
    .unwrap();
    save(open, None).await.unwrap();
    assert_eq!(std::fs::read_dir(&db.private_folder).unwrap().count(), 0);
    db.remove().await;
}

/// When the password cannot be kept, the earlier settings stay.
#[tokio::test]
async fn an_unusable_private_folder_is_told_and_changes_nothing() {
    let (db, services, _) = installation().await;
    let anna = caller(&services, &set_up(&services).await).await;
    std::fs::remove_dir(&db.private_folder).unwrap();
    let refused = services.save_mail_settings(&anna, settings(25), typed(SMTP_PASSWORD));
    match refused.await {
        Err(Refusal::PrivateFolder(reason)) => assert!(!reason.contains(SMTP_PASSWORD)),
        other => panic!("{other:?}"),
    }
    assert!(services.mail_state(&anna).await.unwrap().settings.is_none());
    std::fs::create_dir(&db.private_folder).unwrap();
    db.remove().await;
}

/// E02-REQ-23
#[tokio::test]
async fn the_test_message_arrives_in_the_language_of_the_administrator() {
    let (db, services, _) = installation().await;
    let token = set_up(&services).await;
    let anna = caller(&services, &token).await;
    let to = "anna@example.org";
    assert!(matches!(
        services.send_test_mail(&anna, to).await,
        Err(Refusal::NoMailSettings)
    ));
    let smtp = TestSmtp::start(Answers::default()).await;
    services
        .save_mail_settings(&anna, settings(smtp.port), typed(SMTP_PASSWORD))
        .await
        .unwrap();
    let state = services.mail_state(&anna).await.unwrap();
    assert!(state.password_set);
    assert_eq!(state.settings.unwrap().host, "127.0.0.1");
    services.send_test_mail(&anna, to).await.unwrap();
    services
        .set_language(&anna, Language::French)
        .await
        .unwrap();
    let anna = caller(&services, &token).await;
    services.send_test_mail(&anna, to).await.unwrap();
    let received = smtp.received();
    assert!(received[0].contains("Hello Anna"), "{}", received[0]);
    assert!(received[1].contains("Bonjour Anna"), "{}", received[1]);

    // The latest settings apply.
    let mut none = settings(1);
    none.user = Some(" ".to_string());
    services
        .save_mail_settings(&anna, none, None)
        .await
        .unwrap();
    assert!(matches!(
        services.send_test_mail(&anna, to).await,
        Err(Refusal::Mail(e)) if e.fault == Fault::Unreachable
    ));
    db.remove().await;
}

#[tokio::test]
async fn settings_that_cannot_work_are_refused() {
    let (db, services, _) = installation().await;
    let anna = caller(&services, &set_up(&services).await).await;
    for (host, port, sender, server) in [
        ("", 25, "a@example.org", true),
        ("mail server", 25, "a@example.org", true),
        ("mail", 0, "a@example.org", true),
        ("mail", 25, "steadyinvest", false),
    ] {
        let wrong = MailSettings {
            host: host.to_string(),
            port,
            sender: sender.to_string(),
            ..settings(25)
        };
        match services
            .save_mail_settings(&anna, wrong, typed(SMTP_PASSWORD))
            .await
        {
            Err(Refusal::InvalidServer) => assert!(server, "{host} {port}"),
            Err(Refusal::InvalidAddress) => assert!(!server, "{sender}"),
            other => panic!("{other:?}"),
        }
    }
    let state = services.mail_state(&anna).await.unwrap();
    assert!(state.settings.is_none());
    db.remove().await;
}
