---
id: 16
type: story
title: "A member deletes a study completely"
parent: epic-shared-studies
covers: [E03-REQ-205, E03-REQ-206, E03-REQ-207, E03-REQ-208, E03-REQ-209, E03-REQ-210, E03-REQ-211, E03-REQ-212, E03-REQ-213, E03-REQ-214, E03-REQ-215, E03-REQ-216]
invariants: [INV-3, INV-4, INV-8, INV-13]
sources: ["owner decisions 2026-12-23"]
context: [_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md]
after: [15]
refined: true
hitl: false
risk: medium
---

# A member deletes a study completely

## Description

The owner created studies by mistake and wants them gone, not archived: an archived study stays in
the database for ever (E03-REQ-187, INV-4). The owner decided on 2026-12-23 that a study can be
deleted completely, besides archiving: everything that belongs to the study goes, the data of its
security stay, and one line in a log of the administration says who deleted which study, when and
why. A study whose security the portfolio holds now cannot be deleted, as it cannot be archived:
every held security keeps its study.

The code today: the application role of the database reads and adds records and changes almost
nothing (`crates/store/src/rights.rs`, E02-REQ-05): it holds no DELETE right on any table of a
study. The tables that name a study, directly or through its revisions, notes, proposals or
editing sessions, are those of migrations 0005 to 0009, 0017, 0023 and 0027. A held security is
decided by `held_now` under the lock of the portfolio (`crates/store/src/portfolio.rs`), and every
path takes the lock of the portfolio before the lock of the security.

## Requirements

### Who deletes, and what goes

- **E03-REQ-205 — Delete:** WHEN a member allowed by E03-REQ-206 deletes a study, with the study's symbol typed again and a reason, the server shall remove in one transaction the study and everything that belongs to it — its revisions and the facts each one uses, validations, notes and concern withdrawals, review decisions of new data, judgment proposals of agents and their decisions, archiving records, editing sessions with their activity and ends, and the sections that members keep folded — and leave no row that names the study.
- **E03-REQ-206 — Who:** A member with the studies level may delete a study that they created and that was never validated; a study that was validated once, or that another member created, may be deleted only by an administrator; IF any other member tries, THEN the server shall refuse with `study_deletion_not_allowed`: « Seul un administrateur peut supprimer une étude validée ou créée par un autre membre. » / "Only an administrator can delete a study that was validated or that another member created." A read-only member and every agent key are refused `not_allowed`.
- **E03-REQ-207 — Held security:** IF the study's security is held in the portfolio now (`held_now`, read under the lock of the portfolio and then that of the security), THEN the server shall refuse with `security_held_deletion`: « Ce titre est détenu dans le portefeuille : son étude ne peut pas être supprimée. » / "This security is held in the portfolio: its study cannot be deleted." A security held once and sold since does not prevent the deletion; an archived study can be deleted under the same rules.
- **E03-REQ-208 — Edit hand:** IF another member holds the study's edit hand, THEN the server shall refuse with `deletion_locked` and name that member (« Anna modifie cette étude : elle ne peut pas être supprimée maintenant. »). An edit hand left idle is released first, as everywhere (E03-REQ-57).
- **E03-REQ-209 — Confirmation:** « Supprimer l'étude » / "Delete the study" shall open a dialog that says the deletion is final and cannot be undone, except by restoring a backup made before it, and asks for the symbol and a reason; its button shall stay inactive, with its reason written, until the symbol typed equals the study's; the server shall refuse a deletion whose `symbol` differs from the study's symbol (spaces around it and the case aside) with `deletion_symbol_mismatch`, naming the symbol.
- **E03-REQ-210 — Reason:** The reason shall follow the rules of a portfolio correction (E05-REQ-19): 1 to 500 characters once trimmed, line breaks allowed, no other control character; otherwise the server refuses with `invalid_reason`.

### What stays, and the trace

- **E03-REQ-211 — The log:** WHEN a study is deleted, the server shall add in the same transaction one line to a log that nothing changes or removes, with the symbol, the member, the moment and the reason, and nothing of the study's content; a « Journal » / "Log" page of the Administration menu shall show its lines to administrators, newest first, as « Étude NESN.SW supprimée par Anna le 23.12.2026, raison : Créée par erreur » / "Study NESN.SW deleted by Anna on 23.12.2026, reason: Created by mistake".
- **E03-REQ-212 — What stays:** The deletion shall keep every fact, profile, price, statement, split and split decision of the security, its watchlist events, the portfolio, and the candidate proposals of agents (which name a symbol, not a study); the security stays on the watchlist while a member follows it; a new study of the same security can be created afterwards.
- **E03-REQ-213 — Where:** The study page shall offer « Supprimer l'étude » beside « Archiver », and beside « Ressortir » for an archived study, only to a member whom E03-REQ-206 allows (the study answers `may_delete`), never while the reader edits or another member holds the edit hand, and not below 640 px, like every entry; once the study is deleted, the page shall open the Studies list, which says « L'étude de NESN.SW est supprimée. » / "The study of NESN.SW is deleted.".
- **E03-REQ-214 — Agents:** No agent function, MCP tool or route of the agent API shall delete a study (INV-13). E03-REQ-191 is amended: the deletion of E03-REQ-205 to 213 is the only way to delete a study.
- **E03-REQ-215 — Database rights:** The application role shall still hold no DELETE right on any table of a study: it shall delete through one function of the database that removes one whole study and writes its log line, and nothing else; the role of the job shall neither run that function nor read the log; the application role shall not add a log line by itself.
- **E03-REQ-216 — Texts:** The help of « Supprimer l'étude », the glossary (« Suppression d'une étude » / "Study deletion"), the user manual (study page: who may delete, what goes, what stays, the refusals, that a backup made before the deletion still holds the study and that restoring one is the only way to undo it) and the administrator manual (the Log page, its line, backups and restore) shall say so, in English and in French where the application speaks.

