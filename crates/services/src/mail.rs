//! The e-mail settings of the group, and the test e-mail.

use crate::members::outcome;
use crate::texts::text;
use crate::{Caller, Permission, Refusal, Services};
use steadyinvest_mail::{self as mail, Account, Encryption, Message, Server};
use steadyinvest_store as store;

const TEXT_MAX: usize = 250;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailSettings {
    pub host: String,
    pub port: u16,
    pub encryption: Encryption,
    /// None: the server asks for no sign-in.
    pub user: Option<String>,
    pub sender: String,
}

/// What an administrator sees: of the password, only whether there is one.
#[derive(Debug, Clone)]
pub struct MailState {
    pub settings: Option<MailSettings>,
    pub password_set: bool,
}

const ENCRYPTIONS: [(Encryption, &str); 3] = [
    (Encryption::None, "none"),
    (Encryption::StartTls, "starttls"),
    (Encryption::Tls, "tls"),
];

impl MailSettings {
    pub fn encryption_code(&self) -> &'static str {
        let found = ENCRYPTIONS.iter().find(|(e, _)| *e == self.encryption);
        found.map_or("none", |(_, code)| code)
    }

    pub fn encryption_from_code(code: &str) -> Option<Encryption> {
        let found = ENCRYPTIONS.iter().find(|(_, c)| *c == code);
        found.map(|(e, _)| *e)
    }

    /// Without the spaces around, and refused when no message could leave with them.
    fn checked(self) -> Result<Self, Refusal> {
        let host = self.host.trim().to_string();
        let plain = |c: char| c.is_ascii_alphanumeric() || ".-_:".contains(c);
        if host.is_empty() || host.len() > TEXT_MAX || !host.chars().all(plain) || self.port == 0 {
            return Err(Refusal::InvalidServer);
        }
        let user = self.user.map(|u| u.trim().to_string());
        Ok(Self {
            host,
            user: user.filter(|u| !u.is_empty()),
            sender: checked_address(&self.sender)?,
            ..self
        })
    }
}

fn checked_address(text: &str) -> Result<String, Refusal> {
    let address = text.trim();
    if address.len() <= TEXT_MAX && mail::is_address(address) {
        Ok(address.to_string())
    } else {
        Err(Refusal::InvalidAddress)
    }
}

impl Services {
    async fn saved_mail_settings(&self) -> Result<Option<MailSettings>, Refusal> {
        let Some(saved) = self.store.mail_settings().await? else {
            return Ok(None);
        };
        let encryption = MailSettings::encryption_from_code(&saved.encryption)
            .ok_or_else(|| Refusal::Internal("unknown encryption in the database".to_string()))?;
        Ok(Some(MailSettings {
            host: saved.host,
            port: saved.port,
            encryption,
            user: saved.user,
            sender: saved.sender,
        }))
    }

    pub async fn mail_state(&self, caller: &Caller) -> Result<MailState, Refusal> {
        caller.allowed(Permission::ManageMail)?;
        Ok(MailState {
            settings: self.saved_mail_settings().await?,
            password_set: self.smtp_password.is_some(),
        })
    }

    pub async fn save_mail_settings(
        &self,
        caller: &Caller,
        settings: MailSettings,
    ) -> Result<(), Refusal> {
        let author = caller.allowed(Permission::ManageMail)?.id;
        let settings = settings.checked()?;
        let new = store::MailSettings {
            encryption: settings.encryption_code().to_string(),
            host: settings.host,
            port: settings.port,
            user: settings.user,
            sender: settings.sender,
        };
        let now = self.clock.now();
        outcome(self.store.add_mail_settings(&new, author, now).await?)
    }

    /// Send a test e-mail to this address, in the caller's language. Returns once the SMTP server
    /// has accepted it.
    pub async fn send_test_mail(&self, caller: &Caller, to: &str) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::ManageMail)?;
        let to = checked_address(to)?;
        let settings = self
            .saved_mail_settings()
            .await?
            .ok_or(Refusal::NoMailSettings)?;
        let account = match settings.user {
            None => None,
            Some(user) => {
                let password = self
                    .smtp_password
                    .as_deref()
                    .ok_or(Refusal::NoMailPassword)?;
                Some(Account {
                    user,
                    password: password.to_string(),
                })
            }
        };
        let server = Server {
            host: settings.host,
            port: settings.port,
            encryption: settings.encryption,
            account,
        };
        let message = Message {
            from: settings.sender,
            to,
            subject: text(member.language, "mail-test-subject", &[])?,
            body: text(member.language, "mail-test-body", &[("name", &member.name)])?,
        };
        Ok(mail::send(&server, &message).await?)
    }
}
