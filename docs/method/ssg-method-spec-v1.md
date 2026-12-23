# steadyinvest — SSG Method Specification (v1)

**`method_version`: `ssg-1.8.0`**
**Status:** authoritative oracle for the calculation engine (`steadyinvest-core`) and its golden tests.
**Independent project — not affiliated with NAIC / BetterInvesting.** This document specifies the
*method* (formulas, ratios, thresholds — which are not protectable). It uses **neutral labels** and
does **not** reproduce NAIC marks, logos, verbatim instructional prose, or the copyrighted form
layout. Source grounding: `docs/NAIC/Stock Selection Guide Tutorial.pdf` (cited as *Tutorial pNN*)
and the SSG Handbook.

> **How this spec is binding.** Every numeric threshold and formula here is mirrored by a typed
> constant in `steadyinvest-core` (`core::method`, `core::rounding`, `core::quality_flags`,
> `core::method_version`). Changing any of those constants **requires** bumping `METHOD_VERSION`;
> a change-detection test enforces it. By the Foundational Invariant, a `method_version` change
> re-addresses (invalidates) every derived verdict — never a silent change.

All calculations run in the **security's native currency** (FX only at the portfolio layer, out of
scope here). All money/ratio math is **exact decimal** (`rust_decimal`), never `f32`/`f64`.

**Version history**

