//! The study PDF of the web application (E03-REQ-117 to 122): the header, the verdict as the
//! verdict bar shows it, the state of the study, its open concerns, sections 1 to 5 of the form,
//! the judgments and the yearly figures with their tags.
//!
//! The figures come from the SINGLE construction path [`crate::form::build_frame`], the frame of
//! the screen; every word from the catalogue ([`Words`]), most of them the screen's own texts, so
//! the PDF says what the page says, in the reader's language and number format. A text a member
//! typed is printed as plain text ([`crate::pdf::plain`]).

use std::collections::BTreeMap;

use jiff::civil::Date;
use rust_decimal::Decimal;
use steadyinvest_contract::{
    Cell, ForecastLowOption, FrozenCriterion, MarketFacts, Money, Review, Source, Study, Timestamp,
};
use steadyinvest_core::method::USABLE_YEARS_FLOOR;
use steadyinvest_core::normalize::CanonicalYear;
use steadyinvest_core::rounding::{DisplayField, round_for_display};
use steadyinvest_core::ssg::{
    EstimateSource, NoStart, PricePosition, ProjectionStart, StartFallback, StartPoint, Trend,
    UpsideDownside, Zone,
};

use crate::form::{StudyFrame, build_frame, integrity, verdict_record};
use crate::pdf::{
    BoxFill, COLS8, COLS9, Doc, EM_DASH, Entry, FONT, Ink, LINE_H, NumberStyle, PricePlace,
    SECTION_H, Total, ZONEBAR_H_RESERVE, carries_judged, column_total, gray, header_room, judged,
    plain, price_place,
};
use crate::words::{Say, Words};

/// Where a study stands against its validation (E03-REQ-101, 121).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudyState {
    /// Never validated.
    Draft,
    /// Unchanged since its latest validation, by `by` on `on`.
    Validated { by: String, on: Date },
    /// Changed since the validation that `by` made on `on`; `changed_by` wrote the latest
    /// revision, on `changed_on`.
    Changed {
        by: String,
        on: Date,
        changed_by: String,
        changed_on: Date,
    },
}

/// The latest validation read again under a later method (E01-REQ-38 to 41).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reread {
    /// The method, such as `1.8.0`.
    pub method: String,
    pub on: Date,
    /// The forecast range moved (E01-REQ-40).
    pub moved: bool,
    /// The bounds kept, then in force; `None` when a verdict has no range.
    pub range: Option<RangeMove>,
    /// The parts of the verdict, beside the range, that the reading changed, as the keys of
    /// `other_changes` (`quality`, `zone`, `ratio`, …).
    pub others: Vec<String>,
    /// The member who confirmed the moved range, and the day.
    pub confirmed: Option<(String, Date)>,
}

/// The four bounds of the range kept at a validation, then those in force (E01-REQ-40).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeMove {
    pub low_from: rust_decimal::Decimal,
    pub low_to: rust_decimal::Decimal,
    pub buy_from: rust_decimal::Decimal,
    pub buy_to: rust_decimal::Decimal,
    pub hold_from: rust_decimal::Decimal,
    pub hold_to: rust_decimal::Decimal,
    pub high_from: rust_decimal::Decimal,
    pub high_to: rust_decimal::Decimal,
}

/// An open concern (E03-REQ-122): its author, its day and its text as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Concern {
    pub author: String,
    pub on: Date,
    pub text: String,
}

/// Who set a judgment, and on which day (E03-REQ-50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setter {
    pub name: String,
    pub on: Date,
}

/// What the PDF of a study shows beside the study itself.
#[derive(Debug, Clone, Copy)]
pub struct StudyPdf<'a> {
    pub study: &'a Study,
    pub facts: &'a MarketFacts,
    /// The reader's number format (E03-REQ-120).
    pub numbers: NumberStyle,
    pub exchange: Option<&'a str>,
    pub statement_currency: Option<&'a str>,
    pub created_by: &'a str,
    pub created_on: Date,
    pub state: &'a StudyState,
    /// The open concerns, oldest first.
    pub concerns: &'a [Concern],
    /// Who set each judgment, by the field's name (`judged_avg_high_pe` …).
    pub setters: &'a BTreeMap<String, Setter>,
    /// A split of the security awaits confirmation: the verdict is provisional (E04-REQ-30).
    pub waiting_split: bool,
    /// A review of new data is unfinished: the verdict stays on the facts accepted before it,
    /// provisional (E04-REQ-77).
    pub under_review: bool,
    /// The latest validation was read again under the current method (E01-REQ-38).
    pub reread: Option<&'a Reread>,
    /// The number of the revision printed, and the day it is printed: each page's footer names
    /// them beside its number.
    pub revision: u64,
    pub printed_on: Date,
    /// The saved time zone that the server does not know: its days, the day printed included, are
    /// counted in Europe/Zurich, and the PDF says so.
    pub unknown_zone: Option<&'a str>,
    /// The figures typed by hand, in the order of the annex, with their authors (E03-REQ-140).
    pub typed: &'a [Typed],
    /// The tag each member gave a figure, by year and kind (`sales` …): a trusted figure has none
    /// (E03-REQ-128, 142). `None`: the review of each cell says it.
    pub tags: Option<&'a BTreeMap<(i32, String), Review>>,
    /// The figures that a plausibility check flags and that no member answered yet, by year and
    /// kind: marked « ! » in the annex, so that they never look trusted (E03-REQ-129, 140).
    pub suspicious: &'a [(i32, String)],
    /// The reader's choice for the growth chart (story 3.11, E03-REQ-147): sales on a left axis
    /// and the per-share values on a right one; `false`, one shared semi-log axis.
    pub separate_axes: bool,
}

/// A figure typed by hand: its kind (`sales`, `eps` …), its year and the member who typed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed {
    pub figure: String,
    pub year: i32,
    pub author: String,
}

/// A day as `dd.mm.yyyy` (E03-REQ-120).
pub fn day(date: Date) -> String {
    format!("{:02}.{:02}.{:04}", date.day(), date.month(), date.year())
}

/// A session date as stored (`2026-12-15`) as `dd.mm.yyyy`; as given when it does not read.
fn session_day(session: &str) -> String {
    Date::strptime("%Y-%m-%d", session).map_or_else(|_| session.to_string(), day)
}

// The hues of the three zones (screens, section 1), Okabe-Ito, and the darker edge of hold that
// keeps 3:1 on white; outside the zones, a grey: no sign by colour.
const BUY_HUE: Ink = [0.0, 0.620, 0.451];
const HOLD_HUE: Ink = [0.902, 0.624, 0.0];
const HOLD_EDGE: Ink = [0.702, 0.478, 0.0];
const SELL_HUE: Ink = [0.835, 0.369, 0.0];
const NO_HUE: Ink = gray(0.55);

/// The numeric judgments, in the order of the screen, with how each is shown.
const JUDGMENTS: [(&str, DisplayField, bool); 8] = [
    ("projected_sales_growth_pct", DisplayField::Percent, true),
    ("projected_eps_growth_pct", DisplayField::Percent, true),
    ("judged_avg_high_pe", DisplayField::PeRatio, false),
    ("judged_avg_low_pe", DisplayField::PeRatio, false),
    ("estimated_high_eps", DisplayField::PerShare, false),
    ("estimated_low_eps", DisplayField::PerShare, false),
    ("recent_severe_low", DisplayField::Price, false),
    ("present_full_year_dividend", DisplayField::PerShare, false),
];

/// The judgment `field` of a study.
fn judgment_value(study: &Study, field: &str) -> Option<Money> {
    let j = &study.judgment;
    match field {
        "projected_sales_growth_pct" => j.projected_sales_growth_pct,
        "projected_eps_growth_pct" => j.projected_eps_growth_pct,
        "judged_avg_high_pe" => j.judged_avg_high_pe,
        "judged_avg_low_pe" => j.judged_avg_low_pe,
        "estimated_high_eps" => j.estimated_high_eps,
        "estimated_low_eps" => j.estimated_low_eps,
        "recent_severe_low" => j.recent_severe_low,
        "present_full_year_dividend" => j.present_full_year_dividend,
        _ => None,
    }
}

/// The catalogue's id of a judgment's name (`study-j-judged-avg-high-pe` …).
fn judgment_name(field: &str) -> String {
    format!("study-j-{}", field.replace('_', "-"))
}

fn option_id(option: ForecastLowOption) -> &'static str {
    match option {
        ForecastLowOption::AvgLowPeTimesEps => "study-j-option-a",
        ForecastLowOption::AvgLowPriceLast5y => "study-j-option-b",
        ForecastLowOption::RecentSevereLow => "study-j-option-c",
        ForecastLowOption::DividendSupported => "study-j-option-d",
    }
}

/// The catalogue's id of a starting point's name (E01-REQ-23).
pub(crate) fn start_id(start: steadyinvest_contract::ProjectionStart) -> &'static str {
    use steadyinvest_contract::ProjectionStart as P;
    match start {
        P::TrailingTwelveMonths => "study-j-start-ttm",
        P::LatestFiscalYear => "study-j-start-fiscal",
        P::TrendLine => "study-j-start-line",
    }
}

/// Render the PDF of a study (E03-REQ-117 to 122). Read-only and deterministic: the same input
/// and the same catalogue give the same bytes. A study whose facts do not form a frame still
/// gives its header, state, concerns, judgments and figures, and says that its figures cannot be
/// calculated.
pub fn render_study_pdf(input: &StudyPdf<'_>, words: &dyn Words) -> Vec<u8> {
    let say = Say(words);
    let study = input.study;
    let nf = input.numbers;
    let frame = build_frame(study, input.facts).ok();
    let mut doc = Doc::new(say);
    doc.stamp(&day(input.printed_on), &input.revision.to_string());

    header(&mut doc, input, say);
    match &frame {
        Some(frame) => verdict(&mut doc, input, frame, say),
        None => {
            doc.line(&say.t("verdict-unavailable"));
            doc.line(&state_text(input.state, say));
        }
    }
    reread(&mut doc, input, say);
    concerns(&mut doc, input, say);

    match &frame {
        Some(frame) => {
            section_1(&mut doc, study, frame, nf, say, input.separate_axes);
            doc.new_page();
            section_2(&mut doc, frame, nf, say);
            doc.gap(6.0);
            section_3(&mut doc, frame, input, say);
            doc.gap(6.0);
            section_4(&mut doc, input, frame, say);
            doc.gap(6.0);
            section_5(&mut doc, frame, input, say);
        }
        None => {
            doc.section(&say.t("study-figures-unavailable"));
        }
    }
    doc.gap(8.0);
    judgments(&mut doc, input, say);
    doc.new_page();
    annex(&mut doc, study, nf, say, input);
    doc.finish()
}

