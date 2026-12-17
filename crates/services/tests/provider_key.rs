//! E03-REQ-03, INV-9 — the key of the data provider stays out of the backups and the log. On its
//! own: the log of this process is read.

mod common;

use common::eodhd::{KEY, here};
use std::io::Write;
use std::sync::{Arc, Mutex};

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

/// E03-REQ-03, INV-9 — after a fetch, a failed fetch and a backup, neither the backup nor the
/// log holds the key or a request address.
#[tokio::test]
async fn the_key_stays_out_of_the_backup_and_the_log() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);

    let here = here().await.with_key().await;
    let services = here.services.clone().with_backups(here.db.backups());
    services.look_up(&here.anna, "NESN.SW").await.unwrap();
    services.look_up(&here.anna, "NONE.SW").await.unwrap_err();
    let backup = services.request_backup(&here.anna).await.unwrap();

    let file = here.db.folder.join(&backup.name);
    let bytes = std::fs::read(&file).unwrap();
    // The dump is compressed: its tool gives it back as text.
    let tools =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docker/postgres-tools");
    let mut restore = std::process::Command::new(tools.join("pg_restore"))
        .args(["--file=-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    restore.stdin.take().unwrap().write_all(&bytes).unwrap();
    let text = String::from_utf8(restore.wait_with_output().unwrap().stdout).unwrap();
    assert!(
        text.contains("Example Foods SA"),
        "this check sees the facts"
    );
    assert!(!text.contains(KEY));
    assert!(!bytes.windows(KEY.len()).any(|w| w == KEY.as_bytes()));

    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(
        log.contains("a fetch from the data provider failed"),
        "{log}"
    );
    assert!(!log.contains(KEY), "{log}");
    assert!(!log.contains("api_token"), "{log}");
    here.db.remove().await;
}
