---
id: 7
type: story
title: "A confirmed split moves the holdings and the stops to the new shares"
parent: epic-shared-portfolio
covers: [E05-REQ-78, E05-REQ-79, E05-REQ-80, E05-REQ-81, E05-REQ-82, E05-REQ-83, E05-REQ-84]
invariants: [INV-4, INV-5, INV-6]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [6]
refined: true
hitl: false
risk: high
---

# A confirmed split moves the holdings and the stops to the new shares

## Description

When a member confirms a split of a held security, as epic 4 built it, the holdings read on the new shares: more shares at a lower cost per share, the same cost in CHF, the stop rescaled. While the split waits, the holding is marked provisional, so that a split never looks like a fall.

## Requirements

- **E05-REQ-78 — Rescale:** WHEN a member confirms a split of a security held, the server shall read each entry of that security dated before the split on the new shares: quantity times the ratio, cost per share divided by the ratio, cost in CHF unchanged.
- **E05-REQ-79 — Recorded:** The server shall record the rescale of the holdings with the split decision, its author and moment, in the transaction that confirms the split.
- **E05-REQ-80 — Stop rescaled:** WHEN a split of a held security is confirmed, the stop's highest close and level shall read on the new shares.
- **E05-REQ-81 — Split waiting:** WHILE a split of a held security suspends its price alerts (`price_alerts`, INV-6), the Portfolio page shall name the split on that holding, show its value, gain, weight and stop as provisional, mark the totals as incomplete, and show no "stop reached".
- **E05-REQ-82 — Entry after a waiting split:** WHILE a split of a security awaits a decision, the trade form for that security shall say that entries dated after the split are on the new shares.
- **E05-REQ-83 — Rejected split:** WHEN a member rejects a split, the server shall leave the holdings unchanged.
- **E05-REQ-84 — Splits in use:** The server shall apply to every holding the splits in use, history or confirmed, including to an entry recorded after the split's confirmation with an earlier date.

## Invariants & Boundaries

- Binding invariants: `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-6` (Unconfirmed split)
- Must not change: how a split is judged, confirmed or rejected and how a study is rescaled (`store::splits::judge`, `confirm_split`, epic 4 stories 2 and 8); the closes stay raw (AD-11).
- Not here: spin-offs, ticker changes and mergers (owner question Q11); the suspended price alerts themselves (epic 6 reads `price_alerts`).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E05-REQ-78, 80 | 10 shares bought at 600, stop 15 % from a highest close of 1,000 (level 850); 10:1 split confirmed, close 100 | 100 shares at 60, cost in CHF unchanged, level 85, not reached (epic Done when; worked example A) | Automated test |
| E05-REQ-79 | Confirm the split | Rescale recorded with the decision, author and moment in the same transaction; a failure stores neither | Automated test (fault injection) |
| E05-REQ-81 | Split waiting, close 100 after the split date, 10 shares on the old basis | Holding names "Split 10:1 of <date> awaiting a decision"; value, gain, weight and stop provisional; totals incomplete; no "stop reached" | Automated test; browser test |
| E05-REQ-82 | Trade form for that security while the split waits | The sentence about entries dated after the split is shown | Browser test |
| E05-REQ-83 | Reject the split | Holdings, cost and stop as before | Automated test |
| E05-REQ-84 | After the confirmation, record a buy dated before the split | Read on the new shares | Automated test |
| E05-REQ-84 | Opening holding dated before a split that is history | Read on the new shares | Automated test |
| E05-REQ-32 | After a 2:1 confirmed split, sell 20 of 10 old shares | Accepted: 20 held on the new shares | Automated test |
| Done when, end to end | One test: deposit, buy, dividend, 2:1 split confirmed, recorded EODHD answers | Expected cash, quantity, cost and market value in CHF at each step | Automated test |
| E05-REQ-81 | Announced split dated after today; split no longer listed | Announced: holding not provisional (alerts not suspended); no longer listed: provisional as long as `price_alerts` says suspended | Automated test |
| E05-REQ-97 (story 9) | 10 shares at 600, close 1,000 before a 10:1 split, close 100 after; split waiting, then confirmed | Weekly points after the split date provisional while it waits; after the confirmation the chart shows 10,000 before and after, no jump (added 2026-12-22 with story 9) | Service test (DB) |
| Property | Random buys, sells and splits in random recording orders | Quantity × cost per share and cost in CHF unchanged by a split; quantity by date matches a plain replay to 6 decimals | Property test |
| Review of #375, I1 (lead decision 2026-12-23) | A split confirmed, a sale after it, then a corrected ratio or a moved date that would leave the account below zero; then the sale corrected | The confirmation is refused, naming the account, the day and the quantity, and writes nothing; after the correction it goes through | Service test (DB) |
| Review of #375, I1 | While a split waits, an entry checked in every reading: without it, with each waiting split confirmed alone (as `judge` replaces the entry in use), and all together; 2:1 and 1:4 waiting, only the 1:4 confirmed | An entry that fails one reading is refused, the split named, inviting a decision first | Service test (DB) |
| Review of #375, I1 | A day below zero that nothing refuses (a split that came into use without a member) | The holding says « Quantity below zero on <date> », has no value, and the totals name the cause (`negative_day`) | Unit test |
| Review of #375, I2 | 10 shares through 1:3 (3.333333), sold 3 and 0.333333; 5:3 (16.666666), all sold | Nothing held: a remainder below 0.000001 share counts as zero in the holdings, the stops, the checks and `held_securities` | Unit and service tests |

