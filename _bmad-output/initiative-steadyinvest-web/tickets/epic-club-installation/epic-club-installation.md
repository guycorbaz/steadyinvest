---
type: epic
title: "A group runs its own installation"
parent: "initiative-steadyinvest-web"
covers: [CAP-2]
okrs: []
invariants: [INV-4, INV-8, INV-9, INV-11]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
refined: true
risk: medium
---

# A group runs its own installation

## Description

An administrator installs steadyinvest from the published Docker image with PostgreSQL, creates the accounts and can restore a backup. The CI chain publishes every version with its manuals.

## Outcome

One person installs, secures and restores steadyinvest with the administrator manual alone.

## Invariants

- **INV-4 — Nothing erased:** Corrections to portfolio entries and studies shall add a record that names its author and keeps the earlier one.
- **INV-8 — Neutral wording:** Screens, e-mails and PDFs shall state facts without buy or sell advice, in English and in French.
- **INV-9 — Secrets:** The server shall keep provider keys and the SMTP password out of the database, backups and logs.
- **INV-11 — Private network:** The default installation shall not expose the server to the internet.

## Requirements

- **E02-REQ-01 — Crates moved:** The repository shall hold the server crates of the shared architecture in one workspace with the method crates.
- **E02-REQ-02 — Start:** WHEN an administrator starts the supplied compose file, the server and PostgreSQL shall start without any other software than Docker.
- **E02-REQ-03 — Missing setting:** IF a required setting is missing or invalid, THEN the server shall name that setting and stop.
- **E02-REQ-04 — Local address:** The supplied compose file shall publish the web port on the local address of the machine only.
- **E02-REQ-05 — Database roles:** The server shall connect as a database role without UPDATE or DELETE permission on history tables.
- **E02-REQ-06 — First administrator:** WHEN no account exists, the server shall create the first administrator only with the one-time code written in its log.
- **E02-REQ-07 — Sign in:** WHEN a member enters a correct name and password, the server shall open a session, over HTTP or behind an HTTPS proxy.
- **E02-REQ-08 — Wrong sign-in:** IF the name or the password is wrong, THEN the server shall give one same message and open no session.
- **E02-REQ-09 — Repeated attempts:** IF ten attempts fail for one name within 15 minutes, THEN the server shall refuse that name for 15 minutes.
- **E02-REQ-10 — Sign out:** WHEN a member signs out, the server shall refuse that session at its next request.
- **E02-REQ-11 — Foreign page:** IF a change request comes from another site, THEN the server shall refuse it.
- **E02-REQ-12 — Language:** WHEN a member chooses English or French, the web application shall show every screen in that language from then on.
- **E02-REQ-13 — Wording check:** IF a text misses in one language, has different parameters or gives advice, THEN the CI shall fail.
- **E02-REQ-14 — Health:** WHEN asked for its health, the server shall report its version and whether the database answers.
- **E02-REQ-15 — Create account:** WHEN an administrator creates an account, the server shall store its access level: read-only, studies or administrator.
- **E02-REQ-16 — Access levels:** IF a member asks for an action above their access level, THEN the server shall refuse it and change nothing.
- **E02-REQ-17 — Shown actions:** The web application shall show a member only the actions of their access level.
- **E02-REQ-18 — Close account:** WHEN an administrator closes an account, the server shall end its sessions and keep its name on past records.
- **E02-REQ-19 — Last administrator:** IF a change would leave no active administrator, THEN the server shall refuse it.
- **E02-REQ-20 — Lost password:** WHEN an administrator resets a password, the server shall give a temporary one that the member must replace at sign-in.
- **E02-REQ-21 — Locked-out administrator:** The server image shall contain a command that resets an administrator's password from the machine.
- **E02-REQ-22 — E-mail settings:** The administrator shall set the SMTP server, port, encryption, user, password and sender on one page. The server shall keep the password outside the database and never show it.
- **E02-REQ-23 — Test e-mail:** WHEN an administrator asks for a test e-mail, the server shall send it and show the result.
- **E02-REQ-24 — E-mail failure:** IF the SMTP server refuses the message, THEN the server shall show the reason without the password.
- **E02-REQ-25 — Nightly backup:** The server shall write one backup of the database each night and keep the last 30 nightly ones.
- **E02-REQ-26 — Backup before update:** WHEN a new version changes the database, the server shall write a backup before the change.
- **E02-REQ-27 — Failed backup:** IF the backup before an update fails, THEN the server shall leave the database unchanged and stop with the reason.
- **E02-REQ-28 — Restore:** WHEN an administrator runs the restore command on a confirmed backup, the server shall replace all data with that backup.
- **E02-REQ-29 — Unusable backup:** IF a backup is damaged or newer than the server, THEN the restore command shall refuse it and change nothing.
- **E02-REQ-30 — Backup state:** The web application shall show an administrator the date and result of the last backup.
- **E02-REQ-31 — Release:** WHEN a version tag is pushed, the CI shall run every check, then publish the image to Docker Hub.
- **E02-REQ-32 — Tested image:** IF the built image does not start or cannot restore a backup, THEN the CI shall publish nothing.
- **E02-REQ-33 — Pre-release:** WHEN the tag is a pre-release, the CI shall leave the image tag `latest` unchanged.
- **E02-REQ-34 — Manuals:** WHEN the CI publishes a version, it shall attach the administrator and user manuals to the GitHub release as PDFs.
- **E02-REQ-35 — Manual content:** The administrator manual shall cover installation, HTTPS proxy, accounts, e-mail, backup, restore and update.
- **E02-REQ-36 — Backup on demand:** WHEN an administrator asks for a backup, the server shall write one at once and never remove it by itself.
- **E02-REQ-37 — Download:** WHEN an administrator asks for a listed backup, the web application shall download that file.
- **E02-REQ-38 — First language:** The web application shall use English until a member chooses French.

