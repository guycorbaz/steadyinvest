//! EODHD adapter (https://eodhd.com) — CH/EU+US coverage. Story 3.1, first adapter.
//!
//! Three endpoints feed one [`RawFinancials`]:
//! - `/fundamentals/{ticker}` → currency, per-fiscal-year income statement / balance sheet / cash
//!   flow (the fiscal-year end dates, the figures, and the reported diluted EPS computed from them);
//! - `/eod/{ticker}` (daily OHLC) → each fiscal year's high/low, reduced from the daily bars;
//! - `/splits/{ticker}` → the split history that rebases those raw bars (issue #217).
//!
//! The **pure mapping** [`map_eodhd`] (no I/O) is the CI-tested heart; the HTTP layer is thin
//! (shared with Twelve Data via [`crate::adapters::common`]) and validated by a manual GO/NO-GO
//! with a real key (no network in CI). The assumed JSON shape follows EODHD's documented
//! structure — the manual run confirms fidelity to a live response.

use std::collections::BTreeMap;

use jiff::{ZonedDateTime, civil::Date};
use reqwest::Client;
use rust_decimal::Decimal;
use serde_json::Value;
use steadyinvest_core::normalize::{RawAmount, RawFinancials, RawYear};

use crate::adapters::common::{
    DatedSplit, FiscalCalendar, bar_date_span, build_client, cap_detail, dec, fiscal_label,
    fiscal_label_of_key, fiscal_year_end_month, get_json, rebase_price, reduce_high_low_fiscal,
    year_of_date_key,
};
use crate::error::ProviderError;
use crate::interim::{ReportedPeriod, measure_periods, trailing_eps};
use crate::meter::{CallMeter, FUNDAMENTALS_CALLS, OTHER_CALLS};
use crate::pace::Pacer;
use crate::provider::{
    Company, DatedClose, MarketDataProvider, RawFetch, SessionClose, SplitEntry,
};
use std::sync::Arc;

const DEFAULT_BASE_URL: &str = "https://eodhd.com/api";

/// The EODHD HTTP adapter. `base_url` is injectable so tests / a mock can point elsewhere.
/// Every request waits for its turn at the [`Pacer`] (E03-REQ-08) and is counted there by the
/// [`CallMeter`] (E04-REQ-10). A clone stays in the same line.
#[derive(Clone)]
pub struct EodhdProvider {
    http: Client,
    base_url: String,
    pacer: Arc<Pacer>,
    meter: Option<Arc<dyn CallMeter>>,
}

impl EodhdProvider {
    /// A provider against the live EODHD API.
    pub fn new() -> Self {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    /// A provider against an arbitrary base URL (a mock server in an integration test).
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        EodhdProvider {
            http: build_client(),
            base_url: base_url.into(),
            pacer: Arc::new(Pacer::eodhd()),
            meter: None,
        }
    }

    /// The same provider, in the line of `pacer`: one pacer for every EODHD request of a server.
    pub fn with_pacer(self, pacer: Arc<Pacer>) -> Self {
        Self { pacer, ..self }
    }

    /// The same provider in the same line, whose requests `meter` counts.
    pub fn with_meter(self, meter: Arc<dyn CallMeter>) -> Self {
        let meter = Some(meter);
        Self { meter, ..self }
    }

    /// One request of this many calls, in its turn. It leaves only when the calls that complete the
    /// same work, `then`, fit in the budget as well. What the provider says of its limit is
    /// recorded before the next request asks whether it may leave.
    async fn get(
        &self,
        url: &str,
        ticker: &str,
        calls: u32,
        then: u32,
    ) -> Result<Value, ProviderError> {
        let admitted = async {
            match &self.meter {
                Some(meter) => meter.admit(calls, then).await,
                None => Ok(()),
            }
        };
        let request = async {
            let answer = get_json(&self.http, url, ticker).await;
            if let (Err(ProviderError::Quota { .. }), Some(meter)) = (&answer, &self.meter) {
                meter.limit_reached().await;
            }
            answer
        };
        let cut = |e: &ProviderError| matches!(e, ProviderError::TimedOut);
        let own = self.meter.as_ref().and_then(|meter| meter.pause());
        self.pacer.paced_after(own, admitted, request, cut).await
    }
}

impl EodhdProvider {
    /// The last close as traded (AD-11), from ONE request for the bars since `from`
    /// (`YYYY-MM-DD`) — the "Refresh price" of a study (E03-REQ-27). No split history is read:
    /// splits belong to the nightly run.
    pub async fn fetch_last_close(
        &self,
        ticker: &str,
        api_key: Option<&str>,
        from: &str,
    ) -> Result<Option<DatedClose>, ProviderError> {
        let token = api_key.ok_or(ProviderError::InvalidOrAbsentKey)?;
        let eod_url = format!(
            "{}/eod/{ticker}?api_token={token}&period=d&fmt=json&order=a&from={from}",
            self.base_url
        );
        let prices = self.get(&eod_url, ticker, OTHER_CALLS, 0).await?;
        Ok(latest_eod_close(&prices))
    }

    /// The closes as traded (AD-11) of every session since `from`, that day included, oldest
    /// first, from ONE request (E04-REQ-04).
    pub async fn fetch_closes(
        &self,
        ticker: &str,
        api_key: Option<&str>,
        from: Date,
    ) -> Result<Vec<SessionClose>, ProviderError> {
        let token = api_key.ok_or(ProviderError::InvalidOrAbsentKey)?;
        let eod_url = format!(
            "{}/eod/{ticker}?api_token={token}&period=d&fmt=json&order=a&from={from}",
            self.base_url
        );
        let prices = self.get(&eod_url, ticker, OTHER_CALLS, 0).await?;
        eod_closes(&prices)
    }

    /// The whole split feed of a security, oldest first, from ONE request (E04-REQ-22). It leaves
    /// only when the daily budget holds the request for a price after it too, if `with_price`.
    pub async fn fetch_splits(
        &self,
        ticker: &str,
        api_key: Option<&str>,
        with_price: bool,
    ) -> Result<Vec<SplitEntry>, ProviderError> {
        let token = api_key.ok_or(ProviderError::InvalidOrAbsentKey)?;
        let then = if with_price { OTHER_CALLS } else { 0 };
        let body = self.split_feed(ticker, token, then).await?;
        split_entries(&body)
    }

    async fn split_feed(
        &self,
        ticker: &str,
        token: &str,
        then: u32,
    ) -> Result<Value, ProviderError> {
        let splits_url = format!(
            "{}/splits/{ticker}?api_token={token}&fmt=json&from=1900-01-01",
            self.base_url
        );
        self.get(&splits_url, ticker, OTHER_CALLS, then).await
    }

    /// The answers that describe a company, read but not mapped: the caller first decides which
    /// entries of the split feed rebase the prices (E04-REQ-26).
    pub async fn fetch_company(
        &self,
        ticker: &str,
        api_key: Option<&str>,
    ) -> Result<RawCompany, ProviderError> {
        let [fundamentals, prices, splits] = self.company_answers(ticker, api_key).await?;
        Ok(RawCompany {
            splits: split_entries(&splits).map_err(split_history_failure)?,
            fundamentals,
            prices,
        })
    }

    /// The answers that describe a company without its split feed, which the same run has read
    /// already: the fundamentals (10 calls), then the daily prices that give the yearly highs and
    /// lows (1 call). The fundamentals leave only when both fit in the daily budget (E04-REQ-12).
    pub async fn fetch_statements(
        &self,
        ticker: &str,
        api_key: Option<&str>,
    ) -> Result<RawCompany, ProviderError> {
        let token = api_key.ok_or(ProviderError::InvalidOrAbsentKey)?;
        let fundamentals_url = format!(
            "{}/fundamentals/{ticker}?api_token={token}&fmt=json",
            self.base_url
        );
        let eod_url = format!(
            "{}/eod/{ticker}?api_token={token}&period=d&fmt=json&order=a",
            self.base_url
        );
        let fundamentals = self
            .get(&fundamentals_url, ticker, FUNDAMENTALS_CALLS, OTHER_CALLS)
            .await?;
        let prices = self.get(&eod_url, ticker, OTHER_CALLS, 0).await?;
        Ok(RawCompany {
            fundamentals,
            prices,
            splits: Vec::new(),
        })
    }

    /// The fundamentals, the daily prices and the split feed, in that order.
    async fn company_answers(
        &self,
        ticker: &str,
        api_key: Option<&str>,
    ) -> Result<[Value; 3], ProviderError> {
        // EODHD requires a token; `demo` works only for AAPL.US. A keyless request is unauthenticated.
        let token = api_key.ok_or(ProviderError::InvalidOrAbsentKey)?;
        let fundamentals_url = format!(
            "{}/fundamentals/{ticker}?api_token={token}&fmt=json",
            self.base_url
        );
        let eod_url = format!(
            "{}/eod/{ticker}?api_token={token}&period=d&fmt=json&order=a",
            self.base_url
        );
        let fundamentals = self
            .get(
                &fundamentals_url,
                ticker,
                FUNDAMENTALS_CALLS,
                2 * OTHER_CALLS,
            )
            .await?;
        let prices = self.get(&eod_url, ticker, OTHER_CALLS, OTHER_CALLS).await?;
        // Issue #217: the split history lives on its own endpoint (the fundamentals block carries
        // only the LAST split). It rebases the raw price bars into today's shares — the per-share
        // fundamentals EODHD serves are already restated.
        // G1 H (#237, owner decision 10): a failed split request stays a HARD failure — the prices
        // cannot be put at today's share scale without it — but it is NAMED as the split history's
        // (a 403 plan without `/splits`, a 429, a network cut), never passed off as a fundamentals
        // or prices failure. The three requests share this job's single pacing slot (the worker's
        // `pace` + one quota retry, both keyed off `ProviderError::root_cause`).
        let splits = self
            .split_feed(ticker, token, 0)
            .await
            .map_err(split_history_failure)?;
        Ok([fundamentals, prices, splits])
    }
}