/// The header of the form (screens: the study page's header), every value fitted to its cell.
fn header(doc: &mut Doc<'_>, input: &StudyPdf<'_>, say: Say<'_>) {
    let study = input.study;
    let nf = input.numbers;
    doc.small_line(&say.t("study-form-title"));
    let name = study
        .company_name
        .as_deref()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or(&study.security_ticker);
    doc.title(&plain(name));
    let none = || say.t("study-none");
    let exchange = input.exchange.map_or_else(none, plain);
    let statements = input.statement_currency.map_or_else(none, plain);
    let created = say.with(
        "study-prepared-by",
        &[
            ("name", &plain(input.created_by)),
            ("date", &day(input.created_on)),
        ],
    );
    let trailing = input.facts.trailing_eps.as_ref().map_or_else(none, |t| {
        say.with(
            "study-trailing-eps-of",
            &[
                (
                    "value",
                    &nf.fmt_dec(Some(t.value.as_decimal()), DisplayField::PerShare),
                ),
                ("currency", &plain(&t.currency)),
                ("end", &session_day(&t.period_end)),
            ],
        )
    });
    let room = header_room((crate::pdf::PAGE_W - 2.0 * crate::pdf::MARGIN) / 3.0);
    let fit = |s: &str| crate::pdf::fit(s, room, FONT);
    let labels = [
        say.t("watchlist-symbol"),
        say.t("watchlist-exchange"),
        say.t("study-prepared"),
        say.t("watchlist-quote-currency"),
        say.t("watchlist-statement-currency"),
        say.t("study-trailing-eps"),
    ];
    let values = [
        fit(&plain(&study.security_ticker)),
        fit(&exchange),
        fit(&created),
        fit(&plain(&study.native_currency)),
        fit(&statements),
        fit(&trailing),
    ];
    doc.header_box(&[
        [
            (labels[0].as_str(), values[0].as_str()),
            (labels[1].as_str(), values[1].as_str()),
            (labels[2].as_str(), values[2].as_str()),
        ],
        [
            (labels[3].as_str(), values[3].as_str()),
            (labels[4].as_str(), values[4].as_str()),
            (labels[5].as_str(), values[5].as_str()),
        ],
    ]);
    if let Some(statements) = input.statement_currency
        && statements != study.native_currency
    {
        doc.small_line(&say.with(
            "study-currencies-differ",
            &[
                ("statements", &plain(statements)),
                ("quote", &plain(&study.native_currency)),
            ],
        ));
    }
    doc.gap(4.0);
}

/// Where the price stands, as the screen's verdict bar names it (E03-REQ-78 to 80).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Position {
    Zone(Zone),
    BelowLow,
    AboveHigh,
    Unknown,
}

fn position(frame: &StudyFrame) -> Position {
    let r = &frame.snapshot.outputs().risk_reward;
    match (r.price_position, r.present_price_zone) {
        (Some(PricePosition::ForecastToReview), _) => Position::BelowLow,
        (Some(PricePosition::BeyondSellZone), _) => Position::AboveHigh,
        (Some(PricePosition::InRange), Some(zone)) => Position::Zone(zone),
        _ => Position::Unknown,
    }
}

fn zone_id(zone: Zone) -> &'static str {
    match zone {
        Zone::Buy => "verdict-zone-buy",
        Zone::Neutral => "verdict-zone-hold",
        Zone::Sell => "verdict-zone-sell",
    }
}

/// The upside/downside ratio: a number, « ∞ » without downside, « — » unknown (E03-REQ-81).
fn ratio_text(ratio: &UpsideDownside, nf: NumberStyle, say: Say<'_>) -> String {
    match ratio {
        UpsideDownside::Ratio(d) => nf.fmt_dec(Some(*d), DisplayField::Ratio),
        UpsideDownside::Undefined => "∞".to_string(),
        UpsideDownside::Unknown => say.t("study-none"),
    }
}

/// The note of a validation read again under the current method, under the state (E01-REQ-38 to
/// 41): unchanged, or the range moved, by how much, to review or confirmed by whom.
fn reread(doc: &mut Doc<'_>, input: &StudyPdf<'_>, say: Say<'_>) {
    let Some(r) = input.reread else {
        return;
    };
    let nf = input.numbers;
    let price = |d: rust_decimal::Decimal| nf.fmt_dec(Some(d), DisplayField::Price);
    let when = [("method", r.method.as_str()), ("date", &day(r.on))];
    let mut text = match (r.moved, &r.range) {
        (false, _) => say.with("study-reread-unchanged", &when),
        // Moved, without the figures to say how: never « unchanged » beside « to review ».
        (true, None) => say.with("study-reread-moved-unknown", &when),
        (true, Some(m)) => {
            let (low_from, low_to) = (price(m.low_from), price(m.low_to));
            let (buy_from, buy_to) = (price(m.buy_from), price(m.buy_to));
            let (hold_from, hold_to) = (price(m.hold_from), price(m.hold_to));
            let (high_from, high_to) = (price(m.high_from), price(m.high_to));
            // By how much, with its sign: « +3.75 », « −0.12 », « ±0.00 ».
            let by = |from: rust_decimal::Decimal, to: rust_decimal::Decimal| {
                let gap = to - from;
                let sign = match gap.cmp(&rust_decimal::Decimal::ZERO) {
                    std::cmp::Ordering::Greater => "+",
                    // The PDF's fonts have no minus sign: the hyphen stands for it.
                    std::cmp::Ordering::Less => "-",
                    std::cmp::Ordering::Equal => "±",
                };
                format!("{sign}{}", price(gap.abs()))
            };
            let (high_by, low_by) = (by(m.high_from, m.high_to), by(m.low_from, m.low_to));
            let (buy_by, hold_by) = (by(m.buy_from, m.buy_to), by(m.hold_from, m.hold_to));
            say.with(
                "study-reread-moved",
                &[
                    when[0],
                    when[1],
                    ("low_from", &low_from),
                    ("low_to", &low_to),
                    ("low_by", &low_by),
                    ("buy_from", &buy_from),
                    ("buy_to", &buy_to),
                    ("buy_by", &buy_by),
                    ("hold_from", &hold_from),
                    ("hold_to", &hold_to),
                    ("hold_by", &hold_by),
                    ("high_from", &high_from),
                    ("high_to", &high_to),
                    ("high_by", &high_by),
                ],
            )
        }
    };
    if !r.others.is_empty() {
        let names: Vec<String> = r
            .others
            .iter()
            .map(|k| say.t(&format!("study-reread-other-{}", k.replace('_', "-"))))
            .collect();
        text.push(' ');
        text.push_str(&say.with("study-reread-others", &[("list", &names.join(", "))]));
    }
    if r.moved {
        text.push(' ');
        text.push_str(&match &r.confirmed {
            None => say.t("study-reread-to-review"),
            Some((name, on)) => say.with(
                "study-reread-confirmed",
                &[("name", &plain(name)), ("date", &day(*on))],
            ),
        });
    }
    doc.line(&text);
}

/// The state of the study, as the screen's header says it (E03-REQ-121).
fn state_text(state: &StudyState, say: Say<'_>) -> String {
    match state {
        StudyState::Draft => say.t("validation-draft"),
        StudyState::Validated { by, on } => say.with(
            "validation-validated-by",
            &[("name", &plain(by)), ("date", &day(*on))],
        ),
        StudyState::Changed {
            by,
            on,
            changed_by,
            changed_on,
        } => say.with(
            "validation-changed-by",
            &[
                ("name", &plain(by)),
                ("date", &day(*on)),
                ("changer", &plain(changed_by)),
                ("changed", &day(*changed_on)),
            ],
        ),
    }
}

/// The verdict box and the state of the study (E03-REQ-77 to 82, 101, 121), worded as the
/// screen's `verdict.ts`: the full zone colour only for a validated study whose every input is
/// checked and fresh; otherwise hatched, « Provisional » with the date of its data and why.
fn verdict(doc: &mut Doc<'_>, input: &StudyPdf<'_>, frame: &StudyFrame, say: Say<'_>) {
    let nf = input.numbers;
    let out = frame.snapshot.outputs();
    let (complete, mut reasons) = integrity(frame.snapshot.verdict());
    if input.under_review {
        reasons.insert(0, "review");
    }
    if input.waiting_split {
        reasons.insert(0, "waiting_split");
    }
    let full = complete
        && !input.waiting_split
        && !input.under_review
        && matches!(input.state, StudyState::Validated { .. });
    let place = position(frame);
    let head = match place {
        Position::Zone(zone) => say.t(zone_id(zone)),
        Position::BelowLow => say.t("verdict-below-low"),
        Position::AboveHigh => say.t("verdict-above-high"),
        Position::Unknown => say.t("verdict-zone-unknown"),
    };
    let (hue, edge) = match place {
        Position::Zone(Zone::Buy) => (BUY_HUE, BUY_HUE),
        Position::Zone(Zone::Neutral) => (HOLD_HUE, HOLD_EDGE),
        Position::Zone(Zone::Sell) => (SELL_HUE, SELL_HUE),
        _ => (NO_HUE, NO_HUE),
    };
    let price = input.facts.price.as_ref();
    let price_date = price.and_then(|p| p.origin.session_date.as_deref());
    // A stale price says so beside its date, in text (E04-REQ-51).
    let price_text = match price {
        Some(p) => say.with(
            if p.origin.is_stale() {
                "verdict-price-stale"
            } else {
                "verdict-price"
            },
            &[
                ("value", &nf.money(Some(p.value.as_decimal()))),
                ("currency", &plain(&p.currency)),
                (
                    "date",
                    &price_date.map_or_else(|| say.t("study-none"), session_day),
                ),
            ],
        ),
        None => say.t("verdict-no-price"),
    };
    let ratio = say.with(
        "verdict-ratio",
        &[(
            "ratio",
            &ratio_text(&out.risk_reward.upside_downside, nf, say),
        )],
    );
    let total = out.returns.projected_total_annualized_return_pct;
    let ret = say.with(
        "verdict-return",
        &[(
            "value",
            &total.map_or_else(|| say.t("study-none"), |t| nf.pct(Some(t))),
        )],
    );
    let integrity_text = if full {
        say.t("verdict-full")
    } else {
        let mut parts = vec![say.t("verdict-provisional")];
        if let Some(date) = price_date {
            parts.push(say.with("verdict-data-of", &[("date", &session_day(date))]));
        }
        for reason in &reasons {
            parts.push(say.t(&format!("verdict-reason-{}", reason.replace('_', "-"))));
        }
        // A changed study says so once, in the state line below, with who validated and who
        // changed it (UX review 2026-12-18, item 6).
        if *input.state == StudyState::Draft {
            parts.push(say.t("verdict-reason-draft"));
        }
        parts.join(" · ")
    };
    let state = state_text(input.state, say);
    // As `VerdictBar.svelte`: the zone colour only for a full verdict in a zone; a full verdict
    // outside the zones stays white.
    let fill = match (full, place) {
        (true, Position::Zone(_)) => BoxFill::Full(hue),
        (true, _) => BoxFill::Plain,
        (false, _) => BoxFill::Hatched(hue),
    };
    doc.verdict_box(
        &head,
        &[
            format!("{price_text} · {ratio} · {ret}"),
            integrity_text,
            state,
        ],
        fill,
        edge,
        place == Position::AboveHigh,
    );
    if out.low_confidence {
        doc.small_line(&say.t("study-low-confidence"));
    }
    if let Some(zone) = input.unknown_zone {
        doc.small_line(&say.with("days-zone-unknown", &[("zone", &plain(zone))]));
    }
}

