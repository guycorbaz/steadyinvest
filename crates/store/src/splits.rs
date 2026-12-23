//! The split feed of each security, and what members decided about its entries (E04-REQ-22 to 32).
//!
//! An entry is a security, a date and a ratio compared by value (4:2 is 2:1). [`judge`] says what
//! each one is; the database only keeps what was read and decided.

use crate::securities::{NewFact, Origin, add_facts, lock, security, see_trailing_again};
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

/// PURE (E05-REQ-78, 84): how many units one share of the day `on` counts, `None` for a share of
/// now, through the splits in use `splits`. A unit is the share of now divided by the old shares of
/// every split, so that a quantity of any day is a whole multiple of it and the quantities of two
/// days add exactly: through a 2:1 split, a share bought before it is 2 units and one bought after
/// it 1. `None` when the product does not fit.
pub fn units_per_share(splits: &[FeedSplit], on: Option<Date>) -> Option<Decimal> {
    let mut units = Decimal::ONE;
    for split in splits {
        let part = if on.is_some_and(|day| split.date > day) {
            split.new_shares
        } else {
            split.old_shares
        };
        units = units.checked_mul(part)?;
    }
    Some(units)
}

/// The decimals of a quantity of shares (E05-REQ-29, lead decision 2026-12-23), as the services
/// check them.
const QUANTITY_DECIMALS: u32 = 6;

/// PURE (E05-REQ-78, 84; lead decision 2026-12-23): a quantity in units read back on shares that
/// count `per_share` units each, to [`QUANTITY_DECIMALS`] decimals toward zero, so that a remainder
/// smaller than 0.000001 share counts as zero (10 shares through a 1:3 split, then sold 3 and
/// 0.333333, hold none); `None` when out of range.
///
/// M4 of the review of #375: a product of units out of range is left as typed by its callers; the
/// checks of an entry keep the values far below that range.
pub fn shares_of(units: Decimal, per_share: Decimal) -> Option<Decimal> {
    let shares = units.checked_div(per_share)?;
    Some(shares.round_dp_with_strategy(QUANTITY_DECIMALS, rust_decimal::RoundingStrategy::ToZero))
}

/// PURE (lead decision 2026-12-23, review of #375): whether a bank account's quantity of a security,
/// in units, counts as none: zero, or less than 0.000001 share ([`shares_of`]) on the shares of one
/// of the `bases` it is read on, each the units of one share or `None` out of range: the day of
/// the account's latest entry and the day it is read (today for what is held now). Every reading
/// of a quantity decides it here, per bank account, never on a sum.
pub fn none_left(units: Decimal, bases: &[Option<Decimal>]) -> bool {
    units.is_zero()
        || bases
            .iter()
            .flatten()
            .any(|per_share| shares_of(units, *per_share).is_some_and(|s| s.is_zero()))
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
    /// Another member holds the lock of the study (E04-REQ-96).
    Locked {
        by: String,
        since: Timestamp,
    },
    /// The study is at another version than the one the rescaled revision was made on.
    Stale,
    /// The splits in use, or the factor, are no longer those the confirmation was prepared with:
    /// the feed or another decision came between.
    Changed,
    /// No such entry, or it does not wait: history, decided, or replaced.
    NotWaiting,
    /// It applies from a later day only.
    Announced,
    /// Another entry of the same split (same ratio, dates chained within [`MOVED_WITHIN_DAYS`]
    /// days) carries a member's decision that stands, confirmed while listed or kept while not,
    /// and is in use: the member undoes nothing by mistake (lead, 2026-12-21).
    BesideAnother(FeedSplit),
    /// The study of the security is archived: it is read only until it is brought back
    /// (E03-REQ-192).
    StudyArchived,
    /// An entry of the portfolio came after the one the rescale of the holdings was prepared up
    /// to: the services prepare it again.
    PortfolioChanged,
    /// The splits in use after the decision would leave a bank account below zero at the end of a
    /// day (an entry recorded before the split was known, or in the other reading): its name, the
    /// day and what it would hold then, on the shares of that day. The member corrects the entry
    /// first (lead decision 2026-12-23).
    LeavesBelowZero {
        account: String,
        date: Date,
        left: Decimal,
    },
}

/// What a split does to per-share figures: each one becomes `value × old ÷ new` (E04-REQ-89).
/// `new` for `old` is the product of the entries that come into use over those that leave it: 2 for
/// 1 when a 2:1 split is confirmed, 1 for 1 when it replaces an entry of the same split already in
/// use, or keeps one (story 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Factor {
    pub new: Decimal,
    pub old: Decimal,
}

