//! The validations read again under the current method (E01-REQ-36 to 45, owner decision Q-C of
//! 2026-12-23). A validation is never changed (INV-4): the verdict of the method it is read under is
//! a record of its own, added once per validation and method, and a member's confirmation of a
//! moved range another one.

use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::{PgConnection, Row};
use std::collections::HashMap;
use uuid::Uuid;

/// A validation read again under a later method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rereading {
    pub id: Uuid,
    /// The method it was read under (`ssg-1.8.0`).
    pub method_version: String,
    /// The verdict under that method, as JSON, on the shares of the validation.
    pub verdict: String,
    /// The forecast range moved (E01-REQ-40).
    pub range_moved: bool,
    pub at: Timestamp,
    /// The member who confirmed the moved range, and when (E01-REQ-41).
    pub confirmed: Option<(String, Timestamp)>,
}

/// The latest validation of a study, made under another method than the current one and not read
/// again under it yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToReread {
    pub study: Uuid,
    /// The number of the validation's revision.
    pub number: i32,
    pub revision: Uuid,
    /// The method version its verdict names, if any.
    pub method_version: Option<String>,
}

/// A rereading to record.
#[derive(Debug, Clone)]
pub struct NewRereading<'a> {
    pub revision: Uuid,
    pub method_version: &'a str,
    /// `None` with `skipped`: an attempt that gave no verdict.
    pub verdict: Option<&'a str>,
    pub range_moved: bool,
    /// Why it was skipped: `no_full_verdict` or `unreadable`.
    pub skipped: Option<&'a str>,
    pub at: Timestamp,
}

/// A rereading as the history of its study reads it (E01-REQ-38).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RereadingLine {
    pub id: Uuid,
    /// The number of the validation read again.
    pub number: i32,
    pub method_version: String,
    pub range_moved: bool,
    /// Not read under that method, and why (E01-REQ-42): the kept verdict stays in force.
    pub skipped: Option<String>,
    pub at: Timestamp,
    pub confirmed: Option<(String, Timestamp)>,
}

/// The latest rereading of each of these validations, up to `then` (all of them with `None`): an
/// earlier revision reads the validation as it was in force then.
pub(crate) async fn rereadings_of(
    db: &mut PgConnection,
    revisions: &[Uuid],
    then: Option<Timestamp>,
) -> Result<HashMap<Uuid, Rereading>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT DISTINCT ON (g.revision_id) g.revision_id, g.id, g.method_version, \
         g.verdict::text AS verdict, g.range_moved, g.migrated_at, m.name, c.confirmed_at \
         FROM validation_migrations g \
         LEFT JOIN validation_migration_confirmations c ON c.migration_id = g.id \
           AND ($2::timestamptz IS NULL OR c.confirmed_at <= $2) \
         LEFT JOIN members m ON m.id = c.member_id \
         WHERE g.revision_id = ANY($1) AND ($2::timestamptz IS NULL OR g.migrated_at <= $2) \
         AND g.verdict IS NOT NULL \
         ORDER BY g.revision_id, g.migrated_at DESC, g.id DESC",
    )
    .bind(revisions)
    .bind(then.map(|t| t.to_sqlx()))
    .fetch_all(db)
    .await?;
    rows.iter()
        .map(|r| {
            let at: jiff_sqlx::Timestamp = r.try_get("migrated_at")?;
            let confirmed_at: Option<jiff_sqlx::Timestamp> = r.try_get("confirmed_at")?;
            let by: Option<String> = r.try_get("name")?;
            Ok((
                r.try_get("revision_id")?,
                Rereading {
                    id: r.try_get("id")?,
                    method_version: r.try_get("method_version")?,
                    verdict: r.try_get("verdict")?,
                    range_moved: r.try_get("range_moved")?,
                    at: at.to_jiff(),
                    confirmed: by.zip(confirmed_at.map(|t| t.to_jiff())),
                },
            ))
        })
        .collect()
}

