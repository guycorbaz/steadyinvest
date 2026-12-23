//! Studies: creation from a fetch or empty, reading as the SSG form, the price and the fold state
//! (E03-REQ-16 to 30).

use crate::provider::checked_ticker;
use crate::{Caller, Member, Permission, Refusal, Services};
use rust_decimal::Decimal;
use std::collections::BTreeMap;
use steadyinvest_contract::{
    Cell, Coverage, ForecastLowOption, Freshness, FrozenVerdict, Judgment, MarketFacts, Money,
    PriceFact, PriceOrigin, Provenance, Review, Source, Study, TrailingEpsFact, YearData,
};
use steadyinvest_core::SsgOutputs;
use steadyinvest_core::normalize::CanonicalYear;
use steadyinvest_core::verdict::{OpenGate, Verdict};
use steadyinvest_store::{
    Creation, Fact, NewStudy, OpenSplit, StoredStudy, StudyLine, TYPED, YEARLY_KINDS,
};
use uuid::Uuid;

const NAME_MAX: usize = 100;
/// A price is stale when its session is more than this many calendar days before today in the
/// installation's zone (E04-REQ-50; epic Notes, "one stale rule"): the verdict is then provisional
/// (E03-REQ-82) and validation is refused. The one rule of the watchlist, the study and the PDF.
pub const PRICE_STALE_DAYS: i64 = 7;
/// The fiscal years a study shows and calculates on (E03-REQ-123): the ten columns of the NAIC form.
pub const WINDOW_YEARS: i32 = 10;
/// The sections of the form, which a member folds (E03-REQ-22).
pub const SECTIONS: std::ops::RangeInclusive<i16> = 1..=5;

/// One line of the list of studies (E03-REQ-20).
#[derive(Debug, Clone)]
pub struct ListedStudy {
    pub line: StudyLine,
    /// What waits beside it (E04-REQ-68).
    pub new_data: crate::NewData,
    pub validation: Option<crate::validation::ValidationView>,
    /// The study could not be calculated: its state and figures are not known, the log says why.
    pub unreadable: bool,
    /// The member who edits it now.
    pub editor: Option<String>,
    /// The latest known price of its security, on the shares of now (E03-REQ-172, 180).
    pub price: Option<LatestPrice>,
    /// The latest validation read at that price (E03-REQ-170, 173 to 175, 186); `None` for a
    /// study never validated.
    pub at_price: Option<AtPrice>,
}

/// The session of the latest known price of a study's security, and whether it is stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatestPrice {
    /// `YYYY-MM-DD`.
    pub session: String,
    /// Older than [`PRICE_STALE_DAYS`] in the installation's zone (E04-REQ-50).
    pub stale: bool,
    /// A price that a member typed, by its author's name, empty when the author is no longer
    /// known (the page then says « typed by hand »); `None` for a close of the provider.
    pub typed_by: Option<String>,
}

/// The latest validation of a study read at the latest known price (owner decisions of
/// 2026-12-21, story 3.13, E03-REQ-170, 173 to 175, 183, 186): its judgments and the facts it
/// pinned, on the shares of now, with the price of now, through the engine. The one computation of
/// the list and of the study page; the stored validation keeps its own price (INV-4).
#[derive(Debug, Clone, PartialEq)]
pub struct AtPrice {
    /// Where that price stands: `buy`, `hold`, `sell`, `forecast_to_review`,
    /// `above_forecast_high`; `None` without a price, or when nothing says.
    pub position: Option<&'static str>,
    /// The upside/downside ratio of the same computation; `Unknown` without a price.
    pub ratio: steadyinvest_core::ssg::UpsideDownside,
    /// The projected total annualised return of §5, in percent; `None` when absent.
    pub total_return: Option<Decimal>,
    /// The judged projected EPS growth of the validation, in percent a year (E03-REQ-174).
    pub eps_growth: Option<Decimal>,
    /// Where the price stands in the forecast range, in percent: 0 at the forecast low, 100 at the
    /// forecast high, below 0 or above 100 outside it (E03-REQ-186). `None` without a price or a
    /// range (a partial verdict).
    pub range_pct: Option<Decimal>,
    /// The price is stale, or a split waits: the zone may not hold (E03-REQ-180).
    pub provisional: bool,
    /// A split of the security waits for a member: said as the reason, beside a stale price.
    pub split_waiting: bool,
    /// The start of the EPS projection the reading used: the one the validation recorded, on the
    /// shares of now (E01-REQ-27); `None` when there was none.
    pub start: Option<steadyinvest_contract::RecordedStart>,
    /// The validation recorded no start (before `ssg-1.7.0`): the reading starts from the trend
    /// line, the rule it was validated under, and says so (Q-C).
    pub start_of_its_rule: bool,
}

/// PURE (E03-REQ-186): `price` in the range of `zones`, in percent of the range from its low; `None`
/// for a range without width.
pub fn range_pct(zones: &steadyinvest_core::ssg::ZoneBounds, price: Decimal) -> Option<Decimal> {
    let width = zones.forecast_high - zones.forecast_low;
    if width <= Decimal::ZERO {
        return None;
    }
    (price - zones.forecast_low)
        .checked_mul(Decimal::ONE_HUNDRED)?
        .checked_div(width)
}

/// The latest validation of `stored` read at `price` (story 3.13): the validated judgments and
/// pinned facts, through each split revision after the validation (`steps`, every split revision
/// of the study, oldest first), calculated by the engine as the study page calculates its own
/// verdict. `waiting`: a split of the security awaits a member.
/// PURE (Q-C): whether a validation of `method_version` came before the validations recorded their
/// start (`ssg-1.7.0`). An unreadable version counts as earlier.
fn before_recorded_starts(method_version: &str) -> bool {
    let numbers: Option<Vec<u32>> = method_version
        .strip_prefix("ssg-")
        .map(|v| {
            v.split('.')
                .map(|n| n.parse().ok())
                .collect::<Option<Vec<u32>>>()
        })
        .unwrap_or(None);
    match numbers.as_deref() {
        Some([major, minor, ..]) => (*major, *minor) < (1, 7),
        _ => true,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn validated_at_price(
    stored: &StoredStudy,
    validation: &steadyinvest_store::Validation,
    steps: &[&crate::rescale::SplitStep],
    price: Option<&Fact>,
    trailing: Option<&Fact>,
    price_stale: bool,
    waiting: bool,
    now: jiff::Timestamp,
) -> Result<AtPrice, Refusal> {
    let since: Vec<&crate::rescale::SplitStep> = steps
        .iter()
        .copied()
        .filter(|s| s.number > validation.number)
        .collect();
    let judgment: Judgment = serde_json::from_str(&validation.judgment)
        .map_err(|e| Refusal::Internal(format!("judgments of a validation: {e}")))?;
    let mut judgment = crate::rescale::judgment_through(&judgment, &since)
        .ok_or_else(|| Refusal::Internal("a validated figure does not fit".to_string()))?;
    // E01-REQ-27 — the start the validation recorded, on the shares of now: a new trailing twelve
    // months never moves a validated range. Without one (before ssg-1.7.0) the trend line, the
    // rule it was validated under (Q-C).
    let verdict: FrozenVerdict = serde_json::from_str(&validation.verdict)
        .map_err(|e| Refusal::Internal(format!("verdict of a validation: {e}")))?;
    let start = match verdict.projection_start {
        Some(start) => Some(
            crate::rescale::start_through(&start, &since)
                .ok_or_else(|| Refusal::Internal("a validated figure does not fit".to_string()))?,
        ),
        None => None,
    };
    // Only a validation of an earlier method: one of ssg-1.7.0 without a start (a typed high EPS,
    // no usable start) keeps its own rule.
    let start_of_its_rule = start.is_none() && before_recorded_starts(&verdict.method_version);
    if start_of_its_rule {
        judgment.projection_start = steadyinvest_contract::ProjectionStart::TrendLine;
    }
    let mut at = stored.clone();
    crate::rescale::pins_in_use(&mut at, &validation.facts, &since)
        .ok_or_else(|| Refusal::Internal("a validated figure does not fit".to_string()))?;
    let years = years(&at);
    let figures = price.and_then(|p| {
        figures_from(
            &at,
            &judgment,
            &years,
            Some(p),
            trailing,
            price_stale,
            now,
            start.as_ref(),
        )
    });
    let (position, ratio, total_return, range) = match (&figures, price) {
        (Some(f), Some(p)) => {
            let r = &f.outputs.risk_reward;
            (
                crate::form::position_code(r),
                r.upside_downside,
                f.outputs.returns.projected_total_annualized_return_pct,
                r.zones.as_ref().and_then(|z| range_pct(z, p.value)),
            )
        }
        _ => (
            None,
            steadyinvest_core::ssg::UpsideDownside::Unknown,
            None,
            None,
        ),
    };
    Ok(AtPrice {
        position,
        ratio,
        total_return,
        eps_growth: judgment.projected_eps_growth_pct.map(Money::as_decimal),
        range_pct: range,
        provisional: price_stale || waiting,
        split_waiting: waiting,
        start,
        start_of_its_rule,
    })
}

/// What the list reads of a study now: its validation, the latest price and the validation at it.
type LineNow = (
    Option<crate::validation::ValidationView>,
    Option<LatestPrice>,
    Option<AtPrice>,
);

impl ListedStudy {
    /// Draft, validated, or changed since its validation (E03-REQ-101).
    pub fn state(&self) -> crate::validation::StudyState {
        crate::validation::StudyState::of(self.validation.as_ref())
    }
}

/// What a member gives to create a study.
#[derive(Debug, Clone, Default)]
pub struct StudyRequest {
    pub ticker: String,
    /// Empty: no fetched fact (E03-REQ-19).
    pub empty: bool,
    /// For an empty study of a security that no fetch described.
    pub currency: Option<String>,
    pub company_name: Option<String>,
}

/// The study created, or the one the security already had (E03-REQ-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    pub id: Uuid,
    pub existed: bool,
}

/// One fact cell of the form: the revision the study uses and the ones before it (E03-REQ-24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellView {
    pub fact: Fact,
    /// `to_review` or `validated`; `None` until a member checks it (E03-REQ-39).
    pub tag: Option<String>,
    /// Earlier revisions of the same figure, oldest first.
    pub earlier: Vec<Fact>,
}

