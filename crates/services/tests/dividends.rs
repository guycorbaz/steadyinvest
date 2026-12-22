//! The group's portfolio, story 5 (epic 5): dividends with the tax withheld typed from the bank's
//! statement, fees and other income, and each holding's net dividends in CHF. EODHD is the
//! stand-in; no test reaches the real service.

mod common;

use common::eodhd::{Here, bars, closes, fundamentals, here};
use serde_json::{Value, json};
use steadyinvest_services::{
    AccessLevel, Caller, CashRequest, Refusal, portfolio_json, trade_preview_json,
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

fn buy(account: Uuid, symbol: &str, date: &str, quantity: &str, settled: &str) -> CashRequest {
    CashRequest {
        kind: "buy".to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        amount: settled.to_string(),
        security: Some(symbol.to_string()),
        quantity: Some(quantity.to_string()),
        price: Some("100".to_string()),
        fees: Some("0".to_string()),
        ..CashRequest::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn dividend(
    account: Uuid,
    symbol: &str,
    date: &str,
    gross: &str,
    withheld: Option<&str>,
    country: &str,
    settled: &str,
) -> CashRequest {
    CashRequest {
        kind: "dividend".to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        amount: settled.to_string(),
        security: Some(symbol.to_string()),
        gross: Some(gross.to_string()),
        withheld: withheld.map(str::to_string),
        country: Some(country.to_string()),
        ..CashRequest::default()
    }
}

fn other(kind: &str, account: Uuid, date: &str, amount: &str, description: &str) -> CashRequest {
    CashRequest {
        kind: kind.to_string(),
        date: date.to_string(),
        bank_account: Some(account),
        amount: amount.to_string(),
        description: Some(description.to_string()),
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

async fn preview(here: &Here, request: &CashRequest) -> Value {
    trade_preview_json(
        &here
            .services
            .trade_preview(&here.anna, request)
            .await
            .unwrap(),
    )
}

/// A company quoted in dollars, fetched by a member and then left alone.
async fn dollar_company(here: &Here) {
    let mut company = fundamentals("Dollar Company", "USD", "900");
    company["General"]["CurrencyCode"] = json!("USD");
    company["General"]["Exchange"] = json!("US");
    here.eodhd.serve(USDCO, company, bars("100"));
    here.services.look_up(&here.anna, USDCO).await.unwrap();
}

/// E05-REQ-56, 57, 58, 62, 63 — NESN.SW: gross CHF 300.00, withheld 105.00 (CH), settled 195.00:
/// the cash is up 195.00, gross, withheld and country stored apart, the holding unchanged, and its
/// net dividends CHF 195.00.
#[tokio::test]
async fn a_dividend_adds_its_settled_amount_and_leaves_the_holding_as_it_was() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &buy(chf, NESN, "2027-01-04", "10", "1000"))
        .await
        .unwrap();
    let before = page(&here).await["holdings"][0].clone();
    assert_eq!(before["dividends_chf"], Value::Null);

    let paid = dividend(chf, NESN, "2027-02-10", "300.00", Some("105.00"), "CH", "");
    // The form proposes CH and the gross less the tax withheld.
    let shown = preview(&here, &paid).await;
    assert_eq!(shown["country"], "CH");
    assert_eq!(shown["proposed_amount"], "195.00");
    assert_eq!(shown["rate_needed"], false);
    let paid = CashRequest {
        amount: "195.00".into(),
        ex_date: Some("2027-02-08".into()),
        ..paid
    };
    record(&here, &paid).await.unwrap();

    let now = page(&here).await;
    assert_eq!(now["accounts"][0]["cash"], "-805.00");
    let holding = &now["holdings"][0];
    assert_eq!(holding["quantity"], before["quantity"]);
    assert_eq!(holding["cost_chf"], before["cost_chf"]);
    assert_eq!(holding["average"], before["average"]);
    assert_eq!(holding["dividends_chf"], "195.00");
    let money = &now["entries"][0]["money"];
    assert_eq!(money["kind"], "dividend");
    assert_eq!(money["amount"], "195.00");
    assert_eq!(money["trade"], Value::Null);
    assert_eq!(
        money["income"],
        json!({
            "security": { "symbol": NESN, "company": "Example Foods SA" },
            "currency": "CHF",
            "gross": "300.00",
            "withheld": "105.00",
            "country": "CH",
            "ex_date": "2027-02-08",
            "rate": null,
            "description": null,
            "refund": false,
            "refunds": null,
        })
    );
    here.db.remove().await;
}

/// E05-REQ-57 — in the bank account's own currency, the settled amount is at most the gross less
/// the tax withheld (lead decision 2026-12-22): NESN.SW 300.00 less 105.00, settled 1950.00
/// refused with that maximum, 195.00 and 190.00 (bank charges) accepted; a country typed in small
/// letters is kept in capitals.
#[tokio::test]
async fn the_settled_amount_is_at_most_the_gross_less_the_tax_withheld() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &buy(chf, NESN, "2027-01-04", "10", "1000"))
        .await
        .unwrap();
    let typo = dividend(chf, NESN, "2027-02-10", "300", Some("105"), "CH", "1950");
    assert!(matches!(
        record(&here, &typo).await,
        Err(Refusal::SettledAboveNet { max }) if max == "195.00"
    ));
    assert_eq!(page(&here).await["entries"].as_array().unwrap().len(), 1);
    record(
        &here,
        &dividend(chf, NESN, "2027-02-10", "300", Some("105"), "CH", "195"),
    )
    .await
    .unwrap();
    record(
        &here,
        &dividend(chf, NESN, "2027-02-11", "300", Some("105"), "ch", "190"),
    )
    .await
    .unwrap();
    let now = page(&here).await;
    assert_eq!(now["entries"][0]["money"]["income"]["country"], "CH");
    // -1000 + 195 + 190.
    assert_eq!(now["accounts"][0]["cash"], "-615.00");
    here.db.remove().await;
}

/// E05-REQ-57, 58, 59 — no default rate: the tax withheld left empty is refused, 0 accepted; it
/// is never above the gross; a country is two capital letters, US proposed for a .US security and
/// changeable; an ex-date after the pay date is refused. Nothing refused is stored.
#[tokio::test]
async fn the_tax_withheld_is_typed_and_never_guessed() {
    let here = ready().await;
    dollar_company(&here).await;
    let usd = account(&here, "UBS USD", "USD").await;
    here.eodhd
        .serve_prices("USDCHF.FOREX", closes(&[("2027-03-01", "0.90")]));
    here.update().await;
    record(&here, &buy(usd, USDCO, "2027-03-01", "10", "1000"))
        .await
        .unwrap();
    let paid = dividend(usd, USDCO, "2027-03-05", "10.00", None, "US", "8.50");
    assert_eq!(preview(&here, &paid).await["country"], "US");
    assert_eq!(preview(&here, &paid).await["proposed_amount"], Value::Null);
    let refused = [
        (paid.clone(), "withheld empty"),
        (
            CashRequest {
                withheld: Some("10.01".into()),
                ..paid.clone()
            },
            "above the gross",
        ),
        (
            CashRequest {
                withheld: Some("-1".into()),
                ..paid.clone()
            },
            "below zero",
        ),
    ];
    for (request, what) in refused {
        assert!(
            matches!(
                record(&here, &request).await,
                Err(Refusal::InvalidWithheld { .. })
            ),
            "{what}"
        );
    }
    for country in ["U1", "USA", ""] {
        let request = CashRequest {
            withheld: Some("1.50".into()),
            country: Some(country.into()),
            ..paid.clone()
        };
        assert!(
            matches!(record(&here, &request).await, Err(Refusal::InvalidCountry)),
            "{country}"
        );
    }
    let late_ex = CashRequest {
        withheld: Some("1.50".into()),
        ex_date: Some("2027-03-06".into()),
        ..paid.clone()
    };
    assert!(matches!(
        record(&here, &late_ex).await,
        Err(Refusal::ExDateAfterPayDate)
    ));
    let gross = CashRequest {
        withheld: Some("0".into()),
        gross: Some("0".into()),
        ..paid.clone()
    };
    assert!(matches!(
        record(&here, &gross).await,
        Err(Refusal::InvalidGross { .. })
    ));
    assert_eq!(page(&here).await["entries"].as_array().unwrap().len(), 1);
    // Zero typed is accepted, and the country changed by the member is kept.
    let zero = CashRequest {
        withheld: Some("0".into()),
        country: Some("IE".into()),
        ..paid.clone()
    };
    record(&here, &zero).await.unwrap();
    let income = page(&here).await["entries"][0]["money"]["income"].clone();
    assert_eq!(income["withheld"], "0.00");
    assert_eq!(income["country"], "IE");
    here.db.remove().await;
}

/// E05-REQ-60, 61 — a dividend paid after the final sale is accepted; one of a security that the
/// bank account never held before the pay date is refused with `not_held`; a cancellation or a
/// correction that would take away the buy that a dividend needs, with `purchase_needed`.
#[tokio::test]
async fn a_dividend_needs_the_security_held_before_its_pay_date() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    let other_bank = account(&here, "PostFinance", "CHF").await;
    let bought = record(&here, &buy(chf, NESN, "2027-01-04", "10", "1000"))
        .await
        .unwrap();
    let sell = CashRequest {
        kind: "sell".into(),
        ..buy(chf, NESN, "2027-01-20", "10", "1000")
    };
    record(&here, &sell).await.unwrap();
    let after_sale = dividend(chf, NESN, "2027-02-10", "30", Some("10.50"), "CH", "19.50");
    record(&here, &after_sale).await.unwrap();
    assert!(page(&here).await["holdings"].as_array().unwrap().is_empty());

    for (request, what) in [
        (
            dividend(other_bank, NESN, "2027-02-10", "30", Some("0"), "CH", "30"),
            "another bank account",
        ),
        (
            dividend(chf, NESN, "2027-01-04", "30", Some("0"), "CH", "30"),
            "the day of the buy",
        ),
        (
            dividend(chf, NESN, "2027-01-03", "30", Some("0"), "CH", "30"),
            "before the buy",
        ),
    ] {
        assert!(
            matches!(
                record(&here, &request).await,
                Err(Refusal::NotHeld { symbol, .. }) if symbol == NESN
            ),
            "{what}"
        );
    }
    // The buy that the dividend needs can be neither cancelled nor moved after it.
    let id = entry_id(&here, bought).await;
    assert!(matches!(
        here.services
            .cancel_entry(&here.anna, Uuid::now_v7(), id, "wrong")
            .await,
        Err(Refusal::MoreThanHeld { .. } | Refusal::PurchaseNeeded { .. })
    ));
    here.services
        .cancel_entry(
            &here.anna,
            Uuid::now_v7(),
            entry_id(&here, 2).await,
            "no sale",
        )
        .await
        .unwrap();
    assert!(matches!(
        here.services
            .cancel_entry(&here.anna, Uuid::now_v7(), id, "wrong")
            .await,
        Err(Refusal::PurchaseNeeded { symbol, on }) if symbol == NESN && on == "2027-02-10"
    ));
    assert!(matches!(
        here.services
            .correct_entry(
                &here.anna,
                Uuid::now_v7(),
                id,
                "date",
                &buy(chf, NESN, "2027-02-20", "10", "1000"),
            )
            .await,
        Err(Refusal::PurchaseNeeded { .. })
    ));
    here.db.remove().await;
}

