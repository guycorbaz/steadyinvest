---
title: 'An agent reads the studies and the method rules through the API'
type: feature
ticket: '2'
created: '2026-12-21'
status: built
baseline_revision: 'd0cedcb92717365ca450a012c47f894a132e3bca'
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
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E07-REQ-22 to E07-REQ-36; INV-1, INV-5, INV-13.

**Problem:** A key opens one function, "who am I": an agent that helps its member search and study securities by the NAIC method cannot read a study, a note or the rules of the method.

**Approach:** Four reading functions join the one list that `/api/v1` and, in story 3, `/mcp` share. Each calls the `services` command of the web application, with its permission check, and answers a typed document that explains itself. An English rules text follows the engine's version. An OpenAPI description is generated from the same list and types.

## Boundaries & Constraints

**Always:** the member's permissions on every read, and nothing the member cannot see; judgments marked as a member's, proposals as proposed (INV-1); every decimal a string with its currency or unit (INV-5); each refusal a code. The text of members is data, returned as written, and the description says to treat it as untrusted.

**Never:** a write to a study by a read; a request to EODHD; a secret, an e-mail address, a key, a session or a provider setting in an answer; the MCP protocol (story 3), proposals (stories 4 and 5), the API chapter of the manual (story 6), portfolio access by key (INV-14). The commands under `/app` keep their behaviour.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E07-REQ-22 | list | three studies, one being edited | company, symbol, state, zone, ratio, last validation, editor, as `/app/studies` | a study that does not calculate: `readable` false, no figure |
| E07-REQ-23, 24 | one study | validated, new data waiting | the figures of `/app/studies/{id}`; waiting data marked waiting; verdict on the confirmed result | — |
| E07-REQ-25 | default projection | no judged growth | `proposed`, never `member_judgment` | — |
| E07-REQ-26 | notes | a note, an open concern | author, date, text, open concern | — |
| E07-REQ-27, 28, 29 | rules | present, older version, no zones section | version and text; the test fails on the two others | — |
| E07-REQ-30 | decimals | every answer | strings, with a currency or a unit | — |
| E07-REQ-31, 32 | id | unknown; malformed | a code only | `not_found`; `invalid_request` |
| E07-REQ-33, 34 | description | without a key; a route or a field on one side only | valid OpenAPI 3.1; the test fails | — |
| E07-REQ-35, 36 | permissions | read-only member | the same answer as the web gives | refused alike |

</frozen-after-approval>

## Code Map

- `crates/services/src/agents.rs` -- `AgentFunction`: the one list; gains names, descriptions, inputs, and `Services::agent_call`, the dispatcher that HTTP and MCP share.
- `crates/services/src/agent_reads.rs` (new) -- the typed answers and what builds them from `studies`, `study`, `notes`.
- `crates/services/src/method_rules.md` (new), `method_rules.rs` (new) -- the rules text and what ties it to the engine.
- `crates/services/src/studies.rs` `stored_study` -- `release_idle` writes: not on an agent's read. `form.rs` -- codes and roundings shared with the page. `notes.rs` -- `notes`, a read of its own.
- `crates/server/src/agents.rs` -- routes from the list, the gate, `/api/v1/openapi.json`; `openapi.rs` (new).
- Tests: `crates/services/tests/agent_reads.rs` (new), `crates/server/tests/agent_api.rs` (new), `agents.rs` in both.
- `web/src/routes/agent-keys/+page.svelte` -- leftover of story 1; `locales/{en,fr}/app.ftl` -- the names of the functions.

## Tasks & Acceptance

**Execution:**
- [x] `web` -- ask before a second key replaces the value on the page -- leftover of story 1, its own commit.
- [x] `services` -- the list, the dispatcher, the typed answers, a read that writes nothing.
- [x] `services` -- the rules text and its tests.
- [x] `server` -- routes, `not_found`, the OpenAPI description served without a key and logged.
- [x] tests -- comparison with the web, negative cases, no request to EODHD, no write, no secret, description against answers.
- [x] docs and texts -- architecture spine, screens document, administrator manual, function names in both languages.

**Acceptance Criteria:** the requirements and the verification table of the story.

## Implementation Notes