| `method_version` | Change |
|---|---|
| `ssg-1.0.0` | Initial normative spec. |
| `ssg-1.1.0` | **Additive, zero behavioral change.** Absorbed as normative text the interpretations recorded while implementing Stories 1.7–1.9 (issues #12, #13, #15) — every rule marked *(absorbed at ssg-1.1.0)* below was already the engine's behavior under `ssg-1.0.0`. |
| `ssg-1.2.0` | **Additive: the historical inputs are defined (§0).** A year is the company's fiscal year; its high/low prices are the fiscal year's (not the calendar year's); its EPS is the reported diluted EPS (never an adjusted, non-GAAP one). The engine's formulas, thresholds and scales are unchanged; the provider mapping follows §0 from this version (found on a real NVDA.US fetch, 2026-09-26: calendar-year prices beside January-fiscal-year EPS, and EODHD's non-GAAP `epsActual`), so a study fetched under `ssg-1.2.0` can show other figures than the same study fetched before. A stored study keeps its figures until the user fetches again. |
| `ssg-1.3.0` | **Verdict rule: an undefined U/D ratio meets the « U/D ≥ 3 » criterion (§1, §9).** When the current price is at or below the forecast low the downside is nil and the upside positive: the ratio is unbounded (∞ ≥ 3), the price deep in the buy range [NAIC], so the criterion is **met** — under `ssg-1.2.0` and before it was withheld (unmet by insufficiency). An *unknown* ratio (missing inputs, degenerate range) still withholds it. Formulas, thresholds and scales are unchanged; the rule is a fingerprinted constant (`core::method::UD_UNDEFINED_MEETS_TARGET`). A study priced at or below its forecast low can now be a quality-and-value candidate. A frozen verdict keeps the method it was frozen under and is never recomputed: beside a live verdict computed under `ssg-1.3.0` it reads as differing, the method named as the cause (FR68) (réconcilié 2026-10-03 : décision Guy H). |
| `ssg-1.4.0` | **The zones, the prices outside the range and the dividend-supported low follow the Handbook (§4, §9; owner decisions, Guy 2026-12-16).** (1) Zones of **25 / 50 / 25 %** of the forecast range instead of equal thirds (Handbook p. 51; thirds were the 1996 form's): the Buy zone now ends where the upside/downside ratio is 3. (2) A price **below the forecast low** means the forecast is to review (Handbook p. 52) and one **above the forecast high** is beyond the Sell zone: neither has a favourable criterion. This reverses the `ssg-1.3.0` rule for a price below the low; at a price **equal** to the low the ratio stays undefined and its criterion met. (3) The dividend-supported low divides by the **highest** yield of the §3 window, not the average (Handbook p. 50). Fingerprinted: `outer_zone_share`, `PRICE_OUTSIDE_RANGE_WITHHOLDS_CRITERIA`, `DIVIDEND_SUPPORTED_YIELD`. |
| `ssg-1.5.0` | **Growth comes from the trend line (§1; owner decisions, Guy 2026-12-16 and 17).** The historical growth of sales and of EPS is that of the least-squares line on the logarithms of at most the last ten years, instead of the rate between the first and last years. Every growth projection (§1 high EPS, §5 average EPS) starts from the line's value in the latest kept year, instead of that year's own EPS. Without a judged growth nor an entered EPS, the engine proposes the line extended as high estimate, marked as proposed: it never supports a full verdict (§5). A member can exclude years; a kept year of zero or less gives no line. Two warnings that block nothing: growth above 20 %, spread above 25 %. Fingerprinted: `GROWTH_METHOD`, `TREND_YEARS` and the two thresholds. |
| `ssg-1.6.0` | **The average yield and the management ratios follow the Handbook (§2, §5, §2 flags, §9; owner decision, Guy 2026-12-22: « respecter la méthode au mieux »).** (1) The **average yield** of §5 is the average payout of §3 ÷ the judged average high P/E (Handbook p. 56-57; Calculation Reference « Projected Yield (using Forecast High P/E) »), instead of the average projected EPS × the average payout ÷ the present price (Tutorial p. 21): on the Handbook's example (O'Hara Cruises) 1.04 % instead of 1.51 %, and a total return of 12.8 % instead of 13.3 %, as the Handbook prints. It no longer needs a judged growth nor the price; the average EPS and the average dividend of the five years, which only served the old formula, are no longer outputs. (2) The **return on equity** divides the EPS by the mean of the book values per share at the end of the year before and at the end of the year (Calculation Reference « % Return on Equity »), instead of the year-end figure alone; a year without a year before, or with a book value ≤ 0 at either end, has none, never the year-end figure. (3) The **trend** of the pre-tax margin and of the ROE is up or down when the latest year differs from the five-year average by at least **2 % of that average** (Calculation Reference « Pre-Tax Profit Margin Trend », « %Earned on Equity Trend »; owner question Q-A, default relative), instead of 0.5 percentage point. The four criteria of the verdict do not change. Fingerprinted: `trend_band_share` (replaces `trend_even_band_pp`), `TREND_ON_SHOWN_VALUES`, `ROE_EQUITY`, `AVERAGE_YIELD`. A validation keeps its frozen figures; its reading at today's price shows the new yield and return. |
| `ssg-1.7.0` | **The earnings projection starts from the trailing twelve months (§1; owner decision, Guy 2026-12-22: « respecter la méthode au mieux », reversing the line of 2026-12-16).** The **starting point of the projections** is a judgment of the member with the three options of the current NAIC tools: the **trailing twelve months** (default; Handbook p. 49: "the starting point is $5.82 ... in the Current/TTM line"), the **latest fiscal year**, or the **trend line** (its value in its latest kept year, the rule of ssg-1.5.0 and ssg-1.6.0). The estimated high EPS derived from a judged growth is start × (1 + growth)^5 (Calculation Reference « 5 Yr EPS Forecast Value »), the proposal start × (1 + growth of the line)^5; from the trend line the exponent stays the years from its latest kept year to the horizon. Trailing twelve months absent, ≤ 0, in another currency than the statements or ending before the latest fiscal year ⇒ the latest fiscal year, with the reason; that year's EPS ≤ 0 ⇒ no estimate, with the reason. The sales projection follows the same start; for the trailing twelve months, which are not stored for sales, the latest fiscal year's sales, said so. A projection needs the trend line still (a kept loss stops it). On the Handbook's example 5.82 × 1.1^5 = 9.37, forecast high 261.51 (printed 261.30); on g02 the estimated high EPS goes from 2.5937 to 2.8023 and the total return from 22.67 % to 24.55 %. A validation records its start (value, basis, period) and is read at today's price from it, on the shares of now; one recorded before ssg-1.7.0 is read from the trend line (owner question Q-C, default). Fingerprinted: `PROJECTION_START_DEFAULT`. |
| `ssg-1.8.0` | **The sales projection starts from the trailing twelve months (§1; owner decision Q-B, Guy 2026-12-23: « essayons de suivre la méthode du NAIC »).** The sales projection starts from the same basis as the EPS projection, as in the current NAIC tools (BetterInvesting, "Why are there three Projection Starting Points": the starting points apply to sales and EPS): for the trailing twelve months, the sum of the sales of the periods of the trailing EPS, computed at the fetch with it from the same served periods (the rules of the trailing EPS, AD-4) and stored as a `trailing_sales` fact of the same period; none is written when the trailing EPS cannot be. The sales start uses the fact that ends with the trailing EPS in use, so the two starts never use twelve months that differ: otherwise — no trailing EPS in use, trailing sales that end elsewhere (`ttm_sales_not_same_end`), no trailing sales for it at all, not collected yet (`ttm_sales_not_collected`: a study fetched before ssg-1.8.0, until its next fetch), a sum ≤ 0, another currency than the statements, or older than the latest fiscal year — the sales projection starts from the latest fiscal year's sales, with the reason. Under ssg-1.7.0 the latest fiscal year's sales stood in, « no trailing twelve months of sales ». Example: quarters of 420, 430, 440 and 450 start at 1 740 instead of the fiscal year's 1 610.51, and at 10 % give 2 802.2874 five years ahead instead of 2 593.7424601. No figure of the verdict uses the sales start: no zone, forecast price, criterion or return changes, nor any reference case; the inputs digest gains the observation `ttm_sales_start`. |

---

## 0. Historical inputs — what a year's figures are *(added at ssg-1.2.0)*

The engine takes the yearly figures as given; this section fixes what they must BE, so that a
provider mapping (or a manual entry) feeds the method the figures the method is defined on.
[Tutorial p6, p13–14; SSG Handbook]

- **A year is the company's fiscal year**, labelled by the calendar year in which it ENDS (a fiscal
  year ended 28 January 2024 is « 2024 »), with one exception: a 52/53-week year that ends in the
  **first seven days of January** is labelled by the PREVIOUS year (a « Saturday nearest
  31 December » year ended 2 January 2021 is « 2020 », as the company names it). Without the
  exception such a company would show two ends in one calendar year and lose a fiscal year, and
  the gap between two labels would no longer be the gap between the years (§1 growth). *(Owner's
  decision, G3 review of ssg-1.2.0, 2026-09-26.)* Every yearly figure of that label — `sales`, `eps`,
  `high_price`, `low_price`, dividend, pre-tax profit, book value — covers that same fiscal year.
- **`high_price` / `low_price`** are the highest and lowest daily prices of that fiscal year: from
  the day after the previous fiscal-year end through the fiscal-year end, in today's shares (every
  price before a split restated by that split). Not the calendar year's: for a company whose year
  does not end in December, a calendar-year high/low beside the fiscal-year EPS skews the high
  and low P/E of §3.
- **`eps`** is the **reported diluted EPS** of the fiscal year (as published under GAAP / IFRS: net
  income attributable to the common shares ÷ the diluted weighted-average share count), restated
  into today's shares — never an « adjusted », « operating » or other non-GAAP figure. When the
  reported figure is not available the year's EPS is **absent**, never replaced by an adjusted one.
- The **fiscal year in progress** (not yet reported) is not a history year: it has no annual
  statements, and a study's history holds complete fiscal years only.
- A fiscal year that is **not 12 months long** (a stub or transition year after a change of year
  end) keeps its real period: its prices cover that period, never a period cut or padded to
  12 months, and its length is reported so that the §3 `fiscal_period_misalignment` flag names it.

Provider mappings *(ssg-1.2.0)*:

- **EODHD — prices.** The daily bars are reduced into the fiscal years of the **income statement's**
  yearly dates (the statement of the year's sales and EPS; a date served only by the balance sheet
  or the cash flow is no fiscal-year end). Between two reported ends more than 18 months apart
  (560 days, with room for a 52/53-week year's drift: a missing statement), one-year periods are
  filled in; a shorter gap is one reported period. Two reported ends within 14 days of each other
  are one end served twice: the later one stands.
  A response without any yearly income statement falls back to calendar years: there is no fiscal
  calendar to follow, and such a response has no sales, so its rows never enter a study.
- **EODHD — EPS.** The reported diluted EPS is computed from one fiscal year's statements of the
  SAME date: `netIncomeApplicableToCommonShares` ÷ the balance sheet's
  `commonStockSharesOutstanding`, because EODHD's `Earnings.Annual.epsActual` is its non-GAAP EPS.
  When the applicable-to-common figure is not served, `netIncome` stands for it unless a non-zero
  `preferredStockAndOtherAdjustments` is reported (then the EPS is absent). An ABSENT adjustment is
  read as none: an exception to « absent, never zero » accepted by the owner (G3, 2026-09-26). On
  the real fetch of 2026-09-27 every year of the four companies checked served the
  applicable-to-common figure, so the exception was not exercised.
- **EODHD — verified on a real fetch** (2026-09-27, with the owner: NVDA.US, AAPL.US, NESN.SW,
  JPM.US; fiscal years 2020–2025):
  - `commonStockSharesOutstanding` is the **diluted weighted-average** count: the computed EPS
    matches the published diluted EPS within 0.3 % for all four (AAPL 2023 6.134 / 6.13, JPM 2023
    16.228 / 16.23, NESN 2023 4.233 / 4.24, NVDA FY2023 0.1742 / 0.174). The period-end
    count (`outstandingShares`) would overstate Apple's EPS by ~1.5 %. EODHD's `epsActual`, by
    contrast, strays far from the reported figure (NVDA FY2023 0.333; NESN 2021 8.20 against 6.06).
  - The trailing-twelve-months EPS of the current P/E (§1 relative value),
    `Highlights.EarningsShare` (= `DilutedEpsTTM`), is the **reported** figure: NVDA 7.91 = the
    sum of its last four reported quarters (the adjusted sum is 7.01); AAPL, JPM and NESN (half-
    yearly) within 1.2 % of the reported sum.
  - EODHD dates a statement at the END OF THE MONTH its fiscal year closes in (NVDA: 2026-01-31
    for a year closed on 25 January), so the bars between the real end and the month end are
    counted in the fiscal year that CLOSES, not in the next one. Accepted: at most six trading
    days, a yearly high or low, no EPS moved. The user is told in the glossary (« Cours haut et
    bas (EODHD) »), with the remedy: check against the annual report, correct the cell.
- **Twelve Data** serves no statement and no fiscal calendar: its price-only years are calendar
  years and never enter a study's history.

## 1. SSG output set (FR4)

The engine consumes a study's historical inputs (≥ up-to-10 years) + judgment inputs and produces,
deterministically, the following output set, organised by the five method sections.

### §1 — Growth (Visual Analysis)
Inputs: yearly `sales`, `eps`, `high_price`, `low_price` (historical); recent quarter + year-ago
quarter sales/EPS (optional). Outputs:
- **Historical sales growth** and **historical EPS growth**: the yearly growth of the trend line of
  each series *(from ssg-1.5.0; the rate between the first and last years before)*. The straight line
  a member draws through the points of the logarithmic chart, calculated. [Tutorial p9–10]
- **Recent quarterly % change** (sales, EPS): `(latest − year_ago) / year_ago × 100`. [Tutorial p6]
- **Projected (judgment) future sales/EPS growth %** and the resulting **estimated high EPS** and
  **estimated low EPS** for the forecast horizon (default 5 years). EPS may be projected directly or
  via the revenue projection ("preferred procedure"). [Tutorial p10–11, p17–18]

Normative details *(absorbed at ssg-1.1.0)*:
- **Trend line** *(from ssg-1.5.0)*: the least-squares straight line through `ln(value)` against the
  fiscal year, over the **usable** years of the last **ten** fiscal years counted from the latest
  usable one, without the years a member excludes. An excluded year is not replaced by an older one,
  and the other years keep their dates. The same excluded years apply to sales and to EPS.
  - **growth** = `exp(slope) − 1`; **spread** = `exp(σ) − 1`, σ being the population standard
    deviation of the logarithmic distances to the line; **gap** = latest usable year's EPS ÷ the
    line's value that year − 1. The three are percentages rounded to 6 decimals, so that the
    approximations of `ln` and `exp` never cross a threshold.
  - **No line, with its reason**: a kept year whose value is ≤ 0 (the year is named — among usable
    years, the engine never leaves one out by itself; an unusable year, loss or not, is not in the line), fewer than two kept years, or figures out of range. The growth is
    then unknown and nothing is projected from it.
  - **Warnings** on the EPS line, which block nothing: growth **> 20 %** a year, spread **> 25 %**
    (none at exactly the threshold).
- **Starting point of the projections** *(from ssg-1.7.0)*: a member's judgment, never an agent's,
  with three options [Handbook p49; BetterInvesting, "Why are there three Projection Starting
  Points"]: **trailing twelve months** (default, "most current": the trailing EPS fact, the one of
  the current P/E, in the statements' currency); **latest fiscal year** (the latest usable year's
  EPS or sales, skipping the years the member left out of the lines, which the start names; the
  exponent is then the years up to the horizon); **trend line** (its value in its latest kept year — the rule before ssg-1.7.0).
  The trailing twelve months absent, ≤ 0, in another currency than the statements, or of a period
  ending before the end of the latest fiscal year (by month when the fiscal year's closing month is
  known, by year otherwise) ⇒ the **latest fiscal year**, with the reason; its EPS ≤ 0 too ⇒ no
  estimate, with the reason. The sales projection starts from the same basis *(from ssg-1.8.0)*:
  the trailing twelve months of sales are the sum of the sales of the periods of the trailing EPS,
  written at the fetch in the same step as it (none when it cannot be written); no trailing EPS in
  use, trailing sales not ending with it, a sum ≤ 0, another currency than the statements or a
  period ending before the latest fiscal year ⇒ the latest fiscal year's sales, with the reason.
  Each start is shown with its value, basis and period.
- **Estimated high EPS**, in this order: the EPS a member **entered**; else the start grown at the
  **judged** rate up to the horizon (exact integer power; Calculation Reference "5 Yr EPS Forecast
  Value = EPS × (1 + Forecast EPS Growth Rate)^5"); else the start grown at the line's rate (from the
  trend line: the line itself extended), as a **proposal**. The horizon is five years after the
  latest usable year: from the trailing twelve months or the latest fiscal year the exponent is 5;
  from the trend line it is the years from its latest kept year, so the growth also covers the
  latest years excluded. Without a trend line nothing is projected, even at a judged growth.
- **A validation keeps its start** *(from ssg-1.7.0)*: the start's value, basis and period are a
  figure of the validation (`FrozenVerdict.projection_start`), read on the shares of now after a
  split; the reading at today's price uses it, so a new trailing twelve months never moves a
  validated forecast range. A validation before ssg-1.7.0 recorded none: it is read from the trend
  line (owner question Q-C, default). A typed high EPS uses no start: its validation records none.
- **Start re-confirmed on new data** *(lead decision 2026-12-22)*: with a derived high EPS, a start
  the member chose other than the trailing twelve months is one of the judgments to confirm again in
  the review of new data (E04-REQ-76).
- **The proposal fills the high estimate only.** The low estimate waits for a member's judgment (the
  §5 average EPS that also waited is no output from ssg-1.6.0).
- **Estimated low EPS is direct-only:** a low-EPS judgment is not a growth projection; absent ⇒
  **unknown**.
  *Recorded guidance (2026-09-24, from use — non-normative, the engine is unchanged):* the
  estimated low EPS is the **downside case** over the horizon — the latest reported EPS, or lower
  (a recession year), **never a point on the growth trend**. It multiplies the judged average low
  P/E to give forecast-low option (a), so an over-optimistic low EPS lifts the forecast low above
  the present price and the study reads « below the band » although the data are right (seen on a
  fast-growing security: trend-low 18 vs latest EPS 4.09 → forecast low 619 vs price 225). The UI
  proposes the latest EPS for this field and says so under it.
- **Projection with growth < −100 %/yr ⇒ unknown** (the growth factor turns negative; no power is
  taken on a negative base).
- **Quarterly % change with a year-ago value ≤ 0 or absent ⇒ unknown** (a non-positive base has no
  meaningful percent change).
- **Quarterly observations bypass normalization:** they are caller-supplied in post-split,
  native-currency terms.

### §2 — Management
For each year and as a **5-year average** + **trend** (up / even / down):
- **% pre-tax profit on sales (PTP)** = `pre_tax_profit / sales × 100`. If only after-tax net profit
  and tax rate are available: `pre_tax_profit = net_profit / (1 − tax_rate)`. [Tutorial p11–12]
- **% earned on equity (ROE)** = `eps / mean(book_value_per_share of the year before,
  book_value_per_share of the year) × 100`, both on today's shares *(from ssg-1.6.0; the year-end
  book value alone before)*. [Handbook p25; SSG Calculation Reference « % Return on Equity »: net
  income ÷ the average of the equity at the start and at the end of the year — applied to the
  per-share figures a study holds, equal to it when the share count is unchanged over the year]
