//! §2 Management (spec §2): per-year % pre-tax profit on sales and % earned on equity,
//! their 5-year averages and trends.
//!
//! PTP arrives already canonicalized from Story 1.7 (§2 gross-up done upstream) — this module
//! only forms the ratios. From `ssg-1.6.0` the ROE divides the EPS by the mean of the book value per
//! share at the end of the year before and at the end of the year (SSG Calculation Reference), and a
//! trend is even when less than 2 % of the average away, both compared as shown (one decimal). §9 exclusions: a non-positive denominator makes the year's ratio
//! `unknown` + `negative_or_zero_denominator`, excluded from the average/trend (the `sales ≤ 0`
//! extension is a recorded interpretation — the spec defines the key for EPS/book-value
//! denominators only).

use super::types::{CalcFinding, ManagementOutputs, Trend, YearRatios};
use super::{last_usable_window, mean};
use crate::method::{ptp_roe_bound_pct, trend_band_share};
use crate::normalize::{CanonicalFinancials, CanonicalYear, PlausibilityKey};
use crate::rounding::{DisplayField, round_for_display};
use rust_decimal::Decimal;

/// `numerator / denominator × 100` with the §9 denominator rule: denominator present and ≤ 0
/// ⇒ `None` + `negative_or_zero_denominator` on `denominator_name`; either input absent ⇒
/// `None` without a finding (missing data is insufficiency, not implausibility). The absence
/// check runs FIRST: with no numerator there is no ratio to find implausible, so a missing
/// numerator wins over a non-positive denominator — insufficiency, silently.
fn ratio_pct(
    numerator: Option<Decimal>,
    denominator: Option<Decimal>,
    denominator_name: &'static str,
    year: i32,
    findings: &mut Vec<CalcFinding>,
) -> Option<Decimal> {
    let numerator = numerator?;
    let denominator = denominator?;
    if denominator <= Decimal::ZERO {
        findings.push(CalcFinding {
            key: PlausibilityKey::NegativeOrZeroDenominator,
            year: Some(year),
            context: denominator_name,
        });
        return None;
    }
    numerator
        .checked_div(denominator)?
        .checked_mul(Decimal::ONE_HUNDRED)
}

/// `out_of_bounds_ratio` when a computed PTP/ROE leaves `[−ptp_roe_bound_pct(), +bound]`
/// (spec §3) — the value is still reported; plausibility never blocks.
fn check_bound(
    value: Option<Decimal>,
    context: &'static str,
    year: i32,
    findings: &mut Vec<CalcFinding>,
) {
    if let Some(v) = value
        && v.abs() > ptp_roe_bound_pct()
    {
        findings.push(CalcFinding {
            key: PlausibilityKey::OutOfBoundsRatio,
            year: Some(year),
            context,
        });
    }
}

/// The return on equity of a year (spec §2, from `ssg-1.6.0`): `eps / mean(book value at the end of
/// the year before, book value at the end of the year) × 100`, both on today's shares (the canonical
/// years are). Unknown without the year's EPS, its book value, or the book value of the year before,
/// never falling back on the year-end figure. A book value of zero or below at either end makes the
/// year unknown (so the mean is always above zero): the year's own book value raises
/// `negative_or_zero_denominator` on that year, as before; the year before's raises nothing more
/// (that year raises its own when it has an EPS).
fn roe_pct(
    year: &CanonicalYear,
    year_before: Option<&CanonicalYear>,
    findings: &mut Vec<CalcFinding>,
) -> Option<Decimal> {
    let eps = year.eps?;
    let end = year.book_value_per_share?;
    if end <= Decimal::ZERO {
        findings.push(CalcFinding {
            key: PlausibilityKey::NegativeOrZeroDenominator,
            year: Some(year.year),
            context: "book_value_per_share",
        });
        return None;
    }
    let before = year_before?;
    let start = before.book_value_per_share?;
    if start <= Decimal::ZERO {
        // The year before raises its own finding when it has the EPS for a ratio; this year stays
        // unknown without a finding of its own, so findings never depend on a neighbour.
        return None;
    }
    let mean = start.checked_add(end)?.checked_div(Decimal::TWO)?;
    eps.checked_div(mean)?.checked_mul(Decimal::ONE_HUNDRED)
}

