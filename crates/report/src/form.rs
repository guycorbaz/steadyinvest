//! The single `Study → core` construction path.
//!
//! This module owns the `contract` → `core` mapping and the ONE construction of a coherent engine
//! frame: `contract::Study` → [`RawFinancials`] → [`normalize`] → [`CanonicalFinancials`];
//! `contract::Judgment` → [`JudgmentInputs`]; `contract::MarketFacts`, given beside the study →
//! [`MarketObservations`]; [`InputGates`] from each usable year's `review ×
//! freshness` plus the judgment inputs and the price; then
//! [`StudySnapshot::new`] **once** — so the outputs and the verdict are born in one coherent frame (the Story-2.6/2.7 invariant).
//!
//! It lives in `report` (not `core`, which deliberately does NOT depend on `contract`) so that every
//! consumer shares a SINGLE `build_frame`: the PDF's computed figures cannot drift from the pages'.
//!
//! Recorded interpretations:
//! - **`judgment_to_gate_state`**: a present judgment value is `ValidatedFresh` (the user's own typed
//!   number, not provider data awaiting sign-off); `None` → `Missing`. The high EPS counts as given
//!   when it is typed or when the EPS growth is judged (web story 3.5).
//!   Exception (2026-10-01): the current price goes through **`price_to_gate_state`** — a fetched
//!   price flagged stale by a failed refresh is `Stale` (FR12 / FR23, method spec §5).
//! - **`to_observations`**: only the facts in the study's native currency enter; v1 carries no
//!   quarterly data.
//! - **splits**: v1 manual entry records no split events → `splits: vec![]`.

use std::collections::BTreeMap;

use rust_decimal::Decimal;
use steadyinvest_contract::{
    Cell, ForecastLowOption as CForecastLowOption, FrozenCriterion, FrozenUpsideDownside,
    FrozenVerdict, FrozenZone, FrozenZoneBounds, Judgment, MarketFacts, Money, PriceFact, Study,
    Timestamp,
};
use steadyinvest_core::method::LOAD_BEARING_JUDGMENT_INPUTS;
use steadyinvest_core::normalize::{
    self, CanonicalFinancials, CanonicalYear, Finding, NormalizeError, RawAmount, RawFinancials,
    RawYear, YearUsability,
};
use steadyinvest_core::ssg::{
    ForecastLowOption, JudgmentInputs, MarketObservations, ProjectionStart, StartFallback,
    StartPoint, TtmForStart,
};
use steadyinvest_core::verdict::{GateState, InputGates, StudySnapshot, YearGates};

// ── contract → core mapping (pure, unit-tested, no I/O) ──

/// One `Cell.value` → an optional [`RawAmount`] in the study's native currency. An absent cell value
/// stays `None` — never coerced to `0` (the project's most-repeated rail).
fn raw_amount(cell: &Cell, currency: &str) -> Option<RawAmount> {
    cell.value.map(|m| RawAmount {
        value: m.as_decimal(),
        currency: currency.to_string(),
    })
}

/// `contract::Study` → [`RawFinancials`]: one [`RawYear`] per study year. The four load-bearing
/// cells (`sales/eps/high_price/low_price`) and the three optional cells (`dividend_per_share/
/// pre_tax_profit/book_value_per_share`) map by name; the period/fiscal/`net_profit`/`tax_rate`
/// inputs the manual contract does not carry stay `None` (v1: PTP is taken directly from its cell,
/// never grossed up). `splits: vec![]` — v1 manual entry records no split events.
pub fn to_raw_financials(study: &Study) -> RawFinancials {
    let currency = study.native_currency.as_str();
    let years = study
        .years
        .iter()
        .map(|y| RawYear {
            sales: raw_amount(&y.sales, currency),
            eps: raw_amount(&y.eps, currency),
            high_price: raw_amount(&y.high_price, currency),
            low_price: raw_amount(&y.low_price, currency),
            dividend_per_share: y
                .dividend_per_share
                .as_ref()
                .and_then(|c| raw_amount(c, currency)),
            pre_tax_profit: y
                .pre_tax_profit
                .as_ref()
                .and_then(|c| raw_amount(c, currency)),
            book_value_per_share: y
                .book_value_per_share
                .as_ref()
                .and_then(|c| raw_amount(c, currency)),
            ..RawYear::empty(y.year)
        })
        .collect();
    RawFinancials {
        native_currency: study.native_currency.clone(),
        years,
        splits: Vec::new(),
    }
}

/// `Option<Money>` → `Option<Decimal>` (the judgment-input rail). `None` stays `None`. Public so the
/// `app` formatting layer (which still presents judgment values) can reuse the same coercion.
pub fn money_dec(value: Option<Money>) -> Option<Decimal> {
    value.map(Money::as_decimal)
}

/// `contract::ForecastLowOption` → [`ForecastLowOption`] **by name** (a `match`, never an `as`-cast,
/// so a future variant cannot silently mis-map — recorded glue).
pub fn to_forecast_low_option(option: CForecastLowOption) -> ForecastLowOption {
    match option {
        CForecastLowOption::AvgLowPeTimesEps => ForecastLowOption::AvgLowPeTimesEps,
        CForecastLowOption::AvgLowPriceLast5y => ForecastLowOption::AvgLowPriceLast5y,
        CForecastLowOption::RecentSevereLow => ForecastLowOption::RecentSevereLow,
        CForecastLowOption::DividendSupported => ForecastLowOption::DividendSupported,
    }
}

/// The contract's starting point → the engine's, by name.
pub fn to_projection_start(start: steadyinvest_contract::ProjectionStart) -> ProjectionStart {
    use steadyinvest_contract::ProjectionStart as C;
    match start {
        C::TrailingTwelveMonths => ProjectionStart::TrailingTwelveMonths,
        C::LatestFiscalYear => ProjectionStart::LatestFiscalYear,
        C::TrendLine => ProjectionStart::TrendLine,
    }
}

/// The engine's starting point → the contract's, by name.
pub fn from_projection_start(start: ProjectionStart) -> steadyinvest_contract::ProjectionStart {
    use steadyinvest_contract::ProjectionStart as C;
    match start {
        ProjectionStart::TrailingTwelveMonths => C::TrailingTwelveMonths,
        ProjectionStart::LatestFiscalYear => C::LatestFiscalYear,
        ProjectionStart::TrendLine => C::TrendLine,
    }
}

