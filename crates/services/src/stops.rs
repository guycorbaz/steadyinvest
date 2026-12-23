//! Trailing stops of the group's portfolio (epic 5, story 6), pure and exact (INV-5): the club's
//! own rule, not part of the NAIC method (INV-7).
//!
//! A stop is a percentage below the highest close since it was set; it follows that close up and
//! never falls on its own (owner question Q4). Its level is computed on reading from every stored
//! close of the provider since the stop was set (planner, 2026-12-22), so a day without a run
//! misses no high (defect D5) and no level is stored. Changing the percentage keeps that highest
//! close: a looser percentage lowers the level (defect D6). A stop ends when the bank accounts
//! together hold none of the security at the end of a day; a removal ends it too; a stop set
//! after either starts again from its own date. A dividend does not adjust it.

use jiff::civil::Date;
use rust_decimal::Decimal;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use steadyinvest_core::rounding::DISPLAY_ROUNDING;
use steadyinvest_store::{FeedSplit, PortfolioEntryLine, none_left, shares_of, units_per_share};
use uuid::Uuid;

/// The percentage of a stop: above 0 and below 100, 2 decimals at most (E05-REQ-68).
pub const STOP_DECIMALS: u32 = 2;
/// A distance in percent has one decimal: "15.0 %".
const DISTANCE_DECIMALS: u32 = 1;

/// PURE (E05-REQ-68): a percentage typed for a stop, if it is one.
pub(crate) fn checked_percentage(text: &str) -> Option<Decimal> {
    let value: Decimal = text.trim().parse().ok()?;
    let fine = value > Decimal::ZERO
        && value < Decimal::ONE_HUNDRED
        && value.normalize().scale() <= STOP_DECIMALS;
    fine.then(|| value.normalize())
}

/// What an entry of a stop did (E05-REQ-77): set a stop where none stood, or changed the percentage
/// of the one that stood, as recorded with the entry; or removed it, read in order. A removal where
/// no stop stood anymore (ended by a sale) did nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopAct {
    Set,
    Changed,
    Removed,
    Nothing,
}

impl StopAct {
    pub fn code(self) -> &'static str {
        match self {
            Self::Set => "set",
            Self::Changed => "changed",
            Self::Removed => "removed",
            Self::Nothing => "nothing",
        }
    }
}

/// A stop that stands now: its percentage, the day it was set (its highest close counts from that
/// day) and the day of its latest change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StandingStop {
    pub percentage: Decimal,
    pub since: Date,
    pub changed_on: Option<Date>,
    /// The moment the setting was recorded: the close the member saw then starts the highest.
    pub set_at: jiff::Timestamp,
}

/// What the stops of the standing entries are: the stop of each security that stands at the end
/// of `today`, and what each entry of a stop did, by its number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stops {
    pub standing: HashMap<Uuid, StandingStop>,
    pub acts: HashMap<i32, StopAct>,
}

/// A move of a quantity in units, by its bank account.
type AccountMove = (Option<Uuid>, Decimal);

