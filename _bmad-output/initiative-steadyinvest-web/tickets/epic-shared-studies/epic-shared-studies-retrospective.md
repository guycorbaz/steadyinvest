---
epic: epic-shared-studies
date: 2026-12-18
verdict: accepted-with-open-items
criteria: declared
headless: true
---

# Retrospective — Members study stocks together

## Epic summary

- **Epic:** [epic-shared-studies](epic-shared-studies.md), resolved from the folder named in the invocation.
- **Tickets, in build order:** all nine at `done`; none at `built`; `pending_tickets` empty.

| Ref | Story | PR | Range (plan baseline → next baseline) | Commits | Lines + / − |
| --- | --- | --- | --- | --- | --- |
| 3.1 | Provider key, fetch and watchlist | #313 | 85b1b58..e792cb0 | 14 | 2 818 / 104 |
| 3.2 | Create and read a study | #314 | e792cb0..47deec7 | 15 | 4 206 / 215 |
| 3.3 | Enter figures and judgments | #315 | 47deec7..09eaaaf | 15 | 3 741 / 123 |
| 3.4 | One editor at a time | #316 | 09eaaaf..96c6440 | 13 | 2 092 / 155 |
| 3.5 | Proposed projection and verdict bar | #317 | 96c6440..3e61131 | 10 | 1 596 / 75 |
| 3.6 | Semi-log chart | #318 | 3e61131..6aff63b | 9 | 1 995 / 77 |
| 3.7 | Validate and compare | #319 | 6aff63b..339e473 | 18 | 3 177 / 222 |
| 3.8 | Notes, concerns and history | #320 | 339e473..c2c17cd | 14 | 2 720 / 117 |
| 3.9 | Study PDF | #321 | c2c17cd..b3dda74 | 7 | 3 140 / 6 907 (desktop report modules removed) |
| — | Ergonomics pass on the built screens | #322 | b3dda74..724b91f (inferred: to HEAD) | 9 | 1 040 / 279 |

  Every baseline is on `main`'s first-parent history; each range holds one measured merge (`merge_count` = `merges_measured` = 1). The screens and slicing PR #312 is the first baseline, so it is outside the ranges.
- **Trace:** 122 requirements (E03-REQ-01 to 122) declared and covered, no dangling covers, no covers drift, no OKRs declared, invariants INV-1, 2, 3, 4, 5, 8, 9. Every plan links its ticket. `tickets.py status` reports one problem: [ux-pass-epic3-plan.md](tickets/ux-pass-epic3-plan.md) names no ticket and is skipped (see P4).
- **Evidence read:** the epic file, nine story files, ten plans (frozen intent, Implementation Notes, Review Triage Logs, Design Notes, Verification), `git_evidence.py` per range, `gh pr view` for #312–#322 (CI rollup), [deferred-work.md](../../../initiative-steadyinvest/deferred-work.md), the [screens document](../../screens-steadyinvest-web/screens-steadyinvest-web.md), the [epic-2 retrospective](../epic-club-installation/epic-club-installation-retrospective.md), and one independent cross-ticket review (read only).
- **Missing:** session logs were not read; process lessons come from the plans, the commits and the lead's account of the run. The disk-full event and the Docker daemon stop are recorded in the tree only in part (P2).

## Findings

### Aggregate views

