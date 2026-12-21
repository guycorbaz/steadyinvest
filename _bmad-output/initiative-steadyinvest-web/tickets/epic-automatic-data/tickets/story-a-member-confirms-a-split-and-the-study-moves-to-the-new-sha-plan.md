---
title: "A member confirms a split and the study moves to the new share basis"
type: feature
ticket: 8
created: '2026-12-21'
status: built
baseline_revision: 'ef372eacd293d025da7c73f4bf3400a5d23a21a2'
route: full
route_source: auto
risk: high
review: external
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

**Traces:** E04-REQ-84, E04-REQ-85, E04-REQ-86, E04-REQ-87, E04-REQ-88, E04-REQ-89, E04-REQ-90, E04-REQ-91, E04-REQ-92, E04-REQ-93, E04-REQ-94, E04-REQ-95, E04-REQ-96, E04-REQ-97, E04-REQ-98, E04-REQ-99; INV-1, INV-3, INV-4, INV-5, INV-6, INV-10

**Problem:** A genuine split can only wait or be rejected: the study, its typed values and its validation stay on the old shares, and an entry no longer listed whose figures are in use can never be decided.

**Approach:** "Confirm" (or "Keep" for an entry no longer listed) on the watchlist and the study asks first with every per-share value before and after; the server fetches the statements once on the members' paced line, then in one transaction records the decision, stores the restated facts and adds one study revision in the member's name, per-share judgments and typed values divided by the exact factor, rounded half up to 6 places once. The validation, the validated band and the held result of a review read through the split revisions.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-3 (One editor), INV-4 (Nothing erased), INV-5 (Exact amounts), INV-6 (Unconfirmed split), INV-10 (Alert basis). `judge` decides what is in use; the factor is the in-use entries after the decision over those before (1 when it replaces an entry in use or keeps one). Provider per-share facts come restated from the fetch, never divided. No request to EODHD; every `Services::new` names the stand-in or `http://127.0.0.1:9`.

**Never:** quantities, costs and stops (epic-shared-portfolio); zone alerts (epic-warnings-and-reviews); changing the chaining rule of `judge` (known limit); a new table.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E04-REQ-84 | Confirm | Studies member, waiting 2:1 | Decision with member and date; suspension ends | Read-only: `not_allowed` |
| E04-REQ-85 | Ask | Confirm 2:1 | Dialog: ratio, date, each per-share judgment and typed value before and after | — |
| E04-REQ-86, 87 | Fetch | Stand-in answers; then a network failure | Fundamentals then bars on the members' line; on failure refused with the cause, split waits | provider refusal codes |
| E04-REQ-88 | Not restated | Latest used year's EPS fetched unchanged | Refused, split waits, nothing stored | `split_not_restated` |
| E04-REQ-89 to 95 | Rescale | Validated study, 2:1, then 1.036 | One revision by the member: estimated EPS, severe low, dividend and typed per-share facts divided, 6 places half up; restated per-share facts of used years pinned, new years pending; P/E, growth, ratio equal | `split_figure_missing` when a used figure is not in the answer |
| E04-REQ-96 | Lock | Another member holds the lock | Refused, holder named | `study_locked` |
| E04-REQ-97, 98 | Validation | Same study | Stays "Validated"; comparison and `validated_band` rescaled | — |
| E04-REQ-99 | History | After it | "Split 2:1 of <date> confirmed by <member>" | — |
| No study | Followed only | Confirm | Decision, restated facts, no revision | — |
| Moved / kept | Beside history entry; unlisted in use | Confirm; keep | Replaces / records, nothing rescaled again | `split_beside_another` |
| Review | Split confirmed mid-review | `held` | Held figures are the rescaled counterparts of the start pins | — |

</frozen-after-approval>

## Code Map

- `crates/store/src/splits.rs` -- `judge`, `feeds`, `confirm_split` (becomes the whole transaction: decision, facts via `securities::add_facts`, revision via a new `studies::insert_split_revision`), new `Store::split_plan(split, now)` (state, factor, symbol, study, `accepted_after`).
- `crates/store/src/studies.rs` -- `editor`, `release_if_idle`, `end_session`, `add_typed_fact`, `pinned`; `TYPED`.
- `crates/services/src/splits.rs` -- `confirm_split` (fetch, checks, retry on a stale version), `split_preview`, `rescale` (exact half-up), `SplitStep` (factor and pin swaps of each split revision).
- `crates/services/src/review.rs` -- `held` by (kind, period) through the split steps. `entry.rs` -- `undo` stops at a split revision.
- `crates/services/src/validation.rs`, `form.rs` -- comparison and `changed` through the steps; `validated_band`. `studies.rs` -- price older than an in-use split rebased.
- `crates/services/src/lib.rs`, `crates/server/src/{routes.rs,answers.rs}`, `tests/http.rs` -- routes `GET /splits/{id}/confirmation`, `POST /splits/{id}/confirmation`; codes.
- `web/src/lib/{WaitingSplits.svelte,commands.ts,verdict.ts}`, `web/src/routes/studies/[id]/{History,+page}.svelte`, `locales/{en,fr}/app.ftl`, `docs/manual/*.tex`, `docker/eodhd-stand-in`, `web/tests/browser/`.

