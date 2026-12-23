//! The group's portfolio, story 7 (epic 5): a split confirmed by a member moves the holdings and
//! the trailing stops to the new shares; while it waits, the holding is provisional. EODHD is the
//! stand-in; no test reaches the real service. Today is 14.03.2027.

mod common;

use common::eodhd::{Here, closes, here};
use jiff::SignedDuration;
use serde_json::{Value, json};
use steadyinvest_services::{CashRequest, Clock, Refusal, portfolio_json, trade_preview_json};
use steadyinvest_store::{PortfolioCommand, PortfolioOutcome};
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

fn deposit(account: Uuid, date: &str, amount: &str) -> CashRequest {
    CashRequest {
        kind: "deposit".to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        amount: amount.to_string(),
        ..CashRequest::default()
    }
}

fn trade(kind: &str, account: Uuid, date: &str, quantity: &str, price: &str) -> CashRequest {
    let settled = quantity.parse::<i64>().unwrap() * price.parse::<i64>().unwrap();
    CashRequest {
        kind: kind.to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        amount: settled.to_string(),
        security: Some(NESN.to_string()),
        quantity: Some(quantity.to_string()),
        price: Some(price.to_string()),
        fees: Some("0".to_string()),
        ..CashRequest::default()
    }
}

fn opening(account: Uuid, date: &str, quantity: &str, cost: &str) -> CashRequest {
    CashRequest {
        kind: "opening_holding".to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        security: Some(NESN.to_string()),
        quantity: Some(quantity.to_string()),
        cost: Some(cost.to_string()),
        cost_chf: Some(cost.to_string()),
        ..CashRequest::default()
    }
}

async fn record(here: &Here, request: &CashRequest) -> Result<i32, Refusal> {
    let done = here
        .services
        .record_entry(&here.anna, Uuid::now_v7(), request)
        .await?;
    Ok(done.entries[0])
}

async fn page(here: &Here) -> Value {
    portfolio_json(&here.services.portfolio(&here.anna).await.unwrap())
}

