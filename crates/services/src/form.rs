//! The SSG form of a study as the web application reads it (E03-REQ-21): the header, the fact
//! cells with their source and details, and sections 1 to 5 with the figures of the engine.
//!
//! Figures leave the server as decimal strings rounded for display (AD-10): the page changes only
//! their separators. Words are codes; the sentences are in the catalogue (AD-16).

use crate::plausibility::{Flag, Reason};
use crate::studies::{CellView, StudyView};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::str::FromStr;
use steadyinvest_contract::{
    ForecastLowOption, FrozenCriterion, FrozenUpsideDownside, FrozenVerdict, FrozenZone, Money,
};
use steadyinvest_core::method::{FORECAST_HORIZON_YEARS, growth_warning_pct, spread_warning_pct};
use steadyinvest_core::normalize::YearUsability;
use steadyinvest_core::rounding::{DisplayField, round_for_display};
use steadyinvest_core::ssg::{
    EstimateSource, NoStart, NoTrendLine, PricePosition, ProjectionStart, StartPoint, Trend,
    TrendLine, UpsideDownside, Zone, projected_from,
};
use steadyinvest_report::frozen::{Difference, differences, same_figure};
use steadyinvest_store::Fact;

/// A figure rounded for display, with all its decimals (`12.30`).
pub(crate) fn shown(value: Decimal, field: DisplayField) -> String {
    let rounded = round_for_display(value, field);
    format!("{:.*}", field.scale() as usize, rounded)
}

fn opt(value: Option<Decimal>, field: DisplayField) -> Value {
    value.map_or(Value::Null, |v| json!(shown(v, field)))
}

/// A value in millions, as the chart of section 1 shows sales (E03-REQ-144): the rule of the
/// PDF's annex, two decimals, a non-zero value never « 0 ».
fn millions(value: Option<Decimal>) -> Value {
    value
        .and_then(|v| v.checked_div(Decimal::from(1_000_000)))
        .map_or(Value::Null, |m| {
            json!(steadyinvest_report::pdf::millions_shown(m).to_string())
        })
}

/// How a value of the chart is shown: in millions (sales), or rounded as its field.
#[derive(Clone, Copy)]
pub(crate) enum Shown {
    Millions,
    As(DisplayField),
}

impl Shown {
    pub(crate) fn of(self, value: Decimal) -> Value {
        match self {
            Self::Millions => millions(Some(value)),
            Self::As(field) => json!(shown(value, field)),
        }
    }
}

/// How each yearly figure is shown.
fn field_of(kind: &str) -> DisplayField {
    match kind {
        "sales" | "pre_tax_profit" => DisplayField::LargeMonetary,
        "high_price" | "low_price" => DisplayField::Price,
        _ => DisplayField::PerShare,
    }
}

/// `provider` for a fetched fact, `typed` for one a member typed (E03-REQ-23), `rescaled` for the
/// exact rescale of an accepted value that a confirmed split made (review of #335).
pub(crate) fn source(fact: &Fact) -> &'static str {
    match fact.provider.as_str() {
        "member" => "typed",
        steadyinvest_store::SPLIT_RESCALE => "rescaled",
        _ => "provider",
    }
}

fn revision_json(fact: &Fact) -> Value {
    json!({
        "value": fact.value.to_string(),
        "currency": fact.currency,
        "at": fact.first_seen_at.to_string(),
        "author": fact.author,
        "revision": fact.revision,
    })
}

/// Why a check flags a figure, in codes and figures that the page turns into words (E03-REQ-133):
/// « Sales 2009: −45 % from 2008 ».
fn reason_json(flag: &Flag) -> Value {
    match &flag.reason {
        Reason::Change { from, change } => json!({
            "reason": "change",
            "from": from,
            "change": shown(*change, DisplayField::Percent),
        }),
        Reason::SignChange { from } => json!({ "reason": "sign_change", "from": from }),
        Reason::Missing { before, after } => {
            json!({ "reason": "missing", "before": before, "after": after })
        }
        other => json!({ "reason": other.code() }),
    }
}

/// The EODHD value that a typed figure replaces: the latest earlier revision from the provider, if
/// any (E03-REQ-138).
pub(crate) fn replaced(cell: &CellView) -> Option<&Fact> {
    if cell.fact.provider != steadyinvest_store::TYPED {
        return None;
    }
    let mut earlier = cell.earlier.iter().rev();
    earlier.find(|f| f.provider != steadyinvest_store::TYPED)
}

fn replaced_json(cell: &CellView) -> Value {
    replaced(cell).map_or(Value::Null, |f| {
        json!({
            "value": shown(f.value, field_of(&f.kind)),
            "provider": f.provider,
            "at": f.first_seen_at.to_string(),
        })
    })
}

/// A cell: its shown value, its source, and its details (E03-REQ-23, E03-REQ-24), why a check
/// flags it (E03-REQ-133) and the EODHD value a typed figure replaces (E03-REQ-138).
fn cell_json(kind: &str, cell: &CellView, flag: Option<&Flag>) -> Value {
    let fact = &cell.fact;
    json!({
        "suspicious": flag.map_or(Value::Null, reason_json),
        "replaces": replaced_json(cell),
        "value": shown(fact.value, field_of(kind)),
        "exact": fact.value.to_string(),
        "currency": fact.currency,
        "source": source(fact),
        "provider": fact.provider,
        "author": fact.author,
        "at": fact.first_seen_at.to_string(),
        "revision": fact.revision,
        "tag": cell.tag,
        "earlier": cell.earlier.iter().map(revision_json).collect::<Vec<_>>(),
    })
}

/// What waits beside the study (E04-REQ-65 to 67, 72): the newest new year that the band names,
/// and each waiting value beside the value in use, with the revision that "Apply" or "Decline"
/// names. `null` when nothing waits.
fn new_data_json(view: &StudyView) -> Value {
    if !view.new_data.waiting() {
        return Value::Null;
    }
    let value =
        |id: uuid::Uuid| {
            view.stored.facts.iter().find(|f| f.id == id).map(
                |f| json!({ "value": shown(f.value, field_of(&f.kind)), "currency": f.currency }),
            )
        };
    let lines: Vec<Value> = view
        .new_data
        .facts
        .iter()
        .map(|w| {
            json!({
                "kind": w.kind,
                "year": w.year,
                "new_year": w.new_year,
                "fact": w.fact,
                "waiting": value(w.fact),
                "in_use": w.in_use.and_then(value),
            })
        })
        .collect();
    json!({ "year": view.new_data.newest_year(), "lines": lines })
}

