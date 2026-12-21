---
title: "Exchange rates arrive too, and a stopped server catches up"
type: feature
ticket: 5
created: '2026-12-21'
status: built
baseline_revision: '0d47911868c5c0d69106599c47aec7a6f527e2be'
route: full
route_source: auto
risk: medium
review: external
review_source: pinned
lenses_ran: []
review_loop_iteration: 1
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E04-REQ-52, E04-REQ-53, E04-REQ-54, E04-REQ-55, E04-REQ-56, E04-REQ-57, E04-REQ-58, E04-REQ-59, E04-REQ-60; INV-1, INV-4, INV-5

**Problem:** Runs bring splits and closes but no exchange rate, and a server that was down at the update time skips that day for good, also when its scheduled run was cut by a crash or a stop.

**Approach:** The empty rates phase fetches, for each currency in use other than CHF, the daily closes of `<CUR>CHF.FOREX` from its latest stored session (10 years back for the first), one request each, through the same paced, counted line; rates are stored as exact revisions, failures keep the last rate and go to the run log. The scheduler counts a day as served only by a finished run, so a server that starts after a missed update time runs at once; each result records the first and last session it brought, and the log shows them.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-4 (Nothing erased), INV-5 (Exact amounts). The rates phase follows every rule of a run: one request at a time, the run pause, counted calls, the budget, the provider-day stop, causes in the log, no repeat. A study's verdict uses no rate; statements stay in their own currency (AD-3).

**Never:** a request to the real EODHD or a read of the real key; values in CHF (epic-shared-portfolio); a day-by-day replay of missed days (AD-12, epics 5 and 6); the statements phase (story 6, 4.6).

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E04-REQ-52, 53 | Currencies | Followed NOVN.SW (CHF/USD), ASML.AS (EUR/EUR), a GBX line | USD, EUR, GBP rates stored with session dates; no CHF request; one request per currency | — |
| E04-REQ-52 | Corrected rate | Other rate for a stored session | Revision 2, revision 1 kept | — |
| E04-REQ-54 | Page | After the run | "Data provider" lists USD and EUR with latest rate and date; a currency without a rate says so | — |
| E04-REQ-55 | Failed pair | Stand-in refuses EUR | Last EUR rate and date kept; cause in the run log; others stored | — |
| E04-REQ-56 | Catch-up | Server stopped 3 days, started after 06:00 | One run at once; none when the day's run had finished | — |
| E04-REQ-56 | Cut run | Scheduled run without end, or ended `server_stopped` | Run again at start; once, also with two servers | — |
| E04-REQ-57, 58, 60 | Since last session | 3 missed sessions | One request per security and rate from the latest stored session; stored oldest first; log names first and last session | — |
| E04-REQ-59 | Interrupted | Budget reached after the second security | Next run resumes each remaining security and rate from its latest stored session | `budget_reached` in the log |
| INV-5 | Schema | Rates | NUMERIC, carried as strings | schema test |

</frozen-after-approval>

## Code Map

- `crates/services/src/updates.rs` -- `Phase::Rates` is an empty place in `Work::work`; `each_security` (pattern for the loop, 403 count, stop causes); `store_closes` (`since`, `FIRST_YEARS`); `Cause::of`; `UpdateState`; `start_run`.
- `crates/services/src/schedule.rs` -- `due_day(time, zone, now, since)`, `scheduled_update`, `next_run`; `watching_since` (lib.rs) goes.
- `crates/store/src/updates.rs` -- `start_run_for` inserts with `ON CONFLICT (scheduled_for)`; `day_served`; `record_result`; `last_runs`; `securities_to_update` (quote currency only).
- `crates/store/migrations/0010_runs.sql` -- `exchange_rates` exists, empty; `0012_schedule.sql` -- `runs.scheduled_for date UNIQUE`.
- `crates/store/src/rights.rs`, `crates/store/tests/rights.rs` -- `JOB_WRITES`; digests of tables per role.
- `crates/ingestion/src/adapters/eodhd.rs` -- `fx_pair_symbol` (`EURCHF.FOREX`), `fetch_closes` on `/eod` (same shape for a pair); `subunit::subunit_major` (GBX→GBP, ZAc→ZAR, ILA→ILS).
- `crates/services/tests/common/eodhd.rs` -- stand-in: `serve_prices`, `fail`, `seen`, `count`.
- `crates/server/src/routes.rs` (`runs`), `web/src/routes/provider/+page.svelte`, `web/src/lib/{runs,commands}.ts`, `locales/*/app.ftl`, `docs/manual/*.tex`, `docker/eodhd-stand-in*`, `docker/test-image.sh`, `web/tests/browser/`.

