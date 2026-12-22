---
type: epic
title: "A warning leads to a prompt decision"
parent: "initiative-steadyinvest-web"
covers: [CAP-6]
okrs: []
invariants: [INV-1, INV-6, INV-7, INV-8, INV-10, INV-12]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions: []
refined: false
risk: medium
---

# A warning leads to a prompt decision

## Description

Each warning reaches the members by a configurable daily digest and opens a quick review of the security. The review closes with a recorded decision. Quarterly reviews stay scheduled in a follow-up view.

## Outcome

Members decide promptly on each security that changed, without watching prices every day.

## Invariants

- **INV-1 — Judgments are human:** Automatic jobs and AI clients shall never create, change or confirm a judgment in a study.
- **INV-6 — Unconfirmed split:** IF a share split awaits confirmation, THEN the server shall suspend that security's price alerts.
- **INV-7 — Origin of a rule:** Stops, concentration and other portfolio risk rules shall be labelled as the group's own rules, not as NAIC rules.
- **INV-8 — Neutral wording:** Screens, e-mails and PDFs shall state facts without buy or sell advice, in English and in French.
- **INV-10 — Alert basis:** Zone alerts shall use the forecast band of the last validated study.
- **INV-12 — E-mail content:** E-mails shall contain no quantities held and no amounts of the portfolio.

## Done when

- One test warning of each kind appears in the next digest and opens one quick review of its security.
- A quick review closes with no change and a reason, a full review, or a trade to record.
- An undecided warning returns in the weekly summary, and the quarterly review date does not move.
- A stop reached inside the buy zone shows both facts without advice, the stop labelled as the group's rule.
- A buy-zone alert on a study older than the latest results says so.
- A security at 20 % of market value is e-mailed once, without any amount.

## Boundaries

- Non-goal: push notifications, daily price e-mails and risk scores.
- Not in 1.0: the full PERT report.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-finance.md, section 4
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-ux.md, section 4

## Notes

- Hand-off: 2026-12-22, from the slicing of epic-shared-portfolio: that epic adds no nightly phase. Stop levels, market values and weights are computed on reading from stored entries, closes, rates and splits, so missed days need no replay there. This epic adds the "stops" and "valuation" phases of AD-12 when it records alert events, and owns the day-by-day replay of missed days for alerts (epic-automatic-data, Boundaries).
- Idea, not decided: 2026-12-22, owner, with the archiving decision (epic-shared-studies, story 14): later, the buy form could also warn when the security has no validated study or its price is outside the buy zone, as it warns for an archived study. To weigh when this epic is refined.
- Hand-off: 2026-12-22, from epic-shared-studies story 14: an archived study's security leaves the runs unless it is followed or held, so it gets no new data; a study of a held security cannot be archived. To decide here: whether the archived study of a security still followed raises warnings (planner's default: no, an archived study raises none).
