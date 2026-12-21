---
title: "Buttons say whether they act, and the pages say what an update did"
type: feature
ticket: 10
created: '2026-12-21'
status: built
baseline_revision: '3535ec080675d50fa4e9bc60138af117b682daab'
route: full
route_source: auto
risk: medium
review: none
review_source: pinned
lenses_ran: []
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E04-REQ-110, E04-REQ-111, E04-REQ-112, E04-REQ-113, E04-REQ-114, E04-REQ-115, E04-REQ-116, E04-REQ-117, E04-REQ-118, E04-REQ-119, E04-REQ-120, E04-REQ-121; INV-1, INV-8

**Problem:** In 0.1.0-rc.2 an inactive button is only 60 % opaque and an outlined one barely shows; an update asked with the budget spent starts a run that stops at once; the watchlist says nothing of the run it started; the backup message has no link. Two leftovers of the review of story 8 leave a restated TTM out after a confirmation and date a split by the wrong revision's decision.

**Approach:** Two shared button classes and a `Button` component (reason beside, working label, `aria-disabled`, guarded click); a server check before the run is created; a shared follow loop used by the provider page and the watchlist; the backup message links the file whose moment is the backup's.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-8 (Neutral wording). Every visible string in both catalogues; both manuals updated. No request to EODHD; every `Services::new` names the stand-in or `http://127.0.0.1:9`. Permission is checked before the budget, so that a refusal never tells a member more than their level allows.

**Never:** change the scheduled run (E04-REQ-116) or the per-request budget check; a member lane beside a long run (epic follow-up); dark mode; link-styled buttons (blocker list, disclosures, icons) keep their look.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E04-REQ-111 | Nothing ticked | admin on watchlist | "Update the selection" `aria-disabled`, reason beside | click does nothing |
| E04-REQ-113 | Line update going | click "Update" | label "Update in progress…"; other lines inactive with reason | second click ignored |
| E04-REQ-115 | used ≥ budget | all / selection / one / refresh | 409 `daily_budget_reached` {used, budget}; no run row | text under the button |
| E04-REQ-115 | read-only, budget spent | one | `forbidden` | no run |
| E04-REQ-116 | scheduled, budget spent | scheduler | run recorded, stop `budget_reached` | logged |
| E04-REQ-117 | selection or all from watchlist | run ends | "N securities updated" or "Stopped: <cause>"; lines read again | failed reads: as the provider page |
| E04-REQ-118 | studies member | watchlist; POST /provider/run | no button; `forbidden` | — |
| E04-REQ-119 | backup made | listed file of that moment | message with link | file not listed: message without link |
| E04-REQ-120 | TTM restated before confirmation | confirm, same TTM fetched | a revision seen at the confirmation; view shows TTM | — |
| E04-REQ-121 | decision on another same-date same-ratio revision | `decided_splits` | latest decision's moment | — |

</frozen-after-approval>

## Code Map

