---
epic: epic-multi-portfolio-multi-currency-full-risk-overlay
date: 2026-07-03
---

# Epic 6 Retrospective — Multi-portfolio, multi-currency & full risk overlay [P2]

Date: 2026-07-03 · Facilitator: Amelia (Dev) · Participants: Guy (Project Lead), Alice (PO), Charlie (Senior Dev), Dana (QA), Winston (Arch) · Status: **9/9 stories done**

## 0. Delivery metrics

| Metric | Value |
|---|---|
| Stories | **9/9 done** (6.1 → 6.9), PRs #77 → #102, all merged to `main` |
| Workspace tests | 546 (epic-5 end) → 579 (7.4) → **728** (epic-6 end) |
| Migrations | **0** — the 9-table v1 schema froze through the entire multi-currency/ledger/FX epic |
| New dependencies | **0** (`Cargo.lock`/`deny.toml` byte-identical epic-wide) |
| `core::ssg`/method/goldens | **untouched** across all 9 stories (the risk overlay stayed decoupled, as architected) |
| Review outcome | 3-layer adversarial review on every story; the epic's only **CRITICAL** (6.9: a keyless primary letting the fallback serve silently) caught pre-merge; 6.6→6.9 alone: 7+8+8+7 = 30 applied patches |
| Posture floors | `@tr` 318 → **442**; MSG inventory 79 → **101** (exact-count discipline held every story) |
| Notable cadence | 6.7 + 6.8 + 6.9 each ran create → dev → 3-layer review → merge in a single day (2026-07-03) on the accumulated rails |

## 1. What went well

1. **One honesty doctrine, compounding.** 6.5/6.6 established the absence rules — *absent, never wrong; absent, never zero; every refusal names itself; a missing pair is named, never inverted; an IO failure is « indisponible », never an empty-looking zero state* — and every later story INHERITED them as explicit review criteria. The 6.7/6.8/6.9 reviews each caught honesty-class violations (misattributed missing pairs, a lying « Vente enregistrée » header, a silent fallback) precisely because the doctrine was written down and re-applied. The rules now read like a project-level contract.
2. **Outline-only stories refined one at a time worked.** Epic 6 entered with story OUTLINES only (the epic-5 E4 concern). The per-story "ultimate context" creation — verified `file:line` paths, previous-story intelligence, pinned scope, defaults for open questions — turned each outline into a dev-ready spec without a big up-front refinement phase. Documented deviations (6.7's self-consistent denominator; 6.9's no-contract-change decision) were judged by the Acceptance Auditor as intent-honoring.
3. **Structural pins held under pressure.** FR28's "conversion only at consolidation points" grew from *zero* convert call sites (6.5) to an enumerated, auditable set (6.6 roll-up, 6.7 diversification, 6.8 exposure) with the pin doc growing at each step. The append-only `AppConfig` rail absorbed ~15 new fields with zero migrations. The 6.9 decision to REJECT a `Provenance.provider` contract field (the 5.3 `deny_unknown_fields` export cliff) and record the effective provider in the digest STRING instead is the epic's best example of the pins doing their job as design inputs.
4. **The 3-layer review keeps catching what green tests cannot.** 6.7: a half-specified size table silently replaced by defaults after a *reported success*. 6.8: the panel asserting a sale that never happened. 6.9: the silent-fallback CRITICAL, the incapable-primary blind spot the code itself documented but only half-guarded, an F4 regression. None of these fail a test until the review writes one.
5. **Reuse discipline stayed real.** `car_buckets_by_currency` (6.2) seeded 6.6, 6.7 AND 6.8's reads; `build_snapshot` (via the 5.6 relocation) served the 6.8 candidates exactly as it serves the form, the PDF and confront; the one study-open rail was *invoked*, never copied, by the 6.8 hand-off.

## 2. What was challenging

