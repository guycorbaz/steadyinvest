//! What agents reach over HTTP (epic 7, story 1): the key, the origin, the pace and the log.

mod common;

use axum::http::StatusCode;
use common::{HOME, Here, WHO};
use jiff::SignedDuration;
use serde_json::json;
use steadyinvest_services::AccessLevel;

/// E07-REQ-07, 17, 18 and 20 — the owner's check: the key says who it is, is revoked, and fails.
#[tokio::test]
async fn a_key_says_who_it_is_until_it_is_revoked() {
    let here = Here::new().await;
    let me = here.who().await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(
        me.body,
        json!({ "key": "Claude laptop", "member": "Ben", "access_level": "studies",
            "functions": ["who_am_i", "list_studies", "read_study", "read_notes",
                "read_method_rules", "propose_candidate", "propose_judgment",
                "list_my_proposals"] })
    );
    assert_eq!(me.headers["cache-control"], "no-store");
    here.services
        .set_access_level(&here.anna, here.ben, AccessLevel::ReadOnly)
        .await
        .unwrap();
    let me = here.who().await;
    assert_eq!(me.body["access_level"], "read_only");
    // E07-REQ-12 — a read-only member's key proposes nothing.
    assert!(
        !me.body["functions"]
            .to_string()
            .contains("propose_candidate")
    );
    assert!(
        !me.body["functions"]
            .to_string()
            .contains("propose_judgment")
    );

    let revoke = format!("/app/agent-keys/{}/revocation", here.key_id);
    let signed = [("cookie", here.session.as_str()), ("origin", HOME)];
    let done = here.ask("POST", &revoke, &signed).await;
    assert_eq!(done.status, StatusCode::NO_CONTENT);
    assert_eq!(here.who().await.refusal(), (401, "key_revoked"));
    let unknown = format!("Bearer {}0", &here.key[..here.key.len() - 1]);
    let unknown = if unknown == here.bearer() {
        format!("Bearer {}1", &here.key[..here.key.len() - 1])
    } else {
        unknown
    };
    let got = here.ask("GET", WHO, &[("authorization", &unknown)]).await;
    assert_eq!(got.refusal(), (401, "not_signed_in"));

    let (known, others) = here.log().await;
    assert_eq!(
        known,
        [
            "who_am_i 401 key_revoked",
            "who_am_i 200 -",
            "who_am_i 200 -"
        ]
    );
    assert_eq!(others, ["who_am_i 401 not_signed_in"]);
    // The page: the same lines, the last use, and no value.
    let page = here.ask("GET", "/app/agent-keys", &signed).await.body;
    let key = &page["keys"][0];
    assert_eq!(key["last_used_at"], "2027-03-14T08:00:00Z");
    assert_eq!(key["revoked"]["by"], "Anna");
    assert_eq!(key["requests"][0]["refusal"], "key_revoked");
    assert_eq!(page["unknown_requests"][0]["status"], 401);
    assert!(!page.to_string().contains(&here.key[46..]));
    here.db.remove().await;
}

