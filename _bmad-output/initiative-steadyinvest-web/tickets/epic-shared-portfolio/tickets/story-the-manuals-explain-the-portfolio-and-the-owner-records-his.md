---
id: 8
type: story
title: "The manuals explain the portfolio, and the owner records his own"
parent: epic-shared-portfolio
covers: [E05-REQ-85, E05-REQ-86, E05-REQ-87, E05-REQ-88, E05-REQ-89]
invariants: [INV-7, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [7]
refined: true
hitl: true
risk: medium
---

# The manuals explain the portfolio, and the owner records his own

## Description

The user manual gains a portfolio chapter with the epic's worked examples, the administrator manual says what held securities add to the runs, and the glossary explains the new terms. The owner then records his own portfolio on his installation and checks the figures against his bank's statements.

## Requirements

- **E05-REQ-85 — User manual:** The user manual shall explain the Portfolio page: bank accounts, each kind of entry, corrections, the cost in CHF, market value and an incomplete total, stops as the group's rule, and splits.
- **E05-REQ-86 — Worked examples:** The user manual shall give the worked examples of the epic's "Done when" with their figures.
- **E05-REQ-87 — Administrator manual:** The administrator manual shall say that held securities join the runs and what they add to the daily call budget.
- **E05-REQ-88 — Glossary:** The glossary shall explain average cost, settled amount, market value, unrealised gain, weight, trailing stop and incomplete total, in English and in French.
- **E05-REQ-89 — Owner's trial:** WHEN the owner records on his installation an opening holding, a deposit, a buy, a dividend and a correction, the Portfolio page shall show the cash, quantity, cost and market value in CHF that the user manual's method gives.

## Invariants & Boundaries

- Binding invariants: `INV-7` (Origin of a rule), `INV-8` (Neutral wording)
- Must not change: the manuals' LaTeX style and the release chain (epic 2); the glossary's page and anchors (story 3.12).
- Not here: the warnings chapter (epic 6); portfolio access by key (epic-local-ai-agents, later).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E05-REQ-85, 86 | Built user manual PDF | Portfolio chapter with the split, currency, weight and correction examples and their figures; stops labelled as the club's rule | Manual build in CI; reading |
| E05-REQ-87 | Built administrator manual PDF | Held securities in the runs, about 2 calls a night each | Manual build in CI; reading |
| E05-REQ-88 | `/glossary` in English and French | Seven new terms, each with its anchor and one to three sentences | Browser test; catalogue test |
| E05-REQ-89 | Owner's installation, after the release that holds S1 to S7 | Owner's figures match his statements, or each difference is filed | Owner's trial (HITL) |
| INV-8 | Wording test over the new catalogue keys | No advice wording in either language | Catalogue test |

Verify: On his installation, the owner types his opening balances, records one real deposit, buy and dividend from his bank's statements, corrects one entry, and finds cash, quantities, costs and values in CHF that match.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-portfolio/epic-shared-portfolio.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (Structural seed and operations: manuals, cost)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 3 (Glossary)

## Notes

- Assumption: the owner's trial runs on a pre-release (rc) that holds S1 to S7; the release itself is a lead decision, not part of this story.
- Risk (medium): the owner's trial is the first review of the Portfolio page's design; findings become stories, as after rc.2 and rc.3.
