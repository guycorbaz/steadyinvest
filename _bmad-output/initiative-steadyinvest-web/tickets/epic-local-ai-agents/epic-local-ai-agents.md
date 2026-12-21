---
type: epic
title: "The AI proposes, members decide"
parent: "initiative-steadyinvest-web"
covers: [CAP-7]
okrs: []
invariants: [INV-1, INV-3, INV-4, INV-5, INV-8, INV-9, INV-11, INV-13]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
refined: true
risk: high
---

# The AI proposes, members decide

## Description

In version 1.0, an AI agent running on the group's private network connects with its own key through an MCP server or a documented HTTP API. It reads the studies, their notes and the method rules, and proposes candidate securities and judgment values. A member accepts or rejects each proposal; the agent never changes a study itself.

## Outcome

Members get argued proposals from the agent of their choice, see where each argument comes from, and keep every decision.

## Invariants

- **INV-1 — Judgments are human:** Automatic jobs and AI clients shall never create, change or confirm a judgment in a study.
- **INV-3 — One editor:** The server shall refuse a study change from anyone who does not hold that study's lock.
- **INV-4 — Nothing erased:** Corrections to portfolio entries and studies shall add a record that names its author and keeps the earlier one.
- **INV-5 — Exact amounts:** The server shall store and calculate prices, quantities, amounts and rates as exact decimals.
- **INV-8 — Neutral wording:** Screens, e-mails and PDFs shall state facts without buy or sell advice, in English and in French.
- **INV-9 — Secrets:** The server shall keep provider keys and the SMTP password out of the database, backups and logs.
- **INV-11 — Private network:** The default installation shall not expose the server to the internet.
- **INV-13 — Same rights for agents:** The MCP server and the API shall apply the same permission checks and offer no way to accept a proposal.

## Requirements

### Keys, rights and the request log

- **E07-REQ-01 — Create a key:** WHEN an administrator creates a key on the "Agent keys" page with a name and a member, the server shall store a new active key tied to that member.
- **E07-REQ-02 — Shown once:** The web application shall show the value of a new key once, with a sentence saying that it will not be shown again.
- **E07-REQ-03 — Stored hashed:** The server shall store only a hash of each key's value.
- **E07-REQ-04 — Key name:** IF a key name is empty, longer than 60 characters or already used by another key, THEN the server shall refuse the key.
- **E07-REQ-05 — Key list:** The "Agent keys" page shall list each key with its name, member, creator, creation date, last use and state, active or revoked.
- **E07-REQ-06 — Revoke:** WHEN an administrator revokes a key, the server shall record the revocation with that administrator and the moment.
- **E07-REQ-07 — Revoked key:** IF a request carries a revoked key, THEN the server shall refuse it with `key_revoked`.
- **E07-REQ-08 — No key:** IF a request to `/api/v1` or `/mcp`, other than its OpenAPI description, carries no key or an unknown key, THEN the server shall refuse it with `not_signed_in`.
- **E07-REQ-09 — Member's level:** The server shall give each request of a key the access level that its member holds at the moment of the request.
- **E07-REQ-10 — Closed member:** IF a key's member is closed or holds a temporary password, THEN the server shall refuse the key's requests.
- **E07-REQ-11 — Read and propose only:** The server shall allow a key only "who am I", reading studies, notes, the method rules and its own proposals, and proposing, whatever its member's level.
- **E07-REQ-12 — Read-only proposes nothing:** IF the member of a key holds the read-only level, THEN the server shall refuse the key's proposals with `not_allowed`.
- **E07-REQ-13 — Web refuses keys:** IF a request to `/app` carries a key and no session, THEN the server shall answer it as not signed in.
- **E07-REQ-14 — Agents refuse sessions:** IF a request to `/api/v1` or `/mcp` carries a session cookie and no key, THEN the server shall refuse it with `not_signed_in`.
- **E07-REQ-15 — Other origin:** IF a request to `/api/v1` or `/mcp` carries an `Origin` header other than the public address, THEN the server shall refuse it with `other_address`.
- **E07-REQ-16 — Pace:** IF a key sends more than 60 requests within one minute, THEN the server shall refuse each further request of that minute with `too_many_requests`.
- **E07-REQ-17 — Request log:** The server shall record each request to `/api/v1` or `/mcp` with the function, the moment, the answer code and the key when it is known.
- **E07-REQ-18 — Log shown:** The "Agent keys" page shall show the last 50 requests of each key.
- **E07-REQ-19 — Nothing secret logged:** The server shall keep key values out of the database, the request log and the server's output, except the hash of E07-REQ-03.
- **E07-REQ-20 — Who am I:** WHEN a key calls "who am I", the server shall answer with the key's name, its member's name and level, and the functions it may call.
- **E07-REQ-21 — Administrators only:** IF a member below the administrator level opens "Agent keys" or calls one of its commands, THEN the server shall refuse it with `not_allowed`.

