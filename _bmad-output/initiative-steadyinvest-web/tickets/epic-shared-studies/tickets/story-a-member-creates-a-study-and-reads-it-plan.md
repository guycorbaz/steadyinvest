---
title: "A member creates a study and reads it"
type: feature
ticket: 2
created: '2026-12-18'
status: built
baseline_revision: 'e792cb018c46b9377ff145b25d6cf681b1402435'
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

**Traces:** E03-REQ-16, E03-REQ-17, E03-REQ-18, E03-REQ-19, E03-REQ-20, E03-REQ-21, E03-REQ-22, E03-REQ-23, E03-REQ-24, E03-REQ-25, E03-REQ-26, E03-REQ-27, E03-REQ-28, E03-REQ-29, E03-REQ-30; INV-2, INV-4, INV-5, INV-8; leftovers of 3.1: E03-REQ-12 (studied securities on the watchlist), E03-REQ-15 (removal leaves the study unchanged)

**Problem:** A fetched company has facts and a watchlist line, but no study: nobody can read its SSG form.

**Approach:** A studies member creates one study per security, from the stored facts of a fetch or empty. Its first revision records the fact revisions it uses. The server builds the engine frame from those facts with the latest price and trailing EPS (`report::form::build_frame`), and returns the header and sections 1 to 5 with display-rounded figures; the page renders the form for reading, foldable per member, in the member's number format.

## Boundaries & Constraints

**Always:** INV-2 (Accepted facts), INV-4 (Nothing erased), INV-5 (Exact amounts), INV-8 (Neutral wording). Studies, revisions and the facts a revision uses are history (INSERT/SELECT only); only the fold state is changeable. SQL in `store` only; rights in `services`; every figure from `core` on the server, sent as decimal strings (AD-10); every text in both catalogues; refusals are codes.

**Never:** call the real EODHD service in a test; build entry, tags or the lock (3.3, 3.4), the verdict bar, zone names, proposed projection (3.5), charts (3.6), validation (3.7), notes or history (3.8), parking new facts (epic-automatic-data), FX conversion of statements.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-16 | Second creation | Study of NESN.SW exists | The existing study's id; no second row (unique security) | — |
| E03-REQ-17, E03-REQ-25 | Create after fetch | Fetched NESN.SW | Revision 1 names every yearly fact revision it uses; cells filled | Never fetched → `unknown_security` |
| E03-REQ-18 | Partial fetch | A year without dividend | Cell marked missing; study created | — |
| E03-REQ-19 | Empty study | Ticker, currency | Study with no fact; form with "—" | Bad currency → `invalid_currency` |
| E03-REQ-26 | Fetch again | Sales changed, new price | Study keeps the earlier sales revision; price and trailing EPS follow | — |
| E03-REQ-27 | Refresh price | Studies member | One paced `/eod` request; new price fact and date | Provider reasons of 3.1 |
| E03-REQ-28 | Golden cases | Each golden loaded as a study | Server outputs equal the engine on the same inputs | — |
| E03-REQ-30 | Two currencies | Quote GBP, statements USD | Header names both | — |
| E03-REQ-12, E03-REQ-15 | Watchlist | Studied security, then removed | Listed, then hidden with a record; study unchanged | — |
| Levels | Read-only member | Create, refresh | `not_allowed`; reading allowed | — |

</frozen-after-approval>

## Code Map

- `crates/store/migrations/0005_studies.sql` (new) -- `studies` (unique security), `study_revisions`, `study_revision_facts`, `study_folds` (changeable), `members.number_format`, `facts.member_id`, `security_profiles.listing_subunit`.
- `crates/store/src/{securities.rs,studies.rs,rights.rs,accounts.rs}` -- `record_fetch` gains the member; watchlist query adds studied securities; studies use cases; `CHANGEABLE` gets `study_folds`.
- `crates/ingestion/src/{adapters/eodhd.rs,fetch.rs}` -- one-request close (`/eod` from a date) for "Refresh price".
- `crates/services/src/{studies.rs,form.rs,access.rs,accounts.rs,provider.rs}` -- create/open/list/refresh/fold, frame via `report::form::build_frame`, form JSON rounded with `core::rounding`; `EditStudies` permission; number format.
- `crates/server/src/{routes.rs,answers.rs,settings.rs,main.rs}`, `tests/http.rs` -- routes, codes, `STEADYINVEST_EODHD_ADDRESS` (tests only).
- `web/src/lib/{commands.ts,text.svelte.ts}`, `web/src/routes/studies/...`, `account`, `+layout.svelte`, `locales/*/app.ftl`, `web/tests/*`, `docker/test-image.sh` (a static stand-in for EODHD).

## Tasks & Acceptance

**Execution:**
- [x] `store` -- migration 0005, studies store, watchlist with studied securities, fold upsert, number format; store tests (rights list).
- [x] `ingestion` -- `fetch_close` with one request; unit test.
- [x] `services` -- studies use cases, form JSON, permissions; tests: create/partial/empty/one per security/fetch again/refresh counting requests/golden cases/two currencies/restart/watchlist/levels.
- [x] `server` -- routes `/studies`, `/studies/{id}`, `/studies/{id}/price`, `/studies/{id}/folds`, `/number-format`; levels test.
- [x] `web` -- Studies list, New study, Study page (header, sections 1–5 foldable with summaries, lettered columns, source marks, cell details), number format in My account; catalogue EN/FR; unit and browser tests; image test with a static EODHD stand-in.

