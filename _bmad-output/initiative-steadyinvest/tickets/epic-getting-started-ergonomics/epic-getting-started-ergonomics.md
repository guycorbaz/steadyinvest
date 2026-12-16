---
type: epic
title: "Getting started & ergonomics (after Guy's on-screen test of Epic 8)"
parent: initiative-steadyinvest
covers: []
sources: [_bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md]
after: [epic-ai-assistance-over-mcp]
risk: low
---

# Getting started & ergonomics (after Guy's on-screen test of Epic 8)

## Description

Born from Guy's on-screen test of Epic 8 (H2, 2026-09-30 / 10-01) and the project review of
2026-10-01: the functions are there, the handling is rough. This epic gathers what makes the
app usable by a beginner and pleasant day to day. Its first story is the one Guy asked for; an
ergonomics pass (like 7.0 / 8.0) is expected to join once his test notes are collected.

## Outcome

A beginner sets up the AI assistance from Réglages without typing commands.

## Requirements

- R1 (Story 9.1): A beginner sets up the use of an AI with SteadyInvest from Réglages, without typing commands.

## Constraints

- The registration is always in `local` scope from the AI working directory, never `user` nor `project` (architecture A12).
- The app contains no AI, never launches an AI session, and changes the AI client's configuration only through the `claude` command.

## Done when

- The « Assistance IA » card in Réglages states whether the server, Claude Code and the registration are in place, each with its cause when not.
- The setup runs only after a confirmation that lists every step, always in `local` scope.
- Without Claude Code, the card gives the exact commands to copy.
- The app never reads or writes `~/.claude.json` itself and never launches an AI session.

## References

- parent — _bmad-output/initiative-steadyinvest/initiative-steadyinvest.md, section Requirements
- prd — _bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md, section Functional Requirements
- architecture — _bmad-output/initiative-steadyinvest/architecture-steadyinvest/architecture-steadyinvest.md

## Notes

- Assumption: no PRD requirement covers this epic; R1 comes from Story 9.1, and `Done when` from its acceptance criteria. Guy confirms both.
- Open question: an ergonomics pass, like 7.0 and 8.0, is expected to join once Guy's test notes are collected.
- Decision: 2026-12-06, Guy answered Q1–Q4 of Story 9.1 (full setup; the open dossier, any other one only after its own confirmation; server built with the app; A12 amended). The answers are in its entry.
- Waits on epic-ai-assistance-over-mcp because: the AI assistance that this epic makes easy to set up.
- Dropped: 2026-12-16, Story 9.1 (owner). It sets up the desktop application, which the web version replaces; there, an agent connects directly to the MCP server.
