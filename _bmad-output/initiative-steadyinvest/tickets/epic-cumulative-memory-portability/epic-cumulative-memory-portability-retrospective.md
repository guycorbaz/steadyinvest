---
epic: epic-cumulative-memory-portability
date: 2026-06-30
---

# Epic 5 Retrospective — Cumulative memory & portability (P1)

**Date:** 2026-06-30 · **Facilitator:** Amelia (Dev) · **Project Lead:** Guy
**Epic status:** ✅ COMPLETE 6/6 · **Retrospective:** done

| | |
|---|---|
| Stories | 5.1 reopen & confront vs reality · 5.2 export/import a single study · 5.3 export/import the whole journal · 5.4 restore from backup · 5.5 journal location + recent + lock + sync-safety · 5.6 faithful greyscale PDF export |
| FRs delivered | FR50 (confront, ADD13) · FR59 (single export) · FR60 (journal export) · FR61 (restore) · FR66 (location) · FR63 (DB location) · FR52 (PDF) · ADD7/8 (sync-safety) |
| Migrations | **1** — v4→v5 (5.1 `price_history` cache table + unique index). 5.2/5.3/5.4/5.5/5.6 = **zero** schema change. `contract::SCHEMA_VERSION` unchanged all epic |
| New dependencies | `sha2` edge only (5.2/5.3, no new package) · `rfd` + `async-std` (+5 packages, 5.5) · `pdf-writer` (+`ryu`, 5.6) — every one license/advisory-checked, `deny.toml` untouched |
| Review | 3-layer adversarial (Blind / Edge / Acceptance) on **every** story — a real bug caught each time, incl. **1 CRITICAL** (5.4 self-restore data-loss) |
| Gates | workspace **596 tests** · fmt/clippy -D/deny green · `core::ssg` fingerprint/golden/determinism untouched throughout |
| Open issues (Epic-5-born) | #63 (export newer-schema msg) · #65 (older-file version arbitration → done in 5.4) · #67 (un-checkpointed -wal) · #70 (cross-provider ticker symbols) · #72 (confront close-date = session date) · #74 (PDF multi-page headers / long ticker) |
| Commits (merged to `main`) | 5.2 PR#64 `8dc0e27` · 5.3 PR#66 `354f1b5` · 5.4 PR#68 `93b4054` · 5.5 PR#69 `d6805bb` · 5.1 PR#73 `584c0da` · 5.6 PR#75 `b01629a` (+ 7-4 Twelve Data PR#71 `9e056c2`, pulled forward to resolve D2) |

## 1. What went well

1. **De-risking the seam first (D5) paid off exactly as planned.** Story 5.2 built the versioned envelope — `contract::export::StudyExport` = data-contract JSON + `schema_version` + SHA-256 integrity hash + a per-study version gate — and 5.3 reused it **verbatim** to scale to the whole journal (`JournalSnapshot`/`JournalExport` reusing `sha256_hex`), then 5.4 leaned on the same integrity discipline for restore. One integrity contract, exercised before the stories that built on it, three stories deep.
2. **The 3-layer adversarial review caught a real bug on every story — including the epic's only CRITICAL.** 5.4's `restore` had a **self-restore data-loss bug**: `fs::copy(p, p)` truncates the file to zero, so restoring a journal onto itself would wipe it — caught by the review, fixed with a same-path guard + an atomic temp-then-rename swap + TOCTOU re-validation. 5.1's review caught a **design-level desync** (a price-cache write bumping `logical_version` would break export-identity = exported-content). 5.5 took 12 patches incl. WAL-in-a-sync-folder. None were caught by the green test suites.
3. **The provider decision (D2/C2) — open since Epic 3 — was finally resolved cleanly.** Guy chose to **add Twelve Data** rather than pay EODHD; the price adapter (story 7-4, pulled forward from Epic 7) shipped and unblocked 5.1's confront cache, giving price **redundancy** without a paid plan. The long-standing gate is closed; both providers are live.
4. **The method stayed frozen; the schema barely moved.** `core::ssg` fingerprint/golden/determinism re-diffed clean across all six stories. The whole epic needed **one** migration (v4→v5 for the `price_history` cache); everything else was additive at the `app`/`persistence`/`report` layer. `contract::SCHEMA_VERSION` never changed.
5. **The "single construction path" invariant was *strengthened* under pressure.** 5.6 relocated `build_frame` from `app` into `report::form` (re-exported by `app`) so the live form and the PDF share **one** construction — drift became *structurally impossible*, stronger than the pin test it replaced. An architectural cleanup delivered as a side-effect of a feature.
6. **Dependency hygiene under `cargo deny` turned a trap into a clean pivot.** 5.6's PDF backend: printpdf 0.7 tripped a `lopdf` parse-advisory (unreachable — we only write) and 0.9 pulled a heavy tree; the gate steered the choice to `pdf-writer` (write-only, 4 tiny leaves, deny-green) with **no advisory exception**. Every new dep this epic was checked; `deny.toml` was never edited.
7. **Read-only and identity discipline held.** Confront (5.1) is strictly read-only of journal identity; the price cache is the *only* writer that doesn't bump `logical_version` (it's excluded from the export snapshot). Backup/restore operates on the raw `.db`, never the JSON envelope. Each boundary was deliberate and reviewed.