**Acceptance Criteria:**
- WHEN the server restarts, the study shall be present and unchanged.
- The browser shall calculate no financial value: figures arrive as strings and only their separators change.

## Implementation Notes

- Implemented directly in this session (no implementation subagent), commits per layer on `feat/create-and-read-study`.
- A year shows when any pinned fact falls in it: the price bars of the year under way make a row with prices only, its statement cells "missing" (E03-REQ-18). The service tests expect it.
- The golden test loads each of the 11 golden cases as a study (facts, judgment, quarterly changes) and checks that the server's figures equal the engine's, then `golden::check`.
- Refresh price records a new `price` fact with the member; the fold state is the only changeable study table (`study_folds`, in `CHANGEABLE`).
- Number format replaces the language-based separators everywhere `amount()` is used (watchlist price included); dates on the study page are dd.mm.yyyy.
- Cell names for screen readers: the value, then "(figure year, source)" in a hidden span, so the visible text starts the name (axe `label-content-name-mismatch`).
- The image test starts a `caddy:2` file server as `eodhd` on the compose network, serving `docker/eodhd-stand-in/` (synthetic answers for a company that does not exist), and sets `STEADYINVEST_EODHD_ADDRESS` from the start; the server logs a warning when that setting is used.
- The user manual has sections Number format and Studies.

## Plan Change Log

## Review Triage Log

Lens `quick` (one context-free reviewer, 7 findings):

| # | Finding | Verdict | Route | Evidence / handling |
|---|---------|---------|-------|---------------------|
| 1 | Refresh of an empty study on a hundredths venue (VOD.LSE) stores pence as GBP | medium | patch | `listing_subunit` is None without a profile; now refused before the fetch (`UnknownSecurity`), test `a_price_in_hundredths_needs_a_fetch_first` |
| 2 | An empty study inserts a `securities` row, so a never-fetched security can be followed | low | rejected | A studied security is listed anyway (E03-REQ-12); following it adds a line already shown; guarding needs a new branch |
| 3 | Empty study then fetch in another currency: price dropped silently, no two-currency notice | medium | defer | Which currency wins is an owner decision; recorded in deferred-work.md for story 3.3 |
| 4 | A removal before the study hides a newly studied security | medium | patch | Watchlist and `watch` now list a study created after the latest event; store test `a_study_created_after_a_removal_lists_the_security_again` |
| 5 | A refused fold save leaves the page in a state the server did not keep | low | patch | `toggle` restores the previous state on refusal |
| 6 | `study-line-too-few-years` not pluralised | low | patch | Plural selector in both catalogues |
| 7 | `add_study_revision` public write without a rights check, tests only | low | patch | Behind the `testing` feature |

## Design Notes

- Facts used: a revision pins the yearly facts (sales, eps, high/low price, dividend, pre-tax profit, book value) by fact id. Price and trailing EPS are never pinned: the latest by session date or period.
- Cells come from the pinned facts, all in the quote currency for the engine (the desktop behaviour: statements in another currency pass unconverted); the header names both currencies and says the figures are not converted.
- Section 4 shows the four zone bounds as numbers; zone names wait for 3.5 (their wording exception).
- Refresh price: `/eod` from 14 days before today, last close as traded (AD-11), hundredths converted with the profile's `listing_subunit`; split checks belong to epic-automatic-data.

## Verification

**Commands:**
- `CARGO_TARGET_DIR=/home/gcorbaz/devel/steadyinvest/target cargo test --workspace --locked` -- all pass
- `cargo fmt --all --check`; `cargo clippy --all-targets --all-features --locked -- -D warnings` -- clean
- `cd web && npm run check && npm test` -- pass
- `docker build -q -f docker/Dockerfile -t gcorbaz/steadyinvest:e3s2 . && STEADYINVEST_PORT=18232 docker/test-image.sh e3s2` -- "All checks passed"

**Verification record (2026-12-18, after the review patches):**
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` -- clean
- `cargo test --workspace --locked` -- all pass (store 6 securities tests, services 9 studies tests incl. the 11 golden cases)
- `npm run check`, `npm test` -- 0 warnings, 6 tests pass
- `docker build … e3s2 && STEADYINVEST_PORT=18232 docker/test-image.sh e3s2` -- "All checks passed" (studies browser test against the EODHD stand-in); image removed

**Independent review of PR #314 (lead session), handled on the same branch:**
- Watchlist line listed by a study after a removal named the remover and the removal date: now the creator of the study and its date (`CASE` on the latest record); services test `a_study_after_a_removal_lists_the_security_under_its_creator`.
- Section 2 average row: the year count is shown per column.
- `aria-controls` of a section title points to a container that stays when folded.
- E03-REQ-24: services test `a_cell_lists_its_earlier_revisions` (revision 2 with revision 1 listed: value, author, date).
- Browser test: the stand-in serves a later session to "Refresh price" (Caddyfile routes `/eod` with `from` to `refresh/`); the test checks the new price and date.
- Decision for story 3.3 (lead session, owner's mandate): when a later fetch brings a currency other than the one typed on an empty study, the provider's currency wins and the page says so. Recorded in deferred-work.md; not built here.
