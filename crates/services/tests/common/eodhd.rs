//! A stand-in for EODHD on this machine, with answers written for the tests, and a pacer clock
//! that moves only when the pacer waits. No test reaches the real service.

use super::{SetClock, caller, installation, member, set_up};
use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use steadyinvest_services::{AccessLevel, Caller, PaceClock, Services};
use steadyinvest_store::testing::TestDatabase;

/// The key that the stand-in accepts.
pub const KEY: &str = "TestKey.0123456789abcdef";

/// Time that moves only when the pacer waits.
pub struct SetPaceClock {
    start: Instant,
    offset: Mutex<Duration>,
    /// Once set, a wait in line never ends.
    stuck: std::sync::atomic::AtomicBool,
}

impl SetPaceClock {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            start: Instant::now(),
            offset: Mutex::default(),
            stuck: Default::default(),
        })
    }

    /// Every later wait in line never ends.
    pub fn stick(&self) {
        self.stuck.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn at(&self) -> Duration {
        *self.offset.lock().unwrap()
    }
}

impl PaceClock for SetPaceClock {
    fn now(&self) -> Instant {
        self.start + self.at()
    }

    fn sleep(&self, wait: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        if self.stuck.load(std::sync::atomic::Ordering::SeqCst) {
            return Box::pin(std::future::pending());
        }
        *self.offset.lock().unwrap() += wait;
        Box::pin(tokio::task::yield_now())
    }
}

/// One request as the stand-in saw it.
#[derive(Debug, Clone)]
pub struct Seen {
    /// `fundamentals`, `eod` or `splits`, then the symbol.
    pub path: String,
    pub started: Duration,
    pub ended: Duration,
    /// Requests under way when this one arrived, itself included.
    pub under_way: usize,
}

#[derive(Default)]
struct Inner {
    fundamentals: HashMap<String, Value>,
    eod: HashMap<String, Value>,
    seen: Vec<Seen>,
    under_way: usize,
}

#[derive(Clone)]
pub struct Eodhd {
    inner: Arc<Mutex<Inner>>,
    clock: Arc<SetPaceClock>,
    pub address: String,
}

/// A company listed in francs. Its statements are in `statements` (currency code).
pub fn fundamentals(name: &str, statements: &str, net_income_2024: &str) -> Value {
    let income = |date: &str, revenue: &str, net: &str| {
        json!({ "date": date, "currency_symbol": statements, "totalRevenue": revenue,
            "incomeBeforeTax": "1200", "netIncome": net })
    };
    let balance = |date: &str| {
        json!({ "date": date, "currency_symbol": statements,
            "totalStockholderEquity": "5000", "commonStockSharesOutstanding": "100" })
    };
    json!({
        "General": { "Code": "X", "Name": name, "Exchange": "SW", "CurrencyCode": "CHF" },
        "Financials": {
            "Income_Statement": { "yearly": {
                "2023-12-31": income("2023-12-31", "9000", "800"),
                "2024-12-31": income("2024-12-31", "9500", net_income_2024),
            }},
            "Balance_Sheet": { "yearly": {
                "2023-12-31": balance("2023-12-31"),
                "2024-12-31": balance("2024-12-31"),
            }},
            "Cash_Flow": { "yearly": {
                "2023-12-31": { "date": "2023-12-31", "dividendsPaid": "-300" },
                "2024-12-31": { "date": "2024-12-31", "dividendsPaid": "-310" },
            }}
        }
    })
}

/// Daily bars, the last one on 17.12.2026 at `last_close`.
pub fn bars(last_close: &str) -> Value {
    json!([
        { "date": "2023-03-15", "high": "92", "low": "88", "close": "90" },
        { "date": "2023-09-20", "high": "96", "low": "86", "close": "95" },
        { "date": "2024-02-10", "high": "99", "low": "91", "close": "97" },
        { "date": "2024-11-05", "high": "101", "low": "94", "close": "100" },
        { "date": "2026-12-17", "high": "86", "low": "84", "close": last_close },
    ])
}

async fn answer(
    State(eodhd): State<Eodhd>,
    Path((what, symbol)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let started = {
        let mut inner = eodhd.inner.lock().unwrap();
        inner.under_way += 1;
        (eodhd.clock.at(), inner.under_way)
    };
    // Another request may arrive while this one is under way.
    for _ in 0..5 {
        tokio::task::yield_now().await;
    }
    let mut inner = eodhd.inner.lock().unwrap();
    inner.under_way -= 1;
    inner.seen.push(Seen {
        path: format!("{what}/{symbol}"),
        started: started.0,
        ended: eodhd.clock.at(),
        under_way: started.1,
    });
    if query.get("api_token").map(String::as_str) != Some(KEY) {
        return (StatusCode::UNAUTHORIZED, "Unauthenticated").into_response();
    }
    let found = match what.as_str() {
        "fundamentals" => inner.fundamentals.get(&symbol).cloned(),
        "eod" => inner.eod.get(&symbol).cloned(),
        "splits" if inner.eod.contains_key(&symbol) => Some(json!([])),
        _ => None,
    };
    match found {
        Some(body) => axum::Json(body).into_response(),
        None => (StatusCode::NOT_FOUND, "Ticker Not Found.").into_response(),
    }
}

impl Eodhd {
    pub async fn start(clock: Arc<SetPaceClock>) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let eodhd = Self {
            inner: Arc::default(),
            clock,
            address,
        };
        let app = Router::new()
            .route("/{what}/{symbol}", get(answer))
            .with_state(eodhd.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        eodhd
    }

    pub fn serve(&self, symbol: &str, fundamentals: Value, bars: Value) {
        let mut inner = self.inner.lock().unwrap();
        inner.fundamentals.insert(symbol.to_string(), fundamentals);
        inner.eod.insert(symbol.to_string(), bars);
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.inner.lock().unwrap().seen.clone()
    }

    pub fn count(&self, what: &str) -> usize {
        let start = format!("{what}/");
        self.seen()
            .iter()
            .filter(|s| s.path.starts_with(&start))
            .count()
    }
}

pub struct Here {
    pub db: TestDatabase,
    pub services: Services,
    pub clock: Arc<SetClock>,
    pub eodhd: Eodhd,
    pub pace: Arc<SetPaceClock>,
    pub anna: Caller,
}

/// An installation whose EODHD is the stand-in, with Anna as administrator.
pub async fn here() -> Here {
    let (db, services, clock) = installation().await;
    let pace = SetPaceClock::new();
    let eodhd = Eodhd::start(pace.clone()).await;
    let services = services.with_eodhd_at(&eodhd.address, pace.clone());
    let anna = caller(&services, &set_up(&services).await).await;
    eodhd.serve(
        "NESN.SW",
        fundamentals("Example Foods SA", "CHF", "900"),
        bars("84.50"),
    );
    Here {
        db,
        services,
        clock,
        eodhd,
        pace,
        anna,
    }
}

impl Here {
    pub async fn with_key(self) -> Self {
        self.services
            .save_provider_key(&self.anna, KEY)
            .await
            .unwrap();
        self
    }

    pub async fn member(&self, name: &str, level: AccessLevel) -> Caller {
        let token = member(&self.services, &self.anna, name, level).await;
        caller(&self.services, &token).await
    }
}
