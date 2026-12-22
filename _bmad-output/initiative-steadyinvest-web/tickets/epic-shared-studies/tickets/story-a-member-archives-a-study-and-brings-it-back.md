---
id: 14
type: story
title: "A member archives a study and brings it back"
parent: epic-shared-studies
covers: [E03-REQ-187, E03-REQ-188, E03-REQ-189, E03-REQ-190, E03-REQ-191, E03-REQ-192, E03-REQ-193, E03-REQ-194, E03-REQ-195, E03-REQ-196, E03-REQ-197, E03-REQ-198, E03-REQ-199]
invariants: [INV-1, INV-3, INV-4, INV-8, INV-13]
sources: ["owner decisions 2026-12-22"]
context: [_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md]
after: [13]
refined: true
hitl: false
risk: medium
---

# A member archives a study and brings it back

## Description

A study that the group no longer follows stays in the list of studies for ever, and its security
stays in the nightly runs: there is no way out but deleting it, which INV-4 forbids. The owner
decided on 2026-12-22 that a study can be archived: a recorded fact (who, when, an optional
reason), reversible, which takes the study out of the list and out of the runs and erases
nothing. A study whose security the portfolio holds cannot be archived. If the group buys a
security whose study is archived, the buy form warns first, and the buy brings the study back.

