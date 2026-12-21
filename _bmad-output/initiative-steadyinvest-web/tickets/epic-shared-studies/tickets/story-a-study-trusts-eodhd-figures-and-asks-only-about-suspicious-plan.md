---
title: 'A study trusts EODHD figures and asks only about suspicious ones, over the last ten years'
type: feature
ticket: '10'
created: '2026-12-21'
status: built
baseline_revision: '04144b97692f342595880cf1965519e1a6a4afed'
route: full
route_source: auto
risk: high
review: none
review_source: pinned
lenses_ran: []
review_loop_iteration: 2
context:
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/method/ssg-method-spec-v1.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-123 to E03-REQ-143 (E03-REQ-123, E03-REQ-124, E03-REQ-125, E03-REQ-126, E03-REQ-127, E03-REQ-128, E03-REQ-129, E03-REQ-130, E03-REQ-131, E03-REQ-132, E03-REQ-133, E03-REQ-134, E03-REQ-135, E03-REQ-136, E03-REQ-137, E03-REQ-138, E03-REQ-139, E03-REQ-140, E03-REQ-141, E03-REQ-142, E03-REQ-143); INV-1, INV-4, INV-8; leftovers of the review of story 4.10.

**Problem:** On NESN.SW the study shows every year from 1987 and asks a member to check 112 EODHD figures one by one, without saying what to do; a figure typed by hand is barely visible.

**Approach:** `services` cuts the study to a ten-year window before the engine and every output; a pure plausibility module flags suspicious figures; an untagged figure that is not flagged counts as checked for the engine. The page gets a check panel and marks for typed figures; the chart and the PDF follow.

## Boundaries & Constraints

**Always:** INV-1 (a check flags, never changes a figure or a tag); INV-4 (pins keep every fact; nothing deleted); INV-8 (neutral EN/FR, catalogue only). Leftovers first, as their own commit. No request to EODHD; `Services::new` gets the stand-in or http://127.0.0.1:9; constructed fixtures named "constructed".

**Never:** story B (chart scale, axes, spacing, judgments beside values, help bubbles); an "all history" choice; a bulk check; a change to the frozen verdict format or the pins.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-123/124 | long history | prices 1987–2025, sales/EPS 1998–2025 | years 2016–2025 everywhere | — |
| E03-REQ-124 | short statements | prices 1987–2025, sales/EPS 2018–2025 | years 2018–2025 | — |
| E03-REQ-125 | gap | nothing in 2021 | row 2021 all missing; chart gap | — |
| E03-REQ-127 | old unchecked | a to-review figure in 2008 | no blocker | — |
| E03-REQ-129 | each check | −45 % sales; +60 % EPS; sign change; `does_not_add_up`; EPS gap; high<low | one flag each with reason | an absent previous value flags nothing |
| E03-REQ-130 | threshold | exactly 50 % / 50.01 % | not flagged / flagged | — |
| E03-REQ-131 | blockers | 1 suspicious + 1 to review | `suspicious`, `to_review`; refused | — |
| E03-REQ-136 | missing Exact | EPS 2021 missing between 2020 and 2022 | year 2021 excluded (judgment) | — |
| E03-REQ-143 | rights | read-only / no lock | refused, nothing written | 403 / lock refusal |

</frozen-after-approval>

## Code Map

- `crates/services/src/studies.rs` -- `years()` (all pinned years → YearView), `cell()` (tag → Review), `engine_study()`; window and effective trust go here.
- `crates/services/src/plausibility.rs` (new) -- pure checks over the window's YearViews + stored interims.
- `crates/services/src/validation.rs` -- `Blocker::Unchecked` → `Suspicious {figure, year}`; built from the flags, not from open gates.
- `crates/services/src/form.rs` -- `cell_json` (+ `suspicious` reason, `replaces`), `chart()` (+ typed flags), `study_json` (+ `typed` list).
- `crates/store/src/studies.rs` -- `StoredStudy` gains `interims` (latest revision, `updates::interims`).
- `crates/services/src/pdf.rs`, `crates/report/src/{lib,study,pdf}.rs` -- `StudyPdf.typed`; annex mark ✎ (ZapfDingbats a15, 0x2E, 911) and a "typed by hand" line.
- `web/src/routes/studies/[id]/+page.svelte` -- table marks, check panel, summary line, N/Space; `web/src/lib/verdict.ts` blocker items; `web/src/lib/commands.ts` types; `GrowthChart.svelte` gaps + typed shape.
- `locales/{en,fr}/{app,report}.ftl`, `docs/manual/*-manual.tex` -- texts and the 50 % constant.
- Tests: `crates/services/tests/{validation,studies,entry}.rs`, `crates/server/tests/http.rs`, `crates/report` unit tests, `web/tests/unit`, `web/tests/browser/{validation,entry}.test.ts`.

## Tasks & Acceptance

**Execution:**
- [x] leftovers: `web/src/lib/follow.ts` `watchRuns`, watchlist watch kept; `updates.test.ts` starts read once settled.
- [x] `crates/store/src/studies.rs` -- load interims into `StoredStudy`.
- [x] `crates/services/src/studies.rs` -- `window()` inside `years()` (gap rows); effective review in `engine_study`.
- [x] `crates/services/src/plausibility.rs` -- checks + unit tests.
- [x] `crates/services/src/validation.rs`, `form.rs` -- blockers and JSON.
- [x] report/pdf -- typed marks and authors.
- [x] web -- panel, marks, summary line, chart, catalogue, unit and browser tests.
- [x] manuals EN/FR.