impl Factor {
    pub const ONE: Factor = Factor {
        new: Decimal::ONE,
        old: Decimal::ONE,
    };

    /// Nothing moves: the figures are on the new shares already.
    pub fn is_one(&self) -> bool {
        self.new == self.old
    }
}

/// What confirming (or keeping) an entry would do, read before the services fetch anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitPlan {
    pub id: Uuid,
    pub split: FeedSplit,
    pub symbol: String,
    pub study: Option<Uuid>,
    /// Waiting while listed; `false` for "keep" of an entry no longer listed.
    pub listed: bool,
    /// The entry rebased prices already: keeping it rescales nothing (story 8).
    pub in_use: bool,
    /// The splits in use once it is decided, oldest first: they rebase the yearly prices of the
    /// statements fetched for it.
    pub accepted_after: Vec<FeedSplit>,
    pub factor: Factor,
}

/// The study revision of a confirmation: the services rescaled its judgments and typed values;
/// the store moves the pins in the same transaction (E04-REQ-90 to 94).
#[derive(Debug, Clone)]
pub struct StudyRescale<'a> {
    pub study: Uuid,
    /// The version the rescaled revision was made on.
    pub expected: i32,
    /// `split:<date>:<new>:<old>:<factor new>:<factor old>`.
    pub target: &'a str,
    pub judgment: &'a str,
    pub rationale: Option<&'a str>,
    pub basis: &'a str,
    /// Each typed per-share fact that the study uses, with its value on the new shares: a new
    /// typed fact by the member takes its place, with its tag; the old one stays (INV-4).
    pub typed: Vec<(Uuid, Decimal)>,
    /// Each per-share provider fact that the study uses (review of #335, INV-2), with its tag kept:
    /// `None` when the provider restated exactly its value divided by the factor, so that the pin
    /// moves to the latest provider revision of its period, stored by this transaction; or
    /// `Some(v)`, the exact rescale of the value the member accepted, stored as a new fact that
    /// names the pinned revision and the split ([`SPLIT_RESCALE`]): the provider's other value
    /// then comes after it, and waits beside the study as new data.
    pub provider: Vec<(Uuid, Option<Decimal>)>,
}

/// The provider of a fact that a confirmed split made: the exact rescale of a fact a member
/// accepted, named by `rescaled_from` and `split_id` (review of #335).
pub const SPLIT_RESCALE: &str = "split";

/// Everything a confirmation records, in one transaction.
#[derive(Debug, Clone)]
pub struct SplitConfirmation<'a> {
    pub split: Uuid,
    pub member: Uuid,
    pub at: crate::LockTime,
    /// The factor that the services prepared the revision with; `None` takes the one found.
    pub factor: Option<Factor>,
    /// The statements fetched for it, and their provider: stored only with the decision.
    pub statements: Option<(&'a [NewFact], &'a str)>,
    pub study: Option<StudyRescale<'a>>,
    /// What it does to the holdings of the portfolio (E05-REQ-79); `None` records nothing of them.
    pub holdings: Option<HoldingsRescale>,
}

/// What a confirmation does to the holdings of its security (E05-REQ-78, 79), as the services
/// read it from the entries up to `read_up_to`: another entry since, and nothing is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoldingsRescale {
    pub read_up_to: i32,
    /// The splits in use once decided, as the lines were read with them: others, and nothing is
    /// stored.
    pub accepted_after: Vec<FeedSplit>,
    pub lines: Vec<RescaledHolding>,
}

/// One bank account's holding of the split's security on the eve of the split, before and after:
/// the quantity times the ratio, the average cost per share divided by it, exact; the cost in CHF
/// unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RescaledHolding {
    pub account: Uuid,
    pub quote_currency: String,
    pub quantity_before: Decimal,
    pub quantity_after: Decimal,
    pub average_before: Decimal,
    pub average_after: Decimal,
    pub cost_chf: Decimal,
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

