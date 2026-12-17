---
id: 9
type: story
title: "A member exports the study as a PDF in their language"
parent: epic-shared-studies
covers: [E03-REQ-117, E03-REQ-118, E03-REQ-119, E03-REQ-120, E03-REQ-121, E03-REQ-122]
invariants: [INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [8]
refined: true
hitl: false
risk: medium
---

# A member exports the study as a PDF in their language

## Description

Any member downloads the PDF of a study in their own language and number format. Its texts come from the catalogue, no longer fixed in French.

## Requirements

- **E03-REQ-117 — PDF:** WHEN a signed-in member asks for the PDF of a study, the server shall produce it in that member's language.
- **E03-REQ-118 — PDF text:** The server shall take every PDF text from the shared catalogue in English and in French.
- **E03-REQ-119 — PDF content:** The PDF shall show the header and sections 1 to 5 of the study.
- **E03-REQ-120 — PDF numbers:** The PDF shall show numbers in the member's number format and dates as dd.mm.yyyy.
- **E03-REQ-121 — PDF validation:** The PDF shall name the validator and the date, or show "Provisional" for a draft or changed study.
- **E03-REQ-122 — PDF concerns:** The PDF shall list the open concerns with their authors.

## Invariants & Boundaries

- Binding invariants: `INV-8` (Neutral wording)
- Must not change: the figures of the PDF; only the language and number format of its text change.
- The wording check of E02-REQ-13 covers the new catalogue texts.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-117, E03-REQ-119 | English and French member ask for one study | Each PDF in that language with the header and sections 1 to 5 | Automated test |
| E03-REQ-118 | PDF source searched for French text | No sentence outside the catalogue; the wording check passes | CI |
| E03-REQ-120 | Formats 1'234.56 and 1 234,56 | Numbers in each format; dates dd.mm.yyyy | Automated test |
| E03-REQ-121 | Validated, draft and changed study | Validator and date; "Provisional" for the other two | Automated test |
| E03-REQ-122 | Two open concerns and one withdrawn | Two listed with their authors | Automated test |
| Read-only | A read-only member asks for the PDF | PDF given | Automated test |

Verify: The owner downloads the PDF of a validated study in English and in French; both show every section, the validator and the open concerns.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-16)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 1, 5 and 6
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
