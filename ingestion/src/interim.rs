//! Interim (quarterly or half-yearly) periods, **measured, not trusted** (AD-4).
//!
//! A provider may call « quarterly » what is half-yearly: the last four LVMH entries cover two
//! years, and their earnings per share add up to 49.92 instead of 21.98. So no length is read from
//! a label. A period runs from the end of the previous one, and its length is accepted when:
//! - the periods of its fiscal year add up to the yearly sales and net profit
//!   ([`PeriodCheck::Confirmed`]); or
//! - its year is not published yet, and the same period of the last confirmed year ends in the same
//!   month and has the same length ([`PeriodCheck::SameRhythm`]).
//!
//! Every other period is **to check**, with its reason, and gives no trailing earnings per share.

use jiff::civil::Date;
use rust_decimal::Decimal;

/// How far the sum of a year's periods may be from the yearly figure: 2 % (owner, 2026-12-17).
fn year_tolerance() -> Decimal {
    Decimal::new(2, 2)
}

/// How far the latest share count may be from the median of the trailing periods: 5 %. EODHD served
/// 1 935 million shares for ABB's third quarter of 2026, between 1 818 and 1 825 for the others.
fn share_count_tolerance() -> Decimal {
    Decimal::new(5, 2)
}

/// One published set of figures, as served. Profit is the profit of the common shareholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedPeriod {
    pub end: Date,
    pub sales: Decimal,
    pub net_profit: Decimal,
    /// The diluted share count served with it.
    pub shares: Option<Decimal>,
    /// The currency the row states; `None` when it states none.
    pub currency: Option<String>,
}

/// Why a period's length cannot be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToCheck {
    /// The periods do not add up to the fiscal year.
    DoesNotAddUp,
    /// No confirmed year has the same period, so nothing supports its length.
    UnknownRhythm,
    /// Its currency is not the one of the yearly statements.
    OtherCurrency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeriodCheck {
    Confirmed,
    SameRhythm,
    ToCheck(ToCheck),
}

/// A period with its measured length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterimPeriod {
    /// Its first day: the day after the previous period.
    pub start: Date,
    pub end: Date,
    pub months: u32,
    pub sales: Decimal,
    pub net_profit: Decimal,
    pub shares: Option<Decimal>,
    pub check: PeriodCheck,
}

/// The earnings per share of the last twelve months, as a fact: its period and currency included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrailingEps {
    pub value: Decimal,
    pub currency: String,
    pub period_start: Date,
    pub period_end: Date,
}

/// Why there are no trailing earnings per share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoTrailingEps {
    /// The provider serves no interim statements.
    NotServed,
    /// A period of the last twelve months is to check.
    PeriodToCheck(ToCheck),
    /// The latest periods do not cover exactly twelve months.
    NotTwelveMonths,
    /// The share count is missing, not positive, or far from those of the other periods.
    ShareCountToCheck,
    /// The statements do not state their currency.
    UnknownCurrency,
}

/// Whole months from one period end to another, a few days of drift allowed (52-week years).
fn months_between(from: Date, to: Date) -> u32 {
    let days = i64::from((to - from).get_days());
    // Rounded to the nearest month of 365.25 / 12 days, in whole numbers.
    let months = (days * 4800 + 73_050) / 146_100;
    u32::try_from(months).unwrap_or(0)
}

fn near(value: Decimal, reference: Decimal, tolerance: Decimal) -> bool {
    (value - reference)
        .abs()
        .checked_div(reference.abs())
        .is_some_and(|gap| gap <= tolerance)
}

fn adds_up(periods: &[&ReportedPeriod], year: &ReportedPeriod) -> bool {
    let sum = |f: fn(&ReportedPeriod) -> Decimal| periods.iter().map(|p| f(p)).sum::<Decimal>();
    near(sum(|p| p.sales), year.sales, year_tolerance())
        && near(sum(|p| p.net_profit), year.net_profit, year_tolerance())
}

