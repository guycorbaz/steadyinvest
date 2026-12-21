//! Candidates over HTTP (epic 7, story 4): a key proposes on `/api/v1`, members read the proposals
//! and decide on `/app`; no key decides, and nothing reaches the data provider.

mod common;

use common::{HOME, Here};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use steadyinvest_services::AccessLevel;
use uuid::Uuid;

const PROPOSE: &str = "/api/v1/proposals/candidates";

/// A data provider that answers nothing and counts every connection.
async fn counting_provider() -> (String, Arc<AtomicUsize>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(AtomicUsize::new(0));
    let count = seen.clone();
    tokio::spawn(async move {
        while let Ok((connection, _)) = listener.accept().await {
            count.fetch_add(1, Ordering::SeqCst);
            drop(connection);
        }
    });
    (address, seen)
}

fn candidate(symbol: &str) -> Value {
    json!({
        "symbol": symbol,
        "company_name": "<b>Roche</b> Holding AG",
        "text": "<script>alert(1)</script>\n**bold** [x](javascript:alert(1))",
        "links": ["https://www.roche.com/", "http://example.org/report"],
    })
}

/// E07-REQ-44 to 48, 51, 56, 57, 59 to 63, INV-13 — the whole path over HTTP.
#[tokio::test]
async fn a_key_proposes_and_members_decide_over_http() {
    let (eodhd, seen) = counting_provider().await;
    let here = Here::with_eodhd(&eodhd).await;
    let (_, dora, _) = here.member("Dora", AccessLevel::Studies).await;
    let (_, cleo, cleo_key) = here.member("Cleo", AccessLevel::ReadOnly).await;
    let key = here.bearer();
    let origin = ("origin", HOME);

    let proposed = here
        .send(
            "POST",
            PROPOSE,
            &[("authorization", &key)],
            &candidate("rog.sw"),
        )
        .await;
    assert_eq!(proposed.status.as_u16(), 200, "{}", proposed.body);
    assert_eq!(proposed.headers["cache-control"], "no-store");
    let id = proposed.body["id"].as_str().unwrap().to_string();

    // E07-REQ-45 — a figure beside it is refused, and stores nothing.
    let mut with_price = candidate("NOVN.SW");
    with_price["price"] = json!(120.5);
    let refused = here
        .send("POST", PROPOSE, &[("authorization", &key)], &with_price)
        .await;
    assert_eq!(refused.refusal(), (400, "invalid_request"));
    assert_eq!(refused.body["params"], json!({ "input": "price" }));
    let not_json = here.ask("POST", PROPOSE, &[("authorization", &key)]).await;
    assert_eq!(not_json.refusal(), (400, "invalid_request"));
    // E07-REQ-12 — the key of a read-only member; E07-REQ-14 — a session is no key.
    let read_only = format!("Bearer {cleo_key}");
    let refused = here
        .send(
            "POST",
            PROPOSE,
            &[("authorization", &read_only)],
            &candidate("ABBN.SW"),
        )
        .await;
    assert_eq!(refused.refusal(), (403, "not_allowed"));
    let refused = here
        .send(
            "POST",
            PROPOSE,
            &[("cookie", &here.session)],
            &candidate("ABBN.SW"),
        )
        .await;
    assert_eq!(refused.refusal(), (401, "not_signed_in"));

    // E07-REQ-51 to 53 — every member reads every proposal, the agent's text as it was written;
    // a read-only member may not decide.
    let page = here
        .ask("GET", "/app/proposals", &[("cookie", &cleo)])
        .await;
    assert_eq!(page.status.as_u16(), 200);
    assert_eq!(page.body["may_decide"], false);
    let listed = page.body["proposals"].as_array().unwrap();
    assert_eq!(listed.len(), 1, "{listed:?}");
    let one = &listed[0];
    assert_eq!(one["symbol"], "ROG.SW");
    assert_eq!(one["text"], candidate("x")["text"]);
    assert_eq!(one["company_name"], "<b>Roche</b> Holding AG");
    assert_eq!(
        one["key"],
        json!({ "name": "Claude laptop", "revoked": false })
    );
    assert_eq!(one["decision"], Value::Null);
    assert_eq!(one["listed"], false);

    // E07-REQ-63
    for decision in ["acceptance", "rejection"] {
        let path = format!("/app/proposals/{id}/{decision}");
        let got = here
            .send("POST", &path, &[("cookie", &cleo), origin], &json!({}))
            .await;
        assert_eq!(got.refusal(), (403, "not_allowed"), "{decision}");
    }
    // INV-13 — no key accepts or rejects, under any address.
    for path in [
        format!("/api/v1/proposals/{id}/acceptance"),
        format!("/api/v1/proposals/{id}/rejection"),
        format!("/api/v1/proposals/{id}"),
    ] {
        let got = here
            .send("POST", &path, &[("authorization", &key)], &json!({}))
            .await;
        assert_eq!(got.refusal(), (404, "not_found"), "{path}");
    }
    let got = here
        .send(
            "POST",
            &format!("/app/proposals/{id}/acceptance"),
            &[("authorization", &key), origin],
            &json!({}),
        )
        .await;
    assert_eq!(got.refusal(), (401, "not_signed_in"));

    // E07-REQ-56, 57, 59 — a studies member accepts: the symbol is on the watchlist, alone.
    let accepted = here
        .send(
            "POST",
            &format!("/app/proposals/{id}/acceptance"),
            &[("cookie", &dora), origin],
            &json!({}),
        )
        .await;
    assert_eq!(accepted.status.as_u16(), 200, "{}", accepted.body);
    assert_eq!(
        accepted.body,
        json!({ "symbol": "ROG.SW", "listed_before": false })
    );
    let watchlist = here
        .ask("GET", "/app/watchlist", &[("cookie", &dora)])
        .await;
    let line = &watchlist.body["securities"][0];
    assert_eq!(line["symbol"], "ROG.SW");
    assert_eq!(line["followed_by"], "Dora");
    assert_eq!(line["company"], Value::Null);
    assert_eq!(line["study"], Value::Null);
    let studies = here.ask("GET", "/app/studies", &[("cookie", &dora)]).await;
    assert_eq!(studies.body["studies"], json!([]));

    // E07-REQ-62 — the second decision names the first author.
    let again = here
        .send(
            "POST",
            &format!("/app/proposals/{id}/rejection"),
            &[("cookie", &here.session), origin],
            &json!({}),
        )
        .await;
    assert_eq!(again.refusal(), (409, "already_decided"));
    assert_eq!(
        again.body["params"],
        json!({ "name": "Dora", "decision": "accepted" })
    );
    let unknown = here
        .send(
            "POST",
            &format!("/app/proposals/{}/rejection", Uuid::now_v7()),
            &[("cookie", &dora), origin],
            &json!({}),
        )
        .await;
    assert_eq!(unknown.refusal(), (404, "unknown_proposal"));

    // E07-REQ-61, 64
    let page = here
        .ask("GET", "/app/proposals", &[("cookie", &cleo)])
        .await;
    let decision = &page.body["proposals"][0]["decision"];
    assert_eq!(decision["kind"], "accepted");
    assert_eq!(decision["by"], "Dora");
    assert_eq!(page.body["proposals"][0]["listed"], true);
    let mine = here
        .ask("GET", "/api/v1/proposals", &[("authorization", &key)])
        .await;
    let line = &mine.body["proposals"][0];
    assert_eq!(
        (&line["state"], &line["decided_by"]),
        (&json!("accepted"), &json!("Dora"))
    );
    assert_eq!(line["decided_at"], decision["at"]);
    let others = here
        .ask("GET", "/api/v1/proposals", &[("authorization", &read_only)])
        .await;
    assert_eq!(others.body["proposals"], json!([]), "only its own");

    assert_eq!(
        seen.load(Ordering::SeqCst),
        0,
        "E07-REQ-48: no request to EODHD"
    );
    // One line for each request of the key; the proposal wrote its own, and only it.
    let (known, _) = here.log().await;
    assert_eq!(
        known,
        [
            "list_my_proposals 200 -",
            "- 404 not_found",
            "- 404 not_found",
            "- 404 not_found",
            "propose_candidate 400 invalid_request",
            "propose_candidate 400 invalid_request",
            "propose_candidate 200 -",
        ]
    );
    here.db.remove().await;
}
