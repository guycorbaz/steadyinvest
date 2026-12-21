---
title: 'The study page reads clearly and is worked on in one place'
type: feature
ticket: '11'
created: '2026-12-21'
status: in-progress
baseline_revision: 'c2f3969'
route: full
route_source: auto
risk: medium
review: none
review_source: pinned
lenses_ran: []
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/method/ssg-method-spec-v1.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-144, E03-REQ-145, E03-REQ-146, E03-REQ-147, E03-REQ-148, E03-REQ-149, E03-REQ-150, E03-REQ-151, E03-REQ-152, E03-REQ-153, E03-REQ-154, E03-REQ-155, E03-REQ-156, E03-REQ-157, E03-REQ-158; INV-1, INV-5, INV-8.

**Problem:** On NESN.SW the growth chart puts sales in raw currency, EPS and prices on one axis of eleven decades: flat curves, colliding labels, no growth lines. The judgments sit far from the values they need, and no field says what it means. A split browser test fails now and then.

**Approach:** The server sends the chart's sales in millions and the latest values of each line; the page fits each axis to what it draws on NAIC 1-2-5 ticks, thins colliding labels, and offers one axis or separate axes saved per member, also in the PDF. The judgments become a panel kept in view at desktop width with each judgment's reference values; a shared help control explains every field. The split test waits for the list read again.

## Boundaries & Constraints

**Always:** INV-1 (references and help never set a judgment); INV-5 (every figure from the server, the page places and formats); INV-8 (neutral EN/FR, catalogue only). Stored values and calculations in full units. No request to EODHD; `Services::new` gets the stand-in or http://127.0.0.1:9; constructed fixtures named "constructed".

**Never:** a change of the engine, the verdict, the frozen format or the window; the P/E chart's scale; the figures grid in millions (typing stays in published units).

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-144 | big sales | sales 9.1e10 | chart 91'000 (M), axis "Sales, millions"; facts unchanged | — |
| E03-REQ-145 | fit | values 3..110 | domain 2..200 | no positive value: no axis, "nothing to draw" |
| E03-REQ-146 | crowded ticks | 1-2-5 over 5 decades in 300 px | labels ≥ 12 px apart | — |
| E03-REQ-147 | choice | "separate", reload, other member | kept for self only; PDF two axes | unknown code → invalid request |
| E03-REQ-148 | equal slopes | sales span 0.3 dec., per-share 1.7 dec. | both axes 1.7 decades tall | — |
| E03-REQ-149 | drag on right | separate, EPS line dragged | value from the right axis | — |
| E03-REQ-157 | help | focus "?", Escape | shown, then hidden, focus kept | — |

</frozen-after-approval>

## Code Map

- `web/src/lib/chart.ts` -- `logDomain`/`logTicks` (whole decades) → add `fittedDomain`, `ticks125`, `thinned`, `sameDecades`, `yearStride`.
- `web/src/routes/studies/[id]/GrowthChart.svelte` -- one `domain` for all → `axes` (one or sales/per-share); in-plot series labels go; sr table inside an `sr-only` div (the visible caption bug).
- `web/src/routes/studies/[id]/+page.svelte` -- judgments `<section>` (l.1523) → panel beside the sections at `lg`, sticky under `--sticky-height`; references per judgment; `lineFields`; tooltip of 3.10 (l.750) as model for the help bubble.
- `web/src/lib/Help.svelte` (new) -- "?" disclosure, fixed bubble, Escape.
- `web/src/lib/commands.ts`, `session.svelte.ts` -- `chart_axes` on the member, `saveChartAxes`; `Figures.s1.latest`.
- `crates/services/src/form.rs` -- `chart()` sales in millions; `figures().s1.latest`.
- `crates/store/migrations/0020_chart_axes.sql`, `crates/store/src/accounts.rs`, `crates/services/src/accounts.rs`, `crates/server/src/routes.rs` (number-format pattern, l.87, 264, 983).
- `crates/report/src/pdf.rs` `growth_chart` (l.849, per-series scales) → one shared grid or two graduated axes; `millions_shown` made public; `crates/report/src/study.rs` `StudyPdf.separate_axes`; `crates/services/src/pdf.rs`.
- `locales/{en,fr}/{app,report}.ftl`, `docs/manual/*-manual.tex`.
- `docker/eodhd-stand-in/{fundamentals,eod,splits}/CNSTR.SW` (constructed, Nestlé-like magnitudes).
- `web/tests/browser/splits.test.ts` l.108 -- strict locator read right after the message, before the read.

## Tasks & Acceptance

**Execution:**
- [ ] `web/tests/browser/splits.test.ts` -- wait for one waiting split, then its text -- E03-REQ-158.
- [ ] server: migration, store, services, route, JSON (`chart_axes`, millions, `latest`) + tests (services, http).
- [ ] report: axes by choice, millions, label gap + tests.
- [ ] web: chart.ts + unit tests; GrowthChart; axis choice; Help; judgments panel with references; spacing; catalogue.
- [ ] stand-in CNSTR.SW; browser tests `readable.test.ts` (chart boxes, both axes, right-axis drag, references, help by keyboard and Escape, 390 px).
- [ ] manuals EN/FR; screens document amended.

**Acceptance Criteria:**
- E03-REQ-144: WHEN a study is read, the JSON facts shall keep full units and only `chart` shall hold sales in millions.
- E03-REQ-154: WHILE the page scrolls at desktop width, the judgments panel shall stay within the viewport.

## Implementation Notes

## Plan Change Log

## Review Triage Log

## Design Notes

- Millions: the server, exact (`millions_shown` of the PDF: two decimals, a non-zero never "0"). Only the chart JSON and the PDF chart; the grid keeps published units, where members type (the owner's point names the chart's files; "the table" read as the chart's table).
- Axis: `fittedDomain` = [largest 1-2-5 ≤ min, smallest 1-2-5 ≥ max]; one axis fits sales (M), EPS, prices, projections and the fan; separate: sales + sales projection left, the rest right; `sameDecades` widens the shorter in log space, centred, so a decade has one height. Labels thinned bottom-up with a 12-unit gap; lines for every tick, labelled ones darker.
- Default "One axis" (NAIC single grid). Choice saved like the number format (members column), applies to page and PDF.
- Sticky panel, not in-section: the judgments stay one keyboard sequence and one target for "Before validating", review rows and details; sections fold and are hidden on a phone; at `lg` a right column `position: sticky; top: var(--sticky-height)`, `max-height` of the viewport, own scroll. Below `lg` it stays in the flow above the sections, as now.
- References per judgment (server values only): growths → historical growth, latest value (year), value at the horizon (chart projection, "proposed" when not judged); high/low EPS → latest EPS, projected EPS at the horizon, trailing EPS; high/low P/E → §3 average and its five yearly values; option → value of (a)–(d) beside each choice; severe low → §3 low prices and (c); dividend → §3 dividends and (d).
- Help: 7 yearly figures, 11 judgments, the axis choice; `help-*` keys; ranges only where the method states one (EPS warning above 20 %, spread 25 %).

## Verification

**Commands:**
- `cargo test -p steadyinvest-services --test studies -- --test-threads=4`, `-p steadyinvest-server --test http`, `-p steadyinvest-report` -- green
- `cargo test -p steadyinvest-core` (golden) -- green
- `cd web && npm run check && npm test` -- green
- full `cargo test --all -- --test-threads=4`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` at the end
- browser tests: CI (image build)