/// PURE (E05-REQ-67, 69, 71, 72, 73): the stops of the standing entries `standing`, oldest first,
/// as they stand at the end of `today`. A stop stands from its day while the bank accounts together
/// hold some of the security at the end of each day; it ends at the first day that ends at zero,
/// and a stop set on a day that ended at zero (a sale dated earlier, typed afterwards) ends there.
/// The quantities count on one basis of shares through the splits in use `splits` of each security
/// (E05-REQ-84): buy 10, split 2:1, sell 15 holds 5.
pub(crate) fn stops(
    standing: &[PortfolioEntryLine],
    splits: &HashMap<Uuid, Vec<FeedSplit>>,
    today: Date,
) -> Stops {
    // The quantity of each security, all bank accounts together, at the end of each day: a day
    // that ends at zero ends its stop.
    let mut moves: BTreeMap<(Uuid, Date), Vec<AccountMove>> = BTreeMap::new();
    let mut records: BTreeMap<Uuid, Vec<&PortfolioEntryLine>> = BTreeMap::new();
    for e in standing {
        let Some(date) = e.date else { continue };
        if let Some(t) = &e.trade {
            // In units of the splits in use, in which the quantities of every day add exactly.
            let units = splits
                .get(&t.security)
                .map_or(Some(Decimal::ONE), |s| units_per_share(s, Some(date)));
            let Some(quantity) = units.and_then(|u| t.quantity.checked_mul(u)) else {
                continue;
            };
            let signed = if e.kind == "sell" {
                -quantity
            } else {
                quantity
            };
            moves
                .entry((t.security, date))
                .or_default()
                .push((e.account, signed));
        }
        if let Some(stop) = &e.stop {
            records.entry(stop.security).or_default().push(e);
        }
    }
    let mut sold_out: HashMap<Uuid, BTreeSet<Date>> = HashMap::new();
    // The quantity at the end of each day that moves it.
    let mut held_after: HashMap<Uuid, BTreeMap<Date, Decimal>> = HashMap::new();
    // Each bank account's quantity in units, with the day of its latest entry.
    let mut held: HashMap<Uuid, BTreeMap<Option<Uuid>, (Decimal, Date)>> = HashMap::new();
    for ((security, date), deltas) in &moves {
        let accounts = held.entry(*security).or_default();
        for (account, delta) in deltas {
            let q = accounts.entry(*account).or_insert((Decimal::ZERO, *date));
            *q = (q.0.saturating_add(*delta), *date);
        }
        // Each account on the shares of the day, to 6 decimals: a remainder smaller than
        // 0.000001 share is none ([`none_left`]), and the accounts together end the stop when
        // none holds any (lead decision 2026-12-23).
        let per_share = |day: Date| {
            splits
                .get(security)
                .map_or(Some(Decimal::ONE), |s| units_per_share(s, Some(day)))
        };
        let today = per_share(*date);
        let mut left = Decimal::ZERO;
        for (units, last) in accounts.values_mut() {
            // Each account apart: one that went below zero holds nothing and never cancels what
            // another holds; like the holdings, it starts again from zero (lead decision
            // 2026-12-23).
            if *units < Decimal::ZERO {
                *units = Decimal::ZERO;
            }
            if !none_left(*units, &[per_share(*last), today]) {
                let shares = today.and_then(|u| shares_of(*units, u)).unwrap_or(*units);
                left = left.saturating_add(shares);
            }
        }
        held_after.entry(*security).or_default().insert(*date, left);
        if left <= Decimal::ZERO {
            sold_out.entry(*security).or_default().insert(*date);
        }
    }
    let mut found = Stops::default();
    for (security, mut list) in records {
        list.sort_by_key(|e| (e.date, e.number));
        let ends = sold_out.get(&security);
        let after = held_after.get(&security);
        // Nothing held at the end of the latest day that moved it up to `since`, or a sale to
        // zero on a day from `since` up to `before`, ends the stop.
        let ended = |since: Date, before: Date, inclusive: bool| {
            let unheld = after
                .and_then(|days| days.range(..=since).next_back())
                .is_none_or(|(_, q)| *q <= Decimal::ZERO);
            unheld
                || ends.is_some_and(|days| {
                    days.range(since..)
                        .next()
                        .is_some_and(|d| *d < before || (inclusive && *d == before))
                })
        };
        let mut current: Option<StandingStop> = None;
        for e in list {
            let (Some(date), Some(stop)) = (e.date, &e.stop) else {
                continue;
            };
            if current.is_some_and(|c| ended(c.since, date, false)) {
                current = None;
            }
            // M1 (lead decision 2026-12-23): an entry that sets a stop says whether it set one or
            // changed the one that stood, as the member saw it then. A setting always starts a new
            // window from its own day, so that a cancellation that brings back an older stop
            // (the sale that ended it) never gives that older highest close to a later setting.
            let act = match (stop.percentage, current.as_mut()) {
                (Some(percentage), Some(c)) if stop.change => {
                    c.percentage = percentage;
                    c.changed_on = Some(date);
                    StopAct::Changed
                }
                (Some(percentage), _) => {
                    // A change whose stop no longer stands (a sale dated earlier, typed
                    // afterwards) keeps the member's stop, from its own day: a new setting, and
                    // the entries list says so rather than « raised to ».
                    current = Some(StandingStop {
                        percentage,
                        since: date,
                        changed_on: None,
                        set_at: e.recorded_at,
                    });
                    StopAct::Set
                }
                (None, Some(_)) => {
                    current = None;
                    StopAct::Removed
                }
                (None, None) => StopAct::Nothing,
            };
            found.acts.insert(e.number, act);
        }
        if let Some(c) = current
            && !ended(c.since, today, true)
        {
            found.standing.insert(security, c);
        }
    }
    found
}

/// A close of the provider, as the level reads it: its day and its value in the quote currency of
/// the holding, on the shares of now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopClose {
    pub session: Date,
    pub close: Decimal,
    /// When this installation first stored a close of its session: its first revision, whichever
    /// revision gives the value.
    pub seen: jiff::Timestamp,
}

