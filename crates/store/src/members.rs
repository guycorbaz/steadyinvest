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
    /// The author lost the right to do this since the command started.
    NotAllowed,
    /// An account has this name, perhaps a closed one.
    NameTaken,
}

/// Start a change by an administrator. Until it ends, no other one can take an administrator away.
/// `false`: the author is not an administrator any more.
pub(crate) async fn administrator_acts(
    db: &mut PgConnection,
    author: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(LOCK_ADMINISTRATORS)
        .execute(&mut *db)
        .await?;
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM members WHERE id = $1 \
         AND access_level = 'administrator' AND closed_at IS NULL)",
    )
    .bind(author)
    .fetch_one(db)
    .await
}

/// The open account `id` and whether it is the only administrator.
async fn open_member(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Option<(Member, bool)>, sqlx::Error> {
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

    /// Add an account with a temporary password. The name of a closed account stays taken: past
    /// records must name one person.
    pub async fn add_member(
        &self,
        new: &NewMember,
        author: Uuid,
        now: Timestamp,
    ) -> Result<Change, StoreError> {
        let mut tx = self.pool.begin().await?;
        if !administrator_acts(&mut tx, author).await? {
            return Ok(Change::NotAllowed);
        }
        if !insert_member(&mut tx, new, true, now).await? {
            return Ok(Change::NameTaken);
        }
        let event = Event {
            member: new.id,
            author: Some(author),
            kind: "created",
            access_level: Some(new.access_level),
        };
        insert_event(&mut tx, event, now).await?;
        tx.commit().await?;
        Ok(Change::Done)
    }

    pub async fn set_access_level(
        &self,
        id: Uuid,
        access_level: &'static str,
        author: Uuid,
        now: Timestamp,
    ) -> Result<Change, StoreError> {
        let mut tx = self.pool.begin().await?;
        if !administrator_acts(&mut tx, author).await? {
            return Ok(Change::NotAllowed);
        }
        let Some((member, last)) = open_member(&mut tx, id).await? else {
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
        if !administrator_acts(&mut tx, author).await? {
            return Ok(Change::NotAllowed);
        }
        match open_member(&mut tx, id).await? {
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
    /// forgotten. Without author, the command on the machine does it.
    pub async fn reset_password(
        &self,
        id: Uuid,
        password_hash: &str,
        author: Option<Uuid>,
        now: Timestamp,
    ) -> Result<Change, StoreError> {
        let mut tx = self.pool.begin().await?;
        if let Some(author) = author
            && !administrator_acts(&mut tx, author).await?
        {
            return Ok(Change::NotAllowed);
        }
        let name_key: Option<String> = sqlx::query_scalar(
            "UPDATE members SET password_hash = $2, password_temporary = true \
             WHERE id = $1 AND closed_at IS NULL RETURNING name_key",
        )
        .bind(id)
        .bind(password_hash)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(name_key) = name_key else {
            return Ok(Change::Unknown);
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
        Ok(Change::Done)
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
