---
id: 6
type: story
title: "The manuals explain keys, the API and how to connect an agent"
parent: epic-local-ai-agents
covers: [E07-REQ-77, E07-REQ-78, E07-REQ-79, E07-REQ-80, E07-REQ-81, E07-REQ-82, E07-REQ-83, E07-REQ-84]
invariants: [INV-8, INV-11]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, docs/manual/administrator-manual.tex, docs/manual/user-manual.tex]
after: [5]
refined: true
hitl: true
risk: medium
---

# The manuals explain keys, the API and how to connect an agent

## Description

The administrator manual explains keys, the request log, the API and the connection of Claude Code, Claude Desktop and a script, and says that a key travels in clear over plain HTTP; the user manual explains the "Proposals" page. The owner then connects one agent through MCP and one script through the API.

## Requirements

- **E07-REQ-77 — Keys chapter:** The administrator manual shall explain creating and revoking a key, the request log and the member rights that a key carries.
- **E07-REQ-78 — Key in clear:** The administrator manual shall state that a key travels in clear over plain HTTP, which is acceptable only on a private network.
- **E07-REQ-79 — Never on the internet:** The administrator manual shall state that the default installation, `/api/v1` and `/mcp` included, is not exposed to the internet (INV-11).
- **E07-REQ-80 — API chapter:** The administrator manual shall hold an API chapter: the key header, the functions, the refusal codes, the pace limit and the OpenAPI address.
- **E07-REQ-81 — Connection guide:** The administrator manual shall give the steps to connect Claude Code over HTTP with a bearer key, and Claude Desktop through a local bridge, marking what is unverified.
- **E07-REQ-82 — Script example:** The administrator manual shall give a `curl` example that reads the studies and proposes a candidate.
- **E07-REQ-83 — Proposals in the user manual:** The user manual shall explain the "Proposals" page, the label "Agent's text", accepting, rejecting, and the edit hand that accepting a judgment needs.
- **E07-REQ-84 — Owner's trial:** WHEN the owner follows the connection guide with one agent through MCP and one script through the API, the server shall record a proposal from each.

## Invariants & Boundaries

- Binding invariants: `INV-8` (Neutral wording), `INV-11` (Private network)
- Must not change: the existing commands under `/app` keep their behaviour; the lock, the runs and their budget stay as epics 3 and 4 built them.
- Not here: portfolio access by key (INV-14), after epic-shared-portfolio.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E07-REQ-77 to 82 | Manual PDFs built by CI | Chapters present; the HTTP warning and INV-11 sentence present | Automated test (manual build) and reading |
| E07-REQ-82 | The `curl` example run against a test server | Reads studies and stores a candidate | Automated test |
| E07-REQ-81 | Claude Code steps followed on the owner's machine | Connects and lists studies | Step for a person (owner) |
| E07-REQ-81 | Claude Desktop steps (local bridge) | Connects, or the manual's "unverified" mark stays with the reason | Step for a person (owner) |
| E07-REQ-83 | User manual built | Section on "Proposals" present | Reading |
| E07-REQ-84 | Owner's installation, one MCP agent and one script | Two proposals; one accepted, one rejected; both in the history of decisions | Step for a person (owner) |

Verify: On his installation, the owner follows the manual: one agent through MCP and one script through the API each submit a proposal, and he accepts one and rejects the other.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-local-ai-agents/epic-local-ai-agents.md, section Requirements
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section 2026-12-21
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-15, AD-20; Structural seed and operations (Network))
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 7 (What this document leaves to later)
- code — {project-root}/docs/manual/administrator-manual.tex
- code — {project-root}/docs/manual/user-manual.tex

## Notes

- Step for a person: the owner creates the keys, connects his agent and runs the script on his own installation (Synology NAS behind Traefik in HTTP).
- Decision: 2026-12-21, lead: Claude Code: `claude mcp add --transport http steadyinvest http://<host>/mcp --header "Authorization: Bearer ${STEADYINVEST_KEY}"`, or the same in `.mcp.json` (`type: http`, `url`, `headers`); Claude Code expands `${VAR}` in a remote server's headers (code.claude.com/docs/en/mcp). The docs show only `https` examples and do not say whether `http://` on a LAN is accepted: unverified until the owner's trial.
- Decision: 2026-12-21, lead: Claude Desktop's custom connectors are reached from Anthropic's cloud on port 443, so they cannot reach a private-network server (support.claude.com, custom connectors with remote MCP). The manual proposes the local stdio bridge `mcp-remote` with `--header` and `--allow-http`; that route is unverified and is marked so in the manual.