impl Store {
    /// The latest validation of each study that was made under another method than
    /// `method_version` and that was not read again under it (E01-REQ-36, 42): archived studies
    /// included. A study validated under `method_version` needs nothing.
    pub async fn validations_to_reread(
        &self,
        method_version: &str,
    ) -> Result<Vec<ToReread>, StoreError> {
        let rows = sqlx::query(
            "SELECT l.study_id, l.number, l.revision_id, l.version FROM (\
               SELECT DISTINCT ON (r.study_id) r.study_id, r.number, r.id AS revision_id, \
               v.verdict->>'method_version' AS version \
               FROM study_revisions r JOIN study_validations v ON v.revision_id = r.id \
               ORDER BY r.study_id, r.number DESC) l \
             WHERE l.version IS DISTINCT FROM $1 AND NOT EXISTS (SELECT FROM \
               validation_migrations g WHERE g.revision_id = l.revision_id \
               AND g.method_version = $1) \
             ORDER BY l.study_id",
        )
        .bind(method_version)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(ToReread {
                    study: r.try_get("study_id")?,
                    number: r.try_get("number")?,
                    revision: r.try_get("revision_id")?,
                    method_version: r.try_get("version")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// Record a rereading. `false` when this validation was read under that method already: a
    /// second start, or two at once, record it once (E01-REQ-42).
    pub async fn add_rereading(&self, new: &NewRereading<'_>) -> Result<bool, StoreError> {
        let done = sqlx::query(
            "INSERT INTO validation_migrations \
             (id, revision_id, method_version, verdict, range_moved, skipped, migrated_at) \
             VALUES ($1, $2, $3, $4::jsonb, $5, $6, $7) \
             ON CONFLICT (revision_id, method_version) DO NOTHING",
        )
        .bind(Uuid::new_v4())
        .bind(new.revision)
        .bind(new.method_version)
        .bind(new.verdict)
        .bind(new.range_moved)
        .bind(new.skipped)
        .bind(new.at.to_sqlx())
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    /// A member confirms a rereading (E01-REQ-41). `false` when it was confirmed already.
    pub async fn confirm_rereading(
        &self,
        rereading: Uuid,
        member: Uuid,
        at: Timestamp,
    ) -> Result<bool, StoreError> {
        let done = sqlx::query(
            "INSERT INTO validation_migration_confirmations (migration_id, member_id, confirmed_at) \
             VALUES ($1, $2, $3) ON CONFLICT (migration_id) DO NOTHING",
        )
        .bind(rereading)
        .bind(member)
        .bind(at.to_sqlx())
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    /// Every rereading of the validations of a study, oldest first (E01-REQ-38).
    pub async fn rereadings(&self, study: Uuid) -> Result<Vec<RereadingLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT g.id, r.number, g.method_version, g.range_moved, g.skipped, g.migrated_at, m.name, \
             c.confirmed_at FROM validation_migrations g \
             JOIN study_revisions r ON r.id = g.revision_id \
             LEFT JOIN validation_migration_confirmations c ON c.migration_id = g.id \
             LEFT JOIN members m ON m.id = c.member_id \
             WHERE r.study_id = $1 ORDER BY g.migrated_at, g.id",
        )
        .bind(study)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let at: jiff_sqlx::Timestamp = r.try_get("migrated_at")?;
                let confirmed_at: Option<jiff_sqlx::Timestamp> = r.try_get("confirmed_at")?;
                let by: Option<String> = r.try_get("name")?;
                Ok(RereadingLine {
                    id: r.try_get("id")?,
                    number: r.try_get("number")?,
                    method_version: r.try_get("method_version")?,
                    range_moved: r.try_get("range_moved")?,
                    skipped: r.try_get("skipped")?,
                    at: at.to_jiff(),
                    confirmed: by.zip(confirmed_at.map(|t| t.to_jiff())),
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }
}
