//! The value of the portfolio over time, story 9 (epic 5): one point a week of the market value
//! and of the cumulative net contributions in CHF, the time-weighted return and the gain or loss
//! now, rebuilt on reading. EODHD is the stand-in; no test reaches the real service.

mod common;

use common::eodhd::{Here, closes, fundamentals, here};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use steadyinvest_services::{CashRequest, Clock, Refusal, portfolio_json};
use uuid::Uuid;

const NESN: &str = "NESN.SW";
const AAPL: &str = "AAPL.US";

/// Daily bars with these sessions and closes, highs and lows at the close.
fn bars(days: &[(&str, &str)]) -> Value {
    let bar = |(date, close): &(&str, &str)| json!({ "date": date, "high": close, "low": close, "close": close });
    Value::Array(days.iter().map(bar).collect())
}

/// An installation whose clock reads `now`, with NESN.SW, and AAPL.US quoted in dollars, fetched
/// with these closes.
async fn ready(now: &str, nesn: &[(&str, &str)], aapl: &[(&str, &str)]) -> Here {
    let here = here().await.with_key().await;
    let target: Timestamp = now.parse().unwrap();
    here.clock.advance(target.duration_since(here.clock.now()));
    here.eodhd.serve(
        NESN,
        fundamentals("Example Foods SA", "CHF", "900"),
        bars(nesn),
    );
    here.services.look_up(&here.anna, NESN).await.unwrap();
    let mut company = fundamentals("Apple", "USD", "900");
    company["General"]["CurrencyCode"] = json!("USD");
    company["General"]["Exchange"] = json!("US");
    here.eodhd.serve(AAPL, company, bars(aapl));
    here.services.look_up(&here.anna, AAPL).await.unwrap();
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

fn cash(kind: &str, account: Uuid, date: &str, amount: &str) -> CashRequest {
    CashRequest {
        kind: kind.to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        amount: amount.to_string(),
        ..CashRequest::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn buy(
    account: Uuid,
    symbol: &str,
    date: &str,
    quantity: &str,
    price: &str,
    fees: &str,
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
        fees: Some(fees.to_string()),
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

/// Each point as date, value, contributions, difference and its causes.
fn points(page: &Value) -> Vec<(String, String, String, String, Value)> {
    page["history"]["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["date"].as_str().unwrap().to_string(),
                p["value_chf"].as_str().unwrap().to_string(),
                p["contributions_chf"].as_str().unwrap().to_string(),
                p["difference_chf"].as_str().unwrap().to_string(),
                p["causes"].clone(),
            )
        })
        .collect()
}

fn row(
    date: &str,
    value: &str,
    contributions: &str,
    difference: &str,
    causes: Value,
) -> (String, String, String, String, Value) {
    (
        date.into(),
        value.into(),
        contributions.into(),
        difference.into(),
        causes,
    )
}

/// The worked example of the story, on the clock of Friday 30.01.2026: one CHF bank account;
/// NESN.SW in CHF, AAPL.US in USD; the runs stopped after 23.01.
async fn worked_example() -> Here {
    let here = ready(
        "2026-01-30T10:00:00Z",
        &[
            ("2026-01-07", "100"),
            ("2026-01-09", "102"),
            ("2026-01-16", "101"),
            ("2026-01-23", "100"),
        ],
        &[
            ("2026-01-14", "200"),
            ("2026-01-16", "210"),
            ("2026-01-22", "205"),
        ],
    )
    .await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &cash("deposit", chf, "2026-01-05", "10000"))
        .await
        .unwrap();
    record(
        &here,
        &buy(chf, NESN, "2026-01-07", "50", "100", "25", "5025"),
    )
    .await
    .unwrap();
    record(
        &here,
        &buy(chf, AAPL, "2026-01-14", "10", "200", "0", "1600"),
    )
    .await
    .unwrap();
    let mut withdrawal = cash("withdrawal", chf, "2026-01-20", "1000");
    withdrawal.member = page(&here).await["only_member"]
        .as_str()
        .map(|m| m.parse().unwrap());
    record(&here, &withdrawal).await.unwrap();
    here.eodhd.serve_prices(
        "USDCHF.FOREX",
        closes(&[
            ("2026-01-14", "0.80"),
            ("2026-01-16", "0.79"),
            ("2026-01-23", "0.80"),
        ]),
    );
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    here
}

/// E05-REQ-93, 94, 96, 98, 103, 104 — the worked example: the four points exactly; the point of
/// 30.01 is incomplete for AAPL.US only (its close of 22.01 is 8 days old; NESN.SW and the USD rate,
/// 7 days old, are not stale), and it is the Portfolio page's total with the same causes; reading
/// the page sends no request to the provider.
#[tokio::test]
async fn the_worked_example_point_by_point() {
    let here = worked_example().await;
    let before = here.eodhd.seen().len();
    let page = page(&here).await;
    assert_eq!(
        here.eodhd.seen().len(),
        before,
        "no request to the provider"
    );
    let stale = json!([{ "cause": "stale_price", "symbol": AAPL, "session": "2026-01-22" }]);
    assert_eq!(
        points(&page),
        [
            row("2026-01-09", "10075.00", "10000.00", "75.00", json!([])),
            row("2026-01-16", "10084.00", "10000.00", "84.00", json!([])),
            row("2026-01-23", "9015.00", "9000.00", "15.00", json!([])),
            row("2026-01-30", "9015.00", "9000.00", "15.00", stale.clone()),
        ]
    );
    let last = &page["history"]["points"][3];
    assert_eq!(
        (
            &last["incomplete"],
            &last["provisional"],
            &last["difference_kind"]
        ),
        (&json!(true), &json!(false), &json!("gain"))
    );
    // Today's point is the page's total, with the same causes.
    assert_eq!(page["totals"]["value_chf"], last["value_chf"]);
    assert_eq!(page["incomplete"], stale);

    // E05-REQ-103 — since the first entry, Modified Dietz per weekly period, chained. The rate
    // starts from the value of 10,000 at the end of 05.01 (a point the chart does not draw), so the
    // first week counts: 10,075 ÷ 10,000; then 10,084 ÷ 10,075; then the withdrawal of 1,000 on
    // Tuesday 20.01, 3 of the 7 days left: (9,015 − 10,084 + 1,000) ÷ (10,084 − 1,000 × 3/7) =
    // −0.71 %; then 9,015 → 9,015. Chained: +0.12 %, beside the gain of 15.00; under a year,
    // cumulative only; marked incomplete by the point of 30.01, whose stale close is still a value;
    // no 52 weeks yet.
    let rate = &page["history"]["since_start"];
    assert_eq!(
        (
            &rate["from"],
            &rate["to"],
            &rate["cumulative"],
            &rate["annualised"]
        ),
        (
            &json!("2026-01-05"),
            &json!("2026-01-30"),
            &json!("0.12"),
            &Value::Null
        )
    );
    assert_eq!(
        (&rate["incomplete"], &rate["causes"]),
        (&json!(true), &stale)
    );
    assert_eq!(page["history"]["last_52_weeks"], Value::Null);
    assert_eq!(page["history"]["last_52_weeks_none"], "too_short");

    // E05-REQ-104 — 9,015 − 9,000 = 15.00, a gain, as of the close of 23.01; on 22.01, the day
    // before with a close, 2,375 + 50 × 101 + 10 × 205 × 0.79 = 9,044.50: a change of −29.50.
    let gain = &page["history"]["gain"];
    assert_eq!(
        (&gain["gain_chf"], &gain["kind"], &gain["session"]),
        (&json!("15.00"), &json!("gain"), &json!("2026-01-23"))
    );
    assert_eq!(
        (&gain["previous"], &gain["change_chf"], &gain["change_kind"]),
        (&json!("2026-01-22"), &json!("-29.50"), &json!("loss"))
    );
    // The stale close of AAPL.US is still a value on both days: the change is given.
    assert_eq!(gain["change_withheld"], Value::Null);
    assert_eq!(gain["incomplete"], page["totals"]["incomplete"]);
    here.db.remove().await;
}

/// E05-REQ-94, 96 — a deposit corrected after the fact (10,000 → 9,000) counts corrected at every
/// point from its date; a holding never priced is left out of the value and named; a Friday
/// without a close carries Thursday's and stays complete.
#[tokio::test]
async fn a_correction_counts_everywhere_and_an_unpriced_holding_is_named() {
    let here = ready(
        "2026-01-16T10:00:00Z",
        &[("2026-01-08", "100"), ("2026-01-15", "110")],
        &[("2026-01-08", "200")],
    )
    .await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &cash("deposit", chf, "2026-01-05", "10000"))
        .await
        .unwrap();
    record(
        &here,
        &buy(chf, NESN, "2026-01-07", "10", "100", "0", "1000"),
    )
    .await
    .unwrap();
    let id = here
        .services
        .portfolio(&here.anna)
        .await
        .unwrap()
        .entries
        .iter()
        .find(|e| e.kind == "deposit")
        .unwrap()
        .id;
    here.services
        .correct_entry(
            &here.anna,
            Uuid::now_v7(),
            id,
            "typing error",
            &cash("deposit", chf, "2026-01-05", "9000"),
        )
        .await
        .unwrap();
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    // Friday 09.01 carries the close of Thursday 08.01, one day old: complete.
    assert_eq!(
        points(&page(&here).await),
        [
            row("2026-01-09", "9000.00", "9000.00", "0.00", json!([])),
            row("2026-01-16", "9100.00", "9000.00", "100.00", json!([])),
        ]
    );

    // A security bought with no close at all: left out of the value, named.
    here.empty_study("EMPTY.SW").await;
    record(
        &here,
        &buy(chf, "EMPTY.SW", "2026-01-12", "5", "20", "0", "100"),
    )
    .await
    .unwrap();
    let page = page(&here).await;
    assert_eq!(
        points(&page),
        [
            row("2026-01-09", "9000.00", "9000.00", "0.00", json!([])),
            row(
                "2026-01-16",
                "9000.00",
                "9000.00",
                "0.00",
                json!([{ "cause": "no_price", "symbol": "EMPTY.SW" }])
            ),
        ]
    );
    here.db.remove().await;
}

