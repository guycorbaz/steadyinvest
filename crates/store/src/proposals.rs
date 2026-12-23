//! The candidate securities that agents propose, and the members' decisions (epic 7, story 4).
//! Both are only added: a decision is the first one, and stays (INV-4).

use crate::agents::{AgentRequest, add_agent_request};
use crate::securities::{add_watch_event, insert_security, listed, listed_sql, lock, security};
use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

/// The proposals of one key are added one at a time: the limit of the open ones holds.
const LOCK_PROPOSALS: i32 = 7_305_817;

/// The open proposals of a key, candidates and judgments together: one limit for both (epic 7,
/// story 5). Called under the advisory lock of the key.
async fn open_proposals(db: &mut PgConnection, key: Uuid) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM candidate_proposals p \
                 LEFT JOIN proposal_decisions d ON d.proposal_id = p.id \
                 WHERE p.key_id = $1 AND d.proposal_id IS NULL) \
              + (SELECT count(*) FROM judgment_proposals p \
                 LEFT JOIN judgment_decisions d ON d.proposal_id = p.id \
                 WHERE p.key_id = $1 AND d.proposal_id IS NULL)",
    )
    .bind(key)
    .fetch_one(db)
    .await
}

async fn lock_key(db: &mut PgConnection, key: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
        .bind(LOCK_PROPOSALS)
        .bind(key.to_string())
        .execute(db)
        .await?;
    Ok(())
}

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
        lock_key(&mut tx, new.key).await?;
        let same: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM candidate_proposals p \
             LEFT JOIN proposal_decisions d ON d.proposal_id = p.id \
             WHERE p.key_id = $1 AND p.symbol = $2 AND d.proposal_id IS NULL",
        )
        .bind(new.key)
        .bind(&new.symbol)
        .fetch_one(&mut *tx)
        .await?;
        let open = open_proposals(&mut tx, new.key).await?;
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

/// A judgment value as an agent proposes it, checked (epic 7, story 5). It changes no study.
#[derive(Debug, Clone)]
pub struct NewJudgmentProposal {
    pub key: Uuid,
    pub study: Uuid,
    pub field: &'static str,
    pub value: Decimal,
    pub currency: Option<String>,
    /// The revision that the agent read, and the value of the judgment in it.
    pub study_version: i32,
    pub value_then: Option<Decimal>,
    pub text: String,
    pub links: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JudgmentAdded {
    Done(Uuid),
    /// The key holds this many open proposals already, candidates included.
    TooMany,
    /// The key holds an open proposal for this judgment of this study.
    AlreadyProposed,
    /// The study is archived (E03-REQ-192), read under its lock: an archiving that came between
    /// the services' reading and this write is seen.
    Archived,
    /// The study is gone: deleted after the services read it (E03-REQ-205).
    UnknownStudy,
}

/// A judgment proposal as members read it.
#[derive(Debug, Clone)]
pub struct JudgmentLine {
    pub id: Uuid,
    pub key: Uuid,
    pub key_name: String,
    pub key_revoked: bool,
    pub study: Uuid,
    pub symbol: String,
    pub company_name: Option<String>,
    pub field: String,
    pub value: Decimal,
    pub currency: Option<String>,
    pub study_version: i32,
    pub value_then: Option<Decimal>,
    /// The judgment in the latest revision of the study, as it stores it; `None` while empty.
    pub value_now: Option<String>,
    pub version_now: i32,
    pub text: String,
    pub links: Vec<String>,
    pub proposed_at: Timestamp,
    pub decision: Option<Decision>,
    /// The revision that holds an accepted value.
    pub accepted_revision: Option<i32>,
}

/// A decision on a judgment proposal that adds no revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JudgmentDecided {
    Done,
    UnknownProposal,
    AlreadyDecided(Decision),
}

/// Which judgment proposals to read.
#[derive(Debug, Clone, Copy, Default)]
pub struct JudgmentFilter {
    pub key: Option<Uuid>,
    pub study: Option<Uuid>,
    pub open_only: bool,
}

