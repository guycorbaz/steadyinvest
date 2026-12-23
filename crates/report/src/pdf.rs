//! The layout engine of the study PDF (Story 5.6, FR52; web: E03-REQ-117 to 122).
//!
//! Lays out pages with `pdf-writer` — a low-level, write-only PDF byte writer (precise coordinate
//! control for the faithful grid; no PDF parser, so no untrusted-parse advisory). The study itself
//! is composed in [`crate::study`]; every word comes from the catalogue ([`crate::words`]).
//!
//! - **Black-and-white first** (NFR-U3): nothing reads by colour ALONE — text + position + line
//!   weight + the « * » of a judged value carry every fact; a few sober hues ([`Ink`]) are a
//!   second channel, never the only one.
//! - **`None` → the faithful em-dash**, never `0` (the project's most-repeated rail).
//! - **Deterministic bytes**: no timestamp / file-id / random — the same study renders identically
//!   (so a fixture's bytes are testable).
//! - **Plain text**: a text a member typed is only ever shown ([`plain`]); `pdf-writer` escapes it
//!   as a PDF string, and nothing in it can switch a colour or a font.

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use steadyinvest_core::method::FORECAST_HORIZON_YEARS;
use steadyinvest_core::normalize::CanonicalYear;
use steadyinvest_core::rounding::{DisplayField, round_for_display};
use steadyinvest_core::ssg::{EstimateSource, ProjectionStart, Zone, ZoneBounds};

use crate::words::Say;

use pdf_writer::{Content, Name, Pdf, Rect, Ref, Str};

// ── page geometry (A4 portrait, points) ──
pub(crate) const PAGE_W: f32 = 595.0;
pub(crate) const PAGE_H: f32 = 842.0;
pub(crate) const MARGIN: f32 = 42.0;
pub(crate) const FONT: f32 = 9.0;
pub(crate) const SMALL: f32 = 7.5;
const TITLE_FONT: f32 = 15.0;
pub(crate) const HEAD_FONT: f32 = 11.0;
pub(crate) const LINE_H: f32 = 13.0;
pub(crate) const BOTTOM: f32 = MARGIN + 24.0; // keep clear of the footer disclaimer

// ── chart geometry (issue #105 — vector graphics into the PDF, greyscale-safe; issue #207 — the
//    §1 plot fills the rest of page 1, as on the printed form) ──
const CHART_MIN_H: f32 = 150.0; // the §1 plot never gets shorter than this (points)
const CHART_AXIS_W: f32 = 30.0; // left gutter for the y-axis decade labels
const ZONEBAR_H: f32 = 26.0; // §4 zone bar height (points)
pub(crate) const ZONEBAR_H_RESERVE: f32 = ZONEBAR_H + 2.0 * LINE_H + 12.0; // the bar + its labels, as reserved
pub(crate) const SECTION_H: f32 = HEAD_FONT + LINE_H; // the advance of one section heading
const AXIS_TICK_SIZE: f32 = 7.0; // the tick labels of the §1 axes
const AXIS_TICK_GAP: f32 = 1.5; // the least air between two tick labels kept (E03-REQ-146)
const AXIS_TITLE_H: f32 = 9.0; // the line of the axis titles above the §1 plot
const YEAR_PAD: f64 = 0.5; // room (in years) at each end of the §1 x axis — no bar on the frame
// Issue #207: the growth guide lines of the printed form — compound rates from the last EPS point.
const GUIDE_RATES_PCT: [u32; 6] = [5, 10, 15, 20, 25, 30];
const GUIDE_LABEL_SIZE: f32 = 5.5; // the guides' rate labels, in the right margin
const AXIS_LABEL_SIZE: f32 = 6.5; // the year labels under the plot

// ── grid tables (issue #104 — visible SSG grid) ──
const CELL_PAD: f32 = 5.0; // left/right padding of text inside a grid cell
const GRID_INSET: f32 = 1.5; // the least clearance a cell's text keeps from its rules
// Column boundaries (left … right) for the annexe table (year + seven figures). The sales and
// pre-tax columns hold millions (owner decision, 2026-09-26): « Bén. av. impôt (M) » takes the
// room the shorter figures gave back, so its header stays on one line.
pub(crate) const COLS8: [f32; 9] = [
    MARGIN,
    MARGIN + 42.0,
    MARGIN + 106.0,
    MARGIN + 196.0,
    MARGIN + 240.0,
    MARGIN + 300.0,
    MARGIN + 360.0,
    MARGIN + 428.0,
    PAGE_W - MARGIN,
];
// Issue #207: the §3 price–earnings table (year + the form's eight columns A–H).
pub(crate) const COLS9: [f32; 10] = [
    MARGIN,
    MARGIN + 46.0, // « Moyenne » (37 pt at 9 pt) fits between the rules
    MARGIN + 100.0,
    MARGIN + 160.0,
    MARGIN + 216.0,
    MARGIN + 272.0,
    MARGIN + 328.0,
    MARGIN + 392.0,
    MARGIN + 452.0,
    PAGE_W - MARGIN,
];
const RULE_GRAY: f32 = 0.35; // the default rule/grid grey (restored after a chart)
const GRID_GRAY: f32 = 0.75; // the labelled 1 / 2 / 5 × 10^k gridlines
const GUIDE_GRAY: f32 = 0.82; // the growth guide lines (lighter than the grid)
// Owner decision (Guy, 2026-09-26): the log paper's minor lines — 3, 4, 6 … 9 × 10^k and one
// vertical per year, forecast years included — lighter than the curves AND than the labelled
// gridlines, so the curves and the labelled scale still read first.
const MINOR_GRID_GRAY: f32 = 0.9;
const MINOR_GRID_W: f32 = 0.25;

/// A stroke or fill colour, `[r, g, b]` in 0…1.
///
/// Owner decision (Guy, 2026-09-26): the PDFs may use colour, as a SECOND channel only — every
/// fact still reads in a black-and-white print (weight, dash, position, words, the « * » of a
/// judged value); the colour only makes the same fact quicker to find on screen or in a colour
/// print. Hence `gray` for everything that was grey before, and a few sober hues below.
pub(crate) type Ink = [f32; 3];

pub(crate) const fn gray(g: f32) -> Ink {
    [g, g, g]
}

// The §1 series, told apart as on the printed form's coloured plot — and still by weight in a
// black-and-white print (EPS thick, sales thin, prices as bars).
const EPS_INK: Ink = [0.08, 0.28, 0.66]; // blue, the thick line
const SALES_INK: Ink = [0.05, 0.45, 0.22]; // green, the thin line
const PRICE_INK: Ink = gray(0.0); // black bars
/// A value the analyst judged (and the calculations use): a dark blue, beside the « * » that
/// carries the fact in black and white.
const JUDGED_INK: Ink = [0.0, 0.16, 0.52];

// ── judged values (owner decision, Guy 2026-09-26) ──
// NAIC's rule: the calculations use the analyst's JUDGED values, and a judged value is marked as
// judged wherever it is printed — the « * » sigil (WinAnsi, survives a black-and-white print),
// explained by [`JUDGED_NOTE`], and in colour ([`JUDGED_INK`]) as a second channel. The colour
// runs between two zero-width private-use markers the text primitives read and never print.
/// The sigil after a judged value.
pub const JUDGED_SIGIL: &str = "*";

const JUDGED_ON: char = '\u{E000}';
const JUDGED_OFF: char = '\u{E001}';

/// Whether a laid-out line shows a judged value (its « * »).
pub(crate) fn carries_judged(s: &str) -> bool {
    s.contains(JUDGED_ON)
}

/// A figure the analyst judged, as printed: the figure, its « * », in the judged colour — kept on
/// one line (its inner spaces become no-break spaces, so « 46,6 %* » never splits). An absent
/// judgment stays the plain em-dash (nothing was judged, nothing to mark).
pub(crate) fn judged(figure: &str) -> String {
    if figure == EM_DASH || figure.is_empty() {
        return figure.to_string();
    }
    format!(
        "{JUDGED_ON}{}{JUDGED_SIGIL}{JUDGED_OFF}",
        figure.replace(' ', "\u{00A0}")
    )
}

// ── neutral formatting helpers (None → em-dash, never 0; exact-decimal display rounding) ──

/// The reader's number format (E03-REQ-29, 120), the report crate's mirror of the member's
/// setting: `Apostrophe` → `1'234.56` (the default), `Comma` → `1,234.56`, `Space` → `1 234,56`
/// (no-break space grouping, decimal comma). Pure spelling over the rounded decimal — no
/// arithmetic, the scale and the rounding come from `core::rounding`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NumberStyle {
    #[default]
    Apostrophe,
    Comma,
    Space,
}

/// The no-break space of the space format's grouping (WinAnsi 0xA0).
const GROUP_NBSP: char = '\u{00A0}';

impl NumberStyle {
    /// A decimal's canonical digits, grouped and marked for the format (a leading `-` kept).
    pub fn spell(self, d: Decimal) -> String {
        let canonical = d.to_string();
        let (negative, unsigned) = match canonical.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, canonical.as_str()),
        };
        let (integer, fraction) = match unsigned.split_once('.') {
            Some((i, f)) => (i, Some(f)),
            None => (unsigned, None),
        };
        let (group, mark) = match self {
            NumberStyle::Apostrophe => ('\'', '.'),
            NumberStyle::Comma => (',', '.'),
            NumberStyle::Space => (GROUP_NBSP, ','),
        };
        let mut out = String::with_capacity(canonical.len() + integer.len() / 3 + 1);
        if negative {
            out.push('-');
        }
        let len = integer.chars().count();
        for (i, digit) in integer.chars().enumerate() {
            if i != 0 && (len - i) % 3 == 0 {
                out.push(group);
            }
            out.push(digit);
        }
        if let Some(fraction) = fraction {
            out.push(mark);
            out.push_str(fraction);
        }
        out
    }

    pub(crate) fn fmt_dec(self, v: Option<Decimal>, field: DisplayField) -> String {
        match v {
            None => EM_DASH.to_string(),
            // G1 final (L6): the screen's path — `round_for_display`, never `normalize` — so a
            // « 4,0 % » on the screen is « 4,0 % » in the PDF, never « 4 % ».
            Some(d) => self.spell(round_for_display(d, field)),
        }
    }

    /// A large absolute figure in millions (the annexe's sales / pre-tax profit): ÷ 10^6, at most
    /// two decimals, trailing zeros dropped (« 6 910 », « 12,35 ») — the em-dash when absent.
    /// G3 review: a present non-zero figure is never printed « 0 » — below 0,005 M (a small
    /// issuer, a loss of a few thousand) it keeps the digits that make it non-zero (« 0,004 »,
    /// « −0,0035 »), sign included.
    pub(crate) fn millions(self, v: Option<steadyinvest_contract::Money>) -> String {
        match v.and_then(|m| m.as_decimal().checked_div(Decimal::from(1_000_000))) {
            None => EM_DASH.to_string(),
            Some(d) => self.spell(millions_shown(d)),
        }
    }

    pub(crate) fn money(self, v: Option<Decimal>) -> String {
        self.fmt_dec(v, DisplayField::Price)
    }

    pub(crate) fn num(self, v: Option<Decimal>) -> String {
        self.fmt_dec(v, DisplayField::PeRatio)
    }

    pub(crate) fn pct(self, v: Option<Decimal>) -> String {
        match v {
            None => EM_DASH.to_string(),
            Some(_) => format!("{} %", self.fmt_dec(v, DisplayField::Percent)),
        }
    }

    /// A percentage without its unit — for a table whose header already says « % » (the §2
    /// columns).
    pub(crate) fn pct_bare(self, v: Option<Decimal>) -> String {
        self.fmt_dec(v, DisplayField::Percent)
    }
}

/// The millions figure as shown: two decimals; a non-zero figure those would round to zero
/// keeps its own digits (to the cent of the absolute figure, 8 decimals, or exact below that).
/// Shared with the growth chart of the page (story 3.11, E03-REQ-144).
pub fn millions_shown(d: Decimal) -> Decimal {
    let two = round_for_display(d, DisplayField::Price);
    if !two.is_zero() || d.is_zero() {
        return two.normalize();
    }
    let fine = d.round_dp(8);
    if fine.is_zero() {
        d.normalize()
    } else {
        fine.normalize()
    }
}

/// A §3 column's « Total » (G1 F): the sum over EVERY year of the window, or the reason it cannot
/// be stated — never a partial sum over the known years passed off as the total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Total {
    Sum(Decimal),
    /// The window is empty: nothing to sum (the table has no row either).
    Empty,
    /// At least one year of the window has no figure in the column: `unknown` when an input is
    /// missing, `undefined` when the ratio's denominator is not positive (both can hold).
    Absent {
        unknown: bool,
        undefined: bool,
    },
    /// The sum left the decimal range (absent, never restarted from the next year).
    Overflow,
}

/// One year's cell of a §3 ratio column, as far as its total is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Entry {
    Known(Decimal),
    /// An input of the ratio is missing.
    Unknown,
    /// The ratio is undefined: its denominator (EPS, or the low price) is not positive.
    Undefined,
}

pub(crate) fn column_total(entries: Vec<Entry>) -> Total {
    let unknown = entries.contains(&Entry::Unknown);
    let undefined = entries.contains(&Entry::Undefined);
    if unknown || undefined {
        return Total::Absent { unknown, undefined };
    }
    let mut sum: Option<Decimal> = None;
    for e in entries {
        if let Entry::Known(v) = e {
            match sum.map_or(Some(v), |s| s.checked_add(v)) {
                Some(s) => sum = Some(s),
                None => return Total::Overflow,
            }
        }
    }
    sum.map_or(Total::Empty, Total::Sum)
}

/// Where the current price sits against the §4 zoning (G1 final, M1 / L9): in one of the three
/// zones (the engine's own interval comparators), below the forecast low, above the forecast
/// high — or `Absent` when there is no current price. Read off the price and the bounds, never off
/// the engine's `present_price_zone == None`, which means « absent » and « out of range » alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PricePlace {
    In(Zone),
    Below,
    Above,
    Absent,
}

pub(crate) fn price_place(z: &ZoneBounds, price: Option<Decimal>) -> PricePlace {
    let Some(p) = price else {
        return PricePlace::Absent;
    };
    if p < z.forecast_low {
        PricePlace::Below
    } else if p > z.forecast_high {
        PricePlace::Above
    } else if p <= z.buy_top {
        PricePlace::In(Zone::Buy)
    } else if p <= z.neutral_top {
        PricePlace::In(Zone::Neutral)
    } else {
        PricePlace::In(Zone::Sell)
    }
}

pub(crate) const EM_DASH: &str = "—";

// ── the document builder: coordinate layout + simple pagination ──

/// The kinds of prose line a [`Block`] holds — the same three as [`Doc::line`],
/// [`Doc::indent_line`] and [`Doc::small_line`].
#[derive(Clone, Copy)]
enum ProseKind {
    Body,
    Indent,
    Small,
}

impl ProseKind {
    /// `(x, size, line_h)`, as the matching `Doc` method lays it out.
    fn metrics(self) -> (f32, f32, f32) {
        match self {
            ProseKind::Body => (MARGIN, FONT, LINE_H),
            ProseKind::Indent => (MARGIN + 18.0, FONT, LINE_H),
            ProseKind::Small => (MARGIN, SMALL, LINE_H - 2.0),
        }
    }
}

/// G1 F — a run of prose lines gathered before it is drawn, so a keep-together reserve can
/// measure it with every wrapped line ([`Doc::block_height`]) instead of guessing a line count.
#[derive(Default)]
pub(crate) struct Block {
    lines: Vec<(ProseKind, String)>,
}

impl Block {
    pub(crate) fn line(&mut self, s: &str) {
        self.lines.push((ProseKind::Body, s.to_string()));
    }
    pub(crate) fn indent_line(&mut self, s: &str) {
        self.lines.push((ProseKind::Indent, s.to_string()));
    }
    pub(crate) fn small_line(&mut self, s: &str) {
        self.lines.push((ProseKind::Small, s.to_string()));
    }
    /// Whether one of its lines holds what `f` looks for.
    pub(crate) fn lines_carry(&self, f: fn(&str) -> bool) -> bool {
        self.lines.iter().any(|(_, s)| f(s))
    }
}

/// One header row of a grid, kept so it can be replayed on each continuation page (G1 C).
struct GridHeaderRow {
    cells: Vec<String>,
    numeric: std::ops::Range<usize>,
    font: f32,
}

/// Accumulates content across one or more A4 pages, tracking a top-origin cursor and starting a new
/// page when the next line would cross the bottom margin.
pub(crate) struct Doc<'w> {
    /// The catalogue the page furniture (footer, chart legend, zone bar) is worded from.
    say: Say<'w>,
    pages: Vec<Content>,
    cur: Content,
    y: f32,        // top-origin cursor (distance from the page top)
    grid_top: f32, // the top of the grid table currently being drawn (issue #104)
    // Issue #74 / G1 C: the current table's header rows — EVERY head row given before the first
    // body row. They are held back and
    // drawn together with the first body row (so they are never orphaned at a page foot), then
    // replayed, all of them, at the top of each continuation page when the table spans a break.
    grid_header: Vec<GridHeaderRow>,
    // Whether the current grid has started drawing (its header rows are on the page). A head row
    // given after that is an underlined body row (a totals row), never a header.
    grid_started: bool,
    // The font size of the grid being drawn (body, or caption for a wide table).
    grid_font: f32,
    // The page size (points): portrait A4. The text primitives flip y against PAGE_H; a page of
    // another height would start its content stream with a translate mapping that flip onto it.
    page_w: f32,
    page_h: f32,
    /// The print day and the revision that each page's footer names beside its number
    /// ([`Doc::stamp`]); `None` prints the notice alone.
    stamp: Option<(String, String)>,
}

impl<'w> Doc<'w> {
    pub(crate) fn new(say: Say<'w>) -> Self {
        Self::with_page(say, PAGE_W, PAGE_H)
    }

    fn with_page(say: Say<'w>, page_w: f32, page_h: f32) -> Self {
        Doc {
            say,
            pages: Vec::new(),
            cur: fresh_content(page_h),
            y: MARGIN,
            grid_top: MARGIN,
            grid_header: Vec::new(),
            grid_started: false,
            grid_font: FONT,
            page_w,
            page_h,
            stamp: None,
        }
    }

    /// Name the print day and the revision in each page's footer, with « Page x of y ».
    pub(crate) fn stamp(&mut self, printed: &str, revision: &str) {
        self.stamp = Some((printed.to_string(), revision.to_string()));
    }

    /// The usable width (the right margin's x) — layouts author against it, never the constant.
    pub(crate) fn right(&self) -> f32 {
        self.page_w - MARGIN
    }

    /// Ensure `need` points of vertical space remain on the current page; else start a new one.
    pub(crate) fn ensure(&mut self, need: f32) {
        if self.page_h - self.y - need < BOTTOM {
            self.new_page();
        }
    }

    /// Finish the page in progress and start a fresh one, resetting the cursor to the top margin.
    pub(crate) fn new_page(&mut self) {
        let finished = std::mem::replace(&mut self.cur, fresh_content(self.page_h));
        self.pages.push(finished);
        self.y = MARGIN;
    }

    /// Issue #104: reserve `need` points as ONE block so a heading + its table/chart never split
    /// across a page break (the §4 zone bar was orphaning). A no-op when the block already fits.
    pub(crate) fn keep_together(&mut self, need: f32) {
        self.ensure(need);
    }

    /// G1 final (L10) — [`keep_together`] for a block that may be taller than a page: reserved as
    /// one when a fresh page can hold it, else left to break where it must (never chasing a
    /// too-tall block onto a new page for nothing).
    pub(crate) fn keep_together_if_it_fits(&mut self, need: f32) {
        if need <= self.page_h - MARGIN - BOTTOM {
            self.ensure(need);
        }
    }

    pub(crate) fn gap(&mut self, h: f32) {
        self.y += h;
    }

    /// The document's title, fitted to the width of the page (a long company name ends in « … »).
    pub(crate) fn title(&mut self, s: &str) {
        self.ensure(TITLE_FONT + 10.0); // reserve the true advance (font + rule + gap)
        self.y += TITLE_FONT;
        let fitted = fit_in(s, self.page_w - 2.0 * MARGIN, TITLE_FONT, true);
        text_bold(&mut self.cur, MARGIN, self.y, TITLE_FONT, &fitted);
        self.y += 6.0;
        hline(&mut self.cur, MARGIN, self.page_w - MARGIN, self.y, 1.0);
        self.y += 4.0;
    }

    pub(crate) fn section(&mut self, s: &str) {
        // Issue #104: a heading keeps room for its header + a few rows, so it never dangles alone at
        // a page foot with its table pushed to the next page.
        self.keep_together(HEAD_FONT + 5.0 * LINE_H);
        self.y += HEAD_FONT;
        text_bold(&mut self.cur, MARGIN, self.y, HEAD_FONT, s);
        self.y += 4.0;
        hline(&mut self.cur, MARGIN, self.page_w - MARGIN, self.y, 0.5);
        self.y += LINE_H - 4.0;
    }

