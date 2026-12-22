---
title: "Members follow the portfolio's value and contributions over time"
type: feature
ticket: '9'
created: '2026-12-22'
status: in-review
baseline_revision: 'd71ba23c'
route: full
route_source: auto
risk: medium
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
---

## Intent

**Traces:** E05-REQ-93 to 104; INV-5, INV-6, INV-8, INV-14; owner decisions of 2026-12-22 (the
chart; E05-REQ-103 time-weighted return and E05-REQ-104 gain or loss now; E05-REQ-102 amended),
Q13 (opening holdings in the contributions at their CHF cost) and Q14 (a carried value marks a
point incomplete only beyond 7 days).

**Problem:** the Portfolio page says what the portfolio is worth today, not how it got there, what
it gains on what the members paid in, or what it returns.

**Approach:** no migration, no table, no nightly phase, no provider request. Story 4's valuation
becomes one pure function, `portfolio::valued(standing, accounts, market, day, on)`: `on = None`
is the Portfolio page (latest close, rate and split of all, stale rules from today, exactly as
before); `on = Some(D)` is a point of the chart (the standing entries dated on or before D, the
latest close and rate on or before D, the splits in use and the open splits dated on or before D,
stale rules from D). `Market` is read once per page: every provider close of the securities that
an entry names (`Store::price_history`, a typed price only for a security without any provider
close, as `latest_prices` read it), every stored rate (`Store::rate_history`), their splits in use
and the open splits. The last point is the page's own result, so it equals the total with the
same causes. `services::history` adds the contributions, the points, the time-weighted return and
the gain or loss now, all pure.

## Formulas

- Points: each Friday from the first one on or after the first standing entry, and today when it
  is not a Friday.
- Value of a point = `valued(…).totals.value_chf` to the cent; its causes are the page's causes
  but « no weight », plus the contributions that no rate converts.
- Contribution of an entry: deposit and opening cash `+amount`, withdrawal `−amount`, at the rate
  of its date or of the latest session at most 7 days before (E05-REQ-35), 1 in CHF, each to the
  cent; opening holding `+cost_chf`. Missing rate: left out and named.
- Period between two consecutive points (lead decision 2026-12-22: Modified Dietz, chained):
  r = (V_end − V_start − C) ÷ (V_start + Σ wᵢ·Cᵢ), the Cᵢ the contributions dated in
  (start, end], C their sum, wᵢ = days from the flow's date to the end ÷ days of the period;
  skipped (`no_value`) when the denominator ≤ 0, skipped (`provisional`) when either point waits for a split,
  skipped (`left_out`) when either point leaves an amount out (no price, close in another
  currency, no rate, not calculable, a contribution without a rate); a stale value still counts.
- Since the first entry: the points of the rate start with the value at the end of the first
  entry's day (not drawn when it is not a Friday); the contributions of that day are in that
  value, so they are no flow of the first period.
- Return = Π(1 + r) − 1 over the periods that count, percent, two decimals, half away from zero;
  a year too when the counted periods span more than 365 days, from the first that counts to the
  last: (1 + R)^(365 / days) − 1.
- Last 52 weeks: from the last point on or before today − 364 days (never shorter), cumulative
  only; « not yet » without such a point.
- Gain now = page total − contributions of today; its session is the latest close of a holding
  that has a value in CHF; the previous day is the latest close session of a security held now,
  before that session and not before the first entry; change = gain now − (value − 
  contributions) of that day.

## Decisions

Taken without an owner (conservative, NAIC and the epic):

- The first point is the first Friday on or after the first entry, so no point precedes the money;
  the return starts from the value at the end of the first entry's day (review: otherwise the
  first week was out of the rate, and the worked example read −0.60 % beside a gain of 15.00).
- A period that a provisional point touches is left out of the return and named, so that a
  waiting split never reads as a fall (INV-6); the value line of the chart breaks there.
- A provisional point keeps story 4's value (holding left out) and says so, rather than a value
  that the page itself does not give.
- The rate a year counts the days of the periods that count, so that a skipped first period (no
  money yet) does not stretch the year.
- A period that a point leaving an amount out touches is left out of the return and named (review:
  a holding first priced read as +520 %). The requirement asked only for a mark. Owner question.
- The gain or loss now is marked incomplete when the page's total is, and also when a
  contribution has no rate.
