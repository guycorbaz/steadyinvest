//! steadyinvest-ingestion — provider-agnostic acquisition layer (FR15, FR21–27).
//!
//! This is the **only** crate that performs network I/O. The [`MarketDataProvider`] trait + the
//! adapters ([`adapters::eodhd`], [`adapters::twelvedata`]) fetch a ticker's raw annual series
//! (or latest price); [`fetch_canonical`]
//! routes it through `core::normalize` (Epic 1, unchanged) into [`CanonicalFinancials`] plus a
//! dependency digest. The raw ↔ `contract::Cell` stamping (provenance, source, freshness) is the
//! caller's job, which owns the `Clock` and the journal `logical_version`. Keys are
//! injected by the caller — never read here.

pub mod adapters;
pub mod error;
pub mod fetch;
pub mod interim;
pub mod meter;
pub mod pace;
pub mod provider;
pub mod subunit;
pub mod ticker;

pub use error::{IngestionError, ProviderError};
pub use fetch::{
    FakeProvider, FetchedCompany, FetchedFinancials, FieldKind, Provider, dependency_digest,
    fetch_canonical, fetch_close, fetch_closes, fetch_company, fetch_fx_rate, fetch_price,
    fetch_rate_closes, fetch_splits, fetch_splits_and_close, fetch_statements,
    min_request_interval, supports,
};
pub use interim::{InterimPeriod, NoTrailingEps, PeriodCheck, ToCheck, TrailingEps};
pub use meter::{CallMeter, FUNDAMENTALS_CALLS, OTHER_CALLS};
pub use pace::{CUT_PAUSE, EODHD_PAUSE, PaceClock, Pacer, TokioClock, watch_departures};
pub use provider::{DatedClose, MarketDataProvider, SessionClose, SplitEntry};
pub use subunit::{is_subunit_listing, subunit_major};

// Re-export the canonical types callers need to stamp cells, so they need not also reach into
// `core::normalize`.
pub use steadyinvest_core::normalize::{CanonicalFinancials, CanonicalYear, YearUsability};

/// Install the `aws-lc-rs` crypto provider for rustls **once**, before any HTTPS request
/// (Story 3.1; reqwest uses `rustls-no-provider`, so a provider must be installed in-process).
/// Idempotent — a second call (or a provider already installed) is a no-op. Call it at
/// startup.
pub fn install_crypto_provider() {
    // `install_default` returns `Err` if one is already installed — that is fine.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}
