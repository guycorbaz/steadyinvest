---
id: 3
type: story
title: "An administrator restores a backup"
parent: epic-club-installation
covers: [E02-REQ-25, E02-REQ-26, E02-REQ-27, E02-REQ-28, E02-REQ-29, E02-REQ-30, E02-REQ-36, E02-REQ-37]
invariants: [INV-9]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md]
after: [1]
refined: true
hitl: false
risk: high
---

# An administrator restores a backup

## Description

The server saves the database each night and before each change of its structure. An administrator can also make a backup at any time and download it. One command restores a backup on an empty machine.

## Requirements

- **E02-REQ-25 — Nightly backup:** The server shall write one backup of the database each night and keep the last 30 nightly ones.
- **E02-REQ-26 — Backup before update:** WHEN a new version changes the database, the server shall write a backup before the change.
- **E02-REQ-27 — Failed backup:** IF the backup before an update fails, THEN the server shall leave the database unchanged and stop with the reason.
- **E02-REQ-28 — Restore:** WHEN an administrator runs the restore command on a confirmed backup, the server shall replace all data with that backup.
- **E02-REQ-29 — Unusable backup:** IF a backup is damaged or newer than the server, THEN the restore command shall refuse it and change nothing.
- **E02-REQ-30 — Backup state:** The web application shall show an administrator the date and result of the last backup.
- **E02-REQ-36 — Backup on demand:** WHEN an administrator asks for a backup, the server shall write one at once and never remove it by itself.
- **E02-REQ-37 — Download:** WHEN an administrator asks for a listed backup, the web application shall download that file.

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
| E02-REQ-36 | Backup on demand, then 31 nights | The requested backup is still there | Automated test with a set clock |
| E02-REQ-36, failure | Backup folder full | The screen gives the reason; no partial file stays in the list | Negative test |
| E02-REQ-37 | Download a nightly and a requested backup, then restore one | Both files are complete; the restore succeeds | Browser test and test on the image |
| E02-REQ-37, refusal | A member with the studies level asks for the file; a name outside the list | Refused | Negative test |
| E02-REQ-30 | Last backup failed | The administrator sees the date and the failure | Browser test |

Verify: The owner copies a backup to an empty installation, restores it and signs in with their usual account.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-club-installation/epic-club-installation.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-17, AD-18)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section Product

## Notes

- Decision: 2026-12-17, the administrator is responsible for copying the backups to a safe place. The manual says so; the server has no function for it (owner).
- Assumption: The backup folder is beside the compose file by default, so that a nightly copy of the container folder includes it.
- Decision: 2026-12-17, an administrator can make a backup outside the schedule and download it (owner).
- Known limit: a backup holds all data of the group, and plain HTTP sends it unencrypted. The administrator manual says so.
- Assumption: Requested backups are deleted on the machine, not in the web application.
- Assumption: 30 backups are kept, as in the shared architecture.
- Known limit: a backup does not hold the keys and passwords of the settings file. The administrator manual says to keep a copy of that file.
- Decision: 2026-12-17, the nightly backup is due at 02:00 universal time. After a night without the server it is made at the next start; after a failure, the server tries again each hour.
- Decision: 2026-12-17, a restore first saves the present data in a backup of its own. Backups before an update or a restore are never removed by the server.
- Decision: 2026-12-17, sessions and failed sign-ins are not in a backup: after a restore, everybody signs in again.
- Decision: 2026-12-17, the restore works only while the server is stopped, and replaces the data in one transaction: an error leaves the present data.
- Known limit: the checksum finds a damaged file, not a forged one. Restoring runs the commands of the file as the database owner, so only files of this group may be restored. The administrator manual says so.
- Known limit: the files belong to the server's user (10001) and only that user and root read them. A copy job needs these rights.
- Known limit: the restore command cannot see a server that starts while it works. The manual says to stop it first.
- Decision: 2026-12-17, when the present data cannot be saved before a restore, for example because the database is damaged, the command goes on only after a second confirmation, "WITHOUT COPY".
- Decision: 2026-12-17, the backup folder is for steadyinvest alone. It is given to the server's user only when that user cannot write in it.
- Known limit: the database is for steadyinvest alone. Extensions or schemas that someone adds to it can make a restore fail; the present data then stay.
- To do in story 4: the administrator manual holds all that these notes leave to it.
- Known limit: if the table of the migrations itself is damaged, the restore command stops before its questions. The way out is a new database volume, then the restore. The administrator manual says so.
