---
type: migration
title: "Migrate steadyinvest artifacts from BMAD v6 to v7"
status: done
created: 2026-12-06
---

# Migration v6 → v7: steadyinvest

**Approved by Guy on 2026-12-06**, with every proposed answer below. Before approval, only the backup and this file were written.
Rules followed: `.claude/skills/bmod-method/migration-1.toml`.

## Sources and backup

- Planning folder: `_bmad-output/planning-artifacts/`; implementation folder: `_bmad-output/implementation-artifacts/` (read from the backed-up v6 config).
- Backup: `.v6-v7-migration-backup-20261206-1739/`, with `_bmad/` as it stood before the v6 cleanup and all 118 tracked files of `_bmad-output/` (compared, identical). Git-ignored.
- Signals found: `epics.md`, `sprint-status.yaml`, and story files named `<epic>-<story>-<slug>.md`.

## Questions, with the default proposed

| # | Question | Proposed answer |
|---|---|---|
| 1 | Is all planning and implementation content in those two folders? | Yes |
| 2 | Will the work touch other repositories, or should planning have its own git history? | No: it stays in this repository |
| 3 | Statuses that disagree between a story file and `sprint-status.yaml` (4.4, 4.5, 7.0: file `review`, tracking `done`) | `done`: the tracking file is later, and their epics are closed with a retrospective |
| 4 | Story 7.5 is `done` but has no story file | Minimal `done` plan saying that the record is missing |
| 5 | `Done when` of each epic, which v6 never wrote | Drafted from the epic goal and requirements; Guy confirms them in the resulting diff |
| 6 | Fold unstarted stories' files into their entries? | Nothing to fold: 9.1 has no file |

No story is in progress or in review according to `sprint-status.yaml`.

## Target layout

```
_bmad-output/
  initiative-steadyinvest/
    initiative-steadyinvest.md      envelope: R1–R78 = FR1–FR78, constraints from the NFRs
    prd-steadyinvest/ architecture-steadyinvest/ product-brief-steadyinvest/ ux-*/ ...
    tickets/
      tickets.toml                  9 epics, in order
      epic-<slug>/
        epic-<slug>.md
        epic-<slug>-retrospective.md
        tickets/tickets.toml        one entry per story
        tickets/story-<slug>-plan.md
    archive-v6/                     epics.md and sprint-status.yaml, unchanged
  backlog/  archive/                empty, .gitkeep
  migration-v6-v7/migration-v6-v7.md
  story-automator/  test-artifacts/ left in place
```

## Documents and loose files

