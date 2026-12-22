//! §4 Risk & reward (spec §4): forecast high/low, the Buy/Neutral/Sell zones (25 / 50 / 25 %), the
//! present-price zone and the upside/downside ratio.
//!
//! §9 rules: option (d) is not selectable when the highest yield is ≤ 0 or unknown;
//! `forecast_high ≤ forecast_low` is a degenerate range ⇒ zones and U/D unknown, never
//! inverted bands; U/D at the forecast low is **undefined** (a typed state, never a number), and
//! unknown below it; a selected forecast low strictly above the current price raises
//! `low_price_above_current`.

use super::types::{
    CalcFinding, ForecastLowCandidates, ForecastLowOption, GrowthOutputs, JudgmentInputs,
    MarketObservations, PricePosition, RiskRewardOutputs, UpsideDownside, ValuationOutputs, Zone,
    ZoneBounds,
};
use crate::method::outer_zone_share;
use crate::normalize::PlausibilityKey;
use rust_decimal::Decimal;

/// The four §4 forecast-low candidates (issue #213), each from its own inputs. Every candidate
/// degrades to `None` when an input is unknown; option (d) additionally requires a **positive**
/// highest yield (spec §9 — division by a non-positive yield is not selectable).
fn low_candidates(
    judgment: &JudgmentInputs,
    growth: &GrowthOutputs,
    valuation: &ValuationOutputs,
) -> ForecastLowCandidates {
    let dividend_supported = valuation.highest_yield_pct.and_then(|yield_pct| {
        if yield_pct <= Decimal::ZERO {
            return None;
        }
        let yield_fraction = yield_pct.checked_div(Decimal::ONE_HUNDRED)?;
        // Ten decimals: the yield is itself a rounded division, and a low of 10.07 + 2e-27 would put
        // a price of 10.07 below it, « to review » instead of at the low.
        Some(
            judgment
                .present_full_year_dividend?
                .checked_div(yield_fraction)?
                .round_dp(10),
        )
    });
    ForecastLowCandidates {
        avg_low_pe_times_eps: judgment
            .judged_avg_low_pe
            .zip(growth.estimated_low_eps)
            .and_then(|(pe, eps)| pe.checked_mul(eps)),
        avg_low_price_last_5y: valuation.avg_low_price,
        recent_severe_low: judgment.recent_severe_low,
        dividend_supported,
    }
}

/// The §4 forecast low per the user-selected option — one of the four candidates.
fn forecast_low(option: ForecastLowOption, candidates: &ForecastLowCandidates) -> Option<Decimal> {
    match option {
        ForecastLowOption::AvgLowPeTimesEps => candidates.avg_low_pe_times_eps,
        ForecastLowOption::AvgLowPriceLast5y => candidates.avg_low_price_last_5y,
        ForecastLowOption::RecentSevereLow => candidates.recent_severe_low,
        ForecastLowOption::DividendSupported => candidates.dividend_supported,
    }
}

/// Zone bounds at 25 % and 75 % of a positive range ([`outer_zone_share`]). `forecast_high ≤
/// forecast_low` ⇒ `None` (degenerate — never inverted bands).
fn zone_bounds(low: Decimal, high: Decimal) -> Option<ZoneBounds> {
    if high <= low {
        return None;
    }
    let outer = (high - low).checked_mul(outer_zone_share())?;
    let bounds = ZoneBounds {
        forecast_low: low,
        buy_top: low + outer,
        neutral_top: high - outer,
        forecast_high: high,
    };
    // NFR-C3 by construction: a range within ~1e-28 of zero can round to zero-width zones at
    // `Decimal`'s precision limit — that is degenerate too, never an unordered band set.
    let ordered = bounds.forecast_low < bounds.buy_top
        && bounds.buy_top < bounds.neutral_top
        && bounds.neutral_top < bounds.forecast_high;
    ordered.then_some(bounds)
}

/// The zone the current price falls in, with the spec's normative interval comparators:
/// Buy `[low, buy_top]`, Neutral `(buy_top, neutral_top]`, Sell `(neutral_top, high]`.
/// Outside `[low, high]` ⇒ `None` (recorded interpretation — the spec defines zones only
/// over the range).
fn present_zone(bounds: &ZoneBounds, current: Decimal) -> Option<Zone> {
    if current < bounds.forecast_low || current > bounds.forecast_high {
        return None;
    }
    Some(if current <= bounds.buy_top {
        Zone::Buy
    } else if current <= bounds.neutral_top {
        Zone::Neutral
    } else {
        Zone::Sell
    })
}

