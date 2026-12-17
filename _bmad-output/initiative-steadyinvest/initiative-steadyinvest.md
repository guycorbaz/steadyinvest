---
type: initiative
title: "steadyinvest"
sources:
  - _bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md
companions:
  - _bmad-output/initiative-steadyinvest/architecture-steadyinvest/architecture-steadyinvest.md
  - _bmad-output/initiative-steadyinvest/ux-design-specification/ux-design-specification.md
  - _bmad-output/initiative-steadyinvest/ux-entry-dialogs-refusals-cards/ux-entry-dialogs-refusals-cards.md
  - _bmad-output/initiative-steadyinvest/ux-ai-assistance-surfaces/ux-ai-assistance-surfaces.md
status: in-progress
risk: low
---

# steadyinvest

## Description

An independent, offline-first desktop application (Rust + Slint, local SQLite) that replicates the method of the NAIC/BetterInvesting Stock Selection Guide with neutral terminology and original layouts, and keeps a cumulative, revisitable journal of why each decision was made. See the PRD, section Executive Summary.

## Outcome

A self-directed investor decides alone whether to buy, hold or sell a stock, remembers why, and uses steadyinvest as the sole tool for those decisions over at least 6–12 months.

## Requirements

- R1 (FR-1): [P1] The user can create a Stock Study for a security.
- R2 (FR-2): [P1] The user can persist and reopen a study with its full state intact.
- R3 (FR-3): [P1] The user can update an existing study (re-fetch / edit) and extend its projection (moving the data window forward by a year; the projection horizon stays five years — réconcilié 2026-10-01 : story 2.11 scope decision, Guy 2026-06-14).
- R4 (FR-4): [P1] The system computes the SSG output set (enumerated in Appendix A) deterministically from a study's inputs.
- R5 (FR-5): [P1] All study calculations are performed in the security's native currency. A fetch whose listing currency differs from the study's is refused whole and named, nothing applied; a listing quoted in a currency's hundredths (GBX, GBp, ZAc, ILA) has its prices converted to the major currency (÷ 100, exact) at the fetch and is accepted as that currency, the conversion named in the traceability; statements reported in another currency than the listing are applied with a named warning (réconcilié 2026-10-01 : PR #277 ; conversion des centièmes, décision Guy 2026-10-01). The statements and the trailing EPS of a hundredths listing are never divided — vérifié 2026-10-03 sur ULVR.LSE: prices in pence (GBX), trailing EPS 2.18 in GBP (the served P/E 20.57 = 44.835 GBP ÷ 2.18), statements in EUR; a London listing may report in such a third currency, which falls under the mixed-currency warning above. Décision Guy 2026-10-01 (réconcilié 2026-10-03) : comptes publiés dans une autre devise que la cotation — acceptés avec l'avertissement nommé, jamais bloqués (NOVN, ABB : cotés en CHF à SIX) ; une conversion au taux moyen de chaque exercice reste à proposer en story.
- R6 (FR-6): [P1] The user can set judgment inputs (future growth, forecast P/E, low-price method) and see results recompute.
- R7 (FR-7): [P1] The system raises methodology quality flags per the thresholds in Appendix A.
- R8 (FR-8): [P1] With fewer than five usable years (Appendix A), the study is computed on available data and carries a **queryable low-confidence state**.
- R9 (FR-9): [P1] The user can load and run bundled **golden reference studies**; the system reports any deviation beyond a defined tolerance.
- R10 (FR-10): [P1] The system detects and surfaces **input plausibility issues** (unadjusted split / series break, currency mismatch, fiscal-period misalignment, out-of-bound values per Appendix A) as user-visible warnings, distinct from quality flags. (The currency mismatch reaches the app since PR #277, see FR5; the fiscal-period rule has no app input yet — p1-fr01-16 FR10, not reconciled here.)
- R11 (FR-11): [P1] The user can view a verdict's **traceability** — its inputs, their provenance, and the rule that produced the result.
- R12 (FR-12): [P1] The verdict's presentation is **degraded or withheld testably** when a load-bearing input is not validated or the study is low-confidence (Appendix A defines "load-bearing input"). A stale current price — flagged by a failed refresh, or older than the age horizon of FR23 — makes the verdict provisional, naming « Prix actuel — périmé » (réconcilié 2026-10-03 : revue PR #293); a current price with no recorded origin has an unknown date and makes it provisional too, naming « Prix actuel — date inconnue » (réconcilié 2026-10-03 : décision Guy); the price's origin (provider and session, or typed) is recorded and shown in the traceability and the study PDF (réconcilié 2026-10-01 : PR #274, PR #286).
- R13 (FR-13): [P1] All **app-generated** signals are **neutral** — no app output contains an action/recommendation verb from the banned-verb list in Appendix A (verifiable). AI-origin text is third-party content: always shown inside a frame labelled "AI" with the disclaimer, not subject to the banned-verb gate, and never restyled as an app signal.
- R14 (FR-14): [P4] The MCP surface is **verifiably draft-only** — any write outside the draft inbox (studies, cells, judgments, verdicts, notes, transactions, portfolio) is rejected and logged; drafts take effect only on the owner's validation in the UI.
- R15 (FR-15): [P1] The user can auto-fetch a security's fundamentals, prices and estimates from a configured provider. A fetch is user-initiated only, never through MCP.
- R16 (FR-16): [P1] The user can enter, override and later correct any data field by hand.
- R17 (FR-17): [P1] Each data cell carries an independently queryable **source** (provider/manual/derived). **[P4]:** a validated AI draft is an owner entry — source manual, reconciled as manual (FR22), review tag `?` (FR74) — and shows its AI origin (client, model, validation date) until the owner next edits the value; the AI origin is not a separate source.
- R18 (FR-18): [P1] Each data cell carries an independently queryable **provenance and timestamp**.
- R19 (FR-19): [P1] Per-cell coverage is represented as **present / to-fill / not-available-accepted**.
- R20 (FR-20): [P1] Each cell (and the study as a whole) carries a **tri-state review tag** — `none` / `? to-review` / `✓ validated` — with a **soft-lock**: a `✓` cell must be explicitly un-validated (→ `?`) before its value can be edited, and a refresh that diverges from a validated value keeps the `✓` and the value, and parks the provider value beside it as pending, for the owner to accept or keep (réconcilié 2026-10-01 : issue #110 option b — PR #123, BEHAVIOR CHANGE; was « auto-tags it `✓→?` »). (Supersedes the original binary auto-reset wording; see GitHub issue #1.) A validated AI value [P4] enters with review tag `?`, also on a `✓` cell without prior un-validation (FR74).
- R21 (FR-21): [P1] The user can trigger a **manual refresh** of provider data; a refresh is user-initiated only, never through MCP.
- R22 (FR-22): [P1] On refresh, a **manual value takes precedence** over a fetched value while the fetched value is preserved (non-destructive reconciliation). A validated AI value [P4] reconciles as a manual value.
- R23 (FR-23): [P1] On provider failure, last-known values are retained and affected data is flagged **stale/to-update** — including a fetched current price (not one written the same day); a successful refresh clears the flag (réconcilié 2026-10-01 : PR #274). The current price is also stale once older than the age horizon of Appendix A — one trading day by default, set in Réglages (« Cours périmé après (jours de bourse) »); the age is computed when the study is read, never stored (réconcilié 2026-10-01 : décision Guy, horizon d'âge du cours). With no exchange-holiday calendar, after a holiday the latest close counts as stale under the default horizon of 1 until the next close is fetched; a validated study whose price ages shows « Le verdict actuel diffère du verdict figé » (FR68) (réconcilié 2026-10-03 : revue PR #293).
- R24 (FR-24): [P1] A provider failure's **cause** (network, quota/rate-limit, invalid/absent key) is recorded and reported.
- R25 (FR-25): [P1] The user can use keyless providers, and **add/replace/delete/test** a provider API key stored in the OS secret store.
- R26 (FR-26): [P2] The user can configure a preferred provider and a **fallback chain per field type** (price, fundamentals, FX), with the effective provider recorded.
- R27 (FR-27): [P2] The system respects a provider's declared **quotas/rate-limits** and **batches** watchlist/portfolio fetches to stay within them.
- R28 (FR-28): [P2] The system acquires, timestamps and retains **FX rates** per currency pair with a freshness state; FX is applied only at consolidation. The freshness state is the rate's visible date; no separate stale signal (réconcilié 2026-10-01 : story 6.6 AC2/AC4; issue #90 open).
- R29 (FR-29): [P1] The system **recomputes deterministically** on a change of input, judgment, price, FX rate, or schema migration, distinguishing the cause.
- R30 (FR-30): [P1] The user can view growth and valuation charts for a study.
- R31 (FR-31): [P1] The user can set a judgment line by **exact value or direct manipulation** (kept in sync), with live recalculation of zones.
- R32 (FR-32): [P1] The user can undo judgment changes; adjusting a line never destroys a saved input.
- R33 (FR-33): [P1] The system never sets a judgment for the owner: an untouched judgment line starts from a dimmed **derived seed** (least-squares line of EPS high/low on the growth chart, historical average P/E on the valuation chart) and a one-click « hist. » value to adopt; a seed never feeds the evaluation, the verdict or an alert until the owner sets or adopts the value (réconcilié 2026-10-01 : issue #121, PR #137, #213/#214; was « never auto-places or suggests a judgment line »). **[P4]:** an AI-proposed judgment (FR72) is shown on the chart as a line annotated "AI" beside the owner's; while pending it changes no verdict, zone or alert. Once validated it becomes the study's judgment and keeps the annotation "placed by AI" with its validation date until the owner next moves or edits it.
- R34 (FR-34): [P1] The user can maintain a watchlist (add, edit, remove, reorder).
- R35 (FR-35): [P1] The system raises a **neutral in-app alert** when a watched security enters its buy zone.
- R36 (FR-36): [P1] The user can record holdings in a **single portfolio** (security, quantity, purchase price) in a single reference currency, and edit or remove a holding.
- R37 (FR-37): [P2] The user can maintain **multiple portfolios** (one per bank/account).
- R38 (FR-38): [P2] The user can hold securities denominated in **multiple currencies**.
- R39 (FR-39): [P2] The user can record buy/sell **transactions** including partial sells (date, quantity, unit price, fees, currency) and edit/delete them; the cost basis is derived per Appendix A (weighted-average).
- R40 (FR-40): [P1] The user can trigger a manual price refresh recomputing each holding's zone and showing freshness.
- R41 (FR-41): [P2] The user can record **dividends**; the study uses gross, the portfolio's reinvestable cash uses net per the withholding rule in Appendix A (one default rate, configurable, overridable per entry — réconcilié 2026-10-01 : story 6.4).
- R42 (FR-42): [P1] The user can set a **trailing stop** per holding; it ratchets up only.
- R43 (FR-43): [P1] The system computes a **simple capital-at-risk** for the single portfolio per the formula in Appendix A.
- R44 (FR-44): [P2] The system computes **capital-at-risk per currency → per bank → global total** in the reference currency (FX only at consolidation).
- R45 (FR-45): [P2] The system checks **concentration** against total invested capital and warns near a configured majority share.
- R46 (FR-46): [P1] On Sell-zone entry or stop breach, the system surfaces a **neutral fact** and offers manual actions (sell / raise stop), never auto-acting.
- R47 (FR-47): [P1] The **stop-loss takes priority over the Sell zone** (isolated business rule).
- R48 (FR-48): [P2] On a sell, the system surfaces **replacement candidates** from the watchlist and flags re-concentration by sector/currency.
- R49 (FR-49): [P1] The user can capture a **decision rationale** as a first-class field on studies and transactions. **[P4]:** study notes (FR78) and processed AI drafts are preserved in the study history.
- R50 (FR-50): [P1] The user can reopen a past study and **visually compare** its recorded projection to the security's actual trajectory since. The recorded projection is the frozen verdict's band, dated the validation; a study never validated shows today's band, said as such and dated its creation (réconcilié 2026-10-01 : PR #280). The trajectory holds the closes recorded at each refresh, no backfill (story 5.1). Décision en attente (Guy) : une re-validation déplace la date de décision (les décisions antérieures ne restent que dans l'historique).
- R51 (FR-51): [P1] The system durably preserves the **time-series** of judgments, provenance, validation and rationale. **[P4]:** it also preserves study notes (FR78) and processed AI drafts.
- R52 (FR-52): [P1] The user can **print / export to PDF a Stock Study** in a layout close to the original form, using neutral labels and **no NAIC marks/logos or verbatim instructional text**.
- R53 (FR-53): **[P2/P3]:** The user can print / export the **other forms** (Company Comparison, Portfolio) in the same faithful-but-neutral layout, each with its feature phase.
- R54 (FR-54): [P1] The user can **list, search, sort and filter** saved studies and open them from a home dashboard. The list shows, beside each study's ticker, an **emoticon read off its upside/downside ratio**: 🙂 when the ratio is at or above a high threshold, or undefined (current price at or below the forecast low — the list's « ∞ »); 🙁 when it is below a low threshold; 😐 in between (exactly the high threshold is 🙂, exactly the low one is 😐; exact decimal comparisons). No emoticon where the list's U/D column reads « — » (verdict withheld, ratio unknown); the emoticon is **greyed** when the verdict is provisional (e.g. a stale or undated current price). The two thresholds are set in Réglages — defaults **3** and **1/3**, each a decimal in the user's number format or a fraction of two whole numbers; the low threshold must stay below the high one, else the change is refused by name. The defaults are the NAIC « U/D ≥ 3 » criterion and its mirror, not the zone boundaries (the zones are thirds, edges at U/D 2 and 1/2; setting 2 and 1/2 aligns the emoticon with them). Screen only: never printed in a PDF (ajouté 2026-10-03 (issue #294) — owner decision, Guy).
- R55 (FR-55): [P1] The user can **delete or archive** a study (with confirmation); deletions never corrupt the journal time-series. **[P4]:** deleting a study also deletes its AI drafts, as it does its judgment history.
- R56 (FR-56): [P1] The user can switch a study between an **entry regime** (dense editing) and a **contemplation regime** (reading/judgment), with the active regime clearly indicated.
- R57 (FR-57): [P1] The user can view a consistent **legend** for freshness/provenance/coverage/confidence states.
- R58 (FR-58): [P1] Every main surface presents an **actionable empty state** and clear neutral error/feedback messages.
- R59 (FR-59): [P1] The user can **export/import a single study** to a portable versioned file (round-trip preserves identity), enabling golden-study and seeding.
- R60 (FR-60): [P1] The user can **export/import the whole journal** in a versioned format, validated on import (reject/migrate on version mismatch); the export and backups include AI drafts [P4] (pending, validated, validated then undone, rejected). An older build refuses an export carrying the drafts table; notes, AI marks and the frozen verdict, additive fields of the study, are dropped by an older build without a refusal (réconcilié 2026-10-01 : D9 withdrawn 2026-09-27, story 8.1 — corrects the « older builds refuse exports carrying notes/AI marks/drafts » of the G2 round-3 entry).
- R61 (FR-61): [P1] The user can **restore from a backup** with integrity and version-compatibility checks before overwrite.
- R62 (FR-62): [P1] The user can access **non-blocking contextual help / glossary** and a read-only **demonstration study**. Help is one glossary and legend hub in Réglages, not per-context (story 2.13 scope decision 2); the demonstration is offered on the empty study list and beside « Créer une étude… » once studies exist, every writing gesture disabled on it (réconcilié 2026-10-01 : PR #279, PR #284).
- R63 (FR-63): [P1] The user can configure providers/keys, the single global reference currency, risk thresholds, the label set (NAIC↔neutral) and locale number format — without a blocking setup flow. The zone nouns follow the active label set on every screen of the NAIC methodology and in its PDF — the study (SSG), the Comparison (Stock Comparison Guide), the portfolio Revue — with no exception; the screens outside the methodology stay neutral whatever the set: quick screen, criblage, holdings, watchlist, AI proposals, and the MCP server's codes (low / middle / high) (réconcilié 2026-10-01 : PR #275; owner decision Guy 2026-10-01, replacing the 2026-09-26 one that kept the Comparison and the PDFs neutral).
- R64 (FR-64): [P1] A disclaimer (educational, not a financial advisor) is **always visible** — including in the draft inbox and beside every AI-origin item [P4]; the app's own outputs never issue recommendations, and AI proposals are always labelled as such.
- R65 (FR-65): [P1] The user can run the full study and portfolio-risk workflow **offline**; the only online action is a user-initiated refresh. AI assistance [P4] is optional; no workflow requires it.
- R66 (FR-66): [P1] The journal is kept in a **portable local store** an external system (e.g. file sync) can back up.
- R67 (FR-67): [P1] The user can **choose the journal directory**; the app remembers recent journals and **reopens the last-used journal on launch**. The pointer `(journal_id, last-seen-version)` lives in per-machine app-config (via `directories`), **never inside the journal**. A **single-instance lock** guards the open journal. The app **detects a sync folder** (Synology/Dropbox/OneDrive/iCloud) and warns, keeping the **live DB local** with **versioned backups** to the sync folder (SQLite `journal_mode=DELETE/TRUNCATE`). As delivered, the journal opens in place in `DELETE` mode and the local-DB-plus-backups scheme is a recommendation in the warning; backups are manual, beside the journal (réconcilié 2026-10-01 : story 5.5 scope decision). (New requirement; arch ADD7/ADD8; GitHub issue #2.) **[P4]:** draft writes arriving through MCP never corrupt or race the open session.
- R68 (FR-68): [P4] The **decision-time verdict is frozen and immutable** — stamped with `method_version`, the `inputs_hash`, the exact load-bearing inputs and the date (a study verdict involves no FX, NFR-C4; "dated FX" applies only if a consolidated figure is ever frozen) — and is the **only verdict persisted**. The current verdict is **always computed live** and shown, never persisted; whenever it differs from the frozen one (facts, `inputs_hash` or `method_version`) the study shows both, labelled « figé (<method_version>, <date>) » and « actuel (<method_version>, aujourd'hui | provisoire | retenu) », e.g. « figé (ssg-1.2.0, 30/09) » on screen (réconcilié 2026-10-01 : D11 / architecture A13 / story 8.8 decision 1; delivered in Epic 8 [P4], was labelled [P1]; was « recomputed on demand, never automatic, compare offered on a `method_version` change »). (New requirement; arch ADD10; GitHub issue #3.) **Decision time (owner, 2026-09-27):** the verdict is frozen when the owner **validates the study** with an explicit action, available only when the verdict is full (every load-bearing input `✓`); validating again later replaces the frozen verdict, the previous one stays in the study history (FR51). Whenever the current verdict later differs from the frozen one — after a refresh, an owner edit or a method change — the difference is **highlighted**, naming what changed and why where known (FR29), neutrally. **[P4]:** no verdict is frozen or changed through MCP; the MCP read returns the frozen verdict beside the current one. (Delivered in Epic 8, Story 8.8.)
- R69 (FR-69): [P4] An AI client can read, through MCP, the dossier's studies — data cells, provenance, judgments, study rationale, notes, judgment history and computed outputs (zones, upside/downside ratio, 5-year potential, verdict and its state) — and the record of drafts (FR77); the portfolio (holdings, transactions, dividends), the watchlist, keys and configuration are never exposed. The MCP server serves the last-used dossier, also while the app is closed, and every response names the dossier (identity and location) it read.
- R70 (FR-70): [P4] An AI client can submit a **draft study** (security identifier, proposed native currency, optional company name, mandatory comment) to the draft inbox; it creates no study until validated, and is refused if the dossier already holds a study, or a pending draft study, for the same security in the same currency (identifier compared case-insensitively). Validating it opens the ordinary create-study dialog prefilled with the proposal, which the owner confirms; the duplicate check runs again at that moment.
- R71 (FR-71): [P4] An AI client can submit a **draft note** on an existing study, with a mandatory comment.
- R72 (FR-72): [P4] An AI client can submit a **draft cell value**, judgment values included, with a mandatory comment. While pending it changes no value, line, zone, alert or verdict; a judgment draft is shown on the chart as an AI-annotated line beside the owner's (FR33). A target holds at most **one pending draft**: a second one is refused. Market facts written by the provider (current price, TTM EPS) are not draftable. A pending draft whose target changed meanwhile (owner edit or refresh) is marked **stale**; the owner can still validate it after an explicit confirmation, or reject it; a draft whose target no longer exists cannot be validated.
- R73 (FR-73): [P4] The owner can review pending drafts in a **dossier-level inbox**, with a reminder in each concerned study, showing for each draft its AI origin (client + model), comment, target, and current vs proposed value side by side. Drafts submitted while the app is closed appear at its next opening.
- R74 (FR-74): [P4] The owner can **validate or reject each draft individually** (no bulk action), in **≤ 2 actions**, with current and proposed values side by side. Validation applies the draft as an owner entry (FR17) with review tag `?` in every case — also on an untagged cell or when the value is unchanged — and visible AI origin; on a validated (`✓`) cell it needs no prior un-validation and moves the cell to `?`; a stale draft needs an explicit confirmation (FR72). A validation is undoable like any owner edit (FR32), and an undone validation is recorded as such (FR77); a validated draft study is reversed by deleting the study it created (FR55). Editing a draft before validation makes it the owner's own entry; validating a draft study does not add it to the watchlist.
- R75 (FR-75): **[P4] (scope note):** Search objectives (market, potential growth, upside/downside ratio…) are given to the AI in its client session; the dossier does not store them in Phase 4.
- R76 (FR-76): [P4] Provider data is fetched only on the owner's action: after validating a draft study the owner fetches it as for any study, and the fetched data then becomes readable through MCP; no MCP request can trigger a provider call.
- R77 (FR-77): [P4] The system keeps a durable **record of every draft** (origin, comment, content, timestamps, outcome — pending, validated, validated then undone, rejected — and, at decision time, whether it was stale or edited before validation) that the owner can view and the AI can read; the drafts of a deleted study are deleted with it (FR55).
- R78 (FR-78): [P4] The owner can **create, edit and delete notes** attached to a study; a deleted note leaves the study but remains in its history (FR51).

## Constraints

- NFR-C1: The calculation engine is **deterministic** — identical inputs always produce identical outputs, bit-stable across runs and platforms.
- NFR-C2: Engine output **matches every bundled golden reference study**: exact match on zoning and verdict, and within **±0.5%** on derived numeric values. *(Superseded detail: "tolerance configurable" — the method spec §7 pins ±0.5% as a fixed method default inside the fingerprinted constants; no configurable-tolerance mechanism exists. Implemented as specified in Story 1.9.)*
- NFR-C3: Property-based **invariants hold**: zone bounds ordered (low < buy < hold < sell < high); upside/downside ≥ 0; capital-at-risk ≥ 0; FX round-trip A→B→A within 1e-6.
- NFR-C4: FX is applied **only at consolidation**; per-currency study results are independent of the chosen reference currency.
- NFR-C5: The engine + risk crate are gated in **CI** by golden-fixture and property tests (target ≥ 95% coverage of the calculation paths); a failing test blocks merge.
- NFR-P1: Judgment-line recalculation and zone re-render feel **live** — within **~100 ms** perceived while dragging.
- NFR-P2: Opening or recomputing a full study completes within **~1 s** on typical hardware.
- NFR-P3: A manual portfolio refresh (tens of holdings) completes within a few seconds, network permitting, and **never blocks the UI**.
- NFR-P4: The app reaches an interactive state within **~3 s** of launch.
- NFR-S1: Provider API keys live **only in the OS secret store** — never in the repo, plaintext config, logs, exports, backups or MCP responses.
- NFR-S2: **No telemetry/analytics**; the app's only network calls are user-initiated provider/FX fetches. The MCP server is not network-exposed in the current setup.
- NFR-S3: All persistent data is **local**. Beyond the chosen provider (under the user's own key), study data may leave the machine only through the AI client the owner chooses; portfolio data never leaves it through MCP. Accepted residue: free text (study rationale, notes) may mention positions and so partially reveal the portfolio to the AI.
- NFR-S4: The MCP surface never returns the portfolio (holdings, transactions, dividends), the watchlist, keys or configuration — verified by tests over every MCP resource and tool. The dossier's identity (its `journal_id` and path), which every response names (FR69), is not configuration.
- NFR-R1: The full study + portfolio-risk workflow runs **offline**; losing the network degrades only fetching, with **stale flagging** — never a silent wrong value.
- NFR-R2: Writes are **crash-safe/atomic** — an interrupted operation never corrupts the journal. Draft writes through MCP [P4] are atomic and never corrupt or race the open session.
- NFR-R3: Schema migrations are **forward-safe**; an older journal always opens (or is migrated) in a newer build, with **no data loss**.
- NFR-R4: Reconciliation **never destroys** a manual value or judgment; the provider value is preserved alongside.
- NFR-R5: Export/import and restore **verify integrity and schema version**; a mismatched or corrupt file is rejected with a clear message, never partially applied.
- NFR-X1: **Identical behavior and numeric results** across Windows, macOS, Linux.
- NFR-X2: **Locale-aware** number parsing/formatting (decimal comma, thousands), configurable independently of OS locale.
- NFR-X3: The journal file is **portable** across platforms.
- NFR-U1: Buy/hold/sell zones are distinguishable **without relying on color alone** (color-blind-safe palette + a secondary cue) — color carries decision meaning.
- NFR-U2: Primary study and data-entry workflows are **fully keyboard-operable**.
- NFR-U3: On-screen and printed layouts stay **recognizably close to the original form** (functional layout) with neutral labels.
- NFR-M1: The UI is a **thin layer** over a UI-independent tested calculation crate and a **versioned data contract decoupled** from Slint and the storage engine.
- NFR-M2: The data contract carries an explicit `schema_version`; any breaking change ships a migration.
- NFR-A1: Capability asymmetry holds **by construction**, not by prompt: the only write the MCP surface offers is draft creation; every other write is rejected and logged (CI suite).
- NFR-A2: Portfolio non-exposure holds **by construction**: the portfolio (holdings, transactions, dividends), the watchlist, keys and configuration are absent from the MCP surface (whole-surface test).
- NFR-A3: No provider call is reachable from MCP (tested).
- NFR-A4: Every draft carries its origin (client + model), a timestamp and a non-empty comment (100% of drafts; tested).

## Done when

- A stock study takes less than about 5 minutes with good provider coverage, and can be completed with none.
- Every golden reference study matches to tolerance, and the property tests are green.
- A full study and a portfolio risk review complete with networking disabled.
- Capital-at-risk is visible and recomputed on every price refresh.
- Guy uses the app for all his decisions over the trial period and can replay every one.
- The AI assistance outcomes of the PRD hold: draft-only writes, no portfolio exposure, no provider call from MCP.

## Boundaries

- Non-goal: revenue, user growth or engagement.
- Non-goal: an AI running inside the app; a self-hosted local model stays in the PRD's Vision.
- Non-goal for now: a public release, which waits for an IP and data-licensing review.

## References

- prd — _bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md
- architecture — _bmad-output/initiative-steadyinvest/architecture-steadyinvest/architecture-steadyinvest.md
- brief — _bmad-output/initiative-steadyinvest/product-brief-steadyinvest/product-brief-steadyinvest.md
- design — _bmad-output/initiative-steadyinvest/ux-design-specification/ux-design-specification.md
- design — _bmad-output/initiative-steadyinvest/ux-entry-dialogs-refusals-cards/ux-entry-dialogs-refusals-cards.md
- design — _bmad-output/initiative-steadyinvest/ux-ai-assistance-surfaces/ux-ai-assistance-surfaces.md
- research — _bmad-output/initiative-steadyinvest/domain-naic-better-investing-research-2026-06-05/domain-naic-better-investing-research-2026-06-05.md