/// Measure every interim period that ends after the first yearly statement, oldest first.
pub fn measure_periods(
    yearly: &[ReportedPeriod],
    interim: &[ReportedPeriod],
) -> Vec<InterimPeriod> {
    let mut years: Vec<&ReportedPeriod> = yearly.iter().collect();
    years.sort_by_key(|y| y.end);
    let mut periods: Vec<&ReportedPeriod> = interim.iter().collect();
    periods.sort_by_key(|p| p.end);
    let Some(first) = years.first() else {
        return Vec::new();
    };
    let statement_currency = years.last().and_then(|y| y.currency.as_deref());

    let mut out: Vec<InterimPeriod> = Vec::new();
    // (month of the period end, length in months) of the last confirmed year.
    let mut rhythm: Vec<(i8, u32)> = Vec::new();
    let mut year_start = first.end;
    for year in years.iter().skip(1).map(Some).chain([None]) {
        let inside: Vec<&ReportedPeriod> = periods
            .iter()
            .copied()
            .filter(|p| p.end > year_start && year.is_none_or(|y| p.end <= y.end))
            .collect();
        // A year whose last period ends elsewhere than the year itself cannot add up.
        let confirmed = year.is_some_and(|y| {
            inside
                .last()
                .is_some_and(|p| months_between(p.end, y.end) == 0)
                && adds_up(&inside, y)
        });
        if confirmed {
            rhythm.clear();
        }
        let mut start = year_start;
        for p in inside {
            let months = months_between(start, p.end);
            let check = if confirmed {
                rhythm.push((p.end.month(), months));
                PeriodCheck::Confirmed
            } else if year.is_some() {
                PeriodCheck::ToCheck(ToCheck::DoesNotAddUp)
            } else if p.currency.is_some() && p.currency.as_deref() != statement_currency {
                PeriodCheck::ToCheck(ToCheck::OtherCurrency)
            } else if rhythm.contains(&(p.end.month(), months)) {
                PeriodCheck::SameRhythm
            } else {
                PeriodCheck::ToCheck(ToCheck::UnknownRhythm)
            };
            out.push(InterimPeriod {
                start: start.tomorrow().unwrap_or(start),
                end: p.end,
                months,
                sales: p.sales,
                net_profit: p.net_profit,
                shares: p.shares,
                check,
            });
            start = p.end;
        }
        if let Some(y) = year {
            year_start = y.end;
        }
    }
    out
}

