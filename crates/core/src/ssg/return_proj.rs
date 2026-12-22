//! §5 Five-year potential (spec §5): present yield, average yield, projected appreciation and the
//! projected total annualised return.
//!
//! Gate (recorded interpretation — no §9 row covers it): `current_price` absent or ≤ 0 ⇒
//! every §5 output that depends on the price is unknown. The average yield does not (from
//! `ssg-1.6.0`: average payout ÷ judged average high P/E, Handbook p. 56-57). The
//! annualised-return fractional `powd` runs only behind the §9 positive-base guard (`current > 0`
//! from the gate, `forecast_high > 0` checked here).

use super::types::{
    JudgmentInputs, MarketObservations, ReturnOutputs, RiskRewardOutputs, ValuationOutputs,
};
use crate::method::FORECAST_HORIZON_YEARS;
use rust_decimal::{Decimal, MathematicalOps};

/// The average yield of §5, in percent (Handbook p. 56-57; SSG Calculation Reference, « Projected
/// Yield (using Forecast High P/E) »): the average payout of §3 (a percent) divided by the judged
/// average high P/E. Unknown when either is absent or the P/E is not above zero.
fn avg_yield_pct(
    avg_payout_pct: Option<Decimal>,
    judged_high_pe: Option<Decimal>,
) -> Option<Decimal> {
    let payout = avg_payout_pct?;
    let pe = judged_high_pe?;
    if pe <= Decimal::ZERO {
        return None;
    }
    payout.checked_div(pe)
}

/// Annualised appreciation percent: `((forecast_high / current)^(1/horizon) − 1) × 100`.
/// §9 guard BEFORE the fractional `powd`: both prices must be strictly positive.
fn annualized_appreciation_pct(current: Decimal, forecast_high: Decimal) -> Option<Decimal> {
    if current <= Decimal::ZERO || forecast_high <= Decimal::ZERO {
        return None;
    }
    let ratio = forecast_high.checked_div(current)?;
    let exponent = Decimal::ONE.checked_div(Decimal::from(FORECAST_HORIZON_YEARS))?;
    let factor = ratio.checked_powd(exponent)?;
    (factor - Decimal::ONE).checked_mul(Decimal::ONE_HUNDRED)
}

pub(super) fn compute(
    valuation: &ValuationOutputs,
    risk_reward: &RiskRewardOutputs,
    judgment: &JudgmentInputs,
    observations: &MarketObservations,
) -> ReturnOutputs {
    let yield_payout_pct = valuation.avg_payout_pct;
    let yield_high_pe = judgment.judged_avg_high_pe;
    let avg_yield_pct = avg_yield_pct(yield_payout_pct, yield_high_pe);
    let unknown = ReturnOutputs {
        present_yield_pct: None,
        yield_payout_pct,
        yield_high_pe,
        avg_yield_pct,
        projected_appreciation_pct: None,
        projected_annualized_appreciation_pct: None,
        projected_total_annualized_return_pct: None,
    };
    let Some(current) = observations.current_price else {
        return unknown;
    };
    if current <= Decimal::ZERO {
        return unknown;
    }

    let over_current_pct = |value: Decimal| -> Option<Decimal> {
        value
            .checked_div(current)?
            .checked_mul(Decimal::ONE_HUNDRED)
    };

    let present_yield_pct = judgment
        .present_full_year_dividend
        .and_then(over_current_pct);
    let projected_appreciation_pct = risk_reward
        .forecast_high
        .and_then(|high| over_current_pct(high - current));
    let projected_annualized_appreciation_pct = risk_reward
        .forecast_high
        .and_then(|high| annualized_appreciation_pct(current, high));
    // Both percent terms before summing (spec §5: annualised appreciation PLUS average yield,
    // gross dividend on the study side).
    let projected_total_annualized_return_pct = projected_annualized_appreciation_pct
        .zip(avg_yield_pct)
        .and_then(|(appreciation, yield_pct)| appreciation.checked_add(yield_pct));

    ReturnOutputs {
        present_yield_pct,
        yield_payout_pct,
        yield_high_pe,
        avg_yield_pct,
        projected_appreciation_pct,
        projected_annualized_appreciation_pct,
        projected_total_annualized_return_pct,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(mantissa: i64, scale: u32) -> Decimal {
        Decimal::new(mantissa, scale)
    }

    /// E01-REQ-17 — the Handbook's example (O'Hara Cruises, p. 56-57): payout 28.9 %, judged average
    /// high P/E 27.9, price 149.83, forecast high 261.30. Average yield 1.04 % (1.0 % shown), total
    /// return 11.8 + 1.0 = 12.8 %; the ssg-1.5.0 formula gave 1.51 % and 13.3 %.
    #[test]
    fn the_average_yield_of_the_handbook_example() {
        let yield_pct = avg_yield_pct(Some(d(289, 1)), Some(d(279, 1))).unwrap();
        assert_eq!(yield_pct.round_dp(2), d(104, 2));
        assert_eq!(yield_pct.round_dp(1), d(10, 1));
        let appreciation = annualized_appreciation_pct(d(14983, 2), d(26130, 2)).unwrap();
        assert_eq!(appreciation.round_dp(1), d(118, 1));
        assert_eq!((appreciation + yield_pct).round_dp(1), d(128, 1));
        // The ssg-1.5.0 formula: mean of 5.82 × 1.1^1..5 × 28.9 % ÷ 149.83.
        let mean_eps: Decimal = (1..=5u32)
            .map(|y| d(582, 2) * d(11, 1).powu(y as u64))
            .sum::<Decimal>()
            / d(5, 0);
        assert_eq!(mean_eps.round_dp(3), d(7817, 3));
        let old = mean_eps * d(289, 3) / d(14983, 2) * Decimal::ONE_HUNDRED;
        assert_eq!(old.round_dp(2), d(151, 2));
        assert_eq!((appreciation + old).round_dp(1), d(133, 1));
    }

    /// E01-REQ-17, unknown — no judged high P/E, a P/E of 0 or below, or no payout.
    #[test]
    fn the_average_yield_needs_both_figures() {
        assert_eq!(avg_yield_pct(Some(d(30, 0)), None), None);
        assert_eq!(avg_yield_pct(Some(d(30, 0)), Some(Decimal::ZERO)), None);
        assert_eq!(avg_yield_pct(Some(d(30, 0)), Some(d(-18, 0))), None);
        assert_eq!(avg_yield_pct(None, Some(d(18, 0))), None);
        assert_eq!(
            avg_yield_pct(Some(Decimal::ZERO), Some(d(18, 0))),
            Some(Decimal::ZERO)
        );
    }

    #[test]
    fn annualized_appreciation_guards_non_positive_bases_before_powd() {
        assert_eq!(annualized_appreciation_pct(Decimal::ZERO, d(45, 0)), None);
        assert_eq!(annualized_appreciation_pct(d(-1, 0), d(45, 0)), None);
        assert_eq!(annualized_appreciation_pct(d(18, 0), Decimal::ZERO), None);
        assert_eq!(annualized_appreciation_pct(d(18, 0), d(-45, 0)), None);
    }

    #[test]
    fn annualized_appreciation_is_exact_on_exact_roots() {
        // 18 → 44.78976 = 18 × 1.2^5, so the annualised rate is exactly 20%.
        let pct = annualized_appreciation_pct(d(18, 0), d(4478976, 5)).expect("positive bases");
        let diff = (pct - d(20, 0)).abs();
        assert!(
            diff < d(1, 20),
            "18→44.78976 over 5y must annualise to 20% within 1e-20, got {pct}"
        );
    }
}
