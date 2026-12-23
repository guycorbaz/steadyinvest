//! Fetch orchestration: a provider → `core::normalize` → [`FetchedFinancials`].
//!
//! Enum dispatch ([`Provider`]) keeps `MarketDataProvider`'s `async fn` usable without `dyn`
//! (native async-fn-in-trait is not dyn-compatible) and without an `async-trait` dependency.

use rust_decimal::Decimal;
use sha2::{Digest, Sha256};
use steadyinvest_contract::{
    Freshness, MarketFacts, Money, PriceFact, PriceOrigin, Source, Timestamp, TrailingEpsFact,
};
use steadyinvest_core::normalize::{CanonicalFinancials, RawFinancials, normalize};

use crate::error::{IngestionError, ProviderError};
use crate::interim::{InterimPeriod, NoTrailingEps, TrailingEps};
use crate::provider::{DatedClose, MarketDataProvider, RawFetch, SessionClose, SplitEntry};

/// The normalized result of a fetch plus the **dependency digest** (#21): a SHA-256 over the
/// provider + ticker + the value-normalized canonical decimals. The app stamps this into each
/// provider cell's `provenance.hash_of_dependencies`, replacing the manual `"manual"` placeholder.
///
/// `latest_price` (Story 4.4) is the present market price (the latest `/eod` close), a market fact
/// beside the judgments ([`Self::market_facts`]) — it is **not** part of the canonical calc and
/// is deliberately **excluded** from `digest` (a moving close must not churn the dependency hash).
#[derive(Debug, Clone)]
pub struct FetchedFinancials {
    pub canonical: CanonicalFinancials,
    /// The provider's stable tag ([`Provider::tag`]).
    pub provider: &'static str,
    /// The provider's listing currency of the symbol (EODHD `General.CurrencyCode`) — what the
    /// prices are quoted in; checked against the study's currency before anything is applied
    /// (FR5 / FR10, project review 2026-10-01). `normalize` does not carry it. For a listing in a
    /// currency's hundredths it is already the MAJOR currency (`GBX` → `GBP`, see
    /// [`crate::subunit`]); the provider's own code is in `listing_subunit`.
    pub native_currency: String,
    /// The provider's listing code when it quoted the symbol in a currency's hundredths (`GBX`,
    /// `GBp`, `ZAc`, `ILA` — owner decision 2026-10-01): its prices (yearly high / low, latest
    /// close) were divided by 100 here, before anything read them. `None` = served as is. The
    /// app records it on the study (traceability, and the price-only refresh's conversion).
    pub listing_subunit: Option<String>,
    /// The currency the provider REPORTS the statements in, when it differs from the listing's
    /// (a company listed in CHF that reports in USD) — per fiscal year, from the raw amounts; for
    /// a warning that names both currencies. Empty when the statements are in the listing currency.
    pub reported_currencies: Vec<(i32, String)>,
    pub digest: String,
    pub latest_price: Option<Decimal>,
    /// Issue #72: the trading-session date of `latest_price` (see [`RawFetch::latest_session_date`]),
    /// threaded to `cache_close` so the confront trajectory is keyed by the real session date.
    pub latest_session_date: Option<String>,
    /// Earnings per share of the last twelve months (issue #113), a present market fact with its period
    /// and currency — or the reason there is none. Calculated from the interim net profit and shares
    /// ([`crate::interim`]), never read from the provider's own trailing figure.
    pub trailing_eps: Result<TrailingEps, NoTrailingEps>,
    /// The interim periods with their measured length and check, oldest first.
    pub interim: Vec<InterimPeriod>,
    /// The company's sector (issue #98, FR48 — provider-reported, `None` when not exposed).
    /// Excluded from `digest` like the other non-annual facts; the app fills only the void
    /// (a manual sector always wins).
    pub sector: Option<String>,
    /// The company's name and exchange (E03-REQ-05).
    pub company: crate::provider::Company,
    /// The currency of the latest statements ([`statement_currency`]); `None` without any.
    pub statement_currency: Option<String>,
}

impl FetchedFinancials {
    /// The market facts of this fetch, described: session or period, currency and provider
    /// (E01-REQ-03). `at` is the caller's clock. An absent price or trailing EPS stays absent.
    pub fn market_facts(&self, at: &Timestamp) -> MarketFacts {
        MarketFacts {
            price: self.latest_price.map(|value| PriceFact {
                value: Money::from(value),
                currency: self.native_currency.clone(),
                provider: Some(self.provider.to_string()),
                origin: PriceOrigin {
                    source: Source::Provider,
                    at: at.clone(),
                    session_date: self.latest_session_date.clone(),
                    freshness: Freshness::Current,
                    aged: false,
                },
            }),
            trailing_eps: self.trailing_eps.as_ref().ok().map(|eps| TrailingEpsFact {
                value: Money::from(eps.value),
                currency: eps.currency.clone(),
                provider: self.provider.to_string(),
                period_start: eps.period_start.to_string(),
                period_end: eps.period_end.to_string(),
                at: at.clone(),
            }),
        }
    }
}