fn judgment_line(row: &sqlx::postgres::PgRow) -> Result<JudgmentLine, sqlx::Error> {
    let kind: Option<String> = row.try_get("decision")?;
    let decision = match kind {
        Some(kind) => Some(Decision {
            kind,
            by: row.try_get("decided_by")?,
            at: moment(row, "decided_at")?,
        }),
        None => None,
    };
    Ok(JudgmentLine {
        id: row.try_get("id")?,
        key: row.try_get("key_id")?,
        key_name: row.try_get("key_name")?,
        key_revoked: row.try_get("key_revoked")?,
        study: row.try_get("study_id")?,
        symbol: row.try_get("symbol")?,
        company_name: row.try_get("company")?,
        field: row.try_get("field")?,
        value: row.try_get("value")?,
        currency: row.try_get("currency")?,
        study_version: row.try_get("study_version")?,
        value_then: row.try_get("value_then")?,
        value_now: row.try_get("value_now")?,
        version_now: row.try_get("version_now")?,
        text: row.try_get("body")?,
        links: row.try_get("links")?,
        proposed_at: moment(row, "proposed_at")?,
        decision,
        accepted_revision: row.try_get("accepted_revision")?,
    })
}

/// The decision on a judgment proposal, once it exists.
pub(crate) async fn judgment_decision(
    db: &mut PgConnection,
    id: Uuid,
) -> Result<Option<Decision>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT d.kind, d.decided_at, m.name FROM judgment_decisions d \
         JOIN members m ON m.id = d.member_id WHERE d.proposal_id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    row.map(|row| {
        Ok(Decision {
            kind: row.try_get("kind")?,
            by: row.try_get("name")?,
            at: moment(&row, "decided_at")?,
        })
    })
    .transpose()
}

impl Store {
    /// Add an open judgment proposal and the line of its request in one transaction, under the
    /// limit of the key's open proposals, candidates included (epic 7, story 5). No study changes.
    pub async fn add_judgment_proposal(
        &self,
        new: &NewJudgmentProposal,
        open_max: i64,
        request: &AgentRequest,
        now: Timestamp,
    ) -> Result<JudgmentAdded, StoreError> {
        let mut tx = self.pool.begin().await?;
        lock_key(&mut tx, new.key).await?;
        // Under the lock of the study, as an archiving takes it: no proposal lands on a study
        // archived meanwhile.
        if crate::studies::locked_study(&mut tx, new.study)
            .await?
            .is_none()
        {
            // Deleted after the services read it (E03-REQ-205).
            return Ok(JudgmentAdded::UnknownStudy);
        }
        if crate::archives::archiving(&mut tx, new.study)
            .await?
            .is_some()
        {
            return Ok(JudgmentAdded::Archived);
        }
        let same: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM judgment_proposals p \
             LEFT JOIN judgment_decisions d ON d.proposal_id = p.id \
             WHERE p.key_id = $1 AND p.study_id = $2 AND p.field = $3 \
             AND d.proposal_id IS NULL",
        )
        .bind(new.key)
        .bind(new.study)
        .bind(new.field)
        .fetch_one(&mut *tx)
        .await?;
        if same > 0 {
            return Ok(JudgmentAdded::AlreadyProposed);
        }
        if open_proposals(&mut tx, new.key).await? >= open_max {
            return Ok(JudgmentAdded::TooMany);
        }
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO judgment_proposals (id, key_id, study_id, field, value, currency, \
             study_version, value_then, body, links, proposed_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(id)
        .bind(new.key)
        .bind(new.study)
        .bind(new.field)
        .bind(new.value)
        .bind(&new.currency)
        .bind(new.study_version)
        .bind(new.value_then)
        .bind(&new.text)
        .bind(&new.links)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        add_agent_request(&mut tx, request).await?;
        tx.commit().await?;
        Ok(JudgmentAdded::Done(id))
    }

