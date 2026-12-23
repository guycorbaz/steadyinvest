//! The arithmetic of buys and sells (epic 5, story 2), pure and exact (INV-5, AD-10): the settled
//! amount proposed by the form, the rate that a settled amount implies, and the holdings with their
//! weighted-average cost in the quote currency and in CHF (owner, Q2 and Q6).
//!
//! A trade's price is in the quote currency Q of its security; its fees and its settled amount in
//! the currency A of its bank account. The rate of the trade, A per 1 Q, is 1 when A is Q, and
//! otherwise the one the settled amount implies (E05-REQ-31):
//!
//! - buy: `(settled − fees) / (quantity × price)`;
//! - sell: `(settled + fees) / (quantity × price)`.
//!
//! The cost of a buy in Q is its settled amount when A is Q, which a check holds to `quantity ×
//! price + fees` to the cent, else `quantity × price + fees / rate`; in CHF, the settled amount at the
//! rate to CHF of A kept with the trade (E05-REQ-33, 34). A buy re-averages the cost per share; a
//! sell leaves it unchanged (Appendix A of the desktop PRD, `core::risk::ledger`).

use jiff::civil::Date;
use rust_decimal::Decimal;
use std::collections::{BTreeMap, HashMap};
use steadyinvest_store::{FeedSplit, none_left, shares_of, units_per_share};
use uuid::Uuid;

/// One standing trade, as the holdings read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Trade {
    pub account: Uuid,
    pub security: Uuid,
    pub date: Date,
    /// The order of recording: the entries of one day follow it, buys first.
    pub number: i32,
    pub buy: bool,
    pub quantity: Decimal,
    pub price: Decimal,
    pub fees: Decimal,
    pub settled: Decimal,
    /// Whether the bank account's currency is the quote currency.
    pub same_currency: bool,
    /// The rate to CHF of the bank account's currency kept with the trade; `ONE` in CHF.
    pub rate_chf: Decimal,
    /// An opening holding (E05-REQ-42): its total cost in the quote currency and in CHF, as typed.
    /// It counts as one buy without fees; its price, fees and settled amount are unused.
    pub opening: Option<(Decimal, Decimal)>,
}

/// The holding of one security in one bank account.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Holding {
    pub quantity: Decimal,
    /// Per share, in the quote currency, fees included.
    pub average: Decimal,
    /// Per share, in CHF, at the rate of each purchase.
    pub average_chf: Decimal,
    /// The cost of the shares held in the quote currency and in CHF, from the exact quantity
    /// before it is read to 6 decimals: a split never moves it (E05-REQ-78, INV-5). The averages
    /// are these costs divided by the quantity read.
    pub cost: Decimal,
    pub cost_chf: Decimal,
    /// The first day whose sales took the account below zero: a split that came into use without
    /// a member (a history entry of a first feed) may do it, and nothing refuses it. The replay
    /// starts again from zero after it; the page marks the holding and leaves its value out (lead
    /// decision 2026-12-23).
    pub negative_day: Option<Date>,
    /// A quantity of this holding that the replay cannot count in units of its splits, or read
    /// back on the shares of now, out of the range of exact decimals: the holding holds nothing
    /// that can be trusted, and the page leaves it out and names it rather than show a cost of 0
    /// (review of story 7).
    pub not_calculated: bool,
}

/// The largest value of a trade in its quote currency, quantity × price: the largest settled
/// amount that cash holds (15 digits before the point).
pub(crate) const GROSS_MAX: Decimal = Decimal::from_parts(2_764_472_319, 232_830, 0, false, 0);

/// PURE: a rate of a trade between two currencies within 1 to a million either way; a settled
/// amount that implies another one is a typing error (cents above the fees, a digit too many).
pub(crate) fn plausible_rate(rate: Decimal) -> bool {
    let bound = Decimal::from(1_000_000);
    rate <= bound && rate * bound >= Decimal::ONE
}

