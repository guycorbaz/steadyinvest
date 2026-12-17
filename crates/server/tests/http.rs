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
        let services = Services::new(db.store().await, Arc::new(SystemClock)).unwrap();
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
    let state = here.get("/app/state", &format!("other=1; {cookie}")).await;
    assert_eq!(state.body["needs_setup"], false);
    assert_eq!(
        state.body["member"],
        json!({ "name": "Anna", "access_level": "administrator", "language": "fr" })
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