/// E05-REQ-63 — a USD dividend settled into a USD account at the stored rate 0.88 of its pay date
/// counts at 0.88 in CHF; another paid before any stored rate asks for the rate, which is kept as
/// typed.
#[tokio::test]
async fn net_dividends_in_chf_keep_the_rate_of_the_pay_date() {
    let here = ready().await;
    dollar_company(&here).await;
    let usd = account(&here, "UBS USD", "USD").await;
    here.eodhd
        .serve_prices("USDCHF.FOREX", closes(&[("2027-03-10", "0.88")]));
    here.update().await;
    // The buy predates every stored rate: its rate is typed.
    let typed_buy = CashRequest {
        rate: Some("0.91".into()),
        ..buy(usd, USDCO, "2027-01-04", "10", "1000")
    };
    record(&here, &typed_buy).await.unwrap();

    let at_rate = dividend(usd, USDCO, "2027-03-10", "100", Some("15"), "US", "85.00");
    record(&here, &at_rate).await.unwrap();
    let early = dividend(usd, USDCO, "2027-02-01", "100", Some("15"), "US", "85.00");
    assert!(preview(&here, &early).await["rate_needed"] == json!(true));
    assert!(matches!(
        record(&here, &early).await,
        Err(Refusal::RateNeeded { currency, date }) if currency == "USD" && date == "2027-02-01"
    ));
    record(
        &here,
        &CashRequest {
            rate: Some("0.9".into()),
            ..early
        },
    )
    .await
    .unwrap();
    let now = page(&here).await;
    // 85.00 × 0.88 = 74.80, and 85.00 × 0.9 = 76.50.
    assert_eq!(now["holdings"][0]["dividends_chf"], "151.30");
    assert_eq!(
        now["entries"][0]["money"]["income"]["rate"],
        json!({ "rate": "0.9", "session": null, "typed": true })
    );
    assert_eq!(
        now["entries"][1]["money"]["income"]["rate"],
        json!({ "rate": "0.88", "session": "2027-03-10", "typed": false })
    );
    here.db.remove().await;
}

