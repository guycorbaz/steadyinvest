---
type: epic
title: "One shared portfolio"
parent: "initiative-steadyinvest-web"
covers: [CAP-5]
okrs: []
invariants: [INV-4, INV-5, INV-6, INV-7]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions: []
refined: false
risk: high
---

# One shared portfolio

## Description

Members record trades, dividends, splits, named deposits and optional trailing stops. They see cash, gains and weights at market value in CHF, with a full history of corrections.

## Outcome

Members know what they own, what it cost and what it is worth in CHF, and can trace every entry.

## Invariants

- **INV-4 — Nothing erased:** Corrections to portfolio entries and studies shall add a record that names its author and keeps the earlier one.
- **INV-5 — Exact amounts:** The server shall store and calculate prices, quantities, amounts and rates as exact decimals.
- **INV-6 — Unconfirmed split:** IF a share split awaits confirmation, THEN the server shall suspend that security's price alerts.
- **INV-7 — Origin of a rule:** Stops, concentration and other portfolio risk rules shall be labelled as the group's own rules, not as NAIC rules.

## Done when

- A 10-for-1 split of 10 shares bought at 600 gives 100 shares at 60, with the stop rescaled.
- The cost in CHF keeps the rate of the purchase when the exchange rate moves.
- Weights use market value, and a missing or stale price marks the total as incomplete.
- Correcting a trade keeps the first entry with its author.
- With one active user, a deposit needs no choice of contributor.

## Boundaries

- Not in 1.0: returns, unit value, benchmark, members' shares and the diversification review; their data is stored.
- Non-goal: broker orders, tax returns and tax lots.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-finance.md, section 3
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-finance.md, sections 2 and 3

## Notes

- Open question: Who may claim back Swiss withholding tax for a club? The study could not open the federal leaflet; the data keeps gross, withheld and country apart.