/// One year of the form: each yearly kind, `None` when missing (E03-REQ-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearView {
    pub year: i32,
    pub cells: Vec<(&'static str, Option<CellView>)>,
}

/// A study as a member reads it (E03-REQ-21): the facts it uses, the latest price and trailing
/// earnings, and the figures of the engine calculated from them (E03-REQ-28).
#[derive(Debug, Clone)]
pub struct StudyView {
    pub stored: StoredStudy,
    pub judgment: Judgment,
    pub years: Vec<YearView>,
    /// The latest price: it follows the market and is not pinned (E03-REQ-26).
    pub price: Option<Fact>,
    pub trailing_eps: Option<Fact>,
    /// `None` when the facts cannot be brought into one frame.
    pub outputs: Option<SsgOutputs>,
    /// How far the verdict of that frame can be trusted (E03-REQ-82); `None` with the outputs.
    pub integrity: Option<Integrity>,
    /// The yearly series of that same frame, as the semi-log chart draws them (E03-REQ-83).
    pub series: Vec<CanonicalYear>,
    /// The price is older than [`PRICE_STALE_DAYS`].
    pub price_stale: bool,
    /// The sections that this member keeps folded.
    pub folded: Vec<i16>,
    /// This member holds the lock (E03-REQ-31).
    pub editing: bool,
    /// This member may delete the study now (E03-REQ-206, 213): never for an earlier revision.
    pub may_delete: bool,
    /// Who set each judgment, when, in which revision and under which method (E03-REQ-50).
    pub bases: std::collections::BTreeMap<String, crate::entry::Basis>,
    /// The currency typed when the study was created empty, when a later fetch brought another
    /// one: the provider's currency applies (lead decision of 2026-12-18).
    pub typed_currency: Option<String>,
    /// The inputs of the verdict that are not ✓ and fresh, from the same frame: what blocks a
    /// validation (E03-REQ-91).
    pub open_gates: Vec<OpenGate>,
    /// The figures of the window that a plausibility check flags, tagged or not (E03-REQ-129).
    pub flags: Vec<crate::plausibility::Flag>,
    /// The present verdict in the shape of a validated one, figures rounded to 6 decimals: the
    /// present side of the comparison (E03-REQ-105). `None` with the outputs.
    pub record: Option<FrozenVerdict>,
    /// The latest validation, if any (E03-REQ-98).
    pub validation: Option<crate::validation::ValidationView>,
    /// That validation read at the latest known price, as the list reads it (E03-REQ-183). `None`
    /// for a draft and for an earlier revision.
    pub validated_at_price: Option<AtPrice>,
    /// The notes, oldest first, with what this member may do with each (E03-REQ-106 to 110).
    /// Empty for an earlier revision.
    pub notes: Vec<crate::notes::NoteView>,
    /// The splits of the security that await a member (E04-REQ-29 to 31). Empty for an earlier
    /// revision.
    pub open_splits: Vec<OpenSplit>,
    /// How the last update of the security went (E04-REQ-43). Empty for an earlier revision.
    pub last_update: crate::LastUpdate,
    /// The yearly facts that wait beside the study (E04-REQ-65 to 67). Empty for an earlier
    /// revision.
    pub new_data: crate::NewData,
    /// The saved time zone that the server does not know: the age of the price is counted in
    /// Europe/Zurich, and the page says so.
    pub unknown_zone: Option<String>,
    /// The review of new data (E04-REQ-76 to 80). None unfinished for an earlier revision.
    pub review: crate::Review,
    /// While a review is unfinished, the study as its confirmed result reads it: the facts
    /// accepted before the review (E04-REQ-77). The outputs, the verdict and the comparison come
    /// from it; the cells show the study's facts.
    pub held: Option<StoredStudy>,
}

impl StudyView {
    /// A split of the security awaits a member.
    pub(crate) fn suspended(&self) -> bool {
        self.open_splits.iter().any(OpenSplit::suspends)
    }

    /// Draft, validated, or changed since its validation (E03-REQ-101).
    pub fn state(&self) -> crate::validation::StudyState {
        crate::validation::StudyState::of(self.validation.as_ref())
    }
}

/// Whether the verdict rests on inputs that are all checked (✓), given by a member and fresh, and
/// what else it rests on (E03-REQ-82). From the engine's own gates (`core::verdict`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Integrity {
    /// `Verdict::Full`: every input ✓ and fresh, nothing proposed, enough years.
    pub full: bool,
    /// Why it is not full, each once, in this order: `missing`, `to_review`, `proposed`,
    /// `stale`, `low_confidence`. Before them, `waiting_split` (E04-REQ-30).
    pub reasons: Vec<&'static str>,
}

impl Integrity {
    fn of(verdict: &Verdict) -> Self {
        let (full, reasons) = steadyinvest_report::form::integrity(verdict);
        Integrity { full, reasons }
    }

    /// While a review of new data is unfinished, the verdict stays on the facts accepted before it:
    /// provisional, "New data under review" (E04-REQ-77).
    fn with_review(mut self, unfinished: bool) -> Self {
        if unfinished {
            self.full = false;
            self.reasons.insert(0, "review");
        }
        self
    }

    /// While a split waits, the price and the yearly prices may be on two scales: the verdict is
    /// provisional, whatever its inputs (E04-REQ-30).
    fn with_waiting(mut self, waiting: bool) -> Self {
        if waiting {
            self.full = false;
            self.reasons.insert(0, "waiting_split");
        }
        self
    }
}

/// PURE (E04-REQ-50): a price session more than [`PRICE_STALE_DAYS`] calendar days before
/// `today`, the day of the installation's zone; holidays and weekends count as any day. A date
/// that does not read is stale too.
pub fn session_is_stale(session: &str, today: jiff::civil::Date) -> bool {
    match jiff::civil::Date::strptime("%Y-%m-%d", session) {
        Ok(session) => session
            .until(today)
            .ok()
            .is_none_or(|span| i64::from(span.get_days()) > PRICE_STALE_DAYS),
        Err(_) => true,
    }
}

/// For whom a study is read, which says what is read beside its figures.
#[derive(Clone, Copy)]
pub(crate) enum Reading {
    /// With its notes and its waiting splits.
    Present,
    /// While a line moves: the waiting splits hatch that verdict too; the page keeps the notes.
    Preview,
    /// As it was: neither, they belong to the present.
    Earlier,
}

