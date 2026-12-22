//! The portfolio over HTTP (epic 5, story 1): members read and change it on `/app` with their
//! session; a request sent twice with one command key is recorded once; no key reaches it, under
//! `/app` or under `/api/v1`.

mod common;

use common::{HOME, Here};
use serde_json::{Value, json};
use steadyinvest_services::AccessLevel;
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
