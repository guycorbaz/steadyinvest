# R1 - Software architect

V = verified in code or at a URL. I = inferred. Nothing was compiled or run. Paths are relative to the steadyinvest repository unless prefixed `kesh/`.

## 1. Main conclusions

1. **Keep the calculation half, replace the shell.** `core`, `contract`, `ingestion`, `report` survive; `persistence`, the Slint UI and its wiring do not.
2. **The main design problem is not the UI: it is that market facts live inside the judgment.** `Judgment` holds `current_price` and `ttm_eps` (V: `contract/src/study.rs`). On the desktop, a price refresh rewrites the study (V: `app/src/state/refresh.rs`, `apply_holding_price` -> `mutate_study`). With a nightly job this would collide with study locks, add a full history snapshot per study per day, and make "judgments never change automatically" impossible to prove. Separate them before writing the schema.
3. **Take Kesh's chain and patterns, not its code base.** It is MariaDB, multi-company, about 276,000 lines of Rust and 212,000 of frontend (V: `wc`).

## 2. Reuse, crate by crate

Production lines exclude inline test modules (V, my count; approximate).

| Crate | Prod. lines | Decision |
|---|---:|---|
| core | 5,600 | Keep unchanged, with its golden, property and determinism tests (4,900 lines in `tests/`) |
| contract | 1,700 | Keep; move price and TTM EPS out of the stored judgment; drop `journal_id` |
| ingestion | 2,300 | Keep; add raw daily bars, splits as data, symbol search. Twelve Data stays unwired |
| report | 6,800 | Keep: writes PDF bytes, no UI dependency |
| persistence | 7,400 | Rewrite for PostgreSQL. Its 9,200 lines of tests become the behaviour checklist |
| app/state | 10,900 | **Extract** (section 3) |
| app/viewmodel | 7,000 | Mostly extract. Only 4 of 17 files import generated Slint types (`engine`, `form`, `chart`, `studies`; 2,800 lines) |
| app/wiring | 12,400 | Delete |
| `.slint` | 13,200 | Delete |
| mcp | 1,700 | Keep tool definitions, DTOs, messages; replace storage access and transport |
| paths, keychain, config file | about 1,000 | Delete; settings go to the database |

About 16,000 lines stay almost as they are, 20,000 are adapted, 34,000 are replaced or deleted. The web UI is the largest new piece; I give no size.

## 3. Extracting the logic from `app`

`app/src/state` has no Slint reference (V: grep), but three couplings: an open SQLite `Journal` owned by `JournalState`, 122 `Result<_, String>` signatures, and 269 French `MSG_*` constants (V). Target:

- `services`: use cases, async, one transaction per command, caller identity as an argument.
- `store`: the only crate with SQL.
- `server`: HTTP, jobs, mail, MCP; thin adapters over `services`.
- `web`: SvelteKit static build.

Rules:
- **Pure function first**: `(Study, command, clock) -> (Study, events)`. `decided_study` already nearly has this shape.
- Errors become typed codes with parameters; French text moves to the web catalogue. **The banned-verb and neutrality tests (`app/src/posture.rs`) must move with it**, or the method's neutral wording loses its guard.
- The browser never calculates. The API sends each exact decimal as a string plus its display text, already rounded by `core::rounding`.
- Port `state/tests.rs` (332 tests) area by area.
- Remove `app` from the workspace once studies work on the web, after tagging it.

## 4. PostgreSQL data model

Principles:
1. **Three kinds of data, three owners.** Market facts: written by the job. Judgments: written only by a user command. Derived results: recomputed, except verdicts frozen at validation.
2. **Exact decimals.** `NUMERIC` without scale for prices, quantities, amounts and rates, mapped to `rust_decimal`; float columns forbidden by a schema test, as today. Arithmetic stays in `core`.
3. **Append-only by permission, not by convention**: the application role has no UPDATE or DELETE on history tables.
4. **Provenance on every fact**: provider, fetched at, session date, method version, response digest.

Tables:
- `securities`, `price_bars` (**raw** close, unique per security/session/provider, corrections as new revisions), `splits`, `fundamentals_snapshots` (normalized JSONB plus digest), `fx_rates`, `fetch_runs`, `fetch_results`.
- `studies` (header, `version`), `study_revisions` (append-only: full JSONB payload, `schema_version`, author, reason), `verdict_freezes`, `study_locks`.
- `portfolios`, `holdings`, `transactions` (author; corrections by reversing entry).
- `proposals`, `alert_events`, `digests`, `users`, `sessions`, `api_tokens`, `settings`, `audit_log`.

The study payload stays JSONB: it is read and replayed whole.

**Hash consequence**: `inputs_hash` includes `current_price` (V: `core/src/verdict/digest.rs`) and will change daily. To tell a price move from a changed study, add a second digest without market facts in `services`; leave the method's digest alone.

## 5. Scheduled job, separate from judgments

One background task in the server process, claiming a row in `fetch_runs` under an advisory lock.

1. Fetch bars and splits daily, fundamentals weekly or after an expected result date; write facts only. **The job has no function that writes a study revision**: enforce with a separate database role, and test it.
2. Evaluate alerts from the stored facts and the **last validated** forecast band (`FrozenVerdict.zones` exists, V), not from a study being edited.
3. Send the digest from `alert_events`. Events are raised on state changes only.

Fundamentals never enter a study silently. The study shows "new data available", the editor sees the differences and applies them. Manual and validated values still win (V: `contract/src/cell.rs`).

