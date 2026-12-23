//! The value of the portfolio over time (epic 5, story 9): one point a week of the market value in
//! CHF beside the cumulative net contributions (E05-REQ-93 to 97), the time-weighted return that
//! the points give (E05-REQ-103), and the gain or loss now (E05-REQ-104).
//!
//! Every point is rebuilt on reading from the standing entries, the stored closes, the stored rates
//! and the splits (E05-REQ-98, AD-12): nothing is fetched, nothing is stored, no nightly phase. A
//! point's value is the Portfolio page's computation as of its day (`portfolio::valued`), so the
//! last point, today, is the page's total itself, with the same causes.

use crate::portfolio::{HoldingView, Incomplete, Market, Totals, dated_until, valued};
use crate::valuation::cents;
use jiff::civil::{Date, Weekday};
use rust_decimal::{Decimal, MathematicalOps};
use serde_json::{Value, json};
use steadyinvest_core::risk::convert;
use steadyinvest_store::{BankAccountLine, PortfolioEntryLine};

const CHF: &str = "CHF";
/// The days of a year, for a rate a year (E05-REQ-103).
const YEAR_DAYS: i64 = 365;
/// The last 52 weeks (E05-REQ-103).
const WEEKS_52_DAYS: i64 = 52 * 7;
/// A rate is a percentage with two decimals: "+4.55 %".
const RATE_DECIMALS: u32 = 2;

/// One point of the chart (E05-REQ-93 to 97).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    pub date: Date,
    /// The market value in CHF, cash included, to the cent: what is known of it.
    pub value_chf: Decimal,
    /// The cumulative net contributions in CHF, to the cent.
    pub contributions_chf: Decimal,
    /// Why the point is incomplete: the causes of its value, as the Portfolio page names them, and
    /// the contributions that no rate converts. Empty when it is complete.
    pub causes: Vec<Incomplete>,
}

impl Point {
    /// Value minus contributions: the portfolio gain or loss (E05-REQ-100, 102).
    pub fn difference(&self) -> Decimal {
        self.value_chf - self.contributions_chf
    }

    /// A waiting split, or one not read into a holding yet (E05-REQ-97).
    pub fn provisional(&self) -> bool {
        self.causes
            .iter()
            .any(|c| matches!(c, Incomplete::Provisional { .. }))
    }

    /// Its value leaves an amount out: a holding without a price, or whose close is in another
    /// currency or out of range, cash or a holding without any rate. A stale close or rate is still
    /// a value, and counts. A contribution without a rate leaves the cumulative contributions short
    /// from its date on, but a period's rate reads only its own flows: `periods` leaves out the
    /// period whose flows hold it, not every later one.
    pub fn leaves_out(&self) -> bool {
        self.causes.iter().any(|c| {
            matches!(
                c,
                Incomplete::NoPrice { .. }
                    | Incomplete::PriceCurrency { .. }
                    | Incomplete::NoRate { .. }
                    | Incomplete::NotCalculated { .. }
                    | Incomplete::NegativeDay { .. }
            )
        })
    }
}

/// The causes of the points that a rate over `points` rests on, each once: a contribution without
/// a rate only when it is dated within a period of theirs (after the first point, on or before the
/// last), for one dated earlier is in no flow that the rate reads.
fn rate_causes(points: &[Point]) -> Vec<Incomplete> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let mut causes: Vec<Incomplete> = Vec::new();
    for c in points.iter().flat_map(|p| &p.causes) {
        let read = match c {
            Incomplete::NoContributionRate { date, .. } => *date > first.date && *date <= last.date,
            _ => true,
        };
        if read && !causes.contains(c) {
            causes.push(c.clone());
        }
    }
    causes
}

/// A time-weighted return (E05-REQ-103).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rate {
    /// The first and the last point it chains.
    pub from: Date,
    pub to: Date,
    /// The chained rate over the whole span, in percent, two decimals.
    pub cumulative: Decimal,
    /// A rate a year, over more than one year only.
    pub annualised: Option<Decimal>,
    /// The periods left out: `no_value` when their divisor is zero or below, `provisional`
    /// when a point of theirs waits for a split (INV-6: never a fall), `left_out` when a point of
    /// theirs leaves an amount out of its value or its contributions.
    pub skipped: Vec<Skipped>,
    /// The causes of the incomplete points it rests on, each once.
    pub causes: Vec<Incomplete>,
}

impl Rate {
    pub fn provisional(&self) -> bool {
        self.causes
            .iter()
            .any(|c| matches!(c, Incomplete::Provisional { .. }))
    }
}

/// The portfolio gain or loss as of the latest close used (E05-REQ-104).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GainNow {
    /// The Portfolio page's total market value, cash included.
    pub value_chf: Decimal,
    pub contributions_chf: Decimal,
    /// Value minus contributions.
    pub gain_chf: Decimal,
    /// The latest close that the total rests on; none without a valued holding.
    pub session: Option<Date>,
    /// The day before it with a close, and the change in the gain or loss since then: none when it
    /// is withheld.
    pub previous: Option<Date>,
    pub change_chf: Option<Decimal>,
    /// Why the change is not given although there is a day before: `provisional` when a split
    /// waits on either day, `left_out` when the value of either day leaves an amount out,
    /// `contribution` when a contribution between them has no rate: the change would read the
    /// amount left out as a fall or a rise that is none (INV-6).
    pub change_withheld: Option<&'static str>,
    /// The causes of the page's total, and the contributions that no rate converts.
    pub causes: Vec<Incomplete>,
    /// The causes of the previous day's value, which the change rests on too.
    pub previous_causes: Vec<Incomplete>,
}

