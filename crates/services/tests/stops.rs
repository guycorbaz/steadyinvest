//! The group's portfolio, story 6 (epic 5): a trailing stop on a holding, the club's rule. Its
//! level follows the highest close of the provider since it was set and never falls on its own.
//! EODHD is the stand-in; no test reaches the real service. Today is 14.03.2027.

mod common;

use common::eodhd::{Here, closes, here};
use jiff::SignedDuration;
use serde_json::{Value, json};
use steadyinvest_services::{
    AccessLevel, Caller, CashRequest, Refusal, portfolio_json, stop_preview_json,
};
use uuid::Uuid;

const NESN: &str = "NESN.SW";

async fn ready() -> Here {
    let here = here().await.with_key().await;
    here.services.look_up(&here.anna, NESN).await.unwrap();
    here
}

async fn account(here: &Here) -> Uuid {
    here.services
        .create_bank_account(&here.anna, Uuid::now_v7(), "UBS CHF", "CHF")
        .await
        .unwrap()
        .bank_account
        .unwrap()
}

fn trade(kind: &str, account: Uuid, date: &str, quantity: &str) -> CashRequest {
    CashRequest {
        kind: kind.to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        amount: (quantity.parse::<i64>().unwrap() * 90).to_string(),
        security: Some(NESN.to_string()),
        quantity: Some(quantity.to_string()),
        price: Some("90".to_string()),
        fees: Some("0".to_string()),
        ..CashRequest::default()
    }
}

async fn record(here: &Here, request: &CashRequest) -> i32 {
    here.services
        .record_entry(&here.anna, Uuid::now_v7(), request)
        .await
        .unwrap()
        .entries[0]
}

async fn set(here: &Here, percentage: &str) -> Result<i32, Refusal> {
    let done = here
        .services
        .set_stop(&here.anna, Uuid::now_v7(), NESN, percentage)
        .await?;
    Ok(done.entries[0])
}

async fn preview(here: &Here, percentage: &str) -> Value {
    let preview = here.services.stop_preview(&here.anna, NESN, percentage);
    stop_preview_json(&preview.await.unwrap())
}

async fn page(here: &Here) -> Value {
    portfolio_json(&here.services.portfolio(&here.anna).await.unwrap())
}

fn stop(page: &Value) -> Value {
    page["holdings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["symbol"] == NESN)
        .map(|h| h["stop"].clone())
        .unwrap_or(Value::Null)
}

fn entry(page: &Value, number: i32) -> Value {
    page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["number"] == number)
        .cloned()
        .unwrap()
}

/// Closes served for the next run, then the run, `days` later.
async fn closes_after(here: &Here, days: i64, sessions: &[(&str, &str)]) {
    here.clock.advance(SignedDuration::from_hours(24 * days));
    here.eodhd.serve_prices(NESN, closes(sessions));
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
}

/// E05-REQ-67, 69, 74, 75 — worked example E: a stop of 15 % set on a Sunday after a close of 100;
/// closes 130 and 105 follow: level 110.50, the close of 105 at or below it; then 100 shares at
/// close 120 and level 102: 15.0 % and CHF 1,800.00.
#[tokio::test]
async fn the_level_follows_the_highest_close_since_the_stop_was_set() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-01", "100")).await;
    closes_after(&here, 0, &[("2027-03-12", "100")]).await;
    let first = set(&here, "15").await.unwrap();
    let now = page(&here).await;
    let shown = stop(&now);
    assert_eq!(shown["percentage"], "15");
    assert_eq!(shown["since"], "2027-03-14");
    assert_eq!(shown["highest"]["close"], "100.00");
    assert_eq!(shown["level"], "85.00");
    assert_eq!(shown["distance"], "15.0");
    assert_eq!(shown["fall_chf"], "1500.00");
    assert_eq!(shown["reached"], false);
    let set_entry = entry(&now, first);
    assert_eq!(set_entry["kind"], "stop");
    assert_eq!(set_entry["author"], "Anna");
    assert_eq!(
        set_entry["stop"],
        json!({
            "security": { "symbol": NESN, "company": "Example Foods SA" },
            "percentage": "15",
            "act": "set",
        })
    );

    // A day without a run misses no high: both closes come in one run, three days on.
    closes_after(
        &here,
        3,
        &[
            ("2027-03-12", "100"),
            ("2027-03-15", "130"),
            ("2027-03-16", "105"),
        ],
    )
    .await;
    let shown = stop(&page(&here).await);
    assert_eq!(
        shown["highest"],
        json!({ "close": "130.00", "session": "2027-03-15" })
    );
    assert_eq!(shown["level"], "110.50");
    assert_eq!(shown["close"]["close"], "105.00");
    assert_eq!(shown["reached"], true);
    assert_eq!(shown["fall_chf"], "0.00");

    // Falling closes leave the level as it was.
    closes_after(&here, 1, &[("2027-03-17", "90")]).await;
    assert_eq!(stop(&page(&here).await)["level"], "110.50");
    here.db.remove().await;
}