/// E05-REQ-64, 65, 66 — a custody fee of CHF 80 and interest of CHF 3.20 move the cash and keep
/// their reasons; a refund of CHF 45 marked as a withholding refund keeps its country and the
/// dividend it refunds.
#[tokio::test]
async fn fees_and_other_income_move_the_cash_with_their_reason() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &buy(chf, NESN, "2027-01-04", "10", "1000"))
        .await
        .unwrap();
    let paid = record(
        &here,
        &dividend(chf, NESN, "2027-02-10", "300", Some("105"), "CH", "195"),
    )
    .await
    .unwrap();
    record(
        &here,
        &other("fee", chf, "2027-03-01", "80", "custody 2026"),
    )
    .await
    .unwrap();
    record(
        &here,
        &other("other_income", chf, "2027-03-01", "3.20", "interest"),
    )
    .await
    .unwrap();
    let refund = CashRequest {
        refund: true,
        country: Some("US".into()),
        refunds: Some(entry_id(&here, paid).await),
        ..other("other_income", chf, "2027-03-02", "45", "refund of US tax")
    };
    record(&here, &refund).await.unwrap();
    let now = page(&here).await;
    // -1000 + 195 - 80 + 3.20 + 45.
    assert_eq!(now["accounts"][0]["cash"], "-836.80");
    let entries = now["entries"].as_array().unwrap();
    assert_eq!(entries[2]["money"]["income"]["description"], "custody 2026");
    assert_eq!(entries[1]["money"]["income"]["description"], "interest");
    assert_eq!(entries[1]["money"]["income"]["refund"], false);
    let refunded = &entries[0]["money"]["income"];
    assert_eq!(refunded["refund"], true);
    assert_eq!(refunded["country"], "US");
    assert_eq!(refunded["refunds"]["number"], paid);
    // Not a dividend's net: other income stays out of the holding's dividends.
    assert_eq!(now["holdings"][0]["dividends_chf"], "195.00");

    let refused = [
        (
            other("fee", chf, "2027-03-01", "80", "  "),
            "a fee without a reason",
        ),
        (
            CashRequest {
                country: None,
                ..refund.clone()
            },
            "a refund without a country",
        ),
        (
            CashRequest {
                refunds: Some(entry_id(&here, 1).await),
                ..refund.clone()
            },
            "a refund of a buy",
        ),
        (
            CashRequest {
                country: Some("US".into()),
                ..other("fee", chf, "2027-03-01", "80", "custody")
            },
            "a fee with a country",
        ),
    ];
    let count = entries.len();
    for (request, what) in refused {
        assert!(record(&here, &request).await.is_err(), "{what}");
    }
    assert!(matches!(
        record(
            &here,
            &CashRequest {
                refunds: Some(entry_id(&here, 1).await),
                ..refund.clone()
            }
        )
        .await,
        Err(Refusal::UnknownDividend)
    ));
    assert_eq!(
        page(&here).await["entries"].as_array().unwrap().len(),
        count
    );
    here.db.remove().await;
}

