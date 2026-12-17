# R1: Portfolio and risk

Not investment or tax advice. Nothing was built or run; examples are calculated by hand. Findings with a file reference were read in the code. HB = `docs/NAIC/SSGHandbook.pdf`.

## 1. Conclusion

The arithmetic base is good: exact decimals, replayed ledger, weighted-average cost with fees, dated FX rates, no partial totals. But today's tool is a *register of invested cost*. It has no market value, no realised or unrealised gain, no return, no cash balance, no split event and no benchmark (searched `core`, `app`, `report`, `persistence`). A club needs these before any risk ratio.

## 2. Defects (current behaviour is wrong or misleading)

| # | Defect | Where |
|---|---|---|
| D1 **high** | **Splits break positions.** The current price is restated in today's shares; quantity, cost and stop level are not. The ledger knows only buy, sell, dividend. | `ingestion/src/adapters/eodhd.rs:121-132`; `core/src/risk/ledger.rs:24-34` |
| D2 **high** | **The sell trigger disappears above the forecast high.** Zone is undefined outside the band and only `"sell"` fires: band 100-200, price 199 triggers, 201 does not. | `core/src/ssg/risk_reward.rs:83`; `app/src/wiring/holdings.rs:204`; `app/src/state/review.rs:537` |
| D3 **high** | **Concentration, sector, size and currency shares use cost, not market value.** A winner that dominates the portfolio is invisible. | `app/src/state/concentration.rs:214-231`; `replacement.rs` (same basis) |
| D4 **high** | **Cost in CHF uses the latest rate**, so "invested" changes when nothing was invested. Trades store no rate. | `app/src/state/fx.rs:250-273`; `persistence/src/transactions.rs:46-54` |
| D5 med. | **The stop ratchet misses highs.** It sees only the latest price of a holdings refresh. A full study fetch updates the price without ratcheting (sole caller: `app/src/wiring/fetch.rs:513`). Only the active portfolio is covered. | `app/src/state/holdings.rs:716-735` |
| D6 med. | **"Relever le stop…" can lower it**: it reseeds from today's price. The label is false. | `holdings.rs:612-668`; `portfolio.slint:675` |
| D7 med. | **35 % withholding is the default for every country**, recorded when the field is left empty. | `app/src/config.rs:31`; `ledger.rs:604-` |
| D8 med. | **A dividend paid after the final sale is refused**. | `ledger.rs:620-621`; `transactions.rs` (`record_dividend`) |
| D9 med. | **"Reinvestable cash" only grows**: buys never reduce it, sale proceeds are not in it. | `ledger.rs:693-735` |
| D10 med. | **The trigger sale books an unexecuted price**: the study price, or cost if none, with fees 0. That invents a result. | `ledger.rs:489-504` |
| D11 low | Trades dated in the future are accepted (years up to 2200). | `ledger.rs:132` |
| D12 **high once multi-user** | Edits overwrite and deletes erase ledger rows; no author, no prior value. The replay is read outside the write transaction, safe only with one writer. | `transactions.rs:438`; `ledger.rs:34-40` |

**Disputed definition:** capital at risk (PRD Appendix A, `core/src/risk/mod.rs:92`) ignores the price, so it is wrong after a breach (example D).

### Worked examples

**A. Split (D1).** 10 shares bought at 600; stop 850 (15 % below 1000). 10:1 split, price 100. App: 100 ≤ 850, "stop reached". Truth: 100 shares, cost 60, stop 85, not reached. Selling "all" would record 10 × 100 = 1,000 instead of 10,000.

**B. Concentration (D3).** Ten positions, each cost 10,000; one is now worth 60,000. App: 10 %. Market: 60/150 = **40 %**. HB p. 73 gives a price rise that makes a stock "dominate" as a reason to rebalance.

**C. Currency (D4).** 100 shares at USD 100, rate 0.90: cost CHF 9,000. Now USD 120, rate 0.72: value CHF 8,640.
- Price effect: 20 × 100 × 0.90 = **+1,800**. Currency effect: 12,000 × (0.72 − 0.90) = **−2,160**. Total **−360 (−4 %)**, while the USD line shows +20 %.
- The app shows "invested" CHF 7,200.