- 5-year average = arithmetic mean of the last 5 usable years. Trend = comparison of the latest year
  to the 5-year average (see quality flags). [Handbook p24–25]

Normative details *(absorbed at ssg-1.1.0)*:
- **Trend reading** *(from ssg-1.6.0)*: the **latest usable year's** ratio compared to the 5-year
  average: **up** when `latest − average ≥ 2 % × |average|`, **down** when
  `average − latest ≥ 2 % × |average|`, **even** otherwise; equal values are even (an average of 0
  has a band of 0). Both sides are first rounded as shown, to one decimal (`TREND_ON_SHOWN_VALUES`),
  so that the figures on the form give the trend it shows. Exact decimals. [SSG Calculation Reference « Pre-Tax Profit Margin Trend »,
  « %Earned on Equity Trend »: "if last FY value >= 2% of last 5-year average", read as 2 % of the
  average, not 2 percentage points — owner question Q-A, default] Until ssg-1.5.0: even within
  ±0.5 pp, inclusive.
- **ROE without a year before** *(from ssg-1.6.0)*: the year before absent from the canonical years,
  or without a book value ⇒ the year's ROE is **unknown**, never the year-end figure, and the
  average runs over the other years. A book value ≤ 0 at either end ⇒ unknown; the finding
  `negative_or_zero_denominator` is raised only by the year whose own book value it is (when that
  year has an EPS), never by the year after.