/// The chart, the returns and the gain or loss now of the Portfolio page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    /// Oldest first; empty without an entry.
    pub points: Vec<Point>,
    pub since_start: Option<Rate>,
    /// None while the history is shorter than 52 weeks, or when no period of them counts.
    pub last_52_weeks: Option<Rate>,
    /// Why there is no rate of 52 weeks: `too_short` while the history is shorter, `no_period`
    /// when it is long enough but every period of the last 52 weeks is left out.
    pub last_52_weeks_none: Option<&'static str>,
    pub gain: Option<GainNow>,
    /// The causes of the points that the return since the first entry rests on, each once: said
    /// also when no period counts, so that « no return yet » says why.
    pub rate_causes: Vec<Incomplete>,
}

/// PURE (E05-REQ-93): the days of the points: each Friday from the first one on or after the
/// first entry, and today when it is not a Friday.
pub(crate) fn point_days(first: Date, today: Date) -> Vec<Date> {
    let mut days = Vec::new();
    let mut day = if first.weekday() == Weekday::Friday {
        Some(first)
    } else {
        first.nth_weekday(1, Weekday::Friday).ok()
    };
    while let Some(friday) = day.filter(|d| *d <= today) {
        days.push(friday);
        day = friday.checked_add(jiff::Span::new().days(7)).ok();
    }
    if days.last() != Some(&today) {
        days.push(today);
    }
    days
}

/// One entry's contribution: its day, its amount in CHF, or the cause that leaves it out.
type Contribution = (Date, Result<Decimal, Incomplete>);

/// PURE (E05-REQ-95): the contribution of each standing entry that is one, oldest first: a deposit
/// and opening cash add their amount, a withdrawal takes it off, each in CHF at the rate of its
/// date or of the latest session at most 7 days before it (E05-REQ-35), to the cent; an opening
/// holding adds its total cost in CHF (owner question Q13). Transfers, trades, dividends, fees and
/// other income are not contributions.
pub(crate) fn contributions(
    standing: &[PortfolioEntryLine],
    accounts: &[BankAccountLine],
    market: &Market,
) -> Vec<Contribution> {
    let mut found = Vec::new();
    for e in standing {
        let Some(date) = e.date else { continue };
        let sign = match e.kind.as_str() {
            "deposit" | "opening_cash" => Decimal::ONE,
            "withdrawal" => Decimal::NEGATIVE_ONE,
            "opening_holding" => {
                if let Some(cost) = e.trade.as_ref().and_then(|t| t.cost_chf) {
                    found.push((date, Ok(cost)));
                }
                continue;
            }
            _ => continue,
        };
        let (Some(amount), Some(account)) = (e.amount, e.account) else {
            continue;
        };
        let Some(line) = accounts.iter().find(|a| a.id == account) else {
            continue;
        };
        let factor = if line.currency == CHF {
            Some(Decimal::ONE)
        } else {
            market.rate_near(&line.currency, date).map(|r| r.rate)
        };
        let chf = factor
            .and_then(|f| convert(amount, f))
            .and_then(|v| v.checked_mul(sign))
            .map(cents);
        found.push((
            date,
            chf.ok_or_else(|| Incomplete::NoContributionRate {
                currency: line.currency.clone(),
                date,
            }),
        ));
    }
    found
}

/// PURE: the cumulative contributions dated on or before `day`, and the causes of those left out.
fn contributions_until(all: &[Contribution], day: Date) -> (Decimal, Vec<Incomplete>) {
    let mut sum = Decimal::ZERO;
    let mut causes = Vec::new();
    for (_, c) in all.iter().filter(|(d, _)| *d <= day) {
        match c {
            Ok(amount) => sum = sum.checked_add(*amount).unwrap_or(sum),
            Err(cause) => {
                if !causes.contains(cause) {
                    causes.push(cause.clone());
                }
            }
        }
    }
    (cents(sum), causes)
}

/// The causes of a value that a point shows: those of the page but the weights, which the chart
/// does not show.
fn value_causes(incomplete: &[Incomplete]) -> Vec<Incomplete> {
    incomplete
        .iter()
        .filter(|c| !matches!(c, Incomplete::NoWeight))
        .cloned()
        .collect()
}

/// PURE (E05-REQ-94, 96, 97): the value of the portfolio on a day before today, with its causes.
fn value_on(
    standing: &[PortfolioEntryLine],
    accounts: &[BankAccountLine],
    market: &Market,
    day: Date,
) -> (Decimal, Vec<Incomplete>) {
    let found = valued(dated_until(standing, day), accounts, market, day, Some(day));
    (
        cents(found.totals.value_chf),
        value_causes(&found.incomplete),
    )
}