/// The engine's fallback → the contract's.
pub fn from_fallback(f: &StartFallback) -> steadyinvest_contract::StartFallback {
    use steadyinvest_contract::StartFallback as C;
    match f {
        StartFallback::NoTtm => C::NoTtm,
        StartFallback::TtmNotPositive => C::TtmNotPositive,
        StartFallback::TtmOtherCurrency { ttm, statements } => C::TtmOtherCurrency {
            ttm: ttm.clone(),
            statements: statements.clone(),
        },
        StartFallback::TtmOlderThanLatestYear { period_end } => C::TtmOlderThanLatestYear {
            period_end: period_end.clone(),
        },
        StartFallback::TtmSalesNotSameEnd => C::TtmSalesNotSameEnd,
        StartFallback::TtmSalesNotCollected => C::TtmSalesNotCollected,
    }
}

fn to_fallback(f: &steadyinvest_contract::StartFallback) -> StartFallback {
    use steadyinvest_contract::StartFallback as C;
    match f {
        C::NoTtm => StartFallback::NoTtm,
        C::TtmNotPositive => StartFallback::TtmNotPositive,
        C::TtmOtherCurrency { ttm, statements } => StartFallback::TtmOtherCurrency {
            ttm: ttm.clone(),
            statements: statements.clone(),
        },
        C::TtmOlderThanLatestYear { period_end } => StartFallback::TtmOlderThanLatestYear {
            period_end: period_end.clone(),
        },
        C::TtmSalesNotSameEnd => StartFallback::TtmSalesNotSameEnd,
        C::TtmSalesNotCollected => StartFallback::TtmSalesNotCollected,
    }
}

/// The engine's start → the shape a validation records (E01-REQ-27).
pub fn recorded_start(start: &StartPoint) -> steadyinvest_contract::RecordedStart {
    steadyinvest_contract::RecordedStart {
        basis: from_projection_start(start.basis),
        value: Money::from(start.value),
        year: start.year,
        period_end: start.period_end.clone(),
        fallback: start.fallback.as_ref().map(from_fallback),
        left_out: start.left_out.clone(),
    }
}

/// A recorded start → the engine's.
pub fn to_start_point(start: &steadyinvest_contract::RecordedStart) -> StartPoint {
    StartPoint {
        basis: to_projection_start(start.basis),
        value: start.value.as_decimal(),
        year: start.year,
        period_end: start.period_end.clone(),
        fallback: start.fallback.as_ref().map(to_fallback),
        left_out: start.left_out.clone(),
    }
}

/// `contract::Judgment` → [`JudgmentInputs`]: each `Option<Money>` → `Option<Decimal>`; the option
/// enum glued by name.
pub fn to_judgment_inputs(judgment: &Judgment) -> JudgmentInputs {
    JudgmentInputs {
        estimated_high_eps: money_dec(judgment.estimated_high_eps),
        estimated_low_eps: money_dec(judgment.estimated_low_eps),
        projected_sales_growth_pct: money_dec(judgment.projected_sales_growth_pct),
        projected_eps_growth_pct: money_dec(judgment.projected_eps_growth_pct),
        judged_avg_high_pe: money_dec(judgment.judged_avg_high_pe),
        judged_avg_low_pe: money_dec(judgment.judged_avg_low_pe),
        forecast_low_option: to_forecast_low_option(judgment.forecast_low_option),
        recent_severe_low: money_dec(judgment.recent_severe_low),
        present_full_year_dividend: money_dec(judgment.present_full_year_dividend),
        excluded_years: judgment.excluded_years.clone(),
        projection_start: to_projection_start(judgment.projection_start),
    }
}

/// The price the engine may use: the fact quoted in the study's native currency. Every price of the
/// study is in that currency, so a price in another one is unknown — never mixed, never converted
/// here.
pub fn usable_price<'a>(study: &Study, facts: &'a MarketFacts) -> Option<&'a PriceFact> {
    facts
        .price
        .as_ref()
        .filter(|p| p.currency == study.native_currency)
}

/// The market facts → [`MarketObservations`], in the study's native currency only: a price in
/// another currency is unknown ([`usable_price`]), and so is a trailing EPS in another currency than
/// the price — a Swiss quote over dollar accounts gives no current P/E nor relative value. An
/// absent fact stays unknown too. The quarterly fields (the quarter-over-quarter §3 trend) are not
/// fetched yet.
pub fn to_observations(study: &Study, facts: &MarketFacts) -> MarketObservations {
    MarketObservations {
        current_price: usable_price(study, facts).map(|p| p.value.as_decimal()),
        ttm_eps: facts
            .trailing_eps
            .as_ref()
            .filter(|t| t.currency == study.native_currency)
            .map(|t| t.value.as_decimal()),
        ttm_start: ttm_for_start(study, facts),
        ttm_sales_start: ttm_sales_for_start(study, facts),
        recorded_start: study.recorded_start.as_ref().map(to_start_point),
        ..MarketObservations::empty()
    }
}

/// The trailing twelve months as the start of the projections (E01-REQ-22, 24): in the currency
/// of the statements (the EPS line's), and not ending before the latest fiscal year — compared by
/// month when the month that ends the fiscal year is known, by year otherwise, so that a doubt
/// never discards them.
pub fn ttm_for_start(study: &Study, facts: &MarketFacts) -> TtmForStart {
    let Some(t) = facts.trailing_eps.as_ref() else {
        return TtmForStart::Absent;
    };
    checked_ttm(
        study,
        Some(&t.currency),
        t.value.as_decimal(),
        &t.period_end,
    )
}

/// The trailing twelve months of sales as the start of the sales projection (E01-REQ-30 to 32,
/// from `ssg-1.8.0`): the fact written with the trailing EPS, used only when it ends with the
/// trailing EPS in use — both projections never start from twelve months that silently differ —,
/// then checked as the trailing EPS is. No trailing sales at all is told apart from trailing sales
/// of other months: the first are not collected yet (a fetch before `ssg-1.8.0`).
pub fn ttm_sales_for_start(study: &Study, facts: &MarketFacts) -> TtmForStart {
    let Some(eps) = facts.trailing_eps.as_ref() else {
        return TtmForStart::Absent;
    };
    match &study.trailing_sales {
        Some(sales) if sales.period_end == eps.period_end => checked_ttm(
            study,
            Some(&sales.currency),
            sales.value.as_decimal(),
            &sales.period_end,
        ),
        Some(_) => TtmForStart::NotSameEnd,
        None => TtmForStart::NotCollected,
    }
}

