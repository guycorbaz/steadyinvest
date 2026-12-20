---
title: "An administrator runs an update by hand, one paced request at a time, within a daily budget"
type: feature
ticket: 1
created: '2026-12-20'
status: built
baseline_revision: '9522725be3a545828665ee31d0be4372c6f9877c'
route: full
route_source: auto
risk: high
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E04-REQ-01, E04-REQ-02, E04-REQ-03, E04-REQ-04, E04-REQ-05, E04-REQ-06, E04-REQ-07, E04-REQ-08, E04-REQ-09, E04-REQ-10, E04-REQ-11, E04-REQ-12, E04-REQ-13, E04-REQ-14, E04-REQ-15, E04-REQ-16, E04-REQ-17, E04-REQ-18, E04-REQ-19, E04-REQ-20, E04-REQ-21; INV-1, INV-4, INV-5, INV-8, INV-9

**Problem:** Prices arrive only when a member asks for one security at a time, and nothing counts what is asked of the EODHD account.

**Approach:** "Update now" on the "Data provider" page starts a run that fetches the closes of every followed or studied security through the one paced line, under a PostgreSQL role that writes facts, splits, rates, runs and the call count only. Every request, of a run or of a member, is counted before it leaves and refused past the daily budget or after the account's limit. The page shows the budget, the calls of the provider day and the last 30 runs.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-4 (Nothing erased), INV-5 (Exact amounts), INV-8 (Neutral wording), INV-9 (Secrets). One `Pacer` for runs and members. Count and refusal happen inside the turn, so that nothing leaves after a limit. The job's role is denied by default. Run log, refusals and logs hold codes, never the key or an address.

**Never:** a request to the real EODHD; a timer (story 3); splits, rates or statements work (stories 2, 5, 6: their phases are empty places in the order); time zones, staleness, causes on the watchlist and in the study, "not found" (story 4); a change of the fact revisions a study uses.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E04-REQ-01, 04, 21 | Update now | 3 new closes, the latest stored one repeated | New closes stored as traded with their dates; watchlist and verdict bar show the newest | — |
| E04-REQ-05, INV-4 | Corrected close | Other close for the latest stored session | Revision 2; revision 1 readable | — |
| E04-REQ-06 | First prices | No stored close | One request from 10 years back | — |
| E04-REQ-02 | Twice | Second "Update now" during a run | One run | `run_going` "A run is going" |
| E04-REQ-03 | Order | Every phase stubbed | splits, prices, rates, statements; each committed before the next | — |
| E04-REQ-07, 08 | One line | Run of 5 securities, a member fetches | Never two in flight; ≥ 1 s from end to start | — |
| E04-REQ-09 | Failure | One request fails | Sent once; the others go on | Cause in the log |
| E04-REQ-10, 11, 12 | Budget 12 | Fundamentals, failed price, 2 prices | 10 + 1 + 1; the last not sent | Member: `budget_reached` |
| E04-REQ-13 | 401, 403 | Constructed answers | Run stops, `key_refused`, no further request | — |
| E04-REQ-14, 15 | 429 with Retry-After, 402 | Constructed answers; restart | No request before the next UTC day; count and stop kept | Member: `provider_refused` limit |
| E04-REQ-16, 17 | Rights | Job role on each table | Writes its 8 tables only | PostgreSQL 42501 |
| E04-REQ-18, INV-1 | Digest | Validated study, run | Revisions, judgments and validations identical | — |
| E04-REQ-19, 20 | Log | Two runs, one with a failure | Start, end, kind, counts, cause, calls; calls of the day | — |
| INV-9 | Secrets | Run log, server log | No key, no address | — |
| Levels | Read-only, studies | Update now, budget | Refused; nothing changes | `not_allowed` |

</frozen-after-approval>

## Code Map

- `crates/ingestion/src/{pace.rs,error.rs,adapters/eodhd.rs,adapters/common.rs,fetch.rs}` -- the paced line; `EodhdProvider::get` is the one way out. Add the meter there, inside the turn. 402 falls into `Network` today.
- `crates/store/src/{rights.rs,lib.rs,securities.rs,runs.rs,testing.rs}` -- the application role, `add_facts` (revision on change only), backup runs, test helpers. `facts_of` reads every fact of a security on each study read: daily closes would multiply it.
- `crates/services/src/{lib.rs,provider.rs,backups.rs,studies.rs}` -- refusals, `within_wait`, the backup started in its own task (model of the run).
- `crates/server/src/{routes.rs,answers.rs,main.rs}`, `tests/http.rs` -- routes, codes, stop of the server, list of commands by level.
- `web/src/routes/{provider,backups}/+page.svelte`, `web/src/lib/commands.ts`, `locales/*/app.ftl`, `web/tests`, `docker/test-image.sh`, `docker/eodhd-stand-in*`.

## Tasks & Acceptance

**Execution:**
- [x] `crates/ingestion` -- `CallMeter` asked in the turn of each request; `fetch_closes` (dated closes as traded, oldest first); 402 as `Quota`; other statuses named; constructed split fixture.
- [x] `crates/store` -- migration `0010_runs.sql`; role `<database>_job` and `JobStore` with the only functions a run may use; call count, limit stop, budget, run log; a study reads its latest price only; rights test for both roles.
- [x] `crates/services` -- `calls.rs` (meter) and `updates.rs` (run, phases, log, budget); refusals; tests of the matrix with constructed answers.
- [x] `crates/server` -- routes, codes, stop.
- [x] `web`, `locales`, `docs/manual`, `docker` -- page, texts, manuals, browser test.

