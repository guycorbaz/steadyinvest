//! Secrets in files of the server's private folder: neither in the database nor in its backups
//! (AD-17). The SMTP password and the EODHD key each have their own file.

use crate::{MailSettings, Refusal};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

/// One secret, as a JSON file that only the server's user reads.
#[derive(Clone)]
pub(crate) struct SecretFile {
    folder: PathBuf,
    name: &'static str,
}

/// Written, and not used before `apply`.
pub(crate) struct Prepared {
    new: PathBuf,
    file: PathBuf,
}

impl SecretFile {
    pub(crate) fn new(folder: PathBuf, name: &'static str) -> Self {
        Self { folder, name }
    }

    fn file(&self) -> PathBuf {
        self.folder.join(format!("{}.json", self.name))
    }

    fn unfinished(&self) -> PathBuf {
        self.folder.join(format!("{}.new", self.name))
    }

    /// None when nothing was saved. An unreadable content counts as nothing: typing the secret
    /// again repairs the file.
    pub(crate) fn read(&self) -> Result<Option<Value>, Refusal> {
        match fs::read(self.file()) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(refused(e)),
            Ok(text) => Ok(serde_json::from_slice(&text).ok()),
        }
    }

    pub(crate) fn prepare(&self, content: &Value) -> Result<Prepared, Refusal> {
        let content = content.to_string();
        let new = self.unfinished();
        let write = || {
            remove(&new)?; // what an interrupted change left, with its rights
            let mut options = OpenOptions::new();
            let mut file = options
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&new)?;
            file.write_all(content.as_bytes())?;
            file.sync_all()
        };
        write().map_err(refused)?;
        let file = self.file();
        Ok(Prepared { new, file })
    }

    pub(crate) fn forget(&self) -> Result<(), Refusal> {
        remove(&self.unfinished())
            .and_then(|()| remove(&self.file()))
            .map_err(refused)
    }
}

impl Prepared {
    pub(crate) fn apply(self) -> Result<(), Refusal> {
        fs::rename(&self.new, &self.file).map_err(refused)
    }
}

impl Drop for Prepared {
    /// After `apply`, nothing is left to remove.
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.new);
    }
}

/// The password goes only where it was typed for: this server, with this encryption and user. An
/// administrator who names another server cannot have it sent there.
fn purpose(settings: &MailSettings) -> Value {
    json!({
        "host": settings.host,
        "port": settings.port,
        "encryption": settings.encryption_code(),
        "user": settings.user,
    })
}

/// The SMTP password, kept with the settings it was typed for (E02-REQ-22).
#[derive(Clone)]
pub(crate) struct SmtpSecret(SecretFile);

impl SmtpSecret {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self(SecretFile::new(folder, "smtp-password"))
    }

    /// None when no password was typed for these settings.
    pub(crate) fn read(&self, settings: &MailSettings) -> Result<Option<String>, Refusal> {
        let saved = self.0.read()?.unwrap_or_default();
        let password = saved["password"].as_str().map(str::to_string);
        Ok(password.filter(|_| saved["for"] == purpose(settings)))
    }

    pub(crate) fn prepare(
        &self,
        settings: &MailSettings,
        password: &str,
    ) -> Result<Prepared, Refusal> {
        self.0
            .prepare(&json!({ "for": purpose(settings), "password": password }))
    }

    pub(crate) fn forget(&self) -> Result<(), Refusal> {
        self.0.forget()
    }
}

/// The EODHD key (E03-REQ-01).
#[derive(Clone)]
pub(crate) struct ProviderKey(SecretFile);

impl ProviderKey {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self(SecretFile::new(folder, "eodhd-key"))
    }

    pub(crate) fn read(&self) -> Result<Option<String>, Refusal> {
        let saved = self.0.read()?.unwrap_or_default();
        Ok(saved["key"].as_str().map(str::to_string))
    }

    pub(crate) fn save(&self, key: &str) -> Result<(), Refusal> {
        self.0.prepare(&json!({ "key": key }))?.apply()
    }
}

fn remove(file: &PathBuf) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn refused(e: io::Error) -> Refusal {
    Refusal::PrivateFolder(e.to_string())
}