/// The earnings per share of the last twelve months: net profit of the periods that cover them,
/// over the latest share count. Rounded to 4 decimals like the other per-share figures (#119).
pub fn trailing_eps(
    periods: &[InterimPeriod],
    statement_currency: Option<&str>,
) -> Result<TrailingEps, NoTrailingEps> {
    let latest = periods.last().ok_or(NoTrailingEps::NotServed)?;
    let mut window: Vec<&InterimPeriod> = Vec::new();
    let mut months = 0;
    for p in periods.iter().rev() {
        if let PeriodCheck::ToCheck(why) = p.check {
            return Err(NoTrailingEps::PeriodToCheck(why));
        }
        window.push(p);
        months += p.months;
        if months >= 12 {
            break;
        }
    }
    if months != 12 {
        return Err(NoTrailingEps::NotTwelveMonths);
    }
    let currency = statement_currency.ok_or(NoTrailingEps::UnknownCurrency)?;
    let mut counts = window
        .iter()
        .map(|p| p.shares.filter(|s| *s > Decimal::ZERO))
        .collect::<Option<Vec<_>>>()
        .ok_or(NoTrailingEps::ShareCountToCheck)?;
    let shares = counts[0];
    counts.sort();
    let mid = counts.len() / 2;
    let median = if counts.len() % 2 == 1 {
        counts[mid]
    } else {
        (counts[mid - 1] + counts[mid]) / Decimal::TWO
    };
    if !near(shares, median, share_count_tolerance()) {
        return Err(NoTrailingEps::ShareCountToCheck);
    }
    let net_profit: Decimal = window.iter().map(|p| p.net_profit).sum();
    let value = net_profit
        .checked_div(shares)
        .ok_or(NoTrailingEps::ShareCountToCheck)?;
    Ok(TrailingEps {
        value: value.round_dp(4),
        currency: currency.to_string(),
        period_start: window[window.len() - 1].start,
        period_end: latest.end,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    /// A row in millions: `(year, month, day)`, sales, net profit, shares.
    fn row(end: (i16, i8, i8), sales: i64, profit: i64, shares: i64) -> ReportedPeriod {
        ReportedPeriod {
            end: date(end.0, end.1, end.2),
            sales: Decimal::from(sales),
            net_profit: Decimal::from(profit),
            shares: (shares > 0).then(|| Decimal::from(shares)),
            currency: Some("EUR".to_string()),
        }
    }

    /// LVMH's published figures, in millions of euros: EODHD lists them as « quarterly ».
    fn lvmh() -> (Vec<ReportedPeriod>, Vec<ReportedPeriod>) {
        (
            vec![
                row((2023, 12, 31), 86_153, 15_174, 500),
                row((2024, 12, 31), 84_683, 12_550, 500),
                row((2025, 12, 31), 80_807, 10_878, 498),
            ],
            vec![
                row((2024, 6, 30), 41_677, 7_267, 500),
                row((2024, 12, 31), 43_006, 5_283, 499),
                row((2025, 6, 30), 39_810, 5_698, 499),
                row((2025, 12, 31), 40_997, 5_180, 498),
                row((2026, 6, 30), 38_644, 5_697, 495),
            ],
        )
    }

    fn checks(periods: &[InterimPeriod]) -> Vec<(u32, PeriodCheck)> {
        periods.iter().map(|p| (p.months, p.check)).collect()
    }

    #[test]
    fn half_years_are_recognised_and_give_twelve_months_not_twenty_four() {
        let (yearly, interim) = lvmh();
        let periods = measure_periods(&yearly, &interim);
        assert_eq!(
            checks(&periods),
            [
                (6, PeriodCheck::Confirmed),
                (6, PeriodCheck::Confirmed),
                (6, PeriodCheck::Confirmed),
                (6, PeriodCheck::Confirmed),
                (6, PeriodCheck::SameRhythm),
            ]
        );
        let eps = trailing_eps(&periods, Some("EUR")).unwrap();
        assert_eq!(eps.value.round_dp(1), Decimal::new(220, 1), "not 49.92");
        assert_eq!(eps.period_start, date(2025, 7, 1));
        assert_eq!(eps.period_end, date(2026, 6, 30));
        assert_eq!(eps.currency, "EUR");
    }

    #[test]
    fn quarters_of_a_fiscal_year_ending_in_september_last_three_months() {
        // Apple, in millions of dollars.
        let yearly = [
            row((2025, 9, 30), 416_161, 112_010, 15_005),
            row((2026, 9, 30), 478_834, 132_175, 14_720),
        ];
        let interim = [
            row((2025, 12, 31), 143_756, 42_097, 14_810),
            row((2026, 3, 31), 111_184, 29_578, 14_726),
            row((2026, 6, 30), 109_417, 29_789, 14_715),
            row((2026, 9, 30), 114_477, 30_711, 14_630),
        ];
        let periods = measure_periods(&yearly, &interim);
        assert_eq!(checks(&periods), [(3, PeriodCheck::Confirmed); 4]);
        assert_eq!(
            trailing_eps(&periods, Some("USD"))
                .unwrap()
                .value
                .round_dp(2),
            Decimal::new(903, 2)
        );
    }

    /// Sika 2024: a stray third quarter beside two half-years, 1.26 times the year.
    #[test]
    fn periods_that_do_not_add_up_to_their_year_are_to_check() {
        let yearly = [
            row((2023, 12, 31), 11_239, 1_062, 160),
            row((2024, 12, 31), 11_763, 1_246, 160),
        ];
        let interim = [
            row((2024, 6, 30), 5_835, 576, 160),
            row((2024, 9, 30), 3_080, 345, 0),
            row((2024, 12, 31), 5_928, 670, 161),
        ];
        let periods = measure_periods(&yearly, &interim);
        let to_check = ToCheck::DoesNotAddUp;
        assert!(
            periods
                .iter()
                .all(|p| p.check == PeriodCheck::ToCheck(to_check))
        );
        assert_eq!(
            trailing_eps(&periods, Some("CHF")),
            Err(NoTrailingEps::PeriodToCheck(to_check))
        );
    }

    #[test]
    fn two_percent_is_the_limit_on_sales_and_on_profit() {
        let check = |sales: i64, profit: i64| {
            let yearly = [
                row((2024, 12, 31), 1_000, 100, 10),
                row((2025, 12, 31), 10_000, 1_000, 10),
            ];
            let interim = [
                row((2025, 6, 30), 5_000, 500, 10),
                row((2025, 12, 31), sales, profit, 10),
            ];
            measure_periods(&yearly, &interim)[1].check
        };
        let off = PeriodCheck::ToCheck(ToCheck::DoesNotAddUp);
        assert_eq!(check(5_200, 520), PeriodCheck::Confirmed, "exactly 2 %");
        assert_eq!(check(4_800, 480), PeriodCheck::Confirmed);
        assert_eq!(check(5_201, 500), off);
        assert_eq!(check(5_000, 479), off);
    }

    #[test]
    fn a_new_year_must_follow_the_last_confirmed_rhythm() {
        let (yearly, mut interim) = lvmh();
        // A first quarter appears: no confirmed year has it, nor a second « quarter » after it.
        interim.insert(4, row((2026, 3, 31), 19_000, 2_800, 495));
        let periods = measure_periods(&yearly, &interim);
        let unknown = PeriodCheck::ToCheck(ToCheck::UnknownRhythm);
        assert_eq!(periods[4].check, unknown);
        assert_eq!(
            periods[5].check, unknown,
            "three months, where six are known"
        );
        assert!(trailing_eps(&periods, Some("EUR")).is_err());
    }

    #[test]
    fn a_missing_first_quarter_does_not_make_the_second_one_six_months_long() {
        let yearly = [
            row((2024, 12, 31), 4_000, 400, 10),
            row((2025, 12, 31), 4_000, 400, 10),
        ];
        let quarters = [(3, 31), (6, 30), (9, 30), (12, 31)];
        let mut interim: Vec<_> = quarters
            .iter()
            .map(|(m, d)| row((2025, *m, *d), 1_000, 100, 10))
            .collect();
        interim.push(row((2026, 6, 30), 1_000, 100, 10));
        let periods = measure_periods(&yearly, &interim);
        assert_eq!(
            periods[4].check,
            PeriodCheck::ToCheck(ToCheck::UnknownRhythm)
        );
    }

    #[test]
    fn another_currency_in_the_current_year_is_to_check() {
        let (yearly, mut interim) = lvmh();
        interim[4].currency = Some("USD".to_string());
        assert_eq!(
            measure_periods(&yearly, &interim)[4].check,
            PeriodCheck::ToCheck(ToCheck::OtherCurrency)
        );
        interim[4].currency = None;
        assert_eq!(
            measure_periods(&yearly, &interim)[4].check,
            PeriodCheck::SameRhythm
        );
    }

    #[test]
    fn a_share_count_far_from_the_others_gives_no_trailing_eps() {
        let eps_with = |last: i64| {
            let yearly = [
                row((2024, 12, 31), 4_000, 400, 100),
                row((2025, 12, 31), 4_000, 400, 100),
            ];
            let interim = [
                row((2025, 3, 31), 1_000, 100, 100),
                row((2025, 6, 30), 1_000, 100, 100),
                row((2025, 9, 30), 1_000, 100, 100),
                row((2025, 12, 31), 1_000, 100, last),
            ];
            trailing_eps(&measure_periods(&yearly, &interim), Some("EUR")).map(|e| e.value)
        };
        assert_eq!(eps_with(100), Ok(Decimal::from(4)));
        assert!(eps_with(105).is_ok());
        assert_eq!(eps_with(106), Err(NoTrailingEps::ShareCountToCheck));
        assert_eq!(eps_with(0), Err(NoTrailingEps::ShareCountToCheck));
    }

    #[test]
    fn nothing_served_or_too_short_a_history_is_named() {
        assert_eq!(
            trailing_eps(&[], Some("EUR")),
            Err(NoTrailingEps::NotServed)
        );
        let (yearly, interim) = lvmh();
        let periods = measure_periods(&yearly, &interim);
        assert_eq!(
            trailing_eps(&periods[4..], Some("EUR")),
            Err(NoTrailingEps::NotTwelveMonths)
        );
        assert_eq!(
            trailing_eps(&periods, None),
            Err(NoTrailingEps::UnknownCurrency)
        );
        assert!(measure_periods(&[], &interim).is_empty());
    }
}
