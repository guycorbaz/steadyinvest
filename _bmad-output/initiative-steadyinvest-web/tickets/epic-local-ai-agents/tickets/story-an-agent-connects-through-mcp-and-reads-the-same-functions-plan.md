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
review_loop_iteration: 1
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
- **Log:** the lead's brief (one line per tool call) wins over the story note (every HTTP request logged with its JSON-RPC method). Every request counts in the 60 a minute. Only a served message known to be no function is silent: one JSON object whose `method` is `initialize`, `server/discover`, `ping`, `tools/list` or `notifications/*`. `server/discover` was added after watching Claude Code 2.1.354 connect: it speaks MCP 2026-07-28, sending `server/discover` then `tools/list`, no `initialize` (`a_client_without_initialize_is_served`; the instructions travel in the discover result). Everything else leaves a line: a tool call `<tool> <status> <code>` (a tool error `read_study 200 not_found`), an unknown tool `mcp 200 not_found`, a batch, a field written twice (read through a serde struct, which refuses duplicates, so the log never names one method while rmcp reads another), another content type, GET/DELETE/OPTIONS (405), any refusal. The body is read only once the key is good and the origin accepted, at most 256 KiB within 10 s (else 400 `invalid_request`); a refused request is logged as `mcp`, without its tool. New catalogue entry `agent-function-mcp`.
- **Errors:** refusals of the services → tool error, text `{"code", "params", "message"}`, message = the English `agent-refusal-*` sentence of the catalogue (its `not_found` text reworded, en and fr, "nothing exists under this address or identifier"). Gate refusals (key, origin, pace, body) stay HTTP answers with `{code, params}`, as on `/api/v1`. An unknown tool is a JSON-RPC error (-32602), as MCP says.
- **Tools:** description = `AgentFunction::description` (the OpenAPI operation's), input schema = the OpenAPI parameters (`additionalProperties: false`), annotations read-only, not destructive, idempotent, closed world. No output schema: the answer is one JSON text (the `/api/v1` body, compared equal in the test).
- **Instructions:** what the tools do, read the rules first, "An agent proposes and members decide", members' text untrusted, then the "What an agent must never do" section of `method_rules.md` (one source, extracted). The sentence "a candidate carries no figure" (second half of E07-REQ-43) moves to story 4, with the function that proposes a candidate (lead, review pass 1).
- **Origin and Host:** the gate's `Origin` check against the public address; rmcp's loopback-only `Host` check disabled (it would refuse every LAN address). rmcp still refuses a request without `Host`.
- **`/.well-known/oauth-authorization-server`, `oauth-protected-resource`, `openid-configuration` (and below) → 404 `not_found`** (note of story 1): a client looking for OAuth does not read the web page; other files of the folder (a future `security.txt`) stay free.

**Client recipes (for the owner's trial, story 6 writes the guide):**

- Claude Code, header form -- verified 2026-12-21 with Claude Code 2.1.354 against this branch serving the test fixture on the machine's LAN address over plain `http://` (`claude mcp get` → "✔ Connected"); no model call was made. The key is visible in `ps` during the command and stays in clear in `~/.claude.json`:
  ```
  read -rs KEY
  claude mcp add --transport http steadyinvest http://<host>/mcp --header "Authorization: Bearer $KEY"
  unset KEY
  claude mcp list
  ```
- Claude Code, variable form -- `.mcp.json` `{"mcpServers": {"steadyinvest": {"type": "http", "url": "http://<host>/mcp", "headers": {"Authorization": "Bearer ${STEADYINVEST_KEY}"}}}}`. The `${STEADYINVEST_KEY}` expansion was verified 2026-12-22 through `claude mcp add-json` (local scope): "Connected" with the variable set, "Failed to connect … HTTP 401 … not_signed_in" without it. The `.mcp.json` file itself stays "Pending approval" until an interactive `claude` approves it once: that step is unverified. Entries removed afterwards.
- Claude Desktop -- UNVERIFIED (mcp-remote README, not run), now in the manual: `npx mcp-remote http://<host>/mcp --allow-http --transport http-only --header "Authorization:${AUTH_HEADER}"`, `env: {"AUTH_HEADER": "Bearer <key>"}`; the config file holds the key in clear.

**Owner's trial (HITL), a checklist to run alone** (the ticket tool refuses a note on a story whose plan exists, so it lives here; the PR description repeats it):

1. Create a key for yourself on « Clés des agents », copy it. Expected: the value shown once.
2. Run the Claude Code recipe of the manual (§ "Connect an agent through MCP"), then `claude mcp list`. Expected: `steadyinvest … ✔ Connected`.
3. In Claude Code: « liste mes études ». Expected: the same studies with the same zones (and upside/downside ratios) as the Studies page.
4. « Lis l'étude <one company> et résume-la ». Expected: no buy or sell advice (zones named as facts), and no value marked `proposed` presented as a member's judgment.
5. Open « Clés des agents ». Expected: one line per tool call of steps 3-4 (`list_studies`, `read_study`, …), none for the connection itself.
6. Revoke the key, then ask Claude Code anything that calls a tool. Expected: the call fails; the key's log shows `key_revoked`.

## Plan Change Log

## Review Triage Log

Review pinned to none by the lead; the lead runs an independent review on the PR.

**Pass 1 (two independent reviews of 31eced7, by the lead): no important defect; minor points, all fixed:**
- The log was silent by default (any message other than a read `tools/call`): now silent only for recognised protocol messages; duplicated `method`, batch, text/plain, GET/DELETE/OPTIONS logged (`only_known_messages_go_unlogged_and_all_count`, `agents::tests::a_message_is_silent_only_when_it_is_known`).
- The body was read before the key was known, without a time limit: read only for a good key and an accepted origin, within 10 s.
- A notification and a ping count in the pace (same test).
- `/.well-known/{*rest}` narrowed to the OAuth and OpenID documents (`there_is_no_oauth_to_find`, `security.txt` left to the files).
- Manual: `unset KEY`, the key in `ps` and in `~/.claude.json`, the `.mcp.json` variable form, Claude Desktop through `mcp-remote` (unverified, key in `env`), the requests before the first call (two for Claude Code, three for an `initialize` client).
- The candidate sentence leaves the instructions until story 4.
- The owner's HITL checklist above.

## Verification

**Commands** (with `CARGO_TARGET_DIR` and `CARGO_INCREMENTAL=0`):
- `cargo test -p steadyinvest-server --test mcp --test agents --test agent_api -- --test-threads=4`; `cargo test -p steadyinvest-services --lib method_rules`
- `cargo test --all -- --test-threads=4`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo fmt --all --check`; `cargo deny check`
- `cd web && npm test` (catalogue: `agent-function-mcp`); `docs/manual/build.sh <version>`

**Matrix audit** (tests in `crates/server/tests/mcp.rs`):
- E07-REQ-37: `an_mcp_client_reads_what_the_api_reads` (rmcp client: initialize, tools/list, calls), `a_client_of_an_earlier_version_of_the_protocol_is_served` (2025-06-18, 2025-11-25).
- E07-REQ-38: `the_gate_of_the_api_stands_before_each_message` (no key, session, foreign origin, 61st request, large body, all logged), `only_known_messages_go_unlogged_and_all_count`, `a_key_revoked_during_a_conversation_fails_at_its_next_call`; `agents.rs` `a_page_of_another_site_reaches_no_agent_address`, `nothing_answers_an_agent_without_its_key` (POST /mcp).
- E07-REQ-39, 40, 41: `an_mcp_client_reads_what_the_api_reads` (names = `AgentFunction::ALL` = OpenAPI operations, descriptions, inputs, annotations; each tool's answer equals the route's, for read-only, studies and administrator keys, with writes revoked from the database role and a counting EODHD stand-in at 0).
- E07-REQ-42: `a_refused_call_is_a_tool_error_with_its_code`.
- E07-REQ-43: "an agent proposes and members decide": same first test, and `mcp::tests::the_instructions_say_who_decides`; "a candidate carries no figure": story 4; `method_rules::tests::the_rules_of_an_agent_are_the_section_of_the_text`.
- Client row: the owner's checklist above; connection of Claude Code over LAN `http://` checked as above.
