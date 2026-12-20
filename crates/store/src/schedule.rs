//! The update time and the time zone of the installation (E04-REQ-33 to 38).

use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff::civil::Time;
use jiff_sqlx::ToSqlx;
use uuid::Uuid;

/// The latest saved record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedSchedule {
    /// None: scheduling is off.
    pub time: Option<Time>,
    /// A name of the IANA database.
    pub zone: String,
    pub saved_at: Timestamp,
}

impl Store {
    /// The schedule that applies; none before an administrator saved one.
    pub async fn schedule(&self) -> Result<Option<SavedSchedule>, StoreError> {
        let row: Option<(Option<jiff_sqlx::Time>, String, jiff_sqlx::Timestamp)> = sqlx::query_as(
            "SELECT update_time, time_zone, saved_at FROM update_schedules \
             ORDER BY saved_at DESC, id DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(time, zone, saved_at)| SavedSchedule {
            time: time.map(|t| t.to_jiff()),
            zone,
            saved_at: saved_at.to_jiff(),
        }))
    }

    /// It applies from the next moment on.
    pub async fn save_schedule(
        &self,
        time: Option<Time>,
        zone: &str,
        author: Uuid,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO update_schedules (id, update_time, time_zone, author_id, saved_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(time.map(|t| t.to_sqlx()))
        .bind(zone)
        .bind(author)
        .bind(now.to_sqlx())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
