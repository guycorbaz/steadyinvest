---
title: "The proposed projection and the verdict bar"
type: feature
ticket: 5
created: '2026-12-18'
status: in-progress
baseline_revision: '96c64404fc24eb54d707d0093a09b4bce69fd59b'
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
- [ ] `crates/report/src/form.rs` -- high-EPS gate follows a judged growth -- an accepted growth must allow a full verdict.
- [ ] `crates/services/src/{studies.rs,form.rs}` -- verdict block, proposals, gap, stale price -- E03-REQ-68 to 82 data.
- [ ] `crates/services/src/{entry.rs,lib.rs}`, `crates/server/src/answers.rs` -- Accept -- E03-REQ-72.
- [ ] `crates/services/tests/projection.rs` -- matrix rows; INV-1 (reading writes nothing; only `accept` stores a proposal).
- [ ] `crates/services/tests/catalogue.rs`, `locales/*` -- zone names accepted, advice refused; new texts.
- [ ] `web/...` -- proposal + Accept + warnings + reason + gap beside the growth fields; `VerdictBar.svelte` sticky; hatch; polite announcement after a save (`announce()` seam for 3.6).
- [ ] `web/tests/browser/verdict.test.ts`, `docker/test-image.sh` -- browser rows (76, 77/78/81, 82) on the empty study `HAND.SW`, axe check.

**Acceptance Criteria:**
- WHEN a study is read, the server shall add no revision and store no proposed value (INV-1).
- WHILE every input of the verdict is ✓ and not stale and no value is proposed, the verdict bar shall show the full zone colour; otherwise it shall be hatched and say "Provisional" in text with the date of its data.
- The verdict bar shall stay in view while the study scrolls, and say no verb of advice in either language.

## Implementation Notes

## Plan Change Log

## Review Triage Log

## Design Notes

- Accept stores the proposal **as shown** (rounded to the display scale of a percentage, one decimal): what the member saw is what becomes their judgment, and typing the same number gives the same state. The server computes it again from the stored study; the page sends only the field name.
- A proposal is shown only while its growth judgment is empty; once set, section 1 still shows the line.
- Warnings: `fast_growth` on both growth lines ("Above 20 % a year"); `irregular` on the EPS line only (its text names earnings).
- Verdict integrity: `full` only for `Verdict::Full`; `Provisional` and `Withheld` both show hatched "Provisional", with reasons from the open gates (`missing`, `to_review`, `proposed`, `stale`) and `low_confidence`.
- Zone `Neutral` is named "hold zone" (screens §5). Hues: buy `#009E73`, hold `#E69F00` with dark ink, sell `#D55E00`, fill 15–18 % with a full-colour edge. "Forecast to review" and "Above the forecast high" carry no zone colour; the latter has a heavier border and a mark in text.
- Stale price: older than 7 calendar days by the UTC date of the services clock (epic Notes; same day basis as "Refresh price").

## Verification

**Commands:**
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target cargo test --workspace --locked` -- all pass, golden cases unchanged
- `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cd web && npm run check && npm test` -- pass
- `docker build -q -f docker/Dockerfile -t gcorbaz/steadyinvest:e3s5 . && STEADYINVEST_PORT=18235 docker/test-image.sh e3s5` -- "All checks passed", then remove the image