/// PURE (E05-REQ-69): the highest of the closes from the stop's setting: the starting close, the
/// latest session whose close was first stored when the stop was recorded at `set_at` (the close
/// the member saw), and every close of a session from the stop's day `since` on. A close of a
/// session between the two, stored after the setting by a run that caught up, does not count; a
/// close of the setting's day stored after it does not replace the starting close, so the level
/// never falls on its own. Each close is the provider's latest revision of its session, located by
/// the moment its first revision was stored: a correction by the provider moves the level (lead
/// decision 2026-12-23). `closes` are in order of their day. `None` without any such close.
pub(crate) fn highest_close(
    closes: &[StopClose],
    since: Date,
    set_at: jiff::Timestamp,
) -> Option<StopClose> {
    let start = closes
        .iter()
        .filter(|c| c.seen <= set_at)
        .map(|c| c.session)
        .max();
    closes
        .iter()
        .filter(|c| Some(c.session) == start || c.session >= since)
        .copied()
        .reduce(|best, c| if c.close > best.close { c } else { best })
}

/// The level is written, compared and counted with 4 decimals at most.
const LEVEL_DECIMALS: u32 = 4;

/// PURE (E05-REQ-69): the level of a stop: the highest close times one minus the percentage,
/// rounded once to 4 decimals, half away from zero; that one value is shown, compared with the
/// close and counted in the distance and the fall (2 decimals at least when written).
pub(crate) fn level(highest: Decimal, percentage: Decimal) -> Option<Decimal> {
    let factor = Decimal::ONE_HUNDRED
        .checked_sub(percentage)?
        .checked_div(Decimal::ONE_HUNDRED)?;
    Some(
        highest
            .checked_mul(factor)?
            .round_dp_with_strategy(LEVEL_DECIMALS, DISPLAY_ROUNDING),
    )
}

/// PURE (E05-REQ-74): the distance from the latest close down to the level, in percent of that
/// close, one decimal, half away from zero; below zero when the close is under the level.
pub(crate) fn distance(close: Decimal, level: Decimal) -> Option<Decimal> {
    if close <= Decimal::ZERO {
        return None;
    }
    let mut share = close
        .checked_sub(level)?
        .checked_mul(Decimal::ONE_HUNDRED)?
        .checked_div(close)?
        .round_dp_with_strategy(DISTANCE_DECIMALS, DISPLAY_ROUNDING);
    share.rescale(DISTANCE_DECIMALS);
    Some(share)
}

/// PURE (E05-REQ-74): the fall to the stop in CHF: what the holding would lose from the latest
/// close down to the level, `quantity` × (close − level) × `rate`, to the cent; zero when the
/// close is at or under the level. It ignores a gap below the level.
pub(crate) fn fall_chf(
    close: Decimal,
    level: Decimal,
    quantity: Decimal,
    rate: Decimal,
) -> Option<Decimal> {
    let fall = close.checked_sub(level)?.max(Decimal::ZERO);
    let chf = fall.checked_mul(quantity)?.checked_mul(rate)?;
    Some(crate::valuation::cents(chf))
}

