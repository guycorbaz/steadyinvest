//! INV-9 — the key of the data provider and the addresses of its requests stay out of the log of a
//! run and of the run log. On its own: the log of this process is read.

mod common;

use common::eodhd::{KEY, closes, here};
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

#[tokio::test]
async fn a_run_writes_neither_the_key_nor_an_address() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);

    let here = here().await.with_key().await;
    for (ticker, status) in [
        ("A.SW", None),
        ("B.SW", Some(500)),
        ("C.SW", Some(403)),
        ("D.SW", Some(302)),
    ] {
        here.empty_study(ticker).await;
        here.eodhd
            .serve_prices(ticker, closes(&[("2027-03-12", "50")]));
        here.eodhd.fail(ticker, status);
    }
    let mut shown = format!("{:?}", here.update().await);
    // Nobody answers at this address: the error of the connection names it.
    let nowhere = here
        .services
        .clone()
        .with_eodhd_at("http://127.0.0.1:1", here.pace.clone());
    let (_, run) = nowhere.start_update(&here.anna).await.unwrap();
    run.await.unwrap();
    let last = nowhere.update_state(&here.anna).await.unwrap();
    assert_eq!(last.runs[0].failed[0].cause, "network");
    shown += &format!("{last:?}");

    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("a security is not updated"), "{log}");
    assert!(log.contains("the update has ended"), "{log}");
    // At the level of this test, the HTTP client names the machine it connects to; never the
    // request.
    for text in [&log, &shown] {
        for secret in [KEY, "api_token", "/eod/", "/splits/", "from="] {
            assert!(!text.contains(secret), "{secret}: {text}");
        }
    }
    assert!(!shown.contains("127.0.0.1"), "{shown}");
    here.db.remove().await;
}
