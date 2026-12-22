---
type: epic
title: "One shared portfolio"
parent: "initiative-steadyinvest-web"
covers: [CAP-5]
okrs: []
invariants: [INV-4, INV-5, INV-6, INV-7, INV-8, INV-13, INV-14]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
refined: true
risk: high
---

# One shared portfolio

## Description

Members keep one portfolio for the group. They record bank accounts, deposits, withdrawals, buys, sells, dividends, fees and the holdings the group already had, and set optional trailing stops; a split that a member confirms moves the holdings to the new shares. They see cash, cost, market value, gains and weights in CHF, with every correction kept beside the entry it corrects.

## Outcome

Members know what they own, what it cost and what it is worth in CHF, and can trace every entry to its author.

## Invariants

- **INV-4 — Nothing erased:** Corrections to portfolio entries and studies shall add a record that names its author and keeps the earlier one.
- **INV-5 — Exact amounts:** The server shall store and calculate prices, quantities, amounts and rates as exact decimals.
- **INV-6 — Unconfirmed split:** IF a share split awaits confirmation, THEN the server shall suspend that security's price alerts.
- **INV-7 — Origin of a rule:** Stops, concentration and other portfolio risk rules shall be labelled as the group's own rules, not as NAIC rules.
- **INV-8 — Neutral wording:** Screens, e-mails and PDFs shall state facts without buy or sell advice, in English and in French.
- **INV-13 — Same rights for agents:** The MCP server and the API shall apply the same permission checks and offer no way to accept a proposal.
- **INV-14 — Portfolio access by key:** The server shall give an agent portfolio data only when an administrator enabled it on that agent's key. In this epic no key can be enabled, so no agent function reads the portfolio.

## Requirements

### Bank accounts, cash and corrections

- **E05-REQ-01 — Portfolio page:** The web application shall show a "Portfolio" page, reached from the top bar, to every signed-in member.
- **E05-REQ-02 — Create a bank account:** WHEN a member with the studies level creates a bank account with a name and a currency, the server shall store it with its author.
- **E05-REQ-03 — Bank account name:** IF a bank account name is empty, longer than 60 characters or already used by another bank account, THEN the server shall refuse it.
- **E05-REQ-04 — Bank account currency:** IF a bank account currency is not an active ISO 4217 currency code in three capital letters, THEN the server shall refuse it; since the currency never changes, the create form shall ask the member to confirm it.
- **E05-REQ-05 — Rename:** WHEN a member renames a bank account, the server shall add a record with the new name and its author and keep the earlier name.
- **E05-REQ-06 — One bank account:** WHILE the portfolio holds a single bank account, the entry forms shall use it without asking for one.
- **E05-REQ-07 — Deposit:** WHEN a member with the studies level records a deposit with a bank account, a date, an amount and a contributor, the server shall add the amount to that account's cash.
- **E05-REQ-08 — Withdrawal:** WHEN a member with the studies level records a withdrawal with a bank account, a date, an amount and the member it is paid to, the server shall take the amount from that account's cash.
- **E05-REQ-09 — Contributor:** The server shall accept as contributor of a deposit, or payee of a withdrawal, only a member account, open or closed.
- **E05-REQ-10 — One active member:** WHILE a single member account is open, the deposit and withdrawal forms shall name that member without asking.
- **E05-REQ-11 — Amount:** IF an amount is not positive or has more than 2 decimals, THEN the server shall refuse the entry.
- **E05-REQ-12 — Future date:** IF an entry is dated after today in the installation's time zone, THEN the server shall refuse it.
- **E05-REQ-13 — Transfer:** WHEN a member records a transfer with a date, the bank account it leaves, the amount leaving, the bank account it reaches and the amount arriving, the server shall move the cash between the two accounts.
- **E05-REQ-14 — Same currency:** IF a transfer joins two bank accounts of the same currency and the two amounts differ, THEN the server shall refuse it.
- **E05-REQ-15 — Cash shown:** The Portfolio page shall show each bank account's cash in its currency and in CHF, and the total cash in CHF.
- **E05-REQ-41 — Rates of the accounts:** Every run that reads rates shall read the rate to CHF of each bank account's currency other than CHF.
- **E05-REQ-90 — No rate yet:** IF a bank account's currency has no stored rate to CHF, THEN the Portfolio page shall show its cash in CHF as "no rate" and say that the total cash leaves it out.
- **E05-REQ-16 — Negative cash:** IF a bank account's cash falls below zero on any date, THEN the Portfolio page shall mark that account "negative cash" with the first date of its current or latest period below zero (and that period's end, if it ended), never a span that covers days above zero, and the server shall still record the entry.
- **E05-REQ-17 — Correct:** WHEN a member corrects an entry, the server shall add, in one transaction, a reversal that names the corrected entry and its author, and the replacement entry, and shall keep the corrected entry.
- **E05-REQ-18 — Cancel:** WHEN a member cancels an entry, the server shall add a reversal that names the cancelled entry and its author, without a replacement.
- **E05-REQ-19 — Reason:** IF a correction or a cancellation carries no reason, THEN the server shall refuse it.
- **E05-REQ-20 — Once:** IF an entry was already corrected or cancelled, THEN the server shall refuse another correction or cancellation of it and name who made the first one.
- **E05-REQ-21 — Entries:** The Portfolio page shall list every entry, newest first, with its kind, date, bank account, amounts, author, recorded moment and reason, and link each reversal to the entry it reverses and to its replacement.
- **E05-REQ-22 — Repeated command:** IF the same command key arrives twice, THEN the server shall record the entry once and answer the second request as the first.
- **E05-REQ-23 — Read-only:** IF a member with the read-only level records, corrects or cancels an entry or changes a bank account, THEN the server shall refuse it with `not_allowed`.
- **E05-REQ-24 — No agent:** The server shall offer no agent function that reads or writes portfolio data, bank accounts or entries.
- **E05-REQ-25 — Phone:** WHILE the screen is narrow, the Portfolio page shall be readable and shall offer no entry form.

