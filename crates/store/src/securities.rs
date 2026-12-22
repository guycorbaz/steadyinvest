//! Securities, their facts and the watchlist. Records are added, never changed (INV-4).

use crate::splits::{FeedSplit, accepted_splits, add_splits};
use crate::studies::{TYPED, YEARLY_KINDS};
use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use sqlx::{PgConnection, Row};
use std::collections::HashMap;
use uuid::Uuid;

/// One fetch of a security at a time: two would number the same revision twice.
const LOCK_SECURITY: i32 = 7_305_815;

/// What the provider says of a company.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub name: Option<String>,
    pub exchange: Option<String>,
    pub quote_currency: String,
    pub statement_currency: Option<String>,
    pub provider: String,
    /// The provider's code when it quotes in hundredths (`GBX`…); prices are already converted.
    pub listing_subunit: Option<String>,
}

/// A fact as a fetch gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFact {
    pub kind: String,
    pub period: String,
    pub value: Decimal,
    pub currency: String,
}

/// A stored fact, one of its revisions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub id: Uuid,
    pub kind: String,
    pub period: String,
    pub revision: i32,
    pub value: Decimal,
    pub currency: String,
    pub provider: String,
    pub first_seen_at: Timestamp,
    /// The member who asked for the fetch that brought it; `None` before anyone was recorded.
    pub author: Option<String>,
}

/// The latest price of a security, with its session date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Price {
    pub value: Decimal,
    pub currency: String,
    pub session_date: String,
}

/// One line of the watchlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchLine {
    pub symbol: String,
    pub profile: Option<Profile>,
    pub price: Option<Price>,
    /// The member who added it, and when; for a studied security that nobody added, who
    /// created its study, and when.
    pub followed_by: String,
    pub followed_at: Timestamp,
    /// Its study, when it has one, archived or not: a followed security keeps its row and its
    /// link (E03-REQ-195, 203).
    pub study: Option<Uuid>,
    /// That study is archived (E03-REQ-195).
    pub study_archived: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchChange {
    Done,
    /// No fetch brought this symbol.
    UnknownSecurity,
    /// Already as asked: nothing is recorded.
    Unchanged,
}

pub(crate) async fn lock(db: &mut PgConnection, symbol: &str) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
        .bind(LOCK_SECURITY)
        .bind(symbol)
        .execute(db)
        .await?;
    Ok(())
}

pub(crate) async fn latest_profile(
    db: &mut PgConnection,
    security: Uuid,
) -> Result<Option<Profile>, sqlx::Error> {
    profile_up_to(db, security, None).await
}

/// The latest profile of a security seen up to a moment (all of them with `None`): the profile
/// that an earlier revision of a study was read with (E03-REQ-114).
pub(crate) async fn profile_up_to(
    db: &mut PgConnection,
    security: Uuid,
    up_to: Option<Timestamp>,
) -> Result<Option<Profile>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT name, exchange, quote_currency, statement_currency, provider, listing_subunit \
         FROM security_profiles WHERE security_id = $1 \
         AND ($2::timestamptz IS NULL OR seen_at <= $2) ORDER BY seen_at DESC, id DESC LIMIT 1",
    )
    .bind(security)
    .bind(up_to.map(|t| t.to_sqlx()))
    .fetch_optional(db)
    .await?;
    row.map(|r| {
        Ok(Profile {
            name: r.try_get("name")?,
            exchange: r.try_get("exchange")?,
            quote_currency: r.try_get("quote_currency")?,
            statement_currency: r.try_get("statement_currency")?,
            provider: r.try_get("provider")?,
            listing_subunit: r.try_get("listing_subunit")?,
        })
    })
    .transpose()
}

pub(crate) async fn security(
    db: &mut PgConnection,
    symbol: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM securities WHERE symbol = $1")
        .bind(symbol)
        .fetch_optional(db)
        .await
}

