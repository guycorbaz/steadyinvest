//! Backups: one file for each, in one folder.
//!
//! A file is what `pg_dump` wrote, followed by one line of our own: the structure of the database,
//! the moment, and a SHA-256 of all that comes before. A cut or changed file is found out before
//! anything is replaced.

use crate::{Access, StoreError, latest_structure};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use sha2::{Digest, Sha256};
use sqlx::{Connection, PgConnection};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};

const MARK: &str = "\nsteadyinvest-backup 1 ";
/// Longer than any last line.
const LAST_LINE_MAX: u64 = 512;
const REASON_MAX: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Nightly,
    Requested,
    BeforeUpdate,
    BeforeRestore,
}

impl Kind {
    const ALL: [Self; 4] = [
        Self::Nightly,
        Self::Requested,
        Self::BeforeUpdate,
        Self::BeforeRestore,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::Nightly => "nightly",
            Self::Requested => "requested",
            Self::BeforeUpdate => "before-update",
            Self::BeforeRestore => "before-restore",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.code() == code)
    }
}

/// A file of the folder. Files with other names are not ours: they are neither listed nor removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupFile {
    pub name: String,
    pub kind: Kind,
    pub at: Timestamp,
    pub bytes: u64,
}

/// What a whole file says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Content {
    /// The last migration of the database that was saved.
    pub structure: i64,
    pub version: String,
    pub at: Timestamp,
    /// Where our last line starts.
    dump_bytes: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("{0}")]
    File(#[from] std::io::Error),
    /// A PostgreSQL tool failed. It never repeats a password.
    #[error("{0}")]
    Tool(String),
    #[error("the file is damaged or is not a backup of steadyinvest")]
    Damaged,
    #[error("the backup comes from a newer version of steadyinvest")]
    Newer,
    #[error("a server uses the database. Stop it first: docker compose stop server")]
    InUse,
    #[error("the database holds tables that are not those of steadyinvest")]
    Foreign,
    #[error("{0}")]
    Database(String),
}

/// The folder of the backups, with what is needed to fill it.
#[derive(Clone)]
pub struct Backups {
    pub folder: PathBuf,
    /// Where `pg_dump`, `pg_restore` and `psql` are. `None`: where the system finds them.
    pub tools: Option<PathBuf>,
    pub access: Access,
}

fn file_name(at: Timestamp, kind: Kind) -> String {
    let at = TimeZone::UTC.to_datetime(at).strftime("%Y%m%d-%H%M%S");
    format!("steadyinvest-{at}-{}.backup", kind.code())
}

fn read_name(name: &str) -> Option<(Timestamp, Kind)> {
    let rest = name
        .strip_prefix("steadyinvest-")?
        .strip_suffix(".backup")?;
    let (at, kind) = (rest.get(..15)?, rest.get(16..)?);
    let at = jiff::civil::DateTime::strptime("%Y%m%d-%H%M%S", at).ok()?;
    let at = TimeZone::UTC.to_timestamp(at).ok()?;
    let kind = Kind::from_code(kind)?;
    (file_name(at, kind) == name).then_some((at, kind))
}

/// Read all of what a tool says when it fails.
async fn complaint(child: &mut Child) -> String {
    let mut text = String::new();
    if let Some(mut errors) = child.stderr.take() {
        let _ = errors.read_to_string(&mut text).await;
    }
    text
}

fn failed(tool: &str, status: ExitStatus, complaint: &str) -> BackupError {
    let line = complaint.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = if line.is_empty() {
        format!("{tool}: {status}")
    } else {
        line
    };
    BackupError::Tool(line.chars().take(REASON_MAX).collect())
}

impl Backups {
    fn tool(&self, name: &str) -> Command {
        let path = match &self.tools {
            Some(folder) => folder.join(name),
            None => PathBuf::from(name),
        };
        let mut command = Command::new(path);
        command
            .env("PGPASSWORD", &self.access.password)
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        command
    }

