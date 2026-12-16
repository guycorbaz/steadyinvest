# NAIC / BetterInvesting method review

Marks: **[V]** verified in code or source, **[I]** inferred. I ran nothing; figures were recomputed outside the engine.
Sources: HB = `docs/NAIC/SSGHandbook.pdf`; TUT = `docs/NAIC/Stock Selection Guide Tutorial.pdf`; CALC = BetterInvesting [SSG Calculation Reference](https://www.betterinvesting.org/getmedia/2e4b0bf8-c617-4940-a219-e4868ee67bf7/ssgcalculationreference.pdf); PERT = [PERT Calculation Reference](https://www.betterinvesting.org/getmedia/78429377-cbb0-4f46-a7f7-6a3fa4171399/pert-report-calculation-reference.pdf) (Oct 2024).

## Verdict
On the fixture checked, the arithmetic matches the spec, and unknown values are handled carefully. The weakness is the reference: the spec follows the older tutorial and paper form, while the Handbook and current tools differ. The larger gap is follow-up: the method reviews each holding quarterly, and the app has no quarterly data.

**One choice comes first.** "NAIC decides" is ambiguous, because NAIC disagrees with itself over time: paper form (1996/2005) against Handbook and current tools. I recommend the current tools for calculations and the paper form for layout.

## Hand check: fixture g01 (`app/assets/golden/g01-worked-example.json`)
| Figure | By hand | Fixture |
|---|---|---|
| Forecast high | 18 × 2.48832 = 44.78976 | same |
| Forecast low (a) | 9 × 1.40 = 12.60 | same |
| Zone tops, thirds | 12.6 + 32.18976/3 = 23.33; 34.06 | same |
| U/D at 18 | 26.78976 / 5.40 = 4.96 | same |
| Current P/E; relative value | 18/1.60 = 11.25; 11.25/15 = 75 % | same |
| Average yield | 1.96646 × 30 % / 18 = 3.28 % | same |
| Total return | 20 % + 3.28 % = 23.28 % | same |

The same case under current BetterInvesting rules: buy zone up to **20.65** (not 23.33), sell zone from **36.74** (not 34.06), projected yield 30/18 = **1.67 %**, total return **21.7 %**, and a second, prudent return on the average P/E of **15.5 %**, which the app does not show.

Cross-check with the Handbook's own example (O'Hara Cruises, HB p.48-58): high 261.5 (book 261.30), U/D 3.34 (3.3), average-P/E return 9.6 % (9.6 %). The app's formula would give a 1.5 % average yield where the book gives 1.0 %. Thirds would put the buy limit at 164.70; the book says 152.60.

## Defects
**Matches no NAIC source I found**
1. **Dividend-supported low uses the average high yield** (`core/src/ssg/risk_reward.rs:25-33`, `valuation.rs:104`). HB p.50 and CALC use the *highest* yield of five years; TUT p.19 lets the user choose, usually the latest. The average gives too high a floor. Example: yields 2 to 4 %, dividend 0.45: app 15.00, NAIC 11.25. g11 misses it because its yields are all 3 %.

**Contradicts the method's intent**
2. **Price at or below the forecast low is treated as favourable**: U/D "∞", criterion met (`core/src/method/mod.rs`, `UD_UNDEFINED_MEETS_TARGET`), smiling emoticon (`app/src/viewmodel/studies.rs:209-212`). HB p.52: "your forecast prices are wrong", lower the forecast. NAIC's [PERT article](https://www.bivio.com/kic/file/Public/Documents/Take%20a%20Portfolio%20Snapshot%20with%20PERT.pdf) calls such ratios (99.9 to 1) red flags. This is owner decision H; I ask him to revisit it with this evidence. Below the low, the zone is also unknown, so the verdict contradicts itself.
3. **A price above the forecast high raises no sell-zone signal**. `present_zone` returns none (`risk_reward.rs:82-85`) and the trigger tests only `zone == "sell"` (`app/src/wiring/holdings.rs:205`, `app/src/state/review.rs:537`). The most overvalued holding goes quiet. Serious once alerts are e-mailed.

