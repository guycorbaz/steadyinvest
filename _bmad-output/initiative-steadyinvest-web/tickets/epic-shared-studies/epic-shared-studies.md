---
type: epic
title: "Members study stocks together"
parent: "initiative-steadyinvest-web"
covers: [CAP-3]
okrs: []
invariants: [INV-1, INV-3, INV-4, INV-8]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions: []
refined: false
risk: high
---

# Members study stocks together

## Description

A member fetches a company, makes and validates a study in the browser. The others read it, see who is editing and add signed notes. The desktop application is removed at the end.

## Outcome

A person alone or a small group completes validated studies in the browser without the desktop application.

## Invariants

- **INV-1 — Judgments are human:** Automatic jobs and AI clients shall never create, change or confirm a judgment in a study.
- **INV-3 — One editor:** The server shall refuse a study change from anyone who does not hold that study's lock.
- **INV-4 — Nothing erased:** Corrections to portfolio entries and studies shall add a record that names its author and keeps the earlier one.
- **INV-8 — Neutral wording:** Screens, e-mails and PDFs shall state facts without buy or sell advice, in English and in French.

## Done when

- A single user completes and validates a study from an EODHD fetch to the PDF without any group step.
- While one member edits, a second member can read and add a note but cannot change the study.
- An edit lock left idle is released, and no confirmed entry is lost.
- Each judgment shows the facts it was based on, its author and its date.
- The study and the watchlist survive a restart, and the desktop code is removed after a tag.

## Boundaries

- Non-goal: live co-editing, votes and one set of judgments per member.
- Not here: automatic refresh; owner: epic-automatic-data.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-ux.md, sections 2 to 5
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-ux.md, sections 1 to 3
