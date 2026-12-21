---
title: "A failed update keeps the last dated values and says why"
type: feature
ticket: 4
created: '2026-12-21'
status: built
baseline_revision: '2b0797a'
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

**Traces:** E04-REQ-39, E04-REQ-40, E04-REQ-41, E04-REQ-42, E04-REQ-43, E04-REQ-44, E04-REQ-45, E04-REQ-46, E04-REQ-47, E04-REQ-48, E04-REQ-49, E04-REQ-50, E04-REQ-51; INV-2, INV-8, INV-9

**Problem:** A failed update is visible only in the run log; the watchlist and the study do not say that a price is behind or why, a ticker EODHD does not know is asked for ever, and days and staleness are counted in UTC by four separate helpers.

**Approach:** The last update of each security is read from the run log: its cause shows on the watchlist line and the verdict bar, a stopped run shows its cause above the log, and seven answered runs in a row with "unknown ticker" leave the ticker out of the runs of all until a member fetches it. Every "today" of the server comes from `Services::today` in the installation's zone, and one stale rule (more than 7 calendar days) marks the date on the watchlist, the verdict bar and the PDF.

## Boundaries & Constraints

**Always:** INV-2 (Accepted facts), INV-8 (Neutral wording), INV-9 (Secrets). The same cause codes as a member's fetch (E03-REQ-07). A stale price still blocks validation and hatches the verdict; only the counting of days changes. States computed from the log, never written on a security.

**Never:** the failure e-mail (epic-warnings-and-reviews); rates and catch-up (story 5); a request to the real EODHD or a read of the real key.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E04-REQ-39 | One day | Zurich; typed at 23:30 UTC on 14.01 | Dated 15.01; PDF print day and backup due in the zone | — |
| E04-REQ-40, 41 | Failures | A unknown, B 403, C cut, D bad JSON | A–D keep price and date, each with its cause; others updated | — |
| E04-REQ-42, 43 | Shown | C failed | Watchlist and verdict bar: date and "Last update failed: …" | — |
| E04-REQ-44 | Stopped run | 429 halfway / budget | "Update stopped: …" above the log | — |
| E04-REQ-45 | No key | No key saved | Run "no key", nothing sent | — |
| E04-REQ-46 | Next try | Run after A–D failed | A–D asked again | — |
| E04-REQ-47–49 | Not found | A unknown on 7 answered runs | Marked "since <date>", not asked on run 8; asked after a member's fetch | — |
| E04-REQ-50 | Stale rule | Sessions 7 and 8 days back, across a holiday | 7 fresh, 8 stale in verdict, validation, watchlist, PDF | — |
| E04-REQ-51 | Stale shown | A stale price | Date marked stale in text on the three surfaces | — |
| INV-8 | Texts | New texts | Both catalogues, neutral | catalogue test |
| Levels | Access | Read-only reads; no update | Watchlist/study readable; updates refused | `not_allowed` |

</frozen-after-approval>

## Code Map

- `crates/store/src/updates.rs` -- `securities_to_update` (`since`, part A1); new `recent_outcomes()` reading the split and price results of each security since its latest fetch by a member (`security_fetches`).
- `crates/store/migrations/0014_results_by_security.sql` -- `security_fetches` (each member fetch) and an index of `run_results` by security.
- `crates/services/src/updates.rs` -- `Cause`, `run_going` (A2, `Covers`), `Work::securities_of` (not found left out of runs of all and scheduled), `UpdateState` (securities count).
- `crates/services/src/days.rs` -- `Services::today`, `day_zone()`; used by `entry.rs` (typed price), `studies.rs::price_is_stale`, `pdf.rs::utc_day`, `backups.rs::last_due`, `provider.rs::look_up`.
- `crates/report/src/price_age.rs` -- trading-day rule removed; `Day`, `DayZone`, `price_date_known` stay. `report/src/study.rs` -- PDF price text marks stale.
- `crates/server/src/{routes.rs,answers.rs}` -- watchlist and study JSON (`last_update`, `stale`, `days`), `covers`.
- `web/src/routes/{watchlist,provider,studies/[id]}`, `VerdictBar.svelte`, `web/src/lib/{commands,verdict}.ts`, `locales/*/{app,report}.ftl`, `docs/manual/*.tex`, `docker/eodhd-stand-in*`, `web/tests/browser/`.

