---
id: 7
type: story
title: "A member validates a study and compares with the validation"
parent: epic-shared-studies
covers: [E03-REQ-91, E03-REQ-92, E03-REQ-93, E03-REQ-94, E03-REQ-95, E03-REQ-96, E03-REQ-97, E03-REQ-98, E03-REQ-99, E03-REQ-100, E03-REQ-101, E03-REQ-102, E03-REQ-103, E03-REQ-104, E03-REQ-105]
invariants: [INV-1, INV-3, INV-4, INV-5, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [4, 5]
refined: true
hitl: false
risk: high
---

# A member validates a study and compares with the validation

## Description

A member validates a study once nothing blocks it, and the verdict keeps the validator's name and date. A later change shows the study as changed, and the member compares it with the validation.

## Requirements

- **E03-REQ-91 — Blockers:** WHILE the lock holder edits, the web application shall list what blocks validation, each item leading to its place.
- **E03-REQ-92 — Validate disabled:** WHILE the list of blockers is not empty, the web application shall keep "Validate" disabled.
- **E03-REQ-93 — Unchecked cell:** IF a cell that the verdict uses is untagged, "to review" or missing, THEN the server shall refuse validation with the reason.
- **E03-REQ-94 — Proposed value:** IF the study holds a proposed value, THEN the server shall refuse validation with the reason.
- **E03-REQ-95 — Empty judgment:** IF a judgment that the verdict uses or the rationale is empty, THEN the server shall refuse validation with the reason.
- **E03-REQ-96 — Stale price:** IF the price is stale, THEN the server shall refuse validation and offer "Refresh price" or a typed price.
- **E03-REQ-97 — No lock:** IF the member does not hold the lock, THEN the server shall refuse validation.
- **E03-REQ-98 — Validate:** WHEN the lock holder validates a study, the server shall record the verdict with the validator's name and the date.
- **E03-REQ-99 — Rounded figures:** The server shall store the figures of a validated verdict rounded to 6 decimal places.
- **E03-REQ-100 — Tolerance:** The server shall count two verdict figures as equal when they differ by at most 0.000001.
- **E03-REQ-101 — Study state:** The web application shall show each study as "Draft", "Validated" or "Changed since validation".
- **E03-REQ-102 — Changed:** WHEN a judgment, or an accepted fact other than price and trailing EPS, changes after the validation, the server shall mark the study changed.
- **E03-REQ-103 — Criteria:** The web application shall name four SSG criteria: upside/downside at least 3, relative value under its ceiling, price in buy zone, appreciation at least double.
- **E03-REQ-104 — Difference band:** IF the zone, the method version or one of the four criteria differs from the validation, THEN the web application shall show a band.
- **E03-REQ-105 — Compare:** WHEN a member chooses "Compare with the validation", the web application shall show each validated figure beside its present value.

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-3` (One editor), `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-8` (Neutral wording)
- Not here: the difference band for parked data; epic-automatic-data.
- Not here: "Record a review"; epic-warnings-and-reviews.
- A price change alone does not mark the study changed; it can move the zone and so show the band.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-91, E03-REQ-92 | Study with 3 cells to review, 1 proposed value, empty rationale | Panel lists the three items, each leads to its place; "Validate" disabled | Browser test |
| E03-REQ-93, E03-REQ-94, E03-REQ-95, E03-REQ-96, E03-REQ-97 | Validation sent directly with each blocker alone; without the lock | Each refused with its reason; nothing changes | Negative test |
| E03-REQ-98, E03-REQ-101 | Validate a complete study | "Validated by <name> on dd.mm.yyyy"; state "Validated" | Automated test |
| E03-REQ-99, E03-REQ-100 | Validated verdict, then a growth rate that differs by 1e-23 | Stored figures have 6 decimals; the study stays "Validated" | Automated test |
| E03-REQ-102 | Change a judgment; change only the price | First marks "Changed since validation"; the second does not | Automated test |
| E03-REQ-103, E03-REQ-104, E03-REQ-105 | Change that moves the zone; change that moves one criterion; small change | Band for the first two only; compare shows both figures | Automated test |
| E03-REQ-20 | Studies list after validation and an edit by another member | Every column filled: state, zone, ratio, last validation, editor, notes | Browser test |
| E03-REQ-13 | Watchlist after validation | Zone of the validation shown | Browser test |

Verify: The owner validates a study, changes a judgment, sees "Changed since validation" and compares the figures; the studies list and the watchlist show the validation.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-5, AD-6, AD-8, AD-9, AD-10)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 4 (States of a study, Validation)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md

## Notes

- Decision: 2026-12-17, lead session on the owner's mandate: a stale price blocks validation; the member refreshes or types the price.
- Check beyond the criteria (high risk): validate every golden case, rebuild with the next rust_decimal version, and check that every study stays "Validated".
- Assumption: a price is stale after 7 calendar days (epic Notes).
