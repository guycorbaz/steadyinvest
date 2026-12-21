---
id: 7
type: story
title: "A member reviews the new data line by line"
parent: epic-automatic-data
covers: [E04-REQ-72, E04-REQ-73, E04-REQ-74, E04-REQ-75, E04-REQ-76, E04-REQ-77, E04-REQ-78, E04-REQ-79, E04-REQ-80, E04-REQ-81, E04-REQ-82, E04-REQ-83]
invariants: [INV-1, INV-2, INV-3, INV-4, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [6]
refined: true
hitl: false
risk: high
---

# A member reviews the new data line by line

## Description

The lock holder applies or declines each new value, then confirms or changes each judgment; until then the verdict stays on the facts accepted before. Every step enters the history.

## Requirements

- **E04-REQ-72 — Review lines:** WHEN a member chooses "Review", the study page shall show each pending value beside the value the study uses, one line each.
- **E04-REQ-73 — Lock needed:** IF a member without the study's lock applies or declines a line, THEN the server shall refuse it and change nothing.
- **E04-REQ-74 — Apply:** WHEN the lock holder applies a line, the server shall record that fact revision as accepted, with the member and the time.
- **E04-REQ-75 — Decline:** WHEN the lock holder declines a line, the server shall record the refusal and stop counting that fact revision as pending.
- **E04-REQ-76 — Confirm or change:** WHEN no line waits, the study page shall show "Confirm" and "Change" on each judgment that the verdict uses.
- **E04-REQ-77 — Verdict held:** WHILE a judgment awaits "Confirm" or "Change", the verdict shall use the facts accepted before the review, hatched with "New data under review".
- **E04-REQ-78 — Switch:** WHEN the last judgment is confirmed or changed, the server shall calculate the verdict from the newly accepted facts.
- **E04-REQ-79 — Confirmation recorded:** WHEN the lock holder confirms a judgment, the server shall record the confirmation with the member, the time and the facts accepted.
- **E04-REQ-80 — Unfinished review:** The server shall count a review as unfinished from its first applied or declined line until each judgment the verdict uses is confirmed or changed.
- **E04-REQ-81 — Validation refused:** IF a review is unfinished, THEN the server shall refuse validation and list "Review of new data" among the blockers.
- **E04-REQ-82 — Validation band:** IF a study holds pending facts, THEN the difference band of the validation shall name the data waiting.
- **E04-REQ-83 — History:** The history shall list each applied line, declined line and confirmed judgment with its author and time.

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-2` (Accepted facts), `INV-3` (One editor), `INV-4` (Nothing erased), `INV-8` (Neutral wording)
- Must not change: the lock and version check of every study write (E03-REQ-32, 33); Undo stays inside the editing session.
- Must not change: the validation blockers of epic 3; one is added.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E04-REQ-72 | Study with 2026 pending and 2024 restated | One line per value: used value beside new value | Browser test |
| E04-REQ-73 | Apply or decline without the lock; with another member's lock | Refused; nothing changes | Negative test |
| E04-REQ-74, E04-REQ-75 | Apply 2026 sales, decline restated 2024 EPS | Acceptance recorded; declined revision no longer pending nor offered | Automated test |
| E04-REQ-76, E04-REQ-77 | Every line handled, judgments not yet confirmed | "Confirm" and "Change" on each judgment the verdict uses; verdict on the earlier facts, hatched "New data under review" | Browser test |
| E04-REQ-78, E04-REQ-79 | Last judgment confirmed | Verdict from the new facts; each confirmation recorded with member, time and facts | Automated test |
| E04-REQ-80, E04-REQ-81 | Validate after one applied line; after every judgment confirmed | Refused with "Review of new data"; then accepted | Negative and automated test |
| E04-REQ-82 | Validated study with pending facts, review not started | Validation possible; difference band names the data waiting | Browser test |
| E04-REQ-83 | After the review | History lists applied, declined and confirmed items with author and time | Browser test |

Verify: The owner applies the 2026 results of a study, confirms each judgment, sees the verdict switch, and finds each step in the history with their name.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-automatic-data/epic-automatic-data.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-5, AD-8, AD-9)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 4 (Facts and judgments, Validation, History)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md

## Notes

- Assumption: an unfinished review blocks validation; pending data without a review does not (epic Notes).
- Assumption: "Confirmed unchanged" counts as a confirmation of the judgment (r2-finance, stale study).
- Assumption: applying a value makes a validated study "Changed since validation" (E03-REQ-102).
- Assumption: a later revision of a declined value is pending again.
- From story 6: 'Review' on the study page (web/src/routes/studies/[id]/NewData.svelte) lists the waiting values read-only; pending is computed in crates/services/src/new_data.rs from the latest provider revision against the pins of the study's latest revision (a later typed pin counts as used): declined fact revisions must be subtracted there, and Services::study_results already gives the latest-data result.
