//! The group's portfolio, story 3 (epic 5): a group starts from the holdings and the cash it
//! already has. An opening holding adds its shares at the cost typed, in the quote currency and in
//! CHF, without moving cash; opening cash adds to the cash with its contributor, one entry each.
//! EODHD is the stand-in; no test reaches the real service.

mod common;

use common::eodhd::{Here, bars, fundamentals, here};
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

fn opening(
    account: Uuid,
    symbol: &str,
    date: &str,
    quantity: &str,
    cost: &str,
    cost_chf: &str,
) -> CashRequest {
    CashRequest {
        kind: "opening_holding".to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        security: Some(symbol.to_string()),
        quantity: Some(quantity.to_string()),
        cost: Some(cost.to_string()),
        cost_chf: Some(cost_chf.to_string()),
        ..CashRequest::default()
    }
}

fn opening_cash(account: Uuid, date: &str, amount: &str, member: Option<Uuid>) -> CashRequest {
    CashRequest {
        kind: "opening_cash".to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        amount: amount.to_string(),
        member,
        ..CashRequest::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn trade(
    kind: &str,
    account: Uuid,
    symbol: &str,
    date: &str,
    quantity: &str,
    price: &str,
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

async fn entry_id(here: &Here, number: i32) -> Uuid {
    let page = here.services.portfolio(&here.anna).await.unwrap();
    page.entries.iter().find(|e| e.number == number).unwrap().id
}

async fn dollar_company(here: &Here, currency: &str) {
    let mut company = fundamentals("Dollar Company", currency, "900");
    company["General"]["CurrencyCode"] = json!(currency);
    company["General"]["Exchange"] = json!("US");
    here.eodhd.serve(USDCO, company, bars("100"));
    here.services.look_up(&here.anna, USDCO).await.unwrap();
}

/// E05-REQ-42, 44 — opening holding of 50 NESN.SW on 01.01.2027 at CHF 4,000 in both currencies:
/// holding 50, average cost 80.00, cost CHF 4,000, cash unchanged; marked as an opening balance in
/// the entries. A later buy of 50 at 100 re-averages it as one buy without fees.
#[tokio::test]
async fn an_opening_holding_adds_the_shares_without_moving_cash() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let first = opening(chf, NESN, "2027-01-01", "50", "4000", "4000");
    let preview = trade_preview_json(
        &here
            .services
            .trade_preview(&here.anna, &first)
            .await
            .unwrap(),
    );
    assert_eq!(preview["quote_currency"], "CHF");
    assert_eq!(preview["company"], "Example Foods SA");
    assert_eq!(preview["rate_needed"], false);
    record(&here, &first).await.unwrap();
    let now = page(&here).await;
    assert_eq!(now["accounts"][0]["cash"], "0.00");
    let holding = &now["holdings"][0];
    assert_eq!(holding["symbol"], NESN);
    assert_eq!(holding["quantity"], "50");
    assert_eq!(holding["average"], "80.00");
    assert_eq!(holding["cost_chf"], "4000.00");
    let entry = &now["entries"][0];
    assert_eq!(entry["kind"], "opening_holding");
    assert_eq!(entry["money"]["amount"], Value::Null);
    assert_eq!(entry["money"]["member"], Value::Null);
    assert_eq!(
        entry["money"]["trade"],
        json!({
            "security": { "symbol": NESN, "company": "Example Foods SA" },
            "quote_currency": "CHF",
            "quantity": "50",
            "price": null,
            "fees": null,
            "rate": null,
            "cost": "4000.00",
            "cost_chf": "4000.00",
        })
    );
    // In CHF the two costs are one amount.
    assert!(matches!(
        record(&here, &opening(chf, NESN, "2027-01-01", "1", "80", "81")).await,
        Err(Refusal::OpeningCostsDiffer)
    ));
    record(
        &here,
        &trade("buy", chf, NESN, "2027-01-05", "50", "100", "5000"),
    )
    .await
    .unwrap();
    let now = page(&here).await;
    assert_eq!(now["accounts"][0]["cash"], "-5000.00");
    assert_eq!(now["holdings"][0]["quantity"], "100");
    assert_eq!(now["holdings"][0]["average"], "90.00");
    assert_eq!(now["holdings"][0]["cost_chf"], "9000.00");
    here.db.remove().await;
}

/// E05-REQ-42 — opening holding of a USD share, cost USD 5,000 and CHF 4,600: the cost in CHF is
/// 4,600 whatever the stored rates, and a bank account in dollars without any stored rate needs
/// none, since no cash moves.
#[tokio::test]
async fn an_opening_holding_keeps_its_cost_in_chf_as_typed() {
    let here = ready().await;
    dollar_company(&here, "USD").await;
    let usd = account(&here, "UBS USD", "USD").await;
    let first = opening(usd, USDCO, "2026-06-30", "10", "5000", "4600");
    let preview = trade_preview_json(
        &here
            .services
            .trade_preview(&here.anna, &first)
            .await
            .unwrap(),
    );
    assert_eq!(preview["quote_currency"], "USD");
    assert_eq!(
        (preview["rate"].clone(), preview["rate_needed"].clone()),
        (Value::Null, json!(false))
    );
    record(&here, &first).await.unwrap();
    let now = page(&here).await;
    let holding = &now["holdings"][0];
    assert_eq!(holding["quote_currency"], "USD");
    assert_eq!(holding["average"], "500.00");
    assert_eq!(holding["cost_chf"], "4600.00");
    assert_eq!(now["accounts"][0]["cash"], "0.00");
    // A held security joins the runs with the rate of its quote currency (E05-REQ-40, 91).
    let rates = here.services.update_state(&here.anna).await.unwrap().rates;
    assert!(rates.iter().any(|r| r.currency == "USD"), "{rates:?}");
    here.db.remove().await;
}

/// E05-REQ-43, 44 — two open members: opening cash of CHF 2,345.60 without a contributor is
/// refused; then CHF 1,345.60 and CHF 1,000.00 from two contributors give cash of 2,345.60, each
/// contributor stored and each entry marked as an opening balance.
#[tokio::test]
async fn opening_cash_names_each_contributor() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let paulo = here.member("Paulo", AccessLevel::Studies).await;
    assert!(matches!(
        record(&here, &opening_cash(chf, "2027-01-01", "2345.60", None)).await,
        Err(Refusal::MemberNeeded)
    ));
    assert!(matches!(
        record(
            &here,
            &opening_cash(chf, "2027-01-01", "2345.60", Some(chf))
        )
        .await,
        Err(Refusal::UnknownContributor)
    ));
    let anna = here.anna.member().id;
    record(
        &here,
        &opening_cash(chf, "2027-01-01", "1345.60", Some(anna)),
    )
    .await
    .unwrap();
    record(
        &here,
        &opening_cash(chf, "2027-01-01", "1000", Some(paulo.member().id)),
    )
    .await
    .unwrap();
    let now = page(&here).await;
    assert_eq!(now["accounts"][0]["cash"], "2345.60");
    assert_eq!(now["total_chf"], "2345.60");
    let entries = now["entries"].as_array().unwrap();
    let seen: Vec<(&str, &str, &str)> = entries
        .iter()
        .map(|e| {
            (
                e["kind"].as_str().unwrap(),
                e["money"]["amount"].as_str().unwrap(),
                e["money"]["member"]["name"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("opening_cash", "1000.00", "Paulo"),
            ("opening_cash", "1345.60", "Anna")
        ]
    );
    // With one open member left, opening cash names them without asking (E05-REQ-10).
    here.services
        .close_member(&here.anna, paulo.member().id)
        .await
        .unwrap();
    record(&here, &opening_cash(chf, "2027-01-01", "1", None))
        .await
        .unwrap();
    assert_eq!(
        page(&here).await["entries"][0]["money"]["member"]["name"],
        "Anna"
    );
    here.db.remove().await;
}

/// E05-REQ-45, 12, 28 — a quantity of 0, a cost of −1 or 0 in either currency, more than cents, a
/// later day and an unknown security are refused, and nothing is stored.
#[tokio::test]
async fn an_opening_holding_needs_positive_fields() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let good = opening(chf, NESN, "2027-01-01", "50", "4000", "4000");
    for quantity in ["0", "-5", "1.1234567", ""] {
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
    for (cost, cost_chf) in [("-1", "4000"), ("0", "4000"), ("4000", "-1"), ("4000", "0")] {
        let bad = CashRequest {
            cost: Some(cost.into()),
            cost_chf: Some(cost_chf.into()),
            ..good.clone()
        };
        assert!(
            matches!(
                record(&here, &bad).await,
                Err(Refusal::InvalidCost { decimals: 2 })
            ),
            "{cost} {cost_chf}"
        );
    }
    let bad = CashRequest {
        cost: Some("4000.005".into()),
        ..good.clone()
    };
    assert!(matches!(
        record(&here, &bad).await,
        Err(Refusal::InvalidCost { .. })
    ));
    let later = CashRequest {
        date: "2027-03-15".into(),
        ..good.clone()
    };
    assert!(matches!(
        record(&here, &later).await,
        Err(Refusal::FutureDate { .. })
    ));
    let unknown = CashRequest {
        security: Some("NEVER.SW".into()),
        ..good.clone()
    };
    assert!(matches!(
        record(&here, &unknown).await,
        Err(Refusal::UnknownSecurity)
    ));
    assert_eq!(page(&here).await["entries"], json!([]));
    here.db.remove().await;
}

/// E05-REQ-17, 18, 32 — the opening quantity corrected from 50 to 40 keeps the first entry beside
/// its reversal; a sale of 60 is refused with the 40 held; once 30 are sold, the opening holding
/// can be cancelled no more, nor corrected below 30; opening cash is cancelled like a deposit.
#[tokio::test]
async fn an_opening_balance_is_corrected_by_a_reversal() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(
        &here,
        &opening(chf, NESN, "2027-01-01", "50", "4000", "4000"),
    )
    .await
    .unwrap();
    let first = entry_id(&here, 1).await;
    let corrected = opening(chf, NESN, "2027-01-01", "40", "3200", "3200");
    let done = here
        .services
        .correct_entry(&here.anna, Uuid::now_v7(), first, "quantity", &corrected)
        .await
        .unwrap();
    assert_eq!(done.entries, [2, 3]);
    let now = page(&here).await;
    assert_eq!(now["holdings"][0]["quantity"], "40");
    assert_eq!(now["holdings"][0]["average"], "80.00");
    assert_eq!(now["holdings"][0]["cost_chf"], "3200.00");
    let kinds: Vec<&str> = now["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["opening_holding", "reversal", "opening_holding"]);
    assert_eq!(now["entries"][2]["reversed_by"]["corrected"], true);
    assert_eq!(now["entries"][1]["money"]["trade"]["quantity"], "50");
    // A correction keeps the kind: an opening holding is not corrected into a buy.
    let replacement = entry_id(&here, 3).await;
    assert!(matches!(
        here.services
            .correct_entry(
                &here.anna,
                Uuid::now_v7(),
                replacement,
                "kind",
                &trade("buy", chf, NESN, "2027-01-01", "40", "80", "3200"),
            )
            .await,
        Err(Refusal::EntryKindDiffers)
    ));
    assert!(matches!(
        record(&here, &trade("sell", chf, NESN, "2027-02-01", "60", "100", "6000")).await,
        Err(Refusal::MoreThanHeld { on, held }) if on == "2027-02-01" && held == "40"
    ));
    // A sale dated before the opening has nothing to sell.
    assert!(matches!(
        record(&here, &trade("sell", chf, NESN, "2026-12-31", "1", "100", "100")).await,
        Err(Refusal::MoreThanHeld { held, .. }) if held == "0"
    ));
    record(
        &here,
        &trade("sell", chf, NESN, "2027-02-01", "30", "100", "3000"),
    )
    .await
    .unwrap();
    assert!(matches!(
        here.services
            .cancel_entry(&here.anna, Uuid::now_v7(), replacement, "typing error")
            .await,
        Err(Refusal::MoreThanHeld { .. })
    ));
    assert!(matches!(
        here.services
            .correct_entry(
                &here.anna,
                Uuid::now_v7(),
                replacement,
                "quantity",
                &opening(chf, NESN, "2027-01-01", "20", "1600", "1600"),
            )
            .await,
        Err(Refusal::MoreThanHeld { .. })
    ));
    assert_eq!(page(&here).await["holdings"][0]["quantity"], "10");
    // Opening cash, cancelled: its amount no longer counts.
    let anna = here.anna.member().id;
    let number = record(&here, &opening_cash(chf, "2027-01-01", "500", Some(anna)))
        .await
        .unwrap();
    assert_eq!(page(&here).await["accounts"][0]["cash"], "3500.00");
    let cash = entry_id(&here, number).await;
    here.services
        .cancel_entry(&here.anna, Uuid::now_v7(), cash, "twice")
        .await
        .unwrap();
    assert_eq!(page(&here).await["accounts"][0]["cash"], "3000.00");
    here.db.remove().await;
}

/// E05-REQ-33 — the provider quotes the dollar company in euros while the opening holding in
/// dollars is held: another opening holding in euros is refused with the currency held, and the
/// opening holding is corrected in dollars, the currency it was recorded in.
#[tokio::test]
async fn an_opening_holding_keeps_one_quote_currency() {
    let here = ready().await;
    dollar_company(&here, "USD").await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(
        &here,
        &opening(chf, USDCO, "2027-01-01", "10", "1000", "900"),
    )
    .await
    .unwrap();
    dollar_company(&here, "EUR").await;
    let euro = opening(chf, USDCO, "2027-01-02", "10", "1000", "950");
    assert!(matches!(
        record(&here, &euro).await,
        Err(Refusal::QuoteCurrencyChanged { currency }) if currency == "USD"
    ));
    let preview = trade_preview_json(
        &here
            .services
            .trade_preview(&here.anna, &euro)
            .await
            .unwrap(),
    );
    assert_eq!(preview["currency_held"], "USD");
    let first = entry_id(&here, 1).await;
    here.services
        .correct_entry(
            &here.anna,
            Uuid::now_v7(),
            first,
            "cost",
            &opening(chf, USDCO, "2027-01-01", "10", "1100", "990"),
        )
        .await
        .unwrap();
    let now = page(&here).await;
    assert_eq!(now["entries"][0]["money"]["trade"]["quote_currency"], "USD");
    assert_eq!(now["holdings"][0]["quote_currency"], "USD");
    assert_eq!(now["holdings"][0]["average"], "110.00");
    assert_eq!(now["holdings"][0]["cost_chf"], "990.00");
    here.db.remove().await;
}

/// E05-REQ-23 — a read-only member records no opening balance, of either kind.
#[tokio::test]
async fn read_only_members_record_no_opening_balance() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let rosa = here.member("Rosa", AccessLevel::ReadOnly).await;
    for request in [
        opening(chf, NESN, "2027-01-01", "50", "4000", "4000"),
        opening_cash(chf, "2027-01-01", "100", Some(here.anna.member().id)),
    ] {
        assert!(matches!(
            here.services
                .record_entry(&rosa, Uuid::now_v7(), &request)
                .await,
            Err(Refusal::NotAllowed)
        ));
    }
    assert_eq!(page(&here).await["entries"], json!([]));
    here.db.remove().await;
}

/// The server, not the form, decides the cost in CHF of a security quoted in CHF: sent once, it is
/// both costs; for a dollar share, a missing cost in CHF is refused, never guessed. A settled
/// amount, a price, fees or a rate sent with an opening holding is refused, not dropped.
#[tokio::test]
async fn the_server_decides_the_cost_in_chf() {
    let here = ready().await;
    dollar_company(&here, "USD").await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let dollar = CashRequest {
        cost_chf: None,
        ..opening(chf, USDCO, "2027-01-01", "10", "1000", "900")
    };
    assert!(matches!(
        record(&here, &dollar).await,
        Err(Refusal::InvalidCost { decimals: 2 })
    ));
    let good = opening(chf, NESN, "2027-01-01", "50", "4000", "4000");
    for (name, stray) in [
        (
            "amount",
            CashRequest {
                amount: "4000".into(),
                ..good.clone()
            },
        ),
        (
            "price",
            CashRequest {
                price: Some("80".into()),
                ..good.clone()
            },
        ),
        (
            "fees",
            CashRequest {
                fees: Some("1".into()),
                ..good.clone()
            },
        ),
        (
            "rate",
            CashRequest {
                rate: Some("1".into()),
                ..good.clone()
            },
        ),
    ] {
        assert!(
            matches!(record(&here, &stray).await, Err(Refusal::InvalidInput { name: n }) if n == name),
            "{name}"
        );
    }
    record(
        &here,
        &CashRequest {
            cost_chf: None,
            ..good
        },
    )
    .await
    .unwrap();
    let now = page(&here).await;
    assert_eq!(now["entries"][0]["money"]["trade"]["cost_chf"], "4000.00");
    assert_eq!(now["holdings"][0]["cost_chf"], "4000.00");
    here.db.remove().await;
}
