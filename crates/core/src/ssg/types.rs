//! Input/output types of the SSG engine ([`crate::ssg::compute`]) — plain [`Decimal`] structs.
//!
//! Same boundary rule as [`crate::normalize::types`]: `core` does NOT depend on `contract`.
//! [`JudgmentInputs`] field names mirror `contract::Judgment` and, with the current price of
//! [`MarketObservations`], cover [`crate::method::LOAD_BEARING_JUDGMENT_INPUTS`] (pinned
//! mechanically by the subset test below); [`ForecastLowOption`] mirrors
//! `contract::ForecastLowOption`'s four variants by NAME (alignment, not import). The
//! contract → core mapping is the caller's job (app, Epic 2).
//!
//! Every derived value is `Option<Decimal>` — `None` = unknown/insufficient, NEVER 0 (spec §9).

use super::trend::{NoTrendLine, TrendLine};
use crate::normalize::PlausibilityKey;
use rust_decimal::Decimal;

/// The user's forecast-low choice (spec §4, four options). Core-local mirror of
/// `contract::ForecastLowOption` — variants match by name, glued by convention not dependency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForecastLowOption {
    /// (a) judged average low P/E × estimated low EPS.
    AvgLowPeTimesEps,
    /// (b) average low price of the last 5 usable years.
    AvgLowPriceLast5y,
    /// (c) a recent severe market low (user-supplied).
    RecentSevereLow,
    /// (d) price the dividend will support: `present_dividend / (highest_yield_pct / 100)`.
    DividendSupported,
}

/// The judgment inputs of [`crate::ssg::compute`] (FR6/FR12). All values optional: a missing
/// judgment degrades the dependent outputs to `None`, never to a guessed number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgmentInputs {
    /// Direct estimated high EPS — wins over the growth-derived projection when present.
    pub estimated_high_eps: Option<Decimal>,
    /// Direct estimated low EPS — direct-ONLY in v1 (a low-EPS judgment is not a growth
    /// projection; absent ⇒ unknown).
    pub estimated_low_eps: Option<Decimal>,
    /// Judged future sales growth, percent per year (FR6).
    pub projected_sales_growth_pct: Option<Decimal>,
    /// Judged future EPS growth, percent per year (FR6) — feeds the estimated-high-EPS
    /// derivation when the direct value is absent, and the §5 yearly EPS projection.
    pub projected_eps_growth_pct: Option<Decimal>,
    /// Judged future average high P/E (spec §4).
    pub judged_avg_high_pe: Option<Decimal>,
    /// Judged future average low P/E (spec §4).
    pub judged_avg_low_pe: Option<Decimal>,
    /// Which §4 forecast-low option the user selected.
    pub forecast_low_option: ForecastLowOption,
    /// Option (c) input: a recent severe market low.
    pub recent_severe_low: Option<Decimal>,
    /// Present full-year dividend per share (§4 option (d) numerator, §5 present yield).
    pub present_full_year_dividend: Option<Decimal>,
    /// Fiscal years a member leaves out of the trend lines (§1), in any order.
    pub excluded_years: Vec<i32>,
    /// Where the projections start (§1, E01-REQ-23): the trailing twelve months by default.
    pub projection_start: ProjectionStart,
}

/// The starting point of the projections (§1, E01-REQ-23, from `ssg-1.7.0`): a member's judgment,
/// never an agent's. The three NAIC options: Quarter (TTM), "default & most current"; Annual, when
/// a recent quarter looks temporarily odd; Trend, when the latest figures are distorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProjectionStart {
    /// The EPS of the trailing twelve months (Handbook p. 49): the default.
    #[default]
    TrailingTwelveMonths,
    /// The EPS (or the sales) of the latest usable fiscal year.
    LatestFiscalYear,
    /// The value of the trend line in its latest kept year (the rule before `ssg-1.7.0`).
    TrendLine,
}

impl ProjectionStart {
    /// The pinned spelling of each option (digest, frozen inputs, wire).
    pub fn as_str(self) -> &'static str {
        match self {
            ProjectionStart::TrailingTwelveMonths => "trailing_twelve_months",
            ProjectionStart::LatestFiscalYear => "latest_fiscal_year",
            ProjectionStart::TrendLine => "trend_line",
        }
    }

    /// The option of a pinned spelling.
    pub fn from_name(name: &str) -> Option<Self> {
        [
            ProjectionStart::TrailingTwelveMonths,
            ProjectionStart::LatestFiscalYear,
            ProjectionStart::TrendLine,
        ]
        .into_iter()
        .find(|o| o.as_str() == name)
    }
}

