//! The result of each backup, as the administrator sees it.

use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupRun {
    pub kind: String,
    pub at: Timestamp,
    /// The name of the file, or the reason why there is none.
    pub result: Result<String, String>,
}

impl Store {
    pub async fn add_backup_run(&self, run: &BackupRun) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO backup_runs (id, kind, run_at, file, reason) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(&run.kind)
        .bind(run.at.to_sqlx())
        .bind(run.result.as_ref().ok())
        .bind(run.result.as_ref().err())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The last backup of this kind, or of any kind, up to now: a run of a wrong clock in the future
    /// would hide all others.
    pub async fn last_backup_run(
        &self,
        kind: Option<&str>,
        now: Timestamp,
    ) -> Result<Option<BackupRun>, StoreError> {
        let row = sqlx::query(
            "SELECT kind, run_at, file, reason FROM backup_runs \
             WHERE ($1::text IS NULL OR kind = $1) AND run_at <= $2 ORDER BY run_at DESC, id DESC LIMIT 1",
        )
        .bind(kind)
        .bind(now.to_sqlx())
        .fetch_optional(&self.pool)
        .await?;
        Ok(row
            .map(|r| {
                let at: jiff_sqlx::Timestamp = r.try_get("run_at")?;
                let file: Option<String> = r.try_get("file")?;
                let reason: Option<String> = r.try_get("reason")?;
                Ok::<_, sqlx::Error>(BackupRun {
                    kind: r.try_get("kind")?,
                    at: at.to_jiff(),
                    result: file.ok_or(reason.unwrap_or_default()),
                })
            })
            .transpose()?)
    }
}
