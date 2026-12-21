//! Members, their sessions and the history of accounts.

use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::postgres::PgRow;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

/// Keys of the PostgreSQL advisory locks of this module.
const LOCK_FIRST_MEMBER: i64 = 7_305_812;
const LOCK_SIGN_IN: i32 = 7_305_813;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub id: Uuid,
    pub name: String,
    pub access_level: String,
    pub language: String,
    pub password_temporary: bool,
    /// `apostrophe`, `comma` or `space`.
    pub number_format: String,
    /// `one` or `separate` (story 3.11, E03-REQ-147).
    pub chart_axes: String,
}

pub struct NewMember {
    pub id: Uuid,
    pub name: String,
    pub name_key: String,
    pub password_hash: String,
    pub access_level: &'static str,
    pub language: &'static str,
}

pub(crate) fn member(row: &PgRow) -> Result<Member, sqlx::Error> {
    Ok(Member {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        access_level: row.try_get("access_level")?,
        language: row.try_get("language")?,
        password_temporary: row.try_get("password_temporary")?,
        number_format: row.try_get("number_format")?,
        chart_axes: row.try_get("chart_axes")?,
    })
}

/// `false` when the name is taken.
pub(crate) async fn insert_member(
    db: &mut PgConnection,
    new: &NewMember,
    password_temporary: bool,
    now: Timestamp,
) -> Result<bool, sqlx::Error> {
    let added = sqlx::query(
        "INSERT INTO members (id, name, name_key, password_hash, access_level, language, \
         created_at, password_temporary) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT (name_key) DO NOTHING",
    )
    .bind(new.id)
    .bind(&new.name)
    .bind(&new.name_key)
    .bind(&new.password_hash)
    .bind(new.access_level)
    .bind(new.language)
    .bind(now.to_sqlx())
    .bind(password_temporary)
    .execute(db)
    .await?;
    Ok(added.rows_affected() == 1)
}

/// One line of the history of accounts. No author: the command on the machine did it.
pub(crate) struct Event {
    pub member: Uuid,
    pub author: Option<Uuid>,
    pub kind: &'static str,
    pub access_level: Option<&'static str>,
}

pub(crate) async fn insert_event(
    db: &mut PgConnection,
    event: Event,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO account_events (id, member_id, author_id, kind, access_level, happened_at) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(event.member)
    .bind(event.author)
    .bind(event.kind)
    .bind(event.access_level)
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(())
}

async fn insert_session(
    db: &mut PgConnection,
    member: Uuid,
    token_hash: &[u8],
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO sessions (token_hash, member_id, created_at, last_used_at) \
         VALUES ($1, $2, $3, $3)",
    )
    .bind(token_hash)
    .bind(member)
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(())
}

impl Store {
    pub async fn has_members(&self) -> Result<bool, StoreError> {
        Ok(sqlx::query_scalar("SELECT EXISTS (SELECT FROM members)")
            .fetch_one(&self.pool)
            .await?)
    }

    /// Create the first member and open their session. `false` when a member exists already: two
    /// requests at the same moment create one account.
    pub async fn add_first_member(
        &self,
        new: &NewMember,
        token_hash: &[u8],
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(LOCK_FIRST_MEMBER)
            .execute(&mut *tx)
            .await?;
        let taken: bool = sqlx::query_scalar("SELECT EXISTS (SELECT FROM members)")
            .fetch_one(&mut *tx)
            .await?;
        if taken {
            return Ok(false);
        }
        insert_member(&mut tx, new, false, now).await?;
        let event = Event {
            member: new.id,
            author: Some(new.id),
            kind: "created",
            access_level: Some(new.access_level),
        };
        insert_event(&mut tx, event, now).await?;
        insert_session(&mut tx, new.id, token_hash, now).await?;
        tx.commit().await?;
        Ok(true)
    }

    /// The open account with this name and their password hash.
    pub async fn member_to_sign_in(
        &self,
        name_key: &str,
    ) -> Result<Option<(Member, String)>, StoreError> {
        let row = sqlx::query("SELECT * FROM members WHERE name_key = $1 AND closed_at IS NULL")
            .bind(name_key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row
            .map(|r| Ok::<_, sqlx::Error>((member(&r)?, r.try_get("password_hash")?)))
            .transpose()?)
    }