- `crates/store/src/splits.rs` -- `judge` (`alike`: latest decision of same date and ratio), `decided_splits` (reads `e.decision`: fix), `confirm_split_with` (after the statements: re-record an equal TTM).
- `crates/store/src/securities.rs` -- `add_facts` drops equal values; keep it, add a narrow helper for the TTM.
- `crates/services/src/rescale.rs` -- `trailing_on_new_shares`: a TTM seen after the split day and before the confirmation is left out; unchanged.
- `crates/services/src/updates.rs` -- `start_update`, `update_selection`, `update_one`/`update_security` (Refresh price goes through it): check the day's calls before `start_run`; `store.day_of_calls(day, DEFAULT_DAILY_BUDGET)` gives used/budget; `calls::provider_day`.
- `crates/services/src/lib.rs`, `crates/server/src/answers.rs` -- new `Refusal::DailyBudgetReached { used, budget }` → 409 `daily_budget_reached`.
- `web/src/app.css` -- `.button`, `.button-filled`, inactive and pressed states; base pointer cursor.
- `web/src/lib/Button.svelte` (new) -- label, reason, working, guarded click.
- `web/src/lib/Form.svelte` -- working label, optional reason, answer under the button.
- `web/src/lib/follow.ts` (new) -- the follow loop of the provider page, and the outcome of a run in words.
- `web/src/routes/provider/+page.svelte`, `watchlist/+page.svelte`, `backups/+page.svelte`, `studies/[id]/+page.svelte`, `studies/[id]/{Notes,NewData,History,…}.svelte`, `lib/WaitingSplits.svelte` -- button sites.
- `locales/{en,fr}/app.ftl` -- reasons, working labels, `error-daily-budget-reached`, outcome texts.
- `docs/manual/{user,administrator}-manual.tex` -- buttons, budget refusal, watchlist outcome, "Update all".
- Tests: `crates/store/tests/splits.rs` or `crates/services/tests/confirm.rs` (leftovers), `crates/services/tests/updates.rs`, `crates/server/tests/http.rs`, `web/tests/unit/texts.test.ts`, `web/tests/browser/{updates,backups}.test.ts`.

## Tasks & Acceptance

**Execution:**
- [x] `crates/store/src/splits.rs` -- `latest_decision` shared by `judge` and `decided_splits`; equal TTM recorded at confirmation; tests -- leftovers b and a (first commit).
- [x] `crates/services/src/updates.rs`, `lib.rs`, `server/src/answers.rs` -- budget refusal before the run; services and http tests, levels first.
- [x] `web/src/app.css`, `lib/Button.svelte`, `lib/Form.svelte` -- the button style.
- [x] Every button site -- shared classes; inactive ones through `Button` with a reason; working labels.
- [x] `lib/follow.ts`, provider and watchlist pages -- shared follow loop; watchlist outcome and "Update all".
- [x] `backups/+page.svelte` -- link in the message.
- [x] catalogues, manuals, browser tests.

**Acceptance Criteria:**
- WHEN the full Rust suite, `npm run check` and `npm test` run, they shall pass; CI's image test shall pass.

## Implementation Notes

