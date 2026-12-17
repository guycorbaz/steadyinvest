---
id: 3
type: story
title: "Zones and forecast prices follow the Handbook"
parent: epic-method-rules
covers: [E01-REQ-06, E01-REQ-07, E01-REQ-08, E01-REQ-09]
invariants: [INV-5]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md]
after: [1, 2]
refined: true
hitl: true
risk: medium
---

# Zones and forecast prices follow the Handbook

## Description

Zones, prices outside the forecast range and the dividend-supported low follow the Handbook and the owner's decisions. The owner reads the examples before and after.

## Requirements

- **E01-REQ-06 — Zones:** The engine shall divide the forecast range into 25 % buy, 50 % hold and 25 % sell.
- **E01-REQ-07 — Price below the low:** IF the price is below the forecast low, THEN the engine shall report "forecast to review" and no favourable criterion.
- **E01-REQ-08 — Price above the high:** IF the price is above the forecast high, THEN the engine shall report a signal beyond the sell zone.
- **E01-REQ-09 — Dividend-supported low:** The engine shall divide the present dividend by the highest yield of the period.
- **Local — Method version:** Each result shall state the new method version.

## Invariants & Boundaries

- Binding invariants: `INV-5` (Exact amounts)
- Must not change: average P/E values and the three other forecast-low options.
- Text for these messages in English and French belongs to the web epics.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E01-REQ-06 | Reference case g01 | Buy zone ends at 20.65 and sell zone starts at 36.74, rounded | Automated test |
| E01-REQ-06, limits | Price exactly on each zone limit | The limit belongs to the lower zone, as today | Automated test |
| E01-REQ-07 | Price just below the forecast low | "Forecast to review"; the upside/downside criterion is not met | Negative test |
| E01-REQ-07, equality | Price equal to the forecast low | Buy zone; upside/downside has no limit and meets its criterion | Automated test |
| E01-REQ-08 | Price just above the forecast high | Signal beyond the sell zone; no favourable criterion | Automated test |
| E01-REQ-09 | Yields from 2 % to 4 %, dividend 0.45 | 11.25 | Automated test |
| E01-REQ-09, no yield | No positive yield in the period | No dividend-supported low | Negative test |
| Local, method version | Any study | The result states the new version; a reference case with the old version fails | Automated test |

Verify: The owner reads a table of the eleven reference cases, before and after, and confirms the differences.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/epic-method-rules.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-10)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section Method
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-naic.md

## Notes

- Decision: 2026-12-16, a price below the forecast low is a forecast to review. This reverses decision H of 2026-10-01 (owner).
- Decision: 2026-12-17, approved by the owner: At a price equal to the forecast low, the criterion stays met, because the decision only concerns a price below it.
- Decision: 2026-12-17, approved by the owner: "The period" for the highest yield is the five years used for the average P/E values (Handbook, p. 50).
- Step for a person: the owner reads the before-and-after table.
- Added after the review: outside the range, a criterion whose figure would meet it is "withheld", a state of its own. It is not "unknown", since the figure is known.
- Known limit: a frozen verdict keeps the forecast prices and the price, not the price's position. The web report can derive it.