### Buys and sells, with the cost in CHF

- **E05-REQ-26 — Buy:** WHEN a member with the studies level records a buy with a security, a bank account, a trade date, a quantity, a price in the quote currency, fees and the settled amount, the server shall add the quantity to that security's holding in that account and take the settled amount from the account's cash.
- **E05-REQ-27 — Sell:** WHEN a member with the studies level records a sell with the same fields, the server shall take the quantity from the holding and add the settled amount to the account's cash.
- **E05-REQ-28 — Known security:** IF a buy or sell names a security without a stored quote currency, THEN the server shall refuse it with `unknown_security`.
- **E05-REQ-29 — Trade fields:** IF the quantity or the price is not positive, the fees are negative, or the quantity has more than 6 decimals, THEN the server shall refuse the entry.
- **E05-REQ-30 — Proposed settled amount:** WHILE the bank account's currency is the quote currency, or its main currency for a price quoted in hundredths, the trade form shall propose quantity × price plus fees for a buy and minus fees for a sell as the settled amount, and the member may change it.
- **E05-REQ-31 — Rate of the trade:** WHILE the bank account's currency differs from the quote currency, the trade form shall show the rate that the settled amount implies, for the member to check against the bank's statement.
- **E05-REQ-32 — More than held:** IF an entry, its correction or its cancellation would leave a security's quantity in a bank account below zero on any date, THEN the server shall refuse it and give the quantity held on that date.
- **E05-REQ-33 — Average cost:** The server shall compute each holding's average cost per share by weighted average, fees included, in the quote currency and in CHF, converting fees paid in another currency at the trade's own rate (E05-REQ-31); a sell shall leave the average cost of the remaining shares unchanged. When the bank account is in the quote currency, the settled amount shall be the quantity × the price plus the fees for a buy, minus the fees for a sell, to the cent, and the server shall refuse another amount with the amount expected; the cost of a buy in the quote currency is then its settled amount. The server shall refuse a buy in a security's quote currency while shares held were bought in a former quote currency of that security; a sell takes those shares in their currency.
- **E05-REQ-34 — Cost in CHF:** The cost in CHF of a buy shall be its settled amount when the bank account is in CHF, otherwise its settled amount at the rate to CHF of the account's currency on the trade date; when the account is in the quote currency, the cost in CHF is thus the cost in the quote currency at that rate.
- **E05-REQ-35 — Rate on the trade date:** The server shall take the stored rate of the trade date, or of the latest session at most 7 days before it.
- **E05-REQ-36 — Typed rate:** IF no stored rate meets E05-REQ-35, THEN the trade form shall ask the member for the rate, and the server shall store it with the entry, marked as typed.
- **E05-REQ-37 — Cost keeps its rate:** The cost in CHF of a holding shall not change when an exchange rate changes.
- **E05-REQ-38 — Holdings:** The Portfolio page shall list each security held, with its symbol, company name, quantity, average cost in the quote currency and cost in CHF, summed over the bank accounts and with each account's quantity.
- **E05-REQ-39 — Closed holding:** WHEN a holding's quantity reaches zero in every bank account, the Portfolio page shall leave it out of the holdings and keep its entries.
- **E05-REQ-40 — Held in the run:** A run of kind "all securities" or "scheduled" shall update each held security, whether followed, studied or neither.
- **E05-REQ-91 — Rates of the holdings:** Every run that reads rates shall read the rate to CHF of each held security's quote currency other than CHF, whether the security is followed, studied or neither.
- **E05-REQ-92 — Split of a held security:** WHILE a split of a held security awaits a decision, the Portfolio page shall show it on the holding and let a member with the studies level confirm or reject it as the watchlist does, and the splits list of "Data provider" shall include it.