/// Trend of the latest usable year's ratio vs the 5-yr average (spec §2; SSG Calculation Reference,
/// from `ssg-1.6.0`): up when the latest year exceeds the average by at least
/// `trend_band_share()` of |average|, down when it falls short of it by at least as much, even
/// otherwise; equal values are even (an average of 0 has a band of 0). Both sides are compared as
/// shown, at one decimal ([`TREND_ON_SHOWN_VALUES`]), so that a member checking the figures on the
/// form reads the same trend. Either side unknown ⇒ `None` — the trend flags are never raised on an
/// unknown metric. Exact decimals throughout (INV-5).
fn trend(latest: Option<Decimal>, average: Option<Decimal>) -> Option<Trend> {
    let shown = |v: Decimal| round_for_display(v, DisplayField::Percent);
    let (latest, average) = (shown(latest?), shown(average?));
    let diff = latest - average;
    let band = average.abs().checked_mul(trend_band_share())?;
    Some(if diff == Decimal::ZERO {
        Trend::Even
    } else if diff >= band {
        Trend::Up
    } else if -diff >= band {
        Trend::Down
    } else {
        Trend::Even
    })
}

pub(super) fn compute(
    financials: &CanonicalFinancials,
    findings: &mut Vec<CalcFinding>,
) -> ManagementOutputs {
    let per_year: Vec<YearRatios> = financials
        .years
        .iter()
        .map(|y| {
            let ptp_pct = ratio_pct(y.pre_tax_profit, y.sales, "sales", y.year, findings);
            check_bound(ptp_pct, "ptp_pct", y.year, findings);
            let year_before = financials.years.iter().find(|b| b.year == y.year - 1);
            let roe_pct = roe_pct(y, year_before, findings);
            check_bound(roe_pct, "roe_pct", y.year, findings);
            YearRatios {
                year: y.year,
                ptp_pct,
                roe_pct,
            }
        })
        .collect();

    let window = last_usable_window(financials);
    let ratio_of = |year: &CanonicalYear, pick: fn(&YearRatios) -> Option<Decimal>| {
        per_year.iter().find(|r| r.year == year.year).and_then(pick)
    };
    let window_values = |pick: fn(&YearRatios) -> Option<Decimal>| -> Vec<Decimal> {
        window.iter().filter_map(|y| ratio_of(y, pick)).collect()
    };

    let ptp_values = window_values(|r| r.ptp_pct);
    let roe_values = window_values(|r| r.roe_pct);
    let avg_ptp_pct = mean(&ptp_values);
    let avg_roe_pct = mean(&roe_values);
    let latest = window.last();
    let latest_ptp_pct = latest.and_then(|y| ratio_of(y, |r| r.ptp_pct));
    let latest_roe_pct = latest.and_then(|y| ratio_of(y, |r| r.roe_pct));

    ManagementOutputs {
        per_year,
        avg_ptp_pct,
        avg_roe_pct,
        ptp_avg_years: ptp_values.len(),
        roe_avg_years: roe_values.len(),
        latest_ptp_pct,
        latest_roe_pct,
        ptp_trend: trend(latest_ptp_pct, avg_ptp_pct),
        roe_trend: trend(latest_roe_pct, avg_roe_pct),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(mantissa: i64, scale: u32) -> Decimal {
        Decimal::new(mantissa, scale)
    }

    fn year(year: i32, eps: Option<Decimal>, book_value: Option<Decimal>) -> CanonicalYear {
        CanonicalYear {
            year,
            sales: None,
            eps,
            high_price: None,
            low_price: None,
            dividend_per_share: None,
            pre_tax_profit: None,
            book_value_per_share: book_value,
            usability: crate::normalize::YearUsability::Insufficient {
                missing: Vec::new(),
            },
        }
    }

    /// E01-REQ-20 — the story's table: 2 % of the average, the boundary is up or down.
    #[test]
    fn trend_band_is_two_percent_of_the_average() {
        let t = |latest: Decimal, average: Decimal| trend(Some(latest), Some(average));
        // ROE 20.0 % → 20.45 %: +2.25 % of the average, up (even under the 0.5 pp band).
        assert_eq!(t(d(2045, 2), d(20, 0)), Some(Trend::Up));
        // Margin 4.0 % → 3.6 %: −10 %, down (even under the 0.5 pp band).
        assert_eq!(t(d(36, 1), d(40, 1)), Some(Trend::Down));
        // ROE 40.0 % → 40.7 %: +1.75 %, even (up under the 0.5 pp band).
        assert_eq!(t(d(407, 1), d(400, 1)), Some(Trend::Even));
        // 10.0 %: 10.2 is exactly +2 % (up), 9.8 exactly −2 % (down).
        assert_eq!(t(d(102, 1), d(10, 0)), Some(Trend::Up));
        assert_eq!(t(d(98, 1), d(10, 0)), Some(Trend::Down));
        // Compared as shown, at one decimal: 10.19 reads 10.2 (up), 9.81 reads 9.8 (down), 10.14
        // reads 10.1 (even); an average of 9.96 reads 10.0, so 10.2 is up against it.
        assert_eq!(t(d(1019, 2), d(10, 0)), Some(Trend::Up));
        assert_eq!(t(d(981, 2), d(10, 0)), Some(Trend::Down));
        assert_eq!(t(d(1014, 2), d(10, 0)), Some(Trend::Even));
        assert_eq!(t(d(102, 1), d(996, 2)), Some(Trend::Up));
        // The band is 2 % of |average|: −5 % → −4.8 % is up (+0.2 ≥ 0.1).
        assert_eq!(t(d(-48, 1), d(-5, 0)), Some(Trend::Up));
        assert_eq!(t(d(-52, 1), d(-5, 0)), Some(Trend::Down));
        assert_eq!(
            t(d(-504, 2), d(-5, 0)),
            Some(Trend::Even),
            "−5.04 reads −5.0"
        );
        // Equal values are even, an average of 0 included.
        assert_eq!(t(Decimal::ZERO, Decimal::ZERO), Some(Trend::Even));
        assert_eq!(t(d(1, 1), Decimal::ZERO), Some(Trend::Up));
        assert_eq!(
            trend(None, Some(d(10, 0))),
            None,
            "unknown latest ⇒ no trend"
        );
        assert_eq!(
            trend(Some(d(10, 0)), None),
            None,
            "unknown average ⇒ no trend"
        );
    }

    /// E01-REQ-18 — EPS 2.10, book value 10.00 then 11.00: 2.10 ÷ 10.50 = 20.00 % (19.09 % before,
    /// on the year-end figure alone).
    #[test]
    fn return_on_equity_divides_by_the_mean_of_both_book_values() {
        let mut findings = Vec::new();
        let before = year(2024, Some(d(190, 2)), Some(d(1000, 2)));
        let this = year(2025, Some(d(210, 2)), Some(d(1100, 2)));
        assert_eq!(roe_pct(&this, Some(&before), &mut findings), Some(d(20, 0)));
        let old_rule = (d(210, 2) / d(1100, 2) * Decimal::ONE_HUNDRED).round_dp(2);
        assert_eq!(old_rule, d(1909, 2), "the ssg-1.5.0 figure, for the record");
        assert!(findings.is_empty());
    }

    /// E01-REQ-19 — no year before, or a book value of zero or below at either end: unknown, never
    /// the year-end figure.
    #[test]
    fn return_on_equity_without_a_usable_year_before_is_unknown() {
        let mut findings = Vec::new();
        let this = year(2025, Some(d(210, 2)), Some(d(1100, 2)));
        assert_eq!(
            roe_pct(&this, None, &mut findings),
            None,
            "first stored year"
        );
        let no_book = year(2024, Some(d(190, 2)), None);
        assert_eq!(roe_pct(&this, Some(&no_book), &mut findings), None);
        assert!(
            findings.is_empty(),
            "absence is insufficiency: {findings:?}"
        );
        let zero = year(2024, None, Some(Decimal::ZERO));
        assert_eq!(roe_pct(&this, Some(&zero), &mut findings), None);
        let negative = year(2024, None, Some(d(-500, 2)));
        assert_eq!(roe_pct(&this, Some(&negative), &mut findings), None);
        // Mean (−20 + 11) / 2 < 0.
        let deep = year(2024, None, Some(d(-20, 0)));
        assert_eq!(roe_pct(&this, Some(&deep), &mut findings), None);
        assert!(
            findings.is_empty(),
            "the year before raises its own: {findings:?}"
        );
    }

    /// A loss gives a negative ROE that enters the average and the trend; a book value of zero in
    /// a year with an EPS raises one finding, on that year, and leaves the next year unknown too.
    #[test]
    fn negative_returns_and_a_zero_book_value_through_compute() {
        let mut findings = Vec::new();
        let row = |y: i32, eps: Decimal, bv: Decimal| {
            let mut c = year(y, Some(eps), Some(bv));
            c.sales = Some(d(100, 0));
            c.high_price = Some(d(40, 0));
            c.low_price = Some(d(20, 0));
            c.usability = crate::normalize::YearUsability::Usable;
            c
        };
        // ROE 2022..2025: −1 / 10 = −10 %, −0.9 / 10 = −9 %, −1.2 / 10 = −12 %, −0.98 / 10 = −9.8 %.
        let years = vec![
            row(2021, d(1, 0), d(10, 0)),
            row(2022, d(-1, 0), d(10, 0)),
            row(2023, d(-9, 1), d(10, 0)),
            row(2024, d(-12, 1), d(10, 0)),
            row(2025, d(-98, 2), d(10, 0)),
        ];
        let out = compute(
            &CanonicalFinancials {
                years,
                findings: Vec::new(),
                usable_years: 5,
            },
            &mut findings,
        );
        // Average (−10 − 9 − 12 − 9.8) / 4 = −10.2; latest −9.8 is 0.4 above, band 0.204: up.
        assert_eq!(out.avg_roe_pct, Some(d(-102, 1)));
        assert_eq!(out.roe_trend, Some(Trend::Up));
        assert!(findings.is_empty());

        let years = vec![
            row(2021, d(1, 0), d(10, 0)),
            row(2022, d(1, 0), Decimal::ZERO),
            row(2023, d(1, 0), d(10, 0)),
        ];
        let mut findings = Vec::new();
        let out = compute(
            &CanonicalFinancials {
                years,
                findings: Vec::new(),
                usable_years: 3,
            },
            &mut findings,
        );
        assert_eq!(out.per_year[1].roe_pct, None);
        assert_eq!(
            out.per_year[2].roe_pct, None,
            "its year before has a book value of 0"
        );
        assert_eq!(
            findings,
            vec![CalcFinding {
                key: PlausibilityKey::NegativeOrZeroDenominator,
                year: Some(2022),
                context: "book_value_per_share",
            }]
        );
    }

    /// The averages count only the years with a return on equity: the first stored year has none.
    #[test]
    fn the_first_year_leaves_the_average() {
        let mut findings = Vec::new();
        let years: Vec<CanonicalYear> = (2021..=2025)
            .map(|y| {
                let mut c = year(y, Some(d(2, 0)), Some(d(10, 0)));
                c.sales = Some(d(100, 0));
                c.high_price = Some(d(40, 0));
                c.low_price = Some(d(20, 0));
                c.usability = crate::normalize::YearUsability::Usable;
                c
            })
            .collect();
        let financials = CanonicalFinancials {
            years,
            findings: Vec::new(),
            usable_years: 5,
        };
        let out = compute(&financials, &mut findings);
        assert_eq!(out.per_year[0].roe_pct, None);
        assert_eq!(out.roe_avg_years, 4);
        assert_eq!(out.avg_roe_pct, Some(d(20, 0)));
        assert_eq!(out.roe_trend, Some(Trend::Even));
    }

    #[test]
    fn non_positive_denominator_is_unknown_with_finding() {
        let mut findings = Vec::new();
        assert_eq!(
            ratio_pct(
                Some(d(10, 0)),
                Some(Decimal::ZERO),
                "sales",
                2024,
                &mut findings
            ),
            None
        );
        assert_eq!(
            ratio_pct(
                Some(d(10, 0)),
                Some(d(-5, 0)),
                "book_value_per_share",
                2025,
                &mut findings
            ),
            None
        );
        assert_eq!(
            findings,
            vec![
                CalcFinding {
                    key: PlausibilityKey::NegativeOrZeroDenominator,
                    year: Some(2024),
                    context: "sales",
                },
                CalcFinding {
                    key: PlausibilityKey::NegativeOrZeroDenominator,
                    year: Some(2025),
                    context: "book_value_per_share",
                },
            ]
        );
        // Missing inputs are insufficiency, not implausibility: no finding.
        let mut quiet = Vec::new();
        assert_eq!(
            ratio_pct(None, Some(d(5, 0)), "sales", 2024, &mut quiet),
            None
        );
        assert_eq!(
            ratio_pct(Some(d(5, 0)), None, "sales", 2024, &mut quiet),
            None
        );
        assert!(
            quiet.is_empty(),
            "absent inputs must not raise findings: {quiet:?}"
        );
    }

    /// A missing numerator wins over a non-positive denominator: with no numerator there is
    /// no ratio to find implausible — insufficiency (`None`, no finding), not implausibility.
    #[test]
    fn missing_numerator_wins_over_non_positive_denominator() {
        let mut findings = Vec::new();
        assert_eq!(
            ratio_pct(None, Some(Decimal::ZERO), "sales", 2024, &mut findings),
            None
        );
        assert_eq!(
            ratio_pct(
                None,
                Some(d(-5, 0)),
                "book_value_per_share",
                2025,
                &mut findings
            ),
            None
        );
        assert!(
            findings.is_empty(),
            "a missing numerator must not raise a denominator finding: {findings:?}"
        );
    }

    #[test]
    fn out_of_bounds_ratio_reports_value_and_finding() {
        let mut findings = Vec::new();
        check_bound(Some(d(1001, 1)), "ptp_pct", 2024, &mut findings); // 100.1 > 100
        check_bound(Some(d(-1001, 1)), "roe_pct", 2024, &mut findings); // |−100.1| > 100
        check_bound(Some(d(100, 0)), "ptp_pct", 2024, &mut findings); // exactly 100: in bounds
        assert_eq!(
            findings.len(),
            2,
            "±100 is inside the bound, beyond is not: {findings:?}"
        );
    }
}
