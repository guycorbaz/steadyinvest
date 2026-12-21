---
id: 4
type: story
title: "An agent proposes candidates, and members accept or reject them on the Proposals page"
parent: epic-local-ai-agents
covers: [E07-REQ-44, E07-REQ-45, E07-REQ-46, E07-REQ-47, E07-REQ-48, E07-REQ-49, E07-REQ-50, E07-REQ-51, E07-REQ-52, E07-REQ-53, E07-REQ-54, E07-REQ-55, E07-REQ-56, E07-REQ-57, E07-REQ-58, E07-REQ-59, E07-REQ-60, E07-REQ-61, E07-REQ-62, E07-REQ-63, E07-REQ-64, E07-REQ-85]
invariants: [INV-1, INV-4, INV-8, INV-13]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [3]
refined: true
hitl: false
risk: high
---

# An agent proposes candidates, and members accept or reject them on the Proposals page

## Description

An agent proposes a candidate security with a symbol, the company name, its argument text and source links, never a figure. Every member sees it on a new "Proposals" page, labelled "Agent's text"; a studies member accepts it onto the watchlist or rejects it, and each decision names its author.

## Requirements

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

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-4` (Nothing erased), `INV-8` (Neutral wording), `INV-13` (Same rights for agents)
- Must not change: the existing commands under `/app` keep their behaviour; the runs keep every rule of epic 4 and gain only the description of a followed security that no fetch described (E07-REQ-58).
- Not here: portfolio access by key (INV-14), after epic-shared-portfolio.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E07-REQ-44, 45 | Key proposes `ROG.SW`, name, text, two links; a body with an extra `price` field | Open proposal stored with key and moment; extra field refused `invalid_request` | Automated test; negative test |
| E07-REQ-46, 47 | Symbol `rog sw`; empty name; 4,001 characters; 11 links; `javascript:` link | Refused, nothing stored | Negative test |
| E07-REQ-48 | Proposal and acceptance with the provider stand-in | Stand-in receives no request; call count unchanged | Automated test |
| E07-REQ-49 | 51st open proposal of a key | Refused `too_many_open_proposals` | Negative test |
| E07-REQ-50 | Same key, same symbol, still open | Refused `already_proposed` | Negative test |
| E07-REQ-51 | Read-only member opens "Proposals" | Every proposal listed; no "Accept" nor "Reject" | Browser test |
| E07-REQ-52, 53 | Text with `<script>` and `**bold**` | Shown literally, under "Agent's text", with key name and date | Browser test |
| E07-REQ-54 | Click a source link | New tab, `rel` holds `noopener noreferrer` | Browser test |
| E07-REQ-55 | Page texts, both languages | Catalogue wording test passes; no advice wording | Automated test (catalogue) |
| E07-REQ-56, 57, 59 | Studies member accepts `NEWCO.US`, never fetched | On the watchlist with member and moment; security stored by symbol; no study | Automated test; browser test |
| E07-REQ-58 | Run after accepting `NEWCO.US`, known to the stand-in | Description and statements requested once (12 calls counted), then split feed and prices; the security is described | Automated test, stand-in |
| E07-REQ-85 | Run after accepting a symbol unknown to the stand-in; seven runs | "unknown ticker" in the run log; "not found" after seven runs | Automated test, stand-in |
| E07-REQ-44, 12 | Key of a read-only member proposes a candidate | Refused `not_allowed`; nothing stored | Negative test |
| E07-REQ-60, 61 | Reject a proposal | Rejection recorded; page shows decision, author, date | Automated test; browser test |
| E07-REQ-62 | Two members decide the same proposal | Second refused `already_decided` with the first author | Negative test |
| E07-REQ-63 | Read-only member calls accept and reject | Refused `not_allowed` | Negative test |
| E07-REQ-63 | Any key calls accept or reject on `/api/v1` or `/mcp` | No such function | Negative test |
| E07-REQ-64 | Key lists its proposals after one decision | State, author, date | Automated test |
| Flows | "Proposals" in English and French, phone width | Reads in both languages; cards below 640 px | Browser test |

Verify: The owner's script proposes `ROG.SW` with a text and a link; the owner accepts it on "Proposals", finds it on the watchlist and, after "Update", its prices; a proposal of an unknown symbol, once accepted, is reported as an unknown ticker by the update.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-local-ai-agents/epic-local-ai-agents.md, section Requirements
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section 2026-12-21
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-1, AD-14, AD-15, AD-16; AI and probabilistic boundaries (untrusted text, limits))
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 3 (Navigation, Watchlist) and 5 (Words)
- code — {project-root}/crates/services/src/provider.rs (`follow`, `watch`, `checked_ticker`)
- code — {project-root}/crates/services/src/updates.rs (`securities_of`)

## Notes

- Decision: 2026-12-21, lead on the owner's behalf (owner to confirm): "any member may accept or reject" is read as any member whose level allows the change: accepting a candidate follows a security, which needs the studies level (E03-REQ-11), so read-only members see the page without buttons, as on every screen.
- Source conflict: owner decision 3 (2026-12-21) says that the next update fetches the data of an accepted candidate and reports an unknown symbol; the runs of epic 4 take only securities with a quote currency, which only a fetch or a study gives (`securities_to_update`), so a symbol stored alone would never be updated.
- Decision: 2026-12-21, lead on the owner's behalf (owner to confirm), resolving the conflict by the owner's own words: a run describes a followed security that no fetch described, with the same request as "Fetch the company" (12 calls, counted in the budget, paced in the line), before its split feed and prices; an unknown symbol gets the run cause "unknown ticker" and, after seven runs, "not found" (E04-REQ-47). It is a run started by the schedule or a member, never a request on the agent's behalf. The job's role then also inserts into the profile table (AD-7 amended by this story). Declined: a fetch at acceptance (an EODHD request at the agent's proposal, against decision 3), and a watchlist line asking for "Fetch the company" (not "the next update").
- Decision: 2026-12-21, lead: the agent's company name stays in the proposal; the security takes the name of its description.
- Decision: 2026-12-21, lead: a candidate for a symbol already followed or studied is stored and accepted like another; accepting it changes nothing on the watchlist and the page says it is already there.
- Decision: 2026-12-21, lead: no UX pass with Sally before this story; the page follows the patterns of the built lists (rows, cards below 640 px, buttons of story 4.10) and the owner reviews it in story 6.
- Check beyond the criteria (high risk): a fuzz test of the proposal body proves that no numeric field and no markup ever reaches the watchlist or a study.
- From story 1: the gate writes the line of a request after its function has run, and answers 500 when that line fails; harmless for a read, wrong for a proposal, which would then exist while the agent is told that it failed and sends it again. A function that writes must store its proposal and its log line in one transaction, and the gate must then add no second line. Test it by refusing the INSERT on agent_requests: no proposal, 500.
- From story 3 (lead, review of PR #345): add to the MCP instructions (server/src/mcp.rs, instructions()) the sentence of E07-REQ-43 that a candidate carries no figure, with the function that proposes one, and its test.
