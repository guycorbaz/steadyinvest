//! The keys of the agents and the log of their requests (epic 7, story 1).

use crate::accounts::member;
use crate::members::administrator_acts;
use crate::{Member, Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::Row;
use std::collections::HashMap;
use uuid::Uuid;

pub struct NewAgentKey {
    pub id: Uuid,
    pub name: String,
    pub name_key: String,
    /// SHA-256 of the whole key. Its value never comes here.
    pub hash: [u8; 32],
    pub member: Uuid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyChange {
    Done,
    /// No open account has this identifier.
    UnknownMember,
    /// No active key has this identifier.
    UnknownKey,
    /// Another key has this name, perhaps a revoked one.
    NameTaken,
    /// The author lost the right to do this since the command started.
    NotAllowed,
}

/// A key as a request finds it, with its member as they are at that moment.
#[derive(Debug)]
pub struct FoundKey {
    pub name: String,
    pub hash: Vec<u8>,
    pub revoked: bool,
    pub member: Member,
    pub member_closed: bool,
}

/// A key as an administrator reads it.
#[derive(Debug)]
pub struct KeyLine {
    pub id: Uuid,
    pub name: String,
    pub member: Member,
    pub member_closed: bool,
    pub author: String,
    pub created_at: Timestamp,
    /// The administrator who revoked it, and when.
    pub revoked: Option<(String, Timestamp)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRequest {
    pub key: Option<Uuid>,
    pub function: Option<String>,
    pub at: Timestamp,
    pub status: u16,
    pub refusal: Option<String>,
}

fn moment(row: &sqlx::postgres::PgRow, column: &str) -> Result<Timestamp, sqlx::Error> {
    let at: jiff_sqlx::Timestamp = row.try_get(column)?;
    Ok(at.to_jiff())
}

/// One line of the log, in the transaction of the function that wrote, when it wrote.
pub(crate) async fn add_agent_request(
    db: &mut sqlx::PgConnection,
    request: &AgentRequest,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO agent_requests (id, key_id, function, requested_at, status, refusal) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(request.key)
    .bind(&request.function)
    .bind(request.at.to_sqlx())
    .bind(i32::from(request.status))
    .bind(&request.refusal)
    .execute(db)
    .await?;
    Ok(())
}

impl Store {
    pub async fn add_agent_key(
        &self,
        new: &NewAgentKey,
        author: Uuid,
        now: Timestamp,
    ) -> Result<KeyChange, StoreError> {
        let mut tx = self.pool.begin().await?;
        if !administrator_acts(&mut tx, author).await? {
            return Ok(KeyChange::NotAllowed);
        }
        // The lock makes a closing wait.
        let open = sqlx::query("SELECT FROM members WHERE id = $1 AND closed_at IS NULL FOR SHARE")
            .bind(new.member)
            .fetch_optional(&mut *tx)
            .await?;
        if open.is_none() {
            return Ok(KeyChange::UnknownMember);
        }
        let added = sqlx::query(
            "INSERT INTO agent_keys (id, name, name_key, key_hash, member_id, author_id, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (name_key) DO NOTHING",
        )
        .bind(new.id)
        .bind(&new.name)
        .bind(&new.name_key)
        .bind(&new.hash[..])
        .bind(new.member)
        .bind(author)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        if added.rows_affected() == 0 {
            return Ok(KeyChange::NameTaken);
        }
        tx.commit().await?;
        Ok(KeyChange::Done)
    }

    /// Revoke an active key. The first revocation stays: a second one finds no active key.
    pub async fn revoke_agent_key(
        &self,
        id: Uuid,
        author: Uuid,
        now: Timestamp,
    ) -> Result<KeyChange, StoreError> {
        let mut tx = self.pool.begin().await?;
        if !administrator_acts(&mut tx, author).await? {
            return Ok(KeyChange::NotAllowed);
        }
        let revoked = sqlx::query(
            "INSERT INTO agent_key_revocations (key_id, author_id, revoked_at) \
             SELECT id, $2, $3 FROM agent_keys WHERE id = $1 ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(author)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        if revoked.rows_affected() == 0 {
            return Ok(KeyChange::UnknownKey);
        }
        tx.commit().await?;
        Ok(KeyChange::Done)
    }

    /// Read at every request, never kept: a revocation, a new level or a closing counts at once.
    pub async fn agent_key(&self, id: Uuid) -> Result<Option<FoundKey>, StoreError> {
        let row = sqlx::query(
            "SELECT m.*, k.name AS key_name, k.key_hash, r.key_id IS NOT NULL AS revoked, \
             m.closed_at IS NOT NULL AS member_closed \
             FROM agent_keys k JOIN members m ON m.id = k.member_id \
             LEFT JOIN agent_key_revocations r ON r.key_id = k.id WHERE k.id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row
            .map(|r| {
                Ok::<_, sqlx::Error>(FoundKey {
                    name: r.try_get("key_name")?,
                    hash: r.try_get("key_hash")?,
                    revoked: r.try_get("revoked")?,
                    member: member(&r)?,
                    member_closed: r.try_get("member_closed")?,
                })
            })
            .transpose()?)
    }

    /// Every key, the active ones first.
    pub async fn agent_keys(&self) -> Result<Vec<KeyLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT m.*, k.id AS key_id, k.name AS key_name, k.created_at AS key_created_at, \
             m.closed_at IS NOT NULL AS member_closed, a.name AS author, \
             r.revoked_at, b.name AS revoked_by \
             FROM agent_keys k JOIN members m ON m.id = k.member_id \
             JOIN members a ON a.id = k.author_id \
             LEFT JOIN agent_key_revocations r ON r.key_id = k.id \
             LEFT JOIN members b ON b.id = r.author_id \
             ORDER BY r.key_id IS NOT NULL, k.name_key",
        )
        .fetch_all(&self.pool)
        .await?;
        let line = |r: &sqlx::postgres::PgRow| {
            let by: Option<String> = r.try_get("revoked_by")?;
            Ok::<_, sqlx::Error>(KeyLine {
                id: r.try_get("key_id")?,
                name: r.try_get("key_name")?,
                member: member(r)?,
                member_closed: r.try_get("member_closed")?,
                author: r.try_get("author")?,
                created_at: moment(r, "key_created_at")?,
                revoked: match by {
                    Some(by) => Some((by, moment(r, "revoked_at")?)),
                    None => None,
                },
            })
        };
        Ok(rows.iter().map(line).collect::<Result<_, _>>()?)
    }

    pub async fn record_agent_request(&self, request: &AgentRequest) -> Result<(), StoreError> {
        let mut db = self.pool.acquire().await?;
        Ok(add_agent_request(&mut db, request).await?)
    }

    /// Keep the latest `kept` requests of a key, or of those without a known key. The index gives
    /// both the oldest line kept and the lines before it: the rest of the log is not read.
    pub async fn purge_agent_requests(
        &self,
        key: Option<Uuid>,
        kept: i64,
    ) -> Result<u64, StoreError> {
        const KNOWN: &str = "DELETE FROM agent_requests WHERE key_id = $1 AND (requested_at, id) \
             <= (SELECT requested_at, id FROM agent_requests WHERE key_id = $1 \
             ORDER BY requested_at DESC, id DESC OFFSET $2 LIMIT 1)";
        const UNKNOWN: &str = "DELETE FROM agent_requests WHERE key_id IS NULL \
             AND (requested_at, id) <= (SELECT requested_at, id FROM agent_requests \
             WHERE key_id IS NULL ORDER BY requested_at DESC, id DESC OFFSET $1 LIMIT 1)";
        let purge = match key {
            Some(key) => sqlx::query(KNOWN).bind(key),
            None => sqlx::query(UNKNOWN),
        };
        Ok(purge.bind(kept).execute(&self.pool).await?.rows_affected())
    }

    /// The latest `shown` requests of each key, newest first, and those without a known key.
    pub async fn latest_agent_requests(
        &self,
        shown: i64,
    ) -> Result<HashMap<Option<Uuid>, Vec<AgentRequest>>, StoreError> {
        let rows = sqlx::query(
            "SELECT * FROM (SELECT *, row_number() OVER \
             (PARTITION BY key_id ORDER BY requested_at DESC, id DESC) AS place \
             FROM agent_requests) p WHERE place <= $1 ORDER BY place",
        )
        .bind(shown)
        .fetch_all(&self.pool)
        .await?;
        let mut found: HashMap<Option<Uuid>, Vec<AgentRequest>> = HashMap::new();
        for row in &rows {
            let status: i32 = row.try_get("status")?;
            let request = AgentRequest {
                key: row.try_get("key_id")?,
                function: row.try_get("function")?,
                at: moment(row, "requested_at")?,
                status: u16::try_from(status).map_err(|e| sqlx::Error::Decode(e.into()))?,
                refusal: row.try_get("refusal")?,
            };
            found.entry(request.key).or_default().push(request);
        }
        Ok(found)
    }
}
