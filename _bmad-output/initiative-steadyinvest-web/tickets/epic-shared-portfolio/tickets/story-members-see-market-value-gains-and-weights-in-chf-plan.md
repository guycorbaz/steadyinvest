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

## Decisions

Lead decisions of 2026-12-22, after the second review:

- The value uses the provider's closes only. A price that a member typed in a study stands in only
  for a holding that has no close at all, and the page says who typed it. The zone stays the
  studies list's computation; when its price is not the close of the value, the page names it.
- A holding with a waiting split, or with a confirmed split dated after the day from which it has
  been held without a break, has no value, gain or weight until story 7 reads the split into the
  quantity: it is left out of the totals like a holding without a price, its cost stays in the
  cost of the holdings, and the reason is named.
- A bank account without cash needs no rate: it is no cause and leaves nothing out; its line still
  reads « no rate ».
- A close that does not rescale, or a sum out of range, is named « not calculable », each once.

Taken without an owner (conservative):

- Totals add what is known; a stale close or rate is used and named.
- A close stored in another currency than the holding's quote currency gives no value and is named.
- Weights are rounded each on its own to one decimal and may not total exactly 100 %.
