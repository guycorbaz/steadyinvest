---
id: 1
type: story
title: "An administrator runs an update by hand, one paced request at a time, within a daily budget"
parent: epic-automatic-data
covers: [E04-REQ-01, E04-REQ-02, E04-REQ-03, E04-REQ-04, E04-REQ-05, E04-REQ-06, E04-REQ-07, E04-REQ-08, E04-REQ-09, E04-REQ-10, E04-REQ-11, E04-REQ-12, E04-REQ-13, E04-REQ-14, E04-REQ-15, E04-REQ-16, E04-REQ-17, E04-REQ-18, E04-REQ-19, E04-REQ-20, E04-REQ-21]
invariants: [INV-1, INV-4, INV-5, INV-8, INV-9]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [epic-shared-studies]
refined: true
hitl: true
risk: high
---

# An administrator runs an update by hand, one paced request at a time, within a daily budget

## Description

"Update now" fetches the closes of every followed or studied security under a database role that can write facts only. Requests leave one at a time with a pause, within a daily call budget, and the "Data provider" page shows each run.

## Requirements

- **E04-REQ-01 — Update now:** WHEN an administrator chooses "Update now" on the "Data provider" page, the server shall start a run for every followed or studied security.
- **E04-REQ-02 — One run at a time:** IF a run is going, THEN the server shall refuse a second run with the reason "A run is going".
- **E04-REQ-03 — Phase order:** The server shall run the phases in the order splits, prices, exchange rates, statements, each phase committing its own results.
- **E04-REQ-04 — Prices:** During a run, the server shall fetch each security's closes from its latest stored session, that session included, and store them as traded.
- **E04-REQ-05 — Corrected close:** IF a fetched close differs from the stored close of its session, THEN the server shall add a revision and keep the earlier value.
- **E04-REQ-06 — First prices:** IF no run has stored a close of a security, THEN the server shall fetch its closes of the last 10 years, in one request.
- **E04-REQ-07 — One request at a time:** The server shall keep at most one EODHD request in flight, for runs and members' fetches together.
- **E04-REQ-08 — Pause:** The server shall start an EODHD request at least one second after the end of the previous one.
- **E04-REQ-09 — No repeat:** IF an EODHD request of a run fails, THEN the server shall not send it again during that run.
- **E04-REQ-10 — Calls counted:** The server shall count, per provider day, 10 calls for a fundamentals request and 1 for any other request, failed requests included.
- **E04-REQ-11 — Daily budget:** WHEN an administrator saves a daily call budget on the "Data provider" page, the server shall use it in place of 10,000 calls.
- **E04-REQ-12 — Budget reached:** IF a request would pass the daily budget, THEN the server shall not send it, for runs and members' fetches alike.
- **E04-REQ-13 — Key refused:** IF EODHD refuses the key, THEN the server shall stop the run and record "key refused".
- **E04-REQ-14 — Provider limit:** IF EODHD says the account's limit is reached, THEN the server shall send no request before the next provider day, despite any retry delay.
- **E04-REQ-15 — Kept over a restart:** The server shall keep the provider day's call count and a stop until the next provider day across a restart.
- **E04-REQ-16 — Job writes:** The job's database role shall have write rights only on facts, splits, exchange rates, runs and the call count.
- **E04-REQ-17 — Nothing else:** IF the job's role writes study data, a lock, a note, a concern, the watchlist or an account, THEN PostgreSQL shall refuse it.
- **E04-REQ-18 — Judgments untouched:** A run shall never create, change or confirm a judgment, a study revision or a validation.
- **E04-REQ-19 — Run log:** The server shall record each run with its start, end, kind, securities updated, securities failed with their cause, and calls used.
- **E04-REQ-20 — Provider page:** The "Data provider" page shall show the budget, the calls used this provider day and the last 30 runs.
- **E04-REQ-21 — Price follows:** WHEN a run stores a newer close, the watchlist and the verdict bar shall show that price and its session date.

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-8` (Neutral wording), `INV-9` (Secrets)
- Not here: the scheduled run; story 3. This story has no timer: the first real run is the owner's "Update now".
- Not here: the split, rate and statements phases; stories 2, 5 and 6 fill them in the order of the phase requirement.
- Must not change: the paced line of E03-REQ-08 — the run and members' fetches share the one `Pacer`; the key stays in its file and out of the run log (E03-REQ-03).
- Must not change: the fact revisions a study uses (E03-REQ-25, 26); only price and trailing EPS follow.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E04-REQ-01, E04-REQ-04, E04-REQ-21 | "Update now"; stand-in gives 3 new closes for NESN.SW and repeats the latest stored one | New closes stored as traded with their session dates; watchlist and verdict bar show the newest | Automated test |
| E04-REQ-05 | Stand-in gives a corrected close for the latest stored session | A revision; the earlier value stays readable | Automated test |
| E04-REQ-06 | A security without closes | One request from 10 years back | Automated test on the request |
| E04-REQ-02 | "Update now" twice in a row | One run; the second refused with "A run is going" | Browser test |
| E04-REQ-03 | Run with every phase stubbed | Phases in the order splits, prices, rates, statements; each commits before the next | Automated test |
| E04-REQ-07, E04-REQ-08 | A run of 5 securities while a member fetches a ticker | Never two requests in flight; each starts at least 1 s after the previous ended | Automated test, set clock, stand-in recording times |
| E04-REQ-09 | Stand-in fails one request | Sent once in the run | Automated test counting requests |
| E04-REQ-10, E04-REQ-11, E04-REQ-12 | Budget 12; a fundamentals request (10), one failed price request, 2 more price requests | Count 10 + 1 + 1; the last request not sent; a member's fetch refused with "daily budget reached" | Automated test |
| E04-REQ-13 | EODHD answer 401 | Run stops; "key refused" recorded; no further request | Automated test on a constructed fixture |
| E04-REQ-13 | EODHD answer 403 for one security; then for three in a row | That security fails with "not in the subscription" and the run goes on; after the third in a row the run stops as "key refused"; each failed request is counted | Automated test on a constructed fixture |
| E04-REQ-14 | Recorded 429 with Retry-After, and 402 | No request until the next provider day, from the run or a member | Automated test on fixtures, set clock |
| E04-REQ-15 | Restart the server after a 429 and after 37 calls | Still stopped; count still 37 | Automated test |
| E04-REQ-16, E04-REQ-17 | Job role writes each table | Allowed on facts, splits, rates, runs, call count; refused on studies, study revisions, study revision facts, validations, locks, notes, concerns, watchlist, members | Rights test at every build |
| E04-REQ-18 | Digest of every study revision, judgment and validation before and after a run | Identical | Automated test |
| E04-REQ-19, E04-REQ-20 | Two runs, one with a failed security | Both listed with start, end, kind, counts, cause and calls; calls of the provider day shown | Browser test |
| INV-9 | Run log, logs of a run, error texts | No key and no request address | Automated test |
| Levels | A studies or read-only member calls "Update now" or saves the budget | Refused; nothing changes | Negative test |

Verify: The owner chooses "Update now" with a few securities, finds the new prices on the watchlist, the run in the log, and the same call count as on the EODHD dashboard.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-automatic-data/epic-automatic-data.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-1, AD-3, AD-7, AD-12, AD-17)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 3 (Data provider)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- code — {project-root}/crates/ingestion/src/pace.rs (the paced line of E03-REQ-08), {project-root}/crates/ingestion/src/error.rs (`Quota`), {project-root}/crates/store/src/rights.rs (the application role)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-architect.md, section 5

## Notes

- Step for a person: the owner chooses "Update now" on a few securities and compares the calls used with the EODHD dashboard. Builders use recorded EODHD answers and the stand-in only; no request with the real key without the owner's say-so.
- Check beyond the criteria (high risk): run the rights test against both roles (AD-7), and search one run's logs for the key text.
- Assumption: budget 10,000 weighted calls a day, provider day = UTC day, pause 1 s (epic Notes).
- Assumption: the job's role is denied by default; a table is writable only when `store` lists it for the job (AD-7).
- Assumption: EODHD's `close` is the price as traded; checked on a recorded answer around a known split.
- Decision (lead, 2026-12-20, owner to confirm after the first real run): an answer 403 fails its security only, because EODHD also answers 403 for what a subscription does not cover; three in a row stop the run as "key refused". This replaces the first table, where 403 stopped the run at once.
- Assumption: the run log keeps every run; the page shows the last 30.
