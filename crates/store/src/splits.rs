//! The split feed of each security, and what members decided about its entries (E04-REQ-22 to 32).
//!
//! An entry is a security, a date and a ratio compared by value (4:2 is 2:1). The latest revision
//! of a date counts. It waits unless it is history or a member decided about that ratio.

use crate::securities::{Origin, lock, security};
use crate::{JobStore, Store, StoreError, TYPED};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use sqlx::postgres::PgRow;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

/// An entry as the feed gives it: `new_shares` for `old_shares`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedSplit {
    pub date: Date,
    pub new_shares: Decimal,
    pub old_shares: Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitState {
    /// Dated before the first fetch of its security.
    History,
    Waiting,
    Confirmed,
    Rejected,
    /// Another ratio took its place before anyone decided.
    Replaced,
}

/// A stored entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSplit {
    pub id: Uuid,
    pub split: FeedSplit,
    pub revision: i32,
    pub first_seen_at: Timestamp,
    pub state: SplitState,
    /// Who decided, and when.
    pub decided: Option<(String, Timestamp)>,
}

/// An entry that awaits a member, with its security.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingSplit {
    pub id: Uuid,
    pub symbol: String,
    pub split: FeedSplit,
    pub study: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    Done,
    /// No such entry, or it does not wait: history, decided, or replaced.
    NotWaiting,
}

/// Every entry `e` with the decision `d` about its date and ratio, and whether it is the latest of
/// its date. A fragment, not a view: a view would carry rights of its own.
macro_rules! entries {
    ($columns:literal, $rest:literal) => {
        concat!(
            "SELECT ",
            $columns,
            " FROM splits e \
             LEFT JOIN LATERAL (SELECT x.kind, x.member_id, x.decided_at FROM splits o \
               JOIN split_decisions x ON x.split_id = o.id \
               WHERE o.security_id = e.security_id AND o.split_date = e.split_date \
               AND o.new_shares * e.old_shares = e.new_shares * o.old_shares \
               ORDER BY x.decided_at DESC, x.split_id DESC LIMIT 1) d ON true \
             CROSS JOIN LATERAL (SELECT NOT EXISTS (SELECT FROM splits n \
               WHERE n.security_id = e.security_id AND n.split_date = e.split_date \
               AND n.revision > e.revision) AS latest) l ",
            $rest
        )
    };
}

fn feed_split(r: &PgRow) -> Result<FeedSplit, sqlx::Error> {
    let date: jiff_sqlx::Date = r.try_get("split_date")?;
    Ok(FeedSplit {
        date: date.to_jiff(),
        new_shares: r.try_get("new_shares")?,
        old_shares: r.try_get("old_shares")?,
    })
}

/// The earliest trace of an answer of the provider for a security, or `now` without any: a split
/// dated before it is history (E04-REQ-24). The answers fetched here are all later; a figure typed by
/// a member may be older than such a split, and nothing here says so.
async fn first_fetch(
    db: &mut PgConnection,
    security: Uuid,
    now: Timestamp,
) -> Result<Timestamp, sqlx::Error> {
    let first: Option<jiff_sqlx::Timestamp> = sqlx::query_scalar(
        "SELECT least( \
           (SELECT min(seen_at) FROM security_profiles WHERE security_id = $1), \
           (SELECT min(first_seen_at) FROM facts WHERE security_id = $1 AND provider <> $2), \
           (SELECT min(first_seen_at) FROM splits WHERE security_id = $1), \
           (SELECT min(recorded_at) FROM run_results WHERE security_id = $1 \
             AND phase = 'splits' AND cause IS NULL))",
    )
    .bind(security)
    .bind(TYPED)
    .fetch_one(db)
    .await?;
    Ok(first.map_or(now, |t| t.to_jiff()))
}

