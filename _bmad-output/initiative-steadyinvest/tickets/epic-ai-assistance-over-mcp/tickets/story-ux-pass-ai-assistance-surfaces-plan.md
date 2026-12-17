---
title: "UX pass — AI-assistance surfaces"
type: feature
ticket: '0'
status: done
---

# Story 8.0 — UX pass: AI-assistance surfaces

Status: done — spec validated by Guy 2026-09-27 (« défauts partout »: Q1–Q16 defaults adopted); stories 8.3 (`identifier_invalid`) and 8.6 (Q13 chart lines) amended in epics.md; closes with PR #256

## Story

As Guy,
I want every Epic 8 surface designed and worded before it is built,
so that the inbox, the AI marks, the notes and the frozen verdict fit the app as the 7.0 pass
made Epic 7 fit — neutral voice, colour budget, keyboard-first.

Spec: `_bmad-output/initiative-steadyinvest/ux-ai-assistance-surfaces/ux-ai-assistance-surfaces.md` (this story's deliverable;
no code). Origin: G2 (PR #255, merged 2026-09-27), owner decisions O1–O7, D1–D11.

## Acceptance Criteria (epics.md, Story 8.0)

1. **AC1 — Surfaces specified** with layouts and states (empty, loading, « indisponible »,
   refused): the Propositions destination with its « À traiter » and « Registre » views (spec
   §5.1–5.2), the pinned-area order (§5.3), the study reminder and the draft-study signal (§5.4),
   the `AiFrame` and its exemptions (§4.1), chart lines and action chips for judgment drafts (§5.5),
   notes (§5.6), history (§5.7), the ★ cell mark and its confusability entry (§5.8), « Valider
   l'étude » and the frozen/current comparison (§5.9), keyboard (§6).
2. **AC2 — French wording** fixed as one list (§3.3) incl. MCP refusal reasons and their language
   (French message + English code); open choices listed with defaults (§9 Q1–Q16).
3. **AC3 — Report impact decided** (§7): study PDF (Helvetica/WinAnsi only) — notes not printed,
   AI-origin figures « † » with a legend, frozen verdict block with « • » markers; comparison and
   review unchanged by decision.
4. **AC4 — UX spec updated:** the "margin voice"/"clerk of memory" passages marked superseded; the
   "no suggested line" statements qualified with the [P4] labelled, dotted, inert AI line; UX-DR30
   in `epics.md` points to the addendum.
5. **AC5 — Validated by Guy** in the spec PR (answers to Q1–Q16 folded into §3.3 before merge).

## Tasks / Subtasks

- [x] Task 1 — Read the real UI (nav rail `app.slint`, `study_screen.slint` incl. `RationaleNote`,
  verdict bar, notice slot, history panel; `ModalDialog`, `PanelCard`, `StatusBand`,
  `editable_cell` marker columns, `trust_markers`, `growth_chart` #121 selector, `pe_history_chart`
  #115, `judgment_field` « hist. » chip; `report/src/pdf.rs` WinAnsi encoding) and ground every
  placement in it.
- [x] Task 2 — Write the addendum (`ux-ai-assistance-surfaces.md`, modelled on
  `ux-entry-dialogs-refusals-cards.md`).
- [x] Task 3 — Mark superseded / qualify passages in `ux-design-specification.md` (7 edits, each
  tagged G2 2026-09-27); point UX-DR30 to the addendum.
- [x] Task 3b — G3 review of the draft (e7afcd9) applied as revision 2: glyph « ★ » (« ◆ » is the
  app's alert glyph), AI-text containment + exemptions, cause-neutral stale wording, frozen/current
  table rows, WinAnsi PDF markers, dotted AI line + per-field action chips, StatusBand action slot,
  missing strings, one Propositions card with « À traiter » / « Registre » views, pinned-area
  order; Q12–Q15 added.
- [x] Task 3c — re-review of rev. 2 (7e2da76) applied as rev. 3: glyph « ★ » (Inter covers it;
  « ✦ » is in no bundled font), PDF substitutes for « → »/« ≥ », AiFrame in the draft-study create
  form, missing strings, « Verdict » row, stale confirm names its target; Q16 added.
- [ ] Task 4 — Guy's review of the spec PR; fold his answers to Q1–Q16 into §3.3; merge.
- [ ] Task 5 — After merge: status → done; the UI stories (8.1, 8.5a, 8.5b, 8.6, 8.7, 8.8) copy
  §3.3 verbatim. If Q13's default holds, amend Story 8.6 (a forecast P/E becomes a chart line).

## Dev Notes

- Nav re-index: « Propositions » becomes destination 4, « Réglages » 4 → 5: `app.slint` screen
  block + a new arm `4` in `wiring/mod.rs` (5 falls through `_`). The rail count is a separate
  label; the top-bar title stays plain.
- `StatusBand` gains an optional action slot (8.5a; reused by 8.8).
- 8.3 must add the ticker/currency identifier check (`identifier_invalid`) that the AiFrame
  exemption for draft-study identifiers relies on.
- The ★ cell mark shares the trailing-bottom slot with the stale « ◦ »; exclusive because a
  validated AI value is manual (freshness `Current`) — 8.5b verifies against `contract/src/cell.rs`.
  « ★ » (U+2605) is covered by the bundled Inter (fontTools check); « ✦ » was not (Q16).
- PDF: Helvetica / WinAnsi only (`winansi_byte`) → « † » (0x86) and « • » (0x95).
- Slint `Path` has no dash attribute → the dotted AI line is built as segments in
  `viewmodel/chart.rs` (§1 lines and seeds are solid; the §3 judged-low P/E is dashed — dots are free on both).

## Dev Agent Record

- 2026-09-27: spec drafted by Claude (fork of the G2 session); no code.
- 2026-09-27: revision 2 after the G3 review of e7afcd9.
- 2026-09-27: revision 3 after the re-review of 7e2da76.

### File List
- `_bmad-output/initiative-steadyinvest/ux-ai-assistance-surfaces/ux-ai-assistance-surfaces.md` (new)
- `_bmad-output/initiative-steadyinvest/ux-design-specification/ux-design-specification.md` (superseded / [P4] marks)
- `_bmad-output/initiative-steadyinvest/archive-v6/epics.md` (UX-DR30 pointer)
- `_bmad-output/initiative-steadyinvest/archive-v6/sprint-status.yaml` (8-0, epic-8 → in-progress)

## Criteria from the v6 epics file

Story 8.0, as `epics.md` stated it; merged here by the v6 to v7 migration.

As Guy,
I want every Epic 8 surface designed and worded before it is built,
So that the inbox, the AI marks and the notes fit the app as the 7.0 pass made Epic 7 fit.

**Acceptance Criteria:**

**Given** the PRD (FR13, FR17, FR33, FR64, FR69–FR78) and architecture §Phase 4
**When** the UX addendum is written and validated by the owner in its own PR (like PR #206)
**Then** it specifies, with layouts and states (empty, loading, « indisponible », refused):
- the **draft inbox**: where it lives (nav-rail entry and/or badge, pending count), its list, and the side-by-side current vs proposed view;
- the **reminder** in a study with pending drafts, and where a pending draft *study* is signalled;
- the **AI frame**: label, disclaimer, layout; how a pending judgment draft that is not a chart line shows on the study;
- the **AI judgment line** on the chart: style, label, non-colour cue (NFR-U1), and the "placed by AI" annotation after validation;
- the **AI-origin mark** on a validated cell (visible origin, cleared by the next owner edit) and its confusability-gate entry (UX-DR15);
- **study notes**: place relative to the rationale (`RationaleNote`), entry through a titled dialog (7.0 AC1), deletion confirmation;
- the **drafts record** view and its filters, and how processed drafts appear in a study's history;
- the **« Valider l'étude »** action (Story 8.8): where it sits, its disabled state with the reason when the verdict is not full, and how the frozen and current verdicts are shown side by side when they differ (labels, highlighted items, cause), on screen and in the study PDF;
- keyboard operation of every one of these surfaces (NFR-U2);
**And** it fixes the French wording (« IA » or « AI », « brouillon » or « proposition », « périmé », « validé puis annulé »…) as a list the UI stories copy verbatim, and the language of MCP refusal reasons
**And** it decides the report impact: whether the study PDF (5.6) and the comparison (7.1) show notes, AI-origin marks and the "placed by AI" annotation — "unchanged, by decision" is an acceptable answer, but it is written down
**And** `ux-design-specification.md` marks the superseded "margin voice" passages and qualifies "no suggested line" with the [P4] framed, inert AI line; UX-DR30 in `epics.md` points to the addendum.
