# Reference cases before and after the Handbook rules

Story 3 (method `ssg-1.3.0` to `ssg-1.4.0`). For the owner to read at the end of epic 1.

| Case | Price | Upside/downside | Buy up to: before | after | Sell from: before | after | Zone: before | after | Candidate: before | after |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| g01 | 18.00 | 4.96 | 23.33 | 20.65 | 34.06 | 36.74 | buy | buy | yes | yes |
| g02 | 18.00 | 7.08 | 24.86 | 22.13 | 35.77 | 38.50 | buy | buy | yes | yes |
| g03 | 18.00 | 4.63 | 23.07 | 20.36 | 33.93 | 36.64 | buy | buy | yes | yes |
| g04 | 23.33 | 2.00 | 23.33 | 20.65 | 34.06 | 36.74 | buy | neutral | no | no |
| g05 | 20.65 | 3.00 | 23.33 | 20.65 | 34.06 | 36.74 | buy | buy | yes | yes |
| g06 | 24.00 | 1.82 | 23.33 | 20.65 | 34.06 | 36.74 | neutral | neutral | no | no |
| g07 | 28.00 | 0.19 | 17.10 | 15.30 | 24.30 | 26.10 | sell | sell | no | no |
| g08 | 18.00 | 4.96 | 23.33 | 20.65 | 34.06 | 36.74 | buy | buy | yes | yes |
| g09 | 18.00 | unknown | — | — | — | — | — | — | no | no |
| g10 | 18.00 | 4.12 | 22.60 | 19.82 | 33.69 | 36.47 | buy | buy | yes | yes |
| g11 | 18.00 | 8.93 | 24.93 | 22.45 | 34.86 | 37.34 | buy | buy | yes | yes |

- Only g04 changes zone: its price is one third up the range, with a ratio of 2. It was in the buy zone; it is now in the hold zone.
- g05 sits exactly on the new limit: the buy zone now ends where the ratio is 3.
- No case changes its candidate result.
- g11 uses the dividend-supported low. Its yield is the same every year, so the highest and the average yields are equal and its low stays at 15.00. With yields from 2 % to 4 %, an automated test gives 11.25 instead of 15.00.
- No reference case has a price outside its range. Separate tests cover it: below the low the forecast is to review, above the high the price is beyond the sell zone, and no criterion is favourable.

## Story 5 (method `ssg-1.5.0` to `ssg-1.6.0`)

The average yield is the average payout ÷ the judged average high P/E, the return on equity divides by the mean of the book values per share at the end of the year before and of the year, and a trend is even within 2 % of its average. The goldens were re-derived by hand from their inputs (provenance of each fixture); the engine reproduces them.

| Case | Average yield: before → after | Total return: before → after | Average ROE: before → after (years) | Latest ROE | ROE trend | Candidate |
| --- | --- | --- | --- | --- | --- | --- |
| g01 | 3.28 → 1.67 | 23.28 → 21.67 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | yes → yes |
| g02 | 3.61 → 1.67 | 24.61 → 22.67 | 20.00 → 20.95 (5) | 20.00 → 20.95 | even → even | yes → yes |
| g03 | 3.28 → 1.67 | 23.28 → 21.67 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | yes → yes |
| g04 | 2.53 → 1.67 | 16.46 → 15.60 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | no → no |
| g05 | 2.86 → 1.67 | 19.61 → 18.42 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | yes → yes |
| g06 | 2.46 → 1.67 | 15.75 → 14.96 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | no → no |
| g07 | 1.47 → 1.50 | 3.85 → 3.88 | 10.80 → 11.04 (4) | 9.00 → 9.69 | down → down | no → no |
| g08 | 3.28 → 1.67 | 23.28 → 21.67 | 20.00 → 20.95 (3) | 20.00 → 20.95 | even → even | yes → yes |
| g09 | unknown → 0.00 | unknown → unknown | 12.00 → 20.95 (4) | 20.00 → 20.95 | up → even | no → no |
| g10 | 3.28 → 1.67 | 23.28 → 21.67 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | yes → yes |
| g11 | 3.28 → 1.67 | 23.28 → 21.67 | 20.00 → 20.95 (4) | 20.00 → 20.95 | even → even | yes → yes |

- The Handbook's example (O'Hara Cruises): average yield 1.51 % → 1.04 % (the Handbook prints 1.0 %), total return 13.3 % → 12.8 % (the Handbook prints 12.8 %).
- Return on equity: EPS 2.10, book values 10.00 then 11.00: 19.09 % → 20.00 %.
- g09 changes its ROE trend only because its first year (ROE −20 % before) has no year before and leaves the average.
- No zone, flag or candidate result changes.

## Story 6 (method `ssg-1.6.0` to `ssg-1.7.0`)

The earnings projection starts from the trailing twelve months by default (Handbook p. 49), the member choosing the latest fiscal year or the trend line instead. The estimated high EPS derived from a judged growth is start × (1 + growth)^5.

| Case | Start | Estimated high EPS: before → after | Forecast high | Buy up to | Sell from | Upside/downside | Total return | Zone | Candidate |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| g02 | trailing twelve months 1.74 (0.42 + 0.43 + 0.44 + 0.45) | 2.5937 → 2.8023 | 46.69 → 50.44 | 22.13 → 23.07 | 38.50 → 41.32 | 7.08 → 8.01 | 22.67 → 24.55 | buy → buy | yes → yes |

- The other cases do not change: their high EPS is typed (g01, g03 to g08, g10, g11). g09 derives none (its loss year leaves no EPS line); its trailing twelve months (−0.40) are not positive, so its start falls back on the latest fiscal year, 1.4641, with that reason.
- The Handbook's example (O'Hara Cruises): 5.82 × 1.1^5 = 9.3731682 (the Handbook prints 9.37); forecast high 27.9 × 9.3731682 = 261.51 (the Handbook prints 261.30).
- Without trailing twelve months, the latest fiscal year: 2.00 × 1.08^5 = 2.9386561536; with that year's EPS at −1, no estimate, and why.