/// The judgments as the member typed them, exact, with who set each one and when (E03-REQ-45 to
/// 51). Their figures for display are in sections 1 and 4.
fn judgment_json(view: &StudyView) -> Value {
    let j = &view.judgment;
    let exact = |m: Option<steadyinvest_contract::Money>| {
        m.map_or(Value::Null, |m| {
            json!(m.as_decimal().normalize().to_string())
        })
    };
    let basis: serde_json::Map<String, Value> = view
        .bases
        .clone()
        .into_iter()
        .map(|(field, b)| {
            let value = json!({
                "author": b.author,
                "at": b.at,
                "revision": b.revision,
                "method_version": b.method_version,
            });
            (field, value)
        })
        .collect();
    json!({
        "values": {
            "judged_avg_high_pe": exact(j.judged_avg_high_pe),
            "judged_avg_low_pe": exact(j.judged_avg_low_pe),
            "estimated_high_eps": exact(j.estimated_high_eps),
            "estimated_low_eps": exact(j.estimated_low_eps),
            "projected_sales_growth_pct": exact(j.projected_sales_growth_pct),
            "projected_eps_growth_pct": exact(j.projected_eps_growth_pct),
            "recent_severe_low": exact(j.recent_severe_low),
            "present_full_year_dividend": exact(j.present_full_year_dividend),
        },
        "option": option_letter(j.forecast_low_option),
        "excluded_years": j.excluded_years,
        // E01-REQ-23 — the starting point of the projections.
        "projection_start": steadyinvest_report::form::to_projection_start(j.projection_start)
            .as_str(),
        "rationale": view.stored.revision.rationale,
        "basis": basis,
    })
}

fn trend(trend: Option<Trend>) -> Value {
    match trend {
        Some(Trend::Up) => json!("up"),
        Some(Trend::Even) => json!("even"),
        Some(Trend::Down) => json!("down"),
        None => Value::Null,
    }
}

fn line(line: &Result<TrendLine, NoTrendLine>) -> Value {
    match line {
        Ok(l) => json!({
            "growth": shown(l.growth_pct, DisplayField::Percent),
            "spread": shown(l.spread_pct, DisplayField::Percent),
            "first": l.years.first(),
            "last": l.years.last(),
        }),
        Err(NoTrendLine::NotPositive { year }) => json!({ "reason": "not_positive", "year": year }),
        Err(NoTrendLine::TooFewYears { kept }) => {
            json!({ "reason": "too_few_years", "kept": kept })
        }
        Err(NoTrendLine::OutOfRange) => json!({ "reason": "out_of_range" }),
    }
}

/// The proposed growth of a line as the page shows it, and as "Accept" stores it (E03-REQ-72):
/// what the member saw becomes their judgment.
pub(crate) fn proposed_growth(line: &TrendLine) -> Decimal {
    round_for_display(line.growth_pct, DisplayField::Percent)
}

/// The proposal beside a growth judgment, rounded as the page shows it.
pub(crate) struct Proposal {
    pub growth: Decimal,
    pub spread: Decimal,
    pub warnings: Vec<&'static str>,
}

/// The proposal beside a growth judgment (E03-REQ-68 to 71), while that judgment is empty: the
/// growth of the line and its warnings, never blocking. `irregular` is said of earnings only.
pub(crate) fn proposed(
    line: &Result<TrendLine, NoTrendLine>,
    judged: Option<Money>,
    earnings: bool,
) -> Option<Proposal> {
    let (Ok(line), None) = (line, judged) else {
        return None;
    };
    // The thresholds of the engine (`TrendLine::warnings`), applied to the values as shown: "20.0 %"
    // never stands beside "Above 20 % a year".
    let growth = proposed_growth(line);
    let spread = round_for_display(line.spread_pct, DisplayField::Percent);
    let mut warnings = Vec::new();
    if growth > growth_warning_pct() {
        warnings.push("fast_growth");
    }
    if earnings && spread > spread_warning_pct() {
        warnings.push("irregular");
    }
    Some(Proposal {
        growth,
        spread,
        warnings,
    })
}

fn proposal(line: &Result<TrendLine, NoTrendLine>, judged: Option<Money>, earnings: bool) -> Value {
    proposed(line, judged, earnings).map_or(Value::Null, |p| {
        json!({
            "growth": shown(p.growth, DisplayField::Percent),
            "spread": shown(p.spread, DisplayField::Percent),
            "warnings": p.warnings,
        })
    })
}

pub(crate) fn option_letter(option: ForecastLowOption) -> &'static str {
    match option {
        ForecastLowOption::AvgLowPeTimesEps => "a",
        ForecastLowOption::AvgLowPriceLast5y => "b",
        ForecastLowOption::RecentSevereLow => "c",
        ForecastLowOption::DividendSupported => "d",
    }
}

/// The upside/downside ratio: a number, `unbounded` without downside (∞), or `unknown` (—).
fn ratio_json(ratio: UpsideDownside) -> Value {
    match ratio {
        UpsideDownside::Ratio(d) => {
            json!({ "kind": "ratio", "value": shown(d, DisplayField::Ratio) })
        }
        UpsideDownside::Undefined => json!({ "kind": "unbounded" }),
        UpsideDownside::Unknown => json!({ "kind": "unknown" }),
    }
}

/// Where the price stands as a code: a zone, or outside the forecast range; `None` when nothing
/// says. One mapping for the verdict bar and the validation at today's price (story 3.13).
pub(crate) fn position_code(r: &steadyinvest_core::ssg::RiskRewardOutputs) -> Option<&'static str> {
    match (r.price_position, r.present_price_zone) {
        (Some(PricePosition::ForecastToReview), _) => Some("forecast_to_review"),
        (Some(PricePosition::BeyondSellZone), _) => Some("above_forecast_high"),
        (Some(PricePosition::InRange), Some(Zone::Buy)) => Some("buy"),
        (Some(PricePosition::InRange), Some(Zone::Neutral)) => Some("hold"),
        (Some(PricePosition::InRange), Some(Zone::Sell)) => Some("sell"),
        _ => None,
    }
}

