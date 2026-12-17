---
epic: epic-club-installation
date: 2026-12-17
verdict: accepted-with-open-items
criteria: declared
headless: true
---

# Retrospective — A group runs its own installation

## Epic summary

- **Epic:** [epic-club-installation](epic-club-installation.md), resolved from the folder named in the invocation.
- **Tickets, in build order:** 2.1 server and sign-in (done), 2.2 members and e-mail (done), 2.3 backups and restore (done), 2.4 release and manuals (done). None at `built`, `pending_tickets` empty.
- **Trace:** 38 requirements declared, none uncovered, no dangling covers, no OKRs declared, invariants INV-4, INV-8, INV-9, INV-11. Report clean.
- **Ranges:** the four plans are stubs (frontmatter only, no `baseline_revision`), so each range comes from the merge on `main`'s first-parent history:

| Ticket | PR | Range | Commits | Lines added / deleted |
| --- | --- | --- | --- | --- |
| 2.1 | #306 | b7726b9..a341e3a | 9 | 44 494 / 37 503 (mostly the move of the crates to `crates/`) |
| 2.2 | #308 | 56daa9f..fee86cb | 6 | 4 115 / 497 |
| 2.3 | #309 | fee86cb..26b5491 | 6 | 2 144 / 110 |
| 2.4 | #310 | 26b5491..340c64e | 9 | 1 172 / 93 |

  Library updates (#307, a341e3a..56daa9f) belong to no ticket. The closing PR #311 (Synology section, ticket 2.4 marked done) is after the ranges.
- **Evidence available:** epic file, four story files, `git_evidence.py` per range, the release run, the owner's installation on the NAS (2026-12-17). **Missing:** plan contents (no frozen decisions, no review log in the plans); session logs were not read, so process lessons come from commits and the PR history only.

## Findings

### Aggregate views

- **Architecture delta — clean.** `sqlx` appears only in `crates/store/Cargo.toml`: the rule "only `store` speaks SQL" held across the four tickets.
- **Size growth — clean.** The largest files in `server`, `services` and `store` are `routes.rs` (562 lines), `backup.rs` (519) and `accounts.rs` (447). None is a god-class.
- **Duplication / pattern divergence:** not derived by script. Narrowed: no finding.
- **Spec reconciliation:** the Outcome says "with the administrator manual alone". The owner installed from files prepared by Claude, not from the manual (see Acceptance verdict). **Disposition:** accepted by the owner's decision of 2026-12-17.

### Cross-ticket review (one independent reviewer, boundaries between 2.1–2.4)

- **F1 — Restored backup history (minor, 2.3 × itself on a new machine).** `pg_dump` leaves out `sessions` and `sign_in_failures` ([backup.rs](../../../../crates/store/src/backup.rs) lines 218–219) but not `backup_runs`. `find_last_run` takes the newest of files, table and memory ([backups.rs](../../../../crates/services/src/backups.rs) lines 66–80). After a restore on a new machine, the nightly backup of that day can be skipped, and the page reports a last backup whose file is not in the folder. **Disposition:** defer. **Fix:** add `--exclude-table-data=public.backup_runs`.
- **F2 — "Back up now" limited to 30 s (minor, 2.1 × 2.3).** The `TimeoutLayer` of 2.1 ([routes.rs](../../../../crates/server/src/routes.rs) lines 42–43, 93–96) also covers `POST /app/backups`, which waits for `pg_dump`. A backup longer than 30 s shows an error while it succeeds. **Disposition:** defer; not met with today's sizes (11 KB). **Fix:** run the backup without that limit, or answer at once and show the result on the page.
- Checked and clean: coherence after a restore (sessions, setup code, SMTP password file bound to its settings), INV-9 in backups and logs, access levels on the three backup endpoints, `release.yml` repeating `ci.yml` before publishing, pre-releases never moving `latest`, manuals against the code.

### Found during the owner's installation

- **F3 — Setup code invisible on Synology (important for that platform).** `docker/compose.yaml` sets the `json-file` log driver (lines 27–29); Container Manager's Log tab then stays empty. **Disposition:** fixed in the manual by #311, section "On a Synology NAS". The compose file is unchanged, as `json-file` with rotation suits plain Linux.
- **F4 — Bind folder created beforehand.** On the NAS, `backups/` was created before the first start. **Disposition:** fixed in the manual by #311.

### Process

- **P1 — The owner caught a design inconsistency the reviews missed:** the SMTP password was in `.env` while all other e-mail settings were on the page (fixed in e62105d). **Lesson:** check each secret against the owner's question "where does the administrator type it?" when the story is written.
- **P2 — Conflict marks reached a branch** (7adb0fa removes them from `.gitignore`). **Lesson:** look for `<<<<<<<` before each commit after a rebase.
- **P3 — Plans left as stubs.** The four plans hold no decisions, review log or baseline, so this retro recovered the ranges from the merges. **Lesson:** record at least the baseline and the review outcome in the plan.

## Behavior verification

Exercised end to end, outside the tests:
- `docker/test-image.sh` on the image of each ticket: start, sign-in, members, backup, restore ("All checks passed").
- Release run of `v0.1.0-rc.1`: all jobs green; the image pulled anonymously from Docker Hub and started from the published files.
- Owner's installation on a Synology NAS behind Traefik: `/health` answers, first administrator created with the setup code, test e-mail received through the owner's SMTP server, a nightly backup written in `backups/`.

Not exercised: a restore on the NAS; a backup longer than 30 s (F2).

## Previous-retro follow-through

No retrospective file exists for the previous epic (`epic-method-rules`): nothing to follow through on.

## Action items

| # | Item | Owner | Kind |
| --- | --- | --- | --- |
| A1 | Leave `backup_runs` out of the backups (F1), with a test of a restore followed by the nightly check | Claude, in a later story | proposed remediation |
| A2 | Free "Back up now" from the 30 s limit (F2) | Claude, in a later story | proposed remediation |
| A3 | Record baseline and review outcome in each plan (P3) | Claude, from epic 3 on | process |
| A4 | Ask "where does the administrator type it?" for every secret when writing stories (P1); first case: the EODHD key | Claude with the owner, before epic 3 | process |

## Decision records

The plans hold no frozen decisions. Candidate from the commits: "the SMTP password lives in a file of the private volume, bound to host, port, encryption and user" (e62105d, E02-REQ-22, INV-9). It is already recorded in the shared architecture (AD-17), so no new record is proposed.

## Acceptance verdict

**accepted-with-open-items** (criteria declared).

- Image from Docker Hub starts, first administrator signs in: met (release run, NAS).
- Three access levels see only their actions, in English and French: met by the browser and server tests of 2.2.
- A backup restores on an empty machine, repeated at each release: met by `test-image.sh`, run by `release.yml`.
- A test e-mail leaves through the configured SMTP server: met twice, by the owner.
- A version tag produces the public image and the release with the PDFs: met (`v0.1.0-rc.1`).
- Outcome "with the administrator manual alone": not demonstrated as written; the owner accepted the NAS installation as the final test on 2026-12-17.
- Open items: F1, F2 (minor, deferred).

## Open questions

- Should the compose file drop the `json-file` log driver for all platforms instead of the manual explaining it for Synology (F3)?

## Assumptions

- Headless run: the epic came from the folder in the invocation; no ticket was unfinished.
- The verdict is the machine's; the owner's decision covers only the Outcome wording.
- F1 and F2 were confirmed by reading the cited source, not by running them.
- Action items A1–A4 are proposals; none is applied.