**Data defects that automation will amplify**
4. **A new fiscal year is not added to an existing study** (`app/src/state/refresh.rs:129-133`); it is only counted as unmatched (`:192-199`). The user must click "+ année".
5. **Statements in another currency than the quote distort relative value** [I, from the spec and mapping]. Historical P/E = CHF price / USD EPS, while the trailing EPS is in the quote currency. Example at 0.88 CHF/USD, EPS 8 USD, price 100 CHF: historical P/E 12.5, current P/E 14.2, so relative value reads 114 % instead of 100 %. A warning exists; the "< 100 %" criterion still uses the figure.

## Differences to decide (not plain errors)
| Topic | App | Current NAIC |
|---|---|---|
| Zones | thirds (`risk_reward.rs:63`), as printed on the form | 25/50/25 (HB p.51). With thirds, the buy limit has U/D 2, contradicting the app's own ≥ 3 test; with 25 % it is exactly 3 |
| Start of EPS projection | last fiscal year (`growth.rs:181-185`) | trailing 12 months by default; annual or trend by choice ([help page](https://www.betterinvesting.org/help-center/browse-topics/education-publications/Why-are-there-three-Projection-Starting-Points-Ann)). On g01: 2.36 against 2.58 |
| Historical growth | first and last year only (`growth.rs:165-172`) | least-squares on logarithms (CALC). One bad end year distorts the app's rate. A log-fit helper already exists (`growth.rs:70`) |
| Average yield | mean EPS × payout / today's price | payout / forecast P/E (CALC) |
| Return on equity | year-end equity, as on the form | average equity (CALC) |
| High P/E caution | 20 and 25 | personal ceiling of 30 (HB p.46) |

## Section by section: what is missing
- **Growth**: the latest-quarter box is always empty (`report/src/form.rs:131-139`); no growth target by company size (12 %, 7-12 %, 5-7 %: HB p.37).
- **Management**: debt is never raised (`high_debt`, no input). Bank margins need separate treatment.
- **P/E history**: no way to strike out an abnormal year, which HB p.45 teaches as routine.
- **Risk and reward**: no reminder that the low should sit about 20 % below the price (HB p.51).
- **Five-year potential**: no average-P/E return. Two growth judgments can disagree: §4 uses the typed high EPS while §5 uses the growth rate (known, `app/src/viewmodel/engine.rs:1070`).

## Other tools
| Tool | State |
|---|---|
| Stock Comparison Guide | Present, good. Insider ownership absent and said so |
| Stock Checklist | Present (`core/src/checklist.rs`) |
| Preferred procedure | **Missing**: the spec names it (§1), no code. Sales → margin → tax → shares → EPS |
| PERT | **Missing**: the Review screen covers diversification and study state, not quarterly change against forecast |
| PERT-A / trend | **Missing** (needs quarterly history) |
| Portfolio Management Guide | **Missing**; the P/E-at-meeting log suits a club |
| Challenge of a holding | Partial: replacement candidates appear on a sale, not as a standing comparison |

## Who judges what
- **The user**: sales and EPS growth, high and low P/E, low EPS, choice of low price, excluded years, quality opinion, decision.
- **Facts, updated automatically**: prices, statements, trailing EPS, indicated dividend (today typed by hand).
- Moving facts can move results without touching a judgment: a derived high EPS shifts when a new year arrives. **Freeze the starting EPS with the judgment** and show "would now be X".

## What automatic updates should trigger
| Event | Effect |
|---|---|
| New price | Recompute zone and U/D. Alert only on a *crossing*, including above the high and below the low |
| New quarter | Update quarterly facts; compare sales, pre-tax profit, EPS and trailing EPS growth with the study's forecast (the PERT test); mark "to review" |
| New fiscal year | Add the year, roll the windows, mark **stale**; judgments kept, old and new results side by side |
| Restated history or split | Keep validated figures, show the difference; per-share judgments need an explicit, confirmed split adjustment |
| Fetch failure | Keep the last value, dated; no zone alert from it |

A study is **stale** when results were published after its judgments were last confirmed. "Confirmed unchanged" must count as a review. HB p.72 asks for a quarterly review; the app's 12 months is too slow. For half-yearly reporters, follow their publications, not a 90-day clock. One weak quarter means "investigate"; two in a row means "act" ([NAIC workshop](https://www.bivio.com/big_group/file/Public/Portfolio%20Area/Educational%20Materials/Portfolio%20Management%20Workshop%20Session%203.doc)).

The trailing stop is not an NAIC tool: HB p.74 warns against selling on price alone. Keep it, labelled as the club's own risk rule.

## Non-US traps
Half-yearly reporting; IFRS against US GAAP; one annual dividend, paid from the previous year's profit; special dividends inflating payout; withholding tax (gross in the study, net in the portfolio); ADR ratios; share classes; size bands set in USD.

## What an AI may propose
Any judgment, as a range plus one value, with: the historical figure, the rule used (e.g. "declining P/E: no higher than the latest year"), dated sources, what would prove it wrong, and the effect on zone and U/D. Also: years to exclude, a reading of quarterly deviations, candidates with a checklist. Never: accept, fill a missing fact by estimate, raise several judgments together without showing the combined effect, or say "buy". Flag proposals above historical growth, above 15-20 %, EPS growth above sales growth, or P/E above the average ([BetterInvesting aid](https://www.betterinvesting.org/getmedia/3dd4c27c-04a6-469a-a698-8c53fdbb6db9/Instructions-for-Aids-in-Making-Judgments-On-Line-SSG-Plus-Judgments-2019.pdf)).

## How a club works
Monthly meeting: members present new and updated studies, the portfolio is reviewed, members vote, and stocks to study are assigned ([sample agenda](https://www.betterinvesting.org/getattachment/investment-clubs/how-to-start/form/meeting/generalmeetingagenda.pdf?lang=en-US)). So the app needs an assigned member per stock, a meeting pack, and a recorded decision with its reason.

## Ranked proposals
1. Settle the reference edition; fix defects 1-3; decide 25/50/25 and TTM start. One method version, before any new data exists.
2. Quarterly data and the event table above, including automatic new years.
3. PERT as the main portfolio screen.
4. Excluded years, preferred procedure, average-P/E return.
5. Currency conversion per fiscal year; until then, withhold relative value.
6. Assigned member, meeting pack, decision log.
7. Standing challenge, with the [NAIC workshop](https://www.bivio.com/crowriver/file/Public/Webpages/Portfolio%20Management%20Workshop.pdf) tests: U/D under 1 means risk exceeds reward; with relative value over 150 %, consider selling; over 10 % of the portfolio, consider trimming. The candidate has equal or better quality, U/D ≥ 3, and recovers taxes and costs within one to two years. Check quality first: a failing company looks cheap.
8. Least-squares growth; debt.

**I would not**: rank or score stocks automatically, adjust judgments after results, mail daily price moves, or reproduce NAIC logos and form artwork.

## Not checked
EODHD's quarterly coverage for Swiss and European companies; the trailing-EPS currency for NOVN or ABB; BetterInvesting's "offense or defense" slides (download unreadable); the Official Guide's challenge chapter (read only through the workshop).

## Questions
**Architect**: Can each judgment store the facts it was based on (starting EPS, last quarter, method version), so staleness is computed, not guessed? Can quarterly facts be stored as published, with restatements kept?
**UX**: How do we show "facts changed, judgments kept" without alarm? Is "confirm unchanged" one gesture per study or per judgment? Where does PERT sit for a read-only member?
**Portfolio and risk**: Do you accept the trailing stop as separate from the method, never shown as an NAIC signal? Should a sell-zone alert carry HB's "be slow to sell" context? Which costs and taxes enter a challenge?