/// The answers of one fetch of a company, with the entries of its split feed.
#[derive(Debug, Clone)]
pub struct RawCompany {
    fundamentals: Value,
    prices: Value,
    /// Every entry of the feed, oldest first, those dated in the future included.
    pub splits: Vec<SplitEntry>,
}

impl RawCompany {
    /// PURE: the figures of the company, its prices rebased by `accepted` alone, not by the feed
    /// (E04-REQ-26). A split dated after `fetch_day` ([`fetch_day_at`]) has not happened: it
    /// applies later.
    pub fn map(
        &self,
        accepted: &[SplitEntry],
        fetch_day: Date,
        ticker: &str,
    ) -> Result<RawFetch, ProviderError> {
        let mut history: Vec<DatedSplit> = accepted
            .iter()
            .filter(|s| s.date <= fetch_day)
            .map(|s| DatedSplit {
                date: iso_date(s.date),
                numerator: s.new_shares,
                denominator: s.old_shares,
            })
            .collect();
        history.sort_by(|a, b| a.date.cmp(&b.date));
        map_with_splits(
            &self.fundamentals,
            &self.prices,
            &history,
            fetch_day,
            ticker,
        )
    }
}

impl Default for EodhdProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl MarketDataProvider for EodhdProvider {
    async fn fetch_fundamentals(
        &self,
        ticker: &str,
        api_key: Option<&str>,
    ) -> Result<RawFetch, ProviderError> {
        let [fundamentals, prices, splits] = self.company_answers(ticker, api_key).await?;
        // G1 H review: the fetch day bounds the split history (a split dated after it is refused).
        // Read here, in the I/O shell (G1 final review L11: the LOCAL calendar, [`fetch_day_at`]);
        // the mapping below stays pure and takes the instant as a parameter.
        map_fetch(
            &fundamentals,
            &prices,
            &splits,
            &ZonedDateTime::now(),
            ticker,
        )
    }

    async fn fetch_latest_price(
        &self,
        ticker: &str,
        api_key: Option<&str>,
    ) -> Result<Option<DatedClose>, ProviderError> {
        // Issue #50: hit ONLY `/eod` (no `/fundamentals`) — works on the free EODHD tier, which
        // allows EOD but 403s fundamentals. The series is `order=a`, so the last bar is the latest.
        let token = api_key.ok_or(ProviderError::InvalidOrAbsentKey)?;
        let eod_url = format!(
            "{}/eod/{ticker}?api_token={token}&period=d&fmt=json&order=a",
            self.base_url
        );
        let prices = self.get(&eod_url, ticker, OTHER_CALLS, OTHER_CALLS).await?;
        // G1 final review (G3 #3): the holdings refresh writes the same `current_price` the study
        // fetch writes — in TODAY's shares. The raw last close is pre-split when a split falls
        // after the last bar (today's split, a lagging series), and would overwrite the rebased
        // price the study fetch stored. So the split history is read here too; a failed split
        // request is a named failure (the price is refused with its cause, never served raw).
        let splits = self
            .split_feed(ticker, token, 0)
            .await
            .map_err(split_history_failure)?;
        latest_close_in_todays_shares(&prices, &splits, &ZonedDateTime::now())
    }

    async fn fetch_fx_rate(
        &self,
        base: &str,
        quote: &str,
        api_key: Option<&str>,
    ) -> Result<Option<DatedClose>, ProviderError> {
        // Story 6.5 (FR28): EODHD serves FX pairs on the SAME `/eod` endpoint as equities, under the
        // symbol `"{base}{quote}.FOREX"` (e.g. `EURCHF.FOREX`); the latest EOD close IS the rate.
        // So this is exactly a one-line symbol-format + delegate — the HTTP call, status
        // classification and exact-decimal parse ([`latest_eod_close`]) are the already-tested
        // `fetch_latest_price` path, never duplicated (NFR-S1 stays in one place). It also inherits
        // the #50 property: `/eod`-only, so it works on the free tier that 403s `/fundamentals`.
        // Issue #90 (part 3): the bar's `date` rides along too, same as the price path.
        // G1 final review: NOT through `fetch_latest_price` any more — a currency pair has no split
        // history, and the equity path now reads one; the rate is the raw last close.
        let token = api_key.ok_or(ProviderError::InvalidOrAbsentKey)?;
        let symbol = fx_pair_symbol(base, quote);
        let eod_url = format!(
            "{}/eod/{symbol}?api_token={token}&period=d&fmt=json&order=a",
            self.base_url
        );
        let prices = self.get(&eod_url, &symbol, OTHER_CALLS, 0).await?;
        Ok(latest_eod_close(&prices))
    }
}

/// The most recent close from the daily EOD array (Story 4.4) with its trading-session `date` (issue
/// #72). The series is requested `order=a` (ascending), so the **last** bar is today's; we read its
/// `close` (raw — comparable to the §4 forecast band, which is in present price terms) and its `date`
/// (the real EOD session date, used to key the confront cache). `None` when the array is empty or the
/// last bar has no `close`.
pub fn latest_eod_close(prices: &Value) -> Option<DatedClose> {
    let bars = prices.as_array()?;
    let last = bars.last()?;
    let close = dec(last.get("close"))?;
    let session_date = last.get("date").and_then(Value::as_str).map(str::to_string);
    Some(DatedClose {
        close,
        session_date,
    })
}

/// PURE: each bar's `close` with its session, oldest first. The field is the price as traded;
/// `adjusted_close` beside it is rescaled by later splits and dividends and is never read (AD-11).
/// A bar without a positive close or a readable date states no close: it is absent, not zero. A
/// body that is no list, or whose bars all fail so, is unreadable.
pub fn eod_closes(prices: &Value) -> Result<Vec<SessionClose>, ProviderError> {
    let bars = prices.as_array().ok_or_else(|| ProviderError::Parse {
        detail: "the daily prices are not a list".to_string(),
    })?;
    let closes: BTreeMap<Date, Decimal> = bars
        .iter()
        .filter_map(|bar| {
            let session = Date::strptime("%Y-%m-%d", bar.get("date")?.as_str()?).ok()?;
            let close = dec(bar.get("close")).filter(|c| *c > Decimal::ZERO)?;
            Some((session, close))
        })
        .collect();
    if closes.is_empty() && !bars.is_empty() {
        return Err(ProviderError::Parse {
            detail: "no daily price has a date and a close".to_string(),
        });
    }
    let closes = closes.into_iter();
    Ok(closes
        .map(|(session, close)| SessionClose { session, close })
        .collect())
}

/// PURE: [`latest_eod_close`] brought into TODAY's shares by the splits dated after its bar (G1
/// final review M2) — the same per-bar rule as the yearly high/low ([`rebase_price`]: 4 dp whenever
/// a split applies, the served close untouched otherwise). Absent (`None`), never wrong: a last bar
/// whose date is not a readable `YYYY-MM-DD` while a split history exists cannot be placed against
/// it (the bars' own rule, `year_of_date_key`), and a rebase that overflows is withheld. The
/// session date rides on unchanged.
fn latest_eod_close_rebased(prices: &Value, splits: &[DatedSplit]) -> Option<DatedClose> {
    let dated = latest_eod_close(prices)?;
    if splits.is_empty() {
        return Some(dated);
    }
    let date = dated
        .session_date
        .as_deref()
        .filter(|d| year_of_date_key(d).is_some())?;
    let close = rebase_price(dated.close, date, splits)?;
    Some(DatedClose { close, ..dated })
}

/// PURE: the holdings refresh's price (G3 #3) — the last close in today's shares, the split
/// history read and bounded exactly as the study fetch reads it; an unreadable history is the
/// named split-history failure.
fn latest_close_in_todays_shares(
    prices: &Value,
    splits: &Value,
    now: &ZonedDateTime,
) -> Result<Option<DatedClose>, ProviderError> {
    let history = map_split_history(splits, fetch_day_at(now)).map_err(split_history_failure)?;
    Ok(latest_eod_close_rebased(prices, &history))
}

/// PURE: the three bodies of a study fetch → [`RawFetch`], at the instant `now` (the I/O shell
/// passes the wall clock; a test passes a fixed instant — so the fetch-day bound is tested where
/// it is used, G3 #7).
fn map_fetch(
    fundamentals: &Value,
    prices: &Value,
    splits: &Value,
    now: &ZonedDateTime,
    ticker: &str,
) -> Result<RawFetch, ProviderError> {
    let fetch_day = fetch_day_at(now);
    let history = map_split_history(splits, fetch_day).map_err(split_history_failure)?;
    map_with_splits(fundamentals, prices, &history, fetch_day, ticker)
}