/// E05-REQ-104 — value 16,500 and contributions 15,000: a gain of 1,500.00, « gain », as of the
/// close of its day; the day before, 16,200: a change of +300.00. Eight days on, the page's total
/// is incomplete, and so is the gain.
#[tokio::test]
async fn the_gain_or_loss_now_and_its_change() {
    let here = ready(
        "2026-01-14T10:00:00Z",
        &[
            ("2026-01-05", "150"),
            ("2026-01-12", "162"),
            ("2026-01-13", "165"),
        ],
        &[("2026-01-05", "200")],
    )
    .await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &cash("deposit", chf, "2026-01-05", "15000"))
        .await
        .unwrap();
    record(
        &here,
        &buy(chf, NESN, "2026-01-05", "100", "150", "0", "15000"),
    )
    .await
    .unwrap();
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let page = page(&here).await;
    let gain = &page["history"]["gain"];
    assert_eq!(
        (&gain["value_chf"], &gain["contributions_chf"]),
        (&json!("16500.00"), &json!("15000.00"))
    );
    assert_eq!(
        (&gain["gain_chf"], &gain["kind"], &gain["session"]),
        (&json!("1500.00"), &json!("gain"), &json!("2026-01-13"))
    );
    assert_eq!(
        (&gain["previous"], &gain["change_chf"], &gain["change_kind"]),
        (&json!("2026-01-12"), &json!("300.00"), &json!("gain"))
    );
    assert_eq!(
        (&gain["incomplete"], &gain["provisional"]),
        (&json!(false), &json!(false))
    );

    here.clock.advance(SignedDuration::from_hours(24 * 8));
    let later = self::page(&here).await;
    assert_eq!(later["totals"]["incomplete"], true);
    assert_eq!(later["history"]["gain"]["incomplete"], true);
    assert_eq!(later["history"]["gain"]["gain_chf"], "1500.00");
    here.db.remove().await;
}