    pub(crate) fn line(&mut self, s: &str) {
        let (x, size, line_h) = ProseKind::Body.metrics();
        self.prose(s, x, size, line_h);
    }

    /// A caption-sized line (the form's small print: formulas, footnotes).
    pub(crate) fn small_line(&mut self, s: &str) {
        let (x, size, line_h) = ProseKind::Small.metrics();
        self.prose(s, x, size, line_h);
    }

    /// A body line indented under its lettered parent (the §4 candidates, the zoning lines).
    pub(crate) fn indent_line(&mut self, s: &str) {
        let (x, size, line_h) = ProseKind::Indent.metrics();
        self.prose(s, x, size, line_h);
    }

    /// One line of prose from `x`, wrapped at the right margin (the 7.5 walk: a reader's long note
    /// ran off the page) — each further line takes another `line_h`.
    fn prose(&mut self, s: &str, x: f32, size: f32, line_h: f32) {
        for chunk in wrap_to_width(s, self.right() - x, size) {
            self.ensure(line_h);
            self.y += size;
            text(&mut self.cur, x, self.y, size, &chunk);
            self.y += line_h - size;
        }
    }

    /// The height a [`Block`] takes once laid out — every wrapped line counted (G1 F).
    pub(crate) fn block_height(&self, b: &Block) -> f32 {
        b.lines
            .iter()
            .map(|(kind, s)| {
                let (x, size, line_h) = kind.metrics();
                wrap_to_width(s, self.right() - x, size).len() as f32 * line_h
            })
            .sum()
    }

    /// Lay out a [`Block`]'s lines, in order.
    pub(crate) fn block(&mut self, b: &Block) {
        for (kind, s) in &b.lines {
            let (x, size, line_h) = kind.metrics();
            self.prose(s, x, size, line_h);
        }
    }

    /// Two facts on one line, at the left and at the page's middle (the form's paired growth lines).
    pub(crate) fn two_columns(&mut self, left: &str, right: &str) {
        self.ensure(LINE_H);
        self.y += FONT;
        text(&mut self.cur, MARGIN, self.y, FONT, left);
        text(&mut self.cur, self.page_w / 2.0 + 6.0, self.y, FONT, right);
        self.y += LINE_H - FONT;
    }

    /// Issue #207 — the form's identity block: a boxed grid of `label : value` pairs, `rows` rows
    /// of three pairs each. Labels in small print above the values, the box ruled between columns.
    /// G1 F: each label and value is fitted to its column's padded width at the real Helvetica
    /// widths (an over-long company or dossier name ends in « … »), never cut by a character
    /// count that lets a wide name run over the next cell.
    ///
    /// G1 final (L7): a value may carry an explicit line break (`\n`) — its row grows by a line
    /// (the « Données » value keeps « et saisie manuelle » on its own line when the providers
    /// fill the first).
    pub(crate) fn header_box(&mut self, rows: &[[(&str, &str); 3]]) {
        let value_step = FONT + 1.5;
        let row_h = |row: &[(&str, &str); 3]| {
            let lines = row
                .iter()
                .map(|(_, v)| v.split('\n').count())
                .max()
                .unwrap_or(1);
            LINE_H + SMALL + 2.0 + (lines - 1) as f32 * value_step
        };
        let h = rows.iter().map(row_h).sum::<f32>() + 4.0;
        self.ensure(h + 4.0);
        let (x0, x1) = (MARGIN, self.page_w - MARGIN);
        let col_w = (x1 - x0) / 3.0;
        let top = self.y;
        stroke_rect(&mut self.cur, x0, top, x1 - x0, h, 0.6);
        for c in 1..3 {
            vline(&mut self.cur, x0 + col_w * c as f32, top, top + h, 0.4);
        }
        let mut ry = top + 2.0;
        for (r, row) in rows.iter().enumerate() {
            if r > 0 {
                hline(&mut self.cur, x0, x1, ry - 1.0, 0.4);
            }
            let room = header_room(col_w);
            for (c, (label, value)) in row.iter().enumerate() {
                let x = x0 + col_w * c as f32 + CELL_PAD;
                text(
                    &mut self.cur,
                    x,
                    ry + SMALL,
                    SMALL,
                    &fit(label, room, SMALL),
                );
                for (k, line) in value.split('\n').enumerate() {
                    text(
                        &mut self.cur,
                        x,
                        ry + SMALL + value_step + k as f32 * value_step,
                        FONT,
                        &fit(line, room, FONT),
                    );
                }
            }
            ry += row_h(row);
        }
        self.y = top + h + 3.0;
    }

    /// A grid row whose cells from index `numeric_from` are RIGHT-aligned inside their column (the
    /// form's figures line up on their units); the cells before stay left-aligned (labels).
    pub(crate) fn grid_row_num(
        &mut self,
        cells: &[&str],
        edges: &[f32],
        head: bool,
        numeric_from: usize,
    ) {
        self.grid_font = FONT;
        self.grid_row_num_sized(cells, edges, head, numeric_from);
    }

    /// [`grid_row_num`] in the caption size (a wide table such as §2's ten year columns).
    pub(crate) fn grid_row_small(
        &mut self,
        cells: &[&str],
        edges: &[f32],
        head: bool,
        numeric_from: usize,
    ) {
        self.grid_font = SMALL;
        self.grid_row_num_sized(cells, edges, head, numeric_from);
    }

    fn grid_row_num_sized(
        &mut self,
        cells: &[&str],
        edges: &[f32],
        head: bool,
        numeric_from: usize,
    ) {
        self.grid_row_sized(cells, edges, head, numeric_from..usize::MAX);
    }

    fn grid_row_sized(
        &mut self,
        cells: &[&str],
        edges: &[f32],
        head: bool,
        numeric: std::ops::Range<usize>,
    ) {
        if head && !self.grid_started {
            // A header row: held back and drawn with the first body row (G1 C).
            self.grid_header.push(GridHeaderRow {
                cells: cells.iter().map(|s| s.to_string()).collect(),
                numeric,
                font: self.grid_font,
            });
            return;
        }
        let height = self.grid_row_height(cells, edges);
        self.grid_break_before(height, edges);
        self.draw_grid_cells_aligned(cells, edges, head, numeric);
    }

    /// Make room for the next `need` points of grid rows (G1 C / D). Before the first body row the
    /// held-back header rows are drawn first, and they move to the next page WITH that row when
    /// both do not fit (a header row is never orphaned at a page foot). Later, a row that does not
    /// fit closes the box, starts a new page and replays EVERY header row there. A block taller
    /// than a whole page is not chased from page to page: at the top of a page it is drawn as is.
    fn grid_break_before(&mut self, need: f32, edges: &[f32]) {
        let at_top = self.y <= MARGIN + 0.5;
        if !self.grid_started {
            let head_h = self.grid_header_height(edges);
            if self.page_h - self.y - head_h - need < BOTTOM && !at_top {
                // Nothing of this grid is on the page yet: no box to close.
                self.new_page();
                self.grid_top = self.y;
            }
            self.draw_grid_header(edges);
            self.grid_started = true;
            return;
        }
        if self.page_h - self.y - need < BOTTOM && !at_top {
            self.close_grid_box(edges);
            self.new_page();
            self.grid_top = self.y;
            self.draw_grid_header(edges);
        }
    }

    /// The height the current grid's header rows take together.
    fn grid_header_height(&mut self, edges: &[f32]) -> f32 {
        let font = self.grid_font;
        let header = std::mem::take(&mut self.grid_header);
        let mut h = 0.0;
        for row in &header {
            self.grid_font = row.font;
            let cells: Vec<&str> = row.cells.iter().map(String::as_str).collect();
            h += self.grid_row_height(&cells, edges);
        }
        self.grid_header = header;
        self.grid_font = font;
        h
    }

    /// Draw every header row of the current grid at the cursor, each in its own size.
    fn draw_grid_header(&mut self, edges: &[f32]) {
        let font = self.grid_font;
        let header = std::mem::take(&mut self.grid_header);
        for row in &header {
            self.grid_font = row.font;
            let cells: Vec<&str> = row.cells.iter().map(String::as_str).collect();
            self.draw_grid_cells_aligned(&cells, edges, true, row.numeric.clone());
        }
        self.grid_header = header;
        self.grid_font = font;
    }

    /// Each cell's lines and point size, laid out in its column by [`cell_layout`] (a cell never
    /// crosses a rule, and a figure is never cut).
    fn grid_cell_lines(&self, cells: &[&str], edges: &[f32]) -> Vec<(Vec<String>, f32)> {
        cells
            .iter()
            .enumerate()
            .map(|(i, s)| match edges.get(i + 1) {
                Some(right) => cell_layout(s, right - edges[i], self.grid_font, false),
                None => (vec![s.to_string()], self.grid_font),
            })
            .collect()
    }

    /// The extra height a wrapped cell's further lines take.
    fn grid_line_step(&self) -> f32 {
        self.grid_font + 2.5
    }

    fn grid_row_height(&self, cells: &[&str], edges: &[f32]) -> f32 {
        let lines = self
            .grid_cell_lines(cells, edges)
            .iter()
            .map(|(l, _)| l.len())
            .max()
            .unwrap_or(1)
            .max(1);
        LINE_H + (lines - 1) as f32 * self.grid_line_step()
    }

    /// The height one grid row will take at `font` — measured before a table is drawn (G1 final,
    /// L10: the §3 block is reserved whole).
    pub(crate) fn grid_rows_height(&mut self, cells: &[&str], edges: &[f32], font: f32) -> f32 {
        let saved = self.grid_font;
        self.grid_font = font;
        let h = self.grid_row_height(cells, edges);
        self.grid_font = saved;
        h
    }

    /// The body of a grid row: its cells at the cursor, wrapped within their columns, the ones in
    /// `numeric` right-aligned; a header row is underlined across the table width.
    fn draw_grid_cells_aligned(
        &mut self,
        cells: &[&str],
        edges: &[f32],
        head: bool,
        numeric: std::ops::Range<usize>,
    ) {
        let step = self.grid_line_step();
        let lines = self.grid_cell_lines(cells, edges);
        let rows = lines.iter().map(|(l, _)| l.len()).max().unwrap_or(1).max(1);
        let top = self.y + self.grid_font;
        for (i, (cell_lines, size)) in lines.iter().enumerate() {
            let size = *size;
            for (k, line) in cell_lines.iter().enumerate() {
                let y = top + k as f32 * step;
                let Some(right) = edges.get(i + 1) else {
                    text(&mut self.cur, edges[i] + CELL_PAD, y, size, line);
                    continue;
                };
                let x = cell_x(
                    numeric.contains(&i),
                    edges[i],
                    *right,
                    text_width(line, size),
                );
                text(&mut self.cur, x, y, size, line);
            }
        }
        self.y = top + (rows - 1) as f32 * step + (LINE_H - self.grid_font);
        if head {
            hline(
                &mut self.cur,
                edges[0],
                edges[edges.len() - 1],
                self.y - 1.5,
                0.6,
            );
        }
    }

    /// Issue #104 — start a boxed grid table. Reserve only the header + first row together (the
    /// section heading already reserved a few rows), and record the table top so [`grid_end`] can
    /// draw the outer box + column rules. Issue #74: a grid may SPAN page breaks — a body row that
    /// does not fit closes the box at a break and replays the header rows on the continuation page.
    pub(crate) fn grid_begin(&mut self, _rows: usize) {
        self.keep_together(2.0 * LINE_H + 4.0);
        self.grid_top = self.y;
        self.grid_header.clear();
        self.grid_started = false;
    }

    /// Draw the grid's outer box from [`grid_top`] to the current cursor + a vertical rule at each
    /// interior column boundary. Called at each page break (for the portion on the closing page) and
    /// once more by [`grid_end`] for the final portion — the visible SSG grid (high-fidelity forms).
    fn close_grid_box(&mut self, edges: &[f32]) {
        let (top, bottom) = (self.grid_top - 1.0, self.y + 1.0);
        let left = edges[0];
        let right = edges[edges.len() - 1];
        stroke_rect(&mut self.cur, left, top, right - left, bottom - top, 0.6);
        for e in &edges[1..edges.len() - 1] {
            vline(&mut self.cur, *e, top, bottom, 0.4);
        }
    }

    /// Close the grid: draw its header rows if no body row did (a header-only table), box the
    /// final (or only) page's portion, then advance past it.
    pub(crate) fn grid_end(&mut self, edges: &[f32]) {
        if !self.grid_started {
            self.grid_break_before(0.0, edges);
        }
        self.close_grid_box(edges);
        self.grid_header.clear();
        self.grid_started = false;
        self.y += 2.0;
    }

