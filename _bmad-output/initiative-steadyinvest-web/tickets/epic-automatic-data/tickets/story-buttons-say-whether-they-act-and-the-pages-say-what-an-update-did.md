---
id: 10
type: story
title: "Buttons say whether they act, and the pages say what an update did"
parent: epic-automatic-data
covers: [E04-REQ-110, E04-REQ-111, E04-REQ-112, E04-REQ-113, E04-REQ-114, E04-REQ-115, E04-REQ-116, E04-REQ-117, E04-REQ-118, E04-REQ-119, E04-REQ-120, E04-REQ-121]
invariants: [INV-1, INV-8]
sources: ["owner's trial of 0.1.0-rc.2, 2026-12-21"]
context: [_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [8]
refined: true
hitl: false
risk: medium
---

# Buttons say whether they act, and the pages say what an update did

## Description

The owner tried 0.1.0-rc.2 and could not tell an inactive button from an active one, nor what an
update started from the watchlist had done. One button style for the whole application: an
inactive button is grey with its reason written beside it, a working one says that it works, and
hover and press show. An update asked when the day's budget is reached is refused at once with the
count; the watchlist follows the run that it started, says how it ended and offers "Update all
securities" to administrators; the message of a backup holds its download link. The two leftovers
of the last review of story 8 come first.

## Requirements

- **E04-REQ-110 — One button style:** Every button of the application shall take one of two shared styles, filled or outlined, with the pointer cursor, a clearly darker shade on hover and a visible pressed state.
- **E04-REQ-111 — Inactive button:** WHILE a button cannot act, the page shall show it with a grey background, grey text and the not-allowed cursor, mark it `aria-disabled="true"` so that it keeps the focus, and write the reason beside it, in English and in French.
- **E04-REQ-112 — No action when inactive:** IF a member chooses an inactive button, THEN the page shall do nothing.
- **E04-REQ-113 — Working:** WHILE the action of a button is under way, the button shall read "… in progress" and a second choice shall do nothing.
- **E04-REQ-114 — Focus and contrast:** Every button shall keep the focus-visible outline, and its text shall reach WCAG AA contrast (4.5:1) in each state, in light mode.
- **E04-REQ-115 — Budget reached:** IF a member or an administrator asks for a run of one security, of a selection or of all ("Refresh price" included) while the calls of the provider day reach the daily budget, THEN the server shall refuse it with the code `daily_budget_reached`, the calls used and the budget, before any run is created, and the page shall show "Daily budget reached: N calls of M" under the button.
- **E04-REQ-116 — Scheduled run unchanged:** A scheduled run shall keep starting when the budget is reached, and end as `budget_reached` in the log.
- **E04-REQ-117 — Watchlist outcome:** WHEN the watchlist starts a run of a selection or of all securities, it shall follow that run until it ends, show its outcome ("3 securities updated", or "Stopped: daily budget reached"), then read its lines again.
- **E04-REQ-118 — Update all from the watchlist:** The watchlist shall offer administrators "Update all securities" beside "Update the selection", which starts the same run as "Update now"; other members shall not see it, and the server shall refuse it to them.
- **E04-REQ-119 — Backup link:** WHEN the backup that the page asked for is made, the message "The backup is made" shall hold the download link of that backup.
- **E04-REQ-120 — Trailing EPS at confirmation:** WHEN a member confirms a split and the trailing EPS that the confirmation fetched equals the latest stored one, the server shall record it as seen at the confirmation, so that it reads on the new shares.
- **E04-REQ-121 — Latest decision of a split:** The server shall date the decision of a split in use by the latest member decision of the same date and ratio, as the judgment of the splits does.

## Invariants & Boundaries

- Binding invariants: `INV-1` (no automatic decision: the outcome only reports), `INV-8` (neutral wording, EN and FR).
- Not here: a member lane for a run of one beside a long run (epic Notes, follow-up); dark mode.
- Must not change: the scheduled run and its log (E04-REQ-36, 116); the budget check of each request (E04-REQ-12) stays as it is.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E04-REQ-110 | Each page with buttons | Buttons carry the shared filled or outlined class; hover darkens, press shows | Review of the class sites; browser test on the watchlist |
| E04-REQ-111 | Watchlist, administrator, nothing ticked | "Update the selection" has `aria-disabled="true"`, grey, and "Tick at least one security" beside it, EN and FR | Browser test; catalogue test |
| E04-REQ-112 | Click the inactive "Update the selection" | No request; no run in the log | Browser test |
| E04-REQ-113 | "Update" on a line | The button reads "Update in progress…"; a second click starts nothing | Browser test |
| E04-REQ-114 | Each state's colours | Text 4.5:1 or more on its background; focus outline kept | Contrast computed in the plan; axe in browser tests |
| E04-REQ-115 | Calls of the day = budget; "Update now", a selection, one, "Refresh price" | 409 `daily_budget_reached` {used, budget}; no run row; message under the button | Automated test (services, http); browser test |
| E04-REQ-115, levels | Read-only member, budget reached | Refused for the level, not for the budget; no run | Negative test |
| E04-REQ-116 | Scheduled run with the budget reached | A run recorded, stopped as `budget_reached` | Existing automated test kept green |
| E04-REQ-117 | Selection of two from the watchlist | The page says "2 securities updated", or the stop cause, and the lines show the new prices | Browser test |
| E04-REQ-118 | Administrator; studies member | "Update all securities" starts a run of kind all; the studies member sees no button, the server refuses | Browser test; negative test |
| E04-REQ-119 | "Back up now" | "The backup is made." with a link to that backup's file | Browser test |
| E04-REQ-120 | A restated TTM stored after the split day, before confirmation; confirm | The study reads the TTM on the new shares after the confirmation | Automated test |
| E04-REQ-121 | A split in use whose own revision has no decision, decided through a revision of the same date and ratio | `decided_splits` gives the latest decision's moment | Automated test |

Verify: The owner ticks nothing and reads "Tick at least one security" beside a grey "Update the selection"; updates a selection and reads "2 securities updated" on the watchlist; with the budget spent, reads "Daily budget reached: N calls of M" under the button at once; makes a backup and downloads it from the message.

## References

- source — owner's trial of 0.1.0-rc.2, 2026-12-21 (each point approved by the owner, through the lead)
- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-automatic-data/epic-automatic-data.md, section Requirements
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 1 and 3
- review — the last review of story 8 (PR #335): trailing EPS at confirmation, decision of `decided_splits`

## Notes

- Decision: 2026-12-21, owner through the lead: one button style for the whole application; inactive is a real grey with the reason beside it, `aria-disabled` rather than `disabled`; a tooltip may repeat the reason, only as a complement.
- Decision: 2026-12-21, owner through the lead: the budget refusal is decided by the server before the run is created; the scheduled run keeps its behaviour.
- Decision: 2026-12-21, lead: no UX-corrections epic exists in the web initiative; this story follows epic 4 as its tenth.