### The holdings the group already has

- **E05-REQ-42 — Opening holding:** WHEN a member with the studies level records an opening holding with a security, a bank account, a date, a quantity, its total cost in the quote currency and its total cost in CHF, the server shall add the holding without changing the account's cash.
- **E05-REQ-43 — Opening cash:** WHEN a member with the studies level records opening cash with a bank account, a date, an amount and its contributor, the server shall add it to the account's cash; the contributor follows the rules of a deposit (E05-REQ-09, 10), and cash paid in by several members is recorded as one opening entry per contributor.
- **E05-REQ-44 — Opening marked:** The entries list shall mark an opening holding and opening cash as "opening balance".
- **E05-REQ-45 — Opening fields:** IF an opening holding's quantity or one of its costs is not positive, THEN the server shall refuse it.

### Market value, gains and weights in CHF

- **E05-REQ-46 — Market value:** The server shall compute each holding's market value as its quantity times the latest stored close, in the main currency for a price quoted in hundredths, times the latest stored rate to CHF.
- **E05-REQ-47 — Unrealised gain:** The Portfolio page shall show each holding's unrealised gain as market value minus cost, in CHF and in the quote currency, with its sign and a word, never by colour alone.
- **E05-REQ-48 — Weight:** The server shall compute each holding's weight, and the weight of cash, as a share of the portfolio's market value in CHF, cash included.
- **E05-REQ-49 — Totals:** The Portfolio page shall show the portfolio's market value, the cost of the holdings, their unrealised gain and the cash, in CHF.
- **E05-REQ-50 — Price shown:** The Portfolio page shall show each holding's latest close with the date of its session, and mark a stale price as stale (E04-REQ-50).
- **E05-REQ-51 — Stale rate:** The server shall count a rate as stale when its session is more than 7 calendar days before today.
- **E05-REQ-52 — Incomplete:** IF a holding has no price or a stale price, or a holding or a bank account has no rate to CHF or a stale one, THEN the Portfolio page shall mark the totals and the weights as incomplete and name each cause.
- **E05-REQ-53 — Zone:** The Portfolio page shall show for each holding the zone of its latest validation at the latest price, as the studies list reads it, or "—" without a validation.
- **E05-REQ-54 — Server values:** The server shall calculate every value, gain, weight and total of the Portfolio page; the browser shall calculate none.
- **E05-REQ-55 — Order:** The holdings list shall be ordered by weight, highest first, and each column shall be sortable as on the studies list.

