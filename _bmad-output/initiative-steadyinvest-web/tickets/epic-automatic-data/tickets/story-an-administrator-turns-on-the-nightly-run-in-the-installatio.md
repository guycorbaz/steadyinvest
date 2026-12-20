---
id: 3
type: story
title: "An administrator turns on the nightly run in the installation's time zone"
parent: epic-automatic-data
covers: [E04-REQ-33, E04-REQ-34, E04-REQ-35, E04-REQ-36, E04-REQ-37, E04-REQ-38, E04-REQ-100, E04-REQ-101]
invariants: [INV-1]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [2]
refined: true
hitl: false
risk: medium
---

# An administrator turns on the nightly run in the installation's time zone

## Description

Scheduling stays off until an administrator saves an update time and a time zone. Then the run starts by itself each day, and the "Data provider" page shows the next run.

## Requirements

- **E04-REQ-33 — Off by default:** The server shall start no scheduled run until an administrator saves an update time.
- **E04-REQ-34 — Suggested time:** WHEN an administrator turns scheduling on, the "Data provider" page shall suggest 06:00 in the Europe/Zurich time zone.
- **E04-REQ-35 — Time zone:** WHEN an administrator saves the installation's time zone on the "Data provider" page, the server shall count days and the update time in that zone.
- **E04-REQ-36 — Scheduled run:** WHEN the saved update time arrives, the server shall start a run for every followed or studied security.
- **E04-REQ-37 — Scheduling off:** WHEN an administrator turns scheduling off, the server shall start no further scheduled run.
- **E04-REQ-38 — Next run:** The "Data provider" page shall show the update time, the time zone and the next scheduled run, or "Off".
- **E04-REQ-100 — Run pause:** The server shall start an EODHD request of a run at least the run pause after the end of the previous EODHD request, 5 s unless an administrator saves another between 1 and 60 s on the "Data provider" page; a member's request keeps the pause of E04-REQ-08 and goes between two requests of a run.
- **E04-REQ-101 — Run length:** The "Data provider" page shall show the estimated length of a run, two requests a followed or studied security, each after the run pause.

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human)
- Must not change: "Update now" and the budget and limit rules of story 1; a scheduled run is the same run. The pause of a run grows (E04-REQ-100, lead at the owner's request, 2026-12-20); a member's fetch keeps the pause of story 1.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E04-REQ-33 | Fresh installation, clock moved across 24 hours | No run | Automated test, set clock |
| E04-REQ-34, E04-REQ-38 | Administrator turns scheduling on | 06:00 and Europe/Zurich proposed; after saving, the next run shown | Browser test |
| E04-REQ-35, E04-REQ-36 | Zone Europe/Zurich, 06:00; clock at 05:00 UTC in winter | Run starts | Automated test, set clock |
| E04-REQ-37 | Scheduling turned off | No run at the next update time; page shows "Off" | Automated test |
| Levels | A studies member saves a time | Refused | Negative test |
| E04-REQ-100 | A run of several securities, set clock | Two run requests never less than 5 s apart | Automated test, set clock |
| E04-REQ-100 | A member fetches during a run | Served between two run requests with its 1 s pause; the run waits its whole pause after it | Automated test, set clock |
| E04-REQ-100 | A pause of 12 s saved, then a restart | The next run waits 12 s; the pause is kept | Automated test |
| E04-REQ-100 | 0, 61, a studies member | Refused, nothing saved | Negative test |
| E04-REQ-101 | Two securities, pause 5 s then 1 s | "about 20 seconds", then "about 4 seconds" | Browser test |

Verify: The owner turns scheduling on, accepts 06:00 Europe/Zurich, and finds a scheduled run in the log the next morning.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-automatic-data/epic-automatic-data.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-12; Consistency conventions, Dates and Settings)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 3 (Data provider)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- code — {project-root}/crates/server/src/main.rs (the nightly backup task, model for the scheduler)

## Notes

- Decision: 2026-12-18, lead: scheduling stays off until an administrator saves a time; 06:00 Europe/Zurich is only suggested.
- Assumption: the scheduler is a task of the server process with a PostgreSQL advisory lock for one run at a time (AD-12).
- Assumption: the time zone is a group setting kept in the database (conventions: Settings).
- Decision: 2026-12-20, lead at the owner's request (owner to confirm the default): a run waits at least 5 s between the end of one EODHD request and the start of the next, settable from 1 to 60 s on "Data provider" and kept like the budget; a member's fetch keeps 1 s and goes between two run requests; the page estimates a run's length. E04-REQ-100 and 101 are added here.
