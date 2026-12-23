//! Backups each night and on demand.

use crate::{Caller, Permission, Refusal, Services};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use std::path::PathBuf;
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::Duration;
use steadyinvest_store::{BackupFile, BackupRun, Backups, Kind, latest_structure};
use tokio::task::JoinHandle;

pub const NIGHTLY_KEPT: usize = 30;
/// The hour of the nightly backup in the installation's zone (E04-REQ-39): before the 06:00 that
/// the scheduled run suggests, and an hour that exists once on both nights the clock changes in
/// Europe (02:00 to 02:59 is skipped in spring and repeated in autumn). It was 02:00 UTC, three or
/// four in the morning in Switzerland.
const NIGHTLY_HOUR: i8 = 3;
/// The reason of a backup that the server's stop cut short. The page names it in its language.
pub const STOPPED: &str = "stopped with the server";
/// After a failed nightly backup.
const TRY_AGAIN: SignedDuration = SignedDuration::from_hours(1);

#[derive(Debug, Clone)]
pub struct BackupState {
    pub last: Option<BackupRun>,
    /// The latest first. The reason when the folder cannot be read.
    pub files: Result<Vec<BackupFile>, String>,
    /// A backup is being written, nightly or requested.
    pub running: bool,
}

/// A requested backup on its way: the file, or why there is none.
pub type StartedBackup = JoinHandle<Result<BackupFile, Refusal>>;

/// PURE: the latest moment at which a nightly backup was due, in the installation's zone, on the
/// helper of the scheduled run: the first moment at or after 03:00 of a day. A backup at or after
/// it serves the night, so a night without the server is made up for at the next start, and a
/// change of zone moves the due moment by at most a day: at worst one backup more, never a night
/// left out.
fn last_due(now: Timestamp, zone: &TimeZone) -> Option<Timestamp> {
    let at = jiff::civil::time(NIGHTLY_HOUR, 0, 0, 0);
    crate::days::last_arrival(at, zone, now).map(|(_, due)| due)
}

impl Services {
    fn backups(&self) -> Result<&Backups, Refusal> {
        self.backups
            .as_ref()
            .ok_or_else(|| Refusal::Internal("no backup folder".to_string()))
    }

    /// The moment of a run, cut to what the table keeps: the page finds its own run by it.
    fn run_moment(&self) -> Timestamp {
        let now = self.clock.now();
        Timestamp::from_microsecond(now.as_microsecond()).unwrap_or(now)
    }

    /// Write one backup and record the result, good or bad.
    async fn run_backup(&self, kind: Kind, at: Timestamp) -> Result<BackupFile, Refusal> {
        let backups = self.backups()?;
        let code = kind.code().to_string();
        *self.current_run() = Some(BackupRun {
            kind: code.clone(),
            at,
            result: Err(STOPPED.to_string()),
        });
        let written = backups.write(kind, latest_structure(), at).await;
        // Its result is known: a stop from here on does not call it stopped.
        *self.current_run() = None;
        let result = match &written {
            Ok(file) => Ok(file.name.clone()),
            Err(e) => Err(e.to_string()),
        };
        let run = BackupRun {
            kind: code,
            at,
            result,
        };
        self.record_run(&run).await;
        Ok(written?)
    }

    async fn record_run(&self, run: &BackupRun) {
        *self.last_run() = Some(run.clone());
        // A full database refuses the record, but the file is there.
        if let Err(e) = self.store.add_backup_run(run).await {
            tracing::error!(error = %e, "the result of the backup is not recorded");
        }
    }

    fn last_run(&self) -> MutexGuard<'_, Option<BackupRun>> {
        self.last_run.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn current_run(&self) -> MutexGuard<'_, Option<BackupRun>> {
        self.current_run
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// When the server stops: let a backup under way end, at most `wait`. One that does not is
    /// recorded as stopped with the server, so that the page does not show an older result as the
    /// last. `false` in that case. No backup starts afterwards.
    pub async fn end_backups(&self, wait: Duration) -> bool {
        match tokio::time::timeout(wait, self.one_backup.acquire()).await {
            Ok(Ok(one)) => {
                one.forget();
                // A backup whose task was dropped (a stop during the start) is recorded stopped.
                let dropped = self.current_run().take();
                if let Some(run) = dropped {
                    tracing::warn!(kind = run.kind, "a backup is stopped with the server");
                    self.record_run(&run).await;
                }
                true
            }
            _ => {
                let stopped = self.current_run().take();
                if let Some(run) = stopped {
                    tracing::warn!(kind = run.kind, "a backup is stopped with the server");
                    self.record_run(&run).await;
                }
                false
            }
        }
    }