/// E05-REQ-17 — a dividend whose tax withheld is corrected: a reversal and a replacement, the
/// first entry kept; the net dividends follow the replacement.
#[tokio::test]
async fn a_corrected_dividend_keeps_the_first_entry() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &buy(chf, NESN, "2027-01-04", "10", "1000"))
        .await
        .unwrap();
    let first = record(
        &here,
        &dividend(chf, NESN, "2027-02-10", "300", Some("100"), "CH", "200"),
    )
    .await
    .unwrap();
    let id = entry_id(&here, first).await;
    // A refund names the dividend; once corrected, it names the replacement.
    let refund = CashRequest {
        refund: true,
        country: Some("CH".into()),
        refunds: Some(id),
        ..other("other_income", chf, "2027-03-01", "10", "refund")
    };
    record(&here, &refund).await.unwrap();
    let done = here
        .services
        .correct_entry(
            &here.anna,
            Uuid::now_v7(),
            id,
            "withheld 35 %",
            &dividend(chf, NESN, "2027-02-10", "300", Some("105"), "CH", "195"),
        )
        .await
        .unwrap();
    assert_eq!(done.entries.len(), 2);
    let now = page(&here).await;
    let entries = now["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 5);
    assert_eq!(entries[0]["money"]["income"]["withheld"], "105.00");
    assert_eq!(entries[1]["kind"], "reversal");
    assert_eq!(
        entries[2]["money"]["income"]["refunds"]["number"],
        done.entries[1]
    );
    assert_eq!(entries[3]["money"]["income"]["withheld"], "100.00");
    assert_eq!(entries[3]["reversed_by"]["corrected"], true);
    assert_eq!(now["holdings"][0]["dividends_chf"], "195.00");
    assert_eq!(now["accounts"][0]["cash"], "-795.00");
    // A new refund cannot name the dividend that the correction took back.
    assert!(matches!(
        record(&here, &refund).await,
        Err(Refusal::UnknownDividend)
    ));
    // The refund still names the dividend, through its correction: the dividend is cancelled only
    // after the refund (E05-REQ-66).
    let replacement = entry_id(&here, done.entries[1]).await;
    let refund_number = entries[2]["number"].as_i64().unwrap() as i32;
    assert!(matches!(
        here.services
            .cancel_entry(&here.anna, Uuid::now_v7(), replacement, "wrong")
            .await,
        Err(Refusal::DividendRefunded { number }) if number == refund_number
    ));
    here.services
        .cancel_entry(
            &here.anna,
            Uuid::now_v7(),
            entry_id(&here, refund_number).await,
            "wrong",
        )
        .await
        .unwrap();
    here.services
        .cancel_entry(&here.anna, Uuid::now_v7(), replacement, "wrong")
        .await
        .unwrap();
    here.db.remove().await;
}

/// E05-REQ-23, 24 — a read-only member and a key record no dividend, fee or other income.
#[tokio::test]
async fn read_only_members_and_keys_record_no_income() {
    let here = ready().await;
    let chf = account(&here, "UBS CHF", "CHF").await;
    record(&here, &buy(chf, NESN, "2027-01-04", "10", "1000"))
        .await
        .unwrap();
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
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
    for who in [&rita, &agent] {
        for request in [
            dividend(chf, NESN, "2027-02-10", "300", Some("105"), "CH", "195"),
            other("fee", chf, "2027-03-01", "80", "custody"),
            other("other_income", chf, "2027-03-01", "3.20", "interest"),
        ] {
            assert!(matches!(
                here.services
                    .record_entry(who, Uuid::now_v7(), &request)
                    .await,
                Err(Refusal::NotAllowed)
            ));
        }
    }
    here.db.remove().await;
}
