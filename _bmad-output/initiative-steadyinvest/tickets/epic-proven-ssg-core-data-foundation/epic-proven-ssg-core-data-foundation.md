---
type: epic
title: "Proven SSG core & data foundation (headless)"
parent: initiative-steadyinvest
covers: [R4, R5, R7, R8, R9, R10, R11, R17, R18, R19, R29, R51, R65, R66]
sources: [_bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md]
after: []
status: done
risk: low
---

# Proven SSG core & data foundation (headless)

## Description

Scaffold the workspace and deliver a deterministic, exact-decimal SSG engine — trustworthy by
construction, proven by golden/property/metamorphic tests, persisting a versioned provenance-stamped
journal, guarded by cross-OS CI gates from story one. Closes headless. *(Spikes are throwaway: their
deliverable is a go/no-go decision + a short findings note, not production code.)*

## Outcome

Guy can rely on a deterministic, exact-decimal SSG engine and a versioned journal, proven by golden, property and metamorphic tests before any screen exists.

## Requirements

- R1 (parent R4): [P1] The system computes the SSG output set (enumerated in Appendix A) deterministically from a study's inputs.
- R2 (parent R5): [P1] All study calculations are performed in the security's native currency. A fetch whose listing currency differs from the study's is refused whole and named, nothing applied; a listing quoted in a currency's hundredths (GBX, GBp, ZAc, ILA) has its prices converted to the major currency (÷ 100, exact) at the fetch and is accepted as that currency, the conversion named in the traceability; statements reported in another currency than the listing are applied with a named warning (réconcilié 2026-10-01 : PR #277 ; conversion des centièmes, décision Guy 2026-10-01). The statements and the trailing EPS of a hundredths listing are never divided — vérifié 2026-10-03 sur ULVR.LSE: prices in pence (GBX), trailing EPS 2.18 in GBP (the served P/E 20.57 = 44.835 GBP ÷ 2.18), statements in EUR; a London listing may report in such a third currency, which falls under the mixed-currency warning above. Décision Guy 2026-10-01 (réconcilié 2026-10-03) : comptes publiés dans une autre devise que la cotation — acceptés avec l'avertissement nommé, jamais bloqués (NOVN, ABB : cotés en CHF à SIX) ; une conversion au taux moyen de chaque exercice reste à proposer en story.
- R3 (parent R7): [P1] The system raises methodology quality flags per the thresholds in Appendix A.
- R4 (parent R8): [P1] With fewer than five usable years (Appendix A), the study is computed on available data and carries a **queryable low-confidence state**.
- R5 (parent R9): [P1] The user can load and run bundled **golden reference studies**; the system reports any deviation beyond a defined tolerance.
- R6 (parent R10): [P1] The system detects and surfaces **input plausibility issues** (unadjusted split / series break, currency mismatch, fiscal-period misalignment, out-of-bound values per Appendix A) as user-visible warnings, distinct from quality flags. (The currency mismatch reaches the app since PR #277, see FR5; the fiscal-period rule has no app input yet — p1-fr01-16 FR10, not reconciled here.)
- R7 (parent R11): [P1] The user can view a verdict's **traceability** — its inputs, their provenance, and the rule that produced the result.
- R8 (parent R17): [P1] Each data cell carries an independently queryable **source** (provider/manual/derived). **[P4]:** a validated AI draft is an owner entry — source manual, reconciled as manual (FR22), review tag `?` (FR74) — and shows its AI origin (client, model, validation date) until the owner next edits the value; the AI origin is not a separate source.
- R9 (parent R18): [P1] Each data cell carries an independently queryable **provenance and timestamp**.
- R10 (parent R19): [P1] Per-cell coverage is represented as **present / to-fill / not-available-accepted**.
- R11 (parent R29): [P1] The system **recomputes deterministically** on a change of input, judgment, price, FX rate, or schema migration, distinguishing the cause.
- R12 (parent R51): [P1] The system durably preserves the **time-series** of judgments, provenance, validation and rationale. **[P4]:** it also preserves study notes (FR78) and processed AI drafts.
- R13 (parent R65): [P1] The user can run the full study and portfolio-risk workflow **offline**; the only online action is a user-initiated refresh. AI assistance [P4] is optional; no workflow requires it.
- R14 (parent R66): [P1] The journal is kept in a **portable local store** an external system (e.g. file sync) can back up.

## Constraints

- NFR-C1: The calculation engine is **deterministic** — identical inputs always produce identical outputs, bit-stable across runs and platforms.
- NFR-C2: Engine output **matches every bundled golden reference study**: exact match on zoning and verdict, and within **±0.5%** on derived numeric values. *(Superseded detail: "tolerance configurable" — the method spec §7 pins ±0.5% as a fixed method default inside the fingerprinted constants; no configurable-tolerance mechanism exists. Implemented as specified in Story 1.9.)*
- NFR-C5: The engine + risk crate are gated in **CI** by golden-fixture and property tests (target ≥ 95% coverage of the calculation paths); a failing test blocks merge.
- NFR-R3: Schema migrations are **forward-safe**; an older journal always opens (or is migrated) in a newer build, with **no data loss**.
- NFR-X1: **Identical behavior and numeric results** across Windows, macOS, Linux.

## Done when

- Every bundled golden reference study matches: exact zones and verdict, derived numbers within ±0.5% (NFR-C2).
- The cross-OS determinism check gives the same hash on Windows, macOS and Linux (NFR-C1, NFR-X1).
- Golden, property and metamorphic tests, split-invariance included, block a merge when they fail (NFR-C5).
- A journal is written, migrated and reopened with its provenance intact (NFR-R3).

## References

- parent — _bmad-output/initiative-steadyinvest/initiative-steadyinvest.md, section Requirements
- prd — _bmad-output/initiative-steadyinvest/prd-steadyinvest/prd-steadyinvest.md, section Functional Requirements
- architecture — _bmad-output/initiative-steadyinvest/architecture-steadyinvest/architecture-steadyinvest.md

## Notes

- Retrospective: epic-proven-ssg-core-data-foundation-retrospective.md
- Assumption: `Done when` was drafted by the v6 to v7 migration from the epic goal and its requirements; v6 had none. Guy confirms it.
