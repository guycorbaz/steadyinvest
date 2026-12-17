//! The trend line of past figures (spec §1, from `ssg-1.5.0`): the least-squares line through the
//! logarithms of at most the last ten years, i.e. a straight line on the logarithmic chart.
//!
//! The line carries the historical growth, the default projection of earnings, and the start of
//! every growth projection: from the line, never from the latest year's own figure. A kept year
//! without a positive figure gives a **reason**, not a line: among the usable years, the engine never leaves
//! one out by itself, a member does ([`JudgmentInputs::excluded_years`]).
//!
//! [`JudgmentInputs::excluded_years`]: super::JudgmentInputs::excluded_years

use crate::method::{TREND_YEARS, growth_warning_pct, spread_warning_pct};
use rust_decimal::{Decimal, MathematicalOps};

/// Decimals kept on a growth, spread or gap percentage. `ln` and `exp` are approximations: without
/// rounding, a growth of exactly 20 % could read as 20.000…01 and raise a warning.
const PCT_DECIMALS: u32 = 6;

/// A least-squares line on logarithms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrendLine {
    /// The kept years the line goes through, ascending.
    pub years: Vec<i32>,
    /// Growth of the line, percent per year.
    pub growth_pct: Decimal,
    /// Typical distance of the years to the line: `exp(σ) − 1` in percent, σ being the population
    /// standard deviation of the logarithmic distances.
    pub spread_pct: Decimal,
    /// Logarithm of the line's value in [`Self::last_year`], and its yearly step.
    log_at_last: Decimal,
    log_step: Decimal,
}

/// Why there is no line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoTrendLine {
    /// This kept year has a figure of zero or less (the latest such year).
    NotPositive { year: i32 },
    /// Fewer than two years are kept.
    TooFewYears { kept: u32 },
    /// The figures are beyond what a `Decimal` computes.
    OutOfRange,
}

/// A remark on the earnings line. It never blocks a validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrendWarning {
    /// The line grows by more than `growth_warning_pct()` a year.
    FastGrowth,
    /// The spread around the line exceeds `spread_warning_pct()`.
    Irregular,
}

impl TrendLine {
    /// The line through `(year, figure)` points: the years later than ten years before the latest
    /// one, without the `excluded` ones. An excluded year is not replaced by an older one.
    pub(super) fn fit(points: &[(i32, Decimal)], excluded: &[i32]) -> Result<Self, NoTrendLine> {
        let mut kept: Vec<(i32, Decimal)> = Vec::new();
        if let Some(latest) = points.iter().map(|(y, _)| *y).max() {
            kept = points
                .iter()
                .copied()
                .filter(|(y, _)| latest.saturating_sub(*y) < TREND_YEARS && !excluded.contains(y))
                .collect();
            kept.sort_by_key(|(y, _)| *y);
        }
        if let Some((year, _)) = kept.iter().rev().find(|(_, v)| *v <= Decimal::ZERO) {
            return Err(NoTrendLine::NotPositive { year: *year });
        }
        if kept.len() < 2 {
            return Err(NoTrendLine::TooFewYears {
                kept: kept.len() as u32,
            });
        }
        Self::through(&kept).ok_or(NoTrendLine::OutOfRange)
    }

    /// Least squares on at least two positive points of distinct, ascending years.
    fn through(points: &[(i32, Decimal)]) -> Option<Self> {
        let last = points.last()?.0;
        let n = Decimal::from(points.len() as u64);
        // Years counted from the last one: small numbers, and the intercept is the value there.
        let obs = points
            .iter()
            .map(|(y, v)| Some((Decimal::from(y.checked_sub(last)?), v.checked_ln()?)))
            .collect::<Option<Vec<_>>>()?;
        let sum = |f: &dyn Fn(&(Decimal, Decimal)) -> Option<Decimal>| {
            obs.iter()
                .try_fold(Decimal::ZERO, |acc, o| acc.checked_add(f(o)?))
        };
        let x_bar = sum(&|o| Some(o.0))?.checked_div(n)?;
        let y_bar = sum(&|o| Some(o.1))?.checked_div(n)?;
        let sxx = sum(&|o| (o.0 - x_bar).checked_mul(o.0 - x_bar))?;
        let sxy = sum(&|o| (o.0 - x_bar).checked_mul(o.1 - y_bar))?;
        let log_step = sxy.checked_div(sxx)?;
        let log_at_last = y_bar.checked_sub(log_step.checked_mul(x_bar)?)?;
        let squares = sum(&|o| {
            let distance = o.1 - log_at_last - log_step.checked_mul(o.0)?;
            distance.checked_mul(distance)
        })?;
        let sigma = squares.checked_div(n)?.sqrt()?;
        Some(TrendLine {
            years: points.iter().map(|(y, _)| *y).collect(),
            growth_pct: growth_of(log_step)?,
            spread_pct: growth_of(sigma)?,
            log_at_last,
            log_step,
        })
    }

    /// The latest kept year, where every growth projection starts.
    pub fn last_year(&self) -> i32 {
        self.years.last().copied().unwrap_or_default()
    }

