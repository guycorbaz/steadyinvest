//! An installation with an administrator, a member and the key of an agent, and a set clock.
#![allow(dead_code)] // each test file uses a part of it

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use jiff::Timestamp;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use steadyinvest_server::app;
use steadyinvest_server::settings::PublicAddress;
use steadyinvest_services::{AccessLevel, Caller, Clock, Language, Services};
use steadyinvest_store::testing::TestDatabase;
use tower::ServiceExt;
use uuid::Uuid;

/// The address of the owner's kind of installation: plain HTTP behind a proxy.
pub const HOME: &str = "http://invest.home.arpa";
pub const WHO: &str = "/api/v1/who-am-i";

pub struct SetClock(pub Mutex<Timestamp>);

impl Clock for SetClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

pub struct Here {
    pub db: TestDatabase,
    pub services: Services,
    pub app: Router,
    pub clock: Arc<SetClock>,
    pub anna: Caller,
    /// The session of Anna, an administrator, as a cookie.
    pub session: String,
    pub ben: Uuid,
    /// The key of Ben, who works on studies.
    pub key: String,
    pub key_id: Uuid,
}

pub struct Got {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

impl Got {
    pub fn refusal(&self) -> (u16, &str) {
        (self.status.as_u16(), self.body["code"].as_str().unwrap())
    }
}

impl Here {
    pub async fn new() -> Self {
        Self::with_eodhd("http://127.0.0.1:9").await
    }

    /// With the data provider at this address: a stand-in, or a closed port.
    pub async fn with_eodhd(eodhd: &str) -> Self {
        let db = TestDatabase::create().await;
        let start = "2027-03-14T08:00:00Z".parse().unwrap();
        let clock = Arc::new(SetClock(Mutex::new(start)));
        let services = Services::new(
            db.shared_store().await,
            clock.clone(),
            db.private_folder.clone(),
            eodhd,
        )
        .unwrap()
        .with_backups(db.backups());
        let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/web");
        let app = app(services.clone(), PublicAddress::parse(HOME).unwrap(), &web);
        let password = "correct horse battery".to_string();
        let code = services.setup_code().await.unwrap().unwrap().shown();
        let session = services
            .set_up(&code, "Anna", password.clone(), Language::English)
            .await
            .unwrap()
            .token;
        let anna = services.session(&session).await.unwrap().unwrap();
        let new = services
            .create_member(&anna, "Ben", AccessLevel::Studies)
            .await
            .unwrap();
        let first = services
            .sign_in("Ben", new.temporary_password)
            .await
            .unwrap()
            .token;
        let himself = services.session(&first).await.unwrap().unwrap();
        services
            .change_password(&himself, &first, None, password)
            .await
            .unwrap();
        let ben = new.member.id;
        let key = services
            .create_agent_key(&anna, "Claude laptop", ben)
            .await
            .unwrap()
            .value;
        let key_id = services.agent_keys(&anna).await.unwrap().keys[0].id;
        Self {
            db,
            services,
            app,
            clock,
            anna,
            session: format!("steadyinvest_session={session}"),
            ben,
            key,
            key_id,
        }
    }

    pub async fn ask(&self, method: &str, path: &str, headers: &[(&str, &str)]) -> Got {
        let mut request = Request::builder().method(method).uri(path);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::empty()).unwrap();
        let answer = self.app.clone().oneshot(request).await.unwrap();
        let (parts, body) = answer.into_parts();
        let bytes = to_bytes(body, 1 << 20).await.unwrap();
        Got {
            status: parts.status,
            headers: parts.headers,
            body: serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned())),
        }
    }

    /// A request with a JSON body.
    pub async fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &Value,
    ) -> Got {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::from(body.to_string())).unwrap();
        let answer = self.app.clone().oneshot(request).await.unwrap();
        let (parts, body) = answer.into_parts();
        let bytes = to_bytes(body, 1 << 20).await.unwrap();
        Got {
            status: parts.status,
            headers: parts.headers,
            body: serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned())),
        }
    }

    /// A new member signed in, with the session as a cookie and the key of an agent.
    pub async fn member(&self, name: &str, level: AccessLevel) -> (Caller, String, String) {
        let password = "correct horse battery".to_string();
        let new = self
            .services
            .create_member(&self.anna, name, level)
            .await
            .unwrap();
        let first = self
            .services
            .sign_in(name, new.temporary_password)
            .await
            .unwrap()
            .token;
        let himself = self.services.session(&first).await.unwrap().unwrap();
        self.services
            .change_password(&himself, &first, None, password.clone())
            .await
            .unwrap();
        let token = self.services.sign_in(name, password).await.unwrap().token;
        let caller = self.services.session(&token).await.unwrap().unwrap();
        let key = self
            .services
            .create_agent_key(&self.anna, &format!("Key of {name}"), new.member.id)
            .await
            .unwrap()
            .value;
        (caller, format!("steadyinvest_session={token}"), key)
    }

    pub fn bearer(&self) -> String {
        format!("Bearer {}", self.key)
    }

    pub async fn who(&self) -> Got {
        self.ask("GET", WHO, &[("authorization", &self.bearer())])
            .await
    }

    /// The lines of the log: with a key, then without one, newest first.
    pub async fn log(&self) -> (Vec<String>, Vec<String>) {
        let found = self.services.agent_keys(&self.anna).await.unwrap();
        let lines = |requests: &[steadyinvest_services::AgentRequest]| {
            requests
                .iter()
                .map(|r| {
                    let function = r.function.as_deref().unwrap_or("-");
                    let refusal = r.refusal.as_deref().unwrap_or("-");
                    format!("{function} {} {refusal}", r.status)
                })
                .collect()
        };
        (lines(&found.keys[0].requests), lines(&found.unknown))
    }
}
