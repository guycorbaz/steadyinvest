---
title: "A member validates a study and compares with the validation"
type: feature
ticket: 7
created: '2026-12-18'
status: built
baseline_revision: '6aff63bf8c79700482e653139135a038694f9961'
route: full
route_source: auto
risk: high
review: quick
review_source: pinned
lenses_ran: [quick-self]
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-91, E03-REQ-92, E03-REQ-93, E03-REQ-94, E03-REQ-95, E03-REQ-96, E03-REQ-97, E03-REQ-98, E03-REQ-99, E03-REQ-100, E03-REQ-101, E03-REQ-102, E03-REQ-103, E03-REQ-104, E03-REQ-105; INV-1, INV-3, INV-4, INV-5, INV-8; columns of E03-REQ-13 and E03-REQ-20 left "—" by stories 3.1 and 3.2; deferred-work item "typed figures in another currency" (a fit for 3.7 blockers).

**Problem:** Every study is a draft for ever: nothing can be validated, the state, zone, ratio, last validation and editor of the lists stay "—", and nobody can see what changed since a validation.

**Approach:** `services` derives the blockers from the engine's open gates of the one frame (plus rationale, forecast-low inputs, few years, typed figures in another currency); `validate` refuses with them, or freezes the Full verdict through `report::form::freeze`, rounds its figures to 6 decimals and stores it in a new revision of kind `validation` (lock + version in the write transaction). The study answers its state (draft/validated/changed, from the judgments, rationale and pinned facts of the last validation), the band (zone, criterion, method version) and the comparison rows (tolerance 0.000001). The page shows the blocker panel and "Validate" in edit mode, the state in the bar, the band, "Compare with the validation", the four criteria, and fills the list and watchlist columns.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-3 (One editor), INV-4 (Nothing erased), INV-5 (Exact amounts), INV-8 (Neutral wording). A validation is an inserted revision (AD-9); the lock and version are checked in its write transaction (AD-8); the server calculates, the page shows (AD-10). Golden cases and the engine unchanged; only the stored figures of a validated verdict are rounded (6 decimals, half away from zero). Every text in both catalogues with the wording test. Rights in `services`. SQL only in `crates/store`.

**Never:** the band for parked data (epic-automatic-data); "Record a review" (epic-warnings-and-reviews); notes, their count, history (3.8, the notes column stays "—"); the PDF (3.9); a contract change; a call to the real EODHD service.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-91, E03-REQ-92 | Blocker panel | Holder; 3 cells to review, high EPS proposed, rationale empty | `blockers` lists each; page groups them, each item focuses its place; "Validate" disabled | Read-only readers see no panel |
| E03-REQ-93 | Unchecked cell | One load-bearing cell untagged / to review | `validation_blocked` (409) naming `unchecked`/`to_review` with figure and year; no revision | — |
| E03-REQ-94 | Proposed value | High EPS from the engine's line (`high_eps_source = proposed`) | refused, `proposed` | — |
| E03-REQ-95 | Empty judgment | Low P/E empty; rationale empty; option c without its low | refused, `empty_judgment` per field, `rationale` | — |
| E03-REQ-96 | Stale price | Price 8 days old | refused, `stale_price`; panel offers "Refresh price" and the typed price | — |
| E03-REQ-97 | No lock | Validate with another token / no lock | `no_lock`; nothing written | — |
| E03-REQ-98, E03-REQ-101 | Validate | Complete study | New revision `validation` with the frozen verdict; "Validated by Anna on dd.mm.yyyy"; state `validated` | — |
| E03-REQ-99, E03-REQ-100 | Rounding | Stored figures; present figure 1e-23 apart | ≤ 6 decimals stored; equal within 0.000001; stays validated, no band | — |
| E03-REQ-102 | Changed | Judgment changed; price only changed | `changed`; price alone leaves `validated` | — |
| E03-REQ-103, E03-REQ-104, E03-REQ-105 | Band, compare | Price moves the zone; judgment moves a criterion; small change | Band names zone / criterion for the first two only; compare rows give validated and present values, `differs` beyond tolerance | — |
| E03-REQ-20, E03-REQ-13 | Lists | After validation, while Anna edits | state, zone and ratio of the validation, its date, editor; notes "—"; watchlist zone of the validation | — |

</frozen-after-approval>

## Code Map

