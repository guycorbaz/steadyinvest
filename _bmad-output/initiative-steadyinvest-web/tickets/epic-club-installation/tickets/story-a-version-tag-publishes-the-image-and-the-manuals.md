---
id: 4
type: story
title: "A version tag publishes the image and the manuals"
parent: epic-club-installation
covers: [E02-REQ-31, E02-REQ-32, E02-REQ-33, E02-REQ-34, E02-REQ-35]
invariants: [INV-9, INV-11]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md]
after: [1, 2, 3]
refined: true
hitl: true
risk: medium
---

# A version tag publishes the image and the manuals

## Description

A version tag produces the public Docker image and a GitHub release with the two manuals as PDFs. The administrator manual is enough to install, secure and restore steadyinvest.

## Requirements

- **E02-REQ-31 — Release:** WHEN a version tag is pushed, the CI shall run every check, then publish the image to Docker Hub.
- **E02-REQ-32 — Tested image:** IF the built image does not start or cannot restore a backup, THEN the CI shall publish nothing.
- **E02-REQ-33 — Pre-release:** WHEN the tag is a pre-release, the CI shall leave the image tag `latest` unchanged.
- **E02-REQ-34 — Manuals:** WHEN the CI publishes a version, it shall attach the administrator and user manuals to the GitHub release as PDFs.
- **E02-REQ-35 — Manual content:** The administrator manual shall cover installation, HTTPS proxy, accounts, e-mail, backup, restore and update.

## Invariants & Boundaries

- Binding invariants: `INV-9` (Secrets), `INV-11` (Private network)
- The image is published under the same Docker Hub account as Kesh.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E02-REQ-31, 33 | Pre-release tag | Image published with its version; `latest` unchanged | Real pre-release |
| E02-REQ-32 | Image that cannot restore a backup | The release stops before publishing | Negative test on a branch |
| E02-REQ-34 | Same pre-release | Both PDFs are attached and state the version | Real pre-release |
| E02-REQ-34, style | Manual sources | LaTeX builds without missing characters or references; no page names Kesh | CI |
| E02-REQ-35 | Each command of the administrator manual | It runs as written on an empty machine | Run by hand before the tag |

Verify: With the administrator manual alone, the owner installs the pre-release from Docker Hub, adds a member and restores a backup.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-club-installation/epic-club-installation.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-17, AD-18, AD-20)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section Product

## Notes

- The backup chapter says to copy the backup files to another place. It warns that a copy of the folder of a running PostgreSQL may be unusable.
- Decision: 2026-12-17, the manuals use the same LaTeX style as the Kesh manuals (owner). The repository gets its own copy of `docs/manual/shared/kesh-style.sty`, with the name, version and links of steadyinvest. Kesh itself does not change.
- Step for a person: the owner adds the Docker Hub user name and token to the secrets of the steadyinvest repository. Kesh has them, steadyinvest does not.
- Step for a person: the owner approves the first public pre-release, because a published image can be copied by anyone.
- Assumption: The image is built for 64-bit Intel and AMD machines only, as for Kesh.
- The user manual starts with sign-in, language and password. Each later epic adds its own chapters.
- Decision: 2026-12-17, the version in `Cargo.toml` and the tag are the same, pre-release part included. A different tag stops the release.
- Decision: 2026-12-17, the release publishes the very image that the checks tested. The compose file and the example of the settings are attached to the GitHub release beside the manuals.
- Done: 2026-12-17, each command of the administrator manual ran on an empty Docker machine, except `docker compose pull`, which needs a published image.
- Decision: 2026-12-17, a version that is on Docker Hub or GitHub already is never replaced, a tag must point to a commit of main, and `latest` follows the highest final version only.
