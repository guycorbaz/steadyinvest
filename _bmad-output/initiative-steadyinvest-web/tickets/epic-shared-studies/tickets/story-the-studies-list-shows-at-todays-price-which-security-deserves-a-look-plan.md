---
title: "The studies list shows, at today's price, which security deserves a look"
type: feature
ticket: '13'
created: '2026-12-21'
status: built
baseline_revision: '7bca9038d48bf8054812d61161fb5e000edcf839'
route: full
route_source: auto
risk: medium
review: none
review_source: pinned
lenses_ran: []
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/method/ssg-method-spec-v1.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-170, E03-REQ-171, E03-REQ-172, E03-REQ-173, E03-REQ-174, E03-REQ-175, E03-REQ-176, E03-REQ-177, E03-REQ-178, E03-REQ-179, E03-REQ-180, E03-REQ-181, E03-REQ-182, E03-REQ-183, E03-REQ-184, E03-REQ-185, E03-REQ-186; INV-1, INV-4, INV-8.

**Problem:** The list shows the zone and ratio kept at the validation's price, so a member cannot tell from it which security is interesting today; and a value typed by a member stays suspicious when a check still flags it.

**Approach:** One server function reads the latest validation (its judgments and pinned facts, through confirmed splits) at the latest known price with the engine; the list and the study page both show its zone, ratio and §5 total return, with the price date and « provisoire » when stale. The list gains the EPS-growth and total-return columns, sorting by every header (total return first), a clock for a stale price, « Modifiée par » with help, and glossary terms. Separately, the plausibility checks skip typed values.

## Boundaries & Constraints

**Always:** INV-1, INV-4 (the stored validation is read, never rewritten), INV-8 (catalogue texts, EN/FR, neutral; a zone is a name). The browser never computes a figure: it sorts the server's values. Every `Services::new` in tests has a stand-in address; no EODHD request.

**Never:** the watchlist zone (E03-REQ-13), the PDF content, the verdict bar's computation, the stale rule, the comparison rows; row colours.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-170 | validated, new price, later draft edit | validated at 100 (hold), price 60, low P/E edited | list zone at 60 with validated judgments | no frame or no price: « — » |
| E03-REQ-170 | never validated | draft | zone/ratio/growth/return null | — |
| E03-REQ-175 | total return | same price as engine | equals engine §5 (`projected_total_annualized_return_pct`) | absent dividend data: null |
| E03-REQ-180 | stale | price 8+ days old | `price_stale`, `provisional` true | — |
| E03-REQ-186 | position in the range | price 87.5 / 162.5 / 250 / 40 on a 50–200 range | 25 / 75 / 133.3 / −6.7 %, zone of the same computation; bar clamped, arrow below the low | no range or price: « — » |
| E03-REQ-185 | typed EPS +104 % | typed vs provider | typed: no flag, no blocker; provider: blocks | — |

</frozen-after-approval>

## Code Map