    /// Issue #105 / #207 — the §1 semi-log growth chart, filling the rest of page 1 like the printed
    /// form. Sales / EPS / Price on log scales (each series its own — issue #25; the EPS scale is the
    /// labelled one), the yearly high–low PRICE as vertical bars, the est-high / est-low EPS
    /// projection over the forecast horizon, and the form's growth GUIDE lines (5–30 % compound
    /// from the last positive EPS point, light grey, labelled in the right margin). Readable in
    /// black and white: weight + dash + shade; the series' hues (owner decision, 2026-09-26) are a
    /// second channel only. Nothing is drawn when there is no plottable data (the annexe already
    /// carries the em-dashes).
    ///
    /// G1 F: the x axis is by YEAR (a gap year keeps its place, the years after it do not slide
    /// left); the guides and the projection run from their anchor year over exactly the horizon, so
    /// each is drawn at the slope it is labelled with; the plot's height is measured after any page
    /// break; a year with only one of its high / low prices still shows that price as a tick; and
    /// the form's quarterly box sits BELOW the plot (owner decision 7), never over plotted data.
    ///
    /// Story 3.11 (E03-REQ-144 to 148): sales are drawn in millions; with one axis (the NAIC form's
    /// single grid) every series shares one semi-log scale graduated on the left; with
    /// `separate_axes` sales are graduated on the left and the per-share values (EPS, prices, the
    /// guides, the projection) on the right. Each axis is fitted to its values on 1-2-5 ticks, and
    /// both give a decade the same height, so that equal slopes are equal growth on either.
    pub(crate) fn growth_chart(
        &mut self,
        frame: &crate::form::StudyFrame,
        nf: NumberStyle,
        separate_axes: bool,
    ) {
        use steadyinvest_core::normalize::YearUsability;
        let series = &frame.series;
        let outputs = frame.snapshot.outputs();
        let pts_of = |get: &dyn Fn(&CanonicalYear) -> Option<Decimal>| {
            series
                .iter()
                .filter_map(|cy| {
                    get(cy)
                        .and_then(|d| d.to_f64())
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .map(|v| (cy.year, v))
                })
                .collect::<Vec<(i32, f64)>>()
        };
        // E03-REQ-144 — sales in millions, as on the NAIC form; the facts keep full units. One
        // source for the scale and the line: drawn in other units, the line leaves its axis.
        let sales_points: Vec<(i32, Option<f64>)> = series
            .iter()
            .map(|cy| (cy.year, cy.sales.and_then(|d| d.to_f64()).map(|v| v / 1e6)))
            .collect();
        let sales: Vec<(i32, f64)> = sales_points
            .iter()
            .filter_map(|&(y, v)| v.filter(|v| v.is_finite() && *v > 0.0).map(|v| (y, v)))
            .collect();
        let eps = pts_of(&|cy| cy.eps);
        let highs = pts_of(&|cy| cy.high_price);
        let lows = pts_of(&|cy| cy.low_price);
        let est_high = outputs
            .growth
            .estimated_high_eps
            .and_then(|d| d.to_f64())
            .filter(|v| v.is_finite() && *v > 0.0);
        let est_low = outputs
            .growth
            .estimated_low_eps
            .and_then(|d| d.to_f64())
            .filter(|v| v.is_finite() && *v > 0.0);

        let (Some(first_year), Some(last_year)) = (
            series.iter().map(|y| y.year).min(),
            series.iter().map(|y| y.year).max(),
        ) else {
            return;
        };
        if sales.is_empty() && eps.is_empty() && highs.is_empty() && lows.is_empty() {
            return;
        }
        let horizon = FORECAST_HORIZON_YEARS as i32;
        // The guides start from the last POSITIVE EPS point (a log scale has no place for the
        // others), named in the scale note — it may lie years before the latest year.
        let anchor = eps.last().copied();
        // G1 F review — the projection starts where the estimates start: they are the EPS a
        // horizon after the latest usable year, on the trend line when
        // they derive from it, else from THAT year's EPS. When that EPS is not positive there is no honest start on a log scale — a line from an older positive
        // EPS would draw a path the estimates do not describe — so the projection is not drawn,
        // and the note says why.
        let base_year = series
            .iter()
            .filter(|y| matches!(y.usability, YearUsability::Usable))
            .map(|y| y.year)
            .max();
        // An estimate that comes from the trend line starts on that line, not on the year's own EPS.
        let growth = &outputs.growth;
        let line = growth.eps_line.as_ref().ok().filter(|_| {
            growth
                .estimated_high_eps_source
                .is_some_and(|s| s != EstimateSource::Entered)
        });
        // E01-REQ-26 (ssg-1.7.0) — a derived estimate starts where the engine starts it: the
        // trailing twelve months, the latest fiscal year or the line, each in its own year.
        let projection_start = projection_path(base_year, line, &growth.eps_start, &eps);
        let has_estimate = est_high.is_some() || est_low.is_some();
        // The note names the year the projection is drawn from, and the line only when it starts
        // on it.
        let scale_note = chart_scale_note(
            self.say,
            anchor.map(|a| a.0),
            projection_start.map(|p| p.start_year).or(base_year),
            projection_start.map(|p| p.on_line),
            has_estimate,
            line.and(growth.estimated_high_eps_source),
            separate_axes,
        );
        let legend = self.say.t("pdf-chart-legend");
        let judged_note = self.say.t("pdf-judged-note");

        // What goes under the plot: the year labels, the legend and the scale note (measured with
        // their wrapped lines), then the caller's gap, the growth lines — (1) and (3) side by side,
        // (2) and (4) a line each, the start of each projection — and the judged-value note.
        let small_h = |s: &str| {
            let (x, size, line_h) = ProseKind::Small.metrics();
            wrap_to_width(s, self.right() - x, size).len() as f32 * line_h
        };
        let reserved_below = 13.0
            + small_h(&legend)
            + small_h(&scale_note)
            + 2.0
            + 3.0 * LINE_H
            // …the start of each projection, a line each (E01-REQ-26)…
            + 2.0 * LINE_H
            // …and the judged-value note under the (2) and (4) lines (owner decision,
            // 2026-09-26: the sigil is explained on the page that carries it).
            + small_h(&judged_note)
            // The axis titles above the plot.
            + AXIS_TITLE_H;
        // Break first, THEN measure: after a page break the plot fills the new page too.
        self.ensure(CHART_MIN_H + reserved_below);
        let chart_h = (self.page_h - self.y - BOTTOM - reserved_below).max(CHART_MIN_H);
        let top = self.y + AXIS_TITLE_H;
        let x0 = MARGIN + CHART_AXIS_W;
        let py = |v: f64, lmin: f64, lmax: f64| {
            let t = ((v.max(1e-9).log10() - lmin) / (lmax - lmin)).clamp(0.0, 1.0);
            top + (f64::from(chart_h) * (1.0 - t)) as f32
        };

        // Story 3.11 — the per-share values (EPS, its projection and guides, the prices) share
        // one scale; sales take it too with one axis, or their own with separate axes. Each scale
        // is fitted on 1-2-5 ticks, and both give a decade the same height (E03-REQ-145, 148).
        let vals = |pts: &[(i32, f64)]| pts.iter().map(|p| p.1).collect::<Vec<f64>>();
        let mut share_vals = vals(&eps);
        share_vals.extend(vals(&highs));
        share_vals.extend(vals(&lows));
        share_vals.extend(est_high);
        share_vals.extend(est_low);
        // The steepest guide's end reserves headroom — kept only when finite and positive.
        if let Some((ly, lv)) = anchor {
            let (_, top_guide) = guide_end(ly, lv, GUIDE_RATES_PCT[GUIDE_RATES_PCT.len() - 1]);
            share_vals.extend(Some(top_guide).filter(|v| v.is_finite() && *v > 0.0));
        }
        let (sales_b, share_b) = if separate_axes {
            match (
                fitted_log_bounds(&vals(&sales)),
                fitted_log_bounds(&share_vals),
            ) {
                (Some(a), Some(b)) => {
                    let (a, b) = same_decades(a, b);
                    (Some(a), Some(b))
                }
                other => other,
            }
        } else {
            let mut all = vals(&sales);
            all.extend(share_vals.iter().copied());
            let one = fitted_log_bounds(&all);
            (one, one)
        };
        let (price_b, eps_b) = (share_b, share_b);
        // With separate axes the per-share labels stand right of the frame, before the guides'
        // rates: the frame gives them their room, so the rates end where they end with one axis.
        let x1 = self.page_w
            - MARGIN
            - if separate_axes {
                right_axis_room(share_b, nf)
            } else {
                0.0
            };
        let plot_w = x1 - x0;
        let (origin, span) = year_domain(first_year, last_year);
        let px = |year: f64| year_x(year, origin, span, x0, plot_w);

        stroke_rect(&mut self.cur, x0, top, plot_w, chart_h, 0.6);
        let axis_years = axis_years(first_year, last_year);
        // Owner decision (Guy, 2026-09-26), NAIC semi-log paper: a light vertical for EVERY year
        // of the axis — the five forecast years included, the plot runs over them — and the
        // minor decade lines (3, 4, 6 … 9 × 10^k), both lighter than the labelled gridlines and
        // than the curves; drawn first, so everything else lies over them.
        for year in axis_years.clone() {
            let x = px(f64::from(year));
            polyline(
                &mut self.cur,
                &[(x, top), (x, top + chart_h)],
                MINOR_GRID_W,
                gray(MINOR_GRID_GRAY),
                &[],
            );
        }
        if let Some((lmin, lmax)) = eps_b {
            for v in minor_ticks(lmin, lmax) {
                let gy = py(v, lmin, lmax);
                polyline(
                    &mut self.cur,
                    &[(x0, gy), (x1, gy)],
                    MINOR_GRID_W,
                    gray(MINOR_GRID_GRAY),
                    &[],
                );
            }
        }
        // The labelled 1 / 2 / 5 × 10^k gridlines of the per-share scale (the one shared scale
        // with one axis); a label that would come too close to one kept is left out (E03-REQ-146).
        let spaced_ticks = |b: (f64, f64)| {
            let ticks: Vec<(f64, f32)> = ticks_125(b.0, b.1)
                .into_iter()
                .map(|v| (v, py(v, b.0, b.1)))
                .collect();
            let kept = spaced_labels(&ticks, AXIS_TICK_SIZE + AXIS_TICK_GAP);
            ticks
                .into_iter()
                .enumerate()
                .map(move |(i, (v, y))| (v, y, kept.contains(&i)))
                .collect::<Vec<_>>()
        };
        let mut right_w = 0.0f32;
        if let Some(b) = share_b {
            for (v, gy, labelled) in spaced_ticks(b) {
                polyline(
                    &mut self.cur,
                    &[(x0, gy), (x1, gy)],
                    0.3,
                    gray(GRID_GRAY),
                    &[],
                );
                if !labelled {
                    continue;
                }
                let lbl = axis_label(v, nf);
                if separate_axes {
                    // The per-share axis on the right of the frame.
                    text(&mut self.cur, x1 + 2.0, gy + 2.5, AXIS_TICK_SIZE, &lbl);
                    right_w = right_w.max(text_width(&lbl, AXIS_TICK_SIZE));
                } else {
                    text_right(&mut self.cur, x0 - 2.0, gy + 2.5, AXIS_TICK_SIZE, &lbl);
                }
            }
        }
        // With separate axes, sales are graduated on the left: a short tick outside the frame.
        if let (true, Some(b)) = (separate_axes, sales_b) {
            for (v, gy, labelled) in spaced_ticks(b) {
                polyline(
                    &mut self.cur,
                    &[(x0 - 1.5, gy), (x0, gy)],
                    0.4,
                    gray(0.0),
                    &[],
                );
                if labelled {
                    let lbl = axis_label(v, nf);
                    text_right(&mut self.cur, x0 - 2.0, gy + 2.5, AXIS_TICK_SIZE, &lbl);
                }
            }
        }
        // The axis titles, above the plot (E03-REQ-144, 147).
        let title_y = top - 3.0;
        if separate_axes {
            text(
                &mut self.cur,
                MARGIN,
                title_y,
                AXIS_TICK_SIZE,
                &self.say.t("pdf-axis-sales"),
            );
            text_right(
                &mut self.cur,
                self.page_w - MARGIN,
                title_y,
                AXIS_TICK_SIZE,
                &self.say.t("pdf-axis-per-share"),
            );
        } else {
            text(
                &mut self.cur,
                MARGIN,
                title_y,
                AXIS_TICK_SIZE,
                &self.say.t("pdf-axis-one"),
            );
        }
        // The guides' rate labels stand right of the frame, beyond the right axis's labels.
        let guide_x = if separate_axes {
            x1 + 2.0 + right_w + 3.0
        } else {
            x1 + 2.0
        };
        // Issue #207 — the growth guide lines: from the last positive EPS point, each rate
        // compounded over the horizon and ending at the anchor year + the horizon, light grey.
        // Owner decision (Guy, 2026-09-26): their rate labels sit in the right margin, just
        // outside the frame at the height each guide ends — the dotted projection runs INSIDE
        // the frame, so it can never cross a label (it used to run through « 20 % »).
        if let (Some((lmin, lmax)), Some((ly, lv))) = (eps_b, anchor) {
            let (ox, oy) = (px(f64::from(ly)), py(lv, lmin, lmax));
            let mut label_ys: Vec<(u32, f32)> = Vec::new();
            for rate in GUIDE_RATES_PCT {
                let (ey_year, end) = guide_end(ly, lv, rate);
                let (ex, ey) = (px(f64::from(ey_year)), py(end, lmin, lmax));
                polyline(
                    &mut self.cur,
                    &[(ox, oy), (ex, ey)],
                    0.4,
                    gray(GUIDE_GRAY),
                    &[],
                );
                label_ys.push((rate, ey + 2.0));
            }
            // G3 review: spread around their natural heights and kept beside the frame; a
            // label away from its guide's end (moved to make room, or a guide ending before
            // the frame — its anchor year earlier than the last year) is tied to it by a faint
            // dotted leader.
            let rows = guide_label_rows(
                &label_ys,
                GUIDE_LABEL_SIZE + 1.0,
                top + GUIDE_LABEL_SIZE,
                top + chart_h,
            );
            for (rate, y) in rows {
                let (ey_year, end) = guide_end(ly, lv, rate);
                let (ex, ey) = (px(f64::from(ey_year)), py(end, lmin, lmax));
                let mid = y - GUIDE_LABEL_SIZE / 3.0;
                if (mid - ey).abs() > 1.0 || ex < x1 - 1.0 {
                    polyline(
                        &mut self.cur,
                        &[(ex, ey), (x1, mid)],
                        0.3,
                        gray(GUIDE_GRAY),
                        &[0.6, 1.2],
                    );
                }
                text(
                    &mut self.cur,
                    guide_x,
                    y,
                    GUIDE_LABEL_SIZE,
                    &format!("{rate} %"),
                );
            }
        }
        // The yearly high–low price bars (price scale): a vertical segment with short caps. A year
        // with only one of the two prices still shows it, as a lone cap (never dropped).
        if let Some((lmin, lmax)) = price_b {
            let mut years: Vec<i32> = highs.iter().chain(lows.iter()).map(|p| p.0).collect();
            years.sort_unstable();
            years.dedup();
            let cap = |cur: &mut Content, x: f32, y: f32| {
                polyline(cur, &[(x - 2.0, y), (x + 2.0, y)], 0.8, PRICE_INK, &[]);
            };
            for year in years {
                let x = px(f64::from(year));
                let hi = highs
                    .iter()
                    .find(|p| p.0 == year)
                    .map(|p| py(p.1, lmin, lmax));
                let lo = lows
                    .iter()
                    .find(|p| p.0 == year)
                    .map(|p| py(p.1, lmin, lmax));
                if let (Some(yh), Some(yl)) = (hi, lo) {
                    polyline(&mut self.cur, &[(x, yh), (x, yl)], 0.8, PRICE_INK, &[]);
                }
                for y in hi.into_iter().chain(lo) {
                    cap(&mut self.cur, x, y);
                }
            }
        }
        // The Sales (thin) and EPS (thick) lines, each on its own scale — told apart by weight in
        // black and white, and by hue in colour (owner decision, 2026-09-26). G1 final (M2 / L5):
        // each line is drawn run by run — it breaks at a missing year and at a value the log
        // scale cannot hold, and a lone point shows as a dot.
        let draw = |cur: &mut Content,
                    runs: &[Vec<(i32, f64)>],
                    b: Option<(f64, f64)>,
                    w: f32,
                    ink: Ink| {
            let Some((lmin, lmax)) = b else {
                return;
            };
            for run in runs {
                let p: Vec<(f32, f32)> = run
                    .iter()
                    .map(|(year, v)| (px(f64::from(*year)), py(*v, lmin, lmax)))
                    .collect();
                match p.as_slice() {
                    [(x, y)] => {
                        let r = w + 0.6;
                        fill_rect_ink(cur, x - r, y - r, 2.0 * r, 2.0 * r, ink);
                    }
                    _ => polyline(cur, &p, w, ink, &[]),
                }
            }
        };
        let runs_of = |get: &dyn Fn(&CanonicalYear) -> Option<Decimal>| {
            plot_runs(
                &series
                    .iter()
                    .map(|cy| (cy.year, get(cy).and_then(|d| d.to_f64())))
                    .collect::<Vec<_>>(),
            )
        };
        draw(
            &mut self.cur,
            &plot_runs(&sales_points),
            sales_b,
            0.8,
            SALES_INK,
        );
        draw(&mut self.cur, &runs_of(&|cy| cy.eps), eps_b, 1.6, EPS_INK);
        // Projection to est-high / est-low (dotted, EPS scale, the EPS line's hue): from its start,
        // in the start's own year (`projection_path`), to the latest usable year + the horizon — or
        // not drawn (see `base_year`).
        if let (Some((lmin, lmax)), Some(path)) = (eps_b, projection_start) {
            let (ox, oy) = (
                px(f64::from(path.start_year)),
                py(path.start_value, lmin, lmax),
            );
            let ex = px(f64::from(path.base_year + horizon));
            for (est, w) in [(est_high, 1.2), (est_low, 1.0)] {
                if let Some(v) = est {
                    polyline(
                        &mut self.cur,
                        &[(ox, oy), (ex, py(v, lmin, lmax))],
                        w,
                        EPS_INK,
                        &[1.5, 2.0],
                    );
                }
            }
        }
        // Issue #104 / owner decision (Guy, 2026-09-26) — a label under EVERY year of the axis,
        // the forecast years included (the axis used to stop at the last historical year while
        // the plot ran five years further); thinned only when the years are too close to hold
        // one label each.
        let year_step = px(f64::from(first_year) + 1.0) - px(f64::from(first_year));
        let every = label_stride(year_step, AXIS_LABEL_SIZE);
        for (i, year) in axis_years.enumerate() {
            if i % every != 0 {
                continue;
            }
            text_centered(
                &mut self.cur,
                px(f64::from(year)),
                top + chart_h + 9.0,
                AXIS_LABEL_SIZE,
                &year.to_string(),
            );
        }
        self.y = top + chart_h + 13.0;
        self.small_line(&legend);
        self.small_line(&scale_note);
    }

    /// Issue #105 — the §4 zone bar. A horizontal band from forecast-low to forecast-high split into
    /// the three zones (low / median / high), greyscale-shaded (light → dark) with a label in each,
    /// and a marker at the current price. Greyscale-safe: the bands read by shade + label + position,
    /// never hue. Nothing is drawn when the forecast is incomplete (the §4 text already says so).
    pub(crate) fn zone_bar(
        &mut self,
        zones: Option<&ZoneBounds>,
        current_price: Option<Decimal>,
        nf: NumberStyle,
    ) {
        let say = self.say;
        let (low, middle, high) = (
            say.t("verdict-zone-buy"),
            say.t("verdict-zone-hold"),
            say.t("verdict-zone-sell"),
        );
        let Some(z) = zones else {
            return;
        };
        let lo = z.forecast_low.to_f64().unwrap_or(0.0);
        let hi = z.forecast_high.to_f64().unwrap_or(0.0);
        let buy = z.buy_top.to_f64().unwrap_or(0.0);
        let neu = z.neutral_top.to_f64().unwrap_or(0.0);
        if hi <= lo {
            return;
        }
        self.ensure(ZONEBAR_H_RESERVE);
        let (x0, x1) = (MARGIN, self.page_w - MARGIN);
        let w = x1 - x0;
        let top = self.y + 10.0; // room above for the current-price marker label
        let fx =
            |price: f64| x0 + (((price - lo) / (hi - lo)).clamp(0.0, 1.0) * f64::from(w)) as f32;

        // Three zones, greyscale shades (low zone lightest, high zone darkest).
        fill_rect(&mut self.cur, x0, top, fx(buy) - x0, ZONEBAR_H, 0.86);
        fill_rect(
            &mut self.cur,
            fx(buy),
            top,
            fx(neu) - fx(buy),
            ZONEBAR_H,
            0.70,
        );
        fill_rect(&mut self.cur, fx(neu), top, x1 - fx(neu), ZONEBAR_H, 0.52);
        stroke_rect(&mut self.cur, x0, top, w, ZONEBAR_H, 0.5);

        // Zone labels centered in each zone.
        let mid_y = top + ZONEBAR_H / 2.0 + 3.0;
        text_centered(&mut self.cur, (x0 + fx(buy)) / 2.0, mid_y, 8.0, &low);
        text_centered(
            &mut self.cur,
            (fx(buy) + fx(neu)) / 2.0,
            mid_y,
            8.0,
            &middle,
        );
        text_centered(&mut self.cur, (fx(neu) + x1) / 2.0, mid_y, 8.0, &high);

        // Boundary prices under the bar.
        let by = top + ZONEBAR_H + 9.0;
        text(&mut self.cur, x0, by, 7.0, &nf.money(Some(z.forecast_low)));
        text_centered(&mut self.cur, fx(buy), by, 7.0, &nf.money(Some(z.buy_top)));
        text_centered(
            &mut self.cur,
            fx(neu),
            by,
            7.0,
            &nf.money(Some(z.neutral_top)),
        );
        let hi_lbl = nf.money(Some(z.forecast_high));
        text_right(&mut self.cur, x1, by, 7.0, &hi_lbl);

        // Current-price marker: a vertical line through the bar + a caption above. G1 final (L9):
        // a price outside the range is never pinned on the edge as if it stood at the edge price —
        // an arrow at that edge points OUT of the bar and the caption says the price is outside.
        // No price → no marker (M1; the §4 text says it is absent).
        let price = nf.money(current_price);
        let caption = |id: &str| say.with(id, &[("price", &price)]);
        match price_place(z, current_price) {
            PricePlace::In(_) => {
                let cp = current_price.and_then(|d| d.to_f64()).unwrap_or(lo);
                let mx = fx(cp);
                polyline(
                    &mut self.cur,
                    &[(mx, top - 4.0), (mx, top + ZONEBAR_H + 2.0)],
                    1.3,
                    gray(0.0),
                    &[],
                );
                // Kept inside the margins: a price near an edge never runs its caption off.
                let label = caption("pdf-bar-price");
                let half = text_width(&label, 7.0) / 2.0;
                let cx = mx.min(x1 - half).max(x0 + half);
                text_centered(&mut self.cur, cx, top - 6.0, 7.0, &label);
            }
            PricePlace::Below => {
                edge_arrow(&mut self.cur, x0, top + ZONEBAR_H / 2.0, -1.0);
                let label = caption("pdf-bar-below");
                text(&mut self.cur, x0, top - 6.0, 7.0, &label);
            }
            PricePlace::Above => {
                edge_arrow(&mut self.cur, x1, top + ZONEBAR_H / 2.0, 1.0);
                let label = caption("pdf-bar-above");
                text_right(&mut self.cur, x1, top - 6.0, 7.0, &label);
            }
            PricePlace::Absent => {}
        }
        self.y = by + 4.0;
    }

    /// The verdict box (E03-REQ-77 to 82, 121), as the screen's verdict bar draws it: a bold
    /// head (the zone, or where the price stands) over its lines, in a box edged with the zone's
    /// hue. [`BoxFill::Full`] fills it with the hue (17 % on white, dark ink on it), and
    /// [`BoxFill::Hatched`] stripes it at 135°: the colour is a second channel only — the lines
    /// say « Provisional » and why. `double` draws a double edge: the signal above the forecast
    /// high, by shape and not by colour.
    pub(crate) fn verdict_box(
        &mut self,
        head: &str,
        lines: &[String],
        fill: BoxFill,
        edge: Ink,
        double: bool,
    ) {
        const PAD: f32 = 7.0;
        let (x0, w) = (MARGIN, self.right() - MARGIN);
        // A hatched box keeps its text clear of the hatched strip.
        let inset = match fill {
            BoxFill::Hatched(_) => HATCH_STRIP + PAD,
            _ => PAD,
        };
        let room = w - inset - PAD;
        let wrapped: Vec<String> = lines
            .iter()
            .flat_map(|l| wrap_to_width(l, room, FONT))
            .collect();
        let h = 2.0 * PAD + HEAD_FONT + 4.0 + wrapped.len() as f32 * LINE_H - (LINE_H - FONT);
        self.ensure(h + 6.0);
        let top = self.y;
        match fill {
            BoxFill::Full(ink) => fill_rect_ink(&mut self.cur, x0, top, w, h, tint(ink, 0.17)),
            // Only a strip on the left: the hatching never lies behind the text (UX review
            // 2026-12-18, item 16).
            BoxFill::Hatched(ink) => hatch(&mut self.cur, x0, top, HATCH_STRIP, h, tint(ink, 0.22)),
            BoxFill::Plain => {}
        }
        let [r, g, b] = edge;
        self.cur.set_stroke_rgb(r, g, b);
        stroke_rect(&mut self.cur, x0, top, w, h, 1.5);
        if double {
            stroke_rect(&mut self.cur, x0 + 2.5, top + 2.5, w - 5.0, h - 5.0, 1.0);
        }
        self.cur.set_stroke_gray(RULE_GRAY);
        let mut y = top + PAD + HEAD_FONT;
        text_bold(
            &mut self.cur,
            x0 + inset,
            y,
            HEAD_FONT,
            &fit_in(head, room, HEAD_FONT, true),
        );
        y += 4.0;
        for line in &wrapped {
            y += LINE_H;
            text(&mut self.cur, x0 + inset, y - (LINE_H - FONT), FONT, line);
        }
        self.y = top + h + 6.0;
    }

    /// Stamp the footer notice on a page's content (FR64 — every page): the application's own
    /// notice, as every screen shows it, and on the right the page's number, the print day and
    /// the revision when the document has them.
    fn footer(content: &mut Content, page_w: f32, page_h: f32, notice: &str, stamp: Option<&str>) {
        text(content, MARGIN, page_h - MARGIN, 8.0, notice);
        if let Some(stamp) = stamp {
            text_right(content, page_w - MARGIN, page_h - MARGIN, 8.0, stamp);
        }
    }

    /// The number of pages closed so far (tests).
    #[cfg(test)]
    fn page_index(&self) -> usize {
        self.pages.len()
    }

    pub(crate) fn finish(mut self) -> Vec<u8> {
        // Close the page in progress.
        let last = std::mem::replace(&mut self.cur, Content::new());
        self.pages.push(last);

        let mut pdf = Pdf::new();
        let catalog = Ref::new(1);
        let tree = Ref::new(2);
        let font = Ref::new(3);
        let bold = Ref::new(4);
        let symbol = Ref::new(5);
        let dingbats = Ref::new(6);
        // Two refs per page (page object + its content stream), after the six fixed refs.
        let page_ids: Vec<Ref> = (0..self.pages.len())
            .map(|i| Ref::new(7 + 2 * i as i32))
            .collect();
        let content_ids: Vec<Ref> = (0..self.pages.len())
            .map(|i| Ref::new(8 + 2 * i as i32))
            .collect();
        let notice = self.say.t("app-notice");

        pdf.catalog(catalog).pages(tree);
        pdf.pages(tree)
            .kids(page_ids.iter().copied())
            .count(self.pages.len() as i32);
        // Helvetica + Helvetica-Bold (standard-14, no embedding) with WinAnsi so French accents render.
        pdf.type1_font(font)
            .base_font(Name(b"Helvetica"))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
        pdf.type1_font(bold)
            .base_font(Name(b"Helvetica-Bold"))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
        // Symbol and ZapfDingbats (standard-14, their own built-in encodings) draw the two signs
        // the screen uses and WinAnsi lacks: « ∞ » and « ✓ » ([`sign_glyph`]).
        pdf.type1_font(symbol).base_font(Name(b"Symbol"));
        pdf.type1_font(dingbats).base_font(Name(b"ZapfDingbats"));

        let (page_w, page_h) = (self.page_w, self.page_h);
        let count = self.pages.len().to_string();
        let say = self.say;
        let stamp = self.stamp.take();
        for (i, mut content) in self.pages.into_iter().enumerate() {
            let line = stamp.as_ref().map(|(printed, revision)| {
                say.with(
                    "pdf-footer",
                    &[
                        ("page", &(i + 1).to_string()),
                        ("pages", &count),
                        ("date", printed),
                        ("revision", revision),
                    ],
                )
            });
            Doc::footer(&mut content, page_w, page_h, &notice, line.as_deref());
            {
                let mut page = pdf.page(page_ids[i]);
                page.parent(tree)
                    .media_box(Rect::new(0.0, 0.0, page_w, page_h))
                    .contents(content_ids[i]);
                let mut resources = page.resources();
                let mut fonts = resources.fonts();
                fonts.pair(Name(b"F0"), font);
                fonts.pair(Name(b"F1"), bold);
                fonts.pair(Name(SYMBOL_FONT), symbol);
                fonts.pair(Name(DINGBATS_FONT), dingbats);
            }
            pdf.stream(content_ids[i], &content.finish());
        }
        pdf.finish()
    }
}

