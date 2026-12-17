---
id: 2
type: story
title: "Market facts stay outside the judgments"
parent: epic-method-rules
covers: [E01-REQ-02, E01-REQ-03, E01-REQ-04, E01-REQ-05]
invariants: [INV-2, INV-5]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md]
after: [1]
refined: true
hitl: false
risk: high
---

# Market facts stay outside the judgments

## Description

The latest price, the trailing EPS and interim results become described facts that the engine receives beside the judgments. A nightly update can then never touch a judgment.

## Requirements

- **E01-REQ-02 — Facts apart:** The engine shall receive the latest price and the trailing EPS as market facts, separate from the stored judgments.
- **E01-REQ-03 — Described facts:** Each market fact shall state its period or session date, its currency and its provider.
- **E01-REQ-04 — Real period length:** WHEN EODHD returns an interim period, the ingestion shall derive its length from its dates and the yearly total.
- **E01-REQ-05 — Contradicting periods:** IF interim periods do not add up to their fiscal year, THEN the ingestion shall mark them "to check".

## Invariants & Boundaries

- Binding invariants: `INV-2` (Accepted facts), `INV-5` (Exact amounts)
- Must not change: zones, verdicts and forecast prices for identical inputs.
- Must not change: yearly EPS, calculated from net profit and shares.
- Storage in PostgreSQL and the acceptance of facts by a member belong to later epics.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E01-REQ-02 | Same judgments, two different prices | Serialized judgments identical byte for byte | Automated test |
| E01-REQ-03 | Price and trailing EPS of Novartis | Period or session date, currency and provider are present; accounts in USD, quote in CHF | Automated test |
| E01-REQ-04, half-years | LVMH interim periods | Each period is six months long; the last twelve months give 21.98, not 49.92 | Automated test |
| E01-REQ-04, quarters | Apple interim periods | Each period is three months long | Automated test |
| E01-REQ-05 | Sika 2022, whose periods total 1.5 years | The periods are marked "to check" and give no trailing EPS | Negative test |
| Golden results | The eleven reference cases | Same results as before | Automated test |

Verify: The tests show LVMH at 21.98 over twelve months and the judgments unchanged by a new price.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-method-rules/epic-method-rules.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-2, AD-3, AD-4)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/eodhd-test.md, section Traps found

## Notes

- Decision: 2026-12-17, approved by the owner: Periods contradict their year when their sales or net profit differ from the yearly total by more than 2 %.
- Decision: 2026-12-17, approved by the owner: Trailing EPS comes from interim net profit and shares. When the periods are to check, the trailing EPS is unknown and the reason is given.
- Decision: 2026-12-17, approved by the owner: Test files hold only the few figures needed, not complete EODHD answers, because the repository is public.
- Extra check for the high risk: a review searches for every remaining path by which a fact could enter a stored judgment.
- Checked 2026-12-17 on the twelve saved answers: eleven give a trailing EPS, with LVMH at 21.98. ABB is to check, because its 2025 quarters exceed its yearly sales by 5 %.
- Added during the work: the trailing EPS is refused when the latest share count is more than 5 % from the median of its periods, because EODHD serves a doubtful count for ABB.
- Added after the review: the trailing EPS is also refused when the last period ends before the last published year or more than twelve months ago, when an unpublished year holds amounts that look added up since its start, or when at least half of a year's periods state another currency. One stray label is not believed if the year adds up (Novartis, second quarter of 2025, served as CHF).
- Known limit: a quarter whose sales jump far above both last year and the quarter before it (NVIDIA in 2023) looks like a total since the start of the year. Its trailing EPS is refused until the year is published.
- Known limit: with accounts in USD and a quote in CHF (ABB, Novartis), current P/E and relative value are unknown until the conversion of AD-3 exists.