/// E05-REQ-74 — 100 shares, highest close 120 since the stop, level 102 at 15 %: distance 15.0 %,
/// fall to the stop CHF 1,800.00.
#[tokio::test]
async fn distance_and_fall_to_the_stop() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-01", "100")).await;
    closes_after(&here, 0, &[("2027-03-12", "120")]).await;
    set(&here, "15").await.unwrap();
    let shown = stop(&page(&here).await);
    assert_eq!(shown["level"], "102.00");
    assert_eq!(shown["distance"], "15.0");
    assert_eq!(shown["fall_chf"], "1800.00");
    // A close of the stop's own day, stored after it was set and lower, does not replace the close
    // that the member saw: the level never falls on its own.
    here.clock.advance(SignedDuration::from_hours(1));
    here.eodhd.serve_prices(
        NESN,
        closes(&[("2027-03-12", "120"), ("2027-03-14", "115")]),
    );
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let shown = stop(&page(&here).await);
    assert_eq!(shown["close"]["close"], "115.00");
    assert_eq!(shown["level"], "102.00");
    here.db.remove().await;
}

/// I1 (review of PR #374) — Thursday 130, Friday 120, a stop of 15 % set on Sunday: 102.00. The
/// provider corrects Friday's close to 125 an hour later: Friday stays the starting close, located
/// by its first revision, and its new value moves the level to 106.25 (lead decision 2026-12-23);
/// Thursday's 130 never counts, which would give 110.50.
#[tokio::test]
async fn a_correction_of_the_starting_close_moves_the_level_from_the_same_session() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-01", "100")).await;
    closes_after(&here, 0, &[("2027-03-11", "130"), ("2027-03-12", "120")]).await;
    set(&here, "15").await.unwrap();
    assert_eq!(stop(&page(&here).await)["level"], "102.00");
    here.clock.advance(SignedDuration::from_hours(1));
    here.eodhd.serve_prices(
        NESN,
        closes(&[("2027-03-11", "130"), ("2027-03-12", "125")]),
    );
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let shown = stop(&page(&here).await);
    assert_eq!(
        shown["highest"],
        json!({ "close": "125.00", "session": "2027-03-12" })
    );
    assert_eq!(shown["level"], "106.25");
    here.db.remove().await;
}

/// E05-REQ-71, 72, 77 — 15 % changed to 10 % then 20 % with a highest close of 130: levels 117.00
/// then 104.00, the highest close kept; the removal is listed with its author, and no stop shows.
#[tokio::test]
async fn a_change_keeps_the_highest_close_and_a_removal_ends_the_stop() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-01", "100")).await;
    closes_after(&here, 0, &[("2027-03-12", "100")]).await;
    set(&here, "15").await.unwrap();
    closes_after(&here, 2, &[("2027-03-15", "130"), ("2027-03-16", "110")]).await;
    // The form says what a percentage would give, from the highest close kept: a looser one
    // lowers the level.
    let looser = preview(&here, "20").await;
    assert_eq!(looser["highest"]["close"], "130.00");
    assert_eq!(looser["level"], "104.00");
    assert_eq!(
        looser["current"],
        json!({ "percentage": "15", "level": "110.50" })
    );
    assert_eq!(looser["lowers"], true);
    assert_eq!(preview(&here, "10").await["lowers"], false);
    let tighter = set(&here, "10").await.unwrap();
    let shown = stop(&page(&here).await);
    assert_eq!(shown["level"], "117.00");
    assert_eq!(shown["since"], "2027-03-14");
    assert_eq!(shown["changed_on"], "2027-03-16");
    let looser = set(&here, "20").await.unwrap();
    let now = page(&here).await;
    assert_eq!(stop(&now)["level"], "104.00");
    assert_eq!(entry(&now, tighter)["stop"]["act"], "changed");
    assert_eq!(entry(&now, looser)["stop"]["act"], "changed");

    let rosa = here.member("Rosa", AccessLevel::Studies).await;
    let removed = here
        .services
        .remove_stop(&rosa, Uuid::now_v7(), NESN)
        .await
        .unwrap()
        .entries[0];
    let now = page(&here).await;
    assert_eq!(stop(&now), Value::Null);
    let removal = entry(&now, removed);
    assert_eq!(removal["kind"], "stop_removal");
    assert_eq!(removal["author"], "Rosa");
    assert_eq!(removal["stop"]["percentage"], Value::Null);
    assert_eq!(removal["stop"]["act"], "removed");
    // Nothing to remove now.
    assert!(matches!(
        here.services
            .remove_stop(&here.anna, Uuid::now_v7(), NESN)
            .await,
        Err(Refusal::NoStop)
    ));
    // A stop is changed or removed, never corrected or cancelled.
    let id = now["entries"][0]["id"].as_str().unwrap().parse().unwrap();
    assert!(matches!(
        here.services
            .cancel_entry(&here.anna, Uuid::now_v7(), id, "wrong")
            .await,
        Err(Refusal::StopNotReversible)
    ));
    here.db.remove().await;
}