    /// The last run of this kind, or of any: from the table, from this server's memory or, after a
    /// restart that followed a lost record, from the files.
    async fn find_last_run(
        &self,
        kind: Option<Kind>,
        files: &[BackupFile],
    ) -> Result<Option<BackupRun>, Refusal> {
        let now = self.clock.now();
        let wanted = |code: &str| kind.is_none_or(|k| k.code() == code);
        let recorded = self
            .store
            .last_backup_run(kind.map(Kind::code), now)
            .await?;
        let remembered = self.last_run().clone().filter(|r| wanted(&r.kind));
        // A file that a run names speaks through that run: its name may bear a later second.
        let named = |f: &BackupFile| {
            [&recorded, &remembered]
                .into_iter()
                .flatten()
                .any(|r| r.result.as_ref() == Ok(&f.name))
        };
        let file = files
            .iter()
            .find(|f| wanted(f.kind.code()) && f.at <= now)
            .filter(|f| !named(f));
        let found = file.map(|f| BackupRun {
            kind: f.kind.code().to_string(),
            at: f.at,
            result: Ok(f.name.clone()),
        });
        let all = [found, recorded, remembered].into_iter().flatten();
        Ok(all.filter(|r| r.at <= now).max_by_key(|r| r.at))
    }

    /// Record the backup that was written before an update, once the database can hold it.
    pub async fn record_backup_before_update(&self, file: &BackupFile) -> Result<(), Refusal> {
        let run = BackupRun {
            kind: file.kind.code().to_string(),
            at: file.at,
            result: Ok(file.name.clone()),
        };
        Ok(self.store.add_backup_run(&run).await?)
    }

    /// E01-REQ-42 — at the start, once the migrations are done: read the validations made under an
    /// earlier method again under the current one. When some wait and this start wrote no backup
    /// before an update (`backed_up`), one of that kind is written and recorded first; without it,
    /// nothing is read again, and the next start tries again.
    pub async fn reread_validations_at_start(
        &self,
        backed_up: bool,
    ) -> Result<crate::Rereadings, Refusal> {
        if !backed_up && self.validations_wait_rereading().await? {
            let _one = self
                .one_backup
                .acquire()
                .await
                .map_err(|e| Refusal::Internal(e.to_string()))?;
            let file = self
                .run_backup(Kind::BeforeUpdate, self.run_moment())
                .await?;
            tracing::info!(
                file = file.name,
                "backup written before reading validations again"
            );
        }
        self.reread_validations().await
    }

    /// Write the nightly backup if it is due: also in the morning, after a night without the server.
    /// To be asked for every minute or so.
    pub async fn nightly_backup(&self) -> Result<Option<BackupFile>, Refusal> {
        let now = self.clock.now();
        let files = self.backups()?.list().await.unwrap_or_default();
        let last = self.find_last_run(Some(Kind::Nightly), &files).await?;
        let zone = self.days().await?.zone;
        let wait = last.is_some_and(|run| {
            let done = last_due(now, &zone).is_none_or(|due| run.at >= due);
            match run.result {
                Ok(_) => done,
                // It did not fail: the next server writes it at once.
                Err(reason) if reason == STOPPED => false,
                Err(_) => now.duration_since(run.at) < TRY_AGAIN,
            }
        });
        if wait || self.needs_setup().await? {
            return Ok(None);
        }
        let _one = self
            .one_backup
            .acquire()
            .await
            .map_err(|e| Refusal::Internal(e.to_string()))?;
        let file = self.run_backup(Kind::Nightly, self.run_moment()).await?;
        // The new one is safe: the oldest may go.
        self.backups()?.trim(&file, NIGHTLY_KEPT).await?;
        Ok(Some(file))
    }

    pub async fn backup_state(&self, caller: &Caller) -> Result<BackupState, Refusal> {
        caller.allowed(Permission::ManageBackups)?;
        // Before the last run: a run records itself before it ends, so "not running" read first
        // means its record is there to read.
        let running = self.one_backup.available_permits() == 0;
        let files = self.backups()?.list().await.map_err(|e| e.to_string());
        let known = files.as_deref().unwrap_or_default();
        Ok(BackupState {
            last: self.find_last_run(None, known).await?,
            files,
            running,
        })
    }

