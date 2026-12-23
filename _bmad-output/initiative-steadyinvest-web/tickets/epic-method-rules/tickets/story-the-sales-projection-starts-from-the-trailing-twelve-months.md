---
id: 7
type: story
title: "The sales projection starts from the trailing twelve months"
parent: epic-method-rules
covers: [E01-REQ-30, E01-REQ-31, E01-REQ-32, E01-REQ-33, E01-REQ-34, E01-REQ-35]
invariants: [INV-1, INV-2, INV-4, INV-5]
sources: ["owner decision 2026-12-23, Q-B (« essayons de suivre la méthode du NAIC »)"]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, docs/method/ssg-method-spec-v1.md]
after: [6]
refined: true
hitl: true
risk: medium
---

# The sales projection starts from the trailing twelve months

## Description

Since story 6 (`ssg-1.7.0`) the EPS projection starts by default from the trailing twelve months
(TTM), but the sales projection does not: for that option it starts from the latest fiscal year's
sales and says « no trailing twelve months of sales » (E01-REQ-28), because steadyinvest stored no
trailing twelve months of sales.

The current NAIC tools apply the starting point to sales and EPS alike: Quarter (TTM), "default &
most current"; Annual; Trend (BetterInvesting help page "Why are there three Projection Starting
Points"). The interim periods are served with their sales (`interim_periods`: start, end,
months, sales, currency, the check of their length, the fiscal year that covers them, AD-4): the
trailing EPS is computed from the same periods. The owner decided on 2026-12-23 (Q-B): « essayons
de suivre la méthode du NAIC ». The sales projection starts from the same basis as the EPS
projection: the trailing twelve months of sales of the same periods as the trailing EPS, written
with it at the fetch, the latest fiscal year only when they do not serve, said in words with the
reason, the trend line when chosen.

No new request to the provider: the trailing sales come with the fetches and runs that already ask
for the statements.

## Requirements

