//! Interim (quarterly or half-yearly) periods, **measured, not trusted** (AD-4).
//!
//! A provider may call « quarterly » what is half-yearly: the last four LVMH entries cover two
//! years, and their earnings per share add up to 49.92 instead of 21.98. So no length is read from
//! a label. A period runs from the end of the previous one, and its length is accepted when:
//! - the periods of its fiscal year add up to the yearly sales and net profit
//!   ([`PeriodCheck::Confirmed`]); or
//! - its year is not published yet, and the same period of the last confirmed year ends in the same
//!   month (give or take the days of a 52/53-week year) and has the same length ([`PeriodCheck::SameRhythm`]).
//!
//! In a year not published yet, amounts added up since the start of the year (or the whole year in its
//! last row) would look like a quarter: a period far above what the same period of the last confirmed
//! year leads to expect is refused too.
//!
//! Every other period is **to check**, with its reason, and gives no trailing earnings per share.

use jiff::civil::Date;
use rust_decimal::Decimal;

/// How far the sum of a year's periods may be from the yearly figure: 2 % (owner, 2026-12-17).
fn year_tolerance() -> Decimal {
    Decimal::new(2, 2)
}

/// How far the latest share count may be from the median of the periods before it: 5 %. EODHD served
/// 1 935 million shares for ABB's third quarter of 2026, between 1 818 and 1 825 for the others.
fn share_count_tolerance() -> Decimal {
    Decimal::new(5, 2)
}

/// The age, in months, above which the last period no longer describes « the last twelve months ». A
/// half-yearly company's last period is at most about ten months old when the next one is published.
const MAX_AGE_MONTHS: u32 = 12;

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
    /// Its sales look added up since the start of the year, not those of the period alone.
    LooksCumulative,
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
    /// The currency its row states; `None` when it states none.
    pub currency: Option<String>,
    pub check: PeriodCheck,
    /// The label of the published fiscal year whose closing covers it; `None` after the last
    /// published year. A study flags that year when its periods do not add up (E03-REQ-129).
    pub fiscal_year: Option<i32>,
}

/// The earnings per share of the last twelve months, as a fact: its period and currency included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrailingEps {
    pub value: Decimal,
    /// The sales of the same periods, summed (E01-REQ-30, from `ssg-1.8.0`): the start of the
    /// sales projection, from the same quarterly data as the EPS, so that both end on one day.
    pub sales: Decimal,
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
    /// The last period ends before the last published year, or more than twelve months ago.
    Outdated,
    /// The share count is missing, not positive, or far from those of the other periods.
    ShareCountToCheck,
    /// The statements do not state their currency.
    UnknownCurrency,
    /// The sales of the twelve months add up beyond what a figure holds: neither the EPS nor the
    /// sales of those months are written, and the share count is not at fault.
    SalesOutOfRange,
}

/// Whole months from one period end to another, a few days of drift allowed (52-week years).
fn months_between(from: Date, to: Date) -> u32 {
    let days = i64::from((to - from).get_days());
    // Rounded to the nearest month of 365.25 / 12 days, in whole numbers.
    let months = (days * 4800 + 73_050) / 146_100;
    u32::try_from(months).unwrap_or(0)
}

fn near(value: Decimal, reference: Decimal, tolerance: Decimal) -> bool {
    value
        .checked_sub(reference)
        .and_then(|gap| gap.abs().checked_div(reference.abs()))
        .is_some_and(|gap| gap <= tolerance)
}

/// The sum, `None` beyond what a `Decimal` holds (served figures are not trusted to be sane).
fn checked_sum(values: impl IntoIterator<Item = Decimal>) -> Option<Decimal> {
    values
        .into_iter()
        .try_fold(Decimal::ZERO, Decimal::checked_add)
}

fn adds_up(periods: &[&ReportedPeriod], year: &ReportedPeriod) -> bool {
    let close = |sum: Option<Decimal>, whole| sum.is_some_and(|s| near(s, whole, year_tolerance()));
    close(checked_sum(periods.iter().map(|p| p.sales)), year.sales)
        && close(
            checked_sum(periods.iter().map(|p| p.net_profit)),
            year.net_profit,
        )
}

fn other_currency(period: &ReportedPeriod, year: Option<&ReportedPeriod>) -> bool {
    period.currency.is_some() && period.currency != year.and_then(|y| y.currency.clone())
}

