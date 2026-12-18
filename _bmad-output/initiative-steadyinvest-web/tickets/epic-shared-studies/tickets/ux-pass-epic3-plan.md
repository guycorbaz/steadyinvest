---
title: 'Ergonomics pass on the built epic-3 screens'
type: feature
ticket: ''
created: '2026-12-18'
status: built
baseline_revision: 'b3dda74a6f293005770cf4d8ed3007d7f53cc069'
route: full
route_source: auto
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** UX review of the built epic-3 screens, 2026-12-18 (`scratchpad/screens/ux/UX-REVIEW.md`, « Suggestions to apply » 1–18 with the lead's adjustments); INV-8 (neutral wording).

**Problem:** The review of the built screens found a blocker item that names the wrong field, phone tables that overflow or cut columns, entry controls offered on a phone, the state of a changed study said three times, a lock-end warning that reads as information, unchecked figures hard to see, a flat 55-line history, a header that wraps in French, small targets, mixed date forms, confusing labels on the create form and a PDF whose hatching blurs its verdict text.

**Approach:** Apply the 18 suggestions in the pages, the catalogue and the PDF renderer, with no change to the method, the rights or the server's contract (one additive server input to the PDF only: the latest revision and the print day). The « For the owner » section is not applied: it goes to `deferred-work.md` as owner items.

**Success signal:** the after-screenshots at 1280 and 390 px show each item resolved, and the browser tests (updated and new) pass in CI.

## Boundaries & Constraints

**Always:** INV-8 — every new text in both catalogues, through the wording test. Rights unchanged. Keyboard and screen-reader behaviour at least as good: the Administration menu and the history groups are disclosures (`aria-expanded`, `aria-controls`, Escape closes the menu and gives focus back). Saturated colour stays on the three zones (screens §1): the warning uses the error palette plus a word and an icon, never colour alone. Absent stays absent (checklist §1).

**Never:** the owner items (negative ratio wording, PDF chart axes, French number-format default); any method rule; a new API field on the study; the real EODHD service or a real key.

**Decisions (lead mandate, this pass):** the « changed » state line reads « Validated by A on d1, last changed by B on d2 » (latest revision's author and day) on screen and in the PDF, and the integrity line no longer repeats « changed since the validation »; the header state tag stays (it is the only place a draft says « Draft » on wide screens), restyled as a filled tag; the « proposed » blocker names the judgment it leads to (projected EPS growth) and what it gives (estimated high EPS); the lock-end band counts down each second from the server's remaining time; unchecked cells (no tag) are tinted and underlined dotted, with a legend line; history groups runs of two or more consecutive checks by one member.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| UX-1 | Proposed blocker | estimated high EPS proposed | « Proposed value used: Projected earnings per share growth (gives Estimated high earnings per share) », leads to that field | — |
| UX-3 | Phone list | 390 px, studies and watchlist | cards, no horizontal scroll, zone visible | — |
| UX-6/16 | Changed study | validated by Anna, changed by Ben | one state line naming both, band kept; PDF says the same | no validation → no line |
| UX-8 | Lock end near | 100 s left | « ⚠ Attention: editing ends at hh:mm without more input (in 1 min 40 s) » | — |
| UX-10 | History | 42 checks by Anna in a row | one row « Anna checked 42 figures », expandable; filter keeps groups coherent | read failure says so |
| UX-12 | Admin menu | administrator | « Administration » button lists Accounts, E-mail, Backups, Data provider; other levels see no button | — |
| INV-8 | New texts | both catalogues | wording test green | — |

</frozen-after-approval>

## Code Map

- `web/src/routes/+layout.svelte` -- top bar: links; add the Administration disclosure (12).
- `web/src/routes/studies/+page.svelte`, `web/src/routes/watchlist/+page.svelte` -- tables; add `sm:hidden` cards, hide entry controls below sm, short dates (3, 4, 14).
- `web/src/routes/studies/new/+page.svelte` -- headings and labels (15).
- `web/src/routes/studies/[id]/+page.svelte` -- header (PDF on phone 18, state tag 6, typed price 17, holder text 7), lock bands (8), sticky block and `scroll-margin` (11), blocker panel (1, 2), concerns wrap (5), judgments targets (13), facts tint + legend (9).
- `web/src/routes/studies/[id]/VerdictBar.svelte`, `web/src/lib/verdict.ts` -- `integrityText`, `stateText`, `blockerItems`, `verdictSummary` (1, 6).
- `web/src/routes/studies/[id]/History.svelte` -- grouping, filter, validation highlight, focus+scroll (10).
- `web/src/routes/studies/[id]/Notes.svelte` -- checkbox target (13).
- `locales/{en,fr}/app.ftl`, `locales/{en,fr}/report.ftl` -- texts.
- `crates/report/src/study.rs` (`StudyState::Changed`, `StudyPdf`, `state_text`, `verdict`), `crates/report/src/pdf.rs` (`verdict_box` hatch strip, `finish` footer) -- (16).
- `crates/services/src/pdf.rs` -- pass the latest revision and today's UTC day.
- Tests: `web/tests/unit/verdict.test.ts`, `web/tests/browser/*.test.ts` (members, provider, backups, behind-https, restored, no-backup for the menu; shared, validation, notes, studies, verdict for changed texts), `crates/report` unit tests, `crates/services/tests/pdf.rs`.

## Tasks & Acceptance

**Execution:**
- [ ] `locales/*/app.ftl`, `report.ftl` -- new and changed texts, both languages.
- [ ] `web/src/lib/verdict.ts` + unit tests -- proposed blocker wording, state line with changer, integrity without the « changed » repeat.
- [ ] `+layout.svelte` -- Administration disclosure; tests that click admin links open it first.
- [ ] Lists -- phone cards, hidden entry controls, short dates.
- [ ] Study page, VerdictBar, History, Notes, new-study page -- items 1, 2, 5–11, 13, 15, 17, 18.
- [ ] `crates/report`, `crates/services/src/pdf.rs` -- changed state with both names, hatch strip, footer page x/y + print day + revision.
- [ ] Browser tests -- update the affected ones; add phone cards, Administration menu, grouped history, blocker names.
- [ ] Screens document, user and administrator manuals, deferred-work owner items.

**Acceptance Criteria:**
- WHEN a page is 390 px wide, the studies list and the watchlist shall not scroll sideways and shall show each line as a card with its zone.
- WHEN a member opens the Administration menu with the keyboard, the system shall expose `aria-expanded`, move through its links by Tab, and close on Escape with focus back on the button.
- WHEN the history holds consecutive checks by one member, the system shall show one expandable row with their count, and a filter shall show only judgments, notes or validations.
- WHEN the PDF of a changed study is printed, each page shall carry « Page x of y », the print day and the revision number.

## Implementation Notes

- All 18 suggestions applied as the review gives them, with the lead's adjustments: an unchecked figure is tinted with a dotted underline and a legend line, never « ? ».
- Sticky offset: Svelte's `bind:offsetHeight` on the sticky block writes `--sticky-height` (no `ResizeObserver` of our own); the panel's places use `scrollIntoView({ block: 'nearest' })` so that a place already in view does not move; an opened revision uses `block: 'start'`.
- Changed state: « Validated by A on d1, latest revision by B on d2 » — the author and day of the latest revision (review finding: « last changed by » would name a member who only checked a figure). The verdict summary read by the live region keeps the short « Changed since validation », so an entry of another member does not make it read an unchanged verdict again.
- History groups are counted as checks (« 42 checks by Anna »), not figures: a check cleared back to review is a check revision too.
- The PDF takes two additive inputs from the service: the latest revision number and the print day (UTC).
- `validation.test.ts` now waits until Gina's lock is given back before closing her page: `notes.test.ts` edits next and found the study still held.
- Local browser chain (first-day → notes) green on a fresh database, except the mail test of `members.test.ts`, which needs the docker mailbox (CI).

## Plan Change Log

## Review Triage Log

| # | Finding | Verdict | Route | Evidence / action |
|---|---------|---------|-------|-------------------|
| 1 | verdictSummary carries revision author/day, so the live region re-announces an unchanged verdict | medium | patch | `announce()` compares strings after each entry; the summary now appends `study-state-changed` only. |
| 2 | « last changed by » names the latest revision's author, which may be a check (not counted as a change) | medium | patch + defer | `of_judgment` ignores tags/price; wording made exact (« latest revision by »); naming the latest counting change deferred to the owner. |
| 3 | History group « checked N figures » counts revisions, clears included | low | patch | `entry.rs` makes a `tag:` revision for « to review » too; text now « N checks by A ». |
| 4 | « Judgments » filter hides undos of judgments | low | patch | undo keeps its target (`entry.rs`); `shows()` accepts `undo` with a judgment target. |
| 5 | E03-REQ-116 and E03-REQ-53 texts contradicted (PDF on a phone; reason by the band) | medium | defer | Owner-validated texts; reconciliation entry added to `deferred-work.md`. |
| 6 | Screens doc line « Colour (story 3.7…) » still cites « changed since the validation » as a reason | low | patch | Line rewritten to the built state line. |
| 7 | Countdown wording « (1 min 40 s left) » differs from the frozen matrix « (in 1 min 40 s) » | low | patch | Catalogue now « (in … min … s) » / « (dans … min … s) »; test updated. |
| 8 | `HATCH_STRIP` inherits an orphan doc line | low | patch | Orphan line removed. |

## Design Notes

Phone cards duplicate the list markup in a `sm:hidden` list beside the `max-sm:hidden` table: two small templates are clearer than one table restyled by CSS grid, and hidden copies leave the accessibility tree.

History groups: a run of ≥ 2 consecutive `tag:` revisions by one author becomes a group row whose button (`aria-expanded`, `aria-controls` = its own `<tbody>`) shows the members. A filter (radio group) applies before grouping.

Sticky offset: a `ResizeObserver` on the sticky block writes `--sticky-height` on the document; `main [id]` gets `scroll-margin-top: calc(var(--sticky-height) + 0.5rem)`; `goTo` and opening a revision focus with `preventScroll` then `scrollIntoView({ block: 'start' })`.

## Verification

**Commands:**
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target CARGO_INCREMENTAL=0 cargo fmt --all --check` -- clean
- `… cargo clippy --all-targets --all-features -- -D warnings` -- clean
- `… cargo test --all` (except docker-run tests: backups, provider_key) -- green
- `cd web && npm run check && npm test` -- green
- browser tests against a local server (cargo, throwaway database on 55432, stand-in process) -- the study suites green; CI runs all
- CI on the PR -- all checks green