fn holding(page: &Value) -> Value {
    page["holdings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["symbol"] == NESN)
        .cloned()
        .unwrap_or(Value::Null)
}

fn cash(page: &Value) -> Value {
    page["accounts"][0]["cash"].clone()
}

/// Closes served for the next run, then the run, `days` later.
async fn closes_after(here: &Here, days: i64, sessions: &[(&str, &str)]) {
    here.clock.advance(SignedDuration::from_hours(24 * days));
    here.eodhd.serve_prices(NESN, closes(sessions));
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
}

/// A split of NESN.SW on the 16th, read by a run two days on, with closes on both sides; the id of
/// the split that waits.
async fn split_waits(here: &Here, ratio: &str, sessions: &[(&str, &str)]) -> Uuid {
    here.eodhd.serve_splits(NESN, &[("2027-03-16", ratio)]);
    closes_after(here, 2, sessions).await;
    let open = here.services.open_splits(&here.anna).await.unwrap();
    open.iter()
        .find(|o| o.symbol == NESN)
        .expect("the split waits")
        .id
}

/// The trade form of a buy of NESN.SW, as the page reads it.
async fn preview_of(here: &Here, account: Uuid) -> Value {
    let request = trade("buy", account, "2027-03-16", "1", "100");
    let preview = here.services.trade_preview(&here.anna, &request).await;
    trade_preview_json(&preview.unwrap())
}

/// E05-REQ-78, 80, 81, 82, 79 — worked example A: 10 shares bought at 600, a stop of 15 % from a
/// highest close of 1,000 (level 850). The 10:1 split waits: the holding names it and is
/// provisional, the stop has no level and never says « reached » although the close of 100 is
/// under 850, the totals are incomplete and the trade form says that an entry dated from the 16th
/// is on the new shares. Confirmed: 100 shares at 60, the cost in CHF unchanged, the level 85, not
/// reached; the rescale is recorded with the decision, by Anna.
#[tokio::test]
async fn worked_example_a_a_confirmed_split_moves_the_holding_and_the_stop() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &deposit(chf, "2027-03-01", "6000"))
        .await
        .unwrap();
    record(&here, &trade("buy", chf, "2027-03-02", "10", "600"))
        .await
        .unwrap();
    closes_after(&here, 0, &[("2027-03-12", "1000")]).await;
    here.services
        .set_stop(&here.anna, Uuid::now_v7(), NESN, "15")
        .await
        .unwrap();
    assert_eq!(holding(&page(&here).await)["stop"]["level"], "850.00");

    let id = split_waits(
        &here,
        "10.000000/1.000000",
        &[
            ("2027-03-12", "1000"),
            ("2027-03-15", "1000"),
            ("2027-03-16", "100"),
        ],
    )
    .await;
    let waiting = page(&here).await;
    let h = holding(&waiting);
    assert_eq!(h["provisional"], "split_waiting");
    assert_eq!(h["open_splits"][0]["new_shares"], "10");
    assert_eq!(h["open_splits"][0]["date"], "2027-03-16");
    assert_eq!(
        (&h["quantity"], &h["average"]),
        (&json!("10"), &json!("600.00"))
    );
    for field in ["value_chf", "gain_chf", "weight"] {
        assert_eq!(h[field], Value::Null, "{field}");
    }
    assert_eq!(h["stop"]["provisional"], true);
    assert_eq!(h["stop"]["level"], Value::Null);
    assert_eq!(h["stop"]["reached"], false);
    assert_eq!(waiting["totals"]["incomplete"], true);
    assert_eq!(
        waiting["incomplete"],
        json!([{ "cause": "split_waiting", "symbol": NESN }])
    );
    let preview = preview_of(&here, chf).await;
    assert_eq!(preview["open_splits"][0]["date"], "2027-03-16");
    assert_eq!(preview["open_splits"][0]["new_shares"], "10");
    assert_eq!(waiting["split_rescales"], json!([]));

    here.services.confirm_split(&here.anna, id).await.unwrap();
    let confirmed = page(&here).await;
    let h = holding(&confirmed);
    assert_eq!(h["provisional"], Value::Null);
    assert_eq!(
        (&h["quantity"], &h["average"]),
        (&json!("100"), &json!("60.00"))
    );
    assert_eq!(h["cost_chf"], "6000.00");
    assert_eq!(
        (&h["value_chf"], &h["gain_chf"]),
        (&json!("10000.00"), &json!("4000.00"))
    );
    let stop = &h["stop"];
    assert_eq!(stop["provisional"], false);
    assert_eq!(stop["highest"]["close"], "100.00");
    assert_eq!(stop["level"], "85.00");
    assert_eq!(stop["reached"], false);
    assert_eq!(stop["fall_chf"], "1500.00");
    assert_eq!(confirmed["incomplete"], json!([]));
    assert_eq!(preview_of(&here, chf).await["open_splits"], json!([]));
    // E05-REQ-79 — the record agrees with the replay.
    let rescales = &confirmed["split_rescales"];
    assert_eq!(rescales.as_array().unwrap().len(), 1, "{rescales}");
    let line = &rescales[0];
    assert_eq!(
        (
            &line["symbol"],
            &line["new_shares"],
            &line["old_shares"],
            &line["date"]
        ),
        (
            &json!(NESN),
            &json!("10"),
            &json!("1"),
            &json!("2027-03-16")
        )
    );
    assert_eq!(
        (&line["quantity_before"], &line["quantity_after"]),
        (&json!("10"), &h["quantity"])
    );
    assert_eq!(
        (&line["average_before"], &line["average_after"]),
        (&json!("600.00"), &h["average"])
    );
    assert_eq!(line["cost_chf"], h["cost_chf"]);
    assert_eq!(
        (&line["by"], &line["account"]["name"]),
        (&json!("Anna"), &json!("UBS CHF"))
    );

    // E05-REQ-84 — after the confirmation, a buy dated before the split, typed now: 5 at 610 are
    // 50 new shares, for 3,050; the record of the confirmation stays as it was.
    record(&here, &deposit(chf, "2027-03-01", "3050"))
        .await
        .unwrap();
    record(&here, &trade("buy", chf, "2027-03-10", "5", "610"))
        .await
        .unwrap();
    let later = page(&here).await;
    let h = holding(&later);
    assert_eq!(
        (&h["quantity"], &h["cost_chf"]),
        (&json!("150"), &json!("9050.00"))
    );
    assert_eq!(h["value_chf"], "15000.00");
    assert_eq!(later["split_rescales"], confirmed["split_rescales"]);
    here.db.remove().await;
}

