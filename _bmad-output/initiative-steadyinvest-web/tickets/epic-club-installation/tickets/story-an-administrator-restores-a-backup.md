---
id: 3
type: story
title: "An administrator restores a backup"
parent: epic-club-installation
covers: [E02-REQ-25, E02-REQ-26, E02-REQ-27, E02-REQ-28, E02-REQ-29, E02-REQ-30]
invariants: [INV-9]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md]
after: [1]
refined: false
hitl: false
risk: high
---

# An administrator restores a backup

## Description

The server saves the database each night and before each change of its structure. One command restores a backup on an empty machine.

## Requirements

- **E02-REQ-25 — Nightly backup:** The server shall write one backup of the database each night and keep the last 30.
- **E02-REQ-26 — Backup before update:** WHEN a new version changes the database, the server shall write a backup before the change.
- **E02-REQ-27 — Failed backup:** IF the backup before an update fails, THEN the server shall leave the database unchanged and stop with the reason.
- **E02-REQ-28 — Restore:** WHEN an administrator runs the restore command on a confirmed backup, the server shall replace all data with that backup.
- **E02-REQ-29 — Unusable backup:** IF a backup is damaged or newer than the server, THEN the restore command shall refuse it and change nothing.
- **E02-REQ-30 — Backup state:** The web application shall show an administrator the date and result of the last backup.

## Invariants & Boundaries

- Binding invariants: `INV-9` (Secrets)
- The restore is a command on the machine and not a button in the web application.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E02-REQ-25 | 31 nights with a set clock | One file for each night; the oldest is removed | Automated test |
| E02-REQ-25, secrets | Backup file searched for the keys and the SMTP password | None found | Automated test |
| E02-REQ-26 | Start a version with a new migration | A backup exists before the migration runs | Automated test |
| E02-REQ-27 | Backup folder full or read-only | The migration does not run; the log gives the reason | Negative test |
| E02-REQ-28 | Backup restored on an empty installation | The same accounts and settings; members sign in | Automated test on the image |
| E02-REQ-28, refusal | Confirmation not given | Nothing changes | Negative test |
| E02-REQ-29 | Cut file; backup from a newer version | Refused; the current data stay | Negative test |
| E02-REQ-30 | Last backup failed | The administrator sees the date and the failure | Browser test |

Verify: The owner copies a backup to an empty installation, restores it and signs in with their usual account.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-club-installation/epic-club-installation.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-17, AD-18)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section Product

## Notes

- Assumption: 30 backups are kept, as in the shared architecture.
- Known limit: a backup does not hold the keys and passwords of the settings file. The administrator manual says to keep a copy of that file.
