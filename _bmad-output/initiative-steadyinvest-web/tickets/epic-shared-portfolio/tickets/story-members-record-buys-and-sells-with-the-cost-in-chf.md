---
id: 2
type: story
title: "Members record buys and sells, and the cost in CHF keeps the rate of the purchase"
parent: epic-shared-portfolio
covers: [E05-REQ-26, E05-REQ-27, E05-REQ-28, E05-REQ-29, E05-REQ-30, E05-REQ-31, E05-REQ-32, E05-REQ-33, E05-REQ-34, E05-REQ-35, E05-REQ-36, E05-REQ-37, E05-REQ-38, E05-REQ-39, E05-REQ-40, E05-REQ-91, E05-REQ-92]
invariants: [INV-4, INV-5, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [1]
refined: true
hitl: false
risk: high
---

# Members record buys and sells, and the cost in CHF keeps the rate of the purchase

## Description

A studies member records a buy or a sell of a known security from a bank account, with the price, the fees and the amount the bank settled. The Portfolio page lists the holdings with quantity, average cost in the quote currency and cost in CHF at the rate of each purchase. Held securities join the runs, so their prices and rates arrive every night.

## Requirements

- **E05-REQ-26 — Buy:** WHEN a member with the studies level records a buy with a security, a bank account, a trade date, a quantity, a price in the quote currency, fees and the settled amount, the server shall add the quantity to that security's holding in that account and take the settled amount from the account's cash.
- **E05-REQ-27 — Sell:** WHEN a member with the studies level records a sell with the same fields, the server shall take the quantity from the holding and add the settled amount to the account's cash.
- **E05-REQ-28 — Known security:** IF a buy or sell names a security without a stored quote currency, THEN the server shall refuse it with `unknown_security`.
- **E05-REQ-29 — Trade fields:** IF the quantity or the price is not positive, the fees are negative, or the quantity has more than 6 decimals, THEN the server shall refuse the entry.
- **E05-REQ-30 — Proposed settled amount:** WHILE the bank account's currency is the quote currency, or its main currency for a price quoted in hundredths, the trade form shall propose quantity × price plus fees for a buy and minus fees for a sell as the settled amount, and the member may change it.
- **E05-REQ-31 — Rate of the trade:** WHILE the bank account's currency differs from the quote currency, the trade form shall show the rate that the settled amount implies, for the member to check against the bank's statement.
- **E05-REQ-32 — More than held:** IF an entry, its correction or its cancellation would leave a security's quantity in a bank account below zero on any date, THEN the server shall refuse it and give the quantity held on that date.
- **E05-REQ-33 — Average cost:** The server shall compute each holding's average cost per share by weighted average, fees included, in the quote currency and in CHF, converting fees paid in another currency at the trade's own rate (E05-REQ-31); a sell shall leave the average cost of the remaining shares unchanged. When the bank account is in the quote currency, the settled amount shall be the quantity × the price plus the fees for a buy, minus the fees for a sell, to the cent, and the server shall refuse another amount with the amount expected; the cost of a buy in the quote currency is then its settled amount. The server shall refuse a buy in a security's quote currency while shares held were bought in a former quote currency of that security; a sell takes those shares in their currency.
- **E05-REQ-34 — Cost in CHF:** The cost in CHF of a buy shall be its settled amount when the bank account is in CHF, otherwise its settled amount at the rate to CHF of the account's currency on the trade date; when the account is in the quote currency, the cost in CHF is thus the cost in the quote currency at that rate.
- **E05-REQ-35 — Rate on the trade date:** The server shall take the stored rate of the trade date, or of the latest session at most 7 days before it.
- **E05-REQ-36 — Typed rate:** IF no stored rate meets E05-REQ-35, THEN the trade form shall ask the member for the rate, and the server shall store it with the entry, marked as typed.
- **E05-REQ-37 — Cost keeps its rate:** The cost in CHF of a holding shall not change when an exchange rate changes.
- **E05-REQ-38 — Holdings:** The Portfolio page shall list each security held, with its symbol, company name, quantity, average cost in the quote currency and cost in CHF, summed over the bank accounts and with each account's quantity.
- **E05-REQ-39 — Closed holding:** WHEN a holding's quantity reaches zero in every bank account, the Portfolio page shall leave it out of the holdings and keep its entries.
- **E05-REQ-40 — Held in the run:** A run of kind "all securities" or "scheduled" shall update each held security, whether followed, studied or neither.
- **E05-REQ-91 — Rates of the holdings:** Every run that reads rates shall read the rate to CHF of each held security's quote currency other than CHF, whether the security is followed, studied or neither.
- **E05-REQ-92 — Split of a held security:** WHILE a split of a held security awaits a decision, the Portfolio page shall show it on the holding and let a member with the studies level confirm or reject it as the watchlist does, and the splits list of "Data provider" shall include it.

## Invariants & Boundaries

- Binding invariants: `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-8` (Neutral wording)
- Must not change: the phase order, pace, budget and run kinds of epic 4; a run of kind "one" or "selection" still takes only the securities asked.
- Not here: the holding's provisional state and the rescale of the holdings by a split (S7; until then a confirmed split changes only the study, as in epic 4); market value, gains and weights (S4); opening holdings (S3); dividends (S5); a split's effect on the holdings (S7). Trades never move a study, a judgment or the watchlist.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E05-REQ-26, 30 | CHF account, buy 10 NESN.SW at 90.00, fees 15.00 | Settled 915.00 proposed; holding 10; cash down 915.00 | Automated test; browser test |
| E05-REQ-30 | GBP account, buy 100 of a London share at 250 GBX, fees 5 | Settled GBP 255.00 proposed | Automated test |
| E05-REQ-31, 34 | CHF account, buy 100 at USD 100, fees CHF 50, settled CHF 9,050 | Form shows the implied rate 0.9000; cost CHF 9,050 | Automated test; browser test |
| E05-REQ-34, 35, 37 | USD account, buy settled USD 10,000 on a day with stored USDCHF 0.90; then a run stores 0.72 | Cost CHF 9,000 before and after the new rate (worked example C) | Automated test |
| E05-REQ-35, 36 | USD account, trade dated before any stored rate; stored rate 9 days earlier | Form asks the rate; stored with the entry, marked typed; a rate 5 days earlier is taken without asking | Automated test; browser test |
| E05-REQ-28 | Symbol never fetched, followed nor studied | `unknown_security` | Negative test |
| E05-REQ-29 | Quantity 0, −1, 1.1234567; price 0; fees −1 | Refused | Negative test |
| E05-REQ-27, 33 | Buy 10 at 100 fees 10; buy 10 at 120 fees 10; sell 5 | Average 111.00 before and after the sale; quantity 15; cash up by the settled amount | Automated test |
| E05-REQ-32 | Sell 20 of 15 held; back-dated sell before the buy; cancel a buy whose shares were later sold; sell from bank B of shares held in A | Each refused with the quantity held on that date | Negative test |
| E05-REQ-38 | Same security in two bank accounts | One line with the sum and each account's quantity | Browser test |
| E05-REQ-39 | Sell everything | Holding gone from the list; its entries stay | Automated test; browser test |
| E05-REQ-17 | Correct a buy's price | Holding and cost follow the replacement; the first entry kept with its author (epic Done when) | Automated test |
| E05-REQ-40 | Held security neither followed nor studied; nightly run on recorded EODHD answers | Its split feed and close are read | Automated test |
| E05-REQ-91 | CHF account holds a USD share that nobody follows or studies; nightly run on recorded answers | USDCHF read in the rates phase; the estimated length counts it | Automated test |
| E05-REQ-92 | Recorded split feed lists a 2:1 split of a held security that nobody follows or studies | The split shows on the holding and on "Data provider"; a studies member confirms or rejects it from the holding; read-only sees no button | Automated test; browser test |
| Flows | Buy and sell forms in English and French; phone width shows no form | Both work; no entry on a phone | Browser test |

Verify: The owner buys a CHF share and a USD share from his CHF bank account, sees each holding with its cost in CHF, sells part of one, and after "Update now" the cost in CHF of the USD share is unchanged.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-portfolio/epic-shared-portfolio.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-9, AD-10, AD-11, AD-12)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 3 (Portfolio)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-finance.md, section 2 (defects D4, D9, D10, D11, D12; worked example C)
- code — {project-root}/crates/core/src/risk/ledger.rs (`derive_position`, weighted average with fees)
- code — {project-root}/crates/store/src/updates.rs (`securities_to_update`, `currencies_of_securities`)

## Notes

- Check beyond the criteria (high risk): a property test replays random buys, sells, corrections and cancellations in random recording orders and checks that quantity and cost depend only on the entries in effect, by date; an entry and the positions derived from it are written in one transaction (AD-9).
- Assumption: the cost in the quote currency of a buy is quantity × price plus the fees converted at the trade's own rate; the builder documents the formula in the user manual draft for S8.
- Decision: 2026-12-22, lead session after the review of PR #357, the owner may revisit: two entries on the same date count the buys first, then by recording number; the trade time is not recorded. The result never depends on the order of recording, stays stable under corrections, never goes below zero within a day, and agrees with the end-of-day check of E05-REQ-32.
- Decision: 2026-12-22, lead session after the review of PR #357: in the quote currency, the settled amount is held to quantity × price ± fees to the cent (E05-REQ-33), so that the costs in the quote currency and in CHF agree and a typing error shows.
- Decision: 2026-12-22, planner, after the independent check: held securities join the runs here, so a waiting split of a security that only the portfolio holds must be decidable here too (E05-REQ-92): `store::splits::open_splits` and `currencies_of_securities` take only followed or studied securities today.
- Owner questions that shape this story: Q2 (one fees amount), Q6 (weighted average), Q8 (typed rate).