/// E05-REQ-97 — a 10:1 split of NESN.SW dated 02.02.2026 that waits marks the points of that day
/// and after provisional, never a fall, and names it; the points before stay as they were. Once
/// confirmed (story 7), the points before the split still read the old shares and closes, and from
/// it on 500 new shares at a close of 10: 5,000 before and after, no jump (E05-REQ-84).
#[tokio::test]
async fn a_waiting_split_makes_the_points_after_it_provisional() {
    let here = ready(
        "2026-02-06T10:00:00Z",
        &[("2026-01-23", "100"), ("2026-01-30", "100")],
        &[("2026-01-23", "200")],
    )
    .await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &cash("deposit", chf, "2026-01-19", "5000"))
        .await
        .unwrap();
    record(
        &here,
        &buy(chf, NESN, "2026-01-20", "50", "100", "0", "5000"),
    )
    .await
    .unwrap();
    here.eodhd
        .serve_splits(NESN, &[("2026-02-02", "10.000000/1.000000")]);
    here.eodhd.serve_prices(
        NESN,
        closes(&[
            ("2026-01-23", "100"),
            ("2026-01-30", "100"),
            ("2026-02-05", "10"),
        ]),
    );
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let waiting = page(&here).await;
    let waiting_cause = json!([{ "cause": "split_waiting", "symbol": NESN }]);
    assert_eq!(
        points(&waiting),
        [
            row("2026-01-23", "5000.00", "5000.00", "0.00", json!([])),
            row("2026-01-30", "5000.00", "5000.00", "0.00", json!([])),
            row("2026-02-06", "0.00", "5000.00", "-5000.00", waiting_cause),
        ]
    );
    let last = &waiting["history"]["points"][2];
    assert_eq!(
        (&last["provisional"], &last["incomplete"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(waiting["history"]["since_start"]["provisional"], true);
    assert_eq!(waiting["history"]["gain"]["provisional"], true);

    let id: Uuid = waiting["holdings"][0]["open_splits"][0]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    here.services.confirm_split(&here.anna, id).await.unwrap();
    let confirmed = page(&here).await;
    assert_eq!(
        points(&confirmed),
        [
            row("2026-01-23", "5000.00", "5000.00", "0.00", json!([])),
            row("2026-01-30", "5000.00", "5000.00", "0.00", json!([])),
            row("2026-02-06", "5000.00", "5000.00", "0.00", json!([])),
        ]
    );
    assert_eq!(confirmed["holdings"][0]["quantity"], "500");
    assert_eq!(confirmed["history"]["gain"]["provisional"], false);
    here.db.remove().await;
}

/// E05-REQ-103 — a history longer than 52 weeks whose every period leaves an amount out (a holding
/// never priced, from the first entry on) has no rate of 52 weeks, and says it is not for want of
/// history: `no_period`, not `too_short`.
#[tokio::test]
async fn a_long_history_without_a_period_that_counts_is_not_too_short() {
    let here = ready(
        "2027-02-05T10:00:00Z",
        &[("2026-01-08", "100")],
        &[("2026-01-08", "200")],
    )
    .await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &cash("deposit", chf, "2026-01-05", "10000"))
        .await
        .unwrap();
    here.empty_study("EMPTY.SW").await;
    record(
        &here,
        &buy(chf, "EMPTY.SW", "2026-01-05", "5", "20", "0", "100"),
    )
    .await
    .unwrap();
    let page = page(&here).await;
    assert!(page["history"]["points"].as_array().unwrap().len() > 52);
    assert_eq!(page["history"]["since_start"], Value::Null);
    assert_eq!(page["history"]["last_52_weeks"], Value::Null);
    assert_eq!(page["history"]["last_52_weeks_none"], "no_period");
    here.db.remove().await;
}

/// E05-REQ-104, INV-6 — NESN.SW waits for a 10:1 split dated 05.02, so today's value leaves it out
/// while AAPL.US still has a close of 05.02; on 04.02, before the split, NESN.SW had its value. The
/// change since 04.02 would read the holding left out as a fall of 5,000: it is withheld, and says
/// why.
#[tokio::test]
async fn the_change_is_withheld_when_a_split_waits_today() {
    let here = ready(
        "2026-02-06T10:00:00Z",
        &[("2026-01-23", "100"), ("2026-02-04", "100")],
        &[
            ("2026-01-23", "200"),
            ("2026-02-04", "200"),
            ("2026-02-05", "200"),
        ],
    )
    .await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &cash("deposit", chf, "2026-01-19", "10000"))
        .await
        .unwrap();
    record(
        &here,
        &buy(chf, NESN, "2026-01-20", "50", "100", "0", "5000"),
    )
    .await
    .unwrap();
    record(
        &here,
        &buy(chf, AAPL, "2026-01-21", "10", "200", "0", "1600"),
    )
    .await
    .unwrap();
    here.eodhd
        .serve_splits(NESN, &[("2026-02-05", "10.000000/1.000000")]);
    here.eodhd.serve_prices(
        NESN,
        closes(&[
            ("2026-01-23", "100"),
            ("2026-02-04", "100"),
            ("2026-02-05", "10"),
        ]),
    );
    here.eodhd.serve_prices(
        "USDCHF.FOREX",
        closes(&[
            ("2026-01-21", "0.80"),
            ("2026-02-04", "0.80"),
            ("2026-02-05", "0.80"),
        ]),
    );
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let page = page(&here).await;
    let gain = &page["history"]["gain"];
    // 3,400 of cash and 1,600 of AAPL.US: 5,000, NESN.SW left out.
    assert_eq!(
        (&gain["value_chf"], &gain["session"], &gain["provisional"]),
        (&json!("5000.00"), &json!("2026-02-05"), &json!(true))
    );
    assert_eq!(
        (
            &gain["previous"],
            &gain["change_chf"],
            &gain["change_kind"],
            &gain["change_withheld"]
        ),
        (
            &json!("2026-02-04"),
            &Value::Null,
            &Value::Null,
            &json!("provisional")
        )
    );
    // The day before was complete: the change would have been a plain fall.
    assert_eq!(gain["previous_incomplete"], false);
    here.db.remove().await;
}
