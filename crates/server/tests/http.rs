//! The server over HTTP: cookies, origins, codes and files.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use serde_json::{Value, json};
use std::sync::Arc;
use steadyinvest_server::app;
use steadyinvest_server::settings::PublicAddress;
use steadyinvest_services::{Services, SystemClock};
use steadyinvest_store::testing::TestDatabase;
use tower::ServiceExt;

const HOME: &str = "http://localhost:8080";
const PASSWORD: &str = "correct horse battery";

struct Installation {
    db: TestDatabase,
    app: Router,
    address: &'static str,
    code: String,
}

struct Got {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

impl Got {
    fn cookie(&self) -> &str {
        self.headers["set-cookie"].to_str().unwrap()
    }

    fn session(&self) -> String {
        self.cookie().split(';').next().unwrap().to_string()
    }
}

impl Installation {
    async fn at(address: &'static str) -> Self {
        let db = TestDatabase::create().await;
        let services = Services::new(
            db.store().await,
            Arc::new(SystemClock),
            db.private_folder.clone(),
            "http://127.0.0.1:9",
        )
        .unwrap()
        .with_backups(db.backups());
        let code = services.setup_code().await.unwrap().unwrap().shown();
        let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/web");
        let app = app(services, PublicAddress::parse(address).unwrap(), &web);
        Self {
            db,
            app,
            address,
            code,
        }
    }

    async fn ask(&self, request: Request<Body>) -> Got {
        let answer = self.app.clone().oneshot(request).await.unwrap();
        let (parts, body) = answer.into_parts();
        let bytes = to_bytes(body, 1 << 20).await.unwrap();
        let body = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
        Got {
            status: parts.status,
            headers: parts.headers,
            body,
        }
    }

    async fn get(&self, path: &str, cookie: &str) -> Got {
        let request = Request::get(path).header("cookie", cookie);
        self.ask(request.body(Body::empty()).unwrap()).await
    }

    async fn send(&self, method: &str, path: &str, cookie: &str, body: Value) -> Got {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("origin", self.address)
            .header("cookie", cookie)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        self.ask(request).await
    }

    async fn set_up(&self) -> Got {
        let body =
            json!({ "code": self.code, "name": "Anna", "password": PASSWORD, "language": "en" });
        self.send("POST", "/app/setup", "", body).await
    }
}

/// E02-REQ-06, 07, 10 and 12, as a browser does them.
#[tokio::test]
async fn from_the_first_page_to_signing_out() {
    let here = Installation::at(HOME).await;
    let first = here.get("/app/state", "").await;
    assert_eq!(first.body["needs_setup"], true);
    assert_eq!(first.body["member"], Value::Null);
    assert_eq!(first.headers["cache-control"], "no-store");

    let made = here.set_up().await;
    assert_eq!(made.status, StatusCode::OK);
    assert!(made.cookie().contains("; HttpOnly; SameSite=Lax"));
    assert!(!made.cookie().contains("Secure"), "plain HTTP");
    let cookie = made.session();

    let french = json!({ "language": "fr" });
    let changed = here.send("PUT", "/app/language", &cookie, french).await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT);
    let format = json!({ "number_format": "space" });
    let changed = here
        .send("PUT", "/app/number-format", &cookie, format)
        .await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT);
    let unknown = json!({ "number_format": "dots" });
    let refused = here
        .send("PUT", "/app/number-format", &cookie, unknown)
        .await;
    assert_eq!(refused.body["code"], "invalid_request");
    // E03-REQ-147 — the axes of the growth chart, saved for the member.
    let axes = json!({ "chart_axes": "separate" });
    let changed = here.send("PUT", "/app/chart-axes", &cookie, axes).await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT);
    let unknown = json!({ "chart_axes": "three" });
    let refused = here.send("PUT", "/app/chart-axes", &cookie, unknown).await;
    assert_eq!(refused.body["code"], "invalid_request");
    let state = here.get("/app/state", &format!("other=1; {cookie}")).await;
    assert_eq!(state.body["needs_setup"], false);
    assert_eq!(
        state.body["member"],
        json!({ "name": "Anna", "access_level": "administrator", "language": "fr",
            "must_change_password": false, "number_format": "space", "chart_axes": "separate" })
    );

    let out = here.send("POST", "/app/sign-out", &cookie, json!({})).await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    assert!(out.cookie().contains("Max-Age=0"));
    let after = here.get("/app/state", &cookie).await;
    assert_eq!(after.body["member"], Value::Null);
    let refused = here
        .send("PUT", "/app/language", &cookie, json!({ "language": "en" }))
        .await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    assert_eq!(refused.body["code"], "not_signed_in");
    here.db.remove().await;
}

/// E02-REQ-07 — behind a proxy that adds HTTPS.
#[tokio::test]
async fn the_cookie_is_secure_only_for_https() {
    let here = Installation::at("https://invest.example").await;
    let made = here.set_up().await;
    assert_eq!(made.status, StatusCode::OK);
    assert!(made.cookie().ends_with("; Secure"), "{}", made.cookie());
    here.db.remove().await;
}

/// E02-REQ-08 — the two answers are the same, byte for byte.
#[tokio::test]
async fn an_unknown_name_and_a_wrong_password_get_one_answer() {
    let here = Installation::at(HOME).await;
    here.set_up().await;
    let mut answers = Vec::new();
    for (name, password) in [("Anna", "wrong"), ("Nobody", "wrong")] {
        let body = json!({ "name": name, "password": password });
        let got = here.send("POST", "/app/sign-in", "", body).await;
        assert!(!got.headers.contains_key("set-cookie"));
        answers.push((got.status, got.body));
    }
    assert_eq!(answers[0], answers[1]);
    assert_eq!(answers[0].1["code"], "wrong_sign_in");
    here.db.remove().await;
}

