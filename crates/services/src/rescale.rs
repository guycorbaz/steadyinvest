//! A confirmed split moves a study to the new shares (story 8, E04-REQ-89 to 98): each per-share
//! figure becomes `value × old ÷ new`, computed exactly and rounded half up to 6 decimal places
//! once (INV-5). P/E, growth and the upside/downside ratio have no share basis and stay.
//!
//! Each revision that moved a study is a [`SplitStep`]: its factor, and the facts in use that it
//! replaced. The validation, its band and the held result of a review read through them.

use rust_decimal::Decimal;
use std::collections::{HashMap, HashSet};
use steadyinvest_contract::{FrozenVerdict, Judgment, Money};
use steadyinvest_store::{Fact, Factor, FeedSplit, SplitRevision, StoredStudy};
use uuid::Uuid;

/// The yearly facts that are per share: the provider restates them, and a typed one is rescaled.
pub const PER_SHARE_KINDS: [&str; 5] = [
    "eps",
    "high_price",
    "low_price",
    "dividend_per_share",
    "book_value_per_share",
];

/// The judgments that are per share (epic Notes): the estimated high and low EPS, the recent
/// severe low and the present dividend.
pub const PER_SHARE_JUDGMENTS: [&str; 4] = [
    "estimated_high_eps",
    "estimated_low_eps",
    "recent_severe_low",
    "present_full_year_dividend",
];

/// The decimal places of a rescaled value, as validated figures are kept (E03-REQ-99).
const PLACES: u32 = 6;

/// PURE (E04-REQ-92): `value × old ÷ new`, rounded half up (away from zero) to 6 places, once:
/// the quotient is never rounded before. `None` when the numbers do not fit.
pub fn rescale(value: Decimal, factor: Factor) -> Option<Decimal> {
    if factor.is_one() {
        return Some(value);
    }
    // value × old ÷ new = (m_v × m_o × 10^(s_n + 6)) ÷ (m_n × 10^(s_v + s_o)), in units of 10^-6.
    let ten = |power: u32| 10i128.checked_pow(power);
    let (mv, sv) = (value.mantissa(), value.scale());
    let (mo, so) = (factor.old.mantissa(), factor.old.scale());
    let (mn, sn) = (factor.new.mantissa(), factor.new.scale());
    let numerator = mv.checked_mul(mo)?.checked_mul(ten(sn + PLACES)?)?;
    let denominator = mn.checked_mul(ten(sv + so)?)?;
    if denominator == 0 {
        return None;
    }
    let (mut quotient, rest) = (numerator / denominator, numerator % denominator);
    if rest.checked_abs()?.checked_mul(2)? >= denominator.checked_abs()? {
        quotient += if (numerator < 0) == (denominator < 0) {
            1
        } else {
            -1
        };
    }
    Decimal::try_from_i128_with_scale(quotient, PLACES)
        .ok()
        .map(|d| d.normalize())
}

/// PURE: the factor of the splits in use dated after a day, for a price as traded on that day.
pub fn after_day(splits: &[FeedSplit], day: &str) -> Option<Factor> {
    let mut factor = Factor::ONE;
    for split in splits.iter().filter(|s| s.date.to_string().as_str() > day) {
        factor = Factor {
            new: factor.new.checked_mul(split.new_shares)?,
            old: factor.old.checked_mul(split.old_shares)?,
        };
    }
    Some(factor)
}

/// What a trailing EPS reads as on the shares of now (review of #335): `Some(Some(v))` its value,
/// `Some(None)` when it is left out, `None` when it does not fit. For each split in use:
/// - first seen on or before the split's UTC day, it is on the old shares, and is divided: on the
///   split day itself, the provider may not have moved yet;
/// - first seen after that day but before a member confirmed the split, its basis is not known
///   (the provider restates later than the split): it is left out until a TTM stored at or after
///   the confirmation, by its fetch or a later one;
/// - otherwise it is the provider's on the new shares. A history entry, decided by nobody, is
///   older than the figures.
pub fn trailing_on_new_shares(
    value: Decimal,
    seen: jiff::Timestamp,
    splits: &[(FeedSplit, Option<jiff::Timestamp>)],
) -> Option<Option<Decimal>> {
    let day = jiff::tz::TimeZone::UTC.to_datetime(seen).date();
    let mut factor = Factor::ONE;
    for (split, decided) in splits {
        if day <= split.date {
            factor = Factor {
                new: factor.new.checked_mul(split.new_shares)?,
                old: factor.old.checked_mul(split.old_shares)?,
            };
        } else if decided.is_some_and(|at| seen < at) {
            return Some(None);
        }
    }
    rescale(value, factor).map(Some)
}

