//! The group's portfolio, story 2 (epic 5): buys and sells, the holdings with their weighted-average
//! cost in the quote currency and in CHF at the rate of each purchase, and the held securities in
//! the runs. EODHD is the stand-in; no test reaches the real service.

mod common;

use common::eodhd::{Here, bars, closes, fundamentals, here};
use jiff::SignedDuration;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use steadyinvest_services::{
    AccessLevel, CashRequest, Refusal, portfolio_json, trade_preview_json,
};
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

#[allow(clippy::too_many_arguments)]
fn trade(
    kind: &str,
    account: Uuid,
    symbol: &str,
    date: &str,
    quantity: &str,
    price: &str,
    fees: &str,
    settled: &str,
) -> CashRequest {
    CashRequest {
        kind: kind.to_string(),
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

async fn entry_id(here: &Here, number: i32) -> Uuid {
    let page = here.services.portfolio(&here.anna).await.unwrap();
    page.entries.iter().find(|e| e.number == number).unwrap().id
}

/// A company quoted in dollars, fetched by a member and then left alone: neither followed nor
/// studied.
async fn dollar_company(here: &Here) {
    let mut company = fundamentals("Dollar Company", "USD", "900");
    company["General"]["CurrencyCode"] = json!("USD");
    company["General"]["Exchange"] = json!("US");
    here.eodhd.serve(USDCO, company, bars("100"));
    here.services.look_up(&here.anna, USDCO).await.unwrap();
}

/// E05-REQ-26, 30, 38 — CHF account, buy 10 NESN.SW at 90.00, fees 15.00: 915.00 proposed; the
/// holding is 10, the cash down 915.00.
#[tokio::test]
async fn a_buy_adds_the_shares_and_takes_the_settled_amount() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let buy = trade("buy", chf, NESN, "2027-03-02", "10", "90.00", "15.00", "");
    let preview = here.services.trade_preview(&here.anna, &buy).await.unwrap();
    let preview = trade_preview_json(&preview);
    assert_eq!(preview["proposed_amount"], "915.00");
    assert_eq!(preview["quote_currency"], "CHF");
    assert_eq!(preview["rate_needed"], false);
    let number = record(
        &here,
        &CashRequest {
            amount: "915.00".into(),
            ..buy
        },
    )
    .await
    .unwrap();
    assert_eq!(number, 1);
    let page = page(&here).await;
    assert_eq!(page["accounts"][0]["cash"], "-915.00");
    let holding = &page["holdings"][0];
    assert_eq!(holding["symbol"], NESN);
    assert_eq!(holding["company"], "Example Foods SA");
    assert_eq!(holding["quantity"], "10");
    assert_eq!(holding["average"], "91.50");
    assert_eq!(holding["cost_chf"], "915.00");
    assert_eq!(holding["accounts"][0]["name"], "UBS CHF");
    let entry = &page["entries"][0]["money"];
    assert_eq!(entry["trade"]["security"]["symbol"], NESN);
    assert_eq!(entry["trade"]["quantity"], "10");
    assert_eq!(entry["trade"]["rate"], Value::Null);
    here.db.remove().await;
}

/// E05-REQ-28, 29 — an unknown security and bad fields are refused, and nothing is stored.
#[tokio::test]
async fn a_trade_names_a_known_security_and_sound_numbers() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let good = trade("buy", chf, NESN, "2027-03-02", "10", "90", "15", "915");
    let unknown = CashRequest {
        security: Some("NEVER.SW".into()),
        ..good.clone()
    };
    assert!(matches!(
        record(&here, &unknown).await,
        Err(Refusal::UnknownSecurity)
    ));
    for quantity in ["0", "-1", "1.1234567", "", "x"] {
        let bad = CashRequest {
            quantity: Some(quantity.into()),
            ..good.clone()
        };
        assert!(
            matches!(
                record(&here, &bad).await,
                Err(Refusal::InvalidQuantity { decimals: 6 })
            ),
            "{quantity}"
        );
    }
    assert!(
        record(
            &here,
            &CashRequest {
                quantity: Some("1.123456".into()),
                // 1.123456 × 90 + 15 = 116.11104: 116.11 to the cent.
                amount: "116.11".into(),
                ..good.clone()
            }
        )
        .await
        .is_ok(),
        "6 decimals"
    );
    let bad = CashRequest {
        price: Some("0".into()),
        ..good.clone()
    };
    assert!(matches!(
        record(&here, &bad).await,
        Err(Refusal::InvalidPrice)
    ));
    let bad = CashRequest {
        fees: Some("-1".into()),
        ..good.clone()
    };
    assert!(matches!(
        record(&here, &bad).await,
        Err(Refusal::InvalidFees { .. })
    ));
    assert_eq!(page(&here).await["entries"].as_array().unwrap().len(), 1);
    here.db.remove().await;
}