## Story Coverage Matrix

| Story | Slice | Requirements | Invariants |
| --- | --- | --- | --- |
| **S1** | An administrator starts the server and signs in | E02-REQ-01 to 14, 38 | INV-4, INV-8, INV-9, INV-11 |
| **S2** | An administrator manages members and e-mail | E02-REQ-15 to 24 | INV-4, INV-8, INV-9 |
| **S3** | An administrator restores a backup | E02-REQ-25 to 30, 36, 37 | INV-9 |
| **S4** | A version tag publishes the image and the manuals | E02-REQ-31 to 35 | INV-9, INV-11 |

## Done when

- A machine with Docker starts the image published on Docker Hub, and the first administrator signs in.
- Three accounts with the three access levels see only the actions they may use, each in English or French.
- A backup restores on an empty machine, and the CI chain repeats that restore at every release.
- A test e-mail leaves through the configured SMTP server.
- A version tag produces the public image and a GitHub release with the manuals as PDFs.

## Boundaries

- Non-goal: more than one group per installation.
- Non-goal: study, portfolio and alert screens, which belong to the later epics.
- Non-goal: moving the French text of the study PDF into the catalogue; shared studies does it.
- Touch point: Kesh — reference for the release chain and SMTP settings; no shared code. The manuals start from a copy of its LaTeX style.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-architect.md, sections 6 and 8
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-architect.md, section 4

## Notes

- Decision: 2026-12-17, the manuals use the same LaTeX style as the Kesh manuals (owner).
- Decision: 2026-12-17, an administrator gives a temporary password to a member who lost theirs; no link by e-mail (owner).
- Decision: 2026-12-17, the owner approved the four stories. Claude merges its own pull requests when the CI is green and an independent review leaves no important defect.
- Decision: 2026-12-17, no separate product document for this epic. The owner's decisions, the study and the shared architecture settle its rules.
- Proposed, not decided: a short design document for the screens before the shared studies epic, because sign-in and settings need only simple forms.
- Step for a person: the steadyinvest repository has no Docker Hub secrets yet. Story 4 needs them.