- **Architecture delta — clean.** `sqlx` is a dependency of `crates/store/Cargo.toml` only, and no `sqlx::` use exists outside `crates/store`. `report` stays free of Fluent through the `Words` trait ([story 3.9 plan](tickets/story-a-member-exports-the-study-as-a-pdf-in-their-language-plan.md), Design Notes).
- **G1 — The study page grew to 2 116 lines (minor).** `web/src/routes/studies/[id]/+page.svelte` did not exist at 85b1b58; it now holds 2 116 lines and 63 functions: lock poll and epochs (3.4), save queue (3.3), preview flight (3.6), bands, blockers, phone layout. Seven of the nine stories and the ergonomics pass added to it. Sibling components exist (`VerdictBar`, `GrowthChart`, `History`, `Notes`…), but the lock and save state machine stays in the page. Other large new files: `crates/report/src/study.rs` (1 512), `crates/store/src/studies.rs` (1 277), `crates/server/src/routes.rs` (1 107; routing only). **Disposition:** defer. **Prevention:** before epic 4 adds parked facts to this page, move the lock/poll state and the save queue into a module of their own.
- **Duplication — two notions of a stale price.** `services::studies::PRICE_STALE_DAYS` (7 calendar days, UTC) beside `report::price_age` (trading days, owner's zone). Already recorded in deferred-work (story 3.5, R3). **Disposition:** defer to epic-automatic-data.
- **Duplication — UTC day in four places.** `services/src/backups.rs:25`, `services/src/pdf.rs:15` (`utc_day`), the typed price and "Refresh price" each take the UTC day. Recorded twice in deferred-work (stories 3.3 and 3.9). **Disposition:** defer to the installation time zone setting; one helper when it lands.
- **Spec reconciliation:**
  - **S1 — E03-REQ-116 and E03-REQ-53 no longer match the built screens** (PDF link on a phone; the disabled "Edit" takes the holder band as its description). Recorded in deferred-work by the ergonomics pass. **Disposition:** reconcile the texts (owner validates requirement texts).
  - **S2 — E03-REQ-67 (undo) built in 3.3, not 3.4** ([story 3.3 plan](tickets/story-a-member-enters-figures-and-judgments-plan.md), Implementation Notes). Accepted deviation; covered and tested.
  - **S3 — Added behaviour nobody specified, each recorded as a lead decision on the mandate:** a ✓ cell is protected (`checked_cell`, 3.3); `already_validated` and `not_full` blockers (3.7); `currency` blocker (3.7); "Correct" once, own note only (3.8); Accept stores the value as shown, one decimal (3.5); drags store once, via a preview endpoint (3.6). All are written in the plans and the screens document. **Disposition:** accept, subject to the owner's review (see Open questions).

### Cross-ticket review (one independent reviewer, read only)

Checked and clean, with sources in the reviewer's report: INV-3 — every write (entry, typed price, Accept, undo, validation) goes through `Store::add_entry` (`crates/store/src/studies.rs:722-735`): security lock, idle release, holder + token, version, in one transaction; undo stays inside the open session and never takes a validation; E03-REQ-102 uses one rule (`ValidationView::of_judgment`) for the list, the page, the history and the PDF; notes have no UPDATE/DELETE right and the rights test tries both tables; INV-9 — no `Debug` on the key types, errors pass through `without_key`; INV-5 — no float on money paths (floats only in PDF layout and axis ticks).

- **F1 — Validation reads the price outside the write transaction (minor).** `validate` (`crates/services/src/validation.rs:295`) computes the frozen verdict from `stored_study` before `add_entry`. "Refresh price" (`crates/services/src/studies.rs:644`) adds a fact but no revision, so it does not move the version. A refresh by another member between the read and the commit is not seen: the frozen verdict keeps a consistent but not the newest price. **Disposition:** defer (narrow window; snapshot is coherent). **Fix if wanted:** re-read the latest price inside the transaction, or refuse when a newer price fact exists.
- **F2 — `STEADYINVEST_EODHD_ADDRESS` sends the key to another address (minor, by design).** `crates/server/src/settings.rs:156`, warning at `crates/server/src/main.rs:127`. Used by the image tests' stand-in. INV-9 holds (no database, log or backup), but one operating setting can send the key off the machine. **Disposition:** accept; the owner may want it named in the administrator manual.

### Process

- **P1 — Builders reviewed themselves in 3.5–3.8.** The quick lens of 3.1–3.4 and 3.9 ran in a context-free reviewer; in 3.5–3.8 it ran as a self-review by the implementing agent, because the lead's brief forbade sub-subagents (plans 3.5, 3.6: "the lead's rule for this run: no sub-subagent"; 3.7, 3.8: "the coordinator's brief forbade sub-subagents"). The lead's independent review then found one high-severity defect in each of 3.5 (R1: Full verdict without a forecast high, freezable) and 3.6 (R1: a click stored a judgment without a move, INV-1) that the self-reviews missed. **Lesson:** the lead's independent review was the gate that worked; keep it mandatory per PR, and allow the builder one context-free reviewer or state in the brief that the self-review is not a review.
- **P2 — Machine incidents are only partly on record.** The lead reports that the disk reached 0 B on 2026-12-18 (shared Rust target, Docker cache), that 28 GB of regenerable cache was freed, and that builders then used `CARGO_INCREMENTAL=0`. In the tree, only the ergonomics plan's commands show `CARGO_INCREMENTAL=0`; no plan names the disk event. The Docker daemon stop is recorded in [story 3.9 plan](tickets/story-a-member-exports-the-study-as-a-pdf-in-their-language-plan.md) (Implementation Notes): `docker run` hung, `docker/test-image.sh` not run, backup test 408. The daemon was not restarted, to spare the owner's other containers. Consequence: for 3.9 and #322 the image test and the backup tests ran only in CI ("Docker image and first day" green on #321 and #322). On 2026-12-18 at this retro the disk holds 79 GB free of 915 GB (91 % used). **Lesson:** a lead running unattended needs a disk floor check before each build, and an incident line in the plan of the story it hit.
- **P3 — A2 bit again under load.** [Story 3.8 plan](tickets/story-members-add-notes-and-concerns-and-read-the-history-plan.md), Verification: `an_administrator_makes_and_downloads_a_backup` answered 408 while another project's build loaded the machine (`pg_dump` past the 30 s limit), and passed alone (1.9 s). The 3.9 failure had another cause (Docker). The 30 s limit (`REQUEST_WAIT`, `crates/server/src/routes.rs:45`, layer at 120) still covers `POST /app/backups`. **Lesson:** the deferral was cheap until the test began to flake; fix it now (A1 below).
- **P4 — The ergonomics pass is outside the ticket tree.** [ux-pass-epic3-plan.md](tickets/ux-pass-epic3-plan.md) has `ticket: ''` and `status: built` although #322 is merged; `tickets.py status` skips it. Its Design Notes also say a `ResizeObserver` and a 0.5rem margin, while its Implementation Notes and the code use `bind:offsetHeight` and 0.75rem (`web/src/app.css:34`, `+page.svelte:589`). **Lesson:** a pass that lands code gets a ticket, or its plan is marked done; Design Notes follow the as-built.
- **P5 — CI and merges.** Every PR #312–#322 merged with all five CI checks green (Quality, Web application, Docker image and first day, Manuals, License audit), each after the lead's recorded independent review. GitHub shows no formal review objects: the reviews live in the plans' Review Triage Logs. One CI flake (#315, `password authentication failed`) was diagnosed and fixed in test setup by 3.4 (`TestDatabase::shared_store()`).
- **P6 — What worked.** Plans carry baselines, frozen intent, triage tables and verification records for every story (epic-2 P3 fixed). The deferred-work file was used as a live hand-off between stories: four items opened by one story were closed by a later one, with the closing story named. The ergonomics pass on screenshots found real defects and kept owner choices out of scope ("For the owner" items moved to deferred-work).

## Behavior verification

Not exercised by this retrospective: the Docker daemon starts no new container and a local server build would compete for the shared target. What exists:
- Each story's browser tests through `docker/test-image.sh` locally for 3.1–3.8 (plans' Verification records), and the CI "Docker image and first day" job on every PR, 3.9 and #322 included.
- The owner step of 3.1, done by the lead on a throwaway installation with the real key: NESN.SW fetched (222 facts), followed, kept after a restart; the key absent from the pg_dump, the logs and the nightly backup.
- Not exercised anywhere: one real EODHD company taken from fetch through entry, validation and PDF by a single user. The browser tests validate a hand-typed study (`web/tests/browser/validation.test.ts`, "Example Hand AG") and fetch through a stand-in; the PDF is downloaded by a read-only member (`notes.test.ts:165`).