## Tasks & Acceptance

**Execution:**
- [x] leftovers of PR #334 (first commit): French texts, Iris's context in `afterEach`, aria-disabled check, focus after `not_waiting`.
- [x] `crates/store` -- plan and transaction of a confirmation; tests in `store/tests/splits.rs`.
- [x] `crates/services` -- rescale, steps, held, undo barrier, validation, band, price basis, preview; tests in `services/tests/confirm.rs` (constructed answers).
- [x] `crates/server` -- routes, codes, HTTP rights test.
- [x] `web`, `locales`, `docs/manual`, `docker` -- dialog, keep, history line, both languages, manuals, browser test.

**Acceptance Criteria:**
- WHEN a member confirms a split while holding the lock, the revision shall be written in that member's session, and Undo shall not take it back nor anything before it.
- WHEN a split is confirmed while nobody holds the lock, the server shall take and end a session within the same transaction.
- WHEN an announced split is asked before its UTC day, the server shall refuse it with `announced_split`.

## Implementation Notes

- Commits: 6e2d284 (leftovers), a3eff75 (store, services, server), 08ee791 (web, locales), f5bc90d (manuals), 47fd7d6 (browser test, stand-in).
- `Confirmation` gains `Locked`, `Stale`, `Changed`; `Store::split_plan` and `Store::confirm_split_with` (one transaction: decision, restated facts, study revision); `Store::confirm_split` stays as the factor-free wrapper used by the existing tests.
- A replacing entry gives 2 for 2: normalised to 1 for 1 (found by `confirming_a_moved_split_rescales_nothing_twice`).
- `Services::validated_band` reads the band of the last validation on the shares of now (REQ-98), for the zone alerts of the next epic.
- The confirming member needs no lock: when nobody holds it, a session is opened and ended `finished` in the same transaction; another holder refuses (`study_locked`). A stale version (an entry between the plan and the write) is retried up to 3 times.
- Web: Confirm beside Reject, Keep for an unlisted entry (also when in use, which has no Reject); the question reads `GET /splits/{id}/confirmation` first, then shows values before/after in the member's number format; refusals in the question; hidden on a phone like Reject. History line `history-split`.

**Constructed fixtures:** services tests CONF.SW, LATE.SW, HELD.SW, FREE.SW, MIDR.SW, MOVD.SW (fundamentals, bars and split feeds built in `crates/services/tests/confirm.rs`); store test entries on NESN.SW dates in `crates/store/tests/splits.rs` (constructed feeds, no provider); stand-in CNF.SW (`docker/eodhd-stand-in/{fundamentals,eod,refresh/eod,splits}/CNF.SW`, a copy of RVW.SW) and its restated statements and split written by `web/tests/browser/confirm-split.test.ts`. No request to EODHD; every `Services::new` names the stand-in or `http://127.0.0.1:9`.

**For the next text reconciliation (checklist §8):** the split revision is not undoable and Undo does not cross it; the confirming member takes a session when none is open; a used per-share figure missing from the answer refuses (`split_figure_missing`); "one paced request" of the verification table is one statements fetch of two requests (fundamentals then bars); the lead's prompt said "Changed since validation", the story (REQ-97) says "Validated" — the story was followed.

## Plan Change Log

## Review Triage Log

## Design Notes

Choices made without a human (lead's mandate); the report names them.

- **Factor:** Π(new/old) of entries in use after the decision over those in use before, from `judge` itself; a per-share value `v` becomes `v × old ÷ new`, computed exactly in integers and rounded half up (away from zero) to 6 places once. 1 → no fetch, no rescale; a revision is still added for a study so that the history names the decision.
- **"Once" = one statements fetch** (fundamentals then bars, as the statements phase), the bars rebased with the split as accepted after the decision; facts stored only inside the confirming transaction.
- **Restated pins:** each used provider fact of eps, dividend, book value, high and low goes to the latest provider revision of its (kind, period) after the fetch, its tag kept; a used figure absent from the answer refuses (`split_figure_missing`, absent never wrong). Typed per-share facts become new typed facts by the member, tag kept; the old ones stay (INV-4). Bases of judgments unchanged.
- **Not restated:** latest used EPS year, fetched value nearer the old value than the divided one.
- **Target** `split:<date>:<new>:<old>:<fnew>:<fold>` (ratio, then factor). Undo neither takes it back nor crosses it: a split decision is not taken back (as a rejection).
- **Validation:** stays "Validated" (story REQ-97, r2-naic) — the lead's prompt said "Changed since validation"; the story's verification table wins. Judgments and frozen per-share figures compared through each step in order; fact sets through each step's swaps.
- **Price:** stored as traded; the latest price older than an in-use split is divided by it when read.

## Verification

**Commands:**
- `cargo fmt --all --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all --locked -- --test-threads=4` -- clean
- `cd web && npm run check && npm test` -- pass
- CI of the pull request, with the image test -- green
