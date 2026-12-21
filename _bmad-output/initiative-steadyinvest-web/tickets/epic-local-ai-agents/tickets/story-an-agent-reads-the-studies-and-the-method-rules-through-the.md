---
id: 2
type: story
title: "An agent reads the studies and the method rules through the API"
parent: epic-local-ai-agents
covers: [E07-REQ-22, E07-REQ-23, E07-REQ-24, E07-REQ-25, E07-REQ-26, E07-REQ-27, E07-REQ-28, E07-REQ-29, E07-REQ-30, E07-REQ-31, E07-REQ-32, E07-REQ-33, E07-REQ-34, E07-REQ-35, E07-REQ-36]
invariants: [INV-1, INV-5, INV-13]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [1]
refined: true
hitl: false
risk: medium
---

# An agent reads the studies and the method rules through the API

## Description

With its key, an agent or a script reads the list of studies, one study in full, its notes and the method rules on `/api/v1`, through the same `services` commands and checks as the web application. An OpenAPI description generated from the code documents the routes.

## Requirements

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

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-5` (Exact amounts), `INV-13` (Same rights for agents)
- Must not change: the existing commands under `/app` keep their behaviour; the lock, the runs and their budget stay as epics 3 and 4 built them.
- Not here: portfolio access by key (INV-14), after epic-shared-portfolio.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E07-REQ-22 | Three studies, one being edited | Each with company, symbol, state, zone, ratio, last validation, editor | Automated test |
| E07-REQ-23, 24 | A validated study with new data waiting | Same figures, judgments, zone and validation as `/app/studies/{id}`; waiting data marked waiting, verdict on the confirmed result | Automated test comparing both answers |
| E07-REQ-25 | A study with a proposed default projection | The value comes marked proposed, not as a judgment | Automated test |
| E07-REQ-26 | Study with a note and an open concern | Author, date, text, concern flag | Automated test |
| E07-REQ-27, 28, 29 | Method rules; rules text with an older version; rules text without its zones section | Version `ssg-1.5.0` and the text; build fails on a mismatch; a test finds each required topic and its Handbook page | Automated test |
| E07-REQ-30 | Any decimal in the answers | A string, with currency code | Automated test |
| E07-REQ-31, 32 | Unknown study id; malformed id | `{ "code": "not_found" }`; `invalid_request`; no sentence | Negative test |
| E07-REQ-33, 34 | `/api/v1/openapi.json`; a route added without description | Valid OpenAPI listing every route; build fails | Automated test |
| E07-REQ-35 | A command refused to a member | Refused alike to that member's key | Automated test |
| E07-REQ-36 | Key of a read-only member reads a study | Same answer as the web gives that member | Automated test |

Verify: The owner reads the studies list and one study with curl and finds the zone, the judgments and the validation that the study page shows, then opens `/api/v1/openapi.json`.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-local-ai-agents/epic-local-ai-agents.md, section Requirements
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section 2026-12-21
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-1, AD-5, AD-6, AD-10, AD-14, AD-15; Consistency conventions)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 4 (The study page)
- code — {project-root}/crates/services/src/studies.rs (`study`, `studies`)
- code — {project-root}/crates/services/src/notes.rs
- code — {project-root}/crates/core/src/method_version.rs (`METHOD_VERSION`)

## Notes

- Assumption: `/api/v1/openapi.json` is served without a key: it describes routes and holds no data.
- Decision: 2026-12-21, lead: the rules text is a file of the repository read by the server, not a catalogue entry: it is English only, as are agent texts (AD-16). Its content comes from owner-decisions.md (Method) and the Handbook pages cited there.
- From story 1: a function is a variant of services::AgentFunction and an address in server::agents::route, which also names it in the request log. A bare read command is open to a key only once Permission::open_to_agents says so. The gate asks a key for every address under /api/v1, the OpenAPI file included.
