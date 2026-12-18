//! Story 8.8 — what the frozen verdict and the current one share, for every surface (the study
//! screen, the PDF): whether they differ, which inputs changed, and the cause line (FR29, A13 —
//! derived from the stored study and its market facts: the method, the cells' provenance, the facts'
//! dates, the AI marks). Pure.

use steadyinvest_contract::{FrozenVerdict, MarketFacts, Source, Study, Timestamp};

use crate::form::ABSENT;

pub const CAUSE_REFRESH: &str = "rafraîchissement du {date}";
pub const CAUSE_OWNER: &str = "modification de votre part";
pub const CAUSE_AI: &str = "proposition de l'IA validée";
pub const CAUSE_METHOD: &str = "changement de méthode ({from} → {to})";
pub const CAUSE_UNKNOWN: &str = "cause inconnue";
/// G3: the current verdict is no longer full — its open inputs (the spec's « entrées ouvertes »).
pub const CAUSE_OPEN: &str = "entrées ouvertes : {list}";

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

/// The cause line (Decision 4): derived from the stored study — the method, the changed cells' own
/// provenance, the market facts' dates, the AI marks; a current verdict no longer full names its
/// open inputs (`open_inputs`, G3). Each cause once, in a fixed order.
pub fn causes(
    study: &Study,
    facts: &MarketFacts,
    frozen: &FrozenVerdict,
    current: &FrozenVerdict,
    changed_inputs: &[(String, String, String)],
    open_inputs: Option<&str>,
    day_month: &dyn Fn(&Timestamp) -> String,
) -> String {
    let mut out: Vec<String> = Vec::new();
    if frozen.method_version != current.method_version {
        out.push(
            CAUSE_METHOD
                .replace("{from}", &frozen.method_version)
                .replace("{to}", &current.method_version),
        );
    }
    // A write at or after the freeze (the freeze and a fetch can share a second).
    let since = |t: &Timestamp| t.0 >= frozen.frozen_at.0;
    let latest = |a: Option<Timestamp>, b: &Timestamp| match a {
        Some(a) if a.0 >= b.0 => Some(a),
        _ => Some(b.clone()),
    };
    let (mut refresh, mut owner, mut ai, mut unknown) = (None::<Timestamp>, false, false, false);
    for (key, _, _) in changed_inputs {
        if let Some(rest) = key.strip_prefix('y')
            && let Some((year, field)) = rest.split_once('.')
        {
            let cell = year.parse::<i32>().ok().and_then(|year| {
                study
                    .years
                    .iter()
                    .find(|y| y.year == year)
                    .and_then(|y| year_cell(y, field))
            });
            match cell {
                Some(c) if c.provenance.ai_origin.is_some() => ai = true,
                // The changed cell's OWN refresh date.
                Some(c) if c.provenance.source == Source::Provider => {
                    refresh = latest(refresh, &c.provenance.timestamp)
                }
                Some(_) => owner = true,
                // A year that left the study: the owner removed it (a refresh never does).
                None => owner = true,
            }
            continue;
        }
        match key.as_str() {
            // A fact written since the freeze names its own cause: a typed price is the owner's
            // edit, a fetched price or trailing EPS the refresh of that day. A fact gone, or older
            // than the freeze, explains nothing.
            "q.current_price" => match facts.price.as_ref().map(|p| &p.origin) {
                Some(o) if since(&o.at) && o.source == Source::Provider => {
                    refresh = latest(refresh, &o.at)
                }
                Some(o) if since(&o.at) => owner = true,
                _ => unknown = true,
            },
            "q.ttm_eps" => match &facts.trailing_eps {
                Some(t) if since(&t.at) => refresh = latest(refresh, &t.at),
                _ => unknown = true,
            },
            k if k.starts_with("q.") => unknown = true,
            k => {
                let field = k.trim_start_matches("j.");
                let placed = steadyinvest_contract::DraftField::from_key(field)
                    .and_then(|f| f.ai_slot(&study.judgment.ai_placed))
                    .is_some_and(|slot| slot.is_some());
                if placed { ai = true } else { owner = true }
            }
        }
    }
    if let Some(t) = &refresh {
        out.push(CAUSE_REFRESH.replace("{date}", &day_month(t)));
    }
    if owner {
        out.push(CAUSE_OWNER.to_string());
    }
    if ai {
        out.push(CAUSE_AI.to_string());
    }
    if let Some(list) = open_inputs {
        out.push(CAUSE_OPEN.replace("{list}", list));
    }
    if unknown || out.is_empty() {
        out.push(CAUSE_UNKNOWN.to_string());
    }
    out.join(", ")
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

fn year_cell<'a>(
    y: &'a steadyinvest_contract::YearData,
    field: &str,
) -> Option<&'a steadyinvest_contract::Cell> {
    match field {
        "sales" => Some(&y.sales),
        "eps" => Some(&y.eps),
        "high_price" => Some(&y.high_price),
        "low_price" => Some(&y.low_price),
        "dividend_per_share" => y.dividend_per_share.as_ref(),
        "pre_tax_profit" => y.pre_tax_profit.as_ref(),
        "book_value_per_share" => y.book_value_per_share.as_ref(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::tests::{price_fact, trailing_eps};
    use std::collections::BTreeMap;
    use steadyinvest_contract::{
        AiOrigin, AiPlaced, Cell, Coverage, ForecastLowOption, Freshness, FrozenCriterion,
        FrozenUpsideDownside, Judgment, Money, Provenance, Review, YearData,
    };
    use uuid::Uuid;

    const FROZEN_AT: &str = "2026-09-30T10:00:00Z";

    fn cell(source: Source, at: &str, ai: bool) -> Cell {
        Cell {
            value: Some(Money::from(rust_decimal::Decimal::new(5, 0))),
            source,
            freshness: Freshness::Current,
            review: Review::Validated,
            coverage: Coverage::Present,
            provenance: Provenance {
                source,
                logical_version: 1,
                timestamp: Timestamp(at.to_string()),
                hash_of_dependencies: "h".to_string(),
                ai_origin: ai.then(|| AiOrigin {
                    draft_id: Uuid::from_u128(9),
                    client: "c".to_string(),
                    model: "m".to_string(),
                    validated_at: Timestamp(at.to_string()),
                }),
            },
            pending: None,
        }
    }

    /// 2024: sales refreshed on 02/10 (provider), eps an AI value, high price the owner's.
    fn study() -> Study {
        let judgment = Judgment {
            estimated_high_eps: None,
            estimated_low_eps: None,
            projected_sales_growth_pct: None,
            projected_eps_growth_pct: None,
            judged_avg_high_pe: None,
            judged_avg_low_pe: None,
            forecast_low_option: ForecastLowOption::AvgLowPeTimesEps,
            recent_severe_low: None,
            present_full_year_dividend: None,
            ai_placed: AiPlaced::default(),
            excluded_years: Vec::new(),
        };
        let mut s = Study::new(
            Uuid::from_u128(1),
            Uuid::from_u128(2),
            "NESN",
            "CHF",
            judgment,
            Timestamp("2026-09-01T00:00:00Z".to_string()),
        );
        s.years.push(YearData {
            year: 2024,
            sales: cell(Source::Provider, "2026-10-02T08:00:00Z", false),
            eps: cell(Source::Manual, "2026-10-01T08:00:00Z", true),
            high_price: cell(Source::Manual, "2026-10-01T08:00:00Z", false),
            low_price: cell(Source::Provider, "2026-09-01T08:00:00Z", false),
            dividend_per_share: None,
            pre_tax_profit: None,
            book_value_per_share: None,
        });
        s
    }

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
        }
    }

    fn cause(keys: &[&str], study: &Study, method: &str, open: Option<&str>) -> String {
        cause_with(keys, study, &MarketFacts::default(), method, open)
    }

    fn cause_with(
        keys: &[&str],
        study: &Study,
        facts: &MarketFacts,
        method: &str,
        open: Option<&str>,
    ) -> String {
        let changed: Vec<(String, String, String)> = keys
            .iter()
            .map(|k| (k.to_string(), "1".to_string(), "2".to_string()))
            .collect();
        causes(
            study,
            facts,
            &verdict("ssg-1.2.0"),
            &verdict(method),
            &changed,
            open,
            &|t| day_month(t, crate::price_age::DayZone::UTC),
        )
    }

    #[test]
    fn each_changed_input_names_its_own_cause_once_in_order() {
        let s = study();
        assert_eq!(
            cause(&["y2024.sales"], &s, "ssg-1.2.0", None),
            "rafraîchissement du 02/10"
        );
        assert_eq!(
            cause(&["y2024.eps"], &s, "ssg-1.2.0", None),
            "proposition de l'IA validée"
        );
        assert_eq!(
            cause(&["y2024.high_price"], &s, "ssg-1.2.0", None),
            "modification de votre part"
        );
        assert_eq!(
            cause(&["y2019.eps"], &s, "ssg-1.2.0", None),
            "modification de votre part",
            "a year the owner removed"
        );
        assert_eq!(
            cause(
                &[
                    "y2024.sales",
                    "y2024.high_price",
                    "j.judged_avg_high_pe",
                    "y2024.eps"
                ],
                &s,
                "ssg-1.3.0",
                None
            ),
            "changement de méthode (ssg-1.2.0 → ssg-1.3.0), rafraîchissement du 02/10, \
             modification de votre part, proposition de l'IA validée"
        );
    }

    #[test]
    fn a_market_fact_names_its_own_cause() {
        let s = study();
        let cause =
            |key: &str, facts: &MarketFacts| cause_with(&[key], &s, facts, "ssg-1.2.0", None);
        let price = |source, at: &str| {
            let mut fact = price_fact("80", "CHF");
            fact.origin.source = source;
            fact.origin.at = Timestamp(at.to_string());
            MarketFacts {
                price: Some(fact),
                trailing_eps: None,
            }
        };
        assert_eq!(
            cause(
                "q.current_price",
                &price(Source::Provider, "2026-10-03T08:00:00Z")
            ),
            "rafraîchissement du 03/10"
        );
        assert_eq!(
            cause(
                "q.current_price",
                &price(Source::Manual, "2026-10-03T08:00:00Z")
            ),
            "modification de votre part"
        );
        // A fact older than the freeze, or gone, explains nothing.
        assert_eq!(
            cause(
                "q.current_price",
                &price(Source::Provider, "2026-09-01T08:00:00Z")
            ),
            "cause inconnue"
        );
        let mut facts = MarketFacts::default();
        assert_eq!(cause("q.current_price", &facts), "cause inconnue");
        assert_eq!(cause("q.ttm_eps", &facts), "cause inconnue");
        // A refresh in the freeze's own second counts (the clock is to the second).
        let mut eps = trailing_eps("5", "CHF");
        eps.at = Timestamp(FROZEN_AT.to_string());
        facts.trailing_eps = Some(eps);
        assert_eq!(cause("q.ttm_eps", &facts), "rafraîchissement du 30/09");
    }

    #[test]
    fn a_verdict_no_longer_full_names_its_open_inputs_and_differs() {
        let s = study();
        assert_eq!(
            cause(&[], &s, "ssg-1.2.0", Some("BPA 2024 — non validé")),
            "entrées ouvertes : BPA 2024 — non validé"
        );
        assert_eq!(cause(&[], &s, "ssg-1.2.0", None), "cause inconnue");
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
