---
title: 'The manuals explain keys, the API and how to connect an agent'
type: feature
ticket: '6'
created: '2026-12-22'
status: built
baseline_revision: 'efd016f7b986688dae48ede546c67c2d20878632'
route: full
route_source: auto
risk: medium
review: none
review_source: pinned
lenses_ran: []
review_loop_iteration: 1
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/manual/administrator-manual.tex
  - docs/manual/user-manual.tex
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E07-REQ-77, E07-REQ-78, E07-REQ-79, E07-REQ-80, E07-REQ-81, E07-REQ-82, E07-REQ-83, E07-REQ-84; INV-8, INV-11.

**Problem:** Stories 7.1 to 7.5 each added the minimum to the manuals: keys, API, MCP and proposals are scattered in one administrator section, a curl example puts the key on the command line, refusal codes are explained in part, the user manual still says that studies come later, and the owner has no checklist to run his trial alone.

**Approach:** Rewrite the agent part of the administrator manual as two sections (agent keys; the agent API and MCP, with connection guides, troubleshooting and the owner's trial checklist as an appendix), complete the user manual's Proposals section, align names across manuals, app texts (EN) and glossary, and check every address, header, field and code against the code, running the curl examples against a local server.

## Boundaries & Constraints

**Always:** INV-8 (neutral wording, EN and FR), INV-11 (the default installation, `/api/v1` and `/mcp` included, is not exposed to the internet). A key never appears on a command line or in the shell history in a curl example. What is unverified is marked so. No claim that a test or a run does not support.

**Never:** a new feature or a change of behaviour of `/api/v1`, `/mcp` or `/app`; a change to the user's Claude Code configuration; a request to EODHD; portfolio access by key (INV-14).

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E07-REQ-77 | keys chapter | admin manual | create, revoke, rights by level, request log, limits, restore warning | — |
| E07-REQ-78, 79 | plain HTTP | admin manual | a danger box: key in clear over `http://`, private network only; the installation, `/api/v1` and `/mcp` included, not exposed to the internet | — |
| E07-REQ-80 | API chapter | admin manual | key header, functions with answers, every refusal code with its HTTP status and params, 60 a minute, 50 open, keyless cap, `/api/v1/openapi.json` | — |
| E07-REQ-81 | connection | admin manual | Claude Code header form (checked) and `.mcp.json` form (approval step unverified); Claude Desktop through `mcp-remote` marked unverified, with the reason | — |
| E07-REQ-82 | script | curl examples run against a local server | reads the studies, stores a candidate; key read from a file or stdin | refusals as documented |
| E07-REQ-83 | user manual | Proposals | page, "Agent's text", accept, reject, the edit hand for a judgment value, what an agent cannot do, the cost of accepting | — |
| E07-REQ-84 | owner's trial | appendix of the admin manual | eight steps, each with its expected result | HITL: prepared, not run |

</frozen-after-approval>

## Code Map

- `docs/manual/administrator-manual.tex` -- section `agents` (lines 251-416) rewritten into `agents` (keys) and `api` (API, MCP, clients, troubleshooting); the who-am-i curl (269-277) and the candidate curl (321-328) put `$KEY` on the command line; appendix for the trial.
- `docs/manual/user-manual.tex` -- line 7 cover subtitle and line 20 "Studies ... come with the next versions" (stale); section `proposals` (207-221); "lock" (83, 95, 97, ...) against the glossary's "edit hand".
- `docs/manual/glossary.tex` -- generated from `locales/en/app.ftl` (`npm run glossary`), term "Edit hand"; not edited by hand.
- `crates/server/src/agents.rs` -- `path()` (eight addresses), `bearer()` (one `Authorization: Bearer`), `from_elsewhere()` (Origin), gate order, 405 answers `not_found`, OpenAPI GET/HEAD without key.
- `crates/server/src/answers.rs` -- status of each code; `Retry-After` on 429; body `{code, params}`.
- `crates/services/src/agents.rs` -- names, inputs, descriptions, `REQUESTS_A_MINUTE`, `REQUESTS_SHOWN`, `REQUESTS_KEPT`, `agent_arrives` order (revoked, closed, temporary password, pace).
- `crates/services/src/{agent_reads,proposals,method_rules}.rs` -- answer fields (`how_to_read`, `studies`, `last_change.revision`, `judgments[].status`, `proposals[]`), `method_version`.
- `crates/server/src/mcp.rs` -- tool error text `{code, params, message}`, instructions.
- `locales/{en,fr}/app.ftl` -- `agent-refusal-*`, `proposals-*`, `study-proposal-*`, `error-no-lock`, `proposals-accept-in-study`, `proposals-explanation`.
- `web/src/routes/studies/[id]/+page.svelte` `afterDecision` (198-210) -- focus fallback.
- `web/tests/browser/judgment-proposals.test.ts`, `entry.test.ts:220` -- texts asserted.

## Tasks & Acceptance

**Execution:**
- [x] `web/src/routes/studies/[id]/+page.svelte` -- skip a hidden target (`offsetParent === null`) in `afterDecision`, fall back to `#proposal-said`; browser test narrowing the window during the question -- own commit.
- [x] `locales/{en,fr}/app.ftl` + tests -- "edit hand" for the lock in the texts that name it (`error-no-lock`, `proposals-accept-in-study`, `proposals-explanation`) -- own commit.
- [x] `docs/manual/administrator-manual.tex` -- keys section, API section, clients, troubleshooting, trial appendix.
- [x] `docs/manual/user-manual.tex` -- intro, Proposals section, "edit hand".
- [x] run the curl examples and `docs/manual/build.sh`; record them below.

**Acceptance Criteria:**
- E07-REQ-77 to 83: WHEN `docs/manual/build.sh` runs, both PDFs shall build without a missing character or undefined reference, and hold the sections of the matrix.
- E07-REQ-82: WHEN the curl examples run against a local server, they shall read the studies and store a candidate.
- WHEN a judgment decision leaves its field hidden, the focus shall go to the live sentence.

## Implementation Notes

Implemented directly in the session that wrote the plan (a subagent of the lead, holding the investigation), as in stories 1 to 5. No human: the lead asked for a build without checkpoints; every choice below is the builder's, open to review.

**Choices made without a human:**
- **Two sections, not one chapter:** "Agent keys" (rights, create, revoke, request log, limits, restore warning) and "The agent API and MCP" (header, functions, description, proposing, refusals, curl, Claude Code, Claude Desktop, troubleshooting). The owner's trial is appendix A of the administrator manual.
- **curl without the key in argv:** `read -rs`, then `printf` (a builtin) into a file under `umask 077`, read with `curl -K`; bodies with `-d @file`. The Claude Code header form keeps its caution (key in `ps` and in `~/.claude.json`); the `claude mcp add-json` form with `${STEADYINVEST_KEY}` is given as the way to keep the key out of the settings.
- **Verified / unverified:** Claude Code header form and `add-json` variable form: "checked with Claude Code 2.1.354" (story 3's runs). The `.mcp.json` approval step: "not verified". Claude Desktop through `mcp-remote`: "not verified", with the reason (custom connectors come from Anthropic's servers on the Internet).
- **One name per thing:** "edit hand" (the glossary's term) replaces "lock" in the user manual and "the edit of the study" / "holds Edit" in the administrator manual and in three app texts (`error-no-lock`, `proposals-accept-in-study`, `proposals-explanation`, EN and FR); "request log", "agent key", "candidate", "judgment value", "method version" throughout. The button stays **Edit**; "Choose Edit first" is the button's name.
- **Refusal codes:** one table with every code an agent can receive (13), its HTTP status and its params, once; the troubleshooting table points to it. The order of the checks (Origin, key, pace, function) was read in `admit` and observed (a revoked key with a foreign Origin gets `other_address`).
- **User manual:** the introduction no longer says that studies come later; the cover subtitle follows. No glossary term added (story 4's choice: "proposal" would collide with a proposed judgment value).
- **Method version:** named as `method_version` of `read_study` and `read_method_rules`, with the build check; no version number written, so that the manual cannot drift.
- **E07-REQ-82 "automated test":** the same requests are covered by `crates/server/tests/proposals.rs` and `agent_api.rs`; the manual's own lines were run by hand (below), not turned into a new test.
- **Focus fallback:** `afterDecision` skips a target whose `offsetParent` is null. The browser test opens the proposal, narrows the window to 390 px and clicks the (now hidden) Accept with `dispatchEvent`; it fails without the fix (checked) and passes with it.

**Runs (local debug server on a fresh database of the test PostgreSQL, EODHD at `http://127.0.0.1:9`, removed afterwards):**
- The manual's curl lines, address replaced: key file by `read -rs`/`printf`/`umask 077` (mode 600), `who-am-i`, `studies`, `studies/{id}`, `candidate.json` + `proposals/candidates` (200, `open`), `proposals` (one candidate, open).
- Refusal table, each observed: `not_signed_in` 401 (no key, wrong key), `other_address` 403 with `params.address`, `not_found` 405 (GET on the POST address) and 404 (unknown address, unknown study), `invalid_request` 400 with `input` `id`, `price` (extra field), `body` (array), `currency` (P/E with a currency), `field` (rationale), `already_proposed` 409, `password_change_needed` 403 (temporary password), `not_allowed` 403 (read-only proposes), `too_many_requests` 429 with `Retry-After`, `key_revoked` 401 with the exact body of trial step 8; OpenAPI 200 without key; read-only `who-am-i` lists no propose function; log newest first.
- `/mcp` by curl: a tool error is `isError` with text `{"code","message","params"}`; GET answers 405.
- Browser: `first-day`, `agent-keys`, `proposals`, `judgment-proposals` (5, the new one included) all pass.
- Not run: `too_many_open_proposals` (covered by `a_key_holds_fifty_open_proposals_and_one_of_each_symbol`), `member_closed`, `database_unreachable`, `internal` (server tests); `entry.test.ts` (its text changed; needs the stand-in: CI); the whole image test (CI); any Claude Code or Claude Desktop command (the user's configuration is not touched).

**HITL, prepared not done:** the owner's trial (appendix A, eight steps), the Claude Desktop route, and the `.mcp.json` approval.

## Plan Change Log

## Review Triage Log

Review pinned to none by the lead; the lead runs an independent review on the PR.

**Pass 1 (lead's independent review of PR #348 at 5897010): no important defect; five minor points, all fixed in one commit:**
1. Troubleshooting, `member_closed`: "or create a key for another member".
2. curl script: lines in a subshell (`umask 077` and the key do not stay), file `"$HOME"/.steadyinvest.curl`, removed at the end and in trial step 8; "in bash or zsh" (`read -s` is not in sh or dash). The subshell form was run in bash: file mode 600, umask and `KEY` unchanged after it.
3. Restore: the server accepts the keys as soon as it starts again; "as soon as it restarts, open Agent keys and revoke again".
4. Trial: the candidate of step 5 is neither in a study nor on the watchlist; the introduction says that accepting it uses up to 13 EODHD calls.
5. Trial step 3: "the same zone, and the same figures to their rounding".

## Design Notes

- **curl without the key in argv or history:** `read -rs KEY` then `printf` (a shell builtin) writes a curl config file readable only by its owner (`umask 077`); `curl -K file`; `-d @file` for bodies. `rm` at the end.
- **One name per thing:** "edit hand" (glossary) for the lock; "agent key", "request log", "candidate", "judgment value", "Proposals page", "Agent's text", "method version".
- **REQ-82 "automated test":** the server tests `crates/server/tests/proposals.rs` and `agent_api.rs` send the same requests; the manual's examples are run by hand here and recorded, not turned into a new test.

## Verification

**Commands** (with `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target CARGO_INCREMENTAL=0`):
- `docs/manual/build.sh 0.1.0-rc.3` -- both PDFs, no warning that the script refuses.
- `cd web && npm run check && npm test` -- catalogue and glossary tests.
- local server on a fresh database of the test PostgreSQL, EODHD at `http://127.0.0.1:9`: each curl example of the manual; browser `first-day` then `judgment-proposals`.