### The value of the portfolio over time (story 9, owner decision 2026-12-22)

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

### Dividends, fees and other income

- **E05-REQ-56 — Dividend:** WHEN a member with the studies level records a dividend with a security, a bank account, a pay date, the gross amount and the tax withheld in the dividend's currency, the country that withheld it, and the settled amount, the server shall add the settled amount to the account's cash.
- **E05-REQ-57 — No default withholding:** The server shall store the tax withheld that the member typed, zero allowed, and apply no default rate; WHEN the dividend's currency is the bank account's currency, the server shall refuse a settled amount above the gross amount less the tax withheld, giving that maximum (bank charges can only lower it). *(Settled-amount bound added on 2026-12-22, lead decision.)*
- **E05-REQ-58 — Withholding country:** The dividend form shall propose the country of the security's exchange as withholding country, and the member may change it.
- **E05-REQ-59 — Ex-date:** The server shall accept an ex-dividend date on a dividend, optional, not after its pay date.
- **E05-REQ-60 — Dividend after a sale:** The server shall accept a dividend of a security that the bank account held at any time before the pay date, even when no longer held.
- **E05-REQ-61 — Never held:** IF a dividend names a security that the bank account never held before the pay date, THEN the server shall refuse it with `not_held`.
- **E05-REQ-62 — Position unchanged:** A dividend shall change neither the quantity nor the cost of a holding.
- **E05-REQ-63 — Dividends shown:** The Portfolio page shall show for each holding the net dividends received in CHF: the settled amount for a bank account in CHF, otherwise the settled amount at the account currency's rate of the pay date, taken as E05-REQ-35 and E05-REQ-36 take a trade's.
- **E05-REQ-64 — Fee:** WHEN a member with the studies level records a fee with a bank account, a date, an amount and a reason, the server shall take the amount from the account's cash.
- **E05-REQ-65 — Other income:** WHEN a member with the studies level records other income with a bank account, a date, an amount and a reason, the server shall add the amount to the account's cash.
- **E05-REQ-66 — Withholding refund:** WHEN other income is marked as a withholding refund, the server shall store the country and, optionally, the dividend it refunds.

### Trailing stops, the group's own rule

- **E05-REQ-67 — Set a stop:** WHEN a member with the studies level sets a trailing stop of a percentage on a holding, the server shall record the percentage, the date and the author.
- **E05-REQ-68 — Percentage:** IF a stop percentage is not above 0 and below 100, or has more than 2 decimals, THEN the server shall refuse it.
- **E05-REQ-69 — Stop level:** The server shall compute a stop's level as the highest stored close since the stop was set, on today's share basis, times one minus the percentage; a stop set again after a removal or after its end starts again from its new date.
- **E05-REQ-70 — Closes only:** The stop level shall use the closes of the runs, never a typed price or an intraday price.
- **E05-REQ-71 — Change a stop:** WHEN a member changes a stop's percentage, the server shall add a record with the new percentage and its author, and the level shall keep its highest close.
- **E05-REQ-72 — Remove a stop:** WHEN a member removes a stop, the server shall add a record of the removal with its author.
- **E05-REQ-73 — Stop ends:** WHEN a holding's quantity reaches zero in every bank account, its stop shall end.
- **E05-REQ-74 — Stop shown:** The Portfolio page shall show each stop's percentage, level, the distance from the latest close in percent, and the fall to the stop in CHF.
- **E05-REQ-75 — Stop reached:** WHILE the latest close is at or below a stop's level, the Portfolio page shall say that the close is at or below the group's trailing stop, with both values and no advice.
- **E05-REQ-76 — Club rule:** The Portfolio page shall label each stop "Club rule, not part of the NAIC method", in English and in French.
- **E05-REQ-77 — Stop history:** The entries list shall show each setting, change and removal of a stop with its author.