    fn connected(&self, name: &str) -> Command {
        let mut command = self.tool(name);
        let port = self.access.port.to_string();
        command.args(["-h", &self.access.host, "-p", &port]).args([
            "-U",
            &self.access.user,
            "-d",
            &self.access.database,
            "-w",
        ]);
        command
    }

    /// Save the whole database. `structure` is its last migration.
    ///
    /// Sessions and failed sign-ins stay out: a restored database must not reopen old sessions. The
    /// record of past backups stays out too: on another machine, it would name files that are not
    /// there and could skip the night's backup.
    pub async fn write(
        &self,
        kind: Kind,
        structure: i64,
        now: Timestamp,
    ) -> Result<BackupFile, BackupError> {
        let mut at = now;
        while self.folder.join(file_name(at, kind)).exists() {
            at += jiff::SignedDuration::from_secs(1);
        }
        let name = file_name(at, kind);
        let partial = self.folder.join(format!("{name}.partial"));
        let written = self.dump(&partial, structure, at).await;
        let moved = match written {
            Ok(bytes) => tokio::fs::rename(&partial, self.folder.join(&name))
                .await
                .map(|()| bytes)
                .map_err(BackupError::from),
            Err(e) => Err(e),
        };
        match moved {
            Ok(bytes) => {
                // After a power cut, the name is there too. Some file systems cannot do this.
                if let Ok(folder) = tokio::fs::File::open(&self.folder).await {
                    let _ = folder.sync_all().await;
                }
                Ok(BackupFile {
                    name,
                    kind,
                    at,
                    bytes,
                })
            }
            Err(e) => {
                let _ = tokio::fs::remove_file(&partial).await;
                Err(e)
            }
        }
    }

    async fn dump(&self, path: &Path, structure: i64, at: Timestamp) -> Result<u64, BackupError> {
        // Only the server's own user reads it: it holds everything the group entered.
        let mut file = tokio::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .await?;
        let mut dump = self
            .connected("pg_dump")
            .args(["--format=custom", "--no-owner", "--no-privileges"])
            .args(["--exclude-table-data=public.sessions"])
            .args(["--exclude-table-data=public.sign_in_failures"])
            .args(["--exclude-table-data=public.backup_runs"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| BackupError::Tool(format!("pg_dump: {e}")))?;
        let mut output = dump
            .stdout
            .take()
            .ok_or_else(|| BackupError::Tool("pg_dump gives nothing".to_string()))?;
        let mut hash = Sha256::new();
        let mut bytes = 0;
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let read = output.read(&mut buffer).await?;
            if read == 0 {
                break;
            }
            hash.update(&buffer[..read]);
            file.write_all(&buffer[..read]).await?;
            bytes += read as u64;
        }
        let complaint = complaint(&mut dump).await;
        let status = dump.wait().await?;
        if !status.success() {
            return Err(failed("pg_dump", status, &complaint));
        }
        let version = env!("CARGO_PKG_VERSION");
        let facts = format!("structure={structure} version={version} at={at}");
        hash.update(facts.as_bytes());
        let hash: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        let last = format!("{MARK}{facts} sha256={hash}\n");
        file.write_all(last.as_bytes()).await?;
        // `sync_all` alone forgets an error of the last write, such as a full disk.
        file.flush().await?;
        file.sync_all().await?;
        Ok(bytes + last.len() as u64)
    }

    /// Our files, the latest first.
    pub async fn list(&self) -> Result<Vec<BackupFile>, BackupError> {
        let mut found = Vec::new();
        let mut entries = tokio::fs::read_dir(&self.folder).await?;
        while let Some(entry) = entries.next_entry().await? {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some((at, kind)) = read_name(&name) else {
                continue;
            };
            let data = entry.metadata().await?;
            if data.is_file() {
                found.push(BackupFile {
                    name,
                    kind,
                    at,
                    bytes: data.len(),
                });
            }
        }
        found.sort_by(|a, b| (b.at, &b.name).cmp(&(a.at, &a.name)));
        Ok(found)
    }