## 2. What was challenging

1. **On-display GO/NO-GO accrues *again* — the perceptual-verification debt is structural.** D1's batch (3.3–3.6 + 4.1–4.7) was cleared on 2026-06-29, but 5.1–5.6 immediately added a **new wave**: the confront overlay, four path-based Réglages panels (5.2/5.3/5.4/5.5), the **rfd native picker whose live dialog is UNVERIFIED** (the sandbox has no `xdg-desktop-portal`), and the PDF (eyeballed via a rasterized demo, but not the in-app action). The debt re-accumulates every epic.
2. **The native file picker (5.5) cannot be verified headless.** `rfd` + `xdg-portal` needs a desktop portal the CI/sandbox lacks; the dialog is exercised only by construction. A genuine gap that only Guy's display can close.
3. **The surprise class shifted from schema-FKs to filesystem/IO semantics.** Epic 4's mid-dev surprise was an FK (D3). Epic 5's CRITICAL + several HIGHs were all **path/IO semantics**: self-aliasing copy (5.4), atomicity of the swap (5.4), TOCTOU between validate and confirm (5.4), and `-wal` files in a sync folder (5.5). D3's "read the schema first" was the right instinct aimed at the wrong surface.
4. **The deferred-issue backlog rotted further and grew.** D4's five (#48/#49/#58/#60/#61) are *still* open, and Epic 5 added six more (#63/#65/#67/#70/#72/#74). The list is now growing faster than it is triaged — the same human-gated slippage as C1/D1, applied to product calls.
5. **Path-based UI as a stopgap created minor rework.** 5.2/5.3/5.4 shipped path-field controls "until the native picker (5.5)"; 5.5 then landed the picker and re-homed backups. Sequencing the picker earlier would have avoided the interim shape — though it kept the earlier stories unblocked, which was the right call under the dependency.

## 3. Follow-through on Epic-4 action items (D1–D5)

