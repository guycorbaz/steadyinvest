---
epic: epic-watchlist-single-portfolio-risk
date: 2026-06-29
---

# Epic 4 Retrospective — Watchlist & single-portfolio risk (P1)

**Date:** 2026-06-29 · **Facilitator:** Amelia (Dev) · **Project Lead:** Guy
**Epic status:** ✅ COMPLETE 7/7 · **Retrospective:** done

| | |
|---|---|
| Stories | 4.1 watchlist · 4.2 neutral buy-zone alerts · 4.3 holdings register + reference currency · 4.4 manual price refresh & per-holding zones · 4.5 trailing stop (ratchet-up) · 4.6 simple capital-at-risk · 4.7 neutral sell/stop triggers |
| FRs delivered | FR34, FR35, FR36, FR40, FR42, FR43, FR46, FR47, FR63 (currency) |
| Migrations | 3 — v1→v2 (4.1 `watchlist_items.study_id`), v2→v3 (4.5 `holdings.trailing_stop_level`), v3→v4 (4.7 `transactions.kind`/`rationale` + `holdings.sold_at`) — all narrow ALTERs on the Epic-1 harness |
| Review | 3-layer adversarial (Blind / Edge / Acceptance) on **every** story — a real bug caught each time |
| Gates | workspace 522 tests · fmt/clippy -D/deny green · `core::ssg` fingerprint/golden/determinism untouched throughout |
| Open product/UX issues | #48 (below-band buy-zone alert), #49 (free-text currency), #58 (4.5 stop-draft Slint binding), #60 (qty/price overflow panic), #61 (`0 %` shown when no stop) |
| Commits (merged to `main`) | 4.1 `c7736ce` · 4.2 `477b0cf` · 4.3 `cbd2169` · 4.4 PR#53 · 4.5 PR#57 · 4.6 PR#59 (`949549b`) · 4.7 PR#62 (`bd6103b`) |

## 1. What went well

