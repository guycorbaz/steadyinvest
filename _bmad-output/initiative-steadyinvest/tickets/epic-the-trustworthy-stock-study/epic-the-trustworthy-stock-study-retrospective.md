---
epic: epic-the-trustworthy-stock-study
date: 2026-06-15
---

# Epic 2 Retrospective — The trustworthy Stock Study (first usable product)

**Date:** 2026-06-15
**Facilitator:** Amelia (Developer)
**Participants:** Guy (Project Lead), Amelia (Developer), Winston (System Architect), Murat (Test Architect), John (Product Manager)
**Mode:** Facilitated — decisions synthesized from sprint status, 13 story records, dev/review notes, the Epic 1 retrospective, and the GitHub issue tracker.

---

## 1. Epic Summary & Metrics

| Metric | Value |
|--------|-------|
| Stories completed | **13 / 14** — 2.1–2.13 `done`; **2.14 (neutral-voice/banned-verb enforcement) still in backlog** |
| App test growth | **27 → 137** (monotone, +110 across the epic); persistence 14 → 17 |
| GitHub issues filed | **#19–#35** (17 interpretation/deferral issues); **#14 closed** (resolved in 2.2) |
| Review method | Single-pass (2.1–2.7) → **3-layer adversarial** (Blind Hunter + Edge Case Hunter + Acceptance Auditor) from 2.8 onward |
| Review outcome | 0 unresolved Critical/High; all blocking findings auto-fixed in-review before `done` |
| Epic 1 gates | method fingerprint `f79e3c11…`, golden gate (11 fixtures), determinism hash, frozen `v1.db` — re-verified **intact every story** |
| Visual GUI verification | Documented partial — Wayland sandbox blocks screenshots/AT-SPI; only 2.8 received real human-on-display verification |
| Production incidents | 0 (no release artifact yet) |
| Previous retrospective | Epic 1 (2026-06-12) — followed through below |

Epic 2 is the first **usable** increment: the product moved from a headless engine to a complete, faithful SSG study that the user fills by hand, judges, and trusts — fully offline. The signature interaction (semi-log growth chart with a draggable judgment line and live <100 ms zone recolour) landed in 2.8.

---

## 2. What Went Well

### 2.1 Three reusable rails absorbed later stories almost for free
- **The confirm-before-act overlay** (built first in 2.5) was reused by 2.6 (traceability), 2.9 (scenario compare) and 2.12 (dashboard delete) — one primitive, four consumers.
- **The `mutate_*` rail** (`mutate_cell`/`mutate_judgment`/`mutate_study`: validate → re-read → mutate → `put_study` → re-push) absorbed undo/redo (2.9), rationale capture (2.10) and extend-history (2.11) with no new mechanism.
- **Single construction path** `StudySnapshot::new` once per frame (2.6) = coherence by construction; never two numbers from two computations. Every later story (2.7 plausibility, 2.8 drag, 2.9 scenario) depended on it.

### 2.2 The latency NFR was solved by architecture, not optimization
The chart (2.8) does **live preview on an unsaved `Study` clone and persists once on release**, never routing each `moved` through `push_form`+`put_study`. Combined with Spike B's measured 40–60 µs recompute, the <100 ms budget holds with ~3 orders of magnitude of headroom. The "clone-before-move off `CanonicalFinancials`" pattern (2.7 findings, 2.8 series) avoids a second `normalize` and any frame drift.

### 2.3 The 3-layer adversarial review is demonstrably higher-yield
Introduced at 2.8 and used through 2.13, the Blind Hunter + Edge Case Hunter + Acceptance Auditor structure consistently surfaced the highest-severity issues at **degenerate/empty states** that headless tests and single-pass review missed:
- 2.12 — controls vanished when the active view curated to empty (archived studies became unreachable) — **HIGH**.
- 2.8 — zero-movement click rewrote the forecast; refused commit left a phantom unsaved line — **2× P-High**.
- 2.9 — undo/redo while the compare overlay was open corrupted the baseline — **P-High**; no-op edit recorded a phantom undo step.

### 2.4 Trust-by-construction held through the UI layer
The Epic 1 invariants survived the move to rendering: verdict integrity gated on cell review × freshness (2.6), the verdict surface never says something it shouldn't (caught: Withheld wrongly showing a provenance caption, numbers frozen while the bar recoloured), and the read-only demo (2.13) achieved read-only **by construction** via `current_study==None` — every edit callback already early-returns, so zero new gating code.

