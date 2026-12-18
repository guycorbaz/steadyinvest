---
title: "The proposed projection and the verdict bar"
type: feature
ticket: 5
created: '2026-12-18'
status: built
baseline_revision: '96c64404fc24eb54d707d0093a09b4bce69fd59b'
route: full
route_source: auto
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-68, E03-REQ-69, E03-REQ-70, E03-REQ-71, E03-REQ-72, E03-REQ-73, E03-REQ-74, E03-REQ-75, E03-REQ-76, E03-REQ-77, E03-REQ-78, E03-REQ-79, E03-REQ-80, E03-REQ-81, E03-REQ-82; INV-1, INV-2, INV-5, INV-8; from deferred-work and story 3.2: zone names, held back because the wording test refused them.

**Problem:** The engine already fits the least-squares line, its warnings, the gap to the line, the zones and the integrity of the verdict, but the page shows none of it as such: no proposal to accept, no verdict in view, no sign that a verdict rests on unchecked, proposed or stale inputs.

**Approach:** `services` returns, from the one engine frame, the proposal of each growth judgment (growth, spread, warnings or the reason for no line), the gap, and a verdict block (position, ratio, projected return, integrity and its reasons, the price and whether it is stale). A new entry "accept" stores the proposal, as shown, as the caller's judgment with its basis. The page shows the proposal with "Accept" beside the growth fields and a sticky verdict bar in the Okabe-Ito hues, hatched with "Provisional" when the verdict is not full, and announces a recalculated verdict politely.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-2 (Accepted facts), INV-5 (Exact amounts), INV-8 (Neutral wording). The server calculates, the page shows (AD-10); the proposal is never stored unless the lock holder's command asks (AD-6). Engine results and golden cases unchanged. Every text in both catalogues; the wording test accepts the three zone names as names and still refuses advice. Saturated colour only on the three zones; never colour alone.

**Never:** the semi-log chart, dragging, the chart table, the drag-end announcement path (3.6, a seam only); validation, blockers, refusal of a proposed value, the validated state and its colour (3.7); notes, concerns, history (3.8); the zone of the studies list and watchlist (3.7, it is the zone of the last validation); a call to the real EODHD service.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-68, E03-REQ-69, INV-1 | No growth judgment | Study with ≥ 2 positive EPS years | `s1.eps_proposal.growth` e.g. `8.4`; the stored judgment stays empty, no revision added by reading | — |
| E03-REQ-70 | Fast growth | EPS +25 %/year | warnings contain `fast_growth`; entry still accepted | — |
| E03-REQ-71 | Irregular | EPS with spread 31 % | warnings contain `irregular`, spread given | — |
| E03-REQ-72, E03-REQ-73 | Accept, then type | `accept` EPS growth; then `judgment` 7 | Judgment = proposal as shown, basis = member, date, method; then 7 with a new basis | No line → `no_proposal`, nothing written |
| E03-REQ-74 | Exclude a year | Excluded year | New proposal from the remaining years | — |
| E03-REQ-75 | No line | One year kept | `eps_proposal` null, `eps_line.reason` shown beside the field | — |
| E03-REQ-76 | Gap | Latest EPS below the line | `s1.eps_gap` negative, shown "x % below the line" | Unknown → not shown |
| E03-REQ-77, E03-REQ-78, E03-REQ-81 | Verdict bar | Price in each zone; ratio without downside; unknown ratio | `buy`/`hold`/`sell` named as "buy zone"…; "∞"; "—" | No figures → bar says the figures are unavailable |
| E03-REQ-79, E03-REQ-80 | Outside the range | Price < low; price > high | `forecast_to_review` with no zone colour; `above_forecast_high` as a signal | — |
| E03-REQ-82 | Provisional | A cell to review; a proposed high EPS; price 8 days old | `integrity: provisional` with reasons `to_review`, `proposed`, `stale`; hatched + "Provisional" + data date | Full only when every gate is ✓ and fresh |

</frozen-after-approval>

## Code Map

- `crates/core/src/ssg/{trend.rs,growth.rs,types.rs}` -- `TrendLine` (growth, spread, `warnings()`), `GrowthOutputs.eps_gap_pct`, `EstimateSource::Proposed`, `PricePosition`, `Zone`, `UpsideDownside`: reuse, do not change.
- `crates/core/src/verdict/mod.rs` -- `StudySnapshot::verdict()` (`Full`/`Provisional`/`Withheld`, `open_gates()`, `low_confidence()`): the integrity source.
- `crates/report/src/form.rs` -- `to_input_gates`: the high-EPS gate reads `estimated_high_eps` only, so a judged growth leaves it `Missing` and the verdict never full; fix to `estimated_high_eps.or(projected_eps_growth_pct)`, with a unit test.
- `crates/services/src/studies.rs` -- `figures()` returns only outputs: return the frame's outputs and verdict; `market_facts()` marks the price `aged` when older than 7 calendar days (services clock); `StudyView` gains the verdict and price staleness.
- `crates/services/src/form.rs` -- JSON: `s1.{sales,eps}_proposal`, `s1.eps_gap`, `s4.high_eps_source`, top-level `verdict`, `price.stale`.
- `crates/services/src/entry.rs` -- `Entry::Accept { field }` (two growth fields), target `accept:<field>`, basis like a typed judgment; `crates/services/src/lib.rs` `Refusal::NoProposal`; `crates/server/src/answers.rs` code `no_proposal` 409.
- `crates/services/tests/catalogue.rs` -- strip zone names before the advice checks; cases.
- `crates/services/tests/projection.rs` (new) -- matrix rows over typed figures on empty studies, set clock.
- `web/src/lib/commands.ts`, `web/src/routes/studies/[id]/{+page.svelte,VerdictBar.svelte (new)}`, `locales/{en,fr}/app.ftl`, `web/tests/browser/verdict.test.ts` (new), `docker/test-image.sh`.

