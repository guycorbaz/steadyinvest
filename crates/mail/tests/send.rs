//! What a person reads when an e-mail does not leave.

use steadyinvest_mail::testing::{Answers, TestSmtp};
use steadyinvest_mail::{Account, Encryption, Fault, MailError, Message, Server, is_address, send};

const PASSWORD: &str = "smtp-s3cret";

async fn try_with(port: u16, encryption: Encryption) -> Result<(), MailError> {
    let server = Server {
        host: "127.0.0.1".to_string(),
        port,
        encryption,
        account: Some(Account {
            user: "club".to_string(),
            password: PASSWORD.to_string(),
        }),
    };
    let message = Message {
        from: "steadyinvest <club@example.org>".to_string(),
        to: "anna@example.org".to_string(),
        subject: "Été".to_string(),
        body: "Bonjour".to_string(),
    };
    send(&server, &message).await
}

async fn fault(answers: Answers, encryption: Encryption) -> MailError {
    let smtp = TestSmtp::start(answers).await;
    let error = try_with(smtp.port, encryption).await.unwrap_err();
    assert!(smtp.received().is_empty());
    assert!(!error.reason.contains(PASSWORD), "{error}");
    error
}

#[tokio::test]
async fn a_message_arrives_once() {
    let smtp = TestSmtp::start(Answers::default()).await;
    try_with(smtp.port, Encryption::None).await.unwrap();
    let received = smtp.received();
    assert_eq!(received.len(), 1);
    for part in ["To: anna@example.org", "Message-ID: <", "Date: ", "Bonjour"] {
        assert!(received[0].contains(part), "{part} in {}", received[0]);
    }
}

/// E02-REQ-24
#[tokio::test]
async fn each_failure_has_its_kind_and_never_the_password() {
    let wrong = fault(
        Answers {
            sign_in: Some(format!("535 wrong password {PASSWORD}")),
            ..Answers::default()
        },
        Encryption::None,
    )
    .await;
    assert_eq!(wrong.fault, Fault::SignIn);
    assert!(wrong.reason.contains("wrong password •••"), "{wrong}");

    let refused = fault(
        Answers {
            recipient: Some("550 no such mailbox".to_string()),
            ..Answers::default()
        },
        Encryption::None,
    )
    .await;
    assert_eq!(refused.fault, Fault::Refused);
    assert!(refused.reason.contains("no such mailbox"), "{refused}");

    let nobody = try_with(1, Encryption::None).await.unwrap_err();
    assert_eq!(nobody.fault, Fault::Unreachable, "{nobody}");
}

/// Whatever the server repeats of the sign-in.
#[tokio::test]
async fn an_encoded_password_is_hidden_too() {
    // base64 of "\0club\0smtp-s3cret" and of "smtp-s3cret"
    for echo in ["AGNsdWIAc210cC1zM2NyZXQ=", "c210cC1zM2NyZXQ="] {
        for text in [
            format!("AUTH PLAIN {echo}"),
            format!("got:{echo}."),
            format!("response={echo}"),
            format!("PLAIN/{echo}"),
        ] {
            let sign_in = Some(format!("535 bad credentials {text}"));
            let answers = Answers {
                sign_in,
                ..Answers::default()
            };
            let error = fault(answers, Encryption::None).await;
            assert!(error.reason.contains("bad credentials"), "{error}");
            assert!(error.reason.contains("•••"), "{error}");
            assert!(!error.reason.contains("zM2NyZXQ"), "{error}");
        }
    }
}

/// The connection is in clear and should not be, or the other way round.
#[tokio::test]
async fn a_wrong_choice_of_encryption_is_named_and_the_password_stays_here() {
    for encryption in [Encryption::StartTls, Encryption::Tls] {
        let smtp = TestSmtp::start(Answers::default()).await;
        let error = try_with(smtp.port, encryption).await.unwrap_err();
        assert_eq!(error.fault, Fault::Encryption, "{error}");
        assert!(!smtp.commands().contains(&"AUTH".to_string()));
    }
    let no_sign_in = Answers {
        offer: Some("STARTTLS".to_string()),
        ..Answers::default()
    };
    let error = fault(no_sign_in, Encryption::None).await;
    assert_eq!(error.fault, Fault::Encryption, "{error}");
    for refusal in [
        "530 Must issue a STARTTLS command first",
        "538 Encryption required for requested authentication mechanism",
    ] {
        let answers = Answers {
            sign_in: Some(refusal.to_string()),
            ..Answers::default()
        };
        let error = fault(answers, Encryption::None).await;
        assert_eq!(error.fault, Fault::Encryption, "{error}");
    }
}

#[test]
fn addresses() {
    for good in ["a@example.org", "Club d'été <a@example.org>", "a@localhost"] {
        assert!(is_address(good), "{good}");
    }
    for bad in [
        "",
        "anna",
        "a@",
        "a b@example.org",
        "a@example.org, b@example.org",
    ] {
        assert!(!is_address(bad), "{bad}");
    }
}
