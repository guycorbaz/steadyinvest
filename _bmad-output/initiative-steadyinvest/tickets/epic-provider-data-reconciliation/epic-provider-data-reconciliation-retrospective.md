---
epic: epic-provider-data-reconciliation
date: 2026-06-27
---

# Epic 3 Retrospective — Provider data & reconciliation

**Date:** 2026-06-27 · **Facilitator:** Amelia (Dev) · **Project Lead:** Guy
**Epic status:** DONE — 6/6 stories done, reviewed (3-layer adversarial), and pushed to `main`.

> Note (BMad convention): no time estimates — AI-paced delivery. This retro is reflection + Epic-4 preparation.

---

## 1. Epic summary & metrics

The study now **fills itself from a provider, reconciles honestly against the user's hand-work, degrades visibly when the network fails, and updates as a quick annual ritual** — the Epic-3 promise. All provider data flows through Epic 1's canonical `normalize` before the engine, so the most dangerous path stayed hardened.

| Metric | Value |
|---|---|
| Stories | **6/6 done** (3.1–3.6) |
| Commits (all pushed `main`) | 3.1 `3ae230b` · 3.2 `cbe8767`/`94e02b5` · 3.3 `4902c42` · 3.4 `a89ece3` · 3.5 `7bed560` · 3.6 `6ef68e2` |
| Reviews | 3-layer adversarial on **every** story; Acceptance Auditor ACCEPT on all |
| Tests | app suite 148 → **188** (+40); contract +~13; full workspace green every story |
| Gates | fmt / clippy `-D warnings` / `cargo test --workspace` / `cargo deny` — green `--locked` every story; launch exit 124 |
| Method integrity | method fingerprint / determinism / golden (11 fixtures) / frozen `v1.db` corpus — **re-diff clean every story** |
| Crate scope | 3.1 opened `ingestion` + workspace TLS deps; 3.2 added `keyring`; 3.3/3.5/3.6 **app-crate-only**; 3.4 the **only `contract`** change (additive `Cell.pending`, no schema bump) |
| New dependencies | reqwest+rustls+ring (3.1), keyring+secret-service (3.2) — none after; `Cargo.lock` frozen from 3.3 on |
| Review findings fixed | 3.1 (2) · 3.2 (9 patch + 8→issues) · 3.3 (1 HIGH + 1→#46) · 3.4 (3) · 3.5 (2) · 3.6 (0 patch, 1→#47) |
| Issues | filed #37–#47; **#46 closed** by 3.5; #5/#18 process items closed pre-epic |

---

## 2. What went well

1. **The seam-verification spike (Epic-2 action B3) paid for itself many times over.** `seam_check.rs` (Spike-D) proved the stale-murmur, the `✓→?` divergent-edit demotion, and the verdict degradation *before* any reconciliation story. As a result, 3.3/3.4/3.5 built on **proven** rails — 3.5 was literally "set the flag the display already renders", and the verdict-degradation tests just drove the existing wiring through the production path. De-risking up front turned three risky stories into confident compositions.

2. **Strict crate discipline kept the method untouchable.** Only Story 3.4 touched `contract`, and it was a single additive `#[serde(default)] Cell.pending` field — **no `SCHEMA_VERSION` bump, no migration, no `v2.db`** (the Story-2.2 precedent), with the byte-pinned corpus re-captured per the documented convention. The method fingerprint / golden / determinism / frozen `v1.db` gates re-diffed clean across all six stories. The "data shape grows, the method does not" line held.

3. **The 3-layer adversarial review caught a real bug on every code-touching story** — N/A-accepted cells silently refilled (3.3 HIGH, a regression inherited from 3.1), the stale resolve-controls UI seam (3.4), the stale-forever + phantom-write pair (3.5), and the validate-empty edge (3.6). None were caught by the (green) test suites; the review is earning its keep, exactly as Epic-2 action B8 predicted.

4. **Security-by-construction held under pressure (NFR-S1).** The api_token lives in the request URL; 3.2's `reqwest::Error::without_url()` fix and 3.5's deliberate choice of **static** cause notices (no `{cause}` raw-error interpolation) mean there is *no code path* for the token to reach a user banner. Reviewers verified this explicitly.

5. **"Compose, don't rebuild" recognised at the capstone.** Story 3.6 reused six prior rails (reopen, unlock-all, refresh, reconcile, stale, extend-history) and added exactly one new thing — the `revalidate` change-summary. Naming it as glue-plus-one-piece kept the last story bounded and clean.

6. **The FR13 banned-verb posture gate is load-bearing, not ceremony.** It caught "Garder" (3.4) before it shipped; every new neutral notice passed by construction.

---

## 3. Challenges & growth areas

1. **Idempotency churn was the recurring trap of the whole epic.** It surfaced in *three* different forms: timestamp churn on an unchanged provider re-stamp (3.3), pending-provenance churn on a repeated divergence (3.4), and an unconditional journal write on a no-op stale-flag (3.5). The root cause is the same each time: `mutate_study`/`mutate_cell` *persist unconditionally* — only the **undo** step is guarded by `before != study`, not the SQLite write. Every new rail had to learn (often in review) to add a value-equality / no-op pre-check before the mutation, especially because the journal lives on a Synology-synced disk. **This is the standing lesson to codify.**

2. **The on-display GO/NO-GO residuals piled up (Epic-2 action B8 partially slipped).** Every UI-visible story (3.3 freshness reveal, 3.4 reconcile controls, 3.5 stale degradation, 3.6 change summary) ships with a "manual on-display GO/NO-GO — Guy" residual, and the batch has not yet been walked on a real display. The logic is fully headless-proven, but the *perceptual* half of B8 ("human-on-display per UI behaviour") has accumulated rather than kept pace. Risk: visual regressions stay unverified, and Epic 4 adds more UI on top.

3. **The free-tier EODHD plan blocks live fundamentals validation.** Guy's key is valid but the free plan 403s `/fundamentals` (discovered in 3.2). So every fundamentals-path GO/NO-GO must use the `demo` key / fixtures, never Guy's real data. The paid-plan-vs-other-provider decision is deferred — and it directly gates real end-to-end validation of Epic 4's per-holding price refresh.

4. **Provenance digests (Epic-2 action B4 / issue #21) were only half-taken.** 3.1 gave provider cells a real SHA-256 dependency digest, but reconciliation (3.4) detects divergence by **`Money` value equality**, not by digest — which is simpler and correct, so B4's "detect divergence by digest" path was quietly dropped in favour of value equality. Manual leaves still carry the `"manual"` sentinel. Not a problem, but the B4 intent was superseded rather than completed; #21 stays open.

---

## 4. Previous-retro (Epic 2) action-item follow-through

| # | Epic-2 action | Status in Epic 3 |
|---|---|---|
| B1 | Story 2.14 closes Epic 2 | ✅ Done before Epic 3 opened |
| B2 | Fix story-automator File-List gap (#18) at source | ✅ Effective — stories were dev'd manually (dev-story workflow), File List hand-maintained; **zero "File List incomplete" review findings** all epic |
| B3 | First Epic-3 work = seam-verification spike | ✅ Done — `seam_check.rs`/Spike-D; every reconciliation story built on the proven seams |
| B4 | Real provenance digests (#21) for divergence-by-digest | ⚠️ Partial/superseded — provider cells got a real digest; divergence detection went value-based instead. #21 open |
| B5 | Re-validate keychain + reqwest TLS before wiring fetch | ✅ Done — pre-epic `335978f` + executed in 3.1 (rustls+ring) / 3.2 (keyring async-secret-service) |
| B6 | Migrate `deferred-work.md` → issues, freeze the file | ⚠️ Partial — the team now files issues directly (#37–#47); the legacy file's freeze not re-verified |
| B7 | Review checklist: soft-lock symmetry + transient-flag reset | ⚠️ Mixed — the transient-flag class **recurred** (3.4 stale `active-pending`) but the **review caught it**; soft-lock-symmetry analogue (the N/A-accepted skip + accept/keep guards) held |
| B8 | 3-layer review + human-on-display per UI behaviour | ✅ review half (every story); ⚠️ on-display half slipped (residuals batched, not yet walked) |

**Net:** the technical de-risking items (B3, B5) were the highest-leverage and were fully done — they are why the epic was smooth. The process/perceptual items (B6 freeze, B8 on-display) are the ones that drift when momentum is high.

---

## 5. Epic 4 preview & dependencies

**Epic 4 — Watchlist & single-portfolio risk [P1]** (7 stories, 4.1–4.7). "One honest picture of risk plus neutral alerts." Risk math from `core` (Epic 1); current prices from Epic 3's manual refresh.

**Dependencies on Epic 3 — satisfied:**
- 4.4 (per-holding price refresh & zones) builds directly on Epic 3's manual refresh + stale flagging — **ready** (3.3/3.5 deliver exactly this).
- 4.2 (neutral buy-zone alert) uses the global banner register + FR13 neutral voice — the posture gate + banner are in place.

**🚩 Significant discovery — Epic 4 needs the first `SCHEMA_VERSION` bump since v1.** Epics 1–3 stayed on `SCHEMA_VERSION = 1` (only additive `#[serde(default)]` fields, no migration). But **4.1 (watchlist), 4.3 (holdings register), and 4.5 (trailing stop)** introduce *new persisted entities* (watched securities, holdings with quantity/purchase-price, per-holding stop params) — these are new tables / a new top-level store, not additive fields on `Study`. That is very likely the **first real migration + `v2.db` corpus** in the project. The migration machinery and the corpus-gate from Story 1.10 will finally be exercised for real. **This should be flagged at Epic-4 planning** so the schema-version/migration story is sequenced *first* (mirroring how Epic 3 opened with the seam spike).

**Other Epic-4 prep flags:**
- A **reference currency** setting (FR63) + the holdings register imply a Settings extension and a single-currency model (multi-currency is Epic 6/P2 — keep 4.x single-currency).
- Live price validation needs the EODHD-paid-plan (or alternate provider) decision (Challenge §3).

---

## 6. Action items (Epic-4 preparation)

| # | Action | Owner | Type | Success criterion |
|---|---|---|---|---|
| **C1** | Walk the batched **on-display GO/NO-GO** for 3.3–3.6 on a real display (freshness reveal · reconcile accept/keep · stale `◦`+verdict degrade · annual-update "N à revérifier") — clear the residual backlog before Epic 4 stacks more UI | Guy | Verification / B8 | Each 3.3–3.6 UI behaviour visually confirmed; any gap filed as an issue |
| **C2** | Decide the **EODHD paid-plan vs alternate provider** question | Guy | Product / De-risk | Fundamentals + price paths live-validatable with Guy's own data before Epic-4 4.4 |
| **C3** | **Epic-4 must open with the schema-migration story** (watchlist/holdings tables → `SCHEMA_VERSION 2` + migration + frozen `v2.db`) — sequence it first, like B3 was for Epic 3 | Winston (Arch) / Amelia (Dev) | Technical / De-risk | The migration + corpus-gate exercised and green before any 4.x persistence story builds on it |
| **C4** | **Codify the idempotency-guard lesson** into the review checklist (B7): every new mutation rail gets a value-equality / no-op pre-check so an unchanged action writes **no** journal revision (Synology-sync) and pushes **no** phantom undo step | Murat (Test) | Process / Team agreement | The checklist names it; the churn class does not recur unguarded in Epic 4 |
| **C5** | **Resolve #47** (validate-empty cell) — cheap `set_review` guard refusing to validate an empty cell — before Epic 4 adds validation surfaces; or defer explicitly | Amelia (Dev) | Technical / Cleanup | #47 closed or explicitly scheduled |
| **C6** | Revisit **#21 (provenance digests, B4)** at Epic-4 planning — decide whether the portfolio layer needs real digests or value-equality suffices (as in 3.4) | Winston (Arch) | Technical | Decision recorded; #21 closed or re-scoped |

**Carried open issues:** #37 (3.1 mapper robustness), #38–#45 (3.2 deferrals), #47 (3.6 validate-empty). **Closed this epic:** #46 (empty-payload, by 3.5).

---

## 7. Readiness assessment

| Dimension | Status |
|---|---|
| Story completeness | ✅ 6/6 done, reviewed, pushed |
| Tests & gates | ✅ app 188, full workspace green, all four gates `--locked`; method/golden/corpus/v1.db clean |
| Code health | ✅ stable; the contract change was minimal + additive; no new dep since 3.3; `Cargo.lock` frozen |
| Headless verification | ✅ comprehensive (every behaviour unit/integration-proven incl. the journey end-to-end) |
| **On-display verification** | ⚠️ **batched residual (C1)** — 3.3–3.6 perceptual checks not yet walked on a real display |
| **Live provider validation** | ⚠️ **blocked on the paid-plan decision (C2)** — fundamentals path tested via fixtures only |
| Epic-4 plan | ⚠️ sound, but **flag the schema-migration story (C3)** at planning |

**Verdict:** Epic 3 delivered its core value — *the study fills itself and degrades honestly, never into a wrong signal*. It is solid and the Epic-4 plan stands. The two open flags are **perceptual verification (C1)** and the **provider-plan decision (C2)**; the one planning insert is **open Epic 4 with the schema-migration story (C3)**, exactly as Epic 3 opened with the seam spike.

---

## 8. Key takeaways

1. **De-risk the seams before you build on them** — the Spike-D investment (B3) is the single biggest reason this epic was smooth. Repeat the pattern: **Epic 4 opens with the schema-migration story.**
2. **`mutate_*` persists unconditionally — guard every new rail against no-op writes** (the idempotency-churn class, seen three times). Codified as C4.
3. **3-layer review + headless tests are complementary, not redundant** — the review caught a real bug every story that the green tests missed; keep it the default.
4. **Additive contract changes keep the method frozen** — the `Cell.pending` field proved you can grow the data shape with zero method/migration impact (serde-default + corpus-pin re-capture).
5. **The on-display half of verification drifts under momentum** — make it a gated batch (C1), not a per-story afterthought, so it doesn't accumulate into Epic 4.
