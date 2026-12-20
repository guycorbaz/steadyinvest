---
title: "An administrator turns on the nightly run in the installation's time zone"
type: feature
ticket: 3
created: '2026-12-20'
status: built
baseline_revision: 'bbf5692'
route: full
route_source: auto
risk: medium
review: quick
review_source: auto
lenses_ran: [self, independent x2]
review_loop_iteration: 3
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E04-REQ-33, E04-REQ-34, E04-REQ-35, E04-REQ-36, E04-REQ-37, E04-REQ-38, E04-REQ-100, E04-REQ-101; INV-1

**Problem:** A run starts only when an administrator chooses "Update now"; nothing keeps the data current overnight, and the server knows no time zone of its own.

**Approach:** An administrator saves an update time and the installation's time zone on "Data provider" (06:00 Europe/Zurich suggested). A task of the server asks every few seconds whether the update time of a day has arrived, and starts the same run as "Update now", kind "scheduled", at most once for each day of the zone. The page shows the time, the zone and the next run, or "Off".

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human). The scheduled run is the run of story 1: same one-run-at-a-time rule, pacer, budget, limit stop and log. Decisions about time are pure functions tested with a set clock; the loop that calls them is dumb. One helper gives a day and a due moment in the installation's zone.

**Never:** catch-up after a stopped server (story 5, E04-REQ-56); moving the typed price, "Refresh price", the PDF or the nightly backup to the zone (story 4, E04-REQ-39); a request to the real EODHD; real sleeps in tests.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E04-REQ-33 | Fresh installation | Clock moved across 24 hours | No run | — |
| E04-REQ-34, 38 | Turn on | No schedule saved | 06:00 and Europe/Zurich proposed; after saving, the next run shown | — |
| E04-REQ-35, 36 | Winter | Europe/Zurich 06:00; clock at 05:00 UTC | One scheduled run | — |
| E04-REQ-36 | Spring forward | 02:30 on the night clocks go forward | One run, at 03:30 local | — |
| E04-REQ-36 | Fall back | 02:30 on the night the hour repeats | One run, at the first 02:30 | — |
| E04-REQ-36 | Clock jumps back | After the day's run, clock set back an hour | No second run | — |
| E04-REQ-36 | Run going | "Update now" under way at the update time | Scheduled run starts after it ends, once | — |
| E04-REQ-37 | Turned off | Saved off before the update time | No run; page shows "Off" | — |
| E04-REQ-37 | Off during a run | Scheduled run going | It ends normally; no further run | — |
| E04-REQ-35 | Bad input | "25:00", "Mars/Olympus" | Nothing saved | `invalid_time`, `invalid_time_zone` |
| Levels | Studies member | Save a time | Refused | `not_allowed` |
| E04-REQ-100 | Run pause | A run of several securities; a member fetches meanwhile | Run requests ≥ 5 s apart; the member between two of them with 1 s | — |
| E04-REQ-100 | Saved pause | 12 s saved, restart; 0 or 61 | Next run waits 12 s, kept; out of range refused | `invalid_run_pause` |
| E04-REQ-101 | Length | Two securities, 5 s | "about 20 seconds" | — |

</frozen-after-approval>

## Code Map

- `crates/services/src/updates.rs` -- `start_run(kind, member)`, `RunKind`; the scheduled run passes through it.
- `crates/services/src/backups.rs` -- `last_due` (UTC 02:00): moves onto the shared helper, unchanged in behaviour.
- `crates/store/src/updates.rs` -- `JobStore::start_run`: the day served is written with the run, unique.
- `crates/store/src/rights.rs`, `tests/rights.rs` -- the new table is history for the application, refused to the job.
- `crates/server/src/{main.rs,routes.rs,answers.rs}`, `tests/http.rs` -- the loop beside `nightly_backups`; routes, codes, levels.
- `web/src/routes/provider/+page.svelte`, `web/src/lib/{commands,text.svelte}.ts`, `locales/*/app.ftl`, `docs/manual/administrator-manual.tex`, `web/tests/browser/updates.test.ts`.

