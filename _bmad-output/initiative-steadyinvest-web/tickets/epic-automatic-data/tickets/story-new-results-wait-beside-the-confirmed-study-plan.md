---
title: "New results wait beside the confirmed study"
type: feature
ticket: 6
created: '2026-12-21'
status: built
baseline_revision: 'a2b10ccb7e8197d09be17a8d96da26c24dbf4f62'
route: full
route_source: auto
risk: high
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

**Traces:** E04-REQ-61, E04-REQ-62, E04-REQ-63, E04-REQ-64, E04-REQ-65, E04-REQ-66, E04-REQ-67, E04-REQ-68, E04-REQ-69, E04-REQ-70, E04-REQ-71; INV-1, INV-2, INV-4, INV-5, INV-8

**Problem:** The statements phase of a run is an empty place: new fiscal years and restated figures reach a study only through a member's fetch, and nothing tells members that new data waits.

**Approach:** The statements phase fetches the fundamentals and the daily bars of each due security (7 days since its last statements fetch, or every run when an administrator chooses daily), under every rule of the run, and stores yearly facts as revisions and interim periods with their measured length and check. A study keeps the fact revisions it pins; "New data waiting" is computed from the latest provider revisions it does not pin, shown as a band on the study and a mark in the lists, and `services` gives a latest-data result beside the confirmed one.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-2 (Accepted facts), INV-4 (Nothing erased), INV-5 (Exact amounts), INV-8 (Neutral wording). The job role only inserts; any new table is in the rights tests of both roles. A security whose split waits, whose split feed this run did not read, or that is marked "not found" in a run of all gets no statements. Price and trailing EPS follow without waiting (E03-REQ-26). Statement currencies feed the rates in use. No request to the real EODHD, no read of the real key.

**Never:** applying or declining a value (story 7, 4.7); confirming a split (story 8, 4.8); showing the latest-data result on a page; "review due" after interim results and Home (epic-warnings-and-reviews); writing a state on the study.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E04-REQ-61 | Frequency | Last statements fetch 6 and 7 days ago (set clock) | Only the 7-day one asks `/fundamentals` | — |
| E04-REQ-62 | Daily | Administrator saves daily | Statements fetched in each run | read-only / studies refused |
| E04-REQ-61 | Budget | Budget holds less than 11 calls | No fundamentals request; `budget_reached` | run stops as for prices |
| E04-REQ-63 | New period | New 2026 whose filing date equals its period end; old 2024 with a new filing date | Only 2026 pending, as new | — |
| E04-REQ-64 | Interim | LVMH-like half-years served as quarters | Months measured (6) stored; contradicting periods "to check" | — |
| E04-REQ-65, 70 | Validated study | Run brings 2026 and a restated 2024 | Revision, pinned facts, zone, verdict and state unchanged | — |
| E04-REQ-66 | Computed | Same | "New data waiting" read (year 2026, revised); no study row or revision written | — |
| E04-REQ-67, 68 | Band and mark | Same | Band "2026 results are available. Your judgments are unchanged." with "Review"; mark in list and watchlist | both languages |
| E04-REQ-69 | Two results | Same | `services` gives confirmed and latest-data results; confirmed equals the verdict shown | — |
| E04-REQ-71 | Draft | Draft study | 2026 pending as well | — |
| INV-1 | Judgments | Digest of judgments before and after | Identical | — |

</frozen-after-approval>

## Code Map