### 2.5 Epic 1 conventions paid off again
Previous-story-intelligence propagation, interpretations-to-GitHub-issues (never inline debt), and crate-local posture tests all carried into Epic 2 and measurably reduced findings. The verify-engine UI (2.13) **replayed** Epic 1's golden harness rather than redefining it — exactly the seam Epic 1 built for this story.

---

## 3. What Was Challenging (recurring patterns)

### 3.1 Soft-lock symmetry — the most-repeated correctness trap
Every new write path that forgot the `MSG_SOFT_LOCKED` guard was a bug: 2.5 (`set_not_available` blanked a ✓ cell), 2.8 (vertical drag stolen / not guarded), 2.9 (Ctrl+Z swallowed by the locked-cell catch-all). **Standing lesson:** every write path touching a cell needs the same guard; review must check for it explicitly.

### 3.2 Transient flags / state not reset on study open-close
Cousin of 3.1: `judgment-dragging` could leak and trap the form unscrollable (2.8), compare state survived a reopen (2.9), demo folds/undo weren't reset (2.13). **Standing lesson:** reset every transient flag on study open and close.

### 3.3 File-List ⇄ git drift recurred despite issue #18
Issue #18 was filed in the Epic 1 retro (action item A2) for exactly this, but the underlying story-automator QA step was never fixed — so 2.6 marked `[x]` for tests that did not exist, and the File List repeatedly omitted the automator log. The review caught it every time, but it is a process gap, not a code gap. **Decision (see §7):** fix the automator at the source before Epic 3.

### 3.4 Slint friction & dead-code-under-clippy (minor, omnipresent)
- Reserved attached-property names (`row` in 2.2/2.4, `z` in 2.6) caused `Cannot override property` compile failures and renames.
- `@children`/element ids illegal inside conditionals (2.3).
- `clippy --all-targets` builds the binary without `cfg(test)`, so any adapter fn not wired into a production callback fails `-D warnings` (2.6 `snapshot_for`, 2.7). Forced "wire it into the form/a callback, don't leave it test-only."
- Posture-floor over-bumping recurred (2.3, 2.5, 2.8, 2.10, 2.13) — minor correction each time.

### 3.5 Visual verification remains a documented partial
The Wayland sandbox blocks screenshots and AT-SPI, so pixel-level click-through is a "documented partial (human/AT-SPI)" across the whole epic. Only 2.8 got real human-on-display verification — and it caught real bugs headless could not (Flickable stealing the drag, trend-line semantics, contrast). This confirms the Epic 1 prediction that the DoD's visual-verification rule is load-bearing for UI stories.

---

## 4. Previous Retrospective (Epic 1) Follow-Through

| # | Epic 1 Action Item | Status | Evidence / Note |
|---|--------------------|--------|-----------------|
| A1 | Update `architecture.md` stale claims (MSRV 1.96, `normalize` placement, Linux-only, keyring/reqwest caveats) | ✅ **Completed** | Doc reflects MSRV 1.96 + Linux-only + correct `normalize` placement; no Epic 2 story needed a "the architecture is stale" note |
| A2 | File an issue to fix the story-automator QA File-List gap | ⚠️ **Partial** | Issue **#18** opened — but the automator fix was never applied, so the drift recurred in 2.6. Re-prioritized for Epic 3 (§7 P1) |
| A3 | Schedule the #14 contract schema evolution early, before judgment persistence | ✅ **Completed (better than planned)** | #14 resolved in **2.2** via additive optional fields — **no `SCHEMA_VERSION` bump, no migration, no `v2.db`** needed |
| A4 | Migrate `deferred-work.md` items to GitHub issues, then freeze the file | ⏳ **Partial** | `deferred-work.md` still present; interpretation issues #19–#35 are now the live record. Finish migration + freeze (§7) |
| A5 | Keep previous-story-intelligence + issues-not-inline + posture-test practices | ✅ **Completed** | Visible in every Epic 2 story file |
| A6 | At the next `METHOD_VERSION` bump, fold interpretation issues #12/#13/#15/#17 into the spec | ⏳ **Deferred (correctly)** | Epic 2 is UI-only; the method was untouched, so no bump occurred. Still queued for the first method-touching epic |

**Accountability summary:** 4 completed, 2 partial, 0 ignored. The one item that bit back is A2 — filing the issue without applying the fix let the File-List drift recur (caught in review each time).

