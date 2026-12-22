---
id: 5
type: story
title: "Members record dividends with the tax withheld, fees and other income"
parent: epic-shared-portfolio
covers: [E05-REQ-56, E05-REQ-57, E05-REQ-58, E05-REQ-59, E05-REQ-60, E05-REQ-61, E05-REQ-62, E05-REQ-63, E05-REQ-64, E05-REQ-65, E05-REQ-66]
invariants: [INV-4, INV-5, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [9]
refined: true
hitl: false
risk: medium
---

# Members record dividends with the tax withheld, fees and other income

## Description

A studies member records a dividend from the bank's statement: gross, tax withheld and its country, the amount settled. No withholding rate is guessed. Custody fees, interest and a withholding refund are recorded as fees or other income, and each holding shows the net dividends it brought in CHF.

## Requirements

- **E05-REQ-56 — Dividend:** WHEN a member with the studies level records a dividend with a security, a bank account, a pay date, the gross amount and the tax withheld in the dividend's currency, the country that withheld it, and the settled amount, the server shall add the settled amount to the account's cash.
- **E05-REQ-57 — No default withholding:** The server shall store the tax withheld that the member typed, zero allowed, and apply no default rate; WHEN the dividend's currency is the bank account's currency, the server shall refuse a settled amount above the gross amount less the tax withheld, giving that maximum (bank charges can only lower it). *(Settled-amount bound added on 2026-12-22, lead decision.)*
- **E05-REQ-58 — Withholding country:** The dividend form shall propose the country of the security's exchange as withholding country, and the member may change it.
- **E05-REQ-59 — Ex-date:** The server shall accept an ex-dividend date on a dividend, optional, not after its pay date.
- **E05-REQ-60 — Dividend after a sale:** The server shall accept a dividend of a security that the bank account held at any time before the pay date, even when no longer held.
- **E05-REQ-61 — Never held:** IF a dividend names a security that the bank account never held before the pay date, THEN the server shall refuse it with `not_held`.
- **E05-REQ-62 — Position unchanged:** A dividend shall change neither the quantity nor the cost of a holding.
- **E05-REQ-63 — Dividends shown:** The Portfolio page shall show for each holding the net dividends received in CHF: the settled amount for a bank account in CHF, otherwise the settled amount at the account currency's rate of the pay date, taken as E05-REQ-35 and E05-REQ-36 take a trade's.
- **E05-REQ-64 — Fee:** WHEN a member with the studies level records a fee with a bank account, a date, an amount and a reason, the server shall take the amount from the account's cash.
- **E05-REQ-65 — Other income:** WHEN a member with the studies level records other income with a bank account, a date, an amount and a reason, the server shall add the amount to the account's cash.
- **E05-REQ-66 — Withholding refund:** WHEN other income is marked as a withholding refund, the server shall store the country and, optionally, the dividend it refunds.

## Invariants & Boundaries

- Binding invariants: `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-8` (Neutral wording)
- Must not change: a dividend never adjusts a stop (owner question Q4) nor a study's present dividend judgment (INV-1).
- Not here: a reclaim of withholding tax, a tax report, no separate dividend yield of the portfolio (not in 1.0; dividends, fees and refunds are part of the time-weighted return through cash); dividends from EODHD's feed (members type them).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E05-REQ-56, 57 | NESN.SW dividend: gross CHF 300.00, withheld 105.00 (CH), settled 195.00 | Cash up 195.00; gross, withheld and country stored apart | Automated test; browser test |
| E05-REQ-57 | US dividend, withholding left empty | Refused as missing, never filled with a rate; 0 accepted when typed | Negative test; automated test |
| E05-REQ-58 | Dividend of a `.SW` security; of a `.US` one | Country proposed CH; US; changeable | Browser test |
| E05-REQ-59 | Ex-date after the pay date | Refused | Negative test |
| E05-REQ-60, 61 | Dividend paid after the final sale; dividend of a security never held in that account | Accepted (desktop defect D8); `not_held` | Automated test; negative test |
| E05-REQ-62 | Holding before and after a dividend | Same quantity and cost | Automated test |
| E05-REQ-63 | USD dividend settled into a USD account, rate of the pay date 0.88; another paid before any stored rate | Net dividends in CHF at 0.88; for the second the form asks the rate and stores it as typed | Automated test |
| E05-REQ-64, 65 | Custody fee CHF 80 "custody 2026"; interest CHF 3.20 | Cash down 80, up 3.20; reasons listed | Automated test |
| E05-REQ-66 | Refund CHF 45 marked withholding refund, country US, linked to a dividend | Stored with country and link; cash up 45 | Automated test |
| E05-REQ-17 | Correct a dividend's withheld amount | Reversal and replacement, first entry kept | Automated test |

Verify: The owner records a Swiss dividend from his bank's statement, with 35 % withheld typed by himself, and a custody fee; the cash and the holding's net dividends match the statement.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-portfolio/epic-shared-portfolio.md, section Requirements and owner question Q3
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md (reclaiming withholding tax is each club's business, epic Notes)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-finance.md, section 3 (withholding apart from fees; country; ex-date and pay date)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-finance.md, section 2 (defects D7, D8)

## Notes

- Assumption: the country of an exchange comes from the symbol's suffix by a fixed table (SW: CH, US: US, and the exchanges of the EODHD test); an unknown suffix proposes nothing.
- Assumption: a dividend's currency is the quote currency unless the member changes it, as some ADRs and dual listings pay in another currency.