### Splits move the holdings

- **E05-REQ-78 — Rescale:** WHEN a member confirms a split of a security held, the server shall read each entry of that security dated before the split on the new shares: quantity times the ratio, cost per share divided by the ratio, cost in CHF unchanged.
- **E05-REQ-79 — Recorded:** The server shall record the rescale of the holdings with the split decision, its author and moment, in the transaction that confirms the split.
- **E05-REQ-80 — Stop rescaled:** WHEN a split of a held security is confirmed, the stop's highest close and level shall read on the new shares.
- **E05-REQ-81 — Split waiting:** WHILE a split of a held security suspends its price alerts (`price_alerts`, INV-6), the Portfolio page shall name the split on that holding, show its value, gain, weight and stop as provisional, mark the totals as incomplete, and show no "stop reached".
- **E05-REQ-82 — Entry after a waiting split:** WHILE a split of a security awaits a decision, the trade form for that security shall say that entries dated after the split are on the new shares.
- **E05-REQ-83 — Rejected split:** WHEN a member rejects a split, the server shall leave the holdings unchanged.
- **E05-REQ-84 — Splits in use:** The server shall apply to every holding the splits in use, history or confirmed, including to an entry recorded after the split's confirmation with an earlier date.

### Manuals, glossary and the owner's trial

- **E05-REQ-85 — User manual:** The user manual shall explain the Portfolio page: bank accounts, each kind of entry, corrections, the cost in CHF, market value and an incomplete total, stops as the group's rule, and splits.
- **E05-REQ-86 — Worked examples:** The user manual shall give the worked examples of the epic's "Done when" with their figures.
- **E05-REQ-87 — Administrator manual:** The administrator manual shall say that held securities join the runs and what they add to the daily call budget.
- **E05-REQ-88 — Glossary:** The glossary shall explain average cost, settled amount, market value, unrealised gain, weight, trailing stop and incomplete total, in English and in French.
- **E05-REQ-89 — Owner's trial:** WHEN the owner records on his installation an opening holding, a deposit, a buy, a dividend and a correction, the Portfolio page shall show the cash, quantity, cost and market value in CHF that the user manual's method gives.

## Story Coverage Matrix

| Story | Slice | Requirements | Invariants |
| --- | --- | --- | --- |
| **S1** | Members keep the group's cash in bank accounts, and correct an entry without erasing it | E05-REQ-01 to 25, 41, 90 | INV-4, INV-5, INV-8, INV-13, INV-14 |
| **S2** | Members record buys and sells, and the cost in CHF keeps the rate of the purchase | E05-REQ-26 to 40, 91, 92 | INV-4, INV-5, INV-8 |
| **S3** | A group starts from the holdings and cash it already has | E05-REQ-42 to 45 | INV-4, INV-5 |
| **S4** | Members see market value, gains and weights in CHF, and an incomplete total says why | E05-REQ-46 to 55 | INV-5, INV-8 |
| **S9** | Members follow the portfolio's value and contributions over time (owner decision 2026-12-22; built after S4, before S5) | E05-REQ-93 to 104 | INV-5, INV-6, INV-8, INV-14 |
| **S5** | Members record dividends with the tax withheld, fees and other income | E05-REQ-56 to 66 | INV-4, INV-5, INV-8 |
| **S6** | Members set a trailing stop on a holding, labelled as the group's rule | E05-REQ-67 to 77 | INV-4, INV-5, INV-7, INV-8 |
| **S7** | A confirmed split moves the holdings and the stops to the new shares | E05-REQ-78 to 84 | INV-4, INV-5, INV-6 |
| **S8** | The manuals explain the portfolio, and the owner records his own | E05-REQ-85 to 89 | INV-7, INV-8 |

## Done when

