---
title: 'An administrator gives an agent its own key, and revokes it'
type: feature
ticket: '1'
created: '2026-12-21'
status: built
baseline_revision: '056841cb1a2212773608a69f178470908518980d'
route: full
route_source: pinned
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

**Traces:** E07-REQ-01, E07-REQ-02, E07-REQ-03, E07-REQ-04, E07-REQ-05, E07-REQ-06, E07-REQ-07, E07-REQ-08, E07-REQ-09, E07-REQ-10, E07-REQ-11, E07-REQ-12, E07-REQ-13, E07-REQ-14, E07-REQ-15, E07-REQ-16, E07-REQ-17, E07-REQ-18, E07-REQ-19, E07-REQ-20, E07-REQ-21; INV-9, INV-11, INV-13.

**Problem:** No agent can connect: there is no key, no agent address and no record of what an agent asked.

**Approach:** An "Agent keys" page where an administrator creates and revokes keys tied to a member; one gate in front of `/api/v1` and `/mcp` that reads the key, the origin and the pace, and records every request; one function, "who am I".

## Boundaries & Constraints

**Always:** INV-9 (no key value in the database, a backup, the log, an error or a URL), INV-11 (nothing newly exposed), INV-13 (one permission check for members and keys). A key only reads and proposes, whatever its member's level. Every `Services::new` in a test has a stand-in address or a closed port.

**Never:** the study reads and the OpenAPI description (7.2), the MCP protocol (7.3), proposals (7.4, 7.5), the API chapter and the connection guide (7.6); portfolio access by key (INV-14). The commands under `/app` keep their behaviour.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E07-REQ-01, 02, 03 | create | name, open member | value in that answer only; SHA-256 stored | closed or unknown member: `unknown_member` |
| E07-REQ-04 | name | empty, 61 characters, used (any case, a revoked key too) | no key stored | `invalid_name`, `key_name_taken` |
| E07-REQ-06, 07 | revoke, then call | next request | author and moment kept | `key_revoked`; a second revocation: `unknown_key` |
| E07-REQ-08, 14 | no key, wrong key, session cookie only | any address under `/api/v1`, `/mcp` | refused | `not_signed_in` |
| E07-REQ-09, 10 | member moved, closed, temporary password | next request | new level | `member_closed`, `password_change_needed` |
| E07-REQ-11, 12 | every permission, every level | key | reading, proposing, itself only | `not_allowed` |
| E07-REQ-13 | key on `/app` | no session | as not signed in | `not_signed_in` |
| E07-REQ-15 | foreign `Origin` | GET or POST | refused | `other_address` |
| E07-REQ-16 | pace | 61st request within one minute | refused, then served again | `too_many_requests` with the seconds left |
| E07-REQ-17, 18 | log | served, refused, unknown key | one line each, 50 shown by key | not recorded: no answer given |
| E07-REQ-19 | after use | database, output at trace level | no key value | — |
| E07-REQ-21 | below administrator | page and commands | refused, no link | `not_allowed` |

</frozen-after-approval>

## Code Map

- `crates/services/src/access.rs` -- `Caller`, `Permission`, `allowed`: gains `Caller::Agent`, `open_to_agents` (exhaustive match), new permissions.
- `crates/services/src/agents.rs` (new) -- key format, hash, comparison, pace, `AgentFunction` (the one list that 7.2 to 7.5 extend), use cases.
- `crates/services/src/secret.rs` -- `random`, `sha256`; `accounts.rs` `checked_name`; `members.rs` pattern of commands.
- `crates/services/src/studies.rs` `fold` -- writes a member's preference under `ReadStudies`: its own permission, so that a key cannot.
- `crates/store/migrations/0021_agent_keys.sql`, `crates/store/src/agents.rs` (new); `rights.rs` `CHANGEABLE`, `JOB_BLIND`; `members.rs` `administrator_acts`.
- `crates/server/src/routes.rs` `app`, `caller`, `same_site`, `log_request`; `crates/server/src/agents.rs` (new) -- the gate and the agent routes; `answers.rs`.
- `web/src/routes/agent-keys/+page.svelte` (new), `+layout.svelte`, `commands.ts`, `locales/{en,fr}/app.ftl`.
- Tests: `crates/services/tests/agents.rs`, `crates/server/tests/agents.rs`, `http.rs` list of commands, `store/tests/rights.rs`, `web/tests/browser/agent-keys.test.ts`, `docker/test-image.sh`.

## Tasks & Acceptance

**Execution:**
- [x] `store` -- tables, rights, reads -- keys and revocations are history; the log is purged.
- [x] `services` -- permissions, keys, pace, "who am I" -- with unit and database tests.
- [x] `server` -- gate, routes, answers, redacted paths -- with HTTP tests.
- [x] `web` -- page, menu, texts in both languages -- with a browser test.
- [x] `docs` -- administrator manual, screens document, architecture spine.