/// The slot of each per-share judgment.
fn per_share_slots(judgment: &mut Judgment) -> [&mut Option<Money>; 4] {
    [
        &mut judgment.estimated_high_eps,
        &mut judgment.estimated_low_eps,
        &mut judgment.recent_severe_low,
        &mut judgment.present_full_year_dividend,
    ]
}

/// PURE (E04-REQ-90, 95): the judgments with each per-share one rescaled; the others, the marks
/// and the years left out unchanged. `None` when a value does not fit.
pub fn rescaled_judgment(judgment: &Judgment, factor: Factor) -> Option<Judgment> {
    let mut out = judgment.clone();
    for slot in per_share_slots(&mut out) {
        if let Some(value) = slot {
            *slot = Some(Money::from(rescale(value.as_decimal(), factor)?));
        }
    }
    Some(out)
}

/// The target of a split revision: the split, its ratio, then the factor it applied.
pub fn target(split: &FeedSplit, factor: Factor) -> String {
    let (new, old) = crate::splits::shares(split);
    let text = |d: Decimal| d.normalize().to_string();
    format!(
        "split:{}:{new}:{old}:{}:{}",
        split.date,
        text(factor.new),
        text(factor.old)
    )
}

/// PURE: the factor a split revision applied, read from its target.
pub fn factor_of(target: &str) -> Option<Factor> {
    let parts: Vec<&str> = target.strip_prefix("split:")?.split(':').collect();
    let [_, _, _, new, old] = parts.as_slice() else {
        return None;
    };
    Some(Factor {
        new: new.parse().ok()?,
        old: old.parse().ok()?,
    })
}

/// A revision that moved the study to new shares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitStep {
    pub number: i32,
    pub factor: Factor,
    /// Each fact in use that it replaced, with the one that took its place.
    pub swaps: HashMap<Uuid, Uuid>,
}

impl SplitStep {
    /// The steps of a study from its split revisions. An unreadable target is an error, never a
    /// step without effect.
    pub fn of(revisions: Vec<SplitRevision>) -> Result<Vec<SplitStep>, String> {
        revisions
            .into_iter()
            .map(|r| {
                let factor = factor_of(&r.target)
                    .ok_or_else(|| format!("split revision {}: {}", r.number, r.target))?;
                Ok(SplitStep {
                    number: r.number,
                    factor,
                    swaps: r.swaps.into_iter().collect(),
                })
            })
            .collect()
    }
}

/// PURE (E04-REQ-97): judgments as they read after these steps, each one in order, as the split
/// revisions rescaled them.
pub fn judgment_through(judgment: &Judgment, steps: &[&SplitStep]) -> Option<Judgment> {
    steps.iter().try_fold(judgment.clone(), |j, step| {
        rescaled_judgment(&j, step.factor)
    })
}

/// PURE (E04-REQ-97): fact revisions as they read after these steps: each one that a step replaced
/// gives way to the one that took its place.
pub fn facts_through(facts: impl Iterator<Item = Uuid>, steps: &[&SplitStep]) -> HashSet<Uuid> {
    facts
        .map(|fact| {
            steps
                .iter()
                .fold(fact, |f, step| step.swaps.get(&f).copied().unwrap_or(f))
        })
        .collect()
}

/// PURE: a fact pinned before these steps, on the shares of now: the fact that a step put in its
/// place when the step replaced it; otherwise, for a per-share figure, its value rescaled by the
/// step. A step replaces the facts in use only: one corrected or erased before it is not replaced.
/// The value is `None` while it is the stored one. `None` when the fact is unknown or does not fit.
fn pin_through(facts: &[Fact], pin: Uuid, steps: &[&SplitStep]) -> Option<(Uuid, Option<Decimal>)> {
    let mut fact = pin;
    let mut value: Option<Decimal> = None;
    let kind = &facts.iter().find(|f| f.id == pin)?.kind;
    let per_share = PER_SHARE_KINDS.contains(&kind.as_str());
    for step in steps {
        match step.swaps.get(&fact) {
            Some(next) => {
                fact = *next;
                value = None;
            }
            None if per_share && !step.factor.is_one() => {
                let now = match value {
                    Some(v) => v,
                    None => facts.iter().find(|f| f.id == fact)?.value,
                };
                value = Some(rescale(now, step.factor)?);
            }
            None => {}
        }
    }
    Some((fact, value))
}

