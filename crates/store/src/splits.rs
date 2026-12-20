//! The split feed of each security, and what members decided about its entries (E04-REQ-22 to 32).
//!
//! An entry is a security, a date and a ratio compared by value (4:2 is 2:1). [`judge`] says what
//! each one is; the database only keeps what was read and decided.

use crate::securities::{Origin, lock, security};
use crate::{JobStore, Store, StoreError};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use sqlx::{PgConnection, Row};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// An entry as the feed gives it: `new_shares` for `old_shares`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedSplit {
    pub date: Date,
    pub new_shares: Decimal,
    pub old_shares: Decimal,
}

impl FeedSplit {
    /// The same ratio by value. A product too large to compare is another ratio.
    fn same_ratio(&self, other: &Self) -> bool {
        let one = self.new_shares.checked_mul(other.old_shares);
        one.is_some() && one == other.new_shares.checked_mul(self.old_shares)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitState {
    /// In the first feed of its security, dated before its first figure.
    History,
    /// Dated after today: nothing to decide before its day.
    Announced,
    Waiting,
    /// The provider no longer lists its date, and a member has to decide: the stored prices may
    /// rest on it.
    Unlisted,
    Confirmed,
    Rejected,
    /// Another ratio, or the same split under another date, took its place.
    Replaced,
    /// Announced, and no longer listed before its day: it never applied.
    Withdrawn,
}

/// A stored entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSplit {
    pub id: Uuid,
    pub split: FeedSplit,
    pub revision: i32,
    pub first_seen_at: Timestamp,
    pub state: SplitState,
    /// It rebases the yearly prices of the next fetch.
    pub in_use: bool,
    /// Who decided, and when.
    pub decided: Option<(String, Timestamp)>,
}

/// An entry that a member has to decide, now or from its date on, with its security.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenSplit {
    pub id: Uuid,
    pub symbol: String,
    pub split: FeedSplit,
    pub study: Option<Uuid>,
    /// `Announced`, `Waiting` or `Unlisted`.
    pub state: SplitState,
    pub in_use: bool,
}

impl OpenSplit {
    /// It suspends its security: an announced split does from its date on only.
    pub fn suspends(&self) -> bool {
        self.state != SplitState::Announced
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    Done,
    /// No such entry, or it does not wait: history, decided, or replaced.
    NotWaiting,
    /// It applies from a later day only.
    Announced,
    /// No longer listed, and the stored figures rest on it: rejecting it would bring back highs
    /// and lows on the old shares beside restated earnings. It waits until a member can keep it
    /// (story 8; lead, 2026-12-20).
    InUse,
}

/// What became of a confirmation, or of "keep" for an entry no longer listed (story 8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirmation {
    Done,
    /// No such entry, or it does not wait: history, decided, or replaced.
    NotWaiting,
    /// It applies from a later day only.
    Announced,
    /// Another entry of the same split (same ratio, dates chained within [`MOVED_WITHIN_DAYS`]
    /// days) carries a member's decision that stands, confirmed while listed or kept while not,
    /// and is in use: the member undoes nothing by mistake (lead, 2026-12-21).
    BesideAnother(FeedSplit),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Confirmed,
    Rejected,
}

#[derive(Debug, Clone, Copy)]
struct Decision {
    kind: Kind,
    /// Whether the provider listed the entry at that moment.
    listed: bool,
    member: Uuid,
    at: Timestamp,
}

/// What the database keeps of an entry.
#[derive(Debug, Clone)]
struct Entry {
    id: Uuid,
    split: FeedSplit,
    revision: i32,
    history: bool,
    first_seen_at: Timestamp,
    /// The last change of its listing: listed or not, and when a feed said so.
    listing: Option<(bool, Timestamp)>,
    /// The last decision about this revision.
    decision: Option<Decision>,
}

fn utc_day(at: Timestamp) -> Date {
    TimeZone::UTC.to_datetime(at).date()
}

/// How far apart, in days, two dates of the same ratio may be for the later confirmed one to
/// replace the unlisted one: a re-dated split, not another split.
pub const MOVED_WITHIN_DAYS: i32 = 31;