/// E05-REQ-27, 33 — buy 10 at 100 fees 10; buy 10 at 120 fees 10; sell 5: average 111.00 before
/// and after the sale; quantity 15; the cash up by the settled amount.
#[tokio::test]
async fn a_sell_leaves_the_average_cost_of_the_remaining_shares() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(
        &here,
        &trade("buy", chf, NESN, "2027-03-01", "10", "100", "10", "1010"),
    )
    .await
    .unwrap();
    record(
        &here,
        &trade("buy", chf, NESN, "2027-03-02", "10", "120", "10", "1210"),
    )
    .await
    .unwrap();
    let before = page(&here).await;
    assert_eq!(before["holdings"][0]["average"], "111.00");
    assert_eq!(before["accounts"][0]["cash"], "-2220.00");
    let sell = trade("sell", chf, NESN, "2027-03-03", "5", "130", "10", "");
    let preview = here
        .services
        .trade_preview(&here.anna, &sell)
        .await
        .unwrap();
    assert_eq!(trade_preview_json(&preview)["proposed_amount"], "640.00");
    record(
        &here,
        &CashRequest {
            amount: "640".into(),
            ..sell
        },
    )
    .await
    .unwrap();
    let after = page(&here).await;
    assert_eq!(after["holdings"][0]["quantity"], "15");
    assert_eq!(after["holdings"][0]["average"], "111.00");
    assert_eq!(after["holdings"][0]["cost_chf"], "1665.00");
    assert_eq!(after["accounts"][0]["cash"], "-1580.00");
    here.db.remove().await;
}

/// E05-REQ-32 — each refused with the quantity held on that date: sell 20 of 15; a sell dated
/// before the buy; a cancelled buy whose shares were sold later; a sell from bank B of shares held
/// in A. Nothing is stored.
#[tokio::test]
async fn nothing_sells_more_than_the_account_holds_on_any_date() {
    let here = ready().await;
    let a = account(&here, "Bank A", "CHF").await;
    let b = account(&here, "Bank B", "CHF").await;
    let first = record(
        &here,
        &trade("buy", a, NESN, "2027-03-02", "15", "100", "0", "1500"),
    )
    .await
    .unwrap();
    let refused = |r: Result<i32, Refusal>| match r {
        Err(Refusal::MoreThanHeld { on, held }) => (on, held),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        refused(
            record(
                &here,
                &trade("sell", a, NESN, "2027-03-05", "20", "100", "0", "2000")
            )
            .await
        ),
        ("2027-03-05".to_string(), "15".to_string())
    );
    assert_eq!(
        refused(
            record(
                &here,
                &trade("sell", a, NESN, "2027-03-01", "5", "100", "0", "500")
            )
            .await
        ),
        ("2027-03-01".to_string(), "0".to_string())
    );
    assert_eq!(
        refused(
            record(
                &here,
                &trade("sell", b, NESN, "2027-03-05", "5", "100", "0", "500")
            )
            .await
        ),
        ("2027-03-05".to_string(), "0".to_string())
    );
    record(
        &here,
        &trade("sell", a, NESN, "2027-03-06", "10", "110", "0", "1100"),
    )
    .await
    .unwrap();
    let id = entry_id(&here, first).await;
    let cancel = here
        .services
        .cancel_entry(&here.anna, Uuid::now_v7(), id, "typed twice")
        .await;
    assert!(
        matches!(&cancel, Err(Refusal::MoreThanHeld { on, held }) if on == "2027-03-06" && held == "0"),
        "{cancel:?}"
    );
    // A correction that lowers the buy below what was sold later is refused too.
    let lower = trade("buy", a, NESN, "2027-03-02", "5", "100", "0", "500");
    let corrected = here
        .services
        .correct_entry(&here.anna, Uuid::now_v7(), id, "typing error", &lower)
        .await;
    assert!(
        matches!(&corrected, Err(Refusal::MoreThanHeld { held, .. }) if held == "5"),
        "{corrected:?}"
    );
    assert_eq!(page(&here).await["entries"].as_array().unwrap().len(), 2);
    here.db.remove().await;
}