/// Whether the security of `$id` (an SQL expression) is on the watchlist: followed, or studied by a
/// study that is not archived and not removed there since its study (E03-REQ-12, as amended by
/// E03-REQ-195).
macro_rules! listed_sql {
    ($id:literal) => {
        concat!(
            "coalesce((SELECT kind = 'follow' OR (t.created_at > e.happened_at \
             AND NOT EXISTS (SELECT FROM archived_studies a WHERE a.study_id = t.id)) \
             FROM watchlist_events e LEFT JOIN studies t ON t.security_id = e.security_id \
             WHERE e.security_id = ",
            $id,
            " ORDER BY e.happened_at DESC, e.id DESC LIMIT 1), \
             EXISTS (SELECT FROM studies t WHERE t.security_id = ",
            $id,
            " AND NOT EXISTS (SELECT FROM archived_studies a WHERE a.study_id = t.id)))"
        )
    };
}
pub(crate) use listed_sql;

/// Whether this security is on the watchlist now.
pub(crate) async fn listed(db: &mut PgConnection, id: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(concat!("SELECT ", listed_sql!("$1")))
        .bind(id)
        .fetch_one(db)
        .await
}

/// Add a security to the watchlist (`follow`) or remove it there, with the member and the moment.
pub(crate) async fn add_watch_event(
    db: &mut PgConnection,
    id: Uuid,
    member: Uuid,
    follow: bool,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO watchlist_events (id, security_id, member_id, kind, happened_at) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::now_v7())
    .bind(id)
    .bind(member)
    .bind(if follow { "follow" } else { "remove" })
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(())
}

pub(crate) async fn insert_security(
    db: &mut PgConnection,
    symbol: &str,
    now: Timestamp,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO securities (id, symbol, created_at) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(symbol)
        .bind(now.to_sqlx())
        .execute(db)
        .await?;
    Ok(id)
}

/// Who brought a fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    /// A member's fetch; `None` in tests that name nobody.
    Member(Option<Uuid>),
    Run(Uuid),
}