/// E02-REQ-11
#[tokio::test]
async fn a_change_from_another_site_is_refused() {
    let here = Installation::at(HOME).await;
    let cookie = here.set_up().await.session();
    for origin in [
        None,
        Some("null"),
        Some("http://evil.example"),
        Some("https://localhost:8080"),
        Some("http://localhost:80801"),
    ] {
        let mut request = Request::post("/app/sign-out").header("cookie", &cookie);
        if let Some(origin) = origin {
            request = request.header("origin", origin);
        }
        let got = here.ask(request.body(Body::empty()).unwrap()).await;
        assert_eq!(got.status, StatusCode::FORBIDDEN, "{origin:?}");
        assert_eq!(got.body["code"], "other_address");
        assert_eq!(got.body["params"]["address"], HOME);
    }
    let state = here.get("/app/state", &cookie).await;
    assert_eq!(state.body["member"]["name"], "Anna", "still signed in");
    here.db.remove().await;
}

#[tokio::test]
async fn bad_requests_get_a_code_and_no_technical_text() {
    let here = Installation::at(HOME).await;
    let cases = [
        (
            "POST",
            "/app/setup",
            json!({ "code": 1 }),
            400,
            "invalid_request",
        ),
        ("POST", "/app/sign-in", json!([]), 400, "invalid_request"),
        ("POST", "/app/nothing", json!({}), 404, "not_found"),
        ("DELETE", "/app/state", json!({}), 405, "not_found"),
    ];
    for (method, path, body, status, code) in cases {
        let got = here.send(method, path, "", body).await;
        assert_eq!(got.status.as_u16(), status, "{method} {path}");
        assert_eq!(got.body, json!({ "code": code, "params": {} }));
    }
    here.db.remove().await;
}

/// E02-REQ-14
#[tokio::test]
async fn health_gives_the_version_and_the_state_of_the_database() {
    let here = Installation::at(HOME).await;
    let version = env!("CARGO_PKG_VERSION");
    let well = here.get("/health", "").await;
    assert_eq!(well.status, StatusCode::OK);
    assert_eq!(well.body, json!({ "version": version, "database": "ok" }));

    let app = here.app.clone();
    here.db.remove().await;
    let request = Request::get("/health").body(Body::empty()).unwrap();
    let ill = app.oneshot(request).await.unwrap();
    assert_eq!(ill.status(), StatusCode::SERVICE_UNAVAILABLE);
    let body = to_bytes(ill.into_body(), 1000).await.unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&body).unwrap(),
        json!({ "version": version, "database": "unreachable" })
    );
}

#[tokio::test]
async fn the_application_is_served_at_every_other_address() {
    let here = Installation::at(HOME).await;
    for path in ["/", "/settings/language"] {
        let page = here.get(path, "").await;
        assert_eq!(page.status, StatusCode::OK, "{path}");
        assert_eq!(page.headers["cache-control"], "no-cache");
        assert_eq!(page.headers["x-frame-options"], "DENY");
        assert!(page.body.as_str().unwrap().contains("test page"));
    }
    let script = here.get("/_app/immutable/a.js", "").await;
    assert!(
        script.headers["cache-control"]
            .to_str()
            .unwrap()
            .contains("immutable")
    );
    let missing = here.get("/_app/immutable/b.js", "").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.headers["cache-control"], "no-cache");
    here.db.remove().await;
}