/// The closes of the provider of a security, in the quote currency `quote` of a holding, on the
/// shares of now through the splits in use `in_use`, in order of their day, each rounded once to 4
/// decimals, half away from zero, so that the close shown is the close compared (a close of 1,000
/// through a 3:1 split is 333.3333). A price typed in a study never counts (E05-REQ-70), nor a
/// close that does not read. Each is seen when its session was first stored, by `first_seen`
/// (period to the moment of its first revision), or else when its own revision was.
pub(crate) fn provider_closes(
    facts: &[steadyinvest_store::Fact],
    first_seen: Option<&HashMap<String, jiff::Timestamp>>,
    in_use: &[FeedSplit],
    quote: &str,
) -> Vec<StopClose> {
    let mut found: Vec<StopClose> = facts
        .iter()
        .filter(|f| f.provider != steadyinvest_store::TYPED)
        .filter_map(|f| {
            let seen = first_seen
                .and_then(|m| m.get(&f.period))
                .copied()
                .unwrap_or(f.first_seen_at);
            let rebased = crate::studies::price_on_new_shares(Some(f.clone()), in_use)
                .ok()
                .flatten()?;
            let close = crate::valuation::close_in(rebased.value, &rebased.currency, quote)?
                .round_dp_with_strategy(LEVEL_DECIMALS, DISPLAY_ROUNDING);
            let session = Date::strptime("%Y-%m-%d", &rebased.period).ok()?;
            Some(StopClose {
                session,
                close,
                seen,
            })
        })
        .collect();
    found.sort_by_key(|c| c.session);
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use steadyinvest_store::{StopLine, TradeLine};

    fn dec(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    /// A close stored the evening of its session, at 22:00 UTC.
    fn close(session: &str, value: &str) -> StopClose {
        StopClose {
            session: day(session),
            close: dec(value),
            seen: at(&format!("{session}T22:00:00Z")),
        }
    }

    fn at(text: &str) -> jiff::Timestamp {
        text.parse().unwrap()
    }

    /// A setting recorded at noon UTC of a day, before that day's close is stored.
    fn noon(date: &str) -> jiff::Timestamp {
        at(&format!("{date}T12:00:00Z"))
    }

    const SECURITY: Uuid = Uuid::from_u128(7);

    fn line(number: i32, kind: &str, date: &str) -> PortfolioEntryLine {
        PortfolioEntryLine {
            id: Uuid::now_v7(),
            number,
            kind: kind.to_string(),
            date: Some(day(date)),
            account: None,
            amount: None,
            to_account: None,
            to_amount: None,
            member: None,
            author: "Anna".to_string(),
            recorded_at: jiff::Timestamp::UNIX_EPOCH,
            reason: None,
            reverses: None,
            replaces: None,
            trade: None,
            income: None,
            stop: None,
        }
    }

    fn trade(number: i32, kind: &str, date: &str, quantity: &str) -> PortfolioEntryLine {
        PortfolioEntryLine {
            account: Some(Uuid::from_u128(1)),
            trade: Some(TradeLine {
                security: SECURITY,
                symbol: "NESN.SW".to_string(),
                company: None,
                quote_currency: "CHF".to_string(),
                quantity: dec(quantity),
                price: Some(dec("100")),
                fees: Some(Decimal::ZERO),
                rate: None,
                cost: None,
                cost_chf: None,
            }),
            ..line(number, kind, date)
        }
    }

    fn stop(number: i32, date: &str, percentage: Option<&str>) -> PortfolioEntryLine {
        PortfolioEntryLine {
            stop: Some(StopLine {
                security: SECURITY,
                symbol: "NESN.SW".to_string(),
                company: None,
                percentage: percentage.map(dec),
                change: false,
            }),
            ..line(
                number,
                if percentage.is_some() {
                    "stop"
                } else {
                    "stop_removal"
                },
                date,
            )
        }
    }

    /// A change of the percentage of the stop standing, as the member saw it.
    fn change(number: i32, date: &str, percentage: &str) -> PortfolioEntryLine {
        let mut e = stop(number, date, Some(percentage));
        if let Some(s) = e.stop.as_mut() {
            s.change = true;
        }
        e
    }

    /// E05-REQ-67, 69 — worked example E: stop 15 % set on day 1, closes 100, 130, 105: level
    /// 110.50, and the close of day 3 is under it, whether or not a run saw the 130.
    #[test]
    fn worked_example_e_misses_no_high() {
        let closes = [
            close("2027-03-01", "100"),
            close("2027-03-02", "130"),
            close("2027-03-03", "105"),
        ];
        let highest = highest_close(&closes, day("2027-03-01"), noon("2027-03-01")).unwrap();
        assert_eq!(highest.close, dec("130"));
        let level = level(highest.close, dec("15")).unwrap();
        assert_eq!(level, dec("110.50"));
        assert!(dec("105") <= level);
    }

    /// E05-REQ-69 — the close the member saw when setting the stop counts, a close before it does
    /// not; falling closes leave the level as it was.
    #[test]
    fn the_level_starts_at_the_close_of_its_day_and_never_falls() {
        let closes = [
            close("2027-02-26", "150"),
            close("2027-03-01", "120"),
            close("2027-03-02", "110"),
            close("2027-03-03", "90"),
        ];
        // Set on a Sunday: the Friday's close is the one the member saw.
        let set_sunday =
            highest_close(&closes[..1], day("2027-02-28"), noon("2027-02-28")).unwrap();
        assert_eq!(set_sunday.close, dec("150"));
        let mut previous = None;
        for end in 2..=closes.len() {
            let highest = highest_close(
                &closes[..end],
                day("2027-03-01"),
                at("2027-03-01T23:00:00Z"),
            )
            .unwrap();
            assert_eq!(highest.close, dec("120"));
            let now = level(highest.close, dec("15")).unwrap();
            if let Some(previous) = previous {
                assert!(now >= previous);
            }
            previous = Some(now);
        }
        assert_eq!(previous, Some(dec("102.00")));
        assert_eq!(
            highest_close(&[], day("2027-03-01"), noon("2027-03-01")),
            None
        );
    }

    /// Property (E05-REQ-69): whatever the closes, the level never falls while the percentage is
    /// unchanged: each new close keeps it or raises it.
    #[test]
    fn the_level_never_falls_while_the_percentage_is_unchanged() {
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..200 {
            let mut closes = Vec::new();
            let mut previous: Option<Decimal> = None;
            let start = day("2027-01-04");
            for i in 0..40 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let cents = i64::try_from(seed % 50_000).unwrap() + 1;
                let session = start.checked_add(jiff::Span::new().days(i)).unwrap();
                closes.push(StopClose {
                    session,
                    close: Decimal::new(cents, 2),
                    seen: at(&format!("{session}T22:00:00Z")),
                });
                let highest = highest_close(&closes, start, noon("2027-01-04")).unwrap();
                let now = level(highest.close, dec("12.5")).unwrap();
                if let Some(previous) = previous {
                    assert!(now >= previous, "{now} < {previous}");
                }
                previous = Some(now);
            }
        }
    }

    /// E05-REQ-69 — set on Monday before the run, after Friday's 120: Monday's 115, stored that
    /// evening, does not replace the close the member saw, and the level stays 102.00; set after
    /// the run, Monday's close starts it.
    #[test]
    fn a_close_of_the_setting_day_stored_after_it_never_lowers_the_level() {
        let closes = [close("2027-03-12", "120"), close("2027-03-15", "115")];
        let before_run = highest_close(&closes, day("2027-03-15"), noon("2027-03-15")).unwrap();
        assert_eq!(before_run.close, dec("120"));
        assert_eq!(level(before_run.close, dec("15")), Some(dec("102.00")));
        let after_run =
            highest_close(&closes, day("2027-03-15"), at("2027-03-15T23:00:00Z")).unwrap();
        assert_eq!(after_run.close, dec("115"));
    }

    /// The level is rounded once to 4 decimals, and that value is the one compared: 12.345 at
    /// 15 % is 10.4933, and a close of 10.4933 is at it.
    #[test]
    fn the_level_compared_is_the_level_shown() {
        let level = level(dec("12.345"), dec("15")).unwrap();
        assert_eq!(level, dec("10.4933"));
        assert!(dec("10.4933") <= level);
        assert_eq!(distance(dec("10.4933"), level), Some(dec("0.0")));
    }

    /// E05-REQ-71 — changing the percentage keeps the highest close: 130 at 10 % then 20 %.
    #[test]
    fn a_change_keeps_the_highest_close() {
        assert_eq!(level(dec("130"), dec("10")), Some(dec("117.00")));
        assert_eq!(level(dec("130"), dec("20")), Some(dec("104.00")));
    }

    /// E05-REQ-74 — 100 shares, close 120, level 102, rate 1: 15.0 %, CHF 1,800.00; at or under
    /// the level, no fall.
    #[test]
    fn distance_and_fall_to_the_stop() {
        assert_eq!(distance(dec("120"), dec("102")), Some(dec("15.0")));
        assert_eq!(
            fall_chf(dec("120"), dec("102"), dec("100"), Decimal::ONE),
            Some(dec("1800.00"))
        );
        assert_eq!(distance(dec("84.10"), dec("85.00")), Some(dec("-1.1")));
        assert_eq!(
            fall_chf(dec("84.10"), dec("85.00"), dec("100"), Decimal::ONE),
            Some(dec("0.00"))
        );
    }

    fn fact(period: &str, value: &str, provider: &str) -> steadyinvest_store::Fact {
        steadyinvest_store::Fact {
            id: Uuid::now_v7(),
            kind: "price".to_string(),
            period: period.to_string(),
            revision: 1,
            value: dec(value),
            currency: "CHF".to_string(),
            provider: provider.to_string(),
            first_seen_at: jiff::Timestamp::UNIX_EPOCH,
            author: None,
        }
    }

    /// E05-REQ-70 — a price typed in a study above every close is not a close: the level ignores
    /// it, and the closes come in order of their day.
    #[test]
    fn a_typed_price_never_raises_the_level() {
        let facts = [
            fact("2027-03-02", "130", "eodhd"),
            fact("2027-03-03", "500", steadyinvest_store::TYPED),
            fact("2027-03-01", "100", "eodhd"),
        ];
        let closes = provider_closes(&facts, None, &[], "CHF");
        let read: Vec<(Date, Decimal)> = closes.iter().map(|c| (c.session, c.close)).collect();
        assert_eq!(
            read,
            vec![
                (day("2027-03-01"), dec("100")),
                (day("2027-03-02"), dec("130"))
            ]
        );
        let highest = highest_close(&closes, day("2027-03-01"), noon("2027-03-01")).unwrap();
        assert_eq!(highest.close, dec("130"));
    }

    /// E05-REQ-69, 80 — through a split in use, a close before it reads on the new shares,
    /// rounded once to 4 decimals: the close shown is the close compared. Worked example A: a
    /// highest close of 1,000 before a 10:1 split reads 100, so a stop of 15 % has a level of 85,
    /// not reached by a close of 100.
    #[test]
    fn a_close_before_a_split_reads_on_the_new_shares() {
        let threefold = [FeedSplit {
            date: day("2027-03-10"),
            new_shares: dec("3"),
            old_shares: dec("1"),
        }];
        let facts = [
            fact("2027-03-09", "1000", "eodhd"),
            fact("2027-03-10", "330", "eodhd"),
        ];
        let closes = provider_closes(&facts, None, &threefold, "CHF");
        assert_eq!(closes[0].close, dec("333.3333"));
        assert_eq!(closes[1].close, dec("330"));
        let tenfold = [FeedSplit {
            date: day("2027-03-16"),
            new_shares: dec("10"),
            old_shares: dec("1"),
        }];
        let facts = [
            fact("2027-03-15", "1000", "eodhd"),
            fact("2027-03-16", "100", "eodhd"),
        ];
        let closes = provider_closes(&facts, None, &tenfold, "CHF");
        let highest = highest_close(&closes, day("2027-03-01"), noon("2027-03-01")).unwrap();
        assert_eq!(highest.close, dec("100"));
        let level = level(highest.close, dec("15")).unwrap();
        assert_eq!(level, dec("85"));
        assert!(closes.last().unwrap().close > level, "not reached");
    }

    /// E05-REQ-73, 84 — through a 2:1 split in use, buy 10 then sell 15 new shares leaves 5: the
    /// stop stands; selling the other 5 ends it.
    #[test]
    fn a_stop_counts_the_shares_through_a_split() {
        let splits = HashMap::from([(
            SECURITY,
            vec![FeedSplit {
                date: day("2027-01-08"),
                new_shares: dec("2"),
                old_shares: dec("1"),
            }],
        )]);
        let mut entries = vec![
            trade(1, "buy", "2027-01-04", "10"),
            stop(2, "2027-01-05", Some("15")),
            trade(3, "sell", "2027-01-09", "15"),
        ];
        assert!(
            stops(&entries, &splits, day("2027-01-10"))
                .standing
                .contains_key(&SECURITY)
        );
        entries.push(trade(4, "sell", "2027-01-10", "5"));
        assert!(
            stops(&entries, &splits, day("2027-01-10"))
                .standing
                .is_empty()
        );
    }

    /// Review of story 6 — a change recorded while a stop stood, after a sale to zero dated earlier
    /// and typed afterwards: the stop it changed had ended, so it reads as a new setting.
    #[test]
    fn a_change_after_the_stop_ended_reads_as_a_setting() {
        let entries = vec![
            trade(1, "buy", "2027-01-04", "10"),
            stop(2, "2027-01-05", Some("15")),
            change(3, "2027-01-08", "10"),
            trade(4, "sell", "2027-01-06", "10"),
            trade(5, "buy", "2027-01-07", "10"),
        ];
        let found = stops(&entries, &HashMap::new(), day("2027-01-10"));
        assert_eq!(found.acts[&3], StopAct::Set);
        assert_eq!(found.standing[&SECURITY].since, day("2027-01-08"));
    }

    /// E05-REQ-68 — 0, 100 and 15.555 are no percentages; 15 and 12.5 are.
    #[test]
    fn a_percentage_is_above_0_below_100_with_2_decimals() {
        for bad in ["0", "100", "15.555", "-5", "abc", "", "100.00"] {
            assert_eq!(checked_percentage(bad), None, "{bad}");
        }
        assert_eq!(checked_percentage("15"), Some(dec("15")));
        assert_eq!(checked_percentage(" 12.50 "), Some(dec("12.5")));
    }

    /// E05-REQ-71, 72, 73 — set, changed, removed, set again; a sale to zero ends a stop, and a
    /// stop set on the new holding starts from its own day.
    #[test]
    fn a_stop_ends_at_a_sale_to_zero_and_starts_again_from_its_own_day() {
        let entries = vec![
            trade(1, "buy", "2027-01-04", "10"),
            stop(2, "2027-01-05", Some("15")),
            change(3, "2027-01-06", "10"),
            stop(4, "2027-01-07", None),
            stop(5, "2027-01-08", Some("20")),
        ];
        let found = stops(&entries, &HashMap::new(), day("2027-01-10"));
        assert_eq!(found.acts[&2], StopAct::Set);
        assert_eq!(found.acts[&3], StopAct::Changed);
        assert_eq!(found.acts[&4], StopAct::Removed);
        assert_eq!(found.acts[&5], StopAct::Set);
        let standing = found.standing[&SECURITY];
        assert_eq!(standing.since, day("2027-01-08"));
        assert_eq!(standing.percentage, dec("20"));

        // Sold out on the 12th, bought again on the 14th: no stop on the new holding.
        let mut later = entries.clone();
        later.push(trade(6, "sell", "2027-01-12", "10"));
        later.push(trade(7, "buy", "2027-01-14", "5"));
        let found = stops(&later, &HashMap::new(), day("2027-01-15"));
        assert!(found.standing.is_empty());
        // A removal after the end does nothing; a stop set then starts from its own day.
        later.push(stop(8, "2027-01-15", None));
        later.push(stop(9, "2027-01-15", Some("15")));
        let found = stops(&later, &HashMap::new(), day("2027-01-15"));
        assert_eq!(found.acts[&8], StopAct::Nothing);
        assert_eq!(found.acts[&9], StopAct::Set);
        assert_eq!(found.standing[&SECURITY].since, day("2027-01-15"));
    }

    /// E05-REQ-73 — a sale that leaves shares keeps the stop; a sale to zero on the stop's own day
    /// ends it.
    #[test]
    fn only_a_sale_to_zero_ends_a_stop() {
        let entries = vec![
            trade(1, "buy", "2027-01-04", "10"),
            stop(2, "2027-01-05", Some("15")),
            trade(3, "sell", "2027-01-06", "4"),
        ];
        assert!(
            stops(&entries, &HashMap::new(), day("2027-01-10"))
                .standing
                .contains_key(&SECURITY)
        );
        let same_day = vec![
            trade(1, "buy", "2027-01-04", "10"),
            stop(2, "2027-01-05", Some("15")),
            trade(3, "sell", "2027-01-05", "10"),
        ];
        assert!(
            stops(&same_day, &HashMap::new(), day("2027-01-10"))
                .standing
                .is_empty()
        );
        // A sale to zero dated before the stop, typed afterwards, and a buy later: the stop does
        // not come back on the new holding.
        let backdated = vec![
            trade(1, "buy", "2027-01-04", "10"),
            stop(2, "2027-01-08", Some("15")),
            trade(3, "sell", "2027-01-06", "10"),
            trade(4, "buy", "2027-01-09", "5"),
        ];
        assert!(
            stops(&backdated, &HashMap::new(), day("2027-01-10"))
                .standing
                .is_empty()
        );
    }

    /// Review of story 7 — the accounts decide apart: a sale from a bank account that held none
    /// takes that account below zero, which never cancels the shares another account holds; the
    /// stop stands until the account that holds them sells them.
    #[test]
    fn an_account_below_zero_never_ends_the_stop_of_another() {
        let other = |mut e: PortfolioEntryLine| {
            e.account = Some(Uuid::from_u128(2));
            e
        };
        let mut entries = vec![
            trade(1, "buy", "2027-01-04", "5"),
            stop(2, "2027-01-05", Some("15")),
            other(trade(3, "sell", "2027-01-06", "5")),
        ];
        let found = stops(&entries, &HashMap::new(), day("2027-01-10"));
        assert_eq!(found.standing[&SECURITY].since, day("2027-01-05"));
        // The account below zero starts again from zero: 5 bought there and sold leave it at zero,
        // and the first account still holds its 5.
        entries.push(other(trade(4, "buy", "2027-01-07", "5")));
        entries.push(other(trade(5, "sell", "2027-01-08", "5")));
        let found = stops(&entries, &HashMap::new(), day("2027-01-10"));
        assert_eq!(found.standing[&SECURITY].since, day("2027-01-05"));
        entries.push(trade(6, "sell", "2027-01-09", "5"));
        assert!(
            stops(&entries, &HashMap::new(), day("2027-01-10"))
                .standing
                .is_empty()
        );
    }

    fn revised(period: &str, value: &str, stored: &str) -> steadyinvest_store::Fact {
        steadyinvest_store::Fact {
            revision: 2,
            first_seen_at: at(stored),
            ..fact(period, value, "eodhd")
        }
    }

    /// I1 (review of PR #374) — the starting close is the latest session first stored when the
    /// stop was set, whatever revision came after: a correction of Friday's close on Sunday keeps
    /// Friday as the start and moves the level with its new value (lead decision 2026-12-23),
    /// upwards or downwards; Thursday's close never comes back.
    #[test]
    fn a_revision_after_the_setting_keeps_the_starting_session() {
        let first_seen: HashMap<String, jiff::Timestamp> = [
            ("2027-03-11".to_string(), at("2027-03-11T22:00:00Z")),
            ("2027-03-12".to_string(), at("2027-03-12T22:00:00Z")),
        ]
        .into();
        let set_at = noon("2027-03-13");
        let since = day("2027-03-13");
        // Thursday 130, Friday 120 corrected to 125 on Sunday: 106.25, not 110.50.
        let facts = [
            fact("2027-03-11", "130", "eodhd"),
            revised("2027-03-12", "125", "2027-03-14T10:00:00Z"),
        ];
        let closes = provider_closes(&facts, Some(&first_seen), &[], "CHF");
        let highest = highest_close(&closes, since, set_at).unwrap();
        assert_eq!(highest.session, day("2027-03-12"));
        assert_eq!(level(highest.close, dec("15")), Some(dec("106.25")));
        // Thursday 100, Friday 120 corrected to 119: 101.15, from Friday.
        let facts = [
            fact("2027-03-11", "100", "eodhd"),
            revised("2027-03-12", "119", "2027-03-14T10:00:00Z"),
        ];
        let closes = provider_closes(&facts, Some(&first_seen), &[], "CHF");
        let highest = highest_close(&closes, since, set_at).unwrap();
        assert_eq!(highest.session, day("2027-03-12"));
        assert_eq!(level(highest.close, dec("15")), Some(dec("101.15")));
    }

    /// I2 (review of PR #374) — Friday's 100 stored; the runs of Monday and Tuesday failed; a stop
    /// of 15 % set Wednesday at noon reads 85.00. Monday's 140 and Tuesday's 130, stored that
    /// evening by the run that caught up, come before the setting's day and do not count:
    /// Wednesday's 105 gives 89.25, and the level is not reached at once.
    #[test]
    fn closes_caught_up_before_the_setting_day_do_not_count() {
        let late = |session: &str, value: &str| StopClose {
            seen: at("2027-03-17T22:00:00Z"),
            ..close(session, value)
        };
        let set_at = noon("2027-03-17");
        let since = day("2027-03-17");
        let friday = [close("2027-03-12", "100")];
        let before = highest_close(&friday, since, set_at).unwrap();
        assert_eq!(level(before.close, dec("15")), Some(dec("85.00")));
        let closes = [
            close("2027-03-12", "100"),
            late("2027-03-15", "140"),
            late("2027-03-16", "130"),
            late("2027-03-17", "105"),
        ];
        let highest = highest_close(&closes, since, set_at).unwrap();
        assert_eq!(highest.close, dec("105"));
        let level = level(highest.close, dec("15")).unwrap();
        assert_eq!(level, dec("89.25"));
        assert!(dec("105") > level);
    }

    /// M1 (lead decision 2026-12-23) — a stop set at 200 on 5 January ends at the sale to zero of
    /// the 6th; shares bought again on the 9th at 100 get a new stop of 20 % on the 10th, level
    /// 80. The sale of the 6th corrected to 9 shares brings the old stop back, but the setting of
    /// the 10th, recorded as a setting, starts its own window: the level stays 80, not 160.
    #[test]
    fn a_setting_starts_its_own_window_when_an_older_stop_comes_back() {
        let mut set_again = stop(5, "2027-01-10", Some("20"));
        set_again.recorded_at = noon("2027-01-10");
        let mut first = stop(2, "2027-01-05", Some("20"));
        first.recorded_at = at("2027-01-05T23:00:00Z");
        let closes = [
            close("2027-01-05", "200"),
            close("2027-01-06", "190"),
            close("2027-01-08", "110"),
            close("2027-01-09", "100"),
            close("2027-01-10", "100"),
        ];
        for sold in ["10", "9"] {
            let entries = vec![
                trade(1, "buy", "2027-01-05", "10"),
                first.clone(),
                trade(3, "sell", "2027-01-06", sold),
                trade(4, "buy", "2027-01-09", "10"),
                set_again.clone(),
            ];
            let found = stops(&entries, &HashMap::new(), day("2027-01-12"));
            assert_eq!(found.acts[&5], StopAct::Set, "{sold}");
            let standing = found.standing[&SECURITY];
            assert_eq!(standing.since, day("2027-01-10"));
            let highest = highest_close(&closes, standing.since, standing.set_at).unwrap();
            assert_eq!(
                level(highest.close, standing.percentage),
                Some(dec("80.00"))
            );
        }
        // Without the setting of the 10th, the corrected sale brings the old stop back.
        let entries = vec![
            trade(1, "buy", "2027-01-05", "10"),
            first,
            trade(3, "sell", "2027-01-06", "9"),
            trade(4, "buy", "2027-01-09", "10"),
        ];
        let found = stops(&entries, &HashMap::new(), day("2027-01-12"));
        assert_eq!(found.standing[&SECURITY].since, day("2027-01-05"));
    }
}