- **Averaging window:** the last 5 **usable** years; within the window, a year whose ratio is
  `unknown` is excluded from the mean (mean over the remaining years).
- **PTP with `sales ≤ 0`:** raises `negative_or_zero_denominator` — the §3 key extends to a
  present-but-non-positive **sales** denominator.

### §3 — Price–Earnings history (last 5 years)
Per year, then averaged over 5 years:
- **High P/E** = `high_price / eps`; **Low P/E** = `low_price / eps`. [Tutorial p13–14]
- **% payout** = `dividend_per_share / eps × 100`. [Tutorial p14]
- **% high yield** = `dividend_per_share / low_price × 100`. [Tutorial p14]
- **Average high P/E** = mean of 5 yearly high P/Es; **Average low P/E** = mean of 5 yearly low P/Es;
  **Average P/E** = `(avg_high_pe + avg_low_pe) / 2`. [Tutorial p15]
- **Average % payout** = mean of 5 yearly payouts. **Average low price** = mean of 5 yearly low prices.
- **Current P/E** = `current_price / (Σ last 4 quarterly EPS)`. [Tutorial p15–16]
- **Relative value** = `current_pe / average_pe × 100` (ideal < 100%). [Tutorial p16]

Normative details *(absorbed at ssg-1.1.0)*:
- **Current P/E with TTM EPS ≤ 0** also raises `negative_or_zero_denominator` (context `ttm_eps`,
  study-level), mirroring the per-year EPS-denominator rule (see also §9).
