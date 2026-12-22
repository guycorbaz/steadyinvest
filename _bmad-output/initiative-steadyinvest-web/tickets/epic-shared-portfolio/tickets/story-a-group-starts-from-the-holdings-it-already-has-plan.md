---
title: "A group starts from the holdings and cash it already has"
type: feature
ticket: '3'
created: '2026-12-22'
status: in-review
baseline_revision: '439a71a'
route: full
route_source: auto
risk: medium
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
---

## Intent

**Traces:** E05-REQ-42 to 45; INV-4, INV-5; owner decision of 2026-12-22 on Q7.

**Problem:** a group that already owns shares and cash can only type them as invented deposits
and buys, which distort the contributions and need a price, fees and a rate the group no longer
knows.

**Approach:** two new kinds of `portfolio_entries` (migration 0026). An `opening_holding` names a
security, its quote currency, a bank account, a date, a quantity and two typed totals, `cost` in
the quote currency and `cost_chf`, both `numeric(20, 2)` above zero; it has no `amount`, price,
fees or rate. An `opening_cash` is a deposit's twin: bank account, date, amount and contributor
(E05-REQ-09, 10), one entry per contributor (owner, Q7 changed). Both are recorded with the
`RecordTrades` permission and a command key, under the lock of the portfolio, and corrected or
cancelled by a reversal. The opening holding takes part in every check of a trade: the quantities
(E05-REQ-32) and the one quote currency (E05-REQ-33) are checked in the writing transaction, the
security must be known with its quote currency (E05-REQ-28), and a correction keeps the currency
its entry was recorded in. The view `held_securities` counts it, so a security only opened joins
the runs, the rates and the open splits.

## Formulas

- An opening holding counts as one buy without fees: cost in Q = `cost`, cost in CHF = `cost_chf`,
  whatever the rates (E05-REQ-37). Average = total cost ÷ quantity in each currency; later buys
  re-average from it; a sell leaves it.
- Intraday order: buys first, an opening holding among them, then by number.
- Opening cash adds `amount` to the cash of its bank account as a deposit does.

## Decisions taken without an owner (conservative, recorded in the PR)

- Both costs are amounts in cents (at most 2 decimals, 15 digits), refused as `invalid_cost`
  otherwise; a security quoted in CHF has one cost: two different costs are refused
  (`opening_costs_differ`) and the form asks it once.
- An opening holding keeps no exchange rate and needs none, even in a bank account in another
  currency than CHF or without a stored rate: its cost in CHF is typed (E05-REQ-42).
- An opening holding is corrected only into an opening holding, opening cash only into opening
  cash (a correction keeps the kind, as before).
- No date rule beyond "not after today": an opening balance may follow other entries; the
  quantity check then judges it like a buy of its date.