/// E05-REQ-17 (epic Done when), 39 — correcting a buy's price: the holding follows the
/// replacement, the first entry stays with its author. Selling everything leaves the holdings
/// list; the entries stay.
#[tokio::test]
async fn a_corrected_buy_moves_the_cost_and_a_sold_out_holding_leaves_the_list() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let first = record(
        &here,
        &trade("buy", chf, NESN, "2027-03-02", "10", "90", "0", "900"),
    )
    .await
    .unwrap();
    let id = entry_id(&here, first).await;
    let replacement = trade("buy", chf, NESN, "2027-03-02", "10", "95", "0", "950");
    here.services
        .correct_entry(
            &here.anna,
            Uuid::now_v7(),
            id,
            "price typed wrong",
            &replacement,
        )
        .await
        .unwrap();
    let after = page(&here).await;
    assert_eq!(after["holdings"][0]["average"], "95.00");
    assert_eq!(after["holdings"][0]["cost_chf"], "950.00");
    assert_eq!(after["accounts"][0]["cash"], "-950.00");
    let kept = after["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["number"] == first)
        .unwrap();
    assert_eq!(kept["author"], "Anna");
    assert_eq!(kept["money"]["trade"]["price"], "90");
    assert_eq!(kept["reversed_by"]["corrected"], true);
    record(
        &here,
        &trade("sell", chf, NESN, "2027-03-05", "10", "100", "0", "1000"),
    )
    .await
    .unwrap();
    let gone = page(&here).await;
    assert_eq!(gone["holdings"], json!([]));
    assert_eq!(gone["entries"].as_array().unwrap().len(), 4);
    here.db.remove().await;
}

/// E05-REQ-31, 34 — CHF account, buy 100 at USD 100, fees CHF 50, settled CHF 9,050: the form
/// shows the rate 0.9000; the cost is CHF 9,050.
#[tokio::test]
async fn a_dollar_share_from_a_franc_account_shows_the_rate_it_implies() {
    let here = ready().await;
    dollar_company(&here).await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let buy = trade("buy", chf, USDCO, "2027-03-02", "100", "100", "50", "9050");
    let preview = trade_preview_json(&here.services.trade_preview(&here.anna, &buy).await.unwrap());
    assert_eq!(preview["implied_rate"], "0.9000");
    assert_eq!(preview["proposed_amount"], Value::Null);
    assert_eq!(preview["quote_currency"], "USD");
    record(&here, &buy).await.unwrap();
    let holding = &page(&here).await["holdings"][0];
    assert_eq!(holding["cost_chf"], "9050.00");
    // 10,000 plus the fees of CHF 50 at 0.9: 10,055.5556 dollars for 100 shares.
    assert_eq!(holding["average"], "100.5556");
    // Fees that take the whole settled amount leave no rate.
    let bad = trade("buy", chf, USDCO, "2027-03-02", "1", "100", "50", "50");
    assert!(matches!(
        record(&here, &bad).await,
        Err(Refusal::SettledTooSmall)
    ));
    // A settled amount a cent above the fees implies a rate no currency has: a typing error.
    let absurd = trade(
        "buy",
        chf,
        USDCO,
        "2027-03-02",
        "1000",
        "1000",
        "500",
        "500.01",
    );
    assert!(matches!(
        record(&here, &absurd).await,
        Err(Refusal::SettledTooSmall)
    ));
    // A small sell whose minimum fees exceed what the bank pays: (15 + 25) / 40 = 1 CHF per USD.
    let small = trade("sell", chf, USDCO, "2027-03-03", "5", "8", "25", "15");
    record(&here, &small).await.unwrap();
    assert_eq!(page(&here).await["holdings"][0]["quantity"], "95");
    here.db.remove().await;
}