Verify: In a test installation with recorded EODHD answers, the owner holds 10 shares bought at 600, sees the waiting 10:1 split mark the holding provisional, confirms it, and finds 100 shares at 60 with the stop at a tenth of its level.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-portfolio/epic-shared-portfolio.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-9, AD-11, built epic 4 story 2)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 3 (built epic 4 story 2: « Split 2:1 of … awaiting a decision »)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-finance.md, section 2 (defect D1, worked example A)
- code — {project-root}/crates/services/src/splits.rs (`confirm_split`, `price_alerts`, `reject_split`)
- code — {project-root}/crates/services/src/rescale.rs (exact rescale of a study)

## Notes

- Check beyond the criteria (high risk): a holding's quantity is read through the splits in use at each entry's date; the rescale record serves the history, the replay serves the numbers, and a test proves that both agree.
- Assumption: a rescaled cost per share is kept exact (no rounding) since the cost in CHF and the quantity carry the value; the display rounds.
- Assumption: confirming a split of a held security without a study stays possible, as epic 4 built it (`plan.study` is none); it still fetches the restated statements.
- From story 6 (review of PR #374, lead decision 2026-12-23): the quantities that end a trailing stop (`stops` in crates/services/src/stops.rs) and that allow setting one (`held_now` in crates/store/src/portfolio.rs) are summed from the entries as recorded, not rebased by the splits confirmed since; both are marked `// story 7:` and move onto the shares of now here.
- Review of PR #375 (lead decision 2026-12-23): a confirmation re-checks, under the lock of the portfolio, every bank account with the splits in use after it, and refuses one that would leave a day below zero (« le compte X tomberait sous zéro le JJ.MM : corrigez d'abord l'écriture »); while a split waits, an entry holds in each reading `judge` would give, one waiting split confirmed at a time and all together. Quantities are kept to 6 decimals in shares, a remainder below 0.000001 share counting as zero everywhere. A day below zero that nothing refused is named on the holding (`negative_day`) and left out of the totals, never reset in silence. Only the history entries of a first feed change what is in use without a member; any entry of a security, a dividend too, and an archiving read the holding again.
- Counter-review of PR #375: the cost of a holding is summed from the exact units, never from the quantity read to 6 decimals (10 shares for CHF 90,000 through 1:3: 3.333333 shares, CHF 90,000.00 on the page and in the record); the average is that cost divided by the quantity read. Every reading decides that a remainder is none through one function (`none_left`), per bank account, on the shares of the day of the account's latest entry and of the day it is read. The refusal of a confirmation says how many shares the account would lack.