/// PURE (E05-REQ-93 to 97, 103, 104): the chart, the returns and the gain or loss now. `totals`,
/// `incomplete` and `holdings` are the Portfolio page's, computed by the same function for today:
/// the last point is them.
pub(crate) fn history(
    standing: &[PortfolioEntryLine],
    accounts: &[BankAccountLine],
    market: &Market,
    today: Date,
    totals: &Totals,
    incomplete: &[Incomplete],
    holdings: &[HoldingView],
) -> History {
    let Some(first) = standing.iter().filter_map(|e| e.date).min() else {
        return History::default();
    };
    let all = contributions(standing, accounts, market);
    let point = |day: Date| {
        let (value_chf, mut causes) = if day == today {
            (cents(totals.value_chf), value_causes(incomplete))
        } else {
            value_on(standing, accounts, market, day)
        };
        let (contributions_chf, missing) = contributions_until(&all, day);
        causes.extend(missing);
        Point {
            date: day,
            value_chf,
            contributions_chf,
            causes,
        }
    };
    let points: Vec<Point> = point_days(first, today).into_iter().map(&point).collect();
    // E05-REQ-103 — since the first entry: the rate starts from the value at the end of its day,
    // which the chart does not draw when it is not a Friday.
    let mut from_start = Vec::with_capacity(points.len() + 1);
    if points.first().is_some_and(|p| p.date > first) {
        from_start.push(point(first));
    }
    from_start.extend(points.iter().cloned());
    let since_start = rate_over(&from_start, &all, true);
    let rate_causes = rate_causes(&from_start);
    // The last 52 weeks: from the last point on or before today − 364 days, so that the span is
    // never shorter; a rate of 52 weeks is cumulative only.
    let weeks_from = today
        .checked_sub(jiff::Span::new().days(WEEKS_52_DAYS))
        .ok()
        .and_then(|start| {
            from_start
                .partition_point(|p| p.date <= start)
                .checked_sub(1)
        });
    let last_52_weeks = weeks_from.and_then(|from| rate_over(&from_start[from..], &all, false));
    let last_52_weeks_none = match (weeks_from, &last_52_weeks) {
        (None, _) => Some("too_short"),
        (Some(_), None) => Some("no_period"),
        (Some(_), Some(_)) => None,
    };
    let gain = gain_now(
        standing, accounts, market, &all, first, today, totals, incomplete, holdings,
    );
    History {
        points,
        since_start,
        last_52_weeks,
        last_52_weeks_none,
        gain: Some(gain),
        rate_causes,
    }
}

/// PURE (E05-REQ-104): the page's total market value minus the contributions, as of the latest
/// close it rests on, and the change since the previous day that has a close. The change is
/// withheld when either day is provisional or leaves an amount out, as a period of the return is
/// (`periods`): a holding left out today but valued the day before would read as a fall. A stale
/// close or rate is still a value: the change is given, and marked by the causes.
#[allow(clippy::too_many_arguments)]
fn gain_now(
    standing: &[PortfolioEntryLine],
    accounts: &[BankAccountLine],
    market: &Market,
    all: &[Contribution],
    first: Date,
    today: Date,
    totals: &Totals,
    incomplete: &[Incomplete],
    holdings: &[HoldingView],
) -> GainNow {
    let value_chf = cents(totals.value_chf);
    let (contributions_chf, missing) = contributions_until(all, today);
    let gain_chf = value_chf - contributions_chf;
    let mut causes = incomplete.to_vec();
    causes.extend(missing);
    // The latest close that the total rests on: of a holding that has a value in CHF.
    let session = holdings
        .iter()
        .filter(|h| h.value_chf.is_some())
        .filter_map(|h| h.close.as_ref().map(|c| c.session))
        .max();
    // The latest day before it on which a security held now has a close, from the first entry on.
    let held: Vec<uuid::Uuid> = holdings.iter().map(|h| h.security.id).collect();
    let previous = session.and_then(|session| {
        let session = session.to_string();
        let first = first.to_string();
        held.iter()
            .filter_map(|id| market.closes.get(id))
            .flatten()
            .map(|c| c.period.as_str())
            .filter(|p| *p < session.as_str() && *p >= first.as_str())
            .max()
            .and_then(|p| Date::strptime("%Y-%m-%d", p).ok())
    });
    let (change_chf, change_withheld, previous_causes) = match previous {
        Some(day) => {
            let (value, mut previous_causes) = value_on(standing, accounts, market, day);
            let (contributed, missing) = contributions_until(all, day);
            previous_causes.extend(missing);
            let now = Point {
                date: today,
                value_chf,
                contributions_chf,
                causes: value_causes(incomplete),
            };
            let then = Point {
                date: day,
                value_chf: value,
                contributions_chf: contributed,
                causes: previous_causes.clone(),
            };
            let withheld = change_withheld(&now, &then, all);
            let change = withheld.is_none().then(|| gain_chf - (value - contributed));
            (change, withheld, previous_causes)
        }
        None => (None, None, Vec::new()),
    };
    GainNow {
        value_chf,
        contributions_chf,
        gain_chf,
        session,
        previous,
        change_chf,
        change_withheld,
        causes,
        previous_causes,
    }
}