## Tasks & Acceptance

**Execution:**
- [x] `crates/store` -- migration `0015_rates_and_catch_up.sql`: drop the unique of `scheduled_for` (index kept), `run_results.first_session/last_session`, `rate_results` table, `exchange_rates.run_id`; `start_run_for` refuses a day only when a finished run served it, inside the run lock; `day_served(day, going)`; `currencies_of_securities`, `record_result_with`, `record_rates`, `record_rate_result`, `latest_rates`; `last_runs` gives rate failures and sessions; rights of both roles.
- [x] `crates/ingestion` -- `fetch_rate_closes(provider, currency, key, from)` on `<CUR>CHF.FOREX`.
- [x] `crates/services` -- rates phase; sessions brought per result; scheduler keyed on a finished run; `UpdateState.rates`; tests on the stand-in with the set clock.
- [x] `crates/server` -- JSON of runs (rate failures, sessions) and rates.
- [x] `web`, `locales`, `docs/manual` -- rates table, sessions in the log, rate failures, run length, both manuals.
- [x] `docker` -- stand-in pairs and a company in EUR/USD, dated D−2/D−1; browser test.

**Acceptance Criteria:**
- WHEN a run of one or a selection runs, the rates phase shall fetch only the currencies of its securities.
- WHEN a run stops before the rates phase, its currencies shall get no request, and the next run shall start each from its latest stored session.

## Implementation Notes