    /// The line's value in `year`, inside its years or beyond them.
    pub fn value_in(&self, year: i32) -> Option<Decimal> {
        let steps = Decimal::from(year.checked_sub(self.last_year())?);
        self.log_at_last
            .checked_add(self.log_step.checked_mul(steps)?)?
            .checked_exp()
    }

    /// How far `actual` is from the line in `year`, in percent of the line (negative below it).
    pub fn gap_pct(&self, year: i32, actual: Decimal) -> Option<Decimal> {
        Some(
            actual
                .checked_div(self.value_in(year)?)?
                .checked_sub(Decimal::ONE)?
                .checked_mul(Decimal::ONE_HUNDRED)?
                .round_dp(PCT_DECIMALS),
        )
    }

    /// The remarks on this line. At exactly the threshold there is none.
    pub fn warnings(&self) -> Vec<TrendWarning> {
        [
            (
                self.growth_pct > growth_warning_pct(),
                TrendWarning::FastGrowth,
            ),
            (
                self.spread_pct > spread_warning_pct(),
                TrendWarning::Irregular,
            ),
        ]
        .into_iter()
        .filter_map(|(raised, warning)| raised.then_some(warning))
        .collect()
    }
}

/// `exp(log) − 1`, in percent.
fn growth_of(log: Decimal) -> Option<Decimal> {
    Some(
        (log.checked_exp()? - Decimal::ONE)
            .checked_mul(Decimal::ONE_HUNDRED)?
            .round_dp(PCT_DECIMALS),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Decimal {
        s.parse().unwrap()
    }

    /// Yearly EPS ending in `last`: profit of the shareholders ÷ shares, four decimals, from the
    /// twelve answers saved for the study of 2026-12-16 (`eodhd-test.md`).
    fn series(last: i32, eps: &[&str]) -> Vec<(i32, Decimal)> {
        let first = last + 1 - eps.len() as i32;
        (first..).zip(eps.iter().map(|e| d(e))).collect()
    }

    /// Exactly `pct` a year from 1 in 2011.
    fn steady(pct: &str, years: i32) -> Vec<(i32, Decimal)> {
        let factor = Decimal::ONE + d(pct) / Decimal::ONE_HUNDRED;
        let mut value = Decimal::ONE;
        (0..years)
            .map(|k| {
                let point = (2011 + k, value);
                value *= factor;
                point
            })
            .collect()
    }

    #[test]
    fn a_steady_growth_is_the_line_itself() {
        let line = TrendLine::fit(&steady("10", 8), &[]).unwrap();
        assert_eq!(line.growth_pct, d("10"));
        assert_eq!(line.spread_pct, d("0"));
        assert_eq!(line.gap_pct(2018, d("1.9487171")), Some(d("0")));
        assert!(line.warnings().is_empty());
    }

    #[test]
    fn only_the_last_ten_years_count() {
        // Five wild years before ten steady ones.
        let mut points = series(2010, &["9", "0.1", "-4", "30", "2"]);
        points.extend(steady("10", 10));
        let line = TrendLine::fit(&points, &[]).unwrap();
        assert_eq!(line.years, (2011..=2020).collect::<Vec<_>>());
        assert_eq!(line.growth_pct, d("10"));
        // Excluding one does not bring back the year 2010.
        let line = TrendLine::fit(&points, &[2015]).unwrap();
        assert_eq!(line.years.len(), 9);
        assert_eq!(line.years[0], 2011);
    }

    #[test]
    fn an_excluded_year_leaves_the_others_at_their_dates() {
        let mut points = steady("10", 6);
        points[2].1 = d("40");
        assert_ne!(TrendLine::fit(&points, &[]).unwrap().growth_pct, d("10"));
        let line = TrendLine::fit(&points, &[2013]).unwrap();
        assert_eq!(line.years, [2011, 2012, 2014, 2015, 2016]);
        assert_eq!(line.growth_pct, d("10"), "the gap still counts as a year");
        assert_eq!(line.spread_pct, d("0"));
    }

    #[test]
    fn a_loss_or_too_few_years_gives_the_reason() {
        let mut points = steady("10", 6);
        points[3].1 = d("0");
        assert_eq!(
            TrendLine::fit(&points, &[]),
            Err(NoTrendLine::NotPositive { year: 2014 })
        );
        points[3].1 = d("-2");
        assert_eq!(
            TrendLine::fit(&points, &[]),
            Err(NoTrendLine::NotPositive { year: 2014 })
        );
        assert!(TrendLine::fit(&points, &[2014]).is_ok());
        assert_eq!(
            TrendLine::fit(&points, &[2012, 2013, 2014, 2015, 2016]),
            Err(NoTrendLine::TooFewYears { kept: 1 })
        );
        assert_eq!(
            TrendLine::fit(&[], &[]),
            Err(NoTrendLine::TooFewYears { kept: 0 })
        );
    }

    #[test]
    fn a_warning_needs_more_than_its_threshold() {
        assert!(
            TrendLine::fit(&steady("20", 10), &[])
                .unwrap()
                .warnings()
                .is_empty()
        );
        assert_eq!(
            TrendLine::fit(&steady("20.01", 10), &[])
                .unwrap()
                .warnings(),
            [TrendWarning::FastGrowth]
        );
    }

    /// The twelve real companies. Expected figures from a separate floating-point script, not from
    /// this module: growth, spread, value of the line in the last year, gap, value five years later.
    #[test]
    fn twelve_real_companies() {
        use TrendWarning::{FastGrowth, Irregular};
        type Case<'a> = (
            &'a str,
            i32,
            [&'a str; 10],
            [&'a str; 5],
            &'a [TrendWarning],
        );
        #[rustfmt::skip]
        let cases: [Case; 12] = [
            ("Samsung", 2025, ["3159.3398", "5996.9997", "6460.9998", "3165.9206", "3841.0295", "5777.3734", "8057.2173", "2130.7381", "4949.9997", "6619.8633"],
                ["1.8", "48.6", "5055.27", "30.9", "5532.73"], &[Irregular]),
            ("TSMC", 2025, ["12.7925", "13.3048", "14.0011", "13.6499", "19.6967", "23.0054", "39.2041", "32.3379", "44.674", "66.2494"],
                ["20.5", "17.7", "54.82", "20.9", "139.34"], &[FastGrowth]),
            ("Apple", 2026, ["2.3017", "2.9765", "2.9714", "3.2753", "5.614", "6.1132", "6.1341", "6.0836", "7.465", "8.9791"],
                ["15.8", "13.0", "9.18", "-2.2", "19.14"], &[]),
            ("ABB", 2025, ["0.8816", "1.0303", "1.0159", "0.674", "2.4285", "2.2516", "1.2958", "2.0059", "2.1259", "2.594"],
                ["12.9", "35.4", "2.55", "1.7", "4.68"], &[Irregular]),
            ("ASML", 2025, ["3.6424", "4.7885", "6.0779", "6.1487", "8.4794", "14.3353", "14.1312", "19.8909", "19.2368", "24.7092"],
                ["24.3", "12.2", "26.78", "-7.7", "79.53"], &[FastGrowth]),
            ("LVMH", 2025, ["8.0572", "10.6446", "12.6092", "14.2327", "9.3255", "23.8859", "28.029", "30.3295", "25.116", "21.8444"],
                ["14.5", "29.2", "30.55", "-28.5", "60.14"], &[Irregular]),
            ("Microsoft", 2026, ["2.7074", "2.1261", "5.0613", "5.7635", "8.0535", "9.6469", "9.6843", "11.8002", "13.6413", "17.9457"],
                ["24.4", "21.0", "19.17", "-6.4", "57.08"], &[FastGrowth]),
            ("Nestlé", 2025, ["2.7546", "2.3099", "3.3571", "4.2975", "4.2934", "6.057", "3.4219", "4.233", "4.1878", "3.5066"],
                ["4.4", "24.9", "4.52", "-22.5", "5.62"], &[]),
            ("Novartis", 2025, ["2.7967", "3.2488", "5.3801", "5.0591", "3.5157", "10.6288", "3.1657", "7.0985", "5.8678", "7.1529"],
                ["8.6", "40.1", "7.18", "-0.4", "10.86"], &[Irregular]),
            ("Novo Nordisk", 2025, ["7.4811", "7.6934", "7.9665", "8.1876", "9.0038", "10.368", "12.2178", "18.7702", "22.6278", "23.0308"],
                ["15.2", "15.4", "21.79", "5.7", "44.14"], &[]),
            ("SAP", 2025, ["3.0375", "3.3456", "3.4196", "2.7814", "4.3528", "4.4542", "1.9438", "5.2025", "2.6475", "6.0945"],
                ["3.5", "36.6", "4.13", "47.6", "4.90"], &[Irregular]),
            ("Sika", 2025, ["3.6968", "4.2253", "4.5383", "4.7374", "5.1519", "6.5377", "7.2436", "6.6159", "7.7641", "6.5019"],
                ["8.0", "9.7", "7.84", "-17.1", "11.54"], &[]),
        ];
        for (name, last, eps, [growth, spread, value, gap, in_five], warnings) in cases {
            let line = TrendLine::fit(&series(last, &eps), &[]).unwrap();
            assert_eq!(line.growth_pct.round_dp(1), d(growth), "{name}");
            assert_eq!(line.spread_pct.round_dp(1), d(spread), "{name}");
            assert_eq!(line.value_in(last).unwrap().round_dp(2), d(value), "{name}");
            let actual = d(eps[9]);
            assert_eq!(
                line.gap_pct(last, actual).unwrap().round_dp(1),
                d(gap),
                "{name}"
            );
            assert_eq!(
                line.value_in(last + 5).unwrap().round_dp(2),
                d(in_five),
                "{name}"
            );
            assert_eq!(line.warnings(), warnings, "{name}");
        }
    }
}