/// PURE: the two bodies and the splits that apply → [`RawFetch`].
fn map_with_splits(
    fundamentals: &Value,
    prices: &Value,
    split_history: &[DatedSplit],
    fetch_day: Date,
    ticker: &str,
) -> Result<RawFetch, ProviderError> {
    let financials = map_financials(fundamentals, prices, split_history, ticker)?;
    // Story 4.4: the latest `/eod` close (the series is `order=a`, so the last bar is the most
    // recent) is the present market price for the §4 zone marker — `None` if the series is empty.
    // Issue #72: the bar carries its session `date`, threaded on for the confront cache key.
    // G1 final review M2: rebased into today's shares like every bar the yearly high/low come
    // from — a split effective after the last bar (today's split, a lagging series) otherwise
    // paired a pre-split price with the restated per-share figures.
    let dated = latest_eod_close_rebased(prices, split_history);
    let latest_price = dated.as_ref().map(|d| d.close);
    let latest_session_date = dated.and_then(|d| d.session_date);
    // Issue #113: the trailing earnings per share, from measured interim periods (AD-4) — never
    // `Highlights.EarningsShare`, whose period and currency EODHD does not state, nor `epsActual`.
    let yearly = reported_periods(fundamentals, "yearly");
    let interim = measure_periods(&yearly, &reported_periods(fundamentals, "quarterly"));
    let trailing_eps = trailing_eps(&yearly, &interim, fetch_day);
    // Issue #98 (FR48): the company's sector — `General::Sector`, already in the fundamentals
    // response (no extra call). Trimmed; an empty/absent field is an honest `None`.
    let sector = fundamentals
        .pointer("/General/Sector")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let general = |field: &str| {
        fundamentals
            .pointer(&format!("/General/{field}"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let company = Company {
        name: general("Name"),
        exchange: general("Exchange"),
    };
    Ok(RawFetch {
        financials,
        latest_price,
        latest_session_date,
        trailing_eps,
        interim,
        sector,
        company,
    })
}

/// The fetch day that bounds the split history (G1 final review L11): the calendar day of `now` in
/// the user's LOCAL time.
///
/// What the bound guards: a split applied EARLY — announced, dated after the exchange's own today,
/// it would rebase every served bar (today's included) by a split that has not happened, against
/// per-share fundamentals not yet restated. EODHD dates splits and bars by the exchange's calendar,
/// which no date on the user's machine knows exactly; the bound is the best proxy, and its errors
/// fall two ways:
/// - the user's day BEHIND the exchange's → a split effective today there is REFUSED, named, until
///   the user's midnight (safe: a retry settles it). The UTC date put a Swiss user two hours behind
///   the Swiss and European exchanges every night — the L11 defect; the local date removes it (the
///   user's own exchanges share the user's calendar).
/// - the user's day AHEAD of the exchange's → the early case: a split dated the user's today is
///   accepted while the exchange is still on the eve (an American exchange, from the user's
///   midnight to New York's — six hours from Switzerland). The UTC date had the same window, four to
///   five hours long. Only a split dated that one day is concerned.
///
/// Why not the last bar's date + 1: weekends, holidays and a lagging series put the last bar days
/// behind — a split effective on Monday, fetched on Monday before its bar, would be refused (the
/// G1 H case « a past split after the last bar applies »), and the early case above is accepted
/// all the same (last bar the eve + 1 = the split day).
fn fetch_day_at(now: &ZonedDateTime) -> Date {
    now.date()
}

/// PURE: EODHD's FX pair symbol (Story 6.5, FR28) — the concatenated pair on the virtual FOREX
/// exchange, `"{base}{quote}.FOREX"` (e.g. `EURCHF.FOREX`), served by the same `/eod` endpoint as
/// an equity ticker. Per-provider pair spellings are the #70 symbol-convention class.
pub fn fx_pair_symbol(base: &str, quote: &str) -> String {
    format!("{base}{quote}.FOREX")
}

/// PURE: EODHD `/fundamentals` + `/eod` + `/splits` JSON → [`RawFinancials`]. No I/O. Missing
/// fields stay `None` (never coerced to 0). The caller passes this straight to `core::normalize`.
///
/// ssg-1.2.0 — the NAIC's figures: every year is the company's FISCAL year, labelled by the
/// calendar year its end falls in; its high and low prices are those of that fiscal year (see
/// [`crate::adapters::common::FiscalCalendar`]), and its EPS is the REPORTED diluted EPS
/// ([`reported_diluted_eps`]), never EODHD's adjusted `epsActual`.
///
/// Issue #217 — share splits: EODHD serves the daily price bars RAW, and its balance-sheet share
/// counts (behind the derived EPS, dividend and book value per share) are taken as restated into
/// today's shares (the G5 assumption). So the split history adjusts the price bars here, and the
/// returned `splits` stay EMPTY: `normalize` must not rebase the per-share figures a second time.
/// `fetch_day` (the user's local calendar day, [`fetch_day_at`]) bounds the split history: a
/// split dated after it is refused.
pub fn map_eodhd(
    fundamentals: &Value,
    prices: &Value,
    splits: &Value,
    fetch_day: Date,
    ticker: &str,
) -> Result<RawFinancials, ProviderError> {
    // An unreadable split history fails the whole mapping, named (G1 H) — never « no splits ».
    let history = map_split_history(splits, fetch_day).map_err(split_history_failure)?;
    map_financials(fundamentals, prices, &history, ticker)
}

/// PURE: [`map_eodhd`] with the splits that apply, oldest first.
fn map_financials(
    fundamentals: &Value,
    prices: &Value,
    split_history: &[DatedSplit],
    ticker: &str,
) -> Result<RawFinancials, ProviderError> {
    let currency = fundamentals
        .pointer("/General/CurrencyCode")
        .and_then(Value::as_str)
        .ok_or_else(|| ProviderError::Parse {
            detail: format!("missing General.CurrencyCode for {ticker}"),
        })?
        .to_string();

    let income = obj(fundamentals.pointer("/Financials/Income_Statement/yearly"));
    let balance = obj(fundamentals.pointer("/Financials/Balance_Sheet/yearly"));
    let cash_flow = obj(fundamentals.pointer("/Financials/Cash_Flow/yearly"));

    // ssg-1.2.0 — the fiscal calendar: the fiscal-year end dates the INCOME STATEMENT reports (the
    // statement of the year's sales and EPS). G3: never the balance sheet's or cash flow's dates as
    // well — one stray date there would cut a phantom boundary into a fiscal year and leave it a
    // few days of prices. `Earnings.Annual` is no longer read: its `epsActual` is the ADJUSTED EPS.
    let fiscal_ends: Vec<Date> = income
        .keys()
        .filter_map(|key| Date::strptime("%Y-%m-%d", key.get(0..10)?).ok())
        .collect();
    let calendar = FiscalCalendar::new(&fiscal_ends, bar_date_span(Some(prices), "date"));

    // Per-FISCAL-year high/low reduced from the daily EOD bars (root array, `"date"`-keyed), each
    // bar first rebased into today's shares by the splits dated after it (issue #217). ssg-1.2.0:
    // a bar goes to the fiscal year whose period holds it, not to its calendar year — NVDA's
    // « 2024 » (the year ended 2024-01-28) pairs its EPS with the prices of Feb 2023 → Jan 2024.
    let (highs, lows) =
        reduce_high_low_fiscal(Some(prices), "date", split_history, calendar.as_ref());

    // Union of every fiscal year mentioned by any statement or by the prices, ascending — each
    // statement key under its fiscal label (spec §0: a first-week-of-January end is the previous
    // year's), the same label the prices are reduced under.
    let mut years_set: BTreeMap<i32, ()> = BTreeMap::new();
    for key in income.keys().chain(balance.keys()).chain(cash_flow.keys()) {
        if let Some(y) = fiscal_label_of_key(key) {
            years_set.insert(y, ());
        }
    }
    for y in highs.keys().chain(lows.keys()) {
        years_set.insert(*y, ());
    }

    let amount = |d: Option<Decimal>| {
        d.map(|value| RawAmount {
            value,
            currency: currency.clone(),
        })
    };
    // FR5 / FR10 (project review 2026-10-01): a statement row may report its OWN currency
    // (`currency_symbol` — a company listed in CHF that reports in USD). Its amounts carry that
    // currency, so `normalize`'s `currency_mismatch` sees the difference instead of a USD figure
    // labelled CHF; without the field, the listing currency as before. Prices stay in the listing
    // currency (the `/eod` series).
    let stmt_amount = |row: Option<&Value>, d: Option<Decimal>| {
        let row_currency = row.and_then(row_currency);
        d.map(|value| RawAmount {
            value,
            currency: row_currency.unwrap_or_else(|| currency.clone()),
        })
    };

    let years = years_set
        .keys()
        .map(|&y| {
            let inc = year_row(income, y);
            let bal = year_row(balance, y);
            let cash = year_row(cash_flow, y);
            // The year's reported fiscal end: the latest income-statement end under its label, as
            // the statements keep it (#37) — `None` for a year no statement reports (the year in
            // progress, a price-only year).
            let reported_end = fiscal_ends
                .iter()
                .filter(|end| fiscal_label(**end) == y)
                .max()
                .copied();
            RawYear {
                year: y,
                // G3: the period's real length (a stub or transition year is not 12 months — the
                // §3 `fiscal_period_misalignment` flag); `None` without a period before it.
                period_months: reported_end
                    .zip(calendar.as_ref())
                    .and_then(|(end, cal)| cal.period_months(end)),
                fiscal_year_end_month: reported_end.map(fiscal_year_end_month),
                sales: stmt_amount(inc, field_dec(inc, "totalRevenue")),
                // ssg-1.2.0: the REPORTED diluted EPS, never `Earnings.Annual.epsActual`.
                eps: stmt_amount(inc, reported_diluted_eps(income, balance, y)),
                high_price: amount(highs.get(&y).copied()),
                low_price: amount(lows.get(&y).copied()),
                // Issue #112: per-share dividend for the fiscal year — the cash-flow `dividendsPaid`
                // (total, same yearly statement → aligned to the fiscal year, no ex-date guessing)
                // over shares outstanding. `None` when either is absent (a non-payer or a gap).
                dividend_per_share: stmt_amount(cash, dividend_per_share(cash, bal)),
                pre_tax_profit: stmt_amount(inc, field_dec(inc, "incomeBeforeTax")),
                net_profit: stmt_amount(inc, field_dec(inc, "netIncome")),
                tax_rate: None, // pre_tax_profit is reported directly → no gross-up needed
                book_value_per_share: stmt_amount(bal, book_value_per_share(bal)),
            }
        })
        .collect();

    Ok(RawFinancials {
        native_currency: currency,
        years,
        // Issue #217: the prices are already in today's shares and the per-share fundamentals come
        // restated — nothing is left for `normalize` to rebase.
        splits: Vec::new(),
    })
}

/// Any failure of the split history — the request's or the body's — under its own name (G1 H).
pub(crate) fn split_history_failure(cause: ProviderError) -> ProviderError {
    ProviderError::SplitHistory {
        cause: Box::new(cause),
    }
}

/// The `/splits/{ticker}` body is `[{ "date": "YYYY-MM-DD", "split": "num/den" }]` (e.g.
/// `"4.000000/1.000000"`, or `"1.500000/1.000000"` for a 3:2), ascending or not — sorted by date
/// here. An empty array is a company that never split.
///
/// G1 H (#237, owner decision 10): anything else is a `Parse` FAILURE, never « no splits » and
/// never a skipped row — a body that is not an array (an error object in a 200, a changed format),
/// a row without a `YYYY-MM-DD` date, a malformed or non-positive ratio. Skipping one row « with a
/// stated reason » was weighed and refused: every price before that split would still be served
/// at the wrong scale (the #217 defect itself), and the study has no channel to carry the reason
/// beside the figures it corrupts. The detail names the row, from the body only (key-free).
///
/// G1 H review — two more refusals, same strict policy:
/// - **Two rows on one date** (a duplicated 2:1 would compound into ÷4; two different ratios on
///   one day are ambiguous) — refused, never compounded nor de-duplicated by guess.
/// - **A split dated after `fetch_day`** (an announced, not-yet-effective split) — refused: applied,
///   it would rebase EVERY served bar, today's included, by a split that has not happened. The
///   bound is the FETCH DAY, not the last bar: a split effective today (or after a lagging last
///   bar) is real and must stay applied — the last-bar bound would refuse exactly that case.
fn map_split_history(body: &Value, fetch_day: Date) -> Result<Vec<DatedSplit>, ProviderError> {
    let today = iso_date(fetch_day);
    let splits = split_rows(body)?;
    if let Some(early) = splits.iter().find(|s| s.date > today) {
        let date = &early.date;
        return Err(ProviderError::Parse {
            detail: format!("split history: a split of {date}, after the fetch day {today}"),
        });
    }
    Ok(splits)
}

/// PURE: the split feed as it is, under the same rules, except that an entry dated in the future
/// is an entry like any other: it waits for a member and rebases nothing (E04-REQ-23, 25).
pub fn split_entries(body: &Value) -> Result<Vec<SplitEntry>, ProviderError> {
    split_rows(body)?
        .into_iter()
        .map(|s| {
            let date = s.date.parse().map_err(|_| ProviderError::Parse {
                detail: format!("split history: {} is not a date", s.date),
            })?;
            Ok(SplitEntry {
                date,
                new_shares: s.numerator,
                old_shares: s.denominator,
            })
        })
        .collect()
}

fn split_rows(body: &Value) -> Result<Vec<DatedSplit>, ProviderError> {
    let Some(rows) = body.as_array() else {
        return Err(ProviderError::Parse {
            detail: cap_detail(&format!("split history is not a list: {body}")),
        });
    };
    let mut out: Vec<DatedSplit> = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let bad = |what: &str| ProviderError::Parse {
            detail: cap_detail(&format!("split history row {index}: {what}: {row}")),
        };
        let date = row
            .get("date")
            .and_then(Value::as_str)
            .filter(|d| is_iso_date(d))
            .ok_or_else(|| bad("no YYYY-MM-DD date"))?;
        let (numerator, denominator) = row
            .get("split")
            .and_then(Value::as_str)
            .and_then(parse_split_ratio)
            .ok_or_else(|| bad("malformed ratio"))?;
        if out.iter().any(|s| s.date == date) {
            return Err(bad("a second split on the same date"));
        }
        out.push(DatedSplit {
            date: date.to_string(),
            numerator,
            denominator,
        });
    }
    out.sort_by(|a, b| a.date.cmp(&b.date));
    Ok(out)
}

/// `YYYY-MM-DD` of a calendar date — the form the split and bar dates share.
fn iso_date(day: Date) -> String {
    format!("{:04}-{:02}-{:02}", day.year(), day.month(), day.day())
}

/// Exactly `YYYY-MM-DD` (ASCII digits and dashes) naming a real calendar day — the form the bar
/// dates share, so the split dates compare with them lexicographically = chronologically.
fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    let shaped = b.len() == 10
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        });
    shaped
        && match (s[0..4].parse(), s[5..7].parse(), s[8..10].parse()) {
            (Ok(y), Ok(m), Ok(d)) => Date::new(y, m, d).is_ok(),
            _ => false,
        }
}