    /// Start a backup and give its moment at once, before `pg_dump` has done anything: a large
    /// database may take longer than a request may wait. The run ends with its record, which
    /// `backup_state` shows under that moment. The file stays until someone removes it on the
    /// machine.
    pub fn start_backup(&self, caller: &Caller) -> Result<(Timestamp, StartedBackup), Refusal> {
        caller.allowed(Permission::ManageBackups)?;
        self.backups()?;
        let one = Arc::clone(&self.one_backup)
            .try_acquire_owned()
            .map_err(|_| Refusal::BackupRunning)?;
        let at = self.run_moment();
        // On its own: it goes on when the administrator closes the page.
        let services = self.clone();
        let work = tokio::spawn(async move {
            let written = services.run_backup(Kind::Requested, at).await;
            // Only once the result is recorded: `running` then turns false.
            drop(one);
            written
        });
        Ok((at, work))
    }

    /// Write a backup now and wait for it.
    pub async fn request_backup(&self, caller: &Caller) -> Result<BackupFile, Refusal> {
        let (_, work) = self.start_backup(caller)?;
        work.await.map_err(|e| Refusal::Internal(e.to_string()))?
    }

    /// The path of a listed backup, to download it.
    pub async fn backup_path(&self, caller: &Caller, name: &str) -> Result<PathBuf, Refusal> {
        caller.allowed(Permission::ManageBackups)?;
        let backups = self.backups()?;
        let listed = backups.list().await?.into_iter().any(|f| f.name == name);
        listed
            .then(|| backups.folder.join(name))
            .ok_or(Refusal::UnknownBackup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(name: &str) -> TimeZone {
        TimeZone::get(name).unwrap()
    }

    /// E04-REQ-39 — 03:00 in the installation's zone, in winter, in summer and on both nights the
    /// clock changes; a leap day; another zone.
    #[test]
    fn a_backup_is_due_at_three_every_night_in_the_zone() {
        let zurich = zone("Europe/Zurich");
        for (now, due) in [
            // Winter: 03:00 is 02:00 UTC.
            ("2027-01-15T01:59:59Z", "2027-01-14T02:00:00Z"),
            ("2027-01-15T02:00:00Z", "2027-01-15T02:00:00Z"),
            ("2027-01-15T23:30:00Z", "2027-01-15T02:00:00Z"),
            // Summer: 01:00 UTC.
            ("2027-07-15T01:00:00Z", "2027-07-15T01:00:00Z"),
            // 28 March 2027: 02:00 to 02:59 is skipped, 03:00 summer time comes once.
            ("2027-03-28T01:00:00Z", "2027-03-28T01:00:00Z"),
            ("2027-03-28T00:59:59Z", "2027-03-27T02:00:00Z"),
            // 31 October 2027: 02:00 to 02:59 is repeated, 03:00 winter time comes once.
            ("2027-10-31T01:59:59Z", "2027-10-30T01:00:00Z"),
            ("2027-10-31T02:00:00Z", "2027-10-31T02:00:00Z"),
            ("2028-03-01T00:30:00Z", "2028-02-29T02:00:00Z"),
        ] {
            let found = last_due(now.parse().unwrap(), &zurich).unwrap();
            assert_eq!(found, due.parse::<Timestamp>().unwrap(), "{now}");
        }
        let york = zone("America/New_York");
        let found = last_due("2027-01-15T07:59:59Z".parse().unwrap(), &york).unwrap();
        assert_eq!(found, "2027-01-14T08:00:00Z".parse::<Timestamp>().unwrap());
    }

    /// A change of zone moves the due moment by at most a day: a backup made under the old zone
    /// serves the night or the next one is due within a day, never two nights later.
    #[test]
    fn a_change_of_zone_leaves_no_night_out() {
        let (zurich, york) = (zone("Europe/Zurich"), zone("America/New_York"));
        let start: Timestamp = "2027-01-15T02:00:00Z".parse().unwrap();
        for minutes in (0..72 * 60).step_by(17) {
            let backup = start + jiff::SignedDuration::from_mins(minutes);
            for (old, new) in [(&zurich, &york), (&york, &zurich)] {
                // The backup served the night of the old zone at that moment.
                assert!(last_due(backup, old).is_some_and(|due| due <= backup));
                // Under the new zone, the next backup is due within a day and an hour of it.
                let mut later = backup;
                while last_due(later, new).is_some_and(|due| due <= backup) {
                    later += jiff::SignedDuration::from_mins(10);
                }
                assert!(
                    later - backup <= jiff::SignedDuration::from_hours(25),
                    "{backup}"
                );
            }
        }
    }
}
