# Shared brief: steadyinvest becomes a web application

Repository: /home/gcorbaz/devel/steadyinvest (branch chore/bmad-update holds the current planning documents under _bmad-output/). Today: a Rust desktop app (Slint UI in `app`), with `core` (calculations), `contract` (types), `ingestion` (EODHD and other providers), `persistence` (SQLite), `report` (PDF), `mcp` (stdio server), `paths`. It implements the NAIC / BetterInvesting Stock Selection Guide (SSG) method.

## Decided by the owner (do not reopen)
- Web application in a Docker container, PostgreSQL, replaces the desktop app. Same machine as the owner's other app Kesh; in principle not exposed to the internet.
- 2-3 simultaneous users, one group per installation (model case: an investment club; also a family or a small company), ONE shared portfolio. Two people must not work on the same study at the same time.
- At least three access levels: read-only, studies, administrator.
- Automatic updates of security prices and company data. A user's JUDGMENTS are never changed automatically.
- Alerts: buy/sell zone entry, trailing stop reached, new results, stale study, fetch failure. Daily e-mail digest by default, configurable. SMTP configurable.
- Data provider: EODHD for now.
- MCP stays, reachable remotely, and will grow: searching for new candidate securities, proposing judgments that a user accepts or rejects.
- No import of existing data: start from zero.
- Full CI chain, Docker images published to Docker Hub; detailed LaTeX user documentation in English, PDFs attached to every GitHub release.
- When the method is in doubt, NAIC method, form, calculations and display decide.
- Interface in English and French, each user choosing their language.

## Suggested by Claude, NOT confirmed by the owner (challenge freely)
- Stack like Kesh (/home/gcorbaz/devel/kesh, read-only reference): axum + sqlx + SvelteKit.
- Visible edit lock on a study, released on close or inactivity; an administrator can lift it.
- The "studies" role records buys and sells, with the author logged.
- Members' shares of the club are out of the first version.
- First version = studies, portfolio, automatic updates, e-mail digest; remote MCP right after.
- AI can read and propose, never accept its own proposal.

## Rules for every agent
- Read-only study. Do not edit the repositories, do not build or run cargo/npm, do not touch git. Write only your own files in this folder. Heavy builds are running on this machine.
- Never open or print secrets (.env files, config with keys). Never send project details to outside services; web searches use generic terms only.
- Separate what you verified (cite file:line or URL) from what you infer. Say when you could not check something.
- Concrete proposals, ranked. State what you would NOT do. Plain English, at most about 1500 words per file.