/// `"num/den"` → two exact, strictly positive `Decimal`s (G1 H: "1.500000/1.000000" is a 3:2
/// split, applied as 1.5 — the old whole-number parse dropped it in silence). Strict otherwise:
/// exactly one `/`, no sign (#37), no exponent, no zero — `None` is a malformed ratio.
fn parse_split_ratio(ratio: &str) -> Option<(Decimal, Decimal)> {
    let (num, den) = ratio.split_once('/')?;
    Some((parse_split_part(num)?, parse_split_part(den)?))
}

/// One side of a split ratio: plain digits with at most one decimal point, strictly positive.
fn parse_split_part(s: &str) -> Option<Decimal> {
    let s = s.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None; // a sign, an exponent, a second '/', letters → malformed (#37)
    }
    Decimal::from_str_exact(s)
        .ok()
        .filter(|d| d.is_sign_positive() && !d.is_zero())
}

/// PURE (ssg-1.2.0): the REPORTED diluted EPS of fiscal year `y` — the NAIC figure (GAAP / IFRS,
/// as published), never the analysts' « adjusted » one.
///
/// EODHD serves no per-share earnings in its yearly statements, and its `Earnings.Annual.epsActual`
/// is « the actual non-GAAP EPS reported by the company » (EODHD fundamentals glossary): NVDA
/// FY2023 0.333 (= 3.34 ÷ 10) against 0.174 reported diluted. So the reported diluted EPS is
/// COMPUTED here, from ONE fiscal year's statements — the income-statement and balance-sheet rows
/// of the SAME fiscal end date (two different dates would mix two periods: the EPS is then absent):
///
/// - numerator: the net income applicable to common shares — `netIncomeApplicableToCommonShares`
///   (the glossary's spelling; `incomeNetApplicableToCommonShares`, the spelling of EODHD's
///   announcement of the field, is read as the same figure). Without it, `netIncome` (EODHD: after
///   minority interest) IS that figure when no preferred-dividend adjustment is reported
///   (`preferredStockAndOtherAdjustments` absent or zero); with a non-zero adjustment and no
///   applicable-to-common figure the EPS is absent — never the whole net income passed off as
///   the common shareholders' share. An ABSENT adjustment is read as none: a known exception to
///   « absent, never zero », kept by the owner's decision (G3, 2026-09-26, spec §0) until a real
///   fetch shows how often EODHD omits both figures;
/// - denominator: the balance sheet's `commonStockSharesOutstanding`, which the glossary defines
///   as « the weighted average diluted number … used for EPS calculations ».
///
/// Split scale: the share count is taken as served, like the dividend and book value per share
/// derived from it (#217) — that EODHD restates pre-split share counts into today's shares was
/// confirmed by the real NVDA.US fetch of 2026-09-26 (G5). That the count is the diluted
/// WEIGHTED-AVERAGE one (not the period-end count) was verified on the real fetch of 2026-09-27
/// (four companies within 0.3 % of their published diluted EPS — spec §0).
/// Rounded to 4 dp like every derived per-share figure (#119). Absent — never the adjusted `epsActual` in its place — when an input
/// is missing or the share count is not positive.
fn reported_diluted_eps(
    income: &serde_json::Map<String, Value>,
    balance: &serde_json::Map<String, Value>,
    y: i32,
) -> Option<Decimal> {
    let (inc_date, inc) = year_entry(income, y)?;
    let (bal_date, bal) = year_entry(balance, y)?;
    if inc_date != bal_date {
        return None;
    }
    let to_common = profit_to_common(inc)?;
    let shares = field_dec(Some(bal), "commonStockSharesOutstanding")?;
    if shares <= Decimal::ZERO {
        return None;
    }
    to_common.checked_div(shares).map(|d| d.round_dp(4))
}

/// The profit of the common shareholders of one statement row (see [`reported_diluted_eps`]).
fn profit_to_common(income_row: &Value) -> Option<Decimal> {
    let inc = Some(income_row);
    field_dec(inc, "netIncomeApplicableToCommonShares")
        .or_else(|| field_dec(inc, "incomeNetApplicableToCommonShares"))
        .or_else(|| {
            field_dec(inc, "preferredStockAndOtherAdjustments")
                .is_none_or(|p| p.is_zero())
                .then(|| field_dec(inc, "netIncome"))
                .flatten()
        })
}

/// The currency a statement row states (`currency_symbol`), `None` when it states none.
fn row_currency(row: &Value) -> Option<String> {
    row.get("currency_symbol")
        .and_then(Value::as_str)
        .filter(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase)
}