/// Every command, with the lowest level that may call it. None: before signing in.
fn commands(member: &str) -> Vec<(&'static str, String, Value, Option<&'static str>)> {
    let admin = Some("administrator");
    let studies = Some("studies");
    let ticker = json!({ "ticker": "NESN.SW" });
    let one = |rest: &str| format!("/app/members/{member}/{rest}");
    let app = |path: &str| format!("/app/{path}");
    // No study has this identifier: a level that may ask learns that, the others are refused.
    let study = |rest: &str| format!("/app/studies/{member}{rest}");
    let mail = json!({ "host": "mail", "port": 25, "encryption": "none", "user": "",
        "sender": "a@example.org" });
    let entry = json!({ "kind": "deposit", "date": "2027-03-01", "amount": "10" });
    vec![
        ("GET", app("state"), json!({}), None),
        ("POST", app("setup"), json!({}), None),
        ("POST", app("sign-in"), json!({}), None),
        ("POST", app("sign-out"), json!({}), None),
        (
            "PUT",
            app("language"),
            json!({ "language": "fr" }),
            Some("read_only"),
        ),
        (
            "PUT",
            app("password"),
            json!({ "password": "x" }),
            Some("read_only"),
        ),
        ("GET", app("members"), json!({}), admin),
        (
            "POST",
            app("members"),
            json!({ "name": "Eve", "access_level": "studies" }),
            admin,
        ),
        (
            "PUT",
            one("access-level"),
            json!({ "access_level": "administrator" }),
            admin,
        ),
        ("POST", one("password"), json!({}), admin),
        ("POST", one("close"), json!({}), admin),
        ("GET", app("agent-keys"), json!({}), admin),
        (
            "POST",
            app("agent-keys"),
            json!({ "name": "Claude", "member": member }),
            admin,
        ),
        (
            "POST",
            format!("/app/agent-keys/{member}/revocation"),
            json!({}),
            admin,
        ),
        ("GET", app("proposals"), json!({}), Some("read_only")),
        // No proposal has this identifier: a level that may decide learns that.
        (
            "POST",
            format!("/app/proposals/{member}/acceptance"),
            json!({}),
            studies,
        ),
        (
            "POST",
            format!("/app/proposals/{member}/rejection"),
            json!({}),
            studies,
        ),
        // E05-REQ-23, 24 — every member reads the portfolio; the studies level changes it; no key
        // reaches either. No bank account or entry has this identifier.
        ("GET", app("portfolio"), json!({}), Some("read_only")),
        (
            "POST",
            app("portfolio/bank-accounts"),
            json!({ "key": member, "name": "UBS CHF", "currency": "CHF" }),
            studies,
        ),
        (
            "POST",
            format!("/app/portfolio/bank-accounts/{member}/names"),
            json!({ "key": member, "name": "UBS club" }),
            studies,
        ),
        (
            "POST",
            app("portfolio/entries"),
            json!({ "key": member, "entry": entry.clone() }),
            studies,
        ),
        (
            "POST",
            format!("/app/portfolio/entries/{member}/correction"),
            json!({ "key": member, "reason": "typing error", "entry": entry }),
            studies,
        ),
        (
            "POST",
            format!("/app/portfolio/entries/{member}/cancellation"),
            json!({ "key": member, "reason": "typing error" }),
            studies,
        ),
        // Epic 5, story 2 — what the trade form shows, for the level that records trades.
        (
            "POST",
            app("portfolio/trade-preview"),
            json!({ "kind": "buy", "date": "2027-03-01", "amount": "" }),
            studies,
        ),
        // Epic 5, story 6 — a trailing stop, set, previewed and removed by the studies level.
        (
            "POST",
            app("portfolio/stops"),
            json!({ "key": member, "security": "NESN.SW", "percentage": "15" }),
            studies,
        ),
        (
            "POST",
            app("portfolio/stops/removal"),
            json!({ "key": member, "security": "NESN.SW" }),
            studies,
        ),
        (
            "POST",
            app("portfolio/stops/preview"),
            json!({ "security": "NESN.SW", "percentage": "15" }),
            studies,
        ),
        ("GET", app("mail"), json!({}), admin),
        ("PUT", app("mail"), mail, admin),
        (
            "POST",
            app("mail/test"),
            json!({ "to": "a@example.org" }),
            admin,
        ),
        ("GET", app("log"), json!({}), admin),
        ("GET", app("backups"), json!({}), admin),
        ("POST", app("backups"), json!({}), admin),
        (
            "GET",
            app("backups/steadyinvest-20270314-020000-nightly.backup"),
            json!({}),
            admin,
        ),
        ("GET", app("provider"), json!({}), admin),
        ("PUT", app("provider"), json!({ "key": "Key123" }), admin),
        ("GET", app("provider/runs"), json!({}), admin),
        ("POST", app("provider/runs"), json!({}), admin),
        (
            "PUT",
            app("provider/budget"),
            json!({ "daily_calls": 5 }),
            admin,
        ),
        ("PUT", app("provider/pause"), json!({ "seconds": 5 }), admin),
        (
            "PUT",
            app("provider/statements"),
            json!({ "daily": true }),
            admin,
        ),
        ("GET", app("provider/schedule"), json!({}), admin),
        (
            "PUT",
            app("provider/schedule"),
            json!({ "time": "06:00", "zone": "Europe/Zurich" }),
            admin,
        ),
        ("POST", app("securities/fetch"), ticker.clone(), studies),
        ("POST", app("securities/update"), ticker.clone(), studies),
        ("GET", app("watchlist"), json!({}), Some("read_only")),
        ("POST", app("watchlist"), ticker.clone(), studies),
        ("POST", app("watchlist/remove"), ticker.clone(), studies),
        (
            "POST",
            app("watchlist/update"),
            json!({ "tickers": ["NESN.SW"] }),
            admin,
        ),
        (
            "POST",
            app(&format!("splits/{member}/rejection")),
            json!({}),
            studies,
        ),
        (
            "GET",
            app(&format!("splits/{member}/confirmation")),
            json!({}),
            studies,
        ),
        (
            "POST",
            app(&format!("splits/{member}/confirmation")),
            json!({}),
            studies,
        ),
        (
            "PUT",
            app("number-format"),
            json!({ "number_format": "space" }),
            Some("read_only"),
        ),
        (
            "PUT",
            app("chart-axes"),
            json!({ "chart_axes": "separate" }),
            Some("read_only"),
        ),
        ("GET", app("studies"), json!({}), Some("read_only")),
        ("POST", app("studies"), ticker, studies),
        ("GET", study(""), json!({}), Some("read_only")),
        ("GET", study("/pdf"), json!({}), Some("read_only")),
        ("POST", study("/price"), json!({}), studies),
        (
            "PUT",
            study("/folds"),
            json!({ "section": 1, "folded": true }),
            Some("read_only"),
        ),
        ("POST", study("/lock"), json!({}), studies),
        ("GET", study("/lock"), json!({}), Some("read_only")),
        (
            "POST",
            study("/lock/activity"),
            json!({ "token": member }),
            studies,
        ),
        (
            "POST",
            study("/lock/end-for"),
            json!({ "session": member }),
            admin,
        ),
        (
            "POST",
            study("/lock/end"),
            json!({ "token": member }),
            studies,
        ),
        (
            "POST",
            study("/entries"),
            json!({ "token": member, "version": 1,
                "entry": { "kind": "rationale", "text": "x" } }),
            studies,
        ),
        (
            "POST",
            study("/undo"),
            json!({ "token": member, "version": 1 }),
            studies,
        ),
        (
            "POST",
            study("/preview"),
            json!({ "token": member, "version": 1,
                "entry": { "kind": "judgment", "field": "judged_avg_high_pe", "value": "20" } }),
            studies,
        ),
        (
            "POST",
            study("/validation"),
            json!({ "token": member, "version": 1 }),
            studies,
        ),
        (
            "POST",
            study("/rereading/confirmation"),
            json!({ "rereading": member }),
            studies,
        ),
        (
            "GET",
            study("/judgments/rationale"),
            json!({}),
            Some("read_only"),
        ),
        (
            "POST",
            study("/notes"),
            json!({ "text": "x", "concern": true }),
            studies,
        ),
        (
            "POST",
            study(&format!("/notes/{member}/withdrawal")),
            json!({}),
            studies,
        ),
        ("GET", study("/history"), json!({}), Some("read_only")),
        ("GET", study("/revisions/1"), json!({}), Some("read_only")),
        (
            "GET",
            study("/judgment-proposals"),
            json!({}),
            Some("read_only"),
        ),
        (
            "POST",
            study(&format!("/judgment-proposals/{member}/acceptance")),
            json!({ "token": member, "version": 1 }),
            studies,
        ),
        ("POST", study("/archive"), json!({}), studies),
        ("POST", study("/bring-back"), json!({}), studies),
        (
            "POST",
            study("/deletion"),
            json!({ "symbol": "NESN.SW", "reason": "x" }),
            studies,
        ),
    ]
}