/// PURE: two other dates close enough for a split to have moved from one to the other.
fn near(one: Date, other: Date) -> bool {
    one != other && (one - other).get_days().abs() <= MOVED_WITHIN_DAYS
}

/// PURE: the state of each entry of ONE security on the day `today` (UTC), and whether it rebases
/// prices. The entries come by date, then revision.
///
/// - For each date, one entry at most is in use: the latest accepted one. It stays in use while a
///   correction waits, and while the provider no longer lists its date, until a member decides.
/// - A decision holds for the ratio, in every revision of the date. A rejection given because the
///   provider had withdrawn the entry ends when the provider lists it again: it waits.
/// - Entries of the same ratio dated within [`MOVED_WITHIN_DAYS`] days of each other, chained
///   (A near B and B near C), are one split, whatever the listing: at most one of them is in use.
///   The one with the most recent member decision (a confirmation or a keep) wins; with none, the
///   history entry. Every other one in use is replaced, and so is an entry no longer listed that
///   nothing uses beside a decided winner: a split that moved never rebases twice. Further apart,
///   it is another split of the same ratio (lead, 2026-12-21). [`Store::confirm_split`] refuses to
///   confirm or keep an entry beside one of its split that a member decided and that stands.
fn judge(entries: &[Entry], today: Date) -> Vec<(SplitState, bool)> {
    let mut judged = Vec::with_capacity(entries.len());
    for dated in entries.chunk_by(|a, b| a.split.date == b.split.date) {
        let last = &dated[dated.len() - 1];
        let (listed, since) = match last.listing {
            Some((listed, at)) => (listed, Some(at)),
            None => (true, None),
        };
        let alike = |e: &Entry| {
            let same = dated.iter().filter(|o| o.split.same_ratio(&e.split));
            let history = same.clone().any(|o| o.history);
            let decision = same.filter_map(|o| o.decision).max_by_key(|d| d.at);
            (history, decision)
        };
        let accepted = |e: &Entry| match alike(e) {
            (_, Some(d)) => d.kind == Kind::Confirmed,
            (history, None) => history,
        };
        let used = dated.iter().rposition(accepted);
        for (i, entry) in dated.iter().enumerate() {
            let decision = alike(entry).1;
            let state = if Some(i) == used {
                match decision {
                    Some(d) if listed || !d.listed => {
                        debug_assert_eq!(d.kind, Kind::Confirmed);
                        SplitState::Confirmed
                    }
                    None if listed => SplitState::History,
                    _ => SplitState::Unlisted,
                }
            } else if let Some(d) = decision.filter(|d| d.kind == Kind::Rejected) {
                let back = listed && !d.listed && i + 1 == dated.len();
                if back {
                    SplitState::Waiting
                } else {
                    SplitState::Rejected
                }
            } else if i + 1 < dated.len() {
                SplitState::Replaced
            } else if !listed && since.is_some_and(|at| utc_day(at) < entry.split.date) {
                SplitState::Withdrawn
            } else if entry.split.date > today {
                SplitState::Announced
            } else if listed {
                SplitState::Waiting
            } else {
                SplitState::Unlisted
            };
            judged.push((state, Some(i) == used));
        }
    }
    // Same-ratio entries within MOVED_WITHIN_DAYS of each other, chained, are one split: at most
    // one of them is in use (lead, 2026-12-21).
    let mut group: Vec<usize> = (0..entries.len()).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    for i in 0..entries.len() {
        for j in i + 1..entries.len() {
            let (one, other) = (&entries[i].split, &entries[j].split);
            let close = one.date == other.date || near(one.date, other.date);
            if close && one.same_ratio(other) {
                let (a, b) = (root(&mut group, i), root(&mut group, j));
                group[b] = a;
            }
        }
    }
    // The latest member decision about the ratio on that date: a confirmation or a keep.
    let decided = |i: usize| {
        let e = &entries[i];
        let same = entries
            .iter()
            .filter(|o| o.split.date == e.split.date && o.split.same_ratio(&e.split));
        same.filter_map(|o| o.decision)
            .max_by_key(|d| d.at)
            .filter(|d| d.kind == Kind::Confirmed)
            .map(|d| d.at)
    };
    for g in 0..entries.len() {
        let members: Vec<usize> = (0..entries.len())
            .filter(|&i| root(&mut group, i) == g)
            .collect();
        let used: Vec<usize> = members.iter().copied().filter(|&i| judged[i].1).collect();
        if used.len() < 2 && !used.iter().any(|&i| decided(i).is_some()) {
            continue;
        }
        // The most recent decision wins; without one, the history entry, the first.
        let winner = used
            .iter()
            .copied()
            .filter(|&i| decided(i).is_some())
            .max_by_key(|&i| decided(i))
            .or_else(|| used.iter().copied().find(|&i| entries[i].history))
            .or_else(|| used.first().copied());
        let decided_winner = winner.is_some_and(|w| decided(w).is_some());
        for &i in &members {
            if Some(i) == winner {
                continue;
            }
            // Another in-use candidate; or an entry no longer listed that nothing uses, beside a
            // split a member decided: it is the same split, moved.
            let lone = judged[i] == (SplitState::Unlisted, false) && decided_winner;
            if judged[i].1 || lone {
                judged[i] = (SplitState::Replaced, false);
            }
        }
    }
    judged
}