/// Which field a fetch serves (Story 6.9, FR26) — the fallback chain is configured PER field
/// type, because provider capabilities differ (see [`supports`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// The latest market close (`fetch_latest_price` — issue #50's price-only path).
    Price,
    /// The fundamentals payload (`fetch_fundamentals` → `normalize`).
    Fundamentals,
    /// A BASE→QUOTE exchange rate (`fetch_fx_rate`, Story 6.5).
    Fx,
}

/// Whether the provider identified by `tag` can serve `field` (Story 6.9, FR26) — a DECLARED
/// capability table, not runtime discovery: Twelve Data's fundamentals fetch returns its
/// financial fields as `None` by design (Story 7.4, free tier), a success-but-empty answer that
/// would never trigger error-based failover — so a fallback chain must skip it up front for
/// fundamentals. Keyed by the stable provenance tag so the app's config layer can consult it
/// without constructing adapters. Unknown tags support nothing (defensive).
pub fn supports(tag: &str, field: FieldKind) -> bool {
    match (tag, field) {
        ("twelvedata", FieldKind::Fundamentals) => false,
        ("eodhd" | "twelvedata" | "fake", _) => true,
        _ => false,
    }
}

/// The provider's DECLARED minimum spacing between consecutive requests (Story 6.9, FR27) — a
/// documented fact about the provider, not user config: Twelve Data's free tier allows 8
/// requests/minute → 7500 ms; EODHD's pause is the owner's (E03-REQ-08, [`crate::pace`]); the fake
/// (and anything unknown) is unpaced. The worker's single loop enforces it per tag.
pub fn min_request_interval(tag: &str) -> std::time::Duration {
    match tag {
        "twelvedata" => std::time::Duration::from_millis(7500),
        "eodhd" => crate::pace::EODHD_PAUSE,
        _ => std::time::Duration::ZERO,
    }
}

/// Concrete providers, dispatched by enum so the `async fn` trait needs no `dyn`/`async-trait`.
pub enum Provider {
    Eodhd(crate::adapters::eodhd::EodhdProvider),
    /// Twelve Data (Story 7.4) — the price-led second source.
    TwelveData(crate::adapters::twelvedata::TwelveDataProvider),
    /// A deterministic, offline test double (kept in the public API so `app` tests can use it).
    Fake(FakeProvider),
}

impl Provider {
    /// A stable provenance tag for the dependency digest (Story 7.4) — distinguishes which provider a
    /// fetched value came from, so two sources never collide on an identical ticker/value set.
    pub fn tag(&self) -> &'static str {
        match self {
            Provider::Eodhd(_) => "eodhd",
            Provider::TwelveData(_) => "twelvedata",
            Provider::Fake(_) => "fake",
        }
    }

    /// [`supports`] keyed by this provider's tag (Story 6.9).
    pub fn supports(&self, field: FieldKind) -> bool {
        supports(self.tag(), field)
    }

    /// [`min_request_interval`] keyed by this provider's tag (Story 6.9, FR27).
    pub fn min_request_interval(&self) -> std::time::Duration {
        min_request_interval(self.tag())
    }
}

impl MarketDataProvider for Provider {
    async fn fetch_fundamentals(
        &self,
        ticker: &str,
        api_key: Option<&str>,
    ) -> Result<RawFetch, ProviderError> {
        match self {
            Provider::Eodhd(p) => p.fetch_fundamentals(ticker, api_key).await,
            Provider::TwelveData(p) => p.fetch_fundamentals(ticker, api_key).await,
            Provider::Fake(p) => p.fetch_fundamentals(ticker, api_key).await,
        }
    }

    async fn fetch_latest_price(
        &self,
        ticker: &str,
        api_key: Option<&str>,
    ) -> Result<Option<DatedClose>, ProviderError> {
        match self {
            Provider::Eodhd(p) => p.fetch_latest_price(ticker, api_key).await,
            Provider::TwelveData(p) => p.fetch_latest_price(ticker, api_key).await,
            Provider::Fake(p) => p.fetch_latest_price(ticker, api_key).await,
        }
    }

    async fn fetch_fx_rate(
        &self,
        base: &str,
        quote: &str,
        api_key: Option<&str>,
    ) -> Result<Option<DatedClose>, ProviderError> {
        match self {
            Provider::Eodhd(p) => p.fetch_fx_rate(base, quote, api_key).await,
            Provider::TwelveData(p) => p.fetch_fx_rate(base, quote, api_key).await,
            Provider::Fake(p) => p.fetch_fx_rate(base, quote, api_key).await,
        }
    }
}

/// Fetch a ticker, normalize it through `core`, and compute the dependency digest. The latest price
/// (Story 4.4) rides through alongside the canonical result, untouched by `normalize`.
pub async fn fetch_canonical(
    provider: &Provider,
    ticker: &str,
    api_key: Option<&str>,
) -> Result<FetchedFinancials, IngestionError> {
    let raw = provider.fetch_fundamentals(ticker, api_key).await?;
    canonical(provider.tag(), ticker, raw)
}

/// The answers of one fetch of a company, before anyone said which splits rebase its prices.
pub struct FetchedCompany {
    provider: &'static str,
    ticker: String,
    raw: crate::adapters::eodhd::RawCompany,
}