/// E05-REQ-79 (fault injection) — when the record of the rescale fails, the confirmation stores
/// neither it nor the decision: the split still waits, and confirms once the fault is gone.
#[tokio::test]
async fn a_failed_record_stores_no_decision() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-02", "10", "600"))
        .await
        .unwrap();
    let id = split_waits(
        &here,
        "10.000000/1.000000",
        &[("2027-03-15", "1000"), ("2027-03-16", "100")],
    )
    .await;
    here.db
        .run_as_owner(
            "CREATE FUNCTION refuse_rescale() RETURNS trigger LANGUAGE plpgsql AS \
             $$ BEGIN RAISE EXCEPTION 'injected'; END $$",
        )
        .await;
    here.db
        .run_as_owner(
            "CREATE TRIGGER refuse_rescale BEFORE INSERT ON portfolio_split_rescales \
             FOR EACH ROW EXECUTE FUNCTION refuse_rescale()",
        )
        .await;
    let decisions = here.db.digest("split_decisions").await;
    let held = here.db.digest("portfolio_held").await;
    assert!(here.services.confirm_split(&here.anna, id).await.is_err());
    assert_eq!(here.db.digest("split_decisions").await, decisions);
    assert_eq!(here.db.digest("portfolio_held").await, held);
    assert_eq!(
        here.db.digest("portfolio_split_rescales").await,
        "0:d41d8cd98f00b204e9800998ecf8427e"
    );
    let still = page(&here).await;
    assert_eq!(holding(&still)["provisional"], "split_waiting");
    assert_eq!(holding(&still)["quantity"], "10");

    here.db
        .run_as_owner("DROP TRIGGER refuse_rescale ON portfolio_split_rescales")
        .await;
    here.services.confirm_split(&here.anna, id).await.unwrap();
    assert_eq!(holding(&page(&here).await)["quantity"], "100");
    here.db.remove().await;
}

/// E05-REQ-83 — a rejected split leaves the holding, its cost and its stop as they were: the close
/// of 100 is then a fall, and the stop of level 850 is reached.
#[tokio::test]
async fn a_rejected_split_leaves_the_holdings() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-02", "10", "600"))
        .await
        .unwrap();
    closes_after(&here, 0, &[("2027-03-12", "1000")]).await;
    here.services
        .set_stop(&here.anna, Uuid::now_v7(), NESN, "15")
        .await
        .unwrap();
    let id = split_waits(
        &here,
        "10.000000/1.000000",
        &[("2027-03-12", "1000"), ("2027-03-16", "100")],
    )
    .await;
    here.services.reject_split(&here.anna, id).await.unwrap();
    let after = page(&here).await;
    let h = holding(&after);
    assert_eq!(
        (&h["quantity"], &h["average"]),
        (&json!("10"), &json!("600.00"))
    );
    assert_eq!(h["cost_chf"], "6000.00");
    assert_eq!(h["provisional"], Value::Null);
    assert_eq!(h["stop"]["level"], "850.00");
    assert_eq!(h["stop"]["reached"], true);
    assert_eq!(after["split_rescales"], json!([]));
    here.db.remove().await;
}

