---
id: 3
type: story
title: "A member enters figures and judgments"
parent: epic-shared-studies
covers: [E03-REQ-31, E03-REQ-32, E03-REQ-33, E03-REQ-34, E03-REQ-35, E03-REQ-36, E03-REQ-37, E03-REQ-38, E03-REQ-39, E03-REQ-40, E03-REQ-41, E03-REQ-42, E03-REQ-43, E03-REQ-44, E03-REQ-45, E03-REQ-46, E03-REQ-47, E03-REQ-48, E03-REQ-49, E03-REQ-50, E03-REQ-51]
invariants: [INV-1, INV-3, INV-4, INV-5, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [2]
refined: true
hitl: false
risk: high
---

# A member enters figures and judgments

## Description

A member takes the lock, checks or types each figure and types each judgment. Each confirmed entry is saved at once as a revision with its author.

## Requirements

- **E03-REQ-31 — Take the lock:** WHEN a member with the studies level chooses "Edit" on a study without a lock holder, the server shall give that member the lock.
- **E03-REQ-32 — Write without lock:** IF a study change comes without the valid lock, THEN the server shall refuse it and change nothing.
- **E03-REQ-33 — Version check:** IF a study change names an earlier study version, THEN the server shall refuse it and change nothing.
- **E03-REQ-34 — Editing session:** The server shall count an editing session from the taking of a lock to the end of that lock.
- **E03-REQ-35 — Confirmed entry:** WHEN the lock holder confirms a field by Enter, Tab or leaving it, the server shall save a new revision with author and time.
- **E03-REQ-36 — Escape:** WHEN the lock holder presses Escape in a field, the web application shall give back the previous value.
- **E03-REQ-37 — Save status:** The web application shall show "Saving…", "Saved at HH:MM" or "Not saved — Retry", and keep an unsaved value in its field.
- **E03-REQ-38 — Decimal input:** The web application shall accept a point or a comma as the decimal separator.
- **E03-REQ-39 — Untagged start:** The server shall store each fetched or typed cell without a tag.
- **E03-REQ-40 — Next unchecked:** WHEN the lock holder chooses "Next unchecked" or presses N, the web application shall move to the next untagged or "to review" cell.
- **E03-REQ-41 — Check a cell:** WHEN the lock holder presses Space on a cell, the server shall tag that cell "validated".
- **E03-REQ-42 — No bulk check:** The web application shall offer no action that tags more than one cell "validated".
- **E03-REQ-43 — Protected cell:** IF the lock holder clears "validated" on a cell, THEN the server shall tag that cell "to review".
- **E03-REQ-44 — Typed price:** WHEN the lock holder types a price, the server shall store it as a fact with that member as its source and the date.
- **E03-REQ-45 — Typed judgments:** The lock holder shall type the high and low P/E, the estimated high and low EPS, and the projected sales and EPS growth.
- **E03-REQ-46 — Forecast-low option:** The web application shall let the lock holder choose the forecast-low option (a to d) and type its inputs: recent severe low and present dividend.
- **E03-REQ-47 — Excluded year:** WHEN the lock holder excludes a year, the server shall record the exclusion as a judgment.
- **E03-REQ-48 — Rationale:** The server shall store the rationale text as a judgment.
- **E03-REQ-49 — Recalculation:** WHEN a fact or a judgment changes, the server shall calculate the zones, ratio and verdict again and return them.
- **E03-REQ-50 — Judgment basis:** WHEN a member sets a judgment, the server shall store its author, its date, the facts it started from and the method version.
- **E03-REQ-51 — Judgment details:** WHEN a member opens a judgment's details, the web application shall show its author, date, starting facts and method version.

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-3` (One editor), `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-8` (Neutral wording)
- The holder band, idle release, administrator end and undo come in story 4.
- The proposed projection and the verdict bar come in story 5; this story shows the calculated verdict as figures in the form.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-31, E03-REQ-32 | Change sent without the lock, then with it | First refused, nothing changes; second saved | Negative test |
| E03-REQ-33 | Two tabs with the same lock send a change on one version | Second change refused; nothing changes | Negative test |
| E03-REQ-34 | Lock taken, entries, lock ended, lock taken again | Two editing sessions recorded with their start and end | Automated test |
| E03-REQ-35, E03-REQ-36, E03-REQ-37 | Enter, Tab, leaving the field, Escape; server stopped during a save | Each confirmed value saved with author and time; Escape gives back the value; "Not saved — Retry" keeps the value | Browser test |
| E03-REQ-38 | Input "12.5" and "12,5" | Both give 12.5 | Browser test |
| E03-REQ-39, E03-REQ-40, E03-REQ-41, E03-REQ-42, E03-REQ-43 | Fetched cells; N, Space; clear a validated cell; look for a bulk action | Cells start untagged; N moves to the next; Space sets validated; clearing gives "to review"; no bulk action exists | Browser test |
| E03-REQ-44 | Price typed | Fact stored with the member as source; verdict uses it | Automated test |
| E03-REQ-45, E03-REQ-46, E03-REQ-47, E03-REQ-48 | Each judgment typed, each option a to d chosen with its inputs, one year excluded, rationale typed | Each stored as a judgment of that member | Automated test |
| E03-REQ-49 | Change a P/E | Server returns new zones, ratio and verdict | Automated test |
| E03-REQ-50, E03-REQ-51 | Set a judgment, then open its details | Author, date, starting facts and method version shown | Browser test |
| INV-4 | Application role tries UPDATE or DELETE on study revisions | PostgreSQL refuses both | Negative test |
| Done when | Restart the server after entries | Every confirmed entry present with its author | Automated test |

Verify: The owner checks the cells of a study one by one, types every judgment and the rationale, restarts the server and finds every entry with their name.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-2, AD-6, AD-8, AD-9, AD-10)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 1, 4 (Reading and editing, Facts and judgments) and 6
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md

## Notes

- Check beyond the criteria (high risk): replay 200 random entries and compare the last revision with a study rebuilt from the revisions.
- Assumption: a value typed by a member is a fact with that member as its source, kept with its revisions (epic Notes).
