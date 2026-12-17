---
id: 2
type: story
title: "An administrator manages members and e-mail"
parent: epic-club-installation
covers: [E02-REQ-15, E02-REQ-16, E02-REQ-17, E02-REQ-18, E02-REQ-19, E02-REQ-20, E02-REQ-21, E02-REQ-22, E02-REQ-23, E02-REQ-24]
invariants: [INV-4, INV-8, INV-9]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md]
after: [1]
refined: true
hitl: true
risk: medium
---

# An administrator manages members and e-mail

## Description

An administrator creates and closes accounts with three access levels, helps a member who lost a password, and checks that e-mails leave.

## Requirements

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

## Invariants & Boundaries

- Binding invariants: `INV-4` (Nothing erased), `INV-8` (Neutral wording), `INV-9` (Secrets)
- Recording trades belongs to the studies level. This story defines the permission; the portfolio epic uses it.
- Alerts and the digest belong to the warnings epic. This story sends only the test e-mail.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E02-REQ-15, 17 | One account for each level | Each signs in; only the administrator sees accounts and settings | Browser test |
| E02-REQ-16 | Each level calls every command directly | Commands above the level are refused; nothing changes | Automated test over the full list |
| E02-REQ-18 | Account closed while signed in | Next request refused; the name stays on earlier records | Automated test |
| E02-REQ-19 | Close or lower the only administrator | Refused with the reason | Negative test |
| E02-REQ-20 | Password reset | Earlier sessions end; the temporary password only opens the change page | Automated test |
| E02-REQ-21 | Reset command in the container | The administrator signs in with the new password | Automated test on the image |
| E02-REQ-22 | SMTP password typed on the page | The page says that a password is saved and never shows it; a database dump and the logs do not hold it | Automated test |
| E02-REQ-23 | Test SMTP server | The message arrives in the language of the administrator | Automated test |
| E02-REQ-24 | Wrong password; unreachable server | The screen gives the reason, without the password | Negative test |

Verify: The owner creates one account for each level, signs in with each, and receives a test e-mail through their own SMTP server.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-club-installation/epic-club-installation.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-14, AD-16, AD-17)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section Product

## Notes

- Decision: 2026-12-17, an administrator gives a temporary password to a member who lost theirs; no link by e-mail (owner).
- Step for a person: the owner enters their own SMTP settings and confirms that the e-mail arrived.
- Choice made while building: a new account also starts with a temporary password, shown once to the administrator.
- Choice made while building: members can change their own password; their other sessions then end.
- Choice made while building: closing an account is final, and its name cannot be given again, so that past records name one person.
- Choice made while building: the test e-mail goes to an address typed for the test. Members have no e-mail address yet; the warnings epic needs one.
- Known limit: the SMTP certificate must be known to the system. A server with a private certificate authority is refused with the reason. Mounting the certificate of that authority and naming it in `SSL_CERT_FILE` makes it known; it then replaces the public ones.
- The command on the machine is `docker compose exec server steadyinvest-server reset-password NAME`. It helps administrators only and does not disturb the running server.
- Known limit: a temporary password does not expire. It has 100 random bits and stops working once replaced.
- Decision: 2026-12-17, the SMTP password is typed on the e-mail page with the other settings, no longer in `.env` (owner). The server keeps it in a file of its private volume.
- Choice made while building: the password serves only the server, port, encryption and user it was typed for. A change of one of them asks for it again, so that no administrator can send it to a server of their own.
- Known limit: after a restore on another machine, an administrator types the SMTP password again.
- Known limit: ten wrong passwords for a name block both its sign-in and a change of its password for 15 minutes.