/// Whether at least half of a year's periods state another currency than the year. One stray label
/// among correct ones is contradicted by the sum: EODHD names CHF for Novartis's second quarter of
/// 2025, whose amount adds up to the year in USD.
fn mostly_other_currency(periods: &[&ReportedPeriod], year: &ReportedPeriod) -> bool {
    let others = periods
        .iter()
        .filter(|p| other_currency(p, Some(year)))
        .count();
    others * 2 >= periods.len()
}

/// One period of the last confirmed year, and the sales of that year before it.
struct KnownPeriod {
    end: Date,
    months: u32,
    sales: Decimal,
    sales_before: Decimal,
}

/// Whether `sales` look added up since the start of the year: nearer to such a total than to one
/// period, both by the same period of the last confirmed year and by that period's weight applied to
/// what this year already holds (`before`). Either test alone refuses sound companies: the first on
/// steady growth, the second after a weak first quarter. A quarter that jumps far above both (NVIDIA
/// in 2023) cannot be told from a total: it is refused until its year is published.
fn looks_cumulative(sales: Decimal, before: Decimal, known: &KnownPeriod) -> bool {
    if before.is_zero() && known.sales_before.is_zero() {
        return false; // The first period of the year: alone or added up, it is the same amount.
    }
    let half = Decimal::new(5, 1);
    let by_last_year = known
        .sales_before
        .checked_mul(half)
        .and_then(|h| h.checked_add(known.sales));
    let by_this_year = known
        .sales
        .checked_div(known.sales_before)
        .and_then(|weight| weight.checked_add(half))
        .and_then(|weight| weight.checked_mul(before));
    let above = |limit: Option<Decimal>| limit.is_none_or(|l| sales > l);
    above(by_last_year) && above(by_this_year)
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

    let mut out: Vec<InterimPeriod> = Vec::new();
    // The periods of the last confirmed year.
    let mut rhythm: Vec<KnownPeriod> = Vec::new();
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
                && !mostly_other_currency(&inside, y)
                && adds_up(&inside, y)
        });
        if confirmed {
            rhythm.clear();
        }
        // The year whose statements a period is compared with: its own, or the last published one.
        let reference = year.or(years.last()).copied();
        let mut start = year_start;
        let mut before = Some(Decimal::ZERO);
        for p in inside {
            let months = months_between(start, p.end);
            let known = rhythm
                .iter()
                .find(|k| months_between(k.end, p.end).is_multiple_of(12) && k.months == months);
            let check = if confirmed {
                rhythm.push(KnownPeriod {
                    end: p.end,
                    months,
                    sales: p.sales,
                    sales_before: before.unwrap_or_default(),
                });
                PeriodCheck::Confirmed
            } else if other_currency(p, reference) {
                PeriodCheck::ToCheck(ToCheck::OtherCurrency)
            } else if year.is_some() {
                PeriodCheck::ToCheck(ToCheck::DoesNotAddUp)
            } else if let Some(known) = known {
                if before.is_none_or(|b| looks_cumulative(p.sales, b, known)) {
                    PeriodCheck::ToCheck(ToCheck::LooksCumulative)
                } else {
                    PeriodCheck::SameRhythm
                }
            } else {
                PeriodCheck::ToCheck(ToCheck::UnknownRhythm)
            };
            before = before.and_then(|b| b.checked_add(p.sales));
            out.push(InterimPeriod {
                start: start.tomorrow().unwrap_or(start),
                end: p.end,
                months,
                sales: p.sales,
                net_profit: p.net_profit,
                shares: p.shares,
                currency: p.currency.clone(),
                check,
                fiscal_year: year.map(|y| crate::adapters::common::fiscal_label(y.end)),
            });
            start = p.end;
        }
        if let Some(y) = year {
            year_start = y.end;
        }
    }
    out
}

