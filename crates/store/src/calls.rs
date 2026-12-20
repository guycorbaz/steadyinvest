//! The calls of the provider's day, the daily budget and the days when the account's limit was
//! reached (E04-REQ-10 to 15). Members' fetches use them through [`Store`], a run through
//! [`JobStore`]: the count is one.

use crate::{JobStore, Store, StoreError};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::PgPool;
use uuid::Uuid;

/// Whether a request may leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    /// Counted: it leaves.
    Counted,
    /// It would pass the daily budget.
    OverBudget,
    /// The provider said on this day that the limit of the account is reached.
    Stopped,
}

/// The request that asks to leave.
#[derive(Debug, Clone, Copy)]
pub struct Call {
    pub day: Date,
    pub calls: i32,
    /// The calls that complete the same work: they must fit in the budget too.
    pub then: i32,
    pub run: Option<Uuid>,
    pub at: Timestamp,
    /// The budget while no administrator saved one.
    pub default_budget: i32,
}

/// The calls and the state of one provider day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayOfCalls {
    pub budget: i32,
    pub used: i64,
    pub stopped: bool,
}

async fn read_day(pool: &PgPool, day: Date, default: i32) -> Result<DayOfCalls, StoreError> {
    let (budget, used, stopped) = sqlx::query_as(
        "SELECT coalesce((SELECT daily_calls FROM provider_budgets \
           ORDER BY saved_at DESC, id DESC LIMIT 1), $2), \
         (SELECT coalesce(sum(calls), 0) FROM provider_calls WHERE day = $1), \
         EXISTS (SELECT FROM provider_stops WHERE day = $1)",
    )
    .bind(day.to_sqlx())
    .bind(default)
    .fetch_one(pool)
    .await?;
    Ok(DayOfCalls {
        budget,
        used,
        stopped,
    })
}

/// The caller asks in the turn of its request: no other request reads the same count.
async fn admit(pool: &PgPool, call: &Call) -> Result<Admission, StoreError> {
    let day = read_day(pool, call.day, call.default_budget).await?;
    if day.stopped {
        return Ok(Admission::Stopped);
    }
    if day.used + i64::from(call.calls) + i64::from(call.then) > i64::from(day.budget) {
        return Ok(Admission::OverBudget);
    }
    sqlx::query(
        "INSERT INTO provider_calls (id, day, calls, run_id, sent_at) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::now_v7())
    .bind(call.day.to_sqlx())
    .bind(call.calls)
    .bind(call.run)
    .bind(call.at.to_sqlx())
    .execute(pool)
    .await?;
    Ok(Admission::Counted)
}

async fn stop(pool: &PgPool, day: Date, at: Timestamp) -> Result<(), StoreError> {
    sqlx::query("INSERT INTO provider_stops (day, seen_at) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(day.to_sqlx())
        .bind(at.to_sqlx())
        .execute(pool)
        .await?;
    Ok(())
}

impl Store {
    /// Count the request of a member's fetch, or say why it does not leave.
    pub async fn admit_call(&self, call: &Call) -> Result<Admission, StoreError> {
        admit(&self.pool, call).await
    }

    /// No request leaves any more on this day (E04-REQ-14).
    pub async fn stop_calls(&self, day: Date, at: Timestamp) -> Result<(), StoreError> {
        stop(&self.pool, day, at).await
    }

    pub async fn day_of_calls(
        &self,
        day: Date,
        default_budget: i32,
    ) -> Result<DayOfCalls, StoreError> {
        read_day(&self.pool, day, default_budget).await
    }

    /// The budget applies from the next request on (E04-REQ-11).
    pub async fn save_daily_budget(
        &self,
        calls: i32,
        author: Uuid,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO provider_budgets (id, daily_calls, author_id, saved_at) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(calls)
        .bind(author)
        .bind(now.to_sqlx())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

impl Store {
    /// The pause of a run between two requests, in seconds; none before an administrator saved
    /// one (E04-REQ-100).
    pub async fn run_pause(&self) -> Result<Option<i32>, StoreError> {
        let seconds = sqlx::query_scalar(
            "SELECT seconds FROM provider_run_pauses ORDER BY saved_at DESC, id DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(seconds)
    }

    /// It applies from the next run on.
    pub async fn save_run_pause(
        &self,
        seconds: i32,
        author: Uuid,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO provider_run_pauses (id, seconds, author_id, saved_at) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(seconds)
        .bind(author)
        .bind(now.to_sqlx())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

impl JobStore {
    /// Count a request of a run, or say why it does not leave.
    pub async fn admit_call(&self, call: &Call) -> Result<Admission, StoreError> {
        admit(&self.pool, call).await
    }

    /// No request leaves any more on this day (E04-REQ-14).
    pub async fn stop_calls(&self, day: Date, at: Timestamp) -> Result<(), StoreError> {
        stop(&self.pool, day, at).await
    }
}
