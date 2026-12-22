---
id: 5
type: story
title: "The average yield and the management ratios follow the Handbook"
parent: epic-method-rules
covers: [E01-REQ-17, E01-REQ-18, E01-REQ-19, E01-REQ-20, E01-REQ-21]
invariants: [INV-5]
sources: ["owner decision 2026-12-22 (« oui : l'idée est d'essayer de respecter la méthode au mieux »)"]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, docs/method/ssg-method-spec-v1.md]
after: [4]
refined: true
hitl: true
risk: medium
---

# The average yield and the management ratios follow the Handbook

## Description

Three calculations still follow the 1996 paper form and the older Tutorial, and the rules text for
agents (`crates/services/src/method_rules.md`) marks each as "steadyinvest's choice, differing from
the Handbook". The owner decided on 2026-12-22 to follow the method as closely as possible. This
story aligns them with the SSG Handbook and, where the Handbook gives no formula, with the current
NAIC (BetterInvesting) SSG Calculation Reference:

1. **Average yield of section 5.** Today: average projected EPS over the five years × average
   payout ÷ present price (Tutorial p. 21, paper form). The Calculation Reference: projected payout
   ÷ forecast high P/E; the Handbook (p. 56-57) employs the average payout of section 3, uses
   the high P/E, and gives 1.0 % on its own example, where the app gives 1.5 %.
2. **Return on equity of section 2.** Today: EPS ÷ book value per share at the end of the same
   year (paper form; Handbook p. 25 says only "EPS ÷ book value per share"). Calculation
   Reference: net income ÷ the average of the equity at the start and at the end of the year.
