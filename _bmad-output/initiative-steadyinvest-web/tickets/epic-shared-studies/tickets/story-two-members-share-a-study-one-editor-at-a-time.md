---
id: 4
type: story
title: "Two members share a study, one editor at a time"
parent: epic-shared-studies
covers: [E03-REQ-52, E03-REQ-53, E03-REQ-54, E03-REQ-55, E03-REQ-56, E03-REQ-57, E03-REQ-58, E03-REQ-59, E03-REQ-60, E03-REQ-61, E03-REQ-62, E03-REQ-63, E03-REQ-64, E03-REQ-65, E03-REQ-66, E03-REQ-67]
invariants: [INV-3, INV-4, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [3]
refined: true
hitl: false
risk: high
---

# Two members share a study, one editor at a time

## Description

A second member sees who edits and cannot change the study. An idle lock ends without loss of a confirmed entry, and an administrator can end a lock.

## Requirements

- **E03-REQ-52 — Holder band:** WHILE a member holds the lock, the web application shall show the others the holder's name, the start time and what they may do.
- **E03-REQ-53 — Edit blocked:** WHILE another member holds the lock, the web application shall show "Edit" disabled, with the reason beside it.
- **E03-REQ-54 — Activity signal:** WHEN the holder types, confirms an entry or drags a line, the web application shall send an activity signal, at most every 30 seconds.
- **E03-REQ-55 — Input:** The server shall count confirmed entries and activity signals as input, and never the lock poll.
- **E03-REQ-56 — End warning:** WHEN two minutes remain before the 15 minutes without input, the web application shall show the end time with "Keep editing".
- **E03-REQ-57 — Idle release:** WHEN 15 minutes pass without input from the holder, the server shall end the lock.
- **E03-REQ-58 — Lock ended:** WHEN a lock ends, the web application shall say when and why, and keep the unconfirmed field visible.
- **E03-REQ-59 — Session or network lost:** IF the session ends or the network fails, THEN the web application shall keep the open field and say that it is not saved.
- **E03-REQ-60 — Second tab:** WHEN the holder opens the study in a second tab, the web application shall offer "Edit here", which moves the lock to that tab.
- **E03-REQ-61 — Administrator ends a lock:** WHEN an administrator confirms the end of another member's lock, the server shall end it and record who ended it.
- **E03-REQ-62 — Confirmation:** WHEN an administrator asks to end a lock, the web application shall show the holder's last input time and ask for confirmation.
- **E03-REQ-63 — Former holder told:** WHEN an administrator ends a lock, the former holder's page shall name that administrator.
- **E03-REQ-64 — Lock poll:** WHILE a study page is visible, the web application shall ask the server for the lock and the version every 5 seconds.
- **E03-REQ-65 — Hidden tab:** WHILE the tab is hidden, the web application shall not ask the server for the lock state.
- **E03-REQ-66 — Newer version:** WHEN a newer version exists, the web application shall keep the shown values and show a band "… saved changes — Show them".
- **E03-REQ-67 — Undo:** WHEN the lock holder chooses Undo, the server shall restore that member's previous entry of the same editing session as a new revision.

## Invariants & Boundaries

- Binding invariants: `INV-3` (One editor), `INV-4` (Nothing erased), `INV-8` (Neutral wording)
- Drags count as input once the chart story (story 6) exists; until then keys and confirmed entries only.
- Not here: takeover of an idle lock by any studies member; left to the owner.
- Notes without the lock come in story 8.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-52, E03-REQ-53 | Member A edits; B (studies) and C (read-only) open the study | B and C see A's name and start time with the text of their level; "Edit" disabled with the reason | Browser test |
| E03-REQ-54, E03-REQ-55 | Keys typed for 14 minutes without confirming; then only the poll for 15 minutes | Lock kept while signals arrive, at most one each 30 seconds; lock ends after 15 minutes of poll only | Automated test with a set clock |
| E03-REQ-56, E03-REQ-57, E03-REQ-58 | No input; warning at 13 minutes; "Keep editing" once; then no input | Warning shows the end time; "Keep editing" extends; lock ends at 15 minutes with the message; unconfirmed field visible | Automated test with a set clock |
| E03-REQ-59 | Session ended, then network cut during typing | Open field kept with the message; nothing saved | Browser test |
| E03-REQ-60 | Same member opens a second tab | "Edit here" moves the lock; the first tab loses it | Browser test |
| E03-REQ-61, E03-REQ-62, E03-REQ-63 | Administrator ends A's lock | Confirmation shows A's last input; record names the administrator; A's page names them | Automated test |
| E03-REQ-61 | A studies member tries to end A's lock | Refused | Negative test |
| E03-REQ-64, E03-REQ-65 | Page visible, then hidden | Requests every 5 seconds; none while hidden | Browser test |
| E03-REQ-66 | A saves while B reads | B's values stay; band "A saved changes — Show them"; focus does not move | Browser test |
| E03-REQ-67 | Undo after two entries; undo in a new editing session; another member's entry | Own previous entry of the session restored as a new revision; nothing else changes | Automated test |
| Done when | Lock left idle after five confirmed entries | All five entries present after the release | Automated test |

Verify: In two browsers, the owner edits with one account and reads with the other; after 15 minutes without input the lock ends and every confirmed entry is still there.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-8, AD-9)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 4 (Reading and editing)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md

## Notes

- Check beyond the criteria (high risk): two browsers type at the same time for five minutes; the revisions hold only the holder's entries.
- Assumption: the activity signal goes at most once every 30 seconds.
