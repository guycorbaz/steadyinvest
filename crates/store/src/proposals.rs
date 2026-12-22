//! The candidate securities that agents propose, and the members' decisions (epic 7, story 4).
//! Both are only added: a decision is the first one, and stays (INV-4).

use crate::agents::{AgentRequest, add_agent_request};
use crate::securities::{add_watch_event, insert_security, listed, listed_sql, lock, security};
use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::Row;
use uuid::Uuid;

/// The proposals of one key are added one at a time: the limit of the open ones holds.
const LOCK_PROPOSALS: i32 = 7_305_817;

/// A candidate as an agent proposes it, checked. It holds no figure.
#[derive(Debug, Clone)]
pub struct NewCandidate {
    pub key: Uuid,
    pub symbol: String,
    pub company_name: String,
    pub text: String,
    pub links: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateAdded {
    Done(Uuid),
    /// The key holds this many open proposals already.
    TooMany,
    /// The key holds an open proposal of this symbol.
    AlreadyProposed,
}

/// A decision on a proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    /// `accepted` or `rejected`.
    pub kind: String,
    pub by: String,
    pub at: Timestamp,
}

/// A proposal as members read it.
#[derive(Debug, Clone)]
pub struct CandidateLine {
    pub id: Uuid,
    pub key: Uuid,
    pub key_name: String,
    pub key_revoked: bool,
    pub symbol: String,
    pub company_name: String,
    pub text: String,
    pub links: Vec<String>,
    pub proposed_at: Timestamp,
    pub decision: Option<Decision>,
    /// Its symbol is on the watchlist now.
    pub listed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decided {
    /// `listed`: the symbol was on the watchlist already, and nothing was added there.
    Done {
        symbol: String,
        listed: bool,
    },
    UnknownProposal,
    AlreadyDecided(Decision),
}

fn moment(row: &sqlx::postgres::PgRow, column: &str) -> Result<Timestamp, sqlx::Error> {
    let at: jiff_sqlx::Timestamp = row.try_get(column)?;
    Ok(at.to_jiff())
}

fn line(row: &sqlx::postgres::PgRow) -> Result<CandidateLine, sqlx::Error> {
    let kind: Option<String> = row.try_get("decision")?;
    let decision = match kind {
        Some(kind) => Some(Decision {
            kind,
            by: row.try_get("decided_by")?,
            at: moment(row, "decided_at")?,
        }),
        None => None,
    };
    Ok(CandidateLine {
        id: row.try_get("id")?,
        key: row.try_get("key_id")?,
        key_name: row.try_get("key_name")?,
        key_revoked: row.try_get("key_revoked")?,
        symbol: row.try_get("symbol")?,
        company_name: row.try_get("company_name")?,
        text: row.try_get("body")?,
        links: row.try_get("links")?,
        proposed_at: moment(row, "proposed_at")?,
        decision,
        listed: row.try_get("listed")?,
    })
}

impl Store {
    /// Add an open proposal and the line of its request in one transaction: either both are there,
    /// or neither (note of story 1). `open_max`: the open proposals that a key may hold.
    pub async fn add_candidate(
        &self,
        new: &NewCandidate,
        open_max: i64,
        request: &AgentRequest,
        now: Timestamp,
    ) -> Result<CandidateAdded, StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
            .bind(LOCK_PROPOSALS)
            .bind(new.key.to_string())
            .execute(&mut *tx)
            .await?;
        let row = sqlx::query(
            "SELECT count(*) AS open, count(*) FILTER (WHERE p.symbol = $2) AS same \
             FROM candidate_proposals p \
             LEFT JOIN proposal_decisions d ON d.proposal_id = p.id \
             WHERE p.key_id = $1 AND d.proposal_id IS NULL",
        )
        .bind(new.key)
        .bind(&new.symbol)
        .fetch_one(&mut *tx)
        .await?;
        let (open, same): (i64, i64) = (row.try_get("open")?, row.try_get("same")?);
        if same > 0 {
            return Ok(CandidateAdded::AlreadyProposed);
        }
        if open >= open_max {
            return Ok(CandidateAdded::TooMany);
        }
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO candidate_proposals \
             (id, key_id, symbol, company_name, body, links, proposed_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(new.key)
        .bind(&new.symbol)
        .bind(&new.company_name)
        .bind(&new.text)
        .bind(&new.links)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        add_agent_request(&mut tx, request).await?;
        tx.commit().await?;
        Ok(CandidateAdded::Done(id))
    }

    /// Every proposal, or those of one key: open ones first, newest first (E07-REQ-51, 64).
    pub async fn candidates(&self, key: Option<Uuid>) -> Result<Vec<CandidateLine>, StoreError> {
        let rows = sqlx::query(concat!(
            "SELECT p.*, k.name AS key_name, r.key_id IS NOT NULL AS key_revoked, \
             d.kind AS decision, d.decided_at, m.name AS decided_by, \
             EXISTS (SELECT FROM securities s WHERE s.symbol = p.symbol AND ",
            listed_sql!("s.id"),
            ") AS listed \
             FROM candidate_proposals p JOIN agent_keys k ON k.id = p.key_id \
             LEFT JOIN agent_key_revocations r ON r.key_id = p.key_id \
             LEFT JOIN proposal_decisions d ON d.proposal_id = p.id \
             LEFT JOIN members m ON m.id = d.member_id \
             WHERE $1::uuid IS NULL OR p.key_id = $1 \
             ORDER BY d.proposal_id IS NOT NULL, p.proposed_at DESC, p.id DESC"
        ))
        .bind(key)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(line).collect::<Result<_, _>>()?)
    }

    /// Record the decision of a member on an open proposal (E07-REQ-56, 57, 60, 62). Accepting puts
    /// its symbol on the watchlist in the same transaction, the security stored by its symbol alone
    /// when no fetch or study brought it; it creates no study (E07-REQ-59).
    pub async fn decide_candidate(
        &self,
        id: Uuid,
        member: Uuid,
        accept: bool,
        now: Timestamp,
    ) -> Result<Decided, StoreError> {
        let mut tx = self.pool.begin().await?;
        let symbol: Option<String> =
            sqlx::query_scalar("SELECT symbol FROM candidate_proposals WHERE id = $1")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
        let Some(symbol) = symbol else {
            return Ok(Decided::UnknownProposal);
        };
        // The key of the table decides between two members at once: the first one stays.
        let added = sqlx::query(
            "INSERT INTO proposal_decisions (proposal_id, member_id, kind, decided_at) \
             VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(member)
        .bind(if accept { "accepted" } else { "rejected" })
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        if added.rows_affected() == 0 {
            drop(tx);
            let row = sqlx::query(
                "SELECT d.kind, d.decided_at, m.name FROM proposal_decisions d \
                 JOIN members m ON m.id = d.member_id WHERE d.proposal_id = $1",
            )
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
            return Ok(Decided::AlreadyDecided(Decision {
                kind: row.try_get("kind")?,
                by: row.try_get("name")?,
                at: moment(&row, "decided_at")?,
            }));
        }
        let mut was_listed = false;
        if accept {
            lock(&mut tx, &symbol).await?;
            let security = match security(&mut tx, &symbol).await? {
                Some(security) => security,
                None => insert_security(&mut tx, &symbol, now).await?,
            };
            was_listed = listed(&mut tx, security).await?;
            if !was_listed {
                add_watch_event(&mut tx, security, member, true, now).await?;
            }
        }
        tx.commit().await?;
        Ok(Decided::Done {
            symbol,
            listed: was_listed,
        })
    }
}