/// A trailing twelve months, EPS or sales, against the statements' currency (`None`: the
/// periods' currency is unknown, so it is not called another) and the latest fiscal year
/// (E01-REQ-24, 32).
fn checked_ttm(
    study: &Study,
    currency: Option<&String>,
    value: Decimal,
    period_end: &str,
) -> TtmForStart {
    let statements = study
        .statement_currency
        .as_deref()
        .unwrap_or(&study.native_currency);
    if let Some(currency) = currency.filter(|c| c.as_str() != statements) {
        return TtmForStart::OtherCurrency {
            ttm: currency.clone(),
            statements: statements.to_string(),
        };
    }
    // The latest usable year, as the engine counts it: the four load-bearing figures present.
    let latest = study
        .years
        .iter()
        .filter(|y| {
            [&y.sales, &y.eps, &y.high_price, &y.low_price]
                .iter()
                .all(|c| c.value.is_some())
        })
        .map(|y| y.year)
        .max();
    if let Some(year) = latest {
        let older = match study.fiscal_year_end_month {
            Some(month) => period_end
                .get(..7)
                .is_some_and(|m| m < format!("{year:04}-{month:02}").as_str()),
            None => period_end
                .get(..4)
                .and_then(|y| y.parse::<i32>().ok())
                .is_some_and(|y| y < year),
        };
        if older {
            return TtmForStart::OlderThanLatestYear {
                period_end: period_end.to_string(),
            };
        }
    }
    TtmForStart::Usable {
        value,
        period_end: Some(period_end.to_string()),
    }
}

/// One data `Cell` → [`GateState`]: `None` (absent cell) → `Missing`; `(Validated, Current)` →
/// `ValidatedFresh`; `(Validated, Stale)` → `Stale`; anything else (present but `review ≠ ✓`) →
/// `NotValidated`.
pub fn cell_to_gate_state(cell: Option<&Cell>) -> GateState {
    use steadyinvest_contract::{Freshness, Review};
    match cell {
        None => GateState::Missing,
        Some(c) => match (c.review, c.freshness) {
            (Review::Validated, Freshness::Current) => GateState::ValidatedFresh,
            (Review::Validated, Freshness::Stale) => GateState::Stale,
            _ => GateState::NotValidated,
        },
    }
}

/// A judgment input value → [`GateState`] (recorded interpretation): `None` → `Missing`; `Some` →
/// `ValidatedFresh` (a deliberately-typed personal judgment is validated-fresh by the act of entry —
/// it is the user's own number, not provider data awaiting sign-off).
pub fn judgment_to_gate_state(value: Option<Money>) -> GateState {
    match value {
        None => GateState::Missing,
        Some(_) => GateState::ValidatedFresh,
    }
}

/// The current price → [`GateState`] (Guy's on-screen test 2026-10-01, FR12 / FR23): no price the
/// engine can use ([`usable_price`]) → `Missing`; a price whose origin is stale — flagged by a
/// failed refresh, or older than 7 calendar days on this read (E04-REQ-50, marked by the
/// caller's read) — → `Stale` (the verdict degrades, as for a stale provider cell); a price whose
/// date cannot be read has an unknown date → `Stale` too (owner decision C, Guy 2026-10-03 — its
/// open gate is named « date inconnue », apart from « périmé »:
/// [`crate::price_age::price_date_known`]); otherwise `ValidatedFresh` — a fetched price is
/// the owner's own gesture (he asked for the fetch), a typed one his own number.
pub fn price_to_gate_state(price: Option<&PriceFact>) -> GateState {
    match price.map(|p| &p.origin) {
        None => GateState::Missing,
        Some(o) if o.is_stale() || !crate::price_age::price_date_known(o) => GateState::Stale,
        Some(_) => GateState::ValidatedFresh,
    }
}

/// Build [`InputGates`]: one [`YearGates`] per **usable** year (filter `canonical.years` on
/// [`YearUsability::Usable`], read the matching study year's four load-bearing cells), plus the five
/// load-bearing judgment gates — exactly the pinned catalogs, in catalog order.
pub fn to_input_gates(
    study: &Study,
    facts: &MarketFacts,
    canonical: &CanonicalFinancials,
) -> InputGates {
    let year_gates = canonical
        .years
        .iter()
        .filter(|cy| cy.usability == YearUsability::Usable)
        .filter_map(|cy| {
            let year = study.years.iter().find(|y| y.year == cy.year)?;
            // LOAD_BEARING_YEAR_FIELDS order: sales, eps, high_price, low_price.
            let states = [
                cell_to_gate_state(Some(&year.sales)),
                cell_to_gate_state(Some(&year.eps)),
                cell_to_gate_state(Some(&year.high_price)),
                cell_to_gate_state(Some(&year.low_price)),
            ];
            Some(YearGates::new(cy.year, states))
        })
        .collect();
    let j = &study.judgment;
    // LOAD_BEARING_JUDGMENT_INPUTS order: estimated_high_eps, estimated_low_eps, judged_avg_high_pe,
    // judged_avg_low_pe, current_price.
    // A judged EPS growth gives the high estimate as much as a typed one does: the engine grows
    // the line at that rate (`EstimateSource::JudgedGrowth`). `StudySnapshot::new` closes the
    // gate again when the engine's own proposal is used; `build_frame` closes it when no high
    // estimate comes out (a judged growth without a line).
    let judgment_gates = [
        judgment_to_gate_state(j.estimated_high_eps.or(j.projected_eps_growth_pct)),
        judgment_to_gate_state(j.estimated_low_eps),
        judgment_to_gate_state(j.judged_avg_high_pe),
        judgment_to_gate_state(j.judged_avg_low_pe),
        price_to_gate_state(usable_price(study, facts)),
    ];
    InputGates::new(year_gates, judgment_gates)
}

/// One coherent engine frame (Story 2.7): the immutable [`StudySnapshot`] **and** the input-shape
/// plausibility findings that `normalize` raised for the SAME mapped inputs. [`StudySnapshot::new`]
/// consumes `&CanonicalFinancials` without re-exposing its `.findings`, so they are cloned off the
/// canonical BEFORE the move — the verdict and the cell warnings then descend from one normalize, no
/// drift (the coherence invariant Story 2.6 established for outputs/verdict, extended to findings).
pub struct StudyFrame {
    pub snapshot: StudySnapshot,
    /// The input-shape findings (`split_series_break` / `currency_mismatch` /
    /// `fiscal_period_misalignment`) on `CanonicalFinancials`; the calc-time findings live on
    /// `snapshot.outputs().findings`.
    pub plausibility: Vec<Finding>,
    /// The canonical per-year series (sorted ascending), cloned off the canonical BEFORE the
    /// `StudySnapshot::new` move — the §1 growth chart (Story 2.8) plots these (`sales` / `eps` /
    /// `high_price`), and they descend from the SAME single `normalize` as the verdict and the
    /// warnings (no second pass, no frame drift).
    pub series: Vec<CanonicalYear>,
}