/// The earnings per share of the last twelve months before `today`: net profit of the periods that
/// cover them, over the latest share count, in the currency of the last yearly statement — with the
/// sales of the same periods (E01-REQ-30): no trailing sales without trailing earnings. Rounded to
/// 4 decimals like the other per-share figures (#119). `periods` come from [`measure_periods`] on the
/// same `yearly` statements.
pub fn trailing_eps(
    yearly: &[ReportedPeriod],
    periods: &[InterimPeriod],
    today: Date,
) -> Result<TrailingEps, NoTrailingEps> {
    let latest = periods.last().ok_or(NoTrailingEps::NotServed)?;
    let year = yearly
        .iter()
        .max_by_key(|y| y.end)
        .ok_or(NoTrailingEps::NotServed)?;
    if months_between(latest.end, year.end) > 0
        || months_between(latest.end, today) > MAX_AGE_MONTHS
    {
        return Err(NoTrailingEps::Outdated);
    }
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
    let currency = year
        .currency
        .as_deref()
        .ok_or(NoTrailingEps::UnknownCurrency)?;
    let to_check = NoTrailingEps::ShareCountToCheck;
    // The latest count never takes part in its own reference: with two half-years it would pull the
    // median half-way to itself. A single period of twelve months is compared with the one before it.
    let compared = periods.len().min(window.len().max(2));
    let mut counts = periods[periods.len() - compared..]
        .iter()
        .map(|p| p.shares.filter(|s| *s > Decimal::ZERO))
        .collect::<Option<Vec<_>>>()
        .ok_or(to_check)?;
    let shares = counts.pop().ok_or(to_check)?;
    counts.sort();
    // Of an even number of counts, the lower middle one: a count that was served, not a mean.
    let median = counts
        .get(counts.len().saturating_sub(1) / 2)
        .ok_or(to_check)?;
    if !near(shares, *median, share_count_tolerance()) {
        return Err(to_check);
    }
    let value = checked_sum(window.iter().map(|p| p.net_profit))
        .and_then(|profit| profit.checked_div(shares))
        .ok_or(to_check)?;
    let sales =
        checked_sum(window.iter().map(|p| p.sales)).ok_or(NoTrailingEps::SalesOutOfRange)?;
    Ok(TrailingEps {
        value: value.round_dp(4),
        sales,
        currency: currency.to_string(),
        period_start: window[window.len() - 1].start,
        period_end: latest.end,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    const TODAY: Date = date(2026, 12, 17);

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
        let eps = trailing_eps(&yearly, &periods, TODAY).unwrap();
        assert_eq!(eps.value.round_dp(1), Decimal::new(220, 1), "not 49.92");
        assert_eq!(eps.period_start, date(2025, 7, 1));
        assert_eq!(eps.period_end, date(2026, 6, 30));
        assert_eq!(eps.currency, "EUR");
        // E01-REQ-30 (ssg-1.8.0) — the sales of the same two half-years: 40 997 + 38 644.
        assert_eq!(eps.sales, Decimal::from(79_641));
    }

    /// E01-REQ-30, 31 — quarters of 2025 that add up to the year, three of 2026: the trailing sales
    /// are those of the last four, 420 + 430 + 440 + 450 = 1 740, on the EPS's twelve months.
    #[test]
    fn the_trailing_sales_are_those_of_the_trailing_earnings_periods() {
        let yearly = [
            row((2024, 12, 31), 1_464, 146, 100),
            row((2025, 12, 31), 1_650, 165, 100),
        ];
        let interim = [
            row((2025, 3, 31), 390, 39, 100),
            row((2025, 6, 30), 400, 40, 100),
            row((2025, 9, 30), 440, 44, 100),
            row((2025, 12, 31), 420, 42, 100),
            row((2026, 3, 31), 430, 43, 100),
            row((2026, 6, 30), 440, 44, 100),
            row((2026, 9, 30), 450, 45, 100),
        ];
        let periods = measure_periods(&yearly, &interim);
        let eps = trailing_eps(&yearly, &periods, TODAY).unwrap();
        assert_eq!(eps.sales, Decimal::from(1_740));
        assert_eq!(eps.value, Decimal::new(174, 2));
        assert_eq!(
            (eps.period_start, eps.period_end),
            (date(2025, 10, 1), date(2026, 9, 30))
        );
        // A share count far off: neither the EPS nor the sales of those months.
        let mut far = interim.to_vec();
        far[6].shares = Some(Decimal::from(200));
        let periods = measure_periods(&yearly, &far);
        assert_eq!(
            trailing_eps(&yearly, &periods, TODAY),
            Err(NoTrailingEps::ShareCountToCheck)
        );
        // Sales that add up beyond what a figure holds: a reason of their own, not the share count.
        let mut huge = measure_periods(&yearly, &interim);
        let last = huge.len() - 1;
        huge[last].sales = Decimal::MAX;
        huge[last - 1].sales = Decimal::MAX;
        assert_eq!(
            trailing_eps(&yearly, &huge, TODAY),
            Err(NoTrailingEps::SalesOutOfRange)
        );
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
            trailing_eps(&yearly, &periods, TODAY)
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
            trailing_eps(&yearly, &periods, date(2025, 2, 1)),
            Err(NoTrailingEps::PeriodToCheck(to_check))
        );
    }

    /// A fiscal year ending in June that does not add up: its quarters of the autumn and of the
    /// winter before belong to it, not to the calendar year of their end (story 3.10).
    #[test]
    fn a_period_names_the_fiscal_year_whose_closing_covers_it() {
        let yearly = [
            row((2024, 6, 30), 1_000, 100, 10),
            row((2025, 6, 30), 1_100, 110, 10),
        ];
        let interim = [
            row((2024, 9, 30), 300, 30, 10),
            row((2024, 12, 31), 300, 30, 10),
            row((2025, 3, 31), 300, 30, 10),
            row((2025, 6, 30), 900, 30, 10),
            row((2025, 9, 30), 280, 28, 10),
        ];
        let periods = measure_periods(&yearly, &interim);
        let found: Vec<_> = periods
            .iter()
            .map(|p| (p.end, p.check, p.fiscal_year))
            .collect();
        let off = PeriodCheck::ToCheck(ToCheck::DoesNotAddUp);
        assert_eq!(found[0], (date(2024, 9, 30), off, Some(2025)));
        assert_eq!(found[1], (date(2024, 12, 31), off, Some(2025)));
        assert_eq!(found[3], (date(2025, 6, 30), off, Some(2025)));
        assert_eq!(found[4].2, None, "after the last published year");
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
        assert!(trailing_eps(&yearly, &periods, TODAY).is_err());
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
            trailing_eps(&yearly, &measure_periods(&yearly, &interim), TODAY).map(|e| e.value)
        };
        assert_eq!(eps_with(100), Ok(Decimal::from(4)));
        assert!(eps_with(105).is_ok());
        assert_eq!(eps_with(106), Err(NoTrailingEps::ShareCountToCheck));
        assert_eq!(eps_with(0), Err(NoTrailingEps::ShareCountToCheck));
    }

    #[test]
    fn nothing_served_or_too_short_a_history_is_named() {
        assert_eq!(
            trailing_eps(&lvmh().0, &[], TODAY),
            Err(NoTrailingEps::NotServed)
        );
        let (yearly, interim) = lvmh();
        let periods = measure_periods(&yearly, &interim);
        assert_eq!(
            trailing_eps(&yearly, &periods[4..], TODAY),
            Err(NoTrailingEps::NotTwelveMonths)
        );
        let mut unnamed = yearly.clone();
        unnamed[2].currency = None;
        assert_eq!(
            trailing_eps(&unnamed, &periods, TODAY),
            Err(NoTrailingEps::UnknownCurrency)
        );
        assert!(measure_periods(&[], &interim).is_empty());
    }

    /// Two years of quarters, 2025 confirmed, then the given rows of 2026.
    fn quarters_then(next: &[ReportedPeriod]) -> (Vec<ReportedPeriod>, Vec<ReportedPeriod>) {
        let yearly = vec![
            row((2024, 12, 31), 4_000, 400, 100),
            row((2025, 12, 31), 4_000, 400, 100),
        ];
        let mut interim: Vec<_> = [(3, 31), (6, 30), (9, 30), (12, 31)]
            .iter()
            .map(|(m, d)| row((2025, *m, *d), 1_000, 100, 100))
            .collect();
        interim.extend_from_slice(next);
        (yearly, interim)
    }

    fn eps(
        yearly: &[ReportedPeriod],
        interim: &[ReportedPeriod],
    ) -> Result<Decimal, NoTrailingEps> {
        trailing_eps(yearly, &measure_periods(yearly, interim), TODAY).map(|e| e.value)
    }

    #[test]
    fn earnings_older_than_the_last_year_or_than_twelve_months_are_outdated() {
        // Quarters stop in 2025 while 2026 is published, with a loss.
        let (mut yearly, interim) = quarters_then(&[]);
        assert_eq!(eps(&yearly, &interim), Ok(Decimal::from(4)));
        yearly.push(row((2026, 11, 30), 4_000, -400, 100));
        assert_eq!(eps(&yearly, &interim), Err(NoTrailingEps::Outdated));

        let (yearly, interim) = quarters_then(&[]);
        let periods = measure_periods(&yearly, &interim);
        let at = |today| trailing_eps(&yearly, &periods, today).map(|e| e.value);
        assert!(at(date(2026, 12, 31)).is_ok());
        assert_eq!(at(date(2027, 2, 1)), Err(NoTrailingEps::Outdated));
    }

    #[test]
    fn amounts_added_up_since_the_start_of_the_year_are_to_check() {
        let cumulative = Err(NoTrailingEps::PeriodToCheck(ToCheck::LooksCumulative));
        let q1 = row((2026, 3, 31), 1_000, 100, 100);
        // June holds the first half, not the second quarter.
        let (y, i) = quarters_then(&[q1.clone(), row((2026, 6, 30), 2_000, 200, 100)]);
        assert_eq!(eps(&y, &i), cumulative);
        // December holds the whole year before the yearly statement is served.
        let (y, i) = quarters_then(&[
            q1,
            row((2026, 6, 30), 1_000, 100, 100),
            row((2026, 9, 30), 1_000, 100, 100),
            row((2026, 12, 31), 4_000, 400, 100),
        ]);
        assert_eq!(eps(&y, &i), cumulative);
        // Sales three times those of the year before, in both quarters: growth, not a sum.
        let (y, i) = quarters_then(&[
            row((2026, 3, 31), 3_000, 300, 100),
            row((2026, 6, 30), 3_900, 400, 100),
        ]);
        assert_eq!(eps(&y, &i), Ok(Decimal::from(9)));
    }

    #[test]
    fn a_seasonal_quarter_after_a_weak_one_is_not_a_total() {
        let yearly = [
            row((2024, 9, 30), 3_551, 400, 100),
            row((2025, 9, 30), 3_551, 400, 100),
        ];
        let interim = [
            row((2024, 12, 31), 527, 10, 100),
            row((2025, 3, 31), 1_532, 250, 100),
            row((2025, 6, 30), 1_119, 150, 100),
            row((2025, 9, 30), 373, -10, 100),
            row((2025, 12, 31), 410, 10, 100),
            row((2026, 3, 31), 1_525, 250, 100),
        ];
        assert_eq!(eps(&yearly, &interim), Ok(Decimal::from(4)));
    }

    #[test]
    fn a_quarter_of_a_52_53_week_year_may_end_in_another_month() {
        let yearly = [
            row((2024, 12, 31), 4_000, 400, 100),
            row((2025, 12, 31), 4_000, 400, 100),
        ];
        let interim = [
            row((2025, 3, 28), 1_000, 100, 100),
            row((2025, 6, 27), 1_000, 100, 100),
            row((2025, 9, 26), 1_000, 100, 100),
            row((2025, 12, 31), 1_000, 100, 100),
            row((2026, 4, 3), 1_000, 100, 100),
        ];
        let periods = measure_periods(&yearly, &interim);
        assert_eq!(periods[4].check, PeriodCheck::SameRhythm);
        assert_eq!(eps(&yearly, &interim), Ok(Decimal::from(4)));
    }

    #[test]
    fn half_years_hold_the_share_count_to_the_same_five_percent() {
        let eps_with = |last: i64| {
            let (yearly, mut interim) = lvmh();
            interim[4].shares = Some(Decimal::from(last));
            eps(&yearly, &interim)
        };
        assert!(eps_with(522).is_ok(), "4.8 % above 498");
        assert_eq!(eps_with(547), Err(NoTrailingEps::ShareCountToCheck));
    }

    #[test]
    fn one_stray_currency_label_in_a_year_that_adds_up_is_not_believed() {
        let (yearly, mut interim) = quarters_then(&[]);
        interim[1].currency = Some("CHF".to_string());
        assert_eq!(eps(&yearly, &interim), Ok(Decimal::from(4)));
        interim[2].currency = Some("CHF".to_string());
        assert!(eps(&yearly, &interim).is_err(), "half of them: to check");
    }

    #[test]
    fn another_currency_in_a_published_year_is_to_check() {
        let (yearly, mut interim) = lvmh();
        interim[3].currency = Some("USD".to_string());
        let periods = measure_periods(&yearly, &interim);
        assert_eq!(
            periods[3].check,
            PeriodCheck::ToCheck(ToCheck::OtherCurrency)
        );
        assert!(trailing_eps(&yearly, &periods, TODAY).is_err());
    }

    #[test]
    fn amounts_beyond_a_decimal_are_refused_not_a_panic() {
        let (mut yearly, mut interim) = quarters_then(&[]);
        for p in yearly.iter_mut().chain(interim.iter_mut()) {
            p.sales = Decimal::MAX;
            p.net_profit = Decimal::MAX;
        }
        assert!(eps(&yearly, &interim).is_err());
    }
}
