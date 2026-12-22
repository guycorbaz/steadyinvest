//! Story 8.8 — what the frozen verdict and the current one share, for every surface: whether they
//! differ and which inputs changed; the rounding, tolerance and differences of a validation
//! (E03-REQ-99, 100, 104). Pure.

use steadyinvest_contract::{FrozenVerdict, Timestamp};

use crate::form::ABSENT;

/// The frozen verdict and the current one (the same shape) agree on every fact, figure, input,
/// hash and method — the freeze time aside.
pub fn same(frozen: &FrozenVerdict, current: &FrozenVerdict) -> bool {
    let mut f = frozen.clone();
    f.frozen_at = current.frozen_at.clone();
    &f == current
}

/// Every input either side has whose value differs — `(key, frozen, current)`, keys ordered; an
/// input missing on a side (a year added since) reads « absent » there.
pub fn changed_inputs(
    frozen: &FrozenVerdict,
    current: &FrozenVerdict,
) -> Vec<(String, String, String)> {
    let keys: std::collections::BTreeSet<&String> =
        frozen.inputs.keys().chain(current.inputs.keys()).collect();
    keys.into_iter()
        .filter_map(|k| {
            let f = frozen.inputs.get(k).map_or(ABSENT, String::as_str);
            let c = current.inputs.get(k).map_or(ABSENT, String::as_str);
            (f != c).then(|| (k.clone(), f.to_string(), c.to_string()))
        })
        .collect()
}

/// A frozen U/D as the engine's own value, so the frozen verdict prints through the SAME U/D
/// formatter as the live one (« ∞ » for an undefined ratio — owner decision, Guy 2026-10-03).
pub fn upside_downside(
    ud: &steadyinvest_contract::FrozenUpsideDownside,
) -> steadyinvest_core::ssg::UpsideDownside {
    use steadyinvest_contract::FrozenUpsideDownside as F;
    use steadyinvest_core::ssg::UpsideDownside as U;
    match ud {
        F::Ratio(r) => U::Ratio(r.as_decimal()),
        F::Undefined => U::Undefined,
        F::Unknown => U::Unknown,
    }
}

/// The frozen verdict and today's differ (G3: ONE rule for the screen and the PDF) — in a value,
/// the hash or the method, or the current verdict is no longer full.
pub fn differs(frozen: &FrozenVerdict, current: &FrozenVerdict, current_full: bool) -> bool {
    !current_full || !same(frozen, current)
}

/// JJ/MM of a stamp — its day in `zone`, the owner's local time in the app (owner decision, Guy
/// 2026-10-03: every shown date is local, as the history's day headers — G3: one date on every
/// surface); the PDFs default to UTC for a deterministic render.
pub fn day_month(t: &Timestamp, zone: crate::price_age::DayZone) -> String {
    zone.shown(t, crate::price_age::Day::jj_mm)
}

/// The decimals kept in the figures of a validated verdict (E03-REQ-99): a library update can
/// change the last digits of a growth rate (about 2e-23, rust_decimal 1.43), never the sixth.
pub const FIGURE_SCALE: u32 = 6;

/// Two figures of a verdict are the same when they differ by at most one unit of the sixth
/// decimal (E03-REQ-100): a figure that rounds on the other side of a half stays equal.
pub fn tolerance() -> rust_decimal::Decimal {
    rust_decimal::Decimal::new(1, FIGURE_SCALE)
}

/// A figure rounded to [`FIGURE_SCALE`] decimals, half away from zero (the display strategy).
pub fn round_figure(value: rust_decimal::Decimal) -> rust_decimal::Decimal {
    value.round_dp_with_strategy(FIGURE_SCALE, steadyinvest_core::rounding::DISPLAY_ROUNDING)
}