/// The single construction path: `Study` and its market facts → raw → `normalize` →
/// `StudySnapshot::new` once, returning
/// the snapshot together with the input-shape findings (Story 2.7). A [`NormalizeError`] surfaces to
/// the caller (a neutral notice) — never `unwrap`/`.ok()`. **Normalizes exactly once** (no second
/// pass that could drift from the frame that produced the verdict).
pub fn build_frame(study: &Study, facts: &MarketFacts) -> Result<StudyFrame, NormalizeError> {
    let raw = to_raw_financials(study);
    let canonical = normalize::normalize(raw)?;
    let judgment = to_judgment_inputs(&study.judgment);
    let observations = to_observations(study, facts);
    let gates = to_input_gates(study, facts, &canonical);
    // Clone the input-shape findings AND the per-year series off the canonical before the `new(...)`
    // move consumes it — both descend from this one `normalize`, so the chart, the warnings and the
    // verdict share a single coherent frame (no second normalize, the Story-2.7 invariant).
    let plausibility = canonical.findings.clone();
    let series = canonical.years.clone();
    let mut snapshot = StudySnapshot::new(&canonical, &judgment, &observations, gates.clone());
    // A judged growth opened the gate of the high estimate, but without a line the engine derives
    // none: the input is missing, and the verdict is never full (nor frozen). Same inputs, same
    // digest; only the gate changes.
    if snapshot.outputs().growth.estimated_high_eps.is_none()
        && snapshot.gates().judgment_gate("estimated_high_eps") == Some(GateState::ValidatedFresh)
    {
        let mut judgments = *gates.judgment_gates();
        for (name, gate) in LOAD_BEARING_JUDGMENT_INPUTS.iter().zip(&mut judgments) {
            if *name == "estimated_high_eps" {
                *gate = GateState::Missing;
            }
        }
        let gates = InputGates::new(gates.year_gates().to_vec(), judgments);
        snapshot = StudySnapshot::new(&canonical, &judgment, &observations, gates);
    }
    Ok(StudyFrame {
        snapshot,
        plausibility,
        series,
    })
}

/// The snapshot-only view of [`build_frame`] — the Story-2.6 call shape, preserved for the callers
/// that need only the snapshot. Normalizes once.
pub fn build_snapshot(study: &Study, facts: &MarketFacts) -> Result<StudySnapshot, NormalizeError> {
    build_frame(study, facts).map(|frame| frame.snapshot)
}

/// Why a verdict cannot be frozen (Story 8.8): it is not full, or the study does not normalize.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotFrozen {
    /// The verdict is provisional or withheld — nothing to freeze.
    NotFull,
    Normalize(NormalizeError),
}

/// Whether a verdict rests on inputs that are all checked (✓), given by a member and fresh, and
/// what else it rests on (E03-REQ-82): `(full, reasons)`, each reason once, in this order —
/// `missing`, `to_review`, `proposed`, `stale`, `low_confidence`. From the engine's own gates; one
/// rule for the screen and the PDF.
pub fn integrity(verdict: &steadyinvest_core::verdict::Verdict) -> (bool, Vec<&'static str>) {
    let open = verdict.open_gates();
    let has = |state: GateState| open.iter().any(|g| g.state == state);
    let reasons = [
        (has(GateState::Missing), "missing"),
        (has(GateState::NotValidated), "to_review"),
        (has(GateState::Proposed), "proposed"),
        (has(GateState::Stale), "stale"),
        (verdict.low_confidence(), "low_confidence"),
    ]
    .into_iter()
    .filter_map(|(raised, reason)| raised.then_some(reason))
    .collect();
    (
        matches!(verdict, steadyinvest_core::verdict::Verdict::Full(_)),
        reasons,
    )
}

/// Freeze the study's verdict (Story 8.8, FR68, A13) — ONLY a [`Verdict::Full`] of ONE coherent
/// frame, with that frame's outputs and the inputs its digest covers. Nothing is recomputed later:
/// the result is stored as is.
///
/// [`Verdict::Full`]: steadyinvest_core::verdict::Verdict::Full
pub fn freeze(
    study: &Study,
    facts: &MarketFacts,
    now: &Timestamp,
) -> Result<FrozenVerdict, NotFrozen> {
    let frame = build_frame(study, facts).map_err(NotFrozen::Normalize)?;
    if !matches!(
        frame.snapshot.verdict(),
        steadyinvest_core::verdict::Verdict::Full(_)
    ) {
        return Err(NotFrozen::NotFull);
    }
    Ok(verdict_record(study, facts, &frame, now))
}

/// The verdict of one frame in the frozen shape (Story 8.8) — what [`freeze`] stores for a Full
/// verdict, and the CURRENT side of the frozen-vs-current comparison (any verdict state: facts are
/// carried by every state). Never persisted for a current verdict.
pub fn verdict_record(
    study: &Study,
    facts: &MarketFacts,
    frame: &StudyFrame,
    now: &Timestamp,
) -> FrozenVerdict {
    use steadyinvest_core::ssg::{CriterionFact, UpsideDownside, Zone};
    let verdict = frame.snapshot.verdict();
    let criteria = verdict.facts();
    let out = frame.snapshot.outputs();
    let rr = &out.risk_reward;
    let money = |d: Decimal| Money::from(d);
    let criterion = |c: CriterionFact| match c {
        CriterionFact::Met => FrozenCriterion::Met,
        CriterionFact::Unmet => FrozenCriterion::Unmet,
        CriterionFact::UnmetByInsufficiency => FrozenCriterion::UnmetByInsufficiency,
        CriterionFact::WithheldOutsideRange => FrozenCriterion::WithheldOutsideRange,
    };
    FrozenVerdict {
        frozen_at: now.clone(),
        method_version: verdict.method_version().to_string(),
        inputs_hash: verdict.inputs_hash().to_string(),
        quality_value_candidate: criteria.quality_value_candidate,
        present_zone: criteria.present_price_zone.map(|z| match z {
            Zone::Buy => FrozenZone::Low,
            Zone::Neutral => FrozenZone::Middle,
            Zone::Sell => FrozenZone::High,
        }),
        ud_at_or_above_target: criterion(criteria.ud_at_or_above_target),
        relative_value_below_ceiling: criterion(criteria.relative_value_below_ceiling),
        present_price_in_low_zone: criterion(criteria.present_price_in_buy_zone),
        appreciation_at_or_above_double: criterion(criteria.appreciation_at_or_above_double),
        upside_downside: match rr.upside_downside {
            UpsideDownside::Ratio(r) => FrozenUpsideDownside::Ratio(money(r)),
            UpsideDownside::Undefined => FrozenUpsideDownside::Undefined,
            UpsideDownside::Unknown => FrozenUpsideDownside::Unknown,
        },
        relative_value_pct: out.valuation.relative_value_pct.map(money),
        projected_appreciation_pct: out.returns.projected_appreciation_pct.map(money),
        total_return_pct: out.returns.projected_total_annualized_return_pct.map(money),
        appreciation_only_pct: out.returns.appreciation_only_potential().map(money),
        zones: rr.zones.as_ref().map(|z| FrozenZoneBounds {
            forecast_low: money(z.forecast_low),
            low_zone_top: money(z.buy_top),
            middle_zone_top: money(z.neutral_top),
            forecast_high: money(z.forecast_high),
        }),
        inputs: frozen_inputs(study, facts, &frame.series),
        // E01-REQ-27 — the start of a derived high EPS; a typed one starts from nothing.
        projection_start: study
            .judgment
            .estimated_high_eps
            .is_none()
            .then(|| out.growth.eps_start.as_ref().ok().map(recorded_start))
            .flatten(),
    }
}