/// The price against the forecast prices. Each side is told from its own forecast price, so a price
/// below the low is reported even when the forecast high is unknown. A forecast high at or below the
/// low is degenerate: no price is « beyond » it.
fn price_position(
    low: Option<Decimal>,
    high: Option<Decimal>,
    in_zone: bool,
    current: Option<Decimal>,
) -> Option<PricePosition> {
    let price = current?;
    let high = high.filter(|h| low.is_none_or(|l| *h > l));
    if low.is_some_and(|l| price < l) {
        Some(PricePosition::ForecastToReview)
    } else if high.is_some_and(|h| price > h) {
        Some(PricePosition::BeyondSellZone)
    } else {
        in_zone.then_some(PricePosition::InRange)
    }
}

pub(super) fn compute(
    growth: &GrowthOutputs,
    valuation: &ValuationOutputs,
    judgment: &JudgmentInputs,
    observations: &MarketObservations,
    findings: &mut Vec<CalcFinding>,
) -> RiskRewardOutputs {
    let forecast_high = judgment
        .judged_avg_high_pe
        .zip(growth.estimated_high_eps)
        .and_then(|(pe, eps)| pe.checked_mul(eps));
    let low_candidates = low_candidates(judgment, growth, valuation);
    let forecast_low = forecast_low(judgment.forecast_low_option, &low_candidates);
    let current = observations.current_price;

    // §4 constraint check: a selected forecast low strictly above the current price violates
    // "forecast low ≤ current price" (equality allowed) — study-level finding, value reported.
    if let (Some(low), Some(price)) = (forecast_low, current)
        && low > price
    {
        findings.push(CalcFinding {
            key: PlausibilityKey::LowPriceAboveCurrent,
            year: None,
            context: "forecast_low",
        });
    }

    let zones = forecast_low
        .zip(forecast_high)
        .and_then(|(low, high)| zone_bounds(low, high));
    let present_price_zone = zones
        .as_ref()
        .zip(current)
        .and_then(|(bounds, price)| present_zone(bounds, price));

    let price_position = price_position(
        forecast_low,
        forecast_high,
        present_price_zone.is_some(),
        current,
    );

    // U/D: degenerate/missing inputs, or a price below the low ⇒ Unknown; denominator = 0 ⇒
    // Undefined (spec §9); else the ratio.
    let upside_downside = match (zones.as_ref(), current) {
        (Some(bounds), Some(price)) => {
            let denominator = price - bounds.forecast_low;
            if denominator < Decimal::ZERO {
                UpsideDownside::Unknown
            } else if denominator.is_zero() {
                UpsideDownside::Undefined
            } else {
                match (bounds.forecast_high - price).checked_div(denominator) {
                    Some(ratio) => UpsideDownside::Ratio(ratio),
                    None => UpsideDownside::Unknown,
                }
            }
        }
        _ => UpsideDownside::Unknown,
    };

    RiskRewardOutputs {
        forecast_high,
        forecast_low,
        low_candidates,
        zones,
        present_price_zone,
        price_position,
        upside_downside,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssg::{NoStart, NoTrendLine};

    fn d(mantissa: i64, scale: u32) -> Decimal {
        Decimal::new(mantissa, scale)
    }

    #[test]
    fn zone_intervals_use_the_normative_comparators() {
        // Range 12.6 → 45: 32.4, a quarter 8.1 ⇒ Buy [12.6, 20.7], Neutral (20.7, 36.9],
        // Sell (36.9, 45].
        let bounds = zone_bounds(d(126, 1), d(45, 0)).expect("positive range");
        assert_eq!(bounds.buy_top, d(207, 1));
        assert_eq!(bounds.neutral_top, d(369, 1));
        assert_eq!(
            present_zone(&bounds, d(126, 1)),
            Some(Zone::Buy),
            "low edge is Buy"
        );
        assert_eq!(
            present_zone(&bounds, d(207, 1)),
            Some(Zone::Buy),
            "buy_top is Buy (closed)"
        );
        assert_eq!(
            present_zone(&bounds, d(20701, 3)),
            Some(Zone::Neutral),
            "just above buy_top is Neutral (open lower bound)"
        );
        assert_eq!(
            present_zone(&bounds, d(369, 1)),
            Some(Zone::Neutral),
            "neutral_top is Neutral"
        );
        assert_eq!(
            present_zone(&bounds, d(36901, 3)),
            Some(Zone::Sell),
            "just above neutral_top is Sell"
        );
        assert_eq!(
            present_zone(&bounds, d(45, 0)),
            Some(Zone::Sell),
            "high edge is Sell"
        );
        assert_eq!(
            present_zone(&bounds, d(125, 1)),
            None,
            "below the range is unknown"
        );
        assert_eq!(
            present_zone(&bounds, d(451, 1)),
            None,
            "above the range is unknown"
        );
    }

    /// Issue #213: the four candidates are computed independently of the selected option, each
    /// from its own inputs, with the §9 guard on (d); the selected value IS the matching candidate.
    #[test]
    fn four_low_candidates_are_computed_independently_of_the_selection() {
        let growth_with = |est_low: Option<Decimal>| GrowthOutputs {
            sales_cagr_pct: None,
            eps_cagr_pct: None,
            sales_line: Err(NoTrendLine::TooFewYears { kept: 0 }),
            eps_line: Err(NoTrendLine::TooFewYears { kept: 0 }),
            eps_gap_pct: None,
            estimated_high_eps_source: None,
            quarterly_sales_change_pct: None,
            quarterly_eps_change_pct: None,
            estimated_high_eps: None,
            estimated_low_eps: est_low,
            eps_start: Err(NoStart::NoUsableYear),
            sales_start: Err(NoStart::NoUsableYear),
        };
        let valuation_with = |yield_pct: Option<Decimal>| ValuationOutputs {
            per_year: Vec::new(),
            avg_high_pe: None,
            avg_low_pe: None,
            avg_pe: None,
            avg_payout_pct: None,
            avg_high_yield_pct: None,
            highest_yield_pct: yield_pct,
            avg_low_price: Some(d(30, 0)),
            ttm_eps: None,
            current_pe: None,
            relative_value_pct: None,
        };
        let growth = growth_with(Some(d(2, 0)));
        let valuation = valuation_with(Some(d(4, 0)));
        let judgment = JudgmentInputs {
            judged_avg_low_pe: Some(d(10, 0)),
            recent_severe_low: Some(d(25, 0)),
            present_full_year_dividend: Some(d(2, 0)),
            forecast_low_option: ForecastLowOption::RecentSevereLow,
            ..JudgmentInputs::empty()
        };
        let c = low_candidates(&judgment, &growth, &valuation);
        assert_eq!(c.avg_low_pe_times_eps, Some(d(20, 0)), "(a) 10 × 2");
        assert_eq!(
            c.avg_low_price_last_5y,
            Some(d(30, 0)),
            "(b) the window mean"
        );
        assert_eq!(c.recent_severe_low, Some(d(25, 0)), "(c) the judgment");
        assert_eq!(c.dividend_supported, Some(d(50, 0)), "(d) 2 / 0.04");
        assert_eq!(
            forecast_low(judgment.forecast_low_option, &c),
            Some(d(25, 0)),
            "the selected value is the matching candidate"
        );
        // A non-positive yield makes (d) unknown; the others are untouched.
        let no_yield = valuation_with(Some(Decimal::ZERO));
        let c = low_candidates(&judgment, &growth, &no_yield);
        assert_eq!(
            c.dividend_supported, None,
            "§9: a non-positive yield is not selectable"
        );
        assert_eq!(c.avg_low_pe_times_eps, Some(d(20, 0)));
        // A missing est-low EPS makes (a) unknown only.
        let c = low_candidates(&judgment, &growth_with(None), &valuation);
        assert_eq!(c.avg_low_pe_times_eps, None);
        assert_eq!(c.avg_low_price_last_5y, Some(d(30, 0)));
    }

    #[test]
    fn degenerate_range_yields_no_zones() {
        assert_eq!(zone_bounds(d(45, 0), d(45, 0)), None, "high == low");
        assert_eq!(
            zone_bounds(d(45, 0), d(12, 0)),
            None,
            "high < low — never inverted bands"
        );
    }
}