/// The published periods of one statement map (`yearly` or `quarterly`): EODHD keeps empty rows for
/// the quarters a half-yearly company does not publish, so a row without sales or profit is skipped.
fn reported_periods(fundamentals: &Value, map: &str) -> Vec<ReportedPeriod> {
    let income = obj(fundamentals.pointer(&format!("/Financials/Income_Statement/{map}")));
    let balance = obj(fundamentals.pointer(&format!("/Financials/Balance_Sheet/{map}")));
    income
        .iter()
        .filter_map(|(key, row)| {
            Some(ReportedPeriod {
                end: Date::strptime("%Y-%m-%d", key.get(0..10)?).ok()?,
                sales: field_dec(Some(row), "totalRevenue")?,
                net_profit: profit_to_common(row)?,
                shares: field_dec(balance.get(key), "commonStockSharesOutstanding"),
                currency: row_currency(row),
            })
        })
        .collect()
}

/// `totalStockholderEquity / commonStockSharesOutstanding` when both are present and shares ≠ 0.
fn book_value_per_share(year: Option<&Value>) -> Option<Decimal> {
    let equity = field_dec(year, "totalStockholderEquity")?;
    let shares = field_dec(year, "commonStockSharesOutstanding")?;
    if shares.is_zero() {
        return None;
    }
    // Issue #119: `equity / shares` carries ~28 spurious decimals from the division; a book-value-
    // PER-SHARE figure is a dollars-per-share amount — round to 4 dp (plenty for the §2 ROE) so the
    // grid cell reads "12.4972", not "12.49724842767295...". The other provider figures are integers,
    // so this is the only derived ratio that needs it.
    equity.checked_div(shares).map(|d| d.round_dp(4))
}

/// PURE: the per-share dividend for a fiscal year (Issue #112) = `|dividendsPaid| / shares`, from the
/// cash-flow + balance-sheet rows of the SAME yearly statement (so it is aligned to the fiscal year,
/// with no ex-dividend-date → year guessing). `dividendsPaid` may be reported as a cash OUTFLOW
/// (negative) — the magnitude is the dividend; rounded to 4 dp like [`book_value_per_share`]. `None`
/// when either input is absent (a non-payer, or a year the cash-flow statement does not cover).
fn dividend_per_share(cash: Option<&Value>, balance: Option<&Value>) -> Option<Decimal> {
    let paid = field_dec(cash, "dividendsPaid")?;
    let shares = field_dec(balance, "commonStockSharesOutstanding")?;
    if shares.is_zero() {
        return None;
    }
    paid.abs().checked_div(shares).map(|d| d.round_dp(4))
}

// ── small JSON helpers ────────────────────────────────────────────────────────────────────────

/// Borrow a JSON object, or an empty static map when the pointer missed / isn't an object.
fn obj(v: Option<&Value>) -> &serde_json::Map<String, Value> {
    static EMPTY: std::sync::OnceLock<serde_json::Map<String, Value>> = std::sync::OnceLock::new();
    v.and_then(Value::as_object)
        .unwrap_or_else(|| EMPTY.get_or_init(serde_json::Map::new))
}

/// The row of a `{date: {...}}` yearly map whose date key falls in fiscal year `y`.
fn year_row(map: &serde_json::Map<String, Value>, y: i32) -> Option<&Value> {
    year_entry(map, y).map(|(_, v)| v)
}

/// [`year_row`] with its date key.
fn year_entry(map: &serde_json::Map<String, Value>, y: i32) -> Option<(&String, &Value)> {
    // #37: when two keys fall in the same fiscal year (a fiscal-year-end change or a restated
    // period), pick the row with the **latest** date key — the most recent / restated figures win.
    // `YYYY-MM-DD` keys sort lexicographically = chronologically, so the `max` key is the latest date
    // (previously `find` took the first match = the lexicographically-smallest = OLDEST date).
    map.iter()
        .filter(|(k, _)| fiscal_label_of_key(k) == Some(y))
        .max_by(|(a, _), (b, _)| a.cmp(b))
}

