---
title: "A member updates one security, or an administrator a selection"
type: feature
ticket: 9
created: '2026-12-20'
status: built
baseline_revision: 'dc5b881d09f9f9868861deb784422b9270c84ba1'
route: full
route_source: auto
risk: medium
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

**Traces:** E04-REQ-102, E04-REQ-103, E04-REQ-104, E04-REQ-105, E04-REQ-106, E04-REQ-107, E04-REQ-108, E04-REQ-109; INV-1, INV-8

**Problem:** A run covers every followed or studied security; a member cannot update the security just added, and an administrator cannot update a few chosen ones. "Refresh price" updates one security outside the runs, under other rules.

**Approach:** A run may be limited to a set of securities. "Update the selection" (administrator, ticked watchlist lines) starts a run of kind "selection"; "Update" on a watchlist line and "Refresh price" in a study start a run of kind "one", whose end the server awaits up to 25 s. Everything else is the run of stories 1 to 3.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-8 (Neutral wording). A limited run is the same run: one at a time, phases in order, run pause, budget, provider-day stop, no price without the split feed read in the same run, run log. Every text in both languages.

**Never:** a second update path with its own rules; a new table or a change of the job's rights; the cause on the watchlist line or the verdict bar (story 4); rates and statements (stories 5, 6); a request to the real EODHD.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E04-REQ-102 | Selection | Two of three followed, administrator | Run "selection"; splits then prices of those two only | — |
| E04-REQ-103 | One | Studies member, one line | Run "one"; splits then price of that security | — |
| E04-REQ-104 | Run going | "Update now" under way | Refused, no run | `run_going` |
| E04-REQ-104 | Rules | Pause, budget, limit, split feed failing | As in a run of all | run stop / cause |
| E04-REQ-105 | Refresh price | Study page | Run "one" of its security, in the log | `run_going` while a run goes |
| E04-REQ-106 | Outcome | Ends / fails / longer than 25 s | `done` / `failed` with cause / `going` | — |
| E04-REQ-107 | Kinds | Four kinds | all, selection, one, scheduled, both languages | — |
| E04-REQ-108 | Levels | Read-only: one, selection, all; studies: selection, all | Refused, no run; no button | `not_allowed` |
| E04-REQ-109 | Bad selection | Empty; unknown or unfollowed ticker | Refused, no run | `empty_selection`, `unknown_security` |

</frozen-after-approval>

## Code Map

- `crates/services/src/updates.rs` -- `RunKind` gains `Selection`, `One`; `start_run(kind, member, day, only)`; `Work.only` filters `securities_of`; `run` returns the stop and the task gives it back; new `update_selection`, `update_one`, `update_security` (shared by `refresh_price`), `OneUpdate`.
- `crates/services/src/schedule.rs` -- calls `start_run` with `None`.
- `crates/services/src/studies.rs` -- `refresh_price` becomes the run of kind "one" of the study's security; its own fetch goes.
- `crates/services/src/access.rs` -- `Permission::UpdateSecurities` (studies).
- `crates/services/src/lib.rs` -- `Refusal::EmptySelection`; exports.
- `crates/store/src/updates.rs` -- `Store::results_of(run, security)`.
- `crates/server/src/{routes.rs,answers.rs}`, `tests/http.rs` -- `POST /app/watchlist/update`, `POST /app/securities/update`, `/studies/{id}/price` answers the outcome; levels.
- `crates/services/tests/{updates.rs,studies.rs,splits.rs}` -- selection, one, refresh tests.
- `web/src/routes/watchlist/+page.svelte`, `web/src/routes/studies/[id]/+page.svelte`, `web/src/routes/provider/+page.svelte`, `web/src/lib/commands.ts`, `locales/*/app.ftl`, `docs/manual/*.tex`, `web/tests/browser/{updates,studies}.test.ts`.

## Tasks & Acceptance

