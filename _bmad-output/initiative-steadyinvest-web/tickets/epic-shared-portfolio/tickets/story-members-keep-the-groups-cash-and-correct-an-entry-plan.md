---
title: "Members keep the group's cash in bank accounts, and correct an entry without erasing it"
type: feature
ticket: '1'
created: '2026-12-22'
status: in-review
baseline_revision: '53a2f77'
route: full
route_source: auto
risk: high
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
---

## Intent

**Traces:** E05-REQ-01 to 25, 41, 90; INV-4, INV-5, INV-8, INV-13, INV-14.

**Problem:** the group has no place for its cash: no bank account, no deposit, no way to correct an
entry without erasing it.

**Approach:** four history tables (migration 0024), one lock of the portfolio for every change, a
command key per change, the cash computed on reading from the entries that no reversal took back;
a « Portefeuille » page for every member, forms for the studies level on wide screens only; the
rates phase reads the currencies of the bank accounts in every run.

## Boundaries & Constraints

**Always:** nothing erased (reversal names the entry and its author, once, unique constraint);
exact decimals as strings; the permission first, then the command key, then the checks; neutral
words in both languages (catalogue test); no agent function names `ReadPortfolio` or
`RecordTrades`, both closed to agents.

**Never:** buys, sells, holdings (S2), opening balances (S3), values beyond the cash (S4),
dividends and fees (S5); an entry form on a phone; a key reading the portfolio.

## Decisions taken without an owner (conservative, recorded in the PR)

- A correction's replacement keeps the kind of the entry it corrects (`entry_kind_differs`).
- A reversal is neither corrected nor cancelled (`unknown_entry`); a replacement is, in its turn.
- The negative-cash mark gives the first day below zero and the day the cash came back, if it did.
- With one open member, the server also names that member when a deposit names none.
- A rename to the name in use adds no record; the earlier names of another account are free.
- Every run that reads rates, a selection or one security included, reads the bank accounts'
  currencies (E05-REQ-41 read literally).
- Cash in CHF is rounded half up to the cent per account; the total adds the rounded values.

## Code Map

- `crates/store/migrations/0024_portfolio.sql`, `crates/store/src/portfolio.rs` (new);
  `rights.rs` (job blind to the portfolio but `bank_accounts`).
- `crates/services/src/portfolio.rs` (new), `access.rs` (`ReadPortfolio`), `lib.rs` (refusals),
  `updates.rs` (currencies of the bank accounts), `agents.rs` (test over `AgentFunction::ALL`).
- `crates/server/src/routes.rs` (`/app/portfolio…`), `answers.rs`.
- `web/src/routes/portfolio/+page.svelte` (new), `+layout.svelte`, `lib/commands.ts`,
  `lib/glossary.ts`, `locales/{en,fr}/app.ftl`, `docs/manual/glossary.tex` (generated).
- Tests: `crates/services/tests/portfolio.rs`, `crates/server/tests/portfolio.rs`,
  `crates/server/tests/http.rs`, `crates/store/tests/rights.rs`,
  `web/tests/browser/portfolio.test.ts`, `docker/test-image.sh` with
  `docker/eodhd-stand-in/refresh/eod/JPYCHF.FOREX`.
- Docs: user and administrator manuals, screens document, arch spine.

## Tasks & Acceptance

- [x] store — migration, writes under one lock, reads, rights.
- [x] services — checks, commands with keys, page values, rates of the accounts.
- [x] server — routes and refusal codes.
- [x] web — page, bar, catalogue, help and glossary.
- [x] tests — every row of the verification table; the replay with a fixed seed.
- [x] docs — manuals, screens, spine.

**Acceptance Criteria:** the requirements and verification table of the story; the page at
1280 px and 390 px, EN and FR, without sideways scrolling.