/// Add a new revision of each fact whose value or currency changed; an unchanged fact adds nothing.
/// A yearly figure is compared with the latest revision that a provider gave, not with one that a
/// member typed: a typed figure fetched again unchanged is no restated figure, which would wait
/// beside the study at every fetch (E04-REQ-65). A price keeps the latest revision, typed or not.
pub(crate) async fn add_facts(
    db: &mut PgConnection,
    security: Uuid,
    facts: &[NewFact],
    provider: &str,
    origin: Origin,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    let (member, run) = match origin {
        Origin::Member(member) => (member, None),
        Origin::Run(run) => (None, Some(run)),
    };
    let rows = sqlx::query(
        "SELECT DISTINCT ON (kind, period) kind, period, revision, value, currency, \
         max(revision) OVER (PARTITION BY kind, period) AS last \
         FROM facts WHERE security_id = $1 AND (provider <> $2 OR NOT (kind = ANY($3))) \
         ORDER BY kind, period, revision DESC",
    )
    .bind(security)
    .bind(TYPED)
    .bind(&YEARLY_KINDS[..])
    .fetch_all(&mut *db)
    .await?;
    let mut latest = HashMap::new();
    for r in rows {
        let key: (String, String) = (r.try_get("kind")?, r.try_get("period")?);
        let value: (i32, Decimal, String) = (
            r.try_get("last")?,
            r.try_get("value")?,
            r.try_get("currency")?,
        );
        latest.insert(key, value);
    }
    // The latest typed revision of each yearly figure. One that only a member typed has no
    // provider revision to compare with: the fetched one comes after the typed ones.
    let typed: Vec<(String, String, i32, Decimal, String)> = sqlx::query_as(
        "SELECT DISTINCT ON (kind, period) kind, period, revision, value, currency FROM facts \
         WHERE security_id = $1 AND provider = $2 AND kind = ANY($3) \
         ORDER BY kind, period, revision DESC",
    )
    .bind(security)
    .bind(TYPED)
    .bind(&YEARLY_KINDS[..])
    .fetch_all(&mut *db)
    .await?;
    let typed: HashMap<(String, String), (i32, Decimal, String)> = typed
        .into_iter()
        .map(|(kind, period, last, value, currency)| ((kind, period), (last, value, currency)))
        .collect();
    for fact in facts {
        let key = (fact.kind.clone(), fact.period.clone());
        let (last_typed, typed_value) = typed
            .get(&key)
            .map_or((0, None), |(r, v, c)| (*r, Some((v, c))));
        let provider_revision = latest.get(&key).map_or(0, |(r, _, _)| *r);
        // A provider that now says what a member typed after its latest revision: the typed
        // figure in use already holds the value, and nothing is new.
        if last_typed > provider_revision
            && typed_value.is_some_and(|(v, c)| *v == fact.value && *c == fact.currency)
        {
            continue;
        }
        let revision = match latest.get(&key) {
            // Decimal equality is by value: 1.50 and 1.5 are one fact.
            Some((_, value, currency)) if *value == fact.value && *currency == fact.currency => {
                continue;
            }
            Some((revision, _, _)) => (*revision).max(last_typed) + 1,
            None => last_typed + 1,
        };
        sqlx::query(
            "INSERT INTO facts (id, security_id, kind, period, revision, value, currency, \
             provider, first_seen_at, member_id, run_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(Uuid::now_v7())
        .bind(security)
        .bind(&fact.kind)
        .bind(&fact.period)
        .bind(revision)
        .bind(fact.value)
        .bind(&fact.currency)
        .bind(provider)
        .bind(now.to_sqlx())
        .bind(member)
        .bind(run)
        .execute(&mut *db)
        .await?;
        latest.insert(key, (revision, fact.value, fact.currency.clone()));
    }
    Ok(())
}

/// Record again, as seen `now`, a trailing EPS that this fetch brings with the value and currency of
/// its latest revision, which `add_facts` drops as unchanged. A confirmed split reads a trailing
/// EPS first seen after the split day on the new shares only from a revision seen at or after the
/// confirmation: a run that brought the restated value before it would otherwise leave it out
/// until the next quarter (review of #335). Only a latest revision seen after `split_day` is
/// recorded again: one seen on or before it is on the old shares (review of #336). Called after `add_facts`, in the same transaction.
pub(crate) async fn see_trailing_again(
    db: &mut PgConnection,
    security: Uuid,
    facts: &[NewFact],
    provider: &str,
    origin: Origin,
    now: Timestamp,
    split_day: jiff::civil::Date,
) -> Result<(), sqlx::Error> {
    let (member, run) = match origin {
        Origin::Member(member) => (member, None),
        Origin::Run(run) => (None, Some(run)),
    };
    for fact in facts.iter().filter(|f| f.kind == "trailing_eps") {
        let latest: Option<(i32, Decimal, String, jiff_sqlx::Timestamp)> = sqlx::query_as(
            "SELECT revision, value, currency, first_seen_at FROM facts \
             WHERE security_id = $1 AND kind = $2 AND period = $3 \
             ORDER BY revision DESC LIMIT 1",
        )
        .bind(security)
        .bind(&fact.kind)
        .bind(&fact.period)
        .fetch_optional(&mut *db)
        .await?;
        let Some((revision, value, currency, seen)) = latest else {
            continue;
        };
        let seen = seen.to_jiff();
        // Seen on or before the day of the split, the value is on the old shares: an equal fetch
        // only says that the provider has not restated it yet, and it stays divided.
        let after_split = jiff::tz::TimeZone::UTC.to_datetime(seen).date() > split_day;
        if seen >= now || !after_split || value != fact.value || currency != fact.currency {
            continue;
        }
        sqlx::query(
            "INSERT INTO facts (id, security_id, kind, period, revision, value, currency, \
             provider, first_seen_at, member_id, run_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(Uuid::now_v7())
        .bind(security)
        .bind(&fact.kind)
        .bind(&fact.period)
        .bind(revision + 1)
        .bind(fact.value)
        .bind(&fact.currency)
        .bind(provider)
        .bind(now.to_sqlx())
        .bind(member)
        .bind(run)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

/// Add a figure that a member typed, as the next revision of its kind and period, whatever the
/// value before it: the member is its source (E03-REQ-44). Its identifier.
pub(crate) async fn add_typed_fact(
    db: &mut PgConnection,
    security: Uuid,
    fact: &NewFact,
    provider: &str,
    member: Uuid,
    now: Timestamp,
) -> Result<Uuid, sqlx::Error> {
    let last: Option<i32> = sqlx::query_scalar(
        "SELECT max(revision) FROM facts WHERE security_id = $1 AND kind = $2 AND period = $3",
    )
    .bind(security)
    .bind(&fact.kind)
    .bind(&fact.period)
    .fetch_one(&mut *db)
    .await?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO facts (id, security_id, kind, period, revision, value, currency, provider, \
         first_seen_at, member_id) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(security)
    .bind(&fact.kind)
    .bind(&fact.period)
    .bind(last.unwrap_or(0) + 1)
    .bind(fact.value)
    .bind(&fact.currency)
    .bind(provider)
    .bind(now.to_sqlx())
    .bind(member)
    .execute(db)
    .await?;
    Ok(id)
}

fn fact(r: &sqlx::postgres::PgRow) -> Result<Fact, sqlx::Error> {
    let at: jiff_sqlx::Timestamp = r.try_get("first_seen_at")?;
    Ok(Fact {
        id: r.try_get("id")?,
        kind: r.try_get("kind")?,
        period: r.try_get("period")?,
        revision: r.try_get("revision")?,
        value: r.try_get("value")?,
        currency: r.try_get("currency")?,
        provider: r.try_get("provider")?,
        first_seen_at: at.to_jiff(),
        author: r.try_get("author")?,
    })
}

/// Every revision of every fact of a security, in order, with the name of who brought it.
pub(crate) async fn facts_of(
    db: &mut PgConnection,
    security: Uuid,
) -> Result<Vec<Fact>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT f.*, m.name AS author FROM facts f LEFT JOIN members m ON m.id = f.member_id \
         WHERE f.security_id = $1 ORDER BY f.kind, f.period, f.revision",
    )
    .bind(security)
    .fetch_all(db)
    .await?;
    rows.iter().map(fact).collect()
}

/// The facts that a study is read with, known at `at` (now with `None`): every revision of its
/// figures, and of the daily closes only the latest, in order. Years of closes would otherwise be
/// read at each opening.
pub(crate) async fn facts_of_study(
    db: &mut PgConnection,
    security: Uuid,
    at: Option<Timestamp>,
) -> Result<Vec<Fact>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT f.*, m.name AS author FROM facts f LEFT JOIN members m ON m.id = f.member_id \
         WHERE f.security_id = $1 AND ($2::timestamptz IS NULL OR f.first_seen_at <= $2) \
         AND (f.kind <> 'price' OR f.id = (SELECT p.id FROM facts p WHERE p.security_id = $1 \
           AND p.kind = 'price' AND ($2::timestamptz IS NULL OR p.first_seen_at <= $2) \
           ORDER BY p.period DESC, p.revision DESC LIMIT 1)) \
         ORDER BY f.kind, f.period, f.revision",
    )
    .bind(security)
    .bind(at.map(|t| t.to_sqlx()))
    .fetch_all(db)
    .await?;
    rows.iter().map(fact).collect()
}

