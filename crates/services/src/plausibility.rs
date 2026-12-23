//! The plausibility checks of the yearly figures of a study (E03-REQ-129, 130): EODHD figures are
//! trusted (owner decision of 2026-12-21), and only a figure that these checks flag asks for a
//! member's check. A check flags; it never changes a figure or a tag (INV-1).
//!
//! PURE: from the years of the window and the stored interim periods of the security.

use crate::studies::YearView;
use rust_decimal::Decimal;
use steadyinvest_store::StoredInterim;

/// A change of sales or EPS from one year to the next above this many per cent makes the figure
/// suspicious: the owner's starting value (2026-12-21), stated in both manuals. Strictly above:
/// exactly 50 % is not flagged.
pub const SUSPICIOUS_CHANGE_PCT: Decimal = Decimal::from_parts(50, 0, 0, false, 0);

/// The two series whose change from year to year is checked, and whose gaps are flagged.
const SERIES: [&str; 2] = ["sales", "eps"];

/// Why a figure is suspicious; the page writes the sentence (AD-16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// Changed by more than [`SUSPICIOUS_CHANGE_PCT`] from `from`, the previous year of the window
    /// that has the figure: `change` per cent, signed, exact.
    Change { from: i32, change: Decimal },
    /// EPS changed sign from `from`.
    SignChange { from: i32 },
    /// An interim period that ends in the year does not add up to the year.
    DoesNotAddUp,
    /// Missing between two years that have the figure.
    Missing { before: i32, after: i32 },
    /// The yearly high is below the yearly low. The high is flagged, or the low when a member typed
    /// the high: the provider's figure is then the one to check (E03-REQ-185).
    HighBelowLow,
}

impl Reason {
    /// The code of the reason, as the page and the tests read it.
    pub fn code(&self) -> &'static str {
        match self {
            Reason::Change { .. } => "change",
            Reason::SignChange { .. } => "sign_change",
            Reason::DoesNotAddUp => "does_not_add_up",
            Reason::Missing { .. } => "missing",
            Reason::HighBelowLow => "high_below_low",
        }
    }
}

/// A figure of the window that a check flags, with the first reason found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flag {
    pub figure: &'static str,
    pub year: i32,
    pub reason: Reason,
}

fn value(year: &YearView, figure: &str) -> Option<Decimal> {
    year.cells
        .iter()
        .find(|(k, _)| *k == figure)
        .and_then(|(_, c)| c.as_ref())
        .map(|c| c.fact.value)
}

/// The figure of this year was typed by a member.
fn typed(year: &YearView, figure: &str) -> bool {
    year.cells
        .iter()
        .find(|(k, _)| *k == figure)
        .and_then(|(_, c)| c.as_ref())
        .is_some_and(|c| c.fact.provider == steadyinvest_store::TYPED)
}

/// The flags of the years of a window, in the order of the table: by year, then by figure. One
/// flag a figure: a gap first, then a high below the low, a sign change, a change, then an
/// interim period that does not add up. A year that a member excluded is no gap: the exclusion
/// is the member's answer to it (E03-REQ-136). A figure typed by a member counts as checked
/// (owner decision of 2026-12-21, E03-REQ-185): it is never flagged, and it still serves as the
/// year before or after another figure.
pub fn flags(years: &[YearView], interims: &[StoredInterim], excluded: &[i32]) -> Vec<Flag> {
    let mut out = Vec::new();
    for (i, year) in years.iter().enumerate() {
        for figure in steadyinvest_store::YEARLY_KINDS {
            if typed(year, figure) {
                continue;
            }
            if let Some(reason) = reason_of(years, i, figure, interims, excluded) {
                out.push(Flag {
                    figure,
                    year: year.year,
                    reason,
                });
            }
        }
    }
    out
}