/// PURE: the latest member decision of an entry's ratio on its date, whichever revision it was
/// given on: a decision holds for the ratio, in every revision of the date.
fn latest_decision(entries: &[Entry], entry: &Entry) -> Option<Decision> {
    entries
        .iter()
        .filter(|o| o.split.date == entry.split.date && o.split.same_ratio(&entry.split))
        .filter_map(|o| o.decision)
        .max_by_key(|d| d.at)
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
            let history = dated
                .iter()
                .any(|o| o.history && o.split.same_ratio(&e.split));
            (history, latest_decision(dated, e))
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
        // Confirmed while listed, or kept: the group's split is settled. A winner that the
        // provider no longer lists may have moved: the new date waits, and a member confirms it.
        let settled =
            decided_winner && winner.is_some_and(|w| judged[w].0 == SplitState::Confirmed);
        for &i in &members {
            if Some(i) == winner {
                continue;
            }
            // Another in-use candidate; an entry no longer listed that nothing uses, beside a split
            // a member decided: it is the same split, moved; or, beside a settled split, an entry
            // dated near it that nothing uses and that would still wait: it suspends nothing
            // (story 2 rule; review of #335). Only near the winner itself, never through the chain:
            // a second genuine split linked to it by a stray entry still waits (the known limit of
            // story 2); and an announced entry is never replaced in silence.
            use SplitState::{Unlisted, Waiting};
            let beside = winner.is_some_and(|w| {
                let (one, other) = (&entries[w].split, &entries[i].split);
                one.date == other.date || near(one.date, other.date)
            });
            let open = matches!(judged[i].0, Waiting | Unlisted) && !judged[i].1 && beside;
            let lone = judged[i] == (SplitState::Unlisted, false) && decided_winner;
            if judged[i].1 || lone || (open && settled) {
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
    feeds_known(db, security, now, false).await
}

/// [`feeds`], with `known`: only what was known at `now`, the entries first seen, the listings
/// seen and the decisions taken by then (E01-REQ-37, a validation read again on its own shares).
async fn feeds_known(
    db: &mut PgConnection,
    security: Option<Uuid>,
    now: Timestamp,
    known: bool,
) -> Result<Vec<Feed>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT e.id, e.security_id, e.split_date, e.new_shares, e.old_shares, e.revision, \
         e.history, e.first_seen_at, s.symbol, t.id AS study, g.listed, g.seen_at, \
         d.kind, d.listed AS decided_listed, d.member_id, d.decided_at \
         FROM splits e JOIN securities s ON s.id = e.security_id \
         LEFT JOIN studies t ON t.security_id = s.id \
         LEFT JOIN LATERAL (SELECT listed, seen_at FROM split_listings x \
           WHERE x.split_id = e.id AND (NOT $2 OR x.seen_at <= $3) \
           ORDER BY seen_at DESC, id DESC LIMIT 1) g ON true \
         LEFT JOIN LATERAL (SELECT kind, listed, member_id, decided_at FROM split_decisions x \
           WHERE x.split_id = e.id AND (NOT $2 OR x.decided_at <= $3) \
           ORDER BY decided_at DESC, id DESC LIMIT 1) d ON true \
         WHERE ($1::uuid IS NULL OR e.security_id = $1) AND (NOT $2 OR e.first_seen_at <= $3) \
         ORDER BY s.symbol, e.split_date, e.revision",
    )
    .bind(security)
    .bind(known)
    .bind(now.to_sqlx())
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
    accepted_splits_known(db, security, now, false).await
}

/// [`accepted_splits`]; with `known`, as they were known at `now` ([`feeds_known`]).
pub(crate) async fn accepted_splits_known(
    db: &mut PgConnection,
    security: Uuid,
    now: Timestamp,
    known: bool,
) -> Result<Vec<FeedSplit>, sqlx::Error> {
    let Some(feed) = feeds_known(db, Some(security), now, known).await?.pop() else {
        return Ok(Vec::new());
    };
    let used = feed.entries.into_iter().zip(feed.judged);
    Ok(used
        .filter(|(_, (_, in_use))| *in_use)
        .map(|(e, _)| e.split)
        .collect())
}

/// One reading of a security's splits once a member decides those that wait (E05-REQ-82): the
/// splits in use then, oldest first, and the waiting entry it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WaitingReading {
    pub waiting: FeedSplit,
    pub splits: Vec<FeedSplit>,
}

/// The splits in use of a security once a member confirms its splits that wait, each alone and
/// all together, as [`judge`] reads them: a corrected ratio or a moved date replaces the entry in
/// use, it is never added beside it. Empty when nothing waits; an announced split waits from its
/// day only.
pub(crate) async fn waiting_readings(
    db: &mut PgConnection,
    security: Uuid,
    now: Timestamp,
) -> Result<Vec<WaitingReading>, sqlx::Error> {
    let Some(feed) = feeds(db, Some(security), now).await?.pop() else {
        return Ok(Vec::new());
    };
    Ok(readings_of(&feed.entries, &feed.judged, now))
}