### Reading through the API

- **E07-REQ-22 — Studies list:** WHEN a key asks for the studies, the server shall answer with each study's company, symbol, state, zone, upside/downside ratio, last validation and current editor.
- **E07-REQ-23 — One study:** WHEN a key asks for one study, the server shall answer with its figures, judgments, verdict, zone, sections 1 to 5 and validation, as the study page shows them.
- **E07-REQ-24 — Confirmed result:** The server shall give a key the confirmed result of a study, and mark new data waiting as waiting (AD-5).
- **E07-REQ-25 — Defaults marked:** The server shall mark a proposed default projection as proposed, never as a judgment (AD-6).
- **E07-REQ-26 — Notes:** WHEN a key asks for a study's notes, the server shall answer with each note's author, date, text and whether it holds an open concern.
- **E07-REQ-27 — Method rules:** WHEN a key asks for the method rules, the server shall answer with the method version and the rules text of that version.
- **E07-REQ-28 — Rules text:** The repository shall hold an English rules text that names the method version and states its zones, forecast-low rules, signals, default projection and validation gates, with Handbook pages.
- **E07-REQ-29 — Rules follow the version:** IF the rules text names another method version than the engine, THEN the build shall fail.
- **E07-REQ-30 — Exact numbers:** The API shall carry every decimal as a string, with its currency where it has one (AD-10).
- **E07-REQ-31 — Codes, not sentences:** The API shall answer each refusal with a code and its parameters, never with a sentence.
- **E07-REQ-32 — Unknown study:** IF a key asks for a study that does not exist, THEN the server shall answer `not_found`.
- **E07-REQ-33 — OpenAPI:** The server shall serve an OpenAPI description of `/api/v1`, generated from the code, at `/api/v1/openapi.json`.
- **E07-REQ-34 — Description matches:** IF a route of `/api/v1` is missing from the description, or the description names a route that does not exist, THEN the build shall fail.
- **E07-REQ-35 — Same commands:** Each `/api/v1` route shall call the same `services` command and permission check as the web application for the same data (AD-1, AD-14).
- **E07-REQ-36 — Read-only reads:** WHEN the key of a read-only member reads, the server shall answer as it answers that member on the web.

### The MCP server

- **E07-REQ-37 — MCP endpoint:** The server shall serve MCP over the streamable HTTP transport at `/mcp`.
- **E07-REQ-38 — Bearer key:** The MCP endpoint shall read the key from the `Authorization: Bearer` header and apply E07-REQ-07 to E07-REQ-19 to every request.
- **E07-REQ-39 — Same functions:** The MCP tools and the `/api/v1` functions shall form one list, each tool calling the same `services` command as its route.
- **E07-REQ-40 — Lists checked:** IF an MCP tool has no `/api/v1` route, or an `/api/v1` function has no MCP tool, THEN the build shall fail.
- **E07-REQ-41 — Tool descriptions:** Each MCP tool shall carry an English description and an input schema.
- **E07-REQ-42 — Refusals:** WHEN a `services` command refuses an MCP call, the server shall return a tool error that carries the refusal code.
- **E07-REQ-43 — Instructions:** The MCP server shall state in its instructions that an agent proposes and members decide, and that a candidate carries no figure.

### Candidate securities and the Proposals page