/// E05-REQ-32, 84, 67 — through a confirmed 2:1 split, 10 old shares are 20 new ones: a sale of 15
/// after it leaves 5, the portfolio still holds the security and a stop may be set; a sale of 6
/// more the same day is refused with the 20 held that day before its sales; a sale dated before the split counts old shares and is refused
/// with the 10 held then; a sale of the last 5 ends the holding.
#[tokio::test]
async fn a_sale_after_a_split_takes_new_shares() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-02", "10", "90"))
        .await
        .unwrap();
    let id = split_waits(
        &here,
        "2.000000/1.000000",
        &[("2027-03-15", "90"), ("2027-03-16", "45")],
    )
    .await;
    here.services.confirm_split(&here.anna, id).await.unwrap();
    record(&here, &trade("sell", chf, "2027-03-16", "15", "45"))
        .await
        .unwrap();
    let h = holding(&page(&here).await);
    assert_eq!(
        (&h["quantity"], &h["average"]),
        (&json!("5"), &json!("45.00"))
    );
    assert!(
        here.db.digest("held_securities").await.starts_with("1:"),
        "the job still updates it"
    );
    here.services
        .set_stop(&here.anna, Uuid::now_v7(), NESN, "10")
        .await
        .unwrap();
    let refused = record(&here, &trade("sell", chf, "2027-03-16", "6", "45")).await;
    assert!(
        matches!(&refused, Err(Refusal::MoreThanHeld { held, .. }) if held == "20"),
        "{refused:?}"
    );
    let refused = record(&here, &trade("sell", chf, "2027-03-10", "15", "90")).await;
    assert!(
        matches!(&refused, Err(Refusal::MoreThanHeld { on, held }) if on == "2027-03-10" && held == "10"),
        "{refused:?}"
    );
    record(&here, &trade("sell", chf, "2027-03-16", "5", "45"))
        .await
        .unwrap();
    let sold = page(&here).await;
    assert_eq!(holding(&sold), Value::Null);
    assert!(here.db.digest("held_securities").await.starts_with("0:"));
    here.db.remove().await;
}

/// E05-REQ-84 — an opening holding dated before a split that is history (in the first feed, before
/// the first figure) reads on the new shares: 10 shares at a cost of 3,000 are 30 at 100.
#[tokio::test]
async fn an_opening_holding_before_a_history_split_reads_on_the_new_shares() {
    let here = here().await.with_key().await;
    here.eodhd
        .serve_splits(NESN, &[("2001-06-01", "3.000000/1.000000")]);
    here.services.look_up(&here.anna, NESN).await.unwrap();
    let feed = here.services.splits(&here.anna, NESN).await.unwrap();
    assert_eq!(feed.len(), 1);
    assert!(feed[0].in_use, "history: {feed:?}");
    let chf = account(&here).await;
    record(&here, &opening(chf, "2000-01-03", "10", "3000"))
        .await
        .unwrap();
    let h = holding(&page(&here).await);
    assert_eq!(
        (&h["quantity"], &h["average"]),
        (&json!("30"), &json!("100.00"))
    );
    assert_eq!(h["cost_chf"], "3000.00");
    assert_eq!(h["provisional"], Value::Null);
    here.db.remove().await;
}

/// E05-REQ-81 — a split announced for a later day suspends nothing: the holding is not
/// provisional, and the trade form still says that an entry from that day is on the new shares.
#[tokio::test]
async fn an_announced_split_leaves_the_holding_valued() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-02", "10", "600"))
        .await
        .unwrap();
    here.eodhd
        .serve_splits(NESN, &[("2027-04-01", "10.000000/1.000000")]);
    closes_after(&here, 0, &[("2027-03-12", "1000")]).await;
    let now = page(&here).await;
    let h = holding(&now);
    assert_eq!(h["open_splits"][0]["state"], "announced");
    assert_eq!(h["provisional"], Value::Null);
    assert_eq!(h["value_chf"], "10000.00");
    assert_eq!(now["incomplete"], json!([]));
    let preview = preview_of(&here, chf).await;
    assert_eq!(preview["open_splits"][0]["date"], "2027-04-01");
    here.db.remove().await;
}

/// Done when, end to end — a deposit, a buy, a dividend and a confirmed 2:1 split, with the
/// recorded answers of EODHD: the cash, the quantity, the cost and the market value in CHF at each
/// step.
#[tokio::test]
async fn a_deposit_a_buy_a_dividend_and_a_split() {
    let here = ready().await;
    let chf = account(&here).await;
    let step = async |cash_now: &str, quantity: &str, cost: &str, value: &str| {
        let now = page(&here).await;
        let h = holding(&now);
        assert_eq!(cash(&now), cash_now, "{now}");
        assert_eq!(
            (&h["quantity"], &h["cost_chf"], &h["value_chf"]),
            (&json!(quantity), &json!(cost), &json!(value)),
            "{now}"
        );
    };
    record(&here, &deposit(chf, "2027-03-01", "10000"))
        .await
        .unwrap();
    assert_eq!(cash(&page(&here).await), "10000.00");
    record(&here, &trade("buy", chf, "2027-03-02", "10", "400"))
        .await
        .unwrap();
    closes_after(&here, 0, &[("2027-03-12", "500")]).await;
    step("6000.00", "10", "4000.00", "5000.00").await;
    let dividend = CashRequest {
        kind: "dividend".to_string(),
        date: "2027-03-10".to_string(),
        bank_account: Some(chf),
        amount: "65.00".to_string(),
        security: Some(NESN.to_string()),
        gross: Some("100".to_string()),
        withheld: Some("35".to_string()),
        country: Some("CH".to_string()),
        ..CashRequest::default()
    };
    record(&here, &dividend).await.unwrap();
    step("6065.00", "10", "4000.00", "5000.00").await;
    let id = split_waits(
        &here,
        "2.000000/1.000000",
        &[("2027-03-12", "500"), ("2027-03-16", "250")],
    )
    .await;
    let waiting = page(&here).await;
    assert_eq!(holding(&waiting)["value_chf"], Value::Null);
    here.services.confirm_split(&here.anna, id).await.unwrap();
    step("6065.00", "20", "4000.00", "5000.00").await;
    assert_eq!(holding(&page(&here).await)["dividends_chf"], "65.00");
    here.db.remove().await;
}