fn empty_judgment() -> Judgment {
    Judgment {
        estimated_high_eps: None,
        estimated_low_eps: None,
        projected_sales_growth_pct: None,
        projected_eps_growth_pct: None,
        judged_avg_high_pe: None,
        judged_avg_low_pe: None,
        forecast_low_option: ForecastLowOption::AvgLowPeTimesEps,
        recent_severe_low: None,
        present_full_year_dividend: None,
        ai_placed: Default::default(),
        excluded_years: Vec::new(),
        projection_start: Default::default(),
    }
}

fn checked_currency(currency: Option<&str>) -> Result<Option<String>, Refusal> {
    match currency.map(str::trim).filter(|c| !c.is_empty()) {
        None => Ok(None),
        Some(c) if c.len() == 3 && c.chars().all(|c| c.is_ascii_alphabetic()) => {
            Ok(Some(c.to_ascii_uppercase()))
        }
        Some(_) => Err(Refusal::InvalidCurrency),
    }
}

fn checked_name(name: Option<&str>) -> Result<Option<String>, Refusal> {
    match name.map(str::trim).filter(|n| !n.is_empty()) {
        None => Ok(None),
        Some(n) if n.chars().count() <= NAME_MAX && !n.chars().any(char::is_control) => {
            Ok(Some(n.to_string()))
        }
        Some(_) => Err(Refusal::InvalidName { max: NAME_MAX }),
    }
}

/// The latest price on the shares of now: a close is stored as traded, and one older than a split
/// in use (`splits`, oldest first) is on the old shares (story 8). The one reading of the study, the
/// list and the Portfolio page (E05-REQ-46).
pub(crate) fn price_on_new_shares(
    price: Option<Fact>,
    splits: &[steadyinvest_store::FeedSplit],
) -> Result<Option<Fact>, Refusal> {
    price
        .map(|mut p| {
            p.value = crate::rescale::after_day(splits, &p.period)
                .and_then(|f| crate::rescale::rescale(p.value, f))
                .ok_or_else(|| Refusal::Internal("a per-share figure does not fit".to_string()))?;
            Ok(p)
        })
        .transpose()
}

/// The latest revision of the latest period of a kind: price by session date, trailing earnings
/// by period.
pub(crate) fn latest(facts: &[Fact], kind: &str) -> Option<Fact> {
    facts
        .iter()
        .filter(|f| f.kind == kind)
        .max_by(|a, b| (&a.period, a.revision).cmp(&(&b.period, b.revision)))
        .cloned()
}

/// A figure typed by a member, or one from the provider.
fn source_of(fact: &Fact) -> Source {
    if fact.provider == TYPED {
        Source::Manual
    } else {
        Source::Provider
    }
}

fn provenance(fact: &Fact) -> Provenance {
    Provenance {
        source: source_of(fact),
        logical_version: u64::try_from(fact.revision).unwrap_or_default(),
        timestamp: steadyinvest_contract::Timestamp(fact.first_seen_at.to_string()),
        hash_of_dependencies: String::new(),
        ai_origin: None,
    }
}

/// A cell for the engine, with the tag a member gave it. A figure without a tag is trusted, EODHD
/// or typed, unless a plausibility check flags it (`suspicious`): only a suspicious figure without
/// a tag, a figure « to review » or a missing one keeps its gate open (E03-REQ-128, 132).
fn cell(fact: Option<&Fact>, tag: Option<&str>, suspicious: bool) -> Cell {
    Cell {
        value: fact.map(|f| Money::from(f.value)),
        source: fact.map_or(Source::Provider, source_of),
        freshness: Freshness::Current,
        review: match tag {
            Some("validated") => Review::Validated,
            Some("to_review") => Review::ToReview,
            _ if fact.is_some() && !suspicious => Review::Validated,
            _ => Review::None,
        },
        coverage: if fact.is_some() {
            Coverage::Present
        } else {
            Coverage::ToFill
        },
        provenance: fact.map(provenance).unwrap_or(Provenance {
            source: Source::Provider,
            logical_version: 0,
            timestamp: steadyinvest_contract::Timestamp(String::new()),
            hash_of_dependencies: String::new(),
            ai_origin: None,
        }),
        pending: None,
    }
}

/// The years of the form from the facts the study uses, each kind in its place.
pub(crate) fn years(stored: &StoredStudy) -> Vec<YearView> {
    let mut years: BTreeMap<i32, BTreeMap<&str, CellView>> = BTreeMap::new();
    for fact in stored.facts.iter().filter(|f| stored.used.contains(&f.id)) {
        let (Some(kind), Ok(year)) = (
            YEARLY_KINDS.iter().find(|k| **k == fact.kind),
            fact.period.parse::<i32>(),
        ) else {
            continue;
        };
        let earlier = stored
            .facts
            .iter()
            .filter(|f| f.kind == fact.kind && f.period == fact.period)
            .filter(|f| f.revision < fact.revision)
            .cloned()
            .collect();
        years.entry(year).or_default().insert(
            kind,
            CellView {
                fact: fact.clone(),
                tag: stored.tags.get(&fact.id).cloned(),
                earlier,
            },
        );
    }
    let Some(window) = window(&years) else {
        return Vec::new();
    };
    // A year of the window without any figure stays a row of missing figures (E03-REQ-125). The
    // year under way, which has its prices before its statements, follows the window as it is: it
    // has no sales or EPS to take part in a calculation, and its figures are typed there.
    let later: Vec<i32> = years.range(window.end() + 1..).map(|(y, _)| *y).collect();
    window
        .chain(later)
        .map(|year| {
            let mut cells = years.remove(&year).unwrap_or_default();
            YearView {
                year,
                cells: YEARLY_KINDS
                    .iter()
                    .map(|kind| (*kind, cells.remove(kind)))
                    .collect(),
            }
        })
        .collect()
}

/// The fiscal years that a study shows and calculates on, as the NAIC form does (owner decision of
/// 2026-12-21, E03-REQ-123, 124, 127): the last [`WINDOW_YEARS`], ending with the latest year that
/// has sales or EPS, never before the first one. Without sales or EPS, the last ten years that
/// hold a figure. The facts outside it stay stored and pinned (E03-REQ-126).
fn window<V>(years: &BTreeMap<i32, BTreeMap<&str, V>>) -> Option<std::ops::RangeInclusive<i32>> {
    let statements = || {
        years
            .iter()
            .filter(|(_, cells)| cells.contains_key("sales") || cells.contains_key("eps"))
            .map(|(year, _)| *year)
    };
    let (first, end) = match (statements().min(), statements().max()) {
        (Some(first), Some(end)) => (first, end),
        _ => {
            let end = *years.keys().next_back()?;
            (i32::MIN, end)
        }
    };
    Some(first.max(end.saturating_sub(WINDOW_YEARS - 1))..=end)
}

/// The first year for which a member may type a figure of `kind` (lead decision, review pass 2 of
/// story 3.10): a typed value is never stored where the study would not show it. Sales and EPS may
/// extend the window back up to ten years before its end (they move its start, as a later year
/// moves its end); any other figure, the first year of the window. `None` without a window: an
/// empty study takes any year.
pub(crate) fn first_typable_year(stored: &StoredStudy, kind: &str) -> Option<i32> {
    let mut years: BTreeMap<i32, BTreeMap<&str, ()>> = BTreeMap::new();
    for fact in stored.facts.iter().filter(|f| stored.used.contains(&f.id)) {
        let (Some(k), Ok(year)) = (
            YEARLY_KINDS.iter().find(|k| **k == fact.kind),
            fact.period.parse::<i32>(),
        ) else {
            continue;
        };
        years.entry(year).or_default().insert(k, ());
    }
    let window = window(&years)?;
    Some(if kind == "sales" || kind == "eps" {
        window.end().saturating_sub(WINDOW_YEARS - 1)
    } else {
        *window.start()
    })
}