/// PURE (story 3.13, E03-REQ-170): the study with the facts a validation pinned in use, each on the
/// shares of now, for this reading only: the stored facts keep their values (INV-4).
pub fn pins_in_use(study: &mut StoredStudy, pins: &[Uuid], steps: &[&SplitStep]) -> Option<()> {
    let read: Vec<(Uuid, Option<Decimal>)> = pins
        .iter()
        .map(|pin| pin_through(&study.facts, *pin, steps))
        .collect::<Option<_>>()?;
    study.used = read.iter().map(|(fact, _)| *fact).collect();
    for (fact, value) in read {
        if let Some(value) = value {
            study.facts.iter_mut().find(|f| f.id == fact)?.value = value;
        }
    }
    Some(())
}

/// The inputs of a kept verdict that are per share, by their key.
fn per_share_input(key: &str) -> bool {
    match key.split_once('.') {
        Some(("j", field)) => PER_SHARE_JUDGMENTS.contains(&field),
        Some(("q", field)) => matches!(
            field,
            "current_price" | "ttm_eps" | "latest_quarter_eps" | "year_ago_quarter_eps"
        ),
        Some((year, field)) if year.starts_with('y') => PER_SHARE_KINDS.contains(&field),
        _ => false,
    }
}

/// PURE (E04-REQ-97, 98): a kept verdict on the shares of now: its forecast band and its per-share
/// inputs rescaled by each step in order. The ratio, the percentages, the zone and the criteria
/// have no share basis and stay. `None` when a value does not fit.
pub fn verdict_through(verdict: &FrozenVerdict, steps: &[&SplitStep]) -> Option<FrozenVerdict> {
    let mut out = verdict.clone();
    for step in steps {
        let f = step.factor;
        let one = |m: Money| rescale(m.as_decimal(), f).map(Money::from);
        if let Some(z) = out.zones.as_mut() {
            z.forecast_low = one(z.forecast_low)?;
            z.low_zone_top = one(z.low_zone_top)?;
            z.middle_zone_top = one(z.middle_zone_top)?;
            z.forecast_high = one(z.forecast_high)?;
        }
        for (key, value) in out.inputs.iter_mut() {
            if !per_share_input(key) {
                continue;
            }
            // « absent » and anything that is not a decimal stay as they are.
            if let Ok(d) = value.parse::<Decimal>() {
                *value = rescale(d, f)?.to_string();
            }
        }
    }
    if let Some(start) = out.projection_start.as_ref() {
        out.projection_start = Some(start_through(start, steps)?);
    }
    Some(out)
}

/// PURE (E01-REQ-27): the start a validation recorded, on the shares of now — each step after the
/// validation rescales its value, as the validation's other per-share figures.
pub fn start_through(
    start: &steadyinvest_contract::RecordedStart,
    steps: &[&SplitStep],
) -> Option<steadyinvest_contract::RecordedStart> {
    let mut out = start.clone();
    for step in steps {
        out.value = Money::from(rescale(out.value.as_decimal(), step.factor)?);
    }
    Some(out)
}