- **Average low price carries no exclusion rule:** mean of the window's low prices **as reported**.

### §4 — Risk & reward (zoning)
- **Forecast high price** = `avg_high_pe(judged) × estimated_high_eps`. [Tutorial p17]
- **Forecast low price** = the user-selected option among:
  (a) `avg_low_pe(judged) × estimated_low_eps`; (b) average low price of last 5 years;
  (c) a recent severe market low; (d) **price the dividend will support** =
  `present_dividend / (highest_yield/100)`. **Constraint: forecast low ≤ current price.** [Tutorial p18–19]
- **Range** = `forecast_high − forecast_low`; **quarter** = `range × 25 %`. Zones *(from ssg-1.4.0; equal thirds before)*:
  - **Buy** = `[forecast_low, forecast_low + quarter]`
  - **Neutral/Hold** = `(forecast_low + quarter, forecast_high − quarter]`
  - **Sell** = `(forecast_high − quarter, forecast_high]`
  [Handbook p. 51]
- **Present-price zone** = which of Buy/Neutral/Sell the `current_price` falls in.
- **Upside/downside ratio (U/D)** = `(forecast_high − current_price) / (current_price − forecast_low)`.
  [Tutorial p20]

Normative details *(absorbed at ssg-1.1.0)*:
- **Option (d) divisor:** the **highest yield** of the §3 window (`highest_yield_pct`) *(from
  ssg-1.4.0 — Handbook p. 50; the average before)*; option (d) is **not selectable** when it is ≤ 0 **or unknown**.
- **Present price outside `[forecast_low, forecast_high]` ⇒ zone unknown** (zones are defined only
  over the range). A price above the high side raises **no** finding — the §4 constraint binds only
  the low side.
- **Price position** *(from ssg-1.4.0)*: below the forecast low ⇒ **forecast to review**; above the
  forecast high ⇒ **beyond the Sell zone**; else in range. In the first two cases **no criterion is
  met**: the U/D and Buy-zone criteria are unmet, and the two others are **withheld** when they would
  have been met — a state of its own, not « unknown », since their figures are known. Each side needs
  only its own forecast price. In a degenerate range no price is beyond the forecast high.
- **The dividend-supported low is rounded to 10 decimals**, so that a price equal to it is at the low.
- **Degenerate range (`forecast_high ≤ forecast_low`) ⇒ zones and U/D unknown**, never inverted
  bands. A range so small the zones collapse at `Decimal`'s 28-digit precision limit is likewise
  treated as degenerate (strict zone ordering by construction, NFR-C3).

### §5 — 5-year potential
- **Present yield** = `present_full_year_dividend / current_price × 100`. [Tutorial p21]
- **Average yield** *(from ssg-1.6.0)* = `avg_payout_pct / judged_avg_high_pe` (a percent, as the
  payout is one); **unknown** when either is absent or the judged P/E is ≤ 0. It needs neither the
  price nor a judged growth. [Handbook p56–57: O'Hara Cruises 28.9 % ÷ 27.9 = 1.0 %; SSG
  Calculation Reference « Projected Yield (using Forecast High P/E) »] Until ssg-1.5.0: the mean of
  the projected yearly EPS × the average payout ÷ the current price [Tutorial p21]; the average EPS
  and the average dividend are no longer outputs. The prudent return on the average P/E that the
  NAIC tools also show is not computed (Handbook p57: members mainly use the high P/E).
- **Projected price appreciation %** = `(forecast_high − current_price) / current_price × 100`.
- **Projected total annualised return %** = annualised appreciation (current_price → forecast_high over
  the horizon) **plus** average yield. (Study return projection uses the **gross** dividend.)

Normative details *(absorbed at ssg-1.1.0)*:
- **`current_price` absent or ≤ 0 ⇒ every §5 output of the price is unknown** (the present yield, the
  appreciation and the total divide by, or are relative to, the current price); the average yield is
  not, from ssg-1.6.0.
- **The total requires both terms:** the annualised appreciation AND the average yield must both be
  known; either `unknown` ⇒ the total is `unknown` — never a silent 0-yield assumption. (Display
  layers may separately surface the appreciation-only figure, honestly marked, when only the average
  payout is missing and the judged average high P/E is there; that is presentation, not method.)

### Verdict (derived, neutral — see FR13)
A **fact-only** verdict states the present-price zone and the supporting figures. A study is a
"quality-and-value" candidate when ALL hold (these are *facts surfaced*, never a recommendation):
- U/D ratio ≥ **3.0** [Tutorial p20] — an **undefined** ratio (§9: current price = forecast low, the
  upside unbounded) meets it, an *unknown* one does not *(from ssg-1.3.0 —
  réconcilié 2026-10-03 : décision Guy H)*; **and** relative value < **100%**; **and** present price in the
  **Buy** zone; **and** projected appreciation implies roughly doubling over 5 years (≈ 15%/yr) —
  normative comparator: projected appreciation **≥ 100 %**, inclusive, consistent with the U/D
  `≥ 3.0` criterion *(absorbed at ssg-1.1.0)*. [Tutorial p20]
