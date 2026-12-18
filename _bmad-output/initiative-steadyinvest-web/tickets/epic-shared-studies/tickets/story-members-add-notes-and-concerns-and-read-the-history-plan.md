---
title: "Members add notes and concerns and read the history"
type: feature
ticket: 8
created: '2026-12-18'
status: in-progress
baseline_revision: '339e4734f13500ee3c2b82e533752570c49ce115'
route: full
route_source: auto
risk: medium
review: ''
review_source: ''
lenses_ran: []
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-106, E03-REQ-107, E03-REQ-108, E03-REQ-109, E03-REQ-110, E03-REQ-111, E03-REQ-112, E03-REQ-113, E03-REQ-114, E03-REQ-115, E03-REQ-116; INV-1, INV-3, INV-4, INV-8; notes column of E03-REQ-20 left "—" by story 3.7; deferred-work item "the holder band … once notes exist (story 3.8)".

**Problem:** Members cannot leave signed notes or concerns on a study, cannot see who changed what and when, cannot read an earlier revision, and a phone shows the whole form.

**Approach:** Two history tables (notes, concern withdrawals) written without the edit lock and never through a study revision; `services` decides who may add, correct and withdraw; the study JSON carries the notes with each reader's rights; a history endpoint merges revisions, notes and withdrawals; a revision endpoint rebuilds the study as it was (facts known then, validation in force then) with its verdict. The page adds a Notes section, the open concerns beside the verdict, a History panel with an earlier revision and "Copy this value", and a narrow layout that keeps only the verdict bar, the judgments and the notes.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human: copying an earlier value only fills the field; the holder confirms it), INV-3 (notes need no lock and never change the study or its version), INV-4 (Nothing erased: no note is changed or deleted; a correction and a withdrawal are new records), INV-8 (Neutral wording). History tables INSERT/SELECT only; SQL only in `crates/store`; rights in `services`; every text in both catalogues with the wording test; notes are plain text, never HTML.

**Never:** "Record a review" (epic-warnings-and-reviews); the PDF list of concerns (3.9, E03-REQ-122); live push of new notes to open pages; a contract change; a call to the real EODHD service.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-106, INV-3 | Note while another edits | A holds the lock; B (studies) adds a note | Note stored with B and the time; A keeps the lock and its version; A's next entry is saved | — |
| E03-REQ-107 | Change or delete | No route changes or deletes a note; the role cannot UPDATE/DELETE the tables | — | rights test refuses with 42501 |
| E03-REQ-108 | Correct | B corrects B's note | New note names the earlier one; the earlier one stays, marked corrected | someone else's note → `not_allowed`; a corrected note → `note_corrected` |
| E03-REQ-109, 112 | Concern | B adds a note marked Concern; A validates | Concern listed beside the verdict; validation accepted | — |
| E03-REQ-110 | Withdraw | B withdraws B's concern | Withdrawal record (B, time); note kept, no longer beside the verdict | not a concern / already withdrawn → `no_open_concern` |
| E03-REQ-111 | Closed account | B's account closed; admin Anna withdraws; Carl (studies) tries | Record names Anna; Carl refused | `not_allowed` |
| Read-only | Read-only member | Iris adds a note | Refused; no "Add a note" shown | `not_allowed` |
| E03-REQ-113 | History | entries, a note, a validation, a withdrawal | Newest first: who, when, what (judgment, figure, check, price, undo, validation, note, concern, concern withdrawn) | — |
| E03-REQ-114 | Earlier revision | open revision n | Judgments, rationale and verdict of revision n, for reading | unknown number → `unknown_revision` |
| E03-REQ-115 | Copy this value | holder, earlier judgment | Value put in its field, not saved until confirmed | shown to the holder only |
| E03-REQ-116 | Narrow screen | width < 640 px | Verdict bar, judgments, notes, "Add a note" only | — |
| E03-REQ-20 | List | study with notes | notes column gives the number of notes | — |

</frozen-after-approval>

## Code Map

