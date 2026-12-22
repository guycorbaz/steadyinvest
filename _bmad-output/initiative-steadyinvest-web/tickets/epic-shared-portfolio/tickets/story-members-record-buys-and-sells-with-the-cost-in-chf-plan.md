---
title: "Members record buys and sells, and the cost in CHF keeps the rate of the purchase"
type: feature
ticket: '2'
created: '2026-12-22'
status: in-review
baseline_revision: '2f27bf6'
route: full
route_source: auto
risk: high
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
---

## Intent

**Traces:** E05-REQ-26 to 40, 91, 92; INV-4, INV-5, INV-8.

**Problem:** the portfolio holds cash only: no trade, no holding, no cost; a security that only the
portfolio holds would get no price, no rate and no decidable split.

**Approach:** buys and sells are entries of `portfolio_entries` (migration 0025: security, quote
currency, quantity, price, fees, and the rate to CHF kept with the trade, stored with its session
or typed); the settled amount is the column `amount`. The quantities are checked under the lock of
the portfolio, in the transaction that writes (E05-REQ-32). Holdings and costs are computed on
reading (`services::holdings`, AD-10); the trade form asks the server for the proposed settled
amount, the implied rate and the rate to CHF (`POST /app/portfolio/trade-preview`). The view
`held_securities` (security ids only) lets the job add held securities to the runs, the rates and
the open splits without reading an entry.

## Formulas

- Rate of the trade (A per 1 Q): 1 when the bank account holds the quote currency; otherwise
  `(settled − fees) / (quantity × price)` for a buy, `(settled + fees) / (quantity × price)` for a
  sell. None (refused, `settled_too_small`) when the settled amount leaves nothing for the shares.
- Cost of a buy in Q: its settled amount when A is Q (held to `quantity × price + fees` to the cent, else
  `settled_differs`); otherwise `quantity × price + fees / rate`; in CHF: `settled × rate_chf` (1 in CHF).
- A buy re-averages the cost per share in Q and in CHF; a sell leaves both unchanged.
- The entries of one day: buys first, then by number; the quantity check reads the end of each day.
- Displayed: cost in CHF to the cent, average cost to 4 decimals (at least 2), implied rate to 4,
  half away from zero; nothing rounded before display.

## Decisions taken without an owner (conservative, recorded in the PR)

- A price is typed in the stored quote currency, in main units (2.50 GBP for 250 pence), as the
  owner's « vraies valeurs » keeps prices.
- Within one day, buys count before sells (the trade time is not recorded).
- A typed rate while a stored one applies is refused (`rate_stored`), never ignored in silence.
- Empty fees are zero.
- A sold-out security leaves the runs at once (it is no longer held).
- A correction that keeps the day and the bank account keeps the rate to CHF of the entry it
  corrects: a stored one stays (a typed one is refused, `rate_stored`), a typed one may be typed
  again (E05-REQ-36, 37); its preview shows the kept rate.
- A buy is refused (`quote_currency_changed`) while shares bought in a former quote currency of the
  security are held; a sell takes them in their currency.
- A settled amount that implies a rate of the trade beyond 1:1,000,000 either way, or a trade worth
  more than 15 digits in its quote currency, is refused (`settled_too_small`): a typing error.
- A security stored with a hundredths quote currency (GBX) trades in its main currency (GBP).
