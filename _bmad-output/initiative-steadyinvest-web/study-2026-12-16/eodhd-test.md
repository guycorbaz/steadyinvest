# EODHD test on twelve securities

Run on 2026-12-16 with the owner's paid key, at the owner's request. 144 API calls. One fetch per security: fundamentals, 14 days of prices, splits. Raw answers are not kept in the repository.

## Result

EODHD serves all twelve. Interim results can drive the quarterly review and the "new results" warning, after the checks below.

| Security | Quote / accounts | Interim rhythm | Latest interim |
|---|---|---|---|
| NESN.SW Nestlé | CHF / CHF | half-year | 2026-06-30 |
| SIKA.SW Sika | CHF / CHF | half-year, with stray quarters | 2026-06-30 |
| NOVN.SW Novartis | CHF / **USD** | quarter | 2026-09-30 |
| ABBN.SW ABB | CHF / **USD** | quarter | 2026-09-30 |
| ASML.AS ASML | EUR / EUR | quarter | 2026-09-30 |
| SAP.XETRA SAP | EUR / EUR | quarter | 2026-09-30 |
| MC.PA LVMH | EUR / EUR | half-year, with empty quarters | 2026-06-30 |
| NOVO-B.CO Novo Nordisk | DKK / DKK | quarter | 2026-09-30 |
| AAPL.US Apple | USD / USD | quarter | 2026-09-30 |
| MSFT.US Microsoft | USD / USD | quarter | 2026-09-30 |
| 005930.KO Samsung Electronics | KRW / KRW | quarter | 2026-09-30 |
| 2330.TW TSMC | TWD / TWD | quarter | 2026-09-30 |

Yearly statements go back 24 to 42 years, with sales, net profit and pre-tax profit in every year.

## Traps found

1. **"Quarterly" can mean half-yearly.** The last four entries cover two years for LVMH and Sika. Four reported EPS values add up to 49.92 for LVMH, against 21.98 for the real last twelve months.
2. **`Earnings` EPS is unreliable.** Nestlé 2024 shows 6.95 a year, against 4.19 from net profit and shares: a wrong third-quarter value of 2.51 was added. 2019 and 2021 are wrong too. For SAP, ABB and Novartis it often differs strongly from net profit per share, which suggests adjusted earnings. The present engine already avoids this field for yearly EPS.
3. **Periods do not always add up to the year.** Sika's entries total 1.5 times its 2022 and 2023 sales, because stray quarters sit beside half-years.
4. **`filing_date` is often the period end,** not the publication date (all of the last 8 for Nestlé and ABB). `reportDate` is plausible in most cases but shows 2025-12-31 for Nestlé's 2025 results.
5. **Yearly `Earnings` carry a partial current year** under a quarter-end key (ABB, "2026-09-30": 2.39).
6. **Currencies mix.** Novartis and ABB publish in USD and trade in CHF. `Highlights.EarningsShare` for them looks converted to CHF (inference from its size), so it cannot be compared directly with their yearly EPS.
7. **The split feed holds more than splits:** small ratios for ABB 2022 (1.036), and for TSMC from 2007 to 2009 (about 1.005).
8. **Samsung's trailing EPS differs** between `Highlights` (29 063) and net profit per share (32 689); cause unknown.

## Consequences for the design

- Derive the period length from the dates and the yearly total, never from the word "quarterly".
- Use EPS from net profit and shares; never sum `epsActual`.
- Detect new results by a period not seen before, and store the date first seen. Do not rely on `filing_date`.
- Accept interim data only when it agrees with the yearly total; otherwise show it as "to check".
- Keep the statement currency and the quote currency on every fact.
- Let a member confirm every entry of the split feed.

## Not tested

Other securities, how quickly new results arrive, and changes to past figures. The owner's other markets of interest (Japan, Hong Kong, Singapore, India) do not appear on EODHD's public list.
