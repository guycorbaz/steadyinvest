---
type: epic
title: "Market data arrives by itself"
parent: "initiative-steadyinvest-web"
covers: [CAP-4]
okrs: []
invariants: [INV-1, INV-2, INV-6]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions: []
refined: false
risk: high
---

# Market data arrives by itself

## Description

Prices and exchange rates update every night. New results and splits are shown beside the confirmed study and wait until a member accepts them.

## Outcome

Members open steadyinvest each day on current data, with every judgment exactly as they left it.

## Invariants

- **INV-1 — Judgments are human:** Automatic jobs and AI clients shall never create, change or confirm a judgment in a study.
- **INV-2 — Accepted facts:** A study's verdict and zones shall use only company data that a member accepted, with the latest price and trailing EPS.
- **INV-6 — Unconfirmed split:** IF a share split awaits confirmation, THEN the server shall suspend that security's price alerts.

## Done when

- After a nightly run, prices and rates are current and every stored judgment is unchanged.
- A new fiscal year appears beside the confirmed result and enters the study only after a member accepts it.
- A split suspends the price alerts of its security until a member confirms it.
- A failed update keeps the last dated values and its cause is visible.
- A server stopped for three days catches up in date order.

## Boundaries

- Non-goal: intraday prices and a second data provider.
- Not here: sending e-mails; owner: epic-warnings-and-reviews.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-architect.md, section 5
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-architect.md, section 3