/// E07-REQ-08, 14 — no address of an agent answers without a key, a session or not, unknown ones
/// included; none of them gives the page of the web application.
#[tokio::test]
async fn nothing_answers_an_agent_without_its_key() {
    let here = Here::new().await;
    let addresses = [
        ("GET", WHO),
        ("DELETE", WHO),
        ("GET", "/api/v1"),
        ("GET", "/api/v1/"),
        ("GET", "/api/v1/studies"),
        ("GET", "/api/v1/nothing"),
        ("POST", "/api/v1/members/1/close"),
        ("GET", "/mcp"),
        ("POST", "/mcp"),
        ("POST", "/mcp/"),
        ("DELETE", "/mcp/session"),
        ("OPTIONS", "/mcp"),
    ];
    let bare = here.key.clone();
    let basic = format!("Basic {}", here.key);
    let token = here.session.split_once('=').unwrap().1;
    let as_key = format!("Bearer {token}");
    let as_cookie = format!("steadyinvest_session={}", here.key);
    for (method, path) in addresses {
        for headers in [
            &[][..],
            &[("cookie", here.session.as_str())],
            &[("authorization", bare.as_str())],
            &[("authorization", basic.as_str())],
            &[("authorization", as_key.as_str())],
            &[("cookie", as_cookie.as_str())],
        ] {
            let got = here.ask(method, path, headers).await;
            assert_eq!(got.refusal(), (401, "not_signed_in"), "{method} {path}");
        }
        *here.clock.0.lock().unwrap() += SignedDuration::from_mins(1);
    }
    let (known, others) = here.log().await;
    assert!(known.is_empty());
    assert_eq!(others.len(), 50, "each one was recorded, the page shows 50");

    // With a key, an unknown address is one, and its line names no function. `/mcp` itself is the
    // MCP server (story 3).
    let bearer = here.bearer();
    let unknown = addresses[1..]
        .iter()
        .filter(|(_, p)| *p != "/api/v1/studies" && *p != "/mcp");
    for (method, path) in unknown {
        let got = here.ask(method, path, &[("authorization", &bearer)]).await;
        let status = if *path == WHO { 405 } else { 404 };
        assert_eq!(got.refusal(), (status, "not_found"), "{method} {path}");
    }
    let (known, _) = here.log().await;
    assert_eq!(known.len(), addresses.len() - 5);
    assert_eq!(known.last().unwrap(), "who_am_i 405 not_found");
    assert!(known.iter().rev().skip(1).all(|l| l == "- 404 not_found"));
    here.db.remove().await;
}

/// The other ways to write an address: `HEAD` passes the same gate, and an address that is almost
/// the right one reaches no function, with a key or not.
#[tokio::test]
async fn no_other_writing_of_an_address_passes_the_gate() {
    let here = Here::new().await;
    let bearer = here.bearer();
    let key = [("authorization", bearer.as_str())];
    assert_eq!(here.ask("HEAD", WHO, &[]).await.status.as_u16(), 401);
    assert_eq!(here.ask("HEAD", WHO, &key).await.status, StatusCode::OK);
    assert_eq!(here.log().await.0, ["who_am_i 200 -"]);
    let page = here.ask("GET", "/", &[]).await.body;
    for path in [
        "//api/v1/who-am-i",
        "/API/v1/who-am-i",
        "/%61pi/v1/who-am-i",
        "/x/../api/v1/who-am-i",
    ] {
        for headers in [&[][..], &key] {
            // The page of the web application, which holds nothing.
            assert_eq!(here.ask("GET", path, headers).await.body, page, "{path}");
            let sent = here.ask("POST", path, headers).await;
            assert!(!sent.status.is_success(), "{path}");
        }
    }
    let got = here.ask("GET", "/api/v1//who-am-i", &key).await;
    assert_eq!(got.refusal(), (404, "not_found"));
    here.db.remove().await;
}

/// Anyone can send requests without a key: 60 a minute in total leave a line, then one says that
/// they were too many. The keys keep their own pace.
#[tokio::test]
async fn requests_without_a_key_cost_a_bounded_number_of_writes() {
    let here = Here::new().await;
    let wrong = format!("Bearer {}{}", &here.key[..46], "0".repeat(64));
    for i in 0..100 {
        let headers = [
            ("authorization", &*wrong),
            ("origin", "http://evil.example"),
        ];
        let got = here.ask("GET", WHO, &headers[..i % 3]).await;
        let expected = match (i, i % 3) {
            (60.., _) => (429, "too_many_requests"),
            (_, 2) => (403, "other_address"),
            _ => (401, "not_signed_in"),
        };
        assert_eq!(got.refusal(), expected, "{i}");
    }
    let (_, others) = here.log().await;
    assert_eq!(others[0], "who_am_i 429 too_many_requests");
    assert_eq!(others[1], "who_am_i 403 other_address");
    let store = here.db.shared_store().await;
    let lines = store
        .run_as_application("SELECT FROM agent_requests")
        .await
        .unwrap();
    assert_eq!(lines, 61);
    assert_eq!(here.who().await.status, StatusCode::OK);
    *here.clock.0.lock().unwrap() += SignedDuration::from_mins(1);
    let got = here.ask("GET", WHO, &[]).await;
    assert_eq!(got.refusal(), (401, "not_signed_in"));
    here.db.remove().await;
}