- Implemented directly in the lead's session, not by a coding subagent: the machine rules of the run (one cargo command at a time, the shared target, the test database) had to hold for every command.
- Leftover a: `securities::see_trailing_again`, called by `confirm_split_with` after the statements, adds a revision of a trailing EPS equal to the latest one but seen before now. Trailing EPS is no yearly kind, so the revision opens no review. Test: `confirm.rs`, `a_restated_trailing_eps_stored_before_the_confirmation_reads_after_it` (fails without the fix).
- Leftover b: `latest_decision` serves `judge` and `decided_splits`. Test: `store/tests/splits.rs`, `a_split_in_use_takes_the_latest_decision_of_its_ratio` (fails without the fix).
- Budget: `Refusal::DailyBudgetReached { used, budget }` → 409 `daily_budget_reached`; checked in `start_update`, `update_selection` (after the selection is checked) and `update_security` (one and "Refresh price"), after the level, before `start_run`. Not in `start_run`: the scheduled run keeps its behaviour (test in `schedule.rs`). The page writes the two counts in the member's number format (`Refusal.text`, `COUNTS`).
- Buttons: `.button` and `.button-filled` in `app.css`; `Button.svelte` for every button that can be inactive or working; `Form.svelte` uses it, takes `working` and `reason`, and puts its answer under the button. Contrast (light): primary on white 8.7:1, on hover 7.2:1, pressed 6.1:1; white on primary 8.7:1, on primary-dark 10.4:1; inactive ink on its grey 7.0:1. Buttons that can be inactive, with their reason: watchlist selection (nothing ticked / an update in progress), "Update all", each line's "Update"; "Update now" (an update in progress, whoever started it); "Back up now" (a backup in progress); the split question's "Cancel" (waiting for the server) and decision (the splits changed); notes "Correct" and "Withdraw" (waiting for the server); "Edit" (held by another member); "Validate" (blockers listed beside); "Refresh price" (the other one works). "Apply" of new data keeps its one reason above the lines, named by each button (`aria-describedby`), as before. Link-styled buttons (blockers, disclosures, menus, cells) keep their look.
- "Edit" held by another member now says its short reason beside it, then the holder band (`aria-describedby` names both): the owner's request for a reason beside every inactive button overrides "said once" of UX review 2026-12-18, item 7. `shared.test.ts` follows.
- A form keeps one alert, under its button, for the notice before sending and the answer after (two alerts broke pages that read their alert, in `first-day.test.ts`).
- Working labels: updates "Update in progress…", backup "Backup in progress…", PDF "Download in progress…", other forms "In progress…".
- `follow.ts` holds the follow loop of the provider page, now used by the provider page and the watchlist, and the outcome texts. The watchlist follows the run it started through `readRuns` (administrators only, as its buttons). `watchlist-selection-started` is gone: the page now says the outcome itself.
- Refusals of an update stand under their button: watchlist runs under the two buttons, a line's under the line (card and table row), "Refresh price" under the one chosen, forms under their button.
- Browser tests: `updates.test.ts` (inactive look, reason, cursor, a forced click that does nothing, working label, the run-going refusal now from a second page because the first page's line buttons are inactive, the outcome, "Update all" hidden from Gina); `failures.test.ts` (budget set to the calls used plus one so that the run starts and stops, then the refusal at once on "Update now", "Update all securities" and a line; `afterEach` restores the budget and French); `backups.test.ts` (the link of the message downloads the backup listed as requested). Not run locally: the image test needs a release build in Docker; CI runs it.

## Design Notes

- Inactive colours: background `#cbd5e1`, text `#334155`, border `#94a3b8`; outlined: white, primary border and text, hover `#dbeafe`, pressed `#bfdbfe` with an inset shadow; filled: primary, hover primary-dark, pressed `#172554`. Contrast checked in Implementation Notes.
- Repeated class strings are consolidated into the two classes: the owner asked for one style, and a string repeated at sixty sites is how it drifted.

## Verification

**Commands:**
- `cargo test -p steadyinvest-store --test splits -- --test-threads=4`; `cargo test -p steadyinvest-services --test confirm --test updates -- --test-threads=4`; `cargo test -p steadyinvest-server --test http -- --test-threads=4` -- pass
- `cd web && npm run check && npm test` -- pass
- full `cargo test --all -- --test-threads=4`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo fmt --all --check` -- pass

## Review pass 1 (independent reviews of #336 at c4461f9)

- Important, fixed: `see_trailing_again` recorded again an equal trailing EPS whose latest revision was seen on or before the split day, so an unrestated value read as on the new shares, undivided. It now takes the split day and records again only a revision seen after it. Test: `confirm.rs::an_unrestated_trailing_eps_seen_before_the_split_day_stays_divided` (fails without the fix: 11.396 against 5.698).
- `error-daily-budget-reached`: "No update by hand before 00:00 UTC, unless an administrator raises the budget" (EN/FR); the scheduled run still starts.
- Watchlist: an update going that the page did not start (schedule, another administrator) makes its update buttons inactive, read from the runs when the page opens and while it follows one, administrators only (the runs are theirs; a studies member's line is refused by the server, with the run named). Browser test: a second Anna page sees the buttons inactive, then active once the run ended.
- A run no longer in the log: "The update has ended." with a link to the Data provider page.
- `updates.test.ts`: forced clicks on inactive and working buttons are proven to send no start request (counted with `page.on('request')`); the "covered" refusal is now checked from Gina's page.
- `failures.test.ts`: near 00:00 UTC the test waits for the new day before reading the calls, so the budget of used + 1 holds whatever the hour.
- Screens document: the single button style, the watchlist outcome and the reason beside « Edit » (overriding "said once" of 2026-12-18) recorded in §3 and §4.