/// PURE (E05-REQ-104, INV-6): why the change from `then` to `now` is not given: `provisional`
/// when either day waits for a split, `left_out` when either value leaves an amount out,
/// `contribution` when a contribution dated after `then` and on or before `now` has no rate: in
/// neither sum, the change would read it as a rise or a fall. One dated on `then` or before is
/// missing from both and cancels. A stale close or rate is still a value: the change is given.
fn change_withheld(now: &Point, then: &Point, all: &[Contribution]) -> Option<&'static str> {
    if now.provisional() || then.provisional() {
        Some("provisional")
    } else if now.leaves_out() || then.leaves_out() {
        Some("left_out")
    } else if unrated_within(all, then.date, now.date) {
        Some("contribution")
    } else {
        None
    }
}

/// A period that a rate leaves out, and why: `no_value`, `provisional` or `left_out`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Skipped {
    pub from: Date,
    pub to: Date,
    pub why: &'static str,
}

/// One period between two consecutive points: its rate, or why it has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Period {
    pub from: Date,
    pub to: Date,
    pub rate: Result<Decimal, &'static str>,
}

/// A dated net contribution in CHF, signed: a deposit, opening cash or an opening holding adds, a
/// withdrawal takes off (E05-REQ-95); or the cause that leaves it out, when no rate converts it:
/// the period whose flows hold it is skipped, and only that one.
pub(crate) type Flow = Contribution;

/// PURE: whether a flow without a rate is dated after `start` and on or before `end`.
fn unrated_within(flows: &[Flow], start: Date, end: Date) -> bool {
    flows
        .iter()
        .any(|(d, c)| c.is_err() && *d > start && *d <= end)
}

/// PURE: the days from `from` to `to`.
fn days_between(from: Date, to: Date) -> Option<i64> {
    Some(i64::from(from.until(to).ok()?.get_days()))
}

/// PURE (E05-REQ-103, lead decision 2026-12-22: Modified Dietz per weekly period, chained): the rate
/// of one period from `start` to `end`, r = (V_end − V_start − C) ÷ (V_start + Σ wᵢ·Cᵢ), where the
/// Cᵢ are the flows dated after the start and on or before the end, C their sum, and wᵢ the days
/// from a flow's date to the end divided by the days of the period: a flow on the last day weighs
/// nothing, one on the day after the start almost all. `None` when the denominator is zero or below,
/// or out of range.
fn dietz(start: &Point, end: &Point, flows: &[Flow]) -> Option<Decimal> {
    let span = Decimal::from(days_between(start.date, end.date)?);
    if span <= Decimal::ZERO {
        return None;
    }
    let mut sum = Decimal::ZERO;
    let mut weighted = Decimal::ZERO;
    for (date, amount) in flows
        .iter()
        .filter(|(d, _)| *d > start.date && *d <= end.date)
    {
        let amount = amount.as_ref().ok()?;
        sum = sum.checked_add(*amount)?;
        let left = Decimal::from(days_between(*date, end.date)?);
        weighted = weighted.checked_add(amount.checked_mul(left)?.checked_div(span)?)?;
    }
    let denominator = start.value_chf.checked_add(weighted)?;
    if denominator <= Decimal::ZERO {
        return None;
    }
    end.value_chf
        .checked_sub(start.value_chf)?
        .checked_sub(sum)?
        .checked_div(denominator)
}

/// PURE (E05-REQ-103): the rate of each period between two consecutive points, by Modified Dietz
/// (`dietz`). None when its denominator is zero or below (`no_value`), or out of range; none either
/// when a point of the period waits for a split (`provisional`): its value leaves the holding out,
/// and the rate shows no fall that the split did not make (INV-6); nor when a point's value leaves an
/// amount out, or a flow of the period has no rate (`left_out`): a holding first priced, or a
/// deposit without a rate, would read as a gain or a loss that is none. A flow without a rate dated
/// in another period leaves this one alone: Modified Dietz reads only the period's own flows.
pub(crate) fn periods(points: &[Point], flows: &[Flow]) -> Vec<Period> {
    points
        .windows(2)
        .map(|w| {
            let (start, end) = (&w[0], &w[1]);
            let rate = if start.provisional() || end.provisional() {
                Err("provisional")
            } else if start.leaves_out()
                || end.leaves_out()
                || unrated_within(flows, start.date, end.date)
            {
                Err("left_out")
            } else {
                dietz(start, end, flows).ok_or("no_value")
            };
            Period {
                from: start.date,
                to: end.date,
                rate,
            }
        })
        .collect()
}

/// PURE: a fraction as a percentage with two decimals, half away from zero.
fn percent(fraction: Decimal) -> Option<Decimal> {
    let mut p = fraction
        .checked_mul(Decimal::ONE_HUNDRED)?
        .round_dp_with_strategy(RATE_DECIMALS, steadyinvest_core::rounding::DISPLAY_ROUNDING);
    p.rescale(RATE_DECIMALS);
    Some(p)
}