## Tasks & Acceptance

**Execution:**
- [x] A -- four leftovers of PR #329 (since, covers, aria-busy, Refresh price focus), with tests.
- [x] `crates/services/src/days.rs` and its users -- one day in the zone; backup at 03:00 local.
- [x] `crates/services/src/studies.rs`, `crates/report` -- one stale rule; trading-day rule removed.
- [x] `crates/store`, `crates/services` -- last update, not found, runs leave it out; tests on fixtures.
- [x] `crates/server` -- JSON, levels.
- [x] `web`, `locales`, `docs/manual`, `docker` -- watchlist, verdict bar, provider banner, browser test.

**Acceptance Criteria:**
- WHEN a security has a split awaiting a decision and its run succeeded, the watchlist shall show no failure.
- WHEN the saved zone is unknown to the server, the pages that show a day computed from today shall say that days count in Europe/Zurich.

## Implementation Notes

- Implemented directly, not by a coding subagent: the machine allows one cargo command at a time, and each test run needs the shared test database. No independent review here: the lead runs it (`review: none`).
- Part A is commit 008b14a; part B one commit after it.
- **Constructed fixtures** (no EODHD request was made; the stand-ins only): `crates/services/tests/fixtures/eodhd-unreadable-constructed.json` (a 200 cut inside its JSON), beside the existing `eodhd-{302,401,402,403,429,500}-constructed.json`; `docker/eodhd-stand-in/{eod,fundamentals,splits}/CUT.SW` (copies of EXMPL.SW with a last session on 2026-11-30, so always stale), and the Caddyfile route that closes the connection of a run's price request for CUT.SW.
- `last_update` and the not-found row are pure (`services::updates::last_update`), unit-tested; the store returns at most 64 recent runs a security, since its latest fetch (`security_fetches`).
- The trading-day rule of `report::price_age` had no caller left in the web app; removed with its tests. `session_is_stale` is the one rule (verdict, validation, watchlist, PDF).
- **Not done here, known before the story:** the stand-in sessions of EXMPL.SW (17/18.12.2026) turn stale after 25.12.2026; `studies.test.ts` and `validation.test.ts` assert a fresh price and will fail then. Out of scope; to settle in a story of its own (dates relative to today in the stand-in, or a clock for the image test).

**Matrix audit:**

| Row | Check |
|-----|-------|
| E04-REQ-39 | `services/tests/pdf.rs::a_typed_price_and_the_pdf_take_the_day_of_the_zone`; `backups.rs` unit tests `a_backup_is_due_at_three_every_night_in_the_zone`, `a_change_of_zone_leaves_no_night_out`; `services/tests/backups.rs::the_nightly_backup_follows_the_installation_zone` |
| E04-REQ-40, 41 | `services/tests/failures.rs::failed_securities_keep_their_values_and_say_why` (unknown, 403, closed connection, unreadable) |
| E04-REQ-42, 43 | same test (`last_updates`, study JSON), `server/tests/http.rs` (watchlist and study JSON), `web/tests/unit/verdict.test.ts`, browser `failures.test.ts` (watchlist table and card, verdict bar, FR and EN) |
| E04-REQ-44 | browser `failures.test.ts` (budget stop banner, EN and FR); 429 stop: `services/tests/updates.rs::a_reached_limit_stops_every_request_until_the_next_day` |
| E04-REQ-45 | `failures.rs::without_a_key_each_security_bears_no_key`; `http.rs` (no_key on the watchlist line) |
| E04-REQ-46 | `failures.rs::failed_securities_keep_their_values_and_say_why` (next run asks A–D, then clears them) |
| E04-REQ-47–49 | `failures.rs::an_unknown_ticker_on_seven_runs_is_marked_not_found` (a 429 run between does not count, run 8 leaves it out, the count of securities, "Update" still asks, a fetch resets); unit test `the_last_update_and_the_runs_in_a_row` |
| E04-REQ-50 | `pdf.rs::a_price_is_stale_after_seven_calendar_days_in_the_zone` (zone boundary, verdict reasons, validation blocker, watchlist rule, PDF); `studies.rs` unit test `a_session_is_stale_after_seven_calendar_days` (across Christmas and New Year) |
| E04-REQ-51 | PDF ", stale"/", périmé" (above), `verdict.test.ts`, browser `failures.test.ts` |
| INV-8 | catalogue test of the web (`texts.test.ts`) and the report tests read every key in both languages |
| Waiting split | `failures.rs::a_waiting_split_is_no_failed_update` |
| Unknown zone | `pdf.rs` (PDF note and Zurich days); watchlist and study say it through `unknown_zone` (`http.rs` checks the field) |
| Levels | `failures.rs` (read-only reads `last_updates` and the study); updates refused to read-only: `updates.rs` and `http.rs` level matrix (`not_allowed`) |

