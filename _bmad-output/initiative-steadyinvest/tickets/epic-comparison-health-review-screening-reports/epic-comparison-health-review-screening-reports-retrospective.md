---
epic: epic-comparison-health-review-screening-reports
date: 2026-09-24
---

# Epic 7 Retrospective — Comparison, health review, screening & reports [P3]

Date: 2026-09-24 · Facilitator: Amelia (Dev) · Participants: Guy (Project Lead), Alice (PO), Charlie (Senior Dev), Dana (QA), Winston (Arch) · Status: **6/6 stories done**

## 0. Delivery metrics

| Metric | Value |
|---|---|
| Stories | **6/6 done**: 7.0 UX pass (#209–#223, walk fixes #230), 7.1 comparison (#227), 7.2 health review (#225), 7.3 quick screen + criblage (#231, #232), 7.4 providers (shipped early, epic 5), 7.5 other forms' PDFs (#233, #234) |
| Workspace tests | 728 (epic-6 end) → **855** |
| Posture floors | `@tr` 442 → **892**; MSG inventory 101 → **139** |
| Migrations | **1** (v7 `holdings.sector`, #98) |
| Issue backlog | 28 open → **10**, of which 9 are archived « interpretations » records; the only open work item is #207 |
| Cadence | 7.0 → 7.5 went from spec to merge between 2026-09-22 and 2026-09-24 |

## 1. What went well

1. **Speed (Guy's first observation).** Every story started from a short spec with defaults for its open questions (7.1, 7.2, 7.3 specs merged by Guy without objection, defaults standing). No story waited on a decision.
2. **The UX pass came first (7.0).** Dialogs, panel cards and status bands were built once; 7.1, 7.2 and 7.3 assembled them instead of inventing screens.
3. **One report engine.** All PDFs share `report::pdf::Doc`: the width-metric fix (7.5) repaired the comparison, the review, the examen rapide and the study PDF at once.
4. **Reuse held.** The criblage (7.3 PR 2) reuses the examination whole (`QuickScreenSession`, `session_from_study` / `session_from_fetch`) and the 6.9 paced worker; no second fetch to open a row or create a study.
5. **The honesty doctrine held.** No currency invented for a criblage row without a study; « indisponible » vs « non examiné (limite d'usage) » kept distinct; the objective's pass / fail is kept off the criblage table (no ranking in disguise).
6. **Epic-6 gates honoured.** F1 (on-display walk), F2 (backlog triage), F4 (#94 staleness rail) and F5 (#98 sector source) were done before or during the epic.
7. **Live end-to-end check passed** with Guy's EODHD key (criblage fetch of ROG.SW, « Examiner un titre » → « Créer l'étude », 2016–2025 CHF, in-progress year dropped).

## 2. What was challenging

1. **Not everything was reviewed by the rules (Guy).** The 3-layer adversarial review (epic 6's safety net; it caught the 6.9 CRITICAL) ran on 7.4 only. 7.0–7.3 and 7.5 merged on tests + clippy + a headless walk.
2. **Visual defects are invisible to tests.** The PDFs measured text at 0.5 em per glyph since 5.6: column heads and notes crossed the grid while every test passed. Walks found them: six findings in the 7.0 walk, the PDF layouts in the 7.5 test, two more in its retest (a long reader note off the page; a text field widening its screen).
3. **Fixes introduced regressions.** « Moyenne » truncated in the study PDF and the search hint cut (« Rechercher un symb… »), both caught only by re-testing after the fix.
4. **Provider calls.** A real EODHD call ran headless in 7.3 PR 1 without Guy being asked (rule now recorded). A transient « connexion échouée » left no cause in the log. The failure notice says « les dernières données connues restent affichées » even in the examination, where nothing is displayed. EODHD's ROG.SW 2024 EPS (2,51 vs 17,6 in 2025) looks wrong and inflates the five-year P/E average.
5. **A record was inaccurate.** The 7.3 PR 1 verification noted NESN EPS −10,2 %: the report crate's demo study, not Guy's dossier (−4,4 %). Corrected in #232.
6. **Width at 1600 px.** The Études list rows (six fixed columns + five buttons) and the study's top band exceed a 1600 px window; the declared minimum is 720 px.

## 3. Follow-through on Epic-6 action items (F1–F6)

| # | Action | Status | Evidence |
|---|--------|--------|----------|
| F1 | On-display walk (blocking) | ✅ Done | Walk 2026-09-22/23 (A 5/5, B 10/10, C 6/6), closed by #209 |
| F2 | Triage the 28-issue backlog (blocking) | ✅ Done | 28 → 10 open; #208/#214/#218 closed as merged |
| F3 | Discriminator rule in the review checklist | ❌ Not evidenced | No record; the review itself was skipped on 7.0–7.3 / 7.5 → carried into G1 / G3 |
| F4 | #94 staleness rail | ✅ Done | Refresh on navigation (`wire_navigation`) |
| F5 | Sector data source (#98) | ✅ Done | `holdings.sector` (v7), provider fill of the void, manual wins |
| F6 | Live verification with real keys | ⏳ Partial | EODHD fetch + criblage verified 2026-09-24; quota / retry-after never observed → G8 |

## 4. Action items

**Blocking before Epic 8**

| # | Action | Owner | Success criterion |
|---|--------|-------|-------------------|
| **G1** | Catch-up 3-layer adversarial review of the merged code of 7.0, 7.1, 7.2, 7.3, 7.5 | Amelia (Dev) | Every finding fixed through a reviewed PR, or filed as an issue |
| **G2** | Frame Epic 8: PRD + architecture for the MCP façade and the read-only AI, before any story | Guy with John (PM), Winston (Arch) | Local vs remote AI decided; read-only-by-construction guarantee designed; stories written |

**Working rules (from now on)**

| # | Rule |
|---|------|
| **G3** | Adversarial review mandatory before every merge, recorded in the story record |
| **G4** | Every visual fix (PDF, layout) re-verified on screen before merge |
| **G5** | No provider call with Guy's key without his explicit go in the session |

**Debt (to schedule, not blocking)**

| # | Item | Owner |
|---|------|-------|
| **G6** | Études list row actions and the study top band at narrow widths (layout choice) | Guy (decision), then Amelia |
| **G7** | Log the cause of provider failures; fix the failure notice's wording in the examination | Amelia |
| **G8** | Real quota test (retry-after, criblage stop) — the rest of F6 | Guy |
| **G9** | #207: compare the NVDA study PDF with the NAIC form | Guy |

## 5. Next epic preview — Epic 8 [V]: Read-only AI clerk-of-memory & MCP façade

- Outline only (Vision phase): 8.1 read-only MCP façade over the versioned contract, 8.2 local-first AI provider abstraction, 8.3 past-interrogation prompts producing `source:ai-suggested` drafts, 8.4 capability-asymmetry tests.
- Builds on the versioned data contract and the export (Epic 5); nothing in Epic 7 invalidates the plan.
- **Not startable as-is**: needs PRD/architecture framing (G2) before story creation.
- No significant discovery requiring a replan.

## 6. Readiness assessment

| Dimension | Status |
|---|---|
| Stories | ✅ 6/6 done, merged (#235 last) |
| Tests & quality | ✅ 855 tests, fmt / clippy `-D warnings` green; ⚠️ review incomplete → G1 |
| Deployment | ✅ N/A (local desktop; Guy builds from `main`) |
| Stakeholder acceptance | ✅ Guy's go after the final test of 7.3 / 7.5 on main (with his key) |
| Technical health | ✅ sound, pending G1 |
| Blockers | ⚠️ G1, G2 |

## 7. Key takeaways

1. **The speed came from the specs, not from skipping the review** — keep the spec-with-defaults habit, restore the review (G3).
2. **Tests check content, walks check geometry** — layout defects lived under green tests since 5.6; only on-screen checks find them, and a fix needs the same check (G4).
3. **Shared engines pay twice** — one `Doc` fix repaired four PDFs; one examination served the screen, the criblage and study creation.
4. **Provider calls are Guy's quota** — ask first (G5), and log enough to diagnose a failure (G7).