/// The padded room of a [`Doc::header_box`] value in a column `col_w` wide.
pub(crate) fn header_room(col_w: f32) -> f32 {
    col_w - 2.0 * CELL_PAD
}

/// A page's content stream: black text, mid-grey rules; on a non-A4-portrait page, a translate
/// that maps the primitives' PAGE_H y-flip onto the page's own height (see `Doc::page_h`).
fn fresh_content(page_h: f32) -> Content {
    let mut c = Content::new();
    if (page_h - PAGE_H).abs() > 0.5 {
        c.transform([1.0, 0.0, 0.0, 1.0, 0.0, page_h - PAGE_H]);
    }
    c.set_fill_gray(0.0); // black text
    c.set_stroke_gray(0.35); // mid-grey rules (greyscale only)
    c
}

/// Place `s` at top-origin `(x, top_y)` in Helvetica `size`, encoded as WinAnsi so French accents
/// render. PDF's origin is bottom-left, so the y is flipped here.
pub(crate) fn text(content: &mut Content, x: f32, top_y: f32, size: f32, s: &str) {
    text_in(content, b"F0", x, top_y, size, s);
}

/// [`text`] in Helvetica-Bold (the headings, the verdict).
pub(crate) fn text_bold(content: &mut Content, x: f32, top_y: f32, size: f32, s: &str) {
    text_in(content, b"F1", x, top_y, size, s);
}

/// The resource names of the two sign fonts.
const SYMBOL_FONT: &[u8] = b"F2";
const DINGBATS_FONT: &[u8] = b"F3";

/// A sign that WinAnsi lacks, drawn from a standard-14 sign font as the screen shows it: its
/// font, its code in that font and its width (Adobe's AFM, 1/1000 em). « ∞ » is Symbol's
/// `infinity`, « ✓ » ZapfDingbats' `a19`, « ✎ » its `a15` (a figure typed by hand, E03-REQ-140).
fn sign_glyph(c: char) -> Option<(&'static [u8], u8, u16)> {
    match c {
        '∞' => Some((SYMBOL_FONT, 0xA5, 713)),
        '✓' => Some((DINGBATS_FONT, 0x33, 755)),
        '✎' => Some((DINGBATS_FONT, 0x2E, 911)),
        _ => None,
    }
}

/// One text object in `font`. A judged run ([`judged`]) switches the fill to [`JUDGED_INK`] and
/// back to black inside the same object — the markers themselves are never printed — and the
/// fill is black again after it whatever the markers (a run cut by a wrap stays contained). A
/// sign ([`sign_glyph`]) switches to its font for itself only.
fn text_in(content: &mut Content, font: &[u8], x: f32, top_y: f32, size: f32, s: &str) {
    content.begin_text();
    content.set_font(Name(font), size);
    content.set_text_matrix([1.0, 0.0, 0.0, 1.0, x, PAGE_H - top_y]);
    let mut run = String::new();
    let flush = |content: &mut Content, run: &mut String| {
        if !run.is_empty() {
            content.show(Str(&winansi(run)));
            run.clear();
        }
    };
    for c in s.chars() {
        if c == JUDGED_ON || c == JUDGED_OFF {
            flush(content, &mut run);
            if c == JUDGED_ON {
                let [r, g, b] = JUDGED_INK;
                content.set_fill_rgb(r, g, b);
            } else {
                content.set_fill_gray(0.0);
            }
        } else if let Some((sign_font, code, _)) = sign_glyph(c) {
            flush(content, &mut run);
            content.set_font(Name(sign_font), size);
            content.show(Str(&[code]));
            content.set_font(Name(font), size);
        } else {
            run.push(c);
        }
    }
    flush(content, &mut run);
    content.set_fill_gray(0.0);
    content.end_text();
}

/// [`text`] with its RIGHT edge at `x_right` (the real Helvetica widths, [`text_width`]) — the
/// figures of a table line up on their units.
pub(crate) fn text_right(content: &mut Content, x_right: f32, top_y: f32, size: f32, s: &str) {
    text(content, x_right - text_width(s, size), top_y, size, s);
}

/// Helvetica advance widths for ASCII 32..=126, in 1/1000 em (Adobe's standard-14 AFM metrics —
/// the font every PDF reader ships, so the numbers are exact, not an estimate).
const HELVETICA_ASCII: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278,
    278, // ' '…'/'
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // '0'…'9'
    278, 278, 584, 584, 584, 556, 1015, // ':'…'@'
    667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, // 'A'…'M'
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, // 'N'…'Z'
    278, 278, 278, 469, 556, 333, // '['…'`'
    556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, // 'a'…'m'
    556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, // 'n'…'z'
    334, 260, 334, 584, // '{'…'~'
];

/// G1 F — Helvetica advance widths for the WinAnsi upper half 0x80..=0xFF, by code (the same AFM:
/// œ 944, Œ Æ ‰ ™ … 1000, ß ø 611, æ 889, © ® 737, • 350 …). The five codes WinAnsi leaves
/// undefined (0x81 0x8D 0x8F 0x90 0x9D) are never emitted by [`winansi_byte`]; they carry '?'s 556.
#[rustfmt::skip]
const HELVETICA_HIGH: [u16; 128] = [
    // 0x80 € ? ‚ ƒ „ … † ‡ ˆ ‰ Š ‹ Œ ? Ž ?
    556, 556, 222, 556, 333, 1000, 556, 556, 333, 1000, 667, 333, 1000, 556, 611, 556,
    // 0x90 ? ‘ ’ “ ” • – — ˜ ™ š › œ ? ž Ÿ
    556, 222, 222, 333, 333, 350, 556, 1000, 333, 1000, 500, 333, 944, 556, 500, 667,
    // 0xA0 nbsp ¡ ¢ £ ¤ ¥ ¦ § ¨ © ª « ¬ shy ® ¯
    278, 333, 556, 556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 333,
    // 0xB0 ° ± ² ³ ´ µ ¶ · ¸ ¹ º » ¼ ½ ¾ ¿
    400, 584, 333, 333, 333, 556, 537, 278, 333, 333, 365, 556, 834, 834, 834, 611,
    // 0xC0 À Á Â Ã Ä Å Æ Ç È É Ê Ë Ì Í Î Ï
    667, 667, 667, 667, 667, 667, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278,
    // 0xD0 Ð Ñ Ò Ó Ô Õ Ö × Ø Ù Ú Û Ü Ý Þ ß
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611,
    // 0xE0 à á â ã ä å æ ç è é ê ë ì í î ï
    556, 556, 556, 556, 556, 556, 889, 500, 556, 556, 556, 556, 278, 278, 278, 278,
    // 0xF0 ð ñ ò ó ô õ ö ÷ ø ù ú û ü ý þ ÿ
    556, 556, 556, 556, 556, 556, 556, 584, 611, 556, 556, 556, 556, 500, 556, 500,
];

/// One glyph's Helvetica width (1/1000 em), read off the byte [`winansi_byte`] writes for it — so
/// the measure is always the width of what is printed (anything unencodable prints as '?').
fn glyph_width(c: char) -> u16 {
    if c == JUDGED_ON || c == JUDGED_OFF {
        return 0; // the judged-colour markers take no room: they are never printed
    }
    if let Some((_, _, width)) = sign_glyph(c) {
        return width;
    }
    match winansi_byte(c) {
        b @ 0x20..=0x7E => HELVETICA_ASCII[usize::from(b) - 32],
        b @ 0x80..=0xFF => HELVETICA_HIGH[usize::from(b) - 0x80],
        _ => 0, // the C0 controls (and DEL) have no glyph
    }
}

/// Helvetica-Bold advance widths for ASCII 32..=126, in 1/1000 em (Adobe's standard-14 AFM) —
/// a bold figure right-aligned by its REAL width ends on its column's padded edge.
#[rustfmt::skip]
const HELVETICA_BOLD_ASCII: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, // ' '…'/'
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // '0'…'9'
    333, 333, 584, 584, 584, 611, 975, // ':'…'@'
    722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, // 'A'…'M'
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, // 'N'…'Z'
    333, 278, 333, 584, 556, 333, // '['…'`'
    556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, // 'a'…'m'
    611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, // 'n'…'z'
    389, 280, 389, 584, // '{'…'~'
];

/// One glyph's Helvetica-Bold width: the ASCII table, the French accented letters by their base
/// letter (the AFM gives them the base's width), the rest as in the regular face.
fn glyph_width_bold(c: char) -> u16 {
    if let b @ 0x20..=0x7E = c as u32 {
        return HELVETICA_BOLD_ASCII[b as usize - 32];
    }
    let base = match c {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'À' | 'Â' => 'A',
        'É' | 'È' | 'Ê' => 'E',
        'Ç' => 'C',
        _ => return glyph_width(c),
    };
    HELVETICA_BOLD_ASCII[base as usize - 32]
}

/// The rendered width of `s` in Helvetica-Bold at `size` points.
pub(crate) fn text_width_bold(s: &str, size: f32) -> f32 {
    s.chars()
        .map(|c| f32::from(glyph_width_bold(c)))
        .sum::<f32>()
        * size
        / 1000.0
}

/// The rendered width of `s` in Helvetica at `size` points.
pub(crate) fn text_width(s: &str, size: f32) -> f32 {
    s.chars().map(|c| f32::from(glyph_width(c))).sum::<f32>() * size / 1000.0
}

/// `s` cut to fit `width` points at `size`, ending with « … » when cut (never spilling over). When
/// not even the ellipsis fits (a zero or negative width), the result is empty — never wider than
/// asked.
pub(crate) fn fit(s: &str, width: f32, size: f32) -> String {
    fit_in(s, width, size, false)
}

/// The width of `s` in the regular or the bold face (G3 review: a bold cell is laid out by the
/// metrics it is drawn with).
fn measure(s: &str, size: f32, bold: bool) -> f32 {
    if bold {
        text_width_bold(s, size)
    } else {
        text_width(s, size)
    }
}

/// [`fit`] in the regular or the bold face.
fn fit_in(s: &str, width: f32, size: f32, bold: bool) -> String {
    if measure(s, size, bold) <= width {
        return s.to_string();
    }
    let room = width - measure("…", size, bold);
    if room < 0.0 {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0.0;
    for c in s.chars() {
        let w = if bold {
            f32::from(glyph_width_bold(c))
        } else {
            f32::from(glyph_width(c))
        } * size
            / 1000.0;
        if used + w > room {
            break;
        }
        used += w;
        out.push(c);
    }
    format!("{}…", out.trim_end())
}

/// `s` broken at spaces into lines no wider than `width` points at `size`; a single word wider
/// than the line is cut with « … » ([`fit`]). An empty `s` is one empty line. A run of spaces
/// inside a line is kept (the « A   ·   B » separators); at a break it is dropped, so no line
/// starts or ends with the spaces it was broken at. A width ≤ 0 holds nothing: one empty line.
pub(crate) fn wrap_to_width(s: &str, width: f32, size: f32) -> Vec<String> {
    wrap(s, width, size, false, false)
}

/// Whether a word carries a figure (a digit) — such a word is never cut with « … » in a grid cell.
fn carries_figure(word: &str) -> bool {
    word.chars().any(|c| c.is_ascii_digit())
}

/// The shared line breaker of [`wrap_to_width`] and [`cell_layout`]. With `keep_figures` (a grid
/// cell), a line is never cut down to nothing and a line carrying a figure or the absence mark
/// « — » is never passed through [`fit`]: a figure wider than the line goes whole on its own line
/// (never split into pieces that would read as two numbers), and an absence is never erased.
fn wrap(s: &str, width: f32, size: f32, keep_figures: bool, bold: bool) -> Vec<String> {
    if !keep_figures && (width.is_nan() || width <= 0.0) {
        return vec![String::new()];
    }
    let push = |lines: &mut Vec<String>, line: &str| {
        let kept = if keep_figures && (carries_figure(line) || line == EM_DASH) {
            line.to_string()
        } else {
            match fit_in(line, width, size, bold) {
                // A grid cell never shows nothing where its text was.
                cut if keep_figures && cut.is_empty() => line.to_string(),
                cut => cut,
            }
        };
        lines.push(kept);
    };
    // (spaces before, word): a run of spaces is remembered with the word it precedes.
    let mut tokens: Vec<(usize, &str)> = Vec::new();
    let mut spaces = 0;
    for (i, word) in s.split(' ').enumerate() {
        if i > 0 {
            spaces += 1;
        }
        if !word.is_empty() {
            tokens.push((spaces, word));
            spaces = 0;
        }
    }
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for (gap, word) in tokens {
        if line.is_empty() {
            line = word.to_string();
            continue;
        }
        let candidate = format!("{line}{}{word}", " ".repeat(gap.max(1)));
        if measure(&candidate, size, bold) <= width {
            line = candidate;
        } else {
            push(&mut lines, &line);
            line = word.to_string();
        }
    }
    push(&mut lines, &line);
    lines
}

/// The smallest type a grid figure is shrunk to (points). Below it the figure is printed whole at
/// this size, even across its column's rule — never split, never unreadable.
const MIN_FIGURE_FONT: f32 = 6.0;

/// One grid cell's lines and point size, for a column `col_w` wide, at the grid's `size`.
///
/// A text that fits between the rules at the grid's size stays whole on one line, even if it eats
/// into the padding (a narrow year column's « 2016 »); a longer one wraps at the padded width.
///
/// G1 F — a figure is shown whole, never cut to « 1… » (§2 over ten years, the annexe sales of a
/// JPY / KRW issuer): the widest word carrying a digit, when wider than the padded width, shrinks
/// the cell's type until it fits THAT width — so a shrunk figure ends on the column's normal right
/// edge and the column still reads on its units, the way a hand-filled form writes a long number
/// smaller. The type stops at [`MIN_FIGURE_FONT`]; a figure still too wide there is printed whole,
/// on its own line, across the rule if it must — never split into pieces. Only a word without a
/// digit (a label) may still end in « … »; a cell's text, and the absence mark « — », is never
/// reduced to nothing. A column whose padding leaves no room falls back on the room between the
/// rules; one with no room at all prints its text as is.
fn cell_layout(s: &str, col_w: f32, size: f32, bold: bool) -> (Vec<String>, f32) {
    let rule_w = col_w - 2.0 * GRID_INSET;
    if measure(s, size, bold) <= rule_w {
        return (vec![s.to_string()], size);
    }
    let pad_w = col_w - 2.0 * CELL_PAD;
    let room = if pad_w > 0.0 { pad_w } else { rule_w };
    if room.is_nan() || room <= 0.0 {
        return (vec![s.to_string()], size);
    }
    // A cell with a figure and no letter (« 1234,5 % », « 2,1 : 1 ») is ONE figure: it shrinks
    // whole, the unit kept on the number's line.
    let whole_figure = carries_figure(s) && !s.chars().any(char::is_alphabetic);
    let widest_figure = if whole_figure {
        measure(s, size, bold)
    } else {
        s.split(' ')
            .filter(|w| carries_figure(w))
            .map(|w| measure(w, size, bold))
            .fold(0.0_f32, f32::max)
    };
    let size = if widest_figure > room {
        // A hair under the exact ratio, so float rounding cannot tip it back over the room.
        (size * room / widest_figure * 0.999)
            .max(MIN_FIGURE_FONT)
            .min(size)
    } else {
        size
    };
    if whole_figure {
        return (vec![s.to_string()], size);
    }
    (wrap(s, room, size, true, bold), size)
}

/// The x of a grid cell's text line `w` wide in the column `left..right`: a figure (`numeric`)
/// ends at the padded right edge, a label starts at the padded left edge; either is shifted back
/// inside the rules when it is wider than its padded room. A figure wider than the rules (printed
/// whole at the smallest type) keeps its right edge and crosses the LEFT rule, so the column
/// still reads on its units.
fn cell_x(numeric: bool, left: f32, right: f32, w: f32) -> f32 {
    if numeric {
        let x = right - CELL_PAD - w;
        if w <= right - left - 2.0 * GRID_INSET {
            x.max(left + GRID_INSET)
        } else {
            x
        }
    } else {
        (left + CELL_PAD)
            .min(right - GRID_INSET - w)
            .max(left + GRID_INSET)
    }
}

/// A horizontal rule at top-origin `top_y`, in mid-grey.
pub(crate) fn hline(content: &mut Content, x1: f32, x2: f32, top_y: f32, width: f32) {
    let y = PAGE_H - top_y;
    content.set_line_width(width);
    content.move_to(x1, y);
    content.line_to(x2, y);
    content.stroke();
}

/// A vertical rule between top-origin `top_y1` and `top_y2` (issue #104 — grid column separators).
pub(crate) fn vline(content: &mut Content, x: f32, top_y1: f32, top_y2: f32, width: f32) {
    content.set_line_width(width);
    content.move_to(x, PAGE_H - top_y1);
    content.line_to(x, PAGE_H - top_y2);
    content.stroke();
}

// ── vector-graphics primitives for the embedded charts (issue #105), all in top-origin coords ──

/// A polyline through top-origin `pts` in `ink`, weight `width`; `dash` (on, off) lengths make
/// it dashed (empty = solid). Fewer than two points draws nothing (a lone point has no line). The
/// stroke grey is restored to [`RULE_GRAY`] after, so later rules keep the default weight/tone.
fn polyline(content: &mut Content, pts: &[(f32, f32)], width: f32, ink: Ink, dash: &[f32]) {
    if pts.len() < 2 {
        return;
    }
    let [r, g, b] = ink;
    if r == g && g == b {
        content.set_stroke_gray(g);
    } else {
        content.set_stroke_rgb(r, g, b);
    }
    content.set_line_width(width);
    if !dash.is_empty() {
        content.set_dash_pattern(dash.iter().copied(), 0.0);
    }
    for (i, (x, top_y)) in pts.iter().enumerate() {
        let y = PAGE_H - top_y;
        if i == 0 {
            content.move_to(*x, y);
        } else {
            content.line_to(*x, y);
        }
    }
    content.stroke();
    if !dash.is_empty() {
        content.set_dash_pattern(std::iter::empty(), 0.0);
    }
    content.set_stroke_gray(RULE_GRAY);
}

/// G1 final (L9) — the §4 marker of a price outside the zoning: a black arrow leaving the bar
/// through its `edge_x` at top-origin `y`, pointing outward (`dir` −1 = left, +1 = right), drawn
/// in the margin so it never reads as a position ON the bar.
fn edge_arrow(content: &mut Content, edge_x: f32, y: f32, dir: f32) {
    let tip = edge_x + dir * 14.0;
    polyline(
        content,
        &[(edge_x + dir * 2.0, y), (tip, y)],
        1.3,
        gray(0.0),
        &[],
    );
    polyline(
        content,
        &[
            (tip - dir * 4.0, y - 3.5),
            (tip, y),
            (tip - dir * 4.0, y + 3.5),
        ],
        1.3,
        gray(0.0),
        &[],
    );
}

/// A stroked rectangle outline at top-origin `(x, top_y)`, size `w × h`.
pub(crate) fn stroke_rect(content: &mut Content, x: f32, top_y: f32, w: f32, h: f32, width: f32) {
    content.set_line_width(width);
    content.rect(x, PAGE_H - top_y - h, w, h);
    content.stroke();
}

/// A grey-filled rectangle at top-origin `(x, top_y)`, size `w × h`. Restores the fill to black
/// (text) after — the greyscale zone fills are the only non-black fill in the document.
pub(crate) fn fill_rect(content: &mut Content, x: f32, top_y: f32, w: f32, h: f32, gray: f32) {
    content.set_fill_gray(gray);
    content.rect(x, PAGE_H - top_y - h, w, h);
    content.fill_nonzero();
    content.set_fill_gray(0.0);
}

/// [`fill_rect`] in any [`Ink`] (a chart's lone point takes its series' hue).
fn fill_rect_ink(content: &mut Content, x: f32, top_y: f32, w: f32, h: f32, ink: Ink) {
    let [r, g, b] = ink;
    content.set_fill_rgb(r, g, b);
    content.rect(x, PAGE_H - top_y - h, w, h);
    content.fill_nonzero();
    content.set_fill_gray(0.0);
}

/// The width of the hatched strip on the left of a provisional verdict box (points).
const HATCH_STRIP: f32 = 18.0;

/// How the verdict box is filled: the zone's hue in full, or hatched.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum BoxFill {
    Full(Ink),
    Hatched(Ink),
    /// White: a full verdict outside any zone (the screen's bar is coloured only for a zone).
    Plain,
}

/// `ink` mixed with white: `share` of the hue (the screen's `color-mix`).
pub(crate) fn tint(ink: Ink, share: f32) -> Ink {
    ink.map(|c| c * share + (1.0 - share))
}