---

## 5. Key Insights (carry into Epic 3)

1. **A new write path is a soft-lock liability.** Every cell-touching write needs the `MSG_SOFT_LOCKED` guard; make it an explicit review checklist item.
2. **Reset transient flags on study open/close** — the whole class of stuck-state bugs (drag flag, compare state, demo state) traces to this.
3. **Build the seam, but exercise it before you depend on it.** Epic 2 built several Epic 3 seams (stale-murmur, provider-divergent `✓→?`, provenance sentinels, empty `QuarterlyObservations`) that are *only* triggered by test fixtures today. Epic 3's first consumer must verify they actually render/behave correctly.
4. **Filing an issue ≠ fixing the gap.** A2/#18 proves a tracked-but-unfixed process gap just keeps costing review attention. Fix recurring process findings at the source.
5. **3-layer adversarial review earns its cost on UI work** — it found the epic's highest-severity bugs at degenerate states. Keep it as the default for Epic 3.
6. **Visual verification is load-bearing and currently sandbox-limited** — plan human-on-display checks for every Epic 3 UI-visible behaviour (refresh, stale flagging, reconciliation recolour).

---

## 6. Next Epic Preview & Readiness — Epic 3: Provider data & reconciliation

**Scope:** Auto-fetch from a configured provider (EODHD first) through Epic 1's canonical normalizer, keys in the OS keychain (keyless providers supported), manual refresh, **non-destructive reconciliation** (manual wins, provider preserved, divergence → auto-`?`), and graceful failure (stale flagging + cause: network/quota/key). The dynamic coherence-frame invariant (2b) branches onto Epic 1's mutation rail — refresh flips `✓→?` and degrades the verdict in the same frame.
**FRs:** FR15, FR21–FR25, FR29, FR63 (provider/key).