## Invariants & Boundaries

- Binding invariants: `INV-3` (no deletion under another member's edit hand), `INV-4` (amended for this story only by the owner's decision of 2026-12-23: a deleted study is erased, and the log line keeps who, when and why), `INV-8` (neutral wording), `INV-13` (agents cannot delete).
- Must not change: any data of the security, the watchlist events, the portfolio and its view of held securities, the candidate proposals, the archiving of other studies.
- Not here: deleting several studies at once; deleting from a phone; restoring a deleted study other than by a backup; deleting a security or its facts.
- Touch point: epic-club-installation — the rights of the two roles (`rights.rs`, E02-REQ-05, AD-7) gain one function; the Administration menu gains the Log page; the backups keep the log with the rest.
- Touch point: epic-shared-portfolio — `held_now` decides E03-REQ-207 under the lock of the portfolio, as for archiving.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-205 | A study with revisions, a validation, notes, a withdrawn concern, a judgment proposal accepted and one waiting, a review decision, archiving events, editing sessions, folds; an administrator deletes it | No row of any table names the study, its revisions, notes, proposals or sessions; the facts of the security are unchanged | Service test (DB), every table queried |
| E03-REQ-206 | Ben (studies) deletes his own draft; Ben deletes his validated study; Ben deletes Anna's draft; an administrator deletes both; Rita (read-only); an agent key | Done; refused `study_deletion_not_allowed` twice; done twice; `not_allowed` twice | Service test (DB) |
| E03-REQ-207 | Security held by a buy; then sold out to 0; an archived study | Refused `security_held_deletion`; deleted after the sell; the archived one deleted | Service test (DB) |
| E03-REQ-208 | Anna holds the edit hand, Ben deletes; Anna deletes while she holds it herself | Refused naming Anna; done | Service test (DB) |
| E03-REQ-209 | Wrong symbol, lower-case symbol with spaces; the dialog | Refused `deletion_symbol_mismatch`; accepted; button inactive until the symbol is typed | Service test; browser test |
| E03-REQ-210 | Empty reason, 501 characters, a control character | Refused `invalid_reason` | Service test |
| E03-REQ-211 | A deletion; the Log page as administrator | One line with symbol, member, moment and reason; shown as the sentence | Service test (DB); browser test |
| E03-REQ-212 | After a deletion of a followed security's study; create it again | Facts and watchlist row kept; a new study is created | Service test (DB) |
| E03-REQ-213 | Study page as allowed member, as not allowed, 390 px; after deletion | Button only for the allowed, hidden on the phone; Studies list with the status message | Browser test |
| E03-REQ-214 | Every agent function and route | None deletes a study | Service and HTTP tests |
| E03-REQ-215 | The application role deletes rows of a study, adds a log line; the job runs the function, reads the log | All refused (42501); the application's only way around its rights is that function | Store test (DB) |
| E03-REQ-216 | Glossary; catalogue | Term in EN and FR; glossary.tex equal to the app; dialog texts say final and name the backup | Unit test (glossary); catalogue test |

Verify: The owner creates a throwaway study, opens it, chooses « Supprimer l'étude », reads that it is
final, types the symbol and a reason, deletes it, lands on the Studies list with the message, and
reads the line in Administration › Journal; tries to delete the study of a held security and reads
the refusal.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md
- source — owner decisions 2026-12-23 (who, what, trace, confirmation, refusals)
- code — {project-root}/crates/store/src/rights.rs, {project-root}/crates/store/src/archives.rs (lock order, `held_now`), {project-root}/crates/store/migrations/0005_studies.sql to 0009, 0017, 0023, 0027, {project-root}/crates/services/src/portfolio.rs (`checked_reason`)
- predecessors — story 14 (archiving), story 15

## Notes

- Decision: 2026-12-23, owner decisions 2026-12-23 (« j'aimerais également ajouter la suppression complète d'une étude, en plus de l'archivage ») — 1: a studies member deletes a study they created that nobody ever validated; otherwise an administrator only; agents never. 2: everything of the study goes, the security's data stay; a study can be created again. 3: one line in the administration log, without the study's content, reason required with the rules of a portfolio correction. 4: a dialog says the deletion is final and asks for the symbol, which the server checks too. 5: refused while the security is held now (portfolio lock, then security lock), while another member holds the edit hand, or outside rule 1; a security sold out does not prevent it; an archived study can be deleted. The manual says that a backup made before the deletion still holds the study and that restoring one is the only way back.
- Decision: 2026-12-23, builder: the database keeps the application role without DELETE rights; a `SECURITY DEFINER` function owned by the owner of the migrations removes one whole study in the order of its references and writes the log line. It is narrower than DELETE rights on the study tables, which would let the application remove one revision or one note and rewrite history. The server grants it to the application role at each start and to no other role; the function also refuses a security that `held_securities` shows held, as a second guard.
- Decision: 2026-12-23, builder: no log of the administration existed; the log is a new table of deletions, read on a new « Journal » page of the Administration menu, by administrators. Other events may join it later.
- Decision: 2026-12-23, builder: the caller's own edit hand does not block the deletion (the owner named « another member »); the page hides the button while the reader edits anyway.
- Assumption: the symbol typed is compared without spaces around it and without regard to case.
- Decision: 2026-12-23, lead after the second review of PR #379: the function makes the three checks of the server again (who may, from the members table and the study; another member's edit hand; a held security), each with its own SQLSTATE that the server maps to its refusal, so that the application role alone cannot delete a study that the rules keep. A note, a withdrawal or a proposal that races a deletion answers « unknown study ».
