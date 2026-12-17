//! The SMTP password, in a file of the server's private folder: neither in the database nor in its
//! backups.

use crate::{MailSettings, Refusal};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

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

#[derive(Clone)]
pub(crate) struct SmtpSecret {
    folder: PathBuf,
}

/// Written, and not used before `apply`.
pub(crate) struct Prepared {
    new: PathBuf,
    file: PathBuf,
}

impl SmtpSecret {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn file(&self) -> PathBuf {
        self.folder.join("smtp-password.json")
    }

    fn unfinished(&self) -> PathBuf {
        self.folder.join("smtp-password.new")
    }

    /// None when no password was typed for these settings.
    pub(crate) fn read(&self, settings: &MailSettings) -> Result<Option<String>, Refusal> {
        let text = match fs::read(self.file()) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            text => text.map_err(refused)?,
        };
        // An unreadable content counts as no password: typing it again repairs the file.
        let saved: Value = serde_json::from_slice(&text).unwrap_or_default();
        let password = saved["password"].as_str().map(str::to_string);
        Ok(password.filter(|_| saved["for"] == purpose(settings)))
    }

    pub(crate) fn prepare(
        &self,
        settings: &MailSettings,
        password: &str,
    ) -> Result<Prepared, Refusal> {
        let content = json!({ "for": purpose(settings), "password": password }).to_string();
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

fn remove(file: &PathBuf) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn refused(e: io::Error) -> Refusal {
    Refusal::PrivateFolder(e.to_string())
}