**Seams already built in Epic 2 (must be verified before depended on):**
- Stale-murmur rendering (2.4) and provider-divergent negative signal (2.5) — built, only fixture-exercised. Epic 3 is the first real consumer.
- `Cell::edited`'s divergent-edit `✓→?` demotion (2.5) is the explicit reconciliation rail.
- Provenance sentinels `logical_version`/`hash_of_dependencies` (#21) are placeholders awaiting real dependency digests.
- `QuarterlyObservations::empty()` is hardcoded in v1 (2.6) — current P/E / relative value honestly unknown; the engine path exists but is fed empty.
- `ingestion`/`report`/`tokio`/`reqwest` deps unused through all of Epic 2 — Epic 3 is their first wiring; `fetch.rs`/keychain deferred from 2.1 (issue #5 closed — re-validate the keyring crate).
- #34 (durable FR51 time-series) — the `judgments` table is DDL-only; provider re-fetch history needs it built to be durable cross-reopen. 2.12's hard-delete tx already purges judgments rows, so it is forward-compatible.

**Out-of-scope gap to remember:** journal-location picker + recent-journals + sync-safety `journal_mode` switch are deferred to **Story 5-5**, not Epic 3 (the configured-but-absent-path fallback bug from 2.2 is parked there).

**Significant-change detection: NO epic update required.** Epic 2 produced confirmations and well-placed seams, not architectural invalidations. Epic 3's plan stands.

---

## 7. Action Items

| # | Action | Owner | Category | Success criteria |
|---|--------|-------|----------|------------------|
| B1 | **Implement Story 2.14** (neutral-voice / banned-verb enforcement) to close Epic 2 at 14/14 | Amelia (Dev) / Guy | Completion | 2.14 `done`; posture gate consolidated across all system strings; Epic 2 fully closed |
| B2 | **Fix the story-automator QA step at the source** so QA-generated test files are auto-appended to the story File List + test counts (issue #18) | Amelia (Dev) | Process | Issue #18 closed; first Epic 3 review shows zero "File List incomplete" findings |
| B3 | **First Epic 3 story = a seam-verification spike**: force a provider to set `Freshness::Stale` and verify stale-murmur rendering, the `✓→?` divergent-edit demotion, and verdict degradation actually render/behave correctly on a headed display | Amelia (Dev) / Guy | Technical / De-risk | Spike GO/NO-GO recorded with human-on-display verification; seams confirmed before reconciliation stories build on them |
| B4 | Define real provenance digests (`logical_version` / `hash_of_dependencies`) to replace the manual-leaf placeholders, as part of reconciliation design (issue #21) | Winston (Arch) | Technical | Provider and manual leaves carry meaningful dependency digests; reconciliation can detect divergence by digest |
| B5 | Re-validate the OS-keychain crate (issue #5 was closed in Epic 1 planning; confirm the chosen crate still holds) and the reqwest TLS feature before wiring `fetch.rs` | Winston (Arch) | Technical | Keychain + HTTPS client build clean on the Linux toolchain; no surprise transitive stack |
| B6 | Finish migrating `deferred-work.md` to GitHub issues and freeze the file to point at the tracker (Epic 1 A4, completion) | Amelia (Dev) | Process | Each open deferral has an issue; file is frozen with a pointer to the tracker |
| B7 | Add an explicit **review checklist** carrying the two standing lessons: (a) every new write path has the soft-lock guard; (b) every transient flag resets on study open/close | Murat (Test) | Process / Team agreement | Checklist present in Epic 3 story/review template; the two bug classes do not recur |
| B8 | Keep the 3-layer adversarial review as the Epic 3 default; plan a human-on-display visual check for every Epic 3 UI-visible behaviour (refresh, stale flag, reconciliation recolour) | Murat (Test) / Guy | Team agreement | 3-layer review on every Epic 3 story; visual-verification evidence recorded per UI behaviour |

**Carried-forward queued work (not Epic 3 blockers):** #19–#35 interpretation/deferral issues; #12/#13/#15/#17 fold into the spec at the next `METHOD_VERSION` bump (Epic 1 A6); chart deferrals #25–#31; FR51 durable history #34 (sequence before reconciliation history must persist cross-reopen).

---

## 8. Critical Path Before Epic 3 Kickoff

1. **B1 — Story 2.14** closes Epic 2 (decided: retro now, 2.14 immediately after).
2. **B2 — Fix issue #18** at the source (automator File-List).
3. **B5 — Re-validate keychain + reqwest TLS** (unblocks the very first fetch wiring).
4. **B3 — Seam-verification spike** is the planned *first story* of Epic 3, not a pre-epic gate, but it gates every reconciliation story after it.

B4, B6, B7, B8 run alongside early Epic 3 work.

---

## 9. Readiness Assessment

| Dimension | Status |
|-----------|--------|
| Testing & quality | ✅ 137 app tests + 17 persistence green `--locked` (fmt, clippy `-D warnings`, full suite, deny); Epic 1 fingerprint/golden/corpus gates re-verified intact every story. ⚠️ One pre-existing `GPL-3.0` unmatched-allowance `cargo deny` warning (not introduced by Epic 2) |
| Story completeness | ⚠️ 13/14 — **2.14 outstanding** (critical path B1) |
| Deployment | N/A — no release artifact yet; Epic 2 is the first user-facing increment but not packaged |
| Stakeholder acceptance | ✅ Solo project; Guy verified the signature chart interaction (2.8) on display |
| Technical health | ✅ Stable; `core`/`contract`/`persistence` re-diffed empty every story; no schema bump needed; three reusable rails reduce per-story risk |
| Visual verification | ⚠️ Documented partial (Wayland sandbox); load-bearing for Epic 3 — plan human-on-display checks (B8) |
| Unresolved blockers | ✅ None blocking. Open issues #12–#35 are queued work, not blockers |

**Verdict:** Epic 2 delivered the core value — *forged conviction, not a spreadsheet*. It is solid and the Epic 3 plan stands. Close Epic 2 by finishing Story 2.14 (B1), fix the recurring File-List process gap at the source (B2), and open Epic 3 with a seam-verification spike (B3).

---

## 10. Key Takeaways

1. **Reusable rails are the multiplier.** The confirm overlay, the `mutate_*` rail and the single construction path absorbed half the epic's later stories almost for free — keep investing in choke-point primitives.
2. **The two recurring bug classes are soft-lock symmetry and unreset transient flags** — now codified as a review checklist (B7).
3. **A tracked-but-unfixed process gap keeps costing** — A2/#18 is the proof; fix recurring findings at the source (B2).
4. **Seams must be exercised before they're trusted** — Epic 3 opens with a spike that turns the fixture-only stale/divergence seams into verified behaviour (B3).
5. **3-layer adversarial review + human-on-display verification** are the quality pair that catches what headless cannot — make both the Epic 3 default (B8).
