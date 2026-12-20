---
id: 6
type: story
title: "New results wait beside the confirmed study"
parent: epic-automatic-data
covers: [E04-REQ-61, E04-REQ-62, E04-REQ-63, E04-REQ-64, E04-REQ-65, E04-REQ-66, E04-REQ-67, E04-REQ-68, E04-REQ-69, E04-REQ-70, E04-REQ-71]
invariants: [INV-1, INV-2, INV-4, INV-5, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [5]
refined: true
hitl: false
risk: high
---

# New results wait beside the confirmed study

## Description

Statements arrive once a week, or every run if the administrator says so; a new year or a restated figure waits beside the confirmed study, which keeps its verdict. The study, the list and the watchlist show that new data waits.

## Requirements

- **E04-REQ-61 — Statements:** During a run, the server shall fetch the statements of each security whose last statements fetch is 7 days old or more.
- **E04-REQ-62 — Daily statements:** WHEN an administrator chooses daily statements on the "Data provider" page, the server shall fetch the statements in every run.
- **E04-REQ-63 — New period:** The server shall detect new results by a period not stored before, never by the provider's filing date.
- **E04-REQ-64 — Interim periods:** The server shall store each interim period with its measured length, and mark "to check" a period that contradicts its year.
- **E04-REQ-65 — Pending facts:** The server shall keep a new or restated yearly fact out of a study's accepted facts until a member applies it.
- **E04-REQ-66 — Computed state:** The server shall compute "New data waiting" from the pending facts, and never write it on the study.
- **E04-REQ-67 — Band:** WHILE a study has pending facts, the study page shall show "<year> results are available. Your judgments are unchanged." with "Review".
- **E04-REQ-68 — List mark:** The studies list and the watchlist shall mark each study that has pending facts.
- **E04-REQ-69 — Latest-data result:** The server shall calculate, from the same judgments, a result with the latest data beside the confirmed result.
- **E04-REQ-70 — Confirmed verdict:** The server shall take the zones, the verdict and the validation from the confirmed result only.
- **E04-REQ-71 — Drafts too:** The server shall keep new facts pending for a draft study as for a validated one.

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-2` (Accepted facts), `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-8` (Neutral wording)
- Not here: applying or declining the new values; story 7.
- Not here: showing the latest-data result; the screens do not show it in 1.0, and epic-warnings-and-reviews may use it.
- Not here: "review due" after new interim results and Home; owner: epic-warnings-and-reviews.
- Must not change: price and trailing EPS follow without waiting (E03-REQ-26).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E04-REQ-61 | Last statements fetch 6 and 7 days ago | Only the 7-day one fetched | Automated test, set clock |
| E04-REQ-62 | Daily statements chosen | Statements fetched in each run | Automated test |
| E04-REQ-63 | Answer with a new 2026 year whose filing date equals its period end; another with an old period and a new filing date | Only 2026 counts as new | Automated test on recorded answers |
| E04-REQ-64 | LVMH-like half-years listed as quarters | Measured length stored; contradicting periods "to check" | Automated test |
| E04-REQ-65, E04-REQ-70 | Validated study; run brings 2026 and a restated 2024 | Study revision and accepted facts unchanged; zones and verdict unchanged | Automated test |
| E04-REQ-66 | Same | State read as "New data waiting"; no study row or revision written | Automated test |
| E04-REQ-67, E04-REQ-68 | Same | Band "2026 results are available. Your judgments are unchanged." with "Review"; mark in list and watchlist | Browser test, both languages |
| E04-REQ-69 | Same | `services` gives both results; the confirmed one equals the verdict shown | Automated test |
| E04-REQ-71 | Draft study | New year pending as well | Automated test |
| INV-1 | Digest of judgments before and after the run | Identical | Automated test |

Verify: After a run brings 2026 results for a validated study, the owner sees the band and the mark in the list, and the verdict unchanged.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-automatic-data/epic-automatic-data.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-4, AD-5, AD-12)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 4 (States of a study, Facts and judgments)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/eodhd-test.md (traps 1 to 5)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-architect.md, section 3 (New fiscal year)
- code — {project-root}/crates/ingestion/src/interim.rs, {project-root}/crates/store/migrations/0005_studies.sql (`study_revision_facts`)

## Notes

- Decision: a draft study keeps new facts pending too; owner-decisions.md wins over r2-architect (epic Notes).
- Decision: 2026-12-18, lead: no "Not confirmed" verdict beside the confirmed one; the screens (section 4) do not show it.
- Assumption: statements weekly by default; an administrator may choose daily (epic Notes).
- Assumption: the band names the newest new year; a restated figure alone says "Revised figures are available. Your judgments are unchanged."
- Assumption: a value absent from a later answer changes nothing.
- Decision: 2026-12-20, lead, owner to confirm: the statements phase leaves out a security whose split awaits a decision, also one no longer listed by the provider, and one whose split feed this run could not read. A split only announced holds nothing before its date (epic Notes).
