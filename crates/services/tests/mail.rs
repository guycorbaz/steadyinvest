//! The e-mail settings and the test e-mail, with a small SMTP server.

mod common;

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

/// E02-REQ-22 and 23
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
        .save_mail_settings(&anna, settings(smtp.port))
        .await
        .unwrap();
    assert!(!services.mail_state(&anna).await.unwrap().password_set);
    assert!(matches!(
        services.send_test_mail(&anna, to).await,
        Err(Refusal::NoMailPassword)
    ));

    let services = services.with_smtp_password(Some(SMTP_PASSWORD.to_string()));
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
    services.save_mail_settings(&anna, none).await.unwrap();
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
        match services.save_mail_settings(&anna, wrong).await {
            Err(Refusal::InvalidServer) => assert!(server, "{host} {port}"),
            Err(Refusal::InvalidAddress) => assert!(!server, "{sender}"),
            other => panic!("{other:?}"),
        }
    }
    let state = services.mail_state(&anna).await.unwrap();
    assert!(state.settings.is_none());
    db.remove().await;
}