## Tasks & Acceptance

**Execution:**
- [x] `crates/report/src/form.rs` -- high-EPS gate follows a judged growth -- an accepted growth must allow a full verdict.
- [x] `crates/services/src/{studies.rs,form.rs}` -- verdict block, proposals, gap, stale price -- E03-REQ-68 to 82 data.
- [x] `crates/services/src/{entry.rs,lib.rs}`, `crates/server/src/answers.rs` -- Accept -- E03-REQ-72.
- [x] `crates/services/tests/projection.rs` -- matrix rows; INV-1 (reading writes nothing; only `accept` stores a proposal).
- [x] `crates/services/tests/catalogue.rs`, `locales/*` -- zone names accepted, advice refused; new texts.
- [x] `web/...` -- proposal + Accept + warnings + reason + gap beside the growth fields; `VerdictBar.svelte` sticky; hatch; polite announcement after a save (`announce()` seam for 3.6).
- [x] `web/tests/browser/verdict.test.ts`, `docker/test-image.sh` -- browser rows (76, 77/78/81, 82) on the empty study `HAND.SW`, axe check.

**Acceptance Criteria:**
- WHEN a study is read, the server shall add no revision and store no proposed value (INV-1).
- WHILE every input of the verdict is ✓ and not stale and no value is proposed, the verdict bar shall show the full zone colour; otherwise it shall be hatched and say "Provisional" in text with the date of its data.
- The verdict bar shall stay in view while the study scrolls, and say no verb of advice in either language.

## Implementation Notes

