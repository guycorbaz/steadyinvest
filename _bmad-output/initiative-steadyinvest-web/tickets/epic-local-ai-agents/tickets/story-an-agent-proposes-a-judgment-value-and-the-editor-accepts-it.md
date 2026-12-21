---
id: 5
type: story
title: "An agent proposes a judgment value, and the editor accepts it under the lock"
parent: epic-local-ai-agents
covers: [E07-REQ-65, E07-REQ-66, E07-REQ-67, E07-REQ-68, E07-REQ-69, E07-REQ-70, E07-REQ-71, E07-REQ-72, E07-REQ-73, E07-REQ-74, E07-REQ-75, E07-REQ-76]
invariants: [INV-1, INV-3, INV-4, INV-8, INV-13]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [4]
refined: true
hitl: false
risk: high
---

# An agent proposes a judgment value, and the editor accepts it under the lock

## Description

An agent proposes a value for one of a study's numeric judgments, with its argument and sources; the study is untouched. The member who holds the study's edit hand accepts it as their own entry, shown in the history as "proposed by agent X", or any studies member rejects it.

## Requirements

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

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-3` (One editor), `INV-4` (Nothing erased), `INV-8` (Neutral wording), `INV-13` (Same rights for agents)
- Must not change: the existing commands under `/app` keep their behaviour; the lock, the runs and their budget stay as epics 3 and 4 built them.
- Not here: portfolio access by key (INV-14), after epic-shared-portfolio.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E07-REQ-65, 68 | Key proposes 12 for the estimated high P/E | Open proposal with the study version; study revisions, lock and validation unchanged | Automated test |
| E07-REQ-65, 12 | Key of a read-only member proposes a judgment | Refused `not_allowed`; nothing stored | Negative test |
| E07-REQ-66, 67 | Field `current_price`; field `rationale`; value `abc`; a negative P/E | Refused, nothing stored | Negative test |
| E07-REQ-69, 70 | Open proposal on "Proposals" and in the study | Study, judgment, value in use, proposed value, "Agent's text" | Browser test |
| E07-REQ-71 | Member without the lock accepts; lock held by another member | Refused with the lock refusal; nothing changes | Negative test |
| E07-REQ-72, 73 | Lock holder accepts | New revision by the member with value 12; history line "proposed by agent Claude laptop" | Automated test; browser test |
| E07-REQ-72 | Study changed since the proposal | Value in use and proposed value shown; acceptance saves on the current version | Automated test |
| E07-REQ-74 | Accept on a validated study | Same effect as typing the value: the validation rules apply unchanged | Automated test |
| E07-REQ-75 | Studies member rejects without the lock | Rejection recorded; study unchanged | Automated test |
| E07-REQ-76 | Every function of `/api/v1` and `/mcp`, keys of each level | None accepts, enters, locks, validates, records a trade or administers | Negative test over the whole list |
| Flows | Accept and reject, English and French | Both work; phone shows the proposal for reading only | Browser test |

Verify: The owner's agent proposes 12 for the estimated high P/E of a study; the owner takes "Edit", accepts it, sees 12 in the study and "Proposed by agent Claude laptop" in the history; a second proposal is rejected from "Proposals".

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-local-ai-agents/epic-local-ai-agents.md, section Requirements
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section 2026-12-21
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-5, AD-6, AD-8, AD-9, AD-14, AD-15)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 4 (Facts and judgments, Proposed projection, History)
- code — {project-root}/crates/services/src/entry.rs (`Entry::Judgment`, `enter`)
- code — {project-root}/crates/services/src/studies.rs (history)

## Notes

- Decision: 2026-12-21, lead on the owner's behalf (owner to confirm): an agent proposes only the eight numeric judgments that "Copy this value" covers; the rationale, the forecast-low option, excluded years and facts are not proposed in 1.0.
- Decision: 2026-12-21, lead: acceptance happens in the study, under "Edit"; "Proposals" links to the study and offers "Reject", which needs no lock because it changes no study. A proposal stays acceptable after the study changed; the screens show the value in use beside it.
- Open question (builder): whether an accepted value must clear the legacy `ai_placed` mark of `Judgment`; an accepted value is the member's entry and carries no AI mark.
- Check beyond the criteria (high risk): a property test over random proposals proves that no study revision is ever written without a member's accepting command under the lock.