/// The inputs a verdict's digest covers, keyed for the comparison's « Entrées » row (Story 8.8):
/// `y{year}.{field}` for every canonical year, `j.{field}` for every judgment input, `q.{field}`
/// for the market observations (the price used, the trailing EPS…) — the canonical decimal
/// (normalized) or « absent ». The same values `core::verdict::digest` hashes, so a hash difference always names its inputs.
pub fn frozen_inputs(
    study: &Study,
    facts: &MarketFacts,
    series: &[CanonicalYear],
) -> BTreeMap<String, String> {
    let enc = |v: Option<Decimal>| match v {
        Some(d) => d.normalize().to_string(),
        None => ABSENT.to_string(),
    };
    let mut map = BTreeMap::new();
    for y in series {
        for (field, v) in [
            ("sales", y.sales),
            ("eps", y.eps),
            ("high_price", y.high_price),
            ("low_price", y.low_price),
            ("dividend_per_share", y.dividend_per_share),
            ("pre_tax_profit", y.pre_tax_profit),
            ("book_value_per_share", y.book_value_per_share),
        ] {
            map.insert(format!("y{}.{field}", y.year), enc(v));
        }
    }
    let j = to_judgment_inputs(&study.judgment);
    for (field, v) in [
        ("estimated_high_eps", j.estimated_high_eps),
        ("estimated_low_eps", j.estimated_low_eps),
        ("projected_sales_growth_pct", j.projected_sales_growth_pct),
        ("projected_eps_growth_pct", j.projected_eps_growth_pct),
        ("judged_avg_high_pe", j.judged_avg_high_pe),
        ("judged_avg_low_pe", j.judged_avg_low_pe),
        ("recent_severe_low", j.recent_severe_low),
        ("present_full_year_dividend", j.present_full_year_dividend),
    ] {
        map.insert(format!("j.{field}"), enc(v));
    }
    map.insert(
        "j.forecast_low_option".to_string(),
        steadyinvest_contract::option_name(study.judgment.forecast_low_option).to_string(),
    );
    map.insert(
        "j.projection_start".to_string(),
        j.projection_start.as_str().to_string(),
    );
    let excluded: std::collections::BTreeSet<i32> = j.excluded_years.iter().copied().collect();
    map.insert(
        "j.excluded_years".to_string(),
        if excluded.is_empty() {
            ABSENT.to_string()
        } else {
            let years: Vec<String> = excluded.iter().map(i32::to_string).collect();
            years.join(",")
        },
    );
    let q = to_observations(study, facts);
    for (field, v) in [
        ("current_price", q.current_price),
        ("ttm_eps", q.ttm_eps),
        ("latest_quarter_sales", q.latest_quarter_sales),
        ("latest_quarter_eps", q.latest_quarter_eps),
        ("year_ago_quarter_sales", q.year_ago_quarter_sales),
        ("year_ago_quarter_eps", q.year_ago_quarter_eps),
    ] {
        map.insert(format!("q.{field}"), enc(v));
    }
    map
}