- `crates/store/migrations/0008_validation.sql` (new) -- table `study_validations (revision_id uuid PRIMARY KEY REFERENCES study_revisions, verdict jsonb NOT NULL)`; a history table: INSERT/SELECT only (rights test extended).
- `crates/store/src/studies.rs` -- `NewEntry.validation`; `add_entry` inserts it; `Validation {number, author, at, verdict, judgment, rationale, facts}` and `StoredStudy.validation` (latest revision with a validation); `studies()` lines gain latest state, validation, editor; `last_validations()` for the watchlist.
- `crates/report/src/frozen.rs` -- add `FIGURE_SCALE`, `rounded(&FrozenVerdict)`, `same_figure`, `differences(validated, present)`; reuse `form::freeze` and `form::verdict_record`. Do not change `same`/`causes`.
- `crates/services/src/studies.rs` -- `figures()` gains `now`, the open gates, low confidence and the rounded current record; `StudyView` gains `open_gates`, `record`, `validation`, `state`; `freeze()`; list lines with state, editor (idle-aware).
- `crates/services/src/validation.rs` (new) -- `Blocker`, `blockers(view)`, `Services::validate`, `changed()`.
- `crates/services/src/form.rs` -- JSON `state`, `blockers`, `validation {by, at, revision, differences, rows}`, `verdict.criteria`; `position(frozen)`.
- `crates/services/src/{lib.rs,provider.rs}` -- `Refusal::ValidationBlocked`; watchlist zone.
- `crates/server/src/{routes.rs,answers.rs}`, `tests/http.rs` -- `POST /studies/{id}/validation`; list and watchlist columns; code `validation_blocked` 409.
- `web/src/lib/{commands.ts,verdict.ts}`, `web/src/routes/studies/[id]/{+page.svelte,VerdictBar.svelte,Comparison.svelte (new)}`, `web/src/routes/{studies,watchlist}/+page.svelte`, `locales/{en,fr}/app.ftl`.
- Tests: `crates/report` unit tests, `crates/services/tests/validation.rs` (new), `web/tests/browser/validation.test.ts` (new) after `chart` in `docker/test-image.sh`; manual `docs/manual/user-manual.tex`; screens document (decisions).

## Tasks & Acceptance

**Execution:**
- [x] `crates/report/src/frozen.rs` -- rounding, tolerance, differences + unit tests (1e-23) -- E03-REQ-99, 100, 104.
- [x] `crates/store/{migrations/0008_validation.sql,src/studies.rs}` -- validation table, latest validation, list lines -- E03-REQ-98, 20.
- [x] `crates/services/src/{studies.rs,validation.rs,form.rs,lib.rs,provider.rs}` -- blockers, validate, state, band, rows, criteria, lists -- E03-REQ-91 to 105.
- [x] `crates/server/src/{routes.rs,answers.rs}`, `tests/http.rs` -- route, codes, columns.
- [x] `crates/services/tests/validation.rs` -- matrix rows; every golden case that its blockers allow is validated and stays validated with no band.
- [x] `web/...`, `locales/*` -- panel, Validate, state line, band, compare, criteria, lists.
- [x] `web/tests/browser/validation.test.ts`, `docker/test-image.sh` -- browser rows 91/92, 98/101, 102, 104/105, 20, 13; axe.
- [x] `docs/manual/user-manual.tex`, screens document -- decisions (checklist §8).

**Acceptance Criteria:**
- WHEN a validation is refused, the server shall add no revision.
- WHILE the study has a validation, the page shall offer "Compare with the validation" to every reader.
- The texts shall name zones as zones and state the criteria as facts, in both languages.

## Implementation Notes

- The validation is kept in a new history table `study_validations` (one row per validation revision) rather than a column: the store's backup test requires the latest migration to create a table, and a separate table keeps `study_revisions` unchanged. The rights test now also refuses UPDATE and DELETE on it.
- `figures()` takes `now` so that the price gate and the frozen record use the same clock as the validation.
- `golden_facts` moved to `crates/services/tests/common/mod.rs` so that the studies and the validation tests share it. Every golden case that nothing blocks is validated and stays validated with no band; g08 and g09 stay drafts by design (few years, typed currency).
- The bar says the state only once a validation exists; a draft is already said in the header ("Draft"), and two "Draft" texts broke an earlier test's locator.
- The comparison is its own component (`Comparison.svelte`), below the sticky verdict block, for every reader; section 4 lists the four criteria.
- `deferred-work.md`: the typed-currency item of story 3.3 is marked done by the `currency` blocker.

## Plan Change Log

## Review Triage Log