- `crates/services/src/updates.rs` -- `Work::work` (`Phase::Statements => Ok(())`), `update`, `securities_of` (split feed read, held, not found), `each_security` (403 count: `_ => KeyRefused`), `Cause`, `UpdateState`, `update_security` (`Phase::ORDER` find_map), `last_update` (splits, prices only).
- `crates/services/src/provider.rs` -- `facts(&FetchedFinancials)` (private), `look_up` → `store.record_company` with the accepted splits.
- `crates/ingestion/src/adapters/eodhd.rs` -- `company_answers` (fundamentals 10 calls `then` 2, eod, splits), `RawCompany::map(accepted, day)`; `fetch.rs` `FetchedCompany::canonical`; `interim.rs` `InterimPeriod` (no currency), `measure_periods`.
- `crates/store/src/securities.rs` -- `add_facts` (compares with the latest revision, typed included), `Origin::Run`; `splits.rs` `accepted_splits`; `updates.rs` `JobStore` (`record_facts`, `currencies_of_securities`); `studies.rs` (`YEARLY_KINDS`, `studies()`, pins in `study_revision_facts`); `rights.rs` `JOB_WRITES`; tests `store/tests/rights.rs`.
- `crates/services/src/studies.rs` -- `StudyView`, `ListedStudy`, `years`, `figures`; `provider.rs` `watched`; `crates/server/src/routes.rs` (`study_json`, `studies`, `watchlist`, provider state).
- `web/src/routes/{studies,watchlist,provider}/`, `web/src/routes/studies/[id]/+page.svelte`, `locales/*/app.ftl`, `docs/manual/*.tex`, `docker/eodhd-stand-in`, `docker/test-image.sh`, `web/tests/browser/`.

## Tasks & Acceptance

**Execution:**
- [x] leftovers -- `a_scheduled_run_waits_for_an_unwritten_end` waits until no run goes; `rateText` comment exact -- review of PR #332.
- [x] `crates/store` -- migration `0016_new_results.sql` (`statement_frequencies`, `interim_periods`); `add_facts` compares a yearly figure with the latest provider revision; `JobStore::{statements_fetched, statements_daily, record_statements}`; statement fact currency in `currencies_of_securities`; `Store::{save_statement_frequency, statements_daily, yearly_facts_of_studies}`; rights of both roles.
- [x] `crates/ingestion` -- `fetch_statements` (fundamentals then bars, budget held for both); `InterimPeriod.currency`.
- [x] `crates/services` -- statements phase; `Cause::StatementsNotInPlan`; `new_data` (pure) on study, list and watchlist; `study_results`; daily setting; tests.
- [x] `crates/server`, `web`, `locales`, `docs/manual` -- JSON, band with read-only Review lines, list and watchlist mark, daily statements on "Data provider", statements in the log; both manuals.
- [x] `docker` -- constructed RSLT.SW; browser test `new-results.test.ts`.

**Acceptance Criteria:**
- WHEN a run of one or a selection runs, the statements phase shall serve only its own securities, under the same frequency rule.
- WHEN only a restated figure waits, the band shall read "Revised figures are available. Your judgments are unchanged."

## Implementation Notes