/// E05-REQ-34, 35, 36, 37 — a USD account: the cost in CHF is the settled amount at the stored
/// rate of the trade date, and stays when a run stores another rate (worked example C); a trade
/// dated 9 days after the latest stored rate asks for the rate, which is kept marked as typed; 5
/// days after, the stored one is taken without asking.
#[tokio::test]
async fn the_cost_in_chf_keeps_the_rate_of_the_purchase() {
    let here = ready().await;
    dollar_company(&here).await;
    let usd = account(&here, "UBS USD", "USD").await;
    here.eodhd
        .serve_prices("USDCHF.FOREX", closes(&[("2027-03-01", "0.90")]));
    let run = here.update().await;
    assert!(run.rates_failed.is_empty(), "{:?}", run.rates_failed);
    let buy = trade("buy", usd, USDCO, "2027-03-01", "100", "100", "0", "10000");
    let preview = trade_preview_json(&here.services.trade_preview(&here.anna, &buy).await.unwrap());
    assert_eq!(preview["proposed_amount"], "10000.00");
    assert_eq!(
        preview["rate"],
        json!({ "rate": "0.9", "session": "2027-03-01" })
    );
    record(&here, &buy).await.unwrap();
    assert_eq!(page(&here).await["holdings"][0]["cost_chf"], "9000.00");

    // 5 days after the stored session: taken without asking.
    let later = trade("buy", usd, USDCO, "2027-03-06", "10", "100", "0", "1000");
    record(&here, &later).await.unwrap();
    // 9 days after: the rate is asked, then kept as typed.
    let old = trade("buy", usd, USDCO, "2027-03-10", "10", "100", "0", "1000");
    let first = entry_id(&here, 1).await;
    let preview = trade_preview_json(&here.services.trade_preview(&here.anna, &old).await.unwrap());
    assert_eq!(preview["rate_needed"], true);
    assert!(matches!(
        record(&here, &old).await,
        Err(Refusal::RateNeeded { currency, date }) if currency == "USD" && date == "2027-03-10"
    ));
    let typed = CashRequest {
        rate: Some("0.85".into()),
        ..old.clone()
    };
    record(&here, &typed).await.unwrap();
    // A typed rate while a stored one applies is refused.
    let needless = CashRequest {
        rate: Some("0.85".into()),
        ..later.clone()
    };
    assert!(matches!(
        record(&here, &needless).await,
        Err(Refusal::RateStored { .. })
    ));
    let entries = page(&here).await["entries"].clone();
    assert_eq!(
        entries[0]["money"]["trade"]["rate"],
        json!({ "rate": "0.85", "session": null, "typed": true })
    );
    assert_eq!(
        entries[1]["money"]["trade"]["rate"],
        json!({ "rate": "0.9", "session": "2027-03-01", "typed": false })
    );
    // 9,000 + 900 + 850.
    assert_eq!(page(&here).await["holdings"][0]["cost_chf"], "10750.00");

    // A run brings another rate, and a revision of the first session: the cost stays.
    here.eodhd.serve_prices(
        "USDCHF.FOREX",
        closes(&[("2027-03-01", "0.95"), ("2027-03-12", "0.72")]),
    );
    here.update().await;
    let now = page(&here).await;
    assert_eq!(now["holdings"][0]["cost_chf"], "10750.00");
    assert_eq!(now["accounts"][0]["rate"]["rate"], "0.72");

    // A correction on the same day and bank account keeps the rate of the entry it corrects: the
    // stored 0.9 despite its revision, and the typed 0.85 without typing it again.
    let typed_entry = entry_id(&here, 3).await;
    for (id, corrected) in [
        (
            first,
            trade("buy", usd, USDCO, "2027-03-01", "100", "99", "100", "10000"),
        ),
        (
            typed_entry,
            trade("buy", usd, USDCO, "2027-03-10", "10", "99", "10", "1000"),
        ),
    ] {
        here.services
            .correct_entry(&here.anna, Uuid::now_v7(), id, "price", &corrected)
            .await
            .unwrap();
    }
    let now = page(&here).await;
    assert_eq!(now["holdings"][0]["cost_chf"], "10750.00");
    assert_eq!(
        now["entries"][0]["money"]["trade"]["rate"],
        json!({ "rate": "0.85", "session": null, "typed": true })
    );
    // The preview of a correction shows the rate it keeps: the stored one, or a typed one to type
    // again; a typed rate cannot replace a stored one, even in a correction (E05-REQ-36).
    let stored_entry = entry_id(&here, 2).await;
    let corrected = CashRequest {
        corrects: Some(stored_entry),
        ..later.clone()
    };
    let preview = trade_preview_json(
        &here
            .services
            .trade_preview(&here.anna, &corrected)
            .await
            .unwrap(),
    );
    assert_eq!(
        (preview["rate"].clone(), preview["rate_needed"].clone()),
        (
            json!({ "rate": "0.9", "session": "2027-03-01" }),
            json!(false)
        )
    );
    let typed_now = entry_id(&here, 7).await;
    let again = CashRequest {
        corrects: Some(typed_now),
        ..old.clone()
    };
    let preview = trade_preview_json(
        &here
            .services
            .trade_preview(&here.anna, &again)
            .await
            .unwrap(),
    );
    assert_eq!(preview["rate_needed"], true);
    let over = CashRequest {
        rate: Some("0.8".into()),
        ..later.clone()
    };
    assert!(matches!(
        here.services
            .correct_entry(&here.anna, Uuid::now_v7(), stored_entry, "rate", &over)
            .await,
        Err(Refusal::RateStored { rate, .. }) if rate == "0.9"
    ));
    let retyped = CashRequest {
        rate: Some("0.8".into()),
        ..old.clone()
    };
    here.services
        .correct_entry(&here.anna, Uuid::now_v7(), typed_now, "rate", &retyped)
        .await
        .unwrap();
    // 9,000 + 900 + 800.
    assert_eq!(page(&here).await["holdings"][0]["cost_chf"], "10700.00");
    here.db.remove().await;
}

