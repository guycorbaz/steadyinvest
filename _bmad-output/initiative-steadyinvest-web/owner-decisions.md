# Owner decisions, 2026-12-16

Authority for this initiative. Where a study report differs, this file wins.

## Product
- The desktop application is deleted; the owner never used it.
- steadyinvest speaks HTTP. HTTPS is an infrastructure matter, added by a reverse proxy. The owner uses Traefik in HTTP, because `home.arpa` cannot get an official certificate.
- A web application in a Docker container with PostgreSQL replaces the desktop application. No import of existing data.
- It runs on the same machine as Kesh and is in principle not exposed to the internet.
- One installation serves one group (model case: an investment club) of 2-3 simultaneous users with one shared portfolio.
- A club must be able to use it. The owner's own installation has one user, perhaps two (the owner and their spouse).
- Two people never edit the same study at the same time.
- Three access levels: read-only, studies, administrator. The studies level also records buys and sells, with the author.
- The interface is in English and French, each user choosing. Manuals are in English, written in LaTeX in the same style as the Kesh manuals (2026-12-17).
- Full CI chain; images published to Docker Hub; manual PDFs attached to every GitHub release.
- Market data from EODHD for now. SMTP is configurable.
- A member who lost their password gets a temporary one from an administrator, without e-mail (2026-12-17).
- An administrator can make a backup outside the schedule and download it (2026-12-17).

## Data and judgments
- Prices and company data update automatically. Judgments never do.
- A new fiscal year is shown at once and enters the study only when a member accepts it.
- Every deposit names its contributor from day one.

## Method
- Zones are 25 % / 50 % / 25 % of the forecast range (SSG Handbook, p. 51), not the thirds of the 1996 paper form. The form stays the reference for layout.
- A price below the forecast low means "forecast to review". It no longer counts as favourable. This reverses decision H of 2026-10-01 (Handbook, p. 52).
- A price above the forecast high raises a signal.
- Projections extend the trend line of past earnings, drawn on the logarithmic chart so that it aligns with the earlier values. They start neither from the last fiscal year alone nor from the last twelve months. *(Replaced on 2026-12-22, decision 1 below: the trailing twelve months by default, ssg-1.7.0.)*
- steadyinvest proposes a default projection, calculated by least squares on the logarithms of past earnings.
- The fit uses at most the last ten years, or all available years when there are fewer.
- A warning, never a block, appears when the proposed growth exceeds 20 % a year or when earnings are too irregular for the line. Too irregular means a typical spread above 25 % around the line (2026-12-17).
- The dividend-supported low uses the highest yield of the period, not the average of the high yields.

## Review rhythm
- The quarterly NAIC review stays.
- In addition, any warning on a security (price, new data, stop, weight...) calls for a quick review and a prompt decision on what to do with it.

## Risk
- Portfolio risk management is the owner's addition. It is not part of the NAIC method and is labelled so.
- Concentration is e-mailed when a security reaches 20 % of the portfolio's market value. This is not a NAIC rule.

## Alerts and scope
- Alerts: buy or sell zone entry, trailing stop reached, new results, stale study, fetch failure. Daily digest by default, configurable.
- A buy-zone alert on a study older than the latest results is sent with a clear mention.
- The Docker image is public, under the same account as Kesh.
- Version 1.0 leaves out the AI access, company comparison, batch screening, diversification review, returns, benchmark, members' shares and the full PERT report. AI access follows in 1.1; it may search for candidates and propose judgments that a user accepts or rejects. *(Replaced on 2026-12-21: the MCP server enters 1.0; see below.)*

## AI agents
- steadyinvest offers an MCP server and an API, so that an AI agent running locally (Claude, ZeroClaw or another) can connect to it, in version 1.1. *(Replaced on 2026-12-21: version 1.0, without portfolio access; see below.)*
- An agent reads the studies by default. Access to the portfolio is optional and tied to the agent's key, with three levels: none (default), weights only, full. It lets an AI suggest improvements.

## The six accepted recommendations
1. Zones 25/50/25. 2. Price below the forecast low is a forecast to review. 3. Signal above the forecast high, and highest yield for the dividend-supported low. 4. Deposits name their contributor. 5. Concentration e-mail at 20 %. 6. Version 1.0 without AI access, comparison or batch screening. *(AI access: replaced on 2026-12-21, see below.)*

# Owner decisions, 2026-12-21: the MCP server enters 1.0

Given by the owner through the lead session. They replace the earlier decision "version 1.0 without AI access" (remote MCP after 1.0). Where an earlier line of this file differs, these win.