- Built in one session without a human (lead's mandate), implemented directly: one cargo command at a time on this machine. No independent review here (`review: none`): the lead runs it.
- **Constructed fixtures** (no EODHD request was made): `docker/eodhd-stand-in/refresh/eod/{EURCHF,USDCHF}.FOREX` (two sessions, dated D−2/D−1 by `docker/test-image.sh`), `docker/eodhd-stand-in/{fundamentals,eod,splits,refresh/eod}/FXCO.AS` (a company that does not exist, quoted in EUR, reporting in USD, copied from EXMPL.SW); the pair answers of `crates/services/tests/{rates,schedule}.rs` are written in the test with `closes(...)`. No recorded answer of a `.FOREX` pair exists in the repository; the shape is EODHD's `/eod`, as `fetch_fx_rate` of the desktop version already assumed.
- `studies.rs::a_price_in_hundredths_needs_a_fetch_first` now sees the GBP rate asked after the refused price: the run of one asks the rates of its security's currencies.
- Architecture AD-12 and screens section 3 carry "Built (epic 4, story 5)" lines; E04-REQ-101's "two requests a security" is amended by one request per currency (for H3).
- `updates::tests` flaked once on `TestDatabase::remove` under the parallel suite (connection to the test server); passed alone. Not related to this change.

**Matrix audit:**

| Row | Check |
|-----|-------|
| E04-REQ-52, 53 | `services/tests/rates.rs::each_currency_in_use_gets_its_rate_to_chf` (USD, EUR, GBP from GBX; no CHF; one request each, pause, one in flight); unit `the_currencies_in_use_are_main_currencies_other_than_chf` |
| E04-REQ-52 corrected | `rates.rs::the_next_run_resumes_each_rate_and_a_correction_adds_a_revision` |
| E04-REQ-54 | `rates.rs` (`update_state.rates`, absent before the first run); browser `web/tests/browser/rates.test.ts` (FR and EN, image test only) |
| E04-REQ-55 | `rates.rs::a_refused_rate_keeps_the_last_one_and_names_its_cause` (403, unknown pair, no close; watchlist unmarked) |
| E04-REQ-56 catch-up | `services/tests/schedule.rs::a_server_stopped_for_three_days_catches_up_at_once` (two servers at once, one run; no second) |
| E04-REQ-56 cut run | `schedule.rs::a_scheduled_run_cut_with_its_server_runs_again_at_the_start` (no end, `server_stopped` rerun; `budget_reached`, `server` do not) |
| E04-REQ-57, 58, 60 | `schedule.rs` catch-up test (from = latest stored, stored oldest first by id, sessions 15–19); `rates.rs` (sessions, oldest first); unit `the_sessions_brought_come_after_the_latest_stored_one` |
| E04-REQ-59 | `rates.rs::a_run_stopped_by_the_budget_resumes_from_the_latest_stored_sessions` |
| INV-5 | `rates.rs` (`exchange_rates.rate` numeric; strings in `routes.rs` JSON); `store/tests/securities.rs` float columns |
| Rights | `store/tests/rights.rs` (`rate_results` in the job's list; UPDATE/DELETE of `exchange_rates`, `rate_results` refused to both roles) |
| Run of one | `rates.rs::one_security_asks_its_own_currencies` (and read-only refused the page) |

## Plan Change Log

## Review Triage Log

### Pass 1 (2026-12-21): two independent reviews of PR #332 at 77e3fe5, run by the lead

No important defect. Nine points, each checked against the code, all fixed:

1. Three 403s on rates ended the run as `key_refused` (false; would skip statements). New cause `rates_not_in_plan`: it ends the rates phase only, the currencies left bear it, the run goes on. Texts EN/FR, administrator manual; test `three_refused_rates_end_the_rates_phase_alone`.
2. The end message counted securities only while the Not updated column added rates. Rates are now counted apart in both: column "N and M rates", end message plus a sentence on rates not updated (`runs-failed-rates`, `runs-done-rates`). Manual says so.
3. Sessions brought counted sessions a member's fetch had stored (first run, `since` None). `RunSecurity.latest` (max stored price session) is now the base; services test pins the sessions of a run whose closes repeat the fetches; updates.test.ts rows pinned to "—" or yesterday.
4. `pause-length-rates` takes a raw number with a Fluent plural (one/other) in EN and FR.
5. Rates show at most 6 significant decimals (from the first non-zero one below 1), half up, trailing zeros trimmed, through `amount()`; storage unchanged. `rateText` with a unit test.
6. User manual: "one request for each such currency". Administrator manual: currencies of "not found" securities are still asked in a run of all; a process killed mid-run runs the day again at the next start, within the budget; one server process per database only.
7. A failed rate logs "a rate to CHF is not updated" with `currency`, without the key.
8. Run of one past `ONE_WAIT`: the wait covers the whole task, rates included, and answers `OneUpdate::Going` (test at tests/updates.rs, "Going"); the run shows in the log. No change.
9. Tests added: `the_budget_or_the_limit_stops_the_rates_phase` (rates.rs) and `a_scheduled_run_waits_for_an_unwritten_end` (services updates.rs unit tests, REVOKE INSERT ON run_ends).

## Design Notes

Choices made without a human (lead's mandate); the report names them.

- **Served = finished.** A day is served by a scheduled run of that day with an end whose stop is not `server_stopped`. A run without an end, or stopped with the server, does not serve it. The unique of `scheduled_for` goes; the run lock (advisory, one run in the whole database) plus a check inside the insert keep one run per day, also with two servers. A run ended by `server` (database failure) serves the day, so that a broken database is not asked again every 15 s; same for budget, limit and key stops (E04-REQ-59 resumes at the next run).
- **Catch-up is the scheduled run of the latest due day**, kind `scheduled`, started at the first tick: `due_day` keeps only "after the last change of the schedule"; "since the scheduler watched" goes. Missed earlier days get no run of their own (lead, 2026-12-18): each security and rate resumes from its latest stored session.
- **Rate symbol:** `<CUR>CHF.FOREX` on `/eod`, as the desktop version already wrote it (`fx_pair_symbol`); no recorded answer exists, so the fixtures are constructed in EODHD's `/eod` shape.
- **Currencies in use:** quote and statement currency (latest profile, else the study) of the run's securities, hundredths mapped to their main currency, CHF left out. A run of all uses every followed or studied security, those marked "not found" included (they are still followed); a selection or one only its own.
- **Sessions brought:** sessions after the latest stored one at the start of the request (all of them for a first request). Each result records its first and last; a run line shows the earliest and latest of its results, for every run.
- **Rates in the log:** their own table `rate_results` (a currency is no security); the log lists failed rates apart from failed securities, so the count of securities stays right.
- **Run length** counts one more request per currency in use (amends E04-REQ-101's "two requests a security"; listed for H3).

## Verification

**Commands:**
- `cargo fmt --all --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all --locked` -- clean
- `cd web && npm run check && npm test` -- pass
- CI of the pull request, with the image test -- green