/// Review of story 6 — a setting or a removal of a stop prepared from entries that are no longer
/// the latest is refused as `Changed`, and nothing is written: the services read again.
#[tokio::test]
async fn a_stop_prepared_on_stale_entries_is_changed() {
    let here = ready().await;
    let chf = account(&here).await;
    let first = record(&here, &trade("buy", chf, "2027-03-02", "10", "600"))
        .await
        .unwrap();
    record(&here, &trade("buy", chf, "2027-03-03", "1", "600"))
        .await
        .unwrap();
    let view = here.services.portfolio(&here.anna).await.unwrap();
    let security = view.entries[0].trade.as_ref().unwrap().security;
    let store = here.db.shared_store().await;
    let entries = here.db.digest("portfolio_entries").await;
    for percentage in [Some("15".parse().unwrap()), None] {
        let command = PortfolioCommand::Stop {
            security,
            date: "2027-03-14".parse().unwrap(),
            percentage,
            change: false,
            read_up_to: Some(first),
        };
        let found = store
            .portfolio_command(
                Uuid::now_v7(),
                here.anna.member().id,
                &command,
                false,
                here.clock.now(),
            )
            .await
            .unwrap();
        assert!(matches!(found, PortfolioOutcome::Changed), "{found:?}");
    }
    assert_eq!(here.db.digest("portfolio_entries").await, entries);
    here.db.remove().await;
}

/// E05-REQ-32, 82 — while a split waits, an entry after its day must hold in both readings, without
/// the split and with it, so that no decision leaves a day below zero: with 10 shares and a 2:1
/// split waiting, a sale of the 20 new shares is refused until the split is confirmed, then
/// accepted; with 100 shares and a 1:10 split waiting, a sale of 100 is refused, for once the split
/// is confirmed the account holds 10.
#[tokio::test]
async fn while_a_split_waits_an_entry_holds_in_both_readings() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-02", "10", "90"))
        .await
        .unwrap();
    let id = split_waits(
        &here,
        "2.000000/1.000000",
        &[("2027-03-15", "90"), ("2027-03-16", "45")],
    )
    .await;
    let refused = record(&here, &trade("sell", chf, "2027-03-16", "20", "45")).await;
    assert!(
        matches!(&refused, Err(Refusal::MoreThanHeldSplitWaiting { held, ratio, split_date, .. })
            if held == "10" && ratio == "2:1" && split_date == "2027-03-16"),
        "{refused:?}"
    );
    here.services.confirm_split(&here.anna, id).await.unwrap();
    record(&here, &trade("sell", chf, "2027-03-16", "20", "45"))
        .await
        .unwrap();
    assert_eq!(holding(&page(&here).await), Value::Null);
    here.db.remove().await;

    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-02", "100", "9"))
        .await
        .unwrap();
    split_waits(
        &here,
        "1.000000/10.000000",
        &[("2027-03-15", "9"), ("2027-03-16", "90")],
    )
    .await;
    let refused = record(&here, &trade("sell", chf, "2027-03-16", "100", "9")).await;
    assert!(
        matches!(&refused, Err(Refusal::MoreThanHeldSplitWaiting { held, ratio, .. })
            if held == "10" && ratio == "1:10"),
        "{refused:?}"
    );
    record(&here, &trade("sell", chf, "2027-03-16", "10", "90"))
        .await
        .unwrap();
    here.db.remove().await;
}

