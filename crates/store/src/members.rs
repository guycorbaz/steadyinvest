//! What an administrator does to accounts. Each change adds a record to their history.

use crate::accounts::{Event, insert_event, insert_member, member};
use crate::{Member, NewMember, Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

const LOCK_ADMINISTRATORS: i64 = 7_305_814;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Done,
    /// No open account has this identifier.
    Unknown,
    /// Nobody could manage the installation any more.
    LastAdministrator,
}

/// The open account `id` and whether it is the only administrator. Until the transaction ends, no
/// other one can take an administrator away.
async fn lock_member(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Option<(Member, bool)>, sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(LOCK_ADMINISTRATORS)
        .execute(&mut *db)
        .await?;
    let row = sqlx::query(
        "SELECT *, access_level = 'administrator' AND NOT EXISTS (SELECT FROM members o \
         WHERE o.id <> m.id AND o.access_level = 'administrator' AND o.closed_at IS NULL) AS last \
         FROM members m WHERE id = $1 AND closed_at IS NULL",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    row.map(|r| Ok((member(&r)?, r.try_get("last")?)))
        .transpose()
}

async fn end_sessions(db: &mut PgConnection, member: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE member_id = $1")
        .bind(member)
        .execute(db)
        .await?;
    Ok(())
}

impl Store {
    /// Every account, the closed ones last, with the moment they were closed.
    pub async fn members(&self) -> Result<Vec<(Member, Option<Timestamp>)>, StoreError> {
        let rows = sqlx::query("SELECT * FROM members ORDER BY closed_at IS NOT NULL, name_key")
            .fetch_all(&self.pool)
            .await?;
        rows.iter()
            .map(|r| {
                let closed: Option<jiff_sqlx::Timestamp> = r.try_get("closed_at")?;
                Ok((member(r)?, closed.map(|t| t.to_jiff())))
            })
            .collect()
    }

    /// Add an account with a temporary password. `false` when the name is taken, even by a closed
    /// account: past records must name one person.
    pub async fn add_member(
        &self,
        new: &NewMember,
        author: Uuid,
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        let mut tx = self.pool.begin().await?;
        if !insert_member(&mut tx, new, true, now).await? {
            return Ok(false);
        }
        let event = Event {
            member: new.id,
            author: Some(author),
            kind: "created",
            access_level: Some(new.access_level),
        };
        insert_event(&mut tx, event, now).await?;
        tx.commit().await?;
        Ok(true)
    }

    pub async fn set_access_level(
        &self,
        id: Uuid,
        access_level: &'static str,
        author: Uuid,
        now: Timestamp,
    ) -> Result<Change, StoreError> {
        let mut tx = self.pool.begin().await?;
        let Some((member, last)) = lock_member(&mut tx, id).await? else {
            return Ok(Change::Unknown);
        };
        if member.access_level == access_level {
            return Ok(Change::Done);
        }
        if last {
            return Ok(Change::LastAdministrator);
        }
        sqlx::query("UPDATE members SET access_level = $2 WHERE id = $1")
            .bind(id)
            .bind(access_level)
            .execute(&mut *tx)
            .await?;
        let event = Event {
            member: id,
            author: Some(author),
            kind: "access_level",
            access_level: Some(access_level),
        };
        insert_event(&mut tx, event, now).await?;
        tx.commit().await?;
        Ok(Change::Done)
    }

    /// Close an account and end its sessions.
    pub async fn close_member(
        &self,
        id: Uuid,
        author: Uuid,
        now: Timestamp,
    ) -> Result<Change, StoreError> {
        let mut tx = self.pool.begin().await?;
        match lock_member(&mut tx, id).await? {
            None => return Ok(Change::Unknown),
            Some((_, true)) => return Ok(Change::LastAdministrator),
            Some(_) => {}
        }
        sqlx::query("UPDATE members SET closed_at = $2 WHERE id = $1")
            .bind(id)
            .bind(now.to_sqlx())
            .execute(&mut *tx)
            .await?;
        end_sessions(&mut tx, id).await?;
        let event = Event {
            member: id,
            author: Some(author),
            kind: "closed",
            access_level: None,
        };
        insert_event(&mut tx, event, now).await?;
        tx.commit().await?;
        Ok(Change::Done)
    }

    /// Give an open account a temporary password. Its sessions end, and earlier failed attempts are
    /// forgotten. `false` when there is no such account.
    pub async fn reset_password(
        &self,
        id: Uuid,
        password_hash: &str,
        author: Option<Uuid>,
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        let mut tx = self.pool.begin().await?;
        let name_key: Option<String> = sqlx::query_scalar(
            "UPDATE members SET password_hash = $2, password_temporary = true \
             WHERE id = $1 AND closed_at IS NULL RETURNING name_key",
        )
        .bind(id)
        .bind(password_hash)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(name_key) = name_key else {
            return Ok(false);
        };
        end_sessions(&mut tx, id).await?;
        sqlx::query("DELETE FROM sign_in_failures WHERE name_key = $1")
            .bind(name_key)
            .execute(&mut *tx)
            .await?;
        let event = Event {
            member: id,
            author,
            kind: "password_reset",
            access_level: None,
        };
        insert_event(&mut tx, event, now).await?;
        tx.commit().await?;
        Ok(true)
    }

    /// The key of the member's name and their password hash, while the account is open.
    pub async fn own_password(&self, id: Uuid) -> Result<Option<(String, String)>, StoreError> {
        Ok(sqlx::query_as(
            "SELECT name_key, password_hash FROM members WHERE id = $1 AND closed_at IS NULL",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }

    /// Replace the password that `old_hash` belongs to, and end the member's other sessions.
    /// `false` when the password changed or the account closed in the meantime.
    pub async fn change_password(
        &self,
        id: Uuid,
        old_hash: &str,
        new_hash: &str,
        kept_token: &[u8],
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        let mut tx = self.pool.begin().await?;
        let name_key: Option<String> = sqlx::query_scalar(
            "UPDATE members SET password_hash = $3, password_temporary = false \
             WHERE id = $1 AND password_hash = $2 AND closed_at IS NULL RETURNING name_key",
        )
        .bind(id)
        .bind(old_hash)
        .bind(new_hash)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(name_key) = name_key else {
            return Ok(false);
        };
        sqlx::query("DELETE FROM sessions WHERE member_id = $1 AND token_hash <> $2")
            .bind(id)
            .bind(kept_token)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM sign_in_failures WHERE name_key = $1")
            .bind(name_key)
            .execute(&mut *tx)
            .await?;
        let event = Event {
            member: id,
            author: Some(id),
            kind: "password_changed",
            access_level: None,
        };
        insert_event(&mut tx, event, now).await?;
        tx.commit().await?;
        Ok(true)
    }
}