/// E05-REQ-40, 91 — a CHF account holds a USD share that nobody follows or studies: the runs of
/// all read its split feed and its closes, and USDCHF in the rates phase; "Data provider" counts
/// USD among the currencies in use. Sold out, it leaves the runs.
#[tokio::test]
async fn a_held_security_joins_the_runs_with_the_rate_of_its_currency() {
    let here = ready().await;
    dollar_company(&here).await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert!(
        state.rates.is_empty(),
        "nothing is followed, studied or held"
    );
    record(
        &here,
        &trade("buy", chf, USDCO, "2027-03-02", "10", "100", "0", "900"),
    )
    .await
    .unwrap();
    let rates = here.services.update_state(&here.anna).await.unwrap().rates;
    assert_eq!(
        rates
            .iter()
            .map(|r| r.currency.as_str())
            .collect::<Vec<_>>(),
        ["USD"]
    );
    here.eodhd
        .serve_prices(USDCO, closes(&[("2027-03-12", "101")]));
    here.eodhd
        .serve_prices("USDCHF.FOREX", closes(&[("2027-03-12", "0.88")]));
    let before = here.eodhd.seen().len();
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let asked: Vec<String> = here.eodhd.seen()[before..]
        .iter()
        .map(|s| s.path.clone())
        .collect();
    for path in ["splits/USDC.US", "eod/USDC.US", "eod/USDCHF.FOREX"] {
        assert!(asked.iter().any(|p| p == path), "{path}: {asked:?}");
    }
    assert!(!asked.iter().any(|p| p.ends_with(NESN)), "{asked:?}");
    // Sold out: no longer held, no longer in the runs.
    record(
        &here,
        &trade("sell", chf, USDCO, "2027-03-12", "10", "101", "0", "900"),
    )
    .await
    .unwrap();
    let before = here.eodhd.seen().len();
    here.update().await;
    assert!(
        !here.eodhd.seen()[before..]
            .iter()
            .any(|s| s.path.ends_with(USDCO)),
        "a sold-out security leaves the runs"
    );
    here.db.remove().await;
}

/// E05-REQ-92 — a 2:1 split of a held security that nobody follows or studies waits on the
/// holding and on "Data provider"; a read-only member cannot decide it; a studies member confirms
/// it from the holding.
#[tokio::test]
async fn a_waiting_split_of_a_held_security_can_be_decided() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(
        &here,
        &trade("buy", chf, NESN, "2027-03-02", "10", "90", "0", "900"),
    )
    .await
    .unwrap();
    here.clock.advance(SignedDuration::from_hours(48));
    here.eodhd
        .serve_splits(NESN, &[("2027-03-16", "2.000000/1.000000")]);
    here.eodhd
        .serve_prices(NESN, closes(&[("2027-03-15", "84"), ("2027-03-16", "42")]));
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let page = page(&here).await;
    let waiting = &page["holdings"][0]["open_splits"];
    assert_eq!(waiting.as_array().unwrap().len(), 1, "{page}");
    assert_eq!(waiting[0]["new_shares"], "2");
    // Story 4 (E05-REQ-81) — while the split waits, the holding is provisional and named.
    assert_eq!(page["holdings"][0]["provisional"], "split_waiting");
    assert!(
        page["incomplete"]
            .as_array()
            .unwrap()
            .contains(&json!({ "cause": "split_waiting", "symbol": NESN })),
        "{page}"
    );
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert_eq!(state.open_splits.len(), 1);
    assert_eq!(state.open_splits[0].symbol, NESN);
    let id: Uuid = waiting[0]["id"].as_str().unwrap().parse().unwrap();
    let rosa = here.member("Rosa", AccessLevel::ReadOnly).await;
    assert!(matches!(
        here.services.confirm_split(&rosa, id).await,
        Err(Refusal::NotAllowed)
    ));
    let paulo = here.member("Paulo", AccessLevel::Studies).await;
    here.services.confirm_split(&paulo, id).await.unwrap();
    let after = portfolio_json(&here.services.portfolio(&here.anna).await.unwrap());
    assert_eq!(after["holdings"][0]["open_splits"], json!([]));
    // Story 7 (E05-REQ-78) — the confirmed split moves the holding to the new shares: 20 at 45,
    // its value read at the close on the new shares, no longer provisional.
    assert_eq!(after["holdings"][0]["quantity"], "20");
    assert_eq!(after["holdings"][0]["average"], "45.00");
    assert_eq!(after["holdings"][0]["provisional"], Value::Null);
    assert_eq!(after["holdings"][0]["value"], "840.00");
    // The cash below zero leaves no weight; nothing else is incomplete.
    assert_eq!(
        after["incomplete"],
        json!([{ "cause": "no_weight" }]),
        "{after}"
    );
    here.db.remove().await;
}

