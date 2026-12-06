---
type: epic
title: "Provider data & reconciliation"
parent: initiative-steadyinvest
covers: [R15, R21, R22, R23, R24, R25, R29, R63]
sources: [_bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md]
after: [epic-proven-ssg-core-data-foundation]
status: done
risk: low
---

# Provider data & reconciliation

## Description

The study fills itself in seconds and degrades honestly when the provider fails. All fetched data
flows **through Epic 1's canonical `normalize`** before reaching the engine, so the most dangerous
code path is already hardened. The refresh-driven coherence behaviour **branches onto Epic 1's
manual-mutation rail** (no new state model).

## Outcome

Guy fills a study from a configured provider in seconds, and a provider failure shows its cause instead of a wrong signal.

## Requirements

- R1 (parent R15): [P1] The user can auto-fetch a security's fundamentals, prices and estimates from a configured provider. A fetch is user-initiated only, never through MCP.
- R2 (parent R21): [P1] The user can trigger a **manual refresh** of provider data; a refresh is user-initiated only, never through MCP.
- R3 (parent R22): [P1] On refresh, a **manual value takes precedence** over a fetched value while the fetched value is preserved (non-destructive reconciliation). A validated AI value [P4] reconciles as a manual value.
- R4 (parent R23): [P1] On provider failure, last-known values are retained and affected data is flagged **stale/to-update** — including a fetched current price (not one written the same day); a successful refresh clears the flag (réconcilié 2026-10-01 : PR #274). The current price is also stale once older than the age horizon of Appendix A — one trading day by default, set in Réglages (« Cours périmé après (jours de bourse) »); the age is computed when the study is read, never stored (réconcilié 2026-10-01 : décision Guy, horizon d'âge du cours). With no exchange-holiday calendar, after a holiday the latest close counts as stale under the default horizon of 1 until the next close is fetched; a validated study whose price ages shows « Le verdict actuel diffère du verdict figé » (FR68) (réconcilié 2026-10-03 : revue PR #293).
- R5 (parent R24): [P1] A provider failure's **cause** (network, quota/rate-limit, invalid/absent key) is recorded and reported.
- R6 (parent R25): [P1] The user can use keyless providers, and **add/replace/delete/test** a provider API key stored in the OS secret store.
- R7 (parent R29): [P1] The system **recomputes deterministically** on a change of input, judgment, price, FX rate, or schema migration, distinguishing the cause.
- R8 (parent R63): [P1] The user can configure providers/keys, the single global reference currency, risk thresholds, the label set (NAIC↔neutral) and locale number format — without a blocking setup flow. The zone nouns follow the active label set on every screen of the NAIC methodology and in its PDF — the study (SSG), the Comparison (Stock Comparison Guide), the portfolio Revue — with no exception; the screens outside the methodology stay neutral whatever the set: quick screen, criblage, holdings, watchlist, AI proposals, and the MCP server's codes (low / middle / high) (réconcilié 2026-10-01 : PR #275; owner decision Guy 2026-10-01, replacing the 2026-09-26 one that kept the Comparison and the PDFs neutral).

## Constraints

- NFR-S1: Provider API keys live **only in the OS secret store** — never in the repo, plaintext config, logs, exports, backups or MCP responses.
- NFR-R1: The full study + portfolio-risk workflow runs **offline**; losing the network degrades only fetching, with **stale flagging** — never a silent wrong value.
- NFR-R4: Reconciliation **never destroys** a manual value or judgment; the provider value is preserved alongside.

## Done when

- A study is filled from the first provider through the normalizer of Epic 1.
- A refresh never destroys a manual value or a judgment (NFR-R4).
- Each failure names its cause: network, quota or key.
- Provider keys live only in the OS secret store (NFR-S1).

## References

- parent — _bmad-output/initiative-steadyinvest/initiative-steadyinvest.md, section Requirements
- prd — _bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md, section Functional Requirements
- architecture — _bmad-output/initiative-steadyinvest/architecture-steadyinvest/architecture-steadyinvest.md
- design — _bmad-output/initiative-steadyinvest/ux-design-specification/ux-design-specification.md

## Notes

- Retrospective: epic-provider-data-reconciliation-retrospective.md
- Assumption: `Done when` was drafted by the v6 to v7 migration from the epic goal and its requirements; v6 had none. Guy confirms it.
- Waits on epic-proven-ssg-core-data-foundation because: the canonical normalizer and the mutation rail.
