---
title: "An administrator sets the provider key and a member follows a company"
type: feature
ticket: 1
created: '2026-12-18'
status: built
baseline_revision: '85b1b58cd3bdaf22281d6f13a38a0fe068326d18'
route: full
route_source: auto
risk: high
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-01, E03-REQ-02, E03-REQ-03, E03-REQ-04, E03-REQ-05, E03-REQ-06, E03-REQ-07, E03-REQ-08, E03-REQ-09, E03-REQ-10, E03-REQ-11, E03-REQ-12, E03-REQ-13, E03-REQ-14, E03-REQ-15; INV-4, INV-5, INV-8, INV-9

**Problem:** The web server cannot reach EODHD: there is no key, no stored fact and no watchlist.

**Approach:** An administrator saves the EODHD key on a "Data provider" page; the server keeps it in a file of its private folder (the SMTP password's file code, generalised). A studies member looks up a ticker: the server fetches it through one paced EODHD path, stores each fact append-only with its description, and returns the company. The member follows it on the watchlist, whose line shows the latest price, its date and "—" for the zone.

## Boundaries & Constraints

**Always:** INV-4 (Nothing erased), INV-5 (Exact amounts), INV-8 (Neutral wording), INV-9 (Secrets). Every EODHD request of the server goes through one pacer: one request at a time, the next one at least one second after the end of the previous one. The key is refused unless made of letters, digits, `.`, `-`, `_`; a ticker is refused unless it has an exchange suffix and those characters only, before any request. Errors that reach the browser carry codes only; logged provider details have the key replaced. Rights are checked in `services`; SQL only in `store`; facts, profiles and watchlist records are only added (history tables, no UPDATE/DELETE right).

**Never:** call the real EODHD service in any test; show or return the key; change the SMTP password file or its rules (E02-REQ-22); create studies or a studies table (3.2 owns them); the update time and the run log of the Data provider page (epic-automatic-data); hide held securities (epic-shared-portfolio).

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-01, E03-REQ-02 | Save key | Admin types a key | File `eodhd-key.json` (0600) in the private folder; page says "a key is saved" | Bad characters → `invalid_provider_key` |
| E03-REQ-03, INV-9 | Key outside records | Key saved, a fetch, a failed fetch, a backup | Backup, refusal texts and logs hold neither key nor request address | — |
| E03-REQ-04, E03-REQ-09 | Fetch | Synthetic answer for NESN.SW | Facts stored with security, period or session date, currency, provider, first seen | — |
| E03-REQ-05, E03-REQ-06 | Company first | Look-up then follow | Name, exchange, quote and statement currencies returned; one fundamentals request in total | — |
| E03-REQ-07 | Failed fetch | Unknown ticker; no key; 401; no network | `unknown_ticker`, `no_provider_key`, `provider_refused`, `provider_unreachable`; nothing stored; field keeps the ticker | — |
| E03-REQ-08 | Paced | Two members fetch at once | Requests never overlap; ≥ 1 s between two | Set clock |
| E03-REQ-10, INV-4 | Revision | Second fetch, one value changed | Revision 2 added; revision 1 still readable | — |
| E03-REQ-11, E03-REQ-13 | Follow | Add, then a new `Services` on the same database | Line with price, date, "—" zone, member and date | Not fetched → `unknown_security` |
| E03-REQ-12, E03-REQ-14, E03-REQ-15 | Remove | Remove a listed security | Hidden; a record names the member; facts untouched | — |
| Levels | Read-only member | Fetch, follow, remove; key page for non-admins | `not_allowed`; nothing changes | — |

</frozen-after-approval>

## Code Map

- `crates/services/src/secrets.rs` -- `SmtpSecret`: atomic temp+rename 0600 file write; generalise into `SecretFile` (name, JSON content) used by SMTP and the provider key. Same file name and content for SMTP.
- `crates/services/src/{lib.rs,access.rs,mail.rs}` -- `Services` fields/`Refusal`, `Permission` table + its test, pattern of a settings use case.
- `crates/ingestion/src/adapters/eodhd.rs` + `common.rs::get_json` -- three `get_json` calls per fetch (fundamentals, eod, splits), two for the latest price; `without_url()` already strips addresses. Add the pacer here so every request passes it; read `General.Name`/`General.Exchange`.
- `crates/ingestion/src/fetch.rs` -- `fetch_canonical`, `FetchedFinancials` (`native_currency`, `reported_currencies`, `trailing_eps`, `latest_price`, `latest_session_date`), `min_request_interval("eodhd")` (200 ms → 1 s).
- `crates/store/src/{lib.rs,rights.rs,mail.rs}`, `migrations/` -- new migration 0004; history tables need nothing in `CHANGEABLE`.
- `crates/server/src/{routes.rs,answers.rs}`, `tests/http.rs` -- routes, refusal codes, the levels test that lists every command.
- `web/src/lib/commands.ts`, `web/src/routes/mail/+page.svelte` (pattern), `+layout.svelte` (menu), `locales/{en,fr}/app.ftl`, `web/tests/unit/texts.test.ts`, `web/tests/browser/*`, `docker/test-image.sh`.

## Tasks & Acceptance

**Execution:**
- [x] `crates/ingestion` -- `Pacer` (pure `wait_before` + `PaceClock` trait, tokio default) and `EodhdProvider::with_pacer`; every request through it; company name/exchange and statement currency in `FetchedFinancials`; tests with a set clock.
- [x] `crates/store` -- migration `0004_securities.sql` (`securities`, `security_profiles`, `facts`, `watchlist_events`), `securities.rs` (record a fetch under an advisory lock adding revisions only on change; watchlist read/follow/remove); store tests.
- [x] `crates/services` -- `SecretFile` generalisation; `provider.rs` (key state/save, look-up, follow, remove, watchlist, error mapping with key redaction); permissions; tests with a local mock EODHD and synthetic answers.
- [x] `crates/server` -- routes `/provider`, `/securities/fetch`, `/watchlist`, `/watchlist/remove`; refusal codes; http levels test.
- [x] `web` -- Data provider page, Watchlist page, menu, commands, catalogue EN/FR; browser test (key page; no-key look-up keeps the ticker) wired into `docker/test-image.sh` with dump/log checks for the key.

**Acceptance Criteria:**
- WHEN the server restarts, the watchlist and the key state shall be as before.
- WHEN a fetch request is dropped mid-way, the pacer shall still count its end for the next pause.

## Implementation Notes

- Implemented directly in the session that planned it (no implementation subagent): the investigation was already in hand, and the lead's build rules (one cargo at a time, shared target folder, no real EODHD) had to hold.
- `ingestion::pace`: `Pacer` holds one tokio mutex for the whole request and records its end on drop (a request cut by a time limit still counts). `wait_before` is the pure decision. `EodhdProvider::with_pacer`; every `get_json` of the adapter passes `self.get`. `min_request_interval("eodhd")` now 1 s.
- `FetchedFinancials` gained `company` (`General.Name`, `General.Exchange`) and `statement_currency` (latest year with a statement amount).
- `store` migration 0004: `securities`, `security_profiles`, `facts`, `watchlist_events`, all history (no right in `CHANGEABLE`); sqlx feature `rust_decimal` for NUMERIC. A fetch takes `pg_advisory_xact_lock(7305815, hashtext(symbol))` (FOR UPDATE would need the UPDATE right). The backup test that blocked the last migration now reads the table from the last migration file. New test: no float column (AD-10).
- `services::secrets::SecretFile` is the generalised file (temp + rename, 0600); `SmtpSecret` keeps its file name and content; `ProviderKey` writes `eodhd-key.json`. `one_mail_change` became `one_secret_change`.
- Permissions: `ReadStudies` (read-only), `FollowSecurities` (studies), `ManageProvider` (administrator).
- `Services::new` installs the rustls crypto provider: the server makes HTTPS requests with reqwest now.
- The log test lives in its own file (`tests/provider_key.rs`): a thread-local tracing subscriber misses events when other tests of the same process register the call sites first.
- Manuals: a Data provider section (administrator) and a Watchlist section (user); backup and restore texts name the key.
- Open for 3.2 (the ticket tree refuses a note on a ticket with a plan): the watchlist lists followed securities only; 3.2 adds studied securities whose latest record is not a removal (E03-REQ-12) and tests that removing one leaves its study unchanged (E03-REQ-15).

## Plan Change Log

## Review Triage Log

Pass 1 (quick lens, one context-free reviewer): 7 findings — high 0, medium 2, low 2, false 2, maybe-false 0, rejected-by-reading 1. No intent_gap or bad_plan; 4 patches, no defer.

| # | Finding | Verdict | Route | Evidence / action |
|---|---------|---------|-------|-------------------|
| 1 | `provider_state` swallows an unreadable key file as "no key" | false | reject | The e-mail page does the same on purpose (`mail_state`: "The page opens even when the file cannot be read. Saving then gives the reason."); saving or fetching gives `private_folder`. |
| 2 | Invalid JSON in the key file reads as "no key" | low | reject | Only a hand-edited file reaches it; typing the key again repairs it, as for SMTP. A new refusal code is more than a direct correction. |
| 3 | A fetch queued behind another can pass the 30 s request limit and end in a bare 408 | medium | patch | `look_up` now stops at 25 s with `provider_unreachable`; the pacer still counts the cut request (drop guard, tested in `pace`). |
| 4 | Watchlist price shown raw beside locale-formatted dates (checklist §4) | medium | patch | `amount()` in `text.svelte.ts` changes separators only, no float (AD-10); unit test `amount.test.ts`. The member's own format stays with 3.2 (E03-REQ-29). |
| 5 | Normalize errors could log amounts | false | reject | `NormalizeError`'s Display names a year only (`core/src/normalize/types.rs:238`). |
| 6 | A 404 on the split history is told as "unknown ticker" | low | patch | `refusal()` keeps `UnknownTicker` for a direct 404 only; unit test `each_failure_gets_its_own_reason`. |
| 7 | A second member following a listed security leaves no record | low | reject | E03-REQ-11 records the member who adds the security; when it is already listed nothing is added and the line keeps its first author. The removal (E03-REQ-14) is recorded. Written as a design note. |

Image test of pass 1 also failed on `members.test.ts`: the menu now holds Watchlist and Data provider. Test expectation updated (patch).

## Design Notes

- Facts: one row per (security, kind, period, revision); `period` is the fiscal year label for yearly facts, the session date for the price, `start/end` for the trailing EPS. Statement facts take the year's statement currency, price facts the quote currency. An absent value stores nothing.
- Watchlist: a security is listed when its latest watchlist record is "follow". 3.2 adds studied securities (note left on the ticket).
- Following a security that is already listed adds no record: the line keeps the member who added it (review finding 7).
- Failed-fetch codes: `invalid_ticker`, `unknown_ticker`, `no_provider_key`, `provider_refused` (param `reason`: `key`, `plan`, `limit`), `provider_unreachable`, `provider_answer`.

## Verification

**Record (2026-12-18, at 5fc56e8):** `cargo fmt --check`, `cargo clippy --all-targets --all-features --locked -D warnings` clean; `cargo test --workspace --locked` all pass (new: ingestion `pace` 3, store `securities` 3 and rights, services `provider` 8 + unit 4, `provider_key` 1, server `http` 11); `npm run check` 0 errors, `npm test` 5 pass; image test `docker/test-image.sh` "All checks passed" with the new `provider` browser test and the key checks on the database copy, the key file (600:10001) and the logs. First image run failed on the menu expectation of `members.test.ts` (fixed). No real EODHD request in any test; the owner step (real key, NESN.SW) is left to the lead session.

**Owner step (2026-12-18, lead session, real key on a throwaway installation):** NESN.SW fetched in about 4 s (Nestle S.A., SW, CHF/CHF, price 84.5 CHF of 2026-12-17, 222 facts), followed, the line survives a restart; the key is absent from the pg_dump, the logs and the nightly backup file.

**Independent review of PR #313 (lead session):** no important defect; three minor ones fixed on the branch — a fetch that waits in line past the 25 s limit now says `provider_busy` instead of `provider_unreachable` (per-fetch flag `ingestion::watch_departures`, tested on a set clock); the watchlist clears an old success message before a new look-up; the header cell above the Remove buttons is a `th` with a hidden label.


**Commands:**
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target cargo test --workspace` -- all pass (PostgreSQL at 55432)
- `cargo fmt --all --check` and `cargo clippy --all-targets --all-features -- -D warnings` -- clean
- `cd web && npm run check && npm test` -- pass
- `docker build ... && STEADYINVEST_PORT=18231 docker/test-image.sh e3s1` -- "All checks passed"
