---
title: "Two members share a study, one editor at a time"
type: feature
ticket: 4
created: '2026-12-18'
status: built
baseline_revision: '09eaaaff1eebd25bb08a6d2bcad0f8eaacd49649'
route: full
route_source: auto
risk: high
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-52, E03-REQ-53, E03-REQ-54, E03-REQ-55, E03-REQ-56, E03-REQ-57, E03-REQ-58, E03-REQ-59, E03-REQ-60, E03-REQ-61, E03-REQ-62, E03-REQ-63, E03-REQ-64, E03-REQ-65, E03-REQ-66, E03-REQ-67; INV-3, INV-4, INV-8; deferred-work: "a lock must end without its holder"; extra: the CI flake of PR #315 ("password authentication failed").

**Problem:** A lock ends only when its holder finishes, so a forgotten lock blocks the study; other members see nothing of who edits, and a reader's page never learns that the study changed.

**Approach:** The server counts input per editing session (confirmed entries and bounded activity signals) and ends an idle session 15 minutes after the last input, from its own clock, whenever the lock is looked at or written; an administrator can end another member's session. A new lock-state read (lock, version, end of the asking tab's session) is polled every 5 s by visible study pages, which show the holder band, the end warning, the end message, the second-tab offer and the "saved changes" band. Undo (E03-REQ-67) was built in story 3.

## Boundaries & Constraints

**Always:** INV-3 (One editor), INV-4 (Nothing erased), INV-8 (Neutral wording). Session ends and activity signals are history (INSERT/SELECT only). Time from the injected clock. SQL in `store`, rules and rights in `services`, codes not sentences, every text in both catalogues with the wording test.

**Never:** takeover of an idle lock by a studies member (left to the owner); notes and "add a note" (3.8); drags (3.6: the page exposes the signal for them); validation (3.7); a background timer on the server; call the real EODHD service.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-52, E03-REQ-53 | Another member holds the lock | Reader opens the study | Band: holder, start time, what this level may do; "Edit" disabled with the reason | — |
| E03-REQ-54, E03-REQ-55 | Activity signals | Signals for 14 min; then polls only | Lock kept; a signal within 15 s of the last input adds no record; ends 15 min after the last input; the poll never counts | Wrong token → `no_lock` |
| E03-REQ-56 | End warning | ≤ 2 min left | Lock state gives `ends_at`; band with the end time and "Keep editing" (a signal) | — |
| E03-REQ-57, E03-REQ-58 | Idle release | 15 min without input | Session ended `idle` at last input + 15 min, by nobody; entries refused `no_lock`; page says when and why, keeps unconfirmed fields | — |
| E03-REQ-59 | Session ended, network cut | Save or poll fails | Field kept, "not saved" with the reason; no sign-in page over open fields | — |
| E03-REQ-60 | Second tab | Same member, tab without the session | "You are editing this study in another tab." + "Edit here"; first tab told the editing moved | — |
| E03-REQ-61, E03-REQ-62, E03-REQ-63 | Administrator ends a lock | Admin confirms, naming the session | Ended `administrator`, by the admin; confirmation shows last input; former holder's page names the admin | Studies member → `not_allowed`; session no longer open → `no_lock` |
| E03-REQ-64, E03-REQ-65 | Poll | Visible / hidden tab | One lock-state request every 5 s; none while hidden; one at once when visible again | — |
| E03-REQ-66 | Newer version | Reader's version < server's | Values unchanged; band "X saved changes — Show them"; focus unchanged | — |
| Done when | Idle after five entries | 15 min | All five entries present after release | — |

</frozen-after-approval>

## Code Map

- `crates/store/migrations/0007_lock_end.sql` (new) -- `study_edit_activity` (history); `study_edit_session_ends.reason` + `idle`, `administrator`; `ended_by` NULL only for `idle`.
- `crates/store/src/studies.rs` -- `editor()`, `take_lock`, `end_lock`, `add_entry`, `holding`; add last input, idle release inside each locked transaction, `release_idle`, `signal`, `end_lock_of`, `lock_state`; `LockTaking::Taken` + session.
- `crates/store/src/testing.rs` -- `TestDatabase::store()` opens again and resets the role password (cause of the CI flake); add a shared store.
- `crates/services/src/{entry.rs,access.rs,lib.rs,form.rs}` -- `IDLE` 15 min, `SIGNAL_GAP` 15 s, `Permission::EndLocks`, `lock_state`, `signal`, `end_lock_of`; `study_json` editor gains `session` for its member.
- `crates/server/src/{routes.rs,answers.rs}`, `tests/http.rs` -- `GET /studies/{id}/lock`, `POST /lock/activity`, `POST /lock/end-for`.
- `web/src/lib/{commands.ts,Entry.svelte}`, `web/src/routes/studies/[id]/+page.svelte`, `locales/*/app.ftl`, `web/tests/browser/{entry,shared}.test.ts`, `docker/test-image.sh`.

## Tasks & Acceptance