/// PURE: [`waiting_readings`] of the entries of one security, judged.
fn readings_of(
    entries: &[Entry],
    judged: &[(SplitState, bool)],
    now: Timestamp,
) -> Vec<WaitingReading> {
    use SplitState::{Unlisted, Waiting};
    let pending: Vec<usize> = (0..entries.len())
        .filter(|&i| matches!(judged[i].0, Waiting | Unlisted) && !judged[i].1)
        .collect();
    let confirm = |decided: &mut [Entry], i: usize| {
        decided[i].decision = Some(Decision {
            kind: Kind::Confirmed,
            listed: judged[i].0 == Waiting,
            member: Uuid::nil(),
            at: now,
        });
    };
    let in_use = |decided: &[Entry]| -> Vec<FeedSplit> {
        decided
            .iter()
            .zip(judge(decided, utc_day(now)))
            .filter(|(_, (_, used))| *used)
            .map(|(e, _)| e.split.clone())
            .collect()
    };
    let mut found: Vec<WaitingReading> = Vec::new();
    let mut add = |reading: WaitingReading| {
        if !found.iter().any(|f| f.splits == reading.splits) {
            found.push(reading);
        }
    };
    for &i in &pending {
        let mut decided = entries.to_vec();
        confirm(&mut decided, i);
        add(WaitingReading {
            waiting: entries[i].split.clone(),
            splits: in_use(&decided),
        });
    }
    if let [first, _, ..] = pending[..] {
        let mut decided = entries.to_vec();
        for &i in &pending {
            confirm(&mut decided, i);
        }
        add(WaitingReading {
            waiting: entries[first].split.clone(),
            splits: in_use(&decided),
        });
    }
    found
}

/// The splits in use of a security, each with the moment a member decided it (confirmed or kept),
/// `None` for a history entry nobody decided (review of #335: the basis of a trailing EPS).
pub(crate) async fn decided_splits(
    db: &mut PgConnection,
    security: Uuid,
    now: Timestamp,
    known: bool,
) -> Result<Vec<(FeedSplit, Option<Timestamp>)>, sqlx::Error> {
    let Some(feed) = feeds_known(db, Some(security), now, known).await?.pop() else {
        return Ok(Vec::new());
    };
    // The decision of the ratio on that date, as `judge` reads it: the revision in use may be a
    // later one than the revision a member decided (review of #335).
    let used = feed.entries.iter().zip(&feed.judged);
    Ok(used
        .filter(|(_, (_, in_use))| *in_use)
        .map(|(e, _)| {
            let decided = latest_decision(&feed.entries, e)
                .filter(|d| d.kind == Kind::Confirmed)
                .map(|d| d.at);
            (e.split.clone(), decided)
        })
        .collect())
}

/// The security of a split entry and its symbol.
async fn security_of_split(
    db: &mut PgConnection,
    split: Uuid,
) -> Result<Option<(Uuid, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT s.id, s.symbol FROM splits e JOIN securities s ON s.id = e.security_id \
         WHERE e.id = $1",
    )
    .bind(split)
    .fetch_optional(db)
    .await
}

/// PURE: the factor between the entries in use before a decision and those after it, `None` when
/// the product does not fit.
fn factor_between(
    entries: &[Entry],
    before: &[(SplitState, bool)],
    after: &[(SplitState, bool)],
) -> Option<Factor> {
    let mut factor = Factor::ONE;
    for ((entry, (_, was)), (_, is)) in entries.iter().zip(before).zip(after) {
        let (new, old) = match (was, is) {
            (false, true) => (entry.split.new_shares, entry.split.old_shares),
            (true, false) => (entry.split.old_shares, entry.split.new_shares),
            _ => continue,
        };
        factor = Factor {
            new: factor.new.checked_mul(new)?,
            old: factor.old.checked_mul(old)?,
        };
    }
    // An entry that replaces another of the same ratio moves nothing: 2 for 2 is 1 for 1.
    Some(if factor.is_one() { Factor::ONE } else { factor })
}

