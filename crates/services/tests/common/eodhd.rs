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
use steadyinvest_services::{
    AccessLevel, CUT_PAUSE, Caller, PaceClock, RunLine, Services, StudyRequest,
};
use steadyinvest_store::testing::TestDatabase;

/// The key that the stand-in accepts.
pub const KEY: &str = "TestKey.0123456789abcdef";

/// Time that moves only when the pacer waits.
pub struct SetPaceClock {
    start: Instant,
    offset: Mutex<Duration>,
    /// So many waits in line are left that end.
    waits_left: std::sync::atomic::AtomicUsize,
}

impl SetPaceClock {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            start: Instant::now(),
            offset: Mutex::default(),
            waits_left: usize::MAX.into(),
        })
    }

    /// Every later wait in line never ends.
    pub fn stick(&self) {
        self.stick_after(0);
    }

    /// Every wait in line after the next `waits` never ends.
    pub fn stick_after(&self, waits: usize) {
        self.waits_left
            .store(waits, std::sync::atomic::Ordering::SeqCst);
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
        use std::sync::atomic::Ordering::SeqCst;
        let left = self.waits_left.load(SeqCst);
        self.waits_left.store(left.saturating_sub(1), SeqCst);
        if left == 0 {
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
    /// The first day asked for, when the request names one.
    pub from: Option<String>,
    /// Requests under way when this one arrived, itself included.
    pub under_way: usize,
}

/// A failure as a fixture describes it.
#[derive(Clone, serde::Deserialize)]
pub struct Failure {
    status: u16,
    headers: HashMap<String, String>,
    body: String,
}

impl Failure {
    /// `eodhd-<status>-constructed.json`: written from the documented statuses, never recorded.
    pub fn constructed(status: u16) -> Self {
        Self::named(&status.to_string())
    }

    /// `eodhd-<name>-constructed.json`, such as `unreadable`: a 200 whose body is no JSON.
    pub fn named(name: &str) -> Self {
        let file = format!("tests/fixtures/eodhd-{name}-constructed.json");
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let mut response = self.body.into_response();
        *response.status_mut() = StatusCode::from_u16(self.status).unwrap();
        for (name, value) in self.headers {
            let name: axum::http::HeaderName = name.parse().unwrap();
            response.headers_mut().insert(name, value.parse().unwrap());
        }
        response
    }
}

#[derive(Default)]
struct Inner {
    fundamentals: HashMap<String, Value>,
    eod: HashMap<String, Value>,
    splits: HashMap<String, Value>,
    /// Answers to `/splits` that take the place of the feed.
    failing_splits: HashMap<String, Failure>,
    /// Answers to `/eod` that take the place of the prices.
    failing: HashMap<String, Failure>,
    /// Answers to `/fundamentals` that take the place of the statements.
    failing_fundamentals: HashMap<String, Failure>,
    /// Requests for this symbol get no answer.
    held: Option<String>,
    /// The connection of these price requests is closed without an answer.
    dropped: std::collections::HashSet<String>,
    /// What the set clock moves while a request is answered.
    answer_time: Duration,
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
    let (answer_time, held) = {
        let inner = eodhd.inner.lock().unwrap();
        (inner.answer_time, inner.held.as_ref() == Some(&symbol))
    };
    *eodhd.clock.offset.lock().unwrap() += answer_time;
    if held {
        let seen = |inner: &mut Inner| {
            inner.under_way -= 1;
            inner.seen.push(Seen {
                path: format!("{what}/{symbol}"),
                started: started.0,
                ended: eodhd.clock.at(),
                from: None,
                under_way: started.1,
            });
        };
        seen(&mut eodhd.inner.lock().unwrap());
        std::future::pending::<()>().await;
    }
    let mut inner = eodhd.inner.lock().unwrap();
    inner.under_way -= 1;
    inner.seen.push(Seen {
        path: format!("{what}/{symbol}"),
        started: started.0,
        ended: eodhd.clock.at(),
        from: query.get("from").cloned(),
        under_way: started.1,
    });
    if query.get("api_token").map(String::as_str) != Some(KEY) {
        return (StatusCode::UNAUTHORIZED, "Unauthenticated").into_response();
    }
    if what == "eod" && inner.dropped.contains(&symbol) {
        drop(inner);
        // The panic ends the task of the connection: the client sees it close.
        panic!("constructed: {symbol} gets no answer");
    }
    if what == "eod"
        && let Some(failure) = inner.failing.get(&symbol)
    {
        return failure.clone().into_response();
    }
    if what == "fundamentals"
        && let Some(failure) = inner.failing_fundamentals.get(&symbol)
    {
        return failure.clone().into_response();
    }
    if what == "splits"
        && let Some(failure) = inner.failing_splits.get(&symbol)
    {
        return failure.clone().into_response();
    }
    let found = match what.as_str() {
        "fundamentals" => inner.fundamentals.get(&symbol).cloned(),
        "eod" => inner.eod.get(&symbol).cloned(),
        "splits" if inner.splits.contains_key(&symbol) => inner.splits.get(&symbol).cloned(),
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

    /// Only the prices: for a security that no fetch described.
    pub fn serve_prices(&self, symbol: &str, bars: Value) {
        let mut inner = self.inner.lock().unwrap();
        inner.eod.insert(symbol.to_string(), bars);
    }

    /// The split feed of `symbol`, from now on: its dates and its ratios as EODHD writes them.
    pub fn serve_splits(&self, symbol: &str, entries: &[(&str, &str)]) {
        let entry = |(date, split): &(&str, &str)| json!({ "date": date, "split": split });
        let feed = Value::Array(entries.iter().map(entry).collect());
        self.inner
            .lock()
            .unwrap()
            .splits
            .insert(symbol.to_string(), feed);
    }

    /// Answer the next requests for the split feed of `symbol` with this failure.
    pub fn fail_splits(&self, symbol: &str, status: u16) {
        let failure = Failure::constructed(status);
        let mut inner = self.inner.lock().unwrap();
        inner.failing_splits.insert(symbol.to_string(), failure);
    }

    /// The split feed of `symbol` answers again.
    pub fn answer_splits(&self, symbol: &str) {
        self.inner.lock().unwrap().failing_splits.remove(symbol);
    }

    /// Give no answer to the requests for `symbol`.
    pub fn hold(&self, symbol: &str) {
        self.inner.lock().unwrap().held = Some(symbol.to_string());
    }

    /// Every answer takes this long on the set clock.
    pub fn take_time(&self, time: Duration) {
        self.inner.lock().unwrap().answer_time = time;
    }

    /// Answer the next price requests for `symbol` with this failure; `None` ends it.
    pub fn fail(&self, symbol: &str, status: Option<u16>) {
        let mut inner = self.inner.lock().unwrap();
        match status {
            Some(status) => {
                let failure = Failure::constructed(status);
                inner.failing.insert(symbol.to_string(), failure)
            }
            None => inner.failing.remove(symbol),
        };
    }

    /// Answer the next requests for the fundamentals of `symbol` with this failure; `None` ends it.
    pub fn fail_fundamentals(&self, symbol: &str, status: Option<u16>) {
        let mut inner = self.inner.lock().unwrap();
        match status {
            Some(status) => {
                let failure = Failure::constructed(status);
                inner
                    .failing_fundamentals
                    .insert(symbol.to_string(), failure)
            }
            None => inner.failing_fundamentals.remove(symbol),
        };
    }

    /// Answer the next price requests for `symbol` with a body that is no JSON.
    pub fn fail_unreadable(&self, symbol: &str) {
        let failure = Failure::named("unreadable");
        let mut inner = self.inner.lock().unwrap();
        inner.failing.insert(symbol.to_string(), failure);
    }

    /// EODHD no longer knows `symbol`: its prices and its split feed answer 404, or knows it
    /// again with `bars`.
    pub fn know(&self, symbol: &str, bars: Option<Value>) {
        let mut inner = self.inner.lock().unwrap();
        inner.splits.remove(symbol);
        match bars {
            Some(bars) => inner.eod.insert(symbol.to_string(), bars),
            None => inner.eod.remove(symbol),
        };
    }

    /// The connection of the price requests for `symbol` is answered again.
    pub fn reconnect(&self, symbol: &str) {
        self.inner.lock().unwrap().dropped.remove(symbol);
    }

    /// Close the connection of the price requests for `symbol`: a failure of the network.
    pub fn drop_connection(&self, symbol: &str) {
        let mut inner = self.inner.lock().unwrap();
        inner.dropped.insert(symbol.to_string());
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
    // The pause of a new server is over.
    *pace.offset.lock().unwrap() += CUT_PAUSE;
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

/// Bars with these sessions and closes.
pub fn closes(bars: &[(&str, &str)]) -> Value {
    let bar = |(date, close): &(&str, &str)| json!({ "date": date, "close": close });
    Value::Array(bars.iter().map(bar).collect())
}

impl Here {
    /// "Update now", to its end.
    pub async fn update(&self) -> RunLine {
        let (id, run) = self.services.start_update(&self.anna).await.unwrap();
        run.await.unwrap();
        let mut runs = self.services.update_state(&self.anna).await.unwrap().runs;
        let run = runs.remove(0);
        assert_eq!(run.id, id);
        run
    }

    /// An empty study, so that the security is in the runs and has no stored close.
    pub async fn empty_study(&self, ticker: &str) -> uuid::Uuid {
        let request = StudyRequest {
            ticker: ticker.to_string(),
            empty: true,
            currency: Some("CHF".to_string()),
            company_name: None,
        };
        let opened = self.services.create_study(&self.anna, &request).await;
        opened.unwrap().id
    }
}
