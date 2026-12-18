---
title: "Members add notes and concerns and read the history"
type: feature
ticket: 8
created: '2026-12-18'
status: built
baseline_revision: '339e4734f13500ee3c2b82e533752570c49ce115'
route: full
route_source: auto
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick-self]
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
- [x] `crates/store/...` -- migration, notes, withdrawals, history lines, study at a revision, notes count; rights test -- E03-REQ-106 to 114, 20.
- [x] `crates/services/...` -- permission, refusals, rights, views, history, revision -- E03-REQ-106 to 114.
- [x] `crates/server/...` -- routes, codes, list column; http test.
- [x] `crates/services/tests/notes.rs` -- matrix rows.
- [x] `web/...`, `locales/*` -- Notes, concerns beside the verdict, History, earlier revision, Copy this value, holder band per level, narrow layout, list column.
- [x] `web/tests/browser/notes.test.ts`, `docker/test-image.sh` -- browser rows 113–116, read-only; axe.
- [x] `docs/manual/user-manual.tex`, screens document, deferred work -- decisions (checklist §8).

**Acceptance Criteria:**
- WHEN a note is added, corrected or a concern withdrawn, the study version shall stay the same.
- WHILE another member holds the lock, the band shall say "…You can read it and add a note." to the studies level and "…You can read it." to the read-only level.
- The text of a note shall show as typed, line breaks kept, never read as HTML.

## Implementation Notes

- Store: `crates/store/src/notes.rs` (new) holds `notes`, `add_note` (`ON CONFLICT (corrects) DO NOTHING`, so a second correction of the same note adds nothing; the withdrawal of a corrected open concern in the same transaction), `withdraw_concern` (`ON CONFLICT (note_id) DO NOTHING`), `revisions`, `has_study`. `study_at` shares `study_up_to` with `study`: revision `n` exactly, facts with `first_seen_at` up to its time, `last_validation(.., Some(n))`, no editor. Only INSERT is needed: `ON CONFLICT DO NOTHING` takes no UPDATE right.
- Services: `Permission::WriteNotes` (studies) and `WithdrawConcernsOfClosedAccounts` (administrator); `Member::may` gives a page what a level offers, checked against `Caller::allowed` in the permission test. `view` takes the `&Member` (rights per note) and calls `view_at(.., now, with_notes)`; the preview reads no notes (the page keeps those of the study). `currencies()` is shared by `stored_study` and `revision`.
- Refusals: `empty_note`, `note_too_long`, `unknown_note` (404), `note_corrected` (409), `no_open_concern` (409), `unknown_revision` (404); someone else's note or concern → `not_allowed`.
- Page: `Notes.svelte` and `History.svelte` (new); the open concerns are a box in the sticky block under the bar; `VerdictBar` takes an optional `label` so the bar of an earlier revision is a region of its own name (axe: unique landmarks). "Copy this value" writes the field's DOM value and sends an `input` event, so `Entry` holds it as a draft.
- Phone: `max-sm:hidden` on the header details, the actions, the lock bands, the holder's tools, the comparison, sections 1 to 5 and the history. `chart.test.ts` (story 3.6) expected the line fields on a phone; it now expects them hidden and the judgment's field visible.
- The notes column shows `0` when a study has none: a real zero, not an unknown (checklist §1).

## Plan Change Log

## Review Triage Log