- **E07-REQ-44 — Propose a candidate:** WHEN a key proposes a candidate with a symbol, a company name, an argument text and source links, the server shall store an open proposal with the key and the moment.
- **E07-REQ-45 — No figure:** A candidate proposal shall hold no field other than the symbol, the company name, the argument text and the source links.
- **E07-REQ-46 — Checked input:** IF the symbol is not in the provider's symbol format, the name is empty or above 200 characters, or the text is empty or above 4,000 characters, THEN the server shall refuse the proposal.
- **E07-REQ-47 — Checked links:** IF a candidate carries more than 10 links, or a link that is not an `http` or `https` address, THEN the server shall refuse the proposal.
- **E07-REQ-48 — No provider request:** The server shall send no EODHD request for a candidate proposal or for its acceptance.
- **E07-REQ-49 — Open limit:** IF a key already holds 50 open proposals, THEN the server shall refuse its next proposal with `too_many_open_proposals`.
- **E07-REQ-50 — Same candidate:** IF the same key holds an open candidate for the same symbol, THEN the server shall refuse the proposal with `already_proposed`.
- **E07-REQ-51 — Proposals page:** The "Proposals" page shall list every proposal to every member, open ones first, newest first.
- **E07-REQ-52 — Agent's text:** The web application shall show a proposal's company name, argument text and links under the label "Agent's text", with the key's name and the date.
- **E07-REQ-53 — Plain text:** The web application shall show the agent's text as plain text, never as markup.
- **E07-REQ-54 — Links:** The web application shall open a source link in a new tab without passing the page's address.
- **E07-REQ-55 — Neutral words:** The application's own words on the "Proposals" page shall state facts without buy or sell advice, in English and in French.
- **E07-REQ-56 — Accept a candidate:** WHEN a studies member accepts a candidate, the server shall add its symbol to the watchlist with that member's name and the moment.
- **E07-REQ-57 — Symbol alone:** IF an accepted symbol names no stored security, THEN the server shall store the security by its symbol alone, without the agent's company name.
- **E07-REQ-58 — Next update:** WHEN a run reaches a followed security that no fetch described, the server shall first request its description and statements, as "Fetch the company" does, under every rule of the runs.
- **E07-REQ-59 — No study:** Accepting a candidate shall create no study.
- **E07-REQ-60 — Reject:** WHEN a studies member rejects a proposal, the server shall record the rejection with that member and the moment.
- **E07-REQ-61 — Decision shown:** The "Proposals" page shall show each decided proposal with its decision, its author and the date.
- **E07-REQ-62 — Decided once:** IF a proposal is already decided, THEN the server shall refuse another decision with `already_decided`, naming its author.
- **E07-REQ-63 — Levels:** IF a read-only member accepts or rejects a proposal, THEN the server shall refuse it with `not_allowed`.
- **E07-REQ-64 — Agent reads outcomes:** WHEN a key asks for its proposals, the server shall answer with each one's state, the author of its decision and the date.
- **E07-REQ-85 — Unknown symbol reported:** IF EODHD does not know an accepted symbol, THEN the run shall record it with the cause "unknown ticker" (E04-REQ-41, E04-REQ-47).

### Judgment proposals

- **E07-REQ-65 — Propose a judgment:** WHEN a key proposes a value for a judgment of a study with an argument text and source links, the server shall store an open proposal with the study version it read.
- **E07-REQ-66 — Numeric judgments only:** IF the proposed field is not one of the study's eight numeric judgments, THEN the server shall refuse the proposal with `invalid_request`.
- **E07-REQ-67 — Value checked:** IF the proposed value is not a decimal that the study page accepts for that judgment, THEN the server shall refuse the proposal.
- **E07-REQ-68 — Study untouched:** Storing a judgment proposal shall change no study revision, lock, judgment or validation (INV-1).
- **E07-REQ-69 — Shown with its study:** The "Proposals" page shall show a judgment proposal with its study, its judgment, the value in use and the proposed value.
- **E07-REQ-70 — Shown in the study:** WHILE a study has open judgment proposals, the study page shall list them beside the agent's text, the value in use and the proposed value.
- **E07-REQ-71 — Lock needed:** IF a member who does not hold the study's lock accepts a judgment proposal, THEN the server shall refuse it and change nothing (INV-3).
- **E07-REQ-72 — Accept copies:** WHEN the lock holder accepts a judgment proposal, the server shall save the proposed value as that member's entry, in a new study revision.
- **E07-REQ-73 — History:** The study history shall show an accepted value as the member's change, "proposed by agent <key name>".
- **E07-REQ-74 — Same rules as typing:** An accepted value shall follow every rule of a typed judgment, the validation and its blockers included.
- **E07-REQ-75 — Reject without lock:** WHEN a studies member rejects a judgment proposal, the server shall record the rejection without needing the study's lock.
- **E07-REQ-76 — No accepting function:** The agent surface shall hold no function that accepts a proposal, enters a value, takes a lock, validates, records a trade or reaches an administrator command (INV-13).

### Manuals, connection guide and the owner's trial