1. **The pre-provisioned v1 DDL (Story 1.10) + the permanent migration harness (Epic 1) made Epic-4 persistence additive and low-risk.** Holdings/portfolios/transactions/fx_rates/watchlist_items all existed in v1; Epic 4 added typed CRUD + three narrow `ALTER` steps, never new tables. The "fake future step" test pattern shifted cleanly v4→v5 at 4.7. Three migrations, zero drama. C3's de-risk intent was satisfied *by construction* (the harness already existed).
2. **`core::risk` as a decoupled overlay held under pressure.** Ratchet (4.5), capital-at-risk (4.6) and the trigger rule (4.7) all landed as pure `Decimal` functions beside `core::ssg`; the method fingerprint / golden / determinism gates re-diffed clean across all three. "The risk overlay never weighs down the SSG method" — proven, not asserted.
3. **The 3-layer adversarial review caught a real bug on every code-touching story** — 4.2 below-band silence (product decision #48), 4.3 form-reset-on-refusal, 4.4 freshness/symmetry + the free-plan price-only fetch, 4.5 explicit-set reseed + ticker-change-clears-stop, 4.6 locale-aware percent, and **4.7 the non-atomic sell** (a two-transaction record+mark that could orphan a SELL row and allow a double-sell). None were caught by the green test suites. The 4.7 atomicity catch was a genuine data-integrity bug.
4. **The idempotency-guard lesson (Epic-3 C4) was applied proactively, not in review.** `ensure_portfolio` (idempotent singleton), `set_trailing_stop` (normalized for honest no-op), `mark_sold`/`record_sell` (guarded, then folded atomic), `update_holding` (no-op on identical values). The churn class that bit Epic 3 three times largely did not recur.
5. **The FR13 banned-verb posture gate earned its keep again** — it rejected the imperative *"Vendre"* in 4.7 (relabelled to the noun "Enregistrer une vente"), exactly as it caught "Garder" in 3.4.
6. **Product decisions were surfaced early via structured questions** — reference currency (4.3), EODHD plan workaround (4.4), sell-recording scope (4.7) — keeping stories unblocked instead of stalling mid-dev.

## 2. What was challenging

1. **On-display GO/NO-GO residuals piled up again — C1 slipped a second time.** Every UI-visible story (3.3–3.6, then 4.1–4.7) ships a "manual on-display GO/NO-GO — Guy" residual, and the batch has still not been walked on a real display. The drift the Epic-3 retro predicted in plain words ("the perceptual half drifts under momentum") has now *compounded* across two epics (~11 stories). This is the standing #1 risk.
2. **A foreign-key surprise forced a mid-dev redesign in 4.7.** `transactions.holding_id REFERENCES holdings(id)` made a hard delete-on-sell impossible (it would orphan the sell record's FK). The fix — a soft delete via a new `holdings.sold_at` + a `list_holdings` filter — was sound, but it was discovered by a *test failure*, not at design time. Reading the schema (especially FKs/constraints) before designing the persistence change would have caught it up front.
3. **The EODHD paid-plan decision (C2) is still open.** It was engineered-around in 4.4 (a price-only `/eod` fetch that works on the free plan), but live fundamentals validation stays blocked — and Epic 5's "confront" mode depends on a post-decision price-history cache sourced via the same refresh path.
4. **A small product-decision backlog is accumulating** — #48, #49, #58, #60, #61 — UX/product calls only Guy can make, drifting unresolved.

## 3. Follow-through on Epic-3 action items (C1–C6)

| # | Action | Status | Evidence |
|---|--------|--------|----------|
| C1 | Walk batched on-display GO/NO-GO 3.3–3.6 | ❌ **Not done — worse** | 4.1–4.7 added ~7 more residuals; the batch is now 3.3–3.6 + 4.1–4.7, still unwalked |
| C2 | Decide EODHD paid-plan vs alternate | ❌ **Deferred** | Worked around in 4.4 (price-only `/eod`, free plan); live fundamentals still blocked |
| C3 | Open Epic 4 with the schema-migration story | ✅ **Satisfied otherwise** | Story 1.10 pre-provisioned the tables; the Epic-1 harness absorbed 3 narrow ALTERs; "frozen v2.db" never needed (forward-migration tests prove NFR-R3) |
| C4 | Codify the idempotency-guard lesson | ✅ **Applied** | No-op guards added proactively across 4.3/4.5/4.7; churn class largely did not recur |
| C5 | Resolve #47 (validate-empty) | ✅ **Closed** | Fixed in PR #54 |
| C6 | Decide digests (#21) for the portfolio layer | ✅ **Resolved (value-equality)** | Portfolio uses exact-decimal TEXT + value equality; no digests needed. #21 stays open but out-of-scope for the portfolio layer |

**Read:** the *technical* commitments (C3/C4/C5/C6) all landed. The two that slipped (C1, C2) are both **owned by Guy and human-gated** — and C1 has now slipped twice. The lesson: an action item that is purely "Guy does X on his display, sometime" does not survive momentum; it has to be a hard gate.

## 4. Action items (Epic-5 preparation)

| # | Action | Owner | Type | Success criterion |
|---|--------|-------|------|-------------------|
| **D1** | **Hard gate (not an action item): walk the batched on-display GO/NO-GO for 3.3–3.6 + 4.1–4.7 on a real display BEFORE any Epic-5 UI story** — freshness reveal, reconcile, stale degrade, watchlist/buy-zone marker, holdings register, price refresh + zones, trailing-stop display, capital-at-risk header, sell/stop trigger panel. Any visual gap → a filed issue. | Guy | Verification (gate) | Each behaviour visually confirmed or its gap filed; **blocking** Epic-5 UI |
| **D2** | **Decide EODHD paid-plan vs alternate provider BEFORE Epic 5.** Story 5.1 ("confront") needs the post-decision price-history cache (ADD13) sourced via the Epic-3 refresh path; that is not live-validatable with Guy's own data until this is decided. | Guy | Product / De-risk | Provider chosen; the price-history path validatable with real data before 5.1 |
| **D3** | **Read-the-schema-first checklist item:** before designing any persistence change, read the affected tables' DDL — especially FKs/constraints — and design around them (the 4.7 FK surprise). | Murat (Test) / Amelia (Dev) | Process | The checklist names it; no constraint-forced mid-dev redesign in Epic 5 |
| **D4** | **Triage the product-decision backlog** (#48, #49, #58, #60, #61) — decide or explicitly defer each, before they rot. | Guy | Product / Cleanup | Each issue decided or explicitly scheduled |
| **D5** | **Epic 5 opens with its riskiest seam de-risked first** — the versioned export/import contract (data-contract JSON + `schema_version` + integrity hash, round-trip) and the price-history cache shape (ADD13). Sequence the contract/integrity design before the stories that build on it, exactly as Epic 3 opened with the seam spike and Epic 4 leaned on the migration harness. | Winston (Arch) | Technical / De-risk | The export/import contract + integrity gate exercised before 5.2/5.3 build on it |

## 5. Next epic preview — Epic 5: Cumulative memory & portability

Stories: **5.1** reopen & confront a past judgment vs reality (FR50, ADD13 — needs the price-history cache) · **5.2** export/import a single study (FR59, JSON + schema_version + integrity hash) · **5.3** export/import the whole journal · **5.4** restore-from-backup (FR66, version/integrity checks before overwrite) · **5.5** user-selectable journal dir + recent journals + sync-safety (ADD7/8, FR63 DB location) · **5.6** faithful neutral grayscale-safe PDF export.

**Dependencies on Epic 4 / earlier work:** the `contract` crate's serialization + `SCHEMA_VERSION` (export/import), the Epic-3 refresh path (the price-history cache for confront mode), the migration harness (import-with-migration), and the existing sync-safety posture (ADD7/8).

### ⚠️ Significant discovery affecting Epic 5
**The provider decision (D2/C2) directly gates Story 5.1.** Confront mode overlays a recorded projection on the security's *actual trajectory since the decision* — which requires a post-decision price-history cache sourced via the provider. With the free EODHD plan and a fixtures-only workaround, 5.1 cannot be validated against Guy's real data. **Recommendation (accepted by Guy):** decide the provider before Epic 5, and/or sequence Epic 5 to start on the provider-independent stories (5.2/5.3 export/import) while 5.1 waits on the decision. No fundamental re-plan of Epic 5 is needed — the FRs stand.

## 6. Readiness assessment

| Dimension | Status |
|---|---|
| Story completion | ✅ 7/7 done, all 3-layer-reviewed + merged |
| Tests / gates | ✅ 522 workspace, fmt/clippy -D/deny green, `core::ssg` intact |
| Schema / migrations | ✅ v4 forward-migration proven (NFR-R3); `contract::SCHEMA_VERSION` unchanged |
| On-display verification | ⚠️ **batched residual (D1)** — 3.3–3.6 + 4.1–4.7 perceptual checks not yet walked (now a hard gate) |
| Live provider validation | ⚠️ **blocked on the provider decision (D2)** — fundamentals path tested via fixtures only |
| Product-decision backlog | ⚠️ #48/#49/#58/#60/#61 open (D4) |

**Verdict:** Epic 4 delivered its core value — *a neutral, single-portfolio risk overlay that states facts and offers actions but never acts for the user, with the stop taking priority over the Sell zone* — solid, fully reviewed, and method-frozen. The Epic-5 plan stands. The two hard gates before Epic 5 are **D1 (on-display batch)** and **D2 (provider decision)**.

## 7. Key takeaways

1. **Infrastructure built once keeps paying** — the v1 pre-provisioned schema + the Epic-1 migration harness made three Epic-4 migrations boringly safe. Build the harness, append the steps.
2. **Additive-by-construction architecture wins** — a decoupled `core::risk` overlay added trailing stops, capital-at-risk and triggers with zero impact on the frozen SSG method.
3. **3-layer review and headless tests are complementary, not redundant** — the review caught a data-integrity bug (4.7 atomicity) the green tests could not. Keep it the default.
4. **A human-gated action item that isn't a hard gate will slip** — C1 (on-display GO/NO-GO) drifted twice. Epic 5 makes it blocking (D1).
5. **Read the schema before you design the write** — the 4.7 FK surprise turned into a clean soft-delete, but only after a test failure. Codified as D3.
