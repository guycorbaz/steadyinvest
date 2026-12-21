---
id: 3
type: story
title: "An agent connects through MCP and reads the same functions"
parent: epic-local-ai-agents
covers: [E07-REQ-37, E07-REQ-38, E07-REQ-39, E07-REQ-40, E07-REQ-41, E07-REQ-42, E07-REQ-43]
invariants: [INV-11, INV-13]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [2]
refined: true
hitl: true
risk: high
---

# An agent connects through MCP and reads the same functions

## Description

The server answers MCP on `/mcp` over the streamable HTTP transport, with the same bearer key and the same function list as `/api/v1`. Claude Code connects to it over plain HTTP and reads a study.

## Requirements

- **E07-REQ-37 — MCP endpoint:** The server shall serve MCP over the streamable HTTP transport at `/mcp`.
- **E07-REQ-38 — Bearer key:** The MCP endpoint shall read the key from the `Authorization: Bearer` header and apply E07-REQ-07 to E07-REQ-19 to every request.
- **E07-REQ-39 — Same functions:** The MCP tools and the `/api/v1` functions shall form one list, each tool calling the same `services` command as its route.
- **E07-REQ-40 — Lists checked:** IF an MCP tool has no `/api/v1` route, or an `/api/v1` function has no MCP tool, THEN the build shall fail.
- **E07-REQ-41 — Tool descriptions:** Each MCP tool shall carry an English description and an input schema.
- **E07-REQ-42 — Refusals:** WHEN a `services` command refuses an MCP call, the server shall return a tool error that carries the refusal code.
- **E07-REQ-43 — Instructions:** The MCP server shall state in its instructions that an agent proposes and members decide, and that a candidate carries no figure.

## Invariants & Boundaries

- Binding invariants: `INV-11` (Private network), `INV-13` (Same rights for agents)
- Must not change: the existing commands under `/app` keep their behaviour; the lock, the runs and their budget stay as epics 3 and 4 built them.
- Not here: portfolio access by key (INV-14), after epic-shared-portfolio.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E07-REQ-37 | MCP `initialize` then `tools/list` over HTTP POST | Protocol answer; the tool list | Automated test with an MCP client |
| E07-REQ-38 | No header; revoked key; 61 calls in a minute; foreign `Origin` | Refused as on `/api/v1`; each call logged | Negative test |
| E07-REQ-39, 40 | Tool list against the `/api/v1` function list | Same names; a missing one fails the build | Automated test |
| E07-REQ-39 | `read_study` and `GET /api/v1/studies/{id}` on one study | Same content | Automated test |
| E07-REQ-41 | `tools/list` | Each tool has a description and a schema | Automated test |
| E07-REQ-42 | `read_study` on an unknown study | Tool error with `not_found` | Negative test |
| E07-REQ-43 | `initialize` | Instructions hold both sentences | Automated test |
| Client | Claude Code over `http://` with a bearer header, on the owner's network | Lists studies and reads one | Step for a person (owner) |

Verify: The owner adds the server to Claude Code with `claude mcp add --transport http` and a bearer header, and asks it to list the studies and summarise one; the requests appear in the key's log.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-local-ai-agents/epic-local-ai-agents.md, section Requirements
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section 2026-12-21
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-1, AD-14, AD-15, AD-20; Stack (rmcp))
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 3 (Navigation and screens of 1.0)
- code — {project-root}/crates/server/src/routes.rs (`app`)
- code — tag desktop-final: crates/mcp (former rmcp server, stdio)

## Notes

- Decision: 2026-12-21, lead: crate `rmcp` 3.16.0 (crates.io, `cargo search` and `cargo info`, 2026-12-21), the official Rust SDK, features `server`, `macros` and `transport-streamable-http-server`; its streamable HTTP service is a tower service nested in the axum router. The former desktop application used 3.9 with `transport-io` (stdio).
- Assumption: rmcp 3.16 builds against the workspace's axum and `http` versions; the builder checks it first and records the result here before any other work, falling back to the latest rmcp that does.
- Decision: 2026-12-21, lead: every HTTP request to `/mcp` counts in the 60 a minute and is logged; the function logged is the JSON-RPC method, with the tool name for `tools/call`.
- Assumption: the server runs the transport without long-lived sessions where rmcp allows it, so that a restart costs an agent only a new `initialize`.
- Step for a person: the owner connects Claude Code from his own machine; builders test with an MCP client in the test suite, never with the owner's key.
- Check beyond the criteria (high risk): a test sends each tool name of the list with a key of each level and proves that no tool reaches a writing `services` command other than the proposals.
- From story 1: /mcp already stands behind the gate of server::agents (key, origin, pace, log) and answers not_found; replace that fallback. The gate logs a function from the address, so an MCP call must give it the tool called. /.well-known/oauth-* answers the web page with 200: some MCP clients look there.
