---
title: "A member moves the judgment lines on the semi-log chart"
type: feature
ticket: 6
created: '2026-12-18'
status: built
baseline_revision: '3e61131a508d96564ef260064cc1a69728194e91'
route: full
route_source: auto
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-83, E03-REQ-84, E03-REQ-85, E03-REQ-86, E03-REQ-87, E03-REQ-88, E03-REQ-89, E03-REQ-90; INV-1, INV-5, INV-8; story 4 (activity signal on a drag), story 5 (`announce()` seam).

**Problem:** The study shows the growth and P/E judgments only as fields; the SSG section 1 chart (semi-log sales, earnings and prices with the projection) is missing, and no line can be moved by hand.

**Approach:** The server adds a `chart` block from the same engine frame (canonical series, horizon, each growth projection from the line's last kept year, judged or proposed) and a preview command that calculates the study with one line judgment applied and stores nothing. The page draws two plain SVG charts: section 1 semi-log (sales, EPS, price bars, projections dashed, a dotted "Proposed" projection, a growth guide fan, draggable sales and EPS growth lines) and section 3 P/E (yearly high and low P/E, their averages, draggable high and low P/E lines). While a line moves, the page previews one request at a time, the last value last; on drag end (or after arrow keys settle) it stores the value through the existing entry path and announces the verdict once.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-5 (Exact amounts), INV-8 (Neutral wording). A judgment is stored only by the lock holder's entry (lock, version, author, basis); a preview stores nothing and needs the lock and the current version (INV-3, AD-8). The server calculates every figure (AD-10); the browser uses floating point only to place points and to turn a pointer position into a typed value at the line's step. Every text in both catalogues, wording test passing. Saturated colour stays on the zones only; lines differ by weight and dash.

**Never:** validation, blockers, refusal of a proposed value (3.7); notes, history, narrow-screen layout (3.8); PDF chart (3.9); a chart library; storing intermediate drag values; a call to the real EODHD service.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-83, E03-REQ-89 | Study with years | Five typed years | SVG semi-log chart (sales, EPS, high–low price bars); a table of the same values for screen readers; P/E chart and its table | No usable year → chart says there is nothing to draw |
| E03-REQ-84 | Growth not judged, line exists | `chart.sales.proposed = true` | Dotted projection labelled "Proposed" | No line → no projection, the reason stays beside the field |
| E03-REQ-85, E03-REQ-87 | Drag the high P/E line fast | Many pointer moves | Field and line show the same value; at most one preview open; last value previewed and stored last | `no_lock` → poll, page says it; `stale_version` → read again |
| E03-REQ-86, INV-1 | Drag the EPS growth line | Proposal shown, value 9.3 on release | Judgment 9.3 with the member's basis; preview alone adds no revision | Preview without lock → `no_lock`, nothing written |
| E03-REQ-88 | Focus a line, arrow keys | 3 × ArrowUp | +0.3 (step 0.1), stored once the keys settle or focus leaves | — |
| E03-REQ-90 | Drag ends | Verdict changes | `#verdict-announced` says it once, not during the drag | Unchanged verdict → nothing said |
| Story 4 | Drag with no other input | Pointer moves | `signal()` called (at most every 30 s) | — |

</frozen-after-approval>

## Code Map

- `crates/report/src/form.rs` -- `build_frame` gives `StudyFrame.series` (canonical years, usability): the chart's series, same frame as the verdict. Do not change.
- `crates/core` -- `ssg::project`, `TrendLine::{last_year,value_in}`, `method::FORECAST_HORIZON_YEARS`: reuse; core untouched.
- `crates/services/src/studies.rs` -- `figures()` returns `(outputs, integrity)`: add the series; `StudyView` gains `series`; split `study()` so that a preview builds a view from a changed judgment.
- `crates/services/src/form.rs` -- `study_json`: add top-level `chart` {`series`, `horizon`, `sales`, `eps`}; projection from `line.value_in(last_year)` to horizon, `project(...)` when judged, `value_in(horizon)` when proposed.
- `crates/services/src/entry.rs` -- `change()` gives the new judgment; add `Services::preview` (holds + change, no write), only `Entry::Judgment` on the four line fields.
- `crates/server/src/routes.rs` -- `POST /studies/{id}/preview` (Change body); `crates/server/tests/http.rs` levels list.
- `web/src/lib/commands.ts` (types `Chart`, `preview`), `web/src/lib/chart.ts` (new: log scale, ticks, value from pointer, step), `web/src/routes/studies/[id]/{GrowthChart.svelte,PeChart.svelte}` (new), `+page.svelte` (preview queue, `shown` study, settle, signal, announce), `locales/{en,fr}/app.ftl`.
- Tests: `crates/services/tests/chart.rs` (new), `web/tests/unit/chart.test.ts` (new), `web/tests/browser/chart.test.ts` (new) after `verdict` in `docker/test-image.sh`.

## Tasks & Acceptance

**Execution:**
- [x] `crates/services/src/{studies.rs,form.rs}` -- series + projections in `chart` -- E03-REQ-83, 84 data from one frame.
- [x] `crates/services/src/entry.rs`, `crates/server/src/routes.rs`, `crates/server/tests/http.rs` -- preview command -- E03-REQ-87 without storing (INV-1).
- [x] `crates/services/tests/chart.rs` -- chart block, projection judged/proposed, preview stores nothing, needs lock and version, then a judgment entry replaces the proposal with the member's basis (E03-REQ-86).
- [x] `web/src/lib/chart.ts`, `web/tests/unit/chart.test.ts` -- scale, ticks, pointer → stepped value.
- [x] `web/src/routes/studies/[id]/{GrowthChart,PeChart}.svelte`, `+page.svelte`, `locales/*` -- charts, tables, sliders, fields, preview queue, settle, signal, announce.
- [x] `web/tests/browser/chart.test.ts`, `docker/test-image.sh` -- drag with the mouse, arrow keys, typed value, one request at a time, tables, signal after 30 s, axe; screenshots when `STEADYINVEST_SCREENS` is set.
- [x] Screens document + user manual -- the decisions below (checklist §8).

**Acceptance Criteria:**
- WHILE a line moves, the page shall keep at most one preview or entry request open, and the value stored shall be the last one shown.
- WHEN a preview is answered, the server shall have added no revision.
- WHEN a line has focus, each arrow key shall move it by one step (0.1), and the same value shall show in its field.

## Implementation Notes

- Implemented directly in this session (the lead's rule: no subagent), on `feat/semi-log-chart`, commits per layer.
- `services::studies::figures()` now returns a `Figures` struct (outputs, integrity, and `frame.series`, the canonical years of the same `build_frame`); `study()` is split so that `view(member, stored, judgment, typed_currency)` builds a `StudyView` from any judgment. `Accept` uses the new struct; engine and golden cases untouched.
- `services::form::chart`: `{series[{year,usable,sales,eps,high_price,low_price}], horizon, sales, eps}`; a projection runs from `line.value_in(line.last_year())` to the horizon (latest usable year + 5), with `ssg::project` at the judged growth (as `projected_eps` does) or `value_in(horizon)` while proposed, `proposed: true`. Values are rounded for display like the cells.
- `Services::preview` (`POST /studies/{id}/preview`, studies level, lock + version): only `Entry::Judgment` with a value on `judged_avg_high_pe`, `judged_avg_low_pe`, `projected_sales_growth_pct`, `projected_eps_growth_pct`; it reuses `change()` and `view()` and writes nothing (the only write is the existing idle release of a read).
- Web: `#lib/chart.ts` (log and linear domains, ticks, `snap`/`stepped` at 0.1, `growthAt`/`valueAt` for placing), `LineHandle.svelte` (SVG `role="slider"`, pointer capture, arrow keys, settle on release, 800 ms after keys, or blur), `GrowthChart.svelte` (semi-log, price bars, history with marks, projections dashed or dotted "Proposed", 5–30 % fan, labels), `PeChart.svelte` (linear, yearly high/low P/E, averages, judged lines; unset at the average, hollow). Each chart has an `sr-only` table with a caption; the page renders labelled fields under each chart (`… , line`). The page shows `preview ?? study`; `moveLine` calls `signal()` and runs one preview at a time (`flight`, `nextMove`, `generation`); `settleLine` waits for the preview in flight, then `save()` (the ordinary entry), whose `send` announces the verdict once.
- After the independent review: an unset or proposed line clicked without a move stores nothing; no handles below 40rem (fields stay; the phone view is story 3.8).
- The scale of a chart comes from the stored study, not the preview, so the axis never moves under the pointer.
- Screens document (section 4, "Proposed projection") and user manual ("The charts and their lines") carry the decisions.

## Plan Change Log

## Review Triage Log

Lens `quick` run as a self-review by inspection of the diff since the baseline (the lead's rule for this run: no sub-subagent); an independent review is left to the lead. 6 findings: high 0, medium 1, low 3, false 2; 4 patched, 0 deferred.

| # | Finding | Verdict | Route | Evidence / handling |
|---|---------|---------|-------|---------------------|
| 1 | A dragged value whose entry is refused (server unreachable) went back to the stored value while "Retry" would still save the dragged one: field and Retry disagree (E03-REQ-37, 85) | medium | patch | `settleLine` keeps `moving` on failure; `save()` clears it once the same value is stored, by release or Retry |
| 2 | A key move pending (800 ms) when the line goes away (editing finished) would still send an entry | low | patch | `LineHandle` clears its timer on destroy |
| 3 | Image test run 1: the high P/E knob lay below the window, so the drag hit nothing | low | patch | The test scrolls the knob to the middle first (also clear of the sticky verdict bar); run 2 passed |
| 4 | Projection and fan labels ran out of the chart and over each other (screenshot) | low | patch | Labels above the end of each line, anchored end; fan labelled at 10/20/30 % only, inside the chart |
| 5 | Two requests could be open at once at release (preview in flight + entry) | false | reject | `settleLine` awaits `flight` before `save`; the browser test counts at most one open preview with a 150 ms delay |
| 6 | The preview can change the stored judgment (INV-1) | false | reject | `preview` never calls `store`; `chart.rs` counts revisions before and after previews and reads the judgments back empty |

Independent review of PR #318 (lead session, 2026-12-18): 1 important, 5 minor; all fixed on the branch.

| # | Finding | Verdict | Route | Evidence / handling |
|---|---------|---------|-------|---------------------|
| R1 | A click with a little jitter on an unset P/E line or a proposed growth stored the average or the proposal without a real move (AD-6, INV-1) | high | patch | `LineHandle.move` ignores the value already shown, set or not; browser test: the "not set" low P/E knob pressed and released, no `/entries` request, still "non fixé" |
| R2 | `moving` cleared only when the saved value equalled it | low | patch | `save()` clears it on any saved judgment of that field |
| R3 | `stale_version` → `read()` dropped an unsaved moved value | low | patch | `read()` drops the preview and keeps `moving` (`dropPreview(true)`) |
| R4 | `settleLine` dropped the preview of another line moved meanwhile | low | patch | Preview dropped only when nothing moves or the settled line moves |
| R5 | "announced once" not counted | low | patch | Browser test records each text of `#verdict-announced`: none during the drag, exactly one after |
| R6 | Lines draggable on a phone (screens §3) | low | patch | `LineHandle` draws no handle below 40rem; fields stay; browser test at 500 px |

## Design Notes

- Decision (lead's mandate): a drag never stores intermediate values. Moves are previewed by `POST /studies/{id}/preview` (lock + version, the four line judgments only, nothing written); the value is stored once, by the ordinary `judgment` entry, on pointer release, after arrow keys rest 800 ms, or when the focused line loses focus.
- Decision: two charts. Section 1 (semi-log, NAIC form): sales, EPS, a high–low bar per year; each growth projection dashed from the line's value in its last kept year to the horizon (latest usable year + 5), dotted and labelled "Proposed" while the growth is not judged; a 5–30 % guide fan from the EPS start. Section 3: yearly high and low P/E, their averages (thin dashed, "Average"), the judged high and low P/E as draggable lines. An unset P/E line sits at the average, drawn hollow "not set", and nothing is stored until it is moved.
- Steps: growth 0.1 % a year, P/E 0.1. The browser turns a pointer position into a value at that step: growth `((y/from)^(1/years) − 1) × 100`, P/E the axis value. That is the member's input, as typed; every figure shown comes back from the server.
- The page shows `preview ?? study`; a preview older than the last stored entry is dropped (generation counter). The judgment fields stay as they are; each chart has its own labelled fields ("High P/E line"…) so that drag and type sit together.

## Verification

**Verification record (2026-12-18):**
- `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cargo test --workspace --locked` -- all pass, golden cases unchanged (core untouched); new: services `chart` 2 (chart block judged and proposed; preview stores nothing, lock, level, version, lines only, then the entry judges with Bob's basis), server levels list with `/preview`
- `npm run check` 0 warnings; `npm test` 21 pass (chart helpers 6; no sentence in markup)
- `docker build … e3s6 && STEADYINVEST_PORT=18236 docker/test-image.sh e3s6` -- "All checks passed" with `chart.test.ts` (tables of both charts, dotted "Proposé", no slider without the lock, 4 sliders while editing, high P/E dragged fast with previews delayed 150 ms: at most one open, field = line, nothing said during the drag, said once after, stored value = last shown; sales growth dragged: Anna's judgment in place of the proposal; three ArrowUp = +0.3 stored once; typed low P/E moves the line; an activity signal after 31 s; axe twice). Screenshots taken in the scratchpad for the UX review, not committed. Image removed. No EODHD request.

**Commands:**
- `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target cargo test --workspace --locked` -- all pass, golden cases unchanged
- `cd web && npm run check && npm test` -- pass
- `docker build -q -f docker/Dockerfile -t gcorbaz/steadyinvest:e3s6 . && STEADYINVEST_PORT=18236 docker/test-image.sh e3s6` -- "All checks passed", then remove the image