/// The open concerns with their authors and days, as typed (E03-REQ-122).
fn concerns(doc: &mut Doc<'_>, input: &StudyPdf<'_>, say: Say<'_>) {
    if input.concerns.is_empty() {
        return;
    }
    doc.keep_together(SECTION_H + 2.0 * LINE_H);
    doc.section(&say.t("notes-concerns"));
    for concern in input.concerns {
        doc.keep_together(2.0 * LINE_H);
        doc.line(&say.with(
            "notes-concern-of",
            &[
                ("name", &plain(&concern.author)),
                ("date", &day(concern.on)),
            ],
        ));
        for line in concern.text.lines() {
            doc.indent_line(&plain(line));
        }
    }
    doc.gap(4.0);
}

fn numbered(n: u8, title: String) -> String {
    format!("{n}. {title}")
}

/// A judged growth (2) / (4), or — while it is not judged — the proposal of its line (AD-6).
fn judged_growth(
    value: Option<Money>,
    line: &Result<steadyinvest_core::ssg::TrendLine, steadyinvest_core::ssg::NoTrendLine>,
    nf: NumberStyle,
    say: Say<'_>,
) -> String {
    match (value, line) {
        (Some(v), _) => judged(&nf.pct(Some(v.as_decimal()))),
        (None, Ok(line)) => format!(
            "{EM_DASH} · {}",
            say.with(
                "study-proposed",
                &[(
                    "growth",
                    &nf.spell(round_for_display(line.growth_pct, DisplayField::Percent)),
                )],
            )
        ),
        (None, Err(_)) => EM_DASH.to_string(),
    }
}

/// §1 — the semi-log chart and the four growth lines.
fn section_1(
    doc: &mut Doc<'_>,
    study: &Study,
    frame: &StudyFrame,
    nf: NumberStyle,
    say: Say<'_>,
    separate_axes: bool,
) {
    let g = &frame.snapshot.outputs().growth;
    let j = &study.judgment;
    doc.section(&numbered(1, say.t("study-s1-title")));
    doc.growth_chart(frame, nf, separate_axes);
    doc.gap(2.0);
    doc.two_columns(
        &say.pair(
            &say.t("study-s1-historical-sales"),
            &nf.pct(g.sales_cagr_pct),
        ),
        &say.pair(&say.t("study-s1-historical-eps"), &nf.pct(g.eps_cagr_pct)),
    );
    let projected = [
        say.pair(
            &say.t("study-s1-projected-sales"),
            &judged_growth(j.projected_sales_growth_pct, &g.sales_line, nf, say),
        ),
        say.pair(
            &say.t("study-s1-projected-eps"),
            &judged_growth(j.projected_eps_growth_pct, &g.eps_line, nf, say),
        ),
    ];
    // Each on a line of its own: with the engine's proposal beside it, a line takes the width.
    for line in &projected {
        doc.line(line);
    }
    // E01-REQ-26, 28 — where each projection starts: value, basis, period, and why.
    doc.line(&say.pair(
        &say.t("study-start-sales"),
        &start_text(&g.sales_start, true, nf, say),
    ));
    doc.line(&say.pair(
        &say.t("study-start-eps"),
        &start_text(&g.eps_start, false, nf, say),
    ));
    if projected.iter().any(|s| carries_judged(s)) {
        doc.small_line(&say.t("pdf-judged-note"));
    }
}

/// The start of a projection in words (E01-REQ-26): « Trailing twelve months to 30.09.2026:
/// 5.82 », with why the trailing twelve months did not serve; or why there is none. The page says
/// it with the same catalogue ids.
pub(crate) fn start_text(
    start: &Result<StartPoint, NoStart>,
    sales: bool,
    nf: NumberStyle,
    say: Say<'_>,
) -> String {
    let fallback = |f: &StartFallback| match f {
        StartFallback::NoTtm => say.t("study-start-fallback-no-ttm"),
        StartFallback::TtmNotPositive => say.t("study-start-fallback-ttm-not-positive"),
        StartFallback::TtmOtherCurrency { ttm, statements } => say.with(
            "study-start-fallback-ttm-other-currency",
            &[("ttm", ttm), ("statements", statements)],
        ),
        StartFallback::TtmOlderThanLatestYear { .. } => say.t("study-start-fallback-ttm-older"),
        StartFallback::TtmSalesNotSameEnd => say.t("study-start-fallback-ttm-sales-not-same-end"),
        StartFallback::TtmSalesNotCollected => {
            say.t("study-start-fallback-ttm-sales-not-collected")
        }
    };
    match start {
        Ok(s) => {
            let value = if sales {
                nf.millions(Some(Money::from(s.value)))
            } else {
                nf.fmt_dec(Some(s.value), DisplayField::PerShare)
            };
            let year = s.year.to_string();
            let main = match s.basis {
                ProjectionStart::TrailingTwelveMonths => {
                    let date = s.period_end.as_deref().map(session_day);
                    match date {
                        Some(date) => {
                            say.with("study-start-ttm", &[("date", &date), ("value", &value)])
                        }
                        None => say.with("study-start-ttm-undated", &[("value", &value)]),
                    }
                }
                ProjectionStart::LatestFiscalYear => {
                    say.with("study-start-fiscal", &[("year", &year), ("value", &value)])
                }
                ProjectionStart::TrendLine => {
                    say.with("study-start-line", &[("year", &year), ("value", &value)])
                }
            };
            // Why, and which later years the latest fiscal year skips.
            let mut notes: Vec<String> = s.fallback.iter().map(fallback).collect();
            if !s.left_out.is_empty() {
                let years: Vec<String> = s.left_out.iter().map(i32::to_string).collect();
                notes.push(say.with("study-start-left-out", &[("years", &years.join(", "))]));
            }
            if notes.is_empty() {
                main
            } else {
                format!("{main} ({})", notes.join("; "))
            }
        }
        Err(NoStart::NoUsableYear) => say.t("study-start-none-no-year"),
        Err(NoStart::NoLine) => say.t("study-start-none-no-line"),
        Err(NoStart::LatestYearNotPositive { fallback: f }) => {
            let main = say.t("study-start-none-not-positive");
            match f {
                Some(f) => format!("{main} ({})", fallback(f)),
                None => main,
            }
        }
    }
}

fn trend(t: Option<Trend>, say: Say<'_>) -> String {
    match t {
        Some(Trend::Up) => say.t("study-trend-up"),
        Some(Trend::Even) => say.t("study-trend-even"),
        Some(Trend::Down) => say.t("study-trend-down"),
        None => EM_DASH.to_string(),
    }
}

/// §2 — the years as columns (the form's layout), the average and the trend at the right.
fn section_2(doc: &mut Doc<'_>, frame: &StudyFrame, nf: NumberStyle, say: Say<'_>) {
    let m = &frame.snapshot.outputs().management;
    doc.section(&numbered(2, say.t("study-s2-title")));
    // The last ten reported years (the form has ten columns).
    let skip = m.per_year.len().saturating_sub(10);
    let rows = &m.per_year[skip..];
    let n = rows.len().max(1);
    let (label_w, avg_w, trend_w) = (150.0, 48.0, 56.0);
    let (left, right) = (crate::pdf::MARGIN, crate::pdf::PAGE_W - crate::pdf::MARGIN);
    let year_w = (right - left - label_w - avg_w - trend_w) / n as f32;
    let mut edges = vec![left, left + label_w];
    for i in 1..=n {
        edges.push(left + label_w + year_w * i as f32);
    }
    edges.push(right - trend_w);
    edges.push(right);
    // « 5-yr avg. » only when five years were averaged (core's own counts).
    let (n_a, n_b) = (m.ptp_avg_years, m.roe_avg_years);
    let floor = USABLE_YEARS_FLOOR as usize;
    let five = n_a >= floor && n_b >= floor;
    let mut head: Vec<String> = vec![String::new()];
    head.extend(rows.iter().map(|r| r.year.to_string()));
    if rows.is_empty() {
        head.push(EM_DASH.to_string());
    }
    head.push(say.t(if five {
        "pdf-average-five"
    } else {
        "study-average"
    }));
    head.push(say.t("study-trend"));
    let row = |label: String,
               values: &dyn Fn(&steadyinvest_core::ssg::YearRatios) -> Option<Decimal>,
               avg: Option<Decimal>,
               t: Option<Trend>| {
        let mut cells = vec![label];
        cells.extend(rows.iter().map(|r| nf.pct_bare(values(r))));
        if rows.is_empty() {
            cells.push(EM_DASH.to_string());
        }
        cells.push(nf.pct_bare(avg));
        cells.push(trend(t, say));
        cells
    };
    let a = row(
        say.t("study-s2-a"),
        &|r| r.ptp_pct,
        m.avg_ptp_pct,
        m.ptp_trend,
    );
    let b = row(
        say.t("study-s2-b"),
        &|r| r.roe_pct,
        m.avg_roe_pct,
        m.roe_trend,
    );
    doc.grid_begin(2);
    for (cells, is_head) in [(&head, true), (&a, false), (&b, false)] {
        let refs: Vec<&str> = cells.iter().map(String::as_str).collect();
        doc.grid_row_small(&refs, &edges, is_head, 1);
    }
    doc.grid_end(&edges);
    if !five {
        doc.small_line(&say.with(
            "pdf-average-fewer",
            &[
                ("a", &say.count("study-years", "years", n_a)),
                ("b", &say.count("study-years", "years", n_b)),
            ],
        ));
    }
    doc.small_line(&say.t("study-s2-legend"));
}