- A 10-for-1 split of 10 shares bought at 600 gives 100 shares at 60, with the stop rescaled.
- The cost in CHF keeps the rate of the purchase when the exchange rate moves.
- Weights use market value, and a missing or stale price marks the total as incomplete.
- Correcting a trade keeps the first entry with its author.
- With one active user, a deposit needs no choice of contributor.
- A trade, a deposit, a dividend and a split give the expected cash, quantity, cost and market value in CHF, and a correction keeps the first entry (initiative, Done when): proven by one end-to-end test in S7, and on the owner's installation for every kind but the split, which may not occur during the trial (S8).
- No agent function reads or writes the portfolio; a test over the whole agent function list proves it.
- The weekly chart of market value and cumulative net contributions gives the points of the worked example of S9, today's point equals the Portfolio page's total, and a stale close marks its point incomplete with the cause named.

## Boundaries

- Not in 1.0: returns, unit value, benchmark, members' shares, realised-gain report and the diversification review; their data is stored (entries with author, contributor, settled amount, rate and withholding). The chart of market value and cumulative net contributions (S9, owner decision 2026-12-22) shows amounts in CHF and their difference, no rate of return; NAIC unit-value accounting comes later.
- Not in 1.0: portfolio access by an agent key (INV-14, levels none, weights, full); owner: epic-local-ai-agents again, as a separate story after this epic.
- Not in 1.0: ticker changes, spin-offs, mergers and a generic adjustment entry (see owner question Q11).
- Non-goal: broker orders, tax returns, tax lots and a reclaim of withholding tax (each club's business, owner 2026-12-16).
- Non-goal: entry from a phone (screens, section 3).
- Touch point: epic-warnings-and-reviews — the stop-reached and 20 % concentration e-mails, the follow-up view and the quick review's "trade to record" outcome read this epic's holdings, stops and weights; e-mails carry no amount (INV-12).
- Touch point: epic-automatic-data — runs, closes, rates, the split feed and its confirmation (`confirm_split`, `price_alerts`), and the stale rule E04-REQ-50.
- Touch point: epic-shared-studies — the zone of the latest validation at today's price, as the studies list computes it (story 3.13).
- Touch point: epic-local-ai-agents — `AgentFunction::ALL` and `Permission::open_to_agents` gain no portfolio function; the test over both is extended.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-9, AD-10, AD-11, AD-12, AD-14, AD-15; Consistency conventions; Explicitly deferred decisions)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 3, 5 and 6
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-finance.md, sections 1 and 3
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-finance.md, sections 2 and 3 (defects D1 to D12, worked examples A to E)
- code — {project-root}/crates/core/src/risk (trailing stop, weighted-average ledger and conversion primitives from the desktop application)
- code — {project-root}/crates/services/src/access.rs (`Permission::RecordTrades`, studies level, not open to agents)
- code — {project-root}/crates/store/src/updates.rs (`securities_to_update`, `currencies_of_securities`)
- code — {project-root}/crates/services/src/splits.rs (`confirm_split`, `price_alerts`)

## Notes