/// PURE (E05-REQ-31): the rate of a trade, A per 1 Q; none when the settled amount leaves nothing
/// for the shares (a buy whose fees reach the settled amount), or out of range.
pub(crate) fn trade_rate(
    buy: bool,
    quantity: Decimal,
    price: Decimal,
    fees: Decimal,
    settled: Decimal,
    same_currency: bool,
) -> Option<Decimal> {
    if same_currency {
        return Some(Decimal::ONE);
    }
    let gross = quantity.checked_mul(price)?;
    let net = if buy {
        settled.checked_sub(fees)?
    } else {
        settled.checked_add(fees)?
    };
    if net <= Decimal::ZERO || gross <= Decimal::ZERO {
        return None;
    }
    net.checked_div(gross).filter(|r| *r > Decimal::ZERO)
}

/// PURE (E05-REQ-30): quantity × price plus the fees for a buy, minus them for a sell, to the
/// cent (half away from zero); none when out of range.
pub(crate) fn proposed_settled(
    buy: bool,
    quantity: Decimal,
    price: Decimal,
    fees: Decimal,
) -> Option<Decimal> {
    let gross = quantity.checked_mul(price)?;
    let settled = if buy {
        gross.checked_add(fees)?
    } else {
        gross.checked_sub(fees)?
    };
    let mut settled =
        settled.round_dp_with_strategy(2, steadyinvest_core::rounding::DISPLAY_ROUNDING);
    settled.rescale(2);
    Some(settled)
}

/// PURE (E05-REQ-33, 34, 42): the cost of a buy in the quote currency and in CHF; none when out of
/// range or when the settled amount implies no rate. A check refuses such a trade before it is
/// stored. An opening holding costs what the member typed.
pub(crate) fn buy_costs(t: &Trade) -> Option<(Decimal, Decimal)> {
    if let Some(costs) = t.opening {
        return Some(costs);
    }
    let rate = trade_rate(
        true,
        t.quantity,
        t.price,
        t.fees,
        t.settled,
        t.same_currency,
    )?;
    // In the quote currency, the settled amount is the cost, fees included: a check holds it to the
    // quantity × the price plus the fees, to the cent (E05-REQ-33). In another currency, the shares
    // at their price and the fees at the rate of the trade.
    let cost = if t.same_currency {
        t.settled
    } else {
        t.quantity
            .checked_mul(t.price)?
            .checked_add(t.fees.checked_div(rate)?)?
    };
    let cost_chf = t.settled.checked_mul(t.rate_chf)?;
    Some((cost, cost_chf))
}