/// The value [`frozen_inputs`] writes for an absent input (the digest's sentinel).
pub const ABSENT: &str = "absent";

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use steadyinvest_contract::{
        Cell, Coverage, Freshness, Money, PriceOrigin, Provenance, Review, Source, Timestamp,
        TrailingEpsFact, YearData,
    };
    use steadyinvest_core::verdict::Verdict;
    use uuid::Uuid;

    fn money_of(s: &str) -> Money {
        Money::from(rust_decimal::Decimal::from_str_exact(s).unwrap())
    }

    fn cell(value: &str) -> Cell {
        Cell {
            value: Some(money_of(value)),
            source: Source::Manual,
            freshness: Freshness::Current,
            review: Review::Validated,
            coverage: Coverage::Present,
            provenance: Provenance {
                ai_origin: None,
                source: Source::Manual,
                logical_version: 1,
                timestamp: Timestamp("2026-03-09T00:00:00Z".to_string()),
                hash_of_dependencies: "manual".to_string(),
            },
            pending: None,
        }
    }

    pub(crate) fn full_study() -> Study {
        let judgment = Judgment {
            ai_placed: Default::default(),
            excluded_years: Vec::new(),
            estimated_high_eps: Some(money_of("9")),
            estimated_low_eps: Some(money_of("4")),
            projected_sales_growth_pct: None,
            projected_eps_growth_pct: None,
            judged_avg_high_pe: Some(money_of("18")),
            judged_avg_low_pe: Some(money_of("10")),
            forecast_low_option: CForecastLowOption::AvgLowPeTimesEps,
            recent_severe_low: None,
            present_full_year_dividend: Some(money_of("2")),
            projection_start: Default::default(),
        };
        let mut s = Study::new(
            Uuid::from_u128(0x5_6),
            Uuid::from_u128(0x1),
            "NESN",
            "CHF",
            judgment,
            Timestamp("2026-03-09T09:30:00Z".to_string()),
        );
        s.years = (2021..=2025)
            .map(|y| YearData {
                year: y,
                sales: cell("1000"),
                eps: cell("5"),
                high_price: cell("100"),
                low_price: cell("50"),
                dividend_per_share: Some(cell("2")),
                pre_tax_profit: Some(cell("200")),
                book_value_per_share: Some(cell("40")),
            })
            .collect();
        s
    }

    /// The facts of [`full_study`]: a price of 80 CHF typed on 9 March 2026, no trailing EPS.
    pub(crate) fn full_facts() -> MarketFacts {
        MarketFacts {
            price: Some(price_fact("80", "CHF")),
            trailing_eps: None,
        }
    }

    pub(crate) fn price_fact(value: &str, currency: &str) -> PriceFact {
        PriceFact {
            value: money_of(value),
            currency: currency.to_string(),
            provider: None,
            origin: PriceOrigin {
                source: Source::Manual,
                at: Timestamp("2026-03-09T09:30:00Z".to_string()),
                session_date: None,
                freshness: Freshness::Current,
                aged: false,
            },
        }
    }

    pub(crate) fn trailing_eps(value: &str, currency: &str) -> TrailingEpsFact {
        TrailingEpsFact {
            value: money_of(value),
            currency: currency.to_string(),
            provider: "eodhd".to_string(),
            period_start: "2025-01-01".to_string(),
            period_end: "2025-12-31".to_string(),
            at: Timestamp("2026-03-09T09:30:00Z".to_string()),
        }
    }

    fn ttm_ending(end: &str) -> MarketFacts {
        let mut t = trailing_eps("6", "CHF");
        t.period_end = end.to_string();
        MarketFacts {
            trailing_eps: Some(t),
            ..full_facts()
        }
    }

    /// E01-REQ-24 — the trailing twelve months start the projection unless they end before the
    /// latest fiscal year (2025 here): by month when the closing month is known, by year otherwise.
    #[test]
    fn the_trailing_twelve_months_serve_unless_older_than_the_latest_year() {
        use steadyinvest_core::ssg::TtmForStart;
        let usable = |t: TtmForStart| matches!(t, TtmForStart::Usable { .. });
        let older = |t: TtmForStart| matches!(t, TtmForStart::OlderThanLatestYear { .. });
        let mut study = full_study();
        // Closing in December: a period to December 2025 ends with the year, one to September
        // 2025 before it.
        study.fiscal_year_end_month = Some(12);
        assert!(usable(ttm_for_start(&study, &ttm_ending("2025-12-31"))));
        assert!(usable(ttm_for_start(&study, &ttm_ending("2026-03-31"))));
        assert!(older(ttm_for_start(&study, &ttm_ending("2025-09-30"))));
        // Closing in January (fiscal 2025 ends in January 2025): January 2025 is the same month.
        study.fiscal_year_end_month = Some(1);
        assert!(usable(ttm_for_start(&study, &ttm_ending("2025-01-31"))));
        assert!(older(ttm_for_start(&study, &ttm_ending("2024-10-31"))));
        // Month unknown: by year, so a doubt never discards them.
        study.fiscal_year_end_month = None;
        assert!(usable(ttm_for_start(&study, &ttm_ending("2025-03-31"))));
        assert!(older(ttm_for_start(&study, &ttm_ending("2024-12-31"))));
        // Another currency than the statements, and none at all.
        let mut usd = ttm_ending("2025-12-31");
        usd.trailing_eps.as_mut().unwrap().currency = "USD".to_string();
        assert!(matches!(
            ttm_for_start(&study, &usd),
            TtmForStart::OtherCurrency { .. }
        ));
        assert_eq!(ttm_for_start(&study, &full_facts()), TtmForStart::Absent);
    }

    /// E01-REQ-31, 32 (ssg-1.8.0) — the trailing sales serve only when they end with the trailing
    /// EPS in use, then on the rules of the trailing EPS (2025 closing in December here).
    #[test]
    fn the_trailing_sales_serve_only_with_the_trailing_eps_of_their_months() {
        use steadyinvest_contract::TrailingSales;
        use steadyinvest_core::ssg::TtmForStart;
        let mut study = full_study();
        study.fiscal_year_end_month = Some(12);
        let sales = |currency: &str, end: &str| TrailingSales {
            value: money_of("1740"),
            currency: currency.to_string(),
            period_start: "2025-10-01".to_string(),
            period_end: end.to_string(),
        };
        let start = |trailing: Option<TrailingSales>, eps_end: &str| {
            let mut s = study.clone();
            s.trailing_sales = trailing;
            ttm_sales_for_start(&s, &ttm_ending(eps_end))
        };
        assert_eq!(
            start(Some(sales("CHF", "2026-09-30")), "2026-09-30"),
            TtmForStart::Usable {
                value: money_of("1740").as_decimal(),
                period_end: Some("2026-09-30".to_string()),
            }
        );
        // The earnings end elsewhere (ABB: a share count to check kept them on 30.06): not used.
        assert_eq!(
            start(Some(sales("CHF", "2026-09-30")), "2026-06-30"),
            TtmForStart::NotSameEnd
        );
        // A trailing EPS with no trailing sales: not collected yet, not of other months.
        assert_eq!(start(None, "2026-09-30"), TtmForStart::NotCollected);
        // No trailing EPS in use: none of sales either.
        let mut s = study.clone();
        s.trailing_sales = Some(sales("CHF", "2026-09-30"));
        assert_eq!(ttm_sales_for_start(&s, &full_facts()), TtmForStart::Absent);
        // Then the rules of the trailing EPS.
        assert!(matches!(
            start(Some(sales("USD", "2026-09-30")), "2026-09-30"),
            TtmForStart::OtherCurrency { .. }
        ));
        assert!(matches!(
            start(Some(sales("CHF", "2025-09-30")), "2025-09-30"),
            TtmForStart::OlderThanLatestYear { .. }
        ));
        // The observations carry it beside the EPS's.
        assert!(matches!(
            to_observations(&s, &ttm_ending("2026-09-30")).ttm_sales_start,
            TtmForStart::Usable { .. }
        ));
    }

    /// Second review of #365 — a validation records the start of a derived high EPS only.
    #[test]
    fn only_a_derived_high_eps_records_its_start() {
        let now = Timestamp("2026-09-30T10:00:00Z".to_string());
        let typed = full_study();
        let facts = full_facts();
        let frame = build_frame(&typed, &facts).unwrap();
        assert_eq!(
            verdict_record(&typed, &facts, &frame, &now).projection_start,
            None
        );
        let mut derived = full_study();
        derived.judgment.estimated_high_eps = None;
        derived.judgment.projected_eps_growth_pct = Some(money_of("10"));
        let frame = build_frame(&derived, &facts).unwrap();
        let start = verdict_record(&derived, &facts, &frame, &now).projection_start;
        let start = start.expect("the start of the derived estimate");
        assert_eq!(start.value, money_of("5"));
        assert_eq!(start.year, 2025);
    }

    // Story 8.8 — only a Full verdict freezes; the result carries the engine's own hash and method,
    // and its inputs name exactly what the digest covers.
    #[test]
    fn only_a_full_verdict_freezes_with_the_engines_hash_and_inputs() {
        let study = full_study();
        let facts = full_facts();
        let now = Timestamp("2026-09-30T10:00:00Z".to_string());
        let frozen = freeze(&study, &facts, &now).expect("full");
        let snap = build_snapshot(&study, &facts).unwrap();
        assert_eq!(frozen.inputs_hash, snap.inputs_hash());
        assert_eq!(frozen.method_version, steadyinvest_core::METHOD_VERSION);
        assert_eq!(frozen.frozen_at, now);
        assert_eq!(frozen.inputs["y2025.eps"], "5");
        assert_eq!(frozen.inputs["q.current_price"], "80");
        assert_eq!(frozen.inputs["j.recent_severe_low"], ABSENT);
        assert_eq!(
            frozen.inputs["j.forecast_low_option"],
            "avg_low_pe_times_eps"
        );
        assert_eq!(
            frozen.inputs.len(),
            5 * 7 + 11 + 6,
            "every year field, every judgment input, every observation"
        );
        // Deterministic: the same study freezes to the same value.
        assert_eq!(freeze(&study, &facts, &now).unwrap(), frozen);
        // A provisional verdict (one input not validated) does not freeze.
        let mut provisional = study.clone();
        provisional.years[4].eps.review = Review::ToReview;
        assert_eq!(freeze(&provisional, &facts, &now), Err(NotFrozen::NotFull));
    }

    #[test]
    fn build_frame_constructs_one_coherent_frame() {
        // The single construction path yields a snapshot, its series, and the input-shape findings —
        // all from ONE normalize. A fully-validated-fresh 5-year study derives Verdict::Full.
        let frame = build_frame(&full_study(), &full_facts()).expect("a complete study normalizes");
        assert_eq!(frame.series.len(), 5, "five canonical years");
        assert!(
            matches!(frame.snapshot.verdict(), Verdict::Full(_)),
            "all-validated-fresh + full confidence derives Full"
        );
        // `build_snapshot` is the snapshot-only view of the SAME construction.
        let snap = build_snapshot(&full_study(), &full_facts()).unwrap();
        assert_eq!(
            snap.outputs(),
            frame.snapshot.outputs(),
            "one construction, no drift"
        );
    }

    #[test]
    fn the_price_gate_reads_its_origin() {
        let gate = |source, freshness, at: &str, aged| {
            let mut price = price_fact("60", "CHF");
            price.origin = PriceOrigin {
                source,
                at: Timestamp(at.to_string()),
                session_date: None,
                freshness,
                aged,
            };
            price_to_gate_state(Some(&price))
        };
        let at = "2026-10-01T09:00:00Z";
        assert_eq!(price_to_gate_state(None), GateState::Missing);
        assert_eq!(
            gate(Source::Provider, Freshness::Current, at, false),
            GateState::ValidatedFresh
        );
        assert_eq!(
            gate(Source::Provider, Freshness::Stale, at, false),
            GateState::Stale
        );
        assert_eq!(
            gate(Source::Manual, Freshness::Current, at, false),
            GateState::ValidatedFresh
        );
        assert_eq!(
            gate(Source::Manual, Freshness::Current, "garbage", false),
            GateState::Stale,
            "date unknown, stale (decision C)"
        );
        // E04-REQ-50: an origin the read marked aged is stale too, whatever its source — a typed
        // price ages like a fetched one.
        assert_eq!(
            gate(Source::Manual, Freshness::Current, at, true),
            GateState::Stale
        );
    }

    // E01-REQ-02 — a new price changes the results, never the stored study.
    #[test]
    fn a_new_price_leaves_the_study_and_its_judgment_byte_identical() {
        let study = full_study();
        let judgment = serde_json::to_string(&study.judgment).unwrap();
        let whole = serde_json::to_string(&study).unwrap();
        let mut facts = full_facts();
        let before = build_frame(&study, &facts).unwrap();
        facts.price = Some(price_fact("140", "CHF"));
        let after = build_frame(&study, &facts).unwrap();

        let (a, b) = (
            &before.snapshot.outputs().risk_reward,
            &after.snapshot.outputs().risk_reward,
        );
        assert_ne!(a.present_price_zone, b.present_price_zone);
        assert_ne!(a.upside_downside, b.upside_downside);
        assert_eq!(a.zones, b.zones, "the zones come from the judgments");
        assert_ne!(before.snapshot.inputs_hash(), after.snapshot.inputs_hash());

        assert_eq!(serde_json::to_string(&study.judgment).unwrap(), judgment);
        assert_eq!(serde_json::to_string(&study).unwrap(), whole);
        for key in ["price", "ttm", "trailing"] {
            assert!(!judgment.contains(key), "{key} in {judgment}");
        }
    }

    #[test]
    fn a_trailing_eps_in_the_price_currency_gives_the_current_pe() {
        let study = full_study();
        let mut facts = full_facts();
        let without = build_snapshot(&study, &facts).unwrap();
        facts.trailing_eps = Some(trailing_eps("5", "CHF"));
        let with = build_snapshot(&study, &facts).unwrap();
        // 80 / 5 = 16; average P/E (20 + 10) / 2 = 15.
        let v = &with.outputs().valuation;
        assert_eq!(v.current_pe, Some(Decimal::from(16)));
        assert!(v.relative_value_pct.is_some());
        assert_ne!(with.inputs_hash(), without.inputs_hash());
        assert_eq!(frozen_inputs(&study, &facts, &[])["q.ttm_eps"], "5");
    }

    // Novartis: quoted in CHF, accounts in USD.
    #[test]
    fn a_trailing_eps_in_another_currency_is_never_divided_into_the_price() {
        let study = full_study();
        let mut facts = full_facts();
        let without = build_snapshot(&study, &facts).unwrap();
        facts.trailing_eps = Some(trailing_eps("5", "USD"));
        let snap = build_snapshot(&study, &facts).unwrap();
        let v = &snap.outputs().valuation;
        assert_eq!(v.ttm_eps, None);
        assert_eq!(v.current_pe, None);
        assert_eq!(v.relative_value_pct, None);
        // The price itself still places the security in its zone.
        assert!(snap.outputs().risk_reward.present_price_zone.is_some());
        assert_eq!(
            snap.outputs().risk_reward,
            without.outputs().risk_reward,
            "unknown, exactly like an absent trailing EPS"
        );
        assert_eq!(snap.outputs().valuation, without.outputs().valuation);
        // E01-REQ-24 — nor does it start the projection: the latest fiscal year, and why.
        let start = snap.outputs().growth.eps_start.as_ref().unwrap();
        assert_eq!(
            start.fallback,
            Some(steadyinvest_core::ssg::StartFallback::TtmOtherCurrency {
                ttm: "USD".to_string(),
                statements: "CHF".to_string()
            })
        );
    }

    #[test]
    fn a_price_in_another_currency_than_the_study_is_unknown() {
        let study = full_study();
        let mut facts = full_facts();
        facts.price = Some(price_fact("80", "USD"));
        facts.trailing_eps = Some(trailing_eps("5", "USD"));
        let snap = build_snapshot(&study, &facts).unwrap();
        let out = snap.outputs();
        assert_eq!(out.risk_reward.present_price_zone, None);
        assert_eq!(
            out.risk_reward.upside_downside,
            steadyinvest_core::ssg::UpsideDownside::Unknown
        );
        assert_eq!(out.valuation.current_pe, None);
        assert_eq!(
            snap.gates().judgment_gate("current_price"),
            Some(GateState::Missing)
        );
        assert!(matches!(snap.verdict(), Verdict::Withheld(_)));
        assert_eq!(
            frozen_inputs(&study, &facts, &[])["q.current_price"],
            ABSENT
        );
    }

    // ── Ported from the desktop application's engine tests (tag `desktop-final`) ──

    #[test]
    fn the_frame_adds_no_drift_to_a_direct_compute() {
        let study = full_study();
        let canonical = normalize::normalize(to_raw_financials(&study)).unwrap();
        let direct = steadyinvest_core::compute(
            &canonical,
            &to_judgment_inputs(&study.judgment),
            &to_observations(&study, &full_facts()),
        );
        let snap = build_snapshot(&study, &full_facts()).unwrap();
        assert_eq!(snap.outputs(), &direct);
        assert!(snap.verdict().open_gates().is_empty());
    }

    #[test]
    fn a_missing_load_bearing_input_withholds_and_is_named() {
        use steadyinvest_core::verdict::GatedInput;
        for name in ["current_price", "judged_avg_low_pe"] {
            let (mut study, mut facts) = (full_study(), full_facts());
            match name {
                "current_price" => facts.price = None,
                _ => study.judgment.judged_avg_low_pe = None,
            }
            let snap = build_snapshot(&study, &facts).unwrap();
            assert!(matches!(snap.verdict(), Verdict::Withheld(_)), "{name}");
            assert!(
                snap.verdict()
                    .open_gates()
                    .iter()
                    .any(|g| g.input == GatedInput::JudgmentInput { name }),
                "{name} is named"
            );
        }
    }

    #[test]
    fn an_unreviewed_or_stale_cell_or_an_aged_price_is_provisional() {
        let mut unreviewed = full_study();
        unreviewed.years[2].eps.review = Review::ToReview;
        let mut stale = full_study();
        stale.years[2].low_price.freshness = Freshness::Stale;
        let mut aged = full_facts();
        aged.price.as_mut().unwrap().origin.aged = true;
        for (what, study, facts) in [
            ("unreviewed", unreviewed, full_facts()),
            ("stale", stale, full_facts()),
            ("aged", full_study(), aged),
        ] {
            let snap = build_snapshot(&study, &facts).unwrap();
            assert!(matches!(snap.verdict(), Verdict::Provisional(_)), "{what}");
            assert!(!snap.verdict().low_confidence(), "{what}");
        }
    }

    #[test]
    fn fewer_than_five_usable_years_is_low_confidence() {
        let mut study = full_study();
        study.years.drain(..2);
        let snap = build_snapshot(&study, &full_facts()).unwrap();
        assert!(matches!(snap.verdict(), Verdict::Provisional(_)));
        assert!(snap.verdict().low_confidence());
    }

    #[test]
    fn cells_and_judgments_map_to_their_gate_states() {
        assert_eq!(cell_to_gate_state(None), GateState::Missing);
        let mut c = cell("1");
        assert_eq!(cell_to_gate_state(Some(&c)), GateState::ValidatedFresh);
        c.freshness = Freshness::Stale;
        assert_eq!(cell_to_gate_state(Some(&c)), GateState::Stale);
        c.review = Review::ToReview;
        c.freshness = Freshness::Current;
        assert_eq!(cell_to_gate_state(Some(&c)), GateState::NotValidated);
        assert_eq!(judgment_to_gate_state(None), GateState::Missing);
        assert_eq!(
            judgment_to_gate_state(Some(money_of("1"))),
            GateState::ValidatedFresh
        );
    }

    /// A high EPS from a judged growth opens its gate like a typed one; without either, the
    /// engine's proposal keeps it open (`Proposed`).
    #[test]
    fn a_judged_growth_gives_the_high_estimate_its_gate() {
        let mut study = full_study();
        study.years = (2016..=2025)
            .map(|y| {
                let mut year = study.years[0].clone();
                year.year = y;
                year.eps = cell(&format!("{}", y - 2010));
                year
            })
            .collect();
        study.judgment.estimated_high_eps = None;
        let snap = build_snapshot(&study, &full_facts()).unwrap();
        assert_eq!(
            snap.gates().judgment_gate("estimated_high_eps"),
            Some(GateState::Proposed)
        );
        assert!(matches!(snap.verdict(), Verdict::Provisional(_)));
        study.judgment.projected_eps_growth_pct = Some(money_of("7"));
        let snap = build_snapshot(&study, &full_facts()).unwrap();
        assert_eq!(
            snap.gates().judgment_gate("estimated_high_eps"),
            Some(GateState::ValidatedFresh)
        );
        assert!(matches!(snap.verdict(), Verdict::Full(_)));

        // A loss in a kept year: no line, no high estimate, never a full verdict.
        let mut loss = study.clone();
        loss.years[9].eps = cell("-1");
        let snap = build_snapshot(&loss, &full_facts()).unwrap();
        assert_eq!(snap.outputs().growth.estimated_high_eps, None);
        assert_eq!(
            snap.gates().judgment_gate("estimated_high_eps"),
            Some(GateState::Missing)
        );
        assert!(matches!(snap.verdict(), Verdict::Withheld(_)));
        assert!(
            freeze(
                &loss,
                &full_facts(),
                &Timestamp("2026-03-09T09:30:00Z".to_string())
            )
            .is_err()
        );

        // Too few kept years once the others are excluded.
        let mut few = study.clone();
        few.judgment.excluded_years = (2016..=2024).collect();
        let snap = build_snapshot(&few, &full_facts()).unwrap();
        assert_eq!(snap.outputs().growth.estimated_high_eps, None);
        assert!(matches!(snap.verdict(), Verdict::Withheld(_)));
    }
}