/// INV-14 — a read-only member reads the holdings and records no trade; the preview is closed to
/// them too.
#[tokio::test]
async fn read_only_members_read_trades_and_record_none() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let buy = trade("buy", chf, NESN, "2027-03-02", "10", "90", "0", "900");
    record(&here, &buy).await.unwrap();
    let rosa = here.member("Rosa", AccessLevel::ReadOnly).await;
    let seen = portfolio_json(&here.services.portfolio(&rosa).await.unwrap());
    assert_eq!(seen["holdings"][0]["quantity"], "10");
    assert!(matches!(
        here.services
            .record_entry(&rosa, Uuid::now_v7(), &buy)
            .await,
        Err(Refusal::NotAllowed)
    ));
    assert!(matches!(
        here.services.trade_preview(&rosa, &buy).await,
        Err(Refusal::NotAllowed)
    ));
    here.db.remove().await;
}

struct Seed(u64);

impl Seed {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n
    }
}

/// A trade of the model: (account index, day, buy, quantity, price, fees).
type Modelled = (usize, i64, bool, i64, i64, i64);

fn day(d: i64) -> String {
    format!("2027-02-{:02}", d + 1)
}

fn request(accounts: &[Uuid], t: Modelled) -> CashRequest {
    let (a, d, buy, q, p, f) = t;
    let settled = if buy { q * p + f } else { q * p - f };
    trade(
        if buy { "buy" } else { "sell" },
        accounts[a],
        NESN,
        &day(d),
        &q.to_string(),
        &p.to_string(),
        &f.to_string(),
        &settled.to_string(),
    )
}

/// Whether every account ends every day at zero shares or more.
fn holds(trades: &[Modelled]) -> bool {
    (0..2).all(|a| {
        let mut held = 0;
        (0..28).all(|d| {
            held += trades
                .iter()
                .filter(|t| t.0 == a && t.1 == d)
                .map(|t| if t.2 { t.3 } else { -t.3 })
                .sum::<i64>();
            held >= 0
        })
    })
}

/// The holding of the model, by a walk of the total cost rather than of the average: the quantity
/// and the average cost in CHF (the accounts are in CHF), to 4 decimals.
fn modelled_holding(trades: &[Modelled]) -> (i64, Decimal) {
    let (mut quantity, mut cost) = (0_i64, Decimal::ZERO);
    for a in 0..2 {
        let (mut q, mut c) = (Decimal::ZERO, Decimal::ZERO);
        for d in 0..28 {
            for t in trades.iter().filter(|t| t.0 == a && t.1 == d && t.2) {
                q += Decimal::from(t.3);
                c += Decimal::from(t.3 * t.4 + t.5);
            }
            for t in trades.iter().filter(|t| t.0 == a && t.1 == d && !t.2) {
                let sold = Decimal::from(t.3);
                c = c * (q - sold) / q;
                q -= sold;
            }
        }
        quantity += i64::try_from(q.mantissa()).unwrap() / 10_i64.pow(q.scale());
        cost += c;
    }
    let average = if quantity == 0 {
        Decimal::ZERO
    } else {
        (cost / Decimal::from(quantity)).round_dp(4)
    };
    (quantity, average)
}