**Acceptance Criteria:**
- WHEN the server stops during a run, the run shall end with the cause "stopped with the server" and keep what it stored.
- WHEN a run died with its server, the page shall show it as stopped with the server, and the next run shall start.

## Implementation Notes

- Implemented in the main session, as for the stories before; one quick review by a subagent without context.
- Constructed, not recorded: `crates/services/tests/fixtures/eodhd-{401,402,403,429,500}-constructed.json`, `crates/ingestion/tests/fixtures/eodhd-eod-split-constructed.json`.
- "Update now" stays enabled during a run: a second window reads the refusal there.
- PR #325 was merged in from main; `main.rs` gives a run the same time to end as a backup.

## Plan Change Log

- 2026-12-20, lead: a 403 fails its security only; the matrix row "401, 403" reads as the story's table now does.

## Review Triage Log

Two independent reviews of PR #326 at bb14670, 2026-12-20, fifteen findings, each confirmed in the code:

- high, patched: the HTTP client followed redirects, unpaced and uncounted, and sent the address with the key as `Referer`. Neither happens now; tests with a constructed 302.
- medium, patched: a fetched line in the major unit on London, Johannesburg or Tel Aviv was refused for ever, in a run and by "Refresh price". Only a security that no fetch described is.
- medium, decided by the lead: 403 (see Design Notes).
- medium, patched: the stop after a limit could be lost with its request or with a failed write. A task of its own writes it, and the next request writes it again while only memory holds it.
- medium, patched: no pause at the start of a process; one second after a request that this side gave up. Now one pause, and 10 s.
- low, patched: a company fetch could spend 10 calls and stop at the budget. Its 12 must fit before the first; a run beside it may still take calls between its requests.
- low, patched: a run that broke off, or whose end the database refused, read as "stopped with the server". It bears `server`; an end refused is kept in memory and written at the next read or start. After a restart it reads as stopped with the server: nothing else is known of it then.
- low, patched: the stand-in answered in no time; a member who leaves during a run had no test.
- low, patched: manual, wording of the server stop, a failed read after a saved budget, a late read over a started run, the place of the status message.
- low, patched: digests of three more tables, the rights seen through views, partitions, columns, sequences, functions and memberships, the migration of a filled database.

Quick lens, 2026-12-20, eight findings:

- medium, patched: a limit answer that arrives after midnight UTC stopped the new day. The meter keeps the day of the request; unit test.
- medium, patched: the run going was found by its place in the list. The server now holds its identifier, read together with the log; test with a clock set back.
- medium, patched: the page stopped following after three failed reads. It follows like the backups page.
- low, patched: an old alert stayed above a working page.
- low, patched: a failed read could replace the refusal "A run is going".
- low, patched: the stop could take all of Docker's ten seconds. A run gets three, beside the backup.
- low, patched: a run without a key and without a security ended without a cause.
- low, text corrected: the securities left when the server stops have no result.

## Design Notes

Choices made without a human (lead's mandate); the report names them.

- **Log of calls, not a counter.** `provider_calls` holds one row per request, written before it leaves: the day's count and each run's calls are sums, survive a crash, and no role needs UPDATE. `provider_stops` holds the days on which EODHD said the limit is reached.
- **Runs are history.** `runs` (start), `run_results` (one line a security and phase, cause or none), `run_ends` (end, cause of a stop). A run without an end while none is going was cut with its server: shown so, nothing is rewritten.
- **One run at a time:** a PostgreSQL advisory lock on its own connection (AD-12); it ends with that connection.
- **A stop gives its cause to every security left**, so each security has a result. A stop of the server, or of its database, ends the run at once: the securities left have no result, and the run bears the cause.
- **Where a security starts.** "Refresh price" stores one session and may leave a hole before it. So a run starts at the latest session that a run stored; without one, at the first session that a fetch stored. This reaches back to the latest stored session or further, in the same single request. A price typed by a member is not a stored close.
  - Amended 2026-12-21 (lead, review of PR #329, story 9): while no run has stored a close, a run starts 10 years back, whatever a fetch stored; still one request. A fetch's close no longer counts.
- **401 stops the run as `key_refused`; 403 fails its security as `not_in_plan`**, and three in a row stop the run as `key_refused` (lead, 2026-12-20, owner to confirm). A security without an answer of EODHD neither adds to the three nor starts them again.
- **No key:** the run is recorded with the cause `no_key` and sends nothing (E04-REQ-45, ready for story 4).
- **Two causes beyond E04-REQ-41:** `no_close` (an answer without any close) and `no_unit` (a venue that quotes in hundredths, unit not learned yet): a wrong name would mislead (review checklist, 1).
- `splits` and `exchange_rates` are created empty: the rights of E04-REQ-16 can only be given and tested on tables that exist. Stories 2 and 5 may alter them freely.

## Verification

**Commands:**
- `cargo fmt --all --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all --locked` -- clean
- `cd web && npm run check && npm test` -- pass
- CI of the pull request, with the image test -- green