/// PURE (E05-REQ-27, 33, 78, 84): the holdings that the standing trades give, by bank account and
/// security, the closed ones included (quantity zero), on the shares of the newest split of
/// `splits`. The trades of one day count buys first, then in the order of their recording, so that
/// a day never goes below zero between its entries (E05-REQ-32 checks the end of each day).
///
/// `splits` are the splits in use of each security, oldest first: a trade dated before one counts
/// its quantity times the ratio and its cost unchanged, so the cost per share is divided by the
/// ratio, exactly. The replay counts in units ([`units_per_share`]), in which the quantities of
/// every day add exactly, and reads them back on the shares of now at the end.
pub(crate) fn holdings(
    trades: &[Trade],
    splits: &HashMap<Uuid, Vec<FeedSplit>>,
) -> BTreeMap<(Uuid, Uuid), Holding> {
    const NONE: &[FeedSplit] = &[];
    let splits_of = |security: &Uuid| splits.get(security).map_or(NONE, Vec::as_slice);
    let mut sorted: Vec<&Trade> = trades.iter().collect();
    sorted.sort_by_key(|t| (t.date, !t.buy, t.number));
    // In units: the quantity, and the averages per unit.
    let mut found: BTreeMap<(Uuid, Uuid), Holding> = BTreeMap::new();
    for t in sorted {
        let per_share = units_per_share(splits_of(&t.security), Some(t.date));
        let h = found.entry((t.account, t.security)).or_default();
        let Some(quantity) = per_share.and_then(|u| t.quantity.checked_mul(u)) else {
            h.not_calculated = true;
            continue;
        };
        if t.buy {
            let Some((cost, cost_chf)) = buy_costs(t) else {
                h.not_calculated = true;
                continue;
            };
            let before = h.quantity;
            let after = before + quantity;
            let average = |avg: Decimal, cost: Decimal| {
                before
                    .checked_mul(avg)
                    .and_then(|v| v.checked_add(cost))
                    .and_then(|v| v.checked_div(after))
                    .unwrap_or(avg)
            };
            h.average = average(h.average, cost);
            h.average_chf = average(h.average_chf, cost_chf);
            h.quantity = after;
        } else {
            h.quantity -= quantity;
            // On the shares of the day of this sale, the account's latest entry: a remainder
            // smaller than 0.000001 share is none ([`none_left`], lead decision 2026-12-23).
            let none = none_left(h.quantity, &[per_share]);
            if none || h.quantity < Decimal::ZERO {
                let below = !none && h.quantity < Decimal::ZERO;
                let negative_day = h.negative_day.or(below.then_some(t.date));
                *h = Holding {
                    negative_day,
                    not_calculated: h.not_calculated,
                    ..Holding::default()
                };
            }
        }
    }
    // Out of range: nothing of the holding is read, neither its quantity in units nor a cost of 0,
    // nor a day below zero that a skipped buy may have made.
    let not_calculated = |_: &Holding| Holding {
        not_calculated: true,
        ..Holding::default()
    };
    for ((_, security), h) in &mut found {
        if h.not_calculated {
            *h = not_calculated(h);
            continue;
        }
        let Some(per_share) = units_per_share(splits_of(security), None) else {
            *h = not_calculated(h);
            continue;
        };
        // The cost from the exact units; the quantity read back to 6 decimals of a share, as a
        // quantity is typed (lead decision 2026-12-23), and the averages from both. A quantity
        // read as zero is sold out.
        let read = (|| {
            let quantity = shares_of(h.quantity, per_share)?;
            let cost = h.quantity.checked_mul(h.average)?;
            let cost_chf = h.quantity.checked_mul(h.average_chf)?;
            Some((quantity, cost, cost_chf))
        })();
        let Some((quantity, cost, cost_chf)) = read else {
            *h = not_calculated(h);
            continue;
        };
        // Read on the shares of now: none, as [`none_left`] reads it, is sold out.
        if quantity <= Decimal::ZERO || none_left(h.quantity, &[Some(per_share)]) {
            *h = Holding {
                negative_day: h.negative_day,
                ..Holding::default()
            };
            continue;
        }
        *h = Holding {
            quantity,
            average: cost.checked_div(quantity).unwrap_or_default(),
            average_chf: cost_chf.checked_div(quantity).unwrap_or_default(),
            cost,
            cost_chf,
            negative_day: h.negative_day,
            not_calculated: false,
        };
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dec(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    fn none() -> HashMap<Uuid, Vec<FeedSplit>> {
        HashMap::new()
    }

    fn trade(
        date: &str,
        number: i32,
        buy: bool,
        q: &str,
        p: &str,
        fees: &str,
        settled: &str,
    ) -> Trade {
        Trade {
            account: Uuid::from_u128(1),
            security: Uuid::from_u128(2),
            date: date.parse().unwrap(),
            number,
            buy,
            quantity: dec(q),
            price: dec(p),
            fees: dec(fees),
            settled: dec(settled),
            same_currency: true,
            rate_chf: Decimal::ONE,
            opening: None,
        }
    }

    /// E05-REQ-26, 30 — buy 10 at 90.00 with fees 15.00: 915.00; a sell takes the fees off.
    #[test]
    fn the_settled_amount_proposed() {
        assert_eq!(
            proposed_settled(true, dec("10"), dec("90.00"), dec("15.00"))
                .unwrap()
                .to_string(),
            "915.00"
        );
        assert_eq!(
            proposed_settled(false, dec("10"), dec("90.00"), dec("15.00"))
                .unwrap()
                .to_string(),
            "885.00"
        );
        // E05-REQ-30 — a London share at 250 pence is 2.50 pounds: 100 of them with fees 5.
        assert_eq!(
            proposed_settled(true, dec("100"), dec("2.50"), dec("5"))
                .unwrap()
                .to_string(),
            "255.00"
        );
        assert_eq!(
            proposed_settled(true, dec("3"), dec("0.3333"), dec("0"))
                .unwrap()
                .to_string(),
            "1.00"
        );
    }

    /// E05-REQ-31, 34 — CHF account, buy 100 at USD 100, fees CHF 50, settled CHF 9,050: the rate
    /// 0.9, the cost CHF 9,050, and in USD 10,000 plus the fees at that rate.
    #[test]
    fn the_rate_that_the_settled_amount_implies() {
        let rate = trade_rate(true, dec("100"), dec("100"), dec("50"), dec("9050"), false).unwrap();
        assert_eq!(rate, dec("0.9"));
        let sell =
            trade_rate(false, dec("100"), dec("100"), dec("50"), dec("8950"), false).unwrap();
        assert_eq!(sell, dec("0.9"));
        assert_eq!(
            trade_rate(true, dec("1"), dec("1"), dec("5"), dec("5"), false),
            None,
            "fees that take the whole settled amount imply no rate"
        );
        let mut t = trade("2027-03-01", 1, true, "100", "100", "50", "9050");
        t.same_currency = false;
        let (cost, cost_chf) = buy_costs(&t).unwrap();
        assert_eq!(cost_chf, dec("9050"));
        assert_eq!(cost.round_dp(4), dec("10055.5556"));
    }

    /// E05-REQ-34, 37 — a USD account: the cost in CHF is the settled amount at the rate kept with
    /// the trade (worked example C), whatever the rates stored later.
    #[test]
    fn the_cost_in_chf_keeps_the_rate_of_the_purchase() {
        let mut t = trade("2027-03-01", 1, true, "100", "100", "0", "10000");
        t.rate_chf = dec("0.90");
        let h = holdings(&[t], &none());
        let h = h.values().next().unwrap();
        assert_eq!(h.quantity * h.average_chf, dec("9000"));
    }

    /// E05-REQ-27, 33 — buy 10 at 100 fees 10; buy 10 at 120 fees 10; sell 5: average 111.00
    /// before and after the sale, quantity 15.
    #[test]
    fn a_sell_leaves_the_average_cost() {
        let buys = [
            trade("2027-03-01", 1, true, "10", "100", "10", "1010"),
            trade("2027-03-02", 2, true, "10", "120", "10", "1210"),
        ];
        let h = holdings(&buys, &none())[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!((h.quantity, h.average), (dec("20"), dec("111")));
        let mut all = buys.to_vec();
        all.push(trade("2027-03-03", 3, false, "5", "130", "10", "640"));
        let h = holdings(&all, &none())[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!((h.quantity, h.average), (dec("15"), dec("111")));
        assert_eq!(h.average_chf, dec("111"));
        // Sold out: closed, and a new buy starts from its own cost.
        all.push(trade("2027-03-04", 4, false, "15", "130", "0", "1950"));
        all.push(trade("2027-03-05", 5, true, "1", "50", "0", "50"));
        let h = holdings(&all, &none())[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!((h.quantity, h.average), (dec("1"), dec("50")));
    }

    /// E05-REQ-42 — an opening holding of 50 at CHF 4,000 then a buy of 50 at 100: it counts as one
    /// buy without fees, in both currencies; a USD opening keeps the CHF cost typed.
    #[test]
    fn an_opening_holding_is_one_buy_at_its_typed_cost() {
        let mut opening = trade("2027-01-01", 1, true, "50", "0", "0", "0");
        opening.opening = Some((dec("4000"), dec("4000")));
        let h = holdings(&[opening], &none())[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!(
            (h.quantity, h.average, h.average_chf),
            (dec("50"), dec("80"), dec("80"))
        );
        let buy = trade("2027-01-02", 2, true, "50", "100", "0", "5000");
        let h = holdings(&[opening, buy], &none())[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!((h.quantity, h.average), (dec("100"), dec("90")));
        let mut usd = opening;
        usd.opening = Some((dec("5000"), dec("4600")));
        usd.same_currency = false;
        usd.rate_chf = dec("0.5");
        let h = holdings(&[usd], &none())[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!(h.quantity * h.average_chf, dec("4600"));
        assert_eq!(h.quantity * h.average, dec("5000"));
    }

    fn split(date: &str, new: &str, old: &str) -> FeedSplit {
        FeedSplit {
            date: date.parse().unwrap(),
            new_shares: dec(new),
            old_shares: dec(old),
        }
    }

    fn splits(list: &[FeedSplit]) -> HashMap<Uuid, Vec<FeedSplit>> {
        HashMap::from([(Uuid::from_u128(2), list.to_vec())])
    }

    const KEY: (Uuid, Uuid) = (Uuid::from_u128(1), Uuid::from_u128(2));

    /// E05-REQ-78 — worked example A: 10 shares bought at 600, a 10:1 split in use: 100 shares at
    /// 60, the cost in the quote currency and in CHF unchanged. A buy on the split's day is on the
    /// new shares; one dated before it, typed afterwards, is read on them too (E05-REQ-84).
    #[test]
    fn a_split_in_use_moves_the_holding_to_the_new_shares() {
        let mut buy = trade("2027-03-02", 1, true, "10", "600", "0", "6000");
        buy.rate_chf = dec("0.9");
        let tenfold = splits(&[split("2027-03-16", "10", "1")]);
        let h = holdings(&[buy], &tenfold)[&KEY];
        assert_eq!((h.quantity, h.average), (dec("100"), dec("60")));
        assert_eq!(h.quantity * h.average_chf, dec("5400"));
        let on_the_day = trade("2027-03-16", 2, true, "50", "61", "0", "3050");
        let h = holdings(&[buy, on_the_day], &tenfold)[&KEY];
        assert_eq!(h.quantity, dec("150"));
        assert_eq!(h.quantity * h.average, dec("9050"));
        let backdated = trade("2027-03-01", 9, true, "5", "580", "0", "2900");
        let h = holdings(&[buy, backdated], &tenfold)[&KEY];
        assert_eq!(
            (h.quantity, h.quantity * h.average),
            (dec("150"), dec("8900"))
        );
        // E05-REQ-32 — after a 2:1 split, 20 of 10 old shares sold: none left.
        let double = splits(&[split("2027-03-16", "2", "1")]);
        let sell = trade("2027-03-17", 3, false, "20", "300", "0", "6000");
        assert_eq!(holdings(&[buy, sell], &double)[&KEY], Holding::default());
        // Buy 10, split 2:1, sell 15: 5 left, at the cost per share of the new shares.
        let sell = trade("2027-03-17", 3, false, "15", "300", "0", "4500");
        let h = holdings(&[buy, sell], &double)[&KEY];
        assert_eq!((h.quantity, h.average), (dec("5"), dec("300")));
    }

    /// Review of story 7 — a quantity that the units of its splits cannot count, out of the range
    /// of exact decimals: the holding holds nothing that is read, neither its quantity in units
    /// nor a cost of 0, and says that it is not calculated.
    #[test]
    fn a_quantity_out_of_range_is_not_calculated() {
        let buy = trade("2027-03-02", 1, true, "10", "600", "0", "6000");
        let huge = splits(&[
            split("2027-03-10", "10000000000", "1"),
            split("2027-03-11", "10000000000", "1"),
            split("2027-03-12", "10000000000", "1"),
        ]);
        let h = holdings(&[buy], &huge)[&KEY];
        assert_eq!(
            h,
            Holding {
                not_calculated: true,
                ..Holding::default()
            }
        );
        // Without those splits, the same buy reads as usual.
        let h = holdings(&[buy], &none())[&KEY];
        assert_eq!(
            (h.quantity, h.cost, h.not_calculated),
            (dec("10"), dec("6000"), false)
        );
    }

    /// E05-REQ-84 — an opening holding dated before a split that is history; two splits, the
    /// second a reverse one (1 for 4): 40 × 3 ÷ 4 = 30 shares, at the cost typed.
    #[test]
    fn every_split_in_use_counts() {
        let mut opening = trade("2020-01-01", 1, true, "40", "0", "0", "0");
        opening.opening = Some((dec("1200"), dec("1200")));
        let two = splits(&[split("2021-06-01", "3", "1"), split("2023-06-01", "1", "4")]);
        let h = holdings(&[opening], &two)[&KEY];
        assert_eq!((h.quantity, h.average), (dec("30"), dec("40")));
        // A quarter of the old shares after the first split, then the reverse split takes the rest.
        let sell = trade("2022-01-01", 2, false, "120", "10", "0", "1200");
        assert_eq!(holdings(&[opening, sell], &two)[&KEY], Holding::default());
    }

    /// Review of #375, I2 — 10 shares through a 1:3 split read 3.333333; sold 3 and 0.333333, the
    /// remainder below 0.000001 share is none: the holding ends, with nothing to sell. Through a
    /// 5:3 split, 16.666666, all sold.
    #[test]
    fn a_remainder_below_a_millionth_of_a_share_is_none() {
        for (new, old, shown, last) in [
            (1, 3, "3.333333", "0.333333"),
            (5, 3, "16.666666", "13.666666"),
        ] {
            let split = FeedSplit {
                date: "2027-03-16".parse().unwrap(),
                new_shares: Decimal::from(new),
                old_shares: Decimal::from(old),
            };
            let in_use = splits(&[split]);
            let buy = trade("2027-03-02", 1, true, "10", "90", "0", "900");
            assert_eq!(holdings(&[buy], &in_use)[&KEY].quantity, dec(shown));
            let sells = [
                buy,
                trade("2027-03-16", 2, false, "3", "90", "0", "270"),
                trade("2027-03-16", 3, false, last, "90", "0", "30"),
            ];
            assert_eq!(holdings(&sells, &in_use)[&KEY], Holding::default());
        }
    }

    /// Review of #375 — 10 shares bought for 90,000, in CHF and in USD at 0.80: through a 1:3
    /// split they read 3.333333, and the cost stays 90,000 in the quote currency and 90,000 or
    /// 72,000 in CHF; the average is that cost divided by 3.333333.
    #[test]
    fn reading_to_six_decimals_never_moves_the_cost() {
        let split = FeedSplit {
            date: "2027-03-16".parse().unwrap(),
            new_shares: Decimal::ONE,
            old_shares: Decimal::from(3),
        };
        let in_use = splits(&[split]);
        let chf = trade("2027-03-02", 1, true, "10", "9000", "0", "90000");
        let h = holdings(&[chf], &in_use)[&KEY];
        assert_eq!(h.quantity, dec("3.333333"));
        assert_eq!((h.cost, h.cost_chf), (dec("90000"), dec("90000")));
        assert_eq!(h.average, dec("90000") / dec("3.333333"));
        let usd = Trade {
            same_currency: false,
            settled: dec("72000"),
            rate_chf: Decimal::ONE,
            price: dec("9000"),
            ..chf
        };
        let h = holdings(&[usd], &in_use)[&KEY];
        assert_eq!(
            (h.cost.normalize(), h.cost_chf),
            (dec("90000"), dec("72000"))
        );
        assert_eq!(h.average_chf, dec("72000") / dec("3.333333"));
    }

    /// Lead decision 2026-12-23 — a history split that comes into use without a member may take a
    /// day below zero: the holding names that day, never resets in silence.
    #[test]
    fn a_day_below_zero_is_named() {
        let trades = [
            trade("2027-03-02", 1, true, "10", "90", "0", "900"),
            trade("2027-03-20", 2, false, "25", "30", "0", "750"),
        ];
        let three = splits(&[FeedSplit {
            date: "2027-03-16".parse().unwrap(),
            new_shares: Decimal::from(3),
            old_shares: Decimal::ONE,
        }]);
        assert_eq!(holdings(&trades, &three)[&KEY].negative_day, None);
        let two = splits(&[FeedSplit {
            date: "2027-03-16".parse().unwrap(),
            new_shares: Decimal::from(2),
            old_shares: Decimal::ONE,
        }]);
        let h = holdings(&trades, &two)[&KEY];
        assert_eq!(h.negative_day, Some("2027-03-20".parse().unwrap()));
        assert_eq!(h.quantity, Decimal::ZERO);
    }

    /// The entries of one day: buys first, whatever the order of their recording or dates typed.
    #[test]
    fn the_order_is_by_date_then_buys_first() {
        let trades = [
            trade("2027-03-02", 1, false, "10", "130", "0", "1300"),
            trade("2027-03-02", 2, true, "10", "120", "0", "1200"),
            trade("2027-03-01", 3, true, "10", "100", "0", "1000"),
        ];
        let h = holdings(&trades, &none())[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!((h.quantity, h.average), (dec("10"), dec("110")));
    }

    mod property {
        use super::*;
        use proptest::prelude::*;

        /// One step of a random history: a buy, a sell of a part of what is held, or a split.
        #[derive(Debug, Clone)]
        enum Step {
            Buy { quantity: u32, price: u32 },
            Sell { share: u8 },
            Split { new: u8, old: u8 },
        }

        fn step() -> impl Strategy<Value = Step> {
            prop_oneof![
                (1u32..500, 1u32..2000).prop_map(|(quantity, price)| Step::Buy { quantity, price }),
                (1u8..=100).prop_map(|share| Step::Sell { share }),
                prop_oneof![
                    Just((2, 1)),
                    Just((3, 2)),
                    Just((10, 1)),
                    Just((1, 4)),
                    Just((5, 3))
                ]
                .prop_map(|(new, old)| Step::Split { new, old }),
            ]
        }

        proptest! {
            /// Random buys, sells and splits, recorded in a random order: a split changes neither
            /// the cost in the quote currency nor the cost in CHF of a holding, and the quantity on
            /// each day is the one that a plain replay gives, which multiplies what is held by the
            /// ratio on each split's day.
            #[test]
            fn a_split_moves_the_shares_and_never_the_cost(
                steps in proptest::collection::vec(step(), 1..30),
                order in any::<u64>(),
            ) {
                let start: Date = "2027-01-01".parse().unwrap();
                let mut trades = Vec::new();
                let mut split_list = Vec::new();
                // The plain replay: shares of the day, and the cost of what is held.
                let mut held = Decimal::ZERO;
                let mut cost = Decimal::ZERO;
                let mut expected = Vec::new();
                for (i, s) in steps.iter().enumerate() {
                    let date = start.checked_add(jiff::Span::new().days(i as i64)).unwrap();
                    match *s {
                        Step::Buy { quantity, price } => {
                            let q = Decimal::from(quantity);
                            let p = Decimal::from(price);
                            trades.push(Trade {
                                date,
                                number: i as i32,
                                ..trade("2027-01-01", 0, true, "1", "1", "0", "1")
                            });
                            let last = trades.last_mut().unwrap();
                            last.quantity = q;
                            last.price = p;
                            last.settled = q * p;
                            held += q;
                            cost += q * p;
                        }
                        Step::Sell { share } => {
                            // A whole number of shares of the day, at most what is held.
                            let q = (held * Decimal::from(share) / Decimal::ONE_HUNDRED).floor();
                            if q <= Decimal::ZERO {
                                continue;
                            }
                            let mut t = trade("2027-01-01", 0, false, "1", "1", "0", "1");
                            t.date = date;
                            t.number = i as i32;
                            t.quantity = q;
                            trades.push(t);
                            let average = cost / held;
                            held -= q;
                            cost = if held.is_zero() { Decimal::ZERO } else { average * held };
                        }
                        Step::Split { new, old } => {
                            let (new, old) = (Decimal::from(new), Decimal::from(old));
                            split_list.push(FeedSplit { date, new_shares: new, old_shares: old });
                            held = held * new / old;
                        }
                    }
                    expected.push((date, held, cost));
                }
                // A random order of recording: the replay sorts by date.
                let mut shuffled = trades.clone();
                let mut seed = order;
                for i in (1..shuffled.len()).rev() {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    shuffled.swap(i, (seed >> 33) as usize % (i + 1));
                }
                for (date, quantity, cost) in expected {
                    let until: Vec<Trade> =
                        shuffled.iter().filter(|t| t.date <= date).copied().collect();
                    let in_use: Vec<FeedSplit> =
                        split_list.iter().filter(|s| s.date <= date).cloned().collect();
                    let found = holdings(&until, &splits(&in_use));
                    let h = found.get(&KEY).copied().unwrap_or_default();
                    // The quantity to 6 decimals of a share, toward zero (lead decision
                    // 2026-12-23): 6 decimals at most, less than 0.000001 share from the plain
                    // replay. The cost, from the exact units, as the plain replay gives it: the
                    // reading to 6 decimals never moves it (review of #375). Both replays divide
                    // to 28 digits, hence 1e-12.
                    let millionth = Decimal::new(1, 6);
                    prop_assert!(h.quantity.scale() <= 6, "{date}: {}", h.quantity);
                    prop_assert!(
                        (h.quantity - quantity).abs() < millionth,
                        "{date}: {} {}", h.quantity, quantity
                    );
                    let close = |a: Decimal, b: Decimal| (a - b).abs() <= Decimal::new(1, 12);
                    prop_assert!(close(h.cost, cost), "{date}: cost {} {}", h.cost, cost);
                    prop_assert!(close(h.cost_chf, cost), "{date}: CHF {} {}", h.cost_chf, cost);
                }
            }
        }
    }
}