/// A named field of an optional row, parsed as a `Decimal` (number or numeric string).
fn field_dec(row: Option<&Value>, field: &str) -> Option<Decimal> {
    dec(row?.get(field))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A fixed fetch day — never the wall clock in a test.
    fn day() -> Date {
        jiff::civil::date(2026, 9, 25)
    }

    /// AD-4 on LVMH's served shape: « quarterly » rows that are half-years, empty quarters between
    /// them, a row with no currency, and a wrong provider figure beside them.
    #[test]
    fn half_yearly_statements_give_the_real_last_twelve_months() {
        let inc = |sales: &str, net: &str| json!({ "totalRevenue": sales, "netIncome": net, "currency_symbol": "EUR" });
        let shares = |n: &str| json!({ "commonStockSharesOutstanding": n });
        let empty = json!({ "totalRevenue": null, "netIncome": null, "currency_symbol": "EUR" });
        let fundamentals = json!({
            "Highlights": { "EarningsShare": "49.92" },
            "Financials": {
                "Income_Statement": {
                    "yearly": {
                        "2024-12-31": inc("84683000000", "12550000000"),
                        "2025-12-31": inc("80807000000", "10878000000"),
                    },
                    "quarterly": {
                        "2025-03-31": empty,
                        "2025-06-30": inc("39810000000", "5698000000"),
                        "2025-12-31": inc("40997000000", "5180000000"),
                        "2026-06-30": { "totalRevenue": "38644000000", "netIncome": "5697000000" },
                    },
                },
                "Balance_Sheet": { "quarterly": {
                    "2025-06-30": shares("498738112"),
                    "2025-12-31": shares("497976118"),
                    "2026-06-30": shares("494957592"),
                } },
            },
        });
        let yearly = reported_periods(&fundamentals, "yearly");
        let periods = measure_periods(&yearly, &reported_periods(&fundamentals, "quarterly"));
        assert!(periods.iter().all(|p| p.months == 6), "{periods:?}");
        let eps = trailing_eps(&yearly, &periods, jiff::civil::date(2026, 12, 17)).unwrap();
        assert_eq!(eps.value.round_dp(2), Decimal::new(2198, 2));
        assert_eq!(eps.currency, "EUR");
    }

    #[test]
    fn latest_eod_close_reads_the_last_bar_in_ascending_order() {
        // `/eod?order=a` → ascending; the LAST bar is the most recent close (the present price for
        // the §4 zone marker, Story 4.4). Parsed exactly — never via `f64`. Issue #72: the bar's
        // real session `date` rides alongside the close.
        let prices = json!([
            { "date": "2026-06-25", "close": "101.5" },
            { "date": "2026-06-26", "close": "103.25" },
        ]);
        assert_eq!(
            latest_eod_close(&prices),
            Some(DatedClose {
                close: Decimal::from_str_exact("103.25").unwrap(),
                session_date: Some("2026-06-26".to_string()),
            })
        );
    }

    #[test]
    fn latest_eod_close_is_none_when_the_series_is_empty_or_malformed() {
        assert_eq!(latest_eod_close(&json!([])), None);
        assert_eq!(latest_eod_close(&json!({})), None);
        // Last bar present but no `close` field → no price, not a zero.
        assert_eq!(latest_eod_close(&json!([{ "date": "2026-06-26" }])), None);
        // A close with no `date` still yields the price, with `session_date: None` (caller falls back).
        assert_eq!(
            latest_eod_close(&json!([{ "close": "103.25" }])),
            Some(DatedClose {
                close: Decimal::from_str_exact("103.25").unwrap(),
                session_date: None,
            })
        );
    }

    /// Issue #112: `map_eodhd` derives the per-share dividend for each fiscal year from the cash-flow
    /// `dividendsPaid` over the balance-sheet shares (aligned, no ex-date guessing), rounded to 4 dp;
    /// a cash OUTFLOW (negative) is taken by magnitude; a year with no cash-flow row (a non-payer) is
    /// `None`. Also covers the #119 book-value rounding on the same fixture.
    #[test]
    fn map_eodhd_derives_per_share_dividend_from_the_cash_flow_statement() {
        let fundamentals = json!({
            "General": { "CurrencyCode": "USD" },
            "Earnings": { "Annual": {
                "2023-09-30": { "epsActual": "5.9" },
                "2024-09-30": { "epsActual": "6.1" },
            } },
            "Financials": {
                "Income_Statement": { "yearly": {
                    "2023-09-30": { "totalRevenue": "383000000000", "incomeBeforeTax": "114000000000" },
                    "2024-09-30": { "totalRevenue": "391000000000", "incomeBeforeTax": "120000000000" },
                } },
                "Balance_Sheet": { "yearly": {
                    "2023-09-30": { "totalStockholderEquity": "62000000000", "commonStockSharesOutstanding": "15500000000" },
                    "2024-09-30": { "totalStockholderEquity": "57000000000", "commonStockSharesOutstanding": "15000000000" },
                } },
                "Cash_Flow": { "yearly": {
                    // 2024 pays (positive), 2023 reports the outflow as NEGATIVE, 2022 is absent (non-payer year).
                    "2024-09-30": { "dividendsPaid": "15000000000" },
                    "2023-09-30": { "dividendsPaid": "-15500000000" },
                } },
            }
        });
        let fin = map_eodhd(&fundamentals, &json!([]), &json!([]), day(), "AAPL.US").expect("maps");
        let y = |year: i32| {
            fin.years
                .iter()
                .find(|y| y.year == year)
                .expect("year present")
        };
        let div = |year: i32| y(year).dividend_per_share.as_ref().map(|a| a.value);
        // 2024: 15e9 / 15e9 = 1.0000.
        assert_eq!(div(2024), Some(Decimal::from_str_exact("1").unwrap()));
        // 2023: |-15.5e9| / 15.5e9 = 1.0000 (a negative outflow is taken by magnitude).
        assert_eq!(div(2023), Some(Decimal::from_str_exact("1").unwrap()));
        // #119: book value 2024 = 57e9 / 15e9 = 3.8, rounded 4 dp.
        assert_eq!(
            y(2024).book_value_per_share.as_ref().map(|a| a.value),
            Some(Decimal::from_str_exact("3.8").unwrap())
        );
    }

    /// ssg-1.2.0: the EPS is the REPORTED diluted one, from one fiscal end date's statements —
    /// the applicable-to-common net income wins; plain net income only without a preferred
    /// adjustment; absent (never the adjusted `epsActual`) when an input is missing, the share
    /// count is not positive, or the two statements' dates differ.
    #[test]
    fn the_eps_is_the_reported_diluted_one_or_absent_never_the_adjusted_one() {
        let fundamentals = json!({
            "General": { "CurrencyCode": "USD" },
            "Earnings": { "Annual": {
                "2019-12-31": { "epsActual": "9.99" },
                "2020-12-31": { "epsActual": "9.99" },
                "2021-12-31": { "epsActual": "9.99" },
                "2022-12-31": { "epsActual": "9.99" },
                "2023-12-31": { "epsActual": "9.99" },
                "2024-12-31": { "epsActual": "9.99" },
                "2025-12-31": { "epsActual": "9.99" },
            } },
            "Financials": {
                "Income_Statement": { "yearly": {
                    // applicable-to-common wins over net income
                    "2019-12-31": { "netIncome": "120", "netIncomeApplicableToCommonShares": "100",
                                    "preferredStockAndOtherAdjustments": "20" },
                    // the announcement's spelling is the same figure
                    "2020-12-31": { "netIncome": "120", "incomeNetApplicableToCommonShares": "90",
                                    "preferredStockAndOtherAdjustments": "30" },
                    // no applicable figure, zero adjustment → net income IS the common share
                    "2021-12-31": { "netIncome": "-50", "preferredStockAndOtherAdjustments": "0" },
                    // no applicable figure, a real preferred adjustment → absent
                    "2022-12-31": { "netIncome": "120", "preferredStockAndOtherAdjustments": "20" },
                    // no share count → absent
                    "2023-12-31": { "netIncome": "120" },
                    // a zero share count → absent
                    "2024-12-31": { "netIncome": "120" },
                    // the balance sheet reports another date in the year → absent
                    "2025-12-31": { "netIncome": "120" },
                } },
                "Balance_Sheet": { "yearly": {
                    "2019-12-31": { "commonStockSharesOutstanding": "40" },
                    "2020-12-31": { "commonStockSharesOutstanding": "40" },
                    "2021-12-31": { "commonStockSharesOutstanding": "40" },
                    "2022-12-31": { "commonStockSharesOutstanding": "40" },
                    "2024-12-31": { "commonStockSharesOutstanding": "0" },
                    "2025-09-30": { "commonStockSharesOutstanding": "40" },
                } },
            }
        });
        let fin = map_eodhd(&fundamentals, &json!([]), &json!([]), day(), "X.US").expect("maps");
        let eps = |year: i32| {
            fin.years
                .iter()
                .find(|y| y.year == year)
                .and_then(|y| y.eps.as_ref())
                .map(|a| a.value)
        };
        let d = |s: &str| Decimal::from_str_exact(s).unwrap();
        assert_eq!(eps(2019), Some(d("2.5")), "100 ÷ 40");
        assert_eq!(eps(2020), Some(d("2.25")), "90 ÷ 40");
        assert_eq!(eps(2021), Some(d("-1.25")), "a loss stays a loss");
        for year in [2022, 2023, 2024, 2025] {
            assert_eq!(eps(year), None, "{year}: absent, never the adjusted 9.99");
        }
        // The fiscal-year-end month comes from the reported date.
        assert_eq!(fin.years[0].fiscal_year_end_month, Some(12));
    }

    /// G3: the fiscal calendar is the income statement's. A balance-sheet date the income
    /// statement does not report (2025-09-30 beside 2025-12-31) is no boundary: « 2025 » keeps
    /// its whole year of prices, not the three months after the stray date, and is 12 months.
    #[test]
    fn a_stray_balance_sheet_date_never_cuts_a_fiscal_year() {
        let fundamentals = json!({
            "General": { "CurrencyCode": "USD" },
            "Financials": {
                "Income_Statement": { "yearly": {
                    "2024-12-31": { "totalRevenue": "100" },
                    "2025-12-31": { "totalRevenue": "110" },
                } },
                "Balance_Sheet": { "yearly": {
                    "2024-12-31": { "commonStockSharesOutstanding": "40" },
                    "2025-09-30": { "commonStockSharesOutstanding": "40" },
                } },
            }
        });
        let prices = json!([
            { "date": "2024-06-03", "high": "10", "low": "8" },
            { "date": "2025-03-03", "high": "50", "low": "2" },
            { "date": "2025-11-03", "high": "20", "low": "15" },
        ]);
        let fin = map_eodhd(&fundamentals, &prices, &json!([]), day(), "X.US").expect("maps");
        let y25 = fin.years.iter().find(|y| y.year == 2025).expect("2025");
        let d = |s: &str| Decimal::from_str_exact(s).unwrap();
        assert_eq!(y25.high_price.as_ref().map(|a| a.value), Some(d("50")));
        assert_eq!(y25.low_price.as_ref().map(|a| a.value), Some(d("2")));
        assert_eq!(y25.period_months, Some(12));
        assert_eq!(y25.fiscal_year_end_month, Some(12));
    }

    #[test]
    fn fx_pair_symbol_is_the_concatenated_forex_form() {
        // Story 6.5: `fetch_fx_rate` = `fetch_latest_price` with this symbol — the only new logic.
        assert_eq!(fx_pair_symbol("EUR", "CHF"), "EURCHF.FOREX");
        assert_eq!(fx_pair_symbol("USD", "JPY"), "USDJPY.FOREX");
    }

    #[test]
    fn an_fx_eod_body_parses_like_any_eod_body() {
        // Story 6.5: `/eod` bars for a `.FOREX` symbol are the SAME shape as an equity's — the
        // delegated `latest_eod_close` path reads the last ascending bar's close exactly (NFR-C1),
        // and an empty series (no quote for the pair) yields None, never an inverted-pair guess.
        let bars = json!([
            { "date": "2026-07-01", "close": "0.9328" },
            { "date": "2026-07-02", "close": "0.9312" },
        ]);
        assert_eq!(
            latest_eod_close(&bars).map(|d| d.close),
            Some(Decimal::from_str_exact("0.9312").unwrap())
        );
        assert_eq!(latest_eod_close(&json!([])), None);
    }

    /// Issue #217: the `/splits` history rebases the RAW price bars into today's shares (the
    /// pre-split years' highs/lows divide by the compounded ratio); the returned `splits` stay
    /// empty so `normalize` never re-rebases the provider's already-restated per-share figures.
    #[test]
    fn map_eodhd_rebases_price_bars_by_the_split_history_and_passes_no_splits_on() {
        let fundamentals = json!({
            "General": { "CurrencyCode": "USD" },
            "Earnings": { "Annual": {
                "2020-01-26": { "epsActual": "0.1453" },
                "2025-01-26": { "epsActual": "2.992" }
            }},
            "Financials": {
                "Income_Statement": { "yearly": {
                    "2020-01-26": { "netIncome": "2796000000" }
                } },
                "Balance_Sheet": { "yearly": {
                    "2020-01-26": { "commonStockSharesOutstanding": "24720000000" }
                } }
            }
        });
        let prices = json!([
            { "date": "2020-01-15", "high": "589.07", "low": "180.68", "close": "500" },
            { "date": "2025-01-15", "high": "212.19", "low": "86.62", "close": "200" }
        ]);
        let splits = json!([
            { "date": "2024-06-10", "split": "10.000000/1.000000" },
            { "date": "2021-07-20", "split": "4.000000/1.000000" }
        ]);
        let fin = map_eodhd(&fundamentals, &prices, &splits, day(), "NVDA.US").expect("maps");
        let y2020 = fin.years.iter().find(|y| y.year == 2020).expect("2020");
        let d = |s: &str| Decimal::from_str_exact(s).unwrap();
        assert_eq!(
            y2020.high_price.as_ref().map(|a| a.value),
            Some(d("14.7268")),
            "589.07 ÷ 40 = 14.72675, rounded to 4 dp (the one rule)"
        );
        assert_eq!(
            y2020.low_price.as_ref().map(|a| a.value),
            Some(d("4.517")),
            "180.68 ÷ 40"
        );
        // ssg-1.2.0: the EPS is the reported diluted one (net income ÷ the served, restated share
        // count: 2 796 000 000 ÷ 24 720 000 000 = 0.11310…), never divided again by the splits —
        // and never the adjusted `epsActual` 0.1453.
        assert_eq!(y2020.eps.as_ref().map(|a| a.value), Some(d("0.1131")));
        let y2025 = fin.years.iter().find(|y| y.year == 2025).expect("2025");
        assert_eq!(
            y2025.high_price.as_ref().map(|a| a.value),
            Some(d("212.19")),
            "post-split: untouched"
        );
        assert!(
            fin.splits.is_empty(),
            "nothing left for normalize to rebase"
        );
        // Both rows kept, sorted by date.
        let history = map_split_history(&splits, day()).expect("a well-formed history");
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].date, "2021-07-20");
    }

    /// G1 H (#237): an empty array is a company that never split — the bars pass through raw.
    #[test]
    fn an_empty_split_history_is_no_splits() {
        assert_eq!(
            map_split_history(&json!([]), day()).expect("empty is valid"),
            vec![]
        );
    }

    /// G1 H review: two rows on one date are refused (named), never compounded — a duplicated
    /// 2:1 would otherwise divide the pre-split prices by 4; two ratios on one day are ambiguous.
    #[test]
    fn a_duplicated_split_date_is_refused_never_compounded() {
        for second in ["2.000000/1.000000", "3.000000/1.000000"] {
            let body = json!([
                { "date": "2024-06-01", "split": "2.000000/1.000000" },
                { "date": "2024-06-01", "split": second },
            ]);
            let err = map_split_history(&body, day()).unwrap_err();
            let ProviderError::Parse { detail } = &err else {
                panic!("expected Parse, got {err:?}");
            };
            assert!(
                detail.contains("row 1") && detail.contains("same date"),
                "{detail}"
            );
        }
    }

    /// G1 H review: a split dated after the FETCH day (announced, not yet effective) is refused,
    /// named — applied, it would rebase today's bars too. A split ON the fetch day, or after a
    /// lagging last bar but not after the fetch day, is real and stays applied.
    #[test]
    fn a_split_dated_after_the_fetch_day_is_refused_but_a_past_one_after_the_last_bar_applies() {
        let future = json!([{ "date": "2026-09-26", "split": "2.000000/1.000000" }]);
        let err = map_split_history(&future, day()).unwrap_err();
        let ProviderError::Parse { detail } = &err else {
            panic!("expected Parse, got {err:?}");
        };
        assert!(
            detail.contains("after the fetch day 2026-09-25"),
            "{detail}"
        );
        assert!(
            map_split_history(&json!([{ "date": "2026-09-25", "split": "2/1" }]), day()).is_ok(),
            "a split effective on the fetch day is real"
        );
        // The last bar predates a PAST split (a lagging series): the split still applies.
        let fundamentals = json!({ "General": { "CurrencyCode": "USD" } });
        let prices = json!([{ "date": "2026-09-22", "high": "40", "low": "30" }]);
        let past = json!([{ "date": "2026-09-24", "split": "2.000000/1.000000" }]);
        let fin = map_eodhd(&fundamentals, &prices, &past, day(), "X.US").expect("maps");
        let y = fin.years.iter().find(|y| y.year == 2026).expect("2026");
        assert_eq!(
            y.high_price.as_ref().map(|a| a.value),
            Some(Decimal::from(20))
        );
    }

    /// G1 final review M2: the present price is rebased like the bars — a split effective after
    /// the last bar (a lagging series, today's split) divides it too; a close on or after every
    /// split is served untouched; with no split history, byte-for-byte the raw close.
    #[test]
    fn the_latest_close_is_rebased_by_a_split_after_the_last_bar() {
        let prices = json!([
            { "date": "2026-09-23", "close": "400" },
            { "date": "2026-09-24", "close": "401.5" },
        ]);
        let split = |date: &str| DatedSplit {
            date: date.into(),
            numerator: Decimal::from(4),
            denominator: Decimal::ONE,
        };
        let after = latest_eod_close_rebased(&prices, &[split("2026-09-25")]).expect("a close");
        assert_eq!(after.close, Decimal::from_str_exact("100.375").unwrap());
        assert_eq!(after.session_date.as_deref(), Some("2026-09-24"));
        let before = latest_eod_close_rebased(&prices, &[split("2026-09-24")]).expect("a close");
        assert_eq!(before.close, Decimal::from_str_exact("401.5").unwrap());
        assert_eq!(
            latest_eod_close_rebased(&prices, &[]),
            latest_eod_close(&prices)
        );
        // Consistent with the bars: the same split divides the yearly high by the same rule.
        let fundamentals = json!({ "General": { "CurrencyCode": "USD" } });
        let bars =
            json!([{ "date": "2026-09-24", "high": "401.5", "low": "400", "close": "401.5" }]);
        let splits = json!([{ "date": "2026-09-25", "split": "4.000000/1.000000" }]);
        let fin = map_eodhd(&fundamentals, &bars, &splits, day(), "X.US").expect("maps");
        let high = fin.years[0].high_price.as_ref().map(|a| a.value);
        let history = map_split_history(&splits, day()).unwrap();
        assert_eq!(
            high,
            latest_eod_close_rebased(&bars, &history).map(|d| d.close)
        );
        // A last bar whose date is absent or unreadable cannot be placed against a split
        // history: absent, never wrong (G3 #8: the bars' own `year_of_date_key` rule).
        for bar in [
            json!([{ "close": "400" }]),
            json!([{ "date": "24/09/2026", "close": "400" }]),
        ] {
            assert_eq!(latest_eod_close_rebased(&bar, &[split("2026-09-25")]), None);
        }
    }

    /// G3 #8: several splits after the last bar compound (numerators and denominators apart, one
    /// division, one 4-dp rounding); a split on or before the bar is not applied.
    #[test]
    fn several_splits_after_the_last_bar_compound_once() {
        let prices = json!([{ "date": "2026-01-15", "close": "900" }]);
        let s = |date: &str, n: &str, d: &str| DatedSplit {
            date: date.into(),
            numerator: Decimal::from_str_exact(n).unwrap(),
            denominator: Decimal::from_str_exact(d).unwrap(),
        };
        let history = [
            s("2025-06-01", "10", "1"), // before the bar — already in its price
            s("2026-01-15", "5", "1"),  // ON the bar's date — already post-split
            s("2026-03-01", "3", "2"),  // 3:2 after
            s("2026-06-01", "4", "1"),  // 4:1 after
        ];
        let got = latest_eod_close_rebased(&prices, &history).expect("a close");
        // 900 × 2 / (3 × 4) = 150.
        assert_eq!(got.close, Decimal::from(150));
        // A 7:1 after: 900 / 7 = 128.571428… → 128.5714 (4 dp once).
        let seven = latest_eod_close_rebased(&prices, &[s("2026-02-01", "7", "1")]).unwrap();
        assert_eq!(seven.close, Decimal::from_str_exact("128.5714").unwrap());
    }

    /// G3 #3: the holdings refresh's price is in today's shares like the study's; an unreadable or
    /// future-dated split history is the named split-history failure — never the raw close.
    #[test]
    fn the_holdings_price_is_rebased_and_refused_without_a_readable_split_history() {
        let now: &ZonedDateTime = &"2026-09-25T12:00:00+02:00[+02:00]".parse().unwrap();
        let prices = json!([{ "date": "2026-09-24", "close": "401.5" }]);
        let splits = json!([{ "date": "2026-09-25", "split": "4.000000/1.000000" }]);
        let got = latest_close_in_todays_shares(&prices, &splits, now).unwrap();
        assert_eq!(
            got.map(|d| d.close),
            Some(Decimal::from_str_exact("100.375").unwrap())
        );
        assert_eq!(
            latest_close_in_todays_shares(&prices, &json!([]), now)
                .unwrap()
                .map(|d| d.close),
            Some(Decimal::from_str_exact("401.5").unwrap()),
            "no split: the served close"
        );
        for bad in [
            json!({ "error": "x" }),
            json!([{ "date": "2026-09-26", "split": "2/1" }]),
        ] {
            let err = latest_close_in_todays_shares(&prices, &bad, now).unwrap_err();
            assert!(matches!(err, ProviderError::SplitHistory { .. }), "{err:?}");
        }
    }

    /// G1 final review L11, at the call site (G3 #7): the study fetch at 00:30 in Zurich (22:30
    /// UTC the day before) accepts a split dated today and serves its present price rebased; one
    /// dated tomorrow is still refused, named.
    #[test]
    fn a_split_dated_today_is_accepted_just_after_local_midnight() {
        let now: &ZonedDateTime = &"2026-09-26T00:30:00+02:00[+02:00]".parse().unwrap();
        assert_eq!(fetch_day_at(now), jiff::civil::date(2026, 9, 26));
        assert_ne!(
            fetch_day_at(now),
            now.with_time_zone(jiff::tz::TimeZone::UTC).date(),
            "the UTC date is still the 25th"
        );
        let fundamentals = json!({ "General": { "CurrencyCode": "CHF" } });
        let prices = json!([{ "date": "2026-09-25", "high": "80", "low": "70", "close": "78" }]);
        let today = json!([{ "date": "2026-09-26", "split": "2.000000/1.000000" }]);
        let fetched = map_fetch(&fundamentals, &prices, &today, now, "X.SW").expect("maps");
        assert_eq!(fetched.latest_price, Some(Decimal::from(39)));
        assert_eq!(
            fetched.financials.years[0]
                .high_price
                .as_ref()
                .map(|a| a.value),
            Some(Decimal::from(40))
        );
        let tomorrow = json!([{ "date": "2026-09-27", "split": "2/1" }]);
        let err = map_fetch(&fundamentals, &prices, &tomorrow, now, "X.SW").expect_err("refused");
        assert!(matches!(err, ProviderError::SplitHistory { .. }), "{err:?}");
    }

    /// G1 H (#237, owner decision 10): a 200 whose body is NOT the expected array — an error
    /// object, a bare string, `null` — is a named split-history FAILURE of the whole mapping,
    /// never « no splits » (which would serve every pre-split price at the wrong scale).
    #[test]
    fn a_non_array_split_body_fails_the_mapping_named_never_no_splits() {
        let fundamentals = json!({ "General": { "CurrencyCode": "USD" } });
        let prices = json!([{ "date": "2020-01-15", "high": "589.07", "low": "180.68" }]);
        for body in [
            json!({ "error": "Only EOD data allowed for this plan" }),
            json!("Unauthenticated"),
            json!(null),
        ] {
            let err = map_eodhd(&fundamentals, &prices, &body, day(), "NVDA.US").unwrap_err();
            let ProviderError::SplitHistory { cause } = &err else {
                panic!("expected a named split-history failure, got {err:?}");
            };
            assert!(
                matches!(**cause, ProviderError::Parse { .. }),
                "{body}: {cause:?}"
            );
        }
    }

    /// G1 H (#237): a malformed row fails the history (named), never silently dropped — a dropped
    /// real split would leave its pre-split prices at the wrong scale. The detail names the row.
    #[test]
    fn a_malformed_split_row_fails_the_history_named() {
        for row in [
            json!({ "date": "bad", "split": "2/1" }),
            json!({ "date": "2021-13-45", "split": "2/1" }),
            json!({ "date": "2021-07-20" }),
            json!({ "date": "2021-07-20", "split": "4.000000" }),
            json!({ "date": "2021-07-20", "split": "0/1" }),
            json!({ "date": "2021-07-20", "split": "-4/1" }),
            json!({ "date": "2021-07-20", "split": "four/one" }),
            json!({ "split": "2/1" }),
        ] {
            let body = json!([{ "date": "2024-06-10", "split": "10.000000/1.000000" }, row]);
            let err = map_split_history(&body, day()).unwrap_err();
            let ProviderError::Parse { detail } = &err else {
                panic!("expected Parse, got {err:?}");
            };
            assert!(detail.contains("row 1"), "{detail}");
        }
    }

    #[test]
    fn parse_split_ratio_reads_exact_decimals_and_rejects_malformed_ratios() {
        let d = |s: &str| Decimal::from_str_exact(s).unwrap();
        // Real EODHD ratio shapes — including the fractional 3:2 the u32 parse used to drop (G1 H).
        assert_eq!(
            parse_split_ratio("4.000000/1.000000"),
            Some((d("4"), d("1")))
        );
        assert_eq!(
            parse_split_ratio("1.500000/1.000000"),
            Some((d("1.5"), d("1")))
        );
        assert_eq!(parse_split_ratio(" 7 / 1 "), Some((d("7"), d("1"))));
        assert_eq!(
            parse_split_ratio("1.000000/10.000000"),
            Some((d("1"), d("10"))),
            "a reverse split"
        );
        // Malformed → None (#37: no sign; plus no zero, no exponent, exactly one '/').
        for bad in [
            "4.9", "+4/1", "-4/1", "4/0", "0/1", "1.2.3/1", "abc/1", "4/1/1", "4e1/1", "", "/",
        ] {
            assert_eq!(parse_split_ratio(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn year_row_picks_the_latest_date_in_a_duplicated_fiscal_year() {
        // Two keys in 2023 (a restated period / fiscal-year-end change): the LATEST date wins (#37).
        let m = json!({
            "2023-03-31": { "v": "old" },
            "2023-12-31": { "v": "restated" },
            "2022-12-31": { "v": "prior" },
        });
        let obj = m.as_object().unwrap();
        assert_eq!(
            year_row(obj, 2023)
                .and_then(|r| r.get("v"))
                .and_then(Value::as_str),
            Some("restated"),
            "the most recent same-year row wins"
        );
        assert_eq!(
            year_row(obj, 2022)
                .and_then(|r| r.get("v"))
                .and_then(Value::as_str),
            Some("prior")
        );
        assert!(year_row(obj, 2021).is_none());
    }

    // FR5 / FR10 (project review 2026-10-01): a statement row's own currency is carried on its
    // amounts; without it, the listing currency; prices always in the listing currency.
    #[test]
    fn statement_amounts_carry_their_rows_own_currency() {
        let fundamentals = json!({
            "General": { "CurrencyCode": "CHF" },
            "Financials": {
                "Income_Statement": { "yearly": {
                    "2023-12-31": { "totalRevenue": "45000000000", "incomeBeforeTax": "9000000000", "currency_symbol": "USD" },
                    "2024-12-31": { "totalRevenue": "50000000000", "incomeBeforeTax": "10000000000" },
                } },
                "Balance_Sheet": { "yearly": {
                    "2023-12-31": { "totalStockholderEquity": "40000000000", "commonStockSharesOutstanding": "2000000000", "currency_symbol": "usd" },
                } },
            }
        });
        let fin = map_eodhd(&fundamentals, &json!([]), &json!([]), day(), "NOVN.SW").expect("maps");
        let y = |year: i32| fin.years.iter().find(|y| y.year == year).expect("year");
        assert_eq!(
            y(2023).sales.as_ref().unwrap().currency,
            "USD",
            "the row's own currency"
        );
        assert_eq!(y(2023).pre_tax_profit.as_ref().unwrap().currency, "USD");
        assert_eq!(
            y(2024).sales.as_ref().unwrap().currency,
            "CHF",
            "no field: the listing's"
        );
        // A lower-case code is read (upper-cased), never silently replaced by the listing's.
        assert_eq!(
            y(2023).book_value_per_share.as_ref().unwrap().currency,
            "USD"
        );
        assert_eq!(fin.native_currency, "CHF");
    }

    /// Owner decision 2026-10-01 (PR #291), verified 2026-10-03 on ULVR.LSE — the one real fetch
    /// the owner authorised. `*-ULVR-real.json` are trimmed extracts of that response: only the
    /// fields this adapter reads, the last twelve fiscal years, the last five `/eod` bars (no key
    /// in them). What it showed, and what this test pins through the real mapping
    /// ([`map_fetch`]) and the real conversion ([`crate::fetch_canonical`]):
    /// - `General.CurrencyCode` is `GBX`: the `/eod` bars are in pence (close 4483.5 on
    ///   2026-10-02) → divided by 100, the listing becomes `GBP`, the record keeps `GBX`;
    /// - the statements state `currency_symbol` EUR (Unilever reports in euros): a third currency,
    ///   neither the listing's pence nor its pounds — left as served, they raise the existing
    ///   mixed-currency path (`currency_mismatch`, `reported_currencies` → the named warning
    ///   « comptes publiés en EUR, cotation en GBP », accepted by the owner's decision).
    ///
    /// The `/splits` body was not recorded: the 8:9 consolidation the fundamentals name
    /// (`LastSplitDate` 2025-12-09) predates every recorded bar, so it rebases none of them — an
    /// empty history is the same mapping here.
    #[tokio::test]
    async fn a_real_london_fetch_has_its_pence_converted_and_its_euro_statements_named() {
        use crate::fetch::{FakeProvider, Provider, fetch_canonical};
        use steadyinvest_core::normalize::{Finding, PlausibilityKey};

        let d = |s: &str| Decimal::from_str_exact(s).unwrap();
        let fundamentals: Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/eodhd-fundamentals-ULVR-real.json"
        ))
        .unwrap();
        let prices: Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/eodhd-eod-ULVR-real.json"
        ))
        .unwrap();
        let now: &ZonedDateTime = &"2026-10-03T12:00:00+02:00[+02:00]".parse().unwrap();
        let raw = map_fetch(&fundamentals, &prices, &json!([]), now, "ULVR.LSE").expect("maps");
        // The adapter serves the listing as EODHD names it — the conversion is not its job.
        assert_eq!(raw.financials.native_currency, "GBX");
        assert_eq!(raw.latest_price, Some(d("4483.5")));

        let provider = Provider::Fake(
            FakeProvider::returning_with_price(Ok(raw.financials), raw.latest_price)
                .with_session_date(raw.latest_session_date.as_deref())
                .with_trailing_eps(raw.trailing_eps)
                .with_sector(raw.sector.as_deref()),
        );
        let fetched = fetch_canonical(&provider, "ULVR.LSE", Some("k"))
            .await
            .expect("fetches");

        // Prices: pence → pounds, exactly.
        assert_eq!(fetched.native_currency, "GBP");
        assert_eq!(fetched.listing_subunit.as_deref(), Some("GBX"));
        assert_eq!(fetched.latest_price, Some(d("44.835")), "4483.5 ÷ 100");
        assert_eq!(fetched.latest_session_date.as_deref(), Some("2026-10-02"));
        // The fiscal year in progress (2026) holds the five bars: high 4726.5 (09-28), low
        // 4463.25 (10-01).
        let y26 = fetched
            .canonical
            .years
            .iter()
            .find(|y| y.year == 2026)
            .expect("the year in progress");
        assert_eq!(y26.high_price, Some(d("47.265")));
        assert_eq!(y26.low_price, Some(d("44.6325")));

        // The extract holds no interim statement: no trailing earnings per share, with the reason —
        // and EODHD's own 2.18, whose currency it does not state, is not taken instead.
        assert_eq!(
            fetched.trailing_eps,
            Err(crate::interim::NoTrailingEps::NotServed)
        );

        // The statements stay in EUR, never divided nor relabelled: 2024 sales as served, the EPS
        // derived from them (5 744 000 000 ÷ 2 228 533 000 = 2.5775 EUR).
        let y24 = fetched
            .canonical
            .years
            .iter()
            .find(|y| y.year == 2024)
            .expect("2024");
        assert_eq!(y24.sales, Some(d("60761000000.00")));
        assert_eq!(y24.eps, Some(d("2.5775")));
        // … and every statement year is named as reported in EUR — the mixed-currency warning's
        // input — while the price-only year in progress is not.
        assert_eq!(
            fetched.reported_currencies,
            (2014..=2025)
                .map(|y| (y, "EUR".to_string()))
                .collect::<Vec<_>>()
        );
        assert!(fetched.canonical.findings.contains(&Finding {
            key: PlausibilityKey::CurrencyMismatch,
            year: 2024,
            context: "sales",
        }));
        assert!(
            fetched
                .canonical
                .findings
                .iter()
                .filter(|f| f.key == PlausibilityKey::CurrencyMismatch)
                .all(|f| f.year <= 2025),
            "the converted prices are no mismatch"
        );
    }
}
