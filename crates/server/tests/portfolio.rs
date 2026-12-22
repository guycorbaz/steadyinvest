//! The portfolio over HTTP (epic 5, story 1): members read and change it on `/app` with their
//! session; a request sent twice with one command key is recorded once; no key reaches it, under
//! `/app` or under `/api/v1`.

mod common;

use common::{HOME, Here};
use serde_json::{Value, json};
use steadyinvest_services::{AccessLevel, StudyRequest};
use uuid::Uuid;

fn key() -> String {
    Uuid::now_v7().to_string()
}

/// E05-REQ-02, 07, 11, 12, 15, 17, 20, 21, 22, INV-5 — the whole path, with its refusals as codes
/// and values.
#[tokio::test]
async fn members_keep_the_cash_over_http() {
    let here = Here::new().await;
    let origin = [("cookie", here.session.as_str()), ("origin", HOME)];
    let made = here
        .send(
            "POST",
            "/app/portfolio/bank-accounts",
            &origin,
            &json!({ "key": key(), "name": "UBS CHF", "currency": "CHF" }),
        )
        .await;
    assert_eq!(made.status, 200, "{}", made.body);
    assert!(made.body["bank_account"].is_string());
    let again = here
        .send(
            "POST",
            "/app/portfolio/bank-accounts",
            &origin,
            &json!({ "key": key(), "name": "ubs chf", "currency": "chf" }),
        )
        .await;
    assert_eq!(again.refusal(), (422, "invalid_bank_account_currency"));

    let anna = here.anna.member().id;
    let deposit = json!({ "kind": "deposit", "date": "2027-03-01", "amount": "10000",
        "member": anna });
    let sent = json!({ "key": key(), "entry": deposit });
    let first = here
        .send("POST", "/app/portfolio/entries", &origin, &sent)
        .await;
    assert_eq!(
        (first.status.as_u16(), &first.body),
        (200, &json!({ "entries": [1], "bank_account": null }))
    );
    // A network retry: the same answer, one entry.
    let retry = here
        .send("POST", "/app/portfolio/entries", &origin, &sent)
        .await;
    assert_eq!((retry.status, &retry.body), (first.status, &first.body));

    for (entry, code, params) in [
        (
            json!({ "kind": "deposit", "date": "2027-03-01", "amount": "10.005", "member": anna }),
            "invalid_amount",
            json!({ "decimals": 2 }),
        ),
        (
            json!({ "kind": "deposit", "date": "2027-03-15", "amount": "10", "member": anna }),
            "future_date",
            json!({ "today": "2027-03-14" }),
        ),
        (
            json!({ "kind": "deposit", "date": "2027-03-01", "amount": "10" }),
            "member_needed",
            json!({}),
        ),
    ] {
        let got = here
            .send(
                "POST",
                "/app/portfolio/entries",
                &origin,
                &json!({ "key": key(), "entry": entry }),
            )
            .await;
        assert_eq!((got.refusal(), &got.body["params"]), ((422, code), &params));
    }
    // A number where a string is asked: refused before anything is read (INV-5).
    let float = json!({ "key": key(), "entry": { "kind": "deposit", "date": "2027-03-01",
        "amount": 10.5 } });
    let got = here
        .send("POST", "/app/portfolio/entries", &origin, &float)
        .await;
    assert_eq!(got.refusal(), (400, "invalid_request"));

    let page = here
        .ask(
            "GET",
            "/app/portfolio",
            &[("cookie", here.session.as_str())],
        )
        .await;
    assert_eq!(page.headers["cache-control"], "no-store");
    assert_eq!(page.body["accounts"][0]["cash"], "10000.00");
    assert_eq!(page.body["total_chf"], "10000.00");
    assert_eq!(page.body["today"], "2027-03-14");
    let id = page.body["entries"][0]["id"].as_str().unwrap().to_string();
    let correction = json!({ "key": key(), "reason": "typing error",
        "entry": { "kind": "deposit", "date": "2027-03-01", "amount": "12000", "member": anna } });
    let path = format!("/app/portfolio/entries/{id}/correction");
    let done = here.send("POST", &path, &origin, &correction).await;
    assert_eq!(
        done.body,
        json!({ "entries": [2, 3], "bank_account": null })
    );
    let twice = json!({ "key": key(), "reason": "again" });
    let path = format!("/app/portfolio/entries/{id}/cancellation");
    let got = here.send("POST", &path, &origin, &twice).await;
    assert_eq!(got.refusal(), (409, "already_reversed"));
    assert_eq!(
        (&got.body["params"]["name"], &got.body["params"]["decision"]),
        (&Value::from("Anna"), &Value::from("corrected"))
    );
    let page = here
        .ask(
            "GET",
            "/app/portfolio",
            &[("cookie", here.session.as_str())],
        )
        .await;
    assert_eq!(page.body["accounts"][0]["cash"], "12000.00");
    assert_eq!(page.body["entries"].as_array().unwrap().len(), 3);
    here.db.remove().await;
}