3. **Trend of the pre-tax margin and of the return on equity.** Today: latest year against the
   five-year average, even within ±0.5 percentage point (the Tutorial's "a few tenths of a
   point", p. 12). Handbook p. 24-25 compares the latest year with the five-year average and gives
   no band; the Calculation Reference sets the band at 2 % of the five-year average.

The projected total return keeps its formula (annualised appreciation to the forecast high +
average yield, Handbook p. 57); it changes only through the yield. The start of the EPS
projection is story 6.

## Requirements

- **E01-REQ-17 — Average yield:** The engine shall compute the average yield of section 5 as the average payout of section 3 divided by the judged average high P/E, in percent; IF either is absent or the P/E is not above zero, THEN the average yield shall be unknown.
- **E01-REQ-18 — Return on equity:** The engine shall compute each year's return on equity as the year's EPS divided by the mean of the book value per share at the end of the year before and at the end of the year, both on today's shares, in percent.
- **E01-REQ-19 — No year before:** IF the book value per share of the year before is absent, or that mean is zero or below, THEN the engine shall leave the year's return on equity unknown, never fall back on the year-end figure, and average the five-year window over the years that have one, as it does today for any unknown year.
- **E01-REQ-20 — Trend band:** The engine shall read the trend of the pre-tax margin and of the return on equity as up WHEN the latest year exceeds the five-year average by at least 2 % of that average, down WHEN it falls short of it by at least 2 % of that average, and even otherwise (the band is 2 % of the absolute value of the average; equal values are even; both values are compared as shown, rounded to one decimal).
- **E01-REQ-21 — Rules text:** The rules text for agents, the method specification, the help bubbles, the glossary and the user manual shall state these three rules with their source (Handbook page or Calculation Reference), and the rules text shall no longer mark them "steadyinvest's choice, differing from the Handbook".
- **Local — Method version:** Each result shall state the method version `ssg-1.6.0`; the version history of the specification shall say what changed and why.
- **Local — Appreciation-only fallback:** `ReturnOutputs::appreciation_only_potential` (issue #189) shall no longer test `avg_annual_eps`: it shows the annualised appreciation alone only when the total is withheld for a missing average payout, and stays unknown while the judged average high P/E is missing.
- **Local — Section 5 shown:** The study page, the PDF and the agents' answers shall show the average yield as « average payout ÷ judged average high P/E » with both figures, and shall no longer show the average EPS and the average dividend of the five years (`avg_annual_eps`, `avg_annual_dividend`), which only served the old formula.

## Invariants & Boundaries

- Binding invariants: `INV-5` (exact decimals; the band of 2 % is computed exactly, never in floating point).
- Must not change: the four criteria of the verdict, the zones, the forecast prices, the relative value, the payout and high-yield columns of section 3, the present yield (present dividend ÷ price, Handbook p. 56), the `roe_low` threshold of 10 %.
- Not here: the start of the EPS projection (story 6); the second, prudent return on the average P/E that the current NAIC tools also show (Handbook p. 57: members mainly use the high P/E) stays out, as `method_rules.md` says today; striking an abnormal year out of the averages of sections 2 and 3 (Handbook p. 24 and 45) stays out; a debt-to-capital trend (no debt input).
- Web screens change only in their texts and in section 5's lines (the epic's "non-goal: web screens" is lifted for this, owner decision 2026-12-22).

## Worked examples

**Average yield, Handbook example (O'Hara Cruises, Handbook p. 48-58):** average payout 28.9 %,
judged average high P/E 27.9, price 149.83, projection from 5.82 at 10 % a year.

| | Before (ssg-1.5.0 formula) | After (ssg-1.6.0) | Handbook |
| --- | --- | --- | --- |
| Average yield | mean of 5.82 × 1.1^1…^5 = 7.817; × 28.9 % = 2.259; ÷ 149.83 = **1.51 %** | 28.9 ÷ 27.9 = **1.04 %** | 1.0 % |
| Total return | 11.8 + 1.5 = 13.3 % | 11.8 + 1.0 = **12.8 %** | 12.8 % |

(Annualised appreciation: (261.30 ÷ 149.83)^(1/5) − 1 = 11.8 %, Handbook p. 57.)

**Return on equity:** EPS 2.10, book value per share 10.00 at the end of the year before and 11.00
at the end of the year: before 2.10 ÷ 11.00 = **19.09 %**; after 2.10 ÷ 10.50 = **20.00 %**.

**Trend band** (before: ±0.5 percentage point; after: ±2 % of the average):

| Five-year average | Latest year | Before | After |
| --- | --- | --- | --- |
| ROE 20.0 % | 20.45 % | even (+0.45 pp) | up (+2.25 %) |
| Margin 4.0 % | 3.6 % | even (−0.4 pp) | down (−10 %) |
| ROE 40.0 % | 40.7 % | up (+0.7 pp) | even (+1.75 %) |
| 10.0 % | 10.2 % / 10.19 % / 9.8 % | even / even / even | up (exactly +2 %) / up (shown 10.2) / down |

Both sides are compared as shown, rounded to one decimal, so that the figures on the form give the
trend it shows (second review of #363, 2026-12-22): 10.19 % reads 10.2 % and is up, 10.14 % reads
10.1 % and is even.

**The eleven reference cases** (`crates/core/tests/golden`, figures re-derived by hand from the
fixtures, not from the engine):

| Case | Average yield: before → after | Total return: before → after | Average ROE: before → after (years) | Latest ROE | ROE trend | Candidate |
| --- | --- | --- | --- | --- | --- | --- |
| g01 | 3.28 → 1.67 | 23.28 → 21.67 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | yes → yes |
| g02 | 3.61 → 1.67 | 24.61 → 22.67 | 20.00 → 20.95 (5) | 20.00 → 20.95 | even → even | yes → yes |
| g03 | 3.28 → 1.67 | 23.28 → 21.67 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | yes → yes |
| g04 | 2.53 → 1.67 | 16.46 → 15.60 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | no → no |
| g05 | 2.86 → 1.67 | 19.61 → 18.42 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | yes → yes |
| g06 | 2.46 → 1.67 | 15.75 → 14.96 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | no → no |
| g07 | 1.47 → 1.50 | 3.85 → 3.88 | 10.80 → 11.04 (4) | 9.00 → 9.69 | down → down | no → no |
| g08 | 3.28 → 1.67 | 23.28 → 21.67 | 20.00 → 20.95 (3) | 20.00 → 20.95 | even → even | yes → yes |
| g09 | unknown → 0.00 | unknown → unknown | 12.00 → 20.95 (4) | 20.00 → 20.95 | **up → even** | no → no |
| g10 | 3.28 → 1.67 | 23.28 → 21.67 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | yes → yes |
| g11 | 3.28 → 1.67 | 23.28 → 21.67 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | yes → yes |

- Every fixture but g09 (payout 0) has a payout of 30 % and a judged average high P/E of 18 (g07:
  20), so the yield becomes 30 ÷ 18 = 1.67 % (g07: 1.50 %); the annualised appreciation is unchanged.
- The book value grows by 10 % a year with the EPS, so ROE = 0.2 × 1.1 ÷ 1.05 = 20.95 % instead of
  20 %. The fixtures hold five years (g08: four), so their first year has no year before and the
  average counts one year less; g02 holds six years.
- g09 changes trend: its first year (ROE −20 % today) has no year before, so the average loses it
  (12.00 → 20.95) and equals the latest year. It is a fixture effect, not a rule of its own.
- g09's yield becomes known (payout 0 ÷ 18 = 0.00 %): the new formula no longer needs a judged
  growth. Its total return stays unknown (no forecast high).
- No pre-tax margin trend changes (latest 8 % against 10 % or 9.5 %, −20 % or −15.8 %), no flag
  changes, and no candidate result changes: none of the three rules enters the four criteria.

## Already-validated studies

The app is not in production: no judgment is migrated. A validation keeps its frozen verdict and
figures (INV-4, E03-REQ-171): the comparison with the validation, the history and the PDF of the
validation show its own figures. The draft's live section 5 and section 2, and the studies list's
total return at today's price (E03-REQ-170, 175, which recompute with the validation's judgments
and the present engine), show the new figures. The method-version band of the study page ("the
method version differs from the validation", user manual, Validation) tells the member; the study
stays validated, and re-validating records the new figures.

## Texts to change

- `crates/services/src/method_rules.md`: Section 2 (equity of the ROE, trend of a ratio) and Section 5 (average dividend, average yield) rewritten, the three "steadyinvest's choice" marks removed, `Method version: ssg-1.6.0`.
- `docs/method/ssg-method-spec-v1.md`: §2 and §5, the `ssg-1.6.0` row of the version history, the constant of the band (`core::method`, today `trend_even_band_pp` = 0.5) replaced by a relative band of 0.02.
- `docs/manual/glossary.tex` and the app's glossary (`locales/*/app.ftl`, `npm run glossary`): « Return on equity », « Dividend yield » (the average yield no longer divides by the present price), « Trend » if the term exists.
- `docs/manual/user-manual.tex`: section 5 and the trend arrows of section 2.
- Help bubbles (`locales/en/app.ftl`, `locales/fr/app.ftl`): average yield, return on equity, trend, total return (`help-studies-return`, `glossary-total-return-text` keep their wording: "plus the average dividend yield").
- `crates/services/src/method_rules.rs`: `OWN_CHOICES` and the test that quotes the average-yield rule.
- `crates/report` (PDF section 5) and `crates/services/src/agent_reads.rs` (answers): the two removed figures and the new line.
- The golden fixtures g01 to g11: `method_version`, `expected` and `provenance`, re-derived by hand (golden README: never engine output).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E01-REQ-17 | O'Hara: payout 28.9 %, judged high P/E 27.9 | Average yield 1.04 % (1.0 % shown) | Automated test |
| E01-REQ-17 | g01 (payout 30 %, high P/E 18, price 18) | 1.67 %; total return 21.67 % | Golden |
| E01-REQ-17, unknown | No judged high P/E; P/E 0; no payout | Average yield and total return unknown | Negative test |
| E01-REQ-18 | EPS 2.10, book value 10.00 then 11.00 | 20.00 % | Automated test |
| E01-REQ-18, split | Book value of the year before on the shares before a confirmed 2:1 split (g02) | Read on today's shares: 2021 gives 1.10 ÷ 5.25 = 20.95 %, not 1.10 ÷ 7.75 = 14.19 % | Golden |
| E01-REQ-19 | First stored year; year before with book value 0 or negative | ROE unknown; average over the other years; no year-end fallback | Negative test |
| E01-REQ-20 | The four rows of the trend table above | The "after" column, boundary +2 % is up | Automated test |
| E01-REQ-20, sign | Average −5 %, latest −4.8 %; average 0, latest 0 | Up (+0.2 ≥ 0.1); even | Automated test |
| E01-REQ-21 | `method_rules.md` | No "steadyinvest's choice" on the yield, the ROE or the trend; names `ssg-1.6.0`; the test `no_choice_of_steadyinvest_is_given_as_the_handbooks` is updated: `OWN_CHOICES` loses these three entries (the fourth goes in story 6) | Automated test (method_rules.rs) |
| Local, method version | Any study; a golden still at ssg-1.5.0 | Results name ssg-1.6.0; the stale golden fails | Golden gate |
| Local, section 5 | Study page, PDF, `read_study` | « payout ÷ judged average high P/E » with both figures; no average EPS or average dividend | Browser test; PDF test; service test |
| Already validated | Study validated under ssg-1.5.0, read after the change | Validation figures unchanged; draft and list show the new yield and return; method-version band shown; state stays validated | Service test (DB); browser test |

Verify: The owner reads the table of the eleven reference cases, before and after, and the
O'Hara line (1.5 % → 1.0 %, total return 13.3 % → 12.8 %), and confirms the differences.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/epic-method-rules.md, section Requirements
- handbook — {project-root}/docs/NAIC/SSGHandbook.pdf, p. 24-25 (management, ROE, five-year comparison), p. 56-57 (current yield, average yield on the high P/E: O'Hara 1.0 %, total return 12.8 %)
- tutorial — {project-root}/docs/NAIC/Stock Selection Guide Tutorial.pdf, p. 12 ("a few tenths of a point") and p. 21 (average EPS × payout ÷ price): the source of today's rules
- calculation reference — BetterInvesting, SSG Calculation Reference (getmedia/2e4b0bf8-c617-4940-a219-e4868ee67bf7/ssgcalculationreference.pdf, page "Updated: December 16, 2026"), rows "% Return on Equity", "Projected Yield (using Forecast High P/E)", "Pre-Tax Profit Margin Trend", "%Earned on Equity Trend"
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-naic.md, sections Hand check and Differences to decide
- model — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/tickets/story-zones-and-forecast-prices-follow-the-handbook.md
- code — {project-root}/crates/core/src/ssg/return_proj.rs (`avg_annual_eps`, `avg_yield_pct`), {project-root}/crates/core/src/ssg/management.rs (`ratio_pct`, `trend`), {project-root}/crates/core/src/method/mod.rs (`trend_even_band_pp`)

## Notes

- Decision: 2026-12-22, owner decision 2026-12-22: the four calculations that differ from the Handbook are aligned (« oui : l'idée est d'essayer de respecter la méthode au mieux »); NAIC is the tiebreaker (owner, 2026-09-26). This story carries three; story 6 carries the start of the projection.
- Decision: 2026-12-22, planner: where the Handbook gives a rule without a formula (ROE's equity, the trend band), the current NAIC Calculation Reference decides, as r1-naic recommended ("current tools for calculations, paper form for layout").
- Decision: 2026-12-22, planner: the ROE is computed on per-share figures, EPS ÷ mean of the two book values per share, because the study holds EPS and book value per share (members may type them) and not net income and total equity. It equals the Reference's net income ÷ average equity when the share count is unchanged over the year; with buy-backs or issues the two differ slightly. Recorded in the rules text as the way steadyinvest applies the Reference.
- Decision: 2026-12-22, planner: the Reference's band reads "if last FY value >= 2% of last 5-year average then UP"; this story reads it as 2 % of the average (relative), not 2 percentage points. Owner question Q-A, default relative.
- Assumption: the book value per share of the year before the oldest year shown may come from an older year that the study holds but no longer shows (E03-REQ-123 keeps older facts stored); without one, the oldest shown year's ROE is unknown, which never enters the five-year average of a ten-year study.
- Step for a person: the owner reads the before-and-after tables.
