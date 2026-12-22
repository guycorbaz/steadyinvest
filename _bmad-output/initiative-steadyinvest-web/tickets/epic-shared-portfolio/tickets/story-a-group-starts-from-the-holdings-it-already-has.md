---
id: 3
type: story
title: "A group starts from the holdings and cash it already has"
parent: epic-shared-portfolio
covers: [E05-REQ-42, E05-REQ-43, E05-REQ-44, E05-REQ-45]
invariants: [INV-4, INV-5]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [2]
refined: true
hitl: false
risk: medium
---

# A group starts from the holdings and cash it already has

## Description

A group that already owns shares types each holding once as an opening balance, with its quantity and its total cost in the quote currency and in CHF, and types the cash each bank account held, one entry per contributor, without inventing a deposit or a trade. Later entries build on these opening balances.

## Requirements

- **E05-REQ-42 — Opening holding:** WHEN a member with the studies level records an opening holding with a security, a bank account, a date, a quantity, its total cost in the quote currency and its total cost in CHF, the server shall add the holding without changing the account's cash.
- **E05-REQ-43 — Opening cash:** WHEN a member with the studies level records opening cash with a bank account, a date, an amount and its contributor, the server shall add it to the account's cash; the contributor follows the rules of a deposit (E05-REQ-09, 10), and cash paid in by several members is recorded as one opening entry per contributor.
- **E05-REQ-44 — Opening marked:** The entries list shall mark an opening holding and opening cash as "opening balance".
- **E05-REQ-45 — Opening fields:** IF an opening holding's quantity or one of its costs is not positive, THEN the server shall refuse it.

## Invariants & Boundaries

- Binding invariants: `INV-4` (Nothing erased), `INV-5` (Exact amounts)
- Must not change: the rules of S1 and S2 (known security, future date, more than held, correction by reversal) apply to opening entries too.
- Not here: a file import (the initiative excludes data import); members' shares, which cannot be attributed for opening cash (epic Boundaries).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E05-REQ-42 | Opening holding 50 NOVN.SW on 01.01.2026, cost CHF 4,000 in both currencies | Holding 50, average cost 80.00, cost CHF 4,000; cash unchanged | Automated test; browser test |
| E05-REQ-42 | Opening holding of a USD share, cost USD 5,000 and CHF 4,600 | Cost CHF 4,600 whatever the stored rates | Automated test |
| E05-REQ-43 | Two open members: opening cash CHF 2,345.60 without a contributor, then CHF 1,345.60 and CHF 1,000.00 from two contributors | Refused; then cash 2,345.60 with each contributor stored | Automated test; browser test |
| E05-REQ-44 | Entries list | Both marked "opening balance" | Browser test |
| E05-REQ-45 | Quantity 0; cost −1 | Refused | Negative test |
| E05-REQ-17, 32 | Correct the opening quantity; sell 60 of the 50 opened | Correction kept by reversal; sale refused with the quantity held | Automated test |
| E05-REQ-23 | Read-only member records an opening balance | `not_allowed` | Negative test |

Verify: The owner types two of his real holdings and his bank's cash as opening balances and finds them on the Portfolio page with their costs in CHF.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-portfolio/epic-shared-portfolio.md, section Requirements and owner question Q7
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-finance.md, section 3 (P1, "opening position")

## Notes

- Owner question that shapes this story: Q7 (opening balances typed by hand). If the owner chooses differently, this story changes alone.
- Assumption: an opening holding's average cost is its total cost divided by its quantity, in each currency; it enters the weighted average of later buys as one buy without fees.