/// PURE: what confirming or keeping the entry `split` of a feed does, judged as if the member's
/// decision were recorded `now`. The symbol is left empty.
fn planned(
    feed: &Feed,
    split: Uuid,
    member: Uuid,
    now: Timestamp,
) -> Result<SplitPlan, Confirmation> {
    let judged = feed.entries.iter().zip(&feed.judged);
    let Some(place) = feed.entries.iter().position(|e| e.id == split) else {
        return Err(Confirmation::NotWaiting);
    };
    let entry = &feed.entries[place];
    let (state, in_use) = feed.judged[place];
    let listed = match state {
        SplitState::Waiting => true,
        SplitState::Unlisted => false,
        SplitState::Announced => return Err(Confirmation::Announced),
        _ => return Err(Confirmation::NotWaiting),
    };
    let beside = judged.clone().find(|(other, (state, in_use))| {
        *state == SplitState::Confirmed
            && *in_use
            && other.split.same_ratio(&entry.split)
            && near(other.split.date, entry.split.date)
    });
    if let Some((other, _)) = beside {
        return Err(Confirmation::BesideAnother(other.split.clone()));
    }
    let mut decided = feed.entries.clone();
    decided[place].decision = Some(Decision {
        kind: Kind::Confirmed,
        listed,
        member,
        at: now,
    });
    let after = judge(&decided, utc_day(now));
    let factor =
        factor_between(&feed.entries, &feed.judged, &after).ok_or(Confirmation::Changed)?;
    let accepted_after = decided
        .iter()
        .zip(&after)
        .filter(|(_, (_, in_use))| *in_use)
        .map(|(e, _)| e.split.clone())
        .collect();
    Ok(SplitPlan {
        id: split,
        split: entry.split.clone(),
        symbol: String::new(),
        study: feed.study,
        listed,
        in_use,
        accepted_after,
        factor,
    })
}

