---
title: "steadyinvest web: shared architecture"
template: arch-spine
version: 1.0.0
status: draft
created: "2026-12-16"
updated: "2026-12-16"
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-architect.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-architect.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/eodhd-test.md
---

# steadyinvest web: shared architecture

This document fixes the choices that several epics must share. Table columns, screens and endpoint payloads belong to each epic. `[ASSUMPTION]` marks a choice the owner has not confirmed.

## Table of Contents

- [Context and inherited invariants](#context-and-inherited-invariants)
- [Design paradigm and boundaries](#design-paradigm-and-boundaries)
- [AI and probabilistic boundaries](#ai-and-probabilistic-boundaries)
- [Invariants and decisions](#invariants-and-decisions)
- [Consistency conventions](#consistency-conventions)
- [Stack](#stack)
- [Structural seed and operations](#structural-seed-and-operations)
- [Contract index](#contract-index)
- [Capability map](#capability-map)
- [Explicitly deferred decisions](#explicitly-deferred-decisions)
- [Open questions](#open-questions)

## Context and inherited invariants

- The [initiative](../initiative-steadyinvest-web.md) holds the capabilities (CAP-1 to CAP-7) and invariants (INV-1 to INV-14). The [owner's decisions](../owner-decisions.md) win over the [study](../study-2026-12-16/r2-architect.md).
- The initiative sets no OKR. No numeric target constrains the decisions below.
- Scale: one group per installation, 2-3 simultaneous users, often one. One server on a private machine is enough.
- Kept from the present code: the `core`, `contract`, `ingestion` and `report` crates, with their golden, property and determinism tests.
- Replaced: `app` (Slint), `persistence` (SQLite), the local MCP transport, the keychain and the configuration file.

## Design paradigm and boundaries

One modular server process with one PostgreSQL database. Calculation is pure; use cases sit in one layer; web, job, API and MCP are thin entries over that layer.

```mermaid
flowchart TD
  web["web (SvelteKit, static)"] -->|HTTP| server
  agents["local AI agents and scripts"] -->|"/api/v1 and /mcp"| server
  server["server: HTTP, sign-in, MCP, scheduler"] --> services
  services["services: use cases, permissions"] --> store
  services --> core
  services --> ingestion
  services --> report
  services --> mail["mail: SMTP"]
  store["store: the only crate with SQL"] --> contract
  ingestion["ingestion: EODHD"] --> contract
  report["report: PDF"] --> core
  core["core: method, exact decimals"] --> contract
  store --> pg[("PostgreSQL")]
```

| Data class | Examples | Only writer |
|---|---|---|
| **Market facts** | raw prices, splits, rates, statements | `ingestion` results, stored by the job or a manual fetch |
| **Judgments** | projections, P/E choices, exclusions, acceptance of facts, validation | a signed-in member's command |
| **Group records** | trades, deposits, notes, review decisions | a signed-in member's command |
| **Results** | zones, ratios, defaults, valuations, alerts | calculated by `core` or `services`; reproducible |
| **Proposals** | candidates and judgments suggested by an agent | an agent key (1.0, owner 2026-12-21) |

## AI and probabilistic boundaries

- **No model inside:** steadyinvest calls no language model. Agents run outside and connect to it, so every function works without AI.
- **Proposals only:** an agent writes to the proposals area and nowhere else. Accepting one is a member's command in the web application.
- **Filter before reading:** `services` applies the key's rights when it queries. A key without portfolio access never receives portfolio data that must then be hidden.
- **Untrusted text:** the web application shows agent text as plain text, labelled with the key and the date.
- **Limits:** 60 requests a minute and 50 open proposals for each key `[ASSUMPTION]` (built in story 4). ~~Agent-triggered EODHD calls count in the daily cap of AD-12.~~ Replaced (owner, 2026-12-21): steadyinvest makes no EODHD request on an agent's behalf; a candidate carries no figure.
- **1.0 scope (owner, 2026-12-21):** the agent surface enters 1.0 without portfolio access; the portfolio level of AD-15 and INV-14 wait for the shared portfolio epic. Keys are tied to a member and carry that member's level, capped to reading and proposing. MCP uses the streamable HTTP transport of `rmcp`, nested in the axum router beside `/api/v1` (epic-local-ai-agents).
- **Evaluation:** no model ships with the product, so no model evaluation gate applies. Tests prove that the agent surface holds no accepting or recording function.

## Invariants and decisions

### AD-1 — One server, strict layers
- **Binds:** all
- **Prevents:** rules duplicated between web, job, API and MCP.
- **Rule:** Every entry point calls `services`. Only `store` contains SQL. `core` performs no input or output and reads no clock.
- **Why:** 2-3 users do not justify separate services or a message queue.

### AD-2 — Facts live outside judgments
- **Binds:** all
- **Prevents:** a price update that rewrites a study (INV-1).
- **Rule:** A judgment refers to the facts it started from and never holds the live ones. `current_price` and `ttm_eps` leave `Judgment` and reach `core` as separate inputs.
- **Why:** today they sit inside the judgment, so a nightly update would collide with edit locks.

### AD-3 — Facts are append-only and fully described
- **Binds:** method rules, shared studies, automatic data, shared portfolio
- **Prevents:** silent corrections, and amounts of different currencies compared.
- **Rule:** Each fact stores its security, its period or session date, its currency, its provider and the date first seen. A corrected value adds a revision.
- **Rule:** Statement currency and quote currency stay separate. `services` converts before any comparison and keeps the rate used.

### AD-4 — Interim periods are measured, not trusted
- **Binds:** method rules, automatic data, warnings and reviews
- **Prevents:** twelve-month earnings that count two years, as four LVMH half-years would (49.92 instead of 21.98).
- **Rule:** `ingestion` derives each interim period's length from its dates and the yearly total. It marks periods that contradict the year as "to check".
- **Rule:** EPS comes from net profit and shares, never from EODHD's `epsActual`. New results are detected by a period not seen before, never by `filing_date`.
- **Why:** the [EODHD test](../study-2026-12-16/eodhd-test.md) shows these errors on real securities.

### AD-5 — Two results from one set of judgments
- **Binds:** shared studies, automatic data, warnings and reviews
- **Prevents:** a new fiscal year that changes a confirmed verdict (INV-2).
- **Rule:** A study records which fact revisions a member accepted. `services` calculates the **confirmed** result from those, and the **with latest data** result from all facts.
- **Rule:** Zones, verdicts and zone alerts use the confirmed result with the latest price. Zone alerts use the last validated forecast band (INV-10).
- **Built (epic 4, story 7, 2026-12-21):** applying, declining and confirming are entries of the lock holder (`apply`, `decline`, `confirm`), each one revision; `study_fact_decisions` names the fact revision applied or declined and the one it replaced. `services::review::walk` reads the review from the revisions that are not undone: unfinished from the first line until each judgment that the verdict uses is confirmed or changed. Meanwhile the confirmed result swaps each fact applied in it back to the one it replaced. A declined revision no longer waits; a later one does. A split that waits holds the lines.

- **Rule (owner, 2026-12-21, story 3.10):** `services` gives the engine the last 10 fiscal years of a study, ending with the latest one that has sales or EPS and never before the first one: the trend lines, the averages, the count of complete years and the verdict's year inputs use those years only. The pins keep every fact revision; nothing older is deleted (INV-4).
- **Rule (owner, 2026-12-21, story 3.10):** a provider or typed figure without a tag counts as checked for the verdict, unless `services::plausibility` flags it as suspicious (change above `SUSPICIOUS_CHANGE_PCT`, sign change of EPS, interim periods that do not add up, a value missing inside the series, a high below the low). Only a suspicious figure without a tag, a figure « to review » or a missing one keeps its gate open. EPS is not checked against net profit over shares: the yearly EPS is computed from them (AD-4).

### AD-6 — A default is a result until accepted
- **Binds:** method rules, shared studies, local AI agents
- **Prevents:** a calculated projection taken for a member's judgment.
- **Rule:** `core` calculates the least-squares default on logarithms over at most ten years. The server returns it as a proposed value and never stores it as a judgment.
- **Rule:** Validation refuses a study that still holds a proposed value.
- **Rule:** Each accepted judgment stores its author, date, starting facts and method version.

### AD-7 — The job cannot write judgments
- **Binds:** automatic data, shared portfolio, warnings and reviews
- **Prevents:** a coding error that breaks INV-1.
- **Rule:** The job connects with its own PostgreSQL role. That role has no write permission on studies, group records or proposals.
- **Rule:** At each start, the server creates or updates this role with a new random password that it keeps in memory only. A new table is protected history until `store` lists it as changeable.
- **Rule:** The application role has no UPDATE or DELETE permission on history tables (INV-4). A test checks both roles at every build.
- **Amended (epic 7, story 4, 2026-12-22):** the job's role gains INSERT on `security_profiles` (`JOB_WRITES`, 13 tables; the rights test checks it), so that the next run describes a security accepted from a proposal and never fetched, as « Fetch the company » does (E07-REQ-58). The table stays history: the job adds a profile and never changes or deletes one, and every reader takes the latest (`ORDER BY seen_at DESC, id DESC`), so a member's later « Fetch the company » or a later description wins over an earlier one. The job still reads neither the proposals nor their decisions (`JOB_BLIND`).
- **Built (epic 4, story 1):** `store::JobStore` is the only way to the job's role, and holds only what a run may do. The job adds to facts, splits, exchange rates, runs, their results and ends, the calls and the stops; it changes and deletes nothing, and reads neither members nor sessions. It records the entries of the split feed, never a decision about one.

### AD-8 — Lock and version on every study write
- **Binds:** shared studies, automatic data, local AI agents
- **Prevents:** lost changes from two tabs or two people (INV-3).
- **Rule:** A study write carries the lock token and the expected study version. `services` checks both in the write transaction.
- **Rule:** A lock ends after 15 minutes without input `[ASSUMPTION]`. The job never takes a lock.

### AD-9 — Corrections add records
- **Binds:** shared studies, shared portfolio, warnings and reviews
- **Prevents:** an erased trade or study history (INV-4).
- **Rule:** Studies store full revisions. Portfolio events are corrected by a reversal that names the first entry and its author.
- **Rule:** `services` writes an event and the position derived from it in one transaction.

- **Built (epic 5, story 1, 2026-12-22):** `bank_accounts`, `bank_account_names`, `portfolio_entries` and `portfolio_commands` (migration 0024) are history for the application role. An entry has a number given under one advisory lock of the portfolio, which every change takes; a reversal names the entry it reverses (`reverses`, unique: once), a replacement the entry it replaces (`replaces`, unique), and both are written in one transaction with the command key. The cash is computed on reading from the entries that no reversal took back (`services::portfolio`); the job reads only `bank_accounts`, for their currencies.
- **Built (epic 5, story 2, 2026-12-22):** buys and sells are entries of `portfolio_entries` (migration 0025) with their security, quote currency, quantity, price, fees, settled amount (`amount`) and the rate to CHF of the bank account's currency kept with the trade, stored with its session or typed, so that the cost in CHF never follows a later rate. The quantities are checked under the lock of the portfolio, in the transaction that writes: no bank account ends a day with fewer than zero shares of a security, whether the change is a trade, its correction or its cancellation. Holdings and their weighted-average costs are computed on reading (`services::holdings`); the trade form reads its proposed settled amount, implied rate and rate to CHF from `POST /app/portfolio/trade-preview`. The view `held_securities` (security ids only) is all the job reads of the entries: held securities join the runs, the rates and the open splits.
- **Built (epic 5, story 3, 2026-12-22):** opening balances are entries of `portfolio_entries` (migration 0026): an `opening_holding` with its security, quote currency, quantity and two typed totals, `cost` and `cost_chf`, and no cash, price, fees or rate; and `opening_cash`, a deposit's twin with its contributor. The opening holding counts as one buy without fees in the holdings, in the quantity and quote-currency checks under the lock, and in `held_securities`.
- **Built (epic 5, story 4, 2026-12-22):** no table: market value, unrealised gain, weights and the totals in CHF are computed on reading (`services::valuation`) from the latest price fact of each held security on the shares of now, the latest stored rate to CHF and the entries; the zone is the studies list's computation. A missing or stale close or rate, or a split that makes a value provisional, marks the totals incomplete with each cause named.
- **Built (epic 5, story 9, 2026-12-22):** no table, no phase, no provider request: the chart of the portfolio's value and cumulative net contributions, its time-weighted return and the gain or loss now are computed on reading (`services::history`) from the story-4 valuation made one pure function (`portfolio::valued`, as of now or as of a day) over a `Market` read once per page: every provider close of the securities an entry names (`Store::price_history`), every stored rate (`Store::rate_history`), their splits in use and the open splits. The last point is the page's own total.

### AD-10 — Exact numbers, calculated on the server
- **Binds:** all
- **Prevents:** rounding differences between screen, PDF, e-mail and API (INV-5).
- **Rule:** PostgreSQL uses `NUMERIC`, Rust uses `rust_decimal`, and JSON carries decimals as strings. A schema test forbids float columns.
- **Rule:** The browser calculates no financial value. It may use floating point only to place points on a chart.

### AD-11 — Raw prices and explicit share basis
- **Binds:** method rules, automatic data, shared portfolio, warnings and reviews
- **Prevents:** a split that looks like a price fall (INV-6).
- **Rule:** `store` keeps prices as traded. Every per-share value, quantity and stop states the date of its share basis.
- **Rule:** A new entry in the split feed suspends that security's price alerts. A member confirms or rejects it; only confirmation rescales, by adding records.
- **Why:** the feed also lists spin-offs and small share dividends, as for ABB and TSMC.
- **Built (epic 4, story 2, 2026-12-20):** an entry of the feed is a security, a date and a ratio compared by value. In the first feed recorded for its security and dated before the first figure held for it (fact or study), it is history; any other entry waits, whatever its date and ratio. Dated after today (UTC), it is only announced and suspends nothing. A history or confirmed entry that leaves the feed (`split_listings`) waits as no longer listed and stays in use until a member decides; moved to another date, it is replaced by the new entry once that one is confirmed, so it never rebases twice. Another ratio for the same date is a new revision that waits in place of the earlier one. A decision (`split_decisions`, written by the application role only) holds for its date and ratio, so a rejected entry that stays in the feed, or comes back, does not wait again. Prices are rebased with the stored splits that are history or confirmed, never with the feed. `services::price_alerts` says whether the alerts of a security are suspended and by which splits. The phases of the prices and the statements serve only the securities whose feed the same run read; that of the statements also leaves out a security with a waiting split. `store::splits::judge` is the only place that says what an entry is.

### AD-12 — One nightly run with fixed phases
- **Binds:** automatic data, shared portfolio, warnings and reviews
- **Prevents:** alerts calculated on half-updated data.
- **Rule:** One run follows this order: splits, prices, rates, statements, stops, valuation, alerts, digest. Each phase commits, and a PostgreSQL advisory lock allows one run at a time.
- **Planned (epic 5 slicing, 2026-12-22):** the shared portfolio adds no phase: stop levels, market values and weights are results computed on reading (AD-10), so they need no replay. Held securities and the currencies of bank accounts and holdings join the runs. The phases "stops" and "valuation", with the replay of missed days for alerts, come with the warnings epic.
- **Rule:** A failed security blocks only its own alerts and marks the portfolio total as incomplete. Missed days are replayed in date order.
- **Rule:** The scheduler stops calling EODHD at a configurable daily cap, 10,000 calls by default `[ASSUMPTION]`.
- **Built (epic 4, story 1, 2026-12-20):** the cap is a budget that an administrator saves. Every EODHD request, of a run or of a member, is counted in its turn in the paced line (10 calls for fundamentals, 1 for any other) and refused past the budget or after the account's limit. `services::updates` holds the phases in the order splits, prices, rates, statements; a story adds its phase there. A company fetch leaves only when its whole cost (12 calls) fits. The line waits 10 s at the start of the process and after a request that this side gave up; a redirect is not followed. A run starts each security at the latest session that a run stored or, before the first run, at the first one that a fetch stored.
- **Built (epic 4, story 3, 2026-12-20):** the scheduler is a task of the server that asks `Services::scheduled_update` every 15 s; it starts the same run, kind `scheduled`, once for each day of the installation's zone (unique `runs.scheduled_for`). `services::days` gives the day and the moment at which a time arrives in that zone; the zone is saved with the schedule, Europe/Zurich until then. A request of a run waits the run pause (5 s by default, 1 to 60 s, saved like the budget) after the end of any request, out of the turn, so that a member's request (1 s) goes between two of them (E04-REQ-100).
- **Built (epic 4, story 5, 2026-12-21):** the rates phase reads `<CUR>CHF.FOREX` on `/eod` for each currency in use (quote and statement currencies of the run's securities, hundredths as their main currency, CHF left out), one request each from its latest stored session, into `exchange_rates` (revisions, `run_id`); its results go to `rate_results`. A day is served only by a scheduled run of that day that ended other than `server_stopped`: the unique `runs.scheduled_for` gave way to a check inside the insert, under the advisory lock. A server that starts after a missed update time runs the latest due day at once; missed days are not run one by one, each security and rate resumes from its latest stored session (the day-by-day replay stays with epics 5 and 6). Each result records the first and last session it brought.
- **Built (epic 4, story 6, 2026-12-21):** the statements phase follows the rates. It reads `/fundamentals` (10 calls, sent only when the 1 call of `/eod` after it fits too) for each security of the run that a fetch described, whose split feed was read in this run and whose split is not held, when its last statements reading (`security_fetches` or a statements result without cause) is 7 zone days old or more, or at every run once an administrator saved « daily » (`statement_frequencies`, application role only). Facts go through `add_facts` with origin run, in one transaction with the split lock; a yearly figure is compared with the latest provider revision, so that one typed over it and read again unchanged adds no revision. Interim periods go to `interim_periods` (job: insert only) with their measured months and measure. Three 403 in a row end the phase alone with `statements_not_in_plan`. « New data waiting » is never stored: `services::new_data` compares, for each yearly kind and year, the latest provider revision with the revisions pinned by the study's latest revision (a later typed pin counts as used); a year counts as new when the study pins no statement figure of it, and the high/low of a year wait only for a year with a statement figure. `Services::study_results` gives the confirmed result and a latest-data result from the same judgments; the verdict and zones come from the confirmed one. The latest statement fact currency counts as a currency in use.

### AD-13 — Alerts are recorded before they are sent
- **Binds:** warnings and reviews
- **Prevents:** lost or repeated e-mails after a failure.
- **Rule:** `services` records one alert event for each change of state, with a unique key. A digest lists recorded events and is stored before SMTP sends it.
- **Rule:** An unsent digest is retried. Each event opens or joins one quick review of its security.

### AD-14 — Rights are checked in one place
- **Binds:** all
- **Prevents:** an API or MCP call that bypasses a role (INV-13).
- **Rule:** Every `services` command receives the caller: member, agent key or job. It checks a named permission before it reads or writes.
- **Rule:** Sessions are random tokens, stored hashed and checked at each request. A removed account or key stops at its next request.

### AD-15 — Separate surfaces for web and agents
- **Binds:** club installation, local AI agents
- **Prevents:** a screen change that breaks an agent, or an agent that reaches a web-only command.
- **Rule:** The web application uses `/app/*` with a session cookie. Agents use `/api/v1/*` or `/mcp` with a key. `/app` refuses keys.
- **Rule:** `/api/v1` and `/mcp` expose the same list of functions. A breaking change creates `/api/v2`.
- **Rule:** An agent key carries its portfolio level: none, weights or full (INV-14). `services` logs each portfolio read.
- **Built (epic 7, story 1, 2026-12-21):** one gate (`server::agents`) stands before every address under `/api/v1` and `/mcp`, unknown ones included; `/mcp` answers `not_found` behind it until story 3. A key is `steadyinvest_<id>_<256 random bits>`; the database holds the SHA-256 of the whole value, compared in constant time. `Caller::Agent` carries the member read at each request, and `Permission::open_to_agents` lists what a key may do, whatever the level. An `Origin` other than the public address of the settings is refused, for every method; `Host` and forwarded headers are not read, so a proxy changes nothing. The pace counts by key, in memory. Each request leaves a line in `agent_requests` (key, function or none, moment, status, refusal code; never the address asked) before its answer leaves; the last 10,000 of each key and the last 10,000 without a known key are kept. Requests without a known key share one pace of 60 a minute, past which they get 429 and one line in all. The log of the server cuts a path where a key would start.
- **Built (epic 7, story 2, 2026-12-21):** `services::AgentFunction` is the one list of functions; each names its inputs, its permission, its description and the schema of its answer, and `Services::agent_call` answers it, so `/mcp` (story 3) only translates. The answers are typed structs of `services::agent_reads` (decimals as exact strings, a code for each state, the source of each figure, the status of each judgment, a constant reading guide); their doc comments are the descriptions of `/api/v1/openapi.json`, which `utoipa` derives and the server assembles. The description is served without a key, still logged and paced as a keyless request; a revoked key is refused there too. An agent's read of a study writes nothing: an idle lock is left out of the answer, not ended. `NotFound` and `InvalidInput` are refusals of `services`, for both surfaces.
- **Built (epic 7, story 3, 2026-12-21):** `/mcp` is the streamable HTTP service of `rmcp` 3.16.0 (features `server`, `transport-streamable-http-server`; `macros` not needed: the tools are built from `AgentFunction::ALL`, with the descriptions and inputs of the OpenAPI operations), routed behind the same gate. It runs without sessions (`legacy_session_mode` off, `NeverSessionManager`, answers in JSON): each HTTP request passes the gate, which reads the key in the database, so a key revoked during a conversation fails at its next request. Every HTTP request counts in the pace; the log holds one line per tool call (the tool's name, and the refusal code of a tool error although its HTTP status is 200) and one per refused request, none for `initialize`, `notifications/initialized` or `tools/list` when served (lead's decision, reading "each request" of E07-REQ-17 as each function called). The gate reads the JSON-RPC body (256 KiB at most) to name the tool. A refusal of the services is a tool error (`isError`, text `{code, params, message}` with the English sentence of the catalogue); a refusal of the gate (key, origin, pace) stays an HTTP answer. The `initialize` result carries the instructions: what the tools do, "an agent proposes and members decide", "a candidate carries no figure", and the "never" section of the rules text. `rmcp`'s `Host` check is off (the gate checks `Origin` against the public address). `/.well-known/*` answers `not_found`, so that a client looking for OAuth does not read the web page.

- **Built (epic 7, story 4, 2026-12-22):** two functions join `AgentFunction::ALL`: `propose_candidate` (`POST /api/v1/proposals/candidates`, the first write of the agent surface; its input schema is the request body, `additionalProperties: false`) and `list_my_proposals` (`GET /api/v1/proposals`). Every function now refuses an input it does not name, so a figure beside a candidate is refused, never stripped. A candidate holds a symbol (`checked_ticker`), a company name (≤ 200 characters), a text (≤ 4,000) and 1 to 10 http(s) links (≤ 2,000 each, no user or password, stored as `url` serialises them); control and bidi characters are refused. `candidate_proposals` and `proposal_decisions` are history (INV-4); the proposal and its line in `agent_requests` are written in one transaction, and the gate adds no second line (a `Recorded` marker of the response, or of the MCP tool outcome). 50 open proposals for each key and one open proposal of a symbol for each key, under an advisory lock of the key. Accepting and rejecting are `/app/proposals/{id}/acceptance` and `/rejection` (permission `DecideProposals`, studies level, never open to agents); the primary key of the decision makes the first decision win, and the second gets `already_decided` with the first author. Accepting follows the symbol as « Watch » does, without a study and without an EODHD request.
- **Built (epic 7, story 5, 2026-12-22):** `propose_judgment` (`POST /api/v1/proposals/judgments`) joins `AgentFunction::ALL`: a value for one of the eight numeric judgments, with the study, the revision the agent read (`study_version`), the currency of a per-share value (optional inputs leave `required`), a text and 0 to 10 links. The value passes the page's `number()` and a stricter range by judgment; the rationale, the forecast-low option and the years left out are refused. `judgment_proposals` (with the value of the judgment in that revision) and `judgment_decisions` are history (INV-4); the proposal and its log line are one transaction, as for a candidate. The 50 open proposals of a key count candidates and judgment values together; one open value per key, study and judgment. Accepting goes through `enter` under the lock (`POST /app/studies/{id}/judgment-proposals/{proposal}/acceptance`, `EditStudies` and `DecideProposals`): `store.add_entry` writes the revision and the accepted decision (pointing at it) in one transaction, so the first decision wins and the revision is the member's entry, with target `judgment:<field>` and no AI mark; the history reads the key's name by a join. A value equal to the one in use records the decision without a revision. Rejecting is the generic `/app/proposals/{id}/rejection`, without the lock; the generic acceptance answers `no_lock` for a judgment value. The poll of the lock carries the ids of the open proposals of the study, so open pages see them come and go. No agent function writes outside `agent_requests`, `candidate_proposals` and `judgment_proposals` (whole-database digest test, with a fixed-seed run of random proposals).

### AD-16 — Codes in the server, sentences in the catalogue
- **Binds:** all
- **Prevents:** French text fixed in code, and wording that differs between screen, PDF and e-mail.
- **Rule:** `services`, alerts and history store a code with parameters. One Fluent catalogue in English and French serves web, PDF and e-mail.
- **Rule:** CI fails on a missing key, different parameters or advice wording in either language (INV-8). Member and agent texts are never translated.

### AD-17 — Secrets stay outside the database
- **Binds:** club installation, automatic data, warnings and reviews
- **Prevents:** keys in backups and logs (INV-9).
- **Rule:** The server reads the database passwords from the environment or Docker secrets. An administrator types the SMTP password on the e-mail page and the EODHD key on the data provider page (owner, 2026-12-17). The server keeps each in a file of its private volume. Screens show only that a secret is set.
- **Rule:** `ingestion` removes the request address from errors and logs, because EODHD's key is part of it.

### AD-18 — Backup before migration
- **Binds:** club installation and every later schema change
- **Prevents:** an upgrade without a way back.
- **Rule:** The server takes a `pg_dump` backup each night and before each migration. A failed backup stops the migration.
- **Rule:** CI restores a backup on an empty database at every release.

### AD-19 — The desktop application is deleted first
- **Binds:** method rules, shared studies
- **Prevents:** work spent to keep unused code compiling while `contract` changes.
- **Rule:** A tag marks the last version with the desktop application. The first story of method rules then deletes `app`, `persistence`, `mcp` and `paths`.
- **Rule:** Later epics read the tagged code as a source for logic and test cases. They copy what they need into `services`.
- **Why:** the owner never used the desktop application (owner, 2026-12-16).

### AD-20 — The server speaks HTTP, the proxy adds HTTPS
- **Binds:** club installation, local AI agents
- **Prevents:** certificate handling in the software, and a sign-in that fails on plain HTTP.
- **Rule:** The server listens in HTTP only. HTTPS belongs to the infrastructure, through a reverse proxy such as Traefik (owner, 2026-12-16).
- **Rule:** A public address setting tells the server whether members arrive by `http` or `https`. The session cookie is marked `Secure` only for `https`.
- **Rule:** The server reads forwarded headers only from the proxy addresses in its settings.
- **Why:** browsers refuse a `Secure` cookie on plain HTTP. The owner's network uses Traefik in HTTP, because `home.arpa` gets no public certificate.

## Consistency conventions

| Concern | Convention |
|---|---|
| Names | English in code, tables and API; plural `snake_case` tables; `snake_case` JSON |
| Identifiers | UUID version 7; securities by provider symbol, such as `NESN.SW`, plus an internal identifier |
| Dates | Sessions and periods are dates without time; events are UTC instants; display uses the installation's time zone |
| Decimals | Strings in JSON, with a separate currency code; locale formatting at display |
| Errors | `{ "code", "params" }`; no sentence and no technical detail |
| Repeated commands | A command key sent by the client makes a repeated trade or deposit harmless. Built (epic 5, story 1): `portfolio_commands` keeps each key with its member, its command and what it recorded; the key is read after the permission and before any check, so a repeat gets the first answer; another member's or command's key is refused (`command_key_used`) |
| Page updates | Polling every 10 seconds for the lock and new data; no WebSocket |
| Logs | Structured, to standard output, with a request or run identifier; no amounts, keys or e-mail addresses |
| Settings | Group settings in the database; secrets and network settings in the environment |
| Method | Every result names its method version; a change of rule needs a new version and updated golden cases |

## Stack

Versions read on the official registries on 2026-12-16. They have not been built together; club installation confirms and pins them.

| Name | Version |
|---|---|
| Rust | 1.100 |
| axum, tower-http | 0.8.9, 0.7.1 |
| sqlx | 0.9.1 |
| rustls with aws-lc-rs | 0.23.49 |
| rust_decimal, jiff | 1.43.0, 1.1.1 |
| lettre (SMTP) | 0.11.26 |
| argon2 (passwords) | 0.6.0 |
| fluent-bundle | 0.16.0 |
| rmcp (MCP) | 3.16.0 (epic 7, story 3); 3.9.0 in the desktop application |
| utoipa (API description) | 6.0.0 |
| PostgreSQL | 18.7, supported until November 2030 |
| SvelteKit, Svelte, adapter-static | 3.5.3, 5.61.1, 4.0.1 |
| Vite, Tailwind CSS, TypeScript | 8.4.4, 4.3.5, 6 (SvelteKit does not accept 7.0) |
| Playwright, Vitest | 1.66.0, 5.1.2 |
| Node.js (build only) | 26 LTS |

PostgreSQL 19 exists, but only as its first release. Kesh uses older major versions of SvelteKit and Vite, so its frontend code is a guide and not a drop-in.

## Structural seed and operations

```text
crates/  core  contract  ingestion  report      moved from today's crates
         store  services  server                 new
web/                                             SvelteKit, static build
locales/ en  fr                                  Fluent catalogue
docs/manual/                                     LaTeX sources, English, in the style of the Kesh manuals
docker/                                          image and compose files
```

| Subject | Choice |
|---|---|
| Deployment | One image with server and static web files; one PostgreSQL container with a volume; non-root user |
| Network | HTTP on one port, behind the group's reverse proxy; published on `127.0.0.1` by default, never on the internet (INV-11). The administrator manual says that plain HTTP sends passwords unencrypted |
| Environments | Local development, CI, and the group's installation; no hosted staging |
| Scheduled run | Once a night, after the US close, in the installation's time zone `[ASSUMPTION]` |
| Backup | Nightly and before migration, to a mounted folder, 30 kept `[ASSUMPTION]`; at most one day of entries can be lost |
| Cost | About 2 calls a night for each security and 10 for its statements. With 50 securities and weekly statements: about 1,200 calls a week, for a limit of 100,000 a day |
| Health | `/health` checks the database; the update log shows the last run; the weekly summary always goes out and so reveals a broken mailer |
| CI | Format, Clippy, tests with PostgreSQL, golden and determinism tests, cargo-deny, web checks, catalogue checks, one Playwright path, image build |
| Release | A version tag runs the full CI, starts the image, restores a backup, publishes to Docker Hub and attaches the manuals. A pre-release never moves `latest` |

```mermaid
erDiagram
  SECURITY ||--o{ FACT : has
  SECURITY ||--o{ SPLIT : has
  SECURITY ||--o{ STUDY : "is studied in"
  STUDY ||--o{ STUDY_REVISION : keeps
  STUDY ||--o| STUDY_LOCK : "may hold"
  STUDY_REVISION }o--o{ FACT : accepts
  STUDY_REVISION ||--o| VALIDATION : "may have"
  MEMBER ||--o{ STUDY_REVISION : writes
  MEMBER ||--o{ PORTFOLIO_EVENT : records
  MEMBER ||--o{ AGENT_KEY : owns
  SECURITY |o--o{ PORTFOLIO_EVENT : concerns
  RUN ||--o{ FACT : "brings in"
  SECURITY |o--o{ ALERT_EVENT : raises
  QUICK_REVIEW ||--o{ ALERT_EVENT : groups
  DIGEST }o--o{ ALERT_EVENT : lists
  AGENT_KEY ||--o{ PROPOSAL : submits
  SECURITY ||--o{ PROPOSAL : concerns
```

## Contract index

| Contract | Status | Owning epic | Path |
|---|---|---|---|
| Method inputs and results, with facts apart | to write | method rules | `contract` crate |
| Golden cases | exist; to update | method rules | `core/tests` and golden files |
| Roles, permissions, message catalogue | to write | club installation | `services`, `locales/` |
| Study revision format | to write | shared studies | `contract` crate |
| Facts and nightly run | to write | automatic data | `store` |
| Portfolio events | to write | shared portfolio | `contract` crate |
| Alert codes | to write | warnings and reviews | `contract` crate |
| `/api/v1` and MCP functions | to write | local AI agents | generated OpenAPI file |

## Capability map

| Epic | Lives in | Governed by |
|---|---|---|
| Method rules | `core`, `contract`, `ingestion` | AD-2, AD-3, AD-4, AD-6, AD-10, AD-11, AD-19 |
| Club installation | `server`, `store`, `docker`, `docs/manual` | AD-1, AD-14, AD-15, AD-16, AD-17, AD-18, AD-20 |
| Shared studies | `services`, `web`, `report` | AD-5, AD-6, AD-8, AD-9, AD-19 |
| Automatic data | `server` scheduler, `ingestion`, `services` | AD-3, AD-4, AD-5, AD-7, AD-11, AD-12 |
| Shared portfolio | `services`, `core`, `web` | AD-7, AD-9, AD-10, AD-11, AD-12 |
| Warnings and reviews | `services`, mail | AD-5, AD-12, AD-13, AD-16, AD-17 |
| Local AI agents | `server`, `services` | AD-6, AD-14, AD-15, AD-20 |

## Explicitly deferred decisions

| Decision | Owner | Revisit when |
|---|---|---|
| Pass or fail limits for "to check" interim periods | method rules | the epic is refined |
| Which changes count as an abnormal year excluded by a member | shared studies | the epic is refined |
| Whether a dividend adjusts a trailing stop | shared portfolio | the epic is refined |
| Second data provider for Japan, Hong Kong, Singapore or India | none yet | the owner wants to follow such a security |
| OAuth and connectors reached from the internet | none; out of scope | the owner accepts internet exposure |

## Open questions

None blocks the next epic.