/// The study in the shape of the engine's single construction path (`report::form`).
pub(crate) fn engine_study(stored: &StoredStudy, judgment: &Judgment, years: &[YearView]) -> Study {
    fn get<'a>(y: &'a YearView, kind: &str) -> Option<&'a CellView> {
        y.cells
            .iter()
            .find(|(k, _)| *k == kind)
            .and_then(|(_, c)| c.as_ref())
    }
    let flags = crate::plausibility::flags(years, &stored.interims, &judgment.excluded_years);
    let full = |y: &YearView, kind: &str| {
        let c = get(y, kind);
        let suspicious = flags.iter().any(|f| f.year == y.year && f.figure == kind);
        cell(
            c.map(|c| &c.fact),
            c.and_then(|c| c.tag.as_deref()),
            suspicious,
        )
    };
    let optional = |y: &YearView, kind: &str| get(y, kind).map(|_| full(y, kind));
    let mut study = Study::new(
        stored.id,
        Uuid::nil(),
        stored.symbol.clone(),
        stored.quote_currency.clone(),
        judgment.clone(),
        steadyinvest_contract::Timestamp(stored.created_at.to_string()),
    );
    study.company_name = stored.company_name.clone();
    study.rationale = stored.revision.rationale.clone();
    // E01-REQ-24 — the trailing twelve months start the projection in the statements' currency,
    // and not before the latest fiscal year ends.
    study.statement_currency = stored.statement_currency.clone();
    study.fiscal_year_end_month = fiscal_year_end_month(stored);
    // E01-REQ-30, 31 — the sales projection starts from the same basis as the earnings: the trailing
    // twelve months of sales, from the latest interim periods, measured in the provider's
    // statement currency.
    study.trailing_sales = trailing_sales(
        &stored.market_interims,
        stored.provider_statement_currency.as_deref(),
    );
    study.years = years
        .iter()
        .map(|y| YearData {
            year: y.year,
            sales: full(y, "sales"),
            eps: full(y, "eps"),
            high_price: full(y, "high_price"),
            low_price: full(y, "low_price"),
            dividend_per_share: optional(y, "dividend_per_share"),
            pre_tax_profit: optional(y, "pre_tax_profit"),
            book_value_per_share: optional(y, "book_value_per_share"),
        })
        .collect();
    study
}

/// The month the fiscal year ends, read on the interim periods the provider placed in fiscal years.
/// `None` without one.
fn fiscal_year_end_month(stored: &StoredStudy) -> Option<u8> {
    let periods: Vec<_> = stored
        .interims
        .iter()
        .map(|i| (i.fiscal_year, i.start, i.end))
        .collect();
    year_end_month(&periods)
}

/// PURE (E01-REQ-24): the month that ends the latest fiscal year the interim periods name, from
/// `(fiscal year, start, end)`. The day before the first later period starts, when one is stored:
/// a filer that publishes no fourth-quarter interim (its annual report covers it) is not read as
/// ending its year with its third quarter.
///
/// Otherwise twelve months after a year's first stored period starts — but that period is the
/// year's first only when its first interim is stored: three quarters may be Q1–Q3 (a filer
/// without a fourth-quarter interim) or Q2–Q4 (the first one missing), and the latter would read
/// a month too late, so that a good trailing twelve months would be taken for older than the
/// latest year and discarded. The rule, preferring never to discard a good trailing twelve months:
/// - when the latest year's periods already span twelve months, the end of its latest period;
/// - else, with an earlier fiscal year stored too, the EARLIEST of the years' twelve-months-on
///   ends, each counted from its own year (a year whose first interim is missing only reads
///   later), and never before the latest year's latest period ends — every stored year
///   missing its first interim still reads late, which the periods cannot tell;
/// - else, the latest year alone and short of twelve months, in doubt: `None`, and the start
///   compares the years alone.
pub(crate) fn year_end_month(
    periods: &[(Option<i32>, jiff::civil::Date, jiff::civil::Date)],
) -> Option<u8> {
    let year = periods.iter().filter_map(|p| p.0).max()?;
    let of_year = |y: i32| periods.iter().filter(move |p| p.0 == Some(y));
    let last_end = of_year(year).map(|p| p.2).max()?;
    let next_start = periods
        .iter()
        .filter(|p| p.0.is_none_or(|y| y > year) && p.1 > last_end)
        .map(|p| p.1)
        .min();
    // The day before twelve months after year `y`'s first stored period starts.
    let twelve_on = |y: i32| {
        of_year(y)
            .map(|p| p.1)
            .min()?
            .checked_add(jiff::Span::new().months(12))
            .ok()?
            .yesterday()
            .ok()
    };
    // A month counted from the January of year `y` (13 is the next January).
    let month_of =
        |d: jiff::civil::Date, y: i32| (i32::from(d.year()) - y) * 12 + i32::from(d.month());
    let month = match next_start {
        Some(start) => i32::from(start.yesterday().ok()?.month()),
        None if twelve_on(year).is_none_or(|d| d <= last_end) => i32::from(last_end.month()),
        None => {
            let years: std::collections::BTreeSet<i32> =
                periods.iter().filter_map(|p| p.0).collect();
            if years.len() < 2 {
                return None;
            }
            let earliest = years
                .iter()
                .filter_map(|&y| Some(month_of(twelve_on(y)?, y)))
                .min()?;
            (earliest.max(month_of(last_end, year)) - 1).rem_euclid(12) + 1
        }
    };
    u8::try_from(month).ok()
}

/// PURE (E01-REQ-30 to 32): the trailing twelve months of sales that the stored interim periods
/// give, by the rules of the trailing EPS (AD-4, `ingestion::interim::trailing_eps`): from the
/// latest period back, each ending the day before the next one starts, none to check, exactly
/// twelve months. `None` without a stored period; `currency` is the statements' currency the
/// periods were measured in.
///
/// The store keeps every shape a period was ever measured with: a third quarter measured over six
/// months while the second was missing stays beside its later three-month shape. A stored period
/// that overlaps one seen later is such a former shape, and is left out; two shapes of one period
/// seen together (which one fetch never gives) make it to check.
pub(crate) fn trailing_sales(
    periods: &[steadyinvest_store::StoredInterim],
    currency: Option<&str>,
) -> Option<steadyinvest_contract::TrailingSales> {
    use steadyinvest_contract::TrailingSales;
    let overlap = |a: &steadyinvest_store::StoredInterim, b: &steadyinvest_store::StoredInterim| {
        a.start <= b.end && b.start <= a.end
    };
    let current: Vec<&steadyinvest_store::StoredInterim> = periods
        .iter()
        .filter(|p| {
            !periods
                .iter()
                .any(|q| q.first_seen_at > p.first_seen_at && overlap(p, q))
        })
        .collect();
    let periods = current;
    let latest_end = periods.iter().map(|p| p.end).max()?;
    let mut window = Vec::new();
    let mut months = 0;
    let mut end = latest_end;
    while months < 12 {
        let mut ending = periods.iter().copied().filter(|p| p.end == end);
        let Some(period) = ending.next() else {
            return Some(TrailingSales::NotTwelveMonths);
        };
        if ending.next().is_some()
            || !matches!(period.measure.as_str(), "confirmed" | "same_rhythm")
        {
            return Some(TrailingSales::PeriodToCheck);
        }
        if period.months <= 0 {
            return Some(TrailingSales::NotTwelveMonths);
        }
        months += period.months;
        window.push(period);
        let Ok(before) = period.start.yesterday() else {
            break;
        };
        end = before;
    }
    if months != 12 {
        return Some(TrailingSales::NotTwelveMonths);
    }
    let Some(sum) = window
        .iter()
        .try_fold(Decimal::ZERO, |sum, p| sum.checked_add(p.sales))
    else {
        return Some(TrailingSales::PeriodToCheck);
    };
    let first = window.last()?;
    Some(TrailingSales::Measured {
        value: Money::from(sum),
        currency: currency.map(str::to_string),
        period_start: first.start.to_string(),
        period_end: latest_end.to_string(),
    })
}

/// The latest price and trailing earnings, described (AD-2: beside the judgments, never in them).
/// A stale price is marked aged on this read: the verdict's price gate is then open.
pub(crate) fn market_facts(
    price: Option<&Fact>,
    trailing: Option<&Fact>,
    price_stale: bool,
) -> MarketFacts {
    MarketFacts {
        price: price.map(|p| PriceFact {
            value: Money::from(p.value),
            currency: p.currency.clone(),
            provider: Some(p.provider.clone()),
            origin: PriceOrigin {
                source: Source::Provider,
                at: steadyinvest_contract::Timestamp(p.first_seen_at.to_string()),
                session_date: Some(p.period.clone()),
                freshness: Freshness::Current,
                aged: price_stale,
            },
        }),
        trailing_eps: trailing.and_then(|t| {
            let (start, end) = t.period.split_once('/')?;
            Some(TrailingEpsFact {
                value: Money::from(t.value),
                currency: t.currency.clone(),
                provider: t.provider.clone(),
                period_start: start.to_string(),
                period_end: end.to_string(),
                at: steadyinvest_contract::Timestamp(t.first_seen_at.to_string()),
            })
        }),
    }
}

