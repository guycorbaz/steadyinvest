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
- Projections extend the trend line of past earnings, drawn on the logarithmic chart so that it aligns with the earlier values. They start neither from the last fiscal year alone nor from the last twelve months.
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
- Version 1.0 leaves out the AI access, company comparison, batch screening, diversification review, returns, benchmark, members' shares and the full PERT report. AI access follows in 1.1; it may search for candidates and propose judgments that a user accepts or rejects.

## AI agents
- steadyinvest offers an MCP server and an API, so that an AI agent running locally (Claude, ZeroClaw or another) can connect to it, in version 1.1.
- An agent reads the studies by default. Access to the portfolio is optional and tied to the agent's key, with three levels: none (default), weights only, full. It lets an AI suggest improvements.

## The six accepted recommendations
1. Zones 25/50/25. 2. Price below the forecast low is a forecast to review. 3. Signal above the forecast high, and highest yield for the dividend-supported low. 4. Deposits name their contributor. 5. Concentration e-mail at 20 %. 6. Version 1.0 without AI access, comparison or batch screening.
