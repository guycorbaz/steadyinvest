---
type: initiative
title: "An investment club follows its stocks together on the web"
okrs: []
sources:
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-architect.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-ux.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-naic.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-finance.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-architect.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-ux.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-naic.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-finance.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/eodhd-test.md
companions:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
after: []
risk: high
---

# An investment club follows its stocks together on the web

## Description

steadyinvest becomes a web application that a small group runs in Docker with PostgreSQL. It refreshes market data by itself, warns the members when something changes, and leaves every judgment and decision to them. It replaces the desktop application and keeps its calculation engine.

## Outcome

One person, a couple or the 2-3 members of a club study stocks, follow one shared portfolio and decide promptly when a warning appears, without refreshing any data by hand.

## Capabilities

| ID | Capability | Owning epic | Version |
| --- | --- | --- | --- |
| CAP-1 | Studies follow the SSG Handbook, and market facts are separate from judgments | Method rules | 1.0 |
| CAP-2 | A group installs, secures, backs up and restores its own installation | Club installation | 1.0 |
| CAP-3 | Members make, share and validate studies in the browser, one editor at a time | Shared studies | 1.0 |
| CAP-4 | Prices and company data arrive automatically and never change a judgment | Automatic data | 1.0 |
| CAP-5 | Members keep one portfolio with cash, market value and a full audit trail | Shared portfolio | 1.0 |
| CAP-6 | A warning leads to a quick review and a recorded decision; the quarterly review stays | Warnings and reviews | 1.0 |
| CAP-7 | A local AI agent connects through an MCP server or a documented API, reads studies and proposes candidates and judgments; members accept or reject | Local AI agents | 1.0 |

## Invariants

- **INV-1 — Judgments are human:** Automatic jobs and AI clients shall never create, change or confirm a judgment in a study.
- **INV-2 — Accepted facts:** A study's verdict and zones shall use only company data that a member accepted, with the latest price and trailing EPS.
- **INV-10 — Alert basis:** Zone alerts shall use the forecast band of the last validated study.
- **INV-11 — Private network:** The default installation shall not expose the server to the internet.
- **INV-13 — Same rights for agents:** The MCP server and the API shall apply the same permission checks and offer no way to accept a proposal.
- **INV-14 — Portfolio access by key:** The server shall give an agent portfolio data only when an administrator enabled it on that agent's key.
- **INV-12 — E-mail content:** E-mails shall contain no quantities held and no amounts of the portfolio.
- **INV-3 — One editor:** The server shall refuse a study change from anyone who does not hold that study's lock.
- **INV-4 — Nothing erased:** Corrections to portfolio entries and studies shall add a record that names its author and keeps the earlier one.
- **INV-5 — Exact amounts:** The server shall store and calculate prices, quantities, amounts and rates as exact decimals.
- **INV-6 — Unconfirmed split:** IF a share split awaits confirmation, THEN the server shall suspend that security's price alerts.
- **INV-7 — Origin of a rule:** Stops, concentration and other portfolio risk rules shall be labelled as the group's own rules, not as NAIC rules.
- **INV-8 — Neutral wording:** Screens, e-mails and PDFs shall state facts without buy or sell advice, in English and in French.
- **INV-9 — Secrets:** The server shall keep provider keys and the SMTP password out of the database, backups and logs.

## Done when

- A single user completes a study, a trade and a quick review without any step that only serves a group.
- A new installation starts from the published Docker image, and a backup restores it on an empty machine.
- Two members work at the same time, and the second sees who is editing a study they cannot change.
- A nightly update changes prices and shows new results while every stored judgment stays identical.
- A test warning of each kind appears in the next digest of the people concerned and returns in the weekly summary until a decision is recorded.
- A trade, a deposit, a dividend and a split give the expected cash, quantity, cost and market value in CHF, and a correction keeps the first entry.
- The golden cases pass with 25/50/25 zones and the corrected forecast-low rules.
- Every GitHub release comes from the full CI chain, with its Docker image and the manuals as PDFs.
- One agent through MCP and one script through the API each submit a proposal that a member accepts or rejects, before 1.0.
- One month of real use precedes 1.0.

## Boundaries

- Non-goal: import of data from the desktop application.
- Non-goal: more than one group per installation.
- Non-goal: broker orders, tax returns and intraday prices.
- Non-goal: volatility statistics such as beta, Sharpe ratio or Value at Risk.
- Not in 1.0: portfolio access by an agent key (INV-14, after epic 5), company comparison, batch screening, the diversification review, members' shares, unit value, returns and benchmark, the full PERT report and the Portfolio Management Guide.
- Data for later: the ledger, deposits by contributor, raw prices, splits, exchange rates and published interim results are stored from day one.
- Calculation, provider and PDF code moves from the desktop application into this initiative, which owns it from epic 1. The desktop application is deleted at the start of epic 1, after a tag; later epics read the tag as a source.
- Touch point: Kesh — reference for the stack and release chain; its code is not shared.