/// The latest validation at today's price (E03-REQ-170, 173 to 175, 183, 186): the same codes and
/// figures in the list and on the study page.
pub fn at_price_json(a: &crate::studies::AtPrice) -> Value {
    json!({
        "position": a.position,
        "ratio": ratio_json(a.ratio),
        "return": opt(a.total_return, DisplayField::Percent),
        "eps_growth": opt(a.eps_growth, DisplayField::Percent),
        "range": opt(a.range_pct, DisplayField::Percent),
        "provisional": a.provisional,
        "split_waiting": a.split_waiting,
        // E01-REQ-27 — the start the reading used; before ssg-1.7.0 the trend line, said so.
        "start": a.start.as_ref().map_or(Value::Null, recorded_json),
        "start_of_its_rule": a.start_of_its_rule,
    })
}

/// The verdict bar (E03-REQ-77 to 82): where the price stands, the ratio, the projected return,
/// and whether the verdict is full or provisional, with why. A zone is a name, never advice.
fn verdict_json(view: &StudyView) -> Value {
    let (Some(out), Some(integrity)) = (&view.outputs, &view.integrity) else {
        return Value::Null;
    };
    let r = &out.risk_reward;
    json!({
        "position": position_code(r),
        "ratio": ratio_json(r.upside_downside),
        "return": opt(out.returns.projected_total_annualized_return_pct, DisplayField::Percent),
        "integrity": if integrity.full { "full" } else { "provisional" },
        "reasons": integrity.reasons,
        // The four SSG criteria, stated as facts (E03-REQ-103).
        "criteria": view.record.as_ref().map(criteria_json),
    })
}

/// A criterion as a code: met, unmet, unknown (inputs insufficient), or withheld (the price is
/// outside the forecast range).
pub(crate) fn criterion(c: FrozenCriterion) -> &'static str {
    match c {
        FrozenCriterion::Met => "met",
        FrozenCriterion::Unmet => "unmet",
        FrozenCriterion::UnmetByInsufficiency => "unknown",
        FrozenCriterion::WithheldOutsideRange => "withheld",
    }
}

/// The four criteria (E03-REQ-103): upside/downside at least 3, relative value under its
/// ceiling, price in the buy zone, appreciation at least double.
fn criteria_json(v: &FrozenVerdict) -> Value {
    json!({
        "ratio": criterion(v.ud_at_or_above_target),
        "relative_value": criterion(v.relative_value_below_ceiling),
        "low_zone": criterion(v.present_price_in_low_zone),
        "appreciation": criterion(v.appreciation_at_or_above_double),
    })
}

/// Where the price stood in a verdict kept as a validation keeps it: a zone, or outside the
/// forecast range, by the price it was calculated with. `None` when nothing says.
pub fn verdict_position(v: &FrozenVerdict) -> Option<&'static str> {
    match v.present_zone {
        Some(FrozenZone::Low) => Some("buy"),
        Some(FrozenZone::Middle) => Some("hold"),
        Some(FrozenZone::High) => Some("sell"),
        None => {
            let price = v
                .inputs
                .get("q.current_price")
                .and_then(|p| Decimal::from_str(p).ok())?;
            let zones = v.zones.as_ref()?;
            if price < zones.forecast_low.as_decimal() {
                Some("forecast_to_review")
            } else if price > zones.forecast_high.as_decimal() {
                Some("above_forecast_high")
            } else {
                None
            }
        }
    }
}

/// The upside/downside ratio of a kept verdict, as the bar shows one.
pub fn verdict_ratio(v: &FrozenVerdict) -> Value {
    ratio_json(steadyinvest_report::frozen::upside_downside(
        &v.upside_downside,
    ))
}

fn difference_code(d: Difference) -> &'static str {
    match d {
        Difference::Zone => "zone",
        Difference::Ratio => "ratio",
        Difference::RelativeValue => "relative_value",
        Difference::LowZone => "low_zone",
        Difference::Appreciation => "appreciation",
        Difference::Method => "method",
    }
}

/// One row of the comparison (E03-REQ-105): the validated value, the present one, and whether
/// they differ beyond the tolerance (E03-REQ-100).
fn row(key: &str, validated: Value, present: Value, differs: bool) -> Value {
    json!({ "key": key, "validated": validated, "present": present, "differs": differs })
}

fn number_row(
    key: &str,
    validated: Option<Money>,
    present: Option<Money>,
    field: DisplayField,
) -> Value {
    let (a, b) = (
        validated.map(Money::as_decimal),
        present.map(Money::as_decimal),
    );
    row(key, opt(a, field), opt(b, field), !same_figure(a, b))
}

fn ratio_value(ud: &FrozenUpsideDownside) -> Option<Decimal> {
    match ud {
        FrozenUpsideDownside::Ratio(r) => Some(r.as_decimal()),
        _ => None,
    }
}

