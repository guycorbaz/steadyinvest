---
id: 5
type: story
title: "The proposed projection and the verdict bar"
parent: epic-shared-studies
covers: [E03-REQ-68, E03-REQ-69, E03-REQ-70, E03-REQ-71, E03-REQ-72, E03-REQ-73, E03-REQ-74, E03-REQ-75, E03-REQ-76, E03-REQ-77, E03-REQ-78, E03-REQ-79, E03-REQ-80, E03-REQ-81, E03-REQ-82]
invariants: [INV-1, INV-2, INV-5, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [3]
refined: true
hitl: false
risk: medium
---

# The proposed projection and the verdict bar

## Description

The study shows the proposed growth with its warnings, and the member accepts it or types a value. The verdict bar keeps the zone, price, ratio and return in view.

## Requirements

- **E03-REQ-68 — Proposed value:** The server shall return the least-squares projection as a proposed value and never store it as a judgment.
- **E03-REQ-69 — Proposed display:** The web application shall show the proposed growth as "Proposed: x % a year" beside the growth judgments.
- **E03-REQ-70 — Growth warning:** IF the proposed growth exceeds 20 % a year, THEN the web application shall show "Above 20 % a year" without blocking.
- **E03-REQ-71 — Irregular earnings:** IF the typical spread around the line exceeds 25 %, THEN the web application shall show "Earnings too irregular for a line (spread x %)".
- **E03-REQ-72 — Accept:** WHEN the lock holder chooses "Accept", the server shall store the proposed value as that member's judgment.
- **E03-REQ-73 — Own value:** WHEN the lock holder types a growth value, the server shall store it as that member's judgment in place of the proposal.
- **E03-REQ-74 — Line without a year:** WHEN the lock holder excludes a year, the server shall propose the line again without that year.
- **E03-REQ-75 — No line:** IF the engine gives a reason instead of a line, THEN the web application shall show that reason beside the growth field.
- **E03-REQ-76 — Gap to the line:** The web application shall show the gap between the line and the latest actual EPS.
- **E03-REQ-77 — Verdict bar:** The web application shall keep the zone, the price and its date, the upside/downside ratio and the projected return at the top of the study.
- **E03-REQ-78 — Zone names:** The web application shall name the zones "buy zone", "hold zone" and "sell zone", and never show a verb of advice.
- **E03-REQ-79 — Below the low:** IF the price is below the forecast low, THEN the verdict bar shall show "Forecast to review", without a favourable mark.
- **E03-REQ-80 — Above the high:** IF the price is above the forecast high, THEN the verdict bar shall show "Above the forecast high" as a signal.
- **E03-REQ-81 — Ratio signs:** The web application shall show "∞" for a ratio without downside and "—" for an unknown ratio.
- **E03-REQ-82 — Provisional verdict:** IF an input of the verdict is not "validated", is proposed or is stale, THEN the web application shall hatch the verdict and show "Provisional".

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-2` (Accepted facts), `INV-5` (Exact amounts), `INV-8` (Neutral wording)
- The engine calculates the default, the warnings and the gap (epic-method-rules); this story shows them.
- Saturated colour goes to the three zones only (screens, section 1).
- Must not change: the engine results and the golden cases.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-68, E03-REQ-69 | Study without growth judgment | "Proposed: x % a year"; no judgment stored | Automated test |
| E03-REQ-70, E03-REQ-71 | Earnings growing 25 % a year; earnings with a 31 % spread | Each warning shown in text; entry still possible | Automated test |
| E03-REQ-72, E03-REQ-73 | Accept; then type another value | Judgment of that member each time, with author and date | Automated test |
| E03-REQ-74, E03-REQ-75 | Exclude a year; keep only one year | New proposal without the year; the reason shown beside the field | Automated test |
| E03-REQ-76 | Latest EPS far below the line | Gap shown | Browser test |
| E03-REQ-77, E03-REQ-78, E03-REQ-81 | Prices in each zone; ratio without downside; unknown ratio | Zone name, price and date, ratio and return in view; "∞" and "—"; no advice verb | Browser test |
| E03-REQ-79, E03-REQ-80 | Price below the forecast low; above the forecast high | "Forecast to review" without favourable mark; "Above the forecast high" | Automated test |
| E03-REQ-82 | One cell "to review"; a proposed value; a price 8 days old | Verdict hatched with "Provisional" in each case | Browser test |
| INV-1 | List of every study write | No write stores a proposed value without a member's command | Automated test |

Verify: The owner accepts the proposed growth of a study, types a high P/E, and sees the zone and the ratio change on the verdict bar.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-5, AD-6, AD-10)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 1, 4 (States of a study, Proposed projection) and 5
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md

## Notes

- Assumption: a price is stale after 7 calendar days (epic Notes).
