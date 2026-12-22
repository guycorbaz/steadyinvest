---
title: 'An agent proposes candidates, and members accept or reject them on the Proposals page'
type: feature
ticket: '4'
created: '2026-12-22'
status: in-progress
baseline_revision: 'c60e230b395c07481c65384af7239b6c8b2f7462'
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

**Traces:** E07-REQ-44, E07-REQ-45, E07-REQ-46, E07-REQ-47, E07-REQ-48, E07-REQ-49, E07-REQ-50, E07-REQ-51, E07-REQ-52, E07-REQ-53, E07-REQ-54, E07-REQ-55, E07-REQ-56, E07-REQ-57, E07-REQ-58, E07-REQ-59, E07-REQ-60, E07-REQ-61, E07-REQ-62, E07-REQ-63, E07-REQ-64, E07-REQ-85; INV-1, INV-4, INV-8, INV-13. Carried over: second half of E07-REQ-43 (story 3 note).

**Problem:** An agent that researched a company on the internet cannot hand it to the club: there is no function to propose a candidate, no page where members see it, and no way to put it on the watchlist so that the next update brings its data.

**Approach:** Two agent functions on the one list (`propose_candidate`, `list_my_proposals`), a « Propositions » / "Proposals" page for every member with « Accepter » / « Rejeter » for the studies level, and a run that describes a followed security that no fetch described, with the request of "Fetch the company", before its prices.

## Boundaries & Constraints

**Always:** INV-1 (no study is created or changed by a proposal or its acceptance), INV-4 (proposals and decisions are only added), INV-8 (neutral words, EN and FR, checked by the catalogue test), INV-13 (no function of `/api/v1` or `/mcp` accepts or rejects). A proposal holds only symbol, company name, text, links; anything else is refused. The agent's text is never sent anywhere and is shown as plain text. The proposal and its log line are written in one transaction, and the gate then writes no second line.

**Never:** an EODHD request for a proposal or its acceptance; a study created on acceptance; a figure from a proposal on the watchlist or in a study; judgment proposals (story 5); the connection guide and curl example (story 6); portfolio access by key (INV-14).

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E07-REQ-44 | propose | studies key, `ROG.SW`, name, text, 2 links | open proposal with key and moment, one log line | — |
| E07-REQ-45 | extra field | body with `price` | nothing stored | 400 `invalid_request`, `input: price` |
| E07-REQ-46, 47 | bad input | `rog sw`, empty name, 201-char name, 4,001-char text, 0 or 11 links, `javascript:` link | nothing stored | 400 `invalid_request` naming the input |
| E07-REQ-12 | read-only key | proposes | nothing stored | 403 `not_allowed` |
| E07-REQ-49, 50 | limits | 51st open; same key and symbol open | nothing stored | 409 `too_many_open_proposals` / `already_proposed` |
| E07-REQ-48 | no provider | propose and accept with a counting stand-in | count unchanged | — |
| E07-REQ-51 to 55 | page | read-only member; `<script>`, `**bold**` text; link | all listed, no buttons; literal text under "Agent's text"; new tab, `rel` noopener noreferrer nofollow | — |
| E07-REQ-56, 57, 59 | accept `NEWCO.US` never fetched | studies member | watchlist line with member and moment, security by symbol alone, no study | — |
| E07-REQ-60 to 63 | reject; second decision; read-only | — | decision with author and date | 409 `already_decided` (`name`); 403 `not_allowed` |
| E07-REQ-63, INV-13 | key accepts | any route or tool | no such function | 404 / JSON-RPC unknown tool |
| E07-REQ-64 | key lists | after one decision | state, author, date | — |
| E07-REQ-58 | next run | `NEWCO.US` known to the stand-in | described (12 calls), then prices; the line shows the company | — |
| E07-REQ-85 | unknown symbol | seven runs | `unknown_ticker`, then "not found" | — |

</frozen-after-approval>

## Code Map

