---
id: 3
type: story
title: "An administrator turns on the nightly run in the installation's time zone"
parent: epic-automatic-data
covers: [E04-REQ-33, E04-REQ-34, E04-REQ-35, E04-REQ-36, E04-REQ-37, E04-REQ-38]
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

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human)
- Must not change: "Update now" and the pacing, budget and limit rules of story 1; a scheduled run is the same run.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E04-REQ-33 | Fresh installation, clock moved across 24 hours | No run | Automated test, set clock |
| E04-REQ-34, E04-REQ-38 | Administrator turns scheduling on | 06:00 and Europe/Zurich proposed; after saving, the next run shown | Browser test |
| E04-REQ-35, E04-REQ-36 | Zone Europe/Zurich, 06:00; clock at 05:00 UTC in winter | Run starts | Automated test, set clock |
| E04-REQ-37 | Scheduling turned off | No run at the next update time; page shows "Off" | Automated test |
| Levels | A studies member saves a time | Refused | Negative test |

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