The code today: a study keeps its security in the runs (`securities_to_update`, "followed,
studied or held", `crates/store/src/updates.rs`); the portfolio holds a security while its
quantity is above zero (view `held_securities`, migration 0025, which story 3 of
epic-shared-portfolio extends to opening holdings); `list_studies` lists every study
(`crates/services/src/agents.rs`).

## Requirements

### Archive and bring back

- **E03-REQ-187 — Archive:** WHEN a member with the studies level archives a study, with an optional reason of at most 500 characters, the server shall record a fact naming the study, the member, the moment and the reason, and the study shall be archived; its revisions, judgments, validations, notes, history and facts shall stay as they are.
- **E03-REQ-188 — Held security:** IF the study's security is held in the portfolio (a quantity above zero in any bank account, opening holdings included), THEN the server shall refuse to archive it with `security_held`: « Ce titre est détenu dans le portefeuille : son étude ne peut pas être archivée. » / "This security is held in the portfolio: its study cannot be archived."
- **E03-REQ-189 — Edit hand:** IF a member holds the study's edit hand, the caller included, THEN the server shall refuse to archive it and name that member (« Anna modifie cette étude : elle ne peut pas être archivée maintenant. »).
- **E03-REQ-190 — Bring back:** WHEN a member with the studies level brings back (« Ressortir » / "Bring back") an archived study, the server shall record a fact naming the member and the moment, and the study shall be as it was before its archiving.
- **E03-REQ-191 — No deletion:** No screen, API route or agent function shall delete a study; archiving is the only way out of the list.
- **E03-REQ-192 — Archived, read only:** WHILE a study is archived, the server shall refuse its edit hand, every change of figure or judgment and every validation with `study_archived` (« Étude archivée : la ressortir pour la modifier. »), refuse a new judgment proposal of an agent and the acceptance of a waiting one, and still accept notes.

### Where an archived study shows

- **E03-REQ-193 — Studies list:** The studies list shall leave out archived studies by default; a checkbox « Afficher les archivées » / "Show archived" shall add them, each marked « Archivée le dd.mm.yyyy » in words in its state column, never by colour alone, sorted with the others; the choice shall be kept for the browser session, as the sort is (E03-REQ-179).
- **E03-REQ-194 — Study page:** An archived study's page shall say « Archivée par Anna le 22.12.2026 » with the reason, offer « Ressortir » to a member with the studies level (hidden below 640 px, like every entry), and its history shall list each archiving and bringing back with its author, moment and reason.
- **E03-REQ-195 — Runs and watchlist:** An archived study shall no longer keep its security in the runs (it stays there only while it is followed or held, E04-REQ-01, E05-REQ-40) nor on the watchlist (it stays there only while it is followed; E03-REQ-12 becomes "every non-archived studied security"). A followed security keeps its watchlist row, whose study link says « étude archivée ».
- **E03-REQ-196 — Agents:** `list_studies` shall leave out archived studies unless the agent asks for them with `include_archived: true`, and then mark each with its archiving record; `read_study` and `read_notes` shall answer for an archived study and say it is archived; no agent function shall archive or bring back a study (INV-13).

### A buy brings it back

- **E03-REQ-197 — Warning before a buy:** WHEN a member records a buy or an opening holding of a security whose study is archived, the form shall warn before recording, « L'étude de ce titre est archivée. L'achat la ressortira. Confirmer ? » / "The study of this security is archived. The buy will bring it back. Confirm?", and record only after an explicit confirmation; the server shall refuse such an entry without its confirmation flag, with `study_archived_confirm` and the same words, so that an API call cannot skip it.
- **E03-REQ-198 — Brought back by the buy:** WHEN such a buy or opening holding is recorded, the server shall bring the study back in the same transaction, recorded with the member who recorded the entry, the entry and the reason « ressortie automatiquement : titre acheté » / "brought back automatically: security bought".
- **E03-REQ-199 — Texts:** The user manual (studies list, study page, portfolio buy), the glossary (« Étude archivée » / "Archived study") and the help of the checkbox and of « Archiver » shall say what archiving keeps, that a held security's study cannot be archived, and that a buy brings it back, in English and in French.

## Invariants & Boundaries

- Binding invariants: `INV-1` (archiving is not a judgment and changes none), `INV-3` (no archiving under another member's edit hand), `INV-4` (nothing erased: archiving and bringing back are added facts, never an update of the study), `INV-8` (neutral wording: « archivée », never « abandonnée » or advice), `INV-13` (agents cannot archive).
- Must not change: the study's revisions, validations, notes, facts and fact revisions; the zone at today's price of a study that is brought back (it is computed on reading, E03-REQ-170); the Portfolio page's zone column (E05-REQ-53: a held security's study is never archived).
- Not here: deleting a study (never); archiving several studies at once; archiving from a phone; the warnings of epic 6, which reads this state (an archived study whose security is neither followed nor held gets no new data; whether a followed security's archived study raises warnings is left to epic 6).
- Touch point: epic-shared-portfolio — the buy form (story 2, on main) and the opening-holding form (story 3, being built, not on main when this story was written: migrations end at 0025) gain the warning and the confirmation flag; `held_securities` decides E03-REQ-188. This story is built after story 3 of epic-shared-portfolio is merged.
- Touch point: epic-local-ai-agents — `list_studies` gains its first input, a boolean (`InputKind` has none yet), and its description says that archived studies are left out.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-187 | Archive a validated study with the reason « Plus suivi » | Fact recorded with member, moment, reason; revisions, validations, notes unchanged | Service test (DB) |
| E03-REQ-188 | Security held by a buy; by an opening holding only; sold out to 0 | Refused `security_held` twice; the sold-out one is archived | Service test (DB) |
| E03-REQ-189 | Anna holds the edit hand; Ben archives | Refused, naming Anna | Service test (DB) |
| E03-REQ-190 | Bring back | Fact recorded; study back in the list with its state before | Service test (DB); browser test |
| E03-REQ-191 | Every route, MCP tool and agent function | None deletes a study | Automated test over the route and function lists |
| E03-REQ-192 | Archived study: take the edit hand, save a figure, validate, accept a judgment proposal, add a note | Four refusals `study_archived`; the note is recorded | Service test (DB) |
| E03-REQ-193 | List with one archived study, checkbox off then on, reload | Absent; present with « Archivée le … »; choice kept for the session | Browser test |
| E03-REQ-194 | Archived study page as studies and as read-only member; 390 px | Banner with reason; « Ressortir » only for studies, not on the phone; history lists the events | Browser test |
| E03-REQ-195 | Archived study of a security neither followed nor held; one followed | First absent from `securities_to_update` and the watchlist; second in both, link « étude archivée » | Store test (DB); browser test |
| E03-REQ-12 amended | Watchlist with a studied, an archived and a followed security | Studied and followed shown; archived-only absent | Store test (DB) |
| E03-REQ-196 | `list_studies` without and with `include_archived: true`; `read_study` of an archived one | Left out; included and marked; answered, marked archived | Service test; MCP test |
| E03-REQ-197 | Buy of a security whose study is archived, without then with the flag; the form | Refused `study_archived_confirm`; recorded after confirmation; the dialog shows the words | Service test (DB); browser test |
| E03-REQ-198 | That buy recorded; an opening holding of another archived one | Study brought back in the same transaction, by the recording member, reason « ressortie automatiquement : titre acheté »; a failed buy brings nothing back | Service test (DB) |
| E03-REQ-199 | Glossary | Term in EN and FR; glossary.tex equal to the app | Unit test (glossary) |

Verify: The owner archives the study of a security he does not hold, with a reason, finds it gone
from the list, ticks « Afficher les archivées » and finds it marked; tries to archive a held
security's study and reads the refusal; brings the first back; then, in a test installation,
records a buy of an archived study's security, reads the warning, confirms, and finds the study
back in the list with « ressortie automatiquement : titre acheté » in its history.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md
- source — owner decisions 2026-12-22 (archiving; held guard; buy warning and automatic bringing back)
- code — {project-root}/crates/store/src/updates.rs (`securities_to_update`), {project-root}/crates/store/migrations/0025_portfolio_trades.sql (`held_securities`), {project-root}/crates/services/src/agents.rs (`AgentFunction::ListStudies`), {project-root}/crates/services/src/studies.rs (`studies`), {project-root}/crates/services/src/portfolio.rs (`record_entry`, `trade_preview`)
- predecessors — story 13 (studies list, sort kept for the session); epic-shared-portfolio story 2 (buy, merged) and story 3 (opening holding, must be merged first)

## Notes

- Decision: 2026-12-22, owner decision 2026-12-22: a study can be archived and brought back, as a recorded fact; it leaves the list and the runs; history, validations and notes stay (INV-4); there is no deletion. The studies level may archive.
- Decision: 2026-12-22, owner decision 2026-12-22 (« on ne doit pas pouvoir archiver un titre détenu dans un portefeuille »): a study whose security is held (quantity above zero in any bank account, opening holdings included) cannot be archived; the server refuses with a clear reason.
- Decision: 2026-12-22, owner decision 2026-12-22 (« ressors l'étude automatiquement si le titre est acheté »): a buy or an opening holding of an archived study's security brings the study back, recorded with the member who recorded the entry.
- Decision: 2026-12-22, owner decision 2026-12-22: in principle only non-archived studies that meet the criteria are bought, so the buy and opening-holding forms warn before recording and the server requires a confirmation flag; the automatic bringing back stays as the safety net.
- Decision: 2026-12-22, planner: agents' `list_studies` leaves out archived studies by default, as the list does for members, with an explicit `include_archived`; reading one by its identifier still works (an agent may hold an old identifier).
- Decision: 2026-12-22, planner: an archived study is read only except notes, so that a member can say why it was archived or what to watch; editing waits for « Ressortir ». Archiving under an edit hand is refused rather than ending it, so no entry in progress is lost.
- Decision: 2026-12-22, planner: archiving does not change what members follow: a security that is still followed keeps its row and its runs, and removing it stays the member's separate act (E03-REQ-14). A row that exists only because of the study goes with the archiving (E03-REQ-195).
- Planner's extension to check with the owner (Q-D in the epic's Notes): a correction or a cancellation that makes an archived study's security held again (cancelling a sell) is treated like a buy: warning, confirmation flag, bringing back.
- Assumption: archived is the state given by the latest archiving or bringing-back fact of the study, in a new table of facts (one migration); `held_securities` already counts opening holdings once story 3 of epic-shared-portfolio is merged.
- Assumption: the 500-character reason follows the note rules (trimmed, no control characters).