/// Record the entries of a feed that are new. Under the lock of the security, and before the facts
/// of the same fetch. An entry that left the feed stays as it is.
pub(crate) async fn add_splits(
    db: &mut PgConnection,
    security: Uuid,
    feed: &[FeedSplit],
    provider: &str,
    origin: Origin,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    if feed.is_empty() {
        return Ok(());
    }
    let first = first_fetch(db, security, now).await?;
    // The provider dates its entries; the day of the first fetch is that of universal time.
    let first_day = jiff::tz::TimeZone::UTC.to_datetime(first).date();
    let (member, run) = match origin {
        Origin::Member(member) => (member, None),
        Origin::Run(run) => (None, Some(run)),
    };
    for split in feed {
        sqlx::query(
            "INSERT INTO splits (id, security_id, split_date, new_shares, old_shares, revision, \
             history, provider, first_seen_at, member_id, run_id) \
             SELECT $1, $2, $3, $4, $5, coalesce(max(revision), 0) + 1, $6, $7, $8, $9, $10 \
             FROM splits WHERE security_id = $2 AND split_date = $3 \
             HAVING NOT coalesce((array_agg(new_shares * $5 = $4 * old_shares \
               ORDER BY revision DESC))[1], false)",
        )
        .bind(Uuid::now_v7())
        .bind(security)
        .bind(split.date.to_sqlx())
        .bind(split.new_shares)
        .bind(split.old_shares)
        .bind(split.date < first_day)
        .bind(provider)
        .bind(now.to_sqlx())
        .bind(member)
        .bind(run)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

/// The splits that rebase prices (E04-REQ-26), oldest first: for each date the latest revision
/// that is history or confirmed. A confirmed ratio stays in use while its correction waits.
pub(crate) async fn accepted_splits(
    db: &mut PgConnection,
    security: Uuid,
) -> Result<Vec<FeedSplit>, sqlx::Error> {
    let rows = sqlx::query(entries!(
        "DISTINCT ON (e.split_date) e.split_date, e.new_shares, e.old_shares",
        "WHERE e.security_id = $1 AND (e.history OR d.kind = 'confirmed') \
         ORDER BY e.split_date, e.revision DESC"
    ))
    .bind(security)
    .fetch_all(db)
    .await?;
    rows.iter().map(feed_split).collect()
}

impl JobStore {
    /// Record the new entries of the feed that a run read. `false` when the security is unknown.
    pub async fn record_splits(
        &self,
        run: Uuid,
        symbol: &str,
        feed: &[FeedSplit],
        provider: &str,
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        let mut tx = self.pool.begin().await?;
        lock(&mut tx, symbol).await?;
        let Some(id) = security(&mut tx, symbol).await? else {
            return Ok(false);
        };
        add_splits(&mut tx, id, feed, provider, Origin::Run(run), now).await?;
        tx.commit().await?;
        Ok(true)
    }

    /// The securities with a waiting split: their statements are held (E04-REQ-27).
    pub async fn securities_held(&self) -> Result<Vec<Uuid>, StoreError> {
        Ok(sqlx::query_scalar(entries!(
            "DISTINCT e.security_id",
            "WHERE l.latest AND NOT e.history AND d.kind IS NULL"
        ))
        .fetch_all(&self.pool)
        .await?)
    }
}

impl Store {
    /// The waiting splits of one security, or of every followed or studied one, by symbol and date
    /// (E04-REQ-28, 29).
    pub async fn waiting_splits(
        &self,
        symbol: Option<&str>,
    ) -> Result<Vec<WaitingSplit>, StoreError> {
        let rows = sqlx::query(entries!(
            "e.id, e.split_date, e.new_shares, e.old_shares, s.symbol, t.id AS study",
            "JOIN securities s ON s.id = e.security_id \
             LEFT JOIN studies t ON t.security_id = s.id \
             LEFT JOIN LATERAL (SELECT kind FROM watchlist_events v WHERE v.security_id = s.id \
               ORDER BY happened_at DESC, id DESC LIMIT 1) w ON true \
             WHERE l.latest AND NOT e.history AND d.kind IS NULL \
             AND (s.symbol = $1 OR ($1 IS NULL AND (t.id IS NOT NULL OR w.kind = 'follow'))) \
             ORDER BY s.symbol, e.split_date"
        ))
        .bind(symbol)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(WaitingSplit {
                    id: r.try_get("id")?,
                    symbol: r.try_get("symbol")?,
                    split: feed_split(r)?,
                    study: r.try_get("study")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// Every stored entry of a security, by date and revision.
    pub async fn splits(&self, symbol: &str) -> Result<Vec<StoredSplit>, StoreError> {
        let rows = sqlx::query(entries!(
            "e.id, e.split_date, e.new_shares, e.old_shares, e.revision, e.first_seen_at, \
             e.history, l.latest, d.kind, d.decided_at, m.name",
            "JOIN securities s ON s.id = e.security_id LEFT JOIN members m ON m.id = d.member_id \
             WHERE s.symbol = $1 ORDER BY e.split_date, e.revision"
        ))
        .bind(symbol)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let seen: jiff_sqlx::Timestamp = r.try_get("first_seen_at")?;
                let kind: Option<String> = r.try_get("kind")?;
                let decided = match kind {
                    Some(_) => {
                        let at: jiff_sqlx::Timestamp = r.try_get("decided_at")?;
                        Some((r.try_get("name")?, at.to_jiff()))
                    }
                    None => None,
                };
                let state = match kind.as_deref() {
                    _ if r.try_get("history")? => SplitState::History,
                    Some("confirmed") => SplitState::Confirmed,
                    Some(_) => SplitState::Rejected,
                    None if r.try_get("latest")? => SplitState::Waiting,
                    None => SplitState::Replaced,
                };
                Ok(StoredSplit {
                    id: r.try_get("id")?,
                    split: feed_split(r)?,
                    revision: r.try_get("revision")?,
                    first_seen_at: seen.to_jiff(),
                    state,
                    decided,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// Record that a member rejects a waiting split (E04-REQ-32). Nothing else changes.
    pub async fn reject_split(
        &self,
        split: Uuid,
        member: Uuid,
        now: Timestamp,
    ) -> Result<Rejection, StoreError> {
        let mut tx = self.pool.begin().await?;
        let symbol: Option<String> = sqlx::query_scalar(
            "SELECT s.symbol FROM splits e JOIN securities s ON s.id = e.security_id \
             WHERE e.id = $1",
        )
        .bind(split)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(symbol) = symbol else {
            return Ok(Rejection::NotWaiting);
        };
        // Neither another decision nor a correction of the feed comes between.
        lock(&mut tx, &symbol).await?;
        let waits: bool = sqlx::query_scalar(entries!(
            "l.latest AND NOT e.history AND d.kind IS NULL",
            "WHERE e.id = $1"
        ))
        .bind(split)
        .fetch_one(&mut *tx)
        .await?;
        if !waits {
            return Ok(Rejection::NotWaiting);
        }
        sqlx::query(
            "INSERT INTO split_decisions (split_id, kind, member_id, decided_at) \
             VALUES ($1, 'rejected', $2, $3)",
        )
        .bind(split)
        .bind(member)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Rejection::Done)
    }
}