Review run by the implementing agent itself (the coordinator's brief forbade sub-subagents), reading the staged diff against the plan, the arch spine and the checklist.

| # | Finding | Verdict | Route | Evidence |
|---|---------|---------|-------|----------|
| 1 | Blockers are computed outside the write transaction: a concurrent change could slip in between. | false | rejected | `write` checks the lock and the version inside the transaction (AD-8); any change in between bumps the version and the validation is refused `stale_version`. |
| 2 | Undo after a validation could take back the validation. | false | rejected | `undo` only picks revisions of kind `entry`; a `validation` revision is never chosen. Undoing an earlier entry makes the study "changed", as intended. |
| 3 | The studies list runs two queries per study (latest state, last validation). | low | fixed after review | The independent review asked for it; see below. |
| 4 | The bar does not hatch a draft as screens §4 draws it. | medium | fixed after review | Lead decision: screens §4 as written; see the independent review below. |
| 5 | Browser test: the row locator `/^Cours /` matched the criterion row "Cours dans la zone d'achat". | low | patch | Fixed with an exact row-header filter; image test then passed. |
| 6 | Two "Brouillon" texts on a draft broke `studies.test.ts`. | low | patch | The bar's state line now shows only once a validation exists. |

**Independent review of PR #319 (lead session)** — no important defect; six minor, all fixed:

| # | Finding | Fix |
|---|---------|-----|
| R1 | `Store::studies` made about five queries per line. | Five queries in all: `DISTINCT ON` for the latest revisions, the latest validations and the open sessions, one read of the pinned facts by revision id. |
| R2 | A verdict not Full with no blocker gave `internal` (500). | Refused `validation_blocked` with `not_full` (texts EN/FR); the page reads the study again. |
| R3 | Without present figures the comparison was empty. | Differences `["zone"]`, every validated row beside `null` ("—"); unit test in `form.rs`. |
| R4 | Missing tests: undo after a validation, a new fact, a typed price in the list. | `undo_after_a_validation_keeps_the_validation`, `a_new_fact_changes_the_study_and_a_check_or_a_price_does_not`. |
| R5 | The blocker list was named twice to screen readers. | The `sr-only` paragraph is gone; the list keeps its `aria-label`. |
| R6 | Validating an unchanged validated study wrote another validation. | Blocker `already_validated`: "Validate" disabled, the server refuses; test `an_unchanged_validated_study_is_not_validated_again`. |

## Design Notes

- Blockers come from the engine's open gates of the same frame, so a refusal never contradicts the bar: year field `NotValidated` → `unchecked` or `to_review` by its tag, `Missing` → `missing`; judgment gate `Missing` → `empty_judgment`, `Proposed` → `proposed`; price `Missing` → `missing_price`, `Stale` → `stale_price`. Added: `rationale` empty; option c/d without its input → `empty_judgment`; `low_confidence` → `few_years` (the engine never freezes such a verdict); a typed yearly figure whose currency differs from the study's → `currency` (deferred-work decision: the member retypes it).
- Decision: a growth proposal blocks only when the verdict uses it (high EPS from the engine's line). A proposal beside a sales growth that the verdict does not use does not block.
- Validated vs changed (E03-REQ-102): the latest revision's judgments (value equality), rationale and pinned fact ids against those of the last validation. Tags, price and trailing EPS do not count. A later validation replaces the reference.
- The validation revision copies the state of the one before (judgments, basis, facts, tags) and adds `validation` = `FrozenVerdict` with figures rounded to 6 decimals; its author and time are the validator and the date. Undo never takes back a validation (it is not an entry).
- Band (E03-REQ-104): zone, each of the four criteria, method version, between the stored verdict and the present one (any integrity). Compare rows: position, price (`q.current_price`), ratio, relative value, appreciation, total return, forecast low/high and zone tops, criteria, method; `differs` beyond 0.000001.
- Colour (lead decision on the owner's mandate, after the independent review): screens §4 as written — full zone colour only for a Validated study whose every input is checked and fresh; Draft and Changed are hatched with "Provisional" and "not validated" / "changed since the validation" in text. Who validated it and when is said below the bar.
- A validated study that nothing changed since is blocked `already_validated`; a verdict that is not Full while no gate is open is refused `not_full` (the page reads the study again).
- Lists: zone and ratio of the last validation, its date, the open lock's holder within the idle time; notes `null`.

## Verification

**Record (2026-12-18):** `cargo test --workspace --locked` 54 suites ok, no failure (golden cases unchanged); `cargo fmt --all --check` clean; clippy `-D warnings` clean; `npm run check` 0 errors 0 warnings; `npm test` 26 passed; image test `e3s7` "All checks passed" (validation browser test included), image removed. No EODHD call: the local stand-in only.

**Commands:**
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target cargo test --workspace --locked` -- all pass, golden cases unchanged
- `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cd web && npm run check && npm test` -- pass (the web app has no `lint` script; CI runs check and test)
- `docker build -q -f docker/Dockerfile -t gcorbaz/steadyinvest:e3s7 . && STEADYINVEST_PORT=18237 docker/test-image.sh e3s7` -- "All checks passed", then remove the image