/// E02-REQ-16 and 20 — over the full list of commands.
#[tokio::test]
async fn a_command_above_the_level_is_refused_and_changes_nothing() {
    let source = include_str!("../src/routes.rs");
    let (_, routes) = source.split_once("let commands = Router::new()").unwrap();
    let (routes, _) = routes.split_once(".fallback(").unwrap();
    let methods: usize = ["get(", "post(", "put(", "delete(", "patch("]
        .iter()
        .map(|method| routes.matches(method).count())
        .sum();
    assert_eq!(
        commands("").len(),
        methods,
        "a command is missing from this list"
    );

    let here = Installation::at(HOME).await;
    let admin = here.set_up().await.session();
    let mut ids = Vec::new();
    let mut sessions = Vec::new();
    for level in ["read_only", "studies"] {
        let body = json!({ "name": level, "access_level": level });
        let made = here.send("POST", "/app/members", &admin, body).await;
        let temporary = made.body["temporary_password"]
            .as_str()
            .unwrap()
            .to_string();
        let body = json!({ "name": level, "password": temporary });
        sessions.push(here.send("POST", "/app/sign-in", "", body).await.session());
    }
    let before = here.get("/app/members", &admin).await.body;
    for listed in before["members"].as_array().unwrap() {
        ids.push(listed["id"].as_str().unwrap().to_string());
    }

    for (changed, code) in [(false, "password_change_needed"), (true, "not_allowed")] {
        for session in &sessions {
            if changed {
                let body = json!({ "password": PASSWORD });
                let done = here.send("PUT", "/app/password", session, body).await;
                assert_eq!(done.status, StatusCode::NO_CONTENT);
            }
            for id in &ids {
                for (method, path, body, level) in commands(id) {
                    if level != Some("administrator") {
                        continue;
                    }
                    let got = here.send(method, &path, session, body).await;
                    assert_eq!(got.status, StatusCode::FORBIDDEN, "{method} {path}");
                    assert_eq!(got.body["code"], code, "{method} {path}");
                }
            }
        }
    }
    // The read-only member, whose password is now their own.
    for (method, path, body, level) in commands(&ids[0]) {
        if level == Some("studies") {
            let got = here.send(method, &path, &sessions[0], body).await;
            assert_eq!(got.status, StatusCode::FORBIDDEN, "{method} {path}");
            assert_eq!(got.body["code"], "not_allowed", "{method} {path}");
        }
    }
    // E04-REQ-74, 75, 78 — nor may they apply, decline or confirm (story 7).
    let fact = &ids[0];
    for entry in [
        json!({ "kind": "apply", "figure": "sales", "year": 2026, "fact": fact }),
        json!({ "kind": "decline", "figure": "sales", "year": 2026, "fact": fact }),
        json!({ "kind": "confirm", "field": "judged_avg_high_pe" }),
    ] {
        let path = format!("/app/studies/{}/entries", ids[0]);
        let body = json!({ "token": ids[0], "version": 1, "entry": entry });
        let got = here.send("POST", &path, &sessions[0], body).await;
        assert_eq!(got.status, StatusCode::FORBIDDEN, "{entry}");
        assert_eq!(got.body["code"], "not_allowed", "{entry}");
    }
    for (method, path, body, level) in commands(&ids[0]) {
        if level.is_some() {
            let got = here.send(method, &path, "", body).await;
            assert_eq!(got.body["code"], "not_signed_in", "{method} {path}");
        }
    }
    assert_eq!(here.get("/app/members", &admin).await.body, before);
    let mail = here.get("/app/mail", &admin).await;
    assert_eq!(
        mail.body,
        json!({ "settings": null, "password_set": false })
    );
    let provider = here.get("/app/provider", &admin).await;
    assert_eq!(provider.body, json!({ "key_saved": false }));
    let watchlist = here.get("/app/watchlist", &admin).await;
    assert_eq!(
        watchlist.body,
        json!({ "securities": [], "unknown_zone": null })
    );
    let studies = here.get("/app/studies", &admin).await;
    assert_eq!(studies.body, json!({ "studies": [] }));
    here.db.remove().await;
}

