---
id: 8
type: story
title: "Validations are read again under the current method"
parent: epic-method-rules
covers: [E01-REQ-36, E01-REQ-37, E01-REQ-38, E01-REQ-39, E01-REQ-40, E01-REQ-41, E01-REQ-42, E01-REQ-43, E01-REQ-44, E01-REQ-45]
invariants: [INV-1, INV-4, INV-5]
sources: ["owner decision 2026-12-23, Q-C (« on migre les études afin que toutes soient cohérentes »)", "lead design 2026-12-23, accepted by the owner"]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, docs/method/ssg-method-spec-v1.md]
after: [7]
refined: true
hitl: true
risk: high
---

# Validations are read again under the current method

## Description

Stories 5 to 7 changed the method three times (`ssg-1.6.0` to `ssg-1.8.0`). A validation keeps the
verdict of its day (INV-4), so the club's studies follow three methods at once: a validation made
before `ssg-1.7.0` is read from the trend line, the rule it was made under, and says so (Q-C's
earlier default). The owner decided on 2026-12-23 (Q-C): « on migre les études afin que toutes
soient cohérentes ». Every validated study is brought to the current method.

The lead's design, which the owner accepted: once, at the start of the server, the latest
validation of each study that was made under an earlier method is read again under the current
one, with its own judgments, the facts it pinned and the price and trailing EPS of its moment. The
verdict it gives is added beside the validation, signed by the application; the validation stays
as it was and in the history. When the forecast range moves, the page states by how much and the
study is « à revoir » until a member confirms; when it does not, the history says « fourchette inchangée ».

## Requirements

