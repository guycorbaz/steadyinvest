---
type: epic
title: "The method follows the Handbook"
parent: "initiative-steadyinvest-web"
covers: [CAP-1]
okrs: []
invariants: [INV-1, INV-2, INV-4, INV-5]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
refined: true
risk: high
---

# The method follows the Handbook

## Description

Zones, forecast prices and projections follow the owner's decisions, and market facts are modelled apart from judgments. Everything after this epic relies on these results, above all the automatic alerts.

## Outcome

A member gets zones, projections and forecast prices that match the Handbook and the owner's decisions.

## Invariants

- **INV-2 — Accepted facts:** A study's verdict and zones shall use only company data that a member accepted, with the latest price and trailing EPS.
- **INV-1 — Judgments are human:** Automatic jobs and AI clients shall never create, change or confirm a judgment in a study. (S6: the starting point.)
- **INV-4 — Nothing erased:** Corrections to portfolio entries and studies shall add a record that names its author and keeps the earlier one. (S6: a validation keeps its start.)
- **INV-5 — Exact amounts:** The server shall store and calculate prices, quantities, amounts and rates as exact decimals.

## Requirements

- **E01-REQ-01 — Desktop removed:** The repository shall contain only the crates that the web version keeps, after a tag marks the last desktop version.
- **E01-REQ-02 — Facts apart:** The engine shall receive the latest price and the trailing EPS as market facts, separate from the stored judgments.
- **E01-REQ-03 — Described facts:** Each market fact shall state its period or session date, its currency and its provider.
- **E01-REQ-04 — Real period length:** WHEN EODHD returns an interim period, the ingestion shall derive its length from its dates and the yearly total.
- **E01-REQ-05 — Contradicting periods:** IF interim periods do not add up to their fiscal year, THEN the ingestion shall mark them "to check".
- **E01-REQ-06 — Zones:** The engine shall divide the forecast range into 25 % buy, 50 % hold and 25 % sell.
- **E01-REQ-07 — Price below the low:** IF the price is below the forecast low, THEN the engine shall report "forecast to review" and no favourable criterion.
- **E01-REQ-08 — Price above the high:** IF the price is above the forecast high, THEN the engine shall report a signal beyond the sell zone.
- **E01-REQ-09 — Dividend-supported low:** The engine shall divide the present dividend by the highest yield of the period.
- **E01-REQ-10 — Default projection:** The engine shall propose a projection from a least-squares line on the logarithms of at most the last ten years.
- **E01-REQ-11 — Excluded year:** WHEN a member excludes a year, the engine shall calculate the line again without that year.
- **E01-REQ-12 — No line:** IF a kept year has no positive earnings, or fewer than two years remain, THEN the engine shall give a reason instead of a projection.
- **E01-REQ-13 — Proposed, not judged:** The engine shall mark a default as proposed and refuse to validate a result that uses it.
- **E01-REQ-14 — Distance to the line:** The engine shall report the gap between the line and the latest actual EPS.
- **E01-REQ-15 — Growth warning:** IF the proposed growth exceeds 20 % a year, THEN the engine shall report a warning without blocking.
- **E01-REQ-16 — Irregularity warning:** IF the typical spread around the line exceeds 25 %, THEN the engine shall report a warning without blocking.
- **E01-REQ-17 — Average yield:** The engine shall compute the average yield of section 5 as the average payout of section 3 divided by the judged average high P/E, in percent; IF either is absent or the P/E is not above zero, THEN the average yield shall be unknown.
- **E01-REQ-18 — Return on equity:** The engine shall compute each year's return on equity as the year's EPS divided by the mean of the book value per share at the end of the year before and at the end of the year, both on today's shares, in percent.
- **E01-REQ-19 — No year before:** IF the book value per share of the year before is absent, or that mean is zero or below, THEN the engine shall leave the year's return on equity unknown, never fall back on the year-end figure, and average the five-year window over the years that have one, as it does today for any unknown year.
- **E01-REQ-20 — Trend band:** The engine shall read the trend of the pre-tax margin and of the return on equity as up WHEN the latest year exceeds the five-year average by at least 2 % of that average, down WHEN it falls short of it by at least 2 % of that average, and even otherwise (the band is 2 % of the absolute value of the average; equal values are even).
- **E01-REQ-21 — Rules text:** The rules text for agents, the method specification, the help bubbles, the glossary and the user manual shall state these three rules with their source (Handbook page or Calculation Reference), and the rules text shall no longer mark them "steadyinvest's choice, differing from the Handbook".
- **E01-REQ-22 — Start from the trailing twelve months:** By default, the engine shall start the EPS projection from the EPS of the trailing twelve months, the market fact it already uses for the current P/E (E01-REQ-02, 03): the estimated high EPS derived from a judged growth shall be that EPS × (1 + growth)^5.
- **E01-REQ-23 — Starting point judged:** A member may choose the starting point of the projections: trailing twelve months (default), latest fiscal year, or trend line (its value in its latest kept year, as today); the choice shall be a judgment of the study, recorded with its author and date like the others, and never proposed by an agent (method_rules: an agent never proposes the forecast-low option or the years left out; the starting point joins that list).
- **E01-REQ-24 — No usable twelve months:** IF the trailing twelve months EPS is absent, zero or below, in another currency than the statements, or of a period that ends before the end of the latest fiscal year, THEN the engine shall start from the latest fiscal year's EPS and say why (« no trailing twelve months », « trailing twelve months not positive », « trailing twelve months in USD, statements in CHF », « trailing twelve months older than the latest fiscal year »); IF that EPS is zero or below too, THEN no estimate is derived and the reason is given.
- **E01-REQ-23a — Start re-confirmed on new data (lead decision 2026-12-22, second review of #365):** WHILE the high EPS is derived and a member chose a starting point other than the trailing twelve months, the starting point shall be one of the judgments to confirm again in the review of new data (E04-REQ-76); the default start follows the new figures by itself, and a typed high EPS uses no start (a validation then records none).
- **E01-REQ-24a — Latest fiscal year skips the years left out (lead decision 2026-12-22, second review of #365):** The latest fiscal year as a start shall be the latest usable year the member did not leave out of the lines, grown over the years up to the horizon (more than five when later years are left out), and the start shall name the years it skips (« Fiscal year 2024: 1.33 (2025 left out of the lines) »).
- **E01-REQ-25 — Proposed projection:** WHILE no member judges the EPS growth, the engine shall propose the start × (1 + growth of the trend line)^5, marked proposed as today (E01-REQ-13).
- **E01-REQ-26 — Start shown:** The study page, the PDF and the agents' answers shall show the start of each projection with its value, its basis and its period (« Douze derniers mois au 30.09.2026 : 5.82 » / "Trailing twelve months to 30.09.2026: 5.82"); the projection line of the growth chart shall run from that point, and the grey hints of the Judgments panel ("the value five years ahead at the growth shown") shall use it.
- **E01-REQ-27 — Validation keeps its start:** A validation shall record the start's value, basis and period, as a figure of the validation and not as the market fact (the current P/E keeps the latest trailing twelve months, INV-2); the recorded start shall be read on the shares of now when a split was confirmed since, as the validation's other per-share figures are (E03-REQ-170, E04-REQ-97); the reading of the latest validation at today's price (E03-REQ-170, 175, 183, 186) shall use the recorded start, so that a new trailing twelve months never moves a validated forecast range. On the draft, a new trailing twelve months shall change the live result, shall not change the study's state (as a new price or new trailing earnings do today, user manual, Validation), and the comparison with the validation shall show the two starts.
- **E01-REQ-28 — Sales projection:** The sales projection shall follow the same starting point; for the trailing twelve months, which steadyinvest does not store for sales, it shall start from the latest fiscal year's sales and say so. *(The last clause is replaced by E01-REQ-30 to 32, owner decision Q-B 2026-12-23, S7.)*
- **E01-REQ-29 — Rules text:** The rules text for agents, the method specification, the help bubbles, the glossary and the user manual shall state the starting point and its three options with their sources, and the rules text shall no longer mark it "steadyinvest's choice, differing from the Handbook"; the owner decisions file shall record the reversal of the 2026-12-16 line.
- **E01-REQ-30 — Sales from the trailing twelve months:** WHILE the starting point is the trailing twelve months (the default, E01-REQ-23), the engine shall start the sales projection from the sales of the trailing twelve months: the sum of the sales of the latest interim periods that cover exactly twelve months. The sales five years ahead at a judged growth shall be those sales × (1 + growth)^5; without a judged growth, those sales grown at the growth of the sales line, marked proposed (E01-REQ-25).
- **E01-REQ-31 — Same basis as the earnings:** The trailing twelve months of sales shall be computed at the fetch with the trailing EPS, from the same periods and by its rules, and stored beside it in the same step (none when the trailing EPS cannot be written); the sales start shall use them only when they end with the trailing EPS in use (lead decision 2026-12-23).
- **E01-REQ-32 — No usable twelve months of sales:** IF no trailing EPS is in use, no trailing sales end with it, their sum is zero or below, their currency differs from the statements', or their period ends before the end of the latest fiscal year, THEN the sales projection shall start from the latest fiscal year's sales and say why.
- **E01-REQ-33 — Start shown, agents answered:** The study page, the PDF and the agents' answers shall show the sales start with its value, its basis and its period; the agents' answer shall give the real figure or the precise reason code, and the code `no_ttm_sales` shall disappear.
- **E01-REQ-34 — Validations made before:** The sales start is no figure of the verdict: a validation made under `ssg-1.7.0` or before keeps its frozen figures and its reading at today's price unchanged. A pure function shall compute a study's verdict under the current method, so that the following story can migrate every validation (owner decision Q-C, 2026-12-23).
- **E01-REQ-36 to 45 — Validations read again (S8, owner decision Q-C 2026-12-23):** Once, at the start of the server, the latest validation of each study made under an earlier method is read again under the current one, with its judgments, pinned facts, price and trailing EPS of its moment, and the start it recorded (before `ssg-1.7.0`: the trailing twelve months of its moment); the reading is a record beside the validation, signed by the application and shown in the history; the page, the list, the agents and the PDF read it; a moved forecast range says by how much and is « à revoir » until a member confirms it; idempotent; no member, key or job can ask for it. The full statements are in the story.
- **E01-REQ-35 — Rules text:** The rules text for agents, the method specification, the help bubbles, the glossary and the user manual shall state that the sales projection starts from the same basis as the EPS projection, with the reasons of E01-REQ-32, and shall no longer say that steadyinvest stores no trailing twelve months of sales.

## Story Coverage Matrix

| Story | Slice | Requirements | Invariants |
| --- | --- | --- | --- |
| **S1** | The repository holds only what the web version keeps | E01-REQ-01 | - |
| **S2** | Market facts are described and stay outside the judgments | E01-REQ-02, 03, 04, 05 | INV-2, INV-5 |
| **S3** | Zones and forecast prices follow the Handbook | E01-REQ-06, 07, 08, 09 | INV-5 |
| **S4** | A default projection extends the earnings trend | E01-REQ-10 to 16 | INV-2, INV-5 |
| **S5** | The average yield and the management ratios follow the Handbook (owner decision 2026-12-22) | E01-REQ-17 to 21 | INV-5 |
| **S6** | The earnings projection starts from the trailing twelve months (owner decision 2026-12-22) | E01-REQ-22 to 29 | INV-1, INV-2, INV-4, INV-5 |
| **S7** | The sales projection starts from the trailing twelve months (owner decision Q-B 2026-12-23) | E01-REQ-30 to 35 | INV-1, INV-2, INV-4, INV-5 |
| **S8** | Validations are read again under the current method (owner decision Q-C 2026-12-23) | E01-REQ-36 to 45 | INV-1, INV-4, INV-5 |

## Done when

- On the reference case, the buy zone ends at 20.65 and the sell zone starts at 36.74.
- On a fixture whose earnings end far off their trend, the gap is shown, and the projection starts from the trend line when a member chooses that starting point (since S6 the default start is the trailing twelve months).
- On the Handbook's example (O'Hara Cruises), the average yield is 1.0 % and the total return 12.8 % (S5); the projection from 5.82 at 10 % gives 9.37 and a forecast high of about 261.5 (S6).
- Quarterly sales of 420, 430, 440 and 450 start the sales projection at 1 740, which gives 2 802.2874 five years ahead at 10 % (S7).
- g02 validated under `ssg-1.6.0` reads again under `ssg-1.8.0` from 1.74: forecast high 46.69 to 50.44, to review until a member confirms; validated under `ssg-1.7.0`, it reads unchanged (S8).
- No reference case changes its candidate result through S5 or S6, and the rules text for agents holds no "steadyinvest's choice, differing from the Handbook".
- A study without a projection shows a least-squares default with its calculation, and the default is not stored as a judgment before a member accepts it.
- A price below the forecast low reads as a forecast to review, and a price above the forecast high raises a signal.
- A dividend-supported low with yields of 2 % to 4 % and a dividend of 0.45 gives 11.25.
- A change of price leaves the stored judgments identical, byte for byte.
- Interim periods get their real length: for LVMH the last twelve months give 21.98 and not 49.92, the sum of four half-years.

## Boundaries

- Non-goal: web screens; the owner checks worked examples before and after. Lifted for S5 and S6 (owner decision 2026-12-22): their texts, section 5's lines and the starting-point judgment change on the study page.
- Non-goal: relative value with accounts in another currency than the quote is reported as a known limit.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-naic.md, sections 1 and 2
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-naic.md, sections Hand check and Defects
- tutorial — {project-root}/docs/NAIC/Stock Selection Guide Tutorial.pdf, section Projecting Future Results
- handbook — {project-root}/docs/NAIC/SSGHandbook.pdf, p. 24-25, 44, 49-50, 56-57 (S5, S6)
- calculation reference — BetterInvesting, SSG Calculation Reference (rows % Return on Equity, Projected Yield, Pre-Tax Profit Margin Trend, %Earned on Equity Trend, 5 Yr EPS Forecast Value) (S5, S6)

## Notes

- Decision: 2026-12-17, the owner approved the four stories and a warning above a 25 % spread. The spread is `exp(σ) − 1`, with σ the population standard deviation on logarithms. On the twelve test securities it flags LVMH, ABB, SAP, Novartis and Samsung, between 29 % and 49 %. The others lie between 10 % and 25 %.
- Assumption: The displayed historical growth rate is the rate of the fitted line, and no longer the rate between the first and last year.
- Assumption: Sales use the same least-squares default as earnings.
- Decision: 2026-12-16, removing the desktop application is a story of its own, because a large deletion hides method changes in the same review.
- Decision: 2026-12-16, no separate product or architecture document for this epic: the owner's decisions, the study and the shared architecture settle it.
- Decision: 2026-12-22, owner decision 2026-12-22 (« oui : l'idée est d'essayer de respecter la méthode au mieux »): the four calculations that the rules text marked "steadyinvest's choice, differing from the Handbook" are aligned with the Handbook and, where it gives no formula, with the current NAIC Calculation Reference: the average yield, the return on equity and the trend band in S5, the start of the EPS projection in S6. S6 reverses the method line of 2026-12-16 "They start neither from the last fiscal year alone nor from the last twelve months". Two stories rather than one, because S6 adds a judgment and changes the validation record while S5 changes three formulas only.

- Decision: 2026-12-22, planner: validations made before S5 are read at today's price with the new yield (their total return changes, their forecast range does not), while validations made before S6 keep their trend-line start (Q-C): a new formula may change a derived figure, but a validated range never moves without a member's act.
- Decision: 2026-12-23, owner decision Q-C (« on migre les études afin que toutes soient cohérentes »), with the lead's design accepted by the owner: every validated study is read again under the current method at the start of the server, insert-only, a moved range to review until a member confirms (S8). It replaces the planner's default of 2026-12-22 for validations made before S6 (their trend-line start stays only until the reading).
- Decision: 2026-12-23, owner decision Q-B (« essayons de suivre la méthode du NAIC »): the sales projection starts from the trailing twelve months like the EPS projection, as the NAIC tools do, computed at the fetch with the trailing EPS from the same periods; the latest fiscal year only when they do not allow it, with the reason (S7, `ssg-1.8.0`). It replaces the default of E01-REQ-28.

### Owner questions, with the planner's recommended default (2026-12-22)

- **Q-A — Trend band reading (S5).** The Calculation Reference says "if last FY value >= 2% of last 5-year average then trend = 'UP'". Default: 2 % of the average (relative: an average ROE of 20 % gives a band of 0.4 point). Alternative: 2 percentage points.
- **Q-B — Start of the sales projection (S6).** Decided 2026-12-23 (« essayons de suivre la méthode du NAIC »): the sales projection starts from the same basis as the EPS projection, the trailing twelve months of sales of the same periods as the trailing EPS, as the NAIC tools do; S7 (E01-REQ-30 to 35, `ssg-1.8.0`).
- **Q-C — Validations made before S6 (S6).** Decided 2026-12-23 (« on migre les études afin que toutes soient cohérentes »): every validated study is brought to the current method; once at the start, the latest validation of each study is read again under the current method beside the validation, which stays; a moved range is « à revoir » until a member confirms; S8 (E01-REQ-36 to 45).