/// A trade of NESN.SW with its settled amount as typed.
fn trade_of(
    kind: &str,
    account: Uuid,
    date: &str,
    quantity: &str,
    price: &str,
    amount: &str,
) -> CashRequest {
    CashRequest {
        amount: amount.to_string(),
        quantity: Some(quantity.to_string()),
        price: Some(price.to_string()),
        ..trade(kind, account, date, "1", "1")
    }
}

/// The open split of NESN.SW dated `date`, `new` for `old`.
async fn open_split(here: &Here, date: &str, new: i64, old: i64) -> Uuid {
    let open = here.services.open_splits(&here.anna).await.unwrap();
    open.iter()
        .find(|o| {
            o.symbol == NESN
                && o.split.date.to_string() == date
                && o.split.new_shares == new.into()
                && o.split.old_shares == old.into()
        })
        .unwrap_or_else(|| panic!("{date} {new}:{old} waits: {open:?}"))
        .id
}

/// The id of the entry numbered `number`.
async fn entry_id(here: &Here, number: i32) -> Uuid {
    let view = here.services.portfolio(&here.anna).await.unwrap();
    view.entries.iter().find(|e| e.number == number).unwrap().id
}

/// Review of #375, I1 (ratio) — 10 bought, a 3:1 split confirmed, 25 sold after it: 5 left. The
/// provider corrects the ratio to 2:1 on the same day. While the correction waits, an entry has to
/// hold in its reading, which replaces the 3:1 rather than adding to it: a sale of 1 more is
/// refused, the split named. Confirming the correction would leave the account at 20 − 25 = −5:
/// refused at the store and in the services, nothing written; once the sale is corrected to 15,
/// the confirmation goes through, and 5 shares are left.
#[tokio::test]
async fn a_corrected_ratio_that_would_leave_a_day_below_zero_is_refused() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-02", "10", "90"))
        .await
        .unwrap();
    let three = split_waits(
        &here,
        "3.000000/1.000000",
        &[("2027-03-15", "90"), ("2027-03-16", "30")],
    )
    .await;
    here.services
        .confirm_split(&here.anna, three)
        .await
        .unwrap();
    closes_after(&here, 4, &[("2027-03-16", "30"), ("2027-03-19", "30")]).await;
    let sale = record(&here, &trade("sell", chf, "2027-03-20", "25", "30"))
        .await
        .unwrap();
    assert_eq!(holding(&page(&here).await)["quantity"], "5");

    here.eodhd
        .serve_splits(NESN, &[("2027-03-16", "2.000000/1.000000")]);
    closes_after(&here, 1, &[("2027-03-19", "30"), ("2027-03-20", "45")]).await;
    let two = open_split(&here, "2027-03-16", 2, 1).await;
    let refused = record(&here, &trade("sell", chf, "2027-03-21", "1", "30")).await;
    assert!(
        matches!(&refused, Err(Refusal::MoreThanHeldSplitWaiting { on, held, ratio, split_date })
            if on == "2027-03-20" && held == "20" && ratio == "2:1" && split_date == "2027-03-16"),
        "{refused:?}"
    );

    let decisions = here.db.digest("split_decisions").await;
    let store = here.db.shared_store().await;
    let found = store
        .confirm_split(two, here.anna.member().id, here.clock.now())
        .await
        .unwrap();
    assert!(
        matches!(&found, steadyinvest_store::Confirmation::LeavesBelowZero { account, date, left }
            if account == "UBS CHF" && date.to_string() == "2027-03-20" && left.to_string() == "-5"),
        "{found:?}"
    );
    let refused = here.services.confirm_split(&here.anna, two).await;
    assert!(
        matches!(&refused, Err(Refusal::SplitLeavesBelowZero { account, on, missing })
            if account == "UBS CHF" && on == "2027-03-20" && missing == "5"),
        "{refused:?}"
    );
    assert_eq!(here.db.digest("split_decisions").await, decisions);
    open_split(&here, "2027-03-16", 2, 1).await;

    // The fix: the sale corrected first, then the confirmation.
    let id = entry_id(&here, sale).await;
    here.services
        .correct_entry(
            &here.anna,
            Uuid::now_v7(),
            id,
            "ratio corrected",
            &trade("sell", chf, "2027-03-20", "15", "30"),
        )
        .await
        .unwrap();
    here.services.confirm_split(&here.anna, two).await.unwrap();
    let h = holding(&page(&here).await);
    assert_eq!(
        (&h["quantity"], &h["provisional"]),
        (&json!("5"), &Value::Null)
    );
    here.db.remove().await;
}