- **E01-REQ-36 — Read again under the current method:** WHEN the server starts, it shall read again under the current method the latest validation of each study made under an earlier method version (archived studies included), and add the verdict it gives as a record of its own, beside the validation, with the method version and the moment. A study whose latest validation was made under the current method needs nothing.
- **E01-REQ-37 — The figures of the validation:** The reading shall use the validation's judgments, the fact revisions it pinned, the facts known at its moment, and the price and trailing EPS of its moment, through the current engine (`figures`/`freeze`, E01-REQ-34). The EPS projection starts from the start the validation recorded (from `ssg-1.7.0`: the member's choice or the default of its moment, so that new data never moves a validated range, E01-REQ-27); a validation that recorded none (before `ssg-1.7.0`) starts from the current default, the trailing twelve months of its moment, with their fallbacks (E01-REQ-24). Its verdict is kept as a validation keeps one: a Full verdict, figures rounded to 6 decimals, on the shares of the validation: the price and the trailing EPS go through the splits known at its moment only (entries first seen, and decisions taken, by then), and a split confirmed since moves the reading as it moves the validation, once (E04-REQ-98).
- **E01-REQ-38 — History:** The history of the study shall show the reading as an entry of the application, « Validation relue selon la méthode 1.8.0 : fourchette inchangée » or « … : fourchette déplacée, à revoir », beside the validation's own entry, which stays. Nothing is rewritten: records are added only (INV-4).
- **E01-REQ-39 — The verdict in force:** The study page, the list of studies, the reading at today's price, the agents' answers and the PDF shall read the verdict of the reading as the verdict in force of the validation; the verdict kept at the validation stays readable beside it (page: the range kept; agents: `reread.verdict_validated`).
- **E01-REQ-40 — À revoir:** WHEN the forecast range (forecast high and low, zone bounds) of the reading differs from the one kept, the study page and the PDF shall name each of the four bounds, kept and in force, and by how much it moved, and the study shall be « à revoir » (page, list, agents' answers, PDF) until a member confirms it; a moved range whose figures are missing says « fourchette déplacée », never « inchangée ». WHEN it does not differ, the page and the history say « fourchette inchangée », and nothing is to review. WHEN another part of the verdict changes (the quality-value candidate, the zone of the price, one of the four criteria, the 5-year potential), one more sentence names it: « Autres critères changés : … ».
- **E01-REQ-41 — Confirmation:** A member with the studies level shall confirm the new range (« Confirmer la nouvelle fourchette »): a record with their name and moment, shown in the history; the study is no longer à revoir. A key, a reader, or a confirmation where none waits is refused. The review of new data (E04-REQ-72 to 83) does not fit: it opens on applied or declined data and closes judgment by judgment under the lock, and a range read again changes no judgment.
- **E01-REQ-42 — Once, automatically:** The reading shall run at the start, after the database migrations and the backup before an update (WHEN validations wait and this start wrote no such backup, one of that kind is written first; without it nothing is read), before the server answers a request and before any update of the securities; it is idempotent (one reading per validation and method version, kept by a unique key): a second start, or two at once, read nothing twice. A validation that the current method cannot read in full (no full verdict, or figures that do not read) is recorded once as an attempt, with its reason, and shown in the history as « Validation non relue selon la méthode 1.8.0 : <raison> »; its kept verdict stays in force, and no later start tries it again nor writes a backup for it. A failure of the database records nothing: the next start tries again. One failure stops neither the others nor the start. A request to stop ends the reading; what is read stays.
- **E01-REQ-43 — Validation untouched:** The stored validation (its revision, its verdict, its pins) shall not change; an earlier revision read for history shows the reading only from its moment.
- **E01-REQ-44 — Who:** No member command, no key and no job can ask for the reading: only the start of the server does it. The role of the job neither reads nor writes its records; the application adds them and changes none. Deleting a whole study removes them with it.
- **E01-REQ-45 — Texts:** Neutral wording in both languages; the help of the list's zone, the user manual (what the member sees) and the administrator manual (what happens at the update, the log line) shall say it; the rules text for agents names `reread` and `validation_to_review`.

## Invariants & Boundaries

- Binding invariants: `INV-1` (no judgment changes; the confirmation is no judgment), `INV-4` (a validation is never changed; the reading is a record beside it), `INV-5` (exact decimals).
- Must not change: the validation's revision and verdict; the state of the study (validated or changed: compared with the validation's judgments and pins, as before); the method of the draft.
- Not here: migrating validations other than the latest of each study (they are history); a new glossary term (the bar's sentence says it in full).

## Worked examples

**g02** (`g02-split-grossup-pipeline`, trailing EPS 1.74 to 31.12.2026; a trailing EPS of 2.00 arrives after the validation):

| Validation | Start kept | Start of the reading | Forecast high | Forecast low | Zones | Result |
| --- | --- | --- | --- | --- | --- | --- |
| Made under `ssg-1.6.0` (trend line, none recorded) | — | TTM of its moment, 1.74 (not 2.00) | 46.69 → **50.44 (+3.75)** | 13.95 → 13.95 (±0.00) | 22.13 / 38.50 → 23.07 / 41.32 | à revoir until confirmed |
| Made under `ssg-1.7.0`, TTM recorded 1.74 | 1.74 | 1.74 (not 2.00) | unchanged | unchanged | unchanged | « inchangée » |
| Made under `ssg-1.7.0`, member chose the latest fiscal year | FY 2025, 1.61051 | FY 2025, 1.61051 | unchanged | unchanged | unchanged | « inchangée » |
| Made under `ssg-1.8.0` | — | not read again | — | — | — | nothing |

The forecast low (low P/E × estimated low EPS) does not use the start, so it does not move.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E01-REQ-36, 37, 40 | g02 validated under `ssg-1.6.0`, a new TTM of 2.00 since | Reading from 1.74: high 46.69 → 50.44 (+3.75), low 13.95 unchanged; à revoir on the page, the list and `list_studies` | Service test (DB) |
| E01-REQ-36, 38, 43 | g02 validated under `ssg-1.7.0`, a new TTM of 2.00 since | Unchanged; history « inchangée » beside the validation; the validation's verdict as it was | Service test (DB) |
| E01-REQ-37 | Member chose the latest fiscal year, `ssg-1.7.0` | Reading from FY 2025, 1.61051; unchanged | Service test (DB) |
| E01-REQ-41 | Key, reader, then a member, then the same member again | Refused, refused, confirmed (no longer à revoir, history names them), nothing to confirm | Service test (DB) |
| E01-REQ-40 | Unchanged range, confirmation asked | Nothing to confirm | Service test (DB) |
| E01-REQ-42 | A second run; a validation of `ssg-1.8.0` | Nothing read; one record per validation | Service test (DB) |
| E01-REQ-37 | g02 under `ssg-1.7.0` and under `ssg-1.6.0`, a 2:1 split recorded and confirmed after the validation | Read on the validation's shares, from 1.74 (not 0.87): `ssg-1.7.0` unchanged (high 50.44); `ssg-1.6.0` 46.69 → 50.44, as without the split; the splits known at a moment leave out those recorded or decided later | Service test (DB) |
| E01-REQ-42 | A validation without a full verdict under the current method, two starts in a row without a backup before an update | One backup, one « non relue » entry with its reason; the kept verdict in force; the second start does nothing | Service test (DB) |
| E01-REQ-42 | Validations wait; the start wrote no backup before an update, then one that did | One backup « before update » written first; none when nothing waits or the start wrote one | Service test (DB) |
| E01-REQ-40 | `ssg-1.6.0` read again | The four bounds and their moves (buy top +0.94, hold top +2.82); `total_return` among the other changes | Service test (DB); unit test (report) |
| E01-REQ-44 | The application changes or deletes a record; the job reads or adds one | Refused (42501) | Store test (rights) |
| E01-REQ-44 | An administrator deletes a read-again study | Deleted whole | Service test (DB) |
| E01-REQ-39, 45 | PDF: unchanged, moved, confirmed, in English and French | The sentence under the state | Unit test (report) |

Verify: the owner updates the NAS to the version, reads the log line « validations read again under
the current method », opens a study validated before `ssg-1.7.0` and reads by how much its range
moved, then confirms it.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/epic-method-rules.md, section Requirements
- story 6 — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/tickets/story-the-earnings-projection-starts-from-the-trailing-twelve-months.md (E01-REQ-27, the recorded start)
- story 7 — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/tickets/story-the-sales-projection-starts-from-the-trailing-twelve-months.md (E01-REQ-34, the pure function)
- code — {project-root}/crates/services/src/rereading.rs, {project-root}/crates/store/src/rereadings.rs, {project-root}/crates/store/migrations/0032_validation_migrations.sql

## Notes

- Decision: 2026-12-23, owner decision Q-C (« on migre les études afin que toutes soient cohérentes ») with the lead's design: once at the start, insert-only, à revoir until a member confirms a moved range.
- Decision: 2026-12-23, builder, within the lead's design: a validation that recorded its start keeps it (E01-REQ-27), rather than taking today's trailing twelve months; and every reading uses the price and the trailing EPS of the validation's moment. A method migration then moves a range only through the method, never through data that came since: a `ssg-1.7.0` validation reads « inchangée », and a `ssg-1.6.0` one moves only by its trend-line start.
- Decision: 2026-12-23, builder: the confirmation is a record of its own; the review of new data does not fit (E01-REQ-41).
- Risk (high): every validated study of the owner's installation is read at the first start of the version; a reading that fails is skipped with a warning, never a blocked start.
- Decision: 2026-12-23, builder, after the independent review of #381: the start is not passed as recorded (it is rounded to 6 decimals, and the engine projects a recorded start otherwise than the trend line it came from); the facts of the validation's moment give again the start its freeze computed, the member's choice included. A later method compares with the verdict in force and reads only validations of an earlier method; the watchlist reads the verdict in force; a confirmation names the reading the member saw.
- Decision: 2026-12-23, lead, on the builder's first owner question: yes, a `ssg-1.7.0` validation keeps its chosen start and the data of its moment.
- Decision: 2026-12-23, lead, on the builder's second owner question: every study read again is recorded, a discreet « fourchette inchangée » when nothing moved, so that the history of each study says under which method its verdict stands.
- Decision: 2026-12-23, builder, after the second review of #381: the splits are those known at the validation's moment (I-1: a split decided since was counted twice); every moved bound is named, and the other parts of the verdict that changed (M-1, M-2); a backup « before update » is written first when the start wrote none (M-3); a request to stop ends the reading (M-4).
- Decision: 2026-12-23, builder, after the counter-review of #381 (m-1): a reading that gives no verdict is recorded once, with its reason, so that the backup before the reading is written at most once per method version; a stop during that backup records it as stopped (m-2); the zone of the price is not named among the other changes when the range moved (m-3).
