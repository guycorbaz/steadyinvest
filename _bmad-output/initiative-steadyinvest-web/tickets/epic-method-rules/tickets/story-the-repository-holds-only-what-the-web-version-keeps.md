---
id: 1
type: story
title: "The repository holds only what the web version keeps"
parent: epic-method-rules
covers: [E01-REQ-01]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md]
after: []
refined: true
hitl: false
risk: low
---

# The repository holds only what the web version keeps

## Description

The unused desktop application leaves the repository, so that later stories change the method without keeping it compiling. A tag keeps its code available.

## Requirements

- **E01-REQ-01 — Desktop removed:** The repository shall contain only the crates that the web version keeps, after a tag marks the last desktop version.

## Invariants & Boundaries

- Must not change: any calculated result, the EODHD reading, the PDF output.
- Must not change: the files under `docs/NAIC` and the planning documents.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E01-REQ-01 | Repository after the story | Workspace members are `core`, `contract`, `ingestion` and `report` | CI build |
| E01-REQ-01, tag | Checkout of the tag | The desktop code is present and the tag is on GitHub | Command line |
| Dependencies | Dependency tree of the workspace | No Slint, SQLite or keychain package | Command line |
| Golden results | The eleven reference cases | Same results as before, with fixture files unchanged | Automated test |
| License audit | `cargo deny check` | Passes, without exceptions that only served removed packages | CI |

Verify: From a clean checkout, the full CI passes without installing the Slint system packages, and the README describes only what remains.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/epic-method-rules.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-19)

## Notes

- Decision: 2026-12-17, approved by the owner: The tag is named `desktop-final` and points to `main` just before the deletion.
- Decision: 2026-12-17, approved by the owner: Guides that only describe the desktop application or its MCP server are deleted too. The tag keeps them.
- The test that compares the reference cases with their copy in the desktop application loses its purpose and is removed. The test that replays the reference cases stays.
- The project skill `verify` drives the desktop application and goes with it.