    /// Record one attempt as failed, unless `blocked_until` gives an end from the latest failures,
    /// newest first. Returns that end.
    /// The attempt counts before the password is read, so that simultaneous attempts all count.
    pub async fn record_attempt(
        &self,
        name_key: &str,
        now: Timestamp,
        forget_before: Timestamp,
        blocked_until: impl FnOnce(&[Timestamp]) -> Option<Timestamp>,
    ) -> Result<Option<Timestamp>, StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
            .bind(LOCK_SIGN_IN)
            .bind(name_key)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM sign_in_failures WHERE failed_at < $1")
            .bind(forget_before.to_sqlx())
            .execute(&mut *tx)
            .await?;
        let failures: Vec<jiff_sqlx::Timestamp> = sqlx::query_scalar(
            "SELECT failed_at FROM sign_in_failures WHERE name_key = $1 ORDER BY failed_at DESC",
        )
        .bind(name_key)
        .fetch_all(&mut *tx)
        .await?;
        let failures: Vec<Timestamp> = failures.into_iter().map(|t| t.to_jiff()).collect();
        let blocked = blocked_until(&failures);
        if blocked.is_none() {
            sqlx::query(
                "INSERT INTO sign_in_failures (id, name_key, failed_at) VALUES ($1, $2, $3)",
            )
            .bind(Uuid::now_v7())
            .bind(name_key)
            .bind(now.to_sqlx())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(blocked)
    }

    /// Open a session after a correct password, the one `password_hash` belongs to. It clears the
    /// failures of that name. `false` when the password changed or the account closed meanwhile.
    pub async fn open_session(
        &self,
        member: Uuid,
        name_key: &str,
        password_hash: &str,
        token_hash: &[u8],
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        let mut tx = self.pool.begin().await?;
        // The lock makes a reset or a closing wait, and then end this session too.
        let current = sqlx::query(
            "SELECT FROM members WHERE id = $1 AND password_hash = $2 AND closed_at IS NULL \
             FOR SHARE",
        )
        .bind(member)
        .bind(password_hash)
        .fetch_optional(&mut *tx)
        .await?;
        if current.is_none() {
            return Ok(false);
        }
        sqlx::query("DELETE FROM sign_in_failures WHERE name_key = $1")
            .bind(name_key)
            .execute(&mut *tx)
            .await?;
        insert_session(&mut tx, member, token_hash, now).await?;
        tx.commit().await?;
        Ok(true)
    }

    /// The member of a session used since `used_since`, with the time of its last use.
    pub async fn session_member(
        &self,
        token_hash: &[u8],
        used_since: Timestamp,
    ) -> Result<Option<(Member, Timestamp)>, StoreError> {
        let row = sqlx::query(
            "SELECT m.*, s.last_used_at \
             FROM sessions s JOIN members m ON m.id = s.member_id \
             WHERE s.token_hash = $1 AND s.last_used_at >= $2 AND m.closed_at IS NULL",
        )
        .bind(token_hash)
        .bind(used_since.to_sqlx())
        .fetch_optional(&self.pool)
        .await?;
        Ok(row
            .map(|r| {
                let last: jiff_sqlx::Timestamp = r.try_get("last_used_at")?;
                Ok::<_, sqlx::Error>((member(&r)?, last.to_jiff()))
            })
            .transpose()?)
    }

    pub async fn mark_session_used(
        &self,
        token_hash: &[u8],
        now: Timestamp,
    ) -> Result<(), StoreError> {
        sqlx::query("UPDATE sessions SET last_used_at = $2 WHERE token_hash = $1")
            .bind(token_hash)
            .bind(now.to_sqlx())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Close one session, and drop the ones nobody used since `used_since`.
    pub async fn close_session(
        &self,
        token_hash: &[u8],
        used_since: Timestamp,
    ) -> Result<(), StoreError> {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1 OR last_used_at < $2")
            .bind(token_hash)
            .bind(used_since.to_sqlx())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_language(&self, member: Uuid, language: &str) -> Result<(), StoreError> {
        sqlx::query("UPDATE members SET language = $2 WHERE id = $1")
            .bind(member)
            .bind(language)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_chart_axes(&self, member: Uuid, axes: &str) -> Result<(), StoreError> {
        sqlx::query("UPDATE members SET chart_axes = $2 WHERE id = $1")
            .bind(member)
            .bind(axes)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_number_format(&self, member: Uuid, format: &str) -> Result<(), StoreError> {
        sqlx::query("UPDATE members SET number_format = $2 WHERE id = $1")
            .bind(member)
            .bind(format)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