/// E07-REQ-15 — the public address is compared, not the one that a proxy gives.
#[tokio::test]
async fn a_page_of_another_site_reaches_no_agent_address() {
    let here = Here::new().await;
    let bearer = here.bearer();
    for origin in [
        "http://evil.example",
        "null",
        "",
        "https://invest.home.arpa",
        "http://invest.home.arpa:8080",
    ] {
        for (method, path) in [("GET", WHO), ("POST", "/mcp")] {
            let headers = [
                ("authorization", &*bearer),
                ("origin", origin),
                ("host", "evil.example"),
                ("x-forwarded-host", "evil.example"),
            ];
            let got = here.ask(method, path, &headers).await;
            assert_eq!(got.refusal(), (403, "other_address"), "{origin} {path}");
            assert_eq!(got.body["params"]["address"], HOME);
            assert!(!got.headers.contains_key("access-control-allow-origin"));
        }
    }
    assert_eq!(here.log().await.0.len(), 10, "with the key, as it is known");
    // From the application's own address, behind a proxy that forwards to another host.
    let own = [
        ("authorization", &*bearer),
        ("origin", HOME),
        ("host", "server:8080"),
    ];
    assert_eq!(here.ask("GET", WHO, &own).await.status, StatusCode::OK);
    let twice = [
        ("authorization", &*bearer),
        ("origin", HOME),
        ("origin", "http://evil.example"),
    ];
    let got = here.ask("GET", WHO, &twice).await;
    assert_eq!(got.refusal(), (403, "other_address"));
    here.db.remove().await;
}

/// E07-REQ-16 — by key, whatever the network address: behind a proxy they all share one.
#[tokio::test]
async fn the_pace_holds_by_key_behind_a_proxy() {
    let here = Here::new().await;
    let bearer = here.bearer();
    for i in 0..60 {
        let from = format!("10.0.0.{i}");
        let headers = [("authorization", &*bearer), ("x-forwarded-for", &*from)];
        assert_eq!(here.ask("GET", WHO, &headers).await.status, StatusCode::OK);
    }
    let got = here.who().await;
    assert_eq!(got.refusal(), (429, "too_many_requests"));
    assert_eq!(got.body["params"]["seconds"], 60);
    assert_eq!(got.headers["retry-after"], "60");
    let other = here
        .services
        .create_agent_key(&here.anna, "Script", here.ben)
        .await
        .unwrap();
    let headers = [("authorization", &*format!("Bearer {}", other.value))];
    assert_eq!(here.ask("GET", WHO, &headers).await.status, StatusCode::OK);
    *here.clock.0.lock().unwrap() += SignedDuration::from_mins(1);
    assert_eq!(here.who().await.status, StatusCode::OK);
    let (known, _) = here.log().await;
    assert_eq!(
        known[..2],
        ["who_am_i 200 -", "who_am_i 429 too_many_requests"]
    );
    here.db.remove().await;
}

/// E07-REQ-17 — an agent that hangs up leaves its line, and a request that cannot be recorded gets
/// no answer.
#[tokio::test]
async fn no_request_escapes_the_log() {
    let here = Here::new().await;
    let mut held = here.db.hold_table("agent_requests").await;
    {
        let mut asking = Box::pin(here.who());
        loop {
            tokio::select! {
                _ = &mut asking => panic!("the log is held"),
                waiting = held.waited_for() => if waiting { break },
            }
        }
        // Dropped here, as when the agent hangs up.
    }
    held.release().await;
    while here.log().await.0.is_empty() {
        tokio::task::yield_now().await;
    }
    assert_eq!(here.log().await.0, ["who_am_i 200 -"]);

    let role = format!("{}_app", here.db.access.database);
    here.db
        .run_as_owner(&format!("REVOKE INSERT ON agent_requests FROM {role}"))
        .await;
    assert_eq!(here.who().await.refusal(), (500, "internal"));
    here.db.remove().await;
}
