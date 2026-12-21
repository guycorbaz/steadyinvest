# The rules of the NAIC method that steadyinvest applies

Method version: ssg-1.5.0

steadyinvest calculates the Stock Selection Guide (SSG) of the NAIC method, as the SSG Handbook describes it. The page numbers below are those printed in the SSG Handbook. A few rules are the owner's additions, not the Handbook's; they say so. steadyinvest is an independent project, not affiliated with NAIC or BetterInvesting.

steadyinvest never decides for a member. Every judgment comes from a member; what steadyinvest calculates without a judgment is a proposal, and it says so. A zone names a part of the forecast price range: it is a result of the member's judgments, not advice.

## Figures

- A year is the company's fiscal year, named by the calendar year in which it ends. Its high and low prices are those of the fiscal year, on the shares of today. Its earnings per share are the reported diluted earnings, never an adjusted figure.
- A study shows and calculates on the last 10 fiscal years. A year is complete when it has its sales, earnings per share, high price and low price.
- Amounts are exact decimals, never rounded during a calculation. Results are rounded only to be shown.
- Statement figures are in the currency of the statements, prices in the currency of the quotes. Nothing is converted.

## Section 1: growth (Handbook p. 21-22, 35-39)

- The historical growth of sales and of earnings per share is the growth of the trend line of each: the least-squares straight line through the logarithms of the figures of the complete years among the last 10 fiscal years. It is the straight line that a member would draw through the points of the logarithmic chart.
- A member may leave years out of the lines (p. 22). A left-out year is not replaced by an older one.
- There is no line when a kept year has a figure of zero or less, or when fewer than two years are kept.
- Warnings, which block nothing: a growth of the line above 20 % a year, and earnings that stray from their line by more than 25 % (the typical distance, exp(standard deviation of the logarithmic distances) - 1). Both thresholds are the owner's additions.
- The default projection: while no member judges the growth, steadyinvest extends the line itself to five years after the latest complete year, and marks it as proposed. A proposed value never supports a full verdict.
- Every projection starts from the value of the trend line in its latest kept year, not from the figure of that year.
- The estimated high earnings per share are, in this order: the value a member typed; the value of the line in its latest kept year grown at the judged growth for the years up to the horizon; the proposed line.
- The estimated low earnings per share are a judgment only: the downside case over five years, never a point of the trend line.

## Section 2: management (Handbook p. 24-25)

- Pre-tax margin = pre-tax profit / sales x 100.
- Return on equity = earnings per share / book value per share x 100.
- Each is averaged over the last 5 complete years. Its trend compares the latest year with that average: even within 0.5 percentage points, otherwise up or down.

## Section 3: price-earnings history (Handbook p. 41-46)

- For each of the last 5 complete years: high P/E = high price / earnings per share; low P/E = low price / earnings per share; payout = dividend / earnings per share x 100; high yield = dividend / low price x 100.
- Average P/E = (average high P/E + average low P/E) / 2.
- Current P/E = price / earnings per share of the last four quarters.
- Relative value = current P/E / average P/E x 100 (Handbook p. 64).

## Section 4: risk and reward (Handbook p. 49-53)

- Forecast high price = judged average high P/E x estimated high earnings per share.
- Forecast low price, by the option that a member chooses (p. 49-50):
  - (a) judged average low P/E x estimated low earnings per share;
  - (b) average low price of the last 5 complete years;
  - (c) a recent severe low price that a member judges;
  - (d) the price that the dividend supports: present full-year dividend / highest yield of the last 5 complete years (p. 50).
- The forecast low should not be above the present price.
- Zones (p. 51): the forecast range from the forecast low to the forecast high is divided into a buy zone of the lower 25 %, a hold zone of the middle 50 % and a sell zone of the upper 25 %.
- Upside/downside ratio = (forecast high - price) / (price - forecast low). The method asks for at least 3 to 1 (p. 52). At the forecast low there is no downside: the ratio is unbounded, and it meets the target.
- A price below the forecast low means that the forecast is to review (p. 52). A price above the forecast high is beyond the sell zone. In both cases no criterion is met.
- Projected price appreciation = (forecast high - price) / price x 100 (p. 53).

## Section 5: five-year potential (Handbook p. 56-58)

- Present yield = present full-year dividend / price x 100 (p. 56).
- Average earnings per share = the mean of the projected earnings of the five years to come.
- Average dividend = average earnings per share x average payout.
- Average yield = average dividend / price x 100 (p. 56).
- Projected total return a year = annualised price appreciation from the price to the forecast high over five years + average yield, with the gross dividend (p. 57-58). It is unknown when either part is unknown.

## The verdict

- The four criteria, stated as facts: upside/downside ratio at least 3; relative value below 100 %; price in the buy zone; projected appreciation at least 100 % in five years (a doubling).
- The verdict is full only when every input is present, checked and fresh, given by a member and not proposed, on at least 5 complete years. Otherwise it is provisional, with its reasons.
- A price is stale when its day is more than 7 calendar days old (the owner's addition).

## Plausibility of the figures (the owner's additions)

- A figure of sales or earnings per share that changes by more than 50 % from the year before, earnings that turn from profit to loss or back, a figure missing between two years that have it, a high price below the low price, and periods that do not add up to their year are suspicious.
- A suspicious figure blocks a validation until a member checks it. A figure that a member typed counts as checked.

## Validation

- A member validates a study when nothing blocks it: no split waiting for a decision, no unfinished review of new data, no suspicious, missing or to-review figure that the verdict uses, every judgment that the verdict uses given, a rationale, a price that is not stale, at least 5 complete years, and a full verdict.
- A validation keeps the verdict of its day, with its price, its judgments and its figures. It is never changed: a later validation is a later revision.
- The study is then validated, or changed when a judgment or an accepted figure changes since. The latest validation is also read at the latest known price, as the list of studies shows it.
- New figures of the data provider wait beside the study and change nothing until a member applies them, then confirms each judgment that the verdict uses.

## A worked example

Judged average high P/E 20 and estimated high earnings per share 10.00: forecast high price 200.00. Judged average low P/E 10 and estimated low earnings per share 5.00, option (a): forecast low price 50.00. The range of 150.00 gives a buy zone from 50.00 to 87.50, a hold zone up to 162.50, and a sell zone up to 200.00. At a price of 80.00, the price is in the buy zone, the upside/downside ratio is (200 - 80) / (80 - 50) = 4.0, and the projected appreciation is (200 - 80) / 80 = 150.0 %, or 20.1 % a year.
