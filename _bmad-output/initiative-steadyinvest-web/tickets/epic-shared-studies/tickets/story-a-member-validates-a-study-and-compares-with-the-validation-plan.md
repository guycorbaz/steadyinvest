---
title: "A member validates a study and compares with the validation"
type: feature
ticket: 7
created: '2026-12-18'
status: in-progress
baseline_revision: '6aff63bf8c79700482e653139135a038694f9961'
route: full
route_source: auto
risk: high
review: ''
review_source: ''
lenses_ran: []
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

- `crates/store/migrations/0008_validation.sql` (new) -- `study_revisions.validation jsonb` (NULL except kind `validation`). History table: INSERT only.
- `crates/store/src/studies.rs` -- `NewEntry.validation`; `add_entry` inserts it; `Validation {number, author, at, verdict, judgment, rationale, facts}` and `StoredStudy.validation` (latest revision with a validation); `studies()` lines gain latest state, validation, editor; `last_validations()` for the watchlist.
- `crates/report/src/frozen.rs` -- add `FIGURE_SCALE`, `rounded(&FrozenVerdict)`, `same_figure`, `differences(validated, present)`; reuse `form::freeze` and `form::verdict_record`. Do not change `same`/`causes`.
- `crates/services/src/studies.rs` -- `figures()` gains `now`, the open gates, low confidence and the rounded current record; `StudyView` gains `open_gates`, `record`, `validation`, `state`; `freeze()`; list lines with state, editor (idle-aware).
- `crates/services/src/validation.rs` (new) -- `Blocker`, `blockers(view)`, `Services::validate`, `changed()`.
- `crates/services/src/form.rs` -- JSON `state`, `blockers`, `validation {by, at, revision, differences, rows}`, `verdict.criteria`; `position(frozen)`.
- `crates/services/src/{lib.rs,provider.rs}` -- `Refusal::ValidationBlocked`; watchlist zone.
- `crates/server/src/{routes.rs,answers.rs}`, `tests/http.rs` -- `POST /studies/{id}/validation`; list and watchlist columns; code `validation_blocked` 409.
- `web/src/lib/{commands.ts,verdict.ts}`, `web/src/routes/studies/[id]/{+page.svelte,VerdictBar.svelte,Validation.svelte (new)}`, `web/src/routes/{studies,watchlist}/+page.svelte`, `locales/{en,fr}/app.ftl`.
- Tests: `crates/report` unit tests, `crates/services/tests/validation.rs` (new), `web/tests/browser/validation.test.ts` (new) after `chart` in `docker/test-image.sh`; manual `docs/manual/user-manual.tex`; screens document (decisions).

## Tasks & Acceptance

**Execution:**
- [ ] `crates/report/src/frozen.rs` -- rounding, tolerance, differences + unit tests (1e-23) -- E03-REQ-99, 100, 104.
- [ ] `crates/store/{migrations/0008_validation.sql,src/studies.rs}` -- validation column, latest validation, list lines -- E03-REQ-98, 20.
- [ ] `crates/services/src/{studies.rs,validation.rs,form.rs,lib.rs,provider.rs}` -- blockers, validate, state, band, rows, criteria, lists -- E03-REQ-91 to 105.
- [ ] `crates/server/src/{routes.rs,answers.rs}`, `tests/http.rs` -- route, codes, columns.
- [ ] `crates/services/tests/validation.rs` -- matrix rows; every golden case that its blockers allow is validated and stays validated with no band.
- [ ] `web/...`, `locales/*` -- panel, Validate, state line, band, compare, criteria, lists.
- [ ] `web/tests/browser/validation.test.ts`, `docker/test-image.sh` -- browser rows 91/92, 98/101, 102, 104/105, 20, 13; axe.
- [ ] `docs/manual/user-manual.tex`, screens document -- decisions (checklist §8).

**Acceptance Criteria:**
- WHEN a validation is refused, the server shall add no revision.
- WHILE the study has a validation, the page shall offer "Compare with the validation" to every reader.
- The texts shall name zones as zones and state the criteria as facts, in both languages.

## Implementation Notes

## Plan Change Log

## Review Triage Log

## Design Notes

- Blockers come from the engine's open gates of the same frame, so a refusal never contradicts the bar: year field `NotValidated` → `unchecked` or `to_review` by its tag, `Missing` → `missing`; judgment gate `Missing` → `empty_judgment`, `Proposed` → `proposed`; price `Missing` → `missing_price`, `Stale` → `stale_price`. Added: `rationale` empty; option c/d without its input → `empty_judgment`; `low_confidence` → `few_years` (the engine never freezes such a verdict); a typed yearly figure whose currency differs from the study's → `currency` (deferred-work decision: the member retypes it).
- Decision: a growth proposal blocks only when the verdict uses it (high EPS from the engine's line). A proposal beside a sales growth that the verdict does not use does not block.
- Validated vs changed (E03-REQ-102): the latest revision's judgments (value equality), rationale and pinned fact ids against those of the last validation. Tags, price and trailing EPS do not count. A later validation replaces the reference.
- The validation revision copies the state of the one before (judgments, basis, facts, tags) and adds `validation` = `FrozenVerdict` with figures rounded to 6 decimals; its author and time are the validator and the date. Undo never takes back a validation (it is not an entry).
- Band (E03-REQ-104): zone, each of the four criteria, method version, between the stored verdict and the present one (any integrity). Compare rows: position, price (`q.current_price`), ratio, relative value, appreciation, total return, forecast low/high and zone tops, criteria, method; `differs` beyond 0.000001.
- Colour: the bar keeps story 3.5's rule (full colour from integrity); the state is said in text beside it ("Validated by …", "Changed since the validation of …", "Draft"). Screens §4 shows a draft hatched; recorded for the owner (H3).
- Lists: zone and ratio of the last validation, its date, the open lock's holder within the idle time; notes `null`.

## Verification

**Commands:**
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target cargo test --workspace --locked` -- all pass, golden cases unchanged
- `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cd web && npm run check && npm run lint && npm test` -- pass
- `docker build -q -f docker/Dockerfile -t gcorbaz/steadyinvest:e3s7 . && STEADYINVEST_PORT=18237 docker/test-image.sh e3s7` -- "All checks passed", then remove the image