/// [`Confirmation::LeavesBelowZero`] when the splits in use `after` a decision leave a bank account
/// below zero at the end of a day.
async fn below_zero(
    db: &mut PgConnection,
    security: Uuid,
    after: &[FeedSplit],
) -> Result<Option<Confirmation>, sqlx::Error> {
    let found = crate::portfolio::below_zero_with(db, security, after).await?;
    Ok(found.map(|b| Confirmation::LeavesBelowZero {
        account: b.account,
        date: b.date,
        left: b.left,
    }))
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

    /// The splits to decide of one security, or of every followed, studied or held one, by symbol
    /// and date (E04-REQ-28, 29, E05-REQ-92).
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
             WHERE w.kind = 'follow' OR EXISTS (SELECT FROM studies t WHERE t.security_id = s.id \
               AND NOT EXISTS (SELECT FROM archived_studies a WHERE a.study_id = t.id)) \
             OR EXISTS (SELECT FROM held_securities h WHERE h.security_id = s.id)",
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

    /// What confirming or keeping an entry would do: refused as the confirmation itself would be.
    pub async fn split_plan(
        &self,
        split: Uuid,
        member: Uuid,
        now: Timestamp,
    ) -> Result<Result<SplitPlan, Confirmation>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let Some((security, symbol)) = security_of_split(&mut db, split).await? else {
            return Ok(Err(Confirmation::NotWaiting));
        };
        let feeds = feeds(&mut db, Some(security), now).await?;
        let Some(feed) = feeds.first() else {
            return Ok(Err(Confirmation::NotWaiting));
        };
        let plan = match planned(feed, split, member, now) {
            Ok(plan) => plan,
            Err(refused) => return Ok(Err(refused)),
        };
        // Refused before anything is fetched, as the confirmation itself would be.
        if let Some(below) = below_zero(&mut db, security, &plan.accepted_after).await? {
            return Ok(Err(below));
        }
        Ok(Ok(SplitPlan { symbol, ..plan }))
    }

    /// Record that a member confirms a split that waits, or keeps one no longer listed (story 8).
    /// Refused beside another entry of the same ratio, near enough to be the same split, that is
    /// kept or confirmed and in use: both would rescale the same figures. Nothing else is stored.
    pub async fn confirm_split(
        &self,
        split: Uuid,
        member: Uuid,
        now: Timestamp,
    ) -> Result<Confirmation, StoreError> {
        let at = crate::LockTime {
            now,
            idle: jiff::SignedDuration::from_mins(15),
            gap: jiff::SignedDuration::ZERO,
        };
        self.confirm_split_with(&SplitConfirmation {
            split,
            member,
            at,
            factor: None,
            statements: None,
            study: None,
            holdings: None,
        })
        .await
    }

    /// Record a confirmation, the statements fetched for it and the rescaled revision of the study,
    /// in one transaction under the lock of the security (E04-REQ-84, 90 to 94, 96). The decision,
    /// the splits in use and the factor are checked again first: nothing is stored when they
    /// changed, when another member holds the lock of the study, or on another version.
    pub async fn confirm_split_with(
        &self,
        confirmation: &SplitConfirmation<'_>,
    ) -> Result<Confirmation, StoreError> {
        let SplitConfirmation {
            split,
            member,
            at,
            factor,
            statements,
            study,
            holdings,
        } = confirmation;
        let now = at.now;
        let mut tx = self.pool.begin().await?;
        // The lock of the portfolio before the lock of the security, as a portfolio change takes
        // them: no entry comes between the rescale of the holdings and the decision (E05-REQ-79).
        crate::portfolio::lock(&mut tx).await?;
        let Some((security, symbol)) = security_of_split(&mut tx, *split).await? else {
            return Ok(Confirmation::NotWaiting);
        };
        // Neither another decision nor a correction of the feed comes between.
        lock(&mut tx, &symbol).await?;
        let feeds = feeds(&mut tx, Some(security), now).await?;
        let Some(feed) = feeds.first() else {
            return Ok(Confirmation::NotWaiting);
        };
        let plan = match planned(feed, *split, *member, now) {
            Ok(plan) => plan,
            Err(refused) => return Ok(refused),
        };
        // No bank account below zero on any day with the splits in use after the decision
        // (E05-REQ-32, 79): the member corrects the entry first.
        if let Some(below) = below_zero(&mut tx, security, &plan.accepted_after).await? {
            return Ok(below);
        }
        if factor.is_some_and(|f| f != plan.factor) {
            return Ok(Confirmation::Changed);
        }
        // A study made or gone during the fetch: the services prepared another confirmation.
        if factor.is_some() && plan.study != study.as_ref().map(|r| r.study) {
            return Ok(Confirmation::Changed);
        }
        if let Some(rescale) = study {
            let written = crate::studies::add_split_revision(
                &mut tx,
                security,
                *split,
                rescale,
                *member,
                *at,
                *statements,
            )
            .await?;
            if let Err(refused) = written {
                return Ok(refused);
            }
        } else if let Some((facts, provider)) = statements {
            add_facts(
                &mut tx,
                security,
                facts,
                provider,
                Origin::Member(Some(*member)),
                now,
            )
            .await?;
        }
        // The trailing EPS of this fetch is on the new shares, also when a run stored the same
        // value before the confirmation (review of #335).
        let day = feed
            .entries
            .iter()
            .find(|e| e.id == *split)
            .map(|e| e.split.date);
        if let (Some((facts, provider)), Some(day)) = (statements, day) {
            let origin = Origin::Member(Some(*member));
            see_trailing_again(&mut tx, security, facts, provider, origin, now, day).await?;
        }
        if let Some(rescale) = holdings {
            if rescale.accepted_after != plan.accepted_after {
                return Ok(Confirmation::Changed);
            }
            if crate::portfolio::latest_number(&mut tx).await? != rescale.read_up_to {
                return Ok(Confirmation::PortfolioChanged);
            }
        }
        let decision = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO split_decisions (id, split_id, kind, listed, member_id, decided_at) \
             VALUES ($1, $2, 'confirmed', $3, $4, $5)",
        )
        .bind(decision)
        .bind(split)
        .bind(plan.listed)
        .bind(member)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        for line in holdings.iter().flat_map(|h| &h.lines) {
            sqlx::query(
                "INSERT INTO portfolio_split_rescales (id, decision_id, bank_account_id, \
                 security_id, quote_currency, quantity_before, quantity_after, average_before, \
                 average_after, cost_chf) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            )
            .bind(Uuid::now_v7())
            .bind(decision)
            .bind(line.account)
            .bind(security)
            .bind(&line.quote_currency)
            .bind(line.quantity_before)
            .bind(line.quantity_after)
            .bind(line.average_before)
            .bind(line.average_after)
            .bind(line.cost_chf)
            .execute(&mut *tx)
            .await?;
        }
        // The splits in use changed: whether the portfolio holds the security may have too.
        crate::portfolio::note_held(&mut tx, &[security], now).await?;
        tx.commit().await?;
        Ok(Confirmation::Done)
    }
}
