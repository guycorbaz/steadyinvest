---
id: 2
type: story
title: "A new split suspends its security until a member decides"
parent: epic-automatic-data
covers: [E04-REQ-22, E04-REQ-23, E04-REQ-24, E04-REQ-25, E04-REQ-26, E04-REQ-27, E04-REQ-28, E04-REQ-29, E04-REQ-30, E04-REQ-31, E04-REQ-32]
invariants: [INV-1, INV-4, INV-6, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [1]
refined: true
hitl: false
risk: high
---

# A new split suspends its security until a member decides

## Description

Each run reads the split feed; a new entry waits for a member, suspends the price alerts of its security and holds its statements. Prices are rebased only with confirmed splits, and a member may reject the entry.

## Requirements

- **E04-REQ-22 — Split feed:** During a run, the server shall fetch the split feed of each security.
- **E04-REQ-23 — New split:** WHEN the split feed holds a new entry, the server shall record it as awaiting confirmation, with its date, ratio and date first seen.
- **E04-REQ-24 — Earlier splits:** The server shall record as history, not awaiting confirmation, only the splits that the first split feed read for a security lists and that are dated before the first figure held for it.
- **E04-REQ-25 — Every entry:** The server shall ask confirmation for every new entry of the split feed, whatever its ratio.
- **E04-REQ-26 — Confirmed splits only:** The server shall rebase prices only with splits stored as history or confirmed, never with a waiting or rejected split.
- **E04-REQ-27 — Statements held:** WHILE a split of a security awaits confirmation, the statements phase shall skip that security.
- **E04-REQ-28 — Suspended alerts:** WHILE a split of a security awaits confirmation, the server shall mark that security's price alerts as suspended.
- **E04-REQ-29 — Split shown:** WHILE a split awaits confirmation, the watchlist, the study and the "Data provider" page shall show "Split <ratio> of <date> awaiting confirmation. Price alerts suspended."
- **E04-REQ-30 — Verdict hatched:** WHILE a split awaits confirmation, the verdict bar shall hatch the verdict and give the waiting split as its reason.
- **E04-REQ-31 — Validation refused:** IF a split of the security awaits confirmation, THEN the server shall refuse validation of its study with the reason.
- **E04-REQ-32 — Reject:** WHEN a studies member rejects a waiting split, the server shall record the rejection with the member and the date, and end the suspension.

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-4` (Nothing erased), `INV-6` (Unconfirmed split), `INV-8` (Neutral wording)
- First step (retrospective of epic 3, G1 and B5): move the lock/poll state and the save queue out of the study page into their own module, with no change of behaviour. This is the first story of the epic that touches the study page.
- Not here: the alerts themselves; epic-warnings-and-reviews reads the suspension state this story records (INV-6).
- Not here: confirmation and rescaling; story 8.
- Must not change: closes stay as traded; nothing is rescaled while a split waits.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E04-REQ-22, E04-REQ-23 | Stand-in split feed gains a 2:1 entry | Recorded awaiting confirmation with date, ratio and date first seen | Automated test |
| E04-REQ-24 | First fetch of a security with three old splits | Three history entries, none waiting | Automated test |
| E04-REQ-24 | A split between the first typed figure and the first feed; an entry that a later feed adds, dated yesterday or in 1999; a corrected ratio of a history entry | Each waits, verdict hatched | Automated test |
| E04-REQ-24 | Installation with fetched facts and no recorded feed, its facts stored through the server's own mapping | Splits before its first figure are history and the next fetch changes no fact; a later one waits | Automated test |
| E04-REQ-26 | A history or confirmed entry withdrawn, or moved to another date | It waits as no longer listed, stored figures unchanged; the split rebases once, never twice | Automated test |
| E04-REQ-23, E04-REQ-32 | Entry dated in two days | Announced: no hatch, no block, rejection refused; from its day on, waiting | Automated test |
| E04-REQ-22 | Split feed answers 401, 402, 429, 403 three times, 500 or an unreadable body | No price request for that security; the first four stop the run; the cause names the split feed | Automated test counting requests |
| E04-REQ-22 | "Refresh price" with a budget of one call, then a failing split feed | Nothing sent; then no price request, no price stored | Automated test |
| E04-REQ-29, E04-REQ-30 | A run finds a split while a validated study is open | The open page shows it and hatches the verdict without a reload | Browser test |
| E04-REQ-32 | Rejected elsewhere meanwhile; two clicks; Escape while sending | The refusal stays visible; one request; the focus goes to the message | Browser test |
| E04-REQ-25 | Entries 1.036 and 1.005 (ABB, TSMC) | Both wait | Automated test |
| E04-REQ-26 | Member's fetch of yearly highs and lows with one waiting and one rejected split | Neither split rebases the prices; history splits do | Automated test on recorded answers |
| E04-REQ-27 | Run with a split waiting | No statements request for that security; others fetched | Automated test counting requests |
| E04-REQ-28 | Split waiting | `services` answers "price alerts suspended" for the security | Automated test |
| E04-REQ-29, E04-REQ-30 | Same | Text on watchlist, study and page; verdict hatched with the split as reason | Browser test, both languages |
| E04-REQ-31 | Validate while the split waits | Refused with the reason | Negative test |
| E04-REQ-32 | Studies member rejects | Rejection recorded with member and date; suspension ended; nothing rescaled | Automated test |
| Levels | Read-only member rejects | Refused | Negative test |
| Refactor | Lock and editing tests of epic 3 | All pass unchanged after the move | Existing tests |

Verify: With the stand-in giving a 2:1 split, the owner sees "Split 2:1 … awaiting confirmation. Price alerts suspended." on the watchlist, the study and the "Data provider" page, then rejects it.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-automatic-data/epic-automatic-data.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-11, AD-12)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 3 (Watchlist, Data provider) and 4 (States of a study)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/eodhd-test.md (trap 7)
- code — {project-root}/crates/ingestion/src/adapters/eodhd.rs (`/splits`), {project-root}/crates/ingestion/src/adapters/common.rs (`rebase_price`)
- retrospective — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies-retrospective.md (G1, B5)
- code — {project-root}/web/src/routes/studies/[id]/+page.svelte

## Notes

- Decision: 2026-12-18, lead: this story comes right after the manual run, before history gathers prices rebased with an unconfirmed split.
- Decision: the suspension is a state that `services` answers for a security; no alert exists yet.
- Assumption: one split request per security in each run (AD-12 cost line: about 2 calls a security).
- Assumption: the reject action lives on the study and the watchlist; the "Data provider" page lists waiting splits with a link.
- Decision: 2026-12-20, lead, owner to confirm: what is history, withdrawn and announced entries, and no price without its split feed; the four rules are in the epic Notes.
