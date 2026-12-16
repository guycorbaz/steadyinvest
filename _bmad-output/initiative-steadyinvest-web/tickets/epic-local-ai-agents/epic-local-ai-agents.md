---
type: epic
title: "The AI proposes, members decide"
parent: "initiative-steadyinvest-web"
covers: [CAP-7]
okrs: []
invariants: [INV-1, INV-8, INV-11, INV-13, INV-14]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions: []
refined: false
risk: high
---

# The AI proposes, members decide

## Description

After 1.0, an AI agent running locally connects through an MCP server or a documented API. It reads studies, suggests candidates and judgments and, when its key allows it, comments on the portfolio. A member accepts or rejects each proposal.

## Outcome

Members get argued proposals from the agent of their choice and keep every decision.

## Invariants

- **INV-1 — Judgments are human:** Automatic jobs and AI clients shall never create, change or confirm a judgment in a study.
- **INV-8 — Neutral wording:** Screens, e-mails and PDFs shall state facts without buy or sell advice, in English and in French.
- **INV-11 — Private network:** The default installation shall not expose the server to the internet.
- **INV-13 — Same rights for agents:** The MCP server and the API shall apply the same permission checks and offer no way to accept a proposal.
- **INV-14 — Portfolio access by key:** The server shall give an agent portfolio data only when an administrator enabled it on that agent's key.

## Done when

- One agent through MCP and one script through the API each submit a proposal that a member accepts or rejects.
- A key without portfolio access gets a refusal for portfolio data, and learns nothing about holdings.
- A key with portfolio access receives exactly the level that the administrator enabled, and each read is logged.
- No key can accept a proposal, change a judgment or record a trade.
- A revoked key stops working at its next request.

## Boundaries

- Non-goal: cloud connectors that need a server on the internet.
- Non-goal: automatic trades or automatic acceptance.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-architect.md, section 7
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-ux.md, section 6

## Notes

- Assumption: The screen that enables portfolio access says that a cloud model sends what it reads to its provider.
