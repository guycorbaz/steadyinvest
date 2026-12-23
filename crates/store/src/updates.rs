//! The runs that update the facts from the provider, and their log. A run works through
//! [`JobStore`], whose PostgreSQL role writes facts, splits, rates, runs and the call count only
//! (AD-7); the pages read the log through [`Store`].

use crate::securities::{Origin, Profile, add_facts, add_profile, lock, security};
use crate::splits::{FeedSplit, accepted_splits, add_splits};
use crate::studies::STATEMENT_KINDS;
use crate::{NewFact, Store, StoreError, TYPED};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use sqlx::postgres::PgPool;
use sqlx::{Connection, PgConnection, Row};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// One run at a time in the whole database (AD-12). Two keys, like the lock of a security.
pub(crate) const LOCK_RUN: (i32, i32) = (7_305_816, 0);
/// The code of the stop of a run cut by the stop of its server: it did not serve its day.
const SERVER_STOPPED: &str = "server_stopped";
/// The currency of the portfolio: every rate is taken against it (epic Notes).
pub const RATE_QUOTE: &str = "CHF";

/// The database as the role of the job sees it. It holds only what a run may do: a command of a
/// member is not here, and PostgreSQL would refuse it.
#[derive(Clone)]
pub struct JobStore {
    pub(crate) pool: PgPool,
}

/// A run that has started. The lock lasts as long as this connection.
pub struct StartedRun {
    pub id: Uuid,
    lock: PgConnection,
}

/// A followed or studied security, with what its request and its closes need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSecurity {
    pub id: Uuid,
    pub symbol: String,
    /// `None` while neither a fetch nor a study gave it: a followed symbol alone, such as an
    /// accepted candidate (E07-REQ-57). The run describes it first (E07-REQ-58).
    pub quote_currency: Option<String>,
    /// Whether a fetch described it: without one, the unit of its quotes is unknown.
    pub fetched: bool,
    /// The provider's code when it quotes in hundredths.
    pub listing_subunit: Option<String>,
    /// The session to fetch from: the latest stored once a run read its prices; `None` before.
    pub since: Option<String>,
    /// The latest session stored, by a run or a member's fetch: a run brings only later ones.
    pub latest: Option<String>,
}

/// A run as the log shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunLine {
    pub id: Uuid,
    pub kind: String,
    pub started_at: Timestamp,
    pub ended_at: Option<Timestamp>,
    /// The code of what stopped it before its end.
    pub stop: Option<String>,
    /// Securities whose prices were updated and no phase failed.
    pub updated: i64,
    pub failed: Vec<FailedSecurity>,
    /// The currencies whose rate to CHF was not updated, with the code of the cause (E04-REQ-55).
    pub rates_failed: Vec<FailedRate>,
    pub calls: i64,
    /// The first and the last session that the run brought, of a security or a rate (E04-REQ-60).
    pub sessions: Option<(Date, Date)>,
}

/// A currency whose rate a run could not update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedRate {
    pub currency: String,
    /// A code.
    pub cause: String,
}

/// A stored rate of a currency to CHF: the latest revision of its session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRate {
    pub currency: String,
    pub session: Date,
    pub rate: Decimal,
}

/// What one run did for a security: each of its phases splits and prices, with the code of its
/// cause, none when it went through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutcome {
    pub run: Uuid,
    pub started_at: Timestamp,
    pub results: Vec<(String, Option<String>)>,
}

/// So many results of a security are read, newest first: enough for the runs in a row that mark a
/// ticker not found, with runs that did not reach it in between.
const OUTCOMES_READ: i64 = 64;