- **E01-REQ-30 — Sales from the trailing twelve months:** WHILE the starting point is the trailing twelve months (the default, E01-REQ-23), the engine shall start the sales projection from the sales of the trailing twelve months: the sum of the sales of the latest interim periods that cover exactly twelve months. The sales five years ahead at a judged growth shall be those sales × (1 + growth)^5; without a judged growth, those sales grown at the growth of the sales line, marked proposed (E01-REQ-25).
- **E01-REQ-31 — Same basis as the earnings (lead decision 2026-12-23, second review of #378):** The trailing twelve months of sales shall be computed at the fetch, with the trailing EPS, from the same served periods and by its rules (AD-4: from the latest period back, no period to check, exactly twelve months), and stored as a `trailing_sales` fact of the same period, written in the same step as the trailing EPS fact; WHEN the trailing EPS cannot be written (a share count to check, for example), no trailing sales are written either. At the reading, the sales start shall use the trailing sales only when they end with the trailing EPS in use, so that the two starts never use twelve months that silently differ. Sales are not per share: a split changes nothing.
- **E01-REQ-32 — No usable twelve months of sales:** IF no trailing EPS is in use, no trailing sales end with it, their sum is zero or below, their currency differs from the statements', or their period ends before the end of the latest fiscal year (the comparison of E01-REQ-24), THEN the sales projection shall start from the latest fiscal year's sales and say why (« no trailing twelve months », « no trailing twelve months of sales ending with those of the earnings », « trailing twelve months of sales not collected yet » (a trailing EPS with no trailing sales at all), « trailing twelve months not positive », « trailing twelve months in USD, statements in CHF », « trailing twelve months older than the latest fiscal year »).
- **E01-REQ-33 — Start shown, agents answered:** The study page, the PDF and the agents' answers shall show the sales start with its value, its basis and its period (« Douze derniers mois au 30.09.2026 : 1 740 » / "Trailing twelve months to 30.09.2026: 1,740", in millions as the sales are shown); the agents' answer shall give the real figure or the precise reason code, and the code `no_ttm_sales` shall disappear.
- **E01-REQ-34 — Validations made before:** The sales start is no figure of the verdict (no zone, forecast price, criterion or return uses it): a validation made under `ssg-1.7.0` or before keeps its frozen figures and its reading at today's price unchanged; only the sales line of its draft moves to the new start. A pure function shall compute a study's verdict under the current method from its stored figures, its judgments and the market facts, so that the following story can migrate every validation (owner decision Q-C, 2026-12-23).
- **E01-REQ-35 — Rules text:** The rules text for agents, the method specification, the help bubbles, the glossary and the user manual shall state that the sales projection starts from the same basis as the EPS projection, with the reasons of E01-REQ-32, and shall no longer say that steadyinvest stores no trailing twelve months of sales. E01-REQ-28's last clause is replaced by E01-REQ-30 to 32.
- **Local — Method version:** Each result shall state the method version `ssg-1.8.0`.

## Invariants & Boundaries

- Binding invariants: `INV-1` (the starting point stays a member's judgment, one for both projections), `INV-2` (the trailing twelve months of sales are the latest accepted interim figures, as the trailing EPS is), `INV-4` (a validation's frozen figures never change), `INV-5` (exact decimals; integer powers).
- Must not change: the EPS start and every figure of the verdict; the "latest fiscal year" and "trend line" options for sales (E01-REQ-24a's skipped years included); the horizon (five years from the TTM or the latest fiscal year).
- Not here: migrating the validations made before `ssg-1.8.0` (owner decision Q-C, a following story); any new request to the provider; the quarter-over-quarter sales change of section 1.
- The age check of the trailing EPS at the fetch (more than twelve months old) applies to both, since they are written together; there is no age check at the reading (lead decision 2026-12-23).

## Worked examples

**g02-like series** (sales line 1 000 × 1.1^n from 2020: 1 610.51 in 2025, on its line; quarterly
sales 420, 430, 440, 450 for the quarters ending 31.12.2025, 31.03.2026, 30.06.2026, 30.09.2026;
judged sales growth 10 %):

| Figure | Before (`ssg-1.7.0`) | After (`ssg-1.8.0`) |
| --- | --- | --- |
| Sales start | Fiscal year 2025: 1 610.51 « no trailing twelve months of sales » | Trailing twelve months to 30.09.2026: 420 + 430 + 440 + 450 = **1 740** |
| Sales in 2030 at 10 % | 1 610.51 × 1.1^5 = 2 593.7424601 | 1 740 × 1.1^5 = **2 802.2874** |
| Proposed, line growth 10 % | 2 593.7424601 | 2 802.2874 |
| EPS start, zones, verdict | unchanged | unchanged |

**Half-years (LVMH, in millions of euros, the figures of `interim.rs`):** H2 2025 40 997 + H1 2026
38 644 = **79 641**, trailing twelve months to 30.06.2026 (fiscal year 2025: 80 807).

**Fallbacks:** a share count to check on the latest quarter (ABB's case) → no new trailing EPS nor
trailing sales: both starts stay on the twelve months before; trailing sales of other months than the
trailing EPS in use (written before `ssg-1.8.0`, for example) → fiscal year, « no trailing twelve
months of sales ending with those of the earnings »; a trailing EPS with no trailing sales at all →
fiscal year, « trailing twelve months of sales not collected yet »; no trailing EPS → « no trailing
twelve months »;
measured in USD for a study whose statements are in CHF → « trailing twelve months in USD, statements
in CHF »; ending 30.09.2025 with a fiscal year 2025 closing in December → « older than the latest
fiscal year ».

**Reference cases g01 to g11:** they assert no sales start; their figures do not change. Their
method version becomes `ssg-1.8.0`.

## Already-validated studies

No validation is migrated here (Q-C is the following story). A validation made under `ssg-1.7.0`
reads at today's price from its recorded EPS start, as today; one made before `ssg-1.7.0` from the
trend line, as today. The sales start being no figure of the verdict, their forecast range, zone,
criteria and returns do not move; the method-version band tells the member that the study was
validated under an earlier method. `figures` (services, `studies.rs`) is the pure function the
migration will use: the stored study, its judgments and the market facts in, the verdict under the
current method out, with no recorded start.

## Texts to change

- `crates/services/src/method_rules.md`: Section 1, the start paragraph (sales from the same basis), the fallback paragraph (the sales reasons; "steadyinvest stores no trailing twelve months of sales" removed); `Method version: ssg-1.8.0`.
- `docs/method/ssg-method-spec-v1.md`: §1 and the `ssg-1.8.0` row.
- `docs/manual/user-manual.tex` and `docs/manual/glossary.tex`, the app's glossary: the starting point and « Trailing twelve months (TTM) » (sales too).
- Help bubbles EN and FR: `help-j-projection-start` ("and always for sales" removed), the new reasons.
- `crates/report` (PDF section 1), `crates/services/src/agent_reads.rs` (reason codes).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E01-REQ-30 | g02-like series, TTM sales 1 740, growth 10 % | Sales start 1 740 (TTM to 30.09.2026), 2 802.2874 in 2030; proposed at line growth the same | Automated test (core) |
| E01-REQ-30 | Same, "latest fiscal year" then "trend line" chosen | 1 610.51 both times, 2 593.7424601 | Automated test (core) |
| E01-REQ-31 | Served quarters 420, 430, 440, 450 (to 30.09.2026) | 1 740 with the EPS 1.74, 2025-10-01 to 2026-09-30 | Unit test (ingestion) |
| E01-REQ-31 | LVMH half-years | 79 641 to 30.06.2026 | Unit test (ingestion) |
| E01-REQ-31 | A run brings the quarters, then a fourth one with a share count far off | 1 580 to 30.09.2026, then both starts stay on 30.09.2026 | Service test (DB) |
| E01-REQ-32 | Sales of other months than the EPS; no EPS; USD/CHF; older; −5 | Fiscal year start with the matching reason | Negative tests (report, core) |
| E01-REQ-33 | Study page (form), `read_study`, PDF | Sales start with value, basis, period; codes `ttm_period_to_check`, `ttm_not_twelve_months`; no `no_ttm_sales` | Service tests; agent API test; PDF test |
| E01-REQ-34 | A study validated (recorded as ssg-1.7.0), a new TTM of sales | Frozen figures and reading at today's price unchanged | Service test (DB) |
| E01-REQ-35 | `method_rules.md` | Names ssg-1.8.0; no "stores no trailing twelve months of sales" | Automated test (method_rules.rs) |

Verify: The owner opens a real study with quarterly results and reads « Départ de la projection des
ventes : Douze derniers mois au … », the same date as the earnings start.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/epic-method-rules.md, section Requirements
- story 6 — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/tickets/story-the-earnings-projection-starts-from-the-trailing-twelve-months.md (E01-REQ-22 to 29, PR #365)
- help page — BetterInvesting, "Why are there three Projection Starting Points (Annual, Quarter (TTM), Trend)": the starting points apply to sales and EPS
- handbook — {project-root}/docs/NAIC/SSGHandbook.pdf, p. 33 (the sales growth first, the most recent quarter compared with a year ago), p. 49 (the TTM start of the EPS)
- code — {project-root}/crates/ingestion/src/interim.rs (`trailing_eps`, the rules followed), {project-root}/crates/report/src/form.rs (`ttm_for_start`), {project-root}/crates/services/src/studies.rs (`engine_study`, `year_end_month`, `figures`), {project-root}/crates/core/src/ssg/growth.rs (`sales_start`)

## Notes

- Decision: 2026-12-23, owner decision Q-B (« essayons de suivre la méthode du NAIC »): the sales projection starts from the trailing twelve months like the EPS projection, as the NAIC tools do; this replaces the default of E01-REQ-28 (latest fiscal year in place of the trailing twelve months of sales).
- Decision: 2026-12-23, lead (second review of #378), to follow NAIC with one start from the same quarterly data: the trailing sales are computed at the fetch with the trailing EPS and stored beside it; a first version summed the stored periods at the reading, which could end on another day than the trailing EPS (a share count to check keeps the EPS on its former months) and could be blocked by a former shape of a re-measured period. The sales start uses the trailing sales only when they end with the trailing EPS in use; each start states its reason when it falls back, and the dates never silently differ (owner).
- Note: studies fetched before `ssg-1.8.0` hold no trailing sales until the next fetch or run writes them: their sales start reads « trailing twelve months of sales not collected yet » meanwhile (`ttm_sales_not_collected`, lead decision of 2026-12-23: told apart from `ttm_sales_not_same_end`).
- Risk (medium): the method version and the inputs digest change (one more observation); the study page, the PDF and the agents' answers change their sales start; no verdict figure changes.