- `crates/store/migrations/0009_notes.sql` (new) -- `study_notes (id, study_id, author_id, created_at, body, concern, corrects UNIQUE)`, `study_concern_withdrawals (note_id PK, withdrawn_by, withdrawn_at)`.
- `crates/store/src/studies.rs` -- `Note`, `Withdrawal`, `notes()`, `add_note()` (ON CONFLICT on `corrects`; withdraws the corrected concern in the same transaction), `withdraw_concern()`, `revisions()` for the history, `study_at()` (revision n, facts seen by then, validation up to n), `last_validation(.., up_to)`, notes count in `studies()`.
- `crates/store/tests/rights.rs` -- UPDATE/DELETE refused on both tables.
- `crates/services/src/notes.rs` (new) -- `NoteView`, `HistoryItem`, `add_note`, `withdraw_concern`, `history`, `revision`; `Permission::WriteNotes` in `access.rs`; refusals in `lib.rs`.
- `crates/services/src/studies.rs` -- `view_at(member, …, now)` (member as `&Member` for rights), `StudyView.notes`, `ListedStudy` notes count; `apply_currencies` shared with `study_at`.
- `crates/services/src/form.rs` -- `notes` in the study JSON; `notes_json`, `history_json`.
- `crates/server/src/{routes.rs,answers.rs}`, `tests/http.rs` -- `POST /studies/{id}/notes`, `POST /studies/{id}/notes/{note}/withdrawal`, `GET /studies/{id}/history`, `GET /studies/{id}/revisions/{number}`; codes; list column.
- `web/src/lib/commands.ts`, `web/src/routes/studies/[id]/{+page.svelte,Notes.svelte (new),History.svelte (new)}`, `web/src/routes/studies/+page.svelte`, `locales/{en,fr}/app.ftl`.
- Tests: `crates/services/tests/notes.rs` (new), `web/tests/browser/notes.test.ts` (new) after `validation` in `docker/test-image.sh`; `validation.test.ts` notes column; manual `docs/manual/user-manual.tex`; screens document (decisions); `deferred-work.md` (holder band done).

## Tasks & Acceptance

**Execution:**
- [ ] `crates/store/...` -- migration, notes, withdrawals, history lines, study at a revision, notes count; rights test -- E03-REQ-106 to 114, 20.
- [ ] `crates/services/...` -- permission, refusals, rights, views, history, revision -- E03-REQ-106 to 114.
- [ ] `crates/server/...` -- routes, codes, list column; http test.
- [ ] `crates/services/tests/notes.rs` -- matrix rows.
- [ ] `web/...`, `locales/*` -- Notes, concerns beside the verdict, History, earlier revision, Copy this value, holder band per level, narrow layout, list column.
- [ ] `web/tests/browser/notes.test.ts`, `docker/test-image.sh` -- browser rows 113–116, read-only; axe.
- [ ] `docs/manual/user-manual.tex`, screens document, deferred work -- decisions (checklist §8).

**Acceptance Criteria:**
- WHEN a note is added, corrected or a concern withdrawn, the study version shall stay the same.
- WHILE another member holds the lock, the band shall say "…You can read it and add a note." to the studies level and "…You can read it." to the read-only level.
- The text of a note shall show as typed, line breaks kept, never read as HTML.

## Implementation Notes

## Plan Change Log

## Review Triage Log

## Design Notes

- Who may do what (lead decisions on the owner's mandate): any studies member adds a note; "Correct" is offered on one's own note only, once (a corrected note is corrected by the newest one); correcting an open concern withdraws it in the same transaction (a withdrawal record by its author), and the correction carries its own "Concern" choice. Withdraw: the author, or an administrator when the author's account is closed.
- A note is 1 to 4000 characters, line breaks and tabs kept, other control characters refused (as the rationale).
- History merges revisions (`created`, `entry` with its target, `undo`, `validation`), notes and withdrawals, newest first; the page writes the sentence from codes.
- An earlier revision is rebuilt from its own judgments and pinned facts, the facts known at its time (price and trailing EPS of then, stale against its time) and the validation in force then; no lock, no folds. "Copy this value" for the eight decimal judgments and the rationale; the option and excluded years are shown for reading.
- The notes column counts every note, corrections included; zero shows "0".

## Verification

**Commands:**
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target cargo test --workspace --locked` -- all pass
- `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cd web && npm run check && npm test` -- pass
- `docker build -q -f docker/Dockerfile -t gcorbaz/steadyinvest:e3s8 . && STEADYINVEST_PORT=18238 docker/test-image.sh e3s8` -- "All checks passed", then remove the image