**Acceptance Criteria:**
- E07-REQ-05: WHEN an administrator opens "Agent keys", the page shall show each key with its name, member, creator, creation date, last use and state.
- E07-REQ-20: WHEN a key calls "who am I", the server shall answer with its name, its member's name and level, and its functions.
- WHILE the page is 1280 px or 390 px wide, it shall not scroll sideways, in English and in French.

## Implementation Notes

- Implemented directly in the session that wrote the plan: it is itself a subagent of the lead, and holds the investigation.
- No human was there: the lead asked for a build without checkpoints. The choices below are the builder's.
- `/api/v1` and `/mcp` are plain routes with a wildcard, not nested routers: `nest` left `/api/v1/` to the pages of the web application (found by the test of unknown addresses).
- The test that reads the whole log of the process has its own file (`crates/server/tests/agent_secret.rs`): parallel tests decide between them which log lines are written.
- A member's closed account answers `member_closed` (403) and a temporary password `password_change_needed` (403); a revoked key `key_revoked` (401); no key or an unknown one `not_signed_in` (401).
- The value has no copy button: a browser gives a page over plain HTTP no access to the clipboard. One click selects it whole.
- The administrator manual has its section now, with the sentence on plain HTTP and the effect of a restore: a key revoked after the backup is active again. Story 6 adds the API and the connection of an agent.

## Plan Change Log

## Review Triage Log

### Review pass 1 (two independent reviews of PR #343 at 461b580, lead, 2026-12-21)

No important defect. Every point fixed:

1. The pace read its clock before the database, and a late request erased newer ones. The clock is read under the lock, and only moments more than a minute away are dropped, in the past or to come. Tests `a_late_request_erases_no_newer_one`, `requests_that_arrive_together_share_one_pace`.
2. A function that panics answers `internal` and leaves its line: `a_panic_leaves_its_line`.
3. Requests without a known key: 60 a minute in total; past them 429, one line, then no write. The purge removes the lines of one key, by the index (its plan was read on 100,000 lines); each key is purged at its first request after a start, then every 100. A known key past its own pace still leaves a line each time: only its holder can do that. Test `requests_without_a_key_cost_a_bounded_number_of_writes`.
4. `restore` says that revoked keys may be active again, to check before reopening.
5. The path is decoded, several times if needed, before the search; 32 hexadecimal digits in a row are cut too, so a key without its beginning does not reach the log.
6. The test of the commands changes key every 50, so that no 429 hides an answer. `HEAD`, `//api/v1`, `/API/v1`, `/%61pi/v1`: the last three get the page of the web application, never a function.
7. Note on story 4: a proposal and its line in one transaction.
8. The new key stays until « I have copied the key » or the next one; a refusal leaves it. Links, reloading and signing out ask first. After a lost answer the list is read again, and a key whose value nobody read is named. A session that ends by itself still takes the page away.
9. What a key is; the warning in a frame, only over http://.
10. Sentences and function names in the member's language, with the codes; « up to 50 »; the time zone named. These sentences are the log's own: those of the refusals hold values that a line does not keep.
11. A danger box before the restore steps, repeated under « On a new machine ».
12. The focus goes to « New key: … » alone, outside any live region.
13. Browser tests added for each case asked.

## Design Notes

- **Key:** `steadyinvest_<32 hex: the key's identifier>_<64 hex: 256 bits of the system's generator>`. The identifier finds the row; the SHA-256 of the whole value is then compared in constant time (`subtle`). A wrong secret for a known, even revoked, key is an unknown key.
- **Nothing to update:** keys and revocations are only added. The last use is the latest line of the log, refused requests included, so that it never depends on what was purged.
- **Log rule:** the server keeps the last 10,000 requests of each key, and the last 10,000 without a known key; it removes older ones as new ones arrive. Without a known key, 60 lines a minute at most, and one that says so. The story assumed no purge; the lead asked for a bound, since anyone on the network can add keyless lines.
- **Pace:** at most 60 requests served in any 60 seconds, in the server's memory, by key and never by network address: behind a proxy, every agent has the proxy's address. A refused request does not count.
- **The gate** wraps both surfaces, unknown addresses included, and goes on after a disconnection, so that no request escapes the log. `/mcp` answers `not_found` behind it until 7.3.
- **Log of the server:** the address of a request is cut where a key would start.

## Verification

**Commands** (with `CARGO_TARGET_DIR` and `CARGO_INCREMENTAL=0`):
- `cargo test -p steadyinvest-services --test agents` and `-p steadyinvest-server --test agents -- --test-threads=4`
- `cargo test --all -- --test-threads=4`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo fmt --all --check`
- `cd web && npm run check && npm test`
- `docker/test-image.sh <tag>` -- the browser tests, `agent-keys` included