/// Every validated figure beside its present value (E03-REQ-105).
fn comparison(validated: &FrozenVerdict, present: &FrozenVerdict) -> Vec<Value> {
    use DisplayField::{Percent, Price};
    let price = |v: &FrozenVerdict| {
        v.inputs
            .get("q.current_price")
            .and_then(|p| Decimal::from_str(p).ok())
            .map(Money::from)
    };
    let zone = |v: &FrozenVerdict, pick: fn(&steadyinvest_contract::FrozenZoneBounds) -> Money| {
        v.zones.as_ref().map(pick)
    };
    let (pa, pb) = (verdict_position(validated), verdict_position(present));
    let (ra, rb) = (&validated.upside_downside, &present.upside_downside);
    let ratio_differs = std::mem::discriminant(ra) != std::mem::discriminant(rb)
        || !same_figure(ratio_value(ra), ratio_value(rb));
    let criterion_row = |key: &str, a: FrozenCriterion, b: FrozenCriterion| {
        row(key, json!(criterion(a)), json!(criterion(b)), a != b)
    };
    let mut rows = vec![
        row("position", json!(pa), json!(pb), pa != pb),
        number_row("price", price(validated), price(present), Price),
        row(
            "ratio",
            verdict_ratio(validated),
            verdict_ratio(present),
            ratio_differs,
        ),
        number_row(
            "relative_value",
            validated.relative_value_pct,
            present.relative_value_pct,
            Percent,
        ),
        number_row(
            "appreciation",
            validated.projected_appreciation_pct,
            present.projected_appreciation_pct,
            Percent,
        ),
        number_row(
            "total_return",
            validated.total_return_pct,
            present.total_return_pct,
            Percent,
        ),
        number_row(
            "forecast_low",
            zone(validated, |z| z.forecast_low),
            zone(present, |z| z.forecast_low),
            Price,
        ),
        number_row(
            "buy_top",
            zone(validated, |z| z.low_zone_top),
            zone(present, |z| z.low_zone_top),
            Price,
        ),
        number_row(
            "hold_top",
            zone(validated, |z| z.middle_zone_top),
            zone(present, |z| z.middle_zone_top),
            Price,
        ),
        number_row(
            "forecast_high",
            zone(validated, |z| z.forecast_high),
            zone(present, |z| z.forecast_high),
            Price,
        ),
        criterion_row(
            "criterion_ratio",
            validated.ud_at_or_above_target,
            present.ud_at_or_above_target,
        ),
        criterion_row(
            "criterion_relative_value",
            validated.relative_value_below_ceiling,
            present.relative_value_below_ceiling,
        ),
        criterion_row(
            "criterion_low_zone",
            validated.present_price_in_low_zone,
            present.present_price_in_low_zone,
        ),
        criterion_row(
            "criterion_appreciation",
            validated.appreciation_at_or_above_double,
            present.appreciation_at_or_above_double,
        ),
        row(
            "method",
            json!(validated.method_version),
            json!(present.method_version),
            validated.method_version != present.method_version,
        ),
    ];
    if let Some(start) = start_row(validated, present) {
        rows.insert(rows.len() - 1, start);
    }
    rows
}

/// The two starts of the EPS projection (E01-REQ-27): the validation's and the present one; they
/// differ when the basis or the value does. A validation before ssg-1.7.0 recorded none, and
/// neither side records one for a typed high EPS: no row when neither has one.
fn start_row(validated: &FrozenVerdict, present: &FrozenVerdict) -> Option<Value> {
    let (a, b) = (&validated.projection_start, &present.projection_start);
    let differs = match (a, b) {
        (Some(a), Some(b)) => {
            a.basis != b.basis
                || !same_figure(Some(a.value.as_decimal()), Some(b.value.as_decimal()))
        }
        (None, None) => return None,
        _ => true,
    };
    let json = |s: &Option<steadyinvest_contract::RecordedStart>| {
        s.as_ref().map_or(Value::Null, recorded_json)
    };
    Some(row("start", json(a), json(b), differs))
}

/// What makes the band and the rows of the comparison. Without present figures the zone is no
/// longer known (the band says so), and each validated figure stands beside `null` ("—").
fn compared(
    validated: &FrozenVerdict,
    present: Option<&FrozenVerdict>,
) -> (Vec<&'static str>, Vec<Value>) {
    match present {
        Some(present) => (
            differences(validated, present)
                .into_iter()
                .map(difference_code)
                .collect(),
            comparison(validated, present),
        ),
        None => (
            vec![difference_code(Difference::Zone)],
            comparison(validated, validated)
                .into_iter()
                .map(|mut row| {
                    row["present"] = Value::Null;
                    row["differs"] = Value::Bool(true);
                    row
                })
                .collect(),
        ),
    }
}

/// What differs from the validated verdict, as the band says it. It names the data that wait beside
/// the study too (E04-REQ-82).
pub(crate) fn changes_since(validated: &FrozenVerdict, view: &StudyView) -> Vec<&'static str> {
    let (mut differences, _) = compared(validated, view.record.as_ref());
    if view.new_data.waiting() {
        differences.push("new_data");
    }
    differences
}

/// The latest validation (E03-REQ-98, 101, 104, 105): who and when, what makes the band, and
/// the comparison. `null` for a draft.
fn validation_json(view: &StudyView) -> Value {
    let Some(v) = &view.validation else {
        return Value::Null;
    };
    let (_, rows) = compared(&v.verdict, view.record.as_ref());
    json!({
        "by": v.by,
        "at": v.at.to_string(),
        "revision": v.number,
        "differences": changes_since(&v.verdict, view),
        "rows": rows,
        // E03-REQ-183 — the validation at today's price, as the list shows it.
        "at_price": view.validated_at_price.as_ref().map(at_price_json),
        // E01-REQ-38 to 41 — read again under the current method.
        "rereading": v.rereading.as_ref().map_or(Value::Null, |r| rereading_json(r, &v.verdict)),
    })
}

/// A validation read again under a later method (E01-REQ-38 to 41): when, under which method,
/// the forecast range kept at the validation and the one in force, and by how much each bound
/// moved; whether the study is to review, or who confirmed it.
pub(crate) fn rereading_json(r: &crate::RereadingView, now: &FrozenVerdict) -> Value {
    use DisplayField::Price;
    let range = |z: Option<&steadyinvest_contract::FrozenZoneBounds>| {
        z.map_or(Value::Null, |z| {
            json!({
                "low": shown(z.forecast_low.as_decimal(), Price),
                "buy_top": shown(z.low_zone_top.as_decimal(), Price),
                "hold_top": shown(z.middle_zone_top.as_decimal(), Price),
                "high": shown(z.forecast_high.as_decimal(), Price),
            })
        })
    };
    let change = match (r.kept.zones.as_ref(), now.zones.as_ref()) {
        (Some(a), Some(b)) => {
            let by = |x: &steadyinvest_contract::Money, y: &steadyinvest_contract::Money| {
                shown(y.as_decimal() - x.as_decimal(), Price)
            };
            json!({
                "low": by(&a.forecast_low, &b.forecast_low),
                "buy_top": by(&a.low_zone_top, &b.low_zone_top),
                "hold_top": by(&a.middle_zone_top, &b.middle_zone_top),
                "high": by(&a.forecast_high, &b.forecast_high),
            })
        }
        _ => Value::Null,
    };
    json!({
        // What « Confirm the new range » names.
        "id": r.id,
        "method_version": r.method_version.trim_start_matches("ssg-"),
        "at": r.at.to_string(),
        "range_moved": r.range_moved,
        "to_review": r.to_review(),
        "kept": range(r.kept.zones.as_ref()),
        "now": range(now.zones.as_ref()),
        "change": change,
        // E01-REQ-40 — the parts of the verdict, beside the range, that the reading changed.
        "other_changes": crate::other_changes(&r.kept, now),
        "confirmed_by": r.confirmed.as_ref().map(|(by, _)| by),
        "confirmed_at": r.confirmed.as_ref().map(|(_, at)| at.to_string()),
    })
}