Review run by the implementing agent itself (the coordinator's brief forbade sub-subagents), reading the diff against the plan, the arch spine and the checklist. Counts: high 0, medium 1, low 2, false 2. Rows 6 to 11 come from the coordinator's independent review of PR #320 (no important defect, six minor), all patched.

| # | Finding | Verdict | Route | Evidence |
|---|---------|---------|-------|----------|
| 1 | `chart.test.ts` (story 3.6) still expected the line fields on a phone; the image test failed there. | medium | patch | Updated to the E03-REQ-116 layout: the chart field hidden, the judgment's field visible. |
| 2 | An open History panel did not follow a new note or entry until closed and opened again. | low | patch | `History` takes a `mark` (version, notes, withdrawals) and reads the list again while open. |
| 3 | A reader who is not editing learns of another member's note only when the page reads the study again: the 5-second poll carries the version, which a note does not change. | low | defer | By design (INV-3: a note is no revision); recorded in deferred work and in the screens document. |
| 4 | A concurrent second correction of the same note could insert two corrections. | false | rejected | `corrects` is UNIQUE and the insert is `ON CONFLICT (corrects) DO NOTHING` → `note_corrected`. |
| 5 | `for_closed_account` is derived from "withdrawn by someone else", not from a stored reason (checklist §2). | false | rejected | It compares identities (`withdrawn_by` vs `author_id`); the only path for a non-author is an administrator for a closed account, checked in `services::notes` before the insert. |
| 6 | Independent review: below 640 px the lock holder's judgment fields stayed editable while the lock tools were hidden. | low | patch | Below `sm` the judgments are read-only values, each under its name (fields, option and year choices, "Accept" hidden); `notes.test.ts` checks the lock holder on a phone, `chart.test.ts` the hidden field. |
| 7 | Independent review: "Copy this value" was offered for an unset earlier value. | low | patch | `History.svelte` shows it only when the earlier value is set. |
| 8 | Independent review: an earlier revision used today's security profile. | low | patch | `profile_up_to` filters `seen_at <= revision time`, like the facts; store test `an_earlier_revision_reads_with_the_profile_of_then`. |
| 9 | Independent review: no test that PUT/PATCH/DELETE on a note or its withdrawal is refused (E03-REQ-107). | low | patch | `http.rs` checks the six requests get `not_found` and the note is unchanged. |
| 10 | Independent review: no store test of a duplicate correction. | low | patch | Store test `a_note_is_corrected_only_once`: the second gives `AlreadyCorrected`, one correction row. |
| 11 | Independent review: `maxlength` counts UTF-16 units, the server characters. | low | patch | Comment in `Notes.svelte`: the browser is the stricter on purpose. |

## Design Notes

- Who may do what (lead decisions on the owner's mandate): any studies member adds a note; "Correct" is offered on one's own note only, once (a corrected note is corrected by the newest one); correcting an open concern withdraws it in the same transaction (a withdrawal record by its author), and the correction carries its own "Concern" choice. Withdraw: the author, or an administrator when the author's account is closed.
- A note is 1 to 4000 characters, line breaks and tabs kept, other control characters refused (as the rationale).
- History merges revisions (`created`, `entry` with its target, `undo`, `validation`), notes and withdrawals, newest first; the page writes the sentence from codes.
- An earlier revision is rebuilt from its own judgments and pinned facts, the facts known at its time (price and trailing EPS of then, stale against its time) and the validation in force then; no lock, no folds. "Copy this value" for the eight decimal judgments and the rationale; the option and excluded years are shown for reading.
- The notes column counts every note, corrections included; zero shows "0".

## Verification

**Record (2026-12-18):** `cargo test --workspace --locked` 55 suites ok, no failure; `cargo fmt --all --check` clean; clippy `-D warnings` clean; `npm run check` 0 errors 0 warnings; `npm test` 26 passed; manuals built (`docs/manual/build.sh`); image test `e3s8` "All checks passed" with the new `notes` browser test (two earlier runs failed on `chart.test.ts`'s phone expectation and on loose locators in `notes.test.ts`, both fixed), image removed. Screenshots (not committed): desktop study with a note and a concern, history panel with an earlier revision, phone at 500 px. No EODHD call: the local stand-in only.


**Record after the independent review (2026-12-18):** 56 suites ok (the new store `notes` suite included); `an_administrator_makes_and_downloads_a_backup` first failed with 408 while the machine was under another project's build (load ~15, `pg_dump` past the 30 s request limit) and passed alone once the load dropped (1.9 s); this branch does not touch backups. fmt, clippy `-D warnings`, `npm run check` (0/0), `npm test` 26 passed; image test `e3s8` "All checks passed", image removed; screenshot of the lock holder on a phone added.

**Commands:**
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target cargo test --workspace --locked` -- all pass
- `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cd web && npm run check && npm test` -- pass
- `docker build -q -f docker/Dockerfile -t gcorbaz/steadyinvest:e3s8 . && STEADYINVEST_PORT=18238 docker/test-image.sh e3s8` -- "All checks passed", then remove the image
