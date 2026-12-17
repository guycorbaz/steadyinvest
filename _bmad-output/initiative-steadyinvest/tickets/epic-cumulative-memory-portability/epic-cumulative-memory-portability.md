---
type: epic
title: "Cumulative memory & portability"
parent: initiative-steadyinvest
covers: [R50, R52, R59, R60, R61, R63, R66, R67]
sources: [_bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md]
after: []
status: done
risk: low
---

# Cumulative memory & portability

## Description

The journal becomes an appreciating, portable, safe asset.

## Outcome

Guy confronts past judgments with what happened, and can move, back up, restore and print his journal.

## Requirements

- R1 (parent R50): [P1] The user can reopen a past study and **visually compare** its recorded projection to the security's actual trajectory since. The recorded projection is the frozen verdict's band, dated the validation; a study never validated shows today's band, said as such and dated its creation (réconcilié 2026-10-01 : PR #280). The trajectory holds the closes recorded at each refresh, no backfill (story 5.1). Décision en attente (Guy) : une re-validation déplace la date de décision (les décisions antérieures ne restent que dans l'historique).
- R2 (parent R52): [P1] The user can **print / export to PDF a Stock Study** in a layout close to the original form, using neutral labels and **no NAIC marks/logos or verbatim instructional text**.
- R3 (parent R59): [P1] The user can **export/import a single study** to a portable versioned file (round-trip preserves identity), enabling golden-study and seeding.
- R4 (parent R60): [P1] The user can **export/import the whole journal** in a versioned format, validated on import (reject/migrate on version mismatch); the export and backups include AI drafts [P4] (pending, validated, validated then undone, rejected). An older build refuses an export carrying the drafts table; notes, AI marks and the frozen verdict, additive fields of the study, are dropped by an older build without a refusal (réconcilié 2026-10-01 : D9 withdrawn 2026-09-27, story 8.1 — corrects the « older builds refuse exports carrying notes/AI marks/drafts » of the G2 round-3 entry).
- R5 (parent R61): [P1] The user can **restore from a backup** with integrity and version-compatibility checks before overwrite.
- R6 (parent R63): [P1] The user can configure providers/keys, the single global reference currency, risk thresholds, the label set (NAIC↔neutral) and locale number format — without a blocking setup flow. The zone nouns follow the active label set on every screen of the NAIC methodology and in its PDF — the study (SSG), the Comparison (Stock Comparison Guide), the portfolio Revue — with no exception; the screens outside the methodology stay neutral whatever the set: quick screen, criblage, holdings, watchlist, AI proposals, and the MCP server's codes (low / middle / high) (réconcilié 2026-10-01 : PR #275; owner decision Guy 2026-10-01, replacing the 2026-09-26 one that kept the Comparison and the PDFs neutral).
- R7 (parent R66): [P1] The journal is kept in a **portable local store** an external system (e.g. file sync) can back up.
- R8 (parent R67): [P1] The user can **choose the journal directory**; the app remembers recent journals and **reopens the last-used journal on launch**. The pointer `(journal_id, last-seen-version)` lives in per-machine app-config (via `directories`), **never inside the journal**. A **single-instance lock** guards the open journal. The app **detects a sync folder** (Synology/Dropbox/OneDrive/iCloud) and warns, keeping the **live DB local** with **versioned backups** to the sync folder (SQLite `journal_mode=DELETE/TRUNCATE`). As delivered, the journal opens in place in `DELETE` mode and the local-DB-plus-backups scheme is a recommendation in the warning; backups are manual, beside the journal (réconcilié 2026-10-01 : story 5.5 scope decision). (New requirement; arch ADD7/ADD8; GitHub issue #2.) **[P4]:** draft writes arriving through MCP never corrupt or race the open session.

## Constraints

- NFR-R5: Export/import and restore **verify integrity and schema version**; a mismatched or corrupt file is rejected with a clear message, never partially applied.
- NFR-U3: On-screen and printed layouts stay **recognizably close to the original form** (functional layout) with neutral labels.

## Done when

- A past study's projection is shown against the security's actual trajectory.
- A study and a whole journal survive an export and import round trip; a corrupt or mismatched file is refused whole (NFR-R5).
- A restore checks integrity and version before it overwrites anything.
- A study exports to a neutral PDF that stays readable in greyscale.

## References

- parent — _bmad-output/initiative-steadyinvest/initiative-steadyinvest.md, section Requirements
- prd — _bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md, section Functional Requirements
- architecture — _bmad-output/initiative-steadyinvest/architecture-steadyinvest/architecture-steadyinvest.md
- design — _bmad-output/initiative-steadyinvest/ux-design-specification/ux-design-specification.md

## Notes

- Retrospective: epic-cumulative-memory-portability-retrospective.md
- Assumption: `Done when` was drafted by the v6 to v7 migration from the epic goal and its requirements; v6 had none. Guy confirms it.