/// A security with its entries, judged.
struct Feed {
    security: Uuid,
    symbol: String,
    study: Option<Uuid>,
    entries: Vec<Entry>,
    judged: Vec<(SplitState, bool)>,
}

impl Feed {
    fn open(&self) -> impl Iterator<Item = OpenSplit> {
        let open = |(e, (state, in_use)): (&Entry, &(SplitState, bool))| {
            use SplitState::{Announced, Unlisted, Waiting};
            matches!(state, Announced | Waiting | Unlisted).then(|| OpenSplit {
                id: e.id,
                symbol: self.symbol.clone(),
                split: e.split.clone(),
                study: self.study,
                state: *state,
                in_use: *in_use,
            })
        };
        self.entries.iter().zip(&self.judged).filter_map(open)
    }
}

/// The entries of one security, or of all of them, by symbol.
async fn feeds(
    db: &mut PgConnection,
    security: Option<Uuid>,
    now: Timestamp,
) -> Result<Vec<Feed>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT e.id, e.security_id, e.split_date, e.new_shares, e.old_shares, e.revision, \
         e.history, e.first_seen_at, s.symbol, t.id AS study, g.listed, g.seen_at, \
         d.kind, d.listed AS decided_listed, d.member_id, d.decided_at \
         FROM splits e JOIN securities s ON s.id = e.security_id \
         LEFT JOIN studies t ON t.security_id = s.id \
         LEFT JOIN LATERAL (SELECT listed, seen_at FROM split_listings x \
           WHERE x.split_id = e.id ORDER BY seen_at DESC, id DESC LIMIT 1) g ON true \
         LEFT JOIN LATERAL (SELECT kind, listed, member_id, decided_at FROM split_decisions x \
           WHERE x.split_id = e.id ORDER BY decided_at DESC, id DESC LIMIT 1) d ON true \
         WHERE $1::uuid IS NULL OR e.security_id = $1 \
         ORDER BY s.symbol, e.split_date, e.revision",
    )
    .bind(security)
    .fetch_all(db)
    .await?;
    let mut feeds: Vec<Feed> = Vec::new();
    for r in &rows {
        let id: Uuid = r.try_get("security_id")?;
        let date: jiff_sqlx::Date = r.try_get("split_date")?;
        let seen: jiff_sqlx::Timestamp = r.try_get("first_seen_at")?;
        let listing: Option<jiff_sqlx::Timestamp> = r.try_get("seen_at")?;
        let decided: Option<jiff_sqlx::Timestamp> = r.try_get("decided_at")?;
        let entry = Entry {
            id: r.try_get("id")?,
            split: FeedSplit {
                date: date.to_jiff(),
                new_shares: r.try_get("new_shares")?,
                old_shares: r.try_get("old_shares")?,
            },
            revision: r.try_get("revision")?,
            history: r.try_get("history")?,
            first_seen_at: seen.to_jiff(),
            listing: match listing {
                Some(at) => Some((r.try_get("listed")?, at.to_jiff())),
                None => None,
            },
            decision: match decided {
                Some(at) => Some(Decision {
                    kind: match r.try_get("kind")? {
                        "confirmed" => Kind::Confirmed,
                        _ => Kind::Rejected,
                    },
                    listed: r.try_get("decided_listed")?,
                    member: r.try_get("member_id")?,
                    at: at.to_jiff(),
                }),
                None => None,
            },
        };
        match feeds.last_mut().filter(|f| f.security == id) {
            Some(feed) => feed.entries.push(entry),
            None => feeds.push(Feed {
                security: id,
                symbol: r.try_get("symbol")?,
                study: r.try_get("study")?,
                entries: vec![entry],
                judged: Vec::new(),
            }),
        }
    }
    let today = utc_day(now);
    for feed in &mut feeds {
        feed.judged = judge(&feed.entries, today);
    }
    Ok(feeds)
}

