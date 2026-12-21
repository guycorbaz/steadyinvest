---
title: 'An agent connects through MCP and reads the same functions'
type: feature
ticket: '3'
created: '2026-12-21'
status: built
baseline_revision: 'b12ed83db3d08c04b7de91ee9e3e579d1210dad2'
route: full
route_source: auto
risk: high
review: none
review_source: pinned
lenses_ran: []
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E07-REQ-37 to E07-REQ-43; INV-11, INV-13.

**Problem:** `/mcp` answers `not_found`: an MCP client such as Claude Code cannot reach the functions that `/api/v1` gives to an agent helping its member study securities by the NAIC method.

**Approach:** `/mcp` serves the streamable HTTP transport of `rmcp`, behind the gate of `/api/v1`, with one tool for each `AgentFunction`, each calling `Services::agent_call` as its route does. No session outlives a request, so a revoked key fails at its next call.

## Boundaries & Constraints

**Always:** INV-11 (private network: plain HTTP is stated as acceptable on a private network only); INV-13 (the same permission checks as `/api/v1`, no tool that accepts a proposal or writes). The same key, pace, origin check and log as `/api/v1`. Members' text is untrusted data, said in the instructions.

**Never:** a request to EODHD; a write other than the log of the agents; session state that outlives a key's revocation; proposals (stories 4 and 5); the full connection guide (story 6); portfolio access by key (INV-14). The commands under `/app` keep their behaviour.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E07-REQ-37 | handshake | `initialize`, `tools/list` over HTTP POST | protocol answer, five tools | — |
| E07-REQ-38 | gate | no key, a session, revoked key, foreign `Origin`, 61st request | refused as on `/api/v1`, logged | HTTP 401/403/429 with `{code, params}` |
| E07-REQ-39, 40 | one list | tools against `/api/v1` operations | same names, descriptions, inputs; same answers | a test fails on a difference |
| E07-REQ-41 | tools/list | each tool | English description, input schema | — |
| E07-REQ-42 | refusal | unknown study, bad id | tool error with `not_found` / `invalid_request` | `isError`, HTTP 200 |
| E07-REQ-43 | instructions | `initialize` | both sentences and the "never" rules | — |

</frozen-after-approval>

## Code Map

- `crates/server/src/mcp.rs` (new) -- `Tools` (`ServerHandler`): tools from `AgentFunction::ALL`, `call_tool` → `AgentFunction::call` → `Services::agent_call`; instructions; `service()` (stateless, JSON answers, `Host` check off).
- `crates/server/src/agents.rs` -- `surfaces` routes `/mcp` to the service; `admit` reads the JSON-RPC body of `/mcp` to name the tool, lets protocol messages pass without a line, logs tool calls and refusals.
- `crates/server/src/answers.rs` -- `Answer::body`, `code` for the tool errors. `routes.rs` -- `/.well-known/*` → `not_found`.
- `crates/services/src/method_rules.rs` -- `agent_rules()`, the "never" section; `texts.rs` -- `refusal_sentence(code)`.
- Tests: `crates/server/tests/mcp.rs` (new, rmcp client over TCP); `agents.rs` adjusted (`/mcp` with a key is now served).
- `locales/{en,fr}/app.ftl`, `docs/manual/administrator-manual.tex`, arch spine (story 3 "Built" line, rmcp row).

## Tasks & Acceptance

**Execution:**
- [x] check that rmcp 3.16.0 builds with axum 0.8.9 / http 1.6 / tower 0.5 -- it does, no second version of any of them.
- [x] `server` -- `mcp.rs`, the route, the gate's reading of a tool call and its log line.
- [x] `services` -- the "never" rules and the catalogue sentence, exported.
- [x] tests -- an rmcp client: initialize, tools/list, each tool with a key of each level (no EODHD, no write), refusals, revoked key mid-conversation, gate per message, earlier protocol versions, no OAuth.
- [x] docs -- administrator manual (minimum to connect), arch spine, catalogue.

**Acceptance Criteria:** the requirements and verification table of the story.

## Implementation Notes