/// A rectangle striped at 135° with `ink` (4 points of hue, 6 of white), clipped to it — the
/// screen's hatching of a provisional verdict.
fn hatch(content: &mut Content, x: f32, top_y: f32, w: f32, h: f32, ink: Ink) {
    content.save_state();
    content.rect(x, PAGE_H - top_y - h, w, h);
    content.clip_nonzero();
    content.end_path();
    let [r, g, b] = ink;
    content.set_stroke_rgb(r, g, b);
    content.set_line_width(4.0);
    let bottom = PAGE_H - top_y - h;
    let mut start = x - h;
    while start < x + w {
        content.move_to(start, bottom);
        content.line_to(start + h, bottom + h);
        start += 10.0;
    }
    content.stroke();
    content.restore_state();
}

pub(crate) fn text_centered(content: &mut Content, cx: f32, top_y: f32, size: f32, s: &str) {
    text(content, cx - text_width(s, size) / 2.0, top_y, size, s);
}

/// Story 3.11 (E03-REQ-145) — the 1-2-5 tick at or below a positive `v`.
fn tick_at_or_below(v: f64) -> f64 {
    let base = 10f64.powf(v.log10().floor());
    [5.0, 2.0, 1.0]
        .into_iter()
        .map(|m| m * base)
        .find(|t| *t <= v * (1.0 + 1e-9))
        .unwrap_or(base)
}

/// The 1-2-5 tick at or above a positive `v`.
fn tick_at_or_above(v: f64) -> f64 {
    let base = 10f64.powf(v.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * base)
        .find(|t| *t >= v * (1.0 - 1e-9))
        .unwrap_or(10.0 * base)
}

/// Story 3.11 (E03-REQ-145) — the log10 bounds of a scale fitted to the values it draws: from the
/// 1-2-5 tick at or below the lowest to the one at or above the highest. `None` without a finite
/// positive value.
fn fitted_log_bounds(values: &[f64]) -> Option<(f64, f64)> {
    let positive = || values.iter().copied().filter(|v| v.is_finite() && *v > 0.0);
    let min = positive().reduce(f64::min)?;
    let max = positive().reduce(f64::max)?;
    let lo = tick_at_or_below(min);
    let mut hi = tick_at_or_above(max);
    if hi <= lo {
        hi = tick_at_or_above(lo * 1.01);
    }
    Some((lo.log10(), hi.log10()))
}

/// Story 3.11 (E03-REQ-148) — two scales that give a decade the same height: the shorter one is
/// widened about its middle to the span of the longer, so that equal slopes are equal growth on
/// either axis.
fn same_decades(a: (f64, f64), b: (f64, f64)) -> ((f64, f64), (f64, f64)) {
    let span = (a.1 - a.0).max(b.1 - b.0);
    let widen = |(lo, hi): (f64, f64)| {
        let mid = (lo + hi) / 2.0;
        (mid - span / 2.0, mid + span / 2.0)
    };
    (widen(a), widen(b))
}

/// The 1, 2 and 5 of each decade inside `[10^lmin, 10^lmax]`, as on the NAIC form.
fn ticks_125(lmin: f64, lmax: f64) -> Vec<f64> {
    let (min, max) = (10f64.powf(lmin), 10f64.powf(lmax));
    let mut out = Vec::new();
    for k in (lmin.floor() as i32)..=(lmax.ceil() as i32) {
        for m in [1.0, 2.0, 5.0] {
            let v = m * 10f64.powi(k);
            if v >= min * (1.0 - 1e-9) && v <= max * (1.0 + 1e-9) {
                out.push(v);
            }
        }
    }
    out
}

/// Story 3.11 (E03-REQ-146) — which tick labels are kept: from the bottom up, each one at least
/// `gap` above the last one kept (`(value, baseline)`, top-origin). The indexes kept.
fn spaced_labels(ticks: &[(f64, f32)], gap: f32) -> Vec<usize> {
    let mut order: Vec<usize> = (0..ticks.len()).collect();
    order.sort_by(|a, b| ticks[*b].1.total_cmp(&ticks[*a].1));
    let mut kept: Vec<usize> = Vec::new();
    let mut last: Option<f32> = None;
    for i in order {
        let y = ticks[i].1;
        if last.is_none_or(|l| l - y >= gap) {
            kept.push(i);
            last = Some(y);
        }
    }
    kept
}

/// An axis label: the tick spelled in the reader's number format, with the decimals of a tick
/// below 1 (G1 I review: « 0,1 », never « 0 »). Sales are in millions, so no tick needs « k »,
/// « M » or « bn » (story 3.11).
fn axis_label(v: f64, nf: NumberStyle) -> String {
    let places = if v < 1.0 {
        (-v.log10().floor()) as usize
    } else {
        0
    };
    Decimal::from_str_exact(&format!("{v:.places$}"))
        .map(|d| nf.spell(d))
        .unwrap_or_else(|_| format!("{v}"))
}

/// G1 F — the x of `year` on the §1 plot: the domain starts at `origin` (the first year less
/// [`YEAR_PAD`]) and spans `span` years across `plot_w` from `x0`. By year, never by index, so a
/// gap year keeps its place.
fn year_x(year: f64, origin: f64, span: f64, x0: f32, plot_w: f32) -> f32 {
    x0 + (((year - origin) / span.max(1.0)) * f64::from(plot_w)) as f32
}

/// G1 final (L5) — the §1 x axis's `(origin, span)` in years: the first year … the last year +
/// the forecast horizon, with [`YEAR_PAD`] of room at each end, so the first year's price bar is
/// never drawn on the frame's edge.
fn year_domain(first_year: i32, last_year: i32) -> (f64, f64) {
    let horizon = FORECAST_HORIZON_YEARS as i32;
    (
        f64::from(first_year) - YEAR_PAD,
        f64::from(last_year - first_year + horizon) + 2.0 * YEAR_PAD,
    )
}

/// G1 final (M2 / L5) — a series' drawable runs: consecutive years (by YEAR, `year + 1`) whose
/// value is plottable on a log scale (finite, positive). A missing year, an absent value or a value
/// the log scale cannot hold (zero, negative) BREAKS the line — never bridged, which would draw a
/// path through a year the data does not describe. A run of one point is kept (drawn as a dot).
fn plot_runs(points: &[(i32, Option<f64>)]) -> Vec<Vec<(i32, f64)>> {
    let mut sorted: Vec<(i32, Option<f64>)> = points.to_vec();
    sorted.sort_by_key(|p| p.0);
    let mut runs: Vec<Vec<(i32, f64)>> = Vec::new();
    let mut run: Vec<(i32, f64)> = Vec::new();
    for (year, value) in sorted {
        let plottable = value.filter(|v| v.is_finite() && *v > 0.0);
        let follows = run.last().is_some_and(|p| p.0 + 1 == year);
        match plottable {
            Some(v) if follows || run.is_empty() => run.push((year, v)),
            Some(v) => {
                runs.push(std::mem::take(&mut run));
                run.push((year, v));
            }
            None if !run.is_empty() => runs.push(std::mem::take(&mut run)),
            None => {}
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

/// Story 3.11 — the room that the per-share labels of separate axes take right of the frame: the
/// widest label of the scale's ticks (every one, labelled or not), with its gaps.
fn right_axis_room(bounds: Option<(f64, f64)>, nf: NumberStyle) -> f32 {
    bounds.map_or(0.0, |(lo, hi)| {
        let widest = ticks_125(lo, hi)
            .into_iter()
            .map(|v| text_width(&axis_label(v, nf), AXIS_TICK_SIZE))
            .fold(0.0f32, f32::max);
        2.0 + widest + 3.0
    })
}

/// G1 F — where a growth guide ends: `rate_pct` compounded from `(anchor_year, anchor_eps)` over
/// exactly the forecast horizon, so the drawn slope is the labelled rate.
fn guide_end(anchor_year: i32, anchor_eps: f64, rate_pct: u32) -> (i32, f64) {
    let horizon = FORECAST_HORIZON_YEARS as i32;
    (
        anchor_year + horizon,
        anchor_eps * (1.0 + f64::from(rate_pct) / 100.0).powi(horizon),
    )
}

/// Where the §1 chart's dotted projection runs: from its start, drawn in the start's OWN year,
/// to the estimates, which sit a horizon after the latest usable year (`base_year`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct ProjectionPath {
    start_year: i32,
    start_value: f64,
    base_year: i32,
    /// The start is the trend line's value (said so by the scale note).
    on_line: bool,
}

/// E01-REQ-26 (ssg-1.7.0) — a derived estimate starts where the engine starts it, as the screen
/// chart draws it (`services::form::projected`): at the start's own value and year — the trailing
/// twelve months or the latest fiscal year (an earlier year than `base_year` when the member left
/// the later ones out of the lines), or the trend line in its latest kept year or the value a
/// validation recorded (E01-REQ-27). Without a start, the line in the latest usable year. An
/// entered estimate starts from that year's positive EPS, else nothing is drawn.
fn projection_path(
    base_year: Option<i32>,
    line: Option<&steadyinvest_core::ssg::TrendLine>,
    start: &Result<steadyinvest_core::ssg::StartPoint, steadyinvest_core::ssg::NoStart>,
    eps: &[(i32, f64)],
) -> Option<ProjectionPath> {
    let b = base_year?;
    let (start_year, start_value, on_line) = match (line, start.as_ref()) {
        (Some(_), Ok(start)) => (
            start.year,
            start.value.to_f64()?,
            start.basis == ProjectionStart::TrendLine,
        ),
        (Some(line), Err(_)) => (b, line.value_in(b)?.to_f64()?, true),
        (None, _) => {
            let (year, value) = eps.iter().find(|p| p.0 == b).copied()?;
            (year, value, false)
        }
    };
    Some(ProjectionPath {
        start_year,
        start_value,
        base_year: b,
        on_line,
    })
}

/// G1 F review — the §1 scale note, stating where the guides and the projection really start:
/// the guides from the last positive EPS (`anchor_year`, possibly years before the latest year),
/// the projection from its start's year (`base_year`, the latest usable year when none is drawn) —
/// on the trend line when a derived high estimate (`on_line`) starts on it (`projection_drawn`
/// `Some(true)`), which the note then always says; else named when it differs from the guides'
/// start, or said not drawn when the latest usable year's EPS is not positive
/// (`projection_drawn` `None`) or there is no usable year. A proposed estimate is marked. Nothing about the projection when there is no estimate.
fn chart_scale_note(
    say: Say<'_>,
    anchor_year: Option<i32>,
    base_year: Option<i32>,
    projection_drawn: Option<bool>,
    has_estimate: bool,
    on_line: Option<EstimateSource>,
    separate_axes: bool,
) -> String {
    let mut parts = vec![say.t(if separate_axes {
        "pdf-chart-scale-separate"
    } else {
        "pdf-chart-scale"
    })];
    parts.push(match anchor_year {
        Some(a) => say.with(
            "pdf-chart-guides",
            &[
                ("year", &a.to_string()),
                ("years", &FORECAST_HORIZON_YEARS.to_string()),
            ],
        ),
        None => say.t("pdf-chart-no-guides"),
    });
    if has_estimate {
        match (base_year, projection_drawn) {
            (Some(b), Some(starts_on_line)) => {
                if on_line.is_some() && starts_on_line {
                    parts.push(say.with("pdf-chart-on-line", &[("year", &b.to_string())]));
                } else if Some(b) != anchor_year {
                    parts.push(say.with("pdf-chart-from", &[("year", &b.to_string())]));
                }
                if on_line == Some(EstimateSource::Proposed) {
                    parts.push(say.t("pdf-chart-proposed"));
                }
            }
            (Some(b), None) => {
                parts.push(say.with("pdf-chart-not-drawn", &[("year", &b.to_string())]));
            }
            (None, _) => parts.push(say.t("pdf-chart-no-base")),
        }
    }
    parts.join(" ")
}

/// Owner decision (Guy, 2026-09-26) — the §1 x axis's years: every year from the first
/// historical one to the last one + the forecast horizon (the plot runs over the forecast years,
/// so the axis does too).
fn axis_years(first_year: i32, last_year: i32) -> std::ops::RangeInclusive<i32> {
    first_year..=last_year + FORECAST_HORIZON_YEARS as i32
}

/// Every how many years a year label is printed: 1 while a label (« 2031 » at `size`, plus a
/// little air) fits in one year's width `step`, else the smallest stride that fits.
fn label_stride(step: f32, size: f32) -> usize {
    let need = text_width("0000", size) + 3.0;
    if step <= 0.0 {
        return 1;
    }
    (need / step).ceil().max(1.0) as usize
}

/// Owner decision (Guy, 2026-09-26) — the semi-log paper's minor lines inside `[10^lmin,
/// 10^lmax]`: `m × 10^k` for m = 3, 4, 6, 7, 8, 9 (1, 2 and 5 are the labelled [`ticks_125`]).
fn minor_ticks(lmin: f64, lmax: f64) -> Vec<f64> {
    let (min, max) = (10f64.powf(lmin), 10f64.powf(lmax));
    let mut out = Vec::new();
    for k in (lmin.floor() as i32)..=(lmax.ceil() as i32) {
        for m in [3.0, 4.0, 6.0, 7.0, 8.0, 9.0] {
            let v = m * 10f64.powi(k);
            if v >= min && v <= max {
                out.push(v);
            }
        }
    }
    out
}

/// The guide labels' baselines, from `(rate, wanted baseline)` (top-origin): each as near its
/// guide's end height as the others allow — labels closer than `gap` form a cluster spread
/// evenly AROUND the cluster's mean wanted height (up and down, G3 review), merged with a
/// neighbour it then touches — the whole kept within `[lo, hi]` (never above the frame, never
/// under it). In order: the steeper guide's label stays above.
fn guide_label_rows(wanted: &[(u32, f32)], gap: f32, lo: f32, hi: f32) -> Vec<(u32, f32)> {
    let mut rows: Vec<(u32, f32)> = wanted.to_vec();
    rows.sort_by(|a, b| a.1.total_cmp(&b.1)); // top of the page first
    // Clusters of consecutive labels: (first index, count, top baseline).
    let mut clusters: Vec<(usize, usize, f32)> = Vec::new();
    for (i, (_, y)) in rows.iter().enumerate() {
        clusters.push((i, 1, *y));
        // Merge while the last cluster overlaps the one before it.
        while clusters.len() > 1 {
            let (s2, n2, _) = clusters[clusters.len() - 1];
            let (s1, n1, t1) = clusters[clusters.len() - 2];
            let t2 = cluster_top(&rows[s2..s2 + n2], gap);
            if t1 + gap * n1 as f32 <= t2 {
                let last = clusters.len() - 1;
                clusters[last].2 = t2;
                break;
            }
            clusters.pop();
            clusters.pop();
            let n = n1 + n2;
            clusters.push((s1, n, cluster_top(&rows[s1..s1 + n], gap)));
        }
        if clusters.len() == 1 {
            let (s, n, _) = clusters[0];
            clusters[0].2 = cluster_top(&rows[s..s + n], gap);
        }
    }
    let mut out: Vec<(u32, f32)> = Vec::new();
    for (s, n, t) in clusters {
        for k in 0..n {
            out.push((rows[s + k].0, t + gap * k as f32));
        }
    }
    // Within the frame: push down from the top edge, then up from the bottom edge.
    for i in 0..out.len() {
        let floor = if i == 0 { lo } else { out[i - 1].1 + gap };
        if out[i].1 < floor {
            out[i].1 = floor;
        }
    }
    for i in (0..out.len()).rev() {
        let ceil = if i + 1 == out.len() {
            hi
        } else {
            out[i + 1].1 - gap
        };
        if out[i].1 > ceil {
            out[i].1 = ceil;
        }
    }
    out
}

/// The top baseline of a cluster of labels spread `gap` apart around their mean wanted height.
fn cluster_top(rows: &[(u32, f32)], gap: f32) -> f32 {
    let mean = rows.iter().map(|r| r.1).sum::<f32>() / rows.len() as f32;
    mean - gap * (rows.len() - 1) as f32 / 2.0
}

/// A text a member typed (a note, the rationale, a name), ready to be shown and nothing more
/// (INV-8, E03-REQ-122): a control character becomes a space, a private-use character — the
/// renderer's own colour markers among them — a « ? ». The caller splits it into lines first;
/// `pdf-writer` escapes the rest as a PDF string. A sign it holds (« ∞ », « ✓ ») is drawn as the
/// sign it is.
pub(crate) fn plain(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            c if c.is_control() => ' ',
            '\u{E000}'..='\u{F8FF}' => '?',
            c => c,
        })
        .collect()
}

/// Encode a UTF-8 string as WinAnsi (Latin-1 for 0xA0–0xFF, plus WinAnsi's own 0x80–0x9F range).
/// Characters outside the encoding fall back to '?', never panic.
fn winansi(s: &str) -> Vec<u8> {
    s.chars()
        .filter(|c| *c != JUDGED_ON && *c != JUDGED_OFF)
        .map(winansi_byte)
        .collect()
}