- `crates/services/src/studies.rs` -- `ListedStudy`, `Services::studies` (l.601), `view_at_unboxed` (price on new shares l.~745, `price_stale`), `figures()`, `years()`, `latest()`, `session_is_stale`. Add `AtPrice`, `LatestPrice`, pure `validated_at_price(...)`, async `present_market(...)` extracted from `view_at`; `StudyView.validated_at_price`.
- `crates/services/src/rescale.rs` -- reuse `facts_through`, `judgment_through`, `SplitStep::of`.
- `crates/services/src/form.rs` -- `verdict_json` position match → shared `position_code`; `ratio_json`, `opt`; `validation_json` gains `at_price`; new pub `at_price_json`.
- `crates/server/src/routes.rs` `studies()` (l.1017) -- zone/ratio from `at_price`, new `return`, `eps_growth`, `price_date`, `price_stale`, `provisional`.
- `crates/services/src/plausibility.rs` `flags()` -- skip a figure whose fact is typed (E03-REQ-185); single point for table mark, panel count, blockers, engine gate, PDF.
- `web/src/lib/commands.ts` `StudyLine`, `Study.validation` types; `web/src/lib/studies.ts` (new, pure sort); `web/src/routes/studies/+page.svelte`; `web/src/routes/studies/[id]/VerdictBar.svelte` (validation at today's price line); `web/src/lib/glossary.ts` (`HELP_TERMS`, new terms `edit-hand`, `price-date`).
- `locales/{en,fr}/app.ftl` -- columns, helps, glossary terms, suspicious-figure definition.
- Tests: `crates/services/tests/validation.rs`, `trusted.rs` (typed→provider where a flag is wanted); `web/tests/unit/studies.test.ts` (new); `web/tests/browser/list.test.ts` (new, run after `glossary` in `docker/test-image.sh`); `validation.test.ts` (column names); `entry`/`trusted` browser tests if they Correct to a flagged value.
- Docs: `docs/manual/user-manual.tex` (list, columns, sort, stale, typed values), `docs/manual/glossary.tex` (generated), screens document (section 3 list, section 4 Validation, Facts).

## Tasks & Acceptance

**Execution:**
- [x] `plausibility.rs` + tests + texts + docs -- typed value counts as checked (own commit).
- [x] `studies.rs`, `form.rs`, `routes.rs` -- one computation at the latest price; list and study JSON.
- [x] services tests -- recompute with draft edit ignored, stale → provisional, draft → none, return = engine §5, list = page.
- [x] web: `studies.ts` sort + unit test; list page (columns, sort buttons, aria-sort, clock tooltip, helps, cards); VerdictBar line; locales; glossary terms + `npm run glossary`.
- [x] browser test `list.test.ts`; adjust tests reading the old column names.
- [x] manual, screens document.
- [x] E03-REQ-186 -- position in the forecast range: `range_pct` in the same computation, `RangeBar.svelte` in the list and on the verdict bar, glossary term, tests.

**Acceptance Criteria:**
- E03-REQ-176: WHEN a member activates a header's sort button, the list shall reverse or set that order and the header's `aria-sort` shall say it.
- E03-REQ-179: WHEN the member comes back to the list in the same browser session, the list shall use the last sort.
- E03-REQ-183: WHEN a validated study is opened, its page shall show the same zone, ratio and total return as its list row.

## Implementation Notes

- Implemented directly in the main session (not by a sub-agent): the machine rules of the run (shared target, one cargo at a time, test threads) are not in this plan.
- `present_market` is taken out of `view_at` so that the list and the page read the same price (on the new shares) and trailing dividend; `validated_at_price` is the one function both call.
- The list costs one read of each study (as the page does); the club has tens of studies, not thousands. Noted as a known cost, not optimised.
- The position (E03-REQ-186) is `(price − forecast low) × 100 / (forecast high − forecast low)`, unbounded in the JSON so that the sort keeps below-low first; the browser clamps only the marker. `forecast_to_review` / `above_forecast_high` from the engine give the words, so the bar never contradicts the zone.
- Above the forecast high the marker is hollow at the right end; below the forecast low it is hollow at the left end with « ◀ » outside the bar; the words are always shown and are the accessible name (`role="img"`).
- The clock is a `<button>` (focusable without a `tabindex` on a span, which svelte-check refuses); Escape, blur and leaving close its tooltip; it follows a scroll, since the focus itself may scroll the page (found by CI: closing on scroll hid it from the keyboard).
- `JMP.SW` added to the stand-in (provider EPS 2024 +124 %), its sessions rewritten to D−2/D−1 by `docker/test-image.sh`; `list.test.ts` runs after `glossary.test.ts` and gives back the price of HAND.SW it moves.
- Catalogue: "garde" in the glossary text of 3.13's typed-value sentence (commit of E03-REQ-185) read as advice; reworded here.

- Review of #342: `pins_in_use` reads each pinned fact through the splits (a step swaps only the facts in use at that moment); its test fails on the old code (total return 17.7 % instead of 16.7 %). The bar's side comes from the zone, not from the rounded percentage. An `Internal` refusal of one study is logged and leaves its cells empty; a database that does not answer still fails the list.
- The clock was laid out again after the review: 24 px target, tooltip hidden from screen readers (the name says it), closed by a touch elsewhere.

## Plan Change Log

- 2026-12-21, owner (relayed by the lead): a value typed by a member counts as checked -- E03-REQ-185, own commit.
- 2026-12-21, owner (relayed by the lead): the position of today's price in the forecast range -- E03-REQ-186, built in this PR; matrix row added.

## Review Triage Log

- Review pinned to none by the lead's mandate (the lead runs the independent review on the PR), as for story 3.12.
- Review pass 1 (lead, two reviewers, on 749c408), all fixed: 1 table too wide (12 columns at 1280 px, order recorded in the screens document, company sticky, browser test); 2 validated figures left on the old shares after a split (`pins_in_use`, two tests); 3 bar and zone disagreeing at the ends; 4 « Prévision à revoir » in a frame with the Handbook rule, its place in the sort unchanged; 5 a waiting split says its reason; 6 study page: titled readings, no repetition, « par an »; 7 clock: no double reading, 24 px, touch elsewhere; 8 « Date du cours »; 9 manual: sorting is on the table; 10 the provider's low flagged against a typed high; 11 one failing study no longer fails the list; 12 browser tests of the stale validated study, of « Exact » on a present EODHD figure, and of the next figure after « Correct ». Found on the screenshots and fixed: « ◀ » shown as an orange emoji, now drawn.

## Design Notes

- Recompute through the engine, not from the frozen figures: the stored validation keeps exact inputs but no average dividend, and re-running `figures()` on a copy of the present `StoredStudy` whose `used` = validation facts through splits and with the validation judgment through splits gives exactly the engine's §5 at that price. The price is the one `view_at` reads (on the new shares).
- `provisional` = price stale or a split waiting (the page's bar is provisional then too: absent, never wrong); the clock is for a stale price only, since its text names the price date.
- Price date and clock for every study with a price, drafts included (a stale price matters before validation too); zone « provisoire » only beside a zone.
- Sort kept in `sessionStorage` (`studies-sort`), not the URL: the list has no other URL state and a shared link should not impose a sort. Nulls last in both directions; zone order: below low, buy, hold, sell, above high.
- The study page shows « Validation au cours du … » on the state line for both validated and changed studies, from `validation.at_price`, so both pages read one computation.

## Verification

**Commands:**
- `cargo test -p steadyinvest-services --test validation --test trusted -- --test-threads=4` -- green
- `cd web && npm run check && npm test` -- green
- full `cargo test --all -- --test-threads=4`, clippy, fmt at the end -- green (golden included)
- browser tests: CI image build

**Results (2026-12-21):** full local suite, clippy and fmt green; `npm run check` and `npm test` green; CI of the PR green, browser tests included.
