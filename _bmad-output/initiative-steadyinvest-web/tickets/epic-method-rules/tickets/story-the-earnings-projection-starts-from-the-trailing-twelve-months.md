---
id: 6
type: story
title: "The earnings projection starts from the trailing twelve months"
parent: epic-method-rules
covers: [E01-REQ-22, E01-REQ-23, E01-REQ-24, E01-REQ-25, E01-REQ-26, E01-REQ-27, E01-REQ-28, E01-REQ-29]
invariants: [INV-1, INV-2, INV-4, INV-5]
sources: ["owner decision 2026-12-22 (« oui : l'idée est d'essayer de respecter la méthode au mieux »)"]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, docs/method/ssg-method-spec-v1.md]
after: [5]
refined: true
hitl: true
risk: high
---

# The earnings projection starts from the trailing twelve months

## Description

Today every projection starts from the value of the trend line in its latest kept year
(owner decision 2026-12-16: "they start neither from the last fiscal year alone nor from the last
twelve months"; `growth.rs`, `projected_eps`). The rules text marks it "steadyinvest's choice,
differing from the Handbook".

The Handbook starts the projection of the EPS from the earnings of the trailing twelve months
(TTM): "the starting point is $5.82. That number is in the Price-Earnings History section in the
Current/TTM line. Five years from now, $5.82 compounded by 10% annually equals $9.37"
(p. 49). The current NAIC tools offer three starting points, for sales and EPS: Quarter (TTM),
"default & most current"; Annual, when a recent quarter looks temporarily odd; Trend, when the
latest figures are distorted or the company is cyclical (BetterInvesting help page "Why are there
three Projection Starting Points"). The Calculation Reference: "5 Yr EPS Forecast Value = EPS ×
(1 + Forecast EPS Growth Rate)^5", from the projection starting point.

The owner decided on 2026-12-22 to follow the method. This reverses the 2026-12-16 line quoted
above. The start becomes a judgment with three options; the trailing twelve months are the
default.

## Requirements

- **E01-REQ-22 — Start from the trailing twelve months:** By default, the engine shall start the EPS projection from the EPS of the trailing twelve months, the market fact it already uses for the current P/E (E01-REQ-02, 03): the estimated high EPS derived from a judged growth shall be that EPS × (1 + growth)^5.
- **E01-REQ-23 — Starting point judged:** A member may choose the starting point of the projections: trailing twelve months (default), latest fiscal year, or trend line (its value in its latest kept year, as today); the choice shall be a judgment of the study, recorded with its author and date like the others, and never proposed by an agent (method_rules: an agent never proposes the forecast-low option or the years left out; the starting point joins that list).
- **E01-REQ-24 — No usable twelve months:** IF the trailing twelve months EPS is absent, zero or below, in another currency than the statements, or of a period that ends before the end of the latest fiscal year, THEN the engine shall start from the latest fiscal year's EPS and say why (« no trailing twelve months », « trailing twelve months not positive », « trailing twelve months in USD, statements in CHF », « trailing twelve months older than the latest fiscal year »); IF that EPS is zero or below too, THEN no estimate is derived and the reason is given.
- **E01-REQ-23a — Start re-confirmed on new data (lead decision 2026-12-22, second review of #365):** WHILE the high EPS is derived and a member chose a starting point other than the trailing twelve months, the starting point shall be one of the judgments to confirm again in the review of new data (E04-REQ-76); the default start follows the new figures by itself, and a typed high EPS uses no start (a validation then records none).
- **E01-REQ-24a — Latest fiscal year skips the years left out (lead decision 2026-12-22, second review of #365):** The latest fiscal year as a start shall be the latest usable year the member did not leave out of the lines, grown over the years up to the horizon (more than five when later years are left out), and the start shall name the years it skips (« Fiscal year 2024: 1.33 (2025 left out of the lines) »).
- **E01-REQ-25 — Proposed projection:** WHILE no member judges the EPS growth, the engine shall propose the start × (1 + growth of the trend line)^5, marked proposed as today (E01-REQ-13).
- **E01-REQ-26 — Start shown:** The study page, the PDF and the agents' answers shall show the start of each projection with its value, its basis and its period (« Douze derniers mois au 30.09.2026 : 5.82 » / "Trailing twelve months to 30.09.2026: 5.82"); the projection line of the growth chart shall run from that point, and the grey hints of the Judgments panel ("the value five years ahead at the growth shown") shall use it.
- **E01-REQ-27 — Validation keeps its start:** A validation shall record the start's value, basis and period, as a figure of the validation and not as the market fact (the current P/E keeps the latest trailing twelve months, INV-2); the recorded start shall be read on the shares of now when a split was confirmed since, as the validation's other per-share figures are (E03-REQ-170, E04-REQ-97); the reading of the latest validation at today's price (E03-REQ-170, 175, 183, 186) shall use the recorded start, so that a new trailing twelve months never moves a validated forecast range. On the draft, a new trailing twelve months shall change the live result, shall not change the study's state (as a new price or new trailing earnings do today, user manual, Validation), and the comparison with the validation shall show the two starts.
- **E01-REQ-28 — Sales projection:** The sales projection shall follow the same starting point; for the trailing twelve months, which steadyinvest does not store for sales, it shall start from the latest fiscal year's sales and say so.
- **E01-REQ-29 — Rules text:** The rules text for agents, the method specification, the help bubbles, the glossary and the user manual shall state the starting point and its three options with their sources, and the rules text shall no longer mark it "steadyinvest's choice, differing from the Handbook"; the owner decisions file shall record the reversal of the 2026-12-16 line.
- **Local — Method version:** Each result shall state the method version `ssg-1.7.0`.

## Invariants & Boundaries

- Binding invariants: `INV-1` (the starting point is a member's judgment; no job or agent sets it), `INV-2` (the trailing twelve months are the latest accepted market fact, as for the current P/E), `INV-4` (a validation keeps the start it was made with), `INV-5` (exact decimals; `project` keeps integer powers).
- Must not change: a typed estimated high EPS still wins over every derived value (E01-REQ-13 order); the estimated low EPS stays a judgment only (the Handbook's "most recently completed year, or the past four quarters", p. 50, goes into its help, not into a calculation); the trend line, its growth, its warnings and the gap to the line (E01-REQ-10 to 16).
- Not here: storing a trailing twelve months of sales; the PERT report.
- The horizon stays five years: the exponent is 5 from the start, whatever the start's period, for the trailing twelve months and the latest fiscal year. For the trend line it stays as today: the line's value in its latest kept year grown over the years up to five years after the latest complete year (`skipped + 5` when the latest years are left out), which is also how validations made before this story are read (Q-C). The rules text's horizon ("five years after the latest complete year") is reworded accordingly.

## Worked examples

**Handbook example (O'Hara Cruises, p. 49):** start 5.82 (TTM), judged growth 10 %, judged
average high P/E 27.9: estimated high EPS 5.82 × 1.1^5 = **9.37** (9.3732), forecast high
27.9 × 9.3732 = **261.51**; the Handbook prints 261.30 and says its software rounds in the
background (r1-naic found 261.5 by hand). The test accepts 261.51.

**Reference case g02** (EPS line value in 2025 = 1.61051; TTM = 0.42 + 0.43 + 0.44 + 0.45 =
1.74; judged growth 10 %, judged high P/E 18, low option (a) 9 × 1.55 = 13.95, price 18; yields of
story 5):

| Figure | Before (start on the line) | After (start on the TTM) |
| --- | --- | --- |
| Estimated high EPS | 1.61051 × 1.1^5 = 2.5937 | 1.74 × 1.1^5 = 2.8023 |
| Forecast high | 46.69 | 50.44 |
| Buy zone up to / sell zone from | 22.13 / 38.50 | 23.07 / 41.32 |
| Upside/downside at 18 | 7.08 | 8.01 |
| Appreciation (5 years / a year) | 159.37 % / 21.00 % | 180.23 % / 22.89 % |
| Total return (yield 1.67 %) | 22.67 % | 24.55 % |
| Zone, candidate | buy, yes | buy, yes |

**The other reference cases:** g01 and g03 to g08, g10, g11 have a typed estimated high EPS
(2.48832; g07 1.575), which wins: no forecast price, zone or criterion changes. Only the grey hint
of the Judgments panel changes: on g01, "five years ahead at 10 %" reads 1.60 × 1.1^5 = **2.58**
instead of 1.4641 × 1.1^5 = 2.36 (r1-naic's example). g09 has neither a judged growth nor a line
(a loss year): no estimate before or after (its TTM, −0.40, is not positive, so the start would
fall back on the latest fiscal year, 1.4641, with the reason).

**Fallback:** TTM absent and latest fiscal year EPS 2.00, growth 8 %: start 2.00 « no trailing
twelve months », estimated high EPS 2.00 × 1.08^5 = 2.94.

## Already-validated studies

No judgment is migrated (the app is not in production). A study saved before this story has no
starting point judged: it reads the default, the trailing twelve months, and its draft result
changes where its high EPS was derived from a judged growth. A validation made under ssg-1.6.0 or
earlier holds no recorded start: its frozen figures stay as they are (INV-4), and its reading at
today's price (E03-REQ-170) uses the start "trend line", the rule it was validated under, and says
so (« départ : ligne de tendance, règle de la validation »). The method-version band tells the
member; re-validating records the new start.

## Texts to change

- `crates/services/src/method_rules.md`: Section 1, "Start of the projection" rewritten (three options, TTM default, the fallback), "estimated high EPS" order updated, the "steadyinvest's choice" mark removed; "Judgments" lists the starting point; "What an agent must never do" adds it to the judgments an agent never proposes; `Method version: ssg-1.7.0`. With story 5 done, no "steadyinvest's choice, differing from the Handbook" is left: the paragraph "Where steadyinvest calculates differently…" keeps its first sentence for later cases and drops "Those differences wait for the owner's decision".
- `docs/method/ssg-method-spec-v1.md`: §1 and the `ssg-1.7.0` row.
- `_bmad-output/initiative-steadyinvest-web/owner-decisions.md`: done by this planning change (section 2026-12-22).
- `docs/manual/user-manual.tex`: the Judgments panel (the new judgment and its hint), section 1 ("Each projected growth runs dashed from the latest point of its line" becomes "from its starting point"), the comparison with the validation.
- `docs/manual/glossary.tex` and the app's glossary: « Trailing twelve months (TTM) » (now also the default start), a new term « Starting point of the projection ».
- Help bubbles EN and FR: the new judgment (the three options and when the NAIC suggests each), the estimated high EPS, the estimated low EPS (Handbook p. 50).
- `crates/report` (PDF section 1), `crates/services/src/agent_reads.rs` (`projection.from_value` gains its basis and period).
- The epic's "Done when" line on the trend-line start (amended by this planning change).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E01-REQ-22 | O'Hara: TTM 5.82, growth 10 %, high P/E 27.9 | High EPS 9.3732, forecast high 261.51 | Automated test |
| E01-REQ-22 | g02 | The "after" column above | Golden |
| E01-REQ-23 | Member chooses "latest fiscal year", then "trend line" on g02 | 1.61051 × 1.1^5 = 2.5937 both times (g02's line passes through its last year); chosen value in history with author | Service test (DB); golden variant |
| E01-REQ-23, agent | `propose_judgment` for the starting point | Refused like the forecast-low option | Service test |
| E01-REQ-24 | TTM absent; TTM −0.40; TTM in USD with CHF statements | Latest fiscal year start with the matching reason | Negative tests |
| E01-REQ-23a | Member chose "latest fiscal year", the 2026 results applied | The review asks to confirm the starting point again | Service test (DB) |
| E01-REQ-24a | Latest fiscal year chosen, 2025 left out of the lines | Start 2024's 1.331, grown six years: 2.357947691; « 2025 left out of the lines » | Automated test |
| E01-REQ-24 | TTM absent and latest fiscal year EPS −1 | No derived estimate; reason | Negative test |
| E01-REQ-25 | No judged growth, line growth 10 %, TTM 1.74 | Proposed 2.8023, marked proposed; validation refused | Automated test |
| E01-REQ-26 | Study page, PDF, `read_study` | Start value, basis, period; the chart's line runs from it | Browser test; PDF test; service test |
| E01-REQ-27 | Validate, then a new TTM arrives | List and range bar unchanged; draft result changes; state stays validated; comparison shows both starts | Service test (DB); browser test |
| E01-REQ-27, split | Validate (start TTM 1.74), then a 2:1 split confirmed | Recorded start read as 0.87; forecast range on the new shares, half of before; no other change | Service test (DB) |
| E01-REQ-27, old validation | Validation without a recorded start | Read at today's price from the trend line, said so | Service test (DB) |
| E01-REQ-28 | Sales with TTM chosen | Latest fiscal year sales, « no trailing twelve months of sales » | Automated test |
| E01-REQ-29 | `method_rules.md` | No "steadyinvest's choice" left; names ssg-1.7.0 | Automated test (method_rules.rs) |

Verify: The owner opens a real study whose latest quarters differ from its last fiscal year,
reads the start « Douze derniers mois au … », switches it to "latest fiscal year" and back, and
checks the O'Hara line (9.37, 261.5) and the g02 table.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/epic-method-rules.md, section Requirements
- handbook — {project-root}/docs/NAIC/SSGHandbook.pdf, p. 44 (TTM EPS, current P/E), p. 49 (start 5.82, 9.37, 261.30), p. 50 (low EPS: latest year or past four quarters)
- tutorial — {project-root}/docs/NAIC/Stock Selection Guide Tutorial.pdf, p. 10 (extend the historical trend lines) and p. 17 (estimated high EPS read on the trend line): the source of today's rule
- help page — BetterInvesting, "Why are there three Projection Starting Points (Annual, Quarter (TTM), Trend)" (help-center/browse-topics/education-publications); external source, not archived in docs/NAIC (read online by the planner on 2026-12-22 and cited by r1-naic)
- calculation reference — BetterInvesting, SSG Calculation Reference, rows "5 Yr EPS Forecast Value", "Est EPS Next 12 Months"
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-naic.md, Differences to decide ("On g01: 2.36 against 2.58"); r2-naic.md, section 2 (starting EPS and its basis)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, sections Method (2026-12-16) and 2026-12-22
- code — {project-root}/crates/core/src/ssg/growth.rs (`projected_eps`, `compute`), {project-root}/crates/core/src/ssg/types.rs (`MarketObservations::ttm_eps`, `JudgmentInputs`), {project-root}/crates/services/src/validation.rs (`freeze`), {project-root}/crates/services/src/studies.rs (`validated_at_price`)

## Notes

- Decision: 2026-12-22, owner decision 2026-12-22: the EPS projection starts from the trailing twelve months, as the Handbook (p. 49) and the current NAIC tools do. It reverses the owner decision of 2026-12-16 ("They start neither from the last fiscal year alone nor from the last twelve months") and the story-4 rule "Start on the line".
- Decision: 2026-12-22, planner: the start is a judgment with the three NAIC options, because the NAIC tools let the member choose and suggest Annual or Trend for distorted quarters; the default needs no action, so a study keeps working without the judgment.
- Decision: 2026-12-22, planner: a validated range never moves with a new quarter (E01-REQ-27). The studies list and the range bar recompute the validation with the present engine at today's price (E03-REQ-170, 186); without a recorded start they would take each new trailing twelve months and move the range without a member's act, against the owner's rule that judgments never change by themselves. The draft follows the market like the current P/E.
- Decision: 2026-12-22, planner: falling back on the latest fiscal year when the TTM is unusable is one of the three NAIC options, said in words, never a silent fill (method_rules: "never fill in a missing figure").
- Decision: 2026-12-22, lead (second review of #365): a chosen start other than the default joins the judgments to re-confirm on new data (E01-REQ-23a); the latest fiscal year skips the years left out of the lines and says so (E01-REQ-24a); a typed high EPS records no start.
- Owner question Q-B (sales start, default E01-REQ-28) and Q-C (old validations read from the trend line, default above) in the epic's Notes.
- Risk (high): the starting point enters the contract (judgment, frozen verdict, answers); the frozen verdict of a validation gains fields, additive serde fields only (owner, 2026-09-27: no migration).
- Step for a person: the owner reads the g02 and O'Hara examples and tries the switch on a real study.
