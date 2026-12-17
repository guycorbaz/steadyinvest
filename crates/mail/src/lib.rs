//! Sending one e-mail through the SMTP server of the group.

#[cfg(feature = "testing")]
pub mod testing;

use lettre::message::{Mailbox, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::transport::smtp::{AsyncSmtpTransport, Error as SmtpError};
use lettre::{AsyncTransport, Tokio1Executor};
use std::time::Duration;
use tokio::time::timeout;

/// For the whole exchange: shorter than the time a page waits for its answer.
const SEND_WAIT: Duration = Duration::from_secs(20);
/// What is kept of the server's own words.
const REASON_MAX: usize = 300;

/// lettre reports these as failed connections: a refused certificate, a server that offers no
/// STARTTLS, and one that answers in clear where TLS is expected.
const ENCRYPTION_WORDS: [&str; 3] = ["certificate", "STARTTLS", "corrupt message"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encryption {
    None,
    /// Starts in clear and must switch to TLS before anything else is said.
    StartTls,
    Tls,
}

pub struct Account {
    pub user: String,
    pub password: String,
}

pub struct Server {
    pub host: String,
    pub port: u16,
    pub encryption: Encryption,
    pub account: Option<Account>,
}

pub struct Message {
    pub from: String,
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// No connection, or no answer in time.
    Unreachable,
    /// The connection could not be encrypted, or the certificate is not trusted.
    Encryption,
    /// The server refuses the user or the password.
    SignIn,
    /// The server refuses the message, its sender or its recipient.
    Refused,
}

/// `reason` is in the words of the server or of the system, without the password.
#[derive(Debug, thiserror::Error)]
#[error("{fault:?}: {reason}")]
pub struct MailError {
    pub fault: Fault,
    pub reason: String,
}

/// `anna@example.org` or `Anna <anna@example.org>`.
pub fn is_address(text: &str) -> bool {
    text.parse::<Mailbox>().is_ok()
}

pub async fn send(server: &Server, message: &Message) -> Result<(), MailError> {
    let unusable = |e: &dyn std::fmt::Display| MailError {
        fault: Fault::Refused,
        reason: e.to_string(),
    };
    let from: Mailbox = message.from.parse().map_err(|e| unusable(&e))?;
    let to: Mailbox = message.to.parse().map_err(|e| unusable(&e))?;
    let id = format!("<{}@{}>", uuid::Uuid::new_v4(), from.email.domain());
    let letter = lettre::Message::builder()
        .from(from)
        .to(to)
        .message_id(Some(id))
        .subject(&message.subject)
        .header(ContentType::TEXT_PLAIN)
        .body(message.body.clone())
        .map_err(|e| unusable(&e))?;

    let tls = match server.encryption {
        Encryption::None => Tls::None,
        Encryption::StartTls => Tls::Required(parameters(server)?),
        Encryption::Tls => Tls::Wrapper(parameters(server)?),
    };
    let mut transport = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&server.host)
        .port(server.port)
        .tls(tls)
        .timeout(Some(SEND_WAIT));
    if let Some(account) = &server.account {
        transport = transport.credentials(Credentials::new(
            account.user.clone(),
            account.password.clone(),
        ));
    }
    match timeout(SEND_WAIT, transport.build().send(letter)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(e)) => Err(explain(server, &e)),
        Err(_) => Err(MailError {
            fault: Fault::Unreachable,
            reason: format!("no answer within {} seconds", SEND_WAIT.as_secs()),
        }),
    }
}

/// The certificate is checked against those of the system, and against the name of the server.
fn parameters(server: &Server) -> Result<TlsParameters, MailError> {
    TlsParameters::new(server.host.clone()).map_err(|e| MailError {
        fault: Fault::Encryption,
        reason: e.to_string(),
    })
}

fn explain(server: &Server, error: &SmtpError) -> MailError {
    let text = error.to_string();
    let code = error.status().map(|c| c.to_string());
    let fault = match code.as_deref() {
        // Authentication: RFC 4954, section 6.
        Some("432" | "454" | "530" | "534" | "535" | "538") => Fault::SignIn,
        Some(_) => Fault::Refused,
        None if error.is_tls() || ENCRYPTION_WORDS.iter().any(|w| text.contains(w)) => {
            Fault::Encryption
        }
        None if error.is_client() || error.is_response() => Fault::Refused,
        None => Fault::Unreachable,
    };
    let password = server.account.as_ref().map(|a| a.password.as_str());
    MailError {
        fault,
        reason: without(&text, password),
    }
}

/// On one line, short, and without the password, should the server repeat it.
fn without(text: &str, password: Option<&str>) -> String {
    let text = match password {
        Some(password) if !password.is_empty() => text.replace(password, "•••"),
        _ => text.to_string(),
    };
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars().take(REASON_MAX).collect()
}