The verdict is **degraded/withheld** when a load-bearing input is unvalidated or the study is
low-confidence (FR12 — see §5/§6 below).

---

## 2. Quality-flag thresholds (FR7)

Quality flags are **methodology** signals (distinct from plausibility warnings). Each:
`(metric, comparator, threshold, severity)`. v1 set:

| Key | Rule | Severity |
|-----|------|----------|
| `ptp_trend_declining` | 5-yr PTP trend is **down** (recent < earlier beyond the even-band) | warn |
| `roe_trend_declining` | 5-yr ROE trend is **down** | warn |
| `roe_low` | latest ROE < **10%** | info |
| `eps_lags_sales` | EPS growth < sales growth, both of the trend lines (margin compression) | info |
| `high_debt` | total debt is sizeable vs the firm's own history (flag for review; no hard ratio in v1). **Not raisable in v1** *(absorbed at ssg-1.1.0)*: the canonical financials carry no debt field, so the engine has no input to compare — the key stays pinned in the catalog (a typed-key test asserts it is the only unraisable entry); adding a debt input is a future contract + normalize + engine change. | info |
| `projected_high_pe_aggressive` | judged future **high P/E > 20** | warn |
| `projected_high_pe_implausible` | judged future **high P/E > 25** → re-evaluate | warn |
| `ud_below_target` | U/D ratio < **3.0** | info |
| `ud_extreme` | U/D ratio > **15.0** (reconsider high/low) | warn |
| `relative_value_high` | relative value ≥ **100%** (current P/E ≥ average) | info |