/// The trailing twelve months EPS as the start of the projections, or why it cannot be one. The
/// caller says it, since it knows the currencies and the dates; whether the value is above zero is
/// the engine's rule (E01-REQ-24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TtmForStart {
    /// The fact, in the statements' currency, ending on or after the latest fiscal year.
    Usable {
        value: Decimal,
        /// The last day of its period, `YYYY-MM-DD`, when known.
        period_end: Option<String>,
    },
    /// No trailing twelve months.
    Absent,
    /// In another currency than the statements.
    OtherCurrency { ttm: String, statements: String },
    /// Its period ends before the end of the latest fiscal year.
    OlderThanLatestYear { period_end: String },
    /// For sales (from `ssg-1.8.0`): no trailing twelve months of sales end with the trailing EPS
    /// in use, so both projections never start from twelve months that silently differ.
    NotSameEnd,
    /// For sales (from `ssg-1.8.0`): the trailing EPS in use has no trailing sales of its period,
    /// not collected yet (a study fetched before `ssg-1.8.0`, until its next fetch).
    NotCollected,
}

/// Why a projection starts from the latest fiscal year when the trailing twelve months were
/// chosen (E01-REQ-24, 32): said in words, never a silent fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartFallback {
    NoTtm,
    TtmNotPositive,
    TtmOtherCurrency {
        ttm: String,
        statements: String,
    },
    TtmOlderThanLatestYear {
        period_end: String,
    },
    /// No trailing twelve months of sales end with the trailing EPS in use (E01-REQ-32, sales).
    TtmSalesNotSameEnd,
    /// The trailing twelve months of sales of the trailing EPS in use are not collected yet.
    TtmSalesNotCollected,
}

/// The start of a projection (E01-REQ-26): its value, its basis and its period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartPoint {
    /// What it is: the chosen option, or the latest fiscal year when the chosen one could not serve.
    pub basis: ProjectionStart,
    pub value: Decimal,
    /// The year it stands in: the latest usable year for the trailing twelve months and the latest
    /// fiscal year, the line's latest kept year for the trend line. The projection grows it over
    /// the years up to the horizon (five after the latest usable year).
    pub year: i32,
    /// The last day of the trailing twelve months, for that basis.
    pub period_end: Option<String>,
    /// Why the chosen option did not serve.
    pub fallback: Option<StartFallback>,
    /// For the latest fiscal year: the later usable years the member left out of the lines, which
    /// it skips (said with the start).
    pub left_out: Vec<i32>,
}

/// Why a projection has no start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoStart {
    /// No usable year.
    NoUsableYear,
    /// The trend line was chosen and there is none.
    NoLine,
    /// The latest fiscal year's figure is absent, zero or below; `fallback` says why the trailing
    /// twelve months did not serve, when they were chosen.
    LatestYearNotPositive { fallback: Option<StartFallback> },
}

impl JudgmentInputs {
    /// All-absent inputs with the default forecast-low option — construction base for callers
    /// and tests (mirrors `RawYear::empty`).
    pub fn empty() -> Self {
        JudgmentInputs {
            estimated_high_eps: None,
            estimated_low_eps: None,
            projected_sales_growth_pct: None,
            projected_eps_growth_pct: None,
            judged_avg_high_pe: None,
            judged_avg_low_pe: None,
            forecast_low_option: ForecastLowOption::AvgLowPeTimesEps,
            recent_severe_low: None,
            present_full_year_dividend: None,
            excluded_years: Vec::new(),
            projection_start: ProjectionStart::TrailingTwelveMonths,
        }
    }

    /// Names of the judgment fields, in struct order. The subset test below asserts
    /// [`crate::method::LOAD_BEARING_JUDGMENT_INPUTS`] ⊆ this list plus the current price, a
    /// market fact of [`MarketObservations`] (same mechanical pattern as
    /// `CanonicalYear::VALUE_FIELD_NAMES`, Story 1.7).
    pub const FIELD_NAMES: [&'static str; 11] = [
        "estimated_high_eps",
        "estimated_low_eps",
        "projected_sales_growth_pct",
        "projected_eps_growth_pct",
        "judged_avg_high_pe",
        "judged_avg_low_pe",
        "forecast_low_option",
        "recent_severe_low",
        "present_full_year_dividend",
        "excluded_years",
        "projection_start",
    ];
}

