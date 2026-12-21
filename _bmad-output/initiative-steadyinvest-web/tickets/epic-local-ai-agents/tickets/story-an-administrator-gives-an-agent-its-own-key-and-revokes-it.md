---
id: 1
type: story
title: "An administrator gives an agent its own key, and revokes it"
parent: epic-local-ai-agents
covers: [E07-REQ-01, E07-REQ-02, E07-REQ-03, E07-REQ-04, E07-REQ-05, E07-REQ-06, E07-REQ-07, E07-REQ-08, E07-REQ-09, E07-REQ-10, E07-REQ-11, E07-REQ-12, E07-REQ-13, E07-REQ-14, E07-REQ-15, E07-REQ-16, E07-REQ-17, E07-REQ-18, E07-REQ-19, E07-REQ-20, E07-REQ-21]
invariants: [INV-9, INV-11, INV-13]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [epic-shared-studies, epic-automatic-data]
refined: true
hitl: false
risk: high
---

# An administrator gives an agent its own key, and revokes it

## Description

An administrator creates a key for an agent on a new "Agent keys" page, tied to a member and shown once; the agent proves it with "who am I" on `/api/v1`. A revoked key fails at its next request, a key never does more than read and propose, and every request is logged.

## Requirements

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

## Invariants & Boundaries

- Binding invariants: `INV-9` (Secrets), `INV-11` (Private network), `INV-13` (Same rights for agents)
- Must not change: the existing commands under `/app` keep their behaviour; the lock, the runs and their budget stay as epics 3 and 4 built them.
- Not here: portfolio access by key (INV-14), after epic-shared-portfolio.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E07-REQ-01, 02, 03 | Administrator creates key "Claude laptop" for a studies member | Value shown once; the database holds a hash, not the value; reload shows no value | Automated test; browser test |
| E07-REQ-04 | Empty name; 61 characters; a name already used | Refused, no key stored | Negative test |
| E07-REQ-05 | Two keys, one revoked, one used | List shows name, member, creator, dates, last use, state | Browser test |
| E07-REQ-06, 07 | Revoke a key, then call "who am I" with it | Revocation recorded with its author; the call refused `key_revoked`, at the very next request | Automated test; negative test |
| E07-REQ-08 | No `Authorization` header; a wrong key | Refused `not_signed_in` | Negative test |
| E07-REQ-09, 10 | Member moved from studies to read-only; member closed; temporary password | Next request has the new level; closed or temporary: refused | Automated test |
| E07-REQ-11 | Key of an administrator calls each administrator command through `/api/v1` | No such route; every administrator command unreachable by a key | Negative test |
| E07-REQ-12 | Permission test: a read-only member's key against the proposing permissions; no route yet | Not allowed (end to end in stories 4 and 5) | Automated test at the permission level |
| E07-REQ-13, 14 | Key sent to `/app/studies`; session cookie sent to `/api/v1` | Not signed in on both | Negative test |
| E07-REQ-15 | Request with `Origin: http://evil.example` | Refused | Negative test |
| E07-REQ-16 | 61 requests in one minute, set clock | 61st refused `too_many_requests`; next minute served | Automated test, set clock |
| E07-REQ-17, 18 | Three requests, one refused; one request with an unknown key | Four log lines with function, moment, code, the known key on three; page shows them | Automated test; browser test |
| E07-REQ-19 | Grep of logs, database dump and request log after a key's use | No key value anywhere | Automated test |
| E07-REQ-20 | "who am I" with a studies member's key | Key name, member, level, functions listed | Automated test |
| E07-REQ-21 | Studies member opens "Agent keys" and its commands | Refused `not_allowed`; no link in the bar | Negative test; browser test |
| Flows | "Agent keys" in English and French, phone width | Page reads and works in both languages | Browser test |

Verify: The owner creates a key for a studies member, calls "who am I" with curl and gets the key's name and functions, revokes it, and the same call is refused; both requests appear in the key's log.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-local-ai-agents/epic-local-ai-agents.md, section Requirements
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section 2026-12-21
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-1, AD-14, AD-15, AD-17, AD-20; AI and probabilistic boundaries)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 3 (Navigation and screens of 1.0)
- code — {project-root}/crates/services/src/access.rs (`Caller`, `Permission`)
- code — {project-root}/crates/server/src/routes.rs (`app`, `caller`, `same_site`)

## Notes

- Check beyond the criteria (high risk): a test lists every `Permission` and proves that a key, whatever its member's level, is allowed only the reading and proposing ones.
- Assumption: a key's value is a long random string; a fast hash such as SHA-256 suffices for it, unlike a password. The builder chooses the format.
- Assumption: the request log keeps every line, as history; no purge in 1.0.