/// The moment of the first figure held for a security: its first fact, typed or fetched, or its
/// study, whose judgments may be on the shares of that day.
async fn first_figure(
    db: &mut PgConnection,
    security: Uuid,
) -> Result<Option<Timestamp>, sqlx::Error> {
    let first: Option<jiff_sqlx::Timestamp> = sqlx::query_scalar(
        "SELECT least((SELECT min(first_seen_at) FROM facts WHERE security_id = $1), \
           (SELECT created_at FROM studies WHERE security_id = $1))",
    )
    .bind(security)
    .fetch_one(db)
    .await?;
    Ok(first.map(|t| t.to_jiff()))
}

/// Record a feed that was read to its end, an empty one too. Under the lock of the security, and
/// before the facts of the same fetch. What it lists and nobody knew is a new entry; what it no
/// longer lists, or lists again, gets a record.
///
/// History is only what the FIRST feed lists and what is dated before the first figure: every
/// figure held is later than such a split. Any other entry waits, whatever its date: the figures
/// here may be older than it, or than its place in the feed (lead, 2026-12-20).
pub(crate) async fn add_splits(
    db: &mut PgConnection,
    security: Uuid,
    feed: &[FeedSplit],
    provider: &str,
    origin: Origin,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    let first_feed = sqlx::query(
        "INSERT INTO split_feeds (security_id, read_at) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(security)
    .bind(now.to_sqlx())
    .execute(&mut *db)
    .await?
    .rows_affected()
        == 1;
    let history_before = if first_feed {
        // The provider dates its entries; the day of a figure is that of universal time.
        Some(utc_day(first_figure(db, security).await?.unwrap_or(now)))
    } else {
        None
    };
    let known = feeds(db, Some(security), now).await?.pop();
    let known = known.map(|f| f.entries).unwrap_or_default();
    let latest = |date: Date| known.iter().rfind(|e| e.split.date == date);
    let (member, run) = match origin {
        Origin::Member(member) => (member, None),
        Origin::Run(run) => (None, Some(run)),
    };
    for split in feed {
        let before = latest(split.date);
        if before.is_some_and(|e| e.split.same_ratio(split)) {
            continue;
        }
        sqlx::query(
            "INSERT INTO splits (id, security_id, split_date, new_shares, old_shares, revision, \
             history, provider, first_seen_at, member_id, run_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(Uuid::now_v7())
        .bind(security)
        .bind(split.date.to_sqlx())
        .bind(split.new_shares)
        .bind(split.old_shares)
        .bind(before.map_or(1, |e| e.revision + 1))
        .bind(history_before.is_some_and(|day| split.date < day))
        .bind(provider)
        .bind(now.to_sqlx())
        .bind(member)
        .bind(run)
        .execute(&mut *db)
        .await?;
    }
    let listed: HashSet<Date> = feed.iter().map(|s| s.date).collect();
    for dated in known.chunk_by(|a, b| a.split.date == b.split.date) {
        let last = &dated[dated.len() - 1];
        let is = listed.contains(&last.split.date);
        let was = last.listing.is_none_or(|(listed, _)| listed);
        // A new revision is listed by itself.
        let corrected = feed
            .iter()
            .any(|s| s.date == last.split.date && !s.same_ratio(&last.split));
        if is == was || corrected {
            continue;
        }
        sqlx::query(
            "INSERT INTO split_listings (id, split_id, listed, seen_at) VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(last.id)
        .bind(is)
        .bind(now.to_sqlx())
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

/// The splits that rebase prices (E04-REQ-26), oldest first, one for each date at most.
pub(crate) async fn accepted_splits(
    db: &mut PgConnection,
    security: Uuid,
    now: Timestamp,
) -> Result<Vec<FeedSplit>, sqlx::Error> {
    let Some(feed) = feeds(db, Some(security), now).await?.pop() else {
        return Ok(Vec::new());
    };
    let used = feed.entries.into_iter().zip(feed.judged);
    Ok(used
        .filter(|(_, (_, in_use))| *in_use)
        .map(|(e, _)| e.split)
        .collect())
}

impl JobStore {
    /// Record the feed that a run read. `false` when the security is unknown.
    pub async fn record_splits(
        &self,
        run: Uuid,
        symbol: &str,
        feed: &[FeedSplit],
        provider: &str,
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        record(&self.pool, symbol, feed, provider, Origin::Run(run), now).await
    }

    /// The securities that a split suspends: their statements are held (E04-REQ-27).
    pub async fn securities_held(&self, now: Timestamp) -> Result<HashSet<Uuid>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let feeds = feeds(&mut db, None, now).await?;
        let held = feeds.iter().filter(|f| f.open().any(|o| o.suspends()));
        Ok(held.map(|f| f.security).collect())
    }
}

async fn record(
    pool: &sqlx::PgPool,
    symbol: &str,
    feed: &[FeedSplit],
    provider: &str,
    origin: Origin,
    now: Timestamp,
) -> Result<bool, StoreError> {
    let mut tx = pool.begin().await?;
    lock(&mut tx, symbol).await?;
    let Some(id) = security(&mut tx, symbol).await? else {
        return Ok(false);
    };
    add_splits(&mut tx, id, feed, provider, origin, now).await?;
    tx.commit().await?;
    Ok(true)
}

impl Store {
    /// Record the feed that a member's request read. `false` when the security is unknown.
    pub async fn record_splits(
        &self,
        symbol: &str,
        feed: &[FeedSplit],
        provider: &str,
        member: Uuid,
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        let origin = Origin::Member(Some(member));
        record(&self.pool, symbol, feed, provider, origin, now).await
    }

    /// The splits to decide of one security, or of every followed or studied one, by symbol and
    /// date (E04-REQ-28, 29).
    pub async fn open_splits(
        &self,
        symbol: Option<&str>,
        now: Timestamp,
    ) -> Result<Vec<OpenSplit>, StoreError> {
        let mut db = self.pool.acquire().await?;
        if let Some(symbol) = symbol {
            let Some(id) = security(&mut db, symbol).await? else {
                return Ok(Vec::new());
            };
            let feeds = feeds(&mut db, Some(id), now).await?;
            return Ok(feeds.iter().flat_map(Feed::open).collect());
        }
        let followed: HashSet<Uuid> = sqlx::query_scalar(
            "SELECT s.id FROM securities s \
             LEFT JOIN LATERAL (SELECT kind FROM watchlist_events v WHERE v.security_id = s.id \
               ORDER BY happened_at DESC, id DESC LIMIT 1) w ON true \
             WHERE w.kind = 'follow' OR EXISTS (SELECT FROM studies t WHERE t.security_id = s.id)",
        )
        .fetch_all(&mut *db)
        .await?
        .into_iter()
        .collect();
        let feeds = feeds(&mut db, None, now).await?;
        let shown = feeds.iter().filter(|f| followed.contains(&f.security));
        Ok(shown.flat_map(Feed::open).collect())
    }

    /// Every stored entry of a security, by date and revision.
    pub async fn splits(
        &self,
        symbol: &str,
        now: Timestamp,
    ) -> Result<Vec<StoredSplit>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let Some(id) = security(&mut db, symbol).await? else {
            return Ok(Vec::new());
        };
        let Some(feed) = feeds(&mut db, Some(id), now).await?.pop() else {
            return Ok(Vec::new());
        };
        // Apart: the job reads the entries too, and no account.
        let names: HashMap<Uuid, String> = sqlx::query_as("SELECT id, name FROM members")
            .fetch_all(&mut *db)
            .await?
            .into_iter()
            .collect();
        Ok(feed
            .entries
            .into_iter()
            .zip(feed.judged)
            .map(|(e, (state, in_use))| StoredSplit {
                id: e.id,
                split: e.split,
                revision: e.revision,
                first_seen_at: e.first_seen_at,
                state,
                in_use,
                decided: e
                    .decision
                    .and_then(|d| Some((names.get(&d.member)?.clone(), d.at))),
            })
            .collect())
    }

    /// Record that a member rejects a split that waits (E04-REQ-32). Nothing else changes.
    pub async fn reject_split(
        &self,
        split: Uuid,
        member: Uuid,
        now: Timestamp,
    ) -> Result<Rejection, StoreError> {
        let mut tx = self.pool.begin().await?;
        let found: Option<(Uuid, String)> = sqlx::query_as(
            "SELECT s.id, s.symbol FROM splits e JOIN securities s ON s.id = e.security_id \
             WHERE e.id = $1",
        )
        .bind(split)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((security, symbol)) = found else {
            return Ok(Rejection::NotWaiting);
        };
        // Neither another decision nor a correction of the feed comes between.
        lock(&mut tx, &symbol).await?;
        let feeds = feeds(&mut tx, Some(security), now).await?;
        let open = feeds.iter().flat_map(Feed::open).find(|o| o.id == split);
        let listed = match open.map(|o| (o.state, o.in_use)) {
            Some((SplitState::Waiting, _)) => true,
            Some((SplitState::Unlisted, true)) => return Ok(Rejection::InUse),
            Some((SplitState::Unlisted, false)) => false,
            Some((SplitState::Announced, _)) => return Ok(Rejection::Announced),
            _ => return Ok(Rejection::NotWaiting),
        };
        sqlx::query(
            "INSERT INTO split_decisions (id, split_id, kind, listed, member_id, decided_at) \
             VALUES ($1, $2, 'rejected', $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(split)
        .bind(listed)
        .bind(member)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Rejection::Done)
    }

    /// Record that a member confirms a split that waits, or keeps one no longer listed (story 8).
    /// Refused beside another entry of the same ratio, near enough to be the same split, that is
    /// kept or confirmed and in use: both would rescale the same figures.
    pub async fn confirm_split(
        &self,
        split: Uuid,
        member: Uuid,
        now: Timestamp,
    ) -> Result<Confirmation, StoreError> {
        let mut tx = self.pool.begin().await?;
        let found: Option<(Uuid, String)> = sqlx::query_as(
            "SELECT s.id, s.symbol FROM splits e JOIN securities s ON s.id = e.security_id \
             WHERE e.id = $1",
        )
        .bind(split)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((security, symbol)) = found else {
            return Ok(Confirmation::NotWaiting);
        };
        lock(&mut tx, &symbol).await?;
        let feeds = feeds(&mut tx, Some(security), now).await?;
        let Some(feed) = feeds.first() else {
            return Ok(Confirmation::NotWaiting);
        };
        let judged = feed.entries.iter().zip(&feed.judged);
        let Some((entry, (state, _))) = judged.clone().find(|(e, _)| e.id == split) else {
            return Ok(Confirmation::NotWaiting);
        };
        let listed = match state {
            SplitState::Waiting => true,
            SplitState::Unlisted => false,
            SplitState::Announced => return Ok(Confirmation::Announced),
            _ => return Ok(Confirmation::NotWaiting),
        };
        let beside = judged.clone().find(|(other, (state, in_use))| {
            *state == SplitState::Confirmed
                && *in_use
                && other.split.same_ratio(&entry.split)
                && near(other.split.date, entry.split.date)
        });
        if let Some((other, _)) = beside {
            return Ok(Confirmation::BesideAnother(other.split.clone()));
        }
        sqlx::query(
            "INSERT INTO split_decisions (id, split_id, kind, listed, member_id, decided_at) \
             VALUES ($1, $2, 'confirmed', $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(split)
        .bind(listed)
        .bind(member)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Confirmation::Done)
    }
}