/// E07-REQ-11, 13, INV-13 — the key of an administrator opens no command of the web application, and
/// none of them exists under `/api/v1`: the list of studies there is the agents' own reading.
#[tokio::test]
async fn a_key_reaches_no_command_of_the_web_application() {
    let here = Installation::at(HOME).await;
    let admin = here.set_up().await.session();
    let id = here.get("/app/members", &admin).await.body["members"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let ask = async |key: &str, method: &str, path: &str, body: &Value| {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("origin", HOME)
            .header("authorization", format!("Bearer {key}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        here.ask(request).await
    };
    // A key for so many commands: none of them reaches the pace of one minute.
    for (i, some) in commands(&id).chunks(50).enumerate() {
        let body = json!({ "name": format!("Claude {i}"), "member": id });
        let made = here.send("POST", "/app/agent-keys", &admin, body).await;
        assert_eq!(made.status, StatusCode::OK);
        assert_eq!(made.headers["cache-control"], "no-store");
        let key = made.body["value"].as_str().unwrap();
        let state = ask(key, "GET", "/app/state", &json!({})).await;
        assert_eq!(state.body["member"], Value::Null);
        for (method, path, body, level) in some {
            if level.is_some() {
                let got = ask(key, method, path, body).await;
                assert_eq!(got.body["code"], "not_signed_in", "{method} {path}");
            }
            let outside = path.replacen("/app/", "/api/v1/", 1);
            let got = ask(key, method, &outside, body).await;
            let own = [("GET", "/api/v1/studies"), ("GET", "/api/v1/proposals")];
            if own.contains(&(*method, outside.as_str())) {
                // The reading functions of the agents (stories 2 and 4): their own answer, not the
                // page's; the proposals there are those of the key alone.
                assert!(got.body["how_to_read"].is_array(), "{}", got.body);
                continue;
            }
            assert_eq!(got.body["code"], "not_found", "{method} {outside}");
        }
    }
    let members = here.get("/app/members", &admin).await;
    assert_eq!(members.body["members"].as_array().unwrap().len(), 1);
    here.db.remove().await;
}

#[tokio::test]
async fn an_administrator_manages_accounts_and_mail_over_http() {
    let here = Installation::at(HOME).await;
    let admin = here.set_up().await.session();
    let body = json!({ "name": "Ben", "access_level": "studies" });
    let made = here
        .send("POST", "/app/members", &admin, body.clone())
        .await;
    assert_eq!(made.body["name"], "Ben");
    let again = here.send("POST", "/app/members", &admin, body).await;
    assert_eq!(
        (again.status, &again.body["code"]),
        (StatusCode::CONFLICT, &json!("name_taken"))
    );

    let list = here.get("/app/members", &admin).await.body;
    assert_eq!(list["members"][0]["you"], true);
    let ben = &list["members"][1];
    assert_eq!(
        (&ben["you"], &ben["closed"]),
        (&json!(false), &json!(false))
    );
    let one = |rest: &str| format!("/app/members/{}/{rest}", ben["id"].as_str().unwrap());
    let level = json!({ "access_level": "read_only" });
    let lowered = here.send("PUT", &one("access-level"), &admin, level).await;
    assert_eq!(lowered.status, StatusCode::NO_CONTENT);
    let closed = here.send("POST", &one("close"), &admin, json!({})).await;
    assert_eq!(closed.status, StatusCode::NO_CONTENT);
    let list = here.get("/app/members", &admin).await.body;
    assert_eq!(list["members"][1]["closed"], true);
    assert_eq!(list["members"][1]["access_level"], "read_only");
    let odd = here
        .send("POST", "/app/members/1/close", &admin, json!({}))
        .await;
    assert_eq!(odd.body["code"], "invalid_request");

    let mail = json!({ "host": "127.0.0.1", "port": 1, "encryption": "tls", "user": "",
        "sender": "club@example.org" });
    let saved = here.send("PUT", "/app/mail", &admin, mail.clone()).await;
    assert_eq!(saved.status, StatusCode::NO_CONTENT);
    let state = here.get("/app/mail", &admin).await.body;
    assert_eq!(state, json!({ "settings": mail, "password_set": false }));
    let mut with_password = mail.clone();
    with_password["user"] = json!("club");
    with_password["password"] = json!("smtp-s3cret");
    here.send("PUT", "/app/mail", &admin, with_password.clone())
        .await;
    let state = here.get("/app/mail", &admin).await.body;
    with_password.as_object_mut().unwrap().remove("password");
    assert_eq!(
        state,
        json!({ "settings": with_password, "password_set": true })
    );
    let to = json!({ "to": "anna@example.org" });
    let test = here.send("POST", "/app/mail/test", &admin, to).await;
    assert_eq!(test.body["code"], "mail_unreachable");
    assert!(!test.body["params"]["reason"].as_str().unwrap().is_empty());
    here.db.remove().await;
}

/// E03-REQ-117 — the PDF of a study comes as a download named after its symbol, in the reader's
/// language; an unknown study has none.
#[tokio::test]
async fn a_member_downloads_the_study_as_a_pdf() {
    let here = Installation::at(HOME).await;
    let admin = here.set_up().await.session();
    let body = json!({ "ticker": "HAND.SW", "empty": true, "currency": "CHF" });
    let created = here.send("POST", "/app/studies", &admin, body).await;
    let id = created.body["id"].as_str().unwrap().to_string();
    let request = Request::get(format!("/app/studies/{id}/pdf")).header("cookie", &admin);
    let answer = here
        .app
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(answer.headers()["content-type"], "application/pdf");
    assert_eq!(
        answer.headers()["content-disposition"],
        "attachment; filename=\"HAND.SW-study.pdf\""
    );
    let sent = to_bytes(answer.into_body(), 1 << 24).await.unwrap();
    assert!(sent.starts_with(b"%PDF-"));
    // An empty study: no verdict, the reason said in words.
    assert!(sent.windows(10).any(|w| w == b"Stock sele"));
    let unknown = format!("/app/studies/{}/pdf", uuid::Uuid::nil());
    let got = here.get(&unknown, &admin).await;
    assert_eq!(got.body["code"], "unknown_study");
    here.db.remove().await;
}

/// E02-REQ-30, 36 and 37
#[tokio::test]
async fn an_administrator_makes_and_downloads_a_backup() {
    let here = Installation::at(HOME).await;
    let admin = here.set_up().await.session();
    let none = here.get("/app/backups", &admin).await.body;
    assert_eq!(
        none,
        json!({ "last": null, "files": [], "folder_reason": null, "running": false })
    );
    // The answer comes at once; the page then follows the run until it ends.
    let started = here.send("POST", "/app/backups", &admin, json!({})).await;
    assert_eq!(started.status, StatusCode::ACCEPTED);
    let mut state = Value::Null;
    for _ in 0..3000 {
        state = here.get("/app/backups", &admin).await.body;
        if state["running"] == false {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(state["running"], false, "the backup ends within a minute");
    assert_eq!(state["last"]["at"], started.body["at"]);
    assert_eq!(state["last"]["reason"], Value::Null);
    assert_eq!(state["last"]["stopped"], false);
    let name = state["files"][0]["name"].as_str().unwrap().to_string();
    assert_eq!(state["files"][0]["kind"], "requested");
    // The file bears the second of the start.
    let moment = |v: &Value| v.as_str().unwrap().parse::<jiff::Timestamp>().unwrap();
    let second = moment(&started.body["at"]).as_second();
    assert_eq!(moment(&state["files"][0]["at"]).as_second(), second);

    let path = format!("/app/backups/{name}");
    let request = Request::get(&path).header("cookie", &admin);
    let answer = here
        .app
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let disposition = answer.headers()["content-disposition"]
        .to_str()
        .unwrap()
        .to_string();
    assert_eq!(disposition, format!("attachment; filename=\"{name}\""));
    assert_eq!(answer.headers()["cache-control"], "no-store");
    let sent = to_bytes(answer.into_body(), 1 << 24).await.unwrap();
    assert_eq!(sent, std::fs::read(here.db.folder.join(&name)).unwrap());

    std::fs::write(here.db.folder.join("private"), "x").unwrap();
    for other in ["private", "..%2Fprivate", "%2Fetc%2Fpasswd", "%FF"] {
        let got = here.get(&format!("/app/backups/{other}"), &admin).await;
        assert!(got.status.is_client_error(), "{other}");
    }
    here.db.remove().await;
}

/// E04-REQ-01, 11, 19 and 20 — the budget, "Update now" and the log over HTTP.
#[tokio::test]
async fn an_administrator_updates_by_hand_and_reads_the_log() {
    let here = Installation::at(HOME).await;
    let admin = here.set_up().await.session();
    let state = here.get("/app/provider/runs", &admin).await.body;
    assert_eq!(
        state,
        json!({ "budget": 10000, "run_pause": 5, "statements_daily": false, "securities": 0,
            "rates": [], "calls_today": 0, "limit_reached": false, "running": false, "runs": [],
            "open_splits": [] })
    );
    let budget = async |calls: Value| {
        let sent = json!({ "daily_calls": calls });
        here.send("PUT", "/app/provider/budget", &admin, sent).await
    };
    assert_eq!(budget(json!(500)).await.status, StatusCode::NO_CONTENT);
    let refused = budget(json!(0)).await;
    assert_eq!(
        refused.body,
        json!({ "code": "invalid_budget", "params": { "max": 1_000_000 } })
    );
    assert_eq!(budget(json!("x")).await.body["code"], "invalid_request");

    // E04-REQ-100 — the pause of a run, within its bounds.
    let pause = async |seconds: Value| {
        let sent = json!({ "seconds": seconds });
        here.send("PUT", "/app/provider/pause", &admin, sent).await
    };
    assert_eq!(pause(json!(7)).await.status, StatusCode::NO_CONTENT);
    for wrong in [json!(0), json!(61)] {
        assert_eq!(
            pause(wrong).await.body,
            json!({ "code": "invalid_run_pause", "params": { "min": 1, "max": 60 } })
        );
    }
    let state = here.get("/app/provider/runs", &admin).await.body;
    assert_eq!(state["run_pause"], 7);

    // E04-REQ-62 — the statements at every run, then once a week again.
    for daily in [true, false] {
        let sent = json!({ "daily": daily });
        let saved = here
            .send("PUT", "/app/provider/statements", &admin, sent)
            .await;
        assert_eq!(saved.status, StatusCode::NO_CONTENT);
        let state = here.get("/app/provider/runs", &admin).await.body;
        assert_eq!(state["statements_daily"], daily);
    }
    let wrong = json!({ "daily": "yes" });
    let refused = here
        .send("PUT", "/app/provider/statements", &admin, wrong)
        .await;
    assert_eq!(refused.body["code"], "invalid_request");

    // E04-REQ-34, 38 — off, with the suggestion; then the time, the zone and the next run.
    let schedule = here.get("/app/provider/schedule", &admin).await.body;
    assert_eq!(
        schedule,
        json!({ "time": null, "zone": "Europe/Zurich", "zone_known": true, "next": null,
            "suggested_time": "06:00", "suggested_zone": "Europe/Zurich" })
    );
    let save = async |sent: Value| {
        here.send("PUT", "/app/provider/schedule", &admin, sent)
            .await
    };
    let saved = save(json!({ "time": "06:00", "zone": "Europe/Zurich" })).await;
    assert_eq!(saved.status, StatusCode::NO_CONTENT);
    let schedule = here.get("/app/provider/schedule", &admin).await.body;
    assert_eq!(schedule["time"], "06:00");
    assert_eq!(schedule["next"]["time"], "06:00");
    assert!(schedule["next"]["day"].as_str().is_some());
    let refused = save(json!({ "time": "25:00", "zone": "Europe/Zurich" })).await;
    assert_eq!(refused.body["code"], "invalid_time");
    let refused = save(json!({ "time": "06:00", "zone": "Mars/Olympus" })).await;
    assert_eq!(refused.body["code"], "invalid_time_zone");
    let off = save(json!({ "time": null, "zone": "Europe/Zurich" })).await;
    assert_eq!(off.status, StatusCode::NO_CONTENT);
    let schedule = here.get("/app/provider/schedule", &admin).await.body;
    assert_eq!(
        (&schedule["time"], &schedule["next"]),
        (&Value::Null, &Value::Null)
    );

    let started = here
        .send("POST", "/app/provider/runs", &admin, json!({}))
        .await;
    assert_eq!(started.status, StatusCode::ACCEPTED);
    let mut state = Value::Null;
    for _ in 0..500 {
        state = here.get("/app/provider/runs", &admin).await.body;
        if state["running"] == false {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(state["budget"], 500);
    assert_eq!(state["running"], false);
    let run = &state["runs"][0];
    assert_eq!(run["id"], started.body["id"]);
    assert_eq!(run["kind"], "manual");
    assert!(run["ended_at"].is_string());
    assert_eq!(
        (&run["updated"], &run["failed"], &run["calls"], &run["stop"]),
        (&json!(0), &json!([]), &json!(0), &json!("no_key"))
    );

    // E04-REQ-102 to 109 — a selection, one security and "Refresh price", over HTTP.
    let selection = async |tickers: Value| {
        let sent = json!({ "tickers": tickers });
        here.send("POST", "/app/watchlist/update", &admin, sent)
            .await
    };
    let refused = selection(json!([])).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.body["code"], "empty_selection");
    let refused = selection(json!(["HAND.SW"])).await;
    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert_eq!(refused.body["code"], "not_followed");
    let study = json!({ "ticker": "HAND.SW", "empty": true, "currency": "CHF" });
    let study = here.send("POST", "/app/studies", &admin, study).await;
    let study = study.body["id"].as_str().unwrap().to_string();
    let one = json!({ "ticker": "HAND.SW" });
    let one = here
        .send("POST", "/app/securities/update", &admin, one)
        .await;
    let failed = json!({ "state": "failed", "splits": true, "cause": "no_key" });
    assert_eq!((one.status, &one.body), (StatusCode::OK, &failed));
    let path = format!("/app/studies/{study}/price");
    let refreshed = here.send("POST", &path, &admin, json!({})).await;
    assert_eq!(
        (refreshed.status, &refreshed.body),
        (StatusCode::OK, &failed)
    );
    let started = selection(json!(["hand.sw"])).await;
    assert_eq!(started.status, StatusCode::ACCEPTED);
    let mut kinds = Value::Null;
    let mut state = Value::Null;
    for _ in 0..500 {
        state = here.get("/app/provider/runs", &admin).await.body;
        kinds = state["runs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["kind"].clone())
            .collect();
        if state["running"] == false && state["runs"][0]["id"] == started.body["id"] {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(state["running"], false);
    assert_eq!(kinds, json!(["selection", "one", "one", "manual"]));
    // E04-REQ-42, 45 — the watchlist line says why its last update failed.
    let watchlist = here.get("/app/watchlist", &admin).await.body;
    let line = &watchlist["securities"][0];
    assert_eq!(line["symbol"], "HAND.SW");
    let cause = json!({ "cause": "no_key", "splits": true });
    assert_eq!(
        (
            &line["last_update"],
            &line["stale"],
            &line["not_found_since"]
        ),
        (&cause, &json!(false), &Value::Null)
    );
    let shown = here.get(&format!("/app/studies/{study}"), &admin).await;
    assert_eq!(shown.body["last_update"], cause);
    // E04-REQ-50, 51 — a price of a session years ago is stale on the line and in the study.
    here.db
        .run_as_owner(
            "INSERT INTO facts (id, security_id, kind, period, revision, value, currency, \
             provider, first_seen_at) SELECT gen_random_uuid(), id, 'price', '2020-01-02', 1, \
             10, 'CHF', 'eodhd', now() FROM securities WHERE symbol = 'HAND.SW'",
        )
        .await;
    let watchlist = here.get("/app/watchlist", &admin).await.body;
    let line = &watchlist["securities"][0];
    assert_eq!(line["price"]["date"], "2020-01-02");
    assert_eq!(line["stale"], true);
    let shown = here.get(&format!("/app/studies/{study}"), &admin).await;
    assert_eq!(shown.body["price"]["stale"], true);

    // E04-REQ-115 — the calls of the day at the budget of 500: each run by hand is refused at
    // once with the count, and none is created.
    here.db
        .run_as_owner(
            "INSERT INTO provider_calls (id, day, calls, sent_at) VALUES \
             (gen_random_uuid(), (now() AT TIME ZONE 'UTC')::date, 500, now())",
        )
        .await;
    let spent = json!({ "code": "daily_budget_reached", "params": { "used": 500, "budget": 500 } });
    let all = here
        .send("POST", "/app/provider/runs", &admin, json!({}))
        .await;
    assert_eq!((all.status, &all.body), (StatusCode::CONFLICT, &spent));
    let refused = selection(json!(["HAND.SW"])).await;
    assert_eq!(
        (refused.status, &refused.body),
        (StatusCode::CONFLICT, &spent)
    );
    let one = json!({ "ticker": "HAND.SW" });
    let one = here
        .send("POST", "/app/securities/update", &admin, one)
        .await;
    assert_eq!((one.status, &one.body), (StatusCode::CONFLICT, &spent));
    let refreshed = here.send("POST", &path, &admin, json!({})).await;
    assert_eq!(
        (refreshed.status, &refreshed.body),
        (StatusCode::CONFLICT, &spent)
    );
    let state = here.get("/app/provider/runs", &admin).await.body;
    assert_eq!(
        state["runs"].as_array().unwrap().len(),
        4,
        "no run was created"
    );
    here.db.remove().await;
}

/// E03-REQ-01, 02 and 07 — the key is saved and never shown; without it, a fetch says why.
#[tokio::test]
async fn an_administrator_saves_the_provider_key_which_is_never_shown() {
    let here = Installation::at(HOME).await;
    let admin = here.set_up().await.session();
    let ticker = json!({ "ticker": "NESN.SW" });
    let got = here
        .send("POST", "/app/securities/fetch", &admin, ticker)
        .await;
    assert_eq!(got.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(got.body, json!({ "code": "no_provider_key", "params": {} }));
    let got = here
        .send("PUT", "/app/provider", &admin, json!({ "key": "a&b" }))
        .await;
    assert_eq!(got.body["code"], "invalid_provider_key");
    let key = "Key.0123456789";
    let got = here
        .send("PUT", "/app/provider", &admin, json!({ "key": key }))
        .await;
    assert_eq!(got.status, StatusCode::NO_CONTENT);
    let got = here.get("/app/provider", &admin).await;
    assert_eq!(got.body, json!({ "key_saved": true }));
    let got = here
        .send(
            "POST",
            "/app/watchlist",
            &admin,
            json!({ "ticker": "NESN" }),
        )
        .await;
    assert_eq!(got.body["code"], "invalid_ticker");
    let got = here
        .send(
            "POST",
            "/app/watchlist",
            &admin,
            json!({ "ticker": "NESN.SW" }),
        )
        .await;
    assert_eq!(got.status, StatusCode::NOT_FOUND);
    assert_eq!(got.body["code"], "unknown_security");
    here.db.remove().await;
}

/// E03-REQ-106 to 114 — a note over HTTP, its text as typed; the history and an earlier revision;
/// the notes column of the list; codes for an empty note and an unknown revision.
#[tokio::test]
async fn a_member_adds_a_note_and_reads_the_history_over_http() {
    let here = Installation::at(HOME).await;
    let admin = here.set_up().await.session();
    let body = json!({ "ticker": "HAND.SW", "empty": true, "currency": "CHF" });
    let created = here.send("POST", "/app/studies", &admin, body).await;
    let id = created.body["id"].as_str().unwrap().to_string();
    let notes = format!("/app/studies/{id}/notes");

    let text = "<script>alert(1)</script>\nSecond line";
    let body = json!({ "text": text, "concern": true });
    let got = here.send("POST", &notes, &admin, body).await;
    assert_eq!(got.status, StatusCode::OK);
    let note = &got.body["notes"][0];
    assert_eq!(
        note["text"], text,
        "kept as typed: the page shows it as text"
    );
    assert_eq!(note["concern"], true);
    assert_eq!(note["can_withdraw"], true);
    let note_id = note["id"].as_str().unwrap().to_string();

    let got = here
        .send("POST", &notes, &admin, json!({ "text": "  " }))
        .await;
    assert_eq!(
        (got.status, got.body["code"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("empty_note"))
    );
    let got = here
        .send(
            "POST",
            &notes,
            &admin,
            json!({ "text": "x", "colour": "red" }),
        )
        .await;
    assert_eq!(got.body["code"], "invalid_request");

    let withdrawal = format!("{notes}/{note_id}/withdrawal");
    let got = here.send("POST", &withdrawal, &admin, json!({})).await;
    assert_eq!(got.body["notes"][0]["withdrawal"]["by"], "Anna");
    let got = here.send("POST", &withdrawal, &admin, json!({})).await;
    assert_eq!(
        (got.status, got.body["code"].as_str()),
        (StatusCode::CONFLICT, Some("no_open_concern"))
    );

    // E03-REQ-107 — a note is never edited nor removed, and neither is its withdrawal.
    let one = format!("{notes}/{note_id}");
    for (method, path) in [
        ("PUT", &one),
        ("PATCH", &one),
        ("DELETE", &one),
        ("PUT", &withdrawal),
        ("PATCH", &withdrawal),
        ("DELETE", &withdrawal),
    ] {
        let got = here
            .send(method, path, &admin, json!({ "text": "changed" }))
            .await;
        assert!(
            matches!(got.status.as_u16(), 404 | 405),
            "{method} {path}: {}",
            got.status
        );
        assert_eq!(got.body["code"], "not_found", "{method} {path}");
    }

    let study = here.get(&format!("/app/studies/{id}"), &admin).await;
    assert_eq!(study.body["notes"][0]["id"], note_id.as_str());
    assert_eq!(study.body["notes"][0]["text"], text);
    assert_eq!(study.body["notes"].as_array().unwrap().len(), 1);
    let history = here
        .get(&format!("/app/studies/{id}/history"), &admin)
        .await;
    let kinds: Vec<&str> = history.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["withdrawal", "note", "revision"]);
    let first = here
        .get(&format!("/app/studies/{id}/revisions/1"), &admin)
        .await;
    assert_eq!(first.body["version"], 1);
    let none = here
        .get(&format!("/app/studies/{id}/revisions/7"), &admin)
        .await;
    assert_eq!(
        (none.status, none.body["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("unknown_revision"))
    );
    let list = here.get("/app/studies", &admin).await;
    assert_eq!(list.body["studies"][0]["notes"], 1);
    here.db.remove().await;
}