/// §3 — the price–earnings history: the form's columns A–H over the window, the totals and
/// averages, the notes naming an absent total, the average and current P/E. The whole section is
/// reserved as one block when it fits on a page.
pub(crate) fn section_3(doc: &mut Doc<'_>, frame: &StudyFrame, input: &StudyPdf<'_>, say: Say<'_>) {
    let nf = input.numbers;
    let v = &frame.snapshot.outputs().valuation;
    let head: Vec<String> = std::iter::once(say.t("study-year"))
        .chain(
            ["a", "b", "c", "d", "e", "f", "g", "h"]
                .iter()
                .map(|c| say.t(&format!("study-s3-{c}"))),
        )
        .collect();
    let mut body: Vec<Vec<String>> = Vec::new();
    for row in &v.per_year {
        let cy = frame.series.iter().find(|y| y.year == row.year);
        let pick = |get: fn(&CanonicalYear) -> Option<Decimal>| cy.and_then(get);
        body.push(vec![
            row.year.to_string(),
            nf.money(pick(|y| y.high_price)),
            nf.money(pick(|y| y.low_price)),
            nf.fmt_dec(pick(|y| y.eps), DisplayField::PerShare),
            nf.num(row.high_pe),
            nf.num(row.low_pe),
            nf.fmt_dec(pick(|y| y.dividend_per_share), DisplayField::PerShare),
            nf.pct(row.payout_pct),
            nf.pct(row.high_yield_pct),
        ]);
    }
    // A column's total is stated only over EVERY year of the window: an unknown year, an
    // undefined ratio (its denominator not positive) or a sum past the decimal range leaves it
    // absent, never a partial sum; each reason is named under the table.
    let non_positive = |year: i32, pick: fn(&CanonicalYear) -> Option<Decimal>| {
        frame
            .series
            .iter()
            .find(|y| y.year == year)
            .and_then(pick)
            .is_some_and(|d| d <= Decimal::ZERO)
    };
    let entries = |value: fn(&steadyinvest_core::ssg::YearValuation) -> Option<Decimal>,
                   denominator: fn(&CanonicalYear) -> Option<Decimal>| {
        v.per_year
            .iter()
            .map(|r| match value(r) {
                Some(d) => Entry::Known(d),
                None if non_positive(r.year, denominator) => Entry::Undefined,
                None => Entry::Unknown,
            })
            .collect::<Vec<Entry>>()
    };
    let totals = [
        column_total(entries(|r| r.high_pe, |y| y.eps)),
        column_total(entries(|r| r.low_pe, |y| y.eps)),
        column_total(entries(|r| r.payout_pct, |y| y.eps)),
        column_total(entries(|r| r.high_yield_pct, |y| y.low_price)),
    ];
    let sum = |t: &Total| match t {
        Total::Sum(d) => Some(*d),
        _ => None,
    };
    let blank = String::new;
    body.push(vec![
        say.t("pdf-total"),
        blank(),
        blank(),
        blank(),
        nf.num(sum(&totals[0])),
        nf.num(sum(&totals[1])),
        blank(),
        nf.pct(sum(&totals[2])),
        nf.pct(sum(&totals[3])),
    ]);
    body.push(vec![
        say.t("study-average"),
        blank(),
        blank(),
        blank(),
        nf.num(v.avg_high_pe),
        nf.num(v.avg_low_pe),
        blank(),
        nf.pct(v.avg_payout_pct),
        nf.pct(v.avg_high_yield_pct),
    ]);
    let mut notes = crate::pdf::Block::default();
    if totals
        .iter()
        .any(|t| matches!(t, Total::Absent { unknown: true, .. }))
    {
        notes.small_line(&say.t("pdf-total-unknown"));
    }
    if totals.iter().any(|t| {
        matches!(
            t,
            Total::Absent {
                undefined: true,
                ..
            }
        )
    }) {
        notes.small_line(&say.t("pdf-total-undefined"));
    }
    if totals.contains(&Total::Overflow) {
        notes.small_line(&say.t("pdf-total-overflow"));
    }
    notes.line(
        &[
            say.pair(&say.t("study-s3-average-pe"), &nf.num(v.avg_pe)),
            say.pair(&say.t("study-s3-current-pe"), &nf.num(v.current_pe)),
            say.pair(
                &say.t("study-s3-relative-value"),
                &nf.pct(v.relative_value_pct),
            ),
        ]
        .join(" · "),
    );
    let head_refs: Vec<&str> = head.iter().map(String::as_str).collect();
    let body_refs: Vec<Vec<&str>> = body
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let mut table_h = doc.grid_rows_height(&head_refs, &COLS9, FONT) + 3.0;
    for r in &body_refs {
        table_h += doc.grid_rows_height(r, &COLS9, FONT);
    }
    let notes_h = doc.block_height(&notes);
    doc.keep_together_if_it_fits(SECTION_H + table_h + notes_h);
    doc.section(&numbered(3, say.t("study-s3-title")));
    doc.grid_begin(body.len());
    doc.grid_row_num(&head_refs, &COLS9, true, 1);
    for r in &body_refs {
        doc.grid_row_num(r, &COLS9, false, 1);
    }
    doc.grid_end(&COLS9);
    doc.keep_together(notes_h);
    doc.block(&notes);
}

fn criterion_id(c: FrozenCriterion) -> &'static str {
    match c {
        FrozenCriterion::Met => "criterion-met",
        FrozenCriterion::Unmet => "criterion-unmet",
        FrozenCriterion::UnmetByInsufficiency => "criterion-unknown",
        FrozenCriterion::WithheldOutsideRange => "criterion-withheld",
    }
}

/// §4 — the forecast high, the four low-price candidates and the one chosen, the zoning, where
/// the price stands, the ratio, the target, the four criteria (E03-REQ-103) and the zone bar.
fn section_4(doc: &mut Doc<'_>, input: &StudyPdf<'_>, frame: &StudyFrame, say: Say<'_>) {
    let study = input.study;
    let nf = input.numbers;
    let out = frame.snapshot.outputs();
    let r = &out.risk_reward;
    let j = &study.judgment;
    let c = &r.low_candidates;
    let price = crate::form::usable_price(study, input.facts).map(|p| p.value.as_decimal());
    // E01-REQ-13: every block whose figures rest on the proposal says so.
    let proposed = out.growth.estimated_high_eps_source == Some(EstimateSource::Proposed);
    let dec = |m: Option<Money>| m.map(|m| m.as_decimal());
    let mut b = crate::pdf::Block::default();
    // The estimated high EPS is the member's own figure when typed (judged), derived from the
    // judged EPS growth otherwise (a result, unmarked); with neither, the engine's proposal.
    let high_eps = nf.fmt_dec(out.growth.estimated_high_eps, DisplayField::PerShare);
    let high_eps = if j.estimated_high_eps.is_some() {
        judged(&high_eps)
    } else if proposed {
        format!("{high_eps} {}", say.t("pdf-proposed"))
    } else {
        high_eps
    };
    if proposed {
        b.small_line(&say.t("pdf-proposed-results"));
    }
    b.line(&say.pair(
        &say.t("study-s4-a"),
        &say.with(
            "study-s4-a-value",
            &[
                ("pe", &judged(&nf.num(dec(j.judged_avg_high_pe)))),
                ("eps", &high_eps),
                ("high", &nf.money(r.forecast_high)),
            ],
        ),
    ));
    b.line(&say.t("study-s4-b"));
    let chosen = |option: ForecastLowOption, text: String| {
        if option == j.forecast_low_option {
            format!("{text} · {}", say.t("study-s4-chosen"))
        } else {
            text
        }
    };
    b.indent_line(&chosen(
        ForecastLowOption::AvgLowPeTimesEps,
        say.with(
            "study-s4-b-a",
            &[
                ("pe", &judged(&nf.num(dec(j.judged_avg_low_pe)))),
                (
                    "eps",
                    &judged(&nf.fmt_dec(out.growth.estimated_low_eps, DisplayField::PerShare)),
                ),
                ("value", &nf.money(c.avg_low_pe_times_eps)),
            ],
        ),
    ));
    b.indent_line(&chosen(
        ForecastLowOption::AvgLowPriceLast5y,
        say.with(
            "study-s4-b-b",
            &[("value", &nf.money(c.avg_low_price_last_5y))],
        ),
    ));
    b.indent_line(&chosen(
        ForecastLowOption::RecentSevereLow,
        say.with(
            "study-s4-b-c",
            &[("value", &judged(&nf.money(c.recent_severe_low)))],
        ),
    ));
    b.indent_line(&chosen(
        ForecastLowOption::DividendSupported,
        say.with(
            "study-s4-b-d",
            &[("value", &nf.money(c.dividend_supported))],
        ),
    ));
    b.indent_line(&say.pair(&say.t("study-s4-low"), &nf.money(r.forecast_low)));
    match &r.zones {
        Some(z) => {
            b.line(&say.pair(
                &say.t("study-s4-c"),
                &say.with(
                    "study-s4-c-value",
                    &[
                        ("low", &nf.money(Some(z.forecast_low))),
                        ("lower", &nf.money(Some(z.buy_top))),
                        ("upper", &nf.money(Some(z.neutral_top))),
                        ("high", &nf.money(Some(z.forecast_high))),
                    ],
                ),
            ));
            b.indent_line(&place_text(price_place(z, price), price, nf, say));
        }
        None => {
            b.line(&say.pair(&say.t("study-s4-c"), &say.t("study-s4-c-none")));
            // Without zones the engine can still tell a price beyond one forecast price.
            let place = match r.price_position {
                Some(PricePosition::ForecastToReview) => Some(PricePlace::Below),
                Some(PricePosition::BeyondSellZone) => Some(PricePlace::Above),
                Some(PricePosition::InRange) | None => None,
            };
            if let Some(place) = place {
                b.indent_line(&place_text(place, price, nf, say));
            }
        }
    }
    b.line(&say.pair(
        &say.t("study-s4-d"),
        &ratio_text(&r.upside_downside, nf, say),
    ));
    b.line(&say.pair(
        &say.t("study-s4-e"),
        &nf.pct(out.returns.projected_appreciation_pct),
    ));
    let record = verdict_record(
        study,
        input.facts,
        frame,
        &Timestamp("1970-01-01T00:00:00Z".to_string()),
    );
    for (name, value) in [
        ("criterion-ratio", record.ud_at_or_above_target),
        (
            "criterion-relative-value",
            record.relative_value_below_ceiling,
        ),
        ("criterion-low-zone", record.present_price_in_low_zone),
        (
            "criterion-appreciation",
            record.appreciation_at_or_above_double,
        ),
    ] {
        b.indent_line(&say.with(
            "criterion-of",
            &[
                ("criterion", &say.t(name)),
                ("value", &say.t(criterion_id(value))),
            ],
        ));
    }
    if b.lines_carry(carries_judged) {
        b.small_line(&say.t("pdf-judged-note"));
    }
    let bar_h = if r.zones.is_some() {
        ZONEBAR_H_RESERVE
    } else {
        0.0
    };
    doc.keep_together(SECTION_H + doc.block_height(&b) + 4.0 + bar_h);
    doc.section(&numbered(4, say.t("study-s4-title")));
    doc.block(&b);
    doc.gap(4.0);
    doc.zone_bar(r.zones.as_ref(), price, nf);
}