/// E05-REQ-73, 69 — the whole holding sold and bought again: no stop on the new holding until one
/// is set, and one set again starts from its new date's close.
#[tokio::test]
async fn a_sale_to_zero_ends_the_stop() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-01", "100")).await;
    closes_after(&here, 0, &[("2027-03-12", "130")]).await;
    set(&here, "15").await.unwrap();
    closes_after(&here, 2, &[("2027-03-15", "100")]).await;
    record(&here, &trade("sell", chf, "2027-03-15", "100")).await;
    record(&here, &trade("buy", chf, "2027-03-16", "50")).await;
    assert_eq!(stop(&page(&here).await), Value::Null);
    set(&here, "15").await.unwrap();
    let shown = stop(&page(&here).await);
    assert_eq!(shown["since"], "2027-03-16");
    assert_eq!(shown["highest"]["close"], "100.00");
    assert_eq!(shown["level"], "85.00");
    here.db.remove().await;
}

/// E05-REQ-67, 68, 23 — 0, 100 and 15.555 refused; a security not held refused; a read-only member
/// and a key set no stop; the percentage that stands is no change. Nothing is recorded.
#[tokio::test]
async fn refused_stops_record_nothing() {
    let here = ready().await;
    for bad in ["0", "100", "15.555"] {
        assert!(
            matches!(
                set(&here, bad).await,
                Err(Refusal::InvalidStopPercentage { decimals: 2 })
            ),
            "{bad}"
        );
    }
    assert!(matches!(set(&here, "15").await, Err(Refusal::NotHeldNow)));
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-01", "100")).await;
    let reader = here.member("Rosa", AccessLevel::ReadOnly).await;
    let key = here
        .services
        .create_agent_key(&here.anna, "Claude laptop", here.anna.member().id)
        .await
        .unwrap();
    let agent: Caller = here
        .services
        .agent_arrives(Some(&key.value))
        .await
        .unwrap()
        .caller
        .unwrap();
    for who in [&reader, &agent] {
        assert!(matches!(
            here.services
                .set_stop(who, Uuid::now_v7(), NESN, "15")
                .await,
            Err(Refusal::NotAllowed)
        ));
        assert!(matches!(
            here.services.remove_stop(who, Uuid::now_v7(), NESN).await,
            Err(Refusal::NotAllowed)
        ));
    }
    assert_eq!(page(&here).await["entries"].as_array().unwrap().len(), 1);
    // The same command key twice records once.
    let key = Uuid::now_v7();
    let first = here
        .services
        .set_stop(&here.anna, key, NESN, "15")
        .await
        .unwrap();
    let again = here
        .services
        .set_stop(&here.anna, key, NESN, "15")
        .await
        .unwrap();
    assert_eq!(first, again);
    assert_eq!(page(&here).await["entries"].as_array().unwrap().len(), 2);
    // M4 — a change to the percentage that stands changes nothing, and is refused.
    for same in ["15", "15.00"] {
        assert!(
            matches!(set(&here, same).await, Err(Refusal::NoChange)),
            "{same}"
        );
    }
    assert_eq!(page(&here).await["entries"].as_array().unwrap().len(), 2);
    here.db.remove().await;
}