/// Epic Notes (high risk) — random buys, sells, corrections and cancellations in random date
/// order: every refusal and acceptance agrees with a plain walk of the days, the holding's quantity
/// and cost are those of the entries in effect, and recording those entries in another order into
/// another installation gives the same holdings.
#[tokio::test]
async fn the_holdings_depend_only_on_the_entries_in_effect() {
    let here = ready().await;
    let accounts = [
        account(&here, "A", "CHF").await,
        account(&here, "B", "CHF").await,
    ];
    let mut model: Vec<(i32, Modelled)> = Vec::new();
    let mut seed = Seed(20_261_222);
    let mut refused = 0;
    for _ in 0..140 {
        let choice = seed.below(10);
        let random = |seed: &mut Seed, buy: bool| -> Modelled {
            let q = seed.below(20) as i64 + 1;
            let p = seed.below(190) as i64 + 10;
            let f = seed.below(20) as i64;
            (seed.below(2), seed.below(28) as i64, buy, q, p, f)
        };
        if choice >= 8 && !model.is_empty() {
            let at = seed.below(model.len());
            let (number, old) = model[at];
            let id = entry_id(&here, number).await;
            let mut rest: Vec<Modelled> = model.iter().map(|m| m.1).collect();
            rest.remove(at);
            if choice == 8 {
                let done = here
                    .services
                    .cancel_entry(&here.anna, Uuid::now_v7(), id, "random")
                    .await;
                assert_eq!(done.is_ok(), holds(&rest), "cancel {old:?}: {done:?}");
                if done.is_ok() {
                    model.remove(at);
                } else {
                    refused += 1;
                }
            } else {
                let new = random(&mut seed, old.2);
                rest.push(new);
                let done = here
                    .services
                    .correct_entry(
                        &here.anna,
                        Uuid::now_v7(),
                        id,
                        "random",
                        &request(&accounts, new),
                    )
                    .await;
                assert_eq!(done.is_ok(), holds(&rest), "correct {old:?}: {done:?}");
                match done {
                    Ok(done) => model[at] = (done.entries[1], new),
                    Err(_) => refused += 1,
                }
            }
            continue;
        }
        let new = random(&mut seed, choice < 5);
        let mut all: Vec<Modelled> = model.iter().map(|m| m.1).collect();
        all.push(new);
        let done = record(&here, &request(&accounts, new)).await;
        assert_eq!(done.is_ok(), holds(&all), "{new:?}: {done:?}");
        match done {
            Ok(number) => model.push((number, new)),
            Err(_) => refused += 1,
        }
    }
    assert!(
        refused > 5 && model.len() > 20,
        "{refused} refused, {} standing",
        model.len()
    );
    let standing: Vec<Modelled> = model.iter().map(|m| m.1).collect();
    let (quantity, average) = modelled_holding(&standing);
    let first = page(&here).await;
    let holding = &first["holdings"][0];
    assert_eq!(holding["quantity"], quantity.to_string());
    let shown: Decimal = holding["average"].as_str().unwrap().parse().unwrap();
    assert_eq!(shown, average);

    // The same entries, recorded in another order into another installation: the same holdings.
    let other = ready().await;
    let other_accounts = [
        account(&other, "A", "CHF").await,
        account(&other, "B", "CHF").await,
    ];
    let mut order = standing.clone();
    // Buys first, so that no sell comes before its shares; the buys and the sells each shuffled.
    order.sort_by_key(|t| !t.2);
    let buys = order.iter().filter(|t| t.2).count();
    for i in (1..buys).rev() {
        order.swap(i, seed.below(i + 1));
    }
    for i in (buys + 1..order.len()).rev() {
        let j = buys + seed.below(i - buys + 1);
        order.swap(i, j);
    }
    for t in order {
        record(&other, &request(&other_accounts, t)).await.unwrap();
    }
    let again = page(&other).await;
    assert_eq!(again["holdings"][0]["quantity"], holding["quantity"]);
    assert_eq!(again["holdings"][0]["average"], holding["average"]);
    assert_eq!(again["holdings"][0]["cost_chf"], holding["cost_chf"]);
    let quantities = |p: &Value| {
        p["holdings"][0]["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| (a["name"].clone(), a["quantity"].clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(quantities(&again), quantities(&first));
    here.db.remove().await;
    other.db.remove().await;
}

/// E05-REQ-33 — in the quote currency, the settled amount is the cost or the proceeds, to the
/// cent: a settled amount that disagrees with the quantity, the price and the fees is refused with
/// the amount it should be, and the cost in the quote currency and in CHF tell the same amount.
#[tokio::test]
async fn in_the_quote_currency_the_settled_amount_is_the_cost() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    for typed in ["916.35", "9163.50", "1.00"] {
        let bad = trade("buy", chf, NESN, "2027-03-02", "10", "90", "15", typed);
        assert!(
            matches!(
                record(&here, &bad).await,
                Err(Refusal::SettledDiffers { proposed }) if proposed == "915.00"
            ),
            "{typed}"
        );
    }
    record(
        &here,
        &trade("buy", chf, NESN, "2027-03-02", "10", "90", "15", "915.00"),
    )
    .await
    .unwrap();
    // A sell: the proceeds are the shares less the fees.
    let sell = trade("sell", chf, NESN, "2027-03-03", "4", "100", "10", "400");
    assert!(matches!(
        record(&here, &sell).await,
        Err(Refusal::SettledDiffers { proposed }) if proposed == "390.00"
    ));
    let sell = CashRequest {
        amount: "390".into(),
        ..sell
    };
    record(&here, &sell).await.unwrap();
    // Fees above what the shares bring: nothing to settle.
    let nothing = trade("sell", chf, NESN, "2027-03-03", "1", "5", "10", "1");
    assert!(matches!(
        record(&here, &nothing).await,
        Err(Refusal::SettledTooSmall)
    ));
    let holding = page(&here).await["holdings"][0].clone();
    assert_eq!(
        (
            holding["quantity"].clone(),
            holding["average"].clone(),
            holding["cost_chf"].clone()
        ),
        (json!("6"), json!("91.50"), json!("549.00"))
    );
    here.db.remove().await;
}

/// E05-REQ-33 — a security whose quote currency changes while shares bought in the former one
/// are held: a buy in the new one is refused, naming the currency of the holding; a sell takes the
/// shares in the former one; sold out, the security is bought in the new one.
#[tokio::test]
async fn one_holding_keeps_one_quote_currency() {
    let here = ready().await;
    dollar_company(&here).await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(
        &here,
        &trade("buy", chf, USDCO, "2027-03-02", "10", "100", "0", "900"),
    )
    .await
    .unwrap();
    // The provider now quotes it in euros.
    let mut company = fundamentals("Dollar Company", "EUR", "900");
    company["General"]["CurrencyCode"] = json!("EUR");
    company["General"]["Exchange"] = json!("US");
    here.eodhd.serve(USDCO, company, bars("100"));
    here.services.look_up(&here.anna, USDCO).await.unwrap();
    let euro = trade("buy", chf, USDCO, "2027-03-03", "10", "100", "0", "950");
    let refused = record(&here, &euro).await;
    assert!(
        matches!(&refused, Err(Refusal::QuoteCurrencyChanged { currency }) if currency == "USD"),
        "{refused:?}"
    );
    // The preview of the refused buy names the company, the currency now and the one held.
    let preview = trade_preview_json(
        &here
            .services
            .trade_preview(&here.anna, &euro)
            .await
            .unwrap(),
    );
    assert_eq!(preview["company"], "Dollar Company");
    assert_eq!(preview["quote_currency"], "EUR");
    assert_eq!(preview["currency_held"], "USD");
    assert_eq!(page(&here).await["holdings"][0]["quote_currency"], "USD");
    // A sell takes the shares held in dollars: 880 CHF for 1,000 USD, then euros may be bought.
    let preview = trade_preview_json(
        &here
            .services
            .trade_preview(
                &here.anna,
                &trade("sell", chf, USDCO, "2027-03-03", "10", "100", "0", "880"),
            )
            .await
            .unwrap(),
    );
    assert_eq!(preview["quote_currency"], "USD");
    assert_eq!(preview["implied_rate"], "0.8800");
    record(
        &here,
        &trade("sell", chf, USDCO, "2027-03-03", "10", "100", "0", "880"),
    )
    .await
    .unwrap();
    record(&here, &euro).await.unwrap();
    let holding = page(&here).await["holdings"][0].clone();
    assert_eq!(
        (
            holding["quote_currency"].clone(),
            holding["quantity"].clone()
        ),
        (json!("EUR"), json!("10"))
    );
    // Neither a correction of the sell to 4 nor its cancellation may leave dollars and euros
    // held together: refused under the lock, with the day and the currencies.
    let sold = entry_id(&here, 2).await;
    let four = trade("sell", chf, USDCO, "2027-03-03", "4", "100", "0", "352");
    let mixed = |r: Result<(), Refusal>| {
        matches!(r, Err(Refusal::QuoteCurrenciesMixed { on, currencies })
            if on == "2027-03-03" && currencies == "EUR, USD")
    };
    assert!(mixed(
        here.services
            .correct_entry(&here.anna, Uuid::now_v7(), sold, "quantity", &four)
            .await
            .map(|_| ())
    ));
    assert!(mixed(
        here.services
            .cancel_entry(&here.anna, Uuid::now_v7(), sold, "typing error")
            .await
            .map(|_| ())
    ));
    // The dollar buy is corrected in dollars, the currency it was recorded in.
    let bought = entry_id(&here, 1).await;
    let corrected = trade("buy", chf, USDCO, "2027-03-02", "10", "99", "0", "900");
    here.services
        .correct_entry(&here.anna, Uuid::now_v7(), bought, "price", &corrected)
        .await
        .unwrap();
    let entries = page(&here).await["entries"].clone();
    assert_eq!(entries[0]["money"]["trade"]["quote_currency"], "USD");
    assert_eq!(entries[0]["money"]["trade"]["price"], "99");
    here.db.remove().await;
}

/// E05-REQ-33 — two lots bought in dollars, then the provider quotes euros: either lot is still
/// corrected, in dollars, and the holding stays in dollars.
#[tokio::test]
async fn a_lot_is_corrected_in_its_own_quote_currency() {
    let here = ready().await;
    dollar_company(&here).await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    for date in ["2027-03-01", "2027-03-02"] {
        record(
            &here,
            &trade("buy", chf, USDCO, date, "5", "100", "0", "450"),
        )
        .await
        .unwrap();
    }
    let mut company = fundamentals("Dollar Company", "EUR", "900");
    company["General"]["CurrencyCode"] = json!("EUR");
    company["General"]["Exchange"] = json!("US");
    here.eodhd.serve(USDCO, company, bars("100"));
    here.services.look_up(&here.anna, USDCO).await.unwrap();
    let second = entry_id(&here, 2).await;
    let corrected = trade("buy", chf, USDCO, "2027-03-02", "5", "98", "0", "450");
    here.services
        .correct_entry(&here.anna, Uuid::now_v7(), second, "price", &corrected)
        .await
        .unwrap();
    let holding = page(&here).await["holdings"][0].clone();
    assert_eq!(holding["quote_currency"], "USD");
    assert_eq!(holding["quantity"], "10");
    assert_eq!(holding["average"], "99.00");
    here.db.remove().await;
}
