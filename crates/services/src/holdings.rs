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
use std::collections::BTreeMap;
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
    /// The day of the buy that opened it, from a quantity of zero: its shares are on the basis of
    /// that day, so that a split in use after it is not yet read into them (story 7).
    pub since: Option<Date>,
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

/// PURE: the holdings that the standing trades give, by bank account and security, the closed
/// ones included (quantity zero). The trades of one day count buys first, then in the order of
/// their recording, so that a day never goes below zero between its entries (E05-REQ-32 checks
/// the end of each day).
pub(crate) fn holdings(trades: &[Trade]) -> BTreeMap<(Uuid, Uuid), Holding> {
    let mut sorted: Vec<&Trade> = trades.iter().collect();
    sorted.sort_by_key(|t| (t.date, !t.buy, t.number));
    let mut found: BTreeMap<(Uuid, Uuid), Holding> = BTreeMap::new();
    for t in sorted {
        let h = found.entry((t.account, t.security)).or_default();
        if t.buy {
            let Some((cost, cost_chf)) = buy_costs(t) else {
                continue;
            };
            let before = h.quantity;
            let after = before + t.quantity;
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
            if before <= Decimal::ZERO {
                h.since = Some(t.date);
            }
        } else {
            h.quantity -= t.quantity;
            if h.quantity <= Decimal::ZERO {
                *h = Holding::default();
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dec(text: &str) -> Decimal {
        text.parse().unwrap()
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
        let h = holdings(&[t]);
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
        let h = holdings(&buys)[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!((h.quantity, h.average), (dec("20"), dec("111")));
        let mut all = buys.to_vec();
        all.push(trade("2027-03-03", 3, false, "5", "130", "10", "640"));
        let h = holdings(&all)[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!((h.quantity, h.average), (dec("15"), dec("111")));
        assert_eq!(h.average_chf, dec("111"));
        // Sold out: closed, and a new buy starts from its own cost.
        all.push(trade("2027-03-04", 4, false, "15", "130", "0", "1950"));
        all.push(trade("2027-03-05", 5, true, "1", "50", "0", "50"));
        let h = holdings(&all)[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!((h.quantity, h.average), (dec("1"), dec("50")));
        // Held again from the day of that buy, not from the first one (story 4).
        assert_eq!(h.since, Some("2027-03-05".parse().unwrap()));
        let h = holdings(&buys)[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!(h.since, Some("2027-03-01".parse().unwrap()));
    }

    /// E05-REQ-42 — an opening holding of 50 at CHF 4,000 then a buy of 50 at 100: it counts as one
    /// buy without fees, in both currencies; a USD opening keeps the CHF cost typed.
    #[test]
    fn an_opening_holding_is_one_buy_at_its_typed_cost() {
        let mut opening = trade("2027-01-01", 1, true, "50", "0", "0", "0");
        opening.opening = Some((dec("4000"), dec("4000")));
        let h = holdings(&[opening])[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!(
            (h.quantity, h.average, h.average_chf),
            (dec("50"), dec("80"), dec("80"))
        );
        let buy = trade("2027-01-02", 2, true, "50", "100", "0", "5000");
        let h = holdings(&[opening, buy])[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!((h.quantity, h.average), (dec("100"), dec("90")));
        let mut usd = opening;
        usd.opening = Some((dec("5000"), dec("4600")));
        usd.same_currency = false;
        usd.rate_chf = dec("0.5");
        let h = holdings(&[usd])[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!(h.quantity * h.average_chf, dec("4600"));
        assert_eq!(h.quantity * h.average, dec("5000"));
    }

    /// The entries of one day: buys first, whatever the order of their recording or dates typed.
    #[test]
    fn the_order_is_by_date_then_buys_first() {
        let trades = [
            trade("2027-03-02", 1, false, "10", "130", "0", "1300"),
            trade("2027-03-02", 2, true, "10", "120", "0", "1200"),
            trade("2027-03-01", 3, true, "10", "100", "0", "1000"),
        ];
        let h = holdings(&trades)[&(Uuid::from_u128(1), Uuid::from_u128(2))];
        assert_eq!((h.quantity, h.average), (dec("10"), dec("110")));
    }
}