    /// Judgment proposals, open ones first, newest first, with the value of each judgment in the
    /// latest revision of its study.
    pub async fn judgment_proposals(
        &self,
        filter: JudgmentFilter,
    ) -> Result<Vec<JudgmentLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT p.*, k.name AS key_name, r.key_id IS NOT NULL AS key_revoked, \
             s.symbol, COALESCE(prof.name, t.company_name) AS company, \
             latest.judgment ->> p.field AS value_now, latest.number AS version_now, \
             d.kind AS decision, d.decided_at, m.name AS decided_by, \
             rv.number AS accepted_revision \
             FROM judgment_proposals p JOIN agent_keys k ON k.id = p.key_id \
             JOIN studies t ON t.id = p.study_id JOIN securities s ON s.id = t.security_id \
             LEFT JOIN LATERAL (SELECT x.name FROM security_profiles x \
                 WHERE x.security_id = s.id ORDER BY x.seen_at DESC, x.id DESC LIMIT 1) prof \
                 ON true \
             JOIN LATERAL (SELECT y.judgment, y.number FROM study_revisions y \
                 WHERE y.study_id = p.study_id ORDER BY y.number DESC LIMIT 1) latest ON true \
             LEFT JOIN agent_key_revocations r ON r.key_id = p.key_id \
             LEFT JOIN judgment_decisions d ON d.proposal_id = p.id \
             LEFT JOIN members m ON m.id = d.member_id \
             LEFT JOIN study_revisions rv ON rv.id = d.revision_id \
             WHERE ($1::uuid IS NULL OR p.key_id = $1) AND ($2::uuid IS NULL OR p.study_id = $2) \
             AND (NOT $3 OR d.proposal_id IS NULL) \
             ORDER BY d.proposal_id IS NOT NULL, p.proposed_at DESC, p.id DESC",
        )
        .bind(filter.key)
        .bind(filter.study)
        .bind(filter.open_only)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(judgment_line).collect::<Result<_, _>>()?)
    }

    /// The identifiers of the open judgment proposals of a study, for the poll of its page.
    pub async fn open_judgment_proposals(&self, study: Uuid) -> Result<Vec<Uuid>, StoreError> {
        Ok(sqlx::query_scalar(
            "SELECT p.id FROM judgment_proposals p \
             LEFT JOIN judgment_decisions d ON d.proposal_id = p.id \
             WHERE p.study_id = $1 AND d.proposal_id IS NULL ORDER BY p.id",
        )
        .bind(study)
        .fetch_all(&self.pool)
        .await?)
    }

    /// One judgment proposal, open or decided.
    pub async fn judgment_proposal(&self, id: Uuid) -> Result<Option<JudgmentLine>, StoreError> {
        // Read through the list, which knows every column; one proposal is one row of it.
        let rows =
            sqlx::query_scalar::<_, Uuid>("SELECT study_id FROM judgment_proposals WHERE id = $1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        let Some(study) = rows else {
            return Ok(None);
        };
        let lines = self
            .judgment_proposals(JudgmentFilter {
                study: Some(study),
                ..JudgmentFilter::default()
            })
            .await?;
        Ok(lines.into_iter().find(|l| l.id == id))
    }

    /// Record the decision of a member on an open judgment proposal that adds no revision: a
    /// rejection (E07-REQ-75), which needs no lock, or the acceptance of a value that the study
    /// uses already. No study and no lock is touched.
    pub async fn decide_judgment_alone(
        &self,
        id: Uuid,
        member: Uuid,
        accept: bool,
        now: Timestamp,
    ) -> Result<JudgmentDecided, StoreError> {
        let mut db = self.pool.acquire().await?;
        let known: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM judgment_proposals WHERE id = $1)")
                .bind(id)
                .fetch_one(&mut *db)
                .await?;
        if !known {
            return Ok(JudgmentDecided::UnknownProposal);
        }
        let added = sqlx::query(
            "INSERT INTO judgment_decisions (proposal_id, member_id, kind, decided_at) \
             VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(member)
        .bind(if accept { "accepted" } else { "rejected" })
        .bind(now.to_sqlx())
        .execute(&mut *db)
        .await?;
        if added.rows_affected() == 1 {
            return Ok(JudgmentDecided::Done);
        }
        let first = judgment_decision(&mut db, id).await?;
        let first = first.ok_or_else(|| sqlx::Error::RowNotFound)?;
        Ok(JudgmentDecided::AlreadyDecided(first))
    }
}
