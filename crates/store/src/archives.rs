//! The archiving of a study and its bringing back (E03-REQ-187 to 199). Both are records added to
//! the study, never a change of it (INV-4): the latest record says whether it is archived.
//!
//! Locks: an archiving takes the lock of the portfolio, then the lock of the security, so that no
//! buy makes the security held between its check and its record (E03-REQ-188); a buy that brings a
//! study back takes them in the same order. A bringing back by hand takes the lock of the security
//! only, as the edit lock does.

use crate::studies::{LockTime, locked_study, release_if_idle};
use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

/// The archiving in force of a study: who archived it, when, and why if they said (E03-REQ-194).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archiving {
    pub by: String,
    pub at: Timestamp,
    pub reason: Option<String>,
}

/// One archiving or bringing back, for the history of the study (E03-REQ-194).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEvent {
    pub id: Uuid,
    pub archived: bool,
    pub by: String,
    pub at: Timestamp,
    pub reason: Option<String>,
    /// A bringing back by the recording of this portfolio entry, by its number (E03-REQ-198).
    pub entry: Option<i32>,
}

/// What an archiving gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Archived {
    Done,
    UnknownStudy,
    /// Archived already: nothing is added.
    Already,
    /// The portfolio holds its security (E03-REQ-188).
    Held,
    /// A member holds the edit lock (E03-REQ-189): their name.
    Locked {
        by: String,
    },
}

/// What a bringing back gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BroughtBack {
    Done,
    UnknownStudy,
    /// Not archived: nothing is added.
    NotArchived,
}

/// The archiving in force of a study, if it is archived.
pub(crate) async fn archiving(
    db: &mut PgConnection,
    study: Uuid,
) -> Result<Option<Archiving>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT m.name, a.happened_at, a.reason FROM archived_studies a \
         JOIN members m ON m.id = a.member_id WHERE a.study_id = $1",
    )
    .bind(study)
    .fetch_optional(db)
    .await?;
    row.map(|r| {
        let at: jiff_sqlx::Timestamp = r.try_get("happened_at")?;
        Ok(Archiving {
            by: r.try_get("name")?,
            at: at.to_jiff(),
            reason: r.try_get("reason")?,
        })
    })
    .transpose()
}

/// Add an event, under the lock of the study's security. Its moment is never before the latest
/// event of the study: the moment is read before the locks, and the latest event decides whether
/// the study is archived, so the order of the writes is the order of the moments.
async fn add_event(
    db: &mut PgConnection,
    study: Uuid,
    archived: bool,
    member: Uuid,
    reason: Option<&str>,
    entry: Option<Uuid>,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO study_archive_events \
         (id, study_id, archived, member_id, happened_at, reason, entry_id) \
         SELECT $1, $2, $3, $4, greatest($5, (SELECT max(happened_at) + interval '1 microsecond' \
                FROM study_archive_events WHERE study_id = $2)), $6, $7",
    )
    .bind(Uuid::now_v7())
    .bind(study)
    .bind(archived)
    .bind(member)
    .bind(now.to_sqlx())
    .bind(reason)
    .bind(entry)
    .execute(db)
    .await?;
    Ok(())
}

/// The securities that the entries just recorded name, held now, whose study is archived, by
/// symbol: inside the transaction of a portfolio entry, those that the entries make held, since a
/// held security's study is never archived (E03-REQ-188). A reversal names the security of the
/// entry it reverses. Under the lock of the portfolio.
pub(crate) async fn held_and_archived(
    db: &mut PgConnection,
    entries: &[i32],
) -> Result<Vec<(Uuid, Uuid, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT t.id, s.id, s.symbol FROM held_securities h \
         JOIN securities s ON s.id = h.security_id \
         JOIN studies t ON t.security_id = s.id \
         JOIN archived_studies a ON a.study_id = t.id \
         WHERE s.id IN (SELECT coalesce(e.security_id, r.security_id) FROM portfolio_entries e \
                        LEFT JOIN portfolio_entries r ON r.id = e.reverses \
                        WHERE e.number = ANY($1)) \
         ORDER BY s.symbol",
    )
    .bind(entries)
    .fetch_all(db)
    .await
}

