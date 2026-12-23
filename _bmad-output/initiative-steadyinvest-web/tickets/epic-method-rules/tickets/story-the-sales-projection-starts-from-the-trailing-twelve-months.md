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
Points"). The interim periods are already stored with their sales (`interim_periods`: start, end,
months, sales, currency, the check of their length, the fiscal year that covers them, AD-4): the
trailing EPS is computed from the same periods. The owner decided on 2026-12-23 (Q-B): « essayons
de suivre la méthode du NAIC ». The sales projection starts from the same basis as the EPS
projection: the trailing twelve months of sales, from the stored interim periods, the latest fiscal
year only when they do not allow it, said in words with the reason, the trend line when chosen.

No request to the provider: the figures are already stored.

## Requirements

- **E01-REQ-30 — Sales from the trailing twelve months:** WHILE the starting point is the trailing twelve months (the default, E01-REQ-23), the engine shall start the sales projection from the sales of the trailing twelve months: the sum of the sales of the latest interim periods that cover exactly twelve months. The sales five years ahead at a judged growth shall be those sales × (1 + growth)^5; without a judged growth, those sales grown at the growth of the sales line, marked proposed (E01-REQ-25).
- **E01-REQ-31 — Same basis as the earnings:** The trailing twelve months of sales shall be read from the interim periods stored for the security, the latest known at the reading (those known then for an earlier revision of the study, as its price and trailing EPS are), by the rules of the trailing EPS (AD-4): from the latest period back, no period to check, exactly twelve months; never by a request to the provider. Sales are not per share: a split changes nothing.
- **E01-REQ-32 — No usable twelve months of sales:** IF no interim period is stored, a period of the last twelve months is to check, the latest periods do not cover exactly twelve months, their sum is zero or below, the statements' currency the periods were measured in differs from the study's, or their period ends before the end of the latest fiscal year (the comparison of E01-REQ-24), THEN the sales projection shall start from the latest fiscal year's sales and say why (« no trailing twelve months », « a period of the trailing twelve months is to check », « the latest interim periods do not cover twelve months », « trailing twelve months not positive », « trailing twelve months in USD, statements in CHF », « trailing twelve months older than the latest fiscal year »).
- **E01-REQ-33 — Start shown, agents answered:** The study page, the PDF and the agents' answers shall show the sales start with its value, its basis and its period (« Douze derniers mois au 30.09.2026 : 1 740 » / "Trailing twelve months to 30.09.2026: 1,740", in millions as the sales are shown); the agents' answer shall give the real figure or the precise reason code, and the code `no_ttm_sales` shall disappear.
- **E01-REQ-34 — Validations made before:** The sales start is no figure of the verdict (no zone, forecast price, criterion or return uses it): a validation made under `ssg-1.7.0` or before keeps its frozen figures and its reading at today's price unchanged; only the sales line of its draft moves to the new start. A pure function shall compute a study's verdict under the current method from its stored figures, its judgments and the market facts, so that the following story can migrate every validation (owner decision Q-C, 2026-12-23).
- **E01-REQ-35 — Rules text:** The rules text for agents, the method specification, the help bubbles, the glossary and the user manual shall state that the sales projection starts from the same basis as the EPS projection, with the reasons of E01-REQ-32, and shall no longer say that steadyinvest stores no trailing twelve months of sales. E01-REQ-28's last clause is replaced by E01-REQ-30 to 32.
- **Local — Method version:** Each result shall state the method version `ssg-1.8.0`.

## Invariants & Boundaries

- Binding invariants: `INV-1` (the starting point stays a member's judgment, one for both projections), `INV-2` (the trailing twelve months of sales are the latest accepted interim figures, as the trailing EPS is), `INV-4` (a validation's frozen figures never change), `INV-5` (exact decimals; integer powers).
- Must not change: the EPS start and every figure of the verdict; the "latest fiscal year" and "trend line" options for sales (E01-REQ-24a's skipped years included); the horizon (five years from the TTM or the latest fiscal year).
- Not here: migrating the validations made before `ssg-1.8.0` (owner decision Q-C, a following story); any new request to the provider; the quarter-over-quarter sales change of section 1.
- The age check of the trailing EPS at the fetch (more than twelve months old) has no counterpart at the reading: the comparison with the latest fiscal year applies, as for the EPS start (E01-REQ-24).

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

**Fallbacks:** the last quarter `looks_cumulative` → fiscal year, « a period of the trailing twelve
months is to check »; three quarters only (nine months) → « the latest interim periods do not cover
twelve months »; four quarters 3 + 3 + 3 + 6 months (fifteen) → the same; no interim stored → « no
trailing twelve months »; latest period ending 30.09.2025 with a fiscal year 2025 closing in
December → « older than the latest fiscal year »; measured in USD for a study whose statements are
in CHF → « trailing twelve months in USD, statements in CHF »; a sum of −5 → « not positive ».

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
| E01-REQ-31 | Stored quarters 420, 430, 440, 450 (to 30.09.2026) | 1 740, 2025-10-01 to 2026-09-30 | Unit test (services) |
| E01-REQ-31 | LVMH half-years | 79 641 to 30.06.2026 | Unit test (services) |
| E01-REQ-31 | Interims stored after the study's latest revision | The reading uses them (the latest known) | Service test (DB) |
| E01-REQ-32 | Cumulative last quarter; nine months; fifteen months; none; older; USD/CHF; −5 | Fiscal year start with the matching reason | Negative tests (services, report, core) |
| E01-REQ-33 | Study page (form), `read_study`, PDF | Sales start with value, basis, period; codes `ttm_period_to_check`, `ttm_not_twelve_months`; no `no_ttm_sales` | Service tests; agent API test; PDF test |
| E01-REQ-34 | A study validated, a new TTM of sales | Frozen figures and reading at today's price unchanged | Service test (DB) |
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
- Decision: 2026-12-23, builder: the trailing twelve months of sales are computed at the reading from the stored interim periods, not stored as a new fact at the fetch, so that studies whose periods are already stored get them without a new request; the periods read are the latest known (not those of the study's revision, which the check of E03-REQ-129 keeps), so that the sales start ends on the same day as the trailing EPS.
- Decision: 2026-12-23, builder: the currency of the trailing twelve months of sales is the statements' currency of the security's latest profile (the periods are measured against it, AD-4), compared with the study's statement currency like the trailing EPS.
- Decision: 2026-12-23, builder (independent review): the store keeps every shape a period was measured with (a third quarter measured over six months while the second was missing stays beside its later three-month shape); a stored period that overlaps one seen later is a former shape and is left out, so that it neither blocks the trailing twelve months nor moves their end. Two shapes seen together make the window « to check ».
- Decision: 2026-12-23, builder: when the provider's statement currency is unknown, the trailing twelve months of sales are not called another currency (a doubt never discards them, as for the month of E01-REQ-24); the reasons are checked in this order: periods (to check, twelve months), then currency, then older than the latest fiscal year, then not positive.
- Risk (medium): the method version and the inputs digest change (one more observation); the study page, the PDF and the agents' answers change their sales start; no verdict figure changes.