/// Review of #375, I1 (date) and M1 — a 2:1 split confirmed on the 20th; 10 bought on the 2nd and
/// 5 on the 18th, on the old shares: 30 on the shares of now; 28 sold on the 25th, 2 left. The
/// provider moves the split to the 16th: the buy of the 18th is then on the new shares, and the
/// account would hold 20 + 5 − 28 = −3 on the 25th. Refused; once the sale is corrected to 20, the
/// confirmation goes through, 5 are left, and its record names the account, whose buy of the 18th
/// moved: 30 before, 25 after.
#[tokio::test]
async fn a_moved_date_that_would_leave_a_day_below_zero_is_refused() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-02", "10", "90"))
        .await
        .unwrap();
    here.eodhd
        .serve_splits(NESN, &[("2027-03-20", "2.000000/1.000000")]);
    closes_after(&here, 7, &[("2027-03-19", "90"), ("2027-03-20", "45")]).await;
    let first = open_split(&here, "2027-03-20", 2, 1).await;
    here.services
        .confirm_split(&here.anna, first)
        .await
        .unwrap();
    record(&here, &trade("buy", chf, "2027-03-18", "5", "90"))
        .await
        .unwrap();
    closes_after(&here, 4, &[("2027-03-20", "45"), ("2027-03-24", "45")]).await;
    let sale = record(&here, &trade("sell", chf, "2027-03-25", "28", "45"))
        .await
        .unwrap();
    assert_eq!(holding(&page(&here).await)["quantity"], "2");

    here.eodhd
        .serve_splits(NESN, &[("2027-03-16", "2.000000/1.000000")]);
    closes_after(&here, 1, &[("2027-03-24", "45"), ("2027-03-25", "45")]).await;
    let moved = open_split(&here, "2027-03-16", 2, 1).await;
    let decisions = here.db.digest("split_decisions").await;
    let refused = here.services.confirm_split(&here.anna, moved).await;
    assert!(
        matches!(&refused, Err(Refusal::SplitLeavesBelowZero { account, on, missing })
            if account == "UBS CHF" && on == "2027-03-25" && missing == "3"),
        "{refused:?}"
    );
    assert_eq!(here.db.digest("split_decisions").await, decisions);

    let id = entry_id(&here, sale).await;
    here.services
        .correct_entry(
            &here.anna,
            Uuid::now_v7(),
            id,
            "split moved",
            &trade("sell", chf, "2027-03-25", "20", "45"),
        )
        .await
        .unwrap();
    here.services
        .confirm_split(&here.anna, moved)
        .await
        .unwrap();
    let after = page(&here).await;
    assert_eq!(holding(&after)["quantity"], "5");
    let line = after["split_rescales"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["date"] == "2027-03-16")
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(
        (&line["quantity_before"], &line["quantity_after"]),
        (&json!("30"), &json!("25")),
        "{after}"
    );
    here.db.remove().await;
}