/// E05-REQ-23, 24 — a read-only member reads the page without changing it; the key of an
/// administrator reaches no portfolio address, under `/app` or `/api/v1`.
#[tokio::test]
async fn read_only_members_read_and_no_key_reaches_the_portfolio() {
    let here = Here::new().await;
    let (_, jade, _) = here.member("Jade", AccessLevel::ReadOnly).await;
    let (_, _, admin_key) = here.member("Root", AccessLevel::Administrator).await;
    let page = here
        .ask("GET", "/app/portfolio", &[("cookie", jade.as_str())])
        .await;
    assert_eq!(page.status, 200);
    assert_eq!(page.body["may_record"], false);
    let made = here
        .send(
            "POST",
            "/app/portfolio/bank-accounts",
            &[("cookie", jade.as_str()), ("origin", HOME)],
            &json!({ "key": key(), "name": "UBS CHF", "currency": "CHF" }),
        )
        .await;
    assert_eq!(made.refusal(), (403, "not_allowed"));
    let bearer = format!("Bearer {admin_key}");
    let id = Uuid::now_v7();
    for (method, path) in [
        ("GET", "/app/portfolio".to_string()),
        ("POST", "/app/portfolio/bank-accounts".to_string()),
        ("POST", format!("/app/portfolio/bank-accounts/{id}/names")),
        ("POST", "/app/portfolio/entries".to_string()),
        ("POST", format!("/app/portfolio/entries/{id}/correction")),
        ("POST", format!("/app/portfolio/entries/{id}/cancellation")),
        ("POST", "/app/portfolio/trade-preview".to_string()),
    ] {
        let body = json!({ "key": key(), "name": "x", "currency": "CHF", "reason": "x",
            "entry": { "kind": "deposit", "date": "2027-03-01", "amount": "1" } });
        let headers = [("authorization", bearer.as_str()), ("origin", HOME)];
        let got = here.send(method, &path, &headers, &body).await;
        assert_eq!(got.refusal(), (401, "not_signed_in"), "{method} {path}");
        let outside = path.replacen("/app/", "/api/v1/", 1);
        let got = here.send(method, &outside, &headers, &body).await;
        assert_eq!(got.refusal(), (404, "not_found"), "{method} {outside}");
    }
    let page = here
        .ask(
            "GET",
            "/app/portfolio",
            &[("cookie", here.session.as_str())],
        )
        .await;
    assert_eq!(page.body["accounts"], json!([]));
    here.db.remove().await;
}

