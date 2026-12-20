---
title: 'Backups: no past runs in a dump, and "Back up now" free of the 30 s limit'
type: bugfix
ticket: ''
created: '2026-12-18'
status: built
baseline_revision: '724b91fc7a454b0dcf7199746974b523191e1a65'
route: full
route_source: auto
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick-self]
review_loop_iteration: 2
context:
  - _bmad-output/initiative-steadyinvest-web/tickets/epic-club-installation/epic-club-installation-retrospective.md
  - _bmad-output/initiative-steadyinvest-web/tickets/epic-club-installation/tickets/story-an-administrator-restores-a-backup.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** epic-2 retrospective A1 (F1) and A2 (F2), epic-3 retrospective B1; E02-REQ-25, E02-REQ-28, E02-REQ-30, E02-REQ-36; INV-4, INV-9.

**Problem:** (F1) A dump carries the rows of `backup_runs`; restored on a new machine, they make the server believe the night's backup is done (it can skip it) and the page names a last backup whose file is not in the folder. (F2) `POST /app/backups` waits for `pg_dump` under the server's 30 s request limit (and the page's 35 s wait): a slow backup answers 408 while it succeeds; under load the image test's backup step hit it.

**Approach:** Dump `backup_runs` without its data (the table itself stays: migrations and later records need it). "Back up now" starts the backup and answers at once; the backups page says a backup is under way, asks again every second, and when it ends tells the result of its own run, found by the moment the server gave at the start.

**Success signal:** a restore on an empty machine followed by the nightly check writes the nightly backup of that day; the backup tests (services, server, browser, image) pass in CI with the new flow.

## Boundaries & Constraints

**Always:** INV-4 — `backup_runs` stays INSERT/SELECT only: no DELETE or TRUNCATE to "clean" it. INV-9 — dumps still leave out sessions, failed sign-ins and every secret. SQL only in `crates/store`. Every new text in both catalogues; the wording test stays green. A refusal at the start (not an administrator, no folder, a backup already running) still answers at once with its code. Notice-slot and absence rules of `docs/review-checklist.md`: the page never claims "written" for a run it cannot identify as its own (§2 discriminator rule).

**Never:** no longer `TimeoutLayer` limit for every route; no job table or job ids in the database; no change to the restore command, the nightly schedule or the retention; no migration.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E02-REQ-25 | Restore on a new machine, then the nightly check, same day | Backup written after a recorded nightly run; empty folder and database elsewhere | After restore, no last run is shown; the nightly check writes a backup that day | — |
| E02-REQ-28 | Restore of a backup over a database with runs | Runs recorded after the backup | The restored database has no run rows; other data are back | — |
| E02-REQ-36 | Back up now | Administrator, idle | 202 with the start moment at once; state says running until the file is written; page then says "written" | — |
| E02-REQ-30 | Back up now fails | Folder not writable | Page shows "The backup failed. Reason: …" and the last line in red | Failure recorded as before |
| E02-REQ-36 | Back up now while one runs | Nightly or requested in progress | 409 `backup_running` at once | Page shows its text |
| E02-REQ-30 | Page opened during a backup | Nightly running | Page shows the "under way" line and updates when it ends | — |

</frozen-after-approval>

## Code Map

- `crates/store/src/backup.rs` `Backups::dump` -- add `--exclude-table-data=public.backup_runs` beside the two existing exclusions; doc comment of `write`.
- `crates/store/tests/backup.rs` `a_backup_restores_into_an_empty_database_and_over_a_full_one` -- uses `mark`/`kinds` on `backup_runs` to prove the restore; switch the data proof to a member (`add_first_member`/`has_members`) and assert no run comes back.
- `crates/services/src/backups.rs` -- `request_backup` (spawns, awaits) becomes `start_backup` (checks, takes the permit with `try_acquire_owned`, returns the start moment and the `JoinHandle`) plus `request_backup` = start + await (kept for tests); `run_backup` takes the moment; `BackupState.running` from `one_backup.available_permits() == 0`. `Services.one_backup` is already `Arc<Semaphore>` (`lib.rs`).
- `crates/services/tests/backups.rs` -- new test: restore on a new machine then nightly check.
- `crates/server/src/routes.rs` `request_backup`, `backups` -- 202 + `{ "at" }`, detached task logs the result; GET adds `running`. `TimeoutLayer` stays as it is.
- `crates/server/tests/http.rs` `an_administrator_makes_and_downloads_a_backup` -- start, poll until not running, then the file.
- `web/src/lib/commands.ts`, `web/src/routes/backups/+page.svelte` -- types; follow loop; result keyed by `at`.
- `locales/{en,fr}/app.ftl` -- `backups-running`.
- `web/tests/browser/backups.test.ts`, `no-backup.test.ts` -- same visible outcomes; no change expected.
- `docker/test-image.sh` -- drives the browser tests only; no change expected.
- `docs/manual/administrator-manual.tex` §Backups, §Restore -- describe both changes.

## Tasks & Acceptance

**Execution:**
- [x] `crates/store/src/backup.rs` -- exclude `backup_runs` data -- F1
- [x] `crates/store/tests/backup.rs` -- adapt the restore test -- proves A1 at the store
- [x] `crates/services/src/backups.rs` -- start/await split, `running`, moment rounded to microseconds (what PostgreSQL keeps) -- F2
- [x] `crates/services/tests/backups.rs` -- restore-then-nightly test -- A1
- [x] `crates/server/src/routes.rs` + `tests/http.rs` -- 202 + `at`, `running` -- F2
- [x] `web/src/lib/commands.ts`, `web/src/routes/backups/+page.svelte`, `locales/*/app.ftl` -- follow loop and texts -- F2
- [x] `docs/manual/administrator-manual.tex` -- both behaviours -- manual

**Acceptance Criteria:**
- WHEN a backup is written, the dump shall hold the `backup_runs` table without rows.
- WHEN an administrator presses "Back up now", the server shall answer before the backup ends, whatever its length.
- WHILE a backup runs, the backups page shall say so.
- WHEN the requested backup ends, the page shall say whether it was written or why it failed, and say nothing about a run it cannot identify as its own.

## Implementation Notes

- Implemented directly in the session, as the lead's brief asked (no implementation or review subagents).
- `Services::start_backup` takes the permit before it spawns, so a refusal (`not_allowed`, no folder, `backup_running`) still answers at once; `request_backup` = start + await, kept for the services tests. The detached task in the route logs "backup written" / "backup failed" as the route did before.
- `backup_state` reads `running` before the last run (see Review Triage Log, R1).
- Store test `a_backup_restores_into_an_empty_database_and_over_a_full_one`: the restored data are now proved by a member; the restored `backup_runs` is empty, also after a restore over a database that held runs.
- Browser tests: the visible outcomes are unchanged; their result lines wait up to 60 s, since the page now follows the backup.
- Machine: local `docker run` hangs (daemon stuck since the disk-full of 2026-12-18; not restarted, per brief). `docker/test-image.sh` and the browser tests ran in CI only. Disk 79–85 GB free during the build.
- Manual: §Backups (the page follows the backup; it goes on when the page is closed), §Restore on a new machine (no list of earlier backups; nightly backup within a minute).

## Plan Change Log

## Review Triage Log

Pass 1 (self-review by inspection of the diff against the plan and `docs/review-checklist.md`; no reviewer subagent, per brief). high 0 / medium 1 / low 0 / false 2 / maybe-false 0.

| # | Finding | Verdict | Route | Evidence / action |
|---|---------|---------|-------|-------------------|
| R1 | `backup_state` read the last run before `running`: a run ending between the two reads gives "not running" with the previous last run, so the page would miss its own result and show no notice | medium | patch | Real interleaving (two awaits apart). Fixed: `running` is read first; a run records itself before it frees the permit, so "not running" read first implies the record is readable. |
| R2 | A panic inside the run keeps `running` true for ever | false | — | The permit is owned by the task; unwinding drops it, so `running` turns false and the page shows no notice (start moment not found). |
| R3 | `start` moment and recorded moment differ in precision (nanoseconds in memory, microseconds in PostgreSQL), so the page never matches | false | — | `run_moment` rounds to microseconds before both uses; the services test compares `last.at` with the start moment. |

Pass 2 (independent review relayed by the lead, 2026-12-18): high 0 / medium 2 / low 5. All patched on the branch.

| # | Finding | Verdict | Route | Evidence / action |
|---|---------|---------|-------|-------------------|
| I1 | The stop no longer waited for a backup: the detached task was cancelled with no record | medium | patch | `Services::end_backups(STOP_WAIT)` after the HTTP stop waits for the permit; past it, the running run is recorded with reason `STOPPED` (`"stopped": true` in the answer, named by `backups-stopped` in both catalogues). Test `the_stop_waits_for_a_backup_or_records_it_as_stopped`. |
| I2 | After a 409 `backup_running`, the page showed "under way" and followed nothing | medium | patch | `read()` starts the follow loop whenever the state says running, once. |
| M3 | A same-second rename or a panic left the page silent | low | patch | `find_last_run` lets a run speak for the file it names, so a renamed file no longer hides the run; an unmatched result now shows `backups-result-unknown`. |
| M4 | Rounding to microseconds | low | patch | Truncated (`as_microsecond`). |
| M5 | http test compared a value with itself | low | patch | Asserts the file's second equals the start's second, and `stopped` false. |
| M6 | Manual sentence too general | low | patch | Limited to a restore on a new machine; stop behaviour added to §Backups. |
| M7 | One network error stopped the polling for good | low | patch | Three tries, then one more read through `session.attempt`; its failure shows in the alert with the last state read. |

Pass 3 (second independent review, 2026-12-20): medium 1 / low 8. Seven patched, two left.

| # | Finding | Verdict | Route | Evidence / action |
|---|---------|---------|-------|-------------------|
| S1 | Requests then a backup could use all of Docker's ten seconds, and the stopped run was not recorded | medium | patch | `BACKUP_WAIT` of 3 s after the 5 s of `STOP_WAIT`: two seconds are left for the record. |
| S2 | A stop during the record of a good backup could call it stopped | low | patch | `current_run` is cleared as soon as the file is written. |
| S3 | A nightly backup cut by the stop waited an hour | low | patch | `STOPPED` does not count as a failure. Test `a_nightly_backup_cut_by_the_stop_is_written_at_the_next_start`. |
| S4 | The manual promised a nightly backup after every restore | low | patch | The exception is named. |
| S5, S6 | Following ended after four failed reads, and its alert stayed | low | patch | The page goes on asking, every 5 s, and a good read clears the alert. |
| S7 | A failed read after the start lost the run, or hid the refusal | low | patch | Following starts from the answer itself; a refusal is kept whatever the read gives. |
| S8 | "Try again in a moment" stays in the form after the followed backup ended | low | left | Cosmetic; the next click clears it. |
| S9 | An older poll may answer after the start | low | left | Needs two answers out of order within a second; the page then says that the result is not known. |

## Design Notes

- Background job over a per-route longer limit: an exempted route would still need a longer wait in the page and would still be cut by a proxy (nginx answers 504 after 60 s by default) while the backup goes on; answering at once is honest behind any proxy.
- Identity, not position: the page compares the `at` that the start returned with the `at` of the last run once nothing runs. The run's moment is rounded to microseconds so the memory and the table give the same text.
- Decision to carry to the validated text (§8): a backup no longer holds the record of past backups (story 2.3 decisions list sessions and failed sign-ins only); "Back up now" answers at once (E02-REQ-36 "at once" still holds). Listed for the next text reconciliation (H3); ticket files are not edited by a build.

## Verification

**Commands:**
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` -- clean
- `cargo test -p steadyinvest-store --test backup`, `-p steadyinvest-services --test backups`, `-p steadyinvest-server --test http` -- pass (PostgreSQL at 127.0.0.1:55432)
- `cargo test --workspace` -- pass
- `cd web && npm run check && npm test` -- pass
- CI on the PR, including "Docker image and first day" -- green

**Manual checks:**
- Local `docker run` hangs (daemon stuck since the disk-full): browser and image tests run in CI only.

**Results (2026-12-18):** fmt and clippy `-D warnings` clean; `cargo test --workspace` green (57 binaries), then the services backups and server http tests again after the R1 patch; `npm run check` and `npm test` green; manuals built locally. PR #325: all five CI checks green, "Docker image and first day" (browser backups, failed backup, restore on a new installation) included.