/// Sections 1 to 5 (method spec, lettered as on the form).
fn figures(view: &StudyView) -> Value {
    use DisplayField::{PeRatio, PerShare, Percent, Price};
    let Some(out) = &view.outputs else {
        return Value::Null;
    };
    let j = &view.judgment;
    let money = |m: Option<steadyinvest_contract::Money>| m.map(|m| m.as_decimal());
    let year_cell = |year: i32, kind: &str| {
        view.years
            .iter()
            .find(|y| y.year == year)
            .and_then(|y| y.cells.iter().find(|(k, _)| *k == kind))
            .and_then(|(_, c)| c.as_ref())
            .map(|c| c.fact.value)
    };
    let g = &out.growth;
    let m = &out.management;
    let v = &out.valuation;
    let r = &out.risk_reward;
    let ret = &out.returns;
    let s2_rows: Vec<Value> = m
        .per_year
        .iter()
        .map(|y| json!({ "year": y.year, "a": opt(y.ptp_pct, Percent), "b": opt(y.roe_pct, Percent) }))
        .collect();
    let s3_rows: Vec<Value> = v
        .per_year
        .iter()
        .map(|y| {
            json!({
                "year": y.year,
                "a": opt(year_cell(y.year, "high_price"), Price),
                "b": opt(year_cell(y.year, "low_price"), Price),
                "c": opt(year_cell(y.year, "eps"), PerShare),
                "d": opt(y.high_pe, PeRatio),
                "e": opt(y.low_pe, PeRatio),
                "f": opt(year_cell(y.year, "dividend_per_share"), PerShare),
                "g": opt(y.payout_pct, Percent),
                "h": opt(y.high_yield_pct, Percent),
            })
        })
        .collect();
    let zones = r.zones.as_ref().map(|z| {
        json!({
            "low": shown(z.forecast_low, Price),
            "buy_top": shown(z.buy_top, Price),
            "hold_top": shown(z.neutral_top, Price),
            "high": shown(z.forecast_high, Price),
        })
    });
    let ratio = ratio_json(r.upside_downside);
    let c = &r.low_candidates;
    json!({
        "low_confidence": out.low_confidence,
        "s1": {
            "sales_growth": opt(g.sales_cagr_pct, Percent),
            "eps_growth": opt(g.eps_cagr_pct, Percent),
            "sales_line": line(&g.sales_line),
            "eps_line": line(&g.eps_line),
            "projected_sales_growth": opt(money(j.projected_sales_growth_pct), Percent),
            "projected_eps_growth": opt(money(j.projected_eps_growth_pct), Percent),
            "sales_proposal": proposal(&g.sales_line, j.projected_sales_growth_pct, false),
            "eps_proposal": proposal(&g.eps_line, j.projected_eps_growth_pct, true),
            // The latest usable year's EPS against the line, percent (E03-REQ-76).
            "eps_gap": opt(g.eps_gap_pct, Percent),
            // E03-REQ-153 — the latest usable year's sales (in millions, as the chart) and EPS,
            // shown beside the judgments that need them.
            "latest": latest(view),
            // E01-REQ-26, 28 — where each projection starts: value, basis, period, and why.
            "eps_start": start_json(&g.eps_start, Shown::As(field_of("eps"))),
            "sales_start": start_json(&g.sales_start, Shown::Millions),
        },
        "s2": {
            "rows": s2_rows,
            "avg_a": opt(m.avg_ptp_pct, Percent),
            "avg_b": opt(m.avg_roe_pct, Percent),
            "avg_a_years": m.ptp_avg_years,
            "avg_b_years": m.roe_avg_years,
            "trend_a": trend(m.ptp_trend),
            "trend_b": trend(m.roe_trend),
        },
        "s3": {
            "rows": s3_rows,
            "avg_d": opt(v.avg_high_pe, PeRatio),
            "avg_e": opt(v.avg_low_pe, PeRatio),
            "avg_g": opt(v.avg_payout_pct, Percent),
            "avg_h": opt(v.avg_high_yield_pct, Percent),
            "avg_pe": opt(v.avg_pe, PeRatio),
            "current_pe": opt(v.current_pe, PeRatio),
            "relative_value": opt(v.relative_value_pct, Percent),
        },
        "s4": {
            "high_pe": opt(money(j.judged_avg_high_pe), PeRatio),
            "high_eps": opt(g.estimated_high_eps, PerShare),
            // Typed, grown at a judged rate, or the engine's proposal (AD-6).
            "high_eps_source": match g.estimated_high_eps_source {
                Some(EstimateSource::Entered) => json!("entered"),
                Some(EstimateSource::JudgedGrowth) => json!("judged_growth"),
                Some(EstimateSource::Proposed) => json!("proposed"),
                None => Value::Null,
            },
            "forecast_high": opt(r.forecast_high, Price),
            "low_pe": opt(money(j.judged_avg_low_pe), PeRatio),
            "low_eps": opt(g.estimated_low_eps, PerShare),
            "candidates": {
                "a": opt(c.avg_low_pe_times_eps, Price),
                "b": opt(c.avg_low_price_last_5y, Price),
                "c": opt(c.recent_severe_low, Price),
                "d": opt(c.dividend_supported, Price),
            },
            "option": option_letter(j.forecast_low_option),
            "forecast_low": opt(r.forecast_low, Price),
            "zones": zones,
            "ratio": ratio,
            "target": opt(ret.projected_appreciation_pct, Percent),
        },
        "s5": {
            "present_yield": opt(ret.present_yield_pct, Percent),
            // E01-REQ-17 — average payout ÷ judged average high P/E, with both figures.
            "avg_yield": opt(ret.avg_yield_pct, Percent),
            "yield_payout": opt(ret.yield_payout_pct, Percent),
            "yield_high_pe": opt(ret.yield_high_pe, PeRatio),
            "appreciation": opt(ret.projected_appreciation_pct, Percent),
            "annual_appreciation": opt(ret.projected_annualized_appreciation_pct, Percent),
            "total_return": opt(ret.projected_total_annualized_return_pct, Percent),
        },
    })
}