/// Market observations (current price, trailing EPS, quarters) — the third engine input (facts,
/// not judgments). All optional. **v1 assumption (caller contract):** values are supplied in
/// post-split, native-currency terms — they bypass [`crate::normalize`] in v1, so the engine
/// cannot re-check either property here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketObservations {
    /// The security's current price — the zone/verdict anchor.
    pub current_price: Option<Decimal>,
    /// The trailing-twelve-months EPS (current P/E denominator, spec §3).
    pub ttm_eps: Option<Decimal>,
    /// The latest reported quarter's sales.
    pub latest_quarter_sales: Option<Decimal>,
    /// The latest reported quarter's EPS.
    pub latest_quarter_eps: Option<Decimal>,
    /// Sales of the same quarter one year earlier.
    pub year_ago_quarter_sales: Option<Decimal>,
    /// EPS of the same quarter one year earlier.
    pub year_ago_quarter_eps: Option<Decimal>,
    /// The trailing twelve months as the start of the projections (E01-REQ-22, 24). Unlike
    /// [`Self::ttm_eps`], whose currency is the price's, it is checked against the statements'.
    pub ttm_start: TtmForStart,
    /// The trailing twelve months of sales as the start of the sales projection (E01-REQ-30 to 32,
    /// from `ssg-1.8.0`): the fact of the same twelve months as [`Self::ttm_start`], checked alike.
    pub ttm_sales_start: TtmForStart,
    /// Not a market fact: the EPS start a validation recorded (E01-REQ-27). When present the engine
    /// starts the EPS projection from it, so that a new trailing twelve months never moves a
    /// validated forecast range.
    pub recorded_start: Option<StartPoint>,
}

impl MarketObservations {
    /// All-absent observations — construction base for callers and tests.
    pub fn empty() -> Self {
        MarketObservations {
            current_price: None,
            ttm_eps: None,
            latest_quarter_sales: None,
            latest_quarter_eps: None,
            year_ago_quarter_sales: None,
            year_ago_quarter_eps: None,
            ttm_start: TtmForStart::Absent,
            ttm_sales_start: TtmForStart::Absent,
            recorded_start: None,
        }
    }
}

/// Typed key of a methodology quality flag the engine can raise (FR7). Maps 1:1 onto the
/// pinned [`crate::quality_flags::QUALITY_FLAGS`] catalog (membership asserted by test).
///
/// `high_debt` is in the catalog but **not raisable in v1**: `CanonicalFinancials` carries no
/// debt field, so the engine has no input to compare — documented interpretation, tracked as a
/// GitHub issue (Story 1.8 method interpretations), never a silent omission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityFlagKey {
    /// §2: the pre-tax-profit-on-sales trend is declining.
    PtpTrendDeclining,
    /// §2: the return-on-equity trend is declining.
    RoeTrendDeclining,
    /// §2: the latest ROE is below `roe_low_pct()` (10%).
    RoeLow,
    /// §1: the EPS growth is strictly below the sales growth, both of the trend lines.
    EpsLagsSales,
    /// §2: the judged future high P/E exceeds `high_pe_aggressive()` (20).
    ProjectedHighPeAggressive,
    /// §2: the judged future high P/E exceeds `high_pe_implausible()` (25).
    ProjectedHighPeImplausible,
    /// §4: the upside/downside ratio is below `ud_target()` (3.0).
    UdBelowTarget,
    /// §4: the upside/downside ratio exceeds `ud_extreme()` (15.0).
    UdExtreme,
    /// §3: the relative value is at/above `relative_value_ceiling_pct()` (100).
    RelativeValueHigh,
}

impl QualityFlagKey {
    /// Every raisable flag, in pinned-catalog order (the order flags appear in
    /// [`SsgOutputs::quality_flags`]).
    pub const ALL: [QualityFlagKey; 9] = [
        QualityFlagKey::PtpTrendDeclining,
        QualityFlagKey::RoeTrendDeclining,
        QualityFlagKey::RoeLow,
        QualityFlagKey::EpsLagsSales,
        QualityFlagKey::ProjectedHighPeAggressive,
        QualityFlagKey::ProjectedHighPeImplausible,
        QualityFlagKey::UdBelowTarget,
        QualityFlagKey::UdExtreme,
        QualityFlagKey::RelativeValueHigh,
    ];