/// One character's WinAnsi byte. G1 F: the 0x80–0x9F range is WinAnsi's own (œ Œ “ ” ‘ ’ • ‰ ™
/// Š š Ž ž Ÿ … — Latin-1 has C1 controls there), so each is mapped by name rather than printed as
/// '?'; the Latin-1 letters (Æ æ Ø ø ß © ® …) are identity-mapped. [`glyph_width`] measures the
/// byte written here, so what is measured is what is printed.
fn winansi_byte(c: char) -> u8 {
    match c as u32 {
        n if n <= 0x7F => n as u8, // ASCII
        0x20AC => 0x80,            // € euro
        0x201A => 0x82,            // ‚ single low-9 quote
        0x0192 => 0x83,            // ƒ florin
        0x201E => 0x84,            // „ double low-9 quote
        0x2026 => 0x85,            // … horizontal ellipsis (issue #74 truncation)
        0x2020 => 0x86,            // † dagger
        0x2021 => 0x87,            // ‡ double dagger
        0x02C6 => 0x88,            // ˆ modifier circumflex
        0x2030 => 0x89,            // ‰ per mille
        0x0160 => 0x8A,            // Š
        0x2039 => 0x8B,            // ‹ single left guillemet
        0x0152 => 0x8C,            // Œ
        0x017D => 0x8E,            // Ž
        0x2018 => 0x91,            // ‘ left single quote
        0x2019 => 0x92,            // ’ right single quote
        0x201C => 0x93,            // “ left double quote
        0x201D => 0x94,            // ” right double quote
        0x2022 => 0x95,            // • bullet
        0x2013 => 0x96,            // – en dash
        0x2014 => 0x97,            // — em dash
        0x02DC => 0x98,            // ˜ small tilde
        0x2122 => 0x99,            // ™ trade mark
        0x0161 => 0x9A,            // š
        0x203A => 0x9B,            // › single right guillemet
        0x0153 => 0x9C,            // œ
        0x017E => 0x9E,            // ž
        0x0178 => 0x9F,            // Ÿ
        0x2212 => 0x2D,            // − minus sign → hyphen-minus (formulas)
        0x202F => 0xA0,            // narrow no-break space → no-break space (pasted figures)
        // Latin-1 high range == WinAnsi (é è à ç ° Æ ø ß © ® …). The C1 controls 0x80–0x9F are
        // NOT identity-mapped in WinAnsi, so they fall through to '?' rather than mis-render.
        n if (0xA0..=0xFF).contains(&n) => n as u8,
        _ => b'?',
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::words::testing::english;

    /// A text of the English catalogue.
    fn en(id: &str) -> String {
        english().t(id)
    }

    /// A text of the English catalogue with its values.
    fn en_with(id: &str, values: &[(&str, &str)]) -> String {
        english().with(id, values)
    }
    use crate::form::tests::price_fact;
    use steadyinvest_contract::{
        Cell, Coverage, ForecastLowOption, Freshness, Judgment, MarketFacts, Money, Provenance,
        Review, Source, Study, Timestamp, YearData,
    };
    use uuid::Uuid;

    pub(crate) fn money_of(s: &str) -> Money {
        Money::from(rust_decimal::Decimal::from_str_exact(s).unwrap())
    }

    pub(crate) fn cell(value: &str) -> Cell {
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

    fn year(y: i32, eps: &str) -> YearData {
        YearData {
            year: y,
            sales: cell("1000"),
            eps: cell(eps),
            high_price: cell("100"),
            low_price: cell("50"),
            dividend_per_share: Some(cell("2")),
            pre_tax_profit: Some(cell("200")),
            book_value_per_share: Some(cell("40")),
        }
    }

    pub(crate) fn demo_study() -> Study {
        let judgment = Judgment {
            ai_placed: Default::default(),
            excluded_years: Vec::new(),
            estimated_high_eps: Some(money_of("9")),
            estimated_low_eps: Some(money_of("4")),
            projected_sales_growth_pct: None,
            projected_eps_growth_pct: None,
            judged_avg_high_pe: Some(money_of("18")),
            judged_avg_low_pe: Some(money_of("10")),
            forecast_low_option: ForecastLowOption::AvgLowPeTimesEps,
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
        s.years = (2021..=2025).map(|y| year(y, "5")).collect();
        s
    }

    /// The demo's facts: a price of 80 CHF typed on the study's creation day, no trailing EPS.
    pub(crate) fn demo_facts() -> MarketFacts {
        facts_at("80")
    }

    pub(crate) fn facts_at(price: &str) -> MarketFacts {
        MarketFacts {
            price: Some(price_fact(price, "CHF")),
            trailing_eps: None,
        }
    }

    /// The study PDF of a draft study in English, without concerns.
    pub(crate) fn render(study: &Study, facts: &MarketFacts, numbers: NumberStyle) -> Vec<u8> {
        let input = crate::study::StudyPdf {
            waiting_split: false,
            under_review: false,
            reread: None,
            study,
            facts,
            numbers,
            exchange: Some("SW"),
            statement_currency: None,
            created_by: "Guy",
            created_on: jiff::civil::date(2026, 3, 9),
            state: &crate::study::StudyState::Draft,
            concerns: &[],
            setters: &std::collections::BTreeMap::new(),
            revision: 1,
            printed_on: jiff::civil::date(2026, 3, 12),
            unknown_zone: None,
            typed: &[],
            tags: None,
            suspicious: &[],
            separate_axes: false,
        };
        crate::study::render_study_pdf(&input, english().0)
    }

    #[test]
    fn renders_a_nonempty_well_formed_pdf() {
        let bytes = render(&demo_study(), &demo_facts(), NumberStyle::Comma);
        assert!(
            bytes.starts_with(b"%PDF-"),
            "a PDF starts with the %PDF- header"
        );
        assert!(
            bytes.windows(5).any(|w| w == b"%%EOF"),
            "a PDF ends with the %%EOF trailer marker"
        );
        assert!(
            bytes.len() > 800,
            "the form has real content, got {}",
            bytes.len()
        );
    }

    /// The 7.5 walk: « NESN.SW (CHF) » measured at half an em per glyph came out ~20 % short, so
    /// the right-aligned head started too far left and ran over the rule. The widths are the AFM's.
    #[test]
    fn text_width_uses_the_real_helvetica_metrics() {
        // N722 E667 S667 N722 .278 S667 W944 space278 (333 C722 H722 F611 )333 = 7666
        assert!((text_width("NESN.SW (CHF)", 10.0) - 76.66).abs() < 1e-3);
        assert!(text_width("NESN.SW (CHF)", 10.0) > "NESN.SW (CHF)".len() as f32 * 5.0);
        // Accented letters take their base width; « i » is narrow, « î » too.
        assert_eq!(text_width("é", 10.0), text_width("e", 10.0));
        assert_eq!(text_width("î", 10.0), 2.78);
    }

    /// The 7.5 walk: a reader's long note ran off the page — a prose line now wraps at the margin.
    #[test]
    fn a_prose_line_longer_than_the_page_wraps() {
        let mut doc = Doc::new(english());
        let start = doc.y;
        doc.line("court");
        let one = doc.y - start;
        let long = "Le haut de 2021 tient à un exercice exceptionnel ; la moyenne ajustée serait plutôt autour de 20, à revoir après les résultats annuels 2026, et encore une fois après.";
        assert!(text_width(long, FONT) > doc.right() - MARGIN);
        let before = doc.y;
        doc.indent_line(long);
        assert!(
            doc.y - before >= 2.0 * one,
            "the note took more than one line"
        );
    }

    #[test]
    fn fit_and_wrap_never_exceed_the_width() {
        assert_eq!(fit("Nestlé", 100.0, 9.0), "Nestlé");
        let cut = fit("NVIDIA Corporation", 40.0, 9.0);
        assert!(cut.ends_with('…'));
        assert!(text_width(&cut, 9.0) <= 40.0);
        let note = "non classé : chiffre d'affaires indisponible";
        let lines = wrap_to_width(note, 120.0, 9.0);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| text_width(l, 9.0) <= 120.0));
        assert_eq!(lines.join(" "), note, "wrapping keeps every word");
        assert_eq!(wrap_to_width("", 50.0, 9.0), vec![String::new()]);
    }

    #[test]
    fn output_is_deterministic_same_study_same_bytes() {
        // No timestamp / file-id / randomness — a fixture renders byte-identically (testable, and
        // friendly to content-hash dedup).
        let a = render(&demo_study(), &demo_facts(), NumberStyle::Comma);
        let b = render(&demo_study(), &demo_facts(), NumberStyle::Comma);
        assert_eq!(a, b, "the same study must render identical bytes");
    }

    #[test]
    fn a_degenerate_study_renders_neutrally_without_panicking() {
        // A study with no years still normalizes (no usable data → unknown figures); the renderer must
        // produce a calm PDF with em-dashes, never panic. (Genuine normalize failures take the
        // `ReportError::Normalize` path — exercised by `core`'s own normalize tests.)
        let mut s = demo_study();
        s.years.clear();
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(
            bytes.windows(5).any(|w| w == b"%%EOF"),
            "still a well-formed PDF"
        );
    }

    #[test]
    fn unknown_figures_format_as_the_em_dash_never_zero() {
        // The project's most-repeated rail, at the formatter level (the PDF hex-encodes the glyph).
        let nf = NumberStyle::Space;
        assert_eq!(nf.money(None), EM_DASH);
        assert_eq!(nf.num(None), EM_DASH);
        assert_eq!(nf.pct(None), EM_DASH);
        assert_eq!(nf.millions(None), EM_DASH);
        // A present value formats as its rounded decimal (no spurious zero-padding).
        assert_eq!(
            nf.money(Some(rust_decimal::Decimal::from_str_exact("80").unwrap())),
            "80"
        );
    }

    // ── G1 I (#237): the study PDF speaks the reader's number format ──

    #[test]
    fn a_number_is_spelled_in_the_readers_format() {
        let d = |s: &str| rust_decimal::Decimal::from_str_exact(s).unwrap();
        assert_eq!(NumberStyle::Space.spell(d("128.9")), "128,9");
        assert_eq!(NumberStyle::Comma.spell(d("128.9")), "128.9");
        assert_eq!(
            NumberStyle::Space.spell(d("-1234567.5")),
            "-1\u{00A0}234\u{00A0}567,5"
        );
        assert_eq!(NumberStyle::Comma.spell(d("-1234567.5")), "-1,234,567.5");
        assert_eq!(NumberStyle::Comma.spell(d("123456")), "123,456");
        assert_eq!(NumberStyle::Space.spell(d("999")), "999");
        assert_eq!(NumberStyle::Space.pct(Some(d("15.84"))), "15,8 %");
        assert_eq!(NumberStyle::Comma.pct(Some(d("15.84"))), "15.8 %");
        assert_eq!(
            NumberStyle::Apostrophe.spell(d("-1234567.5")),
            "-1'234'567.5"
        );
        assert_eq!(NumberStyle::default(), NumberStyle::Apostrophe);
    }

    #[test]
    fn an_axis_tick_below_one_keeps_its_decimals_in_the_readers_format() {
        let labels = |nf| {
            ticks_125(-2.0, 0.5)
                .into_iter()
                .map(|v| axis_label(v, nf))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            labels(NumberStyle::Space),
            ["0,01", "0,02", "0,05", "0,1", "0,2", "0,5", "1", "2"]
        );
        assert_eq!(
            labels(NumberStyle::Comma),
            ["0.01", "0.02", "0.05", "0.1", "0.2", "0.5", "1", "2"]
        );
        // Sales in millions: spelled in full, never « k » or « bn » (story 3.11).
        assert_eq!(axis_label(50_000.0, NumberStyle::Apostrophe), "50'000");
    }

    /// Story 3.11 (E03-REQ-145, 146, 148) — each scale fitted on 1-2-5 ticks; with separate axes
    /// a decade has one height; crowded labels are left out, never cut.
    #[test]
    fn a_scale_is_fitted_on_one_two_five_ticks_and_its_labels_never_collide() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        // Nestlé-like magnitudes: EPS 3.1–4.4, prices 62–118, sales 85'000–95'000 millions.
        let (lo, hi) = fitted_log_bounds(&[3.1, 4.4, 62.0, 118.0]).unwrap();
        assert!(
            close(10f64.powf(lo), 2.0) && close(10f64.powf(hi), 200.0),
            "{lo} {hi}"
        );
        let (lo, hi) = fitted_log_bounds(&[85_000.0, 95_000.0]).unwrap();
        assert!(close(10f64.powf(lo), 50_000.0) && close(10f64.powf(hi), 100_000.0));
        assert!(close(tick_at_or_below(2.0), 2.0) && close(tick_at_or_above(2.0), 2.0));
        assert_eq!(fitted_log_bounds(&[f64::NAN, -1.0, 0.0]), None);
        // A flat series still has a scale of its own.
        let (lo, hi) = fitted_log_bounds(&[5.0, 5.0]).unwrap();
        assert!(hi > lo);
        // Equal decades: the shorter scale widened about its middle.
        let ((a0, a1), (b0, b1)) = same_decades((4.7, 5.0), (0.3, 2.3));
        assert!(close(a1 - a0, b1 - b0) && close(a1 - a0, 2.0) && close((a0 + a1) / 2.0, 4.85));
        assert!(close(b0, 0.3) && close(b1, 2.3));
        // Five decades in 100 points: the labels kept are at least the gap apart.
        let ticks: Vec<(f64, f32)> = ticks_125(0.0, 5.0)
            .into_iter()
            .map(|v| (v, 200.0 - (v.log10() as f32) * 20.0))
            .collect();
        let kept = spaced_labels(&ticks, 8.5);
        assert!(kept.contains(&0), "the lowest tick is labelled");
        let mut ys: Vec<f32> = kept.iter().map(|&i| ticks[i].1).collect();
        ys.sort_by(f32::total_cmp);
        assert!(ys.windows(2).all(|w| w[1] - w[0] >= 8.5), "{ys:?}");
        assert!(kept.len() < ticks.len(), "some labels are left out");
    }

    #[test]
    fn the_study_pdf_follows_the_number_format_and_stays_deterministic() {
        let s = demo_study();
        let facts = facts_at("77.94");
        let comma = render(&s, &facts, NumberStyle::Space);
        let point = render(&s, &facts, NumberStyle::Comma);
        assert!(contains(&comma, "Price 77,94"));
        assert!(!contains(&comma, "77.94"));
        assert!(contains(&point, "Price 77.94"));
        assert!(!contains(&point, "77,94"));
        assert_ne!(comma, point);
        assert_eq!(comma, render(&s, &facts, NumberStyle::Space));
    }

    #[test]
    fn a_many_year_study_paginates_to_multiple_pages() {
        // Exercise the paginator's per-page object graph with n > 1 pages (the single-page fixtures
        // never hit the `4+2i / 5+2i` ref allocation across pages).
        let mut s = demo_study();
        s.years = (1970..=2025).map(|y| year(y, "5")).collect(); // 56 years → overflows one A4 page
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        assert!(bytes.starts_with(b"%PDF-") && bytes.windows(5).any(|w| w == b"%%EOF"));
        // The page tree's /Count must exceed 1 and the xref must stay well-formed.
        let count_pos = bytes
            .windows(7)
            .position(|w| w == b"/Count ")
            .expect("a page tree with a /Count");
        // Read every digit (a ≥10-page study must not be misread as its first digit).
        let n: u32 = bytes[count_pos + 7..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .fold(0, |acc, b| acc * 10 + u32::from(b - b'0'));
        assert!(n >= 2, "56 years must paginate to >1 page, got /Count {n}");
    }

    #[test]
    fn a_table_spanning_a_page_break_repeats_its_column_header() {
        // Issue #74: a §1 historical table long enough to cross a page break must re-emit its column
        // header on each continuation page (fidelity — a headerless continuation is confusing).
        let mut s = demo_study();
        s.years = (1900..=2025).map(|y| year(y, "5")).collect(); // 126 years → §1 spans several pages
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        // "Book value" is a header cell of the annex only (WinAnsi = ASCII, so a contiguous byte
        // run). One occurrence per page the table touches → ≥ 2 proves the header was replayed.
        let header = b"Book value";
        let count = bytes.windows(header.len()).filter(|w| *w == header).count();
        assert!(
            count >= 2,
            "the §1 column header must repeat on continuation pages, saw {count}"
        );
    }

    // ── G1 F (#237) — the PDF engine and the study PDF of #216 ──

    /// The two ways the content stream can carry `s`: `pdf-writer` writes a string with a byte
    /// outside printable ASCII as hex (`<…>`), else as a literal with `( ) \` escaped — and a
    /// needle may sit inside a longer string written either way.
    fn encodings(s: &str) -> [Vec<u8>; 2] {
        let raw = winansi(s);
        let mut literal = Vec::new();
        for b in &raw {
            if matches!(b, b'(' | b')' | b'\\') {
                literal.push(b'\\');
            }
            literal.push(*b);
        }
        let hex = raw
            .iter()
            .flat_map(|b| format!("{b:02X}").into_bytes())
            .collect();
        [literal, hex]
    }

    pub(crate) fn contains(hay: &[u8], s: &str) -> bool {
        occurrences(hay, s) > 0
    }

    pub(crate) fn occurrences(hay: &[u8], s: &str) -> usize {
        encodings(s)
            .iter()
            .map(|needle| {
                hay.windows(needle.len())
                    .filter(|w| *w == needle.as_slice())
                    .count()
            })
            .sum()
    }

    /// The text each text object shows, decoded back to WinAnsi bytes, one entry per object —
    /// a line whose judged runs are shown in several strings (their colour switched between
    /// them) reads here as the one line it is on the page.
    pub(crate) fn shown_text(bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let mut i = 0;
        let mut cur: Option<Vec<u8>> = None;
        while i < bytes.len() {
            match bytes[i] {
                b'B' if bytes[i..].starts_with(b"BT\n") || bytes[i..].starts_with(b"BT ") => {
                    cur = Some(Vec::new());
                    i += 2;
                }
                b'E' if bytes[i..].starts_with(b"ET") && cur.is_some() => {
                    out.extend(cur.take());
                    i += 2;
                }
                b'(' if cur.is_some() => {
                    i += 1;
                    let mut depth = 0;
                    while i < bytes.len() {
                        match bytes[i] {
                            b'\\' => {
                                i += 1;
                                cur.as_mut().unwrap().push(bytes[i]);
                            }
                            b'(' => {
                                depth += 1;
                                cur.as_mut().unwrap().push(b'(');
                            }
                            b')' if depth == 0 => break,
                            b')' => {
                                depth -= 1;
                                cur.as_mut().unwrap().push(b')');
                            }
                            b => cur.as_mut().unwrap().push(b),
                        }
                        i += 1;
                    }
                    i += 1;
                }
                b'<' if cur.is_some() && bytes.get(i + 1) != Some(&b'<') => {
                    let end = i + bytes[i..].iter().position(|b| *b == b'>').unwrap();
                    let hex = std::str::from_utf8(&bytes[i + 1..end]).unwrap();
                    for k in (0..hex.len()).step_by(2) {
                        cur.as_mut()
                            .unwrap()
                            .push(u8::from_str_radix(&hex[k..k + 2], 16).unwrap());
                    }
                    i = end + 1;
                }
                _ => i += 1,
            }
        }
        out
    }

    /// Every text object of a page stream with its text-matrix origin: `(x, y, text)` (PDF
    /// coordinates), the text decoded as in [`shown_text`].
    fn placed_text(stream: &[u8]) -> Vec<(f32, f32, String)> {
        let text = String::from_utf8_lossy(stream);
        let texts = shown_text(stream);
        let mut out = Vec::new();
        for (block, shown) in text.split("BT").skip(1).zip(texts) {
            let Some(tm) = block.split(" Tm").next() else {
                continue;
            };
            let nums: Vec<f32> = tm
                .split_whitespace()
                .rev()
                .take(2)
                .filter_map(|n| n.parse().ok())
                .collect();
            if nums.len() == 2 {
                out.push((
                    nums[1],
                    nums[0],
                    String::from_utf8_lossy(&shown).to_string(),
                ));
            }
        }
        out
    }

    /// Whether one text object of [`shown_text`] carries `s`.
    pub(crate) fn shows(objects: &[Vec<u8>], s: &str) -> bool {
        let needle = winansi(s);
        objects
            .iter()
            .any(|o| o.windows(needle.len()).any(|w| w == needle.as_slice()))
    }

    #[test]
    fn a_judged_value_is_marked_and_coloured_and_its_note_printed() {
        // Owner decision (Guy, 2026-09-26): « high P/E 18* », the note on each page that carries
        // a sigil, the judged colour switched on and back to black.
        let note = en("pdf-judged-note");
        let bytes = render(&demo_study(), &demo_facts(), NumberStyle::Comma);
        let pages = page_streams(&bytes);
        let line = "A · Forecast high price: high P/E 18* × estimated high EPS 9* = 162";
        // Section 4 starts on page 2; its first line may stand on page 3.
        let s4 = (1..pages.len())
            .find(|&i| shows(&shown_text(&pages[i]), line))
            .expect("section 4");
        assert!(contains(&pages[s4], &note));
        assert!(
            contains(&pages[s4], "0 0.16 0.52 rg"),
            "the judged colour is set"
        );
        // The demo judges no growth: page 1 shows no « * », so no note there (the note appears
        // iff a sigil does — G3 review); an absent judgment stays a plain « — ».
        assert!(shows(
            &shown_text(&pages[0]),
            "(2) Projected sales growth: —"
        ));
        assert!(!contains(&pages[0], &note));
        // No judged input in §4 either: no note on page 2.
        let mut bare = demo_study();
        bare.judgment.judged_avg_high_pe = None;
        bare.judgment.judged_avg_low_pe = None;
        bare.judgment.estimated_high_eps = None;
        bare.judgment.estimated_low_eps = None;
        let bytes = render(&bare, &demo_facts(), NumberStyle::Comma);
        assert!(!contains(&page_streams(&bytes)[s4], &note));
        let mut s = demo_study();
        s.judgment.projected_eps_growth_pct = Some(money_of("12.5"));
        let bytes = render(&s, &demo_facts(), NumberStyle::Space);
        let p1 = page_streams(&bytes)[0].clone();
        assert!(shows(
            &shown_text(&p1),
            "(4) Projected earnings per share growth: 12,5\u{00A0}%*"
        ));
        assert!(contains(&p1, &note), "the note on page 1");
        // A derived high EPS (no direct entry) is a result: printed unmarked.
        s.judgment.estimated_high_eps = None;
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        let p2 = shown_text(&page_streams(&bytes)[s4]);
        assert!(
            shows(&p2, "× estimated high EPS 9.01 ="),
            "derived, unmarked"
        );
        // Nobody judged anything: the engine's proposal says so.
        s.judgment.projected_eps_growth_pct = None;
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        let p2 = shown_text(&page_streams(&bytes)[s4]);
        assert!(shows(
            &p2,
            // From the latest fiscal year (no trailing twelve months), 5, at the line's growth, 0.
            &format!("× estimated high EPS 5 {} =", en("pdf-proposed"))
        ));
        let pages = page_streams(&bytes);
        let shown: Vec<_> = pages.iter().flat_map(|p| shown_text(p)).collect();
        let start = winansi(&en("pdf-proposed-results")[..40]);
        let marks = shown.iter().filter(|t| t.starts_with(&start)).count();
        assert_eq!(marks, 2, "§4 and §5");
        // The markers take no room and never print.
        assert_eq!(text_width(&judged("18"), FONT), text_width("18*", FONT));
        assert_eq!(winansi(&judged("1 2")), winansi("1\u{00A0}2*"));
        assert_eq!(judged(EM_DASH), EM_DASH);
    }

    /// The content streams, one per page, in page order (the only streams in the file).
    pub(crate) fn page_streams(bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let mut rest = bytes;
        while let Some(end) = rest.windows(9).position(|w| w == b"endstream") {
            out.push(rest[..end].to_vec());
            rest = &rest[end + 9..];
        }
        out
    }

    /// The heights of the sales line on the first page: the points of the paths stroked in the
    /// sales ink.
    fn sales_line_ys(bytes: &[u8]) -> Vec<f32> {
        let page = String::from_utf8_lossy(&page_streams(bytes)[0]).to_string();
        let mut ys = Vec::new();
        for drawn in page.split("0.05 0.45 0.22 RG").skip(1) {
            let path = &drawn[..drawn.find("\nS").unwrap_or(drawn.len())];
            let words: Vec<&str> = path.split_whitespace().collect();
            for w in words.windows(3) {
                if w[2] == "m" || w[2] == "l" {
                    ys.extend(w[1].parse::<f32>());
                }
            }
        }
        ys
    }

    /// E03-REQ-144 — Nestlé-sized sales are drawn in millions on the axis fitted to them, one
    /// axis or separate: each year at its own height, none pressed against the frame.
    #[test]
    fn large_sales_are_drawn_on_their_axis_not_pressed_against_its_edge() {
        let mut study = demo_study();
        let sales = [
            "88800000000",
            "91400000000",
            "84300000000",
            "94400000000",
            "91000000000",
        ];
        for (y, s) in study.years.iter_mut().zip(sales) {
            y.sales = cell(s);
        }
        for separate in [false, true] {
            let frame = crate::form::build_frame(&study, &demo_facts()).unwrap();
            let mut doc = Doc::new(english());
            doc.growth_chart(&frame, NumberStyle::Comma, separate);
            let bytes = doc.finish();
            let ys = sales_line_ys(&bytes);
            let mut distinct = ys.clone();
            distinct.sort_by(f32::total_cmp);
            distinct.dedup();
            assert!(distinct.len() >= 4, "separate {separate}: {ys:?}");
            // Each point at the height that the left axis's own labels give its value in
            // millions: two labelled ticks read from the page fix the scale.
            let ticks: Vec<(f64, f32)> = placed_texts(&bytes)
                .into_iter()
                .filter(|(x, _, s)| x + text_width(s, AXIS_TICK_SIZE) <= MARGIN + CHART_AXIS_W)
                .filter_map(|(_, y, s)| Some((s.replace(',', "").parse::<f64>().ok()?, y + 2.5)))
                .collect();
            assert!(ticks.len() >= 2, "separate {separate}: {ticks:?}");
            let ((v1, y1), (v2, y2)) = (ticks[0], ticks[ticks.len() - 1]);
            for (y, s) in ys.iter().zip(sales) {
                let v = s.parse::<f64>().unwrap() / 1e6;
                let t = ((v.log10() - v1.log10()) / (v2.log10() - v1.log10())) as f32;
                let want = y1 + (y2 - y1) * t;
                assert!(
                    (y - want).abs() < 0.5,
                    "separate {separate}: {y} for {v}, not {want}"
                );
            }
        }
    }

    /// Each text of the first page placed by a text matrix: its x, its y and the text shown.
    fn placed_texts(bytes: &[u8]) -> Vec<(f32, f32, String)> {
        let page = String::from_utf8_lossy(&page_streams(bytes)[0]).to_string();
        page.split(" Tm")
            .zip(page.split(" Tm").skip(1))
            .filter_map(|(before, after)| {
                let mut numbers = before.split_whitespace().rev();
                let y = numbers.next()?.parse::<f32>().ok()?;
                let x = numbers.next()?.parse::<f32>().ok()?;
                let start = after.find('(')? + 1;
                let end = start + after[start..].find(')')?;
                Some((x, y, after[start..end].to_string()))
            })
            .collect()
    }

    /// Story 3.11 — with separate axes and wide per-share labels (« 20,000 »), the labels of the
    /// right axis and the guides' rates after them stay inside the page, the rates where they
    /// stand with one axis at the latest.
    #[test]
    fn wide_right_axis_labels_and_the_guide_rates_stay_inside_the_page() {
        let mut study = demo_study();
        for (i, y) in study.years.iter_mut().enumerate() {
            let step = i as u32 * 1000;
            y.eps = cell(&(800 + i as u32 * 100).to_string());
            y.high_price = cell(&(22000 + step).to_string());
            y.low_price = cell(&(15000 + step).to_string());
        }
        study.judgment.estimated_high_eps = Some(money_of("1500"));
        study.judgment.estimated_low_eps = Some(money_of("800"));
        let frame = crate::form::build_frame(&study, &demo_facts()).unwrap();
        let mut doc = Doc::new(english());
        doc.growth_chart(&frame, NumberStyle::Comma, true);
        let texts = placed_texts(&doc.finish())
            .into_iter()
            .map(|(x, _, s)| (x, s))
            .collect::<Vec<_>>();
        let right: Vec<&(f32, String)> = texts
            .iter()
            .filter(|(x, _)| *x > PAGE_W - MARGIN - 40.0)
            .collect();
        assert!(right.iter().any(|(_, s)| s == "20,000"), "{texts:?}");
        let rates: Vec<f32> = right
            .iter()
            .filter(|(_, s)| s.ends_with(" %"))
            .map(|p| p.0)
            .collect();
        assert!(!rates.is_empty(), "{texts:?}");
        for (x, s) in &right {
            let size = if s.ends_with(" %") {
                GUIDE_LABEL_SIZE
            } else {
                AXIS_TICK_SIZE
            };
            assert!(x + text_width(s, size) <= PAGE_W - 10.0, "{s} at {x}");
        }
        assert!(
            rates.iter().all(|x| *x <= PAGE_W - MARGIN + 2.0 + 0.01),
            "{rates:?}"
        );
        // And no rate stands over a right-axis label.
        let widest = right
            .iter()
            .filter(|(_, s)| !s.ends_with(" %"))
            .map(|(x, s)| x + text_width(s, AXIS_TICK_SIZE))
            .fold(0.0f32, f32::max);
        assert!(rates.iter().all(|x| *x > widest), "{rates:?} {widest}");
    }

    #[test]
    fn the_header_box_fits_each_value_to_its_column_by_width() {
        // G1 F: 48 characters of « W » are ~ 380 pt — the old character cap let a wide name run
        // over the next cell. The value written is the one fitted at the real glyph widths.
        // The ticker sits in the header box; the company name is the title.
        let mut s = demo_study();
        let name = "W".repeat(48);
        s.company_name = Some("Nestlé".to_string());
        s.security_ticker = name.clone();
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        let room = (PAGE_W - 2.0 * MARGIN) / 3.0 - 2.0 * CELL_PAD;
        let fitted = fit(&name, room, FONT);
        assert!(fitted.ends_with('…') && text_width(&fitted, FONT) <= room);
        assert!(
            contains(&bytes, &fitted),
            "the fitted name is what is written"
        );
        assert!(!contains(&bytes, &name), "never the whole over-wide name");
        // A name that fits is written whole, no spurious ellipsis.
        let bytes = render(&demo_study(), &demo_facts(), NumberStyle::Comma);
        assert!(contains(&bytes, "NESN"));
    }

    #[test]
    fn a_grid_figure_is_never_cut_it_shrinks_whole_to_its_padded_room() {
        // The annexe sales of a JPY issuer: 14 digits in a 70 pt column at 9 pt.
        let col = 70.0;
        let (lines, size) = cell_layout("31234567890123", col, FONT, false);
        assert_eq!(lines, vec!["31234567890123".to_string()], "one line, whole");
        assert!((MIN_FIGURE_FONT..FONT).contains(&size));
        // Shrunk to the PADDED width: it ends on the column's normal right edge, like its
        // unshrunk neighbours (the units stay aligned).
        let w = text_width(&lines[0], size);
        assert!(w <= col - 2.0 * CELL_PAD);
        assert_eq!(cell_x(true, 0.0, col, w) + w, col - CELL_PAD);
        let short = text_width("180", FONT);
        assert_eq!(cell_x(true, 0.0, col, short) + short, col - CELL_PAD);
        // A figure with its unit shrinks whole, the unit on the number's line.
        let (lines, _) = cell_layout("1234,5 %", 25.0, SMALL, false);
        assert_eq!(lines, vec!["1234,5 %".to_string()]);
        // Past the smallest type the figure is printed whole at that size, on ONE line — never
        // split into pieces reading as two numbers — keeping its right edge (across the left rule).
        let long = "12345678901234567890";
        let (lines, size) = cell_layout(long, 20.0, FONT, false);
        assert_eq!(size, MIN_FIGURE_FONT);
        assert_eq!(lines, vec![long.to_string()]);
        let w = text_width(long, size);
        assert!(w > 20.0);
        assert_eq!(cell_x(true, 0.0, 20.0, w) + w, 20.0 - CELL_PAD);
        // A figure among words is never split either.
        let (lines, _) = cell_layout("soit 12345678901234567890 au total", 20.0, FONT, false);
        assert!(lines.contains(&long.to_string()), "{lines:?}");
        // A label without a digit may still end in « … ».
        let (lines, _) = cell_layout("Supercalifragilistique", 40.0, FONT, false);
        assert!(lines[0].ends_with('…'));
        // End to end: the study annexe prints the 14-digit figure whole, grouped in the reader's
        // format (G1 I) — the no-break space never breaks the figure.
        let mut s = demo_study();
        // Owner decision (2026-09-26): the annexe states sales in millions — 31 234 567,89 M.
        s.years[0].sales = cell("31234567890123");
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        assert!(contains(&bytes, "31,234,567.89"));
        let bytes = render(&s, &demo_facts(), NumberStyle::Space);
        assert!(contains(&bytes, "31\u{00A0}234\u{00A0}567,89"));
    }

    #[test]
    fn a_degenerate_column_never_erases_a_cells_text_or_absence() {
        // No room at all: the text as is — the absence mark « — » above all.
        assert_eq!(
            cell_layout(EM_DASH, 1.0, FONT, false).0,
            vec![EM_DASH.to_string()]
        );
        assert_eq!(
            cell_layout(EM_DASH, -4.0, FONT, false).0,
            vec![EM_DASH.to_string()]
        );
        // The padding leaves no room (8 pt column): the room between the rules is used, and
        // neither a figure nor a word comes out empty.
        let (lines, _) = cell_layout("12 abc", 8.0, FONT, false);
        assert!(lines.iter().all(|l| !l.is_empty()), "{lines:?}");
        assert!(lines.contains(&"12".to_string()));
        // A word narrower than nothing but « … » is kept rather than blanked.
        let (lines, _) = cell_layout("en hausse", 12.0, SMALL, false);
        assert!(lines.iter().all(|l| !l.is_empty()), "{lines:?}");
        let (lines, _) = cell_layout("— · —", 6.0, FONT, false);
        assert!(lines.iter().all(|l| !l.is_empty()), "{lines:?}");
    }

    #[test]
    fn fit_and_wrap_hold_zero_widths_and_space_runs() {
        assert_eq!(fit("abc", 0.0, FONT), "");
        assert_eq!(fit("abc", -5.0, FONT), "");
        assert_eq!(fit("abcdef", 3.0, FONT), "", "narrower than « … » itself");
        assert_eq!(wrap_to_width("a b", 0.0, FONT), vec![String::new()]);
        assert_eq!(wrap_to_width("a b", -1.0, FONT), vec![String::new()]);
        // A run of spaces inside a line is kept …
        let sep = "A = x   ·   B = y";
        assert_eq!(wrap_to_width(sep, 1000.0, FONT), vec![sep.to_string()]);
        // … and dropped at a break: no line starts or ends with spaces, none is too wide.
        let long = "alpha   ·   beta   ·   gamma   ·   delta   ·   epsilon";
        let lines = wrap_to_width(long, 60.0, FONT);
        assert!(lines.len() > 1);
        for l in &lines {
            assert!(!l.starts_with(' ') && !l.ends_with(' '), "{l:?}");
            assert!(text_width(l, FONT) <= 60.0, "{l:?}");
        }
        // Leading spaces never produce an empty first line.
        assert_eq!(wrap_to_width("  mot", 100.0, FONT), vec!["mot".to_string()]);
    }

    #[test]
    fn winansi_maps_its_own_upper_range_and_measures_latin1_letters() {
        let s = "œŒ“”‘’•‰™ŠšŽžŸ…€–—";
        let bytes = winansi(s);
        assert!(
            !bytes.contains(&b'?'),
            "every one has a WinAnsi code: {bytes:?}"
        );
        assert_eq!(
            winansi("œŒ“”•‰™"),
            vec![0x9C, 0x8C, 0x93, 0x94, 0x95, 0x89, 0x99]
        );
        assert_eq!(
            winansi("ÆæØøß©®"),
            vec![0xC6, 0xE6, 0xD8, 0xF8, 0xDF, 0xA9, 0xAE]
        );
        assert_eq!(winansi("→"), vec![b'?'], "outside the encoding: '?'");
        // The standard Helvetica AFM widths (1/1000 em at 1000 pt = the AFM unit).
        for (c, w) in [
            ("œ", 944.0),
            ("Œ", 1000.0),
            ("Æ", 1000.0),
            ("æ", 889.0),
            ("Ø", 778.0),
            ("ø", 611.0),
            ("ß", 611.0),
            ("©", 737.0),
            ("®", 737.0),
            ("•", 350.0),
            ("‰", 1000.0),
            ("™", 1000.0),
            ("“", 333.0),
            ("é", 556.0),
            ("?", 556.0),
            ("→", 556.0),
        ] {
            assert_eq!(text_width(c, 1000.0), w, "{c}");
        }
    }

    #[test]
    fn a_section_3_total_is_the_whole_sum_or_absent_never_partial() {
        let d = |s: &str| Entry::Known(rust_decimal::Decimal::from_str_exact(s).unwrap());
        assert_eq!(
            column_total(vec![d("1.5"), d("2.5")]),
            Total::Sum(rust_decimal::Decimal::from(4))
        );
        assert_eq!(
            column_total(vec![d("1"), Entry::Unknown, d("2")]),
            Total::Absent {
                unknown: true,
                undefined: false
            }
        );
        assert_eq!(
            column_total(vec![Entry::Undefined, Entry::Unknown]),
            Total::Absent {
                unknown: true,
                undefined: true
            }
        );
        assert_eq!(column_total(Vec::new()), Total::Empty);
        // An overflow is absent — never restarted from the next year's figure.
        let max = Entry::Known(rust_decimal::Decimal::MAX);
        assert_eq!(column_total(vec![max, max, d("1")]), Total::Overflow);
        // End to end: a window year without a dividend → G and H totals absent, reason named;
        // never the undefined-ratio reason, which does not apply.
        let mut s = demo_study();
        s.years[4].dividend_per_share = None;
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        assert!(contains(&bytes, &en("pdf-total-unknown")));
        assert!(!contains(&bytes, &en("pdf-total-undefined")));
        assert!(
            !contains(&bytes, "160.0 %") && !contains(&bytes, "160 %"),
            "no partial G total (4 × 40 %)"
        );
        let bytes = render(&demo_study(), &demo_facts(), NumberStyle::Comma);
        assert!(
            !contains(&bytes, &en("pdf-total-unknown")),
            "no note when all is known"
        );
        assert!(
            contains(&bytes, "200.0 %"),
            "G total over five known years: 5 × 40 %"
        );
    }

    #[test]
    fn a_total_absent_for_a_non_positive_eps_names_the_undefined_ratio() {
        // Every figure is entered; the EPS of one window year is negative, so its P/E and payout
        // are undefined — not « missing ». The note names that cause, not a missing figure.
        let mut s = demo_study();
        s.years[2].eps = cell("-1");
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        assert!(contains(&bytes, &en("pdf-total-undefined")));
        assert!(
            !contains(&bytes, &en("pdf-total-unknown")),
            "misattribution: no figure is missing"
        );
    }

    #[test]
    fn the_scale_note_names_where_the_guides_and_the_projection_start() {
        let say = english();
        let guides = |year: &str| {
            en_with(
                "pdf-chart-guides",
                &[
                    ("year", year),
                    ("years", &FORECAST_HORIZON_YEARS.to_string()),
                ],
            )
        };
        let not_drawn = |year: &str| en_with("pdf-chart-not-drawn", &[("year", year)]);
        let from = |year: &str| en_with("pdf-chart-from", &[("year", year)]);
        // An entered estimate: both start from the latest year's EPS — one start, named once.
        let n = chart_scale_note(say, Some(2025), Some(2025), Some(false), true, None, false);
        assert!(n.contains(&guides("2025")));
        assert!(!n.contains(&from("2025")) && !n.contains(&not_drawn("2025")));
        // The latest EPS not positive: the guides start years earlier (named); the projection,
        // whose base is the latest usable year, is not drawn, and the note says why.
        let n = chart_scale_note(say, Some(2023), Some(2025), None, true, None, false);
        assert!(n.contains(&guides("2023")));
        assert!(n.contains(&not_drawn("2025")));
        // A projection drawn from a start other than the guides' is named.
        let n = chart_scale_note(say, Some(2025), Some(2024), Some(false), true, None, false);
        assert!(n.contains(&from("2024")));
        // On the trend line, the note says so even when the years agree, and marks a proposal.
        let on = |s| {
            chart_scale_note(
                say,
                Some(2025),
                Some(2025),
                Some(true),
                true,
                Some(s),
                false,
            )
        };
        let n = on(EstimateSource::JudgedGrowth);
        assert!(n.contains(&en_with("pdf-chart-on-line", &[("year", "2025")])));
        assert!(!n.contains(&en("pdf-chart-proposed")));
        assert!(on(EstimateSource::Proposed).contains(&en("pdf-chart-proposed")));
        // A derived estimate from the latest fiscal year or the trailing twelve months: not "on
        // the line"; its year named when it differs from the guides', a proposal still marked.
        let off =
            |b, s| chart_scale_note(say, Some(2025), Some(b), Some(false), true, Some(s), false);
        let n = off(2024, EstimateSource::Proposed);
        assert!(!n.contains(&en_with("pdf-chart-on-line", &[("year", "2024")])));
        assert!(n.contains(&from("2024")) && n.contains(&en("pdf-chart-proposed")));
        let n = off(2025, EstimateSource::JudgedGrowth);
        assert!(!n.contains(&from("2025")) && !n.contains("trend line"));
        // No estimate: nothing said about a projection; no positive EPS: no guides.
        let n = chart_scale_note(say, None, Some(2025), None, false, None, false);
        assert!(n.contains(&en("pdf-chart-no-guides")) && !n.contains("projection"));
        // End to end: the last two EPS negative.
        let mut s = demo_study();
        s.years[3].eps = cell("-1");
        s.years[4].eps = cell("-2");
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        assert!(contains(&bytes, "positive earnings per share of 2023"));
        assert!(contains(
            &bytes,
            "earnings per share of 2025 is not positive"
        ));
    }

    #[test]
    fn the_section_2_average_says_how_many_years_it_covers() {
        // The column heading wraps on two lines: its first word, as a cell of its own.
        let five = en("pdf-average-five");
        let first = winansi(five.split(' ').next().unwrap());
        let heads = |bytes: &[u8]| shown_text(bytes).contains(&first);
        // Six years: the oldest gives the return on equity of the next its year before (ssg-1.6.0),
        // so both averages hold five years.
        let mut six = demo_study();
        six.years.insert(0, year(2020, "5"));
        let bytes = render(&six, &demo_facts(), NumberStyle::Comma);
        assert!(heads(&bytes));
        // Five years: the oldest has no year before, so the return on equity averages four.
        let bytes = render(&demo_study(), &demo_facts(), NumberStyle::Comma);
        assert!(!heads(&bytes), "never a 5-year average over four years");
        assert!(contains(
            &bytes,
            &en_with("pdf-average-fewer", &[("a", "5 years"), ("b", "4 years")])
        ));
        let mut s = demo_study();
        s.years.truncate(3);
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        assert!(!heads(&bytes), "never a 5-year average over three years");
        assert!(contains(
            &bytes,
            &en_with("pdf-average-fewer", &[("a", "3 years"), ("b", "2 years")])
        ));
    }

    #[test]
    fn a_price_below_the_low_is_said_even_without_a_forecast_high() {
        let below = "below the forecast low price";
        let mut facts = demo_facts();
        facts.price.as_mut().unwrap().value = money_of("30");
        let mut s = demo_study();
        let bytes = render(&s, &facts, NumberStyle::Comma);
        assert!(contains(&bytes, below));
        s.judgment.judged_avg_high_pe = None;
        let bytes = render(&s, &facts, NumberStyle::Comma);
        assert!(contains(&bytes, below));
        assert!(!contains(
            &render(&s, &demo_facts(), NumberStyle::Comma),
            below
        ));
    }

    #[test]
    fn section_4_states_the_four_low_price_candidates() {
        // demo: judged low P/E 10 × est. low EPS 4 = 40; the five lows are 50; no severe low
        // entered; dividend 2 ÷ highest yield 4 % (2 ÷ 50) = 50.
        for nf in [NumberStyle::Comma, NumberStyle::Space] {
            let bytes = shown_text(&render(&demo_study(), &demo_facts(), nf));
            for line in [
                "(a) low P/E 10* × estimated low EPS 4* = 40 · chosen",
                "(b) average low price of the last 5 years = 50",
                "(c) recent severe low = —",
                "(d) price the dividend supports = 50",
                "Forecast low price: 40",
            ] {
                assert!(shows(&bytes, line), "missing under {nf:?}: {line}");
            }
        }
        // A fractional candidate is spelled per format (G1 I review).
        let mut s = demo_study();
        s.judgment.judged_avg_low_pe = Some(money_of("10.5"));
        let space = shown_text(&render(&s, &demo_facts(), NumberStyle::Space));
        let comma = shown_text(&render(&s, &demo_facts(), NumberStyle::Comma));
        assert!(shows(
            &space,
            "(a) low P/E 10,5* × estimated low EPS 4* = 42"
        ));
        assert!(shows(
            &comma,
            "(a) low P/E 10.5* × estimated low EPS 4* = 42"
        ));
    }

    #[test]
    fn a_block_reserve_counts_its_wrapped_lines() {
        let doc = Doc::new(english());
        let mut b = Block::default();
        b.line("court");
        assert_eq!(doc.block_height(&b), LINE_H);
        b.line(&"mot ".repeat(60));
        assert!(doc.block_height(&b) >= 3.0 * LINE_H, "the long line wraps");
        b.small_line("note");
        assert!(doc.block_height(&b) >= 3.0 * LINE_H + LINE_H - 2.0);
    }

    #[test]
    fn the_study_is_the_forms_sections_in_order_then_the_annex() {
        let bytes = render(&demo_study(), &demo_facts(), NumberStyle::Comma);
        let shown: Vec<String> = page_streams(&bytes)
            .iter()
            .flat_map(|p| shown_text(p))
            .map(|t| String::from_utf8_lossy(&t).to_string())
            .collect();
        let at = |title: &str| {
            shown
                .iter()
                .position(|t| t == title)
                .unwrap_or_else(|| panic!("no {title:?} in {shown:?}"))
        };
        let titles = [
            format!("1. {}", en("study-s1-title")),
            format!("2. {}", en("study-s2-title")),
            format!("3. {}", en("study-s3-title")),
            format!("4. {}", en("study-s4-title")),
            format!("5. {}", en("study-s5-title")),
            en("study-judgments"),
            en("pdf-annex-title"),
        ];
        let places: Vec<usize> = titles.iter().map(|t| at(t)).collect();
        assert!(places.windows(2).all(|w| w[0] < w[1]), "{titles:?}");
    }

    #[test]
    fn the_guides_run_over_the_horizon_from_their_anchor_year() {
        let h = FORECAST_HORIZON_YEARS as i32;
        let (year, v) = guide_end(2023, 2.0, 10);
        assert_eq!(
            year,
            2023 + h,
            "ends a horizon after the LAST POSITIVE EPS year"
        );
        assert!((v - 2.0 * 1.1f64.powi(h)).abs() < 1e-9);
        // The drawn slope per year is the labelled rate.
        let per_year = (v / 2.0).log10() / f64::from(h);
        assert!((per_year - 1.1f64.log10()).abs() < 1e-12);
        // The x axis is by year: a gap year keeps its place.
        let x = |y: i32| year_x(f64::from(y), 2015.0, 15.0, 100.0, 300.0);
        assert!(((x(2019) - x(2017)) - 2.0 * (x(2018) - x(2017))).abs() < 1e-3);
        assert_eq!(x(2015), 100.0);
        assert_eq!(x(2030), 400.0);
        // Bounds ignore a non-finite value.
        assert_eq!(
            fitted_log_bounds(&[f64::INFINITY, f64::NAN]),
            None,
            "no bounds from non-finite values"
        );
        assert!(fitted_log_bounds(&[1.0, 10.0, f64::INFINITY]).is_some());
    }

    #[test]
    fn the_axis_runs_over_the_forecast_years_with_the_log_papers_minor_lines() {
        // Owner decision (Guy, 2026-09-26): a year (and its vertical) for every year of the plot,
        // the five forecast years included; the minor lines are 3–4, 6–9 × 10^k only.
        let h = FORECAST_HORIZON_YEARS as i32;
        let years: Vec<i32> = axis_years(2021, 2025).collect();
        assert_eq!(years.first(), Some(&2021));
        assert_eq!(years.last(), Some(&(2025 + h)));
        // Every year of the axis is labelled once, on one baseline, left to right, one year's
        // width apart — the forecast years included.
        let bytes = render(&demo_study(), &demo_facts(), NumberStyle::Comma);
        let placed = placed_text(&page_streams(&bytes)[0]);
        let labels: Vec<(f32, f32)> = (2021..=2025 + h)
            .map(|y| {
                let at: Vec<&(f32, f32, String)> =
                    placed.iter().filter(|p| p.2 == y.to_string()).collect();
                assert_eq!(at.len(), 1, "the year {y} is labelled once");
                (at[0].0, at[0].1)
            })
            .collect();
        let baseline = labels[0].1;
        let step = labels[1].0 - labels[0].0;
        assert!(step > 10.0);
        for w in labels.windows(2) {
            assert!((w[0].1 - baseline).abs() < 0.01, "one baseline");
            assert!(
                ((w[1].0 - w[0].0) - step).abs() < 0.5,
                "evenly spaced: {labels:?}"
            );
        }
        let minor = minor_ticks(0.0, 2.0);
        assert_eq!(
            minor,
            vec![
                3.0, 4.0, 6.0, 7.0, 8.0, 9.0, 30.0, 40.0, 60.0, 70.0, 80.0, 90.0
            ]
        );
        for v in minor {
            let m = v / 10f64.powf(v.log10().floor());
            assert!(
                ![1.0, 2.0, 5.0].contains(&m.round()),
                "{v} is a labelled line"
            );
        }
        // Too many years for one label each: the labels thin out, the verticals do not.
        assert_eq!(label_stride(40.0, AXIS_LABEL_SIZE), 1);
        assert!(label_stride(8.0, AXIS_LABEL_SIZE) >= 2);
    }

    #[test]
    fn a_non_zero_million_figure_is_never_printed_zero() {
        // G3 review: ± 4 000 is 0,004 M — never « 0 »; the sign stays; two decimals otherwise.
        let m = |s: &str| NumberStyle::Space.millions(Some(money_of(s)));
        assert_eq!(m("4000"), "0,004");
        assert_eq!(m("-3500"), "-0,0035");
        assert_eq!(m("0.5"), "0,0000005");
        assert_eq!(m("6910000000"), "6\u{00A0}910");
        assert_eq!(m("12345678"), "12,35");
        assert_eq!(m("0"), "0");
        assert_eq!(NumberStyle::Space.millions(None), EM_DASH);
    }

    #[test]
    fn the_guide_labels_never_print_over_each_other() {
        // Two guides ending 1 pt apart: their labels are pushed a line apart, the flatter below.
        // Two guides ending 1 pt apart: spread around their mean (up AND down), in order.
        let rows = guide_label_rows(&[(5, 300.0), (10, 299.0), (15, 250.0)], 6.5, 50.0, 700.0);
        let y = |rows: &[(u32, f32)], rate| rows.iter().find(|r| r.0 == rate).unwrap().1;
        assert!(y(&rows, 5) - y(&rows, 10) >= 6.5 - 1e-3);
        assert!(
            (y(&rows, 5) + y(&rows, 10)) / 2.0 - 299.5 < 1e-3,
            "centred on their mean"
        );
        assert!(
            y(&rows, 5) > 300.0 && y(&rows, 10) < 299.0,
            "moved both ways"
        );
        assert_eq!(y(&rows, 15), 250.0, "a label with room keeps its height");
        // Many decades: the steep guides crowd at the frame's top — every label stays inside
        // [top, bottom], a gap apart, in the guides' order.
        let top = 60.0;
        let crowded: Vec<(u32, f32)> = GUIDE_RATES_PCT
            .iter()
            .enumerate()
            .map(|(i, r)| (*r, top - 30.0 + i as f32 * 0.5))
            .collect();
        let rows = guide_label_rows(&crowded, 6.5, top, 700.0);
        for w in rows.windows(2) {
            assert!(w[1].1 - w[0].1 >= 6.5 - 1e-3, "{rows:?}");
        }
        assert!(rows.iter().all(|r| r.1 >= top && r.1 <= 700.0), "{rows:?}");
        // …and at the bottom edge too.
        let low: Vec<(u32, f32)> = crowded.iter().map(|(r, y)| (*r, y + 700.0)).collect();
        let rows = guide_label_rows(&low, 6.5, top, 700.0);
        assert!(rows.iter().all(|r| r.1 <= 700.0 && r.1 >= top), "{rows:?}");
    }

    #[test]
    fn the_chart_fills_the_page_it_lands_on() {
        // A break before the plot measures its height on the NEW page, not the old remainder.
        let frame = crate::form::build_frame(&demo_study(), &demo_facts()).unwrap();
        let mut doc = Doc::new(english());
        doc.y = PAGE_H - BOTTOM - 120.0;
        doc.growth_chart(&frame, NumberStyle::Space, false);
        assert_eq!(doc.page_index(), 1, "the plot moved to a new page");
        // What is left under it is the caller's gap + the three growth lines + the two starts +
        // the judged note.
        assert!(
            doc.y >= PAGE_H - BOTTOM - 2.0 - 5.0 * LINE_H - (LINE_H - 2.0) - 1.0,
            "the plot fills the new page, y = {}",
            doc.y
        );
    }

    #[test]
    fn the_projection_starts_in_the_latest_fiscal_year_it_stands_in() {
        // E01-REQ-26 — 2025 left out of the lines and "latest fiscal year" chosen: the start is
        // 2024's EPS, drawn AT 2024 (as on screen), not at 2025, the latest usable year; the
        // estimates still sit a horizon after 2025.
        let mut study = demo_study();
        study.years = [(2019, "2"), (2020, "2.2"), (2021, "2.4"), (2022, "2.7")]
            .into_iter()
            .chain([(2023, "3"), (2024, "3.3"), (2025, "3.6")])
            .map(|(y, eps)| year(y, eps))
            .collect();
        study.judgment.estimated_high_eps = None;
        study.judgment.estimated_low_eps = None;
        study.judgment.excluded_years = vec![2025];
        study.judgment.projection_start = steadyinvest_contract::ProjectionStart::LatestFiscalYear;
        let frame = crate::form::build_frame(&study, &demo_facts()).unwrap();
        let growth = &frame.snapshot.outputs().growth;
        let start = growth.eps_start.as_ref().expect("a start");
        assert_eq!(start.basis, ProjectionStart::LatestFiscalYear);
        let line = growth.eps_line.as_ref().ok();
        assert!(
            line.is_some() && growth.estimated_high_eps_source != Some(EstimateSource::Entered)
        );
        let path = projection_path(Some(2025), line, &growth.eps_start, &[]).unwrap();
        assert_eq!((path.start_year, path.base_year), (2024, 2025));
        assert!((path.start_value - 3.3).abs() < 1e-9, "{path:?}");

        assert!(!path.on_line);
        // A trend-line start too is drawn at its own year and value (the line's latest kept year,
        // or the value a validation recorded), on the line.
        let mut on_line = start.clone();
        on_line.basis = ProjectionStart::TrendLine;
        on_line.value = rust_decimal::Decimal::new(31, 1);
        let path = projection_path(Some(2025), line, &Ok(on_line), &[]).unwrap();
        assert_eq!((path.start_year, path.base_year), (2024, 2025));
        assert!(
            (path.start_value - 3.1).abs() < 1e-9 && path.on_line,
            "{path:?}"
        );
        // Without a start: the line in the latest usable year.
        let path = projection_path(
            Some(2025),
            line,
            &Err(steadyinvest_core::ssg::NoStart::NoUsableYear),
            &[],
        )
        .unwrap();
        assert_eq!((path.start_year, path.base_year), (2025, 2025));
        assert!(path.on_line);
        // An entered estimate starts from the latest usable year's EPS.
        let path = projection_path(Some(2025), None, &growth.eps_start, &[(2025, 3.6)]).unwrap();
        assert_eq!((path.start_year, path.start_value), (2025, 3.6));
    }

    #[test]
    fn every_header_row_repeats_after_a_break_and_none_is_orphaned() {
        let edges = [MARGIN, MARGIN + 100.0, PAGE_W - MARGIN];
        let mut doc = Doc::new(english());
        doc.grid_begin(0);
        doc.grid_row_small(&["", "HEADONE"], &edges, true, 1);
        doc.grid_row_small(&["", "HEADTWO"], &edges, true, 1);
        for i in 0..120 {
            doc.grid_row_small(&[&format!("r{i}"), "1"], &edges, false, 1);
        }
        // A head row after the body (a totals row) is an underlined row, not a
        // header: it never replaces the header rows on a continuation page.
        doc.grid_row_small(&["TOTALROW", "9"], &edges, true, 1);
        for i in 0..60 {
            doc.grid_row_small(&[&format!("s{i}"), "1"], &edges, false, 1);
        }
        doc.grid_end(&edges);
        let pages = doc.page_index() + 1;
        let bytes = doc.finish();
        assert!(pages >= 3);
        assert_eq!(occurrences(&bytes, "HEADONE"), pages);
        assert_eq!(occurrences(&bytes, "HEADTWO"), pages);
        assert_eq!(occurrences(&bytes, "TOTALROW"), 1);

        // Room for the two header rows but not for them + the first body row: all move on.
        let mut doc = Doc::new(english());
        doc.grid_begin(0);
        doc.y = PAGE_H - BOTTOM - 2.0 * LINE_H - 1.0;
        doc.grid_row_small(&["", "HEADONE"], &edges, true, 1);
        doc.grid_row_small(&["", "HEADTWO"], &edges, true, 1);
        doc.grid_row_small(&["BODYONE", "1"], &edges, false, 1);
        doc.grid_end(&edges);
        assert_eq!(doc.page_index(), 1);
        let pages = page_streams(&doc.finish());
        assert!(!contains(&pages[0], "HEADONE") && !contains(&pages[0], "HEADTWO"));
        assert!(contains(&pages[1], "HEADONE") && contains(&pages[1], "BODYONE"));
    }

    #[test]
    fn a_pathological_ticker_does_not_reach_the_pdf_in_full() {
        // The 200-char ticker must be truncated before it is written into the content stream.
        let mut s = demo_study();
        s.security_ticker = "Z".repeat(200);
        let bytes = render(&s, &demo_facts(), NumberStyle::Comma);
        assert!(
            !bytes.windows(200).any(|w| w.iter().all(|b| *b == b'Z')),
            "the over-long ticker must be truncated, never written to the page in full"
        );
    }

    #[test]
    fn carries_no_naic_wordmark() {
        // The faithful layout must NOT embed NAIC marks/verbatim prose (open-source constraint). The
        // text is WinAnsi-encoded in the content streams; assert the wordmarks never appear.
        let bytes = render(&demo_study(), &demo_facts(), NumberStyle::Comma);
        for mark in [
            b"NAIC".as_slice(),
            b"Stock Selection Guide".as_slice(),
            b"Better Investing".as_slice(),
        ] {
            assert!(
                !bytes.windows(mark.len()).any(|w| w == mark),
                "the PDF must carry no NAIC wordmark"
            );
        }
    }

    // ── G1 final (#237) — the study PDF's remaining findings ──

    #[test]
    fn an_absent_current_price_is_said_absent_never_out_of_range() {
        // M1: the demo's zoning holds (40 … 162), the price is removed.
        let s = demo_study();
        let bytes = render(&s, &MarketFacts::default(), NumberStyle::Space);
        assert!(contains(&bytes, &en("pdf-price-absent")));
        assert!(
            !contains(&bytes, "below the forecast low")
                && !contains(&bytes, "above the forecast high")
        );
        // No marker: its caption is never written.
        assert!(!contains(&bytes, "Price \u{2014}"));
        // The place itself, read off the price and the bounds (never off the engine's `None`).
        let z = ZoneBounds {
            forecast_low: Decimal::from(40),
            buy_top: Decimal::from(80),
            neutral_top: Decimal::from(120),
            forecast_high: Decimal::from(160),
        };
        assert_eq!(price_place(&z, None), PricePlace::Absent);
        assert_eq!(price_place(&z, Some(Decimal::from(10))), PricePlace::Below);
        assert_eq!(price_place(&z, Some(Decimal::from(200))), PricePlace::Above);
        assert_eq!(
            price_place(&z, Some(Decimal::from(40))),
            PricePlace::In(Zone::Buy)
        );
        assert_eq!(
            price_place(&z, Some(Decimal::from(120))),
            PricePlace::In(Zone::Neutral)
        );
        assert_eq!(
            price_place(&z, Some(Decimal::from(160))),
            PricePlace::In(Zone::Sell)
        );
    }

    #[test]
    fn a_price_outside_the_zoning_is_named_and_marked_outside() {
        // L9: below the forecast low (40) and above the forecast high (162).
        let s = demo_study();
        let bytes = render(&s, &facts_at("10"), NumberStyle::Comma);
        assert!(contains(
            &bytes,
            &en_with("pdf-price-below", &[("price", "10")])
        ));
        assert!(contains(
            &bytes,
            &en_with("pdf-bar-below", &[("price", "10")])
        ));
        let bytes = render(&s, &facts_at("500"), NumberStyle::Comma);
        assert!(contains(
            &bytes,
            &en_with("pdf-price-above", &[("price", "500")])
        ));
        assert!(contains(
            &bytes,
            &en_with("pdf-bar-above", &[("price", "500")])
        ));
        // Inside: the plain caption, no « outside » words.
        let bytes = render(&demo_study(), &demo_facts(), NumberStyle::Comma);
        assert!(contains(
            &bytes,
            &en_with("pdf-bar-price", &[("price", "80")])
        ));
        assert!(!contains(&bytes, "below the range") && !contains(&bytes, "above the range"));
    }

    #[test]
    fn a_chart_line_breaks_at_a_gap_and_at_a_non_plottable_value() {
        // M2 / L5: never bridged over a missing year, an absent value, a zero or a negative.
        let runs = plot_runs(&[
            (2016, Some(1.0)),
            (2015, Some(0.5)),
            (2017, Some(-1.0)), // negative: no place on a log scale
            (2018, Some(2.0)),
            (2019, Some(3.0)),
            // 2020 missing from the series
            (2021, Some(4.0)),
            (2022, None),
            (2023, Some(0.0)),
            (2024, Some(f64::NAN)),
        ]);
        assert_eq!(
            runs,
            vec![
                vec![(2015, 0.5), (2016, 1.0)],
                vec![(2018, 2.0), (2019, 3.0)],
                vec![(2021, 4.0)], // a lone point: kept, drawn as a dot
            ]
        );
        assert!(plot_runs(&[]).is_empty());
        assert!(plot_runs(&[(2020, Some(-2.0))]).is_empty());
    }

    #[test]
    fn the_first_year_is_not_drawn_on_the_frame_edge() {
        // L5: half a year of room at each end of the axis.
        // The chart's own domain helper, as `growth_chart` calls it.
        let (first, last) = (2015, 2024);
        let (origin, span) = year_domain(first, last);
        let x = |y: i32| year_x(f64::from(y), origin, span, 100.0, 300.0);
        assert!(
            x(first) > 100.0 + 5.0,
            "the first bar clears the left frame"
        );
        let end = last + FORECAST_HORIZON_YEARS as i32;
        assert!(
            x(end) < 400.0 - 5.0,
            "the horizon's end clears the right frame"
        );
    }

    #[test]
    fn a_figure_keeps_its_trailing_zeros_as_on_the_screen() {
        // L6: the screen spells `round_for_display` as is — « 141,00 », « 4,0 % ».
        let d = |s: &str| Some(rust_decimal::Decimal::from_str_exact(s).unwrap());
        assert_eq!(NumberStyle::Space.money(d("141.00")), "141,00");
        assert_eq!(NumberStyle::Comma.pct(d("4.00")), "4.0 %");
        assert_eq!(NumberStyle::Space.num(d("12.50")), "12,5");
        // Rounding still applies (never more places than the field's scale).
        assert_eq!(NumberStyle::Comma.money(d("1.23456")), "1.23");
    }

    #[test]
    fn a_block_that_fits_a_page_moves_whole_one_that_cannot_does_not() {
        // L10: the §3 block (heading, table, notes) is reserved as one when a page can hold it.
        let mut doc = Doc::new(english());
        doc.y = PAGE_H - BOTTOM - 100.0;
        doc.keep_together_if_it_fits(200.0);
        assert_eq!(doc.page_index(), 1, "moved whole to the next page");
        let mut doc = Doc::new(english());
        doc.y = PAGE_H - BOTTOM - 100.0;
        doc.keep_together_if_it_fits(PAGE_H);
        assert_eq!(
            doc.page_index(),
            0,
            "a block taller than a page is not chased"
        );
    }

    #[test]
    fn section_3_moves_whole_when_it_would_straddle_a_page_break() {
        // L10, end to end: §3 started where its heading and a few rows fit (the heading's own reserve)
        // but not the whole section — the section moves whole, nothing of it stays behind.
        let study = demo_study();
        let facts = demo_facts();
        let frame = crate::form::build_frame(&study, &facts).unwrap();
        let input = crate::study::StudyPdf {
            waiting_split: false,
            under_review: false,
            reread: None,
            study: &study,
            facts: &facts,
            numbers: NumberStyle::Comma,
            exchange: None,
            statement_currency: None,
            created_by: "Guy",
            created_on: jiff::civil::date(2026, 3, 9),
            state: &crate::study::StudyState::Draft,
            concerns: &[],
            setters: &std::collections::BTreeMap::new(),
            revision: 1,
            printed_on: jiff::civil::date(2026, 3, 12),
            unknown_zone: None,
            typed: &[],
            tags: None,
            suspicious: &[],
            separate_axes: false,
        };
        let mut doc = Doc::new(english());
        doc.y = PAGE_H - BOTTOM - (HEAD_FONT + 5.0 * LINE_H + 20.0);
        crate::study::section_3(&mut doc, &frame, &input, english());
        let pages = page_streams(&doc.finish());
        assert_eq!(pages.len(), 2);
        for part in [
            format!("3. {}", en("study-s3-title")),
            en("study-year"),
            en("study-average"),
        ] {
            assert!(!contains(&pages[0], &part), "left behind: {part}");
            assert!(contains(&pages[1], &part), "not with its section: {part}");
        }
    }

    #[test]
    fn a_price_in_another_currency_is_never_printed_as_the_studys() {
        let facts = MarketFacts {
            price: Some(price_fact("77.94", "USD")),
            trailing_eps: None,
        };
        let bytes = render(&demo_study(), &facts, NumberStyle::Space);
        // The verdict names the price with its own currency, as the screen does; the zoning,
        // in the study's currency, never places it.
        assert!(contains(&bytes, "77,94 USD"));
        assert!(!contains(&bytes, "77,94 CHF"));
        assert!(contains(&bytes, &en("pdf-price-absent")));
    }
}
