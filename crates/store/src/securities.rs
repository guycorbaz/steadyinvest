//! Securities, their facts and the watchlist. Records are added, never changed (INV-4).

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
    pub kind: String,
    pub period: String,
    pub revision: i32,
    pub value: Decimal,
    pub currency: String,
    pub provider: String,
    pub first_seen_at: Timestamp,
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
    /// The member who added it, and when.
    pub followed_by: String,
    pub followed_at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchChange {
    Done,
    /// No fetch brought this symbol.
    UnknownSecurity,
    /// Already as asked: nothing is recorded.
    Unchanged,
}

async fn lock(db: &mut PgConnection, symbol: &str) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
        .bind(LOCK_SECURITY)
        .bind(symbol)
        .execute(db)
        .await?;
    Ok(())
}

async fn security(db: &mut PgConnection, symbol: &str) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM securities WHERE symbol = $1")
        .bind(symbol)
        .fetch_optional(db)
        .await
}

async fn latest_profile(
    db: &mut PgConnection,
    security: Uuid,
) -> Result<Option<Profile>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT name, exchange, quote_currency, statement_currency, provider \
         FROM security_profiles WHERE security_id = $1 ORDER BY seen_at DESC, id DESC LIMIT 1",
    )
    .bind(security)
    .fetch_optional(db)
    .await?;
    row.map(|r| {
        Ok(Profile {
            name: r.try_get("name")?,
            exchange: r.try_get("exchange")?,
            quote_currency: r.try_get("quote_currency")?,
            statement_currency: r.try_get("statement_currency")?,
            provider: r.try_get("provider")?,
        })
    })
    .transpose()
}

impl Store {
    /// Store a fetch: the security on its first fetch, the profile when it changed, and a new
    /// revision of each fact whose value or currency changed (E03-REQ-09, E03-REQ-10).
    pub async fn record_fetch(
        &self,
        symbol: &str,
        profile: &Profile,
        facts: &[NewFact],
        now: Timestamp,
    ) -> Result<Uuid, StoreError> {
        let mut tx = self.pool.begin().await?;
        lock(&mut tx, symbol).await?;
        let id = match security(&mut tx, symbol).await? {
            Some(id) => id,
            None => {
                let id = Uuid::now_v7();
                sqlx::query("INSERT INTO securities (id, symbol, created_at) VALUES ($1, $2, $3)")
                    .bind(id)
                    .bind(symbol)
                    .bind(now.to_sqlx())
                    .execute(&mut *tx)
                    .await?;
                id
            }
        };
        if latest_profile(&mut tx, id).await?.as_ref() != Some(profile) {
            sqlx::query(
                "INSERT INTO security_profiles (id, security_id, name, exchange, quote_currency, \
                 statement_currency, provider, seen_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            )
            .bind(Uuid::now_v7())
            .bind(id)
            .bind(&profile.name)
            .bind(&profile.exchange)
            .bind(&profile.quote_currency)
            .bind(&profile.statement_currency)
            .bind(&profile.provider)
            .bind(now.to_sqlx())
            .execute(&mut *tx)
            .await?;
        }
        let rows = sqlx::query(
            "SELECT DISTINCT ON (kind, period) kind, period, revision, value, currency \
             FROM facts WHERE security_id = $1 ORDER BY kind, period, revision DESC",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        let mut latest = HashMap::new();
        for r in rows {
            let key: (String, String) = (r.try_get("kind")?, r.try_get("period")?);
            let value: (i32, Decimal, String) = (
                r.try_get("revision")?,
                r.try_get("value")?,
                r.try_get("currency")?,
            );
            latest.insert(key, value);
        }
        for fact in facts {
            let key = (fact.kind.clone(), fact.period.clone());
            let revision = match latest.get(&key) {
                // Decimal equality is by value: 1.50 and 1.5 are one fact.
                Some((_, value, currency))
                    if *value == fact.value && *currency == fact.currency =>
                {
                    continue;
                }
                Some((revision, _, _)) => revision + 1,
                None => 1,
            };
            sqlx::query(
                "INSERT INTO facts (id, security_id, kind, period, revision, value, currency, \
                 provider, first_seen_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            )
            .bind(Uuid::now_v7())
            .bind(id)
            .bind(&fact.kind)
            .bind(&fact.period)
            .bind(revision)
            .bind(fact.value)
            .bind(&fact.currency)
            .bind(&profile.provider)
            .bind(now.to_sqlx())
            .execute(&mut *tx)
            .await?;
            latest.insert(key, (revision, fact.value, fact.currency.clone()));
        }
        tx.commit().await?;
        Ok(id)
    }

    /// The latest profile of a fetched security.
    pub async fn profile(&self, symbol: &str) -> Result<Option<Profile>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let Some(id) = security(&mut db, symbol).await? else {
            return Ok(None);
        };
        Ok(latest_profile(&mut db, id).await?)
    }

    /// Every revision of every fact of a security, in order.
    pub async fn facts(&self, symbol: &str) -> Result<Vec<Fact>, StoreError> {
        let rows = sqlx::query(
            "SELECT f.* FROM facts f JOIN securities s ON s.id = f.security_id \
             WHERE s.symbol = $1 ORDER BY kind, period, revision",
        )
        .bind(symbol)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let at: jiff_sqlx::Timestamp = r.try_get("first_seen_at")?;
                Ok(Fact {
                    kind: r.try_get("kind")?,
                    period: r.try_get("period")?,
                    revision: r.try_get("revision")?,
                    value: r.try_get("value")?,
                    currency: r.try_get("currency")?,
                    provider: r.try_get("provider")?,
                    first_seen_at: at.to_jiff(),
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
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
        let listed: bool = sqlx::query_scalar(
            "SELECT coalesce((SELECT kind = 'follow' FROM watchlist_events WHERE security_id = $1 \
             ORDER BY happened_at DESC, id DESC LIMIT 1), false)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if listed == follow {
            return Ok(WatchChange::Unchanged);
        }
        sqlx::query(
            "INSERT INTO watchlist_events (id, security_id, member_id, kind, happened_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(member)
        .bind(if follow { "follow" } else { "remove" })
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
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

    /// The securities whose latest watchlist record adds them, by symbol (E03-REQ-12, E03-REQ-13).
    pub async fn watchlist(&self) -> Result<Vec<WatchLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT s.symbol, w.happened_at, m.name AS member_name, \
             p.name, p.exchange, p.quote_currency, p.statement_currency, p.provider, \
             f.value, f.currency, f.period \
             FROM securities s \
             JOIN LATERAL (SELECT * FROM watchlist_events e WHERE e.security_id = s.id \
               ORDER BY happened_at DESC, id DESC LIMIT 1) w ON w.kind = 'follow' \
             JOIN members m ON m.id = w.member_id \
             LEFT JOIN LATERAL (SELECT * FROM security_profiles x WHERE x.security_id = s.id \
               ORDER BY seen_at DESC, id DESC LIMIT 1) p ON true \
             LEFT JOIN LATERAL (SELECT * FROM facts y WHERE y.security_id = s.id \
               AND y.kind = 'price' ORDER BY period DESC, revision DESC LIMIT 1) f ON true \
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
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }
}