    /// The pinned catalog string (asserted to be a `QUALITY_FLAGS` member by test).
    pub const fn as_str(self) -> &'static str {
        match self {
            QualityFlagKey::PtpTrendDeclining => "ptp_trend_declining",
            QualityFlagKey::RoeTrendDeclining => "roe_trend_declining",
            QualityFlagKey::RoeLow => "roe_low",
            QualityFlagKey::EpsLagsSales => "eps_lags_sales",
            QualityFlagKey::ProjectedHighPeAggressive => "projected_high_pe_aggressive",
            QualityFlagKey::ProjectedHighPeImplausible => "projected_high_pe_implausible",
            QualityFlagKey::UdBelowTarget => "ud_below_target",
            QualityFlagKey::UdExtreme => "ud_extreme",
            QualityFlagKey::RelativeValueHigh => "relative_value_high",
        }
    }
}

/// One calc-time plausibility finding (FR10) — the engine's own finding shape: unlike the
/// input-shape `normalize::Finding`, the year is optional because `low_price_above_current`
/// (and the current-P/E checks) are study-level, not per-year. Flag only — the value is still
/// reported; plausibility never blocks (spec §3).
///
/// When a module introduces a NEW `context` string, add it to the emitted-strings inventory
/// of `engine_emitted_strings_contain_no_banned_verbs` (the FR13 posture gate in
/// `crate::ssg`'s tests) — the inventory is maintained by hand and will not see it otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalcFinding {
    /// One of the three calc-time keys (`out_of_bounds_ratio`, `negative_or_zero_denominator`,
    /// `low_price_above_current`).
    pub key: PlausibilityKey,
    /// The reported year, when the finding is per-year; `None` for study-level findings.
    pub year: Option<i32>,
    /// The ratio or denominator the finding points at (e.g. `"eps"`, `"ptp_pct"`).
    pub context: &'static str,
}

/// 5-year trend of a §2 ratio vs its 5-year average (spec §2, a band of `trend_band_share()` of the
/// average).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trend {
    /// The recent ratio exceeds the 5-year average by at least the band.
    Up,
    /// The recent ratio is less than the band away from the 5-year average, or equal to it.
    Even,
    /// The recent ratio falls short of the 5-year average by at least the band.
    Down,
}

/// A §4 price zone. These are **labels naming the user-defined price bands** (spec §6 exempts
/// them from the banned-verb posture gate) — they are nouns, not imperatives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// The lowest 25 % of the forecast range `[forecast_low, buy_top]`.
    Buy,
    /// The middle 50 % `(buy_top, neutral_top]`.
    Neutral,
    /// The highest 25 % `(neutral_top, forecast_high]`.
    Sell,
}

impl Zone {
    /// The zone label noun (exempt from the banned-verb gate, spec §6).
    pub const fn label(self) -> &'static str {
        match self {
            Zone::Buy => "Buy",
            Zone::Neutral => "Neutral",
            Zone::Sell => "Sell",
        }
    }
}

/// The upside/downside ratio as a typed state (spec §9: never a number when the denominator
/// is non-positive, never a panic).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpsideDownside {
    /// `(forecast_high − current) / (current − forecast_low)` with a positive denominator.
    Ratio(Decimal),
    /// §9 row: denominator = 0 (`current_price = forecast_low`) — a state, not a number.
    Undefined,
    /// An input is missing, the forecast range is degenerate (`forecast_high ≤ forecast_low`), or
    /// the price is below the forecast low (the forecast is to review, the ratio says nothing).
    Unknown,
}

/// Where the current price stands against the forecast range (Handbook p. 51-52).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PricePosition {
    /// Below the forecast low: the forecast is to review, nothing about it is favourable.
    ForecastToReview,
    /// Inside `[forecast_low, forecast_high]`: [`Zone`] says where.
    InRange,
    /// Above the forecast high: beyond the Sell zone.
    BeyondSellZone,
}

/// One verdict-candidate criterion as a tri-valued **fact** (spec §1 verdict + §9):
/// an `unknown` input makes the criterion NOT met while staying queryably distinct from a
/// measured miss.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CriterionFact {
    /// Measured, and the comparison holds.
    Met,
    /// Measured, and the comparison does not hold.
    Unmet,
    /// The criterion's input is `unknown` — unmet by insufficiency, not by measurement.
    UnmetByInsufficiency,
    /// The criterion would be met, but the price is outside the forecast range: a favourable reading
    /// of a forecast that is to review, or already exceeded, is withheld. Its figure is known.
    WithheldOutsideRange,
}