- Implemented directly, not through a sub-agent: the machine allows one cargo command at a time, as for story 5.
- Leftovers of PR #332 are the first commit.
- Constructed fixtures (companies that do not exist, answers in the shape of EODHD's, no recorded answer of EODHD): every answer of `crates/services/tests/statements.rs` (WEEK.SW, SIXD.SW, BUDG.SW, FILE.SW, HALF.SW, KEEP.SW, TYPE.SW, AAA.SW to FFF.SW, CURR.SW); `docker/eodhd-stand-in/{fundamentals,eod,refresh/eod,splits}/RSLT.SW`, its sessions rewritten to today minus 2 and minus 1 by `docker/test-image.sh`; the fundamentals with 2026 that `web/tests/browser/new-results.test.ts` writes into the copy of the stand-in.
- The unit test `a_waiting_split_holds_the_statements_of_its_security_alone` built `Services` on the default EODHD address; once the statements phase sent requests, two targeted runs of it sent `/fundamentals` with the dummy key `key` there (answer: key refused). It now points at `http://127.0.0.1:9`. No real key was read.
- Matrix audit: E04-REQ-61 `statements_come_once_a_week_or_at_every_run` (6 vs 7 days), `the_budget_holds_the_statements_before_they_leave`; E04-REQ-62 same test (daily, run of one, read-only and studies refused), `http.rs` (route, rights list); E04-REQ-63 `a_new_period_counts_and_never_a_filing_date`; E04-REQ-64 `interim_periods_are_stored_measured_and_checked`; E04-REQ-65, 66, 69, 70, INV-1 `a_validated_study_keeps_its_verdict_beside_new_results` (digests of the study tables); E04-REQ-67, 68 same test (JSON, list, watchlist) and `new-results.test.ts` (FR and EN); E04-REQ-71 `a_new_period_counts_and_never_a_filing_date` (draft); the revised-only band `a_typed_figure_fetched_again_unchanged_waits_for_nothing` (`newest_year` none → JSON year null); split rule and 403 `statements_wait_for_the_split_feed_and_a_refused_plan_ends_their_phase`; currencies `the_currency_of_new_statements_feeds_the_rates_in_use`; rights `store/tests/rights.rs`.
- Not run here: the image test (`docker/test-image.sh`, which runs `new-results.test.ts`); CI runs it.

## Plan Change Log

- 2026-12-21: the Statements cause in the run log is a third group of `failures()` (`runs-failed-statements`), so that "Split feed" keeps its meaning.

## Review Triage Log

- 2026-12-21, pass 1: two independent reviews of PR #333 at 84b7a61 found no important defect. The lead's list was fixed:
  - Guard (own commit): `Services::new` takes the EODHD address, so there is no default. The `testing` feature of ingestion (enabled by the tests only, not by the release build) panics on eodhd.com and api.twelvedata.com. CI maps both hosts to 127.0.0.1.
  - Counts: a statements failure alone leaves its security updated. It counts apart in the log and the end message; the watchlist is unchanged.
  - Run length counts the daily statements and names the weekly ones. The statements text says both choices and 11 calls.
  - A hand-typed study waits only for a year later than its latest year (unit test). A provider value equal to the latest typed value adds no revision (`statements.rs`).
  - An answer about the ticker counts as a reading for the 7-day rule. Budget and the end of the phase retry (tests).
  - `aria-controls` target always rendered. Browser test reset in `afterEach`. `bandText` unit test with `year: null`. One sentence for `statements_not_in_plan`. Manuals updated (not found, order after the rates, counts, length).

## Design Notes

Choices made without a human (lead's mandate); the report names them.

- **Pending, computed:** for each yearly kind and year, the latest provider revision P. It waits when the study's latest revision pins neither P nor a later revision (a typed one) of the same figure. A yearly high or low waits only for a year that has a statement figure: the price range of the year under way moves every week and is no new result. A year is **new** when the study pins no statement figure of it; otherwise the figure is **revised**. Never stored.
- **Typed figures:** a fetched yearly figure is compared with the latest *provider* revision, so that a figure typed by a member and fetched again unchanged adds no revision (otherwise it would wait as restated every week). Prices keep the old rule.
- **Last statements fetch:** the latest member fetch (`security_fetches`) or statements result without cause, in days of the installation's zone; 7 days or more is due. A failure is due again at the next run (E04-REQ-46).
- **Which securities:** those a fetch described (a profile); a study typed by hand for a security that no fetch described gets none. The run writes no profile (job rights): the currency of the latest statement fact counts as in use, for the next run's rates.
- **Request:** fundamentals (10 calls) then the daily bars (1), the first leaving only if both fit; the bars give the yearly highs and lows, rebased by the accepted splits only. No price fact is stored from it (the prices phase does that); trailing EPS is.
- **403 three in a row** on statements ends the phase with `statements_not_in_plan`, as for rates.
- **"Review"** shows each waiting value beside the value in use, read-only, until story 7 adds apply and decline. The browser test uses a draft study (validated case: services tests).
- **Watchlist "Last update failed"** keeps reading splits and prices only; a statements failure shows in the run log.

## Verification

**Commands:**
- `cargo fmt --all --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all --locked -- --test-threads=4` -- clean
- `cd web && npm run check && npm test` -- pass
- CI of the pull request, with the image test -- green
