---
id: 4
type: story
title: "A failed update keeps the last dated values and says why"
parent: epic-automatic-data
covers: [E04-REQ-39, E04-REQ-40, E04-REQ-41, E04-REQ-42, E04-REQ-43, E04-REQ-44, E04-REQ-45, E04-REQ-46, E04-REQ-47, E04-REQ-48, E04-REQ-49, E04-REQ-50, E04-REQ-51]
invariants: [INV-2, INV-8, INV-9]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [9]
refined: true
hitl: false
risk: medium
---

# A failed update keeps the last dated values and says why

## Description

A security that fails keeps its last price and date, and the watchlist, the verdict bar and the "Data provider" page say why. Days and the stale price follow one rule in the installation's time zone.

## Requirements

- **E04-REQ-39 — One day:** The server shall take today's date in the installation's time zone for a typed price, "Refresh price", the PDF and the nightly backup.
- **E04-REQ-40 — Kept values:** IF a security's update fails, THEN the server shall keep its last stored values with their dates.
- **E04-REQ-41 — Cause:** The server shall record each failed security's cause: no key, key refused, unknown ticker, limit reached, budget reached, network, provider error or unreadable answer.
- **E04-REQ-42 — Cause on the watchlist:** IF the last update of a security failed, THEN the watchlist line shall show the price date and "Last update failed" with the cause.
- **E04-REQ-43 — Cause in the study:** IF the last update of a studied security failed, THEN the verdict bar shall show the cause beside the price date.
- **E04-REQ-44 — Stopped run:** IF a run stops before its end, THEN the "Data provider" page shall show the cause of the stop above the run log.
- **E04-REQ-45 — No key:** IF no EODHD key is saved, THEN the run shall send no request and record "no key".
- **E04-REQ-46 — Next try:** WHEN a run starts, the server shall try again every security whose last update failed, except those marked "not found".
- **E04-REQ-47 — Not found:** IF EODHD does not know a ticker on 7 runs in a row, THEN the server shall mark it "not found" and stop requesting it.
- **E04-REQ-48 — Asked again:** WHEN a member fetches a ticker marked "not found", the server shall include it in later runs again.
- **E04-REQ-49 — Not found shown:** WHILE a ticker is marked "not found", the watchlist shall show "Not found by the provider since <date>".
- **E04-REQ-50 — One stale rule:** The server shall count a price as stale when its session is more than 7 calendar days before today.
- **E04-REQ-51 — Stale shown:** IF a price is stale, THEN the watchlist line, the verdict bar and the PDF shall mark its date as stale.

## Invariants & Boundaries

- Binding invariants: `INV-2` (Accepted facts), `INV-8` (Neutral wording), `INV-9` (Secrets)
- Not here: the e-mail to administrators on a failure; owner: epic-warnings-and-reviews.
- Must not change: a stale price blocks validation (E03-REQ-96) and hatches the verdict (E03-REQ-82); only the counting of days changes.
- Must not change: the reasons of a member's failed fetch (E03-REQ-07); the run uses the same codes.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E04-REQ-39 | Zone Europe/Zurich; a price typed at 00:30 local on 15.01 (23:30 UTC on 14.01) | Dated 15.01; PDF print day and backup due time follow the zone | Automated test, set clock |
| E04-REQ-40, E04-REQ-41 | Recorded answers: unknown ticker for A, 403 for B, network cut for C, bad JSON for D | A–D keep last price and date, each with its cause; the others updated | Automated test on fixtures |
| E04-REQ-42, E04-REQ-43 | The failed C above | Watchlist line and verdict bar show price date and "Last update failed: network" | Browser test, both languages |
| E04-REQ-44 | Recorded 429 halfway | Page shows "Run stopped: limit reached" above the log | Browser test |
| E04-REQ-45 | No key saved | Run recorded "no key"; stand-in received nothing | Automated test |
| E04-REQ-46 | Next run after the failures | A–D asked again | Automated test |
| E04-REQ-47, E04-REQ-48, E04-REQ-49 | A unknown on 7 runs, then a member fetches it | Marked and shown "not found", not requested on run 8; requested again after the member's fetch | Automated test |
| E04-REQ-50 | Sessions 7 and 8 calendar days back, across a holiday | 7 fresh, 8 stale, alike in verdict, validation, watchlist and PDF | Automated test |
| E04-REQ-51 | A stale price | Watchlist, verdict bar and PDF mark the date as stale, in text | Browser test and PDF test |
| INV-8 | New texts | In both catalogues; wording check passes | CI |

Verify: With the stand-in refusing one ticker, the owner sees that security keep its price and date with "Last update failed" and the cause, while the others update.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-automatic-data/epic-automatic-data.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-12, AD-17; Consistency conventions, Dates)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 3 (Watchlist, Data provider) and 4 (States of a study)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- deferred — {project-root}/_bmad-output/initiative-steadyinvest/deferred-work.md (two stale notions; UTC days of the typed price, "Refresh price" and the PDF)
- code — {project-root}/crates/services/src/studies.rs (`PRICE_STALE_DAYS`), {project-root}/crates/report/src/price_age.rs, {project-root}/crates/services/src/pdf.rs (`utc_day`), {project-root}/crates/services/src/backups.rs

## Notes

- Decision: one stale rule, 7 calendar days in the installation's time zone; `report::price_age` and its trading-day rule give way (epic Notes).
- Decision: one helper gives "today" in the installation's time zone; the four UTC days of the retrospective of epic 3 use it.
- Assumption: before an administrator saves a zone, the server counts days in Europe/Zurich.
- Assumption: the cause shown is the last run's; a later successful update clears it.
- Decision (lead, 2026-12-20, owner to confirm after the first real run): an answer 403 fails its security with the cause "not in the subscription" (`not_in_plan`) and the run goes on, as the table of this story asks; three in a row stop the run as "key refused". Built in story 1, in `services::updates`.
- From story 1 (2026-12-20): the run log already holds the causes of E04-REQ-41 and a run without a key (E04-REQ-45). Two causes were added, because another name would mislead: `no_close` (the answer holds no close) and `no_unit` (the exchange may quote in hundredths and no fetch has learned the unit).