/// Neutral verdict **facts** (FR13 posture): the present-price zone and the four
/// quality-candidate criteria. No recommendation — the integrity-gated `FullVerdict`
/// (validation/freshness) is Story 1.11, not here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerdictFacts {
    /// Which zone the current price falls in; `None` when outside `[forecast_low,
    /// forecast_high]` or when the zones are unknown.
    pub present_price_zone: Option<Zone>,
    /// U/D ratio ≥ `ud_target()` (3.0).
    pub ud_at_or_above_target: CriterionFact,
    /// Relative value < `relative_value_ceiling_pct()` (100, strict).
    pub relative_value_below_ceiling: CriterionFact,
    /// Present price inside the Buy zone.
    pub present_price_in_buy_zone: CriterionFact,
    /// Projected appreciation ≥ `verdict_double_appreciation_pct()` (100% ≈ doubling; the `≥`
    /// comparator is a recorded interpretation — "roughly doubling" has no §7 table row).
    pub appreciation_at_or_above_double: CriterionFact,
    /// ALL four criteria above are `Met` — a fact surfaced, never a recommendation.
    pub quality_value_candidate: bool,
}

/// §1 Growth outputs (spec §1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrowthOutputs {
    /// Historical sales growth, percent per year: that of [`Self::sales_line`].
    pub sales_cagr_pct: Option<Decimal>,
    /// Historical EPS growth, percent per year: that of [`Self::eps_line`].
    pub eps_cagr_pct: Option<Decimal>,
    /// Recent quarterly sales % change: `(latest − year_ago) / year_ago × 100`.
    pub quarterly_sales_change_pct: Option<Decimal>,
    /// Recent quarterly EPS % change.
    pub quarterly_eps_change_pct: Option<Decimal>,
    /// The trend line of the usable years' sales, or why there is none.
    pub sales_line: Result<TrendLine, NoTrendLine>,
    /// The trend line of the usable years' EPS, or why there is none.
    pub eps_line: Result<TrendLine, NoTrendLine>,
    /// How far the latest usable year's EPS is from the line, percent (negative below it).
    pub eps_gap_pct: Option<Decimal>,
    /// Direct judgment when present; else the start of the projection grown to the horizon, at the
    /// judged growth or, failing that, at the line's.
    pub estimated_high_eps: Option<Decimal>,
    /// Where [`Self::estimated_high_eps`] comes from; `None` when it is unknown.
    pub estimated_high_eps_source: Option<EstimateSource>,
    /// Direct judgment only (v1) — never derived.
    pub estimated_low_eps: Option<Decimal>,
    /// The start of the EPS projection (E01-REQ-22 to 26), or why there is none.
    pub eps_start: Result<StartPoint, NoStart>,
    /// The start of the sales projection (E01-REQ-28, 30 to 32): the same option as the EPS start,
    /// the trailing twelve months of sales by default.
    pub sales_start: Result<StartPoint, NoStart>,
}

/// Where an estimate comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstimateSource {
    /// A member entered it.
    Entered,
    /// The start of the projection, grown at the rate a member judged.
    JudgedGrowth,
    /// The engine's own proposal: the start grown at the trend line's rate. Nobody judged it, so no result that uses
    /// it can be validated.
    Proposed,
}

/// One year's §2 ratios. `None` = unknown (missing input or §9-excluded denominator).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearRatios {
    /// The reported fiscal year.
    pub year: i32,
    /// `pre_tax_profit / sales × 100`.
    pub ptp_pct: Option<Decimal>,
    /// `eps / mean(book value per share at the end of the year before, at the end of the year) × 100`
    /// (from `ssg-1.6.0`); unknown without the year before.
    pub roe_pct: Option<Decimal>,
}

/// §2 Management outputs (spec §2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagementOutputs {
    /// Per-year ratios over ALL canonical years (ascending) — usability gates only the
    /// average/trend window, not the per-year reporting.
    pub per_year: Vec<YearRatios>,
    /// Mean over the last-5-usable-years window, excluding years whose ratio is unknown.
    pub avg_ptp_pct: Option<Decimal>,
    /// Mean ROE over the window, excluding unknown years.
    pub avg_roe_pct: Option<Decimal>,
    /// How many years `avg_ptp_pct` actually averages (the window's years whose ratio is known;
    /// may be fewer than five) — a label says this number, never « 5 ans » over three (G1, #237).
    pub ptp_avg_years: usize,
    /// How many years `avg_roe_pct` actually averages (same rule).
    pub roe_avg_years: usize,
    /// The latest usable year's ratio — the "recent" side of the trend comparison, and the
    /// `roe_low` flag input.
    pub latest_ptp_pct: Option<Decimal>,
    /// The latest usable year's ROE.
    pub latest_roe_pct: Option<Decimal>,
    /// Latest usable year's ratio vs the 5-yr average, band `trend_band_share()` of the average.
    pub ptp_trend: Option<Trend>,
    /// Latest usable year's ROE vs the 5-yr average, same band.
    pub roe_trend: Option<Trend>,
}