| # | Action | Status | Evidence |
|---|--------|--------|----------|
| D1 | Hard gate: walk the batched on-display GO/NO-GO 3.3–3.6 + 4.1–4.7 | ✅ **Cleared, then re-accrued** | Guy approved the batch 2026-06-29 (unblocked Epic-5 UI). But 5.1–5.6 added a new unwalked wave (confront overlay, 4 Réglages panels, the unverified rfd dialog, the PDF) → carried as **E1** |
| D2 | Decide EODHD paid-plan vs alternate provider | ✅ **Resolved** | Guy chose Twelve Data; the 7-4 price adapter shipped (PR#71) and unblocked 5.1. Both providers live |
| D3 | Read-the-schema-first before a persistence change | ✅ **Held (schema) / superseded** | Only 5.1 touched schema (clean v4→v5, no FK surprise). But the surprise *moved* to filesystem/IO semantics (5.4/5.5) → generalized as **E3** |
| D4 | Triage the product-decision backlog (#48/#49/#58/#60/#61) | ❌ **Not done — worse** | All five still open; Epic 5 added six more (#63/#65/#67/#70/#72/#74) → carried + widened as **E2** |
| D5 | Open Epic 5 with its riskiest seam de-risked first (export/import contract + integrity hash) | ✅ **Done, and it paid off** | 5.2 built the envelope + SHA-256 + version gate first; 5.3 reused it verbatim, 5.4 leaned on it — exactly the intended sequence |

**Read:** the *technical* commitments (D2, D3-as-aimed, D5) landed — and D5 in particular demonstrably de-risked three stories. The two that slipped are again the **human-gated** ones: **D1** (on-display) was cleared once but the class re-accrues every epic, and **D4** (product backlog) has now slipped across two retros and is growing. The Epic-4 lesson stands, reinforced: *a human-gated item that isn't a standing per-epic gate will slip.*

## 4. Action items (next-epic preparation)

| # | Action | Owner | Type | Success criterion |
|---|--------|-------|------|-------------------|
| **E1** | **Standing per-epic hard gate: walk the Epic-5 on-display batch on a real display** — confront overlay (5.1), the export/import/restore/location Réglages panels (5.2–5.5), the **rfd native picker live dialog** (5.5, unverified headless), and the in-app "Exporter PDF" action (5.6). Any gap → a filed issue. Make the on-display walk a recurring gate, not a per-epic rediscovery. | Guy | Verification (gate) | Each behaviour visually confirmed or its gap filed; **blocking** the next UI epic |
| **E2** | **Triage the deferred-issue backlog before the next epic — now 11 open** (#48/#49/#58/#60/#61 + #63/#65/#67/#70/#72/#74). Decide or explicitly schedule each. This has slipped across two retros; treat it as a gate, not an action item. | Guy | Product / Cleanup | Each issue decided or scheduled; backlog stops growing un-triaged |
| **E3** | **Generalize the "read-first" checklist from schema to I/O semantics:** before any filesystem/path operation, enumerate self-aliasing, atomicity (temp+rename), TOCTOU, and sync-folder (`-wal`) effects — the 5.4/5.5 surprise class. | Murat (Test) / Amelia (Dev) | Process | The checklist names the I/O class; no path-semantics surprise forces a mid-dev redesign next epic |
| **E4** | **Decide the next epic: Epic 6 (P2 — multi-portfolio, multi-currency, transaction ledger, dividends, FX, full risk overlay) vs continue Epic 7 (P3 — comparison, health review, screening, reports; 7-4 already done).** Epic 6 is heavier (multi-currency/FX consolidation) and its story-level detail is still outline-only. | Guy / Winston (Arch) | Planning | Next epic chosen; if Epic 6, refine its story-level detail before dev |
| **E5** | **Verify the two live paths that the sandbox can't:** the rfd native picker (5.5) and a live provider fetch on **both** EODHD and Twelve Data (7-4) with Guy's keys. | Guy | Verification | Both confirmed on Guy's display, or gaps filed |

## 5. Next epic preview — Epic 6 [P2] (or continue Epic 7 [P3])

**Epic 6 — Multi-portfolio, multi-currency & full risk overlay** (story detail still outline-only in `epics.md`):
- 6.1 multiple portfolios (one per bank/account, FR37) · 6.2 multi-currency holdings (FR38) · 6.3 buy/sell ledger with partial sells + weighted-avg cost basis (FR39) · 6.4 dividends gross/net per withholding (FR41) · 6.5 dated/source-aware FX at consolidation (FR28) · 6.6 capital-at-risk per currency → bank → global (FR44) · 6.7 concentration check + diversify-by-size table (FR45) · 6.8 replacement-candidate surfacing on a sell (FR48) · 6.9 provider fallback chain + rate-limit batching (FR26/27).

**Dependencies / readiness:** the v1 DDL already pre-provisions `portfolios`/`holdings`/`transactions`/`fx_rates` (the Epic-4 finding) — so Epic 6, like Epic 4, should be **typed CRUD + UI on existing tables**, not new tables. The `fx_rates` table has been inert since v1 and now becomes load-bearing (6.2/6.5). The single-reference-currency decision (4.3) is explicitly the thing 6.2/6.5 generalize. The neutral risk overlay (`core::risk`) extends to per-currency/per-bank aggregation (6.6).

**Alternatively, continue Epic 7 [P3]** (comparison / health review / screening / other-form PDFs) — 7-4 (Twelve Data adapter) is already done, and 5.6's `report` crate + the relocated `report::form` construction are the natural foundation for 7.1/7.2/7.5's faithful exports.

## 6. Readiness assessment

| Dimension | Status |
|---|---|
| Story completion | ✅ 6/6 done, all 3-layer-reviewed + merged |
| Tests / gates | ✅ 596 workspace, fmt/clippy -D/deny green, `core::ssg` intact |
| Schema / migrations | ✅ one migration (v4→v5 price_history), forward-migration proven (NFR-R3); `SCHEMA_VERSION` unchanged |
| Dependencies | ✅ `rfd`/`async-std`, `pdf-writer`, `sha2` edge — all deny-green; `deny.toml` untouched |
| Provider | ✅ **D2 resolved** — EODHD + Twelve Data both live (live fetch needs Guy's keys → E5) |
| On-display verification | ⚠️ **new Epic-5 batch (E1)** — confront overlay, 4 Réglages panels, the rfd dialog, the PDF action not yet walked |
| Native picker (rfd) | ⚠️ **unverified headless (E5)** — needs a desktop portal Guy's machine has |
| Product-decision backlog | ⚠️ **11 open, growing (E2)** — #48/#49/#58/#60/#61 + #63/#65/#67/#70/#72/#74 |

**Verdict:** Epic 5 delivered its core value — *a portable, durable journal: a study or the whole journal exports/imports with a versioned, integrity-checked envelope; a backup restores safely; the journal lives where the user chooses, sync-safe and single-instance-locked; a past judgment confronts the actual trajectory; and a study prints as a faithful neutral PDF* — fully reviewed (incl. a CRITICAL data-loss catch) and method-frozen. The two long-standing gates from Epic 4 are now **D2 ✅ resolved** and **D1 cleared-but-re-accruing**. The standing risks into the next epic are **E1 (on-display batch)** and **E2 (the now-11-deep product backlog)**.

## 7. Key takeaways

1. **De-risk the seam first, and it pays off downstream** — the 5.2 export envelope (schema_version + integrity hash + version gate) was reused verbatim by 5.3 and leaned on by 5.4. D5 was the highest-leverage action item of the epic.
2. **3-layer review keeps earning its place** — it caught a CRITICAL data-loss bug (5.4 self-restore) and a design-level identity desync (5.1) that green tests could not. Keep it the default on every story.
3. **The surprise class moves; generalize the read-first habit** — Epic 4 it was schema FKs, Epic 5 it was filesystem/IO semantics (self-alias, atomicity, TOCTOU, `-wal`). Read the *whole* failure surface first, not just the schema (E3).
4. **A human-gated item that isn't a standing gate re-accrues every epic** — on-display GO/NO-GO (D1) and the product backlog (D4) both slipped again. Make them recurring per-epic gates (E1/E2), not one-off action items.
5. **Let the dependency gate steer the dependency choice** — `cargo deny` turned a security-advisory trap (printpdf/lopdf) into a clean pivot (pdf-writer) with no exception. The gate is a design input, not just a check.
6. **A feature can leave the architecture cleaner than it found it** — 5.6 relocated the construction path to `report` and made form-vs-PDF drift structurally impossible. Watch for these dividends and take them.