**Shown flags (presentation, not a method change):** of the two high-P/E flags only the higher
threshold is shown (owner decision 2026-09-26), by one rule `core::ssg::shown_quality_flags` shared by
the study screen and its PDF (« Signaux de qualité », « — » when not assessable), the comparison and the
review (réconcilié 2026-10-01 : PR #278, PR #285).

**Trend band** *(from ssg-1.6.0)*: a 5-yr trend is *up* when the latest year exceeds the 5-yr average
by at least **2 % of the average**, *down* when it falls short of it by at least as much, *even*
otherwise (`core::method::trend_band_share` = 0.02). [SSG Calculation Reference] Until ssg-1.5.0:
even within ±0.5 percentage point [Tutorial p12 "vary by just a few tenths"].

---

## 3. Plausibility rules (FR10)

Plausibility issues are **input-data** warnings (distinct from quality flags and from the review tag):

| Key | Detection rule |
|-----|----------------|
| `split_series_break` | year-over-year EPS or price jumps by a factor ≥ **1.5** or ≤ **0.67** inconsistent with sales (candidate unadjusted split / series break) |
| `currency_mismatch` | a cell's currency ≠ the study's native currency |
| `fiscal_period_misalignment` | reported period length ≠ ~12 months, or fiscal-year-end shift between consecutive years |
| `out_of_bounds_ratio` | computed PTP or ROE outside **[−100%, +100%]**, or P/E outside **[0, 200]** (the chart axis bound) |
| `negative_or_zero_denominator` | EPS ≤ 0 used as a P/E denominator, or book value ≤ 0 for ROE → mark `unknown/insufficient`, never coerce to 0 |
| `low_price_above_current` | a selected forecast low price > current price (violates the §4 constraint) |

Plausibility warnings never block computation; they surface at the cell.

**Currency, at the fetch (app layer, before anything reaches the engine):** a provider **listing**
currency other than the study's (or than the currency chosen for an examination) is **refused** —
nothing applied, named to the owner. A listing quoted in a currency's hundredths (GBX, GBp → GBP;
ZAc → ZAR; ILA → ILS — exact codes, the case carries the meaning) is **converted at the fetch**
(ingestion, before normalization): every price figure — each year's high and low, the latest close,
the price-only holdings close — is divided by 100 exactly (decimal, never rounded), the listing
currency becomes the major one, and the provider's code is recorded on the study and named in the
traceability. Statement figures (sales, EPS, dividend and book value per share) and the trailing
EPS are served in a major currency and are never divided; a statement amount that states no
currency of its own is labelled in the major currency, not in the hundredths code (réconcilié
2026-10-03 : revue PR #291). Vérifié 2026-10-03 sur ULVR.LSE (the one real fetch the owner
authorised): the listing is `GBX` (latest close 4483.5 pence); `Highlights.EarningsShare` 2.18 is in
GBP — the response's own P/E 20.5665 is 44.835 GBP ÷ 2.18 — and the served dividend figures are in
GBP as well; the statements carry their own `currency_symbol`. A London listing may report its
statements in a **third currency** — Unilever reports in EUR: neither the pence nor the pounds of
its listing. Those statements are neither divided nor relabelled; they fall under the
mixed-currency rule below (applied with the named warning « comptes publiés en EUR, cotation en
GBP »), while the trailing EPS stays in the listing's major currency. The price-only refresh of a holding converts its
close when the study's last fetch recorded the hundredths code; when the unit is **unknown** — the
linked study was never fetched from the provider (typed, from an AI draft) and its venue quotes in
hundredths (London, Johannesburg, Tel Aviv) — the close is **refused**, named, and nothing is
applied (no price, no trailing-stop ratchet, no price history) until the study is fetched once; a
study in the hundredths code itself (`GBX`) is told the major currency it belongs in (réconcilié
2026-10-03 : revue PR #291). Statements **reported** in another currency than the listing are
**applied with a named warning**, per the rule above (réconcilié 2026-10-01 : PR #277 ; conversion
des centièmes, décision Guy 2026-10-01). Décision Guy 2026-10-01 (réconcilié 2026-10-03) : comptes publiés dans une autre devise que la cotation — acceptés avec l'avertissement nommé, jamais bloqués (NOVN, ABB : cotés en CHF à SIX) ; une conversion au taux moyen de chaque exercice reste à proposer en story.

**`split_series_break` — normative detection rule** *(absorbed at ssg-1.1.0; quantifies
"inconsistent with sales")*:

- Detection runs on the **post-adjustment** series (declared splits already applied): a correctly
  declared split never trips the detector.
- Per field (`eps`, `high_price`, `low_price`), year `t` is flagged when its y/y factor is
  **≥ 1.5 or ≤ 0.67 — boundary values included** (normative comparators, §7), **and** the sales y/y
  factor does **not** move beyond the same band **in the same direction**: an up-jump is "explained"
  only if the sales factor is also ≥ 1.5; a down-jump only if sales is also ≤ 0.67. **Absent** sales
  (either year missing, or prior-year sales = 0 ⇒ no factor) or an **opposite/in-band** sales move ⇒
  still flagged.
- A `None`/zero **prior-year** value yields **no factor and no flag** (absence of evidence is not
  evidence — and no division panic).
- Only **calendar-consecutive** years compare (`t = t−1 + 1`); a gap in the reported series is not
  "year-over-year".
- **Flag only** — values pass through unchanged; the system never auto-corrects.
- The low bound is **pinned at `0.67`**, deliberately not the non-terminating exact reciprocal `2/3`
  (marginally more sensitive on the down side; kept as the normative constant).
- A **sign-crossing** factor (e.g. EPS −1.00 → +1.10, factor −1.1 ≤ 0.67) satisfies the rule and is
  flagged: a sign-crossing is a notable series event worth surfacing even when no split is suspected
  (flag-only, never blocking).

---

## 4. "Usable year" & low-confidence rule (FR8)

- A year is **usable** iff all **load-bearing fields** are present and valid for that year:
  `sales`, `eps`, `high_price`, `low_price`. (Appendix A.)
- A study is **low-confidence** when **usable years < 5**. The engine still computes on available data
  and carries a queryable `low_confidence` state into the verdict (never a hard block). [PRD FR8]

## 5. "Load-bearing input" definition (FR12)

The verdict is **degraded or withheld** when any load-bearing input is missing, not validated (review
≠ ✓), or stale. Load-bearing inputs for the verdict:
- the per-year `sales`, `eps`, `high_price`, `low_price` of the usable years;
- the judgment inputs that determine the zones: `estimated_high_eps`, `estimated_low_eps`,
  `judged_avg_high_pe`, `judged_avg_low_pe` (or the selected forecast-low option), and `current_price`.

When nobody entered nor judged the high estimate, the engine uses its own proposal (§1): the input is
**proposed** and the verdict provisional at most, whatever the caller says of its validation *(from ssg-1.5.0)*.

The `FullVerdict` type (Story 1.11) is constructible **only** when every load-bearing input is `✓`
and not stale.

`current_price` carries its origin (provider + session date, or typed + date); a fetched price
becomes stale when a later refresh fails, which makes the verdict provisional (« Prix actuel —
périmé ») until the next successful refresh (réconcilié 2026-10-01 : PR #274). Any current price,
fetched or typed, is also stale once older than the age horizon — a whole number of trading days
(Monday–Friday, no holiday calendar), one by default, set in Réglages — counted from its session date,
else the date it was fetched or typed; the age is computed at read time, never stored (réconcilié
2026-10-01 : décision Guy, horizon d'âge du cours). The days are counted in the owner's local time;
a current price with no recorded origin (written before origins were recorded) has an unknown date
and is stale too — the verdict provisional, naming « Prix actuel — date inconnue » — until it is
typed or fetched again (réconcilié 2026-10-03 : décisions Guy, revue PR #293); so is a price whose
recorded date cannot be read. The date shown for a price's origin is the local day its age is
counted from (réconcilié 2026-10-03 : décision Guy D, PR #293).

## 6. Banned-verb list (FR13) — posture gate

Scope: **system-generated** signals/labels/alerts/microcopy (NOT user free-text notes/rationale).
No system signal may contain an imperative action/recommendation verb. v1 banned set (case-insensitive,
whole-word, plus the French equivalents used in the UI):

`buy, sell, hold, purchase, acquire, dump, exit, enter, trade, invest, divest, recommend, suggest,
should, must, "ought to"` · French: `acheter, vendre, conserver, garder, acquérir, investir,
recommander, suggérer, devrait, "il faut"`

Allowed neutral framing states facts: e.g. "the present price is in the **Buy zone** you defined"
(zone is a **label**, not a command). Note: zone *labels* Buy/Neutral/Sell are nouns naming the
defined price bands and are permitted; the ban targets **imperative verbs** directed at the user.
*(This is a posture gate verified by a targeted test over system strings — not a blanket grep over all
text.)*

The zone-label exemption **extends to zone-derived field-path nouns** in golden deviation reports
(`risk_reward.zones.buy_top`, `verdict_facts.present_price_in_buy_zone`) — nouns naming the
user-defined bands, gated by a `core::golden`-local posture test *(absorbed at ssg-1.1.0)*.

## 7. Golden tolerance (FR9 / NFR-C2)

- **Zoning and the categorical verdict must match EXACTLY** (Buy/Neutral/Sell; quality-candidate
  yes/no).
- Derived **numeric** values must match within **±0.5%** relative (`|a − b| ≤ 0.005 × |expected|`).
  This is the **fixed method default** (`core::method::golden_relative_tolerance`); a test may compare
  with a tighter local epsilon, but changing this constant is a method change (it is fingerprinted).
  [PRD NFR-C2]

Golden-fixture policy *(absorbed at ssg-1.1.0)*:
- **Stale `method_version` ⇒ check failure.** A fixture whose `meta.method_version ≠ METHOD_VERSION`
  fails its check with a single `meta.method_version` deviation, **before** any comparison runs. A
  golden derived under an older method is re-validated by hand at each method bump — never silently
  replayed against the new method.
- **`fixture_format_version`** is a fourth version axis scoped to fixtures (distinct from
  `schema_version`, `METHOD_VERSION` and the app version), pinned to **1**; any other value is a
  parse error.
- In a fixture's `expected` block, the per-year tables (`management.per_year`, `valuation.per_year`)
  and `normalize_findings` are **optional** (omitted = not asserted). Every other expected field is
  presence-enforced: an **omitted** required field is a parse error; an explicit **`null`** means
  "expected unknown".

> **Normative comparators.** The operators in the threshold tables below and in §2 are **normative** —
> the engine must use exactly the stated comparator (`>`, `≥`, `<`, `≤`). The `core` constants pin the
> magnitudes; the comparators here pin the boundary behavior. (E.g. `> 20` excludes exactly 20.0;
> `relative value < 100%` for a quality candidate vs `≥ 100%` for the `relative_value_high` flag.)

## 8. Rounding mode & per-field display scale

- **Named rounding mode: half-up — `RoundingStrategy::MidpointAwayFromZero`** (e.g. 2.5 → 3). Chosen
  for fidelity to the paper-form convention; differs from `rust_decimal`'s default banker's rounding.
  **Rounding is applied ONLY at display**, never mid-calculation (calculations keep full decimal
  precision). [Architecture: "named rounding mode + per-field display scale ... only at display"]
- **Per-field display scale** (decimal places):

| Field group | Scale |
|-------------|-------|
| Prices (high/low/current/forecast/zone bounds) | 2 |
| EPS, dividend per share | 2 |
| P/E ratios (high/low/avg/current) | 1 |
| Percentages (PTP, ROE, payout, yield, growth, relative value) | 1 |
| Upside/downside ratio | 1 |
| Sales / large monetary aggregates | 0 |

---

## 9. Degenerate inputs & undefined cases (binding for the engine, Story 1.8)

The engine must never panic or emit a plausible-but-wrong number on a degenerate input. Each case
below resolves to either a typed `unknown/insufficient` result (carried into the verdict, which then
degrades/withholds) or a named plausibility/quality state — never a silent 0 and never a `Decimal`
division-by-zero panic.

| Case | Rule |
|------|------|
| **U/D denominator = 0** (`current_price = forecast_low`; the §4 constraint allows equality) | U/D is **undefined** → the U/D criterion is **met** (∞ ≥ 3: no downside left, the upside unbounded) — from `ssg-1.3.0`. An *unknown* ratio withholds it. Surface as a state, not a number: « ∞ » (« illimité » in the PDFs), never « — », which stays for an unknown ratio. |
| **U/D denominator < 0** (`current_price < forecast_low`) | U/D is **unknown**, the forecast is **to review** and no criterion is met — from `ssg-1.4.0` (owner, 2026-12-16, reversing decision H of 2026-10-01). Also raises `low_price_above_current`. |
| **A kept year with a value ≤ 0** (from `ssg-1.5.0`; the first and last years only before) | No trend line: the growth is **unknown**, never 0, and the reason names the year. Nothing is projected until a member excludes it. |
| **Current P/E with TTM EPS ≤ 0** (`Σ last 4 quarterly EPS ≤ 0`) | Current P/E **unknown** → relative value and `relative_value_high` are **unknown** (not computed); verdict's relative-value criterion is unmet-by-insufficiency. |
| **Per-year P/E with EPS ≤ 0** | that year's P/E is `unknown` (`negative_or_zero_denominator`), excluded from the 5-yr P/E averages. |
| **ROE with book value ≤ 0** (the year's, or from ssg-1.6.0 the year before's) | ROE `unknown` (`negative_or_zero_denominator` raised by the year of that book value only), excluded from the 5-yr ROE average/trend. Without a year before, the ROE is `unknown` without a finding (ssg-1.6.0). |
| **PTP gross-up with `tax_rate ≥ 1`** | `pre_tax_profit = net_profit / (1 − tax_rate)` is **unknown** (non-positive denominator); prefer a directly-reported pre-tax profit. |
| **Forecast-low option (d) with a highest yield ≤ 0** (non-dividend payer) | option (d) is **not selectable** (division by zero); the user must pick (a)/(b)/(c). |

## Change control
Any edit to a formula, threshold, the banned-verb list, the tolerance, the rounding mode, or a display
scale **must** bump `METHOD_VERSION` (next: `ssg-1.9.0` for additive, `ssg-2.0.0` for breaking).
So must a change to a verdict rule (which criterion a state meets — the precedents are `ssg-1.3.0` and `ssg-1.4.0`,
the undefined U/D ratio), mirrored by a fingerprinted `core::method` constant. The
`core` change-detection test will fail until the version is bumped and the snapshot regenerated, and
every golden fixture's `meta.method_version` must be re-validated by hand (§7). A change to what a
historical input IS (§0) — which period a figure covers, which EPS is used — bumps it too, although
no `core` constant moves (the precedent is `ssg-1.2.0`): the figures a study shows change, and that
must never happen silently. The app keeps it from happening silently (issue #252): every provider figure carries the
method it was fetched under (`@ssg-X.Y.Z` at the end of its dependency digest); `INPUTS_DEFINED_AT`
(`core`) names the version that last changed §0 and moves only with it. A study whose unvalidated
provider figures predate it says so on opening; a refresh that changes such figures says the
difference may come from the method; one that confirms them re-stamps them silently. A validated
(✓) figure keeps its value (Issue #110) — a contradicting provider value is parked beside it.