impl FetchedCompany {
    pub fn provider(&self) -> &'static str {
        self.provider
    }

    /// Every entry of the split feed, oldest first.
    pub fn splits(&self) -> &[SplitEntry] {
        &self.raw.splits
    }

    /// PURE: [`fetch_canonical`]'s result, the prices rebased by `accepted` alone (E04-REQ-26).
    /// A split dated after `fetch_day`, in the calendar of the server, does not apply yet.
    pub fn canonical(
        &self,
        accepted: &[SplitEntry],
        fetch_day: jiff::civil::Date,
    ) -> Result<FetchedFinancials, IngestionError> {
        let raw = self.raw.map(accepted, fetch_day, &self.ticker)?;
        canonical(self.provider, &self.ticker, raw)
    }
}

/// Fetch a company with the requests of [`fetch_canonical`], and give its split feed before its
/// figures: the caller knows which splits are accepted.
pub async fn fetch_company(
    provider: &Provider,
    ticker: &str,
    api_key: Option<&str>,
) -> Result<FetchedCompany, IngestionError> {
    let raw = eodhd(provider, "a company with its split feed")?
        .fetch_company(ticker, api_key)
        .await?;
    Ok(FetchedCompany {
        provider: provider.tag(),
        ticker: ticker.to_string(),
        raw,
    })
}

/// The statements of a company for a run, whose split feed the run read before: the fundamentals
/// and the daily prices, two requests (E04-REQ-61). [`FetchedCompany::canonical`] then rebases the
/// prices with the splits that the caller accepts; its split feed is empty.
pub async fn fetch_statements(
    provider: &Provider,
    ticker: &str,
    api_key: Option<&str>,
) -> Result<FetchedCompany, IngestionError> {
    let raw = eodhd(provider, "the statements of a company")?
        .fetch_statements(ticker, api_key)
        .await?;
    Ok(FetchedCompany {
        provider: provider.tag(),
        ticker: ticker.to_string(),
        raw,
    })
}

/// The split feed of `ticker`, oldest first, with one request to EODHD (E04-REQ-22).
pub async fn fetch_splits(
    provider: &Provider,
    ticker: &str,
    api_key: Option<&str>,
) -> Result<Vec<SplitEntry>, IngestionError> {
    let eodhd = eodhd(provider, "the split feed")?;
    Ok(eodhd.fetch_splits(ticker, api_key, false).await?)
}

/// The split feed of `ticker`, and what its last close gave.
pub type FeedAndClose = (Vec<SplitEntry>, Result<Option<DatedClose>, IngestionError>);

/// The split feed, then [`fetch_close`] with a second request: a price is never read before the
/// splits that may have moved it. Without the feed, the second request does not leave.
pub async fn fetch_splits_and_close(
    provider: &Provider,
    ticker: &str,
    api_key: Option<&str>,
    listing_subunit: Option<&str>,
    from: &str,
) -> Result<FeedAndClose, IngestionError> {
    let splits = eodhd(provider, "the split feed")?
        .fetch_splits(ticker, api_key, true)
        .await
        // Named: a feed that is not found says nothing of the ticker.
        .map_err(crate::adapters::eodhd::split_history_failure)?;
    let close = fetch_close(provider, ticker, api_key, listing_subunit, from).await;
    Ok((splits, close))
}

fn eodhd<'a>(
    provider: &'a Provider,
    what: &str,
) -> Result<&'a crate::adapters::eodhd::EodhdProvider, ProviderError> {
    match provider {
        Provider::Eodhd(eodhd) => Ok(eodhd),
        _ => Err(ProviderError::Unsupported {
            detail: what.to_string(),
        }),
    }
}

/// PURE: one conversion of the hundredths, one normalization, one digest, whatever the fetch.
fn canonical(
    tag: &'static str,
    ticker: &str,
    raw: RawFetch,
) -> Result<FetchedFinancials, IngestionError> {
    let RawFetch {
        mut financials,
        mut latest_price,
        latest_session_date,
        trailing_eps,
        interim,
        sector,
        company,
    } = raw;
    // Owner decision 2026-10-01: a listing in hundredths (GBX…) has its PRICES converted to the
    // major unit here — the one place — before `normalize`, the digest or the app read them.
    let listing_subunit = crate::subunit::convert_prices(&mut financials, &mut latest_price);
    let native_currency = financials.native_currency.clone();
    let reported_currencies = reported_currencies(&financials);
    let statement_currency = statement_currency(&financials);
    let canonical = normalize(financials)?;
    let digest = dependency_digest(tag, ticker, &canonical);
    Ok(FetchedFinancials {
        canonical,
        provider: tag,
        native_currency,
        listing_subunit,
        reported_currencies,
        digest,
        latest_price,
        latest_session_date,
        trailing_eps,
        interim,
        sector,
        company,
        statement_currency,
    })
}

/// PURE: the currency of the statements of the latest year that reports any (E03-REQ-05) — `None`
/// when no year reports a statement amount.
pub fn statement_currency(financials: &steadyinvest_core::RawFinancials) -> Option<String> {
    let mut years: Vec<_> = financials.years.iter().collect();
    years.sort_by_key(|y| std::cmp::Reverse(y.year));
    years.into_iter().find_map(|y| {
        [&y.sales, &y.eps, &y.pre_tax_profit, &y.net_profit]
            .into_iter()
            .flatten()
            .map(|a| a.currency.clone())
            .next()
    })
}