**D. Capital at risk.** Cost 100, stop 85, price 60, quantity 100. App: 1,500. The unrealised loss is already 4,000.

**E. Ratchet (D5).** Closes 100, 130, 105; no refresh on the 130 day; stop 15 %. Correct level 110.5: reached at 105. App level 89.25: not reached.

**F. Returns.** 10,000 invested; +20 % in six months; 12,000 added; −10 %; final 21,600. Time-weighted **+8.0 %**; money-weighted **−2.5 %**. The first judges the selection, the second what the club's money earned.

## 3. Ranked proposals

### P1. A complete, append-only ledger (first version)
Event types: buy, sell, dividend, **split**, **cash deposit/withdrawal**, **fee**, **tax refund**, **currency exchange**, opening position. Later: spin-off, merger, ticker change.
- Each event stores: trade date, native amounts, currency, **CHF rate actually used, with source**, fees and withholding in *separate* columns, author, recorded time, reason.
- Weighted-average cost stays, held in **both** native currency and CHF at the historical rate. Realised gain = net proceeds − average cost of shares sold, in both.
- Positions are derived inside one database transaction, under a lock on the holding.
- Splits from the provider are **proposed**; a person confirms. Until then: "split to confirm", and stop and zone alerts for that security are suspended. The split also rescales the stop.

### P2. Market value, gains and cash (first version)
Per position: value, unrealised gain split into price and currency, realised gain, dividends net, weight at market. Shares of the portfolio include cash. Show "invested cost" separately. Any missing or stale price or rate marks the total as incomplete.

### P3. Daily valuation and club unit value (first version, no members)
Store a daily snapshot: positions, cash, rates, total CHF. Start one **club unit at 100**; a deposit or withdrawal creates or cancels units at that day's value. The unit value *is* the time-weighted index, so one mechanism gives both the return and the later basis for members. Also show the money-weighted return (XIRR), annualised only after one year.

### P4. Alerts as recorded events (first version): section 5

### P5. Benchmark (soon after)
Compare the unit value with one broad **total-return** index or fund in **CHF**, never a price index. Whether EODHD supplies a total-return index for Switzerland is **unverified**; a fund with adjusted closes is the fallback. Show NAIC's 15 % a year target (HB) as a goal line, not a forecast.

### P6. Portfolio Management Guide form (soon after)
This NAIC form (`docs/NAIC/forms/`) tracks P/E guide lines, price zones and the P/E *at each meeting*. It suits a club better than any risk ratio.

### Risk measures
**Useful:** weight by security, sector, currency and size; loss to the stop and share of value without a stop; weighted projected 5-year return; weight of holdings whose study is stale or whose quality fell; monthly fall of the unit value from its peak.
**Noise, do not build:** beta, Sharpe, Value at Risk, correlations, daily gain headline, any single "risk score". HB p. 71-72 warns that daily tracking can harm the portfolio and asks for a quarterly review of each stock.

**Capital at risk, replaced by two numbers** when a stop exists: *possible loss against cost* = max(0, cost − min(stop, price)) × quantity; *fall to the stop* = max(0, price − stop) × quantity. Both ignore gaps below the stop; say so.

## 4. Sizing and diversification
- Keep the size targets 25/50/25 (`app/src/config.rs:48-52`), measured at market value. Sales boundaries are in USD in the source but compared in the reference currency; store their currency.
- The 50 % concentration threshold (notice from 40 %) is too late for a club. HB suggests about 10 to 20 companies, so an equal weight is 5 to 10 %. **Proposed defaults, my judgment, not a NAIC rule:** notice at 15 %, strong at 25 %; sector 30 %; currency: information only. No notice below 8 holdings, except the strong one.
- Before a buy is recorded, show the weight after it; never block.

## 5. Stops and alerts

