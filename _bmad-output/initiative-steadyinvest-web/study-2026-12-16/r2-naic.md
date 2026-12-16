# R2: NAIC method

[V] = read in a source, [I] = my judgment. HB = `docs/NAIC/SSGHandbook.pdf`, printed pages.

## 1. The edition question, for the owner
**Which NAIC should decide: the old paper form or the more recent Handbook?** They disagree on where "buy" ends.

[V] Checked again:
- **Paper form**, `docs/NAIC/forms/stock selection guide.pdf`, page 2, section 4C (© 1996): "1/3 of Range", then "Lower 1/3 (Buy)", "Middle 1/3 (Maybe)", "Upper 1/3 (Sell)". The "Guide and Report" form, page 2, prints the same.
- **Handbook**, p.51: "the lowest 25% of the range is the buy zone. The hold zone is the next 50% and the sell zone is the final 25%."
- **Tutorial**, p.19: thirds, with 25 % as a stricter variant.

Effect on fixture g01 (low 12.60, high 44.79, price 18):

| | A. Paper form | B. Handbook |
|---|---|---|
| Buy up to | 23.33 | **20.65** |
| Sell from | 34.06 | **36.74** |
| Reward/risk at the buy limit | 2 to 1 | **3 to 1** |
| At 18 | buy | buy |
| At 22 | buy, although the ratio (2.4) fails the 3-to-1 test | hold |
| At 35 | sell | hold |
| Yearly return shown | 33.0 % simple, then converted by a table | 21.7 %, plus a prudent 15.5 % |

The app today follows neither fully: thirds, but a compound return of 23.3 %.

**Recommendation: B for calculations, A for the layout of the page.** B removes the contradiction between "buy zone" and "3 to 1", buys more strictly and sells less hastily. Cost: the screen will not match a hand-filled old form, so print "25/50/25" on it.

Correction to round 1: the Handbook confirms 25/50/25; I did not confirm the percentages in today's online tools.

More evidence for defect 1: on the form, the average cell of the "% High Yield" column is **shaded out** [V]. NAIC never averages it, yet the app does.

## 2. The open points

**New fiscal year: I change my mind.** Adding it straight into the study would move averages under untouched judgments. Agreed rule:
1. The job stores the new year as a fact at once and marks the study.
2. The study shows old and new results side by side, already calculated.
3. One gesture by a member adds the year and opens the judgments for confirmation.

A study without any judgment yet may fill itself. My condition: parked must not mean hidden. Price, trailing EPS and current P/E stay live, and the waiting results appear on the home page and in the digest.

**What to freeze with the judgments**, so that the band never moves by itself:
- the **resulting forecast high and low**, as amounts;
- starting EPS and its basis (trailing, annual, trend), growth rates, high and low EPS;
- high and low P/E, excluded years, payout used;
- the chosen low-price option **and its amount**: options (b) and (d) depend on history;
- currency, last split applied, method version, author, date, latest results seen.

Not frozen: price, zone, U/D, current P/E, relative value, return.

**PERT: a small version in 1.0.** Per holding: change in quarterly sales, pre-tax profit, EPS and trailing EPS against the study's forecast, plus U/D, relative value, return and price date. Without it, "new results" alerts lead nowhere. Where quarters are missing, show half-years and trailing EPS.

**Portfolio Management Guide: after 1.0.** NAIC's own workshop says computers made its original purpose obsolete. Keep prices and quarterly results from day one, so it can be rebuilt.

## 3. Answers

**Architect**
1. *Automatic price and full verdict?* Yes. A price is a fact; it needs a date, not approval. Stale after **7 calendar days**, as in NAIC's PERT (price date turns red) [V]. One trading day is too strict and breaks on holidays.
2. *Split?* Rescale every per-share figure: EPS, low price, dividend, history. P/E, growth and U/D do not change. One confirmation, no new validation.
3. *Alerts on the last validated band?* Yes. Never validated: no zone alert.
4. *What makes a study stale?* New annual results: stale. New quarter or half-year: review due, verdict stands. Elapsed time is only a safety net: 3 months held (6 if half-yearly), 12 watched.

**UX**

4. *Reconfirm after annual results?* Yes, growth and P/E one by one; the verdict is provisional until then. After a quarter, one gesture is enough.
5. *Band fixed until accepted?* Yes, see above.
6. *Calendar or publication?* Publication.
7. *Which PMG parts?* Section 2 (buy below, sell above) and section 3 (trailing EPS, price and P/E at each meeting). Skip the hand-drawn chart.

**Portfolio and risk**

7. *Trailing stop in NAIC?* None found in the Handbook, Tutorial or the workshop pages I read. Label it the club's own rule.
8. *Above the forecast high?* Both. Signal it as beyond the sell zone **and** ask for a review: HB p.52 says the forecasts are wrong and the price "extravagantly overvalued".
9. *Defaults for Europe?* Quarterly review: yes, following publications. 15 %: a goal for the whole approach, not a test per stock. Size bands are in USD: convert sales to USD and store the rate.
10. *PMG in the first version?* No, see above.

## 4. Where I changed, where I disagree
**Changed**: parking new results; U/D and relative value belong to live facts; the portfolio specialist's D1 (splits) ranks above my missing features, because it creates false alerts.

**Still disagree**
- *UX*: moving the whole Revue after 1.0. The small PERT must stay.
- *Portfolio*: silencing the buy-zone alert when a study is stale. Send it, worded "study older than the latest results".
- *Owner decision H*: a price below the forecast low should not count as favourable (HB p.50: "your forecast is already wrong"). I ask for a fresh look.

**Language**: the neutral-wording check must cover English and French.

## Not checked
EODHD's quarterly data for European companies; what each EODHD plan allows.