/// One year's §3 valuation figures (inside the last-5-usable-years window).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearValuation {
    /// The reported fiscal year.
    pub year: i32,
    /// `high_price / eps`.
    pub high_pe: Option<Decimal>,
    /// `low_price / eps`.
    pub low_pe: Option<Decimal>,
    /// `dividend_per_share / eps × 100`.
    pub payout_pct: Option<Decimal>,
    /// `dividend_per_share / low_price × 100`.
    pub high_yield_pct: Option<Decimal>,
}

/// §3 Price–earnings-history outputs (spec §3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValuationOutputs {
    /// The last 5 usable years (ascending; fewer when fewer are usable).
    pub per_year: Vec<YearValuation>,
    /// Means over the window, excluding `unknown` years (spec §9).
    pub avg_high_pe: Option<Decimal>,
    /// Mean low P/E over the window, excluding unknown years.
    pub avg_low_pe: Option<Decimal>,
    /// `(avg_high_pe + avg_low_pe) / 2`.
    pub avg_pe: Option<Decimal>,
    /// Mean payout percentage over the window, excluding unknown years.
    pub avg_payout_pct: Option<Decimal>,
    /// Mean of the window's high yields.
    pub avg_high_yield_pct: Option<Decimal>,
    /// The highest yield of the window — the §4 option-(d) divisor.
    pub highest_yield_pct: Option<Decimal>,
    /// Mean of the window's low prices (§4 option (b)).
    pub avg_low_price: Option<Decimal>,
    /// The trailing-twelve-months EPS as observed.
    pub ttm_eps: Option<Decimal>,
    /// `current_price / ttm_eps`; TTM EPS ≤ 0 ⇒ `None` (spec §9).
    pub current_pe: Option<Decimal>,
    /// `current_pe / avg_pe × 100`.
    pub relative_value_pct: Option<Decimal>,
}

/// The §4 zone bounds: 25 / 50 / 25 % of `forecast_high − forecast_low` with the spec's
/// normative interval comparators — Buy `[forecast_low, buy_top]`, Neutral
/// `(buy_top, neutral_top]`, Sell `(neutral_top, forecast_high]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneBounds {
    /// The bottom of the forecast range (and of the Buy zone).
    pub forecast_low: Decimal,
    /// The top of the Buy zone (`forecast_low` + 25 % of the range).
    pub buy_top: Decimal,
    /// The top of the Neutral zone (`forecast_high` − 25 % of the range).
    pub neutral_top: Decimal,
    /// The top of the forecast range (and of the Sell zone).
    pub forecast_high: Decimal,
}

/// The four §4 forecast-low candidates (a)–(d), each computed independently of the option the
/// user selected (issue #213 — the NAIC form shows them side by side BEFORE the choice; the choice
/// is a judgment made by comparing them). Every candidate degrades to `None` when its own input is
/// unknown, with the same §9 guards as the selected value ((d) needs a POSITIVE highest yield).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForecastLowCandidates {
    /// (a) `judged_avg_low_pe × estimated_low_eps`.
    pub avg_low_pe_times_eps: Option<Decimal>,
    /// (b) the mean of the §3 window's low prices.
    pub avg_low_price_last_5y: Option<Decimal>,
    /// (c) the judged « plus bas sévère récent ».
    pub recent_severe_low: Option<Decimal>,
    /// (d) `present_full_year_dividend / (highest_yield_pct / 100)`.
    pub dividend_supported: Option<Decimal>,
}

/// §4 Risk & reward outputs (spec §4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiskRewardOutputs {
    /// `judged_avg_high_pe × estimated_high_eps`.
    pub forecast_high: Option<Decimal>,
    /// The user-selected option (a)–(d); §9 guards applied.
    pub forecast_low: Option<Decimal>,
    /// All four candidates (issue #213) — `forecast_low` is the one the option selects.
    pub low_candidates: ForecastLowCandidates,
    /// `None` when either forecast is unknown or the range is degenerate
    /// (`forecast_high ≤ forecast_low`) — never inverted bands.
    pub zones: Option<ZoneBounds>,
    /// `None` when the current price is outside `[forecast_low, forecast_high]` or the zones
    /// are unknown.
    pub present_price_zone: Option<Zone>,
    /// Where the current price stands against the range; `None` when it cannot be told.
    pub price_position: Option<PricePosition>,
    /// The §4 upside/downside ratio as a typed state.
    pub upside_downside: UpsideDownside,
}

