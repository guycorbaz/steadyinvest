---
type: epic
title: "Watchlist & single-portfolio risk"
parent: initiative-steadyinvest
covers: [R34, R35, R36, R40, R42, R43, R46, R47, R63]
sources: [_bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md]
after: [epic-proven-ssg-core-data-foundation, epic-provider-data-reconciliation]
status: done
risk: low
---

# Watchlist & single-portfolio risk

## Description

One honest picture of risk plus neutral alerts. Risk math comes from Epic 1 (`core`); current prices
come from Epic 3 (manual refresh) — sequence Epic 3 before Epic 4.

## Outcome

Guy sees the risk of one portfolio and gets neutral buy-zone, sell-zone and stop alerts, with every action left to his own hand.

## Requirements

- R1 (parent R34): [P1] The user can maintain a watchlist (add, edit, remove, reorder).
- R2 (parent R35): [P1] The system raises a **neutral in-app alert** when a watched security enters its buy zone.
- R3 (parent R36): [P1] The user can record holdings in a **single portfolio** (security, quantity, purchase price) in a single reference currency, and edit or remove a holding.
- R4 (parent R40): [P1] The user can trigger a manual price refresh recomputing each holding's zone and showing freshness.
- R5 (parent R42): [P1] The user can set a **trailing stop** per holding; it ratchets up only.
- R6 (parent R43): [P1] The system computes a **simple capital-at-risk** for the single portfolio per the formula in Appendix A.
- R7 (parent R46): [P1] On Sell-zone entry or stop breach, the system surfaces a **neutral fact** and offers manual actions (sell / raise stop), never auto-acting.
- R8 (parent R47): [P1] The **stop-loss takes priority over the Sell zone** (isolated business rule).
- R9 (parent R63): [P1] The user can configure providers/keys, the single global reference currency, risk thresholds, the label set (NAIC↔neutral) and locale number format — without a blocking setup flow. The zone nouns follow the active label set on every screen of the NAIC methodology and in its PDF — the study (SSG), the Comparison (Stock Comparison Guide), the portfolio Revue — with no exception; the screens outside the methodology stay neutral whatever the set: quick screen, criblage, holdings, watchlist, AI proposals, and the MCP server's codes (low / middle / high) (réconcilié 2026-10-01 : PR #275; owner decision Guy 2026-10-01, replacing the 2026-09-26 one that kept the Comparison and the PDFs neutral).

## Done when

- A watched security entering its buy zone raises a neutral in-app alert.
- Capital-at-risk is recomputed on every price refresh.
- A trailing stop only ever moves up.
- A sell-zone entry or a stop breach offers manual actions, the stop first, and never acts by itself.

## References

- parent — _bmad-output/initiative-steadyinvest/initiative-steadyinvest.md, section Requirements
- prd — _bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md, section Functional Requirements
- architecture — _bmad-output/initiative-steadyinvest/architecture-steadyinvest/architecture-steadyinvest.md
- design — _bmad-output/initiative-steadyinvest/ux-design-specification/ux-design-specification.md

## Notes

- Retrospective: epic-watchlist-single-portfolio-risk-retrospective.md
- Assumption: `Done when` was drafted by the v6 to v7 migration from the epic goal and its requirements; v6 had none. Guy confirms it.
- Waits on epic-proven-ssg-core-data-foundation because: the risk math.
- Waits on epic-provider-data-reconciliation because: current prices.