/// Review of #375, I1 (several) — a 2:1 split on the 10th and a 1:4 on the 12th both wait, with 10
/// shares bought on the 2nd: 10, 20, 2.5 or 5 on the 13th as members decide. A sale of 5 holds
/// without them and with both, but not with the 1:4 alone: refused, the 1:4 named. A sale of 2
/// holds in every reading; the 1:4 alone confirmed leaves 0.5, still provisional while the 2:1
/// waits.
#[tokio::test]
async fn an_entry_holds_with_each_waiting_split_alone() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-02", "10", "90"))
        .await
        .unwrap();
    here.eodhd.serve_splits(
        NESN,
        &[
            ("2027-03-10", "2.000000/1.000000"),
            ("2027-03-12", "1.000000/4.000000"),
        ],
    );
    closes_after(&here, 2, &[("2027-03-15", "180"), ("2027-03-16", "180")]).await;
    let quarter = open_split(&here, "2027-03-12", 1, 4).await;
    let refused = record(&here, &trade("sell", chf, "2027-03-13", "5", "180")).await;
    assert!(
        matches!(&refused, Err(Refusal::MoreThanHeldSplitWaiting { held, ratio, split_date, .. })
            if held == "2.5" && ratio == "1:4" && split_date == "2027-03-12"),
        "{refused:?}"
    );
    record(&here, &trade("sell", chf, "2027-03-13", "2", "180"))
        .await
        .unwrap();
    here.services
        .confirm_split(&here.anna, quarter)
        .await
        .unwrap();
    let h = holding(&page(&here).await);
    assert_eq!(
        (&h["quantity"], &h["provisional"]),
        (&json!("0.5"), &json!("split_waiting"))
    );
    here.db.remove().await;
}

/// Review of #375, I2 — 10 shares through a 1:3 split are 3.333333 (6 decimals, toward zero);
/// sold 3 and then 0.333333, none is left: the remainder below 0.000001 share counts as zero, the
/// holding ends, the portfolio no longer holds the security and a stop cannot be set. The same
/// through a 5:3 split: 16.666666, all sold.
#[tokio::test]
async fn a_remainder_below_a_millionth_of_a_share_is_none() {
    for (ratio, new, old, shown, last, amount) in [
        ("1.000000/3.000000", 1, 3, "3.333333", "0.333333", "30.00"),
        (
            "5.000000/3.000000",
            5,
            3,
            "16.666666",
            "13.666666",
            "1230.00",
        ),
    ] {
        let here = ready().await;
        let chf = account(&here).await;
        record(&here, &trade("buy", chf, "2027-03-02", "10", "90"))
            .await
            .unwrap();
        let id = split_waits(&here, ratio, &[("2027-03-15", "90"), ("2027-03-16", "90")]).await;
        here.services.confirm_split(&here.anna, id).await.unwrap();
        let h = holding(&page(&here).await);
        assert_eq!(h["quantity"], shown, "{new}:{old}");
        here.services
            .set_stop(&here.anna, Uuid::now_v7(), NESN, "15")
            .await
            .unwrap();
        record(&here, &trade("sell", chf, "2027-03-16", "3", "90"))
            .await
            .unwrap();
        record(
            &here,
            &trade_of("sell", chf, "2027-03-16", last, "90", amount),
        )
        .await
        .unwrap();
        let after = page(&here).await;
        assert_eq!(holding(&after), Value::Null, "{new}:{old}: {after}");
        assert_eq!(
            here.db.digest("held_securities").await,
            "0:d41d8cd98f00b204e9800998ecf8427e",
            "{new}:{old}"
        );
        let refused = here
            .services
            .set_stop(&here.anna, Uuid::now_v7(), NESN, "10")
            .await;
        assert!(matches!(refused, Err(Refusal::NotHeldNow)), "{refused:?}");
        here.db.remove().await;
    }
}

/// Counter-review of #375 — 10 shares bought for CHF 90,000, then a 1:3 split confirmed: 3.333333
/// shares, and the cost stays CHF 90,000.00 on the page and in the record of the decision; the
/// reading to 6 decimals moves the average, never the cost.
#[tokio::test]
async fn reading_to_six_decimals_never_moves_the_cost() {
    let here = ready().await;
    let chf = account(&here).await;
    record(&here, &trade("buy", chf, "2027-03-02", "10", "9000"))
        .await
        .unwrap();
    let id = split_waits(
        &here,
        "1.000000/3.000000",
        &[("2027-03-15", "9000"), ("2027-03-16", "27000")],
    )
    .await;
    here.services.confirm_split(&here.anna, id).await.unwrap();
    let after = page(&here).await;
    let h = holding(&after);
    assert_eq!(
        (&h["quantity"], &h["cost"], &h["cost_chf"]),
        (&json!("3.333333"), &json!("90000.00"), &json!("90000.00"))
    );
    let line = &after["split_rescales"][0];
    assert_eq!(
        (&line["quantity_after"], &line["cost_chf"]),
        (&json!("3.333333"), &json!("90000.00"))
    );
    here.db.remove().await;
}
