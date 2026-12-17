---
type: epic
title: "Multi-portfolio, multi-currency & full risk overlay"
parent: initiative-steadyinvest
covers: [R26, R27, R28, R37, R38, R39, R41, R44, R45, R48]
sources: [_bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md]
after: []
status: done
risk: low
---

# Multi-portfolio, multi-currency & full risk overlay

## Description

Multiple portfolios (one per bank/account), multi-currency holdings, the full transaction ledger
(partial sells, weighted-average cost basis, fees), dividends (gross in study / net reinvestable),
FX acquisition + consolidation (per-currency → per-bank → global), concentration on total capital,
provider fallback chain + rate-limit batching, and replacement-candidate surfacing on a sell.

## Outcome

Guy sees his risk per currency, per bank and in total across several portfolios, with a full ledger, dividends and dated FX rates.

## Requirements

- R1 (parent R26): [P2] The user can configure a preferred provider and a **fallback chain per field type** (price, fundamentals, FX), with the effective provider recorded.
- R2 (parent R27): [P2] The system respects a provider's declared **quotas/rate-limits** and **batches** watchlist/portfolio fetches to stay within them.
- R3 (parent R28): [P2] The system acquires, timestamps and retains **FX rates** per currency pair with a freshness state; FX is applied only at consolidation. The freshness state is the rate's visible date; no separate stale signal (réconcilié 2026-10-01 : story 6.6 AC2/AC4; issue #90 open).
- R4 (parent R37): [P2] The user can maintain **multiple portfolios** (one per bank/account).
- R5 (parent R38): [P2] The user can hold securities denominated in **multiple currencies**.
- R6 (parent R39): [P2] The user can record buy/sell **transactions** including partial sells (date, quantity, unit price, fees, currency) and edit/delete them; the cost basis is derived per Appendix A (weighted-average).
- R7 (parent R41): [P2] The user can record **dividends**; the study uses gross, the portfolio's reinvestable cash uses net per the withholding rule in Appendix A (one default rate, configurable, overridable per entry — réconcilié 2026-10-01 : story 6.4).
- R8 (parent R44): [P2] The system computes **capital-at-risk per currency → per bank → global total** in the reference currency (FX only at consolidation).
- R9 (parent R45): [P2] The system checks **concentration** against total invested capital and warns near a configured majority share.
- R10 (parent R48): [P2] On a sell, the system surfaces **replacement candidates** from the watchlist and flags re-concentration by sector/currency.

## Constraints

- NFR-C4: FX is applied **only at consolidation**; per-currency study results are independent of the chosen reference currency.

## Done when

- Holdings in several portfolios and currencies consolidate per currency, per bank and in total.
- FX is applied only at consolidation (NFR-C4).
- Partial sells keep a weighted-average cost basis.
- A provider's declared rate limit is respected, and the fallback chain fills a field the first provider lacks.

## References

- parent — _bmad-output/initiative-steadyinvest/initiative-steadyinvest.md, section Requirements
- prd — _bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md, section Functional Requirements
- architecture — _bmad-output/initiative-steadyinvest/architecture-steadyinvest/architecture-steadyinvest.md

## Notes

- Retrospective: epic-multi-portfolio-multi-currency-full-risk-overlay-retrospective.md
- Assumption: `Done when` was drafted by the v6 to v7 migration from the epic goal and its requirements; v6 had none. Guy confirms it.