/// PURE (E04-REQ-77, story 8): the held study with each held figure on the shares of now. `held`
/// put back, for each figure applied in the review, the pin of the start; a split revision after
/// the start may have moved that pin. Through each later step: the fact that the step put in its
/// place when the step replaced it; otherwise, for a per-share figure, its value rescaled by the
/// step. `restored` names the pins `held` put back.
pub fn held_through(held: &mut StoredStudy, restored: &[Uuid], steps: &[&SplitStep]) -> Option<()> {
    for start in restored {
        let (fact, value) = pin_through(&held.facts, *start, steps)?;
        if fact != *start {
            held.used.retain(|f| f != start);
            held.used.push(fact);
            if let Some(tag) = held.tags.remove(start) {
                held.tags.insert(fact, tag);
            }
        }
        if let Some(v) = value {
            // Held only for this reading: the stored fact keeps its value (INV-4).
            held.facts.iter_mut().find(|f| f.id == fact)?.value = v;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn d(text: &str) -> Decimal {
        Decimal::from_str(text).unwrap()
    }

    fn by(new: &str, old: &str) -> Factor {
        Factor {
            new: d(new),
            old: d(old),
        }
    }

    #[test]
    fn a_value_is_divided_exactly_and_rounded_half_up_once() {
        assert_eq!(rescale(d("8"), by("2", "1")), Some(d("4")));
        assert_eq!(rescale(d("5"), by("1.036", "1")), Some(d("4.826255")));
        // 1 ÷ 3 for 1 is 0.333333…; 2 ÷ 3 is 0.666666… up to 0.666667.
        assert_eq!(rescale(d("1"), by("3", "1")), Some(d("0.333333")));
        assert_eq!(rescale(d("2"), by("3", "1")), Some(d("0.666667")));
        // Exactly half at the seventh place goes up, away from zero.
        assert_eq!(rescale(d("0.0000025"), by("2", "1")), Some(d("0.000001")));
        assert_eq!(rescale(d("-0.0000025"), by("2", "1")), Some(d("-0.000001")));
        // A reverse split multiplies; 3 for 2 divides by 1.5.
        assert_eq!(rescale(d("4.2"), by("1", "10")), Some(d("42")));
        assert_eq!(rescale(d("100"), by("3", "2")), Some(d("66.666667")));
        assert_eq!(rescale(d("7.123"), Factor::ONE), Some(d("7.123")));
    }

    #[test]
    fn only_per_share_judgments_move() {
        let judgment: Judgment = serde_json::from_str(
            r#"{"estimated_high_eps":"9","estimated_low_eps":"5","projected_sales_growth_pct":"6",
            "projected_eps_growth_pct":"7","judged_avg_high_pe":"20","judged_avg_low_pe":"12",
            "forecast_low_option":"recent_severe_low","recent_severe_low":"40",
            "present_full_year_dividend":"1.2","ai_placed":{},"excluded_years":[2020]}"#,
        )
        .unwrap();
        let after = rescaled_judgment(&judgment, by("2", "1")).unwrap();
        let money = |t: &str| Some(Money::from(d(t)));
        assert_eq!(after.estimated_high_eps, money("4.5"));
        assert_eq!(after.estimated_low_eps, money("2.5"));
        assert_eq!(after.recent_severe_low, money("20"));
        assert_eq!(after.present_full_year_dividend, money("0.6"));
        assert_eq!(after.judged_avg_high_pe, judgment.judged_avg_high_pe);
        assert_eq!(after.judged_avg_low_pe, judgment.judged_avg_low_pe);
        assert_eq!(
            after.projected_eps_growth_pct,
            judgment.projected_eps_growth_pct
        );
        assert_eq!(after.excluded_years, judgment.excluded_years);
    }

    #[test]
    fn a_target_names_the_split_and_gives_back_its_factor() {
        let split = FeedSplit {
            date: jiff::civil::date(2026, 6, 2),
            new_shares: d("3.000000"),
            old_shares: d("1.000000"),
        };
        let target = target(&split, by("1.5", "1"));
        assert_eq!(target, "split:2026-06-02:3:1:1.5:1");
        assert_eq!(factor_of(&target), Some(by("1.5", "1")));
        assert_eq!(factor_of("split:2026-06-02:3:1"), None);
        assert_eq!(factor_of("apply:eps:2024"), None);
    }

    #[test]
    fn a_price_moves_by_the_splits_after_its_day_only() {
        let split = |day: i8, new: &str| FeedSplit {
            date: jiff::civil::date(2026, 6, day),
            new_shares: d(new),
            old_shares: d("1"),
        };
        let splits = [split(2, "2"), split(20, "3")];
        assert_eq!(after_day(&splits, "2026-06-01"), Some(by("6", "1")));
        assert_eq!(after_day(&splits, "2026-06-02"), Some(by("3", "1")));
        assert_eq!(after_day(&splits, "2026-06-20"), Some(Factor::ONE));
    }

    #[test]
    fn a_kept_band_reads_on_the_new_shares() {
        let verdict: FrozenVerdict = serde_json::from_str(
            r#"{"frozen_at":"2026-01-05T10:00:00Z","method_version":"ssg-1.3.0",
            "inputs_hash":"x","quality_value_candidate":true,"present_zone":"low",
            "ud_at_or_above_target":"met","relative_value_below_ceiling":"met",
            "present_price_in_low_zone":"met","appreciation_at_or_above_double":"met",
            "upside_downside":{"state":"ratio","value":"3.5"},"relative_value_pct":"80",
            "zones":{"forecast_low":"40","low_zone_top":"55","middle_zone_top":"85",
            "forecast_high":"100"},"inputs":{"q.current_price":"50","j.judged_avg_low_pe":"12",
            "y2024.eps":"5","y2024.sales":"900","j.recent_severe_low":"absent"}}"#,
        )
        .unwrap();
        let step = SplitStep {
            number: 9,
            factor: by("2", "1"),
            swaps: HashMap::new(),
        };
        let after = verdict_through(&verdict, &[&step]).unwrap();
        let zones = after.zones.as_ref().unwrap();
        assert_eq!(zones.forecast_low, Money::from(d("20")));
        assert_eq!(zones.forecast_high, Money::from(d("50")));
        assert_eq!(after.inputs["q.current_price"], "25");
        assert_eq!(after.inputs["y2024.eps"], "2.5");
        assert_eq!(after.inputs["y2024.sales"], "900");
        assert_eq!(after.inputs["j.judged_avg_low_pe"], "12");
        assert_eq!(after.inputs["j.recent_severe_low"], "absent");
        assert_eq!(after.upside_downside, verdict.upside_downside);
        assert_eq!(after.present_zone, verdict.present_zone);
    }

    /// E01-REQ-27 — the start a validation recorded reads on the shares of now: 1.74 before a
    /// 2-for-1 split is 0.87 after it, with its basis and period.
    #[test]
    fn a_recorded_start_reads_on_the_new_shares() {
        let verdict: FrozenVerdict = serde_json::from_str(
            r#"{"frozen_at":"2026-01-05T10:00:00Z","method_version":"ssg-1.7.0",
            "inputs_hash":"x","quality_value_candidate":true,"present_zone":"low",
            "ud_at_or_above_target":"met","relative_value_below_ceiling":"met",
            "present_price_in_low_zone":"met","appreciation_at_or_above_double":"met",
            "upside_downside":{"state":"ratio","value":"3.5"},"relative_value_pct":"80",
            "inputs":{},"projection_start":{"basis":"trailing_twelve_months","value":"1.74",
            "year":2025,"period_end":"2026-03-31"}}"#,
        )
        .unwrap();
        let step = SplitStep {
            number: 9,
            factor: by("2", "1"),
            swaps: HashMap::new(),
        };
        let after = verdict_through(&verdict, &[&step]).unwrap();
        let start = after.projection_start.unwrap();
        assert_eq!(start.value, Money::from(d("0.87")));
        assert_eq!(
            start.basis,
            steadyinvest_contract::ProjectionStart::TrailingTwelveMonths
        );
        assert_eq!(start.period_end.as_deref(), Some("2026-03-31"));
        assert_eq!(start.year, 2025);
    }

    /// Review of #335 — a trailing EPS taken before or on the split day is divided; one taken
    /// after it but before the confirmation is left out; one taken at or after it, or after a
    /// history split, is the provider's.
    #[test]
    fn a_trailing_eps_reads_on_the_new_shares_by_when_it_was_taken() {
        let split = FeedSplit {
            date: "2027-03-13".parse().unwrap(),
            new_shares: Decimal::from(2),
            old_shares: Decimal::ONE,
        };
        let at = |t: &str| t.parse::<jiff::Timestamp>().unwrap();
        let confirmed = [(split.clone(), Some(at("2027-03-15T09:00:00Z")))];
        let ttm = Decimal::new(84, 1);
        let read = |seen: &str, splits: &[(FeedSplit, Option<jiff::Timestamp>)]| {
            trailing_on_new_shares(ttm, at(seen), splits).unwrap()
        };
        assert_eq!(
            read("2027-03-12T18:00:00Z", &confirmed),
            Some(Decimal::new(42, 1))
        );
        assert_eq!(
            read("2027-03-13T23:59:00Z", &confirmed),
            Some(Decimal::new(42, 1))
        );
        assert_eq!(read("2027-03-14T08:00:00Z", &confirmed), None);
        assert_eq!(read("2027-03-15T09:00:00Z", &confirmed), Some(ttm));
        assert_eq!(read("2027-03-16T08:00:00Z", &confirmed), Some(ttm));
        let history = [(split, None)];
        assert_eq!(read("2027-03-14T08:00:00Z", &history), Some(ttm));
    }
}