- **E07-REQ-77 — Keys chapter:** The administrator manual shall explain creating and revoking a key, the request log and the member rights that a key carries.
- **E07-REQ-78 — Key in clear:** The administrator manual shall state that a key travels in clear over plain HTTP, which is acceptable only on a private network.
- **E07-REQ-79 — Never on the internet:** The administrator manual shall state that the default installation, `/api/v1` and `/mcp` included, is not exposed to the internet (INV-11).
- **E07-REQ-80 — API chapter:** The administrator manual shall hold an API chapter: the key header, the functions, the refusal codes, the pace limit and the OpenAPI address.
- **E07-REQ-81 — Connection guide:** The administrator manual shall give the steps to connect Claude Code over HTTP with a bearer key, and Claude Desktop through a local bridge, marking what is unverified.
- **E07-REQ-82 — Script example:** The administrator manual shall give a `curl` example that reads the studies and proposes a candidate.
- **E07-REQ-83 — Proposals in the user manual:** The user manual shall explain the "Proposals" page, the label "Agent's text", accepting, rejecting, and the edit hand that accepting a judgment needs.
- **E07-REQ-84 — Owner's trial:** WHEN the owner follows the connection guide with one agent through MCP and one script through the API, the server shall record a proposal from each.

## Story Coverage Matrix

| Story | Slice | Requirements | Invariants |
| --- | --- | --- | --- |
| **S1** | An administrator gives an agent its own key, and revokes it | E07-REQ-01 to 21 | INV-9, INV-11, INV-13 |
| **S2** | An agent reads the studies and the method rules through the API | E07-REQ-22 to 36 | INV-1, INV-5, INV-13 |
| **S3** | An agent connects through MCP and reads the same functions | E07-REQ-37 to 43 | INV-11, INV-13 |
| **S4** | An agent proposes candidates, and members accept or reject them on the Proposals page | E07-REQ-44 to 64, 85 | INV-1, INV-4, INV-8, INV-13 |
| **S5** | An agent proposes a judgment value, and the editor accepts it under the lock | E07-REQ-65 to 76 | INV-1, INV-3, INV-4, INV-8, INV-13 |
| **S6** | The manuals explain keys, the API and how to connect an agent | E07-REQ-77 to 84 | INV-8, INV-11 |

## Done when

- On the owner's installation, one agent through MCP and one script through the API each submit a proposal that a member accepts or rejects.
- A revoked key is refused at its next request, and every request of a key is in its log.
- The key of a read-only member reads the studies and cannot propose.
- No key can accept a proposal, enter or change a judgment, take a lock, validate, record a trade or reach an administrator command; a test over the whole agent function list proves it.
- An accepted judgment value is saved under the lock as the member's entry, and the history says "proposed by agent <key name>".
- An accepted candidate is on the watchlist, the next update brings its prices or reports its symbol as unknown, and no EODHD request is sent for a proposal or its acceptance.
- The OpenAPI description matches the routes, the MCP tools match them too, and the administrator manual says that a key travels in clear over plain HTTP.

## Boundaries

- Non-goal: cloud connectors that need a server reachable from the internet (Claude Desktop's custom connectors among them).
- Non-goal: automatic trades or automatic acceptance.
- Non-goal: a language model inside steadyinvest; no EODHD request on an agent's behalf.
- Not in 1.0: portfolio access by key (INV-14, levels none, weights, full); owner: this epic again, after epic-shared-portfolio.
- Not in 1.0: proposals of a rationale, a forecast-low option, excluded years or facts; comments on the portfolio.
- Touch point: epic-shared-studies — the studies, the lock (AD-8), the entries, the history, the notes and the watchlist (E03-REQ-11).
- Touch point: epic-automatic-data — the runs that update an accepted symbol and report an unknown ticker (E04-REQ-41, E04-REQ-47).
- Touch point: epic-club-installation — access levels (E02-REQ-16), the "Administration" disclosure, the manuals and the release chain.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section 2026-12-21
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AI and probabilistic boundaries; AD-1, AD-6, AD-8, AD-14, AD-15, AD-16, AD-20)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 3, 4 and 7
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-architect.md, section 7
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-ux.md, section 6
- mcp — https://code.claude.com/docs/en/mcp (Claude Code, HTTP servers and headers)
- mcp — https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp (Claude Desktop custom connectors)

## Notes

