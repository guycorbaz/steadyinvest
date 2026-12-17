---
id: 6
type: story
title: "A member moves the judgment lines on the semi-log chart"
parent: epic-shared-studies
covers: [E03-REQ-83, E03-REQ-84, E03-REQ-85, E03-REQ-86, E03-REQ-87, E03-REQ-88, E03-REQ-89, E03-REQ-90]
invariants: [INV-1, INV-5, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [5]
refined: true
hitl: false
risk: medium
---

# A member moves the judgment lines on the semi-log chart

## Description

The member drags or types the judgment lines on the semi-log chart, with the keyboard as well as the mouse. A table and a spoken announcement give the same facts to screen readers.

## Requirements

- **E03-REQ-83 — Semi-log chart:** The web application shall draw past sales, earnings and prices on a semi-logarithmic chart.
- **E03-REQ-84 — Dotted proposal:** The web application shall draw a proposed projection as a dotted line labelled "Proposed".
- **E03-REQ-85 — Drag and type:** WHEN the lock holder drags a judgment line or types its value, the web application shall show the same value in both.
- **E03-REQ-86 — Dragged value:** WHEN the lock holder drags a growth line, the server shall store the value as that member's judgment in place of the proposal.
- **E03-REQ-87 — One request at a time:** WHILE a line is dragged, the web application shall send at most one calculation request at a time, the last value last.
- **E03-REQ-88 — Keyboard:** WHEN a judgment line has focus, the web application shall move it by one step for each arrow key.
- **E03-REQ-89 — Chart table:** The web application shall give each chart a table of its values for screen readers.
- **E03-REQ-90 — Announce:** WHEN a drag ends, the web application shall announce the new verdict to screen readers once.

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-5` (Exact amounts), `INV-8` (Neutral wording)
- The browser uses floating point only to place points on the chart; values come from the server (AD-10).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-83, E03-REQ-89 | Study with ten years | Semi-log chart with sales, earnings and prices; a table of the same values | Browser test |
| E03-REQ-84 | Study with a proposed growth | Dotted line labelled "Proposed" | Browser test |
| E03-REQ-85, E03-REQ-87 | Drag the high P/E line fast | Field and line agree; at most one request open; last value kept | Browser test |
| E03-REQ-86 | Drag the growth line | Judgment of that member replaces the proposal | Automated test |
| E03-REQ-88 | Focus a line, press arrow keys | One step for each key | Browser test |
| E03-REQ-90 | Drag with a screen reader | One announcement after the drag | Browser test |
| Story 4 | Drags for 14 minutes without other input | Lock kept | Browser test |

Verify: The owner drags the high P/E line and the growth line, sees the field and the verdict bar follow, and moves a line with the arrow keys.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-6, AD-10)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 1 and 6
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
