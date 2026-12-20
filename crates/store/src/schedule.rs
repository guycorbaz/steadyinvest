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
    /// When the time or the zone last changed: saving them again unchanged moves nothing.
    pub changed_at: Timestamp,
}

type Row = (
    Option<jiff_sqlx::Time>,
    String,
    jiff_sqlx::Timestamp,
    jiff_sqlx::Timestamp,
);

impl Store {
    /// The schedule that applies; none before an administrator saved one.
    pub async fn schedule(&self) -> Result<Option<SavedSchedule>, StoreError> {
        let row: Option<Row> = sqlx::query_as(
            "WITH saved AS ( \
               SELECT id, update_time, time_zone, saved_at, \
                 LAG(id) OVER w IS NULL \
                   OR LAG(update_time) OVER w IS DISTINCT FROM update_time \
                   OR LAG(time_zone) OVER w IS DISTINCT FROM time_zone AS changed \
               FROM update_schedules WINDOW w AS (ORDER BY saved_at, id)) \
             SELECT s.update_time, s.time_zone, s.saved_at, \
               (SELECT c.saved_at FROM saved c WHERE c.changed \
                ORDER BY c.saved_at DESC, c.id DESC LIMIT 1) \
             FROM saved s ORDER BY s.saved_at DESC, s.id DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(time, zone, saved_at, changed_at)| SavedSchedule {
            time: time.map(|t| t.to_jiff()),
            zone,
            saved_at: saved_at.to_jiff(),
            changed_at: changed_at.to_jiff(),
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