/// Lock a security, created on its first fetch, record its split feed when one was read, and give
/// the splits that rebase its prices.
async fn add_feed(
    db: &mut PgConnection,
    symbol: &str,
    feed: Option<&[FeedSplit]>,
    provider: &str,
    origin: Origin,
    now: Timestamp,
) -> Result<(Uuid, Vec<FeedSplit>), sqlx::Error> {
    lock(db, symbol).await?;
    let id = match security(db, symbol).await? {
        Some(id) => id,
        None => insert_security(db, symbol, now).await?,
    };
    if let Some(feed) = feed {
        add_splits(db, id, feed, provider, origin, now).await?;
    }
    Ok((id, accepted_splits(db, id, now).await?))
}

/// Add the profile when it differs from the latest one.
pub(crate) async fn add_profile(
    db: &mut PgConnection,
    security: Uuid,
    profile: &Profile,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    if latest_profile(db, security).await?.as_ref() == Some(profile) {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO security_profiles (id, security_id, name, exchange, quote_currency, \
         statement_currency, provider, seen_at, listing_subunit) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(Uuid::now_v7())
    .bind(security)
    .bind(&profile.name)
    .bind(&profile.exchange)
    .bind(&profile.quote_currency)
    .bind(&profile.statement_currency)
    .bind(&profile.provider)
    .bind(now.to_sqlx())
    .bind(&profile.listing_subunit)
    .execute(db)
    .await?;
    Ok(())
}

impl Store {
    /// Store a fetch: the security on its first fetch, the profile when it changed, and a new
    /// revision of each fact whose value or currency changed (E03-REQ-09, E03-REQ-10). `member` is
    /// who asked for it.
    pub async fn record_fetch(
        &self,
        symbol: &str,
        profile: &Profile,
        facts: &[NewFact],
        member: Option<Uuid>,
        now: Timestamp,
    ) -> Result<Uuid, StoreError> {
        let facts = |_: &[FeedSplit]| Ok::<_, StoreError>((profile.clone(), facts.to_vec()));
        self.record_company(symbol, None, &profile.provider, member, now, facts)
            .await
            .map(|(id, _)| id)
    }

    /// [`Self::record_fetch`] with the split feed of the same fetch: its new entries are recorded
    /// first, then `figures` gives the profile and the facts from the splits that rebase prices
    /// (E04-REQ-26). When it refuses, nothing is stored.
    pub async fn record_company<E: From<StoreError>>(
        &self,
        symbol: &str,
        feed: Option<&[FeedSplit]>,
        provider: &str,
        member: Option<Uuid>,
        now: Timestamp,
        figures: impl FnOnce(&[FeedSplit]) -> Result<(Profile, Vec<NewFact>), E>,
    ) -> Result<(Uuid, Profile), E> {
        let failed = |e: sqlx::Error| E::from(StoreError::from(e));
        let mut tx = self.pool.begin().await.map_err(failed)?;
        let origin = Origin::Member(member);
        let (id, accepted) = add_feed(&mut tx, symbol, feed, provider, origin, now)
            .await
            .map_err(failed)?;
        let (profile, facts) = figures(&accepted)?;
        add_profile(&mut tx, id, &profile, now)
            .await
            .map_err(failed)?;
        add_facts(&mut tx, id, &facts, &profile.provider, origin, now)
            .await
            .map_err(failed)?;
        sqlx::query(
            "INSERT INTO security_fetches (id, security_id, member_id, fetched_at) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(member)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await
        .map_err(failed)?;
        tx.commit().await.map_err(failed)?;
        Ok((id, profile))
    }

    /// Store facts of a security that a fetch already brought, such as a new price (E03-REQ-27).
    /// `false` when no fetch brought the security.
    pub async fn record_facts(
        &self,
        symbol: &str,
        facts: &[NewFact],
        provider: &str,
        member: Option<Uuid>,
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        let mut tx = self.pool.begin().await?;
        lock(&mut tx, symbol).await?;
        let Some(id) = security(&mut tx, symbol).await? else {
            return Ok(false);
        };
        add_facts(&mut tx, id, facts, provider, Origin::Member(member), now).await?;
        tx.commit().await?;
        Ok(true)
    }

    /// The latest profile of a fetched security.
    pub async fn profile(&self, symbol: &str) -> Result<Option<Profile>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let Some(id) = security(&mut db, symbol).await? else {
            return Ok(None);
        };
        Ok(latest_profile(&mut db, id).await?)
    }

    /// The closes of each of these securities, by security, oldest session first: the latest
    /// revision of each session that the provider brought (E05-REQ-46, 94; lead decision
    /// 2026-12-22: the portfolio values provider closes only). The prices that a member typed in a
    /// study stand in only for a security that has no close at all; they carry their provider
    /// `member` and their author. A security never priced is absent. The latest of them is the
    /// close of the Portfolio page, those of a day or before the close of a point of its chart.
    pub async fn price_history(
        &self,
        securities: &[Uuid],
    ) -> Result<HashMap<Uuid, Vec<Fact>>, StoreError> {
        let rows = sqlx::query(
            "SELECT DISTINCT ON (f.security_id, (f.provider = $2), f.period) f.*, \
             m.name AS author FROM facts f \
             LEFT JOIN members m ON m.id = f.member_id \
             WHERE f.security_id = ANY($1) AND f.kind = 'price' \
             ORDER BY f.security_id, (f.provider = $2), f.period, f.revision DESC",
        )
        .bind(securities)
        .bind(TYPED)
        .fetch_all(&self.pool)
        .await?;
        let mut found: HashMap<Uuid, Vec<Fact>> = HashMap::new();
        for r in &rows {
            let security: Uuid = r.try_get("security_id")?;
            let fact = fact(r)?;
            let closes = found.entry(security).or_default();
            // The provider's closes come first: a typed price joins only a security without any.
            if fact.provider == TYPED && closes.iter().any(|c| c.provider != TYPED) {
                continue;
            }
            closes.push(fact);
        }
        Ok(found)
    }

    /// E05-REQ-69 — when this installation first stored a close of the provider for each session
    /// of these securities: the moment of its first revision, by security and period. A trailing
    /// stop starts from the latest session first stored when it was set, whichever revision gives
    /// that close its value (lead decision 2026-12-23).
    pub async fn closes_first_seen(
        &self,
        securities: &[Uuid],
    ) -> Result<HashMap<Uuid, HashMap<String, Timestamp>>, StoreError> {
        let rows = sqlx::query(
            "SELECT security_id, period, min(first_seen_at) AS first_seen_at FROM facts \
             WHERE security_id = ANY($1) AND kind = 'price' AND provider <> $2 \
             GROUP BY security_id, period",
        )
        .bind(securities)
        .bind(TYPED)
        .fetch_all(&self.pool)
        .await?;
        let mut found: HashMap<Uuid, HashMap<String, Timestamp>> = HashMap::new();
        for r in &rows {
            let at: jiff_sqlx::Timestamp = r.try_get("first_seen_at")?;
            found
                .entry(r.try_get("security_id")?)
                .or_default()
                .insert(r.try_get("period")?, at.to_jiff());
        }
        Ok(found)
    }

    /// Every revision of every fact of a security, in order.
    pub async fn facts(&self, symbol: &str) -> Result<Vec<Fact>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let Some(id) = security(&mut db, symbol).await? else {
            return Ok(Vec::new());
        };
        Ok(facts_of(&mut db, id).await?)
    }

    /// Add a security to the watchlist (`follow`) or remove it there, with the member's name and
    /// the date (E03-REQ-11, E03-REQ-14). A record is added only when the line changes.
    pub async fn watch(
        &self,
        symbol: &str,
        member: Uuid,
        follow: bool,
        now: Timestamp,
    ) -> Result<WatchChange, StoreError> {
        let mut tx = self.pool.begin().await?;
        lock(&mut tx, symbol).await?;
        let Some(id) = security(&mut tx, symbol).await? else {
            return Ok(WatchChange::UnknownSecurity);
        };
        if listed(&mut tx, id).await? == follow {
            return Ok(WatchChange::Unchanged);
        }
        add_watch_event(&mut tx, id, member, follow, now).await?;
        tx.commit().await?;
        Ok(WatchChange::Done)
    }

    /// Who added a security to the watchlist or removed it there, oldest first: the member's
    /// name, `follow` or `remove`, and the moment.
    pub async fn watchlist_history(
        &self,
        symbol: &str,
    ) -> Result<Vec<(String, String, Timestamp)>, StoreError> {
        let rows = sqlx::query(
            "SELECT m.name, e.kind, e.happened_at FROM watchlist_events e \
             JOIN securities s ON s.id = e.security_id JOIN members m ON m.id = e.member_id \
             WHERE s.symbol = $1 ORDER BY e.happened_at, e.id",
        )
        .bind(symbol)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let at: jiff_sqlx::Timestamp = r.try_get("happened_at")?;
                Ok((r.try_get("name")?, r.try_get("kind")?, at.to_jiff()))
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// The securities whose latest watchlist record adds them, and the studied securities that
    /// nobody removed there since the study, by symbol (E03-REQ-12, E03-REQ-13). A line that the
    /// study lists names the creator of the study and its date.
    pub async fn watchlist(&self) -> Result<Vec<WatchLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT s.symbol, \
             CASE WHEN w.kind = 'follow' THEN w.happened_at ELSE t.created_at END AS happened_at, \
             m.name AS member_name, t.id AS study_id, \
             EXISTS (SELECT FROM archived_studies a WHERE a.study_id = t.id) AS study_archived, \
             p.name, p.exchange, p.quote_currency, p.statement_currency, p.provider, \
             p.listing_subunit, f.value, f.currency, f.period \
             FROM securities s \
             LEFT JOIN LATERAL (SELECT * FROM watchlist_events e WHERE e.security_id = s.id \
               ORDER BY happened_at DESC, id DESC LIMIT 1) w ON true \
             LEFT JOIN studies t ON t.security_id = s.id \
             JOIN members m ON m.id = \
               CASE WHEN w.kind = 'follow' THEN w.member_id ELSE t.created_by END \
             LEFT JOIN LATERAL (SELECT * FROM security_profiles x WHERE x.security_id = s.id \
               ORDER BY seen_at DESC, id DESC LIMIT 1) p ON true \
             LEFT JOIN LATERAL (SELECT * FROM facts y WHERE y.security_id = s.id \
               AND y.kind = 'price' ORDER BY period DESC, revision DESC LIMIT 1) f ON true \
             WHERE w.kind = 'follow' OR (t.id IS NOT NULL \
               AND NOT EXISTS (SELECT FROM archived_studies a WHERE a.study_id = t.id) \
               AND (w.kind IS NULL OR t.created_at > w.happened_at)) \
             ORDER BY s.symbol",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let at: jiff_sqlx::Timestamp = r.try_get("happened_at")?;
                let quote: Option<String> = r.try_get("quote_currency")?;
                let profile = match quote {
                    Some(quote_currency) => Some(Profile {
                        name: r.try_get("name")?,
                        exchange: r.try_get("exchange")?,
                        quote_currency,
                        statement_currency: r.try_get("statement_currency")?,
                        provider: r.try_get("provider")?,
                        listing_subunit: r.try_get("listing_subunit")?,
                    }),
                    None => None,
                };
                let value: Option<Decimal> = r.try_get("value")?;
                let price = match value {
                    Some(value) => Some(Price {
                        value,
                        currency: r.try_get("currency")?,
                        session_date: r.try_get("period")?,
                    }),
                    None => None,
                };
                Ok(WatchLine {
                    symbol: r.try_get("symbol")?,
                    profile,
                    price,
                    followed_by: r.try_get("member_name")?,
                    followed_at: at.to_jiff(),
                    study: r.try_get("study_id")?,
                    study_archived: r.try_get("study_archived")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }
}
