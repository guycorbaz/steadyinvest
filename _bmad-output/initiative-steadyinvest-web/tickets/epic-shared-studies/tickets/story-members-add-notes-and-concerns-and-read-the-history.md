---
id: 8
type: story
title: "Members add notes and concerns and read the history"
parent: epic-shared-studies
covers: [E03-REQ-106, E03-REQ-107, E03-REQ-108, E03-REQ-109, E03-REQ-110, E03-REQ-111, E03-REQ-112, E03-REQ-113, E03-REQ-114, E03-REQ-115, E03-REQ-116]
invariants: [INV-1, INV-4, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [7]
refined: true
hitl: false
risk: medium
---

# Members add notes and concerns and read the history

## Description

Members add signed notes and concerns without the lock, read the history of the study and open an earlier revision. On a phone they read the summary and add a note.

## Requirements

- **E03-REQ-106 — Note:** WHEN a member with the studies level adds a note, the server shall store it with its author and date, without the lock.
- **E03-REQ-107 — Note kept:** IF a request changes or deletes a note, THEN the server shall refuse it.
- **E03-REQ-108 — Correct a note:** WHEN a member chooses "Correct" on a note, the server shall store a new note that names the earlier one.
- **E03-REQ-109 — Concern:** WHEN a member marks a note as "Concern", the web application shall show it beside the verdict until it is withdrawn.
- **E03-REQ-110 — Withdraw:** WHEN the author withdraws a concern, the server shall add a record and keep the note.
- **E03-REQ-111 — Concern of a closed account:** WHEN an administrator withdraws the concern of a closed account, the server shall add a record that names that administrator.
- **E03-REQ-112 — Concern does not block:** The server shall accept a validation while concerns are open.
- **E03-REQ-113 — History:** The web application shall list the revisions of a study with author, time and kind of change.
- **E03-REQ-114 — Earlier revision:** WHEN a member opens an earlier revision, the web application shall show it for reading, with its verdict.
- **E03-REQ-115 — Copy a value:** WHEN the lock holder chooses "Copy this value" on an earlier judgment, the web application shall put that value in its field.
- **E03-REQ-116 — Narrow screen:** IF the screen is narrow, THEN the web application shall show only the verdict bar, the judgments, the notes and "Add a note".

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-4` (Nothing erased), `INV-8` (Neutral wording)
- One study holds one set of judgments; members' judgments are never averaged.
- Not here: "Record a review"; epic-warnings-and-reviews.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-106 | B adds a note while A edits | Note stored with B and the date; A keeps the lock | Automated test |
| E03-REQ-107, E03-REQ-108 | Change or delete a note; "Correct" | Change and delete refused; new note names the earlier one | Negative test |
| E03-REQ-109, E03-REQ-110, E03-REQ-112 | Concern added; validation; author withdraws | Concern beside the verdict; validation accepted; withdrawal adds a record and the note stays | Automated test |
| E03-REQ-111 | Account of the author closed; administrator withdraws; another member tries | Record names the administrator; the other member is refused | Automated test |
| E03-REQ-113, E03-REQ-114, E03-REQ-115 | History after entries, a note and a validation; open an old revision; copy a value | Each listed with author, time and kind; old revision for reading with its verdict; value put in its field | Browser test |
| E03-REQ-116 | Phone width | Verdict bar, judgments, notes and "Add a note" only | Browser test |
| Read-only | A read-only member adds a note | Refused; the action is hidden | Negative test |

Verify: While the owner edits, a second member adds a concern; the history lists it with the owner's entries, and a phone shows the summary and "Add a note".

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-9)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 3 (Phone) and 4 (Notes, History)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md

## Notes

- Assumption: only the author of a concern withdraws it, or an administrator when the author's account is closed.