**Acceptance Criteria:**
- E03-REQ-127: WHEN the window drops years, the epic-1 reference cases shall give the same results (they hold 4–6 years).
- E03-REQ-128: WHEN a fetched study has no flagged figure, the blockers shall hold no figure item.

## Implementation Notes

- Implemented in this session, not by a subagent (step 3): the machine allows one cargo command at a time on the shared target, which a second agent could not respect.
- Review `none` (pinned by the lead, who runs the independent review).
- The year under way, which has prices before statements, follows the window as it is (no gap row between): it holds no sales or EPS, takes no part in a calculation, and keeps the place where its figures are typed (services `studies.rs`, test `entry.rs`).
- `verdict-reason-to-review` keeps "figures not checked": it now names suspicious or to-review figures only.
- Phones have no entry controls (E03-REQ-116): the panel is placed outside the sticky toolbar and is a single column; the browser test covers it at desktop width only.
- PDF ✎ is ZapfDingbats a15 (0x2E); the manual uses `\siTyped` (pifont `\ding{46}`), TeX Gyre Heros lacking U+270E.
- Constructed fixtures (review pass added PERI.SW, MOVE.SW in `statements.rs`, stand-in TENY.SW): `trusted.rs` LONG.SW, GAP.SW, RIGHTS.SW; `validation.rs` BLOCK.SW with EPS 2022 = 9; plausibility unit years; report test `a_typed_figure_is_marked_and_its_author_named`; browser: Example Hand AG EPS 2024 = 2,5 (−52,8 %).

## Plan Change Log

## Review Triage Log

Pass 1 (2026-12-21, independent reviews run by the lead on 0c797a1), all accepted and fixed:
- Important: focus lost after the last « Exact » → focus on « none left » (verdict browser test).
- PDF: « ! » for a suspicious figure not checked yet; legend « no other mark: from EODHD, no suspicion » (report test).
- Interim periods: only those first seen by the revision read (store `interims_of(seen_by)`); counted for the published fiscal year covering them (new column `fiscal_year`, migration 0019; ingestion test with a June year end; services test `interim_periods_count_from_the_revision_that_reads_them`).
- Chart: hollow shape of each series (□ sales, ○ EPS, ▯ price), legend; screens document amended.
- Top line: beyond 5, count and « See the list » disclosure.
- Tooltip: fixed outside the scrolling table, Escape closes it (entry and verdict browser tests).
- Panel: « Still unusual… » after a correction still flagged; heading described by the reason.
- Tint: neutral grey #e7e5e4 instead of amber.
- E03-REQ-137: phone not applicable (E03-REQ-116), story and epic amended.
- Tests added: browser `window.test.ts` (constructed TENY.SW: 2015–2024, empty 2021 row), N to the suspicious figure, « Exact » on a missing figure; services `the_window_moves_only_when_a_member_applies_a_new_year` (MOVE.SW).

Pass 2 (2026-12-21, lead's final check of e1d881c):
- Important, lead decision: a figure typed before the ten years was stored, pinned and never seen. The server now refuses it, `outside_window` (« Only the last ten fiscal years are studied; this year is before them. »). Sales and EPS may still go back to ten years before the window's end, since they move its start; other figures, not before the window's first year; a later year is accepted and moves the window. « Add a year » offers no year before `first_year` and says why beside its button. Typed facts already outside the window are listed on the typed line as « outside the ten years, not used ». Tests: `trusted.rs` (refusal of 2003, listing of 24 typed facts outside), unit `figures.test.ts`, browser `window.test.ts`.
- Minor: a scroll closes the typed-figure tooltip shown under the pointer; one shown by the focus follows its cell (the browser scrolls a focused cell into view, which would otherwise close it at once).

## Design Notes

Ten-year decisions (spec §1 "usable years of the last ten fiscal years", §3 "last 5 usable years"; NAIC form = 10 columns):
- trend lines: window (already ≤10 years from the latest usable year; now never outside the window);
- §3 P/E, payout, yield averages and option (b)/(c)/(d): last 5 usable years inside the window (NAIC §3 = the last 5 years of the form);
- §2 averages: last 5 usable years inside the window; per-year rows: window;
- 5-complete-years rule (low confidence): counted inside the window (the form has 10 years: fewer than 5 usable among them is low confidence);
- excluded years: apply inside the window; one outside it stays stored and has no effect;
- verdict year gates: window (an old unchecked year no longer blocks);
- chart series and horizon: window; PDF §2 already 10, annex: window.

Window = [max(first year with sales or EPS, end − 9), end], end = latest year with sales or EPS; without any such year, the last 10 years that hold a figure. Gap years inside are rows with no cells; later years holding prices only (the year under way) follow as they are.

Trust: tag `validated` → ✓; `to_review` → ?; none → ✓ unless flagged, then none (gate open). Typed figures follow the same rule.

Checks (constants in `plausibility.rs`): `SUSPICIOUS_CHANGE_PCT = 50` (strictly above); compare with the previous year of the window that has the figure, previous ≠ 0; EPS sign change (strict signs) wins over the change; interim `does_not_add_up` flags sales and EPS of the published fiscal year whose closing covers it (stored `fiscal_year`), counting only periods first seen by the revision read; sales/EPS missing between two present years of the window, unless the year is excluded; high < low flags the high. No EPS vs net income/shares: yearly EPS is computed from them (AD-4).

## Verification

**Commands:**
- `cargo test -p steadyinvest-services --test validation --test studies --test entry -- --test-threads=4` -- green
- `cargo test -p steadyinvest-report` and `-p steadyinvest-core` (golden) -- green
- `cd web && npm run check && npm test` -- green
- full `cargo test --all -- --test-threads=4`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` once at the end
- browser tests: CI (image build)