/// The figures of the engine for a study, from one frame (E03-REQ-28).
#[derive(Debug, Clone)]
pub struct Figures {
    pub outputs: SsgOutputs,
    /// The integrity of the verdict of the same frame (E03-REQ-82).
    pub integrity: Integrity,
    /// The canonical yearly series of the same frame, for the chart (E03-REQ-83).
    pub series: Vec<CanonicalYear>,
    /// The inputs of that verdict that are not ✓ and fresh (E03-REQ-91).
    pub open_gates: Vec<OpenGate>,
    /// That verdict in the shape of a validated one, figures rounded to 6 decimals (E03-REQ-105).
    pub record: FrozenVerdict,
}

/// The figures of the engine for a study (E03-REQ-28): the facts the study uses, its judgments,
/// the latest price and trailing earnings. `None` when the facts cannot be brought into one frame.
///
/// PURE, and under the current method (E01-REQ-34): no start a validation recorded enters it, so
/// its `record` is the verdict the study would be validated with today — what the migration of the
/// validations made under an earlier method version needs (owner decision Q-C, 2026-12-23).
pub fn figures(
    stored: &StoredStudy,
    judgment: &Judgment,
    years: &[YearView],
    price: Option<&Fact>,
    trailing: Option<&Fact>,
    price_stale: bool,
    now: jiff::Timestamp,
) -> Option<Figures> {
    figures_from(
        stored,
        judgment,
        years,
        price,
        trailing,
        price_stale,
        now,
        None,
    )
}

/// [`figures`], the EPS projection starting from `start` when a validation recorded one
/// (E01-REQ-27).
#[allow(clippy::too_many_arguments)]
pub(crate) fn figures_from(
    stored: &StoredStudy,
    judgment: &Judgment,
    years: &[YearView],
    price: Option<&Fact>,
    trailing: Option<&Fact>,
    price_stale: bool,
    now: jiff::Timestamp,
    start: Option<&steadyinvest_contract::RecordedStart>,
) -> Option<Figures> {
    let mut study = engine_study(stored, judgment, years);
    study.recorded_start = start.cloned();
    let facts = market_facts(price, trailing, price_stale);
    match steadyinvest_report::form::build_frame(&study, &facts) {
        Ok(frame) => {
            let stamp = steadyinvest_contract::Timestamp(now.to_string());
            let record = steadyinvest_report::form::verdict_record(&study, &facts, &frame, &stamp);
            Some(Figures {
                outputs: frame.snapshot.outputs().clone(),
                integrity: Integrity::of(frame.snapshot.verdict()),
                open_gates: frame.snapshot.verdict().open_gates().to_vec(),
                record: steadyinvest_report::frozen::rounded(&record),
                series: frame.series,
            })
        }
        Err(e) => {
            tracing::warn!(study = %stored.id, error = %e, "the facts of a study do not form a frame");
            None
        }
    }
}

/// The verdict of a study frozen as a validation keeps it (E03-REQ-98, 99): only a Full verdict
/// of one frame (`report::form::freeze`), its figures rounded to 6 decimals. `None` when the
/// verdict is not full or the facts do not form a frame.
pub(crate) fn freeze(
    stored: &StoredStudy,
    judgment: &Judgment,
    years: &[YearView],
    price: Option<&Fact>,
    trailing: Option<&Fact>,
    price_stale: bool,
    now: jiff::Timestamp,
) -> Option<FrozenVerdict> {
    let study = engine_study(stored, judgment, years);
    let facts = market_facts(price, trailing, price_stale);
    let stamp = steadyinvest_contract::Timestamp(now.to_string());
    steadyinvest_report::form::freeze(&study, &facts, &stamp)
        .ok()
        .map(|v| steadyinvest_report::frozen::rounded(&v))
}

/// The currencies that apply to a study: the provider's quote currency wins over the one typed
/// for an empty study, which is given back; a study without its statement currency takes the
/// provider's.
pub(crate) fn currencies(stored: &mut StoredStudy) -> Option<String> {
    let typed = match stored.provider_quote_currency.clone() {
        Some(provider) if provider != stored.quote_currency => {
            Some(std::mem::replace(&mut stored.quote_currency, provider))
        }
        _ => None,
    };
    if stored.statement_currency.is_none() {
        stored.statement_currency = stored.provider_statement_currency.clone();
    }
    typed
}

