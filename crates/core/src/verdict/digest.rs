//! The ADD9 **content address**: a deterministic SHA-256 hex digest over a documented, stable
//! encoding of the three engine inputs. The encoding is normative and FROZEN — every stored
//! `inputs_hash` depends on it byte-for-byte — so changes here are method-visible: a changed
//! line, order or sentinel silently orphans every prior verdict. Values only: the gates
//! (review/freshness) are deliberately NOT hashed (see the module docs of [`crate::verdict`]).

use crate::normalize::{CanonicalFinancials, CanonicalYear};
use crate::ssg::{ForecastLowOption, JudgmentInputs, MarketObservations, TtmForStart};
use rust_decimal::Decimal;
use sha2::{Digest, Sha256};

/// One encoded `Option<Decimal>` value: scale-normalized decimal string, or the `absent`
/// sentinel (not a valid decimal spelling, so it can never collide with a value).
fn enc(value: Option<Decimal>) -> String {
    match value {
        Some(v) => v.normalize().to_string(),
        None => "absent".to_string(),
    }
}

/// Deterministic SHA-256 hex digest over a documented, stable encoding of the three engine
/// inputs (ADD9 content address).
///
/// **Encoding (normative for this digest):** newline-joined `name=value` lines, fields in
/// struct order (the current price, an observation, on its historical `judgment.` line) — every
/// value field of every [`CanonicalFinancials`] year (years in their canonical ascending
/// order) plus `usable_years`, every [`JudgmentInputs`] field (the
/// forecast-low option by its snake_case name), and every [`MarketObservations`] field.
/// Every `Decimal` is [`Decimal::normalize`]d before encoding, so value-equal inputs digest
/// equal (`"3.0"` = `"3"` — the `contract::provenance` NOTE). Derived per-year `usability`
/// and the `findings` are NOT encoded: both are pure functions of the encoded values and
/// would add no discriminating power. No map iteration, no pointer identity — stable across
/// runs and platforms.
///
/// Every input struct is **exhaustively destructured** (no `..`): adding a field to
/// [`CanonicalFinancials`], [`CanonicalYear`], [`JudgmentInputs`] or [`MarketObservations`]
/// is a compile error here, forcing a decision on whether the new field enters the digest.
/// The encoded byte stream is unchanged by this pattern — golden hashes stay stable.
pub(super) fn inputs_digest(
    financials: &CanonicalFinancials,
    judgment: &JudgmentInputs,
    observations: &MarketObservations,
) -> String {
    // `findings` is derived from the encoded values (see the encoding note above).
    let CanonicalFinancials {
        years,
        findings: _,
        usable_years,
    } = financials;
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("usable_years={usable_years}"));
    for y in years {
        // `usability` is derived from the encoded values (see the encoding note above).
        let CanonicalYear {
            year,
            sales,
            eps,
            high_price,
            low_price,
            dividend_per_share,
            pre_tax_profit,
            book_value_per_share,
            usability: _,
        } = y;
        lines.push(format!("year={year}"));
        lines.push(format!("sales={}", enc(*sales)));
        lines.push(format!("eps={}", enc(*eps)));
        lines.push(format!("high_price={}", enc(*high_price)));
        lines.push(format!("low_price={}", enc(*low_price)));
        lines.push(format!("dividend_per_share={}", enc(*dividend_per_share)));
        lines.push(format!("pre_tax_profit={}", enc(*pre_tax_profit)));
        lines.push(format!(
            "book_value_per_share={}",
            enc(*book_value_per_share)
        ));
    }
    let JudgmentInputs {
        estimated_high_eps,
        estimated_low_eps,
        projected_sales_growth_pct,
        projected_eps_growth_pct,
        judged_avg_high_pe,
        judged_avg_low_pe,
        forecast_low_option,
        recent_severe_low,
        present_full_year_dividend,
        excluded_years,
        projection_start,
    } = judgment;
    let MarketObservations {
        current_price,
        ttm_eps,
        latest_quarter_sales,
        latest_quarter_eps,
        year_ago_quarter_sales,
        year_ago_quarter_eps,
        ttm_start,
        ttm_sales_start,
        recorded_start,
    } = observations;
    lines.push(format!(
        "judgment.estimated_high_eps={}",
        enc(*estimated_high_eps)
    ));
    lines.push(format!(
        "judgment.estimated_low_eps={}",
        enc(*estimated_low_eps)
    ));
    lines.push(format!(
        "judgment.projected_sales_growth_pct={}",
        enc(*projected_sales_growth_pct)
    ));
    lines.push(format!(
        "judgment.projected_eps_growth_pct={}",
        enc(*projected_eps_growth_pct)
    ));
    lines.push(format!(
        "judgment.judged_avg_high_pe={}",
        enc(*judged_avg_high_pe)
    ));
    lines.push(format!(
        "judgment.judged_avg_low_pe={}",
        enc(*judged_avg_low_pe)
    ));
    lines.push(format!(
        "judgment.forecast_low_option={}",
        forecast_low_option_name(*forecast_low_option)
    ));
    lines.push(format!(
        "judgment.recent_severe_low={}",
        enc(*recent_severe_low)
    ));
    // The price is an observation; its line keeps the place and name it had among the judgments.
    lines.push(format!("judgment.current_price={}", enc(*current_price)));
    lines.push(format!(
        "judgment.present_full_year_dividend={}",
        enc(*present_full_year_dividend)
    ));
    // A set: neither order nor repetition changes the result.
    let mut excluded = excluded_years.clone();
    excluded.sort_unstable();
    excluded.dedup();
    let excluded: Vec<String> = excluded.iter().map(i32::to_string).collect();
    lines.push(format!("judgment.excluded_years={}", excluded.join(",")));
    lines.push(format!(
        "judgment.projection_start={}",
        projection_start.as_str()
    ));
    // One value since the engine receives the trailing EPS itself, no longer four quarters; the
    // line keeps its name, so an absent trailing EPS digests as before.
    lines.push(format!("observations.ttm_quarterly_eps={}", enc(*ttm_eps)));
    lines.push(format!(
        "observations.latest_quarter_sales={}",
        enc(*latest_quarter_sales)
    ));
    lines.push(format!(
        "observations.latest_quarter_eps={}",
        enc(*latest_quarter_eps)
    ));
    lines.push(format!(
        "observations.year_ago_quarter_sales={}",
        enc(*year_ago_quarter_sales)
    ));
    lines.push(format!(
        "observations.year_ago_quarter_eps={}",
        enc(*year_ago_quarter_eps)
    ));

    // From `ssg-1.7.0` (E01-REQ-22 to 27): the trailing twelve months as a start, and the start a
    // validation recorded.
    lines.push(format!(
        "observations.ttm_start={}",
        ttm_start_text(ttm_start)
    ));
    // From `ssg-1.8.0` (E01-REQ-30 to 32): the trailing twelve months of sales as a start.
    lines.push(format!(
        "observations.ttm_sales_start={}",
        ttm_start_text(ttm_sales_start)
    ));
    lines.push(format!(
        "observations.recorded_start={}",
        recorded_start
            .as_ref()
            .map_or("absent".to_string(), |s| format!(
                "{}:{}:{}:{}:{:?}",
                s.basis.as_str(),
                enc(Some(s.value)),
                s.year,
                s.period_end.as_deref().unwrap_or("absent"),
                s.left_out
            ))
    ));

    let mut hasher = Sha256::new();
    hasher.update(lines.join("\n").as_bytes());
    crate::hex_sha256(hasher)
}

