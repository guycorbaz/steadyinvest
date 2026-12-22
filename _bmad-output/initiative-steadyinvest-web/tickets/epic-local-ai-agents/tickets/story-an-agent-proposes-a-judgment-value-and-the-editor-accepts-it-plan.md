---
title: 'An agent proposes a judgment value, and the editor accepts it under the lock'
type: feature
ticket: '5'
created: '2026-12-22'
status: in-review
baseline_revision: 'bf840cc7c97f488b2f78a9290fcfc5f89a81a696'
route: full
route_source: auto
risk: high
review: none
review_source: pinned
lenses_ran: []
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E07-REQ-65, E07-REQ-66, E07-REQ-67, E07-REQ-68, E07-REQ-69, E07-REQ-70, E07-REQ-71, E07-REQ-72, E07-REQ-73, E07-REQ-74, E07-REQ-75, E07-REQ-76; INV-1, INV-3, INV-4, INV-8, INV-13.

**Problem:** An agent can propose a company but not a value for a study's judgment; a member who wants the agent's estimate of a P/E or an EPS must copy it by hand, and nothing records where it came from.

**Approach:** A third agent function `propose_judgment` (one of the eight numeric judgments, its value checked by the rules of the study page and its unit, the agent's text and optional links); the proposal shows in the study's judgments panel and on the Proposals page; only the lock holder accepts it, in the study, as an ordinary entry of their own whose history line says "proposed by agent X"; any studies member rejects it without the lock.

## Boundaries & Constraints

**Always:** INV-1 (no study revision, lock, judgment or validation is written by a proposal; only a member's accepting command under the lock writes one), INV-3 (accepting needs the lock token and the current version), INV-4 (proposals and decisions are only added; an accepted value is a new revision), INV-8 (neutral words, EN and FR), INV-13 (no function of `/api/v1` or `/mcp` accepts, enters, locks, validates, trades or administers). Proposal and log line in one transaction; the gate writes no second line. Agent text untrusted, plain text, links as in story 4.

**Never:** proposals of the rationale, the forecast-low option, excluded years or facts (owner, 2026-12-21); acceptance from the Proposals page or by a key; a silent overwrite of a value that changed since the proposal; the connection guide (story 6); portfolio access (INV-14).

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E07-REQ-65, 68 | propose | studies key, `judged_avg_high_pe` 12, version read, text | open proposal with key, version, value then; one log line; revisions, lock, validation unchanged | — |
| E07-REQ-12 | read-only key | proposes | nothing stored | 403 `not_allowed` |
| E07-REQ-66 | wrong field | `current_price`, `rationale`, `forecast_low_option` | nothing stored | 400 `invalid_request`, `input: field` |
| E07-REQ-67 | wrong value | `abc`, `1e3`, `12,5`, P/E `-3` or `0`, growth `-100`, severe low `0`, dividend `-1`; currency missing, wrong or given for a ratio; version above the study's | nothing stored | 400 `invalid_request` naming `value`, `currency` or `study_version` |
| limits | 51st open (candidates and judgments together); same key, study and field open | — | nothing stored | 409 `too_many_open_proposals` / `already_proposed` |
| E07-REQ-69, 70 | open proposal | Proposals page; study page | study, judgment, value in use, proposed value, "Agent's text"; a mark beside the judgment and a disclosure | — |
| E07-REQ-71 | accept without the lock | lock held by another member, or none | nothing changes | 409 `no_lock` |
| E07-REQ-72, 73 | lock holder accepts | — | new revision by the member, value 12, basis the member, no AI mark; history "proposed by agent Claude laptop" | — |
| E07-REQ-72 | study changed since | value then 18, now 20 | both shown; acceptance on the current version | stale page: 409 `stale_version` |
| E07-REQ-74 | validated study | accept | "changed since validation", as typing | — |
| E07-REQ-75 | reject without lock | studies member | rejection recorded, study unchanged | read-only 403; second decision 409 `already_decided` |
| E07-REQ-76 | every function, keys of each level | — | none writes beyond proposals and the log | — |

</frozen-after-approval>

## Code Map

- `crates/services/src/entry.rs` -- `number`, `DECIMAL_JUDGMENTS`, `slot`, `change`, `enter_unboxed`, `write`: acceptance goes through the same `change` (rules, review, no-op) with the proposal id beside the entry.
- `crates/services/src/proposals.rs` -- `checked_text`, `checked_link`; add the judgment proposal (checks, units, `propose_judgment`, decision); `my_proposals` lists both kinds; `proposals()` page gets judgments; `decide_proposal` finds a judgment proposal (reject; accept → `no_lock`).
- `crates/services/src/agents.rs` -- `AgentFunction::ProposeJudgment` (`propose_judgment`), optional inputs (`currency`, `links`), new input kinds (decimal, field choice, revision); `AgentReading::ProposedJudgment`, recorded.
- `crates/services/src/agent_reads.rs` -- `statement_currency`, units (`multiple`, `percent_a_year`, `per_share`) reused.
- `crates/store/migrations/0023_judgment_proposals.sql`, `crates/store/src/proposals.rs` -- tables, one-transaction add under the advisory lock (shared cap), lists, reject; `studies.rs` `NewEntry.proposal`, `add_entry` writes the decision in its transaction, `Written::AlreadyDecided`; `notes.rs` `revisions` joins the key name; `rights.rs` `JOB_BLIND`.
- `crates/services/src/notes.rs`, `form.rs` `history_json` -- `proposed_by`.
- `crates/server/src/agents.rs` (`path`), `openapi.rs` (409 text), `mcp.rs` (instructions), `routes.rs` (study proposals, acceptance, page JSON, lock JSON).
- `crates/services/src/method_rules.md` -- "never" block and Judgments section.
- `web/src/routes/studies/[id]/+page.svelte` (+ new `JudgmentProposals.svelte`), `History.svelte`, `web/src/routes/proposals/+page.svelte`, `lib/commands.ts`, `locales/{en,fr}/app.ftl`.
- Tests: `crates/services/tests/judgment_proposals.rs` (new), `agents.rs`; `crates/server/tests/proposals.rs`, `mcp.rs`, `agent_api.rs`; `store/tests/rights.rs`; `web/tests/browser/proposals.test.ts`.
- Docs: `docs/manual` user and admin, screens document, arch spine AD-15.

## Tasks & Acceptance

**Execution:**
- [x] `store` -- migration, store functions, entry decision, history join, rights.
- [x] `services` -- checks and units, function, acceptance, rejection, lists, lock view.
- [x] `server` -- routes, OpenAPI, MCP instructions.
- [x] `web` -- panel mark and disclosure, accept/reject, Proposals page lines, history, catalogue.
- [x] tests -- every matrix row, the property test, browser EN/FR 1280/390.
- [x] docs -- manuals, screens, spine, method rules.

**Acceptance Criteria:** the matrix above and the story's verification table; the study page and the Proposals page at 1280 px and 390 px, EN and FR, without sideways scrolling; phone: proposals for reading only.

## Implementation Notes

Choices made without a human (autonomous run), for the lead and the owner:
- **Scope:** the eight numeric judgments only. The forecast-low option, the rationale and the years left out are refused by name (`input: field`), per the owner's decision and the story note.
- **Shared cap:** the 50 open proposals of a key count candidates and judgment values together (`open_proposals` in the store, under the key's advisory lock); one open value per key, study and judgment (`already_proposed`). Another key may propose the same judgment.
- **Value:** the page's `number()` format (`^-?\d{1,15}(\.\d{1,10})?$`, a JSON string, never a number), and a range that typing does not have (stricter on purpose): P/E > 0, growth > -100, severe low > 0, dividend >= 0, EPS any sign; acceptance goes through `change()`, which applies the entry rule of typing again. `currency` required for a per-share value and equal to the study's (quote currency for the severe low, statement currency, else quote, for EPS and dividend); refused for a ratio or growth. Nothing is converted.
- **`study_version`** is required: the revision the agent read (`last_change.revision` of read_study), 1 to the latest. The value of the judgment in that revision is stored (`value_then`); members see it beside the value in use whenever they differ, and acceptance always applies to the current version (stale page: `stale_version`).
- **Acceptance** only in the study, by the lock holder, through `enter` (target `judgment:<field>`): undo, review and validation state behave as for typing (a validated study becomes "changed", proven equal to a typed twin). The decision row points at the revision and is written in the same transaction as the revision; a lost race rolls the revision back (`already_decided`). The accepted value is the member's entry: no AI mark, basis the member. Same value as in use: the decision alone, no revision. The generic `/app/proposals/{id}/acceptance` answers `no_lock` for a judgment value.
- **Rejection:** the generic `/app/proposals/{id}/rejection`, without the lock, studies level; also offered in the study.
- **History:** `proposed_by` (the key's name) read by a join of the decision on the revision; the line reads "Judgment: Average high P/E, proposed by agent Claude laptop".
- **Study page:** proposals read separately (`GET /app/studies/{id}/judgment-proposals`); the lock poll carries the open ids, so a page re-reads when one comes or goes. One folded line per open proposal under its judgment in the sticky panel; phone (< 640 px) reads only, no buttons. Both actions ask with `confirm` first; Accept is grey with "Choose Edit first" without the lock.
- **Proposals page:** a judgment card (symbol · judgment, state, "Open the study", Reject, value in use · proposed, the revision and value at the proposal when the value changed, "Accepting happens in the study…", decision with revision).
- **MCP / rules:** `propose_judgment` is one more function of the single list; the MCP instructions and `method_rules.md` say it proposes only and that a member makes it a judgment; the "never" block still leads, extended.
- **Tests:** `crates/services/tests/judgment_proposals.rs` (9 tests incl. the whole-database digest over every function and key level plus 200 fixed-seed random proposals, and an accept/reject race), server `proposals.rs` and `mcp.rs` tests, `rights.rs`, browser `judgment-proposals.test.ts` (run here against a local debug server on a fresh test database, EODHD at 127.0.0.1:9, with `first-day`, `agent-keys`, `proposals`), and the image script runs it after `proposals`.
- **Not verified here:** the whole image test (`docker/test-image.sh`) — left to CI; the browser tests of the study page that need the EODHD stand-in (`entry`, `shared`, `notes`, `validation`) were not rerun locally; the study page change is additive (renders only with open proposals) and the lock JSON gains one field.
- **Screenshots** (scratchpad, looked at): `judgment-proposal-study-{en,fr}-{1280,390}.png`, `judgment-proposals-fr-{1280,390}.png`. Fixed after looking: the visible "Accept this value" did not match its accessible name (axe), now "Accept"; "it was — at revision 1" now "it was none at revision 1".

## Plan Change Log

## Review Triage Log

**Review pass 1 (lead's reviews of PR #347 at 8756aa2), all fixed:**

| # | Finding | Verdict | Fix |
|---|---------|---------|-----|
| 1 | Accept/Reject in the study: the proposal and its focused button vanish, focus falls to body, the notice shows at the top of the page | medium | `afterDecision`: the panel's own live region `#proposal-said` says it; the focus goes to the next proposal of the judgment, else the judgment's field, else that sentence. `toBeFocused` tests for accept (field) and reject (sentence, no Edit); the Proposals page already focused its notice, now tested |
| 2 | FR « elle était aucune à la révision N » | low | `study-proposal-changed-from-none` and `proposals-value-then-none`: « elle n'avait pas de valeur » / "it had no value" |
| 3 | Another member holds Edit: Accept said « Choisissez d'abord Modifier » | low | the lock's reason `button-reason-held` (« X modifie cette étude ») |
| 4 | EN question "Take 12 as …" | low | "Use 12 for Average high P/E?" ("Enter" is a banned verb of the neutral-text check) |
| 5 | `.all()` does not wait (agent-keys.test.ts:243, proposals.test.ts:301) | low | wait for the first item to be visible before `.all()` |
| 6 | The number-format fix of 8756aa2 (CI image run: an earlier test set Anna's format, 13,5) weakened the check to `13[.,]5` | low | reverted: `beforeAll` saves Anna's format as apostrophe and `afterAll` restores the former one, as confirm-split does; exact texts again |
| 7 | `accept_judgment_proposal` did not compare the study's current currency with the proposal's | medium | refused `invalid_request` `input: currency`, nothing entered; test `an_amount_in_a_currency_the_study_left_is_refused` |
| 8 | Plan said the bounds equal the page's entry rules | low | wording corrected above: stricter on purpose, `change()` reapplies the entry rule |
| 9 | Accepting a value already in use without the lock | test gap | `a_value_in_use_is_accepted_only_under_the_lock` (no lock, or another's token: `no_lock`, no decision) |


Review pinned to none by the lead; the lead runs an independent review on the PR.

## Design Notes

- **Function:** `propose_judgment` = `POST /api/v1/proposals/judgments`, body `{study, study_version, field, value, currency?, text, links?}`. `currency` required for the per-share judgments (statement currency for the EPS and the dividend, quote currency for the severe low) and refused for the P/Es and growths; `links` 0 to 10.
- **Value rules (proposal only, stricter than typing on purpose, never looser):** the page's `number` format; P/E > 0; growth > -100; severe low > 0; dividend ≥ 0; EPS any sign. Typing a judgment has the format only and no range, so these bounds are the proposal's own; on acceptance `change()` applies the entry rule of typing again. A proposal can never hold a value a member could not type.
- **Shared cap:** 50 open proposals per key, candidates and judgments together, under the same advisory lock; one open per key, study and field.
- **Acceptance:** `POST /app/studies/{id}/judgment-proposals/{proposal}/acceptance` `{token, version}`: `EditStudies` + `DecideProposals`, `Entry::Judgment` through `change`; the store writes the revision and the decision (`revision_id`) in one transaction; target `judgment:<field>` as typing, so undo, review and validation state behave the same. Same value as in use: decision recorded, no revision.
- **Study page:** proposals of the study come with a separate read; the lock poll carries the open ids, and the page reads again when they change (re-render completeness).

## Verification

**Commands** (with `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target CARGO_INCREMENTAL=0`):
- `cargo test -p steadyinvest-services --test judgment_proposals --test proposals --test agents --lib -- --test-threads=4`
- `cargo test -p steadyinvest-server --test proposals --test mcp --test agent_api -- --test-threads=4`; `cargo test -p steadyinvest-store --test rights`
- full: `cargo test --all -- --test-threads=4`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo fmt --all --check`
- `cd web && npm run check && npm test`; browser `proposals` against a local server on the test DB, EODHD at `127.0.0.1:9`.
