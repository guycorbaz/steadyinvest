---
type: epic
title: "The method follows the Handbook"
parent: "initiative-steadyinvest-web"
covers: [CAP-1]
okrs: []
invariants: [INV-2, INV-5]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions: []
refined: false
risk: high
---

# The method follows the Handbook

## Description

Zones, forecast prices and projections follow the owner's decisions, and market facts are modelled apart from judgments. Everything after this epic relies on these results, above all the automatic alerts.

## Outcome

A member gets zones, projections and forecast prices that match the Handbook and the owner's decisions.

## Invariants

- **INV-2 — Accepted facts:** A study's verdict and zones shall use only company data that a member accepted, with the latest price and trailing EPS.
- **INV-5 — Exact amounts:** The server shall store and calculate prices, quantities, amounts and rates as exact decimals.

## Done when

- On the reference case, the buy zone ends at 20.65 and the sell zone starts at 36.74.
- On a fixture whose earnings end far off their trend, the projection starts from the trend line and the gap is shown.
- A study without a projection shows a least-squares default with its calculation, and the default is not stored as a judgment before a member accepts it.
- A price below the forecast low reads as a forecast to review, and a price above the forecast high raises a signal.
- A dividend-supported low with yields of 2 % to 4 % and a dividend of 0.45 gives 11.25.
- A change of price leaves the stored judgments identical, byte for byte.
- Interim periods get their real length: for LVMH the last twelve months give 21.98 and not 49.92, the sum of four half-years.

## Boundaries

- Non-goal: web screens; the owner checks worked examples before and after.
- Non-goal: relative value with accounts in another currency than the quote is reported as a known limit.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-naic.md, sections 1 and 2
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-naic.md, sections Hand check and Defects
- tutorial — {project-root}/docs/NAIC/Stock Selection Guide Tutorial.pdf, section Projecting Future Results

## Notes

- Open question: From which measured spread around the line are earnings "too irregular"? A threshold to propose on real securities when this epic is refined.
