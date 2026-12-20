---
title: "A new split suspends its security until a member decides"
type: feature
ticket: 2
created: '2026-12-20'
status: built
baseline_revision: '91a24162ae503e46bbb9e4fcfa93551d3246fdf1'
route: full
route_source: pinned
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

**Traces:** E04-REQ-22, E04-REQ-23, E04-REQ-24, E04-REQ-25, E04-REQ-26, E04-REQ-27, E04-REQ-28, E04-REQ-29, E04-REQ-30, E04-REQ-31, E04-REQ-32; INV-1, INV-4, INV-6, INV-8

**Problem:** A new share split looks like a price fall, and a member's fetch rebases the yearly highs and lows with every entry of the split feed, which also holds spin-offs and small share dividends.

**Approach:** Each run reads the split feed of each security. A new entry waits for a member, suspends the price alerts, hatches the verdict, refuses validation and holds the statements. Only splits stored as history or confirmed rebase prices. A studies member may reject an entry.

## Boundaries & Constraints

**Always:** INV-1 (Judgments are human), INV-4 (Nothing erased), INV-6 (Unconfirmed split), INV-8 (Neutral wording). Closes stay as traded; nothing is rescaled while a split waits. A decision goes through the application role, never the job's.

**Never:** confirming or rescaling (story 8); the statements phase itself (story 6); alerts (epic 6); a timer (story 3); a request to the real EODHD.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E04-REQ-22, 23 | New entry | The feed gains 2:1 | One split request a security; entry waits with date, ratio, date first seen | Failed request: cause in the log, prices go on |
| E04-REQ-24 | First fetch | Three old splits | Three history entries, none waits | — |
| E04-REQ-25 | Small ratios | 1.036 and 1.005 | Both wait | — |
| E04-REQ-26 | Member's fetch | History, waiting and rejected splits | Only history rebases the yearly highs and lows | Unreadable feed: refused as before |
| E04-REQ-27 | Statements phase | One security with a waiting split | It is left out, the others are fetched | — |
| E04-REQ-28, INV-6 | State | Split waiting | `services` answers "suspended" with the split | — |
| E04-REQ-29, 30 | Pages | Split waiting | The sentence on three pages; verdict hatched, the split as reason | — |
| E04-REQ-31 | Validate | Split waiting | Refused, `validation_blocked` with the split | — |
| E04-REQ-32 | Reject | Studies member | Member and date recorded; suspension ends; nothing rescaled | Not waiting any more: `no_waiting_split` |
| Levels, AD-7 | Read-only member; job role | Reject | Refused | `not_allowed`; PostgreSQL 42501 |
| E04-REQ-23 | Same again | Same date and ratio, also written 4:2 | Nothing is recorded | — |
| E04-REQ-23 | Corrected | Same date, other ratio | The corrected entry waits in place of the earlier one | — |
| E04-REQ-32 | Rejected, still in the feed | Next run, member's fetch | It does not wait again | — |
| E04-REQ-24, INV-4 | Upgrade | Filled database, highs and lows rebased before | Splits before the first fetch become history; the next fetch changes no high or low | — |

</frozen-after-approval>

## Code Map

- `crates/services/src/updates.rs` -- `Phase`, `Work::update`, `each_security`; the places of the splits and statements phases.
- `crates/store/src/{updates.rs,securities.rs,rights.rs}`, `migrations/0010_runs.sql` -- `JobStore`, `record_fetch`, the empty `splits` table.
- `crates/ingestion/src/adapters/{eodhd.rs,common.rs}`, `fetch.rs` -- `/splits`, `map_split_history`, `rebase_price`, `fetch_canonical`.
- `crates/services/src/{provider.rs,studies.rs,validation.rs,form.rs}` -- the member's fetch, the view of a study, the blockers, its JSON.
- `crates/server/src/{routes.rs,answers.rs}`, `tests/http.rs` -- routes, codes, list of commands by level.
- `web/src/routes/{watchlist,provider,studies/[id]}`, `web/src/lib/{commands,verdict}.ts`, `locales/*/app.ftl`, `docker/`.

## Tasks & Acceptance

**Execution:**
- [x] A -- six leftovers of the review of PR #326, with their tests.
- [x] B `web/src/routes/studies/[id]/editing.svelte.ts` -- the lock, the poll and the save queue out of the page; no change of behaviour.
- [x] `crates/store` -- migration `0011_waiting_splits.sql`, `splits.rs`; rights of both roles; migration test.
- [x] `crates/ingestion` -- the split feed on its own; a fetch that rebases with the splits given to it.
- [x] `crates/services`, `crates/server` -- phase, suspension, rejection, blocker, JSON.
- [x] `web`, `locales`, `docs/manual`, `docker` -- the three pages, texts, manuals, browser test.

**Acceptance Criteria:**
- WHEN a security fails in two phases of a run, the log shall count it once.

## Implementation Notes

## Plan Change Log

## Review Triage Log

Quick review, 2026-12-20, one reviewer.

