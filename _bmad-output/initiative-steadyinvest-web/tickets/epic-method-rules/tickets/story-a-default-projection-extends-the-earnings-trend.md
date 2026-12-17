---
id: 4
type: story
title: "A default projection extends the earnings trend"
parent: epic-method-rules
covers: [E01-REQ-10, E01-REQ-11, E01-REQ-12, E01-REQ-13, E01-REQ-14, E01-REQ-15, E01-REQ-16]
invariants: [INV-2, INV-5]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md]
after: [2, 3]
refined: true
hitl: true
risk: medium
---

# A default projection extends the earnings trend

## Description

The engine proposes a projection that extends the line of past earnings on the logarithmic chart. It shows how far the latest earnings are from that line, and a member's value always replaces it.

## Requirements

- **E01-REQ-10 — Default projection:** The engine shall propose a projection from a least-squares line on the logarithms of at most the last ten years.
- **E01-REQ-11 — Excluded year:** WHEN a member excludes a year, the engine shall calculate the line again without that year.
- **E01-REQ-12 — No line:** IF a kept year has no positive earnings, or fewer than two years remain, THEN the engine shall give a reason instead of a projection.
- **E01-REQ-13 — Proposed, not judged:** The engine shall mark a default as proposed and refuse to validate a result that uses it.
- **E01-REQ-14 — Distance to the line:** The engine shall report the gap between the line and the latest actual EPS.
- **E01-REQ-15 — Growth warning:** IF the proposed growth exceeds 20 % a year, THEN the engine shall report a warning without blocking.
- **E01-REQ-16 — Irregularity warning:** IF the typical spread around the line exceeds 25 %, THEN the engine shall report a warning without blocking.
- **Local — Start on the line:** The engine shall start every growth projection from the line's value for the latest kept year.

## Invariants & Boundaries

- Binding invariants: `INV-2` (Accepted facts), `INV-5` (Exact amounts)
- Must not change: a future EPS that a member enters directly.
- Storing who accepts or excludes belongs to the shared studies epic.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E01-REQ-10 | EPS growing exactly 10 % a year | Growth of 10 % and a spread of 0 % | Automated test |
| E01-REQ-10, period | Fifteen years of earnings | Only the last ten count | Automated test |
| Local, start on the line | Latest EPS far below its trend | The projection starts from the line, not from that EPS | Automated test |
| E01-REQ-11 | One year excluded | New line without that year; the other years keep their dates | Automated test |
| E01-REQ-12, loss | A kept year with EPS of zero or less | No projection; the reason names the year | Negative test |
| E01-REQ-12, years | One year left | No projection; the reason states too few years | Negative test |
| E01-REQ-13 | Study still holding a proposed value | Marked as proposed; validation is refused | Negative test |
| E01-REQ-14 | Nestlé, ten years | Latest EPS about 22 % below the line | Automated test |
| E01-REQ-15 | TSMC, ASML, Microsoft; then exactly 20 % | A growth warning for the three; none at exactly 20 % | Automated test |
| E01-REQ-16 | LVMH, ABB, SAP, Novartis, Samsung; Nestlé at 24.9 % | An irregularity warning for the five; none for Nestlé | Automated test |

Verify: The owner reads the twelve real examples: growth, spread, gap, projection and warnings.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/epic-method-rules.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-6, AD-10)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md, section Method
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/eodhd-test.md

## Notes

- Decision: 2026-12-17, the irregularity warning appears above a spread of 25 % (owner).
- Definition: the spread is `exp(σ) − 1`, where σ is the population standard deviation of the logarithmic distances to the line.
- Decision: 2026-12-17, approved by the owner: A loss year gives no line until a member excludes it. The engine never excludes a year alone.
- Decision: 2026-12-17, approved by the owner: Sales use the same calculation as earnings. The displayed historical growth is the growth of the line.
- Decision: 2026-12-17, approved by the owner: The default fills the high estimate only. The low estimate stays a member's judgment.
- Step for a person: the owner reads the twelve examples.
- Choice made during the work: an excluded year is left out of both lines, sales and earnings, and is not replaced by an older year. The projection always ends five years after the latest year, even if that year is excluded.
- Choice made during the work: the default fills the high estimate, and not the average earnings of the five-year return, which waits for a judged growth.
- For the web epics: the engine accepts the excluded years, but the stored study does not hold them yet. A judged growth alone does not fill the high estimate's check, so accepting a proposal must store the EPS too.
- Open question for the shared studies epic: with only a judged growth, the engine calculates the estimate but the verdict is "withheld", lower than the "provisional" of an unjudged proposal. Should a judged growth be enough to validate the high estimate?
- Known limit: a year that lacks a price is unusable and stays outside the line, even when it holds a loss. The engine does not report it.
- Known limit: the Stock Check List, a separate form, keeps its growth between the first and last years.
