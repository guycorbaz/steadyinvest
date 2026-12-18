---
title: "A member enters figures and judgments"
type: feature
ticket: 3
created: '2026-12-18'
status: in-progress
baseline_revision: '47deec755b8461c5439c754089a0b23abd875f1b'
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
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-31, E03-REQ-32, E03-REQ-33, E03-REQ-34, E03-REQ-35, E03-REQ-36, E03-REQ-37, E03-REQ-38, E03-REQ-39, E03-REQ-40, E03-REQ-41, E03-REQ-42, E03-REQ-43, E03-REQ-44, E03-REQ-45, E03-REQ-46, E03-REQ-47, E03-REQ-48, E03-REQ-49, E03-REQ-50, E03-REQ-51; INV-1, INV-3, INV-4, INV-5, INV-8; brought forward from story 4 by the lead session: E03-REQ-67 (undo); from deferred-work: the currency decision of 2026-12-18.

**Problem:** A study can be read but not changed: nobody can check a figure, type one, or set a judgment.

**Approach:** "Edit" opens an editing session (the lock, AD-8) with a token. Every confirmed entry is a command carrying the token and the expected version; `services` checks both in the write transaction, then the store adds one full revision with its author, the session, the entry's target, the cell tags and the basis of each judgment. The answer is the recalculated study. The page edits the form in place: confirmed entry, tri-state tags, "Next unchecked", judgment fields and details.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-3 (One editor), INV-4 (Nothing erased), INV-5 (Exact amounts), INV-8 (Neutral wording). Sessions, their ends, revisions and pinned facts are history (INSERT/SELECT only). SQL in `store`, rights and rules in `services`, figures from `core` as strings, codes not sentences, every text in both catalogues.

**Never:** holder band for others, end warning, idle release, second-tab "Edit here", administrator end, 5 s poll, "Show them" band (3.4); proposed projection, "Accept", verdict bar, zone names (3.5); charts (3.6); validation and blockers (3.7); notes, history panel (3.8); any bulk ✓; call the real EODHD service.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-31, E03-REQ-34 | Take the lock | No open session | Session row (member, start), token and version returned | Another holder → `study_locked {name}`; same member → old session ended `replaced`, new one |
| E03-REQ-32, INV-3 | Write without lock | No token, wrong token, ended session, other member | Refused, no row added | `no_lock` |
| E03-REQ-33 | Stale version | Two writes naming version n | First saved (n+1); second refused | `stale_version` |
| E03-REQ-35, E03-REQ-39 | Typed figure | sales 2024 = 12.5 | New fact (provider `member`, member, revision+1); revision pins it untagged | Bad number → `invalid_number` |
| E03-REQ-41, E03-REQ-43 | Tags | ✓ on a cell; clear ✓ | `validated`; cleared → `to_review` | Missing cell → `invalid_entry` |
| E03-REQ-44 | Typed price | 101.5 | Price fact of today, member as source; figures use it | — |
| E03-REQ-45 to 48, E03-REQ-50 | Judgments | each P/E, EPS, growth, option a–d with inputs, excluded year, rationale | Stored in the revision with basis {author, date, revision, method version} | Rationale too long → `rationale_too_long` |
| E03-REQ-49 | Recalculation | High P/E changed | Answer holds new forecast high, zones, ratio | — |
| E03-REQ-51 | Judgment details | Field set | Author, date, method version, the facts its revision used | Never set → empty details |
| E03-REQ-67 | Undo | Two entries, undo twice; new session; price entry | Each undo restores the state before the entry as a new revision; never crosses sessions; price not undone | `nothing_to_undo` |
| Currency decision | Empty EUR study, later fetch in CHF | Provider's currency used; page says so | — |
| INV-4 | App role UPDATE/DELETE on new tables | Refused | — |

</frozen-after-approval>

## Code Map

- `crates/store/migrations/0006_entry.sql` (new) -- `study_edit_sessions`, `study_edit_session_ends`; `study_revisions` + `session_id`, `target`, `undoes`, `basis jsonb`; `study_revision_facts` + `tag`.
- `crates/store/src/studies.rs` -- `insert_revision`, `create_study`, `study()`; add take/end lock, `add_entry` (checks token+version in the tx), `session_entries`, `revision_state`, `revision_facts`; `StoredStudy` gains tags, basis, editor, provider currencies. Lock: `securities::lock(symbol)`.
- `crates/contract/src/study.rs` -- `Judgment.excluded_years` (serde default, skipped when empty); 14 literals get `excluded_years: Vec::new()`. `crates/report/src/form.rs::to_judgment_inputs` maps it.
- `crates/services/src/{entry.rs (new),studies.rs,form.rs,lib.rs}` -- lock, entries, undo, details; tags into `Cell.review`; effective currency; JSON gains `version`, `editor`, `tags`, `judgments`, `typed_currency`.
- `crates/server/src/{routes.rs,answers.rs}`, `tests/http.rs` -- `/studies/{id}/lock`, `/lock/end`, `/entries`, `/undo`, `/judgments/{field}`; codes; levels list.
- `web/src/lib/{commands.ts,decimal.ts (new)}`, `web/src/routes/studies/[id]/{+page.svelte,Entry.svelte (new)}`, `locales/*/app.ftl`, `web/tests/unit/decimal.test.ts`, `web/tests/browser/entry.test.ts`, `docker/test-image.sh`.

## Tasks & Acceptance

**Execution:**
- [ ] `contract`/`report` -- excluded years carried to the engine.
- [ ] `store` -- migration 0006, lock, entry write, state reads; rights test lists the new tables.
- [ ] `services` -- entry rules, undo, details, currency; tests per matrix row, restart, 200 random entries replayed.
- [ ] `server` -- routes and codes; levels test.
- [ ] `web` -- edit mode, Entry component, tags and N/Space, judgment fields and details, undo, status line; decimal parser unit test; browser test in the image test; catalogue EN/FR.

**Acceptance Criteria:**
- WHEN the server restarts after entries, every confirmed entry shall be present with its author.
- WHEN 200 random entries are replayed, the latest revision shall equal the state rebuilt from the entries.
- The page shall offer no action that sets ✓ on more than one cell.

## Implementation Notes

## Plan Change Log

## Review Triage Log

## Design Notes

- A revision is a full snapshot (judgment JSON, rationale, basis, pinned facts with tags). Entry targets: `fact:<kind>:<year>`, `tag:<kind>:<year>`, `judgment:<field>`, `forecast_low_option`, `excluded_years`, `rationale`, `price`.
- Basis (E03-REQ-50): `{field: {author_id, author, at, revision, method_version}}`; starting facts = the facts pinned by that revision. Undo restores the basis with the state.
- Undo: the latest entry of the caller's open session that is not an undo, not undone and not `price`; the new revision copies revision n−1 (LIFO keeps this exact) and names `undoes = n`.
- Typed yearly fact currency: statement currency, else quote. Clearing a typed cell unpins it (cell missing). An unchanged value adds nothing.
- Space toggles: not ✓ → ✓; ✓ → `to_review`. N skips missing cells.
- The page normalises "12,5", "12.5", "1'234.5" to "1234.5" before sending; the server takes `-?\d+(\.\d+)?` only.
- Token kept in `sessionStorage` per study, so a reload keeps editing.

## Verification

**Commands:**
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target cargo test --workspace --locked` -- all pass
- `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cd web && npm run check && npm test` -- pass
- `docker build -q -f docker/Dockerfile -t gcorbaz/steadyinvest:e3s3 . && STEADYINVEST_PORT=18233 docker/test-image.sh e3s3` -- "All checks passed"
