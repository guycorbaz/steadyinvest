---
type: epic
title: "A group runs its own installation"
parent: "initiative-steadyinvest-web"
covers: [CAP-2]
okrs: []
invariants: [INV-8, INV-9, INV-11]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions: []
refined: false
risk: medium
---

# A group runs its own installation

## Description

An administrator installs steadyinvest from the published Docker image with PostgreSQL, creates the accounts and can restore a backup. The CI chain publishes every version with its manuals.

## Outcome

One person installs, secures and restores steadyinvest with the administrator manual alone.

## Invariants

- **INV-8 — Neutral wording:** Screens, e-mails and PDFs shall state facts without buy or sell advice, in English and in French.
- **INV-9 — Secrets:** The server shall keep provider keys and the SMTP password out of the database, backups and logs.
- **INV-11 — Private network:** The default installation shall not expose the server to the internet.

## Done when

- A machine with Docker starts the image published on Docker Hub, and the first administrator signs in.
- Three accounts with the three access levels see only the actions they may use, each in English or French.
- A backup restores on an empty machine, and the CI chain repeats that restore at every release.
- A test e-mail leaves through the configured SMTP server.
- A version tag produces the public image and a GitHub release with the manuals as PDFs.

## Boundaries

- Non-goal: more than one group per installation.
- Touch point: Kesh — reference for the release chain and SMTP settings; no shared code.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-architect.md, sections 6 and 8
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-architect.md, section 4

## Notes

- Open question: Which LaTeX template do the manuals use? Two or three one-page samples to propose here.
- Assumption: A short architecture document settles the shared choices before this epic is refined.
