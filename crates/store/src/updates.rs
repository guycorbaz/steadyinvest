//! The runs that update the facts from the provider, and their log. A run works through
//! [`JobStore`], whose PostgreSQL role writes facts, splits, rates, runs and the call count only
//! (AD-7); the pages read the log through [`Store`].

use crate::securities::{Origin, add_facts, lock, security};
use crate::{NewFact, Store, StoreError, TYPED};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::postgres::PgPool;
use sqlx::{Connection, PgConnection, Row};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// One run at a time in the whole database (AD-12). Two keys, like the lock of a security.
pub(crate) const LOCK_RUN: (i32, i32) = (7_305_816, 0);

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
    pub quote_currency: String,
    /// Whether a fetch described it: without one, the unit of its quotes is unknown.
    pub fetched: bool,
    /// The provider's code when it quotes in hundredths.
    pub listing_subunit: Option<String>,
    /// The session to fetch from: the latest stored once a run read its prices; `None` before.
    pub since: Option<String>,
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
    pub calls: i64,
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
    /// return when a run is going, or when a run served that day already (E04-REQ-36): the day is
    /// unique in the table, whatever clock or time the server has.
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
        let added = sqlx::query(
            "INSERT INTO runs (id, kind, member_id, started_at, scheduled_for) \
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT (scheduled_for) DO NOTHING",
        )
        .bind(id)
        .bind(kind)
        .bind(member)
        .bind(now.to_sqlx())
        .bind(day.map(|d| d.to_sqlx()))
        .execute(&mut db)
        .await?
        .rows_affected();
        if added == 0 {
            db.close().await?;
            return Ok(None);
        }
        Ok(Some(StartedRun { id, lock: db }))
    }

    /// Whether a run served this day of the installation's zone.
    pub async fn day_served(&self, day: Date) -> Result<bool, StoreError> {
        let served =
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM runs WHERE scheduled_for = $1)")
                .bind(day.to_sqlx())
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

    /// Every followed or studied security, by symbol (E04-REQ-01): a study keeps its security in
    /// the runs even when the watchlist hides it.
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
             f.by_run AS since \
             FROM securities s \
             LEFT JOIN studies t ON t.security_id = s.id \
             LEFT JOIN LATERAL (SELECT kind FROM watchlist_events e WHERE e.security_id = s.id \
               ORDER BY happened_at DESC, id DESC LIMIT 1) w ON true \
             LEFT JOIN LATERAL (SELECT quote_currency, listing_subunit FROM security_profiles x \
               WHERE x.security_id = s.id ORDER BY seen_at DESC, id DESC LIMIT 1) p ON true \
             CROSS JOIN LATERAL (SELECT max(r.recorded_at) AS at FROM run_results r \
               WHERE r.security_id = s.id AND r.phase = 'prices' AND r.cause IS NULL) ok \
             CROSS JOIN LATERAL (SELECT max(period) \
               FILTER (WHERE run_id IS NOT NULL OR first_seen_at <= ok.at) AS by_run \
               FROM facts y \
               WHERE y.security_id = s.id AND y.kind = 'price' AND y.provider <> $1) f \
             WHERE (w.kind = 'follow' OR t.id IS NOT NULL) \
             AND coalesce(p.quote_currency, t.quote_currency) IS NOT NULL \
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
        sqlx::query(
            "INSERT INTO run_results (run_id, phase, security_id, cause, recorded_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(run)
        .bind(phase)
        .bind(security)
        .bind(cause)
        .bind(now.to_sqlx())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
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

    /// The last runs, the latest first (E04-REQ-20).
    pub async fn last_runs(&self, count: i64) -> Result<Vec<RunLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT r.id, r.kind, r.started_at, e.ended_at, e.stop, \
             (SELECT coalesce(sum(c.calls), 0) FROM provider_calls c WHERE c.run_id = r.id) \
               AS calls, \
             (SELECT count(*) FROM (SELECT FROM run_results x WHERE x.run_id = r.id \
               GROUP BY x.security_id HAVING count(x.cause) = 0 AND bool_or(x.phase = 'prices')) y) \
               AS updated \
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
            runs.push(RunLine {
                id: r.try_get("id")?,
                kind: r.try_get("kind")?,
                started_at: started.to_jiff(),
                ended_at: ended.map(|t| t.to_jiff()),
                stop: r.try_get("stop")?,
                updated: r.try_get("updated")?,
                failed: Vec::new(),
                calls: r.try_get("calls")?,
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
        for run in &mut runs {
            run.failed = failed.remove(&run.id).unwrap_or_default();
        }
        Ok(runs)
    }
}
