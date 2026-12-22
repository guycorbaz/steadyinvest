//! The market value of the holdings (epic 5, story 4), pure and exact (INV-5, AD-10): a holding's
//! value is its quantity times the latest close, in the main currency for a price quoted in
//! hundredths, times the latest rate to CHF (E05-REQ-46); its unrealised gain is that value minus
//! its cost, in CHF and in the quote currency (E05-REQ-47); its weight, and the weight of the cash,
//! are shares of the portfolio's value in CHF, cash included (E05-REQ-48, owner decision Q12).
//!
//! Every value is computed on reading, from the stored entries, closes, rates and splits (planner,
//! 2026-12-22: no nightly phase in this epic), so a missed day needs no replay.

use rust_decimal::Decimal;
use steadyinvest_core::rounding::DISPLAY_ROUNDING;
use steadyinvest_ingestion::subunit::{from_hundredths, subunit_major};

/// Amounts carry cents (E05-REQ-11).
const CENTS: u32 = 2;
/// A weight is a percentage with one decimal: "40.0 %" (worked example B).
const WEIGHT_DECIMALS: u32 = 1;

/// PURE: an amount to the cent, half away from zero, written with its two decimals.
pub(crate) fn cents(value: Decimal) -> Decimal {
    let mut value = value.round_dp_with_strategy(CENTS, DISPLAY_ROUNDING);
    value.rescale(CENTS);
    value
}

/// PURE (E05-REQ-46, story 4 Notes): a close in the quote currency `quote` of a holding, which is
/// kept in its main unit (GBP), from a close stored with its own currency: as it is in that
/// currency, divided by 100 in its hundredths (GBX). `None` when the close is in another currency:
/// the holding then has no price in its quote currency.
pub(crate) fn close_in(value: Decimal, currency: &str, quote: &str) -> Option<Decimal> {
    if currency == quote {
        return Some(value);
    }
    if subunit_major(currency) == Some(quote) {
        return from_hundredths(value);
    }
    None
}

/// PURE (E05-REQ-46): the market value of `quantity` shares at `close`, in the quote currency and
/// in CHF at `rate` (1 for CHF), each to the cent; the value in CHF from the exact product, never
/// from the rounded value in the quote currency. `None` out of range.
pub(crate) fn market_value(
    quantity: Decimal,
    close: Decimal,
    rate: Decimal,
) -> Option<(Decimal, Decimal)> {
    let value = quantity.checked_mul(close)?;
    let value_chf = value.checked_mul(rate)?;
    Some((cents(value), cents(value_chf)))
}

/// PURE (E05-REQ-48): `part` as a percentage of `whole`, one decimal, half away from zero; `None`
/// when the whole is zero or below (cash below zero larger than the holdings): no share then reads.
pub(crate) fn weight(part: Decimal, whole: Decimal) -> Option<Decimal> {
    if whole <= Decimal::ZERO {
        return None;
    }
    let mut share = part
        .checked_mul(Decimal::ONE_HUNDRED)?
        .checked_div(whole)?
        .round_dp_with_strategy(WEIGHT_DECIMALS, DISPLAY_ROUNDING);
    share.rescale(WEIGHT_DECIMALS);
    Some(share)
}

/// PURE (E05-REQ-47, INV-8): the word of a gain: `gain` above zero, `loss` below, `even` at zero.
/// The page writes it beside the signed amount, never a colour alone.
pub(crate) fn gain_kind(gain: Decimal) -> &'static str {
    if gain > Decimal::ZERO {
        "gain"
    } else if gain < Decimal::ZERO {
        "loss"
    } else {
        "even"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dec(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    /// E05-REQ-46, 47 — worked example C: 100 shares bought USD 100 at 0.90 (CHF 9,000); close
    /// USD 120, rate 0.72: CHF 8,640, a loss of 360 in CHF and a gain of 2,000 in dollars.
    #[test]
    fn worked_example_c() {
        let (value, value_chf) = market_value(dec("100"), dec("120"), dec("0.72")).unwrap();
        assert_eq!(value.to_string(), "12000.00");
        assert_eq!(value_chf.to_string(), "8640.00");
        let gain_chf = value_chf - dec("9000.00");
        assert_eq!(
            (gain_chf.to_string(), gain_kind(gain_chf)),
            ("-360.00".into(), "loss")
        );
        let gain = value - dec("10000.00");
        assert_eq!(
            (gain.to_string(), gain_kind(gain)),
            ("2000.00".into(), "gain")
        );
        assert_eq!(gain_kind(Decimal::ZERO), "even");
    }

    /// E05-REQ-46 — a London share quoted 250 GBX, 100 shares, GBPCHF 1.10: CHF 275.00; a close
    /// already in pounds is taken as it is; a close in another currency gives no price.
    #[test]
    fn a_close_in_hundredths_reads_in_the_main_unit() {
        let close = close_in(dec("250"), "GBX", "GBP").unwrap();
        assert_eq!(close, dec("2.50"));
        let (value, value_chf) = market_value(dec("100"), close, dec("1.10")).unwrap();
        assert_eq!(
            (value.to_string(), value_chf.to_string()),
            ("250.00".into(), "275.00".into())
        );
        assert_eq!(close_in(dec("2.5"), "GBP", "GBP"), Some(dec("2.5")));
        assert_eq!(close_in(dec("2.5"), "GBp", "GBP"), Some(dec("0.025")));
        assert_eq!(close_in(dec("2.5"), "USD", "GBP"), None);
        assert_eq!(close_in(dec("250"), "GBX", "CHF"), None);
    }

    /// The value in CHF comes from the exact product: 3 × 0.335 USD at 0.9 is 0.9045 CHF, so 0.90,
    /// not 1.01 × 0.9 = 0.91 from the value rounded in dollars.
    #[test]
    fn the_value_in_chf_is_rounded_once() {
        let (value, value_chf) = market_value(dec("3"), dec("0.335"), dec("0.9")).unwrap();
        assert_eq!(
            (value.to_string(), value_chf.to_string()),
            ("1.01".into(), "0.90".into())
        );
    }

    /// E05-REQ-48 — worked example B: ten holdings of cost 10,000, one now worth 60,000 and nine
    /// 10,000, no cash: the winner weighs 40.0 % of the value, not 10 % of the cost. Holdings
    /// 9,000 and cash 1,000: 90 % and 10 %.
    #[test]
    fn weights_are_shares_of_the_value_cash_included() {
        let whole = dec("60000") + dec("10000") * dec("9");
        assert_eq!(weight(dec("60000"), whole).unwrap().to_string(), "40.0");
        assert_eq!(weight(dec("10000"), whole).unwrap().to_string(), "6.7");
        let whole = dec("9000") + dec("1000");
        assert_eq!(weight(dec("9000"), whole).unwrap().to_string(), "90.0");
        assert_eq!(weight(dec("1000"), whole).unwrap().to_string(), "10.0");
        assert_eq!(weight(dec("1"), Decimal::ZERO), None);
        assert_eq!(weight(dec("1"), dec("-5")), None);
    }

    #[test]
    fn cents_round_half_away_from_zero() {
        assert_eq!(cents(dec("0.005")).to_string(), "0.01");
        assert_eq!(cents(dec("-0.005")).to_string(), "-0.01");
        assert_eq!(cents(dec("7")).to_string(), "7.00");
    }
}