## Previous-retro follow-through

From the [epic-2 retrospective](../epic-club-installation/epic-club-installation-retrospective.md), Action items:

- **A1 — Leave `backup_runs` out of the backups, with a restore-then-nightly test (Claude, later story).** Not landed: `crates/store/src/backup.rs:218-219` still excludes only `sessions` and `sign_in_failures`; no commit in the range touches `backup.rs` or `services/src/backups.rs`; no issue filed.
- **A2 — Free "Back up now" from the 30 s limit (Claude, later story).** Not landed: `REQUEST_WAIT` 30 s, `routes.rs:45`, layer at 120, still covers the backup route; it caused the 408 of P3.
- **A3 — Record baseline and review outcome in each plan (Claude, from epic 3).** Landed: all ten plans carry `baseline_revision` and a Review Triage Log.
- **A4 — Ask "where does the administrator type it?" for every secret; first case the EODHD key (Claude with the owner, before epic 3).** Landed: epic Notes decision of 2026-12-17 and E03-REQ-01 to 03; the "Data provider" page writes `eodhd-key.json` in the private folder (story 3.1 plan).

## Action items

| # | Item | Owner | Kind |
| --- | --- | --- | --- |
| B1 | Land epic-2 A1 and A2 as one small story before epic 4: `--exclude-table-data=public.backup_runs` with a restore-then-nightly test; "Back up now" outside the 30 s layer (or answer at once and report on the page) | lead | proposed remediation (carried over) |
| B2 | Run the full owner test: one real company from fetch to validation and PDF, alone, then a second member reading and adding a note while the first edits | owner | verification of Done when 1–2 |
| B3 | Reconcile E03-REQ-116 and E03-REQ-53 with the built screens (deferred-work entry of the ergonomics pass) | owner decides wording, lead applies via the PO skill | spec reconciliation |
| B4 | Give the ergonomics pass a ticket or mark its plan done; correct its Design Notes (sticky offset) | lead | process / record |
| B5 | Before epic 4 adds to the study page, move the lock/poll state and the save queue out of `+page.svelte` (G1) | lead | proposed remediation |
| B6 | Builder briefs: keep the lead's independent review per PR mandatory; either allow one context-free reviewer or name the builder's own pass a self-check (P1) | lead | process |
| B7 | Unattended runs: check free disk before each build and record machine incidents (disk, Docker) in the plan of the story they hit (P2) | lead | process |
| B8 | Restart the Docker daemon when the owner's other containers allow it, then run `docker/test-image.sh` and the backup tests locally once on `main` | owner (restart), lead (tests) | verification gap |