- `crates/services/src/agents.rs` -- `AgentFunction` (one list, `ALL`), `AgentInput`, `AgentCall`, `AgentReading`, `call`, `agent_call`, `record_agent_request` (purge counter). Inputs become JSON values with a kind (uuid, symbol, text with a limit, links) and a JSON schema; `writes()`; unknown inputs refused.
- `crates/services/src/proposals.rs` (new) -- checks, `propose_candidate`, `my_proposals`, `proposals` (web), `decide_proposal`; typed answers for the OpenAPI.
- `crates/services/src/access.rs` -- new `Permission::DecideProposals` (studies, closed to agents); `Propose` exists.
- `crates/services/src/provider.rs` `checked_ticker` -- reused for the symbol. `lib.rs` -- new refusals.
- `crates/services/src/updates.rs` `Work::securities_of`, `store_splits`, `update` -- describe an undescribed followed security in the splits phase; its statements count as read.
- `crates/store/migrations/0022_proposals.sql`, `crates/store/src/proposals.rs` (new) -- tables, one-transaction writes; `updates.rs` `securities_to_update` (quote currency optional), `record_description`; `securities.rs` `add_profile` pub(crate); `rights.rs` `JOB_WRITES` + `security_profiles` (AD-7), `JOB_BLIND` + new tables.
- `crates/server/src/agents.rs` (`path`, method, body, `Recorded`), `mcp.rs` (schemas, annotations, instructions), `openapi.rs` (requestBody, refusals), `answers.rs`, `routes.rs` (`/app/proposals`).
- `web/src/routes/proposals/+page.svelte` (new), `+layout.svelte`, `lib/commands.ts`, `locales/{en,fr}/app.ftl`.
- Tests: `crates/services/tests/proposals.rs` (new, stand-in), `crates/server/tests/proposals.rs` (new), `mcp.rs`, `agent_api.rs`, `http.rs`, `store/tests/rights.rs`, `web/tests/browser/proposals.test.ts` (new).
- Docs: user and administrator manuals, screens document, arch spine (AD-7, AD-15 Built line), `method_rules.md` if needed.

## Tasks & Acceptance

**Execution:**
- [x] `store` -- migration, proposals store, job description, rights.
- [x] `services` -- inputs as JSON, the two functions, the web commands, the described run.
- [x] `server` -- POST route with body, no second log line, MCP tool, OpenAPI, web routes.
- [x] `web` -- page, menu, catalogue.
- [x] tests -- every row of the matrix and the verification table, fuzz of the body.
- [x] docs -- manuals, screens, spine.

**Acceptance Criteria:** the requirements and verification table of the story; the page at 1280 px and 390 px, EN and FR, without sideways scrolling.

## Implementation Notes

Implemented directly in the session that wrote the plan (a subagent of the lead, holding the investigation), as in stories 1 to 3. No human: the lead asked for a build without checkpoints; every choice below is the builder's, open to review.

**Choices made without a human (open to review):**
- **Refused, never stripped:** any field other than the four, or one of another JSON type, is `invalid_request` with `params.input`; nothing is stored. Every function now refuses an input it does not name (a read tool given an extra argument was ignored before).
- **At least one link:** a candidate cites a source (E07-REQ-47 sets only the upper bound).
- **Duplicates by key (E07-REQ-50):** another key may propose the same open symbol; a decided proposal frees its symbol and its place among the 50.
- **Accepting a symbol already listed:** the decision is recorded, the watchlist does not change, and the page marks such an open proposal « Déjà sur la liste de suivi ».
- **List for every level:** `list_my_proposals` needs only `ReadStudies`; a read-only key gets its (empty) list.
- **13 calls, not 14:** the description by "Fetch the company" brings the split feed, which serves as the run's split feed, so the run asks fundamentals, daily prices and split feed (12 calls), then the prices (1). The story's table reads "then split feed and prices"; the split feed is not asked twice. The next run asks split feed and prices only: the statements were read with the description. A description cut by the budget or a failure stores nothing and is asked again at the next run.
- **Nav:** « Propositions » after « Liste de suivi »; the bar holds on one line in French at 1280 px (browser test measures it).
- **Glossary:** no term added: the glossary explains the terms of a study, and « proposition » there would collide with a proposed judgment value.
- **No method-rules change:** `method_rules.md` says nothing of candidates; its "never" rules already cover advice.
- **Untrusted text:** a box with a dashed frame under « Texte de l'agent », folded once decided; plain text (`white-space: pre-wrap`); only an http(s) address becomes a link, showing itself, `target=_blank`, `rel="noopener noreferrer nofollow"`, `referrerpolicy=no-referrer`. It is a `group`, not a `region`: two proposals of one symbol would make two landmarks of one name.