/// E03-REQ-153 — the sales and EPS of the latest usable year of the window, each with its year;
/// `null` without one.
fn latest(view: &StudyView) -> Value {
    let year = view
        .series
        .iter()
        .rev()
        .find(|y| matches!(y.usability, YearUsability::Usable));
    let Some(y) = year else {
        return json!({ "sales": null, "eps": null });
    };
    let one = |value: Value| {
        if value.is_null() {
            Value::Null
        } else {
            json!({ "year": y.year, "value": value })
        }
    };
    json!({
        "sales": one(millions(y.sales)),
        "eps": one(opt(y.eps, field_of("eps"))),
    })
}

/// The projection of a growth, exact: where it starts, where it ends, and at which growth.
pub(crate) struct Projection {
    pub start: i32,
    pub from: Decimal,
    /// What the start is (E01-REQ-26).
    pub basis: ProjectionStart,
    /// The last day of the trailing twelve months, for that basis.
    pub period_end: Option<String>,
    pub horizon: i32,
    pub to: Decimal,
    pub growth: Decimal,
    /// Nobody judged the growth: the start grown at the line's rate (AD-6).
    pub proposed: bool,
}

/// The projection of a growth on the semi-log chart (E03-REQ-83, 84; E01-REQ-26): from its start
/// — the trailing twelve months, the latest fiscal year or the line, as the member chose — to the
/// horizon, at the judged growth, or at the line's while the growth is not judged, then only
/// proposed (AD-6). As the engine projects the high EPS (`ssg::growth`): same start, same number
/// of years. Without a line nothing is projected.
pub(crate) fn projected(
    line: &Result<TrendLine, NoTrendLine>,
    start: &Result<StartPoint, NoStart>,
    judged: Option<Money>,
    horizon: Option<i32>,
) -> Option<Projection> {
    let (Ok(line), Ok(start), Some(horizon)) = (line, start, horizon) else {
        return None;
    };
    let (growth, to) = match judged {
        Some(growth) => (
            growth.as_decimal(),
            projected_from(start, growth.as_decimal(), horizon)?,
        ),
        // The trend line extended, as the engine does for that start.
        None if start.basis == ProjectionStart::TrendLine => {
            (proposed_growth(line), line.value_in(horizon)?)
        }
        None => (
            proposed_growth(line),
            projected_from(start, line.growth_pct, horizon)?,
        ),
    };
    Some(Projection {
        start: start.year,
        from: start.value,
        basis: start.basis,
        period_end: start.period_end.clone(),
        horizon,
        to,
        growth,
        proposed: judged.is_none(),
    })
}

/// The start of a projection as the page and the PDF say it (E01-REQ-26): its basis, value, year
/// and period, and why the trailing twelve months did not serve; or why there is none.
pub(crate) fn start_json(start: &Result<StartPoint, NoStart>, field: Shown) -> Value {
    let fallback = |f: &Option<steadyinvest_core::ssg::StartFallback>| {
        f.as_ref().map_or(Value::Null, |f| {
            serde_json::to_value(steadyinvest_report::form::from_fallback(f)).unwrap_or(Value::Null)
        })
    };
    match start {
        Ok(s) => json!({
            "basis": s.basis.as_str(),
            "value": field.of(s.value),
            "year": s.year,
            "period_end": s.period_end,
            "fallback": fallback(&s.fallback),
            "left_out": s.left_out,
        }),
        Err(NoStart::NoUsableYear) => json!({ "none": "no_usable_year" }),
        Err(NoStart::NoLine) => json!({ "none": "no_line" }),
        Err(NoStart::LatestYearNotPositive { fallback: f }) => {
            json!({ "none": "latest_year_not_positive", "fallback": fallback(f) })
        }
    }
}

/// A start a validation recorded, in the shape of [`start_json`] (E01-REQ-27).
pub(crate) fn recorded_json(start: &steadyinvest_contract::RecordedStart) -> Value {
    let point = steadyinvest_report::form::to_start_point(start);
    start_json(&Ok(point), Shown::As(DisplayField::PerShare))
}

fn projection(
    line: &Result<TrendLine, NoTrendLine>,
    start: &Result<StartPoint, NoStart>,
    judged: Option<Money>,
    horizon: Option<i32>,
    field: Shown,
) -> Value {
    projected(line, start, judged, horizon).map_or(Value::Null, |p| {
        json!({
            "from": {
                "year": p.start,
                "value": field.of(p.from),
                "basis": p.basis.as_str(),
                "period_end": p.period_end,
            },
            "to": { "year": p.horizon, "value": field.of(p.to) },
            "growth": shown(p.growth, DisplayField::Percent),
            "proposed": p.proposed,
        })
    })
}

/// The horizon of the projections: five years after the latest usable year.
pub(crate) fn horizon(view: &StudyView) -> Option<i32> {
    view.series
        .iter()
        .rev()
        .find(|y| matches!(y.usability, YearUsability::Usable))
        .and_then(|y| y.year.checked_add(FORECAST_HORIZON_YEARS as i32))
}

/// The semi-log chart of section 1 (E03-REQ-83, 84, 89): the yearly series of the frame of the
/// verdict, the horizon five years after the latest usable year, and both projections. The page
/// only places these figures; it calculates none.
fn chart(view: &StudyView) -> Value {
    let Some(out) = &view.outputs else {
        return Value::Null;
    };
    let series: Vec<Value> = view
        .series
        .iter()
        .map(|y| {
            json!({
                "year": y.year,
                "usable": matches!(y.usability, YearUsability::Usable),
                // E03-REQ-144 — sales in millions, as on the NAIC form: the chart only; the
                // facts, the grid and every calculation keep full units.
                "sales": millions(y.sales),
                "eps": opt(y.eps, field_of("eps")),
                "high_price": opt(y.high_price, field_of("high_price")),
                "low_price": opt(y.low_price, field_of("low_price")),
                // E03-REQ-139 — the figures of the year typed by hand: another point shape.
                "typed": typed_kinds(view, y.year),
            })
        })
        .collect();
    let horizon = horizon(view);
    let j = &view.judgment;
    let g = &out.growth;
    json!({
        "series": series,
        "horizon": horizon,
        "sales": projection(
            &g.sales_line,
            &g.sales_start,
            j.projected_sales_growth_pct,
            horizon,
            Shown::Millions,
        ),
        "eps": projection(
            &g.eps_line,
            &g.eps_start,
            j.projected_eps_growth_pct,
            horizon,
            Shown::As(field_of("eps")),
        ),
    })
}