    /// Remove the oldest files of the kind of `latest`, so that `keep` remain with it. Files that a
    /// wrong clock dated later do not count: they must not push this one out.
    pub async fn trim(&self, latest: &BackupFile, keep: usize) -> Result<(), BackupError> {
        let files = self.list().await?.into_iter();
        let files = files.filter(|f| f.kind == latest.kind && f.at <= latest.at);
        for old in files.skip(keep) {
            tokio::fs::remove_file(self.folder.join(old.name)).await?;
        }
        Ok(())
    }

    /// Remove what a backup left behind when the server was stopped in the middle of it. Only while
    /// no backup runs.
    pub async fn remove_partial(&self) -> Result<(), BackupError> {
        let mut entries = tokio::fs::read_dir(&self.folder).await?;
        while let Some(entry) = entries.next_entry().await? {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name
                .strip_suffix(".partial")
                .is_some_and(|n| read_name(n).is_some())
            {
                tokio::fs::remove_file(entry.path()).await?;
            }
        }
        Ok(())
    }

    /// Read the whole file and check it.
    pub async fn check(&self, name: &str) -> Result<Content, BackupError> {
        let path = self.folder.join(name);
        let content = tokio::task::spawn_blocking(move || read_content(&path))
            .await
            .map_err(|e| BackupError::Tool(e.to_string()))??;
        if content.structure > latest_structure() {
            return Err(BackupError::Newer);
        }
        Ok(content)
    }