impl Services {
    /// Create the study of a security, from the facts of its fetch or empty; or give the study it
    /// has (E03-REQ-16, 17, 19). Creating asks the provider nothing.
    pub async fn create_study(
        &self,
        caller: &Caller,
        request: &StudyRequest,
    ) -> Result<Opened, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        let symbol = checked_ticker(&request.ticker)?;
        let currency = checked_currency(request.currency.as_deref())?;
        let name = checked_name(request.company_name.as_deref())?;
        let judgment = serde_json::to_string(&empty_judgment())
            .map_err(|e| Refusal::Internal(e.to_string()))?;
        let new = NewStudy {
            symbol: &symbol,
            from_facts: !request.empty,
            quote_currency: currency.as_deref(),
            company_name: name.as_deref(),
            judgment: &judgment,
        };
        match self
            .store
            .create_study(&new, member, self.clock.now())
            .await?
        {
            Creation::Created(id) => {
                tracing::info!(study = %id, "a study is created");
                Ok(Opened { id, existed: false })
            }
            Creation::Existing(id) => Ok(Opened { id, existed: true }),
            Creation::UnknownSecurity => Err(Refusal::UnknownSecurity),
            Creation::NoCurrency => Err(Refusal::InvalidCurrency),
        }
    }

    /// Every study, with its state, its latest validation and who edits it now (E03-REQ-20).
    pub async fn studies(&self, caller: &Caller) -> Result<Vec<ListedStudy>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        let now = self.clock.now();
        let today = self.days().await?.of(now);
        let mut waiting = self.new_data_of_studies().await?;
        let lines = self.store.studies().await?;
        let mut listed = Vec::with_capacity(lines.len());
        for line in lines {
            // One study that does not calculate leaves its own cells empty, never the whole list;
            // a database that does not answer still fails it.
            let read = match self.line_now(&line, today, now).await {
                Ok(read) => Some(read),
                Err(Refusal::Internal(why)) => {
                    tracing::error!(study = %line.id, %why, "a study of the list is not calculated");
                    None
                }
                Err(refusal) => return Err(refusal),
            };
            let unreadable = read.is_none();
            let (validation, price, at_price) = read.unwrap_or_default();
            // A lock past its idle time has ended, recorded or not (E03-REQ-57).
            let editor = line
                .editor
                .as_ref()
                .filter(|e| e.last_input + crate::entry::IDLE > now)
                .map(|e| e.name.clone());
            listed.push(ListedStudy {
                new_data: waiting.remove(&line.id).unwrap_or_default(),
                line,
                validation,
                unreadable,
                editor,
                price,
                at_price,
            });
        }
        Ok(listed)
    }

    /// A line of the list now: its validation through the splits confirmed since, the latest price
    /// of its security, and the validation at that price (story 3.13), as the study page reads them.
    /// The Portfolio page reads the zone of a held security here too (E05-REQ-53).
    pub(crate) async fn line_now(
        &self,
        line: &steadyinvest_store::StudyLine,
        today: jiff::civil::Date,
        now: jiff::Timestamp,
    ) -> Result<LineNow, Refusal> {
        let steps = match &line.validation {
            Some(_) => crate::rescale::SplitStep::of(self.store.split_revisions(line.id).await?)
                .map_err(Refusal::Internal)?,
            None => Vec::new(),
        };
        let steps: Vec<&crate::rescale::SplitStep> = steps.iter().collect();
        let validation = match &line.validation {
            Some(v) => Some(crate::validation::ValidationView::of(
                v,
                &line.latest.judgment,
                line.latest.rationale.as_ref(),
                line.latest.facts.iter().map(|p| p.fact),
                &steps,
            )?),
            None => None,
        };
        let Some(mut stored) = self.store.study(line.id).await? else {
            return Ok((validation, None, None));
        };
        currencies(&mut stored);
        let (price, trailing) = self.present_market(&stored, now).await?;
        let stale = price
            .as_ref()
            .is_some_and(|p| session_is_stale(&p.period, today));
        let at_price = match &stored.validation {
            Some(v) => {
                let waiting = self
                    .store
                    .open_splits(Some(&stored.symbol), now)
                    .await?
                    .iter()
                    .any(OpenSplit::suspends);
                Some(validated_at_price(
                    &stored,
                    v,
                    &steps,
                    price.as_ref(),
                    trailing.as_ref(),
                    stale,
                    waiting,
                    now,
                )?)
            }
            None => None,
        };
        let latest = price.map(|p| LatestPrice {
            typed_by: (p.provider == TYPED).then(|| p.author.clone().unwrap_or_default()),
            session: p.period,
            stale,
        });
        Ok((validation, latest, at_price))
    }

    /// A study for reading, with the figures the server calculates (E03-REQ-21 to 28).
    pub async fn study(&self, caller: &Caller, id: Uuid) -> Result<StudyView, Refusal> {
        let member = caller.allowed(Permission::ReadStudies)?;
        let (stored, typed_currency) = match caller {
            Caller::Member(_) => self.stored_study(id).await?,
            Caller::Agent(_) => self.study_untouched(id).await?,
        };
        let judgment: Judgment = serde_json::from_str(&stored.revision.judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of study {id}: {e}")))?;
        self.view(member, stored, judgment, typed_currency).await
    }

    /// The study as stored, read with these judgments: its own, or those of a preview that is
    /// never stored (E03-REQ-87).
    pub(crate) async fn view(
        &self,
        member: &Member,
        stored: StoredStudy,
        judgment: Judgment,
        typed_currency: Option<String>,
    ) -> Result<StudyView, Refusal> {
        let now = self.clock.now();
        self.view_at(
            member,
            stored,
            judgment,
            typed_currency,
            now,
            Reading::Present,
        )
        .await
    }

    /// The study read at the moment `now`: the present one, or the time of an earlier revision
    /// (E03-REQ-114), against which its price is fresh or stale.
    pub(crate) async fn view_at(
        &self,
        member: &Member,
        stored: StoredStudy,
        judgment: Judgment,
        typed_currency: Option<String>,
        now: jiff::Timestamp,
        reading: Reading,
    ) -> Result<StudyView, Refusal> {
        // A large future, read on every entry: on the heap, so that a debug build keeps room on
        // the stack of a thread (a test overflowed its 2 MB in CI, review of #335).
        Box::pin(self.view_at_unboxed(member, stored, judgment, typed_currency, now, reading)).await
    }

    async fn view_at_unboxed(
        &self,
        member: &Member,
        stored: StoredStudy,
        judgment: Judgment,
        typed_currency: Option<String>,
        now: jiff::Timestamp,
        reading: Reading,
    ) -> Result<StudyView, Refusal> {
        let years = years(&stored);
        // The revisions that moved the study to new shares, up to the one read (story 8).
        let steps = crate::rescale::SplitStep::of(self.store.split_revisions(stored.id).await?)
            .map_err(Refusal::Internal)?;
        let steps: Vec<&crate::rescale::SplitStep> = steps
            .iter()
            .filter(|s| s.number <= stored.revision.number)
            .collect();
        // The review and what waits belong to the present: an earlier revision is read as it was.
        let (review, held, new_data) = match reading {
            Reading::Present | Reading::Preview => {
                let record = self.store.review_record(stored.id).await?;
                let review = crate::review::walk(&record).map_err(Refusal::Internal)?;
                let new_data =
                    crate::new_data::of_study(&stored, &crate::review::declined(&record));
                let held = match review.start {
                    Some(start) => {
                        let before = self
                            .store
                            .revision_state(stored.id, start - 1)
                            .await?
                            .map(|r| r.facts)
                            .unwrap_or_default();
                        let later: Vec<&crate::rescale::SplitStep> =
                            steps.iter().copied().filter(|s| s.number > start).collect();
                        let held = crate::review::held(&stored, &record, start, &before, &later)
                            .ok_or_else(|| {
                                Refusal::Internal("a held figure does not fit".to_string())
                            })?;
                        Some(held)
                    }
                    None => None,
                };
                (review, held, new_data)
            }
            Reading::Earlier => Default::default(),
        };
        let confirmed = held.as_ref().unwrap_or(&stored);
        let confirmed_years = match &held {
            Some(held) => crate::studies::years(held),
            None => years.clone(),
        };
        // A close older than a split in use reads on the new shares (story 8); an earlier revision
        // reads its price and trailing EPS as they were, beside the judgments of its time.
        let (price, trailing_eps) = match reading {
            Reading::Present | Reading::Preview => self.present_market(&stored, now).await?,
            Reading::Earlier => (
                latest(&stored.facts, "price"),
                latest(&stored.facts, "trailing_eps"),
            ),
        };
        let days = self.days().await?;
        let today = days.of(now);
        let price_stale = price
            .as_ref()
            .is_some_and(|p| session_is_stale(&p.period, today));
        let figures = figures(
            confirmed,
            &judgment,
            &confirmed_years,
            price.as_ref(),
            trailing_eps.as_ref(),
            price_stale,
            now,
        );
        let (outputs, integrity, series, open_gates, record) = match figures {
            Some(f) => (
                Some(f.outputs),
                Some(f.integrity),
                f.series,
                f.open_gates,
                Some(f.record),
            ),
            None => (None, None, Vec::new(), Vec::new(), None),
        };
        let validation = match &stored.validation {
            Some(v) => Some(crate::validation::ValidationView::of_judgment(
                v,
                &judgment,
                stored.revision.rationale.as_ref(),
                stored.used.iter().copied(),
                &steps,
            )?),
            None => None,
        };
        let folded = self.store.folded(member.id, stored.id).await?;
        let editing = stored
            .editor
            .as_ref()
            .is_some_and(|e| e.member == member.id);
        let bases = crate::entry::bases(&stored.revision.basis)?;
        let notes = match reading {
            Reading::Present => self.notes_of(member, stored.id).await?,
            Reading::Preview | Reading::Earlier => Vec::new(),
        };
        let open_splits = match reading {
            Reading::Present | Reading::Preview => {
                self.store.open_splits(Some(&stored.symbol), now).await?
            }
            Reading::Earlier => Vec::new(),
        };
        let last_update = match reading {
            Reading::Present | Reading::Preview => self.last_update_of(&stored.symbol).await?,
            Reading::Earlier => crate::LastUpdate::default(),
        };
        let suspended = open_splits.iter().any(OpenSplit::suspends);
        // E03-REQ-183 — the validation at the latest price, from the computation of the list.
        let validated_at_price = match (&stored.validation, reading) {
            // A line of the bar: when it does not calculate, the study still opens without it.
            (Some(v), Reading::Present | Reading::Preview) => validated_at_price(
                &stored,
                v,
                &steps,
                price.as_ref(),
                trailing_eps.as_ref(),
                price_stale,
                suspended,
                now,
            )
            .inspect_err(|why| {
                tracing::error!(study = %stored.id, %why, "the validation is not read at the price")
            })
            .ok(),
            _ => None,
        };
        // E03-REQ-206, 213 — whether the page offers « Delete the study »; the server decides again.
        let may_delete = matches!(reading, Reading::Present | Reading::Preview)
            && member.may(Permission::DeleteStudies)
            && steadyinvest_store::may_delete(
                member.deleter(),
                stored.created_by_id,
                stored.validation.is_some(),
            );
        let flags = crate::plausibility::flags(&years, &stored.interims, &judgment.excluded_years);
        let integrity =
            integrity.map(|i| i.with_review(review.unfinished()).with_waiting(suspended));
        Ok(StudyView {
            stored,
            judgment,
            years,
            price,
            trailing_eps,
            outputs,
            integrity,
            series,
            price_stale,
            folded,
            editing,
            may_delete,
            bases,
            typed_currency,
            open_gates,
            flags,
            record,
            validation,
            validated_at_price,
            notes,
            open_splits,
            last_update,
            new_data,
            unknown_zone: days.unknown,
            review,
            held,
        })
    }

    /// The latest price and trailing EPS of a study as the present reads them. A close is stored as
    /// traded: one older than a split in use is on the old shares, and reads on the new ones (story
    /// 8). A trailing EPS follows `trailing_on_new_shares`: divided when taken on or before a split's
    /// day, left out when taken after it but before its confirmation (review of #335).
    pub(crate) async fn present_market(
        &self,
        stored: &StoredStudy,
        now: jiff::Timestamp,
    ) -> Result<(Option<Fact>, Option<Fact>), Refusal> {
        let splits = self.store.splits_in_use(&stored.symbol, now).await?;
        let price = price_on_new_shares(latest(&stored.facts, "price"), &splits)?;
        let mut trailing_eps = latest(&stored.facts, "trailing_eps");
        if let Some(t) = trailing_eps.take() {
            let decided = self.store.decided_splits(&stored.symbol, now).await?;
            let read =
                crate::rescale::trailing_on_new_shares(t.value, t.first_seen_at, &decided)
                    .ok_or_else(|| Refusal::Internal("a trailing EPS does not fit".to_string()))?;
            trailing_eps = read.map(|value| Fact { value, ..t });
        }
        Ok((price, trailing_eps))
    }

    /// A study as stored, in the currencies that apply: when a fetch describes the security, the
    /// provider's quote currency wins over the one typed for an empty study, and the typed one is
    /// given back so that the page says so (lead decision of 2026-12-18). A study without its
    /// statement currency takes the provider's.
    pub(crate) async fn stored_study(
        &self,
        id: Uuid,
    ) -> Result<(StoredStudy, Option<String>), Refusal> {
        // The lock that a read shows has had input within the idle time (E03-REQ-57).
        self.store.release_idle(id, self.lock_time()).await?;
        let mut stored = self.store.study(id).await?.ok_or(Refusal::UnknownStudy)?;
        let typed = currencies(&mut stored);
        Ok((stored, typed))
    }

    /// The study as stored, for a reader that writes nothing (E07, INV-13): a lock past its idle
    /// time has ended, and the next reading by a member records it.
    pub(crate) async fn study_untouched(
        &self,
        id: Uuid,
    ) -> Result<(StoredStudy, Option<String>), Refusal> {
        let now = self.clock.now();
        let mut stored = self.store.study(id).await?.ok_or(Refusal::UnknownStudy)?;
        stored.editor = stored
            .editor
            .filter(|e| e.last_input + crate::entry::IDLE > now);
        let typed = currencies(&mut stored);
        Ok((stored, typed))
    }

    /// Keep a section folded or open for this member (E03-REQ-22).
    pub async fn fold(
        &self,
        caller: &Caller,
        id: Uuid,
        section: i16,
        folded: bool,
    ) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::FoldSections)?.id;
        if !SECTIONS.contains(&section) {
            return Err(Refusal::UnknownSection);
        }
        self.store.study(id).await?.ok_or(Refusal::UnknownStudy)?;
        Ok(self.store.set_fold(member, id, section, folded).await?)
    }

    /// "Refresh price" (E03-REQ-27): the run of kind "one" of the study's security, awaited up to
    /// the wait of a request (E04-REQ-105, 106). One security is updated one way: its split feed,
    /// then its closes since the latest stored session, with the pause, the budget and the log of
    /// every run. The study does not change.
    pub async fn refresh_price(
        &self,
        caller: &Caller,
        id: Uuid,
    ) -> Result<crate::OneUpdate, Refusal> {
        let member = caller.allowed(Permission::UpdateSecurities)?.id;
        let (stored, _) = self.stored_study(id).await?;
        let security = self.store.job().securities_to_update().await?;
        let security = security.into_iter().find(|s| s.symbol == stored.symbol);
        // An archived study leaves the updates unless its security is followed or held
        // (E03-REQ-195): its price is not refreshed, and the refusal says why.
        let security = match (security, &stored.archived) {
            (Some(security), _) => security,
            (None, Some(_)) => return Err(Refusal::StudyArchived),
            (None, None) => return Err(Refusal::UnknownSecurity),
        };
        self.update_security(member, [security.id].into()).await
    }
}