/// A note as the page reads it (E03-REQ-106 to 111): its text as typed, plain text, and what
/// the reader may do with it.
pub fn note_json(view: &crate::NoteView) -> Value {
    let n = &view.note;
    json!({
        "id": n.id,
        "author": n.author,
        "at": n.at.to_string(),
        "text": n.text,
        "concern": n.concern,
        "corrects": n.corrects,
        "corrected_by": view.corrected_by,
        "withdrawal": n.withdrawal.as_ref().map(|w| json!({
            "by": w.by,
            "at": w.at.to_string(),
            // An administrator, for a closed account (E03-REQ-111).
            "for_closed_account": w.by_id != n.author_id,
        })),
        "can_correct": view.can_correct,
        "can_withdraw": view.can_withdraw,
    })
}

/// The notes of a study, oldest first.
pub fn notes_json(notes: &[crate::NoteView]) -> Value {
    json!(notes.iter().map(note_json).collect::<Vec<_>>())
}

/// The history of a study, newest first (E03-REQ-113): codes, the page writes the sentences.
pub fn history_json(items: &[crate::HistoryItem]) -> Value {
    use crate::HistoryItem;
    let items: Vec<Value> = items
        .iter()
        .map(|item| match item {
            HistoryItem::Revision(r) => json!({
                "type": "revision",
                "number": r.number,
                "kind": r.kind,
                "target": r.target,
                "undoes": r.undoes,
                "author": r.author,
                "at": r.at.to_string(),
                "proposed_by": r.proposed_by,
            }),
            HistoryItem::Note {
                id,
                author,
                at,
                concern,
                corrects,
            } => json!({
                "type": "note",
                "note": id,
                "author": author,
                "at": at.to_string(),
                "concern": concern,
                "corrects": corrects.is_some(),
            }),
            HistoryItem::Withdrawal {
                note,
                by,
                at,
                author,
            } => json!({
                "type": "withdrawal",
                "note": note,
                "by": by,
                "at": at.to_string(),
                "author": author,
            }),
            HistoryItem::Archive(a) => json!({
                "type": "archive",
                "id": a.id,
                "archived": a.archived,
                "by": a.by,
                "at": a.at.to_string(),
                "reason": a.reason,
                // A bringing back by this portfolio entry (E03-REQ-198).
                "entry": a.entry,
            }),
            // E01-REQ-38 — by the application, which the page names.
            HistoryItem::Rereading(r) => json!({
                "type": "rereading",
                "revision": r.number,
                "method_version": r.method_version.trim_start_matches("ssg-"),
                "range_moved": r.range_moved,
                // E01-REQ-42 — not read under that method, and why: `no_full_verdict`,
                // `unreadable`. Null when read.
                "skipped": r.skipped,
                "at": r.at.to_string(),
            }),
            HistoryItem::RereadingConfirmed {
                number,
                method_version,
                by,
                at,
            } => json!({
                "type": "rereading_confirmed",
                "revision": number,
                "method_version": method_version.trim_start_matches("ssg-"),
                "by": by,
                "at": at.to_string(),
            }),
        })
        .collect();
    json!(items)
}

fn cell_of<'a>(view: &'a StudyView, year: i32, figure: &str) -> Option<&'a CellView> {
    view.years
        .iter()
        .find(|y| y.year == year)?
        .cells
        .iter()
        .find(|(k, _)| *k == figure)?
        .1
        .as_ref()
}

/// The four figures of the chart that were typed by hand in a year (E03-REQ-139).
fn typed_kinds(view: &StudyView, year: i32) -> Vec<&'static str> {
    ["sales", "eps", "high_price", "low_price"]
        .into_iter()
        .filter(|kind| {
            cell_of(view, year, kind).is_some_and(|c| c.fact.provider == steadyinvest_store::TYPED)
        })
        .collect()
}

/// The figures that a check flags and that no member checked or set to review (E03-REQ-131).
pub(crate) fn pending_flags(view: &StudyView) -> impl Iterator<Item = &Flag> {
    view.flags
        .iter()
        .filter(|f| cell_of(view, f.year, f.figure).is_none_or(|c| c.tag.is_none()))
}

fn suspicious_json(view: &StudyView) -> Value {
    let pending: Vec<Value> = pending_flags(view)
        .map(|f| {
            let mut value = reason_json(f);
            value["figure"] = json!(f.figure);
            value["year"] = json!(f.year);
            value
        })
        .collect();
    json!(pending)
}

fn typed_json(view: &StudyView) -> Value {
    let typed: Vec<Value> = view
        .years
        .iter()
        .flat_map(|y| {
            y.cells.iter().filter_map(move |(kind, cell)| {
                let c = cell
                    .as_ref()
                    .filter(|c| c.fact.provider == steadyinvest_store::TYPED)?;
                Some(json!({
                    "figure": kind,
                    "year": y.year,
                    "author": c.fact.author,
                    "at": c.fact.first_seen_at.to_string(),
                    "outside": false,
                }))
            })
        })
        .collect();
    // A typed figure that the study holds outside its ten years is listed too, as not used:
    // nothing typed stays invisible (review pass 2 of story 3.10).
    let shown: std::collections::BTreeSet<(i32, &str)> = view
        .years
        .iter()
        .flat_map(|y| {
            y.cells
                .iter()
                .filter(|(_, c)| c.is_some())
                .map(move |(k, _)| (y.year, *k))
        })
        .collect();
    let mut outside: Vec<(i32, usize, Value)> = view
        .stored
        .facts
        .iter()
        .filter(|f| view.stored.used.contains(&f.id) && f.provider == steadyinvest_store::TYPED)
        .filter_map(|f| {
            let order = steadyinvest_store::YEARLY_KINDS
                .iter()
                .position(|k| *k == f.kind)?;
            let year = f.period.parse::<i32>().ok()?;
            let kind = steadyinvest_store::YEARLY_KINDS[order];
            (!shown.contains(&(year, kind))).then(|| {
                let item = json!({
                    "figure": kind,
                    "year": year,
                    "author": f.author,
                    "at": f.first_seen_at.to_string(),
                    "outside": true,
                });
                (year, order, item)
            })
        })
        .collect();
    outside.sort_by_key(|(year, order, _)| (*year, *order));
    let mut all: Vec<Value> = outside.into_iter().map(|(_, _, v)| v).collect();
    all.extend(typed);
    json!(all)
}