## Tasks & Acceptance

**Execution:**
- [x] `Cargo.toml` -- jiff bundles the time zone database: the image has no tzdata.
- [x] `crates/store` -- migration `0012_schedule.sql` (`update_schedules`, `runs.scheduled_for` unique); read and save; rights of both roles.
- [x] `crates/services/src/days.rs` -- the zone of the installation, its day, and the due moment of a time on a day (pure).
- [x] `crates/services/src/schedule.rs` -- the schedule, its view with the next run, its save, and `scheduled_update` with its pure decision; tests with a set clock.
- [x] `crates/server` -- routes `GET/PUT /app/provider/schedule`, codes, the loop.
- [x] `web`, `locales`, `docs/manual` -- the section of the page, texts, manual, browser test.

**Acceptance Criteria:**
- WHEN the server stops at the update time, the run of that day shall not be started by this story, and nothing shall keep story 5 from starting it.

## Implementation Notes

- Built in one session without a human. Part A (leftovers of PR #327) is its own commit before this story; the run pause its own commit after it.
- Constructed, not recorded: no new fixture file; the schedule tests use the stand-in of `services/tests/common/eodhd.rs` and the set clock only.
- Review: the author's own pass only; no independent reviewer ran. CI and its image test are the outside check.

## Plan Change Log

- 2026-12-20, lead at the owner's request: the run pause (E04-REQ-100) and the estimated length of a run (E04-REQ-101) join this story, as their own commit. `Pacer::paced_after` lets a request ask a longer pause of its own and wait out of the turn; the run's meter gives it; `provider_run_pauses` keeps it.

## Review Triage Log

Pass 1, 2026-12-20: two independent reviews of PR #328 at ccfacab, items 1-14, each checked against the code before the fix.

1. Fixed (corrects decision A2). `judge` replaced every unlisted entry of the same ratio once another date was confirmed, also a genuine split years older, and also one a member kept: an old split would silently stop rebasing. Now only within 31 days (`MOVED_WITHIN_DAYS`) and only when not kept. Tests: years apart, the re-dated pair, a kept entry beside a confirmed one. Epic Notes, story 8 and the manual amended.
2. Recorded in story 5: a scheduled run that crashes or is stopped holds its day (`scheduled_for` unique), so that day is lost; the catch-up must key "served" on a finished run or insert its run without a day. Not built here.
3. Fixed. The due moment counted from the last save, so saving the same schedule again after today's time, while another run held the line, put today off to tomorrow. `SavedSchedule::changed_at` counts from the last change of the time or the zone. Test: saved again unchanged during a manual run, the day's run still starts.
4. Documented (manual, Design Notes): a large westward change of zone after the day's run can leave a day without a scheduled run, as the new zone's next day is already served.
5. Fixed. The pace interleaving test ran on two threads and relied on timing; it now runs on one thread, with the member queued on the turn while the run's first request waits on a gate.
6. Fixed. An unknown saved zone was logged every 15 s and made `today` fail. It is logged once per name, `today` counts in Europe/Zurich, and the page names the zone (`zone_known`). Test added.
7. Fixed. "Turn on" proposes the zone in force, not the suggestion; "Off" names the zone of the installation.
8. Fixed. "Turn on" moves the focus to the time field; "Turn off" to the status, which says "Off"; the message inside the removed form is dropped.
9. Fixed. A rejection refused with `split_in_use` reads the page again and disables "Reject", like `no_waiting_split`.
10. Fixed. A line handle that goes away while held or moved by keys tells the page (`onabandon`), which ends the hold and reads a split change it had put off.
11. Fixed. The provider page reads the runs and the schedule again every minute while open; fields being typed stay.
12. Fixed. One rounding: up to the minute, on the page and in the manual (fifty securities: about nine minutes).
13. Fixed. Waiting texts say "awaiting a decision" (page, tests, both manuals); `split-in-use` says the same in both languages without "a later version"; the time hint no longer says "next arrival".
14. Fixed. The image test checks the server's refusals as the page shows them (unknown zone, empty time, a pause of 0, with the browser's own check set aside), the schedule fields open at phone width, the focus moves, and the exact date of the next run.