Three traps:
- **Splits.** A fetched price is put in today's shares (V: `eodhd.rs`), while judged EPS and validated cells stay in old shares. A 2-for-1 split would therefore look like a fall into the buy zone and a reached stop. The present check only fires at a factor of 3 (V: `engine.rs`, `current_price_out_of_scale`), and the ledger has no split event (V: `core/src/risk/ledger.rs`). Rule: a new split suspends that security's alerts until a user confirms a proposed rescaling.
- **Trailing stop.** Replay the up-only ratchet over all closes since it was set, so a day the server was down loses nothing.
- **Time zone.** Day logic uses the machine's zone (`DayZone::Local`, V: `report/src/price_age.rs`) and a container is normally UTC. Make the zone an explicit setting.

A fetched price currently counts as fresh because "the owner asked for the fetch" (V: comment in `report/src/form.rs`). That reason disappears with automation; the NAIC specialist should restate the rule.

Cost is small: price 1 call, splits 1, fundamentals 10, screener 5, search 1; paid plans start at 100,000 calls a day, the free plan has 20 (V: https://eodhd.com/financial-apis/api-limits). Owner's plan unknown.

## 6. Locks, access, secrets

**Lock: confirm, with a server guarantee.** One `study_locks` row: study, user, browser-tab token, last activity. Every write must present the token **and** the expected study version; both are checked in the write transaction. Only real input counts as activity; release after 15 minutes idle (setting). Edits save field by field, so an administrator lifting a lock loses nothing already entered. Lifting is logged. Accepting a proposal needs the lock; the job never does.

**Sign-in.** Argon2id passwords and random session tokens, hashed in the database, in an HttpOnly cookie, with CSRF protection. **Do not copy Kesh's JWT plus refresh tokens**: its own comment says `active` is checked only at login (V: `kesh/.../middleware/auth.rs`). A lookup per request revokes at once.

**Roles.** Three ordered roles, checked through named permissions in `services`, so web and MCP share the rule. Recording trades is its own permission, given to "studies" by default.

**Secrets.** Provider key and SMTP password come from the environment or Docker secrets, never the database: otherwise every backup contains them. Screens show "configured" and a test button. HTTPS through a reverse proxy.

## 7. Remote MCP

- Same server, `POST /mcp`, using `rmcp`, already a dependency; it offers a streamable HTTP server feature (V: https://docs.rs/crate/rmcp/latest/features). Reuse the order of checks of Kesh's hand-written server, not its 3,600 lines.
- **Personal token per user**, hashed, revocable, expiring, scopes `read` and `propose`. No accept scope exists, so "AI never accepts" holds by construction. A token never exceeds its user's role. `mcp/tests/closure.rs` forbids HTTP crates today; replace it with a test listing the allowed service functions.
- Claude Code accepts a fixed bearer header (V: https://code.claude.com/docs/en/mcp). **claude.ai and Desktop custom connectors must be reachable from the public internet** (search summary of https://support.claude.com/en/articles/11175166; page not read directly). This conflicts with "not exposed". Recommendation: LAN or VPN with Claude Code; no OAuth until the owner asks for connectors.

## 8. Operations

**Backup.** Nightly `pg_dump` custom format to a mounted folder, with retention, and one before each migration; a failed backup stops the migration. Kesh does this (V: `pre_upgrade_backup.rs`), but with its own archive format; I would not write one. Restore is a documented command, not a web button, and CI restores a dump at every release.

**CI.** Keep format, clippy, tests, determinism hash, cargo-deny. Add PostgreSQL tests, web checks, image build and a Playwright smoke test. Stop cancelling runs on `main`.

**Release.** Reuse `kesh/.github/workflows/release.yml`: tag, build, start the image, check `/health`, push, pre-releases do not move `latest`. Two changes: run full CI on the tag, and **build the LaTeX PDFs and attach them**. Kesh's workflow does not (V); its PDFs are a manual release step. Run the container as a non-root user. Pin one PostgreSQL major version: 18 (supported to 2030, V: https://www.postgresql.org/support/versioning/), not 19, released last month.

## 9. Suggestions challenged

- **Accept**: axum + sqlx + SvelteKit (Rust reuse decides the backend; the grid and draggable charts need client code); member shares later; AI cannot accept (enforced by missing scope); remote MCP after 1.0.
- **Accept with a change**: the lock (plus token and version check); trades by "studies" (separate permission).
- **Challenge**: the first version is too large as one step. Deliver in slices.

## 10. Ranked proposals and order of delivery

1. Separate market facts from judgments in `contract`; write down split and price freshness rules.
2. Walking skeleton: sign-in, roles, one table, image, release, backup **and restore**, first manual PDF.
3. Studies: extraction, grid, judgments, verdict, lock, history, PDF. Remove `app`.
4. Daily prices and fundamentals job, with run status visible.
5. Portfolio: transactions, stops, currencies, reviews.
6. Alerts and digest. **Version 1.0.**
7. MCP read, then propose; candidate search last.

Each slice is a pre-release with its manual chapter.

**I would not do**: microservices, a job queue, event sourcing, multi-group support, calculations in SQL or the browser, SQLite alongside PostgreSQL, OAuth now, or a fork of Kesh.

## 11. Questions

**Product/UX**
1. Is "new data available, apply" acceptable, or must unvalidated cells update by themselves?
2. Which screens are required for 1.0?
3. When a lock expires, what should the person returning see?

**NAIC method**
1. May an automatic price feed a full verdict with no human confirmation? After how many days is it stale?
2. After a split, which judged values may be rescaled mechanically, and must the study be validated again?
3. Should zone alerts use the last validated band only? What if a study was never validated?
4. Which event makes a study stale: new annual results, a quarter, or elapsed time?

**Portfolio and risk**
1. Does the trailing stop follow closes or intraday highs, and does a dividend adjust it?
2. Is one shared portfolio one cash account, or several bank accounts within it?
3. Which corporate actions are needed in 1.0: split, spin-off, merger, ticker change?