/// Where the price stands against the zoning, in words; a zone by its name.
fn place_text(place: PricePlace, price: Option<Decimal>, nf: NumberStyle, say: Say<'_>) -> String {
    let price = nf.money(price);
    match place {
        PricePlace::In(Zone::Buy) => say.with("pdf-price-in-buy", &[("price", &price)]),
        PricePlace::In(Zone::Neutral) => say.with("pdf-price-in-hold", &[("price", &price)]),
        PricePlace::In(Zone::Sell) => say.with("pdf-price-in-sell", &[("price", &price)]),
        PricePlace::Below => say.with("pdf-price-below", &[("price", &price)]),
        PricePlace::Above => say.with("pdf-price-above", &[("price", &price)]),
        PricePlace::Absent => say.t("pdf-price-absent"),
    }
}

/// §5 — the yields and the projected return, as the screen states them.
fn section_5(doc: &mut Doc<'_>, frame: &StudyFrame, input: &StudyPdf<'_>, say: Say<'_>) {
    let nf = input.numbers;
    let out = frame.snapshot.outputs();
    let ret = &out.returns;
    let mut b = crate::pdf::Block::default();
    for (id, value) in [
        ("study-s5-present-yield", nf.pct(ret.present_yield_pct)),
        // E01-REQ-17 — average payout ÷ judged average high P/E, with both figures.
        (
            "study-s5-average-yield",
            format!(
                "{} · {}",
                nf.pct(ret.avg_yield_pct),
                say.with(
                    "study-s5-yield-basis",
                    &[
                        ("payout", &nf.pct(ret.yield_payout_pct)),
                        ("pe", &nf.fmt_dec(ret.yield_high_pe, DisplayField::PeRatio)),
                    ],
                )
            ),
        ),
        (
            "study-s5-appreciation",
            nf.pct(ret.projected_appreciation_pct),
        ),
        (
            "study-s5-annual-appreciation",
            nf.pct(ret.projected_annualized_appreciation_pct),
        ),
        (
            "study-s5-total-return",
            nf.pct(ret.projected_total_annualized_return_pct),
        ),
    ] {
        b.line(&say.pair(&say.t(id), &value));
    }
    if out.growth.estimated_high_eps_source == Some(EstimateSource::Proposed) {
        b.small_line(&say.t("pdf-proposed-results"));
    }
    b.small_line(&say.t("pdf-compounded"));
    doc.keep_together(SECTION_H + doc.block_height(&b));
    doc.section(&numbered(5, say.t("study-s5-title")));
    doc.block(&b);
}