/// PURE: per fiscal year, the currency the statements are reported in when it is not the listing
/// currency (FR10, G3 review 2026-10-01) — read off the raw amounts before `normalize` drops them.
pub fn reported_currencies(financials: &steadyinvest_core::RawFinancials) -> Vec<(i32, String)> {
    financials
        .years
        .iter()
        .filter_map(|y| {
            [&y.sales, &y.eps, &y.pre_tax_profit, &y.net_profit]
                .into_iter()
                .flatten()
                .map(|a| a.currency.as_str())
                .find(|c| *c != financials.native_currency)
                .map(|c| (y.year, c.to_string()))
        })
        .collect()
}

/// Fetch ONLY the latest market price (issue #50) — the holdings price-refresh path. No
/// `/fundamentals`, no `normalize`, no digest: just the present `/eod` close, so it works on plans
/// where fundamentals are forbidden but EOD is allowed (the free EODHD tier).
///
/// `listing_subunit` (owner decision 2026-10-01): the hundredths code the study fetch recorded for
/// this symbol (`GBX`…) — a bare `/eod` or `/price` body states no currency, so the caller says
/// what the last study fetch learned; the close is then converted to the major unit here, by the
/// same rule as [`fetch_canonical`]. `None` (or any other code) = the close as served — the app
/// never asks with `None` for a study it never fetched on a venue quoting in hundredths
/// ([`crate::ticker::hundredths_venue`]): that unit is unknown, the quote is refused before the
/// fetch (PR #291 review).
pub async fn fetch_price(
    provider: &Provider,
    ticker: &str,
    api_key: Option<&str>,
    listing_subunit: Option<&str>,
) -> Result<Option<DatedClose>, IngestionError> {
    let dated = provider.fetch_latest_price(ticker, api_key).await?;
    Ok(price_in_major_unit(dated, listing_subunit))
}

/// The last close of `ticker` since `from` (`YYYY-MM-DD`) with one request to EODHD, converted
/// like [`fetch_price`] (E03-REQ-27). Another provider answers as [`fetch_price`] does.
pub async fn fetch_close(
    provider: &Provider,
    ticker: &str,
    api_key: Option<&str>,
    listing_subunit: Option<&str>,
    from: &str,
) -> Result<Option<DatedClose>, IngestionError> {
    let dated = match provider {
        Provider::Eodhd(p) => p.fetch_last_close(ticker, api_key, from).await?,
        other => other.fetch_latest_price(ticker, api_key).await?,
    };
    Ok(price_in_major_unit(dated, listing_subunit))
}

/// Every close of `ticker` since `from`, that day included, oldest first, with one request to
/// EODHD, as traded and in the major unit like [`fetch_close`] (E04-REQ-04, E04-REQ-06).
pub async fn fetch_closes(
    provider: &Provider,
    ticker: &str,
    api_key: Option<&str>,
    listing_subunit: Option<&str>,
    from: jiff::civil::Date,
) -> Result<Vec<SessionClose>, IngestionError> {
    let eodhd = eodhd(provider, "the closes of several sessions")?;
    let closes = eodhd.fetch_closes(ticker, api_key, from).await?;
    if !listing_subunit.is_some_and(crate::subunit::is_subunit_listing) {
        return Ok(closes);
    }
    Ok(closes
        .into_iter()
        .filter_map(|c| {
            crate::subunit::from_hundredths(c.close).map(|close| SessionClose { close, ..c })
        })
        .collect())
}

/// The daily closing rates to CHF of `currency` from `from` on, that session included, with ONE
/// request (E04-REQ-52, 57): EODHD serves a pair on `/eod` under `<CUR>CHF.FOREX`, in the shape of
/// a security's closes, oldest first. A rate is never quoted in hundredths: the caller asks for the
/// main currency.
pub async fn fetch_rate_closes(
    provider: &Provider,
    currency: &str,
    api_key: Option<&str>,
    from: jiff::civil::Date,
) -> Result<Vec<SessionClose>, IngestionError> {
    let eodhd = eodhd(provider, "the closes of an exchange rate")?;
    let symbol = crate::adapters::eodhd::fx_pair_symbol(currency, "CHF");
    Ok(eodhd.fetch_closes(&symbol, api_key, from).await?)
}

/// PURE: [`fetch_price`]'s conversion — a close quoted in a known hundredths code becomes the
/// major unit (÷ 100, exact); one that cannot be stated so is absent, never the raw hundredths.
fn price_in_major_unit(
    dated: Option<DatedClose>,
    listing_subunit: Option<&str>,
) -> Option<DatedClose> {
    if !listing_subunit.is_some_and(crate::subunit::is_subunit_listing) {
        return dated;
    }
    dated.and_then(|d| {
        crate::subunit::from_hundredths(d.close).map(|close| DatedClose { close, ..d })
    })
}