/// PURE (E05-REQ-103): the time-weighted return over `points`, the Modified Dietz rates of the
/// periods chained as Π(1 + r) − 1;
/// a rate a year as well over more than one year (`annualise`), from the exact number of days from
/// the first period that counts to the last. None with fewer than two points or without a period
/// that counts.
pub(crate) fn rate_over(points: &[Point], flows: &[Flow], annualise: bool) -> Option<Rate> {
    let periods = periods(points, flows);
    let mut growth = Decimal::ONE;
    let mut span: Option<(Date, Date)> = None;
    let mut skipped = Vec::new();
    for p in &periods {
        match p.rate {
            Ok(r) => {
                growth = growth.checked_mul(Decimal::ONE.checked_add(r)?)?;
                span = Some(span.map_or((p.from, p.to), |(from, _)| (from, p.to)));
            }
            Err(why) => skipped.push(Skipped {
                from: p.from,
                to: p.to,
                why,
            }),
        }
    }
    // From the first period that counts to the last: a period skipped at the start (no money yet)
    // does not stretch the year of the rate.
    let (from, to) = span?;
    let days = i64::from(from.until(to).ok()?.get_days());
    let annualised = if annualise && days > YEAR_DAYS && growth > Decimal::ZERO {
        let exponent = Decimal::from(YEAR_DAYS).checked_div(Decimal::from(days))?;
        growth
            .checked_powd(exponent)
            .and_then(|g| g.checked_sub(Decimal::ONE))
            .and_then(percent)
    } else {
        None
    };
    let causes = rate_causes(points);
    Some(Rate {
        from,
        to,
        cumulative: percent(growth.checked_sub(Decimal::ONE)?)?,
        annualised,
        skipped,
        causes,
    })
}

fn kind(value: Decimal) -> &'static str {
    crate::valuation::gain_kind(value)
}

fn rate_json(rate: &Rate) -> Value {
    json!({
        "from": rate.from.to_string(),
        "to": rate.to.to_string(),
        "cumulative": rate.cumulative.to_string(),
        "annualised": rate.annualised.map(|a| a.to_string()),
        "skipped": rate.skipped.iter().map(|s| json!({
            "from": s.from.to_string(),
            "to": s.to.to_string(),
            "why": s.why,
        })).collect::<Vec<_>>(),
        "incomplete": !rate.causes.is_empty(),
        "provisional": rate.provisional(),
        "causes": rate.causes.iter().map(crate::portfolio::incomplete_json).collect::<Vec<_>>(),
    })
}

