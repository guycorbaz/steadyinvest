---
epic: epic-ai-assistance-over-mcp
date: 2026-09-30
---

# Epic 8 Retrospective — AI assistance over MCP (human-gated drafts) [P4]

Date: 2026-09-30 · Facilitator: Amelia (Dev) · Participants: Guy (Project Lead), Alice (PO), Charlie (Senior Dev), Dana (QA), Winston (Arch) · Status: **11/11 stories done** · Last epic of the plan (no Epic 9 in `epics.md`)

## 0. Delivery metrics

| Metric | Value |
|---|---|
| Stories | **11/11 done**: 8.0 UX pass (#256), 8.1 notes (#257), 8.2a drafts table (#258), 8.2b AI origin & decisions (#259), 8.3 `McpAccess` (#260), 8.4 stdio server (#261), 8.5a AI frame & inbox (#262), 8.5b deciding drafts (#263), 8.6 AI judgment lines (#264), 8.7 draft study & Registre (#265), 8.8 frozen verdict (#266) |
| Pre-epic gates | G1 catch-up review (#238–#254), G2 PRD + architecture framing (#255) |
| Workspace tests | 855 → **1449** |
| Posture floors | `@tr` 892 → **1172**; MSG inventory 139 → **251** |
| Migrations | **2**: v8 `ai_drafts` (8.2a), v9 draft-id guard trigger (8.3 G3) |
| Working mode | 8.0–8.2b with Guy; 8.3–8.8 autonomous under Guy's mandate of 2026-09-28 (decide alone, merge on green CI, report at the end) |

## 1. What went well

1. **Few interactions needed (Guy's observation).** Six stories (8.3–8.8) went from spec to merge without waiting on Guy: every open question was resolved with the most conservative option and recorded for the final report.
2. **Speed without skipping review.** The 3-layer review (G3) ran on every story and found real defects before merge: the POSIX lock loss (8.3, CRITICAL, followed by a security re-review), the Registre keyed by row position (8.7), screen and PDF disagreeing on « identique » (8.8).
3. **The asymmetry guarantee held by construction.** The AI can write nothing outside the drafts inbox: SQLite authorizer, crate dependency closure, CI suites (closure, non-exposure, metamorphic « a pending draft changes no output »).
4. **Layout defects were hunted, as Guy asked.** Every UI story's headless walk found and fixed its layout defects in-story, with a re-walk after G3 (v86/50–53, v87/50–52, v88g3).
5. **G5 held**: no provider call and no MCP registration on the real dossier during the epic.

## 2. What was challenging

1. **Layout defects are invisible to tests.** Overlapping labels (8.6), a full-width button (8.7), an inflated page and misaligned columns (8.8): all found by walks only. No UI-level harness exists; the wiring is verified by eye under Xvfb.
2. **Guy has not yet tested Epic 8.** No on-screen check since 8.5a, no PDF opened (« † », « Verdict figé »), no AI client connected, no real provider call in Journey 6 or after a freeze.
3. **Validated texts changed autonomously.** Spec 8.0 §3.3 (MCP codes), architecture A8 / A9, 8.6 AC 8 corrected; PRD FR68 left unreconciled. Guy: acceptable — to be settled during his tests.
4. **G6 now drives product choices.** The width debt set the rail to 200 px (8.5a) and moved « Valider l'étude » to its own line (8.8).
5. **Process incident (8.7).** Commit `bb85ecf` merged a failing posture test hidden by a `grep` pipeline; fixed in the next commit. Test results are now read from the summary line.

## 3. Follow-through on Epic-7 action items (G1–G9)

| # | Action | Status | Evidence |
|---|--------|--------|----------|
| G1 | Catch-up 3-layer review | ✅ Done | #238–#254 |
| G2 | Frame Epic 8 (PRD + architecture) | ✅ Done | #255 |
| G3 | Adversarial review before every merge | ✅ Done | A « G3 review » section in every 8.3–8.8 story record |
| G4 | Visual fixes re-verified on screen | ⏳ Partial | Headless re-walks after each G3; never on Guy's screen; no Epic 8 PDF seen |
| G5 | No provider call without Guy's go | ✅ Held | Provider « none » on every walk; Journey 6 fetch stubbed |
| G6 | Width at narrow windows (Guy's decision) | ❌ Open | Now shaping decisions (rail, frozen-verdict button) |
| G7–G9 | Provider failure cause, real quota test, #207 | ⏸ Not addressed | Out of Epic 8 scope |

## 4. Action items

**Critical path**

| # | Action | Owner | Success criterion |
|---|--------|-------|-------------------|
| **H1** | Epic 8 test checklist: unseen items, ⚑ decisions, v9 migration precaution | Amelia | ✅ Delivered: `epic-8-test-checklist.md` |
| **H2** | On-screen test of Epic 8 with Guy's key and AI client | Guy | Every point accepted or filed as an issue |
| **H3** | Reconcile PRD FR68, spec 8.0 §3.3, architecture A8 / A9 with what shipped, per Guy's calls | Amelia with John (PM) | One PR validated by Guy |

**Working rules**

| # | Rule |
|---|------|
| G3, G5 | Kept |
| **G4 (amended)** | Headless walk in every UI story, **plus** Guy's on-screen test at the end of each epic |
| **H4** | Read test results from the summary line; never through a pipeline that hides the exit code |

**Debt (after H2)**

| # | Item | Owner |
|---|------|-------|
| G6 | Width decision — now pressing | Guy (decision), then Amelia |
| H5 | Provenance of `current_price` / `ttm_eps` (frozen-verdict cause, 8.8 decision 4) — decide during H2 | Guy |
| H6 | Windows path never compiled or tested (8.3 restore lock window, 8.4 paths) | Amelia |
| H7 | UI-level test harness — proposal only, cost to be assessed first | Amelia |
| G7–G9 | Carried over from Epic 7 | as before |

## 5. Next epic

None planned: Epic 8 is the last epic in `epics.md`. The next work is H1–H3, then the debt above.
No significant discovery requires a replan; the discrepancies found (FR68, A8, A9, §3.3) are covered by H3.

## 6. Readiness assessment

| Dimension | Status |
|---|---|
| Stories | ✅ 11/11 done, merged (#266 last) |
| Tests & quality | ✅ 1449 tests, fmt / clippy `-D warnings` / deny green, G3 on every story; ⚠️ not yet tested by Guy → H2 |
| Deployment | ✅ N/A (local desktop, not in production; Guy builds from `main`); ⚠️ first launch migrates the dossier to v9 — back up first |
| Stakeholder acceptance | ⏳ Pending H2 |
| Technical health | ✅ Sound; ⚠️ G6, no UI harness, Windows unverified |
| Blockers | None for H2 |

## 7. Key takeaways

1. **Delegation worked** — decisions resolved conservatively and reported at the end kept Guy's involvement low without skipping review.
2. **Walks find layout defects, tests do not** — keep the in-story walk; a UI harness is the only way to move that load off the eye.
3. **Autonomy defers acceptance, it does not replace it** — the owner's on-screen test closes the epic (G4 amended, H2).
4. **Unresolved debt starts making decisions** — G6 now shapes the product; decide it rather than design around it.