1. **MCP in 1.0.** The MCP server and the API enter version 1.0. They are built before the shared portfolio (epic 5) and the warnings (epic 6).
2. **Scope for 1.0.**
   - Read: the list of studies; one study in full (figures, judgments, zone, sections 1 to 5, validation); its notes; the NAIC rules applied (the method version and the Handbook-based rules as documented).
   - Proposals: the agent proposes candidate securities and judgment values; a member accepts or rejects each one; the agent can never change a judgment itself (INV-1, INV-13).
   - Portfolio access by key is not in 1.0: it depends on epic 5. INV-14 stays for later.
3. **Candidate securities.**
   - The agent researches on the internet with its own tools. steadyinvest makes no EODHD request on its behalf.
   - A candidate carries only a symbol, the company name, the agent's argument text and source links. No figure from the internet ever enters a study.
   - The agent's text is shown labelled "Agent's text", with its sources; the application's own wording stays neutral (INV-8).
   - Accepting a candidate adds it to the watchlist. The next update fetches its data, and an unknown symbol is reported as today. Creating a study stays a member's act.
4. **Shared proposals.** A "Proposals" page shows them to all members. Any member may accept or reject. Each decision is recorded with its author.
5. **Accepting a judgment.** Accepting a judgment proposal copies the value into the study as the member's own act, shown in the history as "proposed by agent X". It needs the study's edit hand (the 15-minute lock), like any edit.
6. **Keys.** An administrator creates one key per agent, tied to a member, with that member's rights and no more. The administrator can revoke it; a revoked key fails at its next request. The key is stored hashed and never displayed again after creation. Every request is logged.
7. **Transport.** The agent runs on the owner's private network and connects over plain HTTP to the server (a Synology NAS behind a Traefik HTTP reverse proxy). The administrator manual states that the key travels in clear over HTTP, which is acceptable only on a private network. The default installation is never exposed to the internet (INV-11).
8. **Documented API.** A documented HTTP API is delivered with the MCP server, on the same checks: an OpenAPI description or an equivalent, plus a manual chapter.
9. **MCP transport.** The current MCP "streamable HTTP" transport. The crate is chosen by the lead (rmcp, the official Rust SDK, used in the former desktop application); Claude Desktop and Claude Code must be able to connect over HTTP with a bearer key, and the way to do it is recorded.

# Owner decisions, 2026-12-22: the method, archiving, the watchlist and the portfolio chart

Given by the owner through the lead session. Where an earlier line of this file differs, these win.

1. **The method follows the Handbook as closely as possible** (« oui : l'idée est d'essayer de respecter la méthode au mieux »). The four calculations that the rules text marked "steadyinvest's choice, differing from the Handbook" are aligned with the SSG Handbook and, where it gives no formula, with the current NAIC Calculation Reference: the average yield of section 5 (average payout ÷ judged average high P/E), the return on equity (average of the equity at the start and at the end of the year), the trend band of section 2 (the Reference's 2 % band; whether relative or in points is planner question Q-A) and the start of the EPS projection (the trailing twelve months by default, as the Handbook does; the planner adds the NAIC tools' latest fiscal year and trend line as a member's choice). This replaces the line of 2026-12-16 "They start neither from the last fiscal year alone nor from the last twelve months". Stories 5 and 6 of epic-method-rules.
2. **Archiving a study.** A study can be archived and brought back, each a recorded fact (who, when, an optional reason). An archived study leaves the list of studies and the runs; its history, validations and notes stay; nothing is ever deleted. The studies level may archive.
3. **A held security's study cannot be archived** (« on ne doit pas pouvoir archiver un titre détenu dans un portefeuille »): quantity above zero in any bank account, opening holdings included; the server refuses with a clear reason.
4. **A buy brings the study back** (« ressors l'étude automatiquement si le titre est acheté »): a buy or an opening holding of an archived study's security brings it back automatically, recorded with the member who recorded the entry. In principle only non-archived studies that meet the criteria are bought, so the form warns before recording and the server requires a confirmation. Later, a warning when buying without a validated study or outside the buy zone may follow (idea, epic 6).
5. **« Créer l'étude » on the watchlist**, for rows without a study, studies level only, not on the phone, disabled with its reason for a symbol that EODHD does not know.
6. **A chart of the portfolio's value over time**: weekly points of the market value in CHF and of the cumulative net contributions, rebuilt by the server from stored data without a new EODHD request, built after the market-value story. NAIC unit-value accounting comes later.
