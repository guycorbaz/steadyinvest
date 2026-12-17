---
type: epic
title: "The trustworthy Stock Study (first usable product, with the judgment gesture)"
parent: initiative-steadyinvest
covers: [R1, R2, R3, R6, R9, R11, R12, R13, R16, R17, R18, R19, R20, R30, R31, R32, R33, R49, R51, R54, R55, R56, R57, R58, R62, R63, R64, R65]
sources: [_bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md]
after: [epic-proven-ssg-core-data-foundation]
status: done
risk: low
---

# The trustworthy Stock Study (first usable product, with the judgment gesture)

## Description

The user creates, fills by hand, judges, and trusts a complete SSG study — fully offline. Internal
story order builds the **numeric-input verdict first** (an early demonstrable checkpoint), then the
**signature draggable judgment chart**. Builds on Epic 1's proven engine, contract, and persistence.

## Outcome

Guy creates, fills by hand, judges and trusts a complete stock study offline, with a draggable judgment line that recolours the zones live.

## Requirements

- R1 (parent R1): [P1] The user can create a Stock Study for a security.
- R2 (parent R2): [P1] The user can persist and reopen a study with its full state intact.
- R3 (parent R3): [P1] The user can update an existing study (re-fetch / edit) and extend its projection (moving the data window forward by a year; the projection horizon stays five years — réconcilié 2026-10-01 : story 2.11 scope decision, Guy 2026-06-14).
- R4 (parent R6): [P1] The user can set judgment inputs (future growth, forecast P/E, low-price method) and see results recompute.
- R5 (parent R9): [P1] The user can load and run bundled **golden reference studies**; the system reports any deviation beyond a defined tolerance.
- R6 (parent R11): [P1] The user can view a verdict's **traceability** — its inputs, their provenance, and the rule that produced the result.
- R7 (parent R12): [P1] The verdict's presentation is **degraded or withheld testably** when a load-bearing input is not validated or the study is low-confidence (Appendix A defines "load-bearing input"). A stale current price — flagged by a failed refresh, or older than the age horizon of FR23 — makes the verdict provisional, naming « Prix actuel — périmé » (réconcilié 2026-10-03 : revue PR #293); a current price with no recorded origin has an unknown date and makes it provisional too, naming « Prix actuel — date inconnue » (réconcilié 2026-10-03 : décision Guy); the price's origin (provider and session, or typed) is recorded and shown in the traceability and the study PDF (réconcilié 2026-10-01 : PR #274, PR #286).
- R8 (parent R13): [P1] All **app-generated** signals are **neutral** — no app output contains an action/recommendation verb from the banned-verb list in Appendix A (verifiable). AI-origin text is third-party content: always shown inside a frame labelled "AI" with the disclaimer, not subject to the banned-verb gate, and never restyled as an app signal.
- R9 (parent R16): [P1] The user can enter, override and later correct any data field by hand.
- R10 (parent R17): [P1] Each data cell carries an independently queryable **source** (provider/manual/derived). **[P4]:** a validated AI draft is an owner entry — source manual, reconciled as manual (FR22), review tag `?` (FR74) — and shows its AI origin (client, model, validation date) until the owner next edits the value; the AI origin is not a separate source.
- R11 (parent R18): [P1] Each data cell carries an independently queryable **provenance and timestamp**.
- R12 (parent R19): [P1] Per-cell coverage is represented as **present / to-fill / not-available-accepted**.
- R13 (parent R20): [P1] Each cell (and the study as a whole) carries a **tri-state review tag** — `none` / `? to-review` / `✓ validated` — with a **soft-lock**: a `✓` cell must be explicitly un-validated (→ `?`) before its value can be edited, and a refresh that diverges from a validated value keeps the `✓` and the value, and parks the provider value beside it as pending, for the owner to accept or keep (réconcilié 2026-10-01 : issue #110 option b — PR #123, BEHAVIOR CHANGE; was « auto-tags it `✓→?` »). (Supersedes the original binary auto-reset wording; see GitHub issue #1.) A validated AI value [P4] enters with review tag `?`, also on a `✓` cell without prior un-validation (FR74).
- R14 (parent R30): [P1] The user can view growth and valuation charts for a study.
- R15 (parent R31): [P1] The user can set a judgment line by **exact value or direct manipulation** (kept in sync), with live recalculation of zones.
- R16 (parent R32): [P1] The user can undo judgment changes; adjusting a line never destroys a saved input.
- R17 (parent R33): [P1] The system never sets a judgment for the owner: an untouched judgment line starts from a dimmed **derived seed** (least-squares line of EPS high/low on the growth chart, historical average P/E on the valuation chart) and a one-click « hist. » value to adopt; a seed never feeds the evaluation, the verdict or an alert until the owner sets or adopts the value (réconcilié 2026-10-01 : issue #121, PR #137, #213/#214; was « never auto-places or suggests a judgment line »). **[P4]:** an AI-proposed judgment (FR72) is shown on the chart as a line annotated "AI" beside the owner's; while pending it changes no verdict, zone or alert. Once validated it becomes the study's judgment and keeps the annotation "placed by AI" with its validation date until the owner next moves or edits it.
- R18 (parent R49): [P1] The user can capture a **decision rationale** as a first-class field on studies and transactions. **[P4]:** study notes (FR78) and processed AI drafts are preserved in the study history.
- R19 (parent R51): [P1] The system durably preserves the **time-series** of judgments, provenance, validation and rationale. **[P4]:** it also preserves study notes (FR78) and processed AI drafts.
- R20 (parent R54): [P1] The user can **list, search, sort and filter** saved studies and open them from a home dashboard. The list shows, beside each study's ticker, an **emoticon read off its upside/downside ratio**: 🙂 when the ratio is at or above a high threshold, or undefined (current price at or below the forecast low — the list's « ∞ »); 🙁 when it is below a low threshold; 😐 in between (exactly the high threshold is 🙂, exactly the low one is 😐; exact decimal comparisons). No emoticon where the list's U/D column reads « — » (verdict withheld, ratio unknown); the emoticon is **greyed** when the verdict is provisional (e.g. a stale or undated current price). The two thresholds are set in Réglages — defaults **3** and **1/3**, each a decimal in the user's number format or a fraction of two whole numbers; the low threshold must stay below the high one, else the change is refused by name. The defaults are the NAIC « U/D ≥ 3 » criterion and its mirror, not the zone boundaries (the zones are thirds, edges at U/D 2 and 1/2; setting 2 and 1/2 aligns the emoticon with them). Screen only: never printed in a PDF (ajouté 2026-10-03 (issue #294) — owner decision, Guy).
- R21 (parent R55): [P1] The user can **delete or archive** a study (with confirmation); deletions never corrupt the journal time-series. **[P4]:** deleting a study also deletes its AI drafts, as it does its judgment history.
- R22 (parent R56): [P1] The user can switch a study between an **entry regime** (dense editing) and a **contemplation regime** (reading/judgment), with the active regime clearly indicated.
- R23 (parent R57): [P1] The user can view a consistent **legend** for freshness/provenance/coverage/confidence states.
- R24 (parent R58): [P1] Every main surface presents an **actionable empty state** and clear neutral error/feedback messages.
- R25 (parent R62): [P1] The user can access **non-blocking contextual help / glossary** and a read-only **demonstration study**. Help is one glossary and legend hub in Réglages, not per-context (story 2.13 scope decision 2); the demonstration is offered on the empty study list and beside « Créer une étude… » once studies exist, every writing gesture disabled on it (réconcilié 2026-10-01 : PR #279, PR #284).
- R26 (parent R63): [P1] The user can configure providers/keys, the single global reference currency, risk thresholds, the label set (NAIC↔neutral) and locale number format — without a blocking setup flow. The zone nouns follow the active label set on every screen of the NAIC methodology and in its PDF — the study (SSG), the Comparison (Stock Comparison Guide), the portfolio Revue — with no exception; the screens outside the methodology stay neutral whatever the set: quick screen, criblage, holdings, watchlist, AI proposals, and the MCP server's codes (low / middle / high) (réconcilié 2026-10-01 : PR #275; owner decision Guy 2026-10-01, replacing the 2026-09-26 one that kept the Comparison and the PDFs neutral).
- R27 (parent R64): [P1] A disclaimer (educational, not a financial advisor) is **always visible** — including in the draft inbox and beside every AI-origin item [P4]; the app's own outputs never issue recommendations, and AI proposals are always labelled as such.
- R28 (parent R65): [P1] The user can run the full study and portfolio-risk workflow **offline**; the only online action is a user-initiated refresh. AI assistance [P4] is optional; no workflow requires it.

## Constraints

- NFR-P1: Judgment-line recalculation and zone re-render feel **live** — within **~100 ms** perceived while dragging.

## Done when

- A study with no provider data is completed by hand from creation to verdict, with networking off.
- Dragging the judgment line recolours the zones within about 100 ms (NFR-P1).
- The verdict is degraded or withheld when a load-bearing input is not validated (R7).
- The disclaimer is visible on every page and no app output uses a banned verb.

## References

- parent — _bmad-output/initiative-steadyinvest/initiative-steadyinvest.md, section Requirements
- prd — _bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md, section Functional Requirements
- architecture — _bmad-output/initiative-steadyinvest/architecture-steadyinvest/architecture-steadyinvest.md
- design — _bmad-output/initiative-steadyinvest/ux-design-specification/ux-design-specification.md

## Notes

- Retrospective: epic-the-trustworthy-stock-study-retrospective.md
- Assumption: `Done when` was drafted by the v6 to v7 migration from the epic goal and its requirements; v6 had none. Guy confirms it.
- Waits on epic-proven-ssg-core-data-foundation because: the proven engine, contract and persistence.