Choices made without a human (lead's instruction), each open to review:

- **rmcp 3.16.0**, `default-features = false`, server features `server` and `transport-streamable-http-server`; `macros` dropped (tools are built from the list, not from attributes: fewer dependencies). Dev-dependency features `client`, `transport-streamable-http-client-reqwest` (reqwest 0.13.5, the workspace's). No version conflict: one axum, http, hyper, tower, reqwest. New crates: schemars 1.2, sse-stream, darling, pastey, ref-cast, dyn-clone, wasm-streams and a few more.
- **No session:** `legacy_session_mode(false)` with `NeverSessionManager` and `json_response(true)`: each POST is answered on its own and passes the gate; GET and DELETE answer 405. A revoked key fails at its next message (tested with a connected rmcp client).
- **Log:** the lead's brief (one line per tool call) wins over the story note (every HTTP request logged with its JSON-RPC method). Every request still counts in the 60 a minute. A served `initialize`, `notifications/initialized`, `tools/list` leaves no line; a refused one leaves `mcp <status> <code>`; a tool call leaves `<tool> <status> <code>`, a tool error `read_study 200 not_found`. An unknown tool is `mcp 200 not_found`. The gate reads the body (256 KiB at most, else 400 `invalid_request`) to name the tool before the call, so a refused call names its tool too. New catalogue entry `agent-function-mcp`.
- **Errors:** refusals of the services → tool error, text `{"code", "params", "message"}`, message = the English `agent-refusal-*` sentence of the catalogue (its `not_found` text reworded, en and fr, "nothing exists under this address or identifier"). Gate refusals (key, origin, pace, body) stay HTTP answers with `{code, params}`, as on `/api/v1`. An unknown tool is a JSON-RPC error (-32602), as MCP says.
- **Tools:** description = `AgentFunction::description` (the OpenAPI operation's), input schema = the OpenAPI parameters (`additionalProperties: false`), annotations read-only, not destructive, idempotent, closed world. No output schema: the answer is one JSON text (the `/api/v1` body, compared equal in the test).
- **Instructions:** what the tools do, read the rules first, "An agent proposes and members decide", "A candidate security that an agent proposes carries no figure", members' text untrusted, then the "What an agent must never do" section of `method_rules.md` (one source, extracted).
- **Origin and Host:** the gate's `Origin` check against the public address; rmcp's loopback-only `Host` check disabled (it would refuse every LAN address). rmcp still refuses a request without `Host`.
- **`/.well-known/*` → 404 `not_found`** (note of story 1): a client looking for OAuth does not read the web page.

**Client recipes (for the owner's trial, story 6 writes the guide):**

- Claude Code -- verified 2026-12-21 with Claude Code 2.1.354 against this branch serving the test fixture on the machine's LAN address over plain `http://` (`claude mcp get` → "✔ Connected"); no model call was made, so a real conversation is the owner's step:
  ```
  read -rs KEY
  claude mcp add --transport http steadyinvest http://<host>/mcp --header "Authorization: Bearer $KEY"
  claude mcp list
  ```
  `--scope user` for every project; in `.mcp.json`: `{"type": "http", "url": "http://<host>/mcp", "headers": {"Authorization": "Bearer ${STEADYINVEST_KEY}"}}` (documented `${VAR}` expansion, not tested). Claude Code treats a 401/403 as "needs authentication" or, with an `Authorization` header set, as a failed connection.
- Claude Desktop -- UNVERIFIED (mcp-remote README, not run): `claude_desktop_config.json`
  ```
  { "mcpServers": { "steadyinvest": { "command": "npx",
      "args": ["mcp-remote", "http://<host>/mcp", "--allow-http", "--transport", "http-only",
               "--header", "Authorization:${AUTH_HEADER}"],
      "env": { "AUTH_HEADER": "Bearer <key>" } } } }
  ```
  No space after the colon in `--header` (Windows mangles spaces in arguments); `--allow-http` on a private network only; needs Node.js.

## Plan Change Log

## Review Triage Log

Review pinned to none by the lead; the lead runs an independent review on the PR.

## Verification

**Commands** (with `CARGO_TARGET_DIR` and `CARGO_INCREMENTAL=0`):
- `cargo test -p steadyinvest-server --test mcp --test agents --test agent_api -- --test-threads=4`; `cargo test -p steadyinvest-services --lib method_rules`
- `cargo test --all -- --test-threads=4`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo fmt --all --check`; `cargo deny check`
- `cd web && npm test` (catalogue: `agent-function-mcp`); `docs/manual/build.sh <version>`

**Matrix audit** (tests in `crates/server/tests/mcp.rs`):
- E07-REQ-37: `an_mcp_client_reads_what_the_api_reads` (rmcp client: initialize, tools/list, calls), `a_client_of_an_earlier_version_of_the_protocol_is_served` (2025-06-18, 2025-11-25).
- E07-REQ-38: `the_gate_of_the_api_stands_before_each_message` (no key, session, foreign origin, 61st request, large body, all logged), `a_key_revoked_during_a_conversation_fails_at_its_next_call`; `agents.rs` `a_page_of_another_site_reaches_no_agent_address`, `nothing_answers_an_agent_without_its_key` (POST /mcp).
- E07-REQ-39, 40, 41: `an_mcp_client_reads_what_the_api_reads` (names = `AgentFunction::ALL` = OpenAPI operations, descriptions, inputs, annotations; each tool's answer equals the route's, for read-only, studies and administrator keys, with writes revoked from the database role and a counting EODHD stand-in at 0).
- E07-REQ-42: `a_refused_call_is_a_tool_error_with_its_code`.
- E07-REQ-43: same first test, and `mcp::tests::the_instructions_say_who_decides_and_what_a_candidate_holds`; `method_rules::tests::the_rules_of_an_agent_are_the_section_of_the_text`.
- Client row: owner's step (story 6); connection of Claude Code over LAN `http://` checked as above.
