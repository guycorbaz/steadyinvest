---
id: 2
type: story
title: "A member creates a study and reads it"
parent: epic-shared-studies
covers: [E03-REQ-16, E03-REQ-17, E03-REQ-18, E03-REQ-19, E03-REQ-20, E03-REQ-21, E03-REQ-22, E03-REQ-23, E03-REQ-24, E03-REQ-25, E03-REQ-26, E03-REQ-27, E03-REQ-28, E03-REQ-29, E03-REQ-30]
invariants: [INV-2, INV-4, INV-5, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [epic-method-rules, 1]
refined: true
hitl: false
risk: high
---

# A member creates a study and reads it

## Description

A member creates a study from a fetch or empty and reads it as the SSG form. The server calculates the verdict from the facts the study uses, and the price can be refreshed.

## Requirements

- **E03-REQ-16 — One study per security:** IF a study of the security exists, THEN the web application shall open that study instead of creating a second one.
- **E03-REQ-17 — New study:** WHEN a member creates a study after a fetch, the server shall fill its fact cells from the stored facts.
- **E03-REQ-18 — Partial fetch:** IF the fetch returns only part of the data, THEN the server shall create the study and mark each missing cell as missing.
- **E03-REQ-19 — Empty study:** WHEN a member creates an empty study, the server shall create it for figures typed by hand.
- **E03-REQ-20 — Studies list:** The web application shall list the studies with company, ticker, state, zone, upside/downside ratio, last validation, editor and number of notes.
- **E03-REQ-21 — Reading first:** The web application shall open a study for reading, as the SSG form with its header and sections 1 to 5.
- **E03-REQ-22 — Fold state:** The web application shall keep the fold state of each section per member and per study.
- **E03-REQ-23 — Source mark:** The web application shall show on each fact cell a mark of its source: provider or typed.
- **E03-REQ-24 — Cell details:** WHEN a member opens a cell, the web application shall show its source, date, author and earlier values.
- **E03-REQ-25 — Facts used:** The server shall record in each study revision which fact revisions the study uses.
- **E03-REQ-26 — Accepted facts kept:** WHEN a member fetches a studied security again, the server shall keep the fact revisions the study uses, except price and trailing EPS.
- **E03-REQ-27 — Refresh price:** WHEN a member with the studies level chooses "Refresh price", the server shall fetch the latest price with one paced request.
- **E03-REQ-28 — Server calculation:** The server shall calculate the zones, ratio and verdict from the facts the study uses, the latest price and the trailing EPS.
- **E03-REQ-29 — Number format:** WHEN a member chooses a number format in My account, the web application shall show numbers in that format.
- **E03-REQ-30 — Two currencies:** IF the statement currency differs from the quote currency, THEN the study header shall name both currencies.

## Invariants & Boundaries

- Binding invariants: `INV-2` (Accepted facts), `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-8` (Neutral wording)
- List columns that later stories fill (zone, ratio, last validation, editor, notes) show "—" until then; story 7 checks the full list.
- Parking of new facts after a fetch belongs to epic-automatic-data. Here a new fetch adds revisions that the study does not use.
- Must not change: the engine results; the golden cases pass.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-16 | Create a study of a security that has one | The existing study opens; no second one exists | Automated test |
| E03-REQ-17, E03-REQ-18, E03-REQ-19 | Full fetch; partial fetch; empty study | Cells filled; missing cells marked missing; empty form | Automated test |
| E03-REQ-20, E03-REQ-21, E03-REQ-22 | Studies list, then a study opened and a section folded | List shown; study opens for reading; fold state kept after sign-out | Browser test |
| E03-REQ-23, E03-REQ-24 | Open a fetched cell | Source mark; details give source, date, author and earlier values | Browser test |
| E03-REQ-25, E03-REQ-26 | Fetch again with a changed sales figure and a new price | Study keeps the earlier sales revision; price and trailing EPS follow; revision names the facts used | Automated test |
| E03-REQ-27 | "Refresh price" | One paced request; new price and date in the study | Automated test counting requests |
| E03-REQ-28 | Golden case loaded as a study | Server figures equal the golden figures; the browser calculates no financial value | Automated test |
| E03-REQ-29 | Formats 1'234.56, 1,234.56 and 1 234,56 | Numbers shown in each format | Browser test |
| E03-REQ-30 | Security quoted in GBP with statements in USD | Header names both currencies | Automated test |
| Done when | Restart the server | Study present and unchanged | Automated test |

Verify: The owner creates a study of NESN.SW, reads every section, refreshes the price, restarts the server and finds the study unchanged.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-2, AD-3, AD-5, AD-10)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 1, 3, 4 (Creating a study, Facts and judgments) and 6
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md

## Notes

- Check beyond the criteria (high risk): load every golden case as a study and compare all figures with the engine.
- Assumption: one study for each security (screens, section 4).
