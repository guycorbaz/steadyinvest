---
type: epic
title: "AI assistance over MCP (human-gated drafts)"
parent: initiative-steadyinvest
covers: [R13, R14, R15, R17, R20, R21, R22, R33, R49, R51, R55, R60, R64, R65, R67, R68, R69, R70, R71, R72, R73, R74, R75, R76, R77, R78]
sources: [_bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md]
after: []
status: done
risk: low
---

# AI assistance over MCP (human-gated drafts)

## Description

No AI runs inside the app. A separate stdio MCP server lets the owner's AI client read the dossier's
studies and propose drafts; nothing enters the dossier without the owner's hand. Asymmetry and
portfolio non-exposure hold **by construction** (SQLite authorizer + crate dependency closure),
proven by CI suites. Order matters: the UX pass (8.0) comes first; notes (8.1, no AI) and the
headless data model and access surface (8.2a–8.3) precede the binary (8.4) and the UI (8.5a–8.7).

## Outcome

Guy's AI client reads his studies and proposes commented drafts over a local MCP server, and nothing takes effect until he validates it.

## Requirements

- R1 (parent R13): [P1] All **app-generated** signals are **neutral** — no app output contains an action/recommendation verb from the banned-verb list in Appendix A (verifiable). AI-origin text is third-party content: always shown inside a frame labelled "AI" with the disclaimer, not subject to the banned-verb gate, and never restyled as an app signal.
- R2 (parent R14): [P4] The MCP surface is **verifiably draft-only** — any write outside the draft inbox (studies, cells, judgments, verdicts, notes, transactions, portfolio) is rejected and logged; drafts take effect only on the owner's validation in the UI.
- R3 (parent R15): [P1] The user can auto-fetch a security's fundamentals, prices and estimates from a configured provider. A fetch is user-initiated only, never through MCP.
- R4 (parent R17): [P1] Each data cell carries an independently queryable **source** (provider/manual/derived). **[P4]:** a validated AI draft is an owner entry — source manual, reconciled as manual (FR22), review tag `?` (FR74) — and shows its AI origin (client, model, validation date) until the owner next edits the value; the AI origin is not a separate source.
- R5 (parent R20): [P1] Each cell (and the study as a whole) carries a **tri-state review tag** — `none` / `? to-review` / `✓ validated` — with a **soft-lock**: a `✓` cell must be explicitly un-validated (→ `?`) before its value can be edited, and a refresh that diverges from a validated value keeps the `✓` and the value, and parks the provider value beside it as pending, for the owner to accept or keep (réconcilié 2026-10-01 : issue #110 option b — PR #123, BEHAVIOR CHANGE; was « auto-tags it `✓→?` »). (Supersedes the original binary auto-reset wording; see GitHub issue #1.) A validated AI value [P4] enters with review tag `?`, also on a `✓` cell without prior un-validation (FR74).
- R6 (parent R21): [P1] The user can trigger a **manual refresh** of provider data; a refresh is user-initiated only, never through MCP.
- R7 (parent R22): [P1] On refresh, a **manual value takes precedence** over a fetched value while the fetched value is preserved (non-destructive reconciliation). A validated AI value [P4] reconciles as a manual value.
- R8 (parent R33): [P1] The system never sets a judgment for the owner: an untouched judgment line starts from a dimmed **derived seed** (least-squares line of EPS high/low on the growth chart, historical average P/E on the valuation chart) and a one-click « hist. » value to adopt; a seed never feeds the evaluation, the verdict or an alert until the owner sets or adopts the value (réconcilié 2026-10-01 : issue #121, PR #137, #213/#214; was « never auto-places or suggests a judgment line »). **[P4]:** an AI-proposed judgment (FR72) is shown on the chart as a line annotated "AI" beside the owner's; while pending it changes no verdict, zone or alert. Once validated it becomes the study's judgment and keeps the annotation "placed by AI" with its validation date until the owner next moves or edits it.
- R9 (parent R49): [P1] The user can capture a **decision rationale** as a first-class field on studies and transactions. **[P4]:** study notes (FR78) and processed AI drafts are preserved in the study history.
- R10 (parent R51): [P1] The system durably preserves the **time-series** of judgments, provenance, validation and rationale. **[P4]:** it also preserves study notes (FR78) and processed AI drafts.
- R11 (parent R55): [P1] The user can **delete or archive** a study (with confirmation); deletions never corrupt the journal time-series. **[P4]:** deleting a study also deletes its AI drafts, as it does its judgment history.
- R12 (parent R60): [P1] The user can **export/import the whole journal** in a versioned format, validated on import (reject/migrate on version mismatch); the export and backups include AI drafts [P4] (pending, validated, validated then undone, rejected). An older build refuses an export carrying the drafts table; notes, AI marks and the frozen verdict, additive fields of the study, are dropped by an older build without a refusal (réconcilié 2026-10-01 : D9 withdrawn 2026-09-27, story 8.1 — corrects the « older builds refuse exports carrying notes/AI marks/drafts » of the G2 round-3 entry).
- R13 (parent R64): [P1] A disclaimer (educational, not a financial advisor) is **always visible** — including in the draft inbox and beside every AI-origin item [P4]; the app's own outputs never issue recommendations, and AI proposals are always labelled as such.
- R14 (parent R65): [P1] The user can run the full study and portfolio-risk workflow **offline**; the only online action is a user-initiated refresh. AI assistance [P4] is optional; no workflow requires it.
- R15 (parent R67): [P1] The user can **choose the journal directory**; the app remembers recent journals and **reopens the last-used journal on launch**. The pointer `(journal_id, last-seen-version)` lives in per-machine app-config (via `directories`), **never inside the journal**. A **single-instance lock** guards the open journal. The app **detects a sync folder** (Synology/Dropbox/OneDrive/iCloud) and warns, keeping the **live DB local** with **versioned backups** to the sync folder (SQLite `journal_mode=DELETE/TRUNCATE`). As delivered, the journal opens in place in `DELETE` mode and the local-DB-plus-backups scheme is a recommendation in the warning; backups are manual, beside the journal (réconcilié 2026-10-01 : story 5.5 scope decision). (New requirement; arch ADD7/ADD8; GitHub issue #2.) **[P4]:** draft writes arriving through MCP never corrupt or race the open session.
- R16 (parent R68): [P4] The **decision-time verdict is frozen and immutable** — stamped with `method_version`, the `inputs_hash`, the exact load-bearing inputs and the date (a study verdict involves no FX, NFR-C4; "dated FX" applies only if a consolidated figure is ever frozen) — and is the **only verdict persisted**. The current verdict is **always computed live** and shown, never persisted; whenever it differs from the frozen one (facts, `inputs_hash` or `method_version`) the study shows both, labelled « figé (<method_version>, <date>) » and « actuel (<method_version>, aujourd'hui | provisoire | retenu) », e.g. « figé (ssg-1.2.0, 30/09) » on screen (réconcilié 2026-10-01 : D11 / architecture A13 / story 8.8 decision 1; delivered in Epic 8 [P4], was labelled [P1]; was « recomputed on demand, never automatic, compare offered on a `method_version` change »). (New requirement; arch ADD10; GitHub issue #3.) **Decision time (owner, 2026-09-27):** the verdict is frozen when the owner **validates the study** with an explicit action, available only when the verdict is full (every load-bearing input `✓`); validating again later replaces the frozen verdict, the previous one stays in the study history (FR51). Whenever the current verdict later differs from the frozen one — after a refresh, an owner edit or a method change — the difference is **highlighted**, naming what changed and why where known (FR29), neutrally. **[P4]:** no verdict is frozen or changed through MCP; the MCP read returns the frozen verdict beside the current one. (Delivered in Epic 8, Story 8.8.)
- R17 (parent R69): [P4] An AI client can read, through MCP, the dossier's studies — data cells, provenance, judgments, study rationale, notes, judgment history and computed outputs (zones, upside/downside ratio, 5-year potential, verdict and its state) — and the record of drafts (FR77); the portfolio (holdings, transactions, dividends), the watchlist, keys and configuration are never exposed. The MCP server serves the last-used dossier, also while the app is closed, and every response names the dossier (identity and location) it read.
- R18 (parent R70): [P4] An AI client can submit a **draft study** (security identifier, proposed native currency, optional company name, mandatory comment) to the draft inbox; it creates no study until validated, and is refused if the dossier already holds a study, or a pending draft study, for the same security in the same currency (identifier compared case-insensitively). Validating it opens the ordinary create-study dialog prefilled with the proposal, which the owner confirms; the duplicate check runs again at that moment.
- R19 (parent R71): [P4] An AI client can submit a **draft note** on an existing study, with a mandatory comment.
- R20 (parent R72): [P4] An AI client can submit a **draft cell value**, judgment values included, with a mandatory comment. While pending it changes no value, line, zone, alert or verdict; a judgment draft is shown on the chart as an AI-annotated line beside the owner's (FR33). A target holds at most **one pending draft**: a second one is refused. Market facts written by the provider (current price, TTM EPS) are not draftable. A pending draft whose target changed meanwhile (owner edit or refresh) is marked **stale**; the owner can still validate it after an explicit confirmation, or reject it; a draft whose target no longer exists cannot be validated.
- R21 (parent R73): [P4] The owner can review pending drafts in a **dossier-level inbox**, with a reminder in each concerned study, showing for each draft its AI origin (client + model), comment, target, and current vs proposed value side by side. Drafts submitted while the app is closed appear at its next opening.
- R22 (parent R74): [P4] The owner can **validate or reject each draft individually** (no bulk action), in **≤ 2 actions**, with current and proposed values side by side. Validation applies the draft as an owner entry (FR17) with review tag `?` in every case — also on an untagged cell or when the value is unchanged — and visible AI origin; on a validated (`✓`) cell it needs no prior un-validation and moves the cell to `?`; a stale draft needs an explicit confirmation (FR72). A validation is undoable like any owner edit (FR32), and an undone validation is recorded as such (FR77); a validated draft study is reversed by deleting the study it created (FR55). Editing a draft before validation makes it the owner's own entry; validating a draft study does not add it to the watchlist.
- R23 (parent R75): **[P4] (scope note):** Search objectives (market, potential growth, upside/downside ratio…) are given to the AI in its client session; the dossier does not store them in Phase 4.
- R24 (parent R76): [P4] Provider data is fetched only on the owner's action: after validating a draft study the owner fetches it as for any study, and the fetched data then becomes readable through MCP; no MCP request can trigger a provider call.
- R25 (parent R77): [P4] The system keeps a durable **record of every draft** (origin, comment, content, timestamps, outcome — pending, validated, validated then undone, rejected — and, at decision time, whether it was stale or edited before validation) that the owner can view and the AI can read; the drafts of a deleted study are deleted with it (FR55).
- R26 (parent R78): [P4] The owner can **create, edit and delete notes** attached to a study; a deleted note leaves the study but remains in its history (FR51).

## Constraints

- NFR-S1: Provider API keys live **only in the OS secret store** — never in the repo, plaintext config, logs, exports, backups or MCP responses.
- NFR-S2: **No telemetry/analytics**; the app's only network calls are user-initiated provider/FX fetches. The MCP server is not network-exposed in the current setup.
- NFR-S3: All persistent data is **local**. Beyond the chosen provider (under the user's own key), study data may leave the machine only through the AI client the owner chooses; portfolio data never leaves it through MCP. Accepted residue: free text (study rationale, notes) may mention positions and so partially reveal the portfolio to the AI.
- NFR-S4: The MCP surface never returns the portfolio (holdings, transactions, dividends), the watchlist, keys or configuration — verified by tests over every MCP resource and tool. The dossier's identity (its `journal_id` and path), which every response names (FR69), is not configuration.
- NFR-R2: Writes are **crash-safe/atomic** — an interrupted operation never corrupts the journal. Draft writes through MCP [P4] are atomic and never corrupt or race the open session.
- NFR-R3: Schema migrations are **forward-safe**; an older journal always opens (or is migrated) in a newer build, with **no data loss**.
- NFR-R4: Reconciliation **never destroys** a manual value or judgment; the provider value is preserved alongside.
- NFR-R5: Export/import and restore **verify integrity and schema version**; a mismatched or corrupt file is rejected with a clear message, never partially applied.
- NFR-X1: **Identical behavior and numeric results** across Windows, macOS, Linux.
- NFR-U1: Buy/hold/sell zones are distinguishable **without relying on color alone** (color-blind-safe palette + a secondary cue) — color carries decision meaning.
- NFR-U2: Primary study and data-entry workflows are **fully keyboard-operable**.
- NFR-M2: The data contract carries an explicit `schema_version`; any breaking change ships a migration.
- NFR-A1: Capability asymmetry holds **by construction**, not by prompt: the only write the MCP surface offers is draft creation; every other write is rejected and logged (CI suite).
- NFR-A2: Portfolio non-exposure holds **by construction**: the portfolio (holdings, transactions, dividends), the watchlist, keys and configuration are absent from the MCP surface (whole-surface test).
- NFR-A3: No provider call is reachable from MCP (tested).
- NFR-A4: Every draft carries its origin (client + model), a timestamp and a non-empty comment (100% of drafts; tested).
- **Dev-safety rule for every Epic 8 story (arch A12):** Claude Code is both the developer and the MCP client. Every dev, test and CI run of `steadyinvest-mcp` passes `--dossier <temp path>` on a throw-away copy, with `XDG_CONFIG_HOME` / `XDG_DATA_HOME` pointed at a temporary directory; no story registers the MCP server on the real dossier — that registration is the owner's act, done by hand from the registration doc (Story 8.4). No story drives a provider fetch headless without the owner's say-so.
- **Posture AC for every UI story (8.0 excepted), as in Epic 7:** the `@tr` floor and `MSG_*` counts are re-based and their delta stated (review checklist §6); every new string is French, from the 8.0 wording list; new terms get a glossary entry; no new app output uses a banned verb (FR13); IO failures render « indisponible » with their cause, never an empty-looking surface (checklist §1); a refused action opens « Action refusée » (7.0 AC1); visual verification (DoD) on a temp dossier copy — from 8.5a on, seeded with `just mcp-seed` (Story 8.4).

## Done when

- Every MCP write outside the draft inbox is rejected and logged (NFR-A1).
- No MCP resource or tool returns the portfolio, the watchlist, keys or configuration (NFR-A2, NFR-S4).
- No provider call is reachable from MCP (NFR-A3).
- Every output is identical with and without pending drafts.
- The decision-time verdict is frozen by the owner's explicit action and shown beside the current one when they differ.

## References

- parent — _bmad-output/initiative-steadyinvest/initiative-steadyinvest.md, section Requirements
- prd — _bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md, section Functional Requirements
- architecture — _bmad-output/initiative-steadyinvest/architecture-steadyinvest/architecture-steadyinvest.md
- design — _bmad-output/initiative-steadyinvest/ux-ai-assistance-surfaces/ux-ai-assistance-surfaces.md

## Notes

- Retrospective: epic-ai-assistance-over-mcp-retrospective.md
- Assumption: `Done when` was drafted by the v6 to v7 migration from the epic goal and its requirements; v6 had none. Guy confirms it.