- Implemented directly in this session (the lead's rule: no subagent), commits per layer on `feat/proposed-projection-and-verdict-bar`.
- `report::form::to_input_gates`: the high-EPS gate reads `estimated_high_eps.or(projected_eps_growth_pct)`. Before, a judged growth left the gate `Missing`, so a study whose high estimate came from an accepted growth could never reach a full verdict. The engine and its golden cases are untouched; the report unit test `a_judged_growth_gives_the_high_estimate_its_gate` covers both sides.
- `services::studies`: `figures()` returns the outputs and the `Integrity` of the same frame (`Verdict::Full` or not, reasons from the open gates: `missing`, `to_review`, `proposed`, `stale`, `low_confidence`). `PRICE_STALE_DAYS = 7`: a price whose session is more than 7 calendar days before the UTC day of the services clock is marked `aged` on the read copy, so the engine's price gate is `Stale`.
- `services::form`: `s1.{sales,eps}_proposal` (growth as shown, spread, warnings; null once the judgment is set or without a line), `s1.eps_gap`, `s4.high_eps_source`, `price.stale`, and a top-level `verdict` (`position` buy/hold/sell/forecast_to_review/above_forecast_high, `ratio`, `return` = projected total return a year, `integrity`, `reasons`).
- `Entry::Accept { field }` for the two growth judgments: the server fits the line of the stored study again (excluded years left out) and stores its growth rounded to the display scale of a percentage (one decimal), with the member's basis; target `accept:<field>`. Without a line: `no_proposal` (409), nothing written.
- Wording test: the three zone names in each language are set aside as whole phrases before the advice checks; the same verbs elsewhere, and "signal d'achat", are still refused (new cases in `each_kind_of_problem_is_found`).
- Web: `#lib/verdict.ts` (words only, no calculation), `VerdictBar.svelte` in one sticky block with the holder's tools; Okabe-Ito hues in `app.css` as `--color-zone-*`, full fill at 17 % with a full-colour edge and dark ink, hatching otherwise; "Above the forecast high" has a double border, no zone colour. The proposal, Accept, warnings, the reason without a line and the gap sit in a row under each growth field. A polite live region (`#verdict-announced`) says the verdict when a saved entry or an undo changed it; `announce(before)` is the seam for the drag end of story 3.6.
- The existing `studies.test.ts` matched the header's price as a substring; the bar repeats it ("Cours 119.40 CHF du …"), so those three checks are now exact.
- Screens document: two lines under "Proposed projection" carry the decisions above (checklist §8). User manual: subsection "The proposed growth and the verdict bar".

- After the independent review of PR #317 (lead session): `report::form::build_frame` closes the high-estimate gate again (`Missing`) when the engine derives no high estimate although a growth is judged (a loss year kept, too few years after exclusions): never Full, never frozen. Same inputs, same digest; core untouched. Warnings are tested on the values as shown. Accept is refused (`no_proposal`) once the growth is judged. "Refresh price" announces a changed verdict. The hold edge is `#b37a00` (3.7:1 on white).

## Plan Change Log

## Review Triage Log

Lens `quick` run as a self-review by inspection of the diff since the baseline (the lead's rule for this run: no sub-subagent); an independent review is left to the lead. 5 findings: high 0, medium 1, low 3, false 1; 4 patched, 0 deferred.

| # | Finding | Verdict | Route | Evidence / handling |
|---|---------|---------|-------|---------------------|
| 1 | A judged EPS growth left the high-EPS gate `Missing`: an accepted proposal could never give a full verdict (E03-REQ-82, Verify line of the story) | medium | patch | Found while planning; `to_input_gates` fixed, report and services tests |
| 2 | The bar repeats the header's price, so `getByText('119.40 CHF du …')` of `studies.test.ts` found two elements | low | patch | Image test run 1 failed there; checks made exact; run 2 "All checks passed" |
| 3 | A live region shared with the judgment details could announce the details instead of the verdict | low | patch | Own region `#verdict-announced`; the browser test reads it |
| 4 | Decisions (accept as shown, judged growth opens the gate, withheld shown as provisional) only in the plan (checklist §8) | low | patch | Two lines in the screens document, "Proposed projection" |
| 5 | Accept could store a value the page never showed (rounding mismatch) | false | reject | Both the JSON and the stored value come from `form::proposed_growth`; services test compares them |

Independent review of PR #317 (lead session, 2026-12-18): 1 important, 5 minor; all fixed on the branch.

| # | Finding | Verdict | Route | Evidence / handling |
|---|---------|---------|-------|---------------------|
| R1 | A judged growth opened the high-EPS gate even when the EPS line fails: Full verdict without forecast high, and freezable | high | patch | `build_frame` rebuilds the snapshot with the gate `Missing` when `estimated_high_eps` is None; report test with a loss year kept (Withheld, `freeze` refused) and with too few kept years |
| R2 | "20.0 %" could stand beside "Above 20 % a year" | low | patch | Thresholds applied to the rounded growth and spread in `services::form::proposal` |
| R3 | Two notions of stale | low | defer | Documented in Design Notes and the manual; deferred-work.md entry for epic-automatic-data |
| R4 | No announcement after "Refresh price" | low | patch | `refresh()` calls `announce(before)` |
| R5 | Hold edge `#e69f00` 2.25:1 on white | low | patch | Edge `--color-zone-hold-edge: #b37a00` (3.7:1); fill unchanged |
| R6 | Accept accepted when the growth was already judged | low | patch | `no_proposal`; services test |

## Design Notes

- Accept stores the proposal **as shown** (rounded to the display scale of a percentage, one decimal): what the member saw is what becomes their judgment, and typing the same number gives the same state. The server computes it again from the stored study; the page sends only the field name.
- A proposal is shown only while its growth judgment is empty; once set, section 1 still shows the line.
- Warnings: `fast_growth` on both growth lines ("Above 20 % a year"); `irregular` on the EPS line only (its text names earnings).
- Verdict integrity: `full` only for `Verdict::Full`; `Provisional` and `Withheld` both show hatched "Provisional", with reasons from the open gates (`missing`, `to_review`, `proposed`, `stale`) and `low_confidence`.
- Zone `Neutral` is named "hold zone" (screens §5). Hues: buy `#009E73`, hold `#E69F00` with dark ink, sell `#D55E00`, fill 15–18 % with a full-colour edge. "Forecast to review" and "Above the forecast high" carry no zone colour; the latter has a heavier border and a mark in text.
- Stale price: older than 7 calendar days by the UTC date of the services clock (epic Notes; same day basis as "Refresh price"). This is not `report::price_age` (trading days, owner's time zone): two notions coexist until epic-automatic-data unifies them (deferred-work.md).

## Verification

**Verification record (2026-12-18):**
- `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cargo test --workspace --locked` -- all pass, golden cases unchanged (core untouched); new: services `projection` 5 (matrix rows 68–82, INV-1 revision list, 7 vs 8 days), report `a_judged_growth_gives_the_high_estimate_its_gate`, catalogue cases for zone names
- `npm run check` 0 warnings; `npm test` 15 pass (verdict words 4)
- `docker build … e3s5 && STEADYINVEST_PORT=18235 docker/test-image.sh e3s5` -- "All checks passed" with `verdict.test.ts` (five typed years, proposal and gap, Accept with details, six prices for each zone, ∞ and —, hatched "Provisoire" until every figure is checked, full colour after, polite announcement, no advice verb, bar in view after scrolling, axe twice); image removed. The browser cannot age a price (no clock setting in the image): the 8-day case is the services test. No EODHD request.

**Commands:**
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target cargo test --workspace --locked` -- all pass, golden cases unchanged
- `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cd web && npm run check && npm test` -- pass
- `docker build -q -f docker/Dockerfile -t gcorbaz/steadyinvest:e3s5 . && STEADYINVEST_PORT=18235 docker/test-image.sh e3s5` -- "All checks passed", then remove the image
