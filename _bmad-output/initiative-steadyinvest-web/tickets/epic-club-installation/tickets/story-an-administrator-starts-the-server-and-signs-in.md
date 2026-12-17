---
id: 1
type: story
title: "An administrator starts the server and signs in"
parent: epic-club-installation
covers: [E02-REQ-01, E02-REQ-02, E02-REQ-03, E02-REQ-04, E02-REQ-05, E02-REQ-06, E02-REQ-07, E02-REQ-08, E02-REQ-09, E02-REQ-10, E02-REQ-11, E02-REQ-12, E02-REQ-13, E02-REQ-14, E02-REQ-38]
invariants: [INV-4, INV-8, INV-9, INV-11]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md]
after: []
refined: true
hitl: false
risk: high
---

# An administrator starts the server and signs in

## Description

One command starts steadyinvest with PostgreSQL. The first administrator is created, signs in and reads the empty application in English or French.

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
- **E02-REQ-38 — First language:** The web application shall use English until a member chooses French.

## Invariants & Boundaries

- Binding invariants: `INV-4` (Nothing erased), `INV-8` (Neutral wording), `INV-9` (Secrets), `INV-11` (Private network)
- Must not change: the method crates' results; their golden cases pass after the move.
- Text of the study PDF stays in French until the shared studies epic.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E02-REQ-01 | Clean checkout | Every crate builds and the golden cases are unchanged | CI |
| E02-REQ-02, 14 | Empty machine with Docker, compose file and settings file | Health reports the version and a working database | Automated test on the image |
| E02-REQ-03 | No database password | The log names the setting; the server stops | Negative test |
| E02-REQ-04 | Supplied compose file | The port answers on 127.0.0.1 and not on the network address | Automated test |
| E02-REQ-05 | Application role tries UPDATE and DELETE on a history table | PostgreSQL refuses both | Negative test |
| E02-REQ-06 | No code, wrong code, right code, then the same code again | Only the right code works, once | Automated test |
| E02-REQ-07 | Sign-in in HTTP, then behind a proxy in HTTPS | Both open a session; the cookie is `Secure` only in HTTPS | Browser test |
| E02-REQ-08 | Unknown name; known name with a wrong password | Same message; no session | Negative test |
| E02-REQ-09 | Ten failures, then the right password | Refused during 15 minutes, then accepted | Automated test with a set clock |
| E02-REQ-10 | Old session cookie after sign-out | Refused | Negative test |
| E02-REQ-11 | Change request with another origin | Refused; nothing changes | Negative test |
| E02-REQ-12 | Member chooses French, signs out and in again | Every screen is in French | Browser test |
| E02-REQ-38 | First start; sign-in page with a French browser | English, with the choice of French | Browser test |
| E02-REQ-13 | A text removed from one language; a banned advice verb | The check fails for each | Negative test |

Verify: On a machine with Docker only, the owner starts the server, creates the first administrator with the code from the log, and signs in.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-club-installation/epic-club-installation.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-1, AD-7, AD-14, AD-15, AD-16, AD-17, AD-20)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section Product

## Notes

- Decision: 2026-12-17, English is the default language and each member can choose French (owner).
- Decision: 2026-12-17, the owner approved the code: the first-administrator page asks for a code from the server log. Otherwise, the first person on the network to open the page could take the installation.
- Assumption: A session ends after 30 days without use.
- Assumption: A password has at least 12 characters and no other rule.
- PostgreSQL comes with the compose file. The installation can point to another PostgreSQL 18 server through its settings.
- Choice made during the work: the administrator has one database password. The application role gets a random one at each start, kept in memory only.
- Choice made during the work: a change is accepted only from the configured public address. On another address, the page names the right one.
- Choice made during the work: the server reads no forwarded header, because nothing needs the visitor's address yet.
- Known limit: someone on the network can block a name for 15 minutes with ten wrong passwords. Sessions already open continue.
- Known limit: with another PostgreSQL than the supplied one, the database user must be allowed to create roles.
- Choice made after the review: at most 20 sign-ins wait at once; the next ones are told to try again. A flood of names can no longer block the server for minutes, though members may then see "try again" while it lasts.
- Choice made after the review: a language chosen on the sign-in page becomes the member's choice.
- Choice made after the review: the advice check also refuses imperatives and other forms, such as "achetez" or "consider".
- Known limit: one server for each database. A second one replaces the password of the application role, and the first then fails on new connections.
- Known limit: with a missing setting, Docker restarts the server again and again; each start names the setting.
- Known limit: the server closes its database to other roles of the same PostgreSQL. With a shared PostgreSQL, a separate backup role needs its own right to connect.
- Known limit: the language chosen on the sign-in page goes to whoever signs in next on that page.