/// The trailing twelve months as a start, one line of the digest.
fn ttm_start_text(ttm: &TtmForStart) -> String {
    match ttm {
        TtmForStart::Usable { value, period_end } => {
            format!(
                "usable:{}:{}",
                value.normalize(),
                period_end.as_deref().unwrap_or("absent")
            )
        }
        TtmForStart::Absent => "absent".to_string(),
        TtmForStart::OtherCurrency { ttm, statements } => {
            format!("other_currency:{ttm}:{statements}")
        }
        TtmForStart::OlderThanLatestYear { period_end } => format!("older:{period_end}"),
        TtmForStart::PeriodToCheck => "period_to_check".to_string(),
        TtmForStart::NotTwelveMonths => "not_twelve_months".to_string(),
    }
}

/// The snake_case name of a forecast-low option, for the digest encoding. NOTE: these are the
/// digest's OWN pinned spellings, not the contract's serde wire names — for `AvgLowPriceLast5y`
/// the digest encodes `avg_low_price_last_5y` while the `contract::ForecastLowOption` wire name
/// is `avg_low_price_last5y` (serde `snake_case` of `Last5y`). The divergence is frozen: changing
/// an encoded string here would silently orphan every stored `inputs_hash`.
fn forecast_low_option_name(option: ForecastLowOption) -> &'static str {
    match option {
        ForecastLowOption::AvgLowPeTimesEps => "avg_low_pe_times_eps",
        ForecastLowOption::AvgLowPriceLast5y => "avg_low_price_last_5y",
        ForecastLowOption::RecentSevereLow => "recent_severe_low",
        ForecastLowOption::DividendSupported => "dividend_supported",
    }
}
