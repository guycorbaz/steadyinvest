//! The group's portfolio, story 4 (epic 5): the market value, the unrealised gain and the weight
//! of each holding in CHF, the totals, and an incomplete total that names its causes. EODHD is the
//! stand-in; no test reaches the real service.

mod common;

use common::eodhd::{Here, bars, closes, fundamentals, here};
use jiff::SignedDuration;
use serde_json::{Value, json};
use steadyinvest_services::{CashRequest, Refusal, portfolio_json};
use uuid::Uuid;

const NESN: &str = "NESN.SW";
/// A company quoted in dollars, which nobody follows or studies.
const USDCO: &str = "USDC.US";

async fn ready() -> Here {
    let here = here().await.with_key().await;
    here.services.look_up(&here.anna, NESN).await.unwrap();
    here
}

async fn account(here: &Here, name: &str, currency: &str) -> Uuid {
    here.services
        .create_bank_account(&here.anna, Uuid::now_v7(), name, currency)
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

fn buy(
    account: Uuid,
    symbol: &str,
    date: &str,
    quantity: &str,
    price: &str,
    settled: &str,
) -> CashRequest {
    CashRequest {
        kind: "buy".to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        amount: settled.to_string(),
        security: Some(symbol.to_string()),
        quantity: Some(quantity.to_string()),
        price: Some(price.to_string()),
        fees: Some("0".to_string()),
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

fn holding<'a>(page: &'a Value, symbol: &str) -> &'a Value {
    page["holdings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["symbol"] == symbol)
        .unwrap_or_else(|| panic!("{symbol}: {page}"))
}

/// E05-REQ-46, 47, 48, 49, 51, 54 — worked example C: a USD bank account, 100 shares bought at
/// USD 100 at 0.90 (cost CHF 9,000); close USD 120, rate 0.72: value CHF 8,640, a loss of 360 in
/// CHF and a gain of 2,000 in dollars, each with its word; the cash at zero weighs 0 %. Every value
/// is an exact string. Seven days on, the close and the rate are fresh; eight days on, both are
/// stale, named, and the totals incomplete.
#[tokio::test]
async fn worked_example_c_and_a_stale_rate() {
    let here = ready().await;
    let mut company = fundamentals("Dollar Company", "USD", "900");
    company["General"]["CurrencyCode"] = json!("USD");
    company["General"]["Exchange"] = json!("US");
    here.eodhd.serve(USDCO, company, bars("100"));
    here.services.look_up(&here.anna, USDCO).await.unwrap();
    let usd = account(&here, "UBS USD", "USD").await;
    here.eodhd
        .serve_prices("USDCHF.FOREX", closes(&[("2027-03-01", "0.90")]));
    here.update().await;
    record(&here, &deposit(usd, "2027-03-01", "10000"))
        .await
        .unwrap();
    record(&here, &buy(usd, USDCO, "2027-03-01", "100", "100", "10000"))
        .await
        .unwrap();
    here.eodhd
        .serve_prices(USDCO, closes(&[("2027-03-12", "120")]));
    here.eodhd.serve_prices(
        "USDCHF.FOREX",
        closes(&[("2027-03-01", "0.90"), ("2027-03-12", "0.72")]),
    );
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);

    let page = page(&here).await;
    let h = holding(&page, USDCO);
    assert_eq!(
        h["close"],
        json!({ "close": "120.00", "session": "2027-03-12", "stale": false, "typed_by": null })
    );
    assert_eq!(
        h["rate"],
        json!({ "rate": "0.72", "session": "2027-03-12", "stale": false })
    );
    assert_eq!(h["cost"], "10000.00");
    assert_eq!(h["cost_chf"], "9000.00");
    assert_eq!(h["value"], "12000.00");
    assert_eq!(h["value_chf"], "8640.00");
    assert_eq!(
        (&h["gain_chf"], &h["gain_chf_kind"]),
        (&json!("-360.00"), &json!("loss"))
    );
    assert_eq!(
        (&h["gain"], &h["gain_kind"]),
        (&json!("2000.00"), &json!("gain"))
    );
    assert_eq!(h["weight"], "100.0");
    assert_eq!(h["provisional"], Value::Null);
    assert_eq!((&h["validated"], &h["zone"]), (&json!(false), &Value::Null));
    assert_eq!(
        page["totals"],
        json!({
            "value_chf": "8640.00",
            "holdings_value_chf": "8640.00",
            "cost_chf": "9000.00",
            "valued_cost_chf": "9000.00",
            "gain_chf": "-360.00",
            "gain_chf_kind": "loss",
            "cash_chf": "0.00",
            "cash_weight": "0.0",
            "incomplete": false,
        })
    );
    assert_eq!(page["incomplete"], json!([]));

    // E05-REQ-51 — 7 calendar days after the session: fresh.
    here.clock.advance(SignedDuration::from_hours(24 * 5));
    let fresh = self::page(&here).await;
    assert_eq!(fresh["incomplete"], json!([]), "{fresh}");
    // 8 days: the close and the rate are stale, the totals incomplete, the values still shown.
    here.clock.advance(SignedDuration::from_hours(24));
    let stale = self::page(&here).await;
    let h = holding(&stale, USDCO);
    assert_eq!(h["close"]["stale"], true);
    assert_eq!(h["rate"]["stale"], true);
    assert_eq!(h["value_chf"], "8640.00");
    assert_eq!(stale["totals"]["incomplete"], true);
    assert_eq!(
        stale["incomplete"],
        json!([
            { "cause": "stale_price", "symbol": USDCO, "session": "2027-03-12" },
            { "cause": "stale_rate", "currency": "USD", "session": "2027-03-12",
              "of": [USDCO] },
        ])
    );
    here.db.remove().await;
}

/// E05-REQ-48, 49, 50, 52, 55 — holdings of CHF 9,000 and cash of 1,000 weigh 90 % and 10 %; then
/// a close 8 days old, a holding never priced and a bank account in a currency without a rate:
/// each named, the totals and weights marked incomplete; the holdings by weight, highest first,
/// one without a value last.
#[tokio::test]
async fn weights_include_the_cash_and_an_incomplete_total_says_why() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &deposit(chf, "2027-03-01", "10000"))
        .await
        .unwrap();
    record(&here, &buy(chf, NESN, "2027-03-02", "100", "90", "9000"))
        .await
        .unwrap();
    here.eodhd
        .serve_prices(NESN, closes(&[("2027-03-13", "90")]));
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let page = page(&here).await;
    let h = holding(&page, NESN);
    assert_eq!(
        (&h["value_chf"], &h["weight"]),
        (&json!("9000.00"), &json!("90.0"))
    );
    assert_eq!(
        (&h["gain_chf"], &h["gain_chf_kind"]),
        (&json!("0.00"), &json!("even"))
    );
    assert_eq!(h["rate"], Value::Null, "CHF needs no rate");
    assert_eq!(page["totals"]["value_chf"], "10000.00");
    assert_eq!(page["totals"]["cash_chf"], "1000.00");
    assert_eq!(page["totals"]["cash_weight"], "10.0");
    assert_eq!(page["totals"]["incomplete"], false);

    // A security studied empty, never priced; a EUR bank account that no run found a rate for.
    here.empty_study("EMPTY.SW").await;
    record(
        &here,
        &buy(chf, "EMPTY.SW", "2027-03-03", "10", "50", "500"),
    )
    .await
    .unwrap();
    let eur = account(&here, "Bank EUR", "EUR").await;
    record(&here, &deposit(eur, "2027-03-03", "100"))
        .await
        .unwrap();
    // A close 8 days old.
    here.clock.advance(SignedDuration::from_hours(24 * 7));
    let page = self::page(&here).await;
    assert_eq!(page["totals"]["incomplete"], true);
    assert_eq!(
        page["incomplete"],
        json!([
            { "cause": "no_price", "symbol": "EMPTY.SW" },
            { "cause": "stale_price", "symbol": NESN, "session": "2027-03-13" },
            { "cause": "no_rate", "currency": "EUR", "of": ["Bank EUR"] },
        ])
    );
    let symbols: Vec<&str> = page["holdings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["symbol"].as_str().unwrap())
        .collect();
    assert_eq!(
        symbols,
        [NESN, "EMPTY.SW"],
        "by weight, one without a value last"
    );
    let empty = holding(&page, "EMPTY.SW");
    assert_eq!(empty["close"], Value::Null);
    assert_eq!(empty["value_chf"], Value::Null);
    assert_eq!(empty["weight"], Value::Null);
    // The weights of what has a value: 9,000 of 9,500 (cash 500 in CHF, the EUR left out).
    assert_eq!(holding(&page, NESN)["weight"], "94.7");
    assert_eq!(page["totals"]["cash_weight"], "5.3");
    assert_eq!(page["totals"]["cost_chf"], "9500.00");
    assert_eq!(page["totals"]["holdings_value_chf"], "9000.00");
    assert_eq!(page["left_out"], json!(["Bank EUR"]));

    // A bank account without cash needs no rate: no cause, nothing left out; its line still says
    // it has no rate (lead decision 2026-12-22).
    account(&here, "Bank SEK", "SEK").await;
    let after = self::page(&here).await;
    assert_eq!(after["incomplete"], page["incomplete"]);
    assert_eq!(after["left_out"], json!(["Bank EUR"]));
    let sek = after["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "Bank SEK")
        .unwrap();
    assert_eq!(
        (&sek["cash"], &sek["cash_chf"]),
        (&json!("0.00"), &Value::Null)
    );
    here.db.remove().await;
}

/// E05-REQ-46, 47, 52 — a dollar share bought from a CHF bank account while no rate of USD is
/// stored: its value and gain in dollars read from the close alone; in CHF it has none, no weight,
/// and the missing rate is named. The gain of the totals is the value minus the cost of the
/// holdings that have a value.
#[tokio::test]
async fn without_a_rate_the_value_reads_in_the_quote_currency_only() {
    let here = ready().await;
    let mut company = fundamentals("Dollar Company", "USD", "900");
    company["General"]["CurrencyCode"] = json!("USD");
    company["General"]["Exchange"] = json!("US");
    here.eodhd.serve(USDCO, company, bars("100"));
    here.services.look_up(&here.anna, USDCO).await.unwrap();
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &deposit(chf, "2027-03-01", "20000"))
        .await
        .unwrap();
    record(&here, &buy(chf, USDCO, "2027-03-02", "100", "100", "9000"))
        .await
        .unwrap();
    record(&here, &buy(chf, NESN, "2027-03-02", "100", "90", "9000"))
        .await
        .unwrap();
    here.eodhd
        .serve_prices(USDCO, closes(&[("2027-03-12", "120")]));
    here.eodhd
        .serve_prices(NESN, closes(&[("2027-03-12", "95")]));
    here.update().await;
    let page = page(&here).await;
    let h = holding(&page, USDCO);
    assert_eq!(
        (&h["value"], &h["gain"], &h["gain_kind"]),
        (&json!("12000.00"), &json!("2000.00"), &json!("gain"))
    );
    assert_eq!(
        (&h["value_chf"], &h["gain_chf"], &h["weight"]),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert_eq!(h["rate"], Value::Null);
    assert_eq!(
        page["incomplete"],
        json!([{ "cause": "no_rate", "currency": "USD", "of": [USDCO] }])
    );
    // The cost of every holding, and the gain of the one that has a value: 9,500 − 9,000.
    assert_eq!(page["totals"]["cost_chf"], "18000.00");
    assert_eq!(page["totals"]["valued_cost_chf"], "9000.00");
    assert_eq!(page["totals"]["gain_chf"], "500.00");
    here.db.remove().await;
}

/// E05-REQ-78, 81 (lead decision 2026-12-22) — 100 shares bought at 200, then a 2:1 split and a
/// close of 100 on the new shares: while the split waits, the holding has no value, gain or weight,
/// never « 10,000, loss −10,000 »; the totals leave it out and keep its cost, and the cause is
/// named. Once confirmed, the holding reads 200 shares at 100, worth 20,000, even.
#[tokio::test]
async fn a_waiting_split_leaves_the_value_out_and_a_confirmed_one_moves_the_shares() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &deposit(chf, "2027-03-01", "20000"))
        .await
        .unwrap();
    record(&here, &buy(chf, NESN, "2027-03-02", "100", "200", "20000"))
        .await
        .unwrap();
    here.clock.advance(SignedDuration::from_hours(48));
    here.eodhd
        .serve_splits(NESN, &[("2027-03-16", "2.000000/1.000000")]);
    here.eodhd.serve_prices(
        NESN,
        closes(&[("2027-03-15", "200"), ("2027-03-16", "100")]),
    );
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let waiting = page(&here).await;
    let h = holding(&waiting, NESN);
    assert_eq!(h["provisional"], "split_waiting");
    for field in [
        "value",
        "value_chf",
        "gain",
        "gain_chf",
        "gain_kind",
        "weight",
    ] {
        assert_eq!(h[field], Value::Null, "{field}");
    }
    assert_eq!(waiting["totals"]["cost_chf"], "20000.00");
    assert_eq!(waiting["totals"]["valued_cost_chf"], "0.00");
    assert_eq!(waiting["totals"]["holdings_value_chf"], "0.00");
    assert_eq!(
        waiting["totals"]["cash_weight"],
        Value::Null,
        "no cash, no value: no weight"
    );
    assert_eq!(
        waiting["incomplete"],
        json!([{ "cause": "split_waiting", "symbol": NESN }])
    );
    let id: Uuid = h["open_splits"][0]["id"].as_str().unwrap().parse().unwrap();
    here.services.confirm_split(&here.anna, id).await.unwrap();

    let page = page(&here).await;
    let h = holding(&page, NESN);
    assert_eq!(h["close"]["close"], "100.00");
    assert_eq!(h["provisional"], Value::Null);
    assert_eq!(
        (&h["quantity"], &h["average"]),
        (&json!("200"), &json!("100.00"))
    );
    assert_eq!(h["cost_chf"], "20000.00");
    assert_eq!(
        (&h["value_chf"], &h["gain_chf"]),
        (&json!("20000.00"), &json!("0.00"))
    );
    assert_eq!(h["gain_kind"], "even");
    assert_eq!(h["weight"], "100.0");
    assert_eq!(page["totals"]["holdings_value_chf"], "20000.00");
    assert_eq!(page["incomplete"], json!([]));
    here.db.remove().await;
}
