//! E07-REQ-19, INV-9 — the value of a key stays out of the database, the backups and the log. On its
//! own: the log of this process is read.

mod common;

use axum::body::{Body, to_bytes};
use axum::http::Request;
use common::{HOME, Here, WHO};
use serde_json::{Value, json};
use std::io::Write;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
use uuid::Uuid;

/// What a test logger writes.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// E07-REQ-03, 19, INV-9 — after every kind of use, wrong ones included, the value of a key is
/// neither in the database, nor in a backup, nor in what the server writes at its finest level,
/// nor in an answer.
#[tokio::test]
async fn the_value_of_a_key_is_nowhere() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);

    let here = Here::new().await;
    // Made over HTTP, as the page does it.
    let signed = [
        ("cookie", here.session.as_str()),
        ("origin", HOME),
        ("content-type", "application/json"),
    ];
    let mut request = Request::post("/app/agent-keys");
    for (name, value) in signed {
        request = request.header(name, value);
    }
    let body = json!({ "name": "Script", "member": here.ben }).to_string();
    let request = request.body(Body::from(body)).unwrap();
    let answer = here.app.clone().oneshot(request).await.unwrap();
    let made = to_bytes(answer.into_body(), 1 << 20).await.unwrap();
    let made: Value = serde_json::from_slice(&made).unwrap();
    let key = made["value"].as_str().unwrap().to_string();
    let secret = &key[46..];
    assert_eq!(secret.len(), 64);

    let bearer = format!("Bearer {key}");
    let cookie = format!("steadyinvest_session={key}");
    let mut answers = Vec::new();
    for (path, headers) in [
        (WHO.to_string(), &[("authorization", bearer.as_str())][..]),
        (format!("/api/v1/{key}"), &[("authorization", &bearer)]),
        (format!("/api/v1/%73{}", &key[1..]), &[]),
        (format!("/api/v1/%2573{}", &key[1..]), &[]),
        (format!("/api/v1/{secret}"), &[]),
        (format!("{WHO}?key={key}"), &[]),
        (format!("/mcp/{key}"), &[]),
        (format!("/app/backups/{key}"), &[signed[0]]),
        (format!("/{key}"), &[]),
        ("/app/studies".to_string(), &[("authorization", &bearer)]),
        ("/app/studies".to_string(), &[("cookie", &cookie)]),
        (WHO.to_string(), &[("authorization", key.as_str())]),
        (
            WHO.to_string(),
            &[
                ("authorization", &bearer),
                ("origin", "http://evil.example"),
            ],
        ),
    ] {
        answers.push(here.ask("GET", &path, headers).await.body.to_string());
    }
    let id: Uuid = key[13..45].parse().unwrap();
    here.services
        .revoke_agent_key(&here.anna, id)
        .await
        .unwrap();
    let headers = [("authorization", bearer.as_str())];
    let revoked = here.ask("GET", WHO, &headers).await;
    assert_eq!(revoked.refusal(), (401, "key_revoked"));
    answers.push(revoked.body.to_string());
    // The database refuses the line: an error of the server, with its detail in the log.
    let role = format!("{}_app", here.db.access.database);
    here.db
        .run_as_owner(&format!("REVOKE INSERT ON agent_requests FROM {role}"))
        .await;
    let path = format!("/api/v1/{key}");
    let failed = here.ask("GET", &path, &headers).await;
    assert_eq!(failed.refusal(), (500, "internal"));
    answers.push(failed.body.to_string());
    let page = here.ask("GET", "/app/agent-keys", &signed).await;
    answers.push(page.body.to_string());

    let backup = here.services.request_backup(&here.anna).await.unwrap();
    let file = std::fs::File::open(here.db.folder.join(&backup.name)).unwrap();
    // The dump is compressed: its tool gives it back as text.
    let tools =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docker/postgres-tools");
    let dump = std::process::Command::new(tools.join("pg_restore"))
        .arg("--file=-")
        .stdin(file)
        .output()
        .unwrap();
    let dump = String::from_utf8(dump.stdout).unwrap();
    assert!(dump.contains("agent_requests"), "this check sees the log");
    assert!(dump.contains("Script"), "this check sees the keys");
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains(WHO), "this check sees the requests");
    for (place, text) in [
        ("dump", &dump),
        ("log", &log),
        ("answers", &answers.join("")),
    ] {
        assert!(!text.to_lowercase().contains(secret), "{place}");
        assert!(!text.contains(&here.key[46..]), "{place}");
    }
    here.db.remove().await;
}