fn reason_of(
    years: &[YearView],
    i: usize,
    figure: &'static str,
    interims: &[StoredInterim],
    excluded: &[i32],
) -> Option<Reason> {
    let year = &years[i];
    let previous = || {
        years[..i]
            .iter()
            .rev()
            .find_map(|y| value(y, figure).map(|v| (y.year, v)))
    };
    let next = || {
        years[i + 1..]
            .iter()
            .find_map(|y| value(y, figure).map(|_| y.year))
    };
    let Some(now) = value(year, figure) else {
        if !SERIES.contains(&figure) || excluded.contains(&year.year) {
            return None;
        }
        let (before, _) = previous()?;
        let after = next()?;
        return Some(Reason::Missing { before, after });
    };
    if figure == "high_price" && value(year, "low_price").is_some_and(|low| now < low) {
        return Some(Reason::HighBelowLow);
    }
    if figure == "low_price"
        && typed(year, "high_price")
        && value(year, "high_price").is_some_and(|high| high < now)
    {
        return Some(Reason::HighBelowLow);
    }
    if !SERIES.contains(&figure) {
        return None;
    }
    if let Some((from, before)) = previous() {
        if figure == "eps"
            && ((before > Decimal::ZERO && now < Decimal::ZERO)
                || (before < Decimal::ZERO && now > Decimal::ZERO))
        {
            return Some(Reason::SignChange { from });
        }
        if !before.is_zero() {
            let change = (now - before)
                .checked_div(before.abs())
                .and_then(|r| r.checked_mul(Decimal::ONE_HUNDRED));
            if let Some(change) = change
                && change.abs() > SUSPICIOUS_CHANGE_PCT
            {
                return Some(Reason::Change { from, change });
            }
        }
    }
    // A period counts for the fiscal year whose closing covers it: a year ending in June holds
    // the quarters of the autumn before (E03-REQ-129).
    let does_not_add_up = interims
        .iter()
        .any(|p| p.measure == "does_not_add_up" && p.fiscal_year == Some(year.year));
    does_not_add_up.then_some(Reason::DoesNotAddUp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studies::CellView;
    use std::str::FromStr;
    use steadyinvest_store::Fact;
    use uuid::Uuid;

    /// A constructed year: each figure given as text, `None` missing.
    fn year(year: i32, figures: &[(&'static str, &str)]) -> YearView {
        YearView {
            year,
            cells: steadyinvest_store::YEARLY_KINDS
                .iter()
                .map(|kind| {
                    let cell = figures
                        .iter()
                        .find(|(k, _)| k == kind)
                        .map(|(_, v)| CellView {
                            fact: Fact {
                                id: Uuid::new_v4(),
                                kind: kind.to_string(),
                                period: year.to_string(),
                                revision: 1,
                                value: Decimal::from_str(v).unwrap(),
                                currency: "CHF".to_string(),
                                provider: "eodhd".to_string(),
                                first_seen_at: jiff::Timestamp::UNIX_EPOCH,
                                author: None,
                            },
                            tag: None,
                            earlier: Vec::new(),
                        });
                    (*kind, cell)
                })
                .collect(),
        }
    }

    fn interim(end: jiff::civil::Date, measure: &str, fiscal_year: i32) -> StoredInterim {
        StoredInterim {
            first_seen_at: jiff::Timestamp::UNIX_EPOCH,
            fiscal_year: Some(fiscal_year),
            start: end,
            end,
            revision: 1,
            months: 6,
            sales: Decimal::ONE,
            net_profit: Decimal::ONE,
            shares: None,
            currency: None,
            measure: measure.to_string(),
        }
    }

    fn codes(flags: &[Flag]) -> Vec<(&'static str, i32, &'static str)> {
        flags
            .iter()
            .map(|f| (f.figure, f.year, f.reason.code()))
            .collect()
    }

    #[test]
    fn a_change_above_fifty_per_cent_is_flagged_and_fifty_is_not() {
        let years = [
            year(2008, &[("sales", "100"), ("eps", "2")]),
            year(2009, &[("sales", "45"), ("eps", "3")]),
            year(2010, &[("sales", "67.5"), ("eps", "4.5001")]),
        ];
        let flags = flags(&years, &[], &[]);
        assert_eq!(
            codes(&flags),
            [("sales", 2009, "change"), ("eps", 2010, "change")]
        );
        assert_eq!(
            flags[0].reason,
            Reason::Change {
                from: 2008,
                change: Decimal::from(-55)
            }
        );
        // 2 → 3 and 45 → 67.5 are exactly +50 %: not flagged.
    }

    #[test]
    fn a_sign_change_of_eps_wins_over_the_change() {
        let years = [
            year(2019, &[("eps", "2")]),
            year(2020, &[("eps", "-1")]),
            year(2021, &[("eps", "0")]),
            year(2022, &[("eps", "1")]),
        ];
        assert_eq!(
            codes(&flags(&years, &[], &[])),
            [("eps", 2020, "sign_change"), ("eps", 2021, "change")]
        );
        // From zero, no change is a number: 2022 is not flagged.
    }

    #[test]
    fn a_gap_inside_the_series_is_flagged_unless_the_year_is_excluded() {
        let years = [
            year(2020, &[("sales", "10"), ("eps", "1")]),
            year(2021, &[("sales", "10")]),
            year(2022, &[("sales", "11"), ("eps", "1.1")]),
            year(2023, &[("sales", "12")]),
        ];
        assert_eq!(codes(&flags(&years, &[], &[])), [("eps", 2021, "missing")]);
        assert_eq!(
            flags(&years, &[], &[])[0].reason,
            Reason::Missing {
                before: 2020,
                after: 2022
            }
        );
        // The trailing year without EPS is no gap; an excluded year is the member's answer.
        assert!(flags(&years, &[], &[2021]).is_empty());
    }

    #[test]
    fn a_high_below_the_low_flags_the_high() {
        let years = [year(2024, &[("high_price", "9"), ("low_price", "10")])];
        assert_eq!(
            codes(&flags(&years, &[], &[])),
            [("high_price", 2024, "high_below_low")]
        );
    }

    /// E03-REQ-185 — the high typed, the provider's low above it is flagged; both typed, neither.
    #[test]
    fn a_typed_high_below_the_low_of_the_provider_flags_the_low() {
        let mut years = [year(2024, &[("high_price", "9"), ("low_price", "10")])];
        let mut type_in = |figure: &str| {
            let cell = years[0].cells.iter_mut().find(|(k, _)| *k == figure);
            cell.unwrap().1.as_mut().unwrap().fact.provider = steadyinvest_store::TYPED.to_string();
            codes(&flags(&years, &[], &[]))
        };
        assert_eq!(
            type_in("high_price"),
            [("low_price", 2024, "high_below_low")]
        );
        assert_eq!(type_in("low_price"), []);
    }

    #[test]
    fn an_interim_period_that_does_not_add_up_flags_sales_and_eps_of_its_year() {
        let years = [
            year(2022, &[("sales", "10"), ("eps", "1")]),
            year(2023, &[("sales", "11"), ("eps", "1.1")]),
        ];
        // A fiscal year ending in June: the quarter ended in December 2022 belongs to 2023.
        let periods = [
            interim(jiff::civil::date(2022, 12, 31), "does_not_add_up", 2023),
            interim(jiff::civil::date(2022, 6, 30), "confirmed", 2022),
        ];
        assert_eq!(
            codes(&flags(&years, &periods, &[])),
            [
                ("sales", 2023, "does_not_add_up"),
                ("eps", 2023, "does_not_add_up")
            ]
        );
    }

    #[test]
    fn an_absent_previous_value_flags_nothing() {
        let years = [
            year(2010, &[("sales", "1")]),
            year(2011, &[("sales", "100")]),
        ];
        assert_eq!(codes(&flags(&years[1..], &[], &[])), []);
        assert_eq!(codes(&flags(&years, &[], &[])), [("sales", 2011, "change")]);
    }

    /// E03-REQ-185 — a typed value counts as checked: never flagged, even past the 50 % rule, and
    /// the provider value after it is still read against it.
    #[test]
    fn a_typed_value_is_never_flagged() {
        let mut years = [
            year(2010, &[("eps", "4")]),
            year(2011, &[("eps", "9")]),
            year(2012, &[("eps", "30")]),
        ];
        assert_eq!(
            codes(&flags(&years, &[], &[])),
            [("eps", 2011, "change"), ("eps", 2012, "change")]
        );
        for (kind, cell) in years[1].cells.iter_mut() {
            if *kind == "eps" {
                cell.as_mut().unwrap().fact.provider = steadyinvest_store::TYPED.to_string();
            }
        }
        assert_eq!(codes(&flags(&years, &[], &[])), [("eps", 2012, "change")]);
    }
}