/// The verdict with every figure rounded to [`FIGURE_SCALE`] decimals (E03-REQ-99): what a
/// validation stores, and the present side of a comparison. Codes, the hash, the method and the
/// inputs (exact facts and judgments, not figures) are kept as they are.
pub fn rounded(verdict: &FrozenVerdict) -> FrozenVerdict {
    use steadyinvest_contract::{FrozenUpsideDownside, Money};
    let money = |m: Money| Money::from(round_figure(m.as_decimal()));
    let mut out = verdict.clone();
    if let FrozenUpsideDownside::Ratio(r) = &verdict.upside_downside {
        out.upside_downside = FrozenUpsideDownside::Ratio(money(*r));
    }
    out.relative_value_pct = verdict.relative_value_pct.map(money);
    out.projected_appreciation_pct = verdict.projected_appreciation_pct.map(money);
    out.total_return_pct = verdict.total_return_pct.map(money);
    out.appreciation_only_pct = verdict.appreciation_only_pct.map(money);
    out.zones = verdict
        .zones
        .as_ref()
        .map(|z| steadyinvest_contract::FrozenZoneBounds {
            forecast_low: money(z.forecast_low),
            low_zone_top: money(z.low_zone_top),
            middle_zone_top: money(z.middle_zone_top),
            forecast_high: money(z.forecast_high),
        });
    if let Some(start) = out.projection_start.as_mut() {
        start.value = money(start.value);
    }
    out
}

/// Both absent, or both present within [`tolerance`] (E03-REQ-100).
pub fn same_figure(a: Option<rust_decimal::Decimal>, b: Option<rust_decimal::Decimal>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => (a - b).abs() <= tolerance(),
        _ => false,
    }
}

/// What makes the difference band appear (E03-REQ-104): the zone, one of the four criteria, the
/// method version. Small numeric differences are not here: they stay behind the comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difference {
    Zone,
    /// Upside/downside at least 3.
    Ratio,
    /// Relative value under its ceiling.
    RelativeValue,
    /// Price in the lowest zone.
    LowZone,
    /// Appreciation at least double.
    Appreciation,
    Method,
}