/// §5 Five-year-potential outputs (spec §5). Every figure that depends on the price is `None` when
/// `current_price` is absent or ≤ 0 (recorded interpretation — no §9 row covers it); the average
/// yield does not depend on it (from `ssg-1.6.0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnOutputs {
    /// `present_full_year_dividend / current_price × 100`.
    pub present_yield_pct: Option<Decimal>,
    /// The average payout of §3 that the average yield divides (`valuation.avg_payout_pct`).
    pub yield_payout_pct: Option<Decimal>,
    /// The judged average high P/E that divides it.
    pub yield_high_pe: Option<Decimal>,
    /// `yield_payout_pct / yield_high_pe` (Handbook p. 56-57, from `ssg-1.6.0`): a percent already,
    /// as the payout is one. Unknown when either is absent or the P/E is not above zero.
    pub avg_yield_pct: Option<Decimal>,
    /// `(forecast_high − current_price) / current_price × 100`.
    pub projected_appreciation_pct: Option<Decimal>,
    /// Annualised appreciation percent alone (`((high/current)^(1/horizon) − 1) × 100`,
    /// §9-guarded) — the first term of the total below. Exposed separately so callers can
    /// present an honest appreciation-only potential when the yield term is unknown
    /// (issue #189); the total itself still requires both terms (absence ≠ 0).
    pub projected_annualized_appreciation_pct: Option<Decimal>,
    /// Annualised appreciation percent (`((high/current)^(1/horizon) − 1) × 100`, §9-guarded)
    /// **plus** average yield percent (gross dividend, study side).
    pub projected_total_annualized_return_pct: Option<Decimal>,
}

impl ReturnOutputs {
    /// The appreciation-only potential (issue #189): the annualised appreciation term alone,
    /// but ONLY when the total is withheld for a missing average payout — the judged average high
    /// P/E must be there and above zero, so an incomplete judgment still reads as unknown, never as
    /// an appreciation-only number. Display-side fallback; the total itself stays `None`
    /// (absence ≠ 0).
    pub fn appreciation_only_potential(&self) -> Option<Decimal> {
        let judged_pe = self.yield_high_pe.is_some_and(|pe| pe > Decimal::ZERO);
        if self.projected_total_annualized_return_pct.is_some()
            || self.yield_payout_pct.is_some()
            || !judged_pe
        {
            return None;
        }
        self.projected_annualized_appreciation_pct
    }
}

/// The full deterministic SSG output set (FR4): five sections + flags, findings, confidence
/// and neutral verdict facts. Every derived value is `Option<Decimal>` (`None` = unknown,
/// never 0); full `Decimal` precision end to end (rounding is display-only,
/// [`crate::rounding`] — the engine calls none of it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SsgOutputs {
    /// §1 growth outputs.
    pub growth: GrowthOutputs,
    /// §2 management outputs.
    pub management: ManagementOutputs,
    /// §3 price–earnings-history outputs.
    pub valuation: ValuationOutputs,
    /// §4 risk & reward outputs.
    pub risk_reward: RiskRewardOutputs,
    /// §5 five-year-potential outputs.
    pub returns: ReturnOutputs,
    /// Raised flags in pinned-catalog order ([`QualityFlagKey::ALL`]); a flag is never raised
    /// on an `unknown` metric (unknown ≠ a comparison result).
    pub quality_flags: Vec<QualityFlagKey>,
    /// Calc-time plausibility findings, in fixed pass order: management (years ascending;
    /// sales denominator, ptp bound, book-value denominator, roe bound), then valuation
    /// (years ascending; eps denominator, high-P/E bound, low-P/E bound, low-price
    /// denominator; then TTM denominator, current-P/E bound), then risk & reward
    /// (`forecast_low` vs current price).
    pub findings: Vec<CalcFinding>,
    /// `usable_years < USABLE_YEARS_FLOOR` (FR8) — computation still ran on available data.
    pub low_confidence: bool,
    /// The neutral verdict facts (FR13).
    pub verdict_facts: VerdictFacts,
}

