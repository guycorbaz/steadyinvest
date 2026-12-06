---
epic: epic-proven-ssg-core-data-foundation
date: 2026-06-12
---

# Epic 1 Retrospective — Proven SSG core & data foundation (headless)

**Date:** 2026-06-12
**Facilitator:** Amelia (Developer)
**Participants:** Guy (Project Lead), Amelia (Developer), John (Product Manager), Winston (System Architect), Murat (Test Architect), Mary (Business Analyst)
**Mode:** Autonomous (#YOLO) — decisions synthesized from sprint status, story records, dev notes and review records.

---

## 1. Epic Summary & Metrics

| Metric | Value |
|--------|-------|
| Stories completed | 11 / 11 (100%) |
| Spikes | 3 / 3 GO (grid+paste, draggable judgment line, exact-decimal CAGR) |
| Test suite growth | 2 tests (1.1) → 26 green suites across workspace (1.11): ~186 core + 42 persistence + contract proptests |
| Review outcome | Every story Approved; 0 Critical / 0 High findings across all reviews; all Medium/Low findings fixed in-review |
| GitHub issues filed | #12–#17 (method/persistence/verdict interpretations), #14 (Epic 2 contract gap) |
| Pinned gates established | method fingerprint `f79e3c11…`, determinism hash `eb45e761…`, Spike-C digest, golden gate (11 fixtures), frozen corpus `v1.db`, pinned JSON snapshot |
| Production incidents | 0 (headless epic, no production exposure) |
| Previous retrospective | None — this is the project's first |

Epic 1 closed exactly as scoped: a deterministic, exact-decimal SSG engine, trustworthy by construction, with the journal foundation and both trust invariants (2a compiler-gated `FullVerdict`, 2b mutation rail) in place. The epic is headless by design; the FR9 "verify engine" UI and all rendering are Epic 2.

---

## 2. What Went Well

### 2.1 The exact-decimal, no-float architecture is validated end to end
Spike C measured `rust_decimal` fractional `powd` error at ≤ 1e-27 (18 orders of magnitude inside the asserted 1e-9 bound); integer-power projections are exact. Spike B measured judgment-line drag recompute at 40–60 µs typical (235 µs max) — the <100 ms budget has ~3 orders of headroom, **in exact Decimal, not floats**. There is no performance excuse to ever leave the exact decision chain. The "Slint-only, no egui/web" decision is locked by evidence.

### 2.2 Pinned-constant determinism gates became the project's spine
The SHA-256-over-normalized-decimals pattern (determinism hash → method fingerprint → Spike-C digest → golden gate → persistence JSON snapshot → frozen corpus) was reused six times and caught real problems each time it was tightened (Debug-based serialization instability in 1.2, a no-op CI `--exact` filter in 1.1, missing `--locked` flags). Cross-OS determinism holds **by construction** (pure-Rust `rust_decimal`) even with Linux-only CI.

### 2.3 Exact-by-construction metamorphic testing
The discipline invented in Spike C (build inputs so true results are exact by construction; round-trip checks instead of hand-typed transcendental constants) carried through 1.7 (split-invariance with zero tolerance) and 1.8 (scale-homogeneity with terminating-quotient strategies). When the predicted precision trap fired in 1.8 (`(k·a)·p ≠ k·(a·p)` at 28 significant digits), the team constrained the construction instead of adding tolerance — exactly right: tolerance would have hidden real bugs.

### 2.4 The golden oracle harness is honest
11 hand-computed fixtures with documented independent provenance, an anti-circularity rule (never paste engine output back as expected), serde-strict parsing (`deny_unknown_fields`, presence-enforced nullable fields), embedded negative controls proving the gate cannot silently pass, and a drift test binding `core/tests/golden/` to `app/assets/golden/`. Notably, fixture g09 was **corrected against the engine** after hand re-derivation — the engine was right; the process worked as designed.

### 2.5 Interpretations go to GitHub issues, never inline debt
Every spec-underspecified decision was recorded as a GitHub issue queued for the next `METHOD_VERSION` bump (#12, #13, #15, #16, #17) instead of silent code choices or markdown notes. This kept the method spec a clean versioned oracle while leaving a complete audit trail.

### 2.6 Story-to-story knowledge transfer worked
The "Previous story intelligence" section in each story file demonstrably propagated lessons: `--locked` gates, clippy `--all-targets` coverage of test code, self-explaining assert messages, crate-local posture tests, the validate-before-mutate lesson from 1.10's review applied in 1.11's snapshot constructor. Velocity visibly improved across the epic — later, larger stories (1.9–1.11) landed with fewer review findings per unit of scope.

### 2.7 Trust invariants are structural, not procedural
`FullVerdict` is unconstructible outside `core` (proven by a `compile_fail` doctest); verdict and staleness derive from one immutable snapshot, so the forbidden frame ("fresh verdict over a stale input") is unrepresentable. Invariant 2b lives in `contract` so Epic 3's reconciliation branches onto the same rail with zero new mechanism.

---

## 3. What Was Challenging

### 3.1 The architecture document drifted from reality (recurring)
Live validation contradicted several architecture.md claims:
- **MSRV**: claimed 1.88; actual is **1.96** (Slint 1.16 transitive deps + libsqlite3-sys 0.38).
- **`normalize` placement**: the architecture tree puts it under `ingestion/src/`; it was built in `core/src/normalize/` (the epics file deliberately superseded the tree — documented variance, but the tree still says the wrong thing).
- **keyring crate**: the assumed `keyring 4.0` pin is wrong (pulls a massive turso/db-keystore stack) — issue #5, deferred to Story 3.2.
- **reqwest TLS**: `rustls-tls` feature renamed; default provider needs cmake — deferred to Story 3.1.
- **CI matrix**: architecture describes 3-OS gates; CI has been Linux-only since 2026-06-09.

None of these blocked work (each story's Dev Notes corrected course), but every story paid a small tax re-stating "the architecture's 1.88 is stale". **The doc should be fixed once instead.**

### 3.2 Story-record staleness after the QA automation pass (recurring review finding)
In 5 of the last 6 stories (1.6, 1.7, 1.8, 1.9, 1.10, 1.11), the review's only Medium finding was the same: the QA-automation step added test files (`*_qa_e2e.rs`, `test-summary.md`) that never made it into the story's File List / test counts. The reviews caught it every time, but it is the single most repeated finding of the epic — a process gap, not a code gap.

### 3.3 The spec is deliberately thin → interpretation overhead
Stories 1.7–1.11 each had to make and file defensible interpretations (split-break quantification, trend window, CAGR endpoints, Withheld/Provisional split, etc.). The issue-per-interpretation discipline contained the risk, but the volume (#12, #13 with twelve items, #15, #16, #17) signals that the next `METHOD_VERSION` bump should consolidate them back into the spec.

### 3.4 Headless limits on spike verdicts
Spikes A and B required Guy's on-display perceptual confirmation; CI can only prove gates-green. This is inherent, but Epic 2 (UI-heavy) will hit it constantly — the Definition of Done's "launch the app and visually verify" rule becomes load-bearing.

---

## 4. Previous Retrospective Follow-Through

Not applicable — this is Epic 1 and the project's first retrospective. Baseline established.

---

## 5. Key Insights (carry into Epic 2)

1. **Constrain the construction, never the assertion.** Zero-tolerance `assert_eq!` plus exact-by-construction inputs beats tolerances everywhere it's achievable.
2. **Snapshot gates need canonical serialization** (never `Debug`, always `Decimal::normalize`) and byte-verified CI commands (`--locked`, full test paths).
3. **Validate before mutating** — 1.10's `Journal::open` mutated a foreign file before checking identity; the fix pattern (read identity first) should be standard for every file/state-touching API in Epic 2.
4. **Value equality ≠ serialization equality** for `Money` (`"3.0"` == `"3"` as values, ≠ as bytes). Anything hashing or byte-comparing serialized data must normalize first; scale-preservation tests must compare stored payload strings.
5. **Fixtures are strict, user data is tolerant** — `deny_unknown_fields` for oracles, `serde(default)` + unknown-field tolerance for journal data. Never mix the rails.
6. **Spec ↔ code drift is real** (the 15-vs-16 banned-verb mismatch) — cross-link prose lists to code constants with tests.

---

## 6. Epic 2 Preview & Readiness

**Epic 2: The trustworthy Stock Study (first usable product)** — 14 stories, fully UI-facing (app shell, faithful SSG form, manual entry with provenance, tri-state validation with soft-lock, integrity-gated verdict display, draggable judgment chart, undo/redo, dashboard, verify-engine, neutral-voice enforcement).

**Dependencies on Epic 1 — all delivered:**
- `contract` v1 types (1.3) ✓ — but see the #14 gap below
- `core::normalize` + `core::ssg::compute` + public CAGR/projection helpers for numeric judgment entry (1.7/1.8) ✓
- `core::verdict` snapshot + `Verdict::{Full, Provisional, Withheld}` + queryable holds (1.11) ✓ — Epic 2's badge renders these states ("degraded" is a rendering of Provisional, not a fourth core state)
- `contract::Cell::edited` mutation rail (1.11) ✓ — the soft-lock warning UI wraps it
- `persistence::Journal` create/open/put/get/list (1.10) ✓
- Golden assets in `app/assets/golden/` + `core::golden::check` API for Story 2.13 ✓
- Spike A/B proven patterns (grid TableModel + virtualized ListView; Path/TouchArea chart) ✓

**Known gaps Epic 2 must own (none invalidate the plan):**
1. **Issue #14 — `contract::Judgment` schema evolution**: cannot persist `recent_severe_low`, `present_full_year_dividend`, growth-% judgments. Requires `SCHEMA_VERSION` 2 + migration step + corpus `v2.db`. Should land in an **early** Epic 2 story (2.2 or 2.6 territory) before judgment persistence is built on the v1 shape.
2. **Spike-A production deferrals** (deferred-work.md → Stories 2.3/2.4): typed-edit Decimal validation on commit, locale/thousands-separator parsing, Tab/Enter row-wrap + Shift+Tab + commit semantics, IME/non-ASCII input, paste-overflow surfacing, virtualized-model behavior (unproven by the spike).
3. **Clock/IdGen injection (ADD15)**: the traits exist nowhere yet — the app layer creates them; `persistence` and `contract` already take identity/time as parameters.
4. **Contract → core gate glue**: previewed in `core/tests/verdict_coherence.rs` (test-only); Epic 2 promotes it to production in `app/state.rs`.
5. **Visual verification discipline**: every UI story needs an on-display check; headless CI cannot prove perceptual ACs.

**Significant-change detection: NO epic update required.** Epic 1 produced confirmations, not invalidations: the planned Epic 2 approach (Slint-only, native chart, custom grid, exact-decimal throughout) is *strengthened* by the spike evidence. The only planning-level corrections are documentation drift items (§3.1), handled as action items below.

---

## 7. Action Items

| # | Action | Owner | Category | Success criteria |
|---|--------|-------|----------|------------------|
| A1 | Update `architecture.md` stale claims: MSRV 1.88 → 1.96, `normalize` placement (`core/src/normalize/`, not `ingestion/src/`), keyring caveat (issue #5), reqwest TLS caveat, CI Linux-only note | Amelia (Dev) | Documentation | Doc matches code; no story needs a "the architecture is stale" note again |
| A2 | File a GitHub issue to fix the story-automator QA step: QA-added test files must be appended to the story File List + test counts (the epic's most repeated review finding) | Amelia (Dev) | Process | Issue open; next epic's reviews show zero "File List incomplete" findings |
| A3 | Schedule the issue #14 contract schema evolution (SCHEMA_VERSION 2 + migration + corpus v2.db) into an early Epic 2 story, before judgment persistence is exercised | John (PM) / Guy | Planning | The Epic 2 story that first persists judgments includes (or is preceded by) the schema bump |
| A4 | Migrate the still-relevant `deferred-work.md` items into GitHub issues (project convention: issues are the single source of truth for deferred work), then freeze the file | Amelia (Dev) | Process | Each open deferral has an issue; file points to issues |
| A5 | Keep the "Previous story intelligence" + issues-not-inline-notes + crate-local posture-test practices as Epic 2 conventions (they measurably reduced review findings) | All | Team agreement | Practices visible in Epic 2 story files |
| A6 | At the next `METHOD_VERSION` bump, fold the queued interpretation issues (#12, #13, #15, #17) back into the method spec in one pass | Amelia (Dev) | Technical debt | Issues closed by a single spec revision coupled to the version bump |

**Critical path before Epic 2 kickoff:** none blocking. A1 (doc refresh) is executed immediately after this retrospective; A3 is a sequencing constraint inside Epic 2, not a pre-epic gate.

---

## 8. Readiness Assessment

| Dimension | Status |
|-----------|--------|
| Testing & quality | ✅ All gates green `--locked` (fmt, clippy `-D warnings`, full test suite, deny); golden + corpus + fingerprint gates pinned |
| Deployment | N/A — headless epic; no release artifact yet (first user-facing increment is Epic 2) |
| Stakeholder acceptance | ✅ Solo project; Guy confirmed both perceptual spike verdicts (GO) on display |
| Technical health | ✅ Codebase stable; `core` deps unchanged (`rust_decimal + serde + sha2`); zero unwrap/expect outside tests; no silent error paths |
| Unresolved blockers | ✅ None. Open issues #12–#17 are queued work, not blockers |

**Verdict: Epic 1 is complete and solid. Clear to proceed to Epic 2 once A1 is done (same day).**

---

## 9. Key Takeaways

1. **Trust by construction scales**: type-state invariants + pinned gates + metamorphic properties caught every regression class the epic worried about, with zero production-code escapes across 11 reviews.
2. **Exact-by-construction test inputs** are the project's signature testing move — keep applying the discipline to Epic 2's view-model math.
3. **Documentation drift is the top recurring waste** — fix the architecture doc now (A1) and the QA File-List gap (A2) to remove the two most repeated review findings.
4. **Issue #14 is the one true sequencing constraint** for Epic 2 — schedule the schema bump early (A3).
