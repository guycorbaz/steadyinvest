---
title: "A member reviews the new data line by line"
type: feature
ticket: 7
created: '2026-12-21'
status: built
baseline_revision: 'c9304f83b44513a7dcdacc6eb866913c77cbf550'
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

**Traces:** E04-REQ-72, E04-REQ-73, E04-REQ-74, E04-REQ-75, E04-REQ-76, E04-REQ-77, E04-REQ-78, E04-REQ-79, E04-REQ-80, E04-REQ-81, E04-REQ-82, E04-REQ-83; INV-1, INV-2, INV-3, INV-4, INV-8

**Problem:** New results wait beside a study (story 6) but nobody can take them in: "Review" lists them read-only, and nothing holds the verdict while a member reconsiders the judgments.

**Approach:** Apply, decline and confirm are three new entries of the lock holder, each one revision with its author and time (AD-8, AD-9); a decision record names the fact applied or declined. A pure review walk over the revisions says whether a review is unfinished and which judgments still await "Confirm" or "Change"; while it is, the confirmed result uses the facts accepted before it, hatched "New data under review", and validation lists "Review of new data".

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-2 (Accepted facts), INV-3 (One editor), INV-4 (Nothing erased), INV-8 (Neutral wording). Every write goes through `add_entry` (lock and version in the write transaction). The new table is history: app inserts and reads; the job may read it, as it reads `study_revisions`, and never writes it; both in the rights tests (corrected after the review of PR #334). Typed values stay facts and stay in the history. No request to EODHD; every `Services::new` names the stand-in or `http://127.0.0.1:9`.

**Never:** confirming or keeping a split, rescaling (story 8, 4.8); touching `judge` or the split group; a new validation blocker other than "Review of new data"; Undo outside the editing session; "review due" and Home (epic-warnings-and-reviews).

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E04-REQ-72 | Lines | 2026 new, 2024 EPS restated | One line each: in use beside waiting; Apply/Decline for the lock holder only | — |
| E04-REQ-73 | Without lock | No lock; another member's lock; read-only member | Refused (`no_lock`, `not_allowed`); no revision, no decision | — |
| E04-REQ-74, 75 | Apply, decline | Apply 2026 sales; decline 2024 EPS r2 | Revision with author/time; pin moved; declined r2 no longer waiting; r3 later waits again | stale fact → `not_waiting` |
| E04-REQ-76, 77 | Judgments | Every line handled | Confirm/Change on each used judgment; confirmed result on the facts before; reason `review` | Confirm while a line waits → `new_data_waiting` |
| E04-REQ-78, 79 | Last confirm | Last judgment confirmed | Result from the new facts; each confirm revision pins the accepted facts, basis = member/time | — |
| E04-REQ-80, 81 | Validation | After one apply; after the last confirm | `validation_blocked` with `review`; then validated | — |
| E04-REQ-82 | Band | Validated study, pending, no review | No `review` blocker; validation band names the data waiting | — |
| E04-REQ-83 | History | After the review | Applied, declined, confirmed lines with author and time | — |
| INV-1 | Job | A run during a review | Pins, judgments, review state unchanged | — |

</frozen-after-approval>

## Code Map

- `crates/store/migrations/0017_new_data_review.sql` -- new `study_fact_decisions (revision_id PK → study_revisions, fact_id → facts, decision applied|declined, replaced_fact_id → facts NULL)`.
- `crates/store/src/studies.rs` -- `NewEntry` gains `decision: Option<FactDecision>`, inserted by `add_entry` in the same transaction; `Store::review_record(study)` (revisions number/kind/target/undoes + live decisions); `yearly_facts_of_studies` returns the declined facts not undone too (`StudyFacts`). `validation.rs` calls `NewEntry` too (add `decision: None` everywhere: entry.rs, validation.rs, store tests).
- `crates/store/src/rights.rs` (unchanged: history by default), `crates/store/tests/rights.rs` -- both roles on the new table.
- `crates/services/src/new_data.rs` -- `new_data(facts, used, declined)`; per-figure typed rule (leftover 4).
- `crates/services/src/review.rs` (new, pure + glue) -- `used_judgments(&Judgment)`, `walk(revisions, used) -> Review { start, done }`, `held(stored, decisions, start)`.
- `crates/services/src/entry.rs` -- `Entry::{Apply, Decline, Confirm}` in `change()`; refused while a split suspends the security (`split_waiting`). `studies.rs::view_at` -- read the review for Present/Preview, figures from the held study, `Integrity::with_review`. `validation.rs` -- `Blocker::Review`. `form.rs` -- `review` JSON, `fact` ids on lines, `new_data` difference. `lib.rs` Refusal + `server/src/answers.rs` codes.
- `web/src/routes/studies/[id]/{NewData,History,+page}.svelte`, `web/src/lib/{commands,verdict,newData}.ts`, `locales/{en,fr}/app.ftl`, `docs/manual/*.tex`, `web/tests/browser/review.test.ts` (new), `docker/test-image.sh`.
- Leftovers: `docker/test-image.sh` (extra_hosts), `crates/ingestion/examples/eodhd_gonogo.rs` → `crates/eodhd-gonogo/` (own crate), `crates/services/src/updates.rs` (`statements_answered`), `crates/services/tests/statements.rs`.

## Tasks & Acceptance

**Execution:**
- [x] leftovers (first commit) -- extra_hosts; gonogo crate; 5xx retries statements; tests.
- [x] `crates/store` -- migration, decision insert, `review_record`, declined in `yearly_facts_of_studies`, rights tests.
- [x] `crates/services` -- new_data declined + typed rule; review walk; entries; held confirmed result; blocker; JSON; tests in `crates/services/tests/review.rs` (constructed REVW.SW-like facts).
- [x] `crates/server` -- refusal codes; http rights test for read-only.
- [x] `web`, `locales`, `docs/manual` -- Apply/Decline, Confirm/Change, verdict reason, blocker, band difference, history; both languages; both manuals.
- [x] `web/tests/browser/review.test.ts` -- RSLT.SW, judgments typed, apply, confirm, history; afterEach reset.

**Acceptance Criteria:**
- WHEN a member undoes an apply in the same session, the fact shall wait again and the review state shall follow the revisions that are not undone.
- WHEN a hand-typed study applies one provider fact, the years it typed shall not start waiting as revised.
- WHEN a statements request ends with a 5xx, the next run shall ask the statements again.

## Implementation Notes

- Implemented directly, not through a sub-agent: the machine allows one cargo command at a time, as for stories 5 and 6.
- Leftovers 1 to 3 and the rule of leftover 4 are the first commit; the declined revisions and the review are the next.
- The PDF prints the confirmed study too: while a review is unfinished it is built from the held facts, with « new data under review » among the reasons (`StudyPdf::under_review`).
- Typedness per figure (leftover 4) also means that a provider year earlier than the study's latest year that the study does not use at all (a backfill) is no longer offered; story 6 offered it as new.
- Constructed fixtures (companies that do not exist, answers in the shape of EODHD's, no recorded answer): every answer of `crates/services/tests/review.rs` (REVW.SW, LOCK.SW, HAND.SW) and of the new test of `statements.rs` (FIVE.SW, GONE.SW); `crates/services/tests/fixtures/eodhd-404-constructed.json`; `docker/eodhd-stand-in/{fundamentals,eod,refresh/eod,splits}/RVW.SW` (a copy of RSLT.SW, sessions rewritten by `docker/test-image.sh`); the 2026 statements that `web/tests/browser/review.test.ts` writes into the copy of the stand-in.
- No request to EODHD, no read of the real key: every `Services` of the new tests is built by `common::eodhd::here` on the stand-in. The gonogo crate was neither built for a run nor run; `cargo tree` shows its ingestion without `testing`.

## Plan Change Log

## Review Triage Log

### Review pass 1 (independent reviews of PR #334 at a0475f7, coordinator, 2026-12-21)

Each point checked against the code first; all confirmed except 9.

1. `held` restored per apply in walk order, so a chain r1 → r2 → r3 in one review held r2. Fixed: every figure whose fact in use was applied since the start goes back to the pin and the tag of the start (`before`), whatever the order. Test `a_chain_of_applies_holds_the_fact_of_the_start_of_the_review` (outputs, pins, tags and `study_results` equal those before the review; covers the `replaced` branch). Note left on story 8.
2. "Review of new data" in "Before validating" fell to `add-year`. Fixed: `case 'review'` goes to "Review" while a line waits, otherwise to the first "Confirm" (browser test).
3. Focus lost after "Confirm" and after `not_waiting`. Fixed: next "Confirm" (or "Change" of an empty judgment), then the verdict (`#study-verdict`, tabindex -1); after `not_waiting`, the next line, "Review", or the band. The "Confirm" path is checked in the browser test; the `not_waiting` path is not, since that test cannot provoke it.
4. Typed rule replaced: a typed figure waits for a provider value stored after it that differs from it (the store never stores an equal one after a typed value, so a later provider revision is exactly that). Earlier years the study does not hold are not offered. Tests `a_typed_year_waits_for_a_later_provider_value_that_differs`, `a_study_typed_by_hand_waits_for_later_values_and_years_only` (unit) and `a_study_typed_by_hand_waits_for_other_values_and_later_years_only` (service). This supersedes the leftover-4 choice; the user manual says so.
5. Only a 4xx is the new cause `provider_refused` (« EODHD refuses the request »), which counts as an answer for the 7-day rule; a 5xx, or a redirect, stays `provider_error` and is asked again. Test extended with FOUR.SW (constructed 422 fixture `eodhd-422-constructed.json`).
6. The run during the review now brings a new revision (EPS 2024 5.20 → 5.10); the test asserts rows, pins, outputs and review unchanged, then declines it. HTTP test: a read-only member is refused apply, decline and confirm (`not_allowed`). Plan corrected on the job's read of `study_fact_decisions`.
7. Browser test: lock taken, then phone width; no Apply/Decline/Confirm/"Modifier : …", marks present; Iris (read-only) reads lines without a button; Decline then Undo; the verdict ratio unchanged during the review and changed after the last Confirm (high estimate left empty so that the latest EPS counts); focus after each Confirm and on the verdict.
8. While a split suspends the security, Apply and Decline are `aria-disabled`, described by `error-split-waiting` shown beside them.
9. The French texts already read « Valeur appliquée : { $figure } { $year } » and « Valeur écartée : … »: no change.
10. Code changed to match the texts: the judgment marks show only once no line waits.

## Design Notes

Choices made without a human (lead's mandate); the report names them.

- **Entries, not a new route:** `apply`/`decline` name `figure`, `year` and the waiting `fact`; a fact that no longer waits (a newer revision came) is refused `not_waiting`. Targets `apply:kind:year`, `decline:kind:year`, `confirm:field`. They are ordinary entries: Undo inside the session takes them back like any other (the decision row stays; a decision of an undone revision no longer counts).
- **Applied fact pinned untagged:** it must be checked like any fetched cell (E03-REQ-39); a typed value it replaces stays a fact with its history (INV-4).
- **Validated study:** applying makes it "Changed since validation" (pins differ, E03-REQ-102); no reopening, no new draft.
- **Review walk:** over revisions not undone, oldest first: an apply/decline opens a review (or restarts the count of an open one); `confirm:J`, `judgment:J`, `accept:J`, `forecast_low_option`, `excluded_years` mark J done; the review ends when every used judgment is done. **Used judgments:** high and low P/E, low EPS, high EPS when typed else EPS growth and excluded years, the forecast-low option and its input (c: severe low, d: dividend). Sales growth and rationale are not verdict inputs.
- **Confirm:** only while a review is unfinished, no line waits, J used and set; it sets J's basis to the member and the revision (whose pins are the accepted facts). An empty used judgment needs "Change".
- **Held result:** while unfinished, the confirmed result swaps each applied fact of the review still pinned back to the one it replaced (none for a new year); typed figures and checks made meanwhile count. Cells show the study's facts; the verdict, sections and validation band the held result.
- **Split waiting:** apply and decline refused (`split_waiting`) while a split suspends the security, so that per-share facts of two bases never mix before story 8 decides.
- **Leftover 4 rule:** typedness per figure: a figure whose used revision is typed waits only when a provider revision preceded the typed one (the member corrected a provider value) and a later one exists; a figure the study does not use waits when its year is later than the study's latest year or the study uses a provider figure of that year. Replaces the study-wide `typed_by_hand` flag.
- **B10:** the statements 7-day rule counts unknown ticker, not in plan (403), unreadable answer and no close; `provider_error` (any other status, 5xx) is retried at the next run.
- **Gonogo:** own crate `steadyinvest-eodhd-gonogo`; `cargo run -p` there builds ingestion without `testing` (resolver 2). Not run.
- **E04-REQ-82:** "validation possible" read as "pending data adds no blocker"; an unchanged validated study keeps `already_validated`.

## Verification

**Commands:**
- `cargo fmt --all --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all --locked -- --test-threads=4` -- clean
- `cargo tree -p steadyinvest-eodhd-gonogo -e features -i steadyinvest-ingestion` -- no `testing`
- `cd web && npm run check && npm test` -- pass
- CI of the pull request, with the image test -- green
