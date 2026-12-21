---
id: 5
type: story
title: "Exchange rates arrive too, and a stopped server catches up"
parent: epic-automatic-data
covers: [E04-REQ-52, E04-REQ-53, E04-REQ-54, E04-REQ-55, E04-REQ-56, E04-REQ-57, E04-REQ-58, E04-REQ-59, E04-REQ-60]
invariants: [INV-1, INV-4, INV-5]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [4]
refined: true
hitl: false
risk: medium
---

# Exchange rates arrive too, and a stopped server catches up

## Description

Each run also stores the rate to CHF of each currency in use. A server that missed its update time runs at once on start, and each security and rate resumes from its latest stored session, oldest first.

## Requirements

- **E04-REQ-52 — Rates:** During a run, the server shall store the closing rate to CHF of each currency in use, for each session since its latest stored one.
- **E04-REQ-53 — Currencies in use:** The server shall count as in use each quote and statement currency of a followed or studied security, other than CHF.
- **E04-REQ-54 — Rates shown:** The "Data provider" page shall show the latest rate of each currency in use with its session date.
- **E04-REQ-55 — Failed rate:** IF a rate cannot be fetched, THEN the server shall keep the last rate with its date and record the cause in the run log.
- **E04-REQ-56 — Catch-up:** WHEN the server starts after a scheduled update time passed without a finished run, the server shall start a run at once.
- **E04-REQ-57 — Since the last session:** During a catch-up run, the server shall fetch each security's closes and each rate from its latest stored session, in one request each.
- **E04-REQ-58 — Session order:** The server shall store the sessions of one answer oldest first.
- **E04-REQ-59 — Interrupted run:** IF the budget or the provider limit stops a run, THEN the next run shall fetch each security and rate from its latest stored session.
- **E04-REQ-60 — Sessions covered:** The run log shall name the first and the last session that a catch-up run brought.

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-4` (Nothing erased), `INV-5` (Exact amounts)
- Not here: replaying missed days one by one for stops, valuation and alerts (AD-12); owners: epic-shared-portfolio and epic-warnings-and-reviews. This epic stores every missed session; they replay them.
- Not here: values in CHF; owner: epic-shared-portfolio, which reads these rates.
- Must not change: a study's verdict uses no rate; statements stay in their own currency (AD-3).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E04-REQ-52, E04-REQ-53 | Followed NOVN.SW (CHF/USD) and ASML.AS (EUR/EUR) | USD→CHF and EUR→CHF stored with session dates; no CHF→CHF request | Automated test |
| E04-REQ-54 | After the run | Page lists USD and EUR with latest rate and date | Browser test |
| E04-REQ-55 | Stand-in refuses the EUR pair | Last EUR rate and date kept; cause in the run log | Negative test |
| E04-REQ-56, E04-REQ-57, E04-REQ-58, E04-REQ-60 | Server stopped 3 days (set clock), started | One run at once; one request per security and per rate; sessions stored oldest first; log names first and last session | Automated test |
| E04-REQ-59 | Budget reached after the second security | Next run resumes each remaining security from its latest stored session | Automated test |
| INV-5 | Rates | Stored as NUMERIC, carried as strings | Schema test |

Verify: The server is stopped for three days (set clock) and started: one catch-up run brings the closes and rates of the three days, oldest first, and the log names them.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-automatic-data/epic-automatic-data.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-3, AD-12)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 3 (Data provider)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- code — {project-root}/crates/ingestion/src/provider.rs (`fetch_fx_rate`)

## Notes

- Decision: 2026-12-18, lead: catch-up works per security from its latest stored session; the day-by-day replay of AD-12 belongs to epics 5 and 6.
- Assumption: rates are against CHF (epic Notes).
- For this story (lead, 2026-12-20, review of PR #328): a scheduled run that crashes or is stopped keeps its row, and `runs.scheduled_for` is unique, so story 3 never serves that day again. The catch-up must count a day as served only by a finished run, or insert its own run without a day; `JobStore::day_served` and `start_run_for` in `crates/store/src/updates.rs` are where it changes.
- From story 4 (lead's build, 2026-12-21): a catch-up run is a run of all securities, so it leaves out those marked not found (services::updates::Work::securities_of) and counts in their 7-run row; last_update reads the split and price phases only, so a failed rate stays in the run log (E04-REQ-55) and marks no security.
