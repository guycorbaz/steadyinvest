//! Sending one e-mail through the SMTP server of the group.

#[cfg(feature = "testing")]
pub mod testing;

use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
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
    let lower = text.to_lowercase();
    // lettre reports a refused certificate, a server without STARTTLS and an answer in clear where TLS
    // is expected as failed connections. Servers name TLS when they ask for it or cannot start it.
    let about_encryption = error.is_tls()
        || [
            "certificate",
            "tls",
            "corrupt message",
            "incompatible",
            "protocolversion",
        ]
        .iter()
        .any(|word| lower.contains(word));
    let no_sign_in = lower.contains("authentication mechanism");
    let fault = match code.as_deref() {
        Some("538") => Fault::Encryption,
        Some("454" | "530") if about_encryption => Fault::Encryption,
        // Authentication: RFC 4954, section 6.
        Some("432" | "454" | "530" | "534" | "535") => Fault::SignIn,
        Some(_) => Fault::Refused,
        // Many servers offer no sign-in before the connection is encrypted.
        None if no_sign_in && server.encryption == Encryption::None => Fault::Encryption,
        None if no_sign_in => Fault::SignIn,
        None if about_encryption => Fault::Encryption,
        None if error.is_client() || error.is_response() => Fault::Refused,
        None => Fault::Unreachable,
    };
    let password = server.account.as_ref().map(|a| a.password.as_str());
    MailError {
        fault,
        reason: without(&text, password.unwrap_or_default()),
    }
}

/// On one line, short, and without the password, should the server repeat it: as it is, or in the
/// base64 in which it travelled.
fn without(text: &str, password: &str) -> String {
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !password.is_empty() {
        text = text.replace(password, HIDDEN);
        let encoded = |c: char| c.is_ascii_alphanumeric() || "+/".contains(c);
        let runs: Vec<String> = text
            .split(|c: char| !encoded(c))
            // A path such as "PLAIN/AGNs…" is tried as a whole and in parts.
            .flat_map(|run| std::iter::once(run).chain(run.split('/')))
            .filter(|run| holds(run, password))
            .map(str::to_string)
            .collect();
        for run in runs {
            text = text.replace(&run, HIDDEN);
        }
    }
    text.chars().take(REASON_MAX).collect()
}

const HIDDEN: &str = "•••";

/// Whether this base64 text holds the password, alone or after the user.
fn holds(run: &str, password: &str) -> bool {
    STANDARD_NO_PAD
        .decode(run)
        .is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(password))
}