/// Bring back each study that the entries just recorded make held (E03-REQ-198), with the member
/// who recorded them and the latest of those entries of its security. Under the lock of the
/// portfolio, inside its transaction.
pub(crate) async fn bring_back_bought(
    db: &mut PgConnection,
    studies: &[(Uuid, Uuid, String)],
    entries: &[i32],
    member: Uuid,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    for (study, security, symbol) in studies {
        crate::securities::lock(db, symbol).await?;
        // Brought back by hand meanwhile: nothing to add.
        if archiving(db, *study).await?.is_none() {
            continue;
        }
        // The latest entry of the command that names the security; a reversal names none, so a
        // cancellation names the reversal itself.
        let entry: Option<Uuid> = sqlx::query_scalar(
            "SELECT e.id FROM portfolio_entries e \
             LEFT JOIN portfolio_entries r ON r.id = e.reverses \
             WHERE e.number = ANY($1) AND coalesce(e.security_id, r.security_id) = $2 \
             ORDER BY e.number DESC LIMIT 1",
        )
        .bind(entries)
        .bind(security)
        .fetch_optional(&mut *db)
        .await?;
        add_event(db, *study, false, member, None, entry, now).await?;
    }
    Ok(())
}

impl Store {
    /// The archiving in force of a study, if it is archived.
    pub async fn archiving(&self, study: Uuid) -> Result<Option<Archiving>, StoreError> {
        let mut db = self.pool.acquire().await?;
        Ok(archiving(&mut db, study).await?)
    }

    /// Archive a study (E03-REQ-187): refused while the portfolio holds its security
    /// (E03-REQ-188) or while a member holds its edit lock (E03-REQ-189).
    pub async fn archive_study(
        &self,
        study: Uuid,
        member: Uuid,
        reason: Option<&str>,
        at: LockTime,
    ) -> Result<Archived, StoreError> {
        let mut tx = self.pool.begin().await?;
        crate::portfolio::lock(&mut tx).await?;
        let Some(security) = locked_study(&mut tx, study).await? else {
            return Ok(Archived::UnknownStudy);
        };
        if archiving(&mut tx, study).await?.is_some() {
            return Ok(Archived::Already);
        }
        if let Some(open) = release_if_idle(&mut tx, study, at).await? {
            // An idle release found on the way is kept.
            tx.commit().await?;
            return Ok(Archived::Locked { by: open.name });
        }
        // From the entries and the splits in use now, under the lock of the portfolio: the view
        // may lag behind a split that came into use without a member. It is recorded again.
        crate::portfolio::note_held(&mut tx, &[security], at.now).await?;
        let held = crate::portfolio::held_now(&mut tx, security, at.now).await?;
        if held {
            tx.commit().await?;
            return Ok(Archived::Held);
        }
        add_event(&mut tx, study, true, member, reason, None, at.now).await?;
        tx.commit().await?;
        Ok(Archived::Done)
    }

    /// Bring an archived study back (E03-REQ-190): it is as it was before.
    pub async fn bring_back_study(
        &self,
        study: Uuid,
        member: Uuid,
        now: Timestamp,
    ) -> Result<BroughtBack, StoreError> {
        let mut tx = self.pool.begin().await?;
        if locked_study(&mut tx, study).await?.is_none() {
            return Ok(BroughtBack::UnknownStudy);
        }
        if archiving(&mut tx, study).await?.is_none() {
            return Ok(BroughtBack::NotArchived);
        }
        add_event(&mut tx, study, false, member, None, None, now).await?;
        tx.commit().await?;
        Ok(BroughtBack::Done)
    }

    /// Every archiving and bringing back of a study, oldest first (E03-REQ-194).
    pub async fn archive_events(&self, study: Uuid) -> Result<Vec<ArchiveEvent>, StoreError> {
        let rows = sqlx::query(
            "SELECT a.id, a.archived, m.name, a.happened_at, a.reason, e.number \
             FROM study_archive_events a JOIN members m ON m.id = a.member_id \
             LEFT JOIN portfolio_entries e ON e.id = a.entry_id \
             WHERE a.study_id = $1 ORDER BY a.happened_at, a.id",
        )
        .bind(study)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let at: jiff_sqlx::Timestamp = r.try_get("happened_at")?;
                Ok(ArchiveEvent {
                    id: r.try_get("id")?,
                    archived: r.try_get("archived")?,
                    by: r.try_get("name")?,
                    at: at.to_jiff(),
                    reason: r.try_get("reason")?,
                    entry: r.try_get("number")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }
}