#[cfg(test)]
mod tests {
    /// A stored interim period: `(start, end)`, months, sales, its measure, its fiscal year.
    fn interim(
        start: &str,
        end: &str,
        months: i32,
        sales: i64,
        measure: &str,
        fiscal_year: Option<i32>,
    ) -> steadyinvest_store::StoredInterim {
        steadyinvest_store::StoredInterim {
            start: start.parse().unwrap(),
            end: end.parse().unwrap(),
            revision: 1,
            months,
            sales: rust_decimal::Decimal::from(sales),
            net_profit: rust_decimal::Decimal::ONE,
            shares: None,
            currency: None,
            measure: measure.to_string(),
            fiscal_year,
            first_seen_at: jiff::Timestamp::UNIX_EPOCH,
        }
    }

    /// Quarters of 2025 (confirmed) and of 2026 (same rhythm): the last four sell 420, 430, 440
    /// and 450.
    fn quarters() -> Vec<steadyinvest_store::StoredInterim> {
        vec![
            interim("2025-01-01", "2025-03-31", 3, 390, "confirmed", Some(2025)),
            interim("2025-04-01", "2025-06-30", 3, 400, "confirmed", Some(2025)),
            interim("2025-07-01", "2025-09-30", 3, 410, "confirmed", Some(2025)),
            interim("2025-10-01", "2025-12-31", 3, 420, "confirmed", Some(2025)),
            interim("2026-01-01", "2026-03-31", 3, 430, "same_rhythm", None),
            interim("2026-04-01", "2026-06-30", 3, 440, "same_rhythm", None),
            interim("2026-07-01", "2026-09-30", 3, 450, "same_rhythm", None),
        ]
    }

    /// E01-REQ-30, 31 — the trailing twelve months of sales, from the stored periods.
    #[test]
    fn the_trailing_sales_add_up_the_latest_twelve_months() {
        use super::trailing_sales;
        use steadyinvest_contract::{Money, TrailingSales};
        let measured = |value: i64, from: &str, to: &str, currency: Option<&str>| {
            Some(TrailingSales::Measured {
                value: Money::from(rust_decimal::Decimal::from(value)),
                currency: currency.map(str::to_string),
                period_start: from.to_string(),
                period_end: to.to_string(),
            })
        };
        assert_eq!(
            trailing_sales(&quarters(), Some("USD")),
            measured(1740, "2025-10-01", "2026-09-30", Some("USD"))
        );
        // LVMH's half-years, in millions of euros (the figures of `interim.rs`).
        let lvmh = [
            interim(
                "2025-01-01",
                "2025-06-30",
                6,
                39_810,
                "confirmed",
                Some(2025),
            ),
            interim(
                "2025-07-01",
                "2025-12-31",
                6,
                40_997,
                "confirmed",
                Some(2025),
            ),
            interim("2026-01-01", "2026-06-30", 6, 38_644, "same_rhythm", None),
        ];
        assert_eq!(
            trailing_sales(&lvmh, None),
            measured(79_641, "2025-07-01", "2026-06-30", None)
        );
        // The order the store gives does not matter.
        let mut reversed = quarters();
        reversed.reverse();
        assert_eq!(
            trailing_sales(&reversed, None),
            measured(1740, "2025-10-01", "2026-09-30", None)
        );
    }