**The conflict is real.** The handbook's rules say do not sell "because of a paper loss" and, in the sell zone, "be slow to sell" a great company. It names deteriorating fundamentals as the first reason to sell (HB p. 73-74). A trailing stop sells on price alone. The owner's rule gives the stop priority (FR47). Keep it for *ordering*, but `trigger_state` then *hides* the other fact (`core/src/risk/mod.rs:179`). Show: "Stop reached. Price in the buy zone. Study 4 months old; quality signals: none." Then offer: review the study, record a sale, keep with a reason. Stops remain **optional per holding**, based on daily closes.

| Alert | Computation | Default repetition |
|---|---|---|
| Stop reached | split-adjusted close ≤ level; level = highest close since set × (1 − %) | once, then weekly until someone records a decision |
| Buy zone entry | yesterday outside, today at or below the zone top; watched or held; study not stale. Below the band: separate wording, "check the study" | once; re-arm after 5 closes outside |
| Sell zone entry | at or above the zone bottom, **including above the band** | once, then at the quarterly review |
| New results | new reported quarter or year differs from the stored one | once per period |
| Stale study | no human review for 3 months (held) or 12 (watched); or results newer than the review | monthly, grouped |
| Fetch failure | no new close for 3 expected sessions, or a key/quota error | day 1, then weekly; one line per cause |
| Concentration (proposed) | market weight over threshold | on crossing; re-arm 2 points below |
| Split or currency change to confirm (proposed) | provider event on a held security | daily; it blocks other alerts |

An alert is a stored **event** (security, values used, rate, study version, state, who handled it), not a screen state. Handling it applies to the whole group. Stale data never creates a price alert. A digest with nothing new is not sent.

## 6. Multi-user controls
- "Studies" role may record trades: agree, with author logged. Suggest a separate **"may record trades" permission** (a treasurer), on by default.
- Correct by reversal plus new entry, linked to the original and with a reason. Nothing is deleted.
- **Monthly reconciliation** of quantities and cash against the bank statement; it catches more errors than second-person confirmation (optional, off by default).
- AI may never record or propose a trade. Today's rule also excludes the portfolio from MCP (PRD Appendix A); keep it.

## 7. Members' shares
Leaving them out is **sound for the screens, unsafe for the data**. Deposits without a contributor cannot be divided later.

Swiss reason: a search extract of federal leaflet S-018 ("Investment-Clubs") says the club, a simple partnership, has in principle no refund claim of its own; claims belong primarily to members, with a joint Form 25 possible under conditions. I could not open the document (404), so the owner must confirm this. Source: https://www.estv.admin.ch/dam/estv/de/dokumente/vst/merkblaetter/vst-mb-s-018-25-de.pdf.download.pdf/vst-mb-s-018-25-de.pdf

**Model now:** a contributor on every deposit and withdrawal (a person, not necessarily a user account); units and unit value (P3); gross, withholding, *recoverable* part, country and both ex-date and pay date on dividends. **Later:** member statements, withdrawals, tax extracts. For a family or company, one default contributor.

## 8. Not to do
Broker orders; tax returns; tax lots (average cost is enough); portfolio optimisation; intraday data. One portfolio, but keep a **bank account label** on events for reconciliation.

## 9. Questions for the other three
**Architect**
1. Can the ledger be append-only, with positions and valuations rebuilt from it in one transaction?
2. After a correction in the past, do we recalculate daily snapshots, or keep the reported ones and show a difference?
3. Which job order guarantees splits → prices → rates → valuation → alerts?

**Product/UX**
4. How do we show both "stop reached" and "buy zone" without implying an instruction?
5. Is a monthly reconciliation acceptable work for a club?
6. Is one unit value plus two returns understandable, or should the money-weighted one be in a detail view?

**NAIC specialist**
7. Does NAIC material support any trailing stop? I found none in the handbook.
8. Above the forecast high: is "sell zone" correct, or "revise the study"?
9. Are quarterly review, 15 % and the size table the right defaults for Swiss and European companies, and which currency applies to the size boundaries?
10. Does the Portfolio Management Guide belong in the first version?