**Execution:**
- [x] `crates/services`, `crates/store` -- limited runs, outcome, levels, refusals; tests with the stand-in and the set pace clock.
- [x] `crates/server` -- routes, codes, level list.
- [x] `web`, `locales` -- watchlist buttons and boxes (table and cards), study "Refresh price" outcome, kinds on the log.
- [x] `docs/manual` -- both manuals.
- [x] `web/tests/browser` -- selection and one, both languages, phone width; log rows that the refresh run adds.

**Acceptance Criteria:**
- WHEN "Fetch the company" is used, the server shall send one request and start no run, as before.

## Implementation Notes

- Built in one session without a human (lead's mandate). Implemented directly, not by a coding subagent: the builder is itself a subagent under the machine's one-cargo-at-a-time rule. Review: none in this session (the lead runs the independent review); CI and its image test are the outside check.
- Leftovers of PR #328 are their own commit before the story: the dropped write of run ends now meets a table that an owner session holds locked (`TestDatabase::hold_table`, polled until PostgreSQL shows the insert waiting, with `std::future::poll_fn` in place of `futures::poll!`, which would add a dependency); story 8 and the epic record the limit of chained split groups.
- `Refusal::NotFollowed` (409 `not_followed`) names a selection of a security that no run serves; `unknown_security` says "fetch this company first", which would be the wrong reason. `Refusal::NoRecentPrice` went with the old "Refresh price".
- A run's fact has no member: the price that "Refresh price" brings now shows no author, like any run's price.
- `Services::with_one_wait` shortens the 25 s wait for the test of a run that goes on.
- Matrix audit: E04-REQ-102 `an_administrator_updates_the_selection_alone`; 103 `a_member_updates_one_security`; 104 `one_or_a_selection_waits_for_the_run_going`, `a_reached_limit_or_budget_stops_one_and_a_selection`, `refreshing_a_price_reads_the_split_feed_first`, the pause in the selection test; 105 `refreshing_the_price_asks_for_the_splits_then_the_price`; 106 `a_long_run_of_one_goes_on` and the done/failed cases; 107 `the_log_gives_the_kind_of_each_run`, `http.rs`, `updates.test.ts`; 108, 109 `the_levels_and_a_bad_selection_start_nothing`, the level list of `http.rs`, `updates.test.ts`.
- The browser test (`updates.test.ts`, second test) runs only in the image test of CI: not run on this machine.

## Plan Change Log

- 2026-12-21, lead's review of PR #329 at d58f8fa (no important defect; the refusal of a run of one while another goes stands). Amended: E04-REQ-06 (10 years back while no run stored a close); the refusal names the kind of the run going and whether it covers the security; a security that left the runs between the check and the run gives `not_followed`, not "server"; the watchlist reads the list on every outcome, keeps the focus on the button (`aria-disabled`), says "Updating X…" (`aria-busy`), and labels the card's box "Select"; the manuals and the page say that a pause above about 20 s ends the 25 s wait with "goes on"; the test of the dropped write is bounded to 10 s; the HTTP test asserts the end of the run.
- Decision (lead, 2026-12-21): "Refresh price" on a venue quoted in hundredths that no fetch described now spends one split-feed request before it answers `no_unit`; the old "Refresh price" refused before any request. Kept: the run reads every split feed first, by rule.

## Review Triage Log

## Design Notes

- **Refresh price is the run "one".** One security is updated one way. The button, its level and its place stay; it now waits the run pause, catches up from the latest stored session, shows in the log and is refused while a run goes (owner to confirm).
- **The outcome of one.** The server awaits the run's task up to 25 s (`FETCH_WAIT`), then reads the results of that security in the run: a cause (split feed first) gives `failed`, a price result `done`, else the run's stop. Past 25 s: `going`; the run goes on.
- **The selection** is checked against the securities of the runs before starting; it lives in the run's work only, and the log's results name what it served.
- **Kind "all"** keeps the code `manual`.

## Verification

**Commands:**
- `cargo fmt --all --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all --locked` -- clean
- `cd web && npm run check && npm test` -- pass
- CI of the pull request, with the image test -- green
