---
title: "Members see market value, gains and weights in CHF, and an incomplete total says why"
type: feature
ticket: '4'
created: '2026-12-22'
status: in-review
baseline_revision: 'f8af19a'
route: full
route_source: auto
risk: medium
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
---

## Intent

**Traces:** E05-REQ-46 to 55; INV-5, INV-8; owner decisions of 2026-12-22 (Q12: weights include
the cash; one quote currency per holding; holdings computed per quote currency).

**Problem:** the Portfolio page shows what each holding cost, not what it is worth, so members
cannot see their gains, their weights or whether a total rests on old prices.

**Approach:** no migration and no nightly phase. `Portfolio::portfolio` values each holding on
reading (`services::valuation`, pure): the latest price fact of the security (`Store::latest_prices`,
the latest revision of its latest session, as a study reads it), read on the shares of now through
the splits in use (`studies::price_on_new_shares`, now shared by the study, the list and the
portfolio), converted to the main unit when it is stored in hundredths; the latest stored rate to
CHF of the quote currency. The zone is the studies list's own computation (`line_now`,
`validated_at_price`), called for each held security with a study. The page only orders the
holdings by the server's values (`web/src/lib/holdings.ts`).

## Formulas

- Value in Q = cents(quantity × close); value in CHF = cents(quantity × close × rate), from the
  exact product; rate 1 for CHF.
- Cost in Q = cents(Σ quantity × average of each bank account); cost in CHF as story 2.
- Gain = value − cost, in Q and in CHF; its word: gain above zero, loss below, even at zero.
- Portfolio value = Σ values in CHF of the holdings that have one + the cash in CHF of the bank
  accounts that have a rate. Weight = value ÷ portfolio value × 100, one decimal, half away from
  zero; none when the portfolio value is zero or below. The cash has its own weight.
- Stale: a close or a rate whose session is more than 7 calendar days before today in the
  installation's zone (`session_is_stale`, the one rule of E04-REQ-50).
- Order: weight, highest first; a holding without a value last; then symbol and currency.

## Decisions taken without an owner (conservative, recorded in the PR)

- The close is the latest price fact, as on the studies list, so the zone and the value read the
  same price; a price typed in a study by a member therefore counts as the latest price when it is
  newer than the stored close.
- Totals add what is known: a holding without a close or a rate, or a bank account without a rate,
  is left out of the value and has no weight; a stale close or rate is used and named.
- A bank account in a currency without a rate, or with a stale one, makes the totals incomplete even
  when its cash is zero (E05-REQ-52 names the account, not its cash).
- A waiting split (`suspends`) makes the holding provisional and the totals incomplete
  (E05-REQ-81, early); so does a split in use dated after the day from which the holding has been
  held without a break, since story 7 has not yet read the split into the quantities.
- A close stored in another currency than the holding's quote currency (after the main unit) gives
  no value and is named.
