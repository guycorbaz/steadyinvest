//! The complete deletion of a study (E03-REQ-205 to 216, owner decisions of 2026-12-23), and the
//! log of the deletions.
//!
//! Locks: a deletion takes the lock of the portfolio, then the lock of the security, the order of
//! every path, so that no buy makes the security held between its check and the deletion
//! (E03-REQ-207), and no entry of the study lands between the check of the edit hand and the
//! deletion (E03-REQ-208). The application role holds no DELETE right on the tables of a study: the
//! function `delete_study` of migration 0031 removes the study and writes the line of the log.

use crate::studies::{LockTime, locked_study, release_if_idle};
use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::Row;
use uuid::Uuid;

/// Who asks for a deletion, as the services found them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deleter {
    pub member: Uuid,
    /// An administrator deletes any study; another member only one that they created and that
    /// nobody ever validated (E03-REQ-206).
    pub administrator: bool,
}

/// What a deletion gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deleted {
    /// Deleted; the symbol of its security.
    Done(String),
    UnknownStudy,
    /// Validated once, or created by another member, and the caller is no administrator.
    NotAllowed,
    /// The symbol typed is not the study's (E03-REQ-209): the study's.
    WrongSymbol(String),
    /// Another member holds the edit hand (E03-REQ-208): their name.
    Locked {
        by: String,
    },
    /// The portfolio holds its security now (E03-REQ-207).
    Held,
}

/// One line of the log of the deletions (E03-REQ-211).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletionLine {
    pub id: Uuid,
    pub symbol: String,
    pub by: String,
    pub at: Timestamp,
    pub reason: String,
}

/// Whether a study may be deleted by this member: always by an administrator; else only one that
/// they created and that was never validated (E03-REQ-206).
pub fn may_delete(deleter: Deleter, created_by: Uuid, ever_validated: bool) -> bool {
    deleter.administrator || (created_by == deleter.member && !ever_validated)
}

/// A refusal of the function `delete_study`, by its SQLSTATE (migration 0031): the database
/// checks again who may, the edit hand and a held security. Any other error stays one.
fn refused(error: sqlx::Error) -> Result<Deleted, sqlx::Error> {
    let sqlx::Error::Database(db) = &error else {
        return Err(error);
    };
    match db.code().as_deref() {
        Some("SD001") => Ok(Deleted::NotAllowed),
        Some("SD002") => Ok(Deleted::Locked {
            by: db
                .try_downcast_ref::<sqlx::postgres::PgDatabaseError>()
                .and_then(|pg| pg.detail())
                .unwrap_or_default()
                .to_string(),
        }),
        Some("SD003") => Ok(Deleted::Held),
        _ => Err(error),
    }
}

impl Store {
    /// Delete a study and everything that names it, with the line of the log (E03-REQ-205), after
    /// the checks of E03-REQ-206 to 209. `typed` is the symbol the member typed again; `reason`
    /// is checked by the services.
    pub async fn delete_study(
        &self,
        study: Uuid,
        deleter: Deleter,
        typed: &str,
        reason: &str,
        at: LockTime,
    ) -> Result<Deleted, StoreError> {
        let mut tx = self.pool.begin().await?;
        crate::portfolio::lock(&mut tx).await?;
        let Some(security) = locked_study(&mut tx, study).await? else {
            return Ok(Deleted::UnknownStudy);
        };
        // Read under the lock of the security, as every validation is written.
        let row = sqlx::query(
            "SELECT t.created_by, s.symbol, EXISTS (SELECT FROM study_validations v \
               JOIN study_revisions r ON r.id = v.revision_id WHERE r.study_id = t.id) AS validated \
             FROM studies t JOIN securities s ON s.id = t.security_id WHERE t.id = $1",
        )
        .bind(study)
        .fetch_one(&mut *tx)
        .await?;
        let symbol: String = row.try_get("symbol")?;
        if !may_delete(
            deleter,
            row.try_get("created_by")?,
            row.try_get("validated")?,
        ) {
            return Ok(Deleted::NotAllowed);
        }
        if !typed.trim().eq_ignore_ascii_case(&symbol) {
            return Ok(Deleted::WrongSymbol(symbol));
        }
        if let Some(open) = release_if_idle(&mut tx, study, at).await?
            && open.member != deleter.member
        {
            // An idle release found on the way is kept.
            tx.commit().await?;
            return Ok(Deleted::Locked { by: open.name });
        }
        // From the entries and the splits in use now, under the lock of the portfolio, as an
        // archiving reads it: the view may lag behind a split that came into use without a member.
        crate::portfolio::note_held(&mut tx, &[security], at.now).await?;
        if crate::portfolio::held_now(&mut tx, security, at.now).await? {
            tx.commit().await?;
            return Ok(Deleted::Held);
        }
        let deleted = sqlx::query_scalar("SELECT delete_study($1, $2, $3, $4, $5)")
            .bind(study)
            .bind(Uuid::now_v7())
            .bind(deleter.member)
            .bind(reason)
            .bind(at.now.to_sqlx())
            .fetch_one(&mut *tx)
            .await;
        match deleted {
            Ok(true) => {}
            Ok(false) => return Ok(Deleted::UnknownStudy),
            Err(e) => return Ok(refused(e)?),
        }
        tx.commit().await?;
        Ok(Deleted::Done(symbol))
    }

    /// The log of the deletions, newest first (E03-REQ-211).
    pub async fn deletions(&self) -> Result<Vec<DeletionLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT d.id, d.symbol, m.name, d.deleted_at, d.reason FROM study_deletions d \
             JOIN members m ON m.id = d.member_id ORDER BY d.deleted_at DESC, d.id DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let at: jiff_sqlx::Timestamp = r.try_get("deleted_at")?;
                Ok(DeletionLine {
                    id: r.try_get("id")?,
                    symbol: r.try_get("symbol")?,
                    by: r.try_get("name")?,
                    at: at.to_jiff(),
                    reason: r.try_get("reason")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_administrator_deletes_any_study_a_member_only_their_draft() {
        let (anna, ben) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let admin = Deleter {
            member: anna,
            administrator: true,
        };
        let member = Deleter {
            member: ben,
            administrator: false,
        };
        assert!(may_delete(admin, ben, true));
        assert!(may_delete(admin, anna, false));
        assert!(may_delete(member, ben, false));
        assert!(!may_delete(member, ben, true));
        assert!(!may_delete(member, anna, false));
    }
}