**Execution:**
- [x] `store` -- migration 0007, last input, idle release, signal, admin end, lock state; rights test lists the new table.
- [x] `store/testing` + services tests -- one store per test database unless a test opens again on purpose.
- [x] `services` -- rules, rights, lock state; tests with the set clock per matrix row.
- [x] `server` -- three routes; levels test.
- [x] `web` -- poll, bands, warning, end message with read-only fields, second tab, admin end, session/network loss; catalogue EN/FR; browser test with three members.

**Acceptance Criteria:**
- WHEN a lock is left idle after five confirmed entries, every entry shall be present after the release.
- WHILE two members type at once, the revisions shall hold only the holder's entries.

## Implementation Notes

- Implemented directly in this session (the lead's rule: no implementation subagent), on `feat/one-editor-at-a-time`, commits per layer.
- Migration 0007: `study_edit_activity (session_id, at)` (history, in the rights test); the end reasons gain `idle` and `administrator`; `ended_by` is NULL exactly for `idle` (CHECK). 0006 is left as it is (sqlx checksums).
- Store: `editor()` computes `last_input` = GREATEST(start, latest revision of the session, latest signal). `release_if_idle` runs under the security's advisory lock in `take_lock`, `end_lock`, `add_entry`, `signal`, `end_lock_of`, and in `release_idle` (a read first, so a read that finds a live lock writes nothing). `LockTime {now, idle, gap}` carries the services' clock and rules. `lock_state` gives version, author of the latest revision, editor and the end of one session of the asking member.
- Services: `IDLE` 15 min, `SIGNAL_GAP` 15 s (a signal closer to the last input adds no record), `Permission::EndLocks` (administrator), `lock_state`, `signal`, `end_lock_of` (names the session the admin confirmed; another one → `no_lock`). `stored_study` records an idle release before every read. `study_json` gives `editor.session` to its holder; `lock_json` gives `session` to the holder and administrators, `ends_at` to the holder, `last_input` to the holder and administrators.
- Server: `GET /studies/{id}/lock[?session=]`, `POST /lock/activity`, `POST /lock/end-for`; the levels test lists them.
- Web: the tab keeps `{token, session}`; polls every 5 s while visible (not while hidden, at once when shown again), and at once after a refused write or "Keep editing". Bands: signed out, offline, end warning (≤ 2 min, server clock), ended (when and why), other tab ("Edit here"), holder band per level with the administrator's "End this editing" (confirm dialog with the last input), "X saved changes — Show them". Fields stay mounted read-only (Entry `readonly`) after an end and become editable on "Edit again" with their drafts. A save refused `not_signed_in` keeps the field, offers Retry and never hands the page to the sign-in page; the member may choose "Sign in on this page".
- Signals: a key typed in a field of the holder's page, at most once every 30 s; a confirmed entry resets the 30 s since the server counts it. The chart (3.6) is to call `signal()` on a drag.
- CI flake of PR #315 (`password authentication failed` in `crates/services/tests/studies.rs`): `TestDatabase::store()` runs `Store::open`, whose `rights::prepare` gives the `{database}_app` role a new password. `every_golden_case_loaded_as_a_study_gives_the_engine_figures` opened a second store beside the one of its `Services`; when that first pool needed one more connection it presented the old password. The same pattern sat in `entry.rs`, `provider.rs`, `backups.rs` and the restart test of `studies.rs`. Fixed in the test setup: `TestDatabase::shared_store()` opens once (behind a mutex) and every services test uses it; `store()` keeps the full-start behaviour that `crates/store/tests/rights.rs` checks on purpose. Not a shared role between binaries: each test database has its own role.
- User manual: subsection "One editor at a time".

## Plan Change Log

## Review Triage Log

Lens `quick` (one context-free reviewer, 10 findings): high 0, medium 3, low 7, false 0. No intent_gap or bad_plan; 7 patches, 3 rejected.

| # | Finding | Verdict | Route | Evidence / handling |
|---|---------|---------|-------|---------------------|
| 1 | A regular poll sent before "Edit"/"Edit here"/"Edit again" and answered after it ends the lock just taken (E03-REQ-58, 60) | medium | patch | Real: `applyLock` compared the old answer with the new session and dropped the token. An `epoch` changes on every `hold()`; a poll answer from another epoch or another study is dropped |
| 2 | The fallback end says "finished elsewhere" at the browser's time (checklist §1) | low | patch | No reason is invented: `{at: null, reason: 'unknown'}` → `study-ended-unknown` ("the server did not say why") |
| 3 | A poll answer for the study left behind is applied to the next one | low | patch | Same guard as 1: the answer names the `id` it was asked for |
| 4 | "Session ended" and "server does not answer" bands stay after a successful save | low | patch | A successful save clears both |
| 5 | `session.attempt` in Edit again, Show them, Finish, refresh, details hands open fields to the sign-in page (E03-REQ-59) | medium | patch | A page-level `attempt` keeps the page when fields are shown and raises the signed-out band; every call of the page uses it |
| 6 | "Duplicate tab" copies `sessionStorage`, so both tabs edit | low | reject | Real but rare; the version check (E03-REQ-33) still refuses the second write of the two tabs; a per-tab identity would add a mechanism of its own |
| 7 | `study-end-question` says an unconfirmed value "is lost" while the former holder's page keeps it | low | patch | Now "is not saved" / "n'est pas enregistrée" |
| 8 | "15 minutes" in `study-ended-idle` beside the `IDLE` constant | low | reject | The texts follow the screens document; changing the duration (AD-8 `[ASSUMPTION]`) is an owner decision that reviews the texts too |
| 9 | Restart tests no longer run `Store::open` again | medium | patch | The restart tests of `studies.rs`, `provider.rs` and `entry.rs` open a full store again and use only it afterwards; `backups.rs` keeps one store because both services answer afterwards (its point is memory, not the store), now said in a comment |
| 10 | An administrator can end their own lock through `end-for`, recorded `administrator` | low | reject | The page never offers it; the record is true (that administrator ended it); a guard would need the holder's id through the store |

Independent review of PR #316 (2026-12-18, one important, five minor): all six patched.

| # | Finding | Verdict | Route | Evidence / handling |
|---|---------|---------|-------|---------------------|
| R1 | The last input reads `max(created_at)` of `study_revisions` by session on every poll, read and write, without an index | important | patch | `study_revisions_by_session (session_id, created_at DESC)` in `0007` (unmerged); the signals already had `study_edit_activity_by_session` |
| R2 | `read()` replaced the study when this tab's session had ended between polls (an administrator), so the fields went away (E03-REQ-58) | minor | patch | `read()` asks the lock state first (`poll(true)`) and keeps the fields read-only with the reason; without an answer, the "unknown" end |
| R3 | Ctrl/Meta keys and a paste did not count as input | minor | patch | `signal()` runs on every `input` event of a field (window `oninput`), still at most once in 30 s |
| R4 | Poll answers arriving out of order could raise a false "other tab" band | minor | patch | Each lock request is numbered; an answer older than the last one applied is dropped |
| R5 | "End this editing" asked through the browser's `confirm()` | minor | patch | An in-page `<dialog>` with the question and catalogue buttons (`study-end-confirm`, `study-end-cancel`, both languages); `shared.test.ts` checks Annuler, then the end |
| R6 | The 3.8 band text, and the stale shared store after a restart-style `store()` | minor | patch | The deferred-work entry for 3.8 was already there; `shared_store()` now says that after a restart the shared store and its services are stale |

## Design Notes

- No timer: the release is recorded lazily, under the security's advisory lock, by whatever looks at or writes the lock (lock state, take, entry, signal, end, study read); its `ended_at` is last input + 15 min, so the record is the same whenever it is written.
- Last input = latest of session start, its revisions, its signals.
- Lock state answers `{version, saved_by, now, editor{session?,name,since,you,ends_at?,last_input?}, ended?}`; `ends_at` for the holder, `last_input` for administrators; `ended` only for a session of the caller.
- The tab keeps `{token, session}` in `sessionStorage`; "editing" = the open session is this tab's.
- On an end, the fields stay mounted read-only (Entry `readonly`), so an unconfirmed value can be copied; "Edit again" takes the lock and the fields become editable with their drafts.
- Readers' band: studies and read-only levels both "You can read it." until notes exist (deferred-work entry for 3.8: its ticket already has a plan, so no ticket note could be added); administrators also see "End this editing".

## Verification

**Verification record (2026-12-18, after the review patches):**
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cargo test --workspace --locked` -- all pass (services `lock` 7: idle end after five entries with 180 polls in between, a release seen late, signals and their gap, "Keep editing", administrator end and refusals, second tab, lock state, two members typing at once; store rights with `study_edit_activity`; server levels list with the three new commands)
- `cd web && npm run check` 0 warnings; `npm test` 11 pass
- `docs/manual/build.sh 0.1.0` -- both manuals built
- `docker build … e3s4 && STEADYINVEST_PORT=18234 docker/test-image.sh e3s4` -- "All checks passed", with `entry.test.ts` (ended lock keeps the field read-only, "Modifier à nouveau") and `shared.test.ts` (Anna, Gina, Iris in three contexts: holder band per level and disabled Edit with its reason, "saved changes — Show them" with focus kept, 5 s poll and none while hidden, second tab "Modifier ici", administrator end with the last input in the confirmation and the holder told who, end warning and "Keep editing", idle end message with the unconfirmed field, network cut and ended session with Retry); image removed. No real EODHD request.

**After the independent review of PR #316 (2026-12-18):** fmt, clippy, `cargo test --workspace` and `npm run check`/`npm test` pass again; the image test passes with the in-page end dialog.

**Commands:**
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target cargo test --workspace --locked` -- all pass
- `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cd web && npm run check && npm test` -- pass (the web application has no lint script; `check` runs svelte-check with warnings as failures)
- `docker build -q -f docker/Dockerfile -t gcorbaz/steadyinvest:e3s4 . && STEADYINVEST_PORT=18234 docker/test-image.sh e3s4` -- "All checks passed"; image removed