/// The judgments, each with who set it and when (E03-REQ-50), the forecast-low option, the
/// years left out and the rationale as typed.
fn judgments(doc: &mut Doc<'_>, input: &StudyPdf<'_>, say: Say<'_>) {
    let study = input.study;
    let nf = input.numbers;
    let j = &study.judgment;
    doc.section(&say.t("study-judgments"));
    for (field, display, percent) in JUDGMENTS {
        let name = say.t(&judgment_name(field));
        let value = judgment_value(study, field).map(|m| m.as_decimal());
        let shown = if percent {
            nf.pct(value)
        } else {
            nf.fmt_dec(value, display)
        };
        let line = match (value, input.setters.get(field)) {
            (Some(_), Some(setter)) => say.with(
                "pdf-judgment-set",
                &[
                    ("judgment", &name),
                    ("value", &shown),
                    ("name", &plain(&setter.name)),
                    ("date", &day(setter.on)),
                ],
            ),
            _ => say.pair(&name, &shown),
        };
        doc.line(&line);
    }
    doc.line(&say.pair(
        &say.t("study-j-forecast-low-option"),
        &say.t(option_id(j.forecast_low_option)),
    ));
    doc.line(&say.pair(
        &say.t("study-j-projection-start"),
        &say.t(start_id(j.projection_start)),
    ));
    let excluded = if j.excluded_years.is_empty() {
        say.t("study-j-excluded-none")
    } else {
        j.excluded_years
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    doc.line(&say.pair(&say.t("study-j-excluded-years"), &excluded));
    let rationale = study.rationale.as_deref().filter(|r| !r.trim().is_empty());
    match rationale {
        Some(text) => {
            doc.keep_together(2.0 * LINE_H);
            doc.line(&say.pair(&say.t("study-j-rationale"), ""));
            for line in text.lines() {
                doc.indent_line(&plain(line));
            }
        }
        None => doc.line(&say.pair(&say.t("study-j-rationale"), EM_DASH)),
    }
}

/// A yearly figure with the tag a member gave it: « ✓ » checked, « ? » to review, nothing while
/// trusted; « ✎ » before it when it was typed by hand (E03-REQ-140); a missing figure is the
/// em-dash. A trusted figure reaches the engine as checked (E03-REQ-128): the mark comes from
/// the member's own tag, `tag`.
fn tagged(figure: String, cell: Option<&Cell>, tag: Option<Review>, suspicious: bool) -> String {
    let flag = if suspicious { "!\u{00A0}" } else { "" };
    let Some(cell) = cell.filter(|c| c.value.is_some()) else {
        return format!("{flag}{figure}");
    };
    let typed = if cell.source == Source::Manual {
        "✎\u{00A0}"
    } else {
        ""
    };
    match tag {
        Some(Review::Validated) => format!("{typed}{figure}\u{00A0}✓"),
        Some(Review::ToReview) => format!("{typed}{figure}\u{00A0}?"),
        _ => format!("{flag}{typed}{figure}"),
    }
}

fn year_cell<'a>(y: &'a steadyinvest_contract::YearData, kind: &str) -> Option<&'a Cell> {
    match kind {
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

/// The annex: every yearly figure as the study holds it (sales and pre-tax profit in millions,
/// owner decision 2026-09-26), each with its tag.
fn annex(doc: &mut Doc<'_>, study: &Study, nf: NumberStyle, say: Say<'_>, input: &StudyPdf<'_>) {
    let typed = input.typed;
    doc.section(&say.t("pdf-annex-title"));
    let head: Vec<String> = [
        "study-year",
        "pdf-annex-sales",
        "pdf-annex-pre-tax",
        "pdf-annex-eps",
        "pdf-annex-high",
        "pdf-annex-low",
        "pdf-annex-dividend",
        "pdf-annex-book",
    ]
    .iter()
    .map(|id| say.t(id))
    .collect();
    let head_refs: Vec<&str> = head.iter().map(String::as_str).collect();
    doc.grid_begin(study.years.len());
    doc.grid_row_num(&head_refs, &COLS8, true, 1);
    for y in &study.years {
        let tag = |kind: &str| match input.tags {
            Some(tags) => tags.get(&(y.year, kind.to_string())).copied(),
            None => year_cell(y, kind).map(|c| c.review),
        };
        let pending = |kind: &str| {
            input
                .suspicious
                .iter()
                .any(|(year, k)| *year == y.year && k == kind)
        };
        let per_share = |c: Option<&Cell>, kind: &str| {
            tagged(
                nf.fmt_dec(
                    c.and_then(|c| c.value).map(|m| m.as_decimal()),
                    DisplayField::PerShare,
                ),
                c,
                tag(kind),
                pending(kind),
            )
        };
        let price = |c: &Cell, kind: &str| {
            tagged(
                nf.fmt_dec(c.value.map(|m| m.as_decimal()), DisplayField::Price),
                Some(c),
                tag(kind),
                pending(kind),
            )
        };
        let cells = [
            y.year.to_string(),
            tagged(
                nf.millions(y.sales.value),
                Some(&y.sales),
                tag("sales"),
                pending("sales"),
            ),
            tagged(
                nf.millions(y.pre_tax_profit.as_ref().and_then(|c| c.value)),
                y.pre_tax_profit.as_ref(),
                tag("pre_tax_profit"),
                pending("pre_tax_profit"),
            ),
            per_share(Some(&y.eps), "eps"),
            price(&y.high_price, "high_price"),
            price(&y.low_price, "low_price"),
            per_share(y.dividend_per_share.as_ref(), "dividend_per_share"),
            per_share(y.book_value_per_share.as_ref(), "book_value_per_share"),
        ];
        let refs: Vec<&str> = cells.iter().map(String::as_str).collect();
        doc.grid_row_num(&refs, &COLS8, false, 1);
    }
    doc.grid_end(&COLS8);
    doc.small_line(&say.t("pdf-tags"));
    // E03-REQ-140, 141 — who typed each figure typed by hand.
    if !typed.is_empty() {
        let list = typed
            .iter()
            .map(|t| {
                let kind = match t.figure.as_str() {
                    "dividend_per_share" => "study-kind-dividend".to_string(),
                    "book_value_per_share" => "study-kind-book-value".to_string(),
                    other => format!("study-kind-{}", other.replace('_', "-")),
                };
                format!("{} {} ({})", say.t(&kind), t.year, t.author)
            })
            .collect::<Vec<_>>()
            .join(", ");
        doc.small_line(&say.with("pdf-typed", &[("figures", &list)]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::tests::{contains, demo_facts, demo_study, money_of, page_streams, shown_text};
    use crate::words::testing::Catalogue;

    fn input<'a>(
        study: &'a Study,
        facts: &'a MarketFacts,
        numbers: NumberStyle,
        state: &'a StudyState,
        concerns: &'a [Concern],
        setters: &'a BTreeMap<String, Setter>,
    ) -> StudyPdf<'a> {
        StudyPdf {
            study,
            facts,
            numbers,
            exchange: Some("SW"),
            statement_currency: Some("CHF"),
            created_by: "Guy",
            created_on: jiff::civil::date(2026, 3, 9),
            state,
            concerns,
            setters,
            waiting_split: false,
            under_review: false,
            reread: None,
            revision: 12,
            printed_on: jiff::civil::date(2026, 3, 12),
            unknown_zone: None,
            typed: &[],
            tags: None,
            suspicious: &[],
            separate_axes: false,
        }
    }

    /// The demo study in `language`, in a state, with concerns and the setters of its judgments.
    fn pdf(
        language: &str,
        numbers: NumberStyle,
        state: &StudyState,
        concerns: &[Concern],
    ) -> Vec<u8> {
        let study = demo_study();
        let facts = demo_facts();
        let setters = BTreeMap::from([(
            "judged_avg_high_pe".to_string(),
            Setter {
                name: "Ana".to_string(),
                on: jiff::civil::date(2026, 3, 10),
            },
        )]);
        render_study_pdf(
            &input(&study, &facts, numbers, state, concerns, &setters),
            &Catalogue::new(language),
        )
    }

    fn validated() -> StudyState {
        StudyState::Validated {
            by: "Ana".to_string(),
            on: jiff::civil::date(2026, 3, 11),
        }
    }

    /// Every text object of the document, as text (WinAnsi read back as Latin-1).
    fn text_of(bytes: &[u8]) -> Vec<String> {
        page_streams(bytes)
            .iter()
            .flat_map(|p| shown_text(p))
            .map(|t| t.iter().map(|b| char::from(*b)).collect())
            .collect()
    }

    /// E01-REQ-38 to 41 — a validation read again under the current method: unchanged, or the
    /// range moved, by how much, to review or confirmed, in the reader's language.
    #[test]
    fn a_validation_read_again_says_so_under_the_state() {
        let (study, facts, state) = (demo_study(), demo_facts(), validated());
        let setters = BTreeMap::new();
        let plain = input(&study, &facts, NumberStyle::Comma, &state, &[], &setters);
        let on = jiff::civil::date(2027, 1, 5);
        let d = |s: &str| s.parse::<rust_decimal::Decimal>().unwrap();
        let unchanged = Reread {
            method: "1.8.0".to_string(),
            on,
            moved: false,
            range: None,
            others: Vec::new(),
            confirmed: None,
        };
        let moved = Reread {
            moved: true,
            range: Some(RangeMove {
                low_from: d("20.123"),
                low_to: d("20"),
                buy_from: d("22.13"),
                buy_to: d("23.07"),
                hold_from: d("38.50"),
                hold_to: d("41.32"),
                high_from: d("46.69"),
                high_to: d("50.44"),
            }),
            others: vec!["total_return".to_string()],
            ..unchanged.clone()
        };
        let unknown = Reread {
            range: None,
            others: Vec::new(),
            ..moved.clone()
        };
        let confirmed = Reread {
            confirmed: Some(("Bob".to_string(), on)),
            ..moved.clone()
        };
        let shown = |r: &Reread, language: &str| {
            let input = StudyPdf {
                reread: Some(r),
                ..plain
            };
            text_of(&render_study_pdf(&input, &Catalogue::new(language))).join(" ")
        };
        let text = shown(&unchanged, "en");
        assert!(
            text.contains("Read again under method 1.8.0 on 05.01.2027: range unchanged."),
            "{text}"
        );
        let text = shown(&moved, "en");
        assert!(
            text.contains("forecast high price from 46.69 to 50.44 (+3.75)")
                && text.contains("forecast low price from 20.12 to 20 (-0.12)")
                && text.contains("top of the buy zone from 22.13 to 23.07 (+0.94)")
                && text.contains("top of the hold zone from 38.50 to 41.32 (+2.82)")
                && text.contains("Other criteria changed: 5-year potential.")
                && text.contains("To review"),
            "{text}"
        );
        let text = shown(&unknown, "en");
        assert!(
            text.contains("range moved.")
                && !text.contains("unchanged")
                && text.contains("To review"),
            "{text}"
        );
        let text = shown(&confirmed, "fr");
        assert!(
            text.contains("Relue selon la méthode 1.8.0 le 05.01.2027")
                && text.contains("Confirmée par Bob"),
            "{text}"
        );
        let text = text_of(&render_study_pdf(&plain, &Catalogue::new("en"))).join(" ");
        assert!(!text.contains("Read again"));
    }

    /// E04-REQ-30 — as the verdict bar: a waiting split takes the full verdict of a validated study.
    #[test]
    fn a_waiting_split_makes_the_verdict_provisional() {
        let (study, facts, state) = (demo_study(), demo_facts(), validated());
        let setters = BTreeMap::new();
        let plain = input(&study, &facts, NumberStyle::Comma, &state, &[], &setters);
        let waiting = StudyPdf {
            waiting_split: true,
            ..plain
        };
        let shown = |input| text_of(&render_study_pdf(&input, &Catalogue::new("en"))).join("\n");
        let reason = "a split awaits a decision";
        assert!(!shown(plain).contains(reason));
        let shown_waiting = shown(waiting);
        assert!(
            shown_waiting.contains("Provisional") && shown_waiting.contains(reason),
            "{shown_waiting}"
        );
        // E04-REQ-77 — an unfinished review of new data does the same, in its own words.
        let reviewed = shown(StudyPdf {
            under_review: true,
            ..plain
        });
        assert!(
            reviewed.contains("Provisional") && reviewed.contains("new data under review"),
            "{reviewed}"
        );
    }

    #[test]
    fn the_pdf_speaks_the_readers_language() {
        // E03-REQ-117 and 119: the same study, two readers, two languages; every id the renderer
        // asks for exists in both catalogues (the test catalogue panics on a missing one).
        let en = text_of(&pdf("en", NumberStyle::Apostrophe, &validated(), &[]));
        let fr = text_of(&pdf("fr", NumberStyle::Apostrophe, &validated(), &[]));
        let english = Catalogue::new("en");
        let french = Catalogue::new("fr");
        for id in [
            "study-s1-title",
            "study-s4-title",
            "study-judgments",
            "pdf-annex-title",
        ] {
            let line_en = english.text(id, &[]);
            let line_fr = french.text(id, &[]);
            assert_ne!(line_en, line_fr);
            assert!(en.iter().any(|t| t.ends_with(&line_en)), "{id} in English");
            assert!(fr.iter().any(|t| t.ends_with(&line_fr)), "{id} in French");
            assert!(
                !fr.iter().any(|t| t.ends_with(&line_en)),
                "{id} never English in French"
            );
        }
        assert!(fr.iter().any(|t| t == "Zone de conservation"));
        assert!(en.iter().any(|t| t == "Hold zone"));
        // The pair punctuation is the language's own.
        assert!(
            fr.iter().any(|t| t.contains("Prix bas prévu : 40")),
            "{fr:?}"
        );
        assert!(en.iter().any(|t| t.contains("Forecast low price: 40")));
    }

    /// E01-REQ-17 — section 5 gives the average yield as average payout ÷ judged average high P/E,
    /// with both figures (demo: dividend 2 on earnings 5, payout 40 %, high P/E 18), and no longer
    /// the average earnings or dividend of the five years.
    #[test]
    fn section_5_gives_the_yield_with_its_two_figures() {
        let en = text_of(&pdf("en", NumberStyle::Comma, &validated(), &[]));
        let line = en
            .iter()
            .find(|t| t.starts_with("Average yield: "))
            .unwrap_or_else(|| panic!("{en:?}"));
        assert!(line.starts_with("Average yield: 2.2"), "{line}");
        assert!(
            line.contains("· average payout 40") && line.contains("÷ average high P/E 18"),
            "{line}"
        );
        assert!(!en.iter().any(|t| t.contains("Average yearly")), "{en:?}");
        let fr = text_of(&pdf("fr", NumberStyle::Comma, &validated(), &[]));
        assert!(
            fr.iter()
                .any(|t| t.contains("taux de distribution moyen 40")
                    && t.contains("C/B moyen haut 18")),
            "{fr:?}"
        );
    }

    /// E01-REQ-26 — section 1 says where each projection starts: the demo has no trailing twelve
    /// months, so the latest fiscal year, and why; the judgments name the choice.
    #[test]
    fn section_1_says_where_each_projection_starts() {
        let en = text_of(&pdf("en", NumberStyle::Comma, &validated(), &[]));
        let eps = en
            .iter()
            .find(|t| t.contains("Start of the earnings projection"))
            .unwrap_or_else(|| panic!("{en:?}"));
        assert!(eps.contains("Fiscal year 2025: 5 "), "{eps}");
        assert!(eps.contains("no trailing twelve months"), "{eps}");
        let sales = en
            .iter()
            .find(|t| t.contains("Start of the sales projection"))
            .unwrap_or_else(|| panic!("{en:?}"));
        // No interim period: no trailing twelve months of sales either (E01-REQ-32).
        assert!(sales.contains("(no trailing twelve months)"), "{sales}");
        assert!(
            en.iter()
                .any(|t| t.contains("Starting point of the projections")),
            "{en:?}"
        );
        let fr = text_of(&pdf("fr", NumberStyle::Comma, &validated(), &[]));
        assert!(
            fr.iter()
                .any(|t| t.contains("Départ de la projection du bénéfice")
                    && t.contains("Exercice 2025")),
            "{fr:?}"
        );
    }

    /// E01-REQ-30, 33 (ssg-1.8.0) — the sales projection starts from the trailing sales of the
    /// trailing EPS's twelve months, in millions, with their period; other months say why not.
    #[test]
    fn section_1_starts_the_sales_from_their_trailing_twelve_months() {
        use steadyinvest_contract::{TrailingEpsFact, TrailingSales};
        let sales_line = |sales_end: Option<&str>, language: &str| {
            let mut study = demo_study();
            study.trailing_sales = sales_end.map(|end| TrailingSales {
                value: money_of("1740000000"),
                currency: "CHF".to_string(),
                period_start: "2025-10-01".to_string(),
                period_end: end.to_string(),
            });
            let mut facts = demo_facts();
            facts.trailing_eps = Some(TrailingEpsFact {
                value: money_of("6"),
                currency: "CHF".to_string(),
                provider: "eodhd".to_string(),
                period_start: "2025-10-01".to_string(),
                period_end: "2026-09-30".to_string(),
                at: steadyinvest_contract::Timestamp("2026-10-20T08:00:00Z".to_string()),
            });
            let bytes = render_study_pdf(
                &input(
                    &study,
                    &facts,
                    NumberStyle::Comma,
                    &validated(),
                    &[],
                    &BTreeMap::new(),
                ),
                &Catalogue::new(language),
            );
            let key = if language == "en" {
                "Start of the sales projection"
            } else {
                "Départ de la projection des ventes"
            };
            text_of(&bytes)
                .into_iter()
                .find(|t| t.contains(key))
                .unwrap_or_else(|| panic!("no {key}"))
        };
        let en = sales_line(Some("2026-09-30"), "en");
        assert!(
            en.contains("Trailing twelve months to 30.09.2026: 1,740"),
            "{en}"
        );
        let fr = sales_line(Some("2026-09-30"), "fr");
        assert!(fr.contains("30.09.2026"), "{fr}");
        let other = sales_line(Some("2026-06-30"), "en");
        assert!(
            other
                .contains("(no trailing twelve months of sales ending with those of the earnings)"),
            "{other}"
        );
        // A trailing EPS with no trailing sales at all: not collected yet, not of other months.
        let none = sales_line(None, "en");
        assert!(
            none.contains("(trailing twelve months of sales not collected yet)"),
            "{none}"
        );
        let aucune = sales_line(None, "fr");
        assert!(
            aucune.contains("(ventes des douze derniers mois pas encore collectées)"),
            "{aucune}"
        );
    }

    #[test]
    fn the_numbers_follow_the_readers_format() {
        // E03-REQ-120: the three formats of the member's setting, and the day as dd.mm.yyyy.
        let mut study = demo_study();
        study.judgment.judged_avg_high_pe = Some(money_of("1234.5"));
        let facts = demo_facts();
        let setters = BTreeMap::new();
        let draft = StudyState::Draft;
        let words = Catalogue::new("en");
        let of = |numbers| {
            render_study_pdf(
                &input(&study, &facts, numbers, &draft, &[], &setters),
                &words,
            )
        };
        assert!(contains(&of(NumberStyle::Apostrophe), "1'234.5"));
        assert!(contains(&of(NumberStyle::Comma), "1,234.5"));
        assert!(contains(&of(NumberStyle::Space), "1\u{00A0}234,5"));
        assert!(contains(&of(NumberStyle::Space), "By Guy, 09.03.2026"));
        assert_ne!(of(NumberStyle::Comma), of(NumberStyle::Space));
        assert_eq!(
            of(NumberStyle::Comma),
            of(NumberStyle::Comma),
            "deterministic"
        );
    }

    #[test]
    fn the_state_is_said_and_only_a_validated_complete_study_is_full() {
        // E03-REQ-121: Draft, Validated, Changed, as on the screen; the full colour only for a
        // validated study whose every input is checked — otherwise hatched and « Provisional ».
        let hatched = |bytes: &[u8]| {
            let first = &page_streams(bytes)[0];
            first.windows(3).any(|w| w == b"W n" || w == b"W\nn")
        };
        let v = pdf("en", NumberStyle::Comma, &validated(), &[]);
        let text = text_of(&v);
        assert!(
            text.iter().any(|t| t == "Validated by Ana on 11.03.2026"),
            "{text:?}"
        );
        assert!(text.iter().any(|t| t == "Every input checked"));
        assert!(!hatched(&v));
        // Each page names its number, the print day and the revision (UX review, item 16).
        let pages = page_streams(&v).len();
        assert!(pages > 1);
        for page in 1..=pages {
            let footer = format!("Page {page} of {pages} · printed on 12.03.2026 · revision 12");
            assert!(text.contains(&footer), "{footer} in {text:?}");
        }
        let d = pdf("en", NumberStyle::Comma, &StudyState::Draft, &[]);
        let text = text_of(&d);
        assert!(text.iter().any(|t| t == "Draft, never validated"));
        assert!(
            text.iter()
                .any(|t| t.starts_with("Provisional") && t.contains("not validated"))
        );
        assert!(hatched(&d));
        let changed = StudyState::Changed {
            by: "Ana".to_string(),
            on: jiff::civil::date(2026, 3, 11),
            changed_by: "Ben".to_string(),
            changed_on: jiff::civil::date(2026, 3, 12),
        };
        let c = pdf("en", NumberStyle::Comma, &changed, &[]);
        let text = text_of(&c);
        // Who validated and who changed it, said once (UX review 2026-12-18, item 16).
        assert!(
            text.iter().any(
                |t| t == "Validated by Ana on 11.03.2026, latest revision by Ben on 12.03.2026"
            ),
            "{text:?}"
        );
        assert!(
            !text
                .iter()
                .any(|t| t.starts_with("Provisional") && t.contains("changed")),
            "{text:?}"
        );
        assert!(hatched(&c));
        // Validated, but a figure to review: provisional all the same.
        let mut study = demo_study();
        study.years[4].eps.review = Review::ToReview;
        let facts = demo_facts();
        let state = validated();
        let setters = BTreeMap::new();
        let bytes = render_study_pdf(
            &input(&study, &facts, NumberStyle::Comma, &state, &[], &setters),
            &Catalogue::new("en"),
        );
        assert!(hatched(&bytes));
        assert!(
            text_of(&bytes)
                .iter()
                .any(|t| t.contains("figures not checked"))
        );
    }

    #[test]
    fn a_validated_study_with_a_stale_price_is_provisional() {
        // E03-REQ-121: validated, every figure checked, but the price older than 7 days.
        let study = demo_study();
        let mut facts = demo_facts();
        facts.price.as_mut().unwrap().origin.aged = true;
        let state = validated();
        let setters = BTreeMap::new();
        let bytes = render_study_pdf(
            &input(&study, &facts, NumberStyle::Comma, &state, &[], &setters),
            &Catalogue::new("en"),
        );
        let first = &page_streams(&bytes)[0];
        assert!(
            first.windows(3).any(|w| w == b"W n" || w == b"W\nn"),
            "hatched"
        );
        let text = text_of(&bytes);
        assert!(
            text.iter()
                .any(|t| t.starts_with("Provisional") && t.contains("price older than 7 days")),
            "{text:?}"
        );
        assert!(text.iter().any(|t| t == "Validated by Ana on 11.03.2026"));
    }

    #[test]
    fn a_full_verdict_outside_the_zones_is_not_coloured() {
        // As the screen: a validated, complete study whose price is above the forecast high has
        // no zone, so its box is neither filled nor hatched.
        let study = demo_study();
        let mut facts = demo_facts();
        facts.price.as_mut().unwrap().value = money_of("100000");
        let state = validated();
        let setters = BTreeMap::new();
        let bytes = render_study_pdf(
            &input(&study, &facts, NumberStyle::Comma, &state, &[], &setters),
            &Catalogue::new("en"),
        );
        let text = text_of(&bytes);
        assert!(text.iter().any(|t| t == "Every input checked"), "{text:?}");
        let first = &page_streams(&bytes)[0];
        assert!(
            !first.windows(3).any(|w| w == b"W n" || w == b"W\nn"),
            "not hatched"
        );
        // No fill in the grey of « outside the zones » (17 % tint).
        let grey = crate::pdf::tint(NO_HUE, 0.17);
        let fill = |ink: Ink| format!("{} {} {} rg", ink[0], ink[1], ink[2]);
        assert!(!contains(&bytes, &fill(grey)), "no grey fill");
        // The control: the same study in a zone is filled with that zone's tint.
        let in_zone = pdf("en", NumberStyle::Comma, &validated(), &[]);
        let tints = [BUY_HUE, HOLD_HUE, SELL_HUE].map(|h| fill(crate::pdf::tint(h, 0.17)));
        assert!(tints.iter().any(|t| contains(&in_zone, t)), "{tints:?}");
    }

    #[test]
    fn the_open_concerns_are_printed_as_typed() {
        // E03-REQ-122 and INV-8: the author, the day and the text of each open concern; markup,
        // PDF syntax and the renderer's own markers in a member's text are printed, never obeyed.
        let concerns = [
            Concern {
                author: "Bea".to_string(),
                on: jiff::civil::date(2026, 3, 12),
                text: "<b>bold</b> ) BT /F1 99 Tf (x) Tj ET \\ end\nsecond line".to_string(),
            },
            Concern {
                author: "Cy".to_string(),
                on: jiff::civil::date(2026, 3, 13),
                text: "marker \u{E000}9\u{E001} here\u{0007}".to_string(),
            },
        ];
        let bytes = pdf("en", NumberStyle::Comma, &StudyState::Draft, &concerns);
        let text = text_of(&bytes);
        assert!(text.iter().any(|t| t == "Open concerns"));
        assert!(
            text.iter().any(|t| t == "Concern of Bea, 12.03.2026:"),
            "{text:?}"
        );
        assert!(
            text.iter()
                .any(|t| t == "<b>bold</b> ) BT /F1 99 Tf (x) Tj ET \\ end")
        );
        assert!(text.iter().any(|t| t == "second line"));
        assert!(text.iter().any(|t| t == "Concern of Cy, 13.03.2026:"));
        // The bell became a space, and the line ends where its text does.
        assert!(text.iter().any(|t| t == "marker ?9? here"), "{text:?}");
        // Its own markers would have switched the judged colour on: never for a member's text.
        let page = &page_streams(&bytes)[0];
        let at = page.windows(6).position(|w| w == b"marker").unwrap();
        let near = &page[at.saturating_sub(40)..at + 40];
        assert!(!near.windows(13).any(|w| w == b"0 0.16 0.52 rg"));
        // No concern: no section.
        let none = text_of(&pdf("en", NumberStyle::Comma, &StudyState::Draft, &[]));
        assert!(!none.iter().any(|t| t == "Open concerns"));
    }

    #[test]
    fn a_judgment_names_who_set_it() {
        let text = text_of(&pdf("en", NumberStyle::Comma, &StudyState::Draft, &[]));
        assert!(
            text.iter()
                .any(|t| t == "Average high P/E: 18 (set by Ana on 10.03.2026)"),
            "{text:?}"
        );
        assert!(text.iter().any(|t| t == "Average low P/E: 10"));
    }

    /// Story 3.11 (E03-REQ-144, 147, 148) — the chart follows the reader's choice of axes: one
    /// shared scale titled as such, or sales in millions on the left and the per-share values on
    /// the right; either way the note says that equal slopes are equal growth.
    #[test]
    fn the_chart_follows_the_readers_choice_of_axes() {
        let (study, facts, state) = (demo_study(), demo_facts(), validated());
        let setters = BTreeMap::new();
        let base = input(&study, &facts, NumberStyle::Comma, &state, &[], &setters);
        let shown = |input| text_of(&render_study_pdf(&input, &Catalogue::new("en"))).join("\n");
        let one = shown(base);
        assert!(
            one.contains("Sales in millions; EPS and price per share"),
            "{one}"
        );
        assert!(!one.contains("Sales, millions"));
        assert!(one.contains("Sales in millions (thin green line)"));
        let two = shown(StudyPdf {
            separate_axes: true,
            ..base
        });
        assert!(
            two.contains("Sales, millions") && two.contains("Per share: EPS, price"),
            "{two}"
        );
        assert!(two.contains("same height for a decade"), "{two}");
    }

    /// E03-REQ-140 — a figure typed by hand carries « ✎ » in the annex, and its author is named
    /// under it; a trusted figure carries no mark, only a member's own tag does (E03-REQ-128).
    #[test]
    fn a_typed_figure_is_marked_and_its_author_named() {
        let (study, facts, state) = (demo_study(), demo_facts(), validated());
        let setters = BTreeMap::new();
        let mut typed_study = study.clone();
        let year = typed_study.years[4].year;
        typed_study.years[4].eps.source = Source::Manual;
        let typed = [Typed {
            figure: "eps".to_string(),
            year,
            author: "Anna".to_string(),
        }];
        let tags = BTreeMap::from([((year, "sales".to_string()), Review::Validated)]);
        let shown = |input| render_study_pdf(&input, &Catalogue::new("en"));
        let bytes = shown(StudyPdf {
            typed: &typed,
            tags: Some(&tags),
            suspicious: &[],
            ..input(
                &typed_study,
                &facts,
                NumberStyle::Comma,
                &state,
                &[],
                &setters,
            )
        });
        let text = text_of(&bytes).join("\n");
        assert!(
            text.contains(&format!("Typed by hand: Earnings per share {year} (Anna)")),
            "{text}"
        );
        let all: Vec<u8> = page_streams(&bytes).concat();
        assert!(all.windows(4).any(|w| w == b"<2E>") || all.windows(3).any(|w| w == b"(.)"));
        // A « ✓ » (ZapfDingbats 0x33, « (3) ») for each tag a member gave, none for a trusted
        // figure: one more tag, one more mark.
        let checks = |bytes: &[u8]| {
            let all: Vec<u8> = page_streams(bytes).concat();
            all.windows(3).filter(|w| *w == b"(3)").count()
        };
        let more = BTreeMap::from([
            ((year, "sales".to_string()), Review::Validated),
            ((year, "low_price".to_string()), Review::Validated),
        ]);
        let with_more = shown(StudyPdf {
            typed: &typed,
            tags: Some(&more),
            suspicious: &[],
            ..input(
                &typed_study,
                &facts,
                NumberStyle::Comma,
                &state,
                &[],
                &setters,
            )
        });
        assert_eq!(checks(&with_more), checks(&bytes) + 1);
        // A suspicious figure that no member answered carries « ! » (story 3.10 review).
        let bangs = |bytes: &[u8]| text_of(bytes).join("\n").matches('!').count();
        let flagged = [(year, "high_price".to_string())];
        let with_flag = shown(StudyPdf {
            typed: &typed,
            tags: Some(&tags),
            suspicious: &flagged,
            ..input(
                &typed_study,
                &facts,
                NumberStyle::Comma,
                &state,
                &[],
                &setters,
            )
        });
        assert_eq!(bangs(&with_flag), bangs(&bytes) + 1);
    }

    #[test]
    fn the_signs_without_a_winansi_glyph_are_drawn_from_the_symbol_fonts() {
        // « ∞ » (no downside) from Symbol, « ✓ » (checked) from ZapfDingbats — never a « ? ».
        let mut study = demo_study();
        study.judgment.judged_avg_low_pe = Some(money_of("20"));
        study.judgment.estimated_low_eps = Some(money_of("5"));
        let facts = crate::pdf::tests::facts_at("10");
        let setters = BTreeMap::new();
        let draft = StudyState::Draft;
        let bytes = render_study_pdf(
            &input(&study, &facts, NumberStyle::Comma, &draft, &[], &setters),
            &Catalogue::new("en"),
        );
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Symbol") && text.contains("/ZapfDingbats"));
        let pages = page_streams(&bytes);
        let all: Vec<u8> = pages.concat();
        let has = |needle: &[u8]| all.windows(needle.len()).any(|w| w == needle);
        assert!(has(b"/F3"), "the checked mark");
        // The ratio without downside, as the verdict and §4 write it.
        let mut doc = Doc::new(crate::words::testing::english());
        doc.line(&format!(
            "D {}",
            ratio_text(
                &UpsideDownside::Undefined,
                NumberStyle::Comma,
                crate::words::testing::english()
            )
        ));
        let page = page_streams(&doc.finish()).concat();
        assert!(
            page.windows(3).any(|w| w == b"/F2"),
            "the infinity sign's font"
        );
        assert!(
            page.windows(2).any(|w| w == b"A5") || page.contains(&0xA5),
            "its glyph"
        );
    }

    #[test]
    fn a_study_whose_figures_do_not_compute_still_has_its_header_state_and_concerns() {
        let mut study = demo_study();
        study.years.clear();
        let facts = demo_facts();
        let setters = BTreeMap::new();
        let draft = StudyState::Draft;
        let concerns = [Concern {
            author: "Bea".to_string(),
            on: jiff::civil::date(2026, 3, 12),
            text: "too early".to_string(),
        }];
        let bytes = render_study_pdf(
            &input(
                &study,
                &facts,
                NumberStyle::Comma,
                &draft,
                &concerns,
                &setters,
            ),
            &Catalogue::new("en"),
        );
        let text = text_of(&bytes);
        assert!(text.iter().any(|t| t == "NESN"));
        assert!(text.iter().any(|t| t == "too early"));
        assert!(
            text.iter().any(|t| t == "Draft, never validated"),
            "{text:?}"
        );
    }

    /// E03-REQ-118: no sentence in the renderer's code — every word a reader sees comes from the
    /// catalogue. A string literal outside the tests holds no two words, no capitalised label and
    /// no letter beyond ASCII.
    #[test]
    fn the_renderer_writes_no_sentence_of_its_own() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let source = std::fs::read_to_string(&path).unwrap();
            // Everything before the test module (at the end of each file); a test-only item inside
            // the code is skipped up to its closing brace.
            let code = ["#[cfg(test)]\nmod ", "#[cfg(test)]\npub(crate) mod "]
                .iter()
                .fold(source.as_str(), |code, cut| code.split(cut).next().unwrap());
            let mut test_item = false;
            for (n, line) in code.lines().enumerate() {
                let line = line.trim_start();
                if line.starts_with("#[cfg(test)]") {
                    test_item = true;
                    continue;
                }
                if test_item {
                    test_item = line != "}";
                    continue;
                }
                if line.starts_with("//") {
                    continue;
                }
                for literal in line.split('"').skip(1).step_by(2) {
                    // A format's `{value}` names a value, not a word.
                    let shown: String = literal
                        .split('{')
                        .map(|part| part.split_once('}').map_or(part, |(_, rest)| rest))
                        .collect();
                    let words = shown
                        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_')))
                        .filter(|w| w.chars().filter(|c| c.is_alphabetic()).count() > 1)
                        .count();
                    // One capitalised word is a label (« Total »), unless it names a font or its encoding.
                    let label = words == 1
                        && shown.trim().starts_with(|c: char| c.is_ascii_uppercase())
                        && !matches!(
                            shown.trim(),
                            "Helvetica"
                                | "Helvetica-Bold"
                                | "Symbol"
                                | "ZapfDingbats"
                                | "WinAnsiEncoding"
                        );
                    assert!(
                        words < 2
                            && !label
                            && shown.chars().all(|c| !c.is_alphabetic() || c.is_ascii()),
                        "{}:{}: {literal:?}",
                        path.display(),
                        n + 1
                    );
                }
            }
        }
    }
}