Pass 2, 2026-12-20: re-review of PR #328 at 4585884 (the 2015/2027 finding closed).

1. Fixed. "Kept" is a decision taken while unlisted (doc comment, epic Notes, story 8). `Store::confirm_split` and `Services::confirm_split` refuse to confirm or keep an entry beside another of the same ratio within 31 days that is kept or confirmed and in use (`Confirmation::BesideAnother`, `Refusal::SplitBesideAnother {date, ratio}`, 409 `split_beside_another`). The kept case of the two-dates test asserts the refusal; the services test checks the refusal names the other entry. No route or page: story 8.
2. Fixed. A pace test catches the run in its pause (a clock whose sleep waits on a gate) and asserts the turn is free and the member goes before the run's next request.
3. Fixed. `next_run` gives today while today's run is due and not served, such as behind a run going.
4. Fixed. The provider page fills the key, the budget and the pause on a refresh when the first load failed.
5. Fixed. Manual and Design Notes: "Turn on" proposes 06:00 in the installation's zone, Europe/Zurich until one is saved.
6. Fixed. A line handle that goes away drops the moved value and the preview (`dropPreview`).
7. Fixed. The image test computes the expected date when the schedule is saved.

Pass 3, 2026-12-21: last check at 34a5ed5 found two ways to rebase twice, both through a member's confirmation. Fixed as an invariant of `judge` (lead rule 2026-12-21): same-ratio entries chained within 31 days form one group with at most one entry in use (latest member decision, else history); the others are replaced. The refusal stays only beside a standing member decision in use. Tests: relisted after the other date was confirmed; confirming beside history; keep then confirm refused; years apart both in use; a chain of three is one group.

## Design Notes

Choices made without a human (lead's mandate); the report names them.

- **One run for each day of the zone.** A scheduled run records the day of the zone it serves (`runs.scheduled_for`, unique). The run of a day is due at the update time of that day, taken as the first moment at or after it: on the night the clock goes forward, 02:30 is 03:30; on the night the hour repeats, the first 02:30. A clock that jumps back, a second tick, a changed time on a day already served: the day is served, no second run. A clock that jumps forward runs once, for the day it lands on.
- **A time applies from its next arrival.** The day's due moment must come after the schedule was saved and after the scheduler started watching: a time saved after it waits for the next day, and the page says so with the next run. A server that was stopped at the update time does not run on start; story 5 replaces "since the scheduler started" with "without a finished run" in the same pure decision.
- **A change of zone westward** across many hours after the day's run may find the new zone's next day already served: that day gets no scheduled run (review pass 1, documented in the manual).
- **Saved again unchanged**, a schedule keeps counting from its last change (`changed_at`), not from the new save.
- **A run going** (manual) at the update time: the scheduler tries again at each tick, until the day's run starts or the next day's time comes.
- **Off** writes a record without a time and keeps the zone. A run under way goes on to its end.
- **The zone** is saved with the schedule, Europe/Zurich until one is saved. "Turn on" proposes 06:00 in the installation's zone, Europe/Zurich until one is saved (E04-REQ-34), and the fields keep a saved schedule's values while it is on. The browser offers the names it knows; the server accepts only names of its bundled database. `days.rs` gives the day of the zone to story 4 (`Services::today`).
- **The nightly backup** keeps its own schedule (02:00 UTC), on the shared due helper; story 4 moves it to the zone.
- The loop asks every 15 s; a run starts within 15 s of its time.

## Verification

**Commands:**
- `cargo fmt --all --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all --locked` -- clean
- `cd web && npm run check && npm test` -- pass
- CI of the pull request, with the image test -- green