- Decision: 2026-12-16, reclaiming withholding tax is left to each club (owner); steadyinvest keeps gross, withheld and country apart.
- Decision: 2026-12-22, planner (Sofia, without a human, at the lead session's request): eight thin stories in build order, each mergeable with main releasable. Cash and corrections first, because every later entry uses the bank account, the entry list and the reversal; then buys and sells with the cost in CHF; then opening balances, so that the owner can enter his real holdings early; then market value; then dividends; then stops; then splits, which rescale the stops; then the manuals and the owner's trial. Agent access to the portfolio by key stays out of the epic, as the owner asked.
- Decision: 2026-12-22, planner: no new nightly phase in this epic. A stop level, a market value and a weight are results computed on reading from stored entries, closes, rates and splits (AD-10, AD-12 "results are reproducible"), so missed days need no replay. Epic 6 adds the "stops" and "valuation" phases when it records alert events.
- Decision: 2026-12-22, planner: a buy, sell or dividend names a security already known with a quote currency (fetched, followed or studied); to trade a new one, a member first follows it on the watchlist. A held security then joins the runs (E05-REQ-40), which epic 4 left to this epic.
- Decision: 2026-12-22, planner: quantities are kept by bank account and security, so a sale from one bank cannot use shares held in another (E05-REQ-32); the holdings list sums them, with one average cost per security.
- Decision: 2026-12-22, planner, owner accepted 2026-12-22 (Q12): weights include cash in the whole (r1-finance P2). Unrealised gain is shown in CHF and in the quote currency, so the currency effect of worked example C is visible without a split of the gain.
- Decision: 2026-12-22, planner, owner accepted 2026-12-22: a reason is required for every correction and cancellation, not only for another member's entry (r2-finance asked it only then): one rule is simpler to explain.
- Decision: 2026-12-22, planner, owner accepted 2026-12-22: the studies level creates and renames bank accounts, as it records trades (permission `RecordTrades`, owner 2026-12-16); read-only members read the whole portfolio, amounts included; e-mails still carry none (INV-12).
- Decision: 2026-12-22, planner, after the independent check of the slicing: E05-REQ-90 to 92 were added (numbers are never reused, so they follow E05-REQ-89): a bank account without a rate in S1, the rates of held securities' currencies, and a waiting split of a security that only the portfolio holds, which no screen could decide (`open_splits` and `currencies_of_securities` take only followed or studied securities). E05-REQ-41 moved from S2 to S1, so that S1 ships alone with a bank account in another currency.
- Decision: 2026-12-22, planner: the 20 % concentration mark and e-mail belong to epic 6 (a warning); this epic shows the weights.
- Source conflict: the desktop decision of 2026-09-22 (memory « dossier, not journal ») says « portefeuille » is one bank's register and allowed several portfolios. The web initiative keeps one portfolio per installation, with bank accounts inside it (r2-finance, answer 2; screens, section 3 "cash per bank label"). The desktop wording does not carry over; the French wording is owner question Q10.
- Source conflict: the admin page « Accounts » / « Comptes » already names member accounts; a bank account must not be called « compte » alone (Q10).
- Assumption: amounts of cash carry at most 2 decimals and quantities at most 6 (funds and ETFs with fractions); prices and rates keep the decimals given.
- Risk (high): a wrong replay by date (backdated entries, corrections, splits) gives a wrong quantity or cost; S2 and S7 carry property tests over random entry orders.
- Risk (medium): the Portfolio page has no design document beyond screens section 3; a builder may guess states. The owner reviews it in S8.
- Risk (medium): rates are stored only from the first run that read them; a trade dated before needs a typed rate (E05-REQ-36).

- Decision: 2026-12-22, owner decision 2026-12-22: a ninth story, built after S4 and before S5: one point a week of the portfolio's market value in CHF and of the cumulative net contributions (deposits − withdrawals, opening cash included), rebuilt by the server from dated entries, stored closes and stored rates, without any EODHD request; carried values mark a point incomplete, a waiting split makes it provisional; the study chart components are reused; not by colour alone, with a table; no phone work beyond reading. NAIC unit-value accounting is out of scope and comes later. Story 9 (E05-REQ-93 to 104; 103 and 104 added the same day: time-weighted return and gain or loss now, owner decision); requirement numbers follow E05-REQ-92, as numbers are never reused.

### Owner questions, with the planner's recommended default

Owner decision, 2026-12-22: Guy accepted every recommended default below (« ok pour tes recommandations »), with one change to Q7: opening cash always names its contributor, one entry per contributor (E05-REQ-43), so that the capital already held can be divided into members' shares. Q11: ticker changes, spin-offs and mergers stay out of 1.0. Q5: contributors are member accounts.

Each default is what the stories build unless the owner answers otherwise; none is an owner decision yet.

- **Q1 — Cash in several currencies.** Default: a bank account holds one currency; a bank's USD sub-account is a second bank account; a transfer between two accounts records both amounts and so serves as a currency exchange (E05-REQ-13, 14). A trade settled in CHF from a CHF account needs no foreign cash.
- **Q2 — Fees and taxes on a trade.** Default: one "fees" amount covering brokerage, Swiss stamp duty and exchange fees, in the settlement currency, included in the cost (weighted average, Appendix A of the desktop PRD). No separate stamp-duty field.
- **Q3 — Withholding tax on dividends.** Default: gross, withheld and settled amounts typed from the bank's statement, withholding country proposed from the exchange (.SW gives CH) and changeable, no default rate (desktop defect D7); a refund is "other income" marked as a withholding refund with its country. Reclaiming stays with each club (owner, 2026-12-16).
- **Q4 — Trailing stop semantics.** Default: a percentage below the highest close since the stop was first set; up only; closes only; changing the percentage keeps that highest close, so a looser percentage lowers the level and the dialog says so; a stop ends when the holding is sold out; a dividend does not adjust it (the deferred decision of the architecture spine); no fixed-level stop.
- **Q5 — Named deposits.** Default: the contributor of a deposit, and the payee of a withdrawal, is a member account, open or closed (a member who left the club can still be paid out); with one open member it is chosen without asking. Consequence: a club member who never signs in needs a closed or read-only account to be named. Alternative, closer to r1-finance (« a person, not necessarily a user account »): a list of contributor names kept apart from accounts.
- **Q6 — Cost basis.** Default: weighted average cost, fees included, in the quote currency and in CHF at the rate of each purchase; a sale leaves the average unchanged. No first-in first-out, no tax lots (non-goal).
- **Q7 — Existing holdings.** Default: "opening balance" entries, typed by hand: an opening holding with quantity, total cost in the quote currency and in CHF; opening cash with an optional contributor. No file import (the initiative excludes data import). Conflict to weigh: the owner decided that every deposit names its contributor from day one; the capital a club already holds was often paid in by several members, and an opening entry without contributors cannot be divided later into members' shares. Alternative: opening cash split by contributor, one entry each.
- **Q8 — A trade older than the stored rates.** Default: the member types the rate to CHF from the bank's statement; it is stored with the entry and marked as typed (E05-REQ-36).
- **Q9 — Negative cash.** Default: accepted and marked "negative cash" with its first date, not refused, so that a history entered out of order is not blocked.
- **Q10 — French and English words.** Default: « Portefeuille » / "Portfolio" is the group's whole portfolio; a bank's register is « Compte bancaire » / "Bank account", always in full, because « Comptes » already names the member accounts page. This replaces the desktop wording of 2026-09-22 for the web version.
- **Q11 — Other corporate actions.** Default: ticker changes, spin-offs and mergers stay out of 1.0, recorded as a known limit. Meanwhile a member records a ticker change as a sell of the old symbol and a buy of the new one on the same date, both settled at the holding's cost. Limits of that workaround: in a bank account not in CHF the new cost in CHF takes the rate of that day unless the member types the original rate; the stop ends and must be set again; a later dividend dated before the change must name the old symbol. Alternative (r2-finance): a ticker change entry and an administrator-only adjustment entry in 1.0, as a ninth story.
- **Q12 — Weights and cash.** Default: a holding's weight is its share of the portfolio's market value cash included, so cash has its own weight (r1-finance P2). This also decides when epic 6's 20 % concentration e-mail fires (owner decision: "20 % of the portfolio's market value"): with cash left out, weights are higher and the e-mail comes sooner. r2-finance had proposed ticker changes and a generic adjustment entry for administrators in 1.0.

Owner questions of 2026-12-22 (story 9), with the planner's recommended default; none is an owner decision yet:

- **Q13 — Opening holdings in the contributions.** Default: an opening holding counts as a contribution at its total cost in CHF on its date, so that a group that starts with shares sees the two lines start together. Alternative: only opening cash counts, and the value starts above the contributions by the opening holdings' value.
- **Q14 — When a carried close makes a point incomplete.** Default: past the 7-day stale rule of S4 (a Friday holiday carrying Thursday's close stays complete). Alternative: every point whose close is not of its own day is marked incomplete.