| Finding | Verdict | Route | Evidence |
|---|---|---|---|
| `preview` drops the waiting split from the verdict while a line is dragged | medium | patch | `view_at(…, false)` read no split; now `Reading::Preview` reads it, test in `services/tests/splits.rs` |
| A rejection announced as done when the session had ended | medium | patch | `Editing.attempt` gives `null` for `not_signed_in`; the answer alone now says it, browser test |
| Figures typed before a split dated before the first fetch stay on the old shares, unmarked | low | patch (text) | True; E04-REQ-24 makes that split history. Comment, design note and manual corrected |
| The manuals promise that no figure is rescaled, a member's fetch may bring restated per-share figures | medium | patch (text) | True; outside E04-REQ-27, which names the statements phase. Manuals and design note corrected |
| A member's fetch rebases the latest close by a split dated after the last bar | low | defer | Present before this change (`latest_eod_close_rebased`, a decision of the desktop version) |

Second pass, 2026-12-20: two independent reviews of the pull request at `bda7cac`, with the rules of the lead.

| Finding | Verdict | Route | Evidence |
|---|---|---|---|
| A split dated before the first fetch is history although the typed figures, or the first feed, came before it | high | patch | R1: `split_feeds`, `first_figure`, cases in `store/tests/splits.rs` and `services/tests/splits.rs` |
| An entry that leaves the feed stays in silent use; moved to another date, it could rebase twice | high | patch | R2: `split_listings`, `judge`; withdrawn and moved, in both test files |
| A split dated in the future suspends at once | medium | patch | R3: `Announced`, refusal `announced_split` |
| A price is stored although the split feed failed | medium | patch | R4: `securities_done`; 401, 402, 429, 403, 500 on the feed; « Refresh price » reads the feed first |
| The migration test repeated the computation of the code | medium | patch | The earlier facts now come from `ingestion`'s own mapping |
| The dialog invites to reject a genuine split | medium | patch (text) | Dialog and user manual, both languages |
| The ratio ignores the number format | low | patch | `splitNames`, unit test with the format « space » |
| A closed dialog hides a refusal; one answer closes another question | medium | patch | `WaitingSplits.svelte`, browser test |
| The focus is lost after a rejection; the message may be out of view | medium | patch | The message takes the focus, in the sticky block of the study |
| The warning is part of the row header of the watchlist | low | patch | A row of its own |
| An open study does not learn of a split | medium | patch | `open_splits` in the lock state, `#followSplits` |

## Design Notes

Choices made without a human (lead's mandate); the report names them.

- **What an entry is.** A security, a date and a ratio compared by value (4:2 is 2:1). The same entry again records nothing. Another ratio for the same date is a new revision that takes the place of the earlier one, and waits. A decision belongs to the date and the ratio: a rejected entry that stays in the feed, or comes back after a correction was withdrawn, does not wait again.
- **History** is what the first feed recorded for a security lists, dated before the first figure held for it: the earliest fact, typed or fetched, or its study (second review, R1). Every other entry waits.
- **Existing installations** need no data migration: the same rule holds at their first recorded feed. A split dated after their first figure waits, although a later fetch of the earlier version may have used it: the next fetch then gives those highs and lows back as EODHD serves them, under a hatched verdict.
- **The stored splits rebase, not the feed:** an entry that leaves the feed waits as no longer listed, and is used until a member decides (R2). Listed again, it needs no decision any more. A rejection given while it was not listed ends when it is listed again. Announced and withdrawn before its day, it never applied and is not shown.
- **A confirmed ratio stays in use** until a member confirms its correction (read here, written by story 8).
- **A split dated in the future** is announced and suspends from its date on (R3); a member's fetch is no longer refused because of it.
- **New and old shares are stored apart,** not their quotient: 1:3 has no exact decimal.
- **An old split that appears late in the feed** waits (R1).
- **No price without its split feed (R4):** the prices phase asks only for the securities whose feed this run read. Three answers 403 in a row stop the run in either phase; the securities that a stopped phase leaves out bear its cause.
- **« Refresh price »** sends two requests, admitted together by the budget, within the 25 s a member waits: 10 s of the first pause and 1 s between them at worst, plus the answers. The feed is recorded even when the price then fails.
- **« Updated » asks for a result of the prices** and no failure in any phase.
- **The PDF** says the verdict provisional with the same reason: it would else contradict the page.
- **The statements phase** has its choice of securities and its test; its requests come with story 6.
- **« Reject » is on the watchlist and the study.** « Data provider » links there. A phone and a read-only member read the sentence without the button.
- **A member's fetch during the wait** stores the statement figures as EODHD gives them, maybe restated already: E04-REQ-27 holds the statements of a run only. The verdict is hatched and the validation refused meanwhile; the user manual says it.
- **Accepted limit:** a split recorded in the few milliseconds between the check and the write of a validation does not refuse it; the verdict is hatched at the next read all the same.
- **Rejecting needs no lock** of the study: it changes no study. The page asks first, because nothing takes a rejection back.

## Verification

**Commands:**
- `cargo fmt --all --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all --locked` -- clean
- `cd web && npm run check && npm test` -- pass
- CI of the pull request, with the image test -- green