/// E05-REQ-26, 28, 30, 32 (story 2) — a buy and its preview over HTTP, and the refusals of a
/// trade as codes with their values.
#[tokio::test]
async fn members_record_trades_over_http() {
    let here = Here::new().await;
    let origin = [("cookie", here.session.as_str()), ("origin", HOME)];
    // A security with a quote currency: an empty study.
    let request = StudyRequest {
        ticker: "NESN.SW".to_string(),
        empty: true,
        currency: Some("CHF".to_string()),
        company_name: Some("Example Foods SA".to_string()),
    };
    here.services
        .create_study(&here.anna, &request)
        .await
        .unwrap();
    let made = here
        .send(
            "POST",
            "/app/portfolio/bank-accounts",
            &origin,
            &json!({ "key": key(), "name": "UBS CHF", "currency": "CHF" }),
        )
        .await;
    assert_eq!(made.status, 200, "{}", made.body);
    let buy = json!({ "kind": "buy", "date": "2027-03-02", "amount": "", "security": "nesn.sw",
        "quantity": "10", "price": "90.00", "fees": "15.00" });
    let preview = here
        .send("POST", "/app/portfolio/trade-preview", &origin, &buy)
        .await;
    assert_eq!(preview.status, 200, "{}", preview.body);
    assert_eq!(preview.body["proposed_amount"], "915.00");
    assert_eq!(preview.body["company"], "Example Foods SA");
    let mut settled = buy.clone();
    settled["amount"] = json!("915.00");
    let done = here
        .send(
            "POST",
            "/app/portfolio/entries",
            &origin,
            &json!({ "key": key(), "entry": settled }),
        )
        .await;
    assert_eq!(done.status, 200, "{}", done.body);
    for (change, code, params) in [
        (
            json!({ "security": "NEVER.SW" }),
            (404, "unknown_security"),
            Value::Null,
        ),
        (
            json!({ "quantity": "1.1234567" }),
            (422, "invalid_quantity"),
            json!({ "decimals": 6 }),
        ),
        (
            json!({ "fees": "-1" }),
            (422, "invalid_fees"),
            json!({ "decimals": 2 }),
        ),
        (
            json!({ "amount": "916.35" }),
            (422, "settled_differs"),
            json!({ "proposed": "915.00" }),
        ),
        (
            json!({ "amount": "10000000000000000000" }),
            (422, "invalid_amount"),
            json!({ "decimals": 2 }),
        ),
        (
            json!({ "kind": "sell", "quantity": "20", "date": "2027-03-05", "amount": "1785.00" }),
            (409, "more_than_held"),
            json!({ "on": "2027-03-05", "held": "10" }),
        ),
    ] {
        let mut entry = settled.clone();
        for (k, v) in change.as_object().unwrap() {
            entry[k] = v.clone();
        }
        let got = here
            .send(
                "POST",
                "/app/portfolio/entries",
                &origin,
                &json!({ "key": key(), "entry": entry }),
            )
            .await;
        assert_eq!(got.refusal(), code, "{change}");
        if !params.is_null() {
            for (k, v) in params.as_object().unwrap() {
                assert_eq!(&got.body["params"][k], v, "{change}");
            }
        }
    }
    let page = here
        .ask(
            "GET",
            "/app/portfolio",
            &[("cookie", here.session.as_str())],
        )
        .await;
    assert_eq!(page.body["holdings"][0]["quantity"], "10");
    assert_eq!(page.body["securities"][0]["symbol"], "NESN.SW");
    // The study's quote currency changes while the shares bought in francs are held: a buy is
    // refused with the currency held (E05-REQ-33).
    here.db
        .run_as_owner("UPDATE studies SET quote_currency = 'EUR'")
        .await;
    let mut euro = settled.clone();
    euro["date"] = json!("2027-03-06");
    let got = here
        .send(
            "POST",
            "/app/portfolio/entries",
            &origin,
            &json!({ "key": key(), "entry": euro }),
        )
        .await;
    assert_eq!(got.refusal(), (409, "quote_currency_changed"));
    assert_eq!(got.body["params"], json!({ "currency": "CHF" }));
    // The francs are sold, then euros bought: cancelling the sale would leave both currencies
    // held on the day of the euro buy, refused with the day and the currencies (E05-REQ-33).
    let mut sell = settled.clone();
    sell["kind"] = json!("sell");
    sell["date"] = json!("2027-03-06");
    sell["amount"] = json!("885.00");
    let mut euro = settled.clone();
    euro["date"] = json!("2027-03-06");
    euro["amount"] = json!("900.00");
    for entry in [sell, euro] {
        let done = here
            .send(
                "POST",
                "/app/portfolio/entries",
                &origin,
                &json!({ "key": key(), "entry": entry }),
            )
            .await;
        assert_eq!(done.status, 200, "{}", done.body);
    }
    let page = here
        .ask(
            "GET",
            "/app/portfolio",
            &[("cookie", here.session.as_str())],
        )
        .await;
    let sold = page.body["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["number"] == 2)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let got = here
        .send(
            "POST",
            &format!("/app/portfolio/entries/{sold}/cancellation"),
            &origin,
            &json!({ "key": key(), "reason": "typing error" }),
        )
        .await;
    assert_eq!(got.refusal(), (409, "quote_currencies_mixed"));
    assert_eq!(
        got.body["params"],
        json!({ "on": "2027-03-06", "currencies": "CHF, EUR" })
    );
    here.db.remove().await;
}

/// E05-REQ-42, 43, 45 (story 3) — opening balances over HTTP: an opening holding moves no cash,
/// opening cash names its contributor, and the refusals come as codes with their values.
#[tokio::test]
async fn members_record_opening_balances_over_http() {
    let here = Here::new().await;
    let origin = [("cookie", here.session.as_str()), ("origin", HOME)];
    let request = StudyRequest {
        ticker: "NESN.SW".to_string(),
        empty: true,
        currency: Some("CHF".to_string()),
        company_name: Some("Example Foods SA".to_string()),
    };
    here.services
        .create_study(&here.anna, &request)
        .await
        .unwrap();
    let made = here
        .send(
            "POST",
            "/app/portfolio/bank-accounts",
            &origin,
            &json!({ "key": key(), "name": "UBS CHF", "currency": "CHF" }),
        )
        .await;
    assert_eq!(made.status, 200, "{}", made.body);
    // No amount: an opening holding moves no cash, and an API client may leave it out.
    let opening = json!({ "kind": "opening_holding", "date": "2027-01-01",
        "security": "NESN.SW", "quantity": "50", "cost": "4000", "cost_chf": "4000" });
    for (change, code, params) in [
        (
            json!({ "quantity": "0" }),
            (422, "invalid_quantity"),
            json!({ "decimals": 6 }),
        ),
        (
            json!({ "cost": "-1" }),
            (422, "invalid_cost"),
            json!({ "decimals": 2 }),
        ),
        (
            json!({ "cost_chf": "3999" }),
            (422, "opening_costs_differ"),
            Value::Null,
        ),
    ] {
        let mut entry = opening.clone();
        for (k, v) in change.as_object().unwrap() {
            entry[k] = v.clone();
        }
        let got = here
            .send(
                "POST",
                "/app/portfolio/entries",
                &origin,
                &json!({ "key": key(), "entry": entry }),
            )
            .await;
        assert_eq!(got.refusal(), code, "{change}");
        if !params.is_null() {
            assert_eq!(got.body["params"], params, "{change}");
        }
    }
    let anna = here.anna.member().id;
    // Opening cash without its amount is refused as an amount, not as a body.
    let got = here
        .send(
            "POST",
            "/app/portfolio/entries",
            &origin,
            &json!({ "key": key(), "entry": { "kind": "opening_cash",
                "date": "2027-01-01", "member": anna } }),
        )
        .await;
    assert_eq!(got.refusal(), (422, "invalid_amount"));
    assert_eq!(got.body["params"], json!({ "decimals": 2 }));
    for entry in [
        opening,
        json!({ "kind": "opening_cash", "date": "2027-01-01", "amount": "2345.60",
            "member": anna }),
    ] {
        let done = here
            .send(
                "POST",
                "/app/portfolio/entries",
                &origin,
                &json!({ "key": key(), "entry": entry }),
            )
            .await;
        assert_eq!(done.status, 200, "{}", done.body);
    }
    let page = here
        .ask(
            "GET",
            "/app/portfolio",
            &[("cookie", here.session.as_str())],
        )
        .await;
    assert_eq!(page.body["accounts"][0]["cash"], "2345.60");
    assert_eq!(page.body["holdings"][0]["average"], "80.00");
    assert_eq!(page.body["holdings"][0]["cost_chf"], "4000.00");
    assert_eq!(page.body["entries"][0]["kind"], "opening_cash");
    assert_eq!(page.body["entries"][1]["kind"], "opening_holding");
    assert_eq!(page.body["entries"][1]["money"]["trade"]["cost"], "4000.00");
    here.db.remove().await;
}
