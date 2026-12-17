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
companions:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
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

## Requirements

- **E01-REQ-01 — Desktop removed:** The repository shall contain only the crates that the web version keeps, after a tag marks the last desktop version.
- **E01-REQ-02 — Facts apart:** The engine shall receive the latest price and the trailing EPS as market facts, separate from the stored judgments.
- **E01-REQ-03 — Described facts:** Each market fact shall state its period or session date, its currency and its provider.
- **E01-REQ-04 — Real period length:** WHEN EODHD returns an interim period, the ingestion shall derive its length from its dates and the yearly total.
- **E01-REQ-05 — Contradicting periods:** IF interim periods do not add up to their fiscal year, THEN the ingestion shall mark them "to check".
- **E01-REQ-06 — Zones:** The engine shall divide the forecast range into 25 % buy, 50 % hold and 25 % sell.
- **E01-REQ-07 — Price below the low:** IF the price is below the forecast low, THEN the engine shall report "forecast to review" and no favourable criterion.
- **E01-REQ-08 — Price above the high:** IF the price is above the forecast high, THEN the engine shall report a signal beyond the sell zone.
- **E01-REQ-09 — Dividend-supported low:** The engine shall divide the present dividend by the highest yield of the period.
- **E01-REQ-10 — Default projection:** The engine shall propose a projection from a least-squares line on the logarithms of at most the last ten years.
- **E01-REQ-11 — Excluded year:** WHEN a member excludes a year, the engine shall calculate the line again without that year.
- **E01-REQ-12 — No line:** IF a kept year has no positive earnings, or fewer than two years remain, THEN the engine shall give a reason instead of a projection.
- **E01-REQ-13 — Proposed, not judged:** The engine shall mark a default as proposed and refuse to validate a result that uses it.
- **E01-REQ-14 — Distance to the line:** The engine shall report the gap between the line and the latest actual EPS.
- **E01-REQ-15 — Growth warning:** IF the proposed growth exceeds 20 % a year, THEN the engine shall report a warning without blocking.
- **E01-REQ-16 — Irregularity warning:** IF the typical spread around the line exceeds 25 %, THEN the engine shall report a warning without blocking.

## Story Coverage Matrix

| Story | Slice | Requirements | Invariants |
| --- | --- | --- | --- |
| **S1** | The repository holds only what the web version keeps | E01-REQ-01 | - |
| **S2** | Market facts are described and stay outside the judgments | E01-REQ-02, 03, 04, 05 | INV-2, INV-5 |
| **S3** | Zones and forecast prices follow the Handbook | E01-REQ-06, 07, 08, 09 | INV-5 |
| **S4** | A default projection extends the earnings trend | E01-REQ-10 to 16 | INV-2, INV-5 |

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

- Decision: 2026-12-17, the owner approved the four stories and a warning above a 25 % spread. The spread is `exp(σ) − 1`, with σ the population standard deviation on logarithms. On the twelve test securities it flags LVMH, ABB, SAP, Novartis and Samsung, between 29 % and 49 %. The others lie between 10 % and 25 %.
- Assumption: The displayed historical growth rate is the rate of the fitted line, and no longer the rate between the first and last year.
- Assumption: Sales use the same least-squares default as earnings.
- Decision: 2026-12-16, removing the desktop application is a story of its own, because a large deletion hides method changes in the same review.
- Decision: 2026-12-16, no separate product or architecture document for this epic: the owner's decisions, the study and the shared architecture settle it.