/// The archiving in force of a study, or `null` (E03-REQ-193, 194).
pub fn archiving_json(archived: Option<&steadyinvest_store::Archiving>) -> Value {
    archived.map_or(
        Value::Null,
        |a| json!({ "by": a.by, "at": a.at.to_string(), "reason": a.reason }),
    )
}

/// The whole study as the page reads it.
pub fn study_json(view: &StudyView) -> Value {
    let s = &view.stored;
    let years: Vec<Value> = view
        .years
        .iter()
        .map(|y| {
            let cells: serde_json::Map<String, Value> = y
                .cells
                .iter()
                .map(|(kind, cell)| {
                    let flag = view
                        .flags
                        .iter()
                        .find(|f| f.year == y.year && f.figure == *kind);
                    let value = cell
                        .as_ref()
                        .map_or(Value::Null, |c| cell_json(kind, c, flag));
                    (kind.to_string(), value)
                })
                .collect();
            json!({ "year": y.year, "cells": cells })
        })
        .collect();
    let price = view.price.as_ref().map(|p| {
        json!({
            "value": shown(p.value, DisplayField::Price),
            "currency": p.currency,
            "date": p.period,
            "source": source(p),
            "author": p.author,
            "at": p.first_seen_at.to_string(),
            "stale": view.price_stale,
        })
    });
    // E04-REQ-43 — the cause of the last update when it failed, beside the price date.
    let last_update = view
        .last_update
        .failed
        .as_ref()
        .map(|f| json!({ "cause": f.cause, "splits": f.splits }));
    let trailing = view.trailing_eps.as_ref().map(|t| {
        let (start, end) = t.period.split_once('/').unwrap_or(("", ""));
        json!({
            "value": shown(t.value, DisplayField::PerShare),
            "currency": t.currency,
            "start": start,
            "end": end,
        })
    });
    json!({
        "id": s.id,
        "symbol": s.symbol,
        "company_name": s.company_name,
        "exchange": s.exchange,
        "quote_currency": s.quote_currency,
        "statement_currency": s.statement_currency,
        "created_by": s.created_by,
        // E03-REQ-194 — archived: by whom, when, and why if they said.
        "archived": archiving_json(s.archived.as_ref()),
        // E03-REQ-213 — the reader may delete it: the page offers « Delete the study ».
        "may_delete": view.may_delete,
        "created_at": s.created_at.to_string(),
        "revision": {
            "number": s.revision.number,
            "author": s.revision.author,
            "at": s.revision.at.to_string(),
        },
        // The version that an entry names (E03-REQ-33).
        "version": s.revision.number,
        "editor": s.editor.as_ref().map(|e| json!({
            "name": e.name,
            "since": e.since.to_string(),
            "you": view.editing,
            // Only for its holder: a tab compares it with its own session (E03-REQ-60).
            "session": view.editing.then_some(e.session),
        })),
        "typed_currency": view.typed_currency,
        "judgment": judgment_json(view),
        // Draft, validated, or changed since its validation (E03-REQ-101).
        "state": view.state().code(),
        "validation": validation_json(view),
        // What blocks a validation now, each with its place (E03-REQ-91).
        "blockers": crate::validation::blockers(view)
            .iter()
            .map(crate::validation::Blocker::json)
            .collect::<Vec<_>>(),
        "open_splits": crate::splits::open_splits_json(&view.open_splits),
        "price": price,
        "last_update": last_update,
        "new_data": new_data_json(view),
        // E04-REQ-76, 80 — the review of new data: unfinished or not, the judgments that await
        // "Confirm" or "Change" and those done.
        "review": {
            "unfinished": view.review.unfinished(),
            "awaiting": view.review.awaiting,
            "done": view.review.done,
        },
        "unknown_zone": view.unknown_zone,
        "trailing_eps": trailing,
        "folded": view.folded,
        "years": years,
        // E03-REQ-131, 133 — the figures that a check flags and that no member checked or set to
        // review, in the order of the table: the check panel goes through them.
        "suspicious": suspicious_json(view),
        // E03-REQ-141 — the figures typed by hand in the window, in the order of the table.
        "typed": typed_json(view),
        // The first year that « Add a year » offers (review pass 2 of story 3.10); `null`: any.
        "first_year": crate::studies::first_typable_year(&view.stored, "sales"),
        "figures": figures(view),
        "chart": chart(view),
        "verdict": verdict_json(view),
        "notes": notes_json(&view.notes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use steadyinvest_contract::{FrozenCriterion, FrozenUpsideDownside, Timestamp};

    #[test]
    fn without_present_figures_the_band_names_the_zone_and_each_row_shows_a_dash() {
        let validated = FrozenVerdict {
            frozen_at: Timestamp("2026-12-18T12:00:00Z".to_string()),
            method_version: "ssg-1.3.0".to_string(),
            inputs_hash: "h".to_string(),
            quality_value_candidate: false,
            present_zone: None,
            ud_at_or_above_target: FrozenCriterion::Met,
            relative_value_below_ceiling: FrozenCriterion::Unmet,
            present_price_in_low_zone: FrozenCriterion::Unmet,
            appreciation_at_or_above_double: FrozenCriterion::Met,
            upside_downside: FrozenUpsideDownside::Unknown,
            relative_value_pct: None,
            projected_appreciation_pct: None,
            total_return_pct: None,
            appreciation_only_pct: None,
            zones: None,
            inputs: BTreeMap::new(),
            projection_start: None,
        };
        let (differences, rows) = compared(&validated, None);
        assert_eq!(differences, ["zone"]);
        assert!(!rows.is_empty());
        for row in &rows {
            assert_eq!(row["present"], Value::Null, "{row}");
            assert_eq!(row["differs"], true, "{row}");
        }
        let method = rows.iter().find(|r| r["key"] == "method").unwrap();
        assert_eq!(method["validated"], "ssg-1.3.0");
        // With the same figures, nothing differs.
        let (differences, rows) = compared(&validated, Some(&validated));
        assert!(differences.is_empty());
        assert!(rows.iter().all(|r| r["differs"] == false));
    }
}