## Decision records

Proposed (headless: none written):
- **Drags store once, through a side-effect-free preview endpoint** ([story 3.6 plan](tickets/story-a-member-moves-the-judgment-lines-on-the-semi-log-chart-plan.md), Design Notes; merge 0b82696). Hard to reverse (API shape), surprising without context, a real trade-off with INV-1. Governs E03-REQ-85 to 87.
- **Lock idle release recorded lazily under the security's advisory lock, no timer** ([story 3.4 plan](tickets/story-two-members-share-a-study-one-editor-at-a-time-plan.md), Design Notes; merge d67480e). Governs E03-REQ-57, INV-3.
- **Validated verdict figures rounded to 6 decimals in a separate `study_validations` history table** ([story 3.7 plan](tickets/story-a-member-validates-a-study-and-compares-with-the-validation-plan.md), Implementation and Design Notes; merge a5753a7). Governs E03-REQ-99, 100.

No `adr-*.md` exists for these; the arch spine (AD-8) covers the lock rule but not the lazy release.

## Acceptance verdict

**accepted-with-open-items** (machine verdict, declared criteria; no human decision yet).

- Requirements: 122 of 122 covered by tickets and plans; each plan's Verification record or review log names tests for its requirements. Invariants: INV-1, 3, 4, 5, 9 checked clean by the cross-ticket review; INV-8 through the catalogue wording test, extended for zone names (3.5) and PDF texts (3.9); INV-2 through the pinned facts (3.2) and the price/trailing-EPS exception.
- Done when:
  1. Single user, fetch to PDF, no group step — met in pieces (stand-in fetch, hand-typed validation, PDF download), never in one real run (B2).
  2. Second member reads and notes while one edits — met (`shared.test.ts`, `notes.test.ts`).
  3. Idle lock released, no confirmed entry lost — met (services `lock` tests, `entry.test.ts`).
  4. Each judgment shows facts, author, date — met (E03-REQ-50/51, `entry.test.ts` details).
  5. Study and watchlist survive a restart — met (restart tests in `services/tests/studies.rs`, `provider.rs`, `entry.rs`; owner step of 3.1).
- Open items: B1 (A1/A2 carried over, A2 now flaking), B2, B3, B8, F1, G1, and the "For the owner" items in deferred-work.

## Open questions

- The owner reviews on return the decisions taken on the mandate (25 places marked "on the owner's mandate" or "lead mandate" across the epic, plans, screens document and deferred-work). Any reversal turns S3 items into change requests.
- Owner items from the ergonomics review (deferred-work): wording of a negative upside/downside ratio; one shared semi-log grid in the PDF chart; French number-format default; naming the author of the latest *counting* change rather than the latest revision.
- Is a narrow race on the price at validation (F1) worth a guard?
- Should the administrator manual name `STEADYINVEST_EODHD_ADDRESS` as a setting that sends the key elsewhere (F2)?
- PDF prints non-Latin-1 characters as « ? » (deferred-work, 3.9): is a Unicode font needed for the club's members?

## Assumptions

- Headless run: the epic came from the folder in the invocation; `pending_tickets` was empty.
- The last range (ergonomics pass) runs to HEAD 724b91f and is marked inferred; the pass has no ticket.
- The verdict is the machine's; no human decision.
- The disk-full event, the freed 28 GB and the decision not to restart Docker come from the lead's account given with the invocation; the tree confirms the Docker stop (3.9 plan) and `CARGO_INCREMENTAL=0` (ergonomics plan) only.
- F1 and F2 come from one independent reviewer and were checked against the cited lines (`validation.rs:295`, `studies.rs:644`, `settings.rs:156`, `main.rs:127`); not run.
- Behaviour was not exercised by this retrospective.
- Action items B1–B8 and the three decision records are proposals; none is applied.