/// The chart, the returns and the gain or loss now as the web application reads them: amounts as
/// strings with two decimals, days as `2026-12-22` (AD-10). The browser computes none of them.
pub(crate) fn history_json(history: &History) -> Value {
    json!({
        "points": history.points.iter().map(|p| json!({
            "date": p.date.to_string(),
            "value_chf": p.value_chf.to_string(),
            "contributions_chf": p.contributions_chf.to_string(),
            "difference_chf": p.difference().to_string(),
            "difference_kind": kind(p.difference()),
            "incomplete": !p.causes.is_empty(),
            "provisional": p.provisional(),
            "causes": p.causes.iter().map(crate::portfolio::incomplete_json).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "since_start": history.since_start.as_ref().map(rate_json),
        "last_52_weeks": history.last_52_weeks.as_ref().map(rate_json),
        "last_52_weeks_none": history.last_52_weeks_none,
        "rate_causes": history.rate_causes.iter().map(crate::portfolio::incomplete_json).collect::<Vec<_>>(),
        "gain": history.gain.as_ref().map(|g| json!({
            "value_chf": g.value_chf.to_string(),
            "contributions_chf": g.contributions_chf.to_string(),
            "gain_chf": g.gain_chf.to_string(),
            "kind": kind(g.gain_chf),
            "session": g.session.map(|d| d.to_string()),
            "previous": g.previous.map(|d| d.to_string()),
            "change_chf": g.change_chf.map(|c| c.to_string()),
            "change_kind": g.change_chf.map(kind),
            "change_withheld": g.change_withheld,
            "incomplete": !g.causes.is_empty(),
            "provisional": g.causes.iter().any(|c| matches!(c, Incomplete::Provisional { .. })),
            "previous_incomplete": !g.previous_causes.is_empty(),
            "previous_causes": g.previous_causes.iter().map(crate::portfolio::incomplete_json).collect::<Vec<_>>(),
        })),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dec(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn point(date: &str, value: &str, contributions: &str) -> Point {
        Point {
            date: day(date),
            value_chf: dec(value),
            contributions_chf: dec(contributions),
            causes: Vec::new(),
        }
    }

    /// E05-REQ-93 — Fridays from the week of the first entry, and today when it is not one; a single
    /// point when today is that Friday.
    #[test]
    fn a_point_each_friday_and_today() {
        let days = point_days(day("2026-01-05"), day("2026-01-30"));
        assert_eq!(
            days,
            ["2026-01-09", "2026-01-16", "2026-01-23", "2026-01-30"].map(day)
        );
        let days = point_days(day("2026-01-05"), day("2026-01-20"));
        assert_eq!(days, ["2026-01-09", "2026-01-16", "2026-01-20"].map(day));
        assert_eq!(
            point_days(day("2026-01-09"), day("2026-01-09")),
            [day("2026-01-09")]
        );
        // An entry on a Monday seen the same day: today only.
        assert_eq!(
            point_days(day("2026-01-05"), day("2026-01-05")),
            [day("2026-01-05")]
        );
    }

    fn flow(date: &str, amount: &str) -> Flow {
        (day(date), Ok(dec(amount)))
    }

    /// E05-REQ-103 — 10,000 → 11,000 with no flow, then → 16,500 with a deposit of 5,000 dated on
    /// the second period's last day (weight 0): +10.00 % and +4.55 % ((16,500 − 11,000 − 5,000) ÷
    /// 11,000), chained +15.00 %; under one year, the cumulative rate only.
    #[test]
    fn the_worked_time_weighted_return() {
        let points = [
            point("2026-01-02", "10000", "10000"),
            point("2026-01-09", "11000", "10000"),
            point("2026-01-16", "16500", "15000"),
        ];
        let flows = [flow("2026-01-02", "10000"), flow("2026-01-16", "5000")];
        let rates: Vec<String> = periods(&points, &flows)
            .iter()
            .map(|p| percent(p.rate.unwrap()).unwrap().to_string())
            .collect();
        assert_eq!(rates, ["10.00", "4.55"]);
        let rate = rate_over(&points, &flows, true).unwrap();
        assert_eq!(rate.cumulative.to_string(), "15.00");
        assert_eq!(rate.annualised, None);
        assert!(rate.skipped.is_empty() && rate.causes.is_empty());
    }

    /// Modified Dietz — 10,000 on Friday 02.01, a deposit of 5,000 on Monday 05.01 (4 of the 7 days
    /// left: weight 4/7), 15,400 on 09.01: (15,400 − 10,000 − 5,000) ÷ (10,000 + 5,000 × 4/7) =
    /// 400 ÷ 12,857.14 = +3.11 %. A deposit on the period's first day after the start weighs 6/7.
    #[test]
    fn a_deposit_within_a_period_weighs_by_its_days() {
        let points = [
            point("2026-01-02", "10000", "10000"),
            point("2026-01-09", "15400", "15000"),
        ];
        let rate = rate_over(&points, &[flow("2026-01-05", "5000")], true).unwrap();
        assert_eq!(rate.cumulative.to_string(), "3.11");
        // 400 ÷ (10,000 + 5,000 × 6/7) = 400 ÷ 14,285.71 = +2.80 %.
        let rate = rate_over(&points, &[flow("2026-01-03", "5000")], true).unwrap();
        assert_eq!(rate.cumulative.to_string(), "2.80");
    }

    /// Modified Dietz — 1 CHF left, then 10,000 paid in on Monday 05.01, worth 10,101 on Friday:
    /// (10,101 − 1 − 10,000) ÷ (1 + 10,000 × 4/7) = 100 ÷ 5,715.29 = +1.75 %, not +10,000 %. A
    /// withdrawal larger than the weighted value leaves no denominator: skipped and named.
    #[test]
    fn a_tiny_start_before_a_deposit_gives_a_sane_rate() {
        let points = [
            point("2026-01-02", "1", "1"),
            point("2026-01-09", "10101", "10001"),
        ];
        let rate = rate_over(&points, &[flow("2026-01-05", "10000")], true).unwrap();
        assert_eq!(rate.cumulative.to_string(), "1.75");
        let points = [
            point("2026-01-02", "100", "100"),
            point("2026-01-09", "0", "-900"),
        ];
        assert_eq!(
            rate_over(&points, &[flow("2026-01-03", "-1000")], true),
            None
        );
    }

    /// E05-REQ-103 — over 400 days of points a rate a year is given beside the cumulative one, over
    /// the days of the periods that count; a period that
    /// starts at zero is skipped and named; an incomplete point marks the rate with its cause.
    #[test]
    fn a_rate_a_year_a_skipped_period_and_an_incomplete_point() {
        let mut points = vec![
            point("2025-01-01", "0", "0"),
            point("2025-01-08", "10000", "10000"),
            point("2026-02-05", "12100", "10000"),
        ];
        let flows = [flow("2025-01-08", "10000")];
        points[2].causes.push(Incomplete::StalePrice {
            symbol: "NESN.SW".into(),
            session: day("2026-01-23"),
        });
        let rate = rate_over(&points, &flows, true).unwrap();
        assert_eq!(rate.cumulative.to_string(), "21.00");
        assert_eq!(
            rate.skipped,
            [Skipped {
                from: day("2025-01-01"),
                to: day("2025-01-08"),
                why: "no_value"
            }]
        );
        // 393 days counted, from 08.01.2025: 1.21 ^ (365 / 393) − 1 = 19.37 %.
        assert_eq!(rate.annualised.unwrap().to_string(), "19.37");
        assert_eq!((rate.from, rate.to), (day("2025-01-08"), day("2026-02-05")));
        assert_eq!(rate.causes.len(), 1);
        assert!(!rate.provisional());
        // Exactly one year: the cumulative rate only.
        let year = [
            point("2025-01-01", "100", "0"),
            point("2026-01-01", "110", "0"),
        ];
        assert_eq!(rate_over(&year, &[], true).unwrap().annualised, None);
        // Only a period from zero: no rate.
        assert_eq!(rate_over(&points[..2], &flows, true), None);
        assert_eq!(rate_over(&points[..1], &flows, true), None);
    }

    /// INV-6 — a point that waits for a split leaves the holding out of its value: the periods
    /// that touch it are skipped and named, never a fall, and the rate is marked provisional.
    #[test]
    fn a_provisional_point_is_no_fall() {
        let mut points = vec![
            point("2026-01-23", "5000", "5000"),
            point("2026-01-30", "5500", "5000"),
            point("2026-02-06", "0", "5000"),
        ];
        points[2].causes.push(Incomplete::Provisional {
            symbol: "NESN.SW".into(),
            why: "split_waiting",
        });
        let rate = rate_over(&points, &[], true).unwrap();
        assert_eq!(rate.cumulative.to_string(), "10.00");
        assert_eq!(rate.to, day("2026-01-30"));
        assert_eq!(
            rate.skipped,
            [Skipped {
                from: day("2026-01-30"),
                to: day("2026-02-06"),
                why: "provisional"
            }]
        );
        assert!(rate.provisional());
    }

    fn entry(
        kind: &str,
        date: &str,
        account: uuid::Uuid,
        amount: Option<&str>,
    ) -> PortfolioEntryLine {
        PortfolioEntryLine {
            id: uuid::Uuid::now_v7(),
            number: 1,
            kind: kind.to_string(),
            date: Some(day(date)),
            account: Some(account),
            amount: amount.map(dec),
            to_account: None,
            to_amount: None,
            member: None,
            author: "Guy".to_string(),
            recorded_at: jiff::Timestamp::UNIX_EPOCH,
            reason: None,
            reverses: None,
            replaces: None,
            trade: None,
            income: None,
            stop: None,
        }
    }

    /// E05-REQ-95 — a deposit of USD 1,000 on a day at 0.80 adds 800.00; an opening holding of 20
    /// ROG.SW at a total cost of CHF 5,000 adds 5,000.00 (Q13); a withdrawal of CHF 1,000 takes it
    /// off; a transfer and a buy add nothing; a deposit in a currency without a rate within 7 days
    /// is left out and named.
    #[test]
    fn what_counts_as_a_contribution() {
        let (chf, usd, eur) = (
            uuid::Uuid::from_u128(1),
            uuid::Uuid::from_u128(2),
            uuid::Uuid::from_u128(3),
        );
        let account = |id, currency: &str| BankAccountLine {
            id,
            currency: currency.to_string(),
            names: Vec::new(),
        };
        let accounts = [
            account(chf, "CHF"),
            account(usd, "USD"),
            account(eur, "EUR"),
        ];
        let mut market = Market::default();
        market.rates.insert(
            "USD".into(),
            vec![steadyinvest_store::StoredRate {
                currency: "USD".into(),
                session: day("2026-01-02"),
                rate: dec("0.80"),
            }],
        );
        market.rates.insert(
            "EUR".into(),
            vec![steadyinvest_store::StoredRate {
                currency: "EUR".into(),
                session: day("2025-12-01"),
                rate: dec("0.93"),
            }],
        );
        let mut opening = entry("opening_holding", "2026-01-05", chf, None);
        opening.trade = Some(steadyinvest_store::TradeLine {
            security: uuid::Uuid::from_u128(9),
            symbol: "ROG.SW".into(),
            company: None,
            quote_currency: "CHF".into(),
            quantity: dec("20"),
            price: None,
            fees: None,
            rate: None,
            cost: Some(dec("5000")),
            cost_chf: Some(dec("5000.00")),
        });
        let mut transfer = entry("transfer", "2026-01-06", chf, Some("500"));
        transfer.to_account = Some(usd);
        transfer.to_amount = Some(dec("625"));
        let standing = [
            // Rate of 02.01, 3 days before: within 7 days.
            entry("deposit", "2026-01-05", usd, Some("1000")),
            opening,
            transfer,
            entry("buy", "2026-01-07", chf, Some("5025")),
            entry("withdrawal", "2026-01-20", chf, Some("1000")),
            // The latest EUR rate is of 01.12.2025: more than 7 days before.
            entry("deposit", "2026-01-21", eur, Some("100")),
        ];
        let found = contributions(&standing, &accounts, &market);
        let amounts: Vec<String> = found
            .iter()
            .map(|(_, c)| c.as_ref().map_or("none".into(), |a| a.to_string()))
            .collect();
        assert_eq!(amounts, ["800.00", "5000.00", "-1000.00", "none"]);
        let (sum, causes) = contributions_until(&found, day("2026-01-21"));
        assert_eq!(sum.to_string(), "4800.00");
        assert_eq!(
            causes,
            [Incomplete::NoContributionRate {
                currency: "EUR".into(),
                date: day("2026-01-21")
            }]
        );
        assert_eq!(
            contributions_until(&found, day("2026-01-05")).0.to_string(),
            "5800.00"
        );
    }

    /// A point that leaves an amount out (a holding not priced yet, a deposit without a rate) makes
    /// no rate: its periods are skipped and named, never +520 %; a rate of 52 weeks is never given
    /// a year.
    #[test]
    fn a_point_that_leaves_an_amount_out_makes_no_rate() {
        let mut points = vec![
            point("2026-01-09", "1000", "6000"),
            point("2026-01-16", "1000", "6000"),
            point("2026-01-23", "6200", "6000"),
        ];
        for p in &mut points[..2] {
            p.causes.push(Incomplete::NoPrice {
                symbol: "XYZ.SW".into(),
            });
        }
        assert_eq!(rate_over(&points, &[], true), None);
        let year = [
            point("2025-01-01", "100", "0"),
            point("2026-01-08", "110", "0"),
        ];
        assert!(rate_over(&year, &[], true).unwrap().annualised.is_some());
        assert_eq!(rate_over(&year, &[], false).unwrap().annualised, None);
    }

    /// A withdrawal on the period's last day weighs nothing: 10,000 → 9,500 after paying out 1,000
    /// is (9,500 − 10,000 + 1,000) ÷ 10,000 = +5.00 %.
    #[test]
    fn a_withdrawal_is_a_negative_flow() {
        let points = [
            point("2026-01-02", "10000", "10000"),
            point("2026-01-09", "9500", "9000"),
        ];
        assert_eq!(
            rate_over(&points, &[flow("2026-01-09", "-1000")], true)
                .unwrap()
                .cumulative
                .to_string(),
            "5.00"
        );
    }

    /// A contribution without a rate leaves out the period whose flows hold it, and only that one:
    /// every later point still carries it in its cumulative contributions, marked, but the later
    /// periods read their own flows and count (Modified Dietz). One dated on the first point, in no
    /// period's flows, leaves every period alone and marks no rate.
    #[test]
    fn a_contribution_without_a_rate_leaves_out_its_own_period_only() {
        let missing = Incomplete::NoContributionRate {
            currency: "EUR".into(),
            date: day("2026-01-05"),
        };
        let mut points = vec![
            point("2026-01-02", "10000", "10000"),
            point("2026-01-09", "21000", "10000"),
            point("2026-01-16", "23100", "10000"),
            point("2026-01-23", "23100", "10000"),
        ];
        for p in &mut points[1..] {
            p.causes.push(missing.clone());
        }
        let flows = [
            flow("2026-01-02", "10000"),
            (day("2026-01-05"), Err(missing.clone())),
        ];
        let rate = rate_over(&points, &flows, true).unwrap();
        assert_eq!(
            rate.skipped,
            [Skipped {
                from: day("2026-01-02"),
                to: day("2026-01-09"),
                why: "left_out"
            }]
        );
        // 21,000 → 23,100 is +10.00 %, then 0.
        assert_eq!(rate.cumulative.to_string(), "10.00");
        assert_eq!((rate.from, rate.to), (day("2026-01-09"), day("2026-01-23")));
        assert_eq!(rate.causes, std::slice::from_ref(&missing));

        // Dated on the first point: no period reads it, every period counts, and the rate is not
        // marked by it.
        let early = Incomplete::NoContributionRate {
            currency: "EUR".into(),
            date: day("2026-01-02"),
        };
        let mut points = vec![
            point("2026-01-02", "10000", "0"),
            point("2026-01-09", "11000", "0"),
        ];
        for p in &mut points {
            p.causes.push(early.clone());
        }
        let rate = rate_over(&points, &[(day("2026-01-02"), Err(early))], true).unwrap();
        assert_eq!(rate.cumulative.to_string(), "10.00");
        assert!(rate.skipped.is_empty() && rate.causes.is_empty());
    }

    /// E05-REQ-104, INV-6 — the change is withheld when either day is provisional or leaves an
    /// amount out, or a contribution between them has no rate; one on the day before or earlier is
    /// missing from both and cancels; a stale close is still a value.
    #[test]
    fn when_the_change_since_the_day_before_is_withheld() {
        let then = point("2026-01-12", "10000", "10000");
        let now = point("2026-01-13", "10100", "10000");
        let unrated = |date: &str| {
            (
                day(date),
                Err(Incomplete::NoContributionRate {
                    currency: "EUR".into(),
                    date: day(date),
                }),
            )
        };
        assert_eq!(change_withheld(&now, &then, &[]), None);
        // On the day before or earlier: in neither sum, it cancels.
        assert_eq!(change_withheld(&now, &then, &[unrated("2026-01-12")]), None);
        assert_eq!(
            change_withheld(&now, &then, &[unrated("2026-01-13")]),
            Some("contribution")
        );
        assert_eq!(change_withheld(&now, &then, &[unrated("2026-01-14")]), None);
        let mut stale = now.clone();
        stale.causes.push(Incomplete::StalePrice {
            symbol: "NESN.SW".into(),
            session: day("2026-01-02"),
        });
        assert_eq!(change_withheld(&stale, &then, &[]), None);
        let mut unpriced = then.clone();
        unpriced.causes.push(Incomplete::NoPrice {
            symbol: "XYZ.SW".into(),
        });
        assert_eq!(change_withheld(&now, &unpriced, &[]), Some("left_out"));
        let mut waiting = now.clone();
        waiting.causes.push(Incomplete::Provisional {
            symbol: "NESN.SW".into(),
            why: "split_waiting",
        });
        assert_eq!(
            change_withheld(&waiting, &unpriced, &[unrated("2026-01-13")]),
            Some("provisional")
        );
    }
}
