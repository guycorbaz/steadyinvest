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
        let settings = self.saved_mail_settings().await?;
        // The page opens even when the file cannot be read. Saving then gives the reason.
        let password = settings
            .as_ref()
            .and_then(|s| self.smtp_secret.read(s).ok().flatten());
        Ok(MailState {
            password_set: password.is_some(),
            settings,
        })
    }

    /// Without a password, the saved one stays, as long as it was typed for the same server, port,
    /// encryption and user.
    pub async fn save_mail_settings(
        &self,
        caller: &Caller,
        settings: MailSettings,
        password: Option<String>,
    ) -> Result<(), Refusal> {
        let author = caller.allowed(Permission::ManageMail)?.id;
        let settings = settings.checked()?;
        let _one = self.one_secret_change.acquire().await;
        let prepared = match password.filter(|p| !p.is_empty()) {
            _ if settings.user.is_none() => None,
            Some(password) => Some(self.smtp_secret.prepare(&settings, &password)?),
            None if self.smtp_secret.read(&settings)?.is_some() => None,
            None => return Err(Refusal::NoMailPassword),
        };
        let signs_in = settings.user.is_some();
        let new = store::MailSettings {
            encryption: settings.encryption_code().to_string(),
            host: settings.host,
            port: settings.port,
            user: settings.user,
            sender: settings.sender,
        };
        let now = self.clock.now();
        outcome(self.store.add_mail_settings(&new, author, now).await?)?;
        match prepared {
            Some(prepared) => prepared.apply(),
            None if signs_in => Ok(()),
            None => self.smtp_secret.forget(),
        }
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
        let account = match &settings.user {
            None => None,
            Some(user) => Some(Account {
                user: user.clone(),
                password: self
                    .smtp_secret
                    .read(&settings)?
                    .ok_or(Refusal::NoMailPassword)?,
            }),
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
