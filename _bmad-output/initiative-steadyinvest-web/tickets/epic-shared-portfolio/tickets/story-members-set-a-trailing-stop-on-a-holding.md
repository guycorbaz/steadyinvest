---
id: 6
type: story
title: "Members set a trailing stop on a holding, labelled as the group's rule"
parent: epic-shared-portfolio
covers: [E05-REQ-67, E05-REQ-68, E05-REQ-69, E05-REQ-70, E05-REQ-71, E05-REQ-72, E05-REQ-73, E05-REQ-74, E05-REQ-75, E05-REQ-76, E05-REQ-77]
invariants: [INV-4, INV-5, INV-7, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [5]
refined: true
hitl: false
risk: medium
---

# Members set a trailing stop on a holding, labelled as the group's rule

## Description

A studies member sets an optional trailing stop as a percentage on a holding. Its level follows the highest close since it was set and never falls on its own. The Portfolio page shows the level, the distance from the latest close and the fall to the stop in CHF, says when the close is at or below it, and labels it as the club's rule, not NAIC's.

## Requirements

- **E05-REQ-67 — Set a stop:** WHEN a member with the studies level sets a trailing stop of a percentage on a holding, the server shall record the percentage, the date and the author.
- **E05-REQ-68 — Percentage:** IF a stop percentage is not above 0 and below 100, or has more than 2 decimals, THEN the server shall refuse it.
- **E05-REQ-69 — Stop level:** The server shall compute a stop's level as the highest stored close since the stop was set, on today's share basis, times one minus the percentage; a stop set again after a removal or after its end starts again from its new date.
- **E05-REQ-70 — Closes only:** The stop level shall use the closes of the runs, never a typed price or an intraday price.
- **E05-REQ-71 — Change a stop:** WHEN a member changes a stop's percentage, the server shall add a record with the new percentage and its author, and the level shall keep its highest close.
- **E05-REQ-72 — Remove a stop:** WHEN a member removes a stop, the server shall add a record of the removal with its author.
- **E05-REQ-73 — Stop ends:** WHEN a holding's quantity reaches zero in every bank account, its stop shall end.
- **E05-REQ-74 — Stop shown:** The Portfolio page shall show each stop's percentage, level, the distance from the latest close in percent, and the fall to the stop in CHF.
- **E05-REQ-75 — Stop reached:** WHILE the latest close is at or below a stop's level, the Portfolio page shall say that the close is at or below the group's trailing stop, with both values and no advice.
- **E05-REQ-76 — Club rule:** The Portfolio page shall label each stop "Club rule, not part of the NAIC method", in English and in French.
- **E05-REQ-77 — Stop history:** The entries list shall show each setting, change and removal of a stop with its author.

## Invariants & Boundaries

- Binding invariants: `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-7` (Origin of a rule), `INV-8` (Neutral wording)
- Must not change: the closes as epic 4 stores them (raw, rebased through confirmed splits only on reading).
- Not here: the "stop reached" alert, its e-mail and its quick review (epic 6); the rescale by a split and the waiting split (S7); a fixed-level stop (owner question Q4).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E05-REQ-67, 69 | Stop 15 % set on day 1; closes 100, 130, 105 on days 1 to 3 | Level 110.50; "at or below" on day 3 (worked example E: no missed high) | Automated test |
| E05-REQ-69 | Closes fall after the stop is set | Level unchanged | Automated test; property test (level never falls while the percentage is unchanged) |
| E05-REQ-68 | 0; 100; 15.555 | Refused | Negative test |
| E05-REQ-70 | A typed price in a study above every close | Level ignores it | Automated test |
| E05-REQ-71 | Change 15 % to 10 % then to 20 %, highest close 130 | Levels 117.00 then 104.00; the dialog says that a looser percentage lowers the level (desktop defect D6) | Automated test; browser test |
| E05-REQ-72, 77 | Remove the stop | Removal listed with its author; no level shown | Automated test; browser test |
| E05-REQ-73, 69 | Sell the whole holding, buy it again; remove a stop and set it again | No stop on the new holding until one is set; a stop set again starts from its new date's close | Automated test |
| E05-REQ-74 | 100 shares, close 120, level 102, rate 1 | Distance 15.0 %; fall to the stop CHF 1,800 | Automated test; browser test |
| E05-REQ-75 | Close 84.10, level 85.00, study in buy zone | « Close 84.10, at or below the club's trailing stop 85.00 », zone shown beside, no advice; not by colour alone | Browser test; wording test |
| E05-REQ-76 | English and French | "Club rule, not part of the NAIC method"; « seuil suiveur », never « stop » alone in French | Catalogue test; browser test |
| E05-REQ-23 | Read-only member sets a stop | `not_allowed`; no button | Negative test |

Verify: The owner sets a 15 % trailing stop on a holding, reads its level, distance and the club-rule label, changes it to 10 % and finds both settings in the entries list.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-portfolio/epic-shared-portfolio.md, section Requirements and owner question Q4
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-11; Explicitly deferred decisions: whether a dividend adjusts a trailing stop)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 5 (Words: « seuil suiveur », club rule)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-finance.md, sections 1 and 4 (stop reached, closes only)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-finance.md, sections 2 and 3 (defects D5, D6; worked examples D and E; "fall to the stop")
- code — {project-root}/crates/core/src/risk/mod.rs (`ratchet_trailing_stop`, `stop_breached`; `capital_at_risk` is the disputed definition, not used)

## Notes

- Decision: 2026-12-22, planner: the level is computed on reading from every stored close since the first setting, so a day without a run misses no high (defect D5) and no ratchet value is stored; epic 6 records the alert events.
- Assumption: the first setting's highest close starts with the latest stored close of the day it is set.
- Owner question that shapes this story: Q4.