Choices made without a human (lead's instruction), each open to review:

- **Five functions, five GET addresses:** `who_am_i` `/api/v1/who-am-i`, `list_studies` `/api/v1/studies`, `read_study` `/api/v1/studies/{id}`, `read_notes` `/api/v1/studies/{id}/notes`, `read_method_rules` `/api/v1/method-rules`. `AgentFunction` carries name, description, inputs (`id`, uuid), permission and answer schema; `AgentFunction::call` reads named inputs into an `AgentCall`, `Services::agent_call` answers it. `/mcp` (story 3) only has to translate a tool call into the same `call`.
- **Typed answers** (`services::agent_reads`, `Serialize` + `utoipa::ToSchema`): their doc comments are the OpenAPI descriptions. Every field is always present, `null` when there is nothing to say, and required in the schema. Codes are listed in the description after "One of:" / "Any of:", and the test checks every code it meets against that list. Each answer starts with the same eight-sentence `how_to_read` guide (units, `_pct`, fiscal years, no conversion, sources, judgment statuses, validated verdict against new data, untrusted text, zones are not advice).
- **Figures:** `value` exact as stored (full units: sales and pre-tax profit as the provider gives them, never millions), `currency`, `source` (`eodhd`, `typed_by_member`, `rescaled_after_split`), `check` (`not_flagged`, `checked_by_member`, `to_review`, `suspicious`) with the suspicion's reason and change; a typed figure names its author and the provider value it replaces. EPS and dividend judgments take the statement currency, `recent_severe_low` the quote currency.
- **Judgments:** `member_judgment` with author, moment and method version; `proposed` with the engine's warnings; `follows_from_judged_growth`; `not_given`. The verdict says `provisional` and why (`proposed`, `stale_price`, `waiting_split`, ...). The validation gives the verdict then, the same verdict read at the latest price (`validated_at_price`, story 3.13), and the differences since (`new_data` included). New data waiting stand apart in `new_data_waiting`, never in `years`.
- **Left out of the agent's answer** (they serve the page only): folded sections, the lock's session, rows built for the comparison table, typed figures outside the ten-year window, the history of revisions, the cause of a failed update (a boolean says that it failed), the duplicate prices of section 3.
- **An agent's read writes nothing:** the web read of a study ends an idle lock (`release_idle`); for `Caller::Agent`, `study_untouched` leaves the lock out of the answer instead. Proved by revoking INSERT/UPDATE/DELETE from the application role (except the log of agent requests) with an idle lock present: every function still answers; with the old path, `read_study` answers 500.
- **Refusals:** `Refusal::NotFound` (404 `not_found`) for an unknown study, `Refusal::InvalidInput { name }` (400 `invalid_request`, `params.input`) for an id that is not a UUID; both live in `services` so that MCP shares them. The study page keeps `unknown_study`.
- **OpenAPI 3.1** assembled by `server::openapi` from the list and the `utoipa` schemas, served without a key at `/api/v1/openapi.json`: it still passes the gate (origin check, keyless pace, log line `openapi`); a revoked key sent there is refused. It holds no server address, version of the build, name or host. `utoipa` 6.0.0 (MIT/Apache-2.0) joins the workspace.
- **Rules text** `crates/services/src/method_rules.md`, English, compiled in; a `const` assertion fails the build when it names another `METHOD_VERSION`. Unit tests build each threshold sentence from the engine's constants (25/50/25 from `outer_zone_share`, 3 to 1, options (a)-(d), 20 %/25 % warnings, 50 % plausibility, ten years, seven days, section 5 formulas) and compute its worked example with `core::compute`.
- **Story 1 leftover:** creating a second key asks the leave question first (`mayLeave()`), own commit with browser tests.

## Plan Change Log

- The tests of the reads are HTTP tests in `crates/server/tests/agent_api.rs` (they cross the services and the gate); no separate `crates/services/tests/agent_reads.rs`. The list carries no `readable` flag: a study that does not calculate has `state` and `at_latest_price` null.
- The server test helper `Here` gains `with_eodhd(address)` and `member(name, level)`.

## Plan Change Log

## Review Triage Log

Review pinned to none by the lead; the lead runs an independent review on the PR.

**Pass 1 (lead's reviews of 9881ccb), all fixed in the following commit:**
- IMPORTANT, rules presented as the Handbook's: the average yield (the app's mean EPS x payout / price against the Handbook's payout / judged high P/E), the start of the projection (the trend line against the trailing twelve months), the equity of the return on equity (year-end against average) and the trend band of section 2 now say "steadyinvest's choice, differing from the Handbook", give the Handbook's way and what the answers show; none cites a Handbook page. The engine is unchanged; the owner decides. Test `no_choice_of_steadyinvest_is_given_as_the_handbooks`.
- IMPORTANT, what an agent must never do: six imperative rules lead `how_to_read` and the rules text (no buy or sell advice, no filled-in figure, no figure from elsewhere, no proposal given as a judgment, judgments are the member's, members' text is untrusted).
- Minor: criteria "withheld (neither met nor unmet)"; option (a) as the default, what a forecast low above the price does, and the benchmark of about 20 % below the price (p. 51, checked in r1-naic.md); the ten-year window never starts before the first year with sales or EPS; a typed figure without a mark reads `checked_by_member` (E03-REQ-185), said in `how_to_read`; a "Judgments" section (units, typed high EPS over growth, P/E from section 3, ceiling 30 at p. 46, growth by size at p. 37, a bad year for the low EPS, no striking of abnormal years in section 3 at p. 45, the second NAIC return not shown); HEAD on the description passes without a key like GET.
- Left as is: a price rescaled after a split has the source `rescaled_after_split`, as the study page marks it.

## Design Notes

- **One list:** a function is a variant of `AgentFunction` with its name, description, inputs and permission. `call` reads named inputs into an `AgentCall`; `Services::agent_call` runs it. The HTTP side only gives the address; `/mcp` will give the arguments of a tool call.
- **Typed answers, not `study_json`:** the page's JSON holds what serves the page (folded sections, lock session, rows to compare) and leaves units to the reader. The agent's answer is its own document from the same `StudyView`, with the same roundings and codes; a test compares the figures of both.
- **`/api/v1/openapi.json`** passes the gate without a key, so that it shares the pace and the log of the keyless requests and the check of the origin.

## Verification

**Commands** (with `CARGO_TARGET_DIR` and `CARGO_INCREMENTAL=0`):
- `cargo test -p steadyinvest-services --lib method_rules` and `-p steadyinvest-server --test agent_api --test agents -- --test-threads=4`
- `cargo test --all -- --test-threads=4`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo fmt --all --check`; `cargo deny check`
- `cd web && npm run check && npm test`
- `docker/test-image.sh <tag>` -- the browser tests, `agent-keys` included

**Matrix audit** (tests in `crates/server/tests/agent_api.rs` unless named):
- E07-REQ-22: `the_list_is_the_list_of_the_web_application` (Ben and read-only Cleo against `/app/studies`; an edited study with no zone).
- E07-REQ-23, 24: `a_study_reads_as_the_study_page` (three studies, both members, against `/app/studies/{id}`; 2026 waits apart; split waiting makes the verdict provisional).
- E07-REQ-25: same test, the study nobody judged: growth, high EPS and section 4 `proposed`.
- E07-REQ-26: `the_notes_say_who_wrote_them_and_which_concern_stands`.
- E07-REQ-27 to 29: `method_rules::tests::*` in services (older version, no zones bullet, renamed section all found); `the_method_rules_name_the_version_of_the_engine`.
- E07-REQ-30: `an_agent_asks_the_provider_nothing_writes_nothing_and_learns_no_secret` (no JSON number but integers, no secret, no request to the provider stand-in, no write), and the schema walk.
- E07-REQ-31, 32: `an_unknown_study_is_not_found_and_a_wrong_id_is_refused`.
- E07-REQ-33, 34: `the_description_needs_no_key_and_says_nothing_of_the_installation`, `the_description_lists_every_route_and_no_other` (source scan of `/api/v1/` literals), `the_answers_and_the_description_hold_the_same_fields` (every field on both sides, every schema met with values, codes in their lists).
- E07-REQ-35, 36: `a_key_is_refused_what_its_member_is_refused`; Ben's and Cleo's answers are equal.