## Plan Change Log

## Review Triage Log

Review pinned to none by the lead; the lead runs an independent review on the PR.

**Pass 1 (two independent reviews of d7038c1, by the lead): no important defect; minor points, all fixed:**
- Texts: "never a figure" was wrong for the free text; now "no figure of the agent enters the watchlist or a study" (page, both languages, user manual). French « Une fois la proposition acceptée, … » and « (clé révoquée depuis) ».
- Read-only members see Accept and Reject grey (`aria-disabled`) with « Votre accès est en lecture seule » beside them (Button rules), instead of no button.
- Accepting: the question states the cost (up to 13 calls for a symbol never fetched; about 10 calls a run for up to 7 runs if EODHD does not know it); the notice links « Voir la liste de suivi ». Only the clicked button reads « En cours… »; the other waits with « En attente de la réponse du serveur ». `already_decided` no longer says to reload: the page reads the list again and shows who decided.
- MCP instructions: the "never" block right after the first paragraph (`the_instructions_say_who_decides` checks the order).
- Links with a backslash, a space, a no-break space or a tab are refused, not rewritten by the parser (unit test).
- Tests added: `two_members_deciding_at_once_make_one_decision` (10 rounds, accept/accept and accept/reject); browser: double click on Accept (one question, one request), the waiting button, the read-only buttons, a decision taken elsewhere first named on the page.
- Spine AD-7: the widened INSERT on `security_profiles`, and the latest profile wins (`seen_at DESC, id DESC`).
- Leftover date flake (own commit): `docker/test-image.sh` exports `STAND_IN_TODAY`, the day from which it dates the stand-in; `standInDay` (`web/tests/browser/page.ts`) counts from it, used by `updates.test.ts`. `studies.test.ts` and `rates.test.ts` already read the dates from the answers themselves. The other day computations (`splits`, `failures`, `confirm-split`, the scheduled day of `updates`) concern the server's own today, not the stand-in, and already wait out 00:00 UTC; `notes` and `validation` compare a moment the server just wrote with the local today (left as they are, outside the stand-in convention).

## Design Notes

- **Functions:** `propose_candidate` = `POST /api/v1/proposals/candidates`, body `{symbol, company_name, text, links}`; `list_my_proposals` = `GET /api/v1/proposals` (any level: a read-only key gets its empty list). The MCP tool's input schema is the request body schema (one source in `services`).
- **No figure (E07-REQ-45):** refused, never stripped: any other field, or a field of another JSON type, is `invalid_request` with `params.input`. Figures in the prose of the text stay: they are the agent's argument, shown labelled, and reach neither the watchlist nor a study.
- **Checks:** symbol by `checked_ticker` (stored in capitals); name 1 to 200 characters, text 1 to 4,000 (after trimming, counted in characters); 1 to 10 links, each `http`/`https` with a host, no user or password, at most 2,000 characters, stored as the `url` crate writes it (host in punycode); control characters (except line breaks and tabs in the text) and bidirectional overrides refused.
- **Log:** the proposal and its line (`propose_candidate 200 -`) in one transaction; the answer carries a mark (`Recorded`) that the gate reads, so it adds no line. A refusal leaves the gate's line as before.
- **Decision:** one row per proposal (primary key): a second decision finds it and answers `already_decided` with its author. Accepting locks the symbol, stores the security by its symbol if new, adds a `follow` event if not listed, in the same transaction. An already listed symbol: decision recorded, nothing on the watchlist, the page says so.
- **Run (E07-REQ-58):** `securities_to_update` also gives followed or studied securities without any quote currency. In the splits phase such a security is described by `fetch_company` (fundamentals, prices, splits: 12 calls, paced, in the budget); its feed counts as the run's split feed, the job stores feed, profile and statement facts (no price fact: the prices phase stores the closes as traded) and interim periods; its statements phase records a result without a second request. AD-7: the job role inserts into `security_profiles`.