- Decision: 2026-12-21, owner (owner-decisions.md, 2026-12-21): the MCP server and the API enter 1.0, built after epic 4 and before epics 5 and 6. Portfolio access by key waits for epic 5; INV-14 leaves this epic's invariants until then. The earlier assumption on the screen that enables portfolio access goes with it.
- Decision: 2026-12-21, owner: a candidate carries a symbol, the company name, the agent's text and source links, never a figure; steadyinvest sends no EODHD request on the agent's behalf. Accepting a candidate adds it to the watchlist; creating a study stays a member's act.
- Decision: 2026-12-21, owner: accepting a judgment value needs the study's lock and is the member's own entry, shown as "proposed by agent X". Proposals are shared on one page and each decision names its author.
- Decision: 2026-12-21, owner: keys are created by an administrator, one per agent, tied to a member with that member's rights and no more; stored hashed, shown once, revocable, every request logged. Plain HTTP on the private network; the administrator manual says that the key travels in clear.
- Decision: 2026-12-21, lead (Sofia, without a human, on the owner's mandate): six thin stories in build order, each mergeable with main releasable: keys first (every later story needs the caller and the log), then the API reads, then MCP over the same functions (the transport risk isolated in one story), then candidates, then judgments (the INV-1 path last, on a proven surface), then the manuals and the owner's trial. The skill's default of one to three chunky stories was declined at the lead's request for thin stories.
- Decision: 2026-12-21, lead: a key's rights are its member's level, capped to reading and proposing (E07-REQ-11); a key tied to an administrator administers nothing. This reads "that member's rights and no more" together with "no key can reach admin routes".
- Decision: 2026-12-21, lead, owner to confirm: accepting or rejecting needs the studies level, because accepting a candidate follows a security (E03-REQ-11); read-only members see "Proposals" without buttons. The owner said "any member".
- Source conflict: owner decision 3 says that the next update fetches an accepted candidate's data and reports an unknown symbol; the runs of epic 4 take only securities with a quote currency, which only a fetch or a study gives (`securities_to_update` in the store), and `follow` refuses a security never stored. Found by the independent check of the slicing, 2026-12-21.
- Decision: 2026-12-21, lead, owner to confirm, resolving the conflict by the owner's words: an accepted symbol never fetched is stored by its symbol alone and followed; a run first describes a followed security that no fetch described, with the request of "Fetch the company" (12 calls, in the budget and the paced line), then reads its split feed and prices; an unknown symbol gets the run cause "unknown ticker", then "not found" after seven runs (E07-REQ-58, E07-REQ-85). The job's role gains insertion into the profile table (AD-7, amended in story 4). Declined: a fetch at acceptance (a request at the agent's proposal) and a watchlist line asking a member to fetch (not "the next update").
- Decision: 2026-12-21, lead, owner to confirm: an agent proposes only the eight numeric judgments; acceptance happens in the study under "Edit"; rejection needs no lock.
- Decision: 2026-12-21, lead: limits of the architecture adopted as they stand: 60 requests a minute and 50 open proposals for each key. Every request to `/api/v1` and `/mcp` is logged, with the key when it is known; the OpenAPI description alone needs no key (E07-REQ-08).
- Decision: 2026-12-21, lead: E07-REQ-85 was added after the independent check; numbers are never reused, so it follows E07-REQ-84 and belongs to story 4.
- Decision: 2026-12-21, lead: the method rules that an agent reads are the method version and an English rules text kept in the repository, checked against the engine's version at every build.
- Decision: 2026-12-21, lead: MCP crate `rmcp` 3.16.0 (crates.io on 2026-12-21, read with `cargo search` and `cargo info`), features `server`, `macros`, `transport-streamable-http-server`; its streamable HTTP service is a tower service nested in the axum router beside `/api/v1`. API description: `utoipa` (architecture, Stack). Unverified until story 3 builds it: compatibility with the workspace's axum and `http` versions.
- Decision: 2026-12-21, lead, client connection: Claude Code adds an HTTP server with `--transport http` and `--header "Authorization: Bearer ..."`, and expands `${VAR}` in a remote server's headers (documented). Whether it accepts a plain `http://` LAN address is not documented: unverified until the owner's trial. Claude Desktop's custom connectors are reached from Anthropic's cloud on port 443 and cannot reach a private network (documented); the route proposed is the local stdio bridge `mcp-remote` with `--header` and `--allow-http`, unverified.
- Decision: 2026-12-21, lead: no UX pass with Sally and no epic architecture with Winston before slicing: the screens follow the built patterns and the architecture spine covers the agent surface (AD-14, AD-15); the owner reviews the screens in story 6. Recorded as a risk.
- Source conflict: the architecture spine said that agent-triggered EODHD calls count in the daily cap; the owner's decision of 2026-12-21 says that steadyinvest sends none. Resolution: the owner wins; the spine is annotated.
- Risk (high): a key in clear on plain HTTP can be read on the network; accepted by the owner for a private network only, and stated in the manual.
- Risk (high): agent text is untrusted; shown as plain text only (E07-REQ-53), links opened without the page address.
- Risk (high): an agent function that writes beyond the proposals would break INV-1; E07-REQ-11, E07-REQ-40 and E07-REQ-76 test the whole function list.
- Risk (medium): rmcp's server API changes between versions; story 3 pins the version and its test suite drives the protocol with a client.
- Risk (medium): the Proposals and Agent keys screens have no design document; a builder may guess states.