| From | To |
|---|---|
| `implementation-artifacts/deferred-work.md` | `initiative-steadyinvest/deferred-work.md` |
| `implementation-artifacts/epic-1-retro-2026-06-12.md` | `initiative-steadyinvest/tickets/epic-proven-ssg-core-data-foundation/epic-proven-ssg-core-data-foundation-retrospective.md` |
| `implementation-artifacts/epic-2-retro-2026-06-15.md` | `initiative-steadyinvest/tickets/epic-the-trustworthy-stock-study/epic-the-trustworthy-stock-study-retrospective.md` |
| `implementation-artifacts/epic-3-retro-2026-06-27.md` | `initiative-steadyinvest/tickets/epic-provider-data-reconciliation/epic-provider-data-reconciliation-retrospective.md` |
| `implementation-artifacts/epic-4-retro-2026-06-29.md` | `initiative-steadyinvest/tickets/epic-watchlist-single-portfolio-risk/epic-watchlist-single-portfolio-risk-retrospective.md` |
| `implementation-artifacts/epic-5-retro-2026-06-30.md` | `initiative-steadyinvest/tickets/epic-cumulative-memory-portability/epic-cumulative-memory-portability-retrospective.md` |
| `implementation-artifacts/epic-6-retro-2026-07-03.md` | `initiative-steadyinvest/tickets/epic-multi-portfolio-multi-currency-full-risk-overlay/epic-multi-portfolio-multi-currency-full-risk-overlay-retrospective.md` |
| `implementation-artifacts/epic-7-retro-2026-09-24.md` | `initiative-steadyinvest/tickets/epic-comparison-health-review-screening-reports/epic-comparison-health-review-screening-reports-retrospective.md` |
| `implementation-artifacts/epic-8-retro-2026-09-30.md` | `initiative-steadyinvest/tickets/epic-ai-assistance-over-mcp/epic-ai-assistance-over-mcp-retrospective.md` |
| `implementation-artifacts/epic-8-test-checklist.md` | `initiative-steadyinvest/tickets/epic-ai-assistance-over-mcp/epic-8-test-checklist.md` |
| `implementation-artifacts/revue-projet-2026-10-01/README.md` | `initiative-steadyinvest/revue-projet-2026-10-01/README.md` |
| `implementation-artifacts/revue-projet-2026-10-01/p1-fr01-16.md` | `initiative-steadyinvest/revue-projet-2026-10-01/p1-fr01-16.md` |
| `implementation-artifacts/revue-projet-2026-10-01/p1-fr17-32.md` | `initiative-steadyinvest/revue-projet-2026-10-01/p1-fr17-32.md` |
| `implementation-artifacts/revue-projet-2026-10-01/p1-fr33-50.md` | `initiative-steadyinvest/revue-projet-2026-10-01/p1-fr33-50.md` |
| `implementation-artifacts/revue-projet-2026-10-01/p1-fr51-64.md` | `initiative-steadyinvest/revue-projet-2026-10-01/p1-fr51-64.md` |
| `implementation-artifacts/revue-projet-2026-10-01/p1-fr65-78.md` | `initiative-steadyinvest/revue-projet-2026-10-01/p1-fr65-78.md` |
| `implementation-artifacts/revue-projet-2026-10-01/p1-nfr-succes-parcours.md` | `initiative-steadyinvest/revue-projet-2026-10-01/p1-nfr-succes-parcours.md` |
| `implementation-artifacts/revue-projet-2026-10-01/p2-ecarts-textes.md` | `initiative-steadyinvest/revue-projet-2026-10-01/p2-ecarts-textes.md` |
| `implementation-artifacts/revue-projet-2026-10-01/p3-sante-technique.md` | `initiative-steadyinvest/revue-projet-2026-10-01/p3-sante-technique.md` |
| `implementation-artifacts/sprint-status.yaml` | `initiative-steadyinvest/archive-v6/sprint-status.yaml` |
| `implementation-artifacts/tests/test-summary.md` | `initiative-steadyinvest/tickets/epic-proven-ssg-core-data-foundation/test-summary.md` (it covers Story 1.11) |
| `planning-artifacts/architecture.md` | `initiative-steadyinvest/architecture-steadyinvest/architecture-steadyinvest.md` |
| `planning-artifacts/epics.md` | `initiative-steadyinvest/archive-v6/epics.md` |
| `planning-artifacts/implementation-readiness-report-2026-06-09.md` | `initiative-steadyinvest/implementation-readiness-report-2026-06-09/implementation-readiness-report-2026-06-09.md` |
| `planning-artifacts/prd.md` | `initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md` |
| `planning-artifacts/product-brief-steadyinvest-distillate.md` | `initiative-steadyinvest/product-brief-steadyinvest/product-brief-steadyinvest-distillate.md` |
| `planning-artifacts/product-brief-steadyinvest.md` | `initiative-steadyinvest/product-brief-steadyinvest/product-brief-steadyinvest.md` |
| `planning-artifacts/research/domain-naic-better-investing-research-2026-06-05.md` | `initiative-steadyinvest/domain-naic-better-investing-research-2026-06-05/domain-naic-better-investing-research-2026-06-05.md` |
| `planning-artifacts/story-7-1-company-comparison-spec.md` | `initiative-steadyinvest/story-7-1-company-comparison-spec/story-7-1-company-comparison-spec.md` |
| `planning-artifacts/story-7-2-portfolio-health-review-spec.md` | `initiative-steadyinvest/story-7-2-portfolio-health-review-spec/story-7-2-portfolio-health-review-spec.md` |
| `planning-artifacts/story-7-3-quick-screen-spec.md` | `initiative-steadyinvest/story-7-3-quick-screen-spec/story-7-3-quick-screen-spec.md` |
| `planning-artifacts/ux-ai-assistance-surfaces.md` | `initiative-steadyinvest/ux-ai-assistance-surfaces/ux-ai-assistance-surfaces.md` |
| `planning-artifacts/ux-design-specification.md` | `initiative-steadyinvest/ux-design-specification/ux-design-specification.md` |
| `planning-artifacts/ux-entry-dialogs-refusals-cards.md` | `initiative-steadyinvest/ux-entry-dialogs-refusals-cards/ux-entry-dialogs-refusals-cards.md` |
| `planning-artifacts/ux-stock-study-screen.html` | `initiative-steadyinvest/ux-design-specification/ux-stock-study-screen.html` |
| `planning-artifacts/validation-report-2026-09-27.md` | `initiative-steadyinvest/validation-report-2026-09-27/validation-report-2026-09-27.md` |