## Verification

**Commands** (with `CARGO_TARGET_DIR` and `CARGO_INCREMENTAL=0`):
- `cargo test -p steadyinvest-services --test proposals --test agents --lib`; `-p steadyinvest-server --test proposals --test mcp --test agent_api --test agents --test http`; `-p steadyinvest-store` -- all `--test-threads=4`
- `cargo test --all -- --test-threads=4`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo fmt --all --check`; `cargo deny check`
- `cd web && npm run check && npm test`; `docs/manual/build.sh <version>`
- Browser: `docker/test-image.sh <tag>` runs `proposals` after `agent-keys`. Run here against a local debug server on a fresh database of the test PostgreSQL (EODHD at `127.0.0.1:9`): `first-day`, `members` (its e-mail test needs the mailbox of the image script), `agent-keys`, `proposals`.

**Matrix audit:**
- E07-REQ-44, 45, 46, 47, 12, 48: services `a_proposal_is_stored_with_its_key_and_every_bad_one_is_refused`; server `a_key_proposes_and_members_decide_over_http`, mcp `an_agent_proposes_a_candidate_through_mcp_as_through_the_api` (counting stand-in at 0); unit tests of `services::proposals`.
- E07-REQ-45 beyond the criteria: `no_body_puts_a_figure_or_markup_on_the_watchlist_or_in_a_study` (fixed-seed generator of bodies).
- E07-REQ-49, 50: `a_key_holds_fifty_open_proposals_and_one_of_each_symbol`.
- One transaction: `without_its_line_a_proposal_is_not_stored` (services), `a_proposal_without_its_line_fails_on_both_surfaces` (INSERT on `agent_requests` revoked: no proposal, 500 / tool failure); one line per proposal in both server tests.
- E07-REQ-51 to 55: browser `proposals.test.ts` (literal `<script>`, `**bold**`, `<img onerror>`; no `b`, `img`, `script` element; `window.pwned` unset; `rel`, `target`, `href`; axe; EN and FR at 1280 and 390 px; the bar on one line); catalogue test for the words.
- E07-REQ-56, 57, 59, 60, 61, 62, 63, 64: `members_decide_and_the_agent_reads_what_they_decided` (services), the server HTTP test, browser tests 2 and 3; INV-13: `agents.rs` services (`accept`, `reject`, `proposals` refused to a key), server test (no `/api/v1` address), mcp test (no tool).
- E07-REQ-58, 85: `the_next_run_describes_an_accepted_symbol_or_reports_it_unknown` (stand-in: four requests in order, 23 calls with NOPE.US's refused fundamentals, profile and facts stored, no study; next run split feed and prices only; seven runs then `not_found_since`, and no request after).
- A revoked key's proposals: `the_proposals_of_a_revoked_key_stay`, browser test 4.
- AD-7: `store/tests/rights.rs` (13 writable tables with `security_profiles`; the job is blind to and refused on the two new tables; the application cannot change them).
- E07-REQ-43 (second half): `mcp::tests` and `an_mcp_client_reads_what_the_api_reads` assert "A candidate carries no figure" in the instructions.

**Screenshots** (scratchpad, looked at): `proposals-open-en-1280.png`, `proposals-open-en-390.png`, `proposals-{en,fr}-{1280,390}.png`.