/// The differences of the band between a validated verdict and the present one, in this order.
pub fn differences(validated: &FrozenVerdict, present: &FrozenVerdict) -> Vec<Difference> {
    [
        (
            validated.present_zone != present.present_zone,
            Difference::Zone,
        ),
        (
            validated.ud_at_or_above_target != present.ud_at_or_above_target,
            Difference::Ratio,
        ),
        (
            validated.relative_value_below_ceiling != present.relative_value_below_ceiling,
            Difference::RelativeValue,
        ),
        (
            validated.present_price_in_low_zone != present.present_price_in_low_zone,
            Difference::LowZone,
        ),
        (
            validated.appreciation_at_or_above_double != present.appreciation_at_or_above_double,
            Difference::Appreciation,
        ),
        (
            validated.method_version != present.method_version,
            Difference::Method,
        ),
    ]
    .into_iter()
    .filter_map(|(differs, d)| differs.then_some(d))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use steadyinvest_contract::{FrozenCriterion, FrozenUpsideDownside, Money};

    const FROZEN_AT: &str = "2026-09-30T10:00:00Z";

    fn verdict(method: &str) -> FrozenVerdict {
        FrozenVerdict {
            frozen_at: Timestamp(FROZEN_AT.to_string()),
            method_version: method.to_string(),
            inputs_hash: "h".to_string(),
            quality_value_candidate: false,
            present_zone: None,
            ud_at_or_above_target: FrozenCriterion::Unmet,
            relative_value_below_ceiling: FrozenCriterion::Unmet,
            present_price_in_low_zone: FrozenCriterion::Unmet,
            appreciation_at_or_above_double: FrozenCriterion::Unmet,
            upside_downside: FrozenUpsideDownside::Unknown,
            relative_value_pct: None,
            projected_appreciation_pct: None,
            total_return_pct: None,
            appreciation_only_pct: None,
            zones: None,
            inputs: BTreeMap::new(),
            projection_start: None,
        }
    }

    #[test]
    fn a_verdict_no_longer_full_differs_and_its_day_follows_the_zone() {
        let v = verdict("ssg-1.2.0");
        assert!(!differs(&v, &v, true));
        assert!(
            differs(&v, &v, false),
            "same figures, no longer full: differs"
        );
        // The day in the zone given — never the machine's (fixed offsets).
        let late = Timestamp("2026-09-30T23:30:00Z".to_string());
        assert_eq!(day_month(&late, crate::price_age::DayZone::UTC), "30/09");
        let zurich_summer = crate::price_age::DayZone::FixedSecondsEast(2 * 3600);
        assert_eq!(day_month(&late, zurich_summer), "01/10");
    }

    /// E03-REQ-99, 100 — figures rounded to 6 decimals; a present figure that a library update
    /// moved by 1e-23 is the same, even across a half of the sixth decimal; no band.
    #[test]
    fn rounded_figures_compare_within_one_unit_of_the_sixth_decimal() {
        use rust_decimal::Decimal;
        use std::str::FromStr;
        let d = |s: &str| Decimal::from_str(s).unwrap();
        let mut exact = verdict("ssg-1.3.0");
        exact.total_return_pct = Some(Money::from(d("12.3456785000000000000000001")));
        exact.upside_downside = FrozenUpsideDownside::Ratio(Money::from(d("3.0000004999999")));
        let stored = rounded(&exact);
        assert_eq!(stored.total_return_pct, Some(Money::from(d("12.345679"))));
        assert_eq!(
            stored.total_return_pct.unwrap().as_decimal().scale(),
            FIGURE_SCALE
        );
        assert_eq!(
            stored.upside_downside,
            FrozenUpsideDownside::Ratio(Money::from(d("3.000000")))
        );
        // The same figure, 1e-23 lower: it rounds on the other side of the half.
        let mut later = exact.clone();
        later.total_return_pct = Some(Money::from(d("12.3456784999999999999999901")));
        let present = rounded(&later);
        assert_ne!(present.total_return_pct, stored.total_return_pct);
        assert!(same_figure(
            stored.total_return_pct.map(Money::as_decimal),
            present.total_return_pct.map(Money::as_decimal)
        ));
        assert!(differences(&stored, &present).is_empty());
        // Two units apart is a difference; absent on one side too.
        assert!(!same_figure(Some(d("1.000000")), Some(d("1.000002"))));
        assert!(same_figure(Some(d("1.000000")), Some(d("1.000001"))));
        assert!(!same_figure(Some(d("1")), None));
        assert!(same_figure(None, None));
        // Inputs are facts, kept exact.
        let mut with_inputs = exact.clone();
        with_inputs
            .inputs
            .insert("q.current_price".to_string(), "84.123456789".to_string());
        assert_eq!(
            rounded(&with_inputs).inputs["q.current_price"],
            "84.123456789"
        );
    }

    /// E03-REQ-104 — the band: zone, each criterion, the method; nothing else.
    #[test]
    fn the_band_names_the_zone_the_criteria_and_the_method() {
        use steadyinvest_contract::FrozenZone;
        let v = verdict("ssg-1.3.0");
        let mut zone = v.clone();
        zone.present_zone = Some(FrozenZone::Low);
        assert_eq!(differences(&v, &zone), vec![Difference::Zone]);
        let mut criterion = v.clone();
        criterion.appreciation_at_or_above_double = FrozenCriterion::Met;
        criterion.ud_at_or_above_target = FrozenCriterion::UnmetByInsufficiency;
        assert_eq!(
            differences(&v, &criterion),
            vec![Difference::Ratio, Difference::Appreciation]
        );
        assert_eq!(
            differences(&v, &verdict("ssg-1.4.0")),
            vec![Difference::Method]
        );
        let mut figures = v.clone();
        figures.total_return_pct = Some(Money::from(rust_decimal::Decimal::new(9, 0)));
        figures.inputs_hash = "other".to_string();
        assert!(differences(&v, &figures).is_empty());
    }
}