    /// E01-REQ-32 — periods that give no trailing twelve months of sales, and why.
    #[test]
    fn the_trailing_sales_say_why_they_cannot_serve() {
        use super::trailing_sales;
        use steadyinvest_contract::TrailingSales;
        assert_eq!(trailing_sales(&[], Some("USD")), None);
        // The last quarter looks added up since the start of the year.
        let mut cumulative = quarters();
        cumulative[6].measure = "looks_cumulative".to_string();
        assert_eq!(
            trailing_sales(&cumulative, None),
            Some(TrailingSales::PeriodToCheck)
        );
        // A period inside the window that does not add up to its year.
        let mut not_adding = quarters();
        not_adding[3].measure = "does_not_add_up".to_string();
        assert_eq!(
            trailing_sales(&not_adding, None),
            Some(TrailingSales::PeriodToCheck)
        );
        // …but one before the window does not matter.
        let mut older = quarters();
        older[0].measure = "does_not_add_up".to_string();
        assert!(matches!(
            trailing_sales(&older, None),
            Some(TrailingSales::Measured { .. })
        ));
        // Nine months only.
        assert_eq!(
            trailing_sales(&quarters()[4..], None),
            Some(TrailingSales::NotTwelveMonths)
        );
        // Three quarters and a half-year: fifteen months.
        let fifteen = [
            interim("2025-01-01", "2025-06-30", 6, 800, "confirmed", Some(2025)),
            interim("2025-07-01", "2025-09-30", 3, 410, "confirmed", Some(2025)),
            interim("2025-10-01", "2025-12-31", 3, 420, "confirmed", Some(2025)),
            interim("2026-01-01", "2026-03-31", 3, 430, "same_rhythm", None),
        ];
        assert_eq!(
            trailing_sales(&fifteen, None),
            Some(TrailingSales::NotTwelveMonths)
        );
        // A gap: no fourth-quarter interim, the first quarter of the next year starts after it.
        let gap = [
            interim("2025-01-01", "2025-03-31", 3, 390, "confirmed", Some(2025)),
            interim("2025-04-01", "2025-06-30", 3, 400, "confirmed", Some(2025)),
            interim("2025-07-01", "2025-09-30", 3, 410, "confirmed", Some(2025)),
            interim("2026-01-01", "2026-03-31", 3, 430, "same_rhythm", None),
        ];
        assert_eq!(
            trailing_sales(&gap, None),
            Some(TrailingSales::NotTwelveMonths)
        );
        // One period measured twice with other dates in one fetch: which one holds cannot be told.
        let mut twice = quarters();
        twice.push(interim(
            "2026-04-01",
            "2026-09-30",
            6,
            890,
            "same_rhythm",
            None,
        ));
        assert_eq!(
            trailing_sales(&twice, None),
            Some(TrailingSales::PeriodToCheck)
        );
        // Review of story 7 — the third quarter measured over six months while the second was
        // missing, then again over three months once it came: the former shape is left out.
        let later = jiff::Timestamp::UNIX_EPOCH + jiff::SignedDuration::from_hours(24);
        let mut remeasured = quarters();
        for p in remeasured.iter_mut().skip(5) {
            p.first_seen_at = later;
        }
        remeasured.push(interim(
            "2026-04-01",
            "2026-09-30",
            6,
            860,
            "same_rhythm",
            None,
        ));
        assert_eq!(
            trailing_sales(&remeasured, None),
            Some(TrailingSales::Measured {
                value: steadyinvest_contract::Money::from(rust_decimal::Decimal::from(1740)),
                currency: None,
                period_start: "2025-10-01".to_string(),
                period_end: "2026-09-30".to_string(),
            })
        );
        // A former end a few days off (02.10, corrected to 30.09) does not become the latest.
        let mut corrected = quarters();
        corrected[6].first_seen_at = later;
        corrected.push(interim(
            "2026-07-01",
            "2026-10-02",
            3,
            455,
            "same_rhythm",
            None,
        ));
        assert!(matches!(
            trailing_sales(&corrected, None),
            Some(TrailingSales::Measured { period_end, .. }) if period_end == "2026-09-30"
        ));
    }

    fn period(
        year: Option<i32>,
        start: &str,
        end: &str,
    ) -> (Option<i32>, jiff::civil::Date, jiff::civil::Date) {
        (year, start.parse().unwrap(), end.parse().unwrap())
    }

    /// E01-REQ-24 — the month that ends the fiscal year, without a fourth-quarter interim.
    #[test]
    fn the_fiscal_year_ends_where_the_next_one_starts() {
        use super::year_end_month;
        // A US filer: three quarters of 2025, no Q4 interim, then Q1 2026 after the last
        // published year.
        let us = [
            period(Some(2025), "2025-01-01", "2025-03-31"),
            period(Some(2025), "2025-04-01", "2025-06-30"),
            period(Some(2025), "2025-07-01", "2025-09-30"),
            period(None, "2026-01-01", "2026-03-31"),
        ];
        assert_eq!(year_end_month(&us), Some(12));
        // Without a later period, the year alone and short of twelve months: Q1–Q3 or Q2–Q4, in
        // doubt — the years alone are compared.
        assert_eq!(year_end_month(&us[..3]), None);
        // With an earlier year stored: twelve months after the first period.
        let us_two_years = [
            period(Some(2024), "2024-01-01", "2024-03-31"),
            period(Some(2024), "2024-04-01", "2024-06-30"),
            period(Some(2024), "2024-07-01", "2024-09-30"),
            us[0],
            us[1],
            us[2],
        ];
        assert_eq!(year_end_month(&us_two_years), Some(12));
        // A fiscal year ending in January (a retailer): Q1 from February.
        let retail = [
            period(Some(2025), "2024-02-01", "2024-04-30"),
            period(Some(2025), "2024-05-01", "2024-07-31"),
            period(Some(2025), "2024-08-01", "2024-10-31"),
            period(Some(2025), "2024-11-01", "2025-01-31"),
        ];
        assert_eq!(year_end_month(&retail), Some(1));
        // Half-years to June.
        let halves = [
            period(Some(2025), "2024-07-01", "2024-12-31"),
            period(Some(2025), "2025-01-01", "2025-06-30"),
            period(None, "2025-07-01", "2025-12-31"),
        ];
        assert_eq!(year_end_month(&halves), Some(6));
        // One period alone: its year's first or not, in doubt.
        assert_eq!(
            year_end_month(&[period(Some(2025), "2025-04-01", "2025-06-30")]),
            None
        );
        // A year alone that spans twelve months ends with its latest period.
        assert_eq!(year_end_month(&retail), Some(1));
        assert_eq!(
            year_end_month(&[period(None, "2026-01-01", "2026-03-31")]),
            None
        );
    }

    /// E01-REQ-24 — the latest published year lacks its first interim: a June year end with only
    /// Q2–Q4 of 2025 stored is not read as ending in September, which would take a trailing
    /// twelve months to June 2025 for older than the latest year and discard it.
    #[test]
    fn a_year_without_its_first_interim_is_not_read_as_ending_later() {
        use super::year_end_month;
        let june = [
            period(Some(2025), "2024-10-01", "2024-12-31"),
            period(Some(2025), "2025-01-01", "2025-03-31"),
            period(Some(2025), "2025-04-01", "2025-06-30"),
        ];
        // Alone: in doubt, the years alone are compared.
        assert_eq!(year_end_month(&june), None);
        // With the previous year whole, its first interim gives the month.
        let with_2024 = [
            period(Some(2024), "2023-07-01", "2023-09-30"),
            period(Some(2024), "2023-10-01", "2023-12-31"),
            period(Some(2024), "2024-01-01", "2024-03-31"),
            period(Some(2024), "2024-04-01", "2024-06-30"),
            june[0],
            june[1],
            june[2],
        ];
        assert_eq!(year_end_month(&with_2024), Some(6));
    }

    #[test]
    fn only_a_validation_before_ssg_1_7_0_reads_from_the_trend_line_of_its_rule() {
        assert!(super::before_recorded_starts("ssg-1.6.0"));
        assert!(super::before_recorded_starts("ssg-1.3.2"));
        assert!(super::before_recorded_starts("unknown"));
        assert!(!super::before_recorded_starts("ssg-1.7.0"));
        assert!(!super::before_recorded_starts("ssg-1.10.0"));
        assert!(!super::before_recorded_starts("ssg-2.0.0"));
    }

    use super::*;
    use jiff::civil::date;

    /// E04-REQ-50 — 7 calendar days are fresh, 8 stale, holidays and weekends counted as any day:
    /// the closes of 25 and 24 December, read on 1 January.
    #[test]
    fn a_session_is_stale_after_seven_calendar_days() {
        let new_year = date(2027, 1, 1);
        assert!(
            !session_is_stale("2026-12-25", new_year),
            "7 days, over Christmas"
        );
        assert!(session_is_stale("2026-12-24", new_year), "8 days");
        assert!(!session_is_stale("2026-12-24", date(2026, 12, 31)));
        assert!(!session_is_stale("2027-01-01", new_year), "today");
        assert!(
            !session_is_stale("2027-01-02", new_year),
            "a session after today"
        );
        assert!(session_is_stale("not a date", new_year));
    }
}
