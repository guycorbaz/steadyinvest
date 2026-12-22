---
id: 9
type: story
title: "Members follow the portfolio's value and contributions over time"
parent: epic-shared-portfolio
covers: [E05-REQ-93, E05-REQ-94, E05-REQ-95, E05-REQ-96, E05-REQ-97, E05-REQ-98, E05-REQ-99, E05-REQ-100, E05-REQ-101, E05-REQ-102, E05-REQ-103, E05-REQ-104]
invariants: [INV-5, INV-6, INV-8, INV-14]
sources: ["owner decision 2026-12-22"]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [4]
refined: true
hitl: false
risk: medium
---

# Members follow the portfolio's value and contributions over time

## Description

Story 4 shows what the portfolio is worth today. The owner decided on 2026-12-22 that the
Portfolio page also shows how it got there: one point a week of the portfolio's market value in
CHF, beside the cumulative net contributions (what members paid in, less what was paid out), from
the first entry to today. The server rebuilds every point from the dated entries, the stored
closes and the stored rates; nothing is fetched and nothing is stored. A point that lacks a close
or a rate carries the last known one and says so; a waiting split makes its points provisional,
as story 4 does for the page.

The chart shows no rate of return: NAIC unit-value accounting (members' shares, unit value) is
out of scope and comes later. Value minus contributions is shown as a difference in CHF, a fact.

## Requirements

- **E05-REQ-93 — Value chart:** The Portfolio page shall show a chart of the portfolio's market value in CHF and of its cumulative net contributions in CHF, one point for each Friday from the week of the first entry, and a last point for today (a single point when today is a Friday).
- **E05-REQ-94 — Value of a point:** The server shall compute a point's market value as the cash of every bank account plus each holding's quantity times its latest stored close on or before the point's date, each converted with the latest stored rate to CHF on or before that date, from the entries dated on or before it as they stand now (corrections and cancellations applied), with the rules of E05-REQ-46 (a price quoted in hundredths in its main currency).
- **E05-REQ-95 — Contributions:** The server shall compute a point's cumulative net contributions as the deposits and the opening cash dated on or before it, minus the withdrawals, and plus the opening holdings at their total cost in CHF; each amount in another currency than CHF converted at the stored rate of its date, or of the latest session at most 7 days before it (E05-REQ-35). Transfers, trades, dividends, fees and other income are not contributions.
- **E05-REQ-96 — Carried and incomplete:** WHEN a holding has no close on a point's date, or a currency no rate, the point shall carry the latest earlier one; IF that close or rate is more than 7 calendar days older than the point (the stale rules of E04-REQ-50 for a close and E05-REQ-51 for a rate, as E05-REQ-52 applies them), or none exists yet, THEN the point shall be marked incomplete and name each cause (« NESN.SW : cours du 23.01.2026 »; « USD : pas de cours de change »), and a holding without any close yet shall be left out of that point's value.
- **E05-REQ-97 — Provisional:** WHILE a split of a held security awaits a decision, the points dated on or after the split's date shall be marked provisional and incomplete and name the split, as the Portfolio page does for its totals (E05-REQ-81); confirmed splits shall read quantities and closes on the same shares, as the Portfolio page reads them (E05-REQ-84), so that a confirmed split makes no jump.
- **E05-REQ-98 — Rebuilt on reading:** The server shall compute every point on reading from the stored entries, closes, rates and splits, send no request to EODHD, add no nightly phase and store no series (AD-12: results are reproducible); the browser shall compute no value (E05-REQ-54).
- **E05-REQ-99 — Chart form:** The chart shall reuse the components of the study charts (axes with readable ticks, the legend under the chart, focusable points with a tooltip that hover and keyboard focus both reach) on a linear CHF axis; the two series shall differ by line style and by marker (value: solid line with round markers; contributions: dashed line with square markers) and by their legend words, never by colour alone; an incomplete point shall show a hollow marker and a provisional point a marker with its own shape, each explained in the legend.
- **E05-REQ-100 — Table:** A button « Voir le tableau » / "Show the table" shall show the same points as a table: date, market value, contributions, difference (value − contributions) in CHF, and the causes of an incomplete or provisional point; the chart's accessible name shall give the first and the last point in words.
- **E05-REQ-101 — Phone:** Below 640 px the chart shall be readable at the page's width, the table reachable by its button, and nothing more.
- **E05-REQ-102 — Words:** The chart, its help and the user manual shall call the second series « Apports nets cumulés » / "Cumulative net contributions", the difference « Gain ou perte du portefeuille » / "Portfolio gain or loss" (value − contributions), and the rate of E05-REQ-103 « Rendement pondéré dans le temps » / "Time-weighted return", never "performance" or "gain of the members"; the glossary shall define the three terms in English and French.
- **E05-REQ-103 — Time-weighted return:** The Portfolio page shall show the portfolio's time-weighted return since the first entry and over the last 52 weeks, computed by the server from the chart's points: for each period between two consecutive points, the Modified Dietz rate r = (V_end − V_start − C) ÷ (V_start + Σ wᵢ·Cᵢ), where V is the point's market value, Cᵢ each net contribution dated after the period's start and on or before its end (signed: deposit, opening cash or opening holding at its CHF cost +, withdrawal −), C their sum and wᵢ the days from the contribution's date to the period's end divided by the days in the period, and the periods chained as Π(1 + r) − 1 (lead decision 2026-12-22: Modified Dietz per weekly period, chained); over more than one year the rate is also given annualised (per year, from the exact number of days), over one year or less only as a cumulative rate, and each rate says which it is in words. A period whose denominator V_start + Σ wᵢ·Cᵢ is zero or below is skipped and named; IF a point used is incomplete or provisional, THEN the rate shall be marked the same way and name the causes.
- **E05-REQ-104 — Gain or loss now:** The Portfolio page shall show, at the top, the portfolio gain or loss in CHF as of the latest close used: market value (story 4's total, cash included) minus cumulative net contributions (E05-REQ-95), with its sign and the word gain / loss / neither, the date of the latest close it rests on, and the change since the previous update day (the change in that difference between the two latest days that have closes); it is marked incomplete or provisional exactly as story 4's total is.

## Invariants & Boundaries

- Binding invariants: `INV-5` (exact decimals on the server; the browser only places points), `INV-6` (a waiting split makes points provisional, never a fall), `INV-8` (neutral wording), `INV-14` (no agent function reads the series; E05-REQ-24).
- Must not change: the market value of today's point equals story 4's total (same function, same causes of incompleteness); story 4's stale rules; the entries.
- Not here: NAIC unit-value accounting, members' shares, unit value, rates of return, benchmark (later, epic Boundaries "Not in 1.0"); dividends of story 5 enter the value through the cash once they exist, with no change here; a choice of period (one year, five years) — the whole history is shown; daily points; a PDF of the chart.

## Worked example

One CHF bank account; quotes NESN.SW in CHF, AAPL.US in USD.

| Date | Entry |
| --- | --- |
| Mon 05.01.2026 | Deposit 10,000 CHF (Guy) |
| Wed 07.01.2026 | Buy 50 NESN.SW at 100, fees 25: settled 5,025 CHF |
| Wed 14.01.2026 | Buy 10 AAPL.US at USD 200, settled 1,600 CHF (rate 0.80) |
| Tue 20.01.2026 | Withdrawal 1,000 CHF (to Ann) |

| Point | Cash | NESN.SW | AAPL.US | Market value | Contributions | Difference | Mark |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Fri 09.01 | 4,975 | 50 × 102 = 5,100 | — | 10,075.00 | 10,000.00 | +75.00 | |
| Fri 16.01 | 3,375 | 50 × 101 = 5,050 | 10 × 210 × 0.79 = 1,659 | 10,084.00 | 10,000.00 | +84.00 | |
| Fri 23.01 | 2,375 | 50 × 100 = 5,000 | 10 × 205 (close of Thu 22.01, carried) × 0.80 = 1,640 | 9,015.00 | 9,000.00 | +15.00 | complete (1 day old) |
| Fri 30.01 | 2,375 | 50 × 100 (close of 23.01, 7 days: still fresh) | 10 × 205 (close of 22.01, 8 days) × 0.80 (rate of 23.01) | 9,015.00 | 9,000.00 | +15.00 | **incomplete**: « AAPL.US : cours du 22.01.2026 » (runs stopped after 23.01; NESN.SW and the USD rate, 7 days old, are not stale) |

- A deposit of USD 1,000 into a USD bank account on a day whose rate is 0.80 adds 800.00 CHF to the contributions.
- An opening holding of 20 ROG.SW at a total cost of 5,000 CHF adds 5,000.00 CHF to the contributions on its date (owner question Q13).
- A 10:1 split of NESN.SW (ten new shares for one) dated 02.02.2026 and still waiting marks the points of 06.02 and after « provisoire : split NESN.SW en attente ».

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E05-REQ-93, 94 | The worked example | The four points above, exactly | Service test (DB) |
| E05-REQ-94 | Entry corrected after the fact (deposit 10,000 → 9,000) | Every point from its date shows the corrected amount | Service test (DB) |
| E05-REQ-94 | Today's point | Equal to story 4's market value total | Service test (DB) |
| E05-REQ-95 | USD deposit at 0.80; opening holding at 5,000 CHF; a transfer; a buy | +800.00; +5,000.00; nothing; nothing | Automated test |
| E05-REQ-96 | Point of 30.01 with runs stopped after 23.01 (7 and 8 days); a holding never priced | Incomplete, naming AAPL.US only; the unpriced holding left out and named | Service test (DB) |
| E05-REQ-96 | Friday holiday, close of Thursday | Carried, complete | Automated test |
| E05-REQ-97 | Waiting 1:10 split dated 02.02; then confirmed | Points from 02.02 provisional; after confirmation no jump at 02.02 | Service test (DB) |
| E05-REQ-98 | Chart read with a recording provider stub | Zero provider requests; no new table or nightly phase | Service test; code review |
| E05-REQ-99 | Screen in grey scale; keyboard on a point | Series told apart by style, marker and legend; tooltip by focus | Browser test |
| E05-REQ-100 | « Voir le tableau » | One row per point with date, value, contributions, difference, causes | Browser test |
| E05-REQ-101 | 390 px | Chart at width, no horizontal scroll, table by its button, no entry | Browser test |
| E05-REQ-102 | Words of the page in EN and FR; glossary | No "performance"; the three terms defined; glossary.tex equal to the app | Unit test (glossary, wording check) |
| E05-REQ-103 | Points 10,000 → 11,000 (no flow) → 16,500 with a deposit of 5,000 dated on the second period's end (w = 0) | Periods +10.00 % and +4.55 % ((16,500 − 11,000 − 5,000) ÷ 11,000), chained +15.00 %; under one year shown as cumulative | Automated test |
| E05-REQ-103 | 400 days of points; a period with a denominator of 0; an incomplete point | Annualised rate given with the cumulative one; the zero period skipped and named; the rate marked incomplete with the cause | Automated test; service test (DB) |
| E05-REQ-104 | Value 16,500, contributions 15,000; previous day 16,200 | Gain CHF 1,500.00 « gain », change +300.00; date of the close shown; incomplete when story 4's total is | Service test (DB); browser test |

Verify: The owner opens the Portfolio page of a test installation with the worked example and
finds the four points, the incomplete one saying why; on his own installation, after typing his
opening balances, he sees the two lines start together and follow his deposits.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-portfolio/epic-shared-portfolio.md
- source — owner decision 2026-12-22
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-10, AD-12)
- predecessor — story 4 (market value, stale rules, incomplete causes)
- code — {project-root}/web/src/lib/chart.ts and {project-root}/web/src/routes/studies/[id]/GrowthChart.svelte, PeChart.svelte (chart components to reuse); {project-root}/crates/services/src/portfolio.rs (`portfolio`); {project-root}/crates/services/src/updates.rs (`store_rates`: rates are stored ten years back, as closes are)

## Notes

- Owner decision 2026-12-22 (Guy): « oui, ajoute le rendement pondéré dans le temps. j'aimerais pouvoir savoir à tout moment (quand la valeur des titres a été mise à jour) ce que le portefeuille gagne/perd, en plus du rendement. » → E05-REQ-103 (time-weighted return, the NAIC unit-value equivalent, without unit accounting) and E05-REQ-104 (gain or loss now, with the change since the previous update day). E05-REQ-102 amended: « return » is now allowed for the time-weighted return only.

- Decision: 2026-12-22, owner decision 2026-12-22: a chart of weekly points of the portfolio's market value in CHF and of the cumulative net contributions (deposits − withdrawals, opening cash included), rebuilt by the server from dated entries, stored closes and stored rates, with no new EODHD call; a missing close or rate carries the last known value and marks the point incomplete; a waiting split makes points provisional; the study chart components are reused; accessible without colour, with a table; no phone work beyond reading. NAIC unit-value accounting is out of scope (later).
- Decision: 2026-12-22, planner: a carried close or rate marks the point incomplete only past the 7-day stale rule of story 4 (E04-REQ-50, E05-REQ-51, 52), so that a Friday holiday, which the Portfolio page itself would call complete, does not mark its point. Owner question Q14.
- Decision: 2026-12-22, planner: opening holdings count as contributions at their total cost in CHF, so that a group that starts from existing holdings does not see their whole value as a difference. Owner question Q13.
- Decision: 2026-12-22, planner: placed after story 4, as the owner asked; story 5 now comes after this story in the build order (no other dependency: dividends reach the chart through the cash).
- Assumption: closes and rates are stored from ten years back (runs, E04-REQ-06; `store_rates`), so the history of a group that starts today is complete; points before the first stored rate of a currency are incomplete and say so.
- Touch point: story 7 (splits move the holdings) adds a case to its verification: a confirmed split leaves no jump in the chart.
- Note (2026-12-22, story 9 build): the "Not here" line above predates E05-REQ-103; the time-weighted return is in, NAIC unit values and members' shares stay out. Taken without the owner, conservative (owner questions in the PR): the first point is the first Friday on or after the first entry, and the return starts from the value at the end of the first entry's day; a period one of whose points leaves an amount out (no price, no rate) is left out of the return and named; a period touching a provisional point is left out of the return and named (INV-6), and the value line breaks there; until story 7, a confirmed split not yet read into a holding leaves its value out of the points from the split's date, as on the Portfolio page, so "no jump" is verified with story 7.