## Plan Change Log

## Review Triage Log

**Pass 1 (lead, two independent reviews of PR #331 at 00e31ec): no important defect; ten points, all fixed.**

| # | Finding | Decision |
|---|---------|----------|
| 1 | Stand-in sessions of EXMPL.SW and SPLT.SW fixed on 17/18.12.2026: the image test fails from 25.12 | Fixed: `docker/test-image.sh` dates them D−2 and D−1 (UTC) in the copy; `studies.test.ts` reads them from it. Yearly figures come from earlier years; CUT.SW stays stale. `validation.test.ts` types its prices (no dependency). |
| 2 | Failed "Refresh price" did not read the study again | Fixed (`read()` before the refusal); browser check in `failures.test.ts` |
| 3 | `look_up` took the installation's day for split dates | Fixed: `calls::provider_day` (UTC), as runs and the store |
| 4 | A run that started before a fetch was ignored entirely | Fixed: `recent_outcomes` compares the result's `recorded_at`; test `a_fetch_during_a_run_clears_only_what_came_before_it` |
| 5 | "Covers" for a not-found security during a run of all | Fixed: `Covers::No`; test `a_run_of_all_does_not_cover_a_ticker_not_found`; admin manual |
| 6 | Missing checks | Fixed: `http.rs` stale line and study; `Services::watched` gives the line's `stale`, read by `pdf.rs` and the route; browser: not found (HAND.SW), unknown zone (`unknown-zone.test.ts`, zone written by the image test), no cause on EXMPL.SW, banner gone after a run without a stop |
| 7 | Stop banner not announced | Fixed: in a `role="status"` region kept in the page |
| 8 | Empty `mt-2` div on cards | Fixed: rendered only with something to say |
| 9 | "its price" wording | Fixed in EN, FR and the user manual |
| 10 | Budget comment untrue past midnight UTC | Fixed: the run needs more than one request whatever was used today |

## Design Notes

Choices made without a human (lead's mandate); the report names them.

- **Nightly backup at 03:00 in the installation's zone.** 02:00 UTC was 03:00 or 04:00 in Zurich. 03:00 local exists once on both nights the clock changes in Europe (02:00–02:59 is skipped or repeated); elsewhere `days::arrival` gives the first moment at or after it. "Done" stays "a nightly backup at or after the last due moment", so a night without the server is caught up at the next start; a change of zone moves the due moment by at most a day, giving at worst one extra backup, never a skipped night.
- **The last update** of a security is its latest run with a result for it; the first cause in phase order (split feed, then prices) is shown. A later successful run, or a member's fetch after it, clears it. A run that stopped before reaching it records the stop cause for it (budget, limit, key): shown, as E04-REQ-41 lists them. A server stopped mid-run records nothing: the earlier result stays.
- **Not found** counts answered runs only: `unknown_ticker` extends the streak, any other answer of EODHD ends it; runs that did not reach the security or got no answer (no result, stop causes, `network`, `no_unit`, `server`) are skipped. Seven make the mark; its date is the day of the first of the seven. Runs of all and scheduled runs leave it out; "Update" and a selection still ask it (a member asked), and their answer counts. A member's fetch after the mark (a row of `security_fetches`) resets it.
- **A waiting split is not a failure:** prices still run, the statements phase records nothing for a held security.
- Splits announced "from their date (UTC)" and the provider day stay UTC (epic decisions of 2026-12-20 and the EODHD day).
- An unknown saved zone: days count in Europe/Zurich, and the watchlist, the study and the PDF say so.
- REQ-44 in the browser uses a budget stop: a 429 would stop the shared test installation for the day. The 429 stop is checked in a services test.

## Verification

**Commands:**
- `cargo fmt --all --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all --locked` -- clean
- `cd web && npm run check && npm test` -- pass
- CI of the pull request, with the image test -- green