Each main document keeps its content; it gains `type`, `title` and `created` frontmatter where missing. Retrospectives gain `epic` in theirs.
The three `story-7-*-spec.md` files are not a type that the migration knows: each moves into a folder named after it. (The approved plan left them flat at the initiative's root; `tickets.py` takes a `story-*.md` there for a misplaced ticket and refuses the tree.)

## Epics and stories

### Epic 1: Proven SSG core & data foundation

Folder `tickets/epic-proven-ssg-core-data-foundation/`, status: `done`, 11 stories.

| v6 key | Entry id | Tracking | File | v7 status | Build record |
|---|---|---|---|---|---|
| `1-1-workspace-scaffold-ci-gate-skeleton` | `1` | done | done | `done` | `story-workspace-scaffold-ci-gate-skeleton-plan.md` |
| `1-2-ssg-method-specification` | `2` | done | done | `done` | `story-ssg-method-specification-plan.md` |
| `1-3-contract-v1-versioned-types-provenance-model` | `3` | done | done | `done` | `story-contract-v1-versioned-types-provenance-model-plan.md` |
| `1-4-spike-a-dense-editable-grid-paste-a-column` | `4` | done | done | `done` | `story-spike-a-dense-editable-grid-paste-a-column-plan.md` |
| `1-5-spike-b-native-slint-draggable-judgment-line-recolor` | `5` | done | done | `done` | `story-spike-b-native-slint-draggable-judgment-line-recolor-plan.md` |
| `1-6-spike-c-exact-decimal-cagr-precision-cross-os-determinism` | `6` | done | done | `done` | `story-spike-c-exact-decimal-cagr-precision-cross-os-determinism-plan.md` |
| `1-7-core-normalization-layer` | `7` | done | done | `done` | `story-core-normalization-layer-plan.md` |
| `1-8-core-ssg-calculation-engine` | `8` | done | done | `done` | `story-core-ssg-calculation-engine-plan.md` |
| `1-9-golden-reference-studies-self-check-gate` | `9` | done | done | `done` | `story-golden-reference-studies-self-check-gate-plan.md` |
| `1-10-persistence-v1-hybrid-store-journal-identity-migrations` | `10` | done | done | `done` | `story-persistence-v1-hybrid-store-journal-identity-migrations-plan.md` |
| `1-11-verdict-integrity-coherence-invariants` | `11` | done | done | `done` | `story-verdict-integrity-coherence-invariants-plan.md` |

### Epic 2: The trustworthy Stock Study

Folder `tickets/epic-the-trustworthy-stock-study/`, status: `done`, 14 stories.

| v6 key | Entry id | Tracking | File | v7 status | Build record |
|---|---|---|---|---|---|
| `2-1-application-shell-theme-disclaimer` | `1` | done | done | `done` | `story-application-shell-theme-disclaimer-plan.md` |
| `2-2-create-save-reopen-study` | `2` | done | done | `done` | `story-create-save-reopen-study-plan.md` |
| `2-3-faithful-collapsible-ssg-form` | `3` | done | done | `done` | `story-faithful-collapsible-ssg-form-plan.md` |
| `2-4-manual-data-entry-provenance-coverage` | `4` | done | done | `done` | `story-manual-data-entry-provenance-coverage-plan.md` |
| `2-5-tri-state-validation-soft-lock` | `5` | done | done | `done` | `story-tri-state-validation-soft-lock-plan.md` |
| `2-6-numeric-judgment-inputs-verdict-zone-bar` | `6` | done | done | `done` | `story-numeric-judgment-inputs-verdict-zone-bar-plan.md` |
| `2-7-low-confidence-plausibility-surfacing` | `7` | done | done | `done` | `story-low-confidence-plausibility-surfacing-plan.md` |
| `2-8-interactive-growth-chart-draggable-judgment-line` | `8` | done | done | `done` | `story-interactive-growth-chart-draggable-judgment-line-plan.md` |
| `2-9-undo-redo-scenario-compare` | `9` | done | done | `done` | `story-undo-redo-scenario-compare-plan.md` |
| `2-10-decision-rationale-capture` | `10` | done | done | `done` | `story-decision-rationale-capture-plan.md` |
| `2-11-update-existing-study-extend-projection` | `11` | done | done | `done` | `story-update-existing-study-extend-projection-plan.md` |
| `2-12-dashboard-search-sort-filter-archive-delete` | `12` | done | done | `done` | `story-dashboard-search-sort-filter-archive-delete-plan.md` |
| `2-13-legend-empty-error-states-help-demo-verify-engine` | `13` | done | done | `done` | `story-legend-empty-error-states-help-demo-verify-engine-plan.md` |
| `2-14-neutral-voice-banned-verb-enforcement` | `14` | done | done | `done` | `story-neutral-voice-banned-verb-enforcement-plan.md` |

### Epic 3: Provider data & reconciliation

Folder `tickets/epic-provider-data-reconciliation/`, status: `done`, 6 stories.

| v6 key | Entry id | Tracking | File | v7 status | Build record |
|---|---|---|---|---|---|
| `3-1-marketdataprovider-trait-eodhd-adapter` | `1` | done | done | `done` | `story-marketdataprovider-trait-eodhd-adapter-plan.md` |
| `3-2-provider-configuration-api-keys-keychain` | `2` | done | done | `done` | `story-provider-configuration-api-keys-keychain-plan.md` |
| `3-3-manual-refresh-recompute-freshness` | `3` | done | done | `done` | `story-manual-refresh-recompute-freshness-plan.md` |
| `3-4-non-destructive-reconciliation` | `4` | done | done | `done` | `story-non-destructive-reconciliation-plan.md` |
| `3-5-graceful-provider-failure` | `5` | done | done | `done` | `story-graceful-provider-failure-plan.md` |
| `3-6-annual-update-journey` | `6` | done | done | `done` | `story-annual-update-journey-plan.md` |

### Epic 4: Watchlist & single-portfolio risk

Folder `tickets/epic-watchlist-single-portfolio-risk/`, status: `done`, 7 stories.

| v6 key | Entry id | Tracking | File | v7 status | Build record |
|---|---|---|---|---|---|
| `4-1-watchlist-management` | `1` | done | done | `done` | `story-watchlist-management-plan.md` |
| `4-2-neutral-buy-zone-alerts` | `2` | done | done | `done` | `story-neutral-buy-zone-alerts-plan.md` |
| `4-3-single-portfolio-holdings-register` | `3` | done | done | `done` | `story-single-portfolio-holdings-register-plan.md` |
| `4-4-manual-price-refresh-per-holding-zones` | `4` | done | review | `done` | `story-manual-price-refresh-per-holding-zones-plan.md` |
| `4-5-trailing-stop-per-holding` | `5` | done | review | `done` | `story-trailing-stop-per-holding-plan.md` |
| `4-6-simple-capital-at-risk` | `6` | done | done | `done` | `story-simple-capital-at-risk-plan.md` |
| `4-7-neutral-sell-stop-triggers-manual-actions` | `7` | done | done | `done` | `story-neutral-sell-stop-triggers-manual-actions-plan.md` |

### Epic 5: Cumulative memory & portability

Folder `tickets/epic-cumulative-memory-portability/`, status: `done`, 6 stories.

| v6 key | Entry id | Tracking | File | v7 status | Build record |
|---|---|---|---|---|---|
| `5-1-reopen-confront-past-judgment-vs-reality` | `1` | done | done | `done` | `story-reopen-confront-past-judgment-vs-reality-plan.md` |
| `5-2-export-import-single-study` | `2` | done | done | `done` | `story-export-import-single-study-plan.md` |
| `5-3-export-import-whole-journal` | `3` | done | done | `done` | `story-export-import-whole-journal-plan.md` |
| `5-4-restore-from-backup` | `4` | done | done | `done` | `story-restore-from-backup-plan.md` |
| `5-5-journal-location-recent-journals-sync-safety` | `5` | done | done | `done` | `story-journal-location-recent-journals-sync-safety-plan.md` |
| `5-6-pdf-export-of-study` | `6` | done | done | `done` | `story-pdf-export-of-study-plan.md` |

### Epic 6: Multi-portfolio, multi-currency & full risk overlay

Folder `tickets/epic-multi-portfolio-multi-currency-full-risk-overlay/`, status: `done`, 9 stories.

| v6 key | Entry id | Tracking | File | v7 status | Build record |
|---|---|---|---|---|---|
| `6-1-multiple-portfolios-one-per-bank` | `1` | done | done | `done` | `story-multiple-portfolios-one-per-bank-plan.md` |
| `6-2-multi-currency-holdings` | `2` | done | done | `done` | `story-multi-currency-holdings-plan.md` |
| `6-3-transaction-ledger-partial-sells-weighted-average-cost-basis` | `3` | done | done | `done` | `story-transaction-ledger-partial-sells-weighted-average-cost-basis-plan.md` |
| `6-4-dividends-gross-study-net-reinvestable` | `4` | done | done | `done` | `story-dividends-gross-study-net-reinvestable-plan.md` |
| `6-5-fx-acquisition-consolidation` | `5` | done | done | `done` | `story-fx-acquisition-consolidation-plan.md` |
| `6-6-capital-at-risk-per-currency-bank-global` | `6` | done | done | `done` | `story-capital-at-risk-per-currency-bank-global-plan.md` |
| `6-7-concentration-check-diversify-by-size` | `7` | done | done | `done` | `story-concentration-check-diversify-by-size-plan.md` |
| `6-8-replacement-candidate-surfacing-on-sell` | `8` | done | done | `done` | `story-replacement-candidate-surfacing-on-sell-plan.md` |
| `6-9-provider-fallback-chain-rate-limit-batching` | `9` | done | done | `done` | `story-provider-fallback-chain-rate-limit-batching-plan.md` |

### Epic 7: Comparison, health review, screening & reports

Folder `tickets/epic-comparison-health-review-screening-reports/`, status: `done`, 6 stories.

| v6 key | Entry id | Tracking | File | v7 status | Build record |
|---|---|---|---|---|---|
| `7-0-ux-pass-entry-dialogs-refusals-cards` | `0` | done | review | `done` | `story-ux-pass-entry-dialogs-refusals-cards-plan.md` |
| `7-1-company-comparison` | `1` | done | done | `done` | `story-company-comparison-plan.md` |
| `7-2-portfolio-health-review` | `2` | done | done | `done` | `story-portfolio-health-review-plan.md` |
| `7-3-discovery-screening-quick-screen` | `3` | done | done | `done` | `story-discovery-screening-quick-screen-plan.md` |
| `7-4-additional-provider-adapters` | `4` | done | done | `done` | `story-additional-provider-adapters-plan.md` |
| `7-5-pdf-print-other-forms` | `5` | done | (no file) | `done` | minimal plan, record missing |

### Epic 8: AI assistance over MCP

Folder `tickets/epic-ai-assistance-over-mcp/`, status: `done`, 11 stories.

| v6 key | Entry id | Tracking | File | v7 status | Build record |
|---|---|---|---|---|---|
| `8-0-ux-pass-ai-assistance-surfaces` | `0` | done | done | `done` | `story-ux-pass-ai-assistance-surfaces-plan.md` |
| `8-1-study-notes` | `1` | done | done | `done` | `story-study-notes-plan.md` |
| `8-2a-drafts-table` | `2a` | done | done | `done` | `story-drafts-table-plan.md` |
| `8-2b-ai-origin-staleness-and-decisions` | `2b` | done | done | `done` | `story-ai-origin-staleness-and-decisions-plan.md` |
| `8-3-mcp-access-gated-access-surface` | `3` | done | done | `done` | `story-mcp-access-gated-access-surface-plan.md` |
| `8-4-steadyinvest-mcp-stdio-server` | `4` | done | done | `done` | `story-steadyinvest-mcp-stdio-server-plan.md` |
| `8-5a-ai-frame-and-draft-inbox` | `5a` | done | done | `done` | `story-ai-frame-and-draft-inbox-plan.md` |
| `8-5b-deciding-drafts` | `5b` | done | done | `done` | `story-deciding-drafts-plan.md` |
| `8-6-ai-judgment-lines` | `6` | done | done | `done` | `story-ai-judgment-lines-plan.md` |
| `8-7-draft-study-end-to-end-and-drafts-record` | `7` | done | done | `done` | `story-draft-study-end-to-end-and-drafts-record-plan.md` |
| `8-8-frozen-decision-time-verdict` | `8` | done | done | `done` | `story-frozen-decision-time-verdict-plan.md` |

### Epic 9: Getting started & ergonomics

Folder `tickets/epic-getting-started-ergonomics/`, status: no status line (v6 `backlog`), 1 story.

| v6 key | Entry id | Tracking | File | v7 status | Build record |
|---|---|---|---|---|---|
| `9-1-set-up-the-ai-from-settings` | `1` | backlog | (no file) | none | entry only, no plan |

Notes:

- Every entry keeps its v6 key as `v6_key`. Plans keep all criteria, history and review findings; the criteria in `epics.md` are merged in.
- Epics 6 and 7 are only outlined in `epics.md`, so their entries are written from the story files. Story 7.0 is in no outline and is also written from its file.
- Story 9.1 keeps its full acceptance criteria and its open questions Q1–Q4 in its entry. They are still Guy's to answer.
- `after` links are written only where `epics.md` states the dependency (for example, Epic 4 on Epics 1 and 3).
- **Baselines:** no story file has a `baseline_commit` or `baseline_revision` field. None will be invented; each missing one is listed in the final report.

## Left in place

- `story-automator/`: logs of a module that is no longer installed; the migration does not recognize them.
- `test-artifacts/`: Test Architect's configured folder, currently empty.

## References

- Inside the store: live paths to the moved documents are rewritten, and relative links are recomputed. Archived files stay unchanged. Line numbers quoted in old stories (`epics.md l.1342`) are history and stay as written.
- Outside the store, the migration edits nothing. To update afterwards:
  - `README.md` lines 53, 57, 90 and 91
  - `docs/guide-ia.md` line 350
  - `docs/spikes/spike-c-decimal-cagr-determinism.md` line 98
  - `docs/on-display-walk-epics-5-6.md` line 74 mentions the sprint-status history in prose, without a path

## Configuration

- `_bmad/custom/config.user.toml`: `active_initiative = "initiative-steadyinvest"` under `[core]`. This file is git-ignored, so it applies to this machine only.
- No change to `core.output_folder`, `modules.tea.test_artifacts` or the review checklist override: none of their paths move.

## Execution

On `chore/bmad-update`, after approval: moves with `git mv`, one commit per step (documents, ticket tree, loose files, path rewrites, configuration and cleanup), nothing pushed, the backup never staged. Then every item of the migration's checklist is run and its result recorded here, including `tickets.py status` and the story count (71 stories: 70 done, 1 not started).

## Verification record

Run on 2026-12-06, after the last move.

| Check | Result |
|---|---|
| Every v6 file is in its planned place or left in place | Pass: 118 of 118 |
| Content kept | Pass: compared with the backup, only rewritten paths and added headers or criteria differ |
| Document folders | Pass: each holds a main file of the same name. `revue-projet-2026-10-01/` is evidence, moved unchanged; its `README.md` is its index |
| Dated versions of one document | None found; `archive/` is empty |
| `tickets.py status` | Pass: 71 stories, 70 done, 1 planned (9.1), as in `sprint-status.yaml` |
| One entry per story, one plan per build record, no epic story files | Pass: 71 entries, 70 plans (69 moved, 1 minimal for 7.5) |
| Plan types and statuses | Pass: all 70 `done`; 4.4, 4.5 and 7.0 as approved |
| Baselines | None recorded in v6. All 70 plans lack `baseline_revision`; none was inferred |
| Retrospectives | Pass: 8, each in its epic with `epic` and `date`; no verdict added |
| Requirement coverage (`tickets.py trace`) | Pass: clean, R1–R78 covered. Entry `covers` come from the FRs each story cites, completed from the coverage map where a story cites none. 1.1, 1.4, 1.5, 7.0 and 7.4 cover no requirement |
| Pre-release spec folders | None |
| Live paths | Pass: none dead. Six prose mentions of the old folders stay as history (stories 1.1, 1.9, 1.10 and two reports of the project review) |
| Active initiative and output folder | Pass: `tickets.py next` finds 9.1 without a folder argument |
| Module config paths | Pass: none moved; `test-artifacts/` is still Test Architect's folder |
| Repository | Pass: same repository, nothing pushed |
| Backup | Pass: holds all 118 files as they were; in no commit |

Open for Guy: confirm the `Done when` of each epic, and answer Q1–Q4 of Story 9.1.