/// Fetch the latest BASE→QUOTE exchange rate (Story 6.5, FR28) — the FX sibling of [`fetch_price`],
/// with the same error-conversion shape (and the same [`DatedClose`] shape, issue #90 part 3).
/// User-initiated only (FR65). Each adapter spells the pair in its own symbol convention and reuses
/// its latest-price wire path; `Ok(None)` when the provider has no quote for the pair (never an
/// inverted-pair guess — the app refuses honestly instead).
pub async fn fetch_fx_rate(
    provider: &Provider,
    base: &str,
    quote: &str,
    api_key: Option<&str>,
) -> Result<Option<DatedClose>, IngestionError> {
    Ok(provider.fetch_fx_rate(base, quote, api_key).await?)
}

/// `"{provider_tag}:{sha256-hex}"` — the tag as a READABLE prefix (Story 6.9, FR26: the effective
/// provider is recorded on every refreshed cell via `provenance.hash_of_dependencies`, and a
/// human must be able to read WHICH provider without reversing a hash) over each canonical year's
/// value-normalized decimals (so `"3.0"` and `"3"` hash identically — `Money`/`Decimal` value
/// equality, not byte equality). The tag also feeds the hash (Story 7.4), so two providers'
/// digests stay distinct even for identical values, and a provider switch is observable as a
/// dependency change. Format note: pre-6.9 cells hold the bare 64-char hex — their first
/// post-upgrade refresh reads as a dependency change (visible, honest, one-time).
pub fn dependency_digest(
    provider_tag: &str,
    ticker: &str,
    canonical: &CanonicalFinancials,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(provider_tag.as_bytes());
    hasher.update(b":");
    hasher.update(ticker.as_bytes());
    for year in &canonical.years {
        hasher.update(year.year.to_le_bytes());
        for field in [
            year.sales,
            year.eps,
            year.high_price,
            year.low_price,
            year.dividend_per_share,
            year.pre_tax_profit,
            year.book_value_per_share,
        ] {
            match field {
                Some(d) => {
                    hasher.update([1u8]);
                    hasher.update(d.normalize().to_string().as_bytes());
                }
                None => hasher.update([0u8]),
            }
        }
    }
    let bytes = hasher.finalize();
    let mut hex = String::with_capacity(provider_tag.len() + 1 + bytes.len() * 2);
    hex.push_str(provider_tag);
    hex.push(':');
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

/// A canned, offline provider for tests (`app` and `ingestion`): returns a fixed `RawFinancials`
/// (+ an optional latest price, Story 4.4) or a fixed [`ProviderError`], ignoring the ticker/key.
pub struct FakeProvider {
    result: Result<RawFinancials, ProviderError>,
    latest_price: Option<Decimal>,
    /// The canned trading-session date of `latest_price` (issue #72) — drives the session-dated
    /// cache tests. `None` = an undated quote (the Twelve Data `/price` shape).
    latest_session_date: Option<String>,
    /// The canned BASE→QUOTE rate `fetch_fx_rate` reports (Story 6.5) — `None` = "no quote for the
    /// pair", the honest provider answer; the canned `result`'s error still wins.
    fx_rate: Option<Decimal>,
    /// The canned trading-session date of `fx_rate` (issue #90 part 3) — drives the session-dated
    /// `fx_rates` tests, mirroring `latest_session_date`. `None` = an undated quote.
    fx_session_date: Option<String>,
    /// The canned trailing earnings per share (issue #113).
    trailing_eps: Result<TrailingEps, NoTrailingEps>,
    /// The canned company sector (issue #98) — drives the provider-fill tests.
    sector: Option<String>,
}

impl FakeProvider {
    /// A fake with no latest price (the pre-4.4 shape — existing callers keep `latest_price = None`).
    pub fn returning(result: Result<RawFinancials, ProviderError>) -> Self {
        FakeProvider {
            result,
            latest_price: None,
            latest_session_date: None,
            fx_rate: None,
            fx_session_date: None,
            trailing_eps: Err(NoTrailingEps::NotServed),
            sector: None,
        }
    }

    /// A fake that also reports a latest market price (Story 4.4 — drives the §4 zone in app tests).
    pub fn returning_with_price(
        result: Result<RawFinancials, ProviderError>,
        latest_price: Option<Decimal>,
    ) -> Self {
        FakeProvider {
            result,
            latest_price,
            latest_session_date: None,
            fx_rate: None,
            fx_session_date: None,
            trailing_eps: Err(NoTrailingEps::NotServed),
            sector: None,
        }
    }

    /// Give the fake a canned trading-session date for its latest price (issue #72 — drives the
    /// session-dated `price_history` cache tests). Builder-style so existing constructors stay intact.
    pub fn with_session_date(mut self, session_date: Option<&str>) -> Self {
        self.latest_session_date = session_date.map(str::to_string);
        self
    }

    /// Give the fake a canned FX rate (Story 6.5 — drives the fx-refresh path in `app` tests).
    /// Builder-style so the existing constructors stay untouched.
    pub fn with_fx_rate(mut self, fx_rate: Option<Decimal>) -> Self {
        self.fx_rate = fx_rate;
        self
    }

    /// Give the fake a canned trading-session date for its FX rate (issue #90 part 3 — mirrors
    /// `with_session_date`). Builder-style.
    pub fn with_fx_session_date(mut self, fx_session_date: Option<&str>) -> Self {
        self.fx_session_date = fx_session_date.map(str::to_string);
        self
    }

    /// Give the fake canned trailing earnings per share (issue #113). Builder-style.
    pub fn with_trailing_eps(mut self, trailing_eps: Result<TrailingEps, NoTrailingEps>) -> Self {
        self.trailing_eps = trailing_eps;
        self
    }

    /// Give the fake a canned company sector (issue #98 — drives the provider-fill tests).
    pub fn with_sector(mut self, sector: Option<&str>) -> Self {
        self.sector = sector.map(str::to_string);
        self
    }
}

impl MarketDataProvider for FakeProvider {
    async fn fetch_fundamentals(
        &self,
        _ticker: &str,
        _api_key: Option<&str>,
    ) -> Result<RawFetch, ProviderError> {
        self.result.clone().map(|financials| RawFetch {
            financials,
            latest_price: self.latest_price,
            latest_session_date: self.latest_session_date.clone(),
            trailing_eps: self.trailing_eps.clone(),
            interim: Vec::new(),
            sector: self.sector.clone(),
            company: crate::provider::Company::default(),
        })
    }

    async fn fetch_latest_price(
        &self,
        _ticker: &str,
        _api_key: Option<&str>,
    ) -> Result<Option<DatedClose>, ProviderError> {
        // Mirror the canned result's success/failure, handing back the configured latest price with
        // its canned session date (issue #72).
        self.result.clone().map(|_| {
            self.latest_price.map(|close| DatedClose {
                close,
                session_date: self.latest_session_date.clone(),
            })
        })
    }

    async fn fetch_fx_rate(
        &self,
        _base: &str,
        _quote: &str,
        _api_key: Option<&str>,
    ) -> Result<Option<DatedClose>, ProviderError> {
        // Mirror the canned result's success/failure, handing back the configured FX rate + its
        // canned session date (`None` rate = the provider has no quote for the pair; issue #90
        // part 3 for the date).
        self.result.clone().map(|_| {
            self.fx_rate.map(|close| DatedClose {
                close,
                session_date: self.fx_session_date.clone(),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use steadyinvest_core::normalize::{RawAmount, RawYear};

    // ── Story 6.9 — declared capabilities + pacing (FR26/FR27) ──

    #[test]
    fn twelvedata_declares_no_fundamentals_and_everything_else_serves_all() {
        assert!(!supports("twelvedata", FieldKind::Fundamentals));
        assert!(supports("twelvedata", FieldKind::Price));
        assert!(supports("twelvedata", FieldKind::Fx));
        for field in [FieldKind::Price, FieldKind::Fundamentals, FieldKind::Fx] {
            assert!(supports("eodhd", field));
            assert!(supports("fake", field));
            assert!(!supports("unknown", field), "unknown tags support nothing");
        }
    }

    #[test]
    fn declared_pacing_matches_the_documented_tiers() {
        use std::time::Duration;
        assert_eq!(
            min_request_interval("twelvedata"),
            Duration::from_millis(7500),
            "free tier: 8 requests/minute"
        );
        assert_eq!(min_request_interval("eodhd"), Duration::from_secs(1));
        assert_eq!(min_request_interval("fake"), Duration::ZERO);
        assert_eq!(min_request_interval("unknown"), Duration::ZERO);
    }

    fn raw(value: &str) -> RawFinancials {
        let amt = |v: &str| {
            Some(RawAmount {
                value: Decimal::from_str_exact(v).unwrap(),
                currency: "USD".into(),
            })
        };
        RawFinancials {
            native_currency: "USD".into(),
            years: vec![RawYear {
                sales: amt(value),
                eps: amt("1"),
                high_price: amt("20"),
                low_price: amt("10"),
                ..RawYear::empty(2024)
            }],
            splits: vec![],
        }
    }

    #[tokio::test]
    async fn fetch_canonical_normalizes_and_digests_a_fake_provider() {
        let provider = Provider::Fake(FakeProvider::returning(Ok(raw("100"))));
        let fetched = fetch_canonical(&provider, "AAPL.US", Some("key"))
            .await
            .expect("fake fetch normalizes");
        assert_eq!(fetched.canonical.years.len(), 1);
        assert_eq!(fetched.canonical.years[0].sales, Some(Decimal::from(100)));
        assert_eq!(
            fetched.digest,
            format!("fake:{}", &fetched.digest["fake:".len()..]),
            "the effective provider is a READABLE digest prefix (FR26)"
        );
        assert_eq!(
            fetched.digest.len(),
            "fake:".len() + 64,
            "tag + ':' + sha-256 hex"
        );
    }

    #[tokio::test]
    async fn digest_is_value_normalized_not_byte_sensitive() {
        // "100" vs "100.00" are the same value → identical digest.
        let a = Provider::Fake(FakeProvider::returning(Ok(raw("100"))));
        let b = Provider::Fake(FakeProvider::returning(Ok(raw("100.00"))));
        let da = fetch_canonical(&a, "AAPL.US", Some("k"))
            .await
            .unwrap()
            .digest;
        let db = fetch_canonical(&b, "AAPL.US", Some("k"))
            .await
            .unwrap()
            .digest;
        assert_eq!(da, db);
    }

    #[tokio::test]
    async fn provider_error_propagates_as_ingestion_error() {
        let provider = Provider::Fake(FakeProvider::returning(Err(
            ProviderError::InvalidOrAbsentKey,
        )));
        let err = fetch_canonical(&provider, "AAPL.US", None)
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            IngestionError::Provider(ProviderError::InvalidOrAbsentKey)
        ));
    }

    #[tokio::test]
    async fn fetch_canonical_threads_the_fake_latest_price_without_touching_the_digest() {
        // Story 4.4: a settable `latest_price` rides `fetch_canonical` → `FetchedFinancials`,
        // untouched by `normalize` and EXCLUDED from the dependency digest (a moving close must not
        // churn the hash). Exercises `FakeProvider::returning_with_price` end-to-end.
        let price = Decimal::from(42);
        let with_price = Provider::Fake(FakeProvider::returning_with_price(
            Ok(raw("100")),
            Some(price),
        ));
        let fetched = fetch_canonical(&with_price, "AAPL.US", Some("key"))
            .await
            .unwrap();
        assert_eq!(fetched.latest_price, Some(price));

        // The default fake carries no price → `None` (the pre-4.4 shape).
        let no_price = Provider::Fake(FakeProvider::returning(Ok(raw("100"))));
        let plain = fetch_canonical(&no_price, "AAPL.US", Some("key"))
            .await
            .unwrap();
        assert_eq!(plain.latest_price, None);

        // Same canonical financials → same digest, regardless of `latest_price`.
        assert_eq!(fetched.digest, plain.digest);
    }

    #[tokio::test]
    async fn fetch_fx_rate_dispatches_and_mirrors_provider_errors() {
        // Story 6.5: the FX sibling of `fetch_price` — the enum dispatch + the wrapper's
        // error-conversion shape, driven through the fake.
        let rate = Decimal::from_str_exact("0.9312").unwrap();
        let ok = Provider::Fake(FakeProvider::returning(Ok(raw("100"))).with_fx_rate(Some(rate)));
        assert_eq!(
            fetch_fx_rate(&ok, "EUR", "CHF", Some("k")).await.unwrap(),
            Some(DatedClose {
                close: rate,
                session_date: None
            })
        );

        // A fake without a canned rate = the provider has no quote for the pair → Ok(None).
        let none = Provider::Fake(FakeProvider::returning(Ok(raw("100"))));
        assert_eq!(
            fetch_fx_rate(&none, "EUR", "CHF", Some("k")).await.unwrap(),
            None
        );

        // A provider failure propagates as an IngestionError, exactly like `fetch_price`.
        let err = Provider::Fake(
            FakeProvider::returning(Err(ProviderError::InvalidOrAbsentKey))
                .with_fx_rate(Some(rate)),
        );
        assert!(matches!(
            fetch_fx_rate(&err, "EUR", "CHF", None).await.unwrap_err(),
            IngestionError::Provider(ProviderError::InvalidOrAbsentKey)
        ));
    }

    /// Issue #90 (part 3): a canned FX session date rides through `fetch_fx_rate`, exactly like
    /// `latest_session_date` does for `fetch_price` (issue #72).
    #[tokio::test]
    async fn fetch_fx_rate_carries_the_canned_session_date() {
        let rate = Decimal::from_str_exact("0.9312").unwrap();
        let dated = Provider::Fake(
            FakeProvider::returning(Ok(raw("100")))
                .with_fx_rate(Some(rate))
                .with_fx_session_date(Some("2026-07-03")),
        );
        assert_eq!(
            fetch_fx_rate(&dated, "EUR", "CHF", Some("k"))
                .await
                .unwrap(),
            Some(DatedClose {
                close: rate,
                session_date: Some("2026-07-03".to_string())
            })
        );
    }

    #[tokio::test]
    async fn fetch_price_returns_the_latest_price_and_mirrors_provider_errors() {
        // Issue #50: the price-only path returns the latest close (no fundamentals/normalize/digest).
        // Issue #72: the close rides with its session date (here canned via the fake).
        let price = Decimal::from(42);
        let ok = Provider::Fake(
            FakeProvider::returning_with_price(Ok(raw("100")), Some(price))
                .with_session_date(Some("2026-07-03")),
        );
        assert_eq!(
            fetch_price(&ok, "AAPL.US", Some("k"), None).await.unwrap(),
            Some(DatedClose {
                close: price,
                session_date: Some("2026-07-03".to_string()),
            })
        );
        // An undated fake (Twelve Data `/price` shape) → the close with `session_date: None`.
        let undated = Provider::Fake(FakeProvider::returning_with_price(
            Ok(raw("100")),
            Some(price),
        ));
        assert_eq!(
            fetch_price(&undated, "AAPL.US", Some("k"), None)
                .await
                .unwrap()
                .and_then(|d| d.session_date),
            None
        );

        // A provider failure (e.g. an unauthenticated request) propagates as an IngestionError.
        let err = Provider::Fake(FakeProvider::returning_with_price(
            Err(ProviderError::InvalidOrAbsentKey),
            Some(price),
        ));
        assert!(matches!(
            fetch_price(&err, "AAPL.US", None, None).await.unwrap_err(),
            IngestionError::Provider(ProviderError::InvalidOrAbsentKey)
        ));
    }

    // ── Owner decision 2026-10-01 — a listing in hundredths is converted, at the fetch ──

    fn london(code: &str) -> RawFinancials {
        let amt = |v: &str, c: &str| {
            Some(RawAmount {
                value: Decimal::from_str_exact(v).unwrap(),
                currency: c.into(),
            })
        };
        RawFinancials {
            native_currency: code.into(),
            years: vec![RawYear {
                sales: amt("5000000000", "GBP"),
                eps: amt("0.45", "GBP"),
                // A statement row with no `currency_symbol`: the adapter labels it with the
                // listing code (PR #291 review).
                net_profit: amt("4000000000", code),
                high_price: amt("1234.5", code),
                low_price: amt("987", code),
                ..RawYear::empty(2024)
            }],
            splits: vec![],
        }
    }

    #[tokio::test]
    async fn a_pence_listing_reaches_the_app_in_pounds_with_its_record() {
        let d = |s: &str| Decimal::from_str_exact(s).unwrap();
        let trailing = TrailingEps {
            value: d("0.47"),
            sales: d("5000000000"),
            currency: "GBP".to_string(),
            period_start: jiff::civil::date(2025, 7, 1),
            period_end: jiff::civil::date(2026, 6, 30),
        };
        let provider = Provider::Fake(
            FakeProvider::returning_with_price(Ok(london("GBX")), Some(d("1250.5")))
                .with_trailing_eps(Ok(trailing.clone())),
        );
        let fetched = fetch_canonical(&provider, "ULVR.LSE", Some("k"))
            .await
            .unwrap();
        assert_eq!(fetched.native_currency, "GBP");
        assert_eq!(fetched.listing_subunit.as_deref(), Some("GBX"));
        assert_eq!(fetched.latest_price, Some(d("12.505")));
        let facts = fetched.market_facts(&Timestamp("2026-10-03T10:00:00Z".to_string()));
        let price = facts.price.expect("a price");
        assert_eq!(
            (price.value, price.currency.as_str()),
            (Money::from(d("12.505")), "GBP"),
            "in pounds, like its currency"
        );
        assert_eq!(price.provider.as_deref(), Some("fake"));
        let eps = facts.trailing_eps.expect("a trailing EPS");
        assert_eq!(
            (eps.period_start.as_str(), eps.period_end.as_str()),
            ("2025-07-01", "2026-06-30")
        );
        assert_eq!(
            (eps.currency.as_str(), eps.provider.as_str()),
            ("GBP", "fake")
        );
        assert_eq!(
            fetched.trailing_eps,
            Ok(trailing),
            "a fundamental: never divided"
        );
        let y = &fetched.canonical.years[0];
        assert_eq!(y.high_price, Some(d("12.345")));
        assert_eq!(y.low_price, Some(d("9.87")));
        assert_eq!(y.eps, Some(d("0.45")));
        // The statements in pounds are no longer « another currency » than the listing — nor is
        // a row that stated no currency (relabelled GBP, never divided, PR #291 review).
        assert!(fetched.reported_currencies.is_empty());
        assert!(
            fetched.canonical.findings.is_empty(),
            "no currency_mismatch: {:?}",
            fetched.canonical.findings
        );

        // A listing in pounds is served as is, and says so.
        let pounds = Provider::Fake(FakeProvider::returning_with_price(
            Ok(london("GBP")),
            Some(d("12.5")),
        ));
        let fetched = fetch_canonical(&pounds, "X.LSE", Some("k")).await.unwrap();
        assert_eq!(fetched.listing_subunit, None);
        assert_eq!(fetched.latest_price, Some(d("12.5")));
        assert_eq!(fetched.canonical.years[0].high_price, Some(d("1234.5")));
    }

    #[tokio::test]
    async fn the_price_only_path_converts_on_the_recorded_listing_code() {
        let d = |s: &str| Decimal::from_str_exact(s).unwrap();
        let provider = Provider::Fake(
            FakeProvider::returning_with_price(Ok(raw("100")), Some(d("1250.5")))
                .with_session_date(Some("2026-09-30")),
        );
        for code in ["GBX", "GBp", "ZAc", "ILA"] {
            let got = fetch_price(&provider, "ULVR.LSE", Some("k"), Some(code))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(got.close, d("12.505"), "{code}");
            assert_eq!(got.session_date.as_deref(), Some("2026-09-30"));
        }
        for code in [None, Some("GBP"), Some("gbx")] {
            let got = fetch_price(&provider, "ULVR.LSE", Some("k"), code)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(got.close, d("1250.5"), "{code:?}");
        }
    }

    #[test]
    fn reported_currencies_name_the_years_reported_in_another_currency() {
        use steadyinvest_core::normalize::{RawAmount, RawFinancials, RawYear};
        let amt = |c: &str| {
            Some(RawAmount {
                value: rust_decimal::Decimal::new(1, 0),
                currency: c.to_string(),
            })
        };
        let raw = RawFinancials {
            native_currency: "CHF".to_string(),
            years: vec![
                RawYear {
                    sales: amt("USD"),
                    high_price: amt("CHF"),
                    ..RawYear::empty(2023)
                },
                RawYear {
                    sales: amt("CHF"),
                    ..RawYear::empty(2024)
                },
            ],
            splits: vec![],
        };
        assert_eq!(reported_currencies(&raw), vec![(2023, "USD".to_string())]);
    }
}