/// Presence of a judgment field looked up by its catalog name; `None` for an unknown name
/// (same safe-direction contract as `normalize::types::canonical_field_present`). Test glue
/// only: unlike 1.7's lookup it has no production caller yet — the contract → core mapping
/// (Epic 2) is where one would appear.
#[cfg(test)]
fn judgment_field_present(inputs: &JudgmentInputs, name: &str) -> Option<bool> {
    match name {
        "estimated_high_eps" => Some(inputs.estimated_high_eps.is_some()),
        "estimated_low_eps" => Some(inputs.estimated_low_eps.is_some()),
        "projected_sales_growth_pct" => Some(inputs.projected_sales_growth_pct.is_some()),
        "projected_eps_growth_pct" => Some(inputs.projected_eps_growth_pct.is_some()),
        "judged_avg_high_pe" => Some(inputs.judged_avg_high_pe.is_some()),
        "judged_avg_low_pe" => Some(inputs.judged_avg_low_pe.is_some()),
        // The option is always chosen (an enum, not an Option) — always "present".
        "forecast_low_option" => Some(true),
        "recent_severe_low" => Some(inputs.recent_severe_low.is_some()),
        "present_full_year_dividend" => Some(inputs.present_full_year_dividend.is_some()),
        // A list, possibly empty — always "present".
        "excluded_years" => Some(true),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::method::LOAD_BEARING_JUDGMENT_INPUTS;
    use crate::quality_flags::QUALITY_FLAGS;

    /// Same mechanical glue as 1.7's `load_bearing_year_fields_are_subset_of_year_struct`:
    /// every pinned load-bearing judgment input IS a field of `JudgmentInputs` — except the
    /// current price, a market fact the engine reads from `MarketObservations`.
    #[test]
    fn load_bearing_judgment_inputs_are_subset_of_judgment_struct() {
        let probe = JudgmentInputs::empty();
        let observed = MarketObservations::empty();
        for name in LOAD_BEARING_JUDGMENT_INPUTS {
            if name == "current_price" {
                assert_eq!(observed.current_price, None);
                assert!(!JudgmentInputs::FIELD_NAMES.contains(&name));
                continue;
            }
            assert!(
                JudgmentInputs::FIELD_NAMES.contains(&name),
                "load-bearing judgment input {name:?} is not a JudgmentInputs field ({:?})",
                JudgmentInputs::FIELD_NAMES
            );
            assert!(
                judgment_field_present(&probe, name).is_some(),
                "load-bearing judgment input {name:?} does not resolve in judgment_field_present"
            );
        }
    }

    /// Keeps `FIELD_NAMES` honest: exhaustive destructuring (no `..`) breaks this test at
    /// compile time when a field is added/removed/renamed.
    #[test]
    fn judgment_field_names_match_struct() {
        let JudgmentInputs {
            estimated_high_eps: _,
            estimated_low_eps: _,
            projected_sales_growth_pct: _,
            projected_eps_growth_pct: _,
            judged_avg_high_pe: _,
            judged_avg_low_pe: _,
            forecast_low_option: _,
            recent_severe_low: _,
            present_full_year_dividend: _,
            excluded_years: _,
            projection_start: _,
        } = JudgmentInputs::empty();
        assert_eq!(JudgmentInputs::FIELD_NAMES.len(), 11);
    }

    /// No invented keys: every raisable flag maps onto the pinned `QUALITY_FLAGS` catalog.
    /// (`high_debt` is catalog-only — not raisable in v1, no debt input exists; the strict
    /// subset here is the documented gap, tracked by GitHub issue.)
    #[test]
    fn quality_flag_keys_are_pinned_catalog_members() {
        for key in QualityFlagKey::ALL {
            assert!(
                QUALITY_FLAGS.iter().any(|f| f.key == key.as_str()),
                "{key:?} -> {:?} is not in the pinned QUALITY_FLAGS catalog",
                key.as_str()
            );
        }
        // Exactly one catalog entry is unraisable in v1: high_debt.
        let raisable: Vec<&str> = QualityFlagKey::ALL.iter().map(|k| k.as_str()).collect();
        let unraisable: Vec<&str> = QUALITY_FLAGS
            .iter()
            .map(|f| f.key)
            .filter(|k| !raisable.contains(k))
            .collect();
        assert_eq!(
            unraisable,
            vec!["high_debt"],
            "the only catalog flag the engine cannot raise must be high_debt (no debt input in v1)"
        );
    }
}
