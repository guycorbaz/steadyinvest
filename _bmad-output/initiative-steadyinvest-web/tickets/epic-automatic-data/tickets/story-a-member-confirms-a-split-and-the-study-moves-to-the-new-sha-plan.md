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

**Pass 1 — independent reviews of 947a9d4 (lead, 2026-12-21).** Each point checked against the code first.

- IMPORTANT 1, INV-2 — confirmed: `add_split_revision` repinned every per-share provider fact to the latest provider revision, so a waiting or declined revision could enter. **Lead's decision:** (a) the confirmation, and its question, are refused with `split_review_first` while a value waits beside a per-share figure in use; (b) each pinned per-share provider fact is rescaled exactly. If the provider's restated value equals that within either precision (half a unit of its last place, or of the 6th place), the pin moves to it. Otherwise the study takes the exact rescale as a new fact (provider `split`, `rescaled_from` and `split_id` naming the pinned revision and the split, migration 0018), stored before the fetched statements so that the provider's value comes after it and waits. Typed rescales stay after the statements: the provider's value is the one the member overrode, and does not wait. Tests: `only_an_accepted_value_or_its_exact_rescale_enters_the_study`, plus a unit test of the precision.
  - Found while doing it: story 7 refused Decline while a split waits, and (a) refused the confirmation while a line waits: a dead end. **Choice:** Decline is open while a split waits (it brings nothing in); Apply stays refused. Covered by `review.rs` and review.test.ts. For the next text reconciliation.
- IMPORTANT 2 — confirmed. "Keep" now depends on `!rescales && !listed` (the button: unlisted and in use). An unlisted entry that rescales shows "Confirm", with `split-confirm-unlisted`. Keep has its own `split-keep-final`. Browser test: Keep of a history entry, Confirm of an unlisted one.
- 3 — confirmed. Beside a settled winner (confirmed while listed, or kept), every open entry of the group that nothing uses is Replaced. Narrowed: a winner the provider no longer lists may have moved, so the new date waits and stays confirmable (the earlier lead tests hold). Store tests updated: the chain, and the two dates (`NotWaiting` instead of `BesideAnother`).
- 4 — done. Store test with a rescale for a study the security does not have gives `Changed`.
- 5 — with 1b, no per-share provider figure stays on the old basis: it moves to an exact restatement, or takes the exact rescale. Dividend and book value of every year in use follow 1b (all of `PER_SHARE_KINDS`). `trailing_eps` is not pinned: one stored before the day of a split in use is divided when read in the present (as the price); one fetched later is the provider's. No test on trailing EPS (the constructed companies have no quarters).
- 6 — not accurate to advise a rejection: it would leave the highs and lows on the old shares. The dead end is described in both manuals; **open question for the owner**.
- 7 — documented in the user manual.
- 8 — `split-error-study-locked`, `split-error-stale-version`, and `error-split-figure-missing` now say what to do next (type the figure, then confirm again).
- 9 — the manual now matches the display: exact values ("13, then 6.5").
- 10 — confirm-split.test.ts covers Keep, `split_figure_missing` (no 2025 balance sheet; also in services), Gina's lock, and exact strings in Anna's format ("6,5", "4,25"). `split_changed` is not reachable from a browser; it is covered in the store.

**Pass 2 — final check of 94bcd61 (lead, 2026-12-21).** Each point checked against the code first.

- IMPORTANT 1, INV-2 — confirmed: the tolerance of half a step, bounds included, let 2.6 in for 2.65. **Lead's rule:** the provider's value counts as the same only when it equals the exact quotient, or is at least as precise as the accepted value and equals the quotient rounded half up to its own places. Places are compared up to 20, since two 28-digit divisions differ in the last digit. Unit test covers 2.6 beside 5.3, a value without decimals (3 beside 5.3: refused; 3 beside 5 or 6: equal), 28 digits, and 9.65/9.66 beside 10.00. One consequence of the rule: 2.7 beside 5.3 counts as the same.
- 2 — only entries directly near the settled winner are replaced, with no chaining, and an Announced entry never is. The known limit of story 2 is restored and tested: a genuine split 50 days away, linked by a stray entry, still waits.
- 3 — **Choice:** a TTM read on or before a split's UTC day (≥) is divided. A TTM read after that day but before the member's confirmation is left out until a newer one, because its basis is unknown. History entries decided by nobody predate the figures. `Store::decided_splits` supplies the decision times. Unit test with a constructed TTM.
- 4 — the server computes `keeps` (unlisted and in use) for the line and for the question.
- 5 — `split_question` no longer refuses; the confirmation refuses `split_review_first` before any fetch. The alert in the question offers "Review the new data": it closes the question and opens Review with the focus on it (a link to the study from the watchlist). Exercised in confirm-split.test.ts: a revised 2024 EPS waits, the refusal shows, Anna follows the action and declines the value.
- 6 — the test sets Anna's number format and puts the earlier one back in afterEach; it does the same for the statements frequency.

**Pass 3 — rule 1 tightened (lead's decision; it replaces pass 2's rule).** With 5.3 accepted, 2.7 counted as the same, but 2.7 is also the half of 5.4, which may be a declined value. The new rule:
- When the quotient terminates (checked on the integers: once reduced, the denominator has only the factors 2 and 5), only that exact value counts.
- When it does not, the provider's value counts only with at least 4 places, equal to the quotient rounded half up to its own places (compared up to 20 places).
- Otherwise the exact rescale enters the study, and the provider's value waits.

Unit test: 2.65 counts; 2.7 and 2.6 beside 5.3 wait; for 3:1, 3.3333 and 6.6667 count while 6.6666 and 3.33 wait; a whole value counts only when it is the quotient; a 28-digit value counts for 1.036. The user manual was updated.

CI on 85ac59b: `review.rs` overflowed the 2 MB stack of a test thread. The call chain was shallow (about 20 frames), with no recursion; the futures of `Services::enter` and `view_at` were large, and their state sat on the stack through `block_on`. Main already failed at 1.8 MB (measured). Both futures are now boxed on the heap (`Box::pin`), and the test passes at 1.5 MB.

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