1. **A new defect family emerged: state keyed off the wrong discriminator.** 6.8's header keyed "sold" off a non-empty context string; 6.9's fallback event keyed off chain *position* instead of provider *identity*. Same shape, two stories in a row — position/order/emptiness used as a proxy for a semantic fact. This needs a named checklist entry (see F3).
2. **The F4 notice-slot rule regressed** (6.9 review) after being deliberately guarded in 4.4 and re-honored in 6.8 — conventions that live only in old review notes get re-broken; they need to live where the code is (comments at the notice sites now name the rule).
3. **On-display verification debt re-accrued for the third epic straight** (epic-5 E1 was a *standing gate* and still slipped). Epic 6 added ~10 unwalked UI surfaces: the multi-portfolio selector, the currency picker, the ledger + dividend forms, the FX panel, the consolidation/concentration/size-mix blocks, the replacement-candidates panel, the fallback rows. The sandbox cannot walk them; only Guy's display can.
4. **The issue backlog grew again: ~19 → 28 open** (nine new this epic, #93–#101). E2 has slipped across three retros. Three of the new ones are RAIL-WIDE classes (#93 drafts never re-seed, #94 study mutations never re-render holdings surfaces, #95 IO-error-vs-absence conflation) that keep generating per-story defers — fixing each rail once would retire a whole recurring class.
5. **Two live paths remain headless-proven only:** the 6.9 pacing/fallback against real EODHD/Twelve Data endpoints (quota behaviour, retry-after values — #80 notes `retry_after_secs` is never populated by the adapters!), and the epic-5 carried rfd picker. #70 (cross-provider ticker conventions) now directly weakens the 6.9 fallback: a ticker that works on EODHD (`NESN.SW`) may 404 on Twelve Data (`NESN`), making failover LOOK like coverage failover when it is symbol translation.

## 3. Follow-through on Epic-5 action items (E1–E5)

| # | Action | Status | Evidence |
|---|--------|--------|----------|
| E1 | Standing on-display gate (epic-5 batch) | ❌ **Slipped, re-accrued** | No walk recorded; epic 6 added a new ~10-surface wave → carried as **F1**, now two epics deep |
| E2 | Triage the deferred backlog (then 11) | ❌ **Slipped, grew** | Now **28 open** (+9 from epic 6) → carried as **F2**, third slip |
| E3 | Generalize the read-first checklist to I/O semantics | ✅ **Applied, adapted** | Epic 6's surprise class moved again (display-honesty/absence semantics, then discriminator bugs); the read-first habit held (stories carried verified paths; no mid-dev redesign occurred) — the checklist must move with the class (F3) |
| E4 | Decide next epic; refine Epic 6's outline detail | ✅ **Resolved** | Epic 6 chosen; per-story refinement at create-story time worked (see §1.2) — carry the same approach to Epic 7 |
| E5 | Verify rfd picker + both providers live | ❌ **Not evidenced** | Carried into **F6**, now joined by the 6.9 fallback/pacing live check |

**Pattern (named in the epic-5 retro, confirmed again):** human-gated items that aren't scheduled as calendar events re-accrue every epic. E1/E2 are now **blocking gates** for Epic 7's UI stories, not action items.

## 4. Action items (Epic-7 preparation)

| # | Action | Owner | Type | Success criterion |
|---|--------|-------|------|-------------------|
| **F1** | **BLOCKING GATE: walk the on-display batch** — the carried epic-5 wave + epic 6's: portfolio selector/rename/delete, holding currency picker, ledger + dividend forms, FX panel, consolidation + concentration + size-mix blocks, candidates panel (incl. the post-sell auto-open), Réglages fallback rows. Any gap → filed issue. | Guy | Verification | Each surface visually confirmed or its gap filed, **before** the first Epic-7 UI story |
| **F2** | **BLOCKING GATE: triage the 28-issue backlog.** Recommended clusters: (a) rail-wide fixes worth doing as pre-Epic-7 chores — #94 (staleness rail; 7.1/7.2 read-heavy screens amplify it), #93, #95, #88; (b) provider-live cluster — #70, #80, #100, #101 (decide with F6's live results); (c) product decisions — #98 sector source (feeds 7.2), #84, #86, #65; (d) rest: schedule or close. | Guy (+ John/PM for c) | Product/Cleanup | Every issue decided or scheduled; the rail-wide cluster (a) resolved or explicitly waived before 7.1 |
| **F3** | **Extend the review checklist with the discriminator rule:** any state derived from position, index, ordering or string-emptiness must justify why it is not keyed by IDENTITY (the 6.8 header + 6.9 fell_back family); plus: named UI conventions (the F4 notice-slot rule) must live as comments AT the code site, not only in past review notes. | Amelia (Dev) / Murat (Test) | Process | The next epic ships no discriminator-class finding; conventions cited in-code |
| **F4** | **Fix the #94 staleness rail before 7.1/7.2** (study mutations re-render the study-derived surfaces, or refresh-on-navigation): Company Comparison and Health Review are exactly the read-heavy, study-derived screens this rail breaks. | Amelia (Dev) | Technical (pre-Epic-7 chore) | A study edit visibly refreshes holdings/candidates/comparison surfaces without an unrelated mutation |
| **F5** | **Decide the sector data source (#98) before story 7.2** — manual per-study field vs provider fundamentals vs per-holding tag (options enumerated in the issue). 7.2's diversification roll-up is half-blind without it. | Guy / John (PM) | Product decision | The source chosen; if provider-based, scoped with #70's symbol-translation issue |
| **F6** | **Live verification session with real keys:** both providers end-to-end, the 6.9 fallback (pull a key to force it), the pacing (a >8-ticker Twelve Data batch), quota behaviour (#80 — does EODHD/Twelve Data actually send retry-after?), the rfd picker (E5 carried). | Guy | Verification | Behaviours confirmed on Guy's display/network or gaps filed |

## 5. Next epic preview — Epic 7 [P3]: Comparison, health review, screening & reports

- **7.1 Company Comparison** (side-by-side ~30 metrics, faithful export FR53) — foundation READY: `build_snapshot` per study is proven off-form (confront, 6.8 candidates); the risk is UI-scale (a ~30-row grid) and #94 staleness (F4).
- **7.2 Portfolio Health Review** (diversification/quality roll-up, FR53) — builds DIRECTLY on 6.7's `journal_diversification` + 6.8's `journal_currency_exposure`; **needs the F5 sector decision** for the full roll-up.
- **7.3 Discovery/screening + Quick Screen** — provider-dependent; benefits from the 6.9 chain but watch quotas (screening is fetch-heavy → #100 progress feedback likely becomes real).
- **7.5 PDF/print of the other forms** — extends the 5.6 `report` seam; no new architecture.
- 7.4 already done (shipped early for 5.1).
- **No significant discovery from Epic 6 invalidates the Epic-7 plan** — no epic replan needed. Stories are outline-only: reuse the per-story refinement approach (E4 lesson).

## 6. Readiness assessment

| Dimension | Status |
|---|---|
| Stories | ✅ 9/9 done, merged (PR #102 last) |
| Gates | ✅ 728 tests, clippy `-D --locked` 0, deny ok, smoke 124 at close |
| Deployment | ✅ N/A (local desktop; Guy builds from `main`) |
| Stakeholder acceptance | ⚠️ Guy = stakeholder; **F1 (on-display walk) is the acceptance** — pending |
| Technical health | ✅ core decoupling intact; ⚠️ watch `app` file growth (`wiring/holdings.rs` ~1.3k lines, `portfolio.slint` ~900) — consider a split when next touched, not as a chore |
| Carried risks | ⚠️ F6 live paths unverified; #70 weakens the fallback story in practice; 28-issue backlog |

## 7. Key takeaways

1. **Write doctrines down and reviews compound them** — the absence-honesty rules became enforceable review criteria; every story got safer as the epic advanced. Do the same NOW for the discriminator rule (F3).
2. **Pins are design inputs, not constraints** — the no-contract-change decision (6.9) produced a *better* design (readable digest) than the obvious field would have. The 5.3 `deny_unknown_fields` cliff is now a named hazard for any future contract-field temptation.
3. **A standing gate that isn't scheduled is a wish** — E1/E2 slipped again; F1/F2 are now blocking. The fix is calendar-shaped, not process-shaped.
4. **Rail-wide issues deserve rail-wide fixes** — three recurring defer-classes (#93/#94/#95) each generated findings in multiple stories; one chore each retires the class (F4 does #94).
5. **Zero migrations across a data-heavy epic** validates the v1 hybrid model — the normalized tables + append-only config absorbed multi-currency, the ledger, FX and the whole risk overlay untouched.
6. **The surprise class keeps moving** (schema → I/O → honesty → discriminators) — the durable lesson is the *habit* (read first, name the class, checklist it), not any one checklist.