## References

- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-architect.md, section 3 (slices) and section 4 (two languages)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-finance.md, section 3 (data model) and section 4 (alert table)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-naic.md, sections 1 to 3 (edition, frozen values, staleness)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-ux.md, sections 3 and 4 (scope, wording)
- handbook — {project-root}/docs/NAIC/SSGHandbook.pdf, pages 50 to 52 and 71 to 74

## Notes

- Decision: 2026-12-16, the owner accepted the six recommendations of the study, listed in owner-decisions.md.
- Decision: 2026-12-16, the owner asked for a quick review after any warning, beside the quarterly review.
- Assumption: The method rules come before automation, because a wrong zone or split would send wrong alerts (proposed by the study).
- Assumption: A zone alert can repeat only after five closes outside the zone, or after a new validation.
- Assumption: Shared design choices (message catalogue, append-only history, job order, split handling) are settled in the architecture document (draft of 2026-12-16, companion of this file) before epic 2 is refined.
- Assumption: A quick review ends in one of three recorded outcomes: no change with a reason, full review of the study, or a buy or sell to record.
- Assumption: A quick review never changes a judgment by itself and does not replace or postpone the quarterly review.
- Assumption: Several warnings on one security form one quick review; undecided ones return in the weekly summary.
- Assumption: The review due date follows published results, because many European companies report half-yearly.
- Assumption: The stack is axum, sqlx and SvelteKit, as in Kesh.
- Assumption: A study lock ends after 15 minutes without input; an administrator can lift an active lock.
- Assumption: A price is stale after 7 calendar days, as in NAIC's PERT report according to the study.
- Assumption: The weekly summary is always sent, even when nothing is new, so a broken mailer is noticed.
- Assumption: The 1.0 follow-up view shows zone, upside/downside ratio, last confirmation and new results; quarterly growth against forecast depends on EODHD's data.
- Decision: 2026-12-16, EODHD was tested on twelve Swiss, European, US and Asian securities. It delivers interim results for all of them, half-yearly or quarterly, with traps listed in study-2026-12-16/eodhd-test.md.
- Assumption: With one active user, the lock, author names and contributor choice stay in the background; the data is recorded all the same.
- Assumption: Each installation uses its own EODHD subscription; the administrator manual tells a club to check its terms.
- Open question: Which LaTeX template do the manuals use? Two or three one-page samples to propose in the club installation epic.
- Decision: 2026-12-16, projections extend the logarithmic trend line of past earnings (owner). The tutorial describes the same gesture: extend the historical trend lines or draw new ones.
- Decision: 2026-12-16, steadyinvest proposes a default projection calculated by least squares (owner).
- Assumption: A proposed default is marked as such and becomes a judgment only when a member accepts or changes it; until then the study cannot be validated.
- Assumption: The least-squares fit is made on the logarithms of the years the member keeps; a member can exclude an abnormal year and lower the projected growth.
- Assumption: When earnings include a loss or fewer than two usable years, no trend line is drawn and the member enters the projected EPS.
- Assumption: The screen shows the gap between the trend line and the latest actual EPS, because a recent break is invisible on the line itself.
- Assumption: Agents connect from the private network with a personal key, revocable, limited to reading and proposing.
- Decision: 2026-12-16, portfolio access on a key has three levels: none (default), weights only, and full with quantities and amounts (owner).
- Decision: 2026-12-16, the fit uses at most ten years and warns above 20 % growth a year or when earnings are too irregular (owner).
- Assumption: Each portfolio read by an agent is logged.
- Assumption: The growth of the last years is shown beside the fitted rate, because a constant-rate line hides a slowdown.
- Assumption: An agent's portfolio suggestion is a proposal with its reasons; it never records a trade.
- Assumption: A key without portfolio access learns only that a candidate is "already known", not that it is held.
- Assumption: The API for agents is versioned and documented; the MCP server and the API share the same functions.
- Assumption: Cloud connectors that need a server on the internet are out of scope; local agents are the target.
- Decision: 2026-12-16, Story 9.1 of initiative-steadyinvest is dropped (owner): an agent connects directly to the MCP server.
- Decision: 2026-12-21, owner: the MCP server and the documented API enter 1.0 and are built after epic 4 and before epics 5 and 6 (replaces "1.0 without AI access"). In 1.0 an agent reads studies, notes and the method rules and proposes candidates and judgment values; portfolio access by key (INV-14) waits for epic 5. Build order: 1, 2, 3, 4, 7, 5, 6. Details in owner-decisions.md, section 2026-12-21.
- Decision: 2026-12-21, owner: steadyinvest makes no EODHD request on an agent's behalf; a candidate carries a symbol, a name, the agent's text and its sources, never a figure.