/// What the runs said of each security since its latest fetch by a member, by symbol, newest run
/// first: a fetch describes the security anew, and what the runs said of it before no longer
/// stands (E04-REQ-48). A result recorded at the moment of the fetch or later counts, even from a
/// run that started before it.
async fn recent_outcomes(
    pool: &PgPool,
    symbol: Option<&str>,
) -> Result<HashMap<String, Vec<RunOutcome>>, StoreError> {
    let rows = sqlx::query(
        "SELECT s.symbol, x.run_id, x.started_at, x.phase, x.cause \
         FROM securities s \
         CROSS JOIN LATERAL (SELECT y.run_id, q.started_at, q.id, y.phase, y.cause \
           FROM run_results y JOIN runs q ON q.id = y.run_id \
           WHERE y.security_id = s.id AND y.phase IN ('splits', 'prices') \
           AND y.recorded_at >= coalesce((SELECT max(f.fetched_at) FROM security_fetches f \
             WHERE f.security_id = s.id), '-infinity') \
           ORDER BY q.started_at DESC, q.id DESC LIMIT $1) x \
         WHERE $2::text IS NULL OR s.symbol = $2 \
         ORDER BY s.symbol, x.started_at DESC, x.id DESC",
    )
    .bind(OUTCOMES_READ)
    .bind(symbol)
    .fetch_all(pool)
    .await?;
    let mut outcomes: HashMap<String, Vec<RunOutcome>> = HashMap::new();
    for r in &rows {
        let run: Uuid = r.try_get("run_id")?;
        let started: jiff_sqlx::Timestamp = r.try_get("started_at")?;
        let result = (r.try_get("phase")?, r.try_get("cause")?);
        let runs = outcomes.entry(r.try_get("symbol")?).or_default();
        match runs.last_mut() {
            Some(last) if last.run == run => last.results.push(result),
            _ => runs.push(RunOutcome {
                run,
                started_at: started.to_jiff(),
                results: vec![result],
            }),
        }
    }
    Ok(outcomes)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedSecurity {
    pub symbol: String,
    pub phase: String,
    /// A code.
    pub cause: String,
}

/// An interim period as a fetch measured it (AD-4, E04-REQ-64).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewInterim {
    pub start: Date,
    pub end: Date,
    pub months: i32,
    pub sales: Decimal,
    pub net_profit: Decimal,
    pub shares: Option<Decimal>,
    pub currency: Option<String>,
    /// `confirmed`, `same_rhythm`, or the code of why it is to check.
    pub measure: String,
    /// The fiscal year whose closing covers it; `None` after the last published year.
    pub fiscal_year: Option<i32>,
}

/// A stored interim period: its latest revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredInterim {
    pub start: Date,
    pub end: Date,
    pub revision: i32,
    pub months: i32,
    pub sales: Decimal,
    pub net_profit: Decimal,
    pub shares: Option<Decimal>,
    pub currency: Option<String>,
    pub measure: String,
    /// The fiscal year whose closing covers it; `None` after the last published year.
    pub fiscal_year: Option<i32>,
    /// When this revision was first seen. A period measured again with other dates keeps its
    /// former shape stored: the later one is the shape the provider serves now.
    pub first_seen_at: Timestamp,
}

/// Add a revision of each interim period whose figures, length or check changed.
async fn add_interims(
    db: &mut PgConnection,
    security: Uuid,
    periods: &[NewInterim],
    provider: &str,
    run: Uuid,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    let stored = interims_of(db, security, None).await?;
    for period in periods {
        let same = stored
            .iter()
            .find(|s| s.start == period.start && s.end == period.end);
        let revision = match same {
            Some(s)
                if s.months == period.months
                    && s.sales == period.sales
                    && s.net_profit == period.net_profit
                    && s.shares == period.shares
                    && s.currency == period.currency
                    && s.measure == period.measure
                    && s.fiscal_year == period.fiscal_year =>
            {
                continue;
            }
            Some(s) => s.revision + 1,
            None => 1,
        };
        sqlx::query(
            "INSERT INTO interim_periods (id, security_id, period_start, period_end, revision, \
             months, sales, net_profit, shares, currency, measure, provider, first_seen_at, \
             run_id, fiscal_year) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
        )
        .bind(Uuid::now_v7())
        .bind(security)
        .bind(period.start.to_sqlx())
        .bind(period.end.to_sqlx())
        .bind(revision)
        .bind(period.months)
        .bind(period.sales)
        .bind(period.net_profit)
        .bind(period.shares)
        .bind(&period.currency)
        .bind(&period.measure)
        .bind(provider)
        .bind(now.to_sqlx())
        .bind(run)
        .bind(period.fiscal_year)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

/// The latest revision of each interim period of a security, oldest period first; with `seen_by`,
/// the latest one first seen by then (a study reads the periods known at its revision, E03-REQ-129:
/// a run alone never makes a figure suspicious).
pub(crate) async fn interims_of(
    db: &mut PgConnection,
    security: Uuid,
    seen_by: Option<Timestamp>,
) -> Result<Vec<StoredInterim>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT DISTINCT ON (period_start, period_end) * FROM interim_periods \
         WHERE security_id = $1 AND ($2::timestamptz IS NULL OR first_seen_at <= $2) \
         ORDER BY period_start, period_end, revision DESC",
    )
    .bind(security)
    .bind(seen_by.map(|t| t.to_sqlx()))
    .fetch_all(db)
    .await?;
    rows.iter()
        .map(|r| {
            let start: jiff_sqlx::Date = r.try_get("period_start")?;
            let end: jiff_sqlx::Date = r.try_get("period_end")?;
            Ok(StoredInterim {
                start: start.to_jiff(),
                end: end.to_jiff(),
                revision: r.try_get("revision")?,
                months: r.try_get("months")?,
                sales: r.try_get("sales")?,
                net_profit: r.try_get("net_profit")?,
                shares: r.try_get("shares")?,
                currency: r.try_get("currency")?,
                measure: r.try_get("measure")?,
                fiscal_year: r.try_get("fiscal_year")?,
                first_seen_at: r
                    .try_get::<jiff_sqlx::Timestamp, _>("first_seen_at")?
                    .to_jiff(),
            })
        })
        .collect()
}

