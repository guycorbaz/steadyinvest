# R2: Portfolio and risk

Verified this round: zones are thirds today (`core/src/ssg/risk_reward.rs:59-65`) and a validation stores its band (`contract/src/frozen.rs:93`). Code facts behind my defects are cited in R1. The rest is judgment; I did not re-check the colleagues' external sources.

## 1. Answers

**Architect**
1. *Closes or highs; dividends?* Daily **closes** only. No adjustment for dividends, but the alert states "ex-dividend today: 3.00" (a single annual dividend can cause the crossing).
2. *One cash account?* One portfolio, several **accounts** inside it. Each ledger entry names an account (one default exists); cash is kept per account and currency.
3. *Corporate actions in 1.0?* **Split** and **ticker change** (a security needs an internal identity, not its ticker). Spin-offs and mergers use one generic **adjustment** entry (quantity and cost moved, reason required, administrator only).

**UX**

8. *Stop reached in the buy zone?* Two facts, no conclusion: "Close 84.10, at or below the club's stop 85.00. Price is in the buy zone of the study validated on 2 Nov." Then: review the study, record a sale, keep with a reason.
9. *Re-arm?* Five trading days; see section 3.
10. *Close only, and splits?* Close only. An unconfirmed split suspends stop and zone alerts; confirming it rescales quantity, unit cost and stop.
11. *Several banks?* Yes, as the account on each ledger entry.

**NAIC**
- *Stop separate from the method?* Yes: "the club's own risk rule", never a NAIC signal.
- *"Be slow to sell" beside a sell-zone alert?* Yes, on the alert page as neutral context ("the handbook advises checking growth and quality first"), not in the e-mail.
- *Costs and taxes in a challenge?* Brokerage both ways, stamp duty, spread, currency margin: one configurable round-trip percentage. Tax is a typed field, empty by default, because it depends on the club. Example: 2 % cost, projected returns 14 % against 9 %: recovered in 2 / 5 = 0.4 year.

## 2. Where I change my mind
- **Daily unit-value snapshots are not needed in 1.0.** If ledger, raw prices and rates are kept, values can be recomputed.
- **Stale study:** my 3-month clock was wrong. I adopt the NAIC rule: results published after the judgments were last confirmed. "Confirmed unchanged" counts.
- **Repetition:** send an event once (UX). Open events reappear in the weekly summary, so my separate weekly reminders go.
- **Fetch failure** is judged on the job result (UX); **zone alerts** use the last validated band (architect).

**Still disagree**
- **NAIC, trim above 10 %:** with ten equal holdings every one is at 10 %. Show the 10 % marker on screen; e-mail only from 20 %. Both configurable.
- **UX, portfolio review after 1.0:** agreed for the full review, but weights at *market value* belong on the 1.0 portfolio screen.
- **NAIC, PERT as the main portfolio screen:** yes, but after 1.0; it needs quarterly history.

## 3. Open points settled

### What 1.0 must contain
**A. In the data model from day one** (lost, or recoverable only by hand from bank statements):

| Data | Why |
|---|---|
| Append-only entries: author, recorded time, trade date, reason, link to the corrected entry | Cannot be recreated |
| **Settled amount and currency**, beside quantity, native price, fees | Gives the real exchange rate. 100 × USD 100 settled at CHF 9,050 fixes cost at once |
| Withholding apart from fees; country; ex-date and pay date | Refund claims |
| Deposits and withdrawals, with **contributor** and account | Without them: no cash, return or member share |
| Stop history: level, percentage, date set, author | Replaying the ratchet |
| Raw closes, splits and rates, with revisions | The provider may restate or drop them |
| Alert events with the values and band used | What was known at the time |

Entry types: buy, sell, dividend, deposit, withdrawal, fee or other income, split, adjustment. This is one table plus a derived position, not event sourcing.

**B. Shown in 1.0** (simple sums): quantity, average cost, market value, unrealised gain and cost in CHF, weight at market, cash, stop and distance to it.

**C. Computed later without loss:** unit value, time-weighted and money-weighted returns, price/currency split, realised-gain report, benchmark, sector and size targets, member statements. One limit: once a unit value is used to issue or redeem member units, that value must be stored and never recalculated.

So returns, unit value and benchmark leave 1.0; group A must not.

### Weekly digest when nothing is new
**Send it.** No daily mail without a new event; one weekly summary always, with three lines at least: last successful update, open events, studies to review. "None" remains a personal choice; administrators still get job failures.

### Permission to record trades
**Three roles.** The server checks a named "record trades" permission, given to "studies", with no setting on screen in 1.0. I withdraw the treasurer option. Every correction is a reversal; a reason is required when correcting another member's entry.

### Re-arm rule
A zone alert re-arms after **five consecutive trading-day closes outside that zone**, or at once when a new band is validated. A fixed price margin would be too wide for a narrow band and too small for a wide one. Moving to another zone is its own event. A stop has one open event until a decision; after "keep", it needs five closes above the level and a new crossing.

## 4. Single alert table (for the others to confirm)

Price alerts need a close from a successful update. Zone alerts use the last validated band; without one there is no zone alert, and the weekly summary says so. "Weekly" means a line in the weekly summary.

| Alert | Condition | Scope | Sent |
|---|---|---|---|
| Stop reached | close ≤ level; level = highest close since set × (1 − %), up only | held | once; weekly while open |
| Buy zone entered | close crosses into the zone | watched, held | once; re-arm as above |
| **Below forecast low** | close < low; "forecast to check", not favourable | watched, held | once; same re-arm |
| Sell zone entered | close crosses into the zone | held | once; same re-arm |
| **Above forecast high** | close > high | held | once; same re-arm |
| New results | new quarter, half-year or year stored | watched, held | once per period |
| Study to review | results newer than the last confirmation; or 12 months without one | watched, held | once per period; then weekly |
| Update failed | 2 failed runs, or a key or quota error | administrators; others one line | once; weekly while open |
| No new close | 5 weekdays without a close although the job succeeds | watched, held | once; weekly while open |
| Split or ticker change | provider event awaiting confirmation; suspends price alerts | watched, held | once; weekly while open |
| Weight | market weight ≥ 20 %; re-arm below 18 % | held | once |

New results and "study to review" for the same security share one line. E-mails contain no quantities or amounts. First evaluation after a validation: if the price is already in a zone, show it on screen but send nothing.

**For the owner to decide:** the 20 % e-mail threshold; whether deposits name a contributor from day one (I strongly recommend it); whether the zone limits become 25/50/25, since this decides when every zone alert fires.