    /// Replace all data of the database by those of a checked file, or change nothing. No server may
    /// use the database.
    pub async fn restore(&self, name: &str, content: &Content) -> Result<(), BackupError> {
        self.ready_for_restore().await?;
        let mut psql = self
            .connected("psql")
            .args(["-X", "-q", "-v", "ON_ERROR_STOP=1"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map_err(|e| BackupError::Tool(format!("psql: {e}")))?;
        let fed = self.feed(&mut psql, name, content).await;
        let complaint = complaint(&mut psql).await;
        let status = psql.wait().await?;
        // When psql stops in the middle, its own words explain it better than a broken pipe.
        if !status.success() {
            return Err(failed("psql", status, &complaint));
        }
        fed
    }

    /// Give psql one transaction. Without its last line, PostgreSQL forgets all of it.
    async fn feed(
        &self,
        psql: &mut Child,
        name: &str,
        content: &Content,
    ) -> Result<(), BackupError> {
        let silent = || BackupError::Tool("a PostgreSQL tool does not listen".to_string());
        let mut to_psql = psql.stdin.take().ok_or_else(silent)?;
        // As PostgreSQL itself sets this schema up.
        // Without the notices, which would hide an error behind the names of all tables.
        let begin = "BEGIN;\nSET LOCAL client_min_messages = warning;\n\
                     SET LOCAL lock_timeout = '10s';\nDROP SCHEMA IF EXISTS public CASCADE;\n\
                     CREATE SCHEMA public AUTHORIZATION pg_database_owner;\n\
                     GRANT USAGE ON SCHEMA public TO PUBLIC;\n";
        to_psql.write_all(begin.as_bytes()).await?;
        let mut reader = self
            .tool("pg_restore")
            .args(["--no-owner", "--no-privileges", "--file=-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| BackupError::Tool(format!("pg_restore: {e}")))?;
        let mut to_reader = reader.stdin.take().ok_or_else(silent)?;
        let mut script = reader.stdout.take().ok_or_else(silent)?;
        let mut file = tokio::fs::File::open(self.folder.join(name))
            .await?
            .take(content.dump_bytes);
        let (given, passed) = tokio::join!(
            async {
                let given = copy(&mut file, &mut to_reader).await;
                drop(to_reader);
                given
            },
            async {
                let passed = copy(&mut script, &mut to_psql).await;
                if passed.is_err() {
                    // Nobody reads its output any more: it would wait forever, and we with it.
                    let _ = reader.start_kill();
                }
                passed
            }
        );
        let complaint = complaint(&mut reader).await;
        let status = reader.wait().await?;
        passed?;
        if !status.success() {
            return Err(failed("pg_restore", status, &complaint));
        }
        given?;
        to_psql.write_all(b"\nCOMMIT;\n").await?;
        to_psql.shutdown().await?;
        Ok(())
    }

    /// No server uses the database, and it is empty or ours.
    pub async fn ready_for_restore(&self) -> Result<(), BackupError> {
        let lost = |e: sqlx::Error| BackupError::Database(e.to_string());
        let mut db = PgConnection::connect_with(&self.access.options())
            .await
            .map_err(lost)?;
        let others: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM pg_stat_activity WHERE datname = current_database() \
             AND application_name = 'steadyinvest' AND pid <> pg_backend_pid())",
        )
        .fetch_one(&mut db)
        .await
        .map_err(lost)?;
        let foreign: bool = sqlx::query_scalar(
            "SELECT to_regclass('public._sqlx_migrations') IS NULL AND EXISTS \
             (SELECT FROM pg_tables WHERE schemaname = 'public')",
        )
        .fetch_one(&mut db)
        .await
        .map_err(lost)?;
        db.close().await.map_err(lost)?;
        if others {
            return Err(BackupError::InUse);
        }
        if foreign {
            return Err(BackupError::Foreign);
        }
        Ok(())
    }

    /// The last migration of the database, if it has any.
    pub async fn present_structure(&self) -> Result<Option<i64>, StoreError> {
        let mut db = PgConnection::connect_with(&self.access.options()).await?;
        let structure = crate::structure(&mut db).await?;
        db.close().await?;
        Ok(structure)
    }
}

async fn copy(
    from: &mut (impl AsyncRead + Unpin),
    to: &mut (impl tokio::io::AsyncWrite + Unpin),
) -> std::io::Result<u64> {
    tokio::io::copy(from, to).await
}

fn read_content(path: &Path) -> Result<Content, BackupError> {
    let mut file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    let start = size.saturating_sub(LAST_LINE_MAX);
    file.seek(SeekFrom::Start(start))?;
    let mut end = Vec::new();
    file.read_to_end(&mut end)?;
    let mark = MARK.as_bytes();
    let found = end
        .windows(mark.len())
        .rposition(|w| w == mark)
        .ok_or(BackupError::Damaged)?;
    let dump_bytes = start + found as u64;
    let line = std::str::from_utf8(&end[found + mark.len()..])
        .ok()
        .and_then(|l| l.strip_suffix('\n'))
        .ok_or(BackupError::Damaged)?;
    let (facts, expected) = line.rsplit_once(" sha256=").ok_or(BackupError::Damaged)?;

    let mut hash = Sha256::new();
    file.seek(SeekFrom::Start(0))?;
    std::io::copy(&mut file.take(dump_bytes), &mut HashWriter(&mut hash))?;
    hash.update(facts.as_bytes());
    let actual: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if actual != expected {
        return Err(BackupError::Damaged);
    }
    let fact = |name: &str| {
        facts
            .split(' ')
            .find_map(|f| f.strip_prefix(name)?.strip_prefix('='))
            .ok_or(BackupError::Damaged)
    };
    Ok(Content {
        structure: fact("structure")?
            .parse()
            .map_err(|_| BackupError::Damaged)?,
        version: fact("version")?.to_string(),
        at: fact("at")?.parse().map_err(|_| BackupError::Damaged)?,
        dump_bytes,
    })
}

struct HashWriter<'a>(&'a mut Sha256);

impl std::io::Write for HashWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_names_are_read() {
        let at: Timestamp = "2027-03-14T02:00:03Z".parse().unwrap();
        let name = file_name(at, Kind::BeforeUpdate);
        assert_eq!(name, "steadyinvest-20270314-020003-before-update.backup");
        assert_eq!(read_name(&name), Some((at, Kind::BeforeUpdate)));
        for other in [
            "steadyinvest-20270314-020003-before-update.backup.partial",
            "steadyinvest-20270314-020003-other.backup",
            "steadyinvest-20271314-020003-nightly.backup",
            "../steadyinvest-20270314-020003-nightly.backup",
            "steadyinvest-é0270314-020003-nightly.backup",
            "notes.txt",
            "",
        ] {
            assert_eq!(read_name(other), None, "{other}");
        }
    }
}