impl JobStore {
    /// Start a run. `None` while another one is going.
    pub async fn start_run(
        &self,
        kind: &str,
        member: Option<Uuid>,
        now: Timestamp,
    ) -> Result<Option<StartedRun>, StoreError> {
        self.start_run_for(kind, member, None, now).await
    }

    /// Start a run that serves a day of the installation's zone, or any run with `None`. `None` in
    /// return when a run is going, or when a finished run served that day already (E04-REQ-36,
    /// 56), whatever clock or time the server has. A run of the day that was cut with its server,
    /// with no end or stopped with it, did not serve it: the day runs again.
    pub async fn start_run_for(
        &self,
        kind: &str,
        member: Option<Uuid>,
        day: Option<Date>,
        now: Timestamp,
    ) -> Result<Option<StartedRun>, StoreError> {
        // On its own, outside the pool: whatever ends this run ends the connection and the lock.
        let mut db = self.pool.acquire().await?.detach();
        let free: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1, $2)")
            .bind(LOCK_RUN.0)
            .bind(LOCK_RUN.1)
            .fetch_one(&mut db)
            .await?;
        if !free {
            return Ok(None);
        }
        let id = Uuid::now_v7();
        // Under the lock no other run goes: a run of the day without an end was cut with its
        // server, and only a finished one serves the day (E04-REQ-56).
        let added = sqlx::query(
            "INSERT INTO runs (id, kind, member_id, started_at, scheduled_for) \
             SELECT $1, $2, $3, $4, $5 \
             WHERE $5::date IS NULL OR NOT EXISTS (SELECT FROM runs r \
               JOIN run_ends e ON e.run_id = r.id \
               WHERE r.scheduled_for = $5 AND e.stop IS DISTINCT FROM $6)",
        )
        .bind(id)
        .bind(kind)
        .bind(member)
        .bind(now.to_sqlx())
        .bind(day.map(|d| d.to_sqlx()))
        .bind(SERVER_STOPPED)
        .execute(&mut db)
        .await?
        .rows_affected();
        if added == 0 {
            db.close().await?;
            return Ok(None);
        }
        Ok(Some(StartedRun { id, lock: db }))
    }

    /// Whether a run served this day of the installation's zone: one that finished, or `going`,
    /// the run that this server has under way. A run that ended with a failure of the server or a
    /// stop of the provider served it too: the next day's run resumes from the latest stored
    /// sessions (E04-REQ-59), and a failing database is not asked again at each tick.
    pub async fn day_served(&self, day: Date, going: Option<Uuid>) -> Result<bool, StoreError> {
        let served = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM runs r LEFT JOIN run_ends e ON e.run_id = r.id \
             WHERE r.scheduled_for = $1 \
             AND (r.id = $2 OR (e.run_id IS NOT NULL AND e.stop IS DISTINCT FROM $3)))",
        )
        .bind(day.to_sqlx())
        .bind(going)
        .bind(SERVER_STOPPED)
        .fetch_one(&self.pool)
        .await?;
        Ok(served)
    }

    /// Record the end of a run, then let another one start: who finds no run going finds the end.
    pub async fn end_run(
        &self,
        mut run: StartedRun,
        stop: Option<&str>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        self.record_end(run.id, stop, now).await?;
        sqlx::query("SELECT pg_advisory_unlock($1, $2)")
            .bind(LOCK_RUN.0)
            .bind(LOCK_RUN.1)
            .execute(&mut run.lock)
            .await?;
        run.lock.close().await?;
        Ok(())
    }

    /// Only the record: for an end that could not be written when the run ended. The first record
    /// of an end stays.
    pub async fn record_end(
        &self,
        run: Uuid,
        stop: Option<&str>,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO run_ends (run_id, ended_at, stop) VALUES ($1, $2, $3) \
             ON CONFLICT DO NOTHING",
        )
        .bind(run)
        .bind(at.to_sqlx())
        .bind(stop)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Every followed, studied or held security, by symbol (E04-REQ-01, E05-REQ-40): a study or a
    /// holding keeps its security in the runs even when the watchlist hides it.
    ///
    /// `since` is the latest session stored once a run of the security has ended its price phase
    /// without failure: the sessions that a run stored, and those stored before such a run, which
    /// its answer covered whether or not it wrote a new row. `None` while no run did, and the run
    /// then reaches 10 years back (E04-REQ-06; lead, 2026-12-21). A member's fetch stores one
    /// session alone, whatever lies before it: starting there would leave the years before it out
    /// for good. A typed price is no close.
    pub async fn securities_to_update(&self) -> Result<Vec<RunSecurity>, StoreError> {
        let rows = sqlx::query(
            "SELECT s.id, s.symbol, p.listing_subunit, p.quote_currency IS NOT NULL AS fetched, \
             coalesce(p.quote_currency, t.quote_currency) AS quote_currency, \
             f.by_run AS since, f.latest \
             FROM securities s \
             LEFT JOIN studies t ON t.security_id = s.id \
             LEFT JOIN LATERAL (SELECT kind FROM watchlist_events e WHERE e.security_id = s.id \
               ORDER BY happened_at DESC, id DESC LIMIT 1) w ON true \
             LEFT JOIN LATERAL (SELECT quote_currency, listing_subunit FROM security_profiles x \
               WHERE x.security_id = s.id ORDER BY seen_at DESC, id DESC LIMIT 1) p ON true \
             CROSS JOIN LATERAL (SELECT max(r.recorded_at) AS at FROM run_results r \
               WHERE r.security_id = s.id AND r.phase = 'prices' AND r.cause IS NULL) ok \
             CROSS JOIN LATERAL (SELECT max(period) \
               FILTER (WHERE run_id IS NOT NULL OR first_seen_at <= ok.at) AS by_run, \
               max(period) AS latest \
               FROM facts y \
               WHERE y.security_id = s.id AND y.kind = 'price' AND y.provider <> $1) f \
             WHERE (w.kind = 'follow' \
               OR (t.id IS NOT NULL AND NOT EXISTS (SELECT FROM archived_studies a WHERE a.study_id = t.id)) \
               OR EXISTS (SELECT FROM held_securities h WHERE h.security_id = s.id)) \
             ORDER BY s.symbol",
        )
        .bind(TYPED)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(RunSecurity {
                    id: r.try_get("id")?,
                    symbol: r.try_get("symbol")?,
                    quote_currency: r.try_get("quote_currency")?,
                    fetched: r.try_get("fetched")?,
                    listing_subunit: r.try_get("listing_subunit")?,
                    since: r.try_get("since")?,
                    latest: r.try_get("latest")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// The recent runs of each security, newest first (`recent_outcomes`).
    pub async fn recent_outcomes(&self) -> Result<HashMap<String, Vec<RunOutcome>>, StoreError> {
        recent_outcomes(&self.pool, None).await
    }

    /// Store the facts that a run brought for a security: a new revision of each one whose value
    /// changed, nothing for the others (E04-REQ-05). `false` when the security is unknown.
    pub async fn record_facts(
        &self,
        run: Uuid,
        symbol: &str,
        facts: &[NewFact],
        provider: &str,
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        let mut tx = self.pool.begin().await?;
        lock(&mut tx, symbol).await?;
        let Some(id) = security(&mut tx, symbol).await? else {
            return Ok(false);
        };
        add_facts(&mut tx, id, facts, provider, Origin::Run(run), now).await?;
        tx.commit().await?;
        Ok(true)
    }

    /// The securities that a phase of a run served without a failure.
    pub async fn securities_done(
        &self,
        run: Uuid,
        phase: &str,
    ) -> Result<HashSet<Uuid>, StoreError> {
        Ok(sqlx::query_scalar(
            "SELECT security_id FROM run_results WHERE run_id = $1 AND phase = $2 AND cause IS NULL",
        )
        .bind(run)
        .bind(phase)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .collect())
    }

    /// What a phase did for a security: updated, or the cause why not.
    pub async fn record_result(
        &self,
        run: Uuid,
        phase: &str,
        security: Uuid,
        cause: Option<&str>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        self.record_result_with(run, phase, security, cause, None, now)
            .await
    }

    /// The same, with the first and the last session that its request brought (E04-REQ-60).
    pub async fn record_result_with(
        &self,
        run: Uuid,
        phase: &str,
        security: Uuid,
        cause: Option<&str>,
        sessions: Option<(Date, Date)>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO run_results \
             (run_id, phase, security_id, cause, recorded_at, first_session, last_session) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(run)
        .bind(phase)
        .bind(security)
        .bind(cause)
        .bind(now.to_sqlx())
        .bind(sessions.map(|s| s.0.to_sqlx()))
        .bind(sessions.map(|s| s.1.to_sqlx()))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// When the statements of each security were last fetched: by a member's fetch, or by a
    /// statements phase without failure or whose failure is an answer about the ticker, one of
    /// `answered` (E04-REQ-61): a lasting refusal costs 11 calls once a week, not at every run. A
    /// security never fetched is not listed.
    pub async fn statements_fetched(
        &self,
        answered: &[&str],
    ) -> Result<HashMap<Uuid, Timestamp>, StoreError> {
        let rows: Vec<(Uuid, Option<jiff_sqlx::Timestamp>)> = sqlx::query_as(
            "SELECT s.id, GREATEST( \
               (SELECT max(f.fetched_at) FROM security_fetches f WHERE f.security_id = s.id), \
               (SELECT max(r.recorded_at) FROM run_results r WHERE r.security_id = s.id \
                 AND r.phase = 'statements' \
                 AND (r.cause IS NULL OR r.cause = ANY($1)))) AS at \
             FROM securities s",
        )
        .bind(answered)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, at)| Some((id, at?.to_jiff())))
            .collect())
    }

    /// Whether an administrator chose to fetch the statements at every run (E04-REQ-62).
    pub async fn statements_daily(&self) -> Result<bool, StoreError> {
        statements_daily(&self.pool).await
    }

    /// Store the description of a followed security that no fetch described, as "Fetch the
    /// company" stores it, in one transaction under the lock of the security: the split feed of the
    /// same answers, the profile, the yearly facts and interim periods that `figures` gives from the
    /// splits that rebase its prices (E07-REQ-58). The run writes it, never a member: no fetch of a
    /// member is recorded. `false` when the security is unknown; when `figures` refuses, nothing is
    /// stored.
    #[allow(clippy::type_complexity)]
    pub async fn record_description<E: From<StoreError>>(
        &self,
        run: Uuid,
        symbol: &str,
        feed: &[FeedSplit],
        provider: &str,
        now: Timestamp,
        figures: impl FnOnce(&[FeedSplit]) -> Result<(Profile, Vec<NewFact>, Vec<NewInterim>), E>,
    ) -> Result<bool, E> {
        let failed = |e: sqlx::Error| E::from(StoreError::from(e));
        let mut tx = self.pool.begin().await.map_err(failed)?;
        lock(&mut tx, symbol).await.map_err(failed)?;
        let Some(id) = security(&mut tx, symbol).await.map_err(failed)? else {
            return Ok(false);
        };
        add_splits(&mut tx, id, feed, provider, Origin::Run(run), now)
            .await
            .map_err(failed)?;
        let accepted = accepted_splits(&mut tx, id, now).await.map_err(failed)?;
        let (profile, facts, interims) = figures(&accepted)?;
        add_profile(&mut tx, id, &profile, now)
            .await
            .map_err(failed)?;
        add_facts(&mut tx, id, &facts, provider, Origin::Run(run), now)
            .await
            .map_err(failed)?;
        add_interims(&mut tx, id, &interims, provider, run, now)
            .await
            .map_err(failed)?;
        tx.commit().await.map_err(failed)?;
        Ok(true)
    }

    /// Store the statements that a run fetched for a security, in one transaction under the lock
    /// of the security: `figures` gives the yearly facts and the interim periods from the splits
    /// that rebase its prices (E04-REQ-26), each a revision when it changed (INV-4). `false` when
    /// the security is unknown; when `figures` refuses, nothing is stored.
    pub async fn record_statements<E: From<StoreError>>(
        &self,
        run: Uuid,
        symbol: &str,
        provider: &str,
        now: Timestamp,
        figures: impl FnOnce(&[FeedSplit]) -> Result<(Vec<NewFact>, Vec<NewInterim>), E>,
    ) -> Result<bool, E> {
        let failed = |e: sqlx::Error| E::from(StoreError::from(e));
        let mut tx = self.pool.begin().await.map_err(failed)?;
        lock(&mut tx, symbol).await.map_err(failed)?;
        let Some(id) = security(&mut tx, symbol).await.map_err(failed)? else {
            return Ok(false);
        };
        let accepted = accepted_splits(&mut tx, id, now).await.map_err(failed)?;
        let (facts, interims) = figures(&accepted)?;
        add_facts(&mut tx, id, &facts, provider, Origin::Run(run), now)
            .await
            .map_err(failed)?;
        add_interims(&mut tx, id, &interims, provider, run, now)
            .await
            .map_err(failed)?;
        tx.commit().await.map_err(failed)?;
        Ok(true)
    }

    /// The quote and statement currencies of every followed, studied or held security (E05-REQ-91),
    /// as stored: the
    /// latest profile, else the study, and the currency of its latest statement figure, which a run
    /// stores without a profile (E04-REQ-53). Codes in hundredths stay as they are.
    pub async fn currencies_of_securities(&self) -> Result<Vec<(Uuid, String)>, StoreError> {
        let rows = sqlx::query(
            "SELECT s.id, c.code FROM securities s \
             LEFT JOIN studies t ON t.security_id = s.id \
             LEFT JOIN LATERAL (SELECT kind FROM watchlist_events e WHERE e.security_id = s.id \
               ORDER BY happened_at DESC, id DESC LIMIT 1) w ON true \
             LEFT JOIN LATERAL (SELECT quote_currency, statement_currency FROM security_profiles x \
               WHERE x.security_id = s.id ORDER BY seen_at DESC, id DESC LIMIT 1) p ON true \
             LEFT JOIN LATERAL (SELECT y.currency FROM facts y WHERE y.security_id = s.id \
               AND y.kind = ANY($1) AND y.provider <> $2 \
               ORDER BY y.period DESC, y.revision DESC LIMIT 1) l ON true \
             CROSS JOIN LATERAL (VALUES (coalesce(p.quote_currency, t.quote_currency)), \
               (coalesce(p.statement_currency, t.statement_currency)), (l.currency)) c (code) \
             WHERE (w.kind = 'follow' \
               OR (t.id IS NOT NULL AND NOT EXISTS (SELECT FROM archived_studies a WHERE a.study_id = t.id)) \
               OR EXISTS (SELECT FROM held_securities h WHERE h.security_id = s.id)) \
             AND c.code IS NOT NULL \
             ORDER BY s.symbol, c.code",
        )
        .bind(&STATEMENT_KINDS[..])
        .bind(TYPED)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| Ok((r.try_get("id")?, r.try_get("code")?)))
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// The latest stored rate to CHF of each currency: the latest session, its latest revision.
    pub async fn latest_rates(&self) -> Result<Vec<StoredRate>, StoreError> {
        latest_rates(&self.pool).await
    }

    /// Store the rates to CHF of a currency that a run brought, oldest session first: a new
    /// revision of each one whose value changed, nothing for the others (INV-4, INV-5).
    pub async fn record_rates(
        &self,
        run: Uuid,
        currency: &str,
        rates: &[(Date, Decimal)],
        provider: &str,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        let rows = sqlx::query(
            "SELECT DISTINCT ON (session_date) session_date, revision, rate FROM exchange_rates \
             WHERE base_currency = $1 AND quote_currency = $2 \
             ORDER BY session_date, revision DESC",
        )
        .bind(currency)
        .bind(RATE_QUOTE)
        .fetch_all(&mut *tx)
        .await?;
        let mut latest = HashMap::new();
        for r in &rows {
            let session: jiff_sqlx::Date = r.try_get("session_date")?;
            let value: (i32, Decimal) = (r.try_get("revision")?, r.try_get("rate")?);
            latest.insert(session.to_jiff(), value);
        }
        let mut sorted = rates.to_vec();
        sorted.sort_by_key(|r| r.0);
        for (session, rate) in sorted {
            let revision = match latest.get(&session) {
                // Equal by value: 0.93 and 0.930 are one rate.
                Some((_, stored)) if *stored == rate => continue,
                Some((revision, _)) => revision + 1,
                None => 1,
            };
            sqlx::query(
                "INSERT INTO exchange_rates (id, base_currency, quote_currency, session_date, \
                 revision, rate, provider, first_seen_at, run_id) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            )
            .bind(Uuid::now_v7())
            .bind(currency)
            .bind(RATE_QUOTE)
            .bind(session.to_sqlx())
            .bind(revision)
            .bind(rate)
            .bind(provider)
            .bind(now.to_sqlx())
            .bind(run)
            .execute(&mut *tx)
            .await?;
            latest.insert(session, (revision, rate));
        }
        tx.commit().await?;
        Ok(())
    }

    /// What the rates phase did for a currency: updated with the sessions it brought, or the
    /// cause why not.
    pub async fn record_rate_result(
        &self,
        run: Uuid,
        currency: &str,
        cause: Option<&str>,
        sessions: Option<(Date, Date)>,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO rate_results \
             (run_id, currency, cause, first_session, last_session, recorded_at) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(run)
        .bind(currency)
        .bind(cause)
        .bind(sessions.map(|s| s.0.to_sqlx()))
        .bind(sessions.map(|s| s.1.to_sqlx()))
        .bind(now.to_sqlx())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

async fn latest_rates(pool: &PgPool) -> Result<Vec<StoredRate>, StoreError> {
    let rows = sqlx::query(
        "SELECT DISTINCT ON (base_currency) base_currency, session_date, rate \
         FROM exchange_rates WHERE quote_currency = $1 \
         ORDER BY base_currency, session_date DESC, revision DESC",
    )
    .bind(RATE_QUOTE)
    .fetch_all(pool)
    .await?;
    let mut rates = Vec::with_capacity(rows.len());
    for r in &rows {
        let session: jiff_sqlx::Date = r.try_get("session_date")?;
        rates.push(StoredRate {
            currency: r.try_get("base_currency")?,
            session: session.to_jiff(),
            rate: r.try_get("rate")?,
        });
    }
    Ok(rates)
}

async fn statements_daily(pool: &PgPool) -> Result<bool, StoreError> {
    let daily: Option<bool> = sqlx::query_scalar(
        "SELECT daily FROM statement_frequencies ORDER BY saved_at DESC, id DESC LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;
    Ok(daily.unwrap_or(false))
}

impl Store {
    /// The database under the role of the job.
    pub fn job(&self) -> &JobStore {
        &self.job
    }

    /// The recent runs of each security, or of the one of `symbol`, newest first, for the
    /// watchlist and the study.
    pub async fn recent_outcomes(
        &self,
        symbol: Option<&str>,
    ) -> Result<HashMap<String, Vec<RunOutcome>>, StoreError> {
        recent_outcomes(&self.pool, symbol).await
    }

    /// What each phase of a run did for one security: the phase and the code of its cause, none
    /// when it was updated.
    pub async fn results_of(
        &self,
        run: Uuid,
        security: Uuid,
    ) -> Result<Vec<(String, Option<String>)>, StoreError> {
        let rows = sqlx::query(
            "SELECT phase, cause FROM run_results WHERE run_id = $1 AND security_id = $2 \
             ORDER BY recorded_at",
        )
        .bind(run)
        .bind(security)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| Ok((r.try_get("phase")?, r.try_get("cause")?)))
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// The latest stored rate to CHF of each currency, for the "Data provider" page (E04-REQ-54).
    pub async fn latest_rates(&self) -> Result<Vec<StoredRate>, StoreError> {
        latest_rates(&self.pool).await
    }

    /// Every stored rate to CHF, the latest revision of each session, by currency then session,
    /// oldest first: the latest of a currency is the rate of the Portfolio page, those of a day or
    /// before the rate of a point of its chart (E05-REQ-46, 94).
    pub async fn rate_history(&self) -> Result<Vec<StoredRate>, StoreError> {
        let rows = sqlx::query(
            "SELECT DISTINCT ON (base_currency, session_date) base_currency, session_date, rate \
             FROM exchange_rates WHERE quote_currency = $1 \
             ORDER BY base_currency, session_date, revision DESC",
        )
        .bind(RATE_QUOTE)
        .fetch_all(&self.pool)
        .await?;
        let mut rates = Vec::with_capacity(rows.len());
        for r in &rows {
            let session: jiff_sqlx::Date = r.try_get("session_date")?;
            rates.push(StoredRate {
                currency: r.try_get("base_currency")?,
                session: session.to_jiff(),
                rate: r.try_get("rate")?,
            });
        }
        Ok(rates)
    }

    /// Whether the runs fetch the statements at every run (E04-REQ-62).
    pub async fn statements_daily(&self) -> Result<bool, StoreError> {
        statements_daily(&self.pool).await
    }

    /// It applies from the next run on.
    pub async fn save_statement_frequency(
        &self,
        daily: bool,
        author: Uuid,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO statement_frequencies (id, daily, author_id, saved_at) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(daily)
        .bind(author)
        .bind(now.to_sqlx())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The latest revision of each interim period of a security, oldest first (E04-REQ-64).
    pub async fn interim_periods(&self, symbol: &str) -> Result<Vec<StoredInterim>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let Some(id) = security(&mut db, symbol).await? else {
            return Ok(Vec::new());
        };
        Ok(interims_of(&mut db, id, None).await?)
    }

    /// The last runs, the latest first (E04-REQ-20).
    /// "Updated" counts the splits and the prices: a failure of the statements alone leaves its
    /// security updated, and is counted apart (E04-REQ-61).
    pub async fn last_runs(&self, count: i64) -> Result<Vec<RunLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT r.id, r.kind, r.started_at, e.ended_at, e.stop, \
             (SELECT coalesce(sum(c.calls), 0) FROM provider_calls c WHERE c.run_id = r.id) \
               AS calls, \
             (SELECT count(*) FROM (SELECT FROM run_results x WHERE x.run_id = r.id \
               GROUP BY x.security_id \
               HAVING count(x.cause) FILTER (WHERE x.phase <> 'statements') = 0 \
               AND bool_or(x.phase = 'prices')) y) \
               AS updated, \
             (SELECT min(b.first_session) FROM (SELECT first_session FROM run_results x \
               WHERE x.run_id = r.id UNION ALL SELECT first_session FROM rate_results z \
               WHERE z.run_id = r.id) b) AS first_session, \
             (SELECT max(b.last_session) FROM (SELECT last_session FROM run_results x \
               WHERE x.run_id = r.id UNION ALL SELECT last_session FROM rate_results z \
               WHERE z.run_id = r.id) b) AS last_session \
             FROM runs r LEFT JOIN run_ends e ON e.run_id = r.id \
             ORDER BY r.started_at DESC, r.id DESC LIMIT $1",
        )
        .bind(count)
        .fetch_all(&self.pool)
        .await?;
        let mut runs = Vec::with_capacity(rows.len());
        for r in &rows {
            let started: jiff_sqlx::Timestamp = r.try_get("started_at")?;
            let ended: Option<jiff_sqlx::Timestamp> = r.try_get("ended_at")?;
            let first: Option<jiff_sqlx::Date> = r.try_get("first_session")?;
            let last: Option<jiff_sqlx::Date> = r.try_get("last_session")?;
            runs.push(RunLine {
                id: r.try_get("id")?,
                kind: r.try_get("kind")?,
                started_at: started.to_jiff(),
                ended_at: ended.map(|t| t.to_jiff()),
                stop: r.try_get("stop")?,
                updated: r.try_get("updated")?,
                failed: Vec::new(),
                rates_failed: Vec::new(),
                calls: r.try_get("calls")?,
                sessions: first.zip(last).map(|(f, l)| (f.to_jiff(), l.to_jiff())),
            });
        }
        let ids: Vec<Uuid> = runs.iter().map(|r| r.id).collect();
        let failures = sqlx::query(
            "SELECT x.run_id, x.phase, x.cause, s.symbol FROM run_results x \
             JOIN securities s ON s.id = x.security_id \
             WHERE x.run_id = ANY($1) AND x.cause IS NOT NULL ORDER BY s.symbol, x.recorded_at",
        )
        .bind(&ids)
        .fetch_all(&self.pool)
        .await?;
        let mut failed: HashMap<Uuid, Vec<FailedSecurity>> = HashMap::new();
        for r in &failures {
            let one = FailedSecurity {
                symbol: r.try_get("symbol")?,
                phase: r.try_get("phase")?,
                cause: r.try_get("cause")?,
            };
            failed.entry(r.try_get("run_id")?).or_default().push(one);
        }
        let rates = sqlx::query(
            "SELECT run_id, currency, cause FROM rate_results \
             WHERE run_id = ANY($1) AND cause IS NOT NULL ORDER BY currency, recorded_at",
        )
        .bind(&ids)
        .fetch_all(&self.pool)
        .await?;
        let mut rates_failed: HashMap<Uuid, Vec<FailedRate>> = HashMap::new();
        for r in &rates {
            let one = FailedRate {
                currency: r.try_get("currency")?,
                cause: r.try_get("cause")?,
            };
            rates_failed
                .entry(r.try_get("run_id")?)
                .or_default()
                .push(one);
        }
        for run in &mut runs {
            run.failed = failed.remove(&run.id).unwrap_or_default();
            run.rates_failed = rates_failed.remove(&run.id).unwrap_or_default();
        }
        Ok(runs)
    }
}
