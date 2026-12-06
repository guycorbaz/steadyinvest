---
title: "`core` SSG calculation engine"
type: feature
ticket: '8'
status: done
---

# Story 1.8: `core` SSG calculation engine

Status: done

<!-- Epic 1. The heart of the product's math: the deterministic five-section SSG engine consuming
     Story 1.7's CanonicalFinancials. Everything it needs is already pinned: the method spec v1 is
     the oracle, core::method mirrors every threshold, Spike C validated the powd/checked_* paths.
     This story raises the flags/findings the catalogs already declare and produces neutral verdict
     FACTS — the integrity-gated FullVerdict type is Story 1.11; golden fixtures are Story 1.9. -->

## Story

As the developer (Guy, solo),
I want the deterministic five-section SSG engine,
so that a study's canonical inputs produce the exact SSG output set, quality flags and verdict.

## Acceptance Criteria

1. **A pure engine exists in `core::ssg`**: `compute(financials: &CanonicalFinancials, judgment: &JudgmentInputs, observations: &QuarterlyObservations) -> SsgOutputs` (naming may vary per conventions; the quarterly/TTM observations are a distinct third input — they are market facts, not judgments), deterministic (identical inputs ⇒ identical outputs, FR4/FR29), **no I/O / UI / SQL / network** (Cardinal Rule), all math in exact `Decimal` (never `f32`/`f64`), **no rounding anywhere mid-chain** (display-only, `core::rounding`), and **no panic on any input**: every division via `checked_div`, every exponentiation via `checked_powd` (or guarded), and the **spec §9 degenerate-base guard applied BEFORE any `powd`/`ln` call** (Spike C: `checked_powd(-2, 0.5)` silently returns a wrong real number — the guard, not `checked_*`, is the protection). Currency is the caller's: outputs are in whatever native currency the canonical inputs carry (FR5); `core` does no FX.
2. **§1 Growth**: historical **sales CAGR** and **EPS CAGR** by the endpoints method over the usable years (first/last usable year, n = calendar-year span; n = 0, start ≤ 0, end ≤ 0 or sign-crossing ⇒ `unknown`, never 0 — spec §9); **recent quarterly % change** for sales and EPS (`(latest − year_ago) / year_ago × 100`, year-ago ≤ 0 or absent ⇒ `unknown`) from the optional quarterly inputs this story defines; **estimated high/low EPS**: a direct `estimated_high_eps` judgment value wins; else it is derived as `latest_usable_eps × (1 + g_eps)^FORECAST_HORIZON_YEARS` (exact integer-power projection; base = the EPS of the most recent usable year; base or `g_eps` absent ⇒ `unknown`) — same direct-wins pattern as 1.7's PTP gross-up. `estimated_low_eps` is **direct-only** in v1 (a low-EPS judgment is not a growth projection; absent ⇒ `unknown`). Both rules go in the Task 7 interpretation issue.
3. **§2 Management**: per-year **PTP %** (`pre_tax_profit / sales × 100`) and **ROE** (`eps / book_value_per_share × 100`); **5-year averages** = arithmetic mean over the **last 5 usable years** whose ratio is defined; **trend** (up/even/down) using `trend_even_band_pp()` (±0.5 pp vs the 5-yr average). `sales ≤ 0` or `book_value_per_share ≤ 0` ⇒ that year's ratio `unknown` + `negative_or_zero_denominator` finding, excluded from average/trend (spec §9; note: the spec defines this key only for EPS/book-value denominators — extending it to `sales ≤ 0` is an interpretation, Task 7 issue).
4. **§3 P/E history**: per-year **high/low P/E**, **% payout**, **% high yield** over the last 5 usable years; **averages** (avg high P/E, avg low P/E, avg P/E = mean of those two, avg % payout, **avg % high yield**, avg low price — the high-yield average is what §4 option (d) divides by); **current P/E** = `current_price / ttm_eps` where `ttm_eps` = Σ of the 4 quarterly EPS inputs (TTM EPS ≤ 0 or absent ⇒ current P/E, relative value and `relative_value_high` all `unknown`, spec §9); **relative value** = `current_pe / avg_pe × 100`. Per-year EPS ≤ 0 ⇒ that year's P/Es and % payout `unknown` + `negative_or_zero_denominator`, excluded from the averages; per-year `low_price ≤ 0` ⇒ that year's % high yield `unknown` + same finding, excluded from its average. Computed PTP/ROE outside `[−ptp_roe_bound_pct(), +ptp_roe_bound_pct()]` or P/E outside `[pe_axis_min(), pe_axis_max()]` ⇒ `out_of_bounds_ratio` finding, raised in the module that computes the ratio (`management.rs` for PTP/ROE, `valuation.rs` for P/E); value still reported — plausibility never blocks.
5. **§4 Risk & reward**: **forecast high** = `judged_avg_high_pe × estimated_high_eps`; **forecast low** per the 4 options (a) `judged_avg_low_pe × estimated_low_eps`, (b) average low price of last 5 usable years, (c) user-supplied recent severe low, (d) `present_full_year_dividend / (avg_high_yield_pct / 100)` (the §3 5-yr average high yield — interpretation, Task 7 issue) — option (d) **not selectable** when avg high yield ≤ 0 or `unknown` (spec §9 ⇒ `unknown`); **zones** = exact thirds of `forecast_high − forecast_low` with the spec's normative interval bounds (Buy `[low, low+third]`, Neutral `(low+third, low+2·third]`, Sell `(low+2·third, high]`); **present-price zone** (current price outside `[forecast_low, forecast_high]` ⇒ zone `unknown`; `current < forecast_low` additionally raises `low_price_above_current`); **U/D ratio** = `(high − current) / (current − low)`, denominator ≤ 0 ⇒ U/D **undefined** (typed state, never a number, never a panic — spec §9). Degenerate range (`forecast_high ≤ forecast_low`) ⇒ zones/U/D `unknown`, never inverted bands.
6. **§5 Five-year potential**: **present yield** (`present_full_year_dividend / current_price × 100`), **average annual EPS** over the horizon = mean of the projected yearly EPS (exact integer powers), **average annual dividend** (`avg_annual_eps × avg_payout_pct / 100`), **average yield**, **projected appreciation %** (`(high − current) / current × 100`), and **projected total annualised return %** = annualised appreciation **expressed in percent** (`((high/current)^(1/horizon) − 1) × 100`, §9-guarded fractional `powd`) **plus average yield %** (gross dividend — both terms percent before summing). `current_price ≤ 0` ⇒ all §5 outputs `unknown` (interpretation — no §9 row covers it; Task 7 issue).
7. **Flags, findings, confidence**: the engine raises the **quality flags** from the pinned `QUALITY_FLAGS` catalog using ONLY existing `core::method` constants (`ptp_trend_declining`, `roe_trend_declining`, `roe_low`, `eps_lags_sales`, `projected_high_pe_aggressive` (> 20), `projected_high_pe_implausible` (> 25), `ud_below_target` (< 3.0), `ud_extreme` (> 15.0), `relative_value_high` (≥ 100) — normative comparators, spec §7). **A flag is never raised on an `unknown` metric** (unknown ≠ a comparison result): this holds for `relative_value_high` (spec §9), `eps_lags_sales` (either CAGR unknown), `roe_low` (latest ROE unknown), both trend flags (average undefined), and the U/D flags (U/D undefined). `high_debt` is **not raisable in v1** (no debt field exists in `CanonicalFinancials`) — documented + GitHub issue, NOT a silent omission. The three **calc-time plausibility findings** (`out_of_bounds_ratio`, `negative_or_zero_denominator`, `low_price_above_current`) are raised as typed keys mapping 1:1 onto the pinned `PLAUSIBILITY_RULES` strings, **distinct from quality flags** (FR7 vs FR10). The output carries a queryable **`low_confidence` state** iff `usable_years < USABLE_YEARS_FLOOR` (FR8) — computation still runs on available data, never a hard block.
8. **Verdict facts (neutral, NOT `FullVerdict`)**: the output exposes the present-price zone and the four quality-candidate criteria as **facts** — U/D ≥ `ud_target()`, relative value < `relative_value_ceiling_pct()`, present price in the Buy zone, projected appreciation ≥ `verdict_double_appreciation_pct()` — each criterion tri-valued (met / unmet / **unmet-by-insufficiency** when its input is `unknown`, spec §9), plus the combined candidate fact. No recommendation, no banned verb in any string the engine emits (FR13 posture); the integrity-gated `FullVerdict` type (validation/freshness) is **Story 1.11**, not here.
9. **Property + metamorphic tests hold** (proptest + explicit cases, `core/tests/`): **zones ordered** `forecast_low < buy_top < neutral_top < forecast_high` whenever the range is positive (NFR-C3); **U/D ≥ 0** for current price within `(forecast_low, forecast_high]`; **determinism** `compute(x) == compute(x)`; and the **Story 1.7 handoff completes through the engine**: IFRS/GAAP-equivalent inputs ⇒ identical `SsgOutputs`; split-applied inputs (declared event) ⇒ identical `SsgOutputs`; scale-homogeneity — **all** monetary inputs ×k, i.e. the canonical series AND the monetary judgment/observation inputs (`estimated_high/low_eps`, `current_price`, `present_full_year_dividend`, `recent_severe_low`, quarterly sales/EPS), while dimensionless inputs (judged P/Es, growth %) stay fixed ⇒ ratios (CAGR %, PTP %, ROE, P/Es, U/D, relative value, zone classification) **unchanged** and price-dimensioned outputs (forecast high/low, zone bounds) scaled by exactly k (exact-by-construction inputs so `assert_eq!` holds with zero tolerance — see Dev Notes precision trap).
10. **Method discipline intact, gates green**: no constant in `core::method`/`quality_flags`/`rounding`/`method_version` added or changed ⇒ **no `METHOD_VERSION` bump**, `method_fingerprint_is_pinned_to_version` and `determinism_hash_matches_cross_os_contract` (+ the Spike-C pinned digest) pass UNCHANGED. `cargo fmt --all --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings`, `cargo test --all --locked`, `cargo deny check` all green. Every spec-underspecified interpretation this story makes is recorded as a **GitHub issue** (repo `guycorbaz/steadyinvest`), never an inline debt note.

## Tasks / Subtasks

- [x] **Task 1 — Engine input/output types (AC: 1, 2, 7, 8)**
  - [x] New module `core/src/ssg/` (`mod.rs` + by-domain submodules per the architecture tree: `growth.rs` §1, `management.rs` §2, `valuation.rs` §3, `risk_reward.rs` §4, `return_proj.rs` §5; types in `mod.rs` or a `types.rs` — no `utils.rs`).
  - [x] `JudgmentInputs`: `estimated_high_eps`/`estimated_low_eps` (`Option<Decimal>`, direct), `projected_sales_growth_pct`/`projected_eps_growth_pct` (`Option<Decimal>`, the FR6 growth judgment — feeds derivation when direct values absent), `judged_avg_high_pe`/`judged_avg_low_pe` (`Option<Decimal>`), `forecast_low_option` (core-local enum mirroring `contract::ForecastLowOption`'s four variants by name — alignment, not dependency), `recent_severe_low: Option<Decimal>` (option (c) input), `current_price: Option<Decimal>`, `present_full_year_dividend: Option<Decimal>`. Field names MUST cover `core::method::LOAD_BEARING_JUDGMENT_INPUTS` — add the same mechanical subset test as 1.7's (`canonical_field_present` pattern).
  - [x] Quarterly/TTM input shape (the 1.7 deferral this story owns): `QuarterlyObservations { ttm_quarterly_eps: Option<[Decimal; 4]>, latest_quarter_sales/eps, year_ago_quarter_sales/eps: Option<Decimal> }` (exact shape dev's choice; all optional; values are caller-supplied in post-split, native-currency terms — documented v1 assumption, see Dev Notes).
  - [x] `SsgOutputs` grouped by section (`GrowthOutputs`, `ManagementOutputs`, `ValuationOutputs`, `RiskRewardOutputs`, `ReturnOutputs`), every derived value `Option<Decimal>` (`None` = unknown/insufficient — never 0), plus `quality_flags: Vec<…>` (typed keys into the pinned catalog), `findings: Vec<…>` (calc-time plausibility), `low_confidence: bool`, and the verdict-facts struct (AC 8). U/D undefined = typed state (e.g. `Option` + a reason), per §9.
  - [x] Calc-time plausibility keys: extend `normalize::types::PlausibilityKey` with `OutOfBoundsRatio`, `NegativeOrZeroDenominator`, `LowPriceAboveCurrent` (catalog-membership test already exists — extend it), and give the engine its own finding struct with `year: Option<i32>` (`low_price_above_current` is study-level). Do NOT grow `PLAUSIBILITY_RULES` (pinned; fingerprint).
- [x] **Task 2 — §1 growth (AC: 2)**
  - [x] Endpoints CAGR helper: guard `start > 0 && end > 0 && n ≥ 1` BEFORE `checked_powd((end/start), 1/n)`; expose as a pure public helper (the UI's judgment-line CAGR reuses it, epics: "the judgment value can also be set numerically (same `core` function)").
  - [x] Exact integer-power projection helper `project(base, growth_pct, years)` (Spike C: integer `powd` is exact); derive estimated high/low EPS when direct values absent.
  - [x] Quarterly % change with `checked_div`; absent/zero/negative year-ago ⇒ `None`.
- [x] **Task 3 — §2 management (AC: 3)**
  - [x] Per-year PTP %/ROE with `checked_div` + §9 exclusion rules; last-5-usable-years mean; trend vs `trend_even_band_pp()` (latest usable year's value vs the 5-yr average — interpretation, file in the consolidated GitHub issue, Task 7).
- [x] **Task 4 — §3 valuation (AC: 4)**
  - [x] Per-year high/low P/E, payout, high yield; 5-yr averages excluding `unknown` years; current P/E from TTM; relative value; `out_of_bounds_ratio` checks against `ptp_roe_bound_pct()`/`pe_axis_min()`/`pe_axis_max()` (report value AND finding).
- [x] **Task 5 — §4 + §5 (AC: 5, 6)**
  - [x] Forecast high/low (4 options + §9 option-(d) guard); zone thirds with normative interval comparators; present-price zone incl. out-of-range ⇒ `unknown` (+ `low_price_above_current` on the low side); U/D with the §9 undefined rule; degenerate-range guard.
  - [x] §5 outputs incl. annualised total return via §9-guarded fractional `checked_powd`; gross dividend (study side, per spec §5).
- [x] **Task 6 — Flags, findings, confidence, verdict facts (AC: 7, 8)**
  - [x] Raise the 9 computable quality flags with normative comparators (`>`, `≥`, `<`, `≤` exactly as spec §2/§7 — boundary tests at 20, 25, 3.0, 15.0, 100, 10, ±0.5 pp, plus equal-CAGRs ⇒ `eps_lags_sales` NOT raised, strict `<`); never on `unknown` metrics (AC 7); `low_confidence` from `usable_years < USABLE_YEARS_FLOOR`; verdict facts with unmet-by-insufficiency semantics; assert no engine-emitted string contains a `BANNED_VERBS_EN/FR` entry **excluding the zone-label nouns** Buy/Neutral/Sell — spec §6 explicitly exempts them (they name the price bands, they are not imperatives); check finding/flag/state strings (cheap posture test; the full Story 2.14 checker is UI-side).
- [x] **Task 7 — Tests + issues (AC: 9, 10)**
  - [x] `core/tests/ssg_engine.rs`: hand-computed explicit cases per section (Tutorial-style worked example), §9 degenerate-input table (each engine row of spec §9 has a test — the PTP gross-up `tax_rate ≥ 1` row is 1.7's, already tested there, do not re-test normalization here), boundary comparator tests. Explicit assert messages carrying the computed values (1-6/1-7 lesson: failures self-explain).
  - [x] `core/tests/ssg_metamorphic.rs`: determinism, zones-ordered, U/D ≥ 0 (in-range domain), and the three 1.7-handoff properties driven through `normalize` → `compute` (reuse `normalize_metamorphic.rs`'s exact-by-construction generators/strategies; update its handoff comments to point here).
  - [x] File GitHub issues for each interpretation made where the spec is silent: trend "recent years vs 5-yr average" reading; CAGR endpoints/n and `end ≤ 0` rule; estimated-EPS derivation base + low-EPS direct-only rule (AC 2); option (d) divides by the 5-yr **average** high yield (AC 5); out-of-range present-price zone = `unknown`; degenerate range; `current_price ≤ 0` ⇒ §5 unknown; quarterly `year-ago ≤ 0` ⇒ unknown; `negative_or_zero_denominator` extended to `sales ≤ 0` (PTP); the `≥` comparator chosen for the verdict-appreciation criterion ("roughly doubling" is not in the §7 tables); §5 mean-vs-middle-year choice; `high_debt` not computable in v1 (no debt input). One consolidated "Story 1.8 method interpretations" issue is fine — for the next `METHOD_VERSION` bump, like issue #12. Also file a separate issue for Epic 2: `contract::Judgment` cannot yet persist `recent_severe_low`, `present_full_year_dividend` or the growth-% judgments (contract is on the Do-NOT-modify list here — the Epic-2 mapping story owns that schema evolution).
- [x] **Task 8 — Gates & status (AC: 10)**
  - [x] `cargo fmt --all --check` · `cargo clippy --all-targets --all-features --locked -- -D warnings` · `cargo test --all --locked` · `cargo deny check` — all green; `method_fingerprint_is_pinned_to_version`, `determinism_hash_matches_cross_os_contract`, Spike-C digest all UNCHANGED.
  - [x] Update `sprint-status.yaml` (1-8 transitions) and this story's Dev Agent Record / File List.

## Dev Notes

### The architecture this story completes — engine over 1.7's canonical layer

The pipeline is `normalize(RawFinancials) -> CanonicalFinancials` (done, 1.7) → **`compute(&CanonicalFinancials, &JudgmentInputs) -> SsgOutputs` (this story)**. The engine consumes the canonical output as-is: years sorted ascending, splits already rebased, PTP already canonicalized (§2 gross-up done — do NOT re-derive it), `usable_years` already counted, input-shape findings already attached. The engine adds the **calc-time** half: ratios, projections, zoning, flags, verdict facts. It must NOT re-run any 1.7 check (no split detection, no currency/fiscal checks) and must NOT take `Result` — the caller resolves `NormalizeError` before computing. [Source: core/src/normalize/{mod,types}.rs; 1-7 story]

### Type boundary unchanged: core does NOT depend on contract

Same rule as 1.7: `core` deps stay `rust_decimal` (+maths), `serde` (unused by ssg types in this story), `sha2`. `JudgmentInputs` is a plain `Decimal` struct whose names mirror `contract::Judgment` (`estimated_high_eps`, `estimated_low_eps`, `judged_avg_high_pe`, `judged_avg_low_pe`, `forecast_low_option`, `current_price`) and `core::method::LOAD_BEARING_JUDGMENT_INPUTS` — glued by the mechanical subset-test pattern 1.7 established, not by import. The contract→core mapping (Cell unwrapping, Money parsing, provenance) is the caller's job (app in Epic 2). Note `contract::Judgment` has no growth-% fields: the judged growth rates are engine inputs (FR6) whose *resulting* estimated EPS are what the contract persists as load-bearing — derivation is deterministic so the persisted values remain the source of truth. [Source: contract/src/study.rs; core/src/method/mod.rs; 1-7 story "Type boundary"]

### What ALREADY exists — consume, never re-literal, never modify

- **`core::method`** pins EVERY threshold this story needs: `ud_target()` 3.0, `ud_extreme()` 15.0, `relative_value_ceiling_pct()` 100, `high_pe_aggressive()` 20, `high_pe_implausible()` 25, `roe_low_pct()` 10, `trend_even_band_pp()` 0.5, `verdict_double_appreciation_pct()` 100, `ptp_roe_bound_pct()` 100, `pe_axis_min()`/`pe_axis_max()` 0/200, `USABLE_YEARS_FLOOR` 5, `FORECAST_HORIZON_YEARS` 5, `ZONE_COUNT` 3, both load-bearing lists. **This story is designed to add NO method constant** — any addition/change breaks `method_fingerprint` and demands a `METHOD_VERSION` bump (out of scope). If an interpretation seems to need a new constant, it doesn't: record the interpretation in the GitHub issue instead. [Source: core/src/method/mod.rs]
- **`core::quality_flags`** pins the 10-flag catalog + 6 plausibility strings. The engine *raises* them; the catalogs must not grow. [Source: core/src/quality_flags.rs]
- **`core::rounding`** is display-only — the engine calls **none of it**. Full `Decimal` precision end to end (spec §8). The §4 third (`range/3`) is genuinely non-terminating and truncates at 28 significant digits (`/5` always terminates — ×2/÷10) — deterministic and ~24 orders inside the golden tolerance; do not "fix" with rounding. [Source: core/src/rounding.rs; spec §8; Spike C]
- **`core::normalize`** provides `CanonicalFinancials { years, findings, usable_years }`, `CanonicalYear` (7 value fields + `usability`), `YearUsability::Insufficient { missing }`, `PlausibilityKey`/`Finding`, and the `canonical_field_present`/`missing_load_bearing` lookup pattern to copy for the judgment subset test. [Source: core/src/normalize/types.rs]
- **Pinned snapshots that must NOT move**: `method_fingerprint` `f79e3c11…1d1d`, determinism hash `eb45e761…d34f` (core/src/lib.rs), Spike-C digest `d9af5553…5557` (core/tests/spike_c_cagr_precision.rs). `core/src/lib.rs` gets `pub mod ssg;` + re-exports, nothing else. [Source: core/src/lib.rs; core/src/method/mod.rs tests]

### The `powd` discipline — Spike C's findings are binding

Measured on `rust_decimal` 1.42 (Spike C, 2026-06-11): bare `ln(0)`/`powd`-overflow **panic**; `checked_powd`/`checked_ln` return `None` on those; **but `checked_powd(-2, 0.5)` silently returns `-1.4142…`** (computes `sign(x)·|x|^y` — mathematically complex, a plausible-but-wrong number). Therefore the **§9 guard runs BEFORE the math**: CAGR and annualised return require base ratio > 0 (`start > 0 && end > 0`; `current > 0 && forecast_high > 0`) — the engine must never reach `powd` with a non-positive base. Integer-power projections (`(1+g)^5`) are **exact**; fractional powers carry ≤ ~1e-27 relative error — both fine. Use `checked_powd` anyway (overflow protection on extreme inputs). The 14 Spike-C tests regression-gate all of this — they are the engine's safety net, leave them untouched. [Source: docs/spikes/spike-c-decimal-cagr-determinism.md; deferred-work.md 1-1/1-2 items "checked paths land with the engine in Story 1.8"]

### Spec §9 is the engine's hardest requirement — every row is a test

The degenerate-input table (spec §9) was written FOR this story. Implement each row exactly: U/D denominator ≤ 0 ⇒ undefined (typed state) + `low_price_above_current` when strictly below; CAGR base ≤ 0/sign-cross ⇒ unknown; TTM EPS ≤ 0 ⇒ current P/E AND relative value AND `relative_value_high` all unknown (the flag is not raised on unknown — "unknown" ≠ "≥ 100"); per-year EPS ≤ 0 / book value ≤ 0 ⇒ year excluded from that average + `negative_or_zero_denominator`; option (d) with high yield ≤ 0 ⇒ not selectable. The verdict-facts layer then implements "unmet-by-insufficiency": an unknown criterion makes the candidate fact NOT met while staying queryably distinct from a measured miss. Never a silent 0, never a panic, never `Some(wrong_number)`. [Source: docs/method/ssg-method-spec-v1.md §9]

### Precision trap in the metamorphic suite — exact-by-construction or it flakes

1.7's lesson applies with more force here because the engine divides more. Scale-homogeneity ×k: `(k·range)/3` ≠ `k·(range/3)` in truncated `Decimal` when `range/3` is non-terminating (e.g. range 1: third = 0.33…3; k = 3: 1 vs 0.99…9). So for **zero-tolerance** `assert_eq!`: (a) construct generator values so divisions terminate (ranges divisible by 3, last-5 sums divisible by 5 — 1.7's "terminating-quotient strategy sets" trick), or (b) assert the **dimensionless/categorical** outputs exactly (CAGR %, P/Es, U/D, relative value, zone classification, flags) and the price-dimensioned ones on terminating-constructed inputs only. Do not paper over a mismatch with a tolerance — that hides real bugs; constrain the construction instead. [Source: 1-7 story "split handling — the exact-test trick"; core/tests/normalize_metamorphic.rs]

### Interpretations to make (and file) — the spec is deliberately thin here

Same pattern as 1.7's issue #12: implement a defensible reading using ONLY existing constants, record it in a GitHub issue for the next `METHOD_VERSION` bump, never edit the spec in-story. Known thin spots: estimated-EPS derivation (base = latest usable EPS; low-EPS direct-only — AC 2); option (d)'s divisor = the §3 5-yr average high yield (AC 5); trend = latest-usable-year vs 5-yr average (±0.5 pp band); endpoints-CAGR n = calendar-year span between first/last usable year (gaps compound across); `end ≤ 0` ⇒ CAGR unknown (zero is neither sign — rule it out explicitly); present price outside `[forecast_low, forecast_high]` ⇒ zone `unknown` (the spec defines zones only over the range); `forecast_high ≤ forecast_low` ⇒ zones/U-D unknown; §5 average annual EPS = **mean** of projected yearly EPS (spec allows middle-year as alternative — pick mean, deterministic); quarterly inputs assumed post-split/native-currency (the engine cannot re-check: quarterly data bypasses `normalize` in v1). [Source: docs/method/ssg-method-spec-v1.md §1–§5; deferred-work.md 1-2 "split_series_break precision" precedent]

### Scope boundaries — what 1.8 does NOT do

- **No `FullVerdict`** (compiler-gated validated+fresh construction) and no coherence-frame invariants — Story 1.11 (`core/src/verdict.rs` stays unborn; don't squat the name).
- **No golden fixtures / no serde on engine types** — Story 1.9 owns the fixture format and the runner; this story's tests are constructed-input unit/property tests. (Workspace `rust_decimal` still has no `serde` feature.)
- **No input-shape plausibility** (split/currency/fiscal — done, 1.7) and no re-derivation of canonical values (PTP gross-up is done upstream).
- **No UI/display**: no rounding, no formatting, no banned-verb *enforcement framework* (Story 2.14) — just the cheap self-check that engine-emitted strings are clean.
- **No persistence/provenance/dep-hash stamping** (caller/Epic 2-3) and no FX (Epic 6); no criterion benches (nice-to-have from the architecture tree — only if trivial, else skip; NFR-P2's ~1 s budget is orders away for pure decimal math on ≤ 10 years).
- **No new crates, no CI changes** (`cargo test --all --locked` picks the new tests up; Linux-only stays).

### Previous story intelligence (1-7 dev record + review)

- `normalize`'s public API is `normalize(raw) -> Result<CanonicalFinancials, NormalizeError>`; tests build raw inputs via `RawYear::empty(year)` + field assignment — reuse that builder style.
- 1.7's review added `book_value_per_share` to the metamorphic generators — the §2 ROE path is therefore generator-covered; extend, don't fork, those strategies.
- The 1.7 handoff comments in `core/tests/normalize_metamorphic.rs` explicitly promise "1.8's test suite extends these metamorphic tests through the engine" — AC 9 closes that promise; update those comments to point at the new file.
- MSRV 1.96 (`rust-toolchain.toml` — the architecture's "1.88" is stale). Clippy `-D warnings` covers `--all-targets`: proptest closures and integration tests are linted (1.7 hit `redundant_closure` exactly there).
- "Done" = demonstrably works: assert messages carry the measured/diverging values so CI failures self-explain.
- Internally-consistent test fixtures matter: 1.7's only debug-log failure was a fixture whose price series contradicted its own split declaration — hand-build the §1–§5 worked example coherently (a Tutorial-style company where every section's expected value is hand-computed once and cross-checked).

### Project Structure Notes

- **New:** `core/src/ssg/` (`mod.rs`, `growth.rs`, `management.rs`, `valuation.rs`, `risk_reward.rs`, `return_proj.rs` — the architecture's exact §-to-file mapping; types in `mod.rs`/`types.rs` as granularity dictates); `core/tests/ssg_engine.rs`; `core/tests/ssg_metamorphic.rs`.
- **Modified:** `core/src/lib.rs` (add `pub mod ssg;` + re-exports; probe/hash untouched); `core/src/normalize/types.rs` (extend `PlausibilityKey` with the 3 calc-time variants + extend its catalog-membership test + update the enum's doc comment, which currently says the calc-time keys live "not here" — additive, no behavior change to 1.7 paths); `core/tests/normalize_metamorphic.rs` (handoff comments only); `_bmad-output/initiative-steadyinvest/archive-v6/sprint-status.yaml` (1-8 transitions).
- **Do NOT modify:** `core/src/method/mod.rs` / `method_version.rs` / `quality_flags.rs` / `rounding.rs` (fingerprint!); `core/src/lib.rs` probe/hash + pinned `EXPECTED`; `core/tests/spike_c_cagr_precision.rs`; `core/src/normalize/{mod,splits,gaap,checks}.rs` (1.7's logic is done and review-approved); `docs/method/ssg-method-spec-v1.md` (issues, not edits); `contract/` (no change; core must not depend on it); `.github/workflows/ci.yml`.
- **Naming:** snake_case modules by domain, `PascalCase` types (`JudgmentInputs`, `SsgOutputs`, `GrowthOutputs`, …); pure fns like `core::ssg::forecast_high_price(…) -> Option<Decimal>` (the architecture's own example); no `utils.rs`.

### References

- [Source: epics.md#Story 1.8] — user story + ACs (full SSG output set in native currency, quality flags + plausibility + low-confidence, property invariants, Cardinal Rule/FR29)
- [Source: epics.md#Epic 1 "Includes:"] — engine is the epic's centerpiece; judgment settable numerically via "the same `core` function" (expose the CAGR/projection helpers publicly)
- [Source: docs/method/ssg-method-spec-v1.md §1] — the five-section output set, every formula (CAGR, quarterly %, PTP, ROE, P/Es, payout, yields, forecasts, zones, U/D, §5 returns) + verdict criteria
- [Source: docs/method/ssg-method-spec-v1.md §2/§3] — quality-flag table (severities, thresholds) and plausibility table (the 3 calc-time keys land here)
- [Source: docs/method/ssg-method-spec-v1.md §4/§5] — usable-year rule, low-confidence < 5, load-bearing input definition (verdict gating semantics — consumed at fact level here, type level in 1.11)
- [Source: docs/method/ssg-method-spec-v1.md §7] — normative comparators; golden tolerance is 1.9's concern but the constants are fingerprinted now
- [Source: docs/method/ssg-method-spec-v1.md §9] — the binding degenerate-input table ("binding for the engine, Story 1.8")
- [Source: core/src/method/mod.rs] — every pinned constant + the two load-bearing lists + fingerprint discipline
- [Source: core/src/quality_flags.rs] — pinned QUALITY_FLAGS / PLAUSIBILITY_RULES catalogs (raise, don't grow)
- [Source: core/src/normalize/types.rs / mod.rs] — `CanonicalFinancials`/`CanonicalYear`/`YearUsability`/`PlausibilityKey` input vocabulary; subset-test pattern to replicate for judgment inputs
- [Source: core/src/lib.rs] — module wiring + the determinism probe/hash that must not move
- [Source: contract/src/study.rs] — `Judgment`/`ForecastLowOption` names to mirror (alignment, not dependency)
- [Source: docs/spikes/spike-c-decimal-cagr-determinism.md] — `powd`/`checked_*` behavior table (incl. the silent negative-base trap), exact-integer-power result, precision statement, "Stories 1.7/1.8 build on `rust_decimal` … using `checked_*` paths and the §9 degenerate-base guard"
- [Source: deferred-work.md 1-1/1-2 reviews] — "checked paths … land with the engine in Story 1.8"; degenerate-input rules deferral closed by this story
- [Source: 1-7-core-normalization-layer.md] — predecessor patterns: by-domain modules, exact-by-construction metamorphic discipline, issue-not-spec-edit precedent (#12), gates `--locked`
- [Source: architecture.md#Complete Project Directory Structure] — `core/src/ssg/` file layout; #Implementation Patterns — Cardinal Rule, no floats, naming; MSRV note stale (1.96 actual)
- [Source: prd.md FR4/FR5/FR7/FR8/FR10/FR29 + Appendix A] — requirement wording the ACs trace to

### Tech currency note (web research consciously skipped)

`rust_decimal` 1.42 (`maths`) was empirically validated against this exact workload by Spike C on 2026-06-11 (same week), including the panic/checked behavior table and a pinned cross-OS digest; no new external crate enters the workspace in this story. Fresh web research would add nothing the spike didn't measure locally — the spike doc is the authoritative, more-reliable source here.

## Dev Agent Record

### Agent Model Used

Claude Fable 5 (claude-fable-5) — Claude Code CLI

### Debug Log References

- First metamorphic run of `scale_homogeneity_through_engine` failed exactly on the story's predicted precision trap: `avg_annual_dividend`'s product chain (`avg_annual_eps × avg_payout`) exceeded 28 significant digits when the payout quotient was non-terminating, so `(k·a)·p` and `k·(a·p)` rounded differently (`…8659` vs `…866`). Fixed per the story's prescribed direction — constrain the construction, never add tolerance: growth % drawn as integers (projection factor scale 2 ⇒ `(1+g)^5` ≤ 11 significant digits) and per-year dividends constructed as `eps × p` with 2-decimal `p` (payout % exact). Stale proptest-regressions seed (pre-redesign strategy signature) removed.
- One clippy `-D warnings` hit (`double_ended_iterator_last` in `usable_endpoints`) — `next_back()` instead of `last()`. 1.7's "clippy covers --all-targets" lesson held.

### Completion Notes List

- **AC 1** — `core::ssg::compute(&CanonicalFinancials, &JudgmentInputs, &QuarterlyObservations) -> SsgOutputs`: pure (no I/O/UI/SQL/network), exact `Decimal` end to end, zero rounding (calls nothing in `core::rounding`), every division `checked_div`, every exponentiation `checked_powd` behind the §9 positive-base guard (CAGR, annualised return), native-currency passthrough (no FX). `project()` additionally degrades growth < −100 %/yr to `None` (Spike-C sign trap extends to even integer powers).
- **AC 2** — §1 in `growth.rs`: endpoints CAGR (public helper `endpoints_cagr_pct` for the UI's numeric judgment entry, plus public `project`), quarterly % change (year-ago ≤ 0 ⇒ unknown), estimated high EPS direct-wins-else-derived from latest usable EPS, estimated low EPS direct-only.
- **AC 3** — §2 in `management.rs`: per-year PTP/ROE over all canonical years, last-5-usable-years means excluding unknown ratios, trend = latest usable year vs 5-yr average ± `trend_even_band_pp()`; `sales ≤ 0`/`bvps ≤ 0` ⇒ unknown + `negative_or_zero_denominator`.
- **AC 4** — §3 in `valuation.rs`: per-year high/low P/E, payout, high yield over the window with §9 exclusions; the six averages incl. `avg_high_yield_pct` (option-(d) divisor) and `avg_low_price` (option (b)); current P/E from Σ 4 quarterly EPS (TTM ≤ 0 ⇒ current P/E, relative value AND the flag all unknown); `out_of_bounds_ratio` against `ptp_roe_bound_pct()` / `pe_axis_min()` / `pe_axis_max()` raised in the module computing the ratio, value still reported.
- **AC 5** — §4 in `risk_reward.rs`: forecast high; the four forecast-low options with the §9 option-(d) guard; exact thirds with the normative interval comparators (closed Buy top, half-open Neutral/Sell); out-of-range price ⇒ zone unknown; `current < forecast_low` ⇒ `low_price_above_current` (equality allowed, no finding); U/D as the typed `UpsideDownside` state (Ratio/Undefined/Unknown — never a panic, never a number on a non-positive denominator); degenerate range (incl. thirds collapsing at the 28-digit precision limit) ⇒ zones/U-D unknown.
- **AC 6** — §5 in `return_proj.rs`: gated on `current_price > 0`; present yield, mean of projected yearly EPS (exact integer powers, /5 terminating), average dividend/yield, appreciation %, total annualised return % = §9-guarded fractional `powd` term + average yield (both percent, gross dividend).
- **AC 7** — 9 computable flags raised in pinned-catalog order with normative comparators (strict >20/>25/<3/<10, >15, ≥100, ±0.5 pp, strict eps<sales); never on unknown metrics (typed-state matches make this structural); `high_debt` documented unraisable (typed-key test pins it as the only catalog gap; issue #13). 3 calc-time keys added to `normalize::types::PlausibilityKey` (catalog-membership test now exhaustive); engine `CalcFinding` carries `year: Option<i32>`; `low_confidence = usable_years < USABLE_YEARS_FLOOR`.
- **AC 8** — `VerdictFacts`: tri-valued `CriterionFact` (Met / Unmet / UnmetByInsufficiency) for the four candidate criteria + combined fact; U/D Undefined ⇒ insufficiency (§9 "verdict withheld"); banned-verb posture test over the engine string inventory with the spec-§6 zone-label exemption.
- **AC 9** — `ssg_engine.rs` (23 tests): hand-computed worked example (5 years of exact 1.1-powers; every section cross-checked), full §9 table, boundary comparators at 20/25/3.0/15.0/100/10/±100 %, FR8 small-window behavior. `ssg_metamorphic.rs` (6 properties): determinism + no-panic sweep over signed/zero/missing inputs, NFR-C3 zone ordering, U/D ≥ 0 in-range, and the three 1.7-handoff invariances driven through `normalize → compute` with zero tolerance (dimensionless outputs value-identical; price-dimensioned outputs ×k exact via terminating-thirds/terminating-payout construction). 1.7 handoff comments updated to point here.
- **AC 10** — no method/quality_flags/rounding/method_version constant touched: `method_fingerprint_is_pinned_to_version`, `determinism_hash_matches_cross_os_contract` and the Spike-C digest all pass UNCHANGED. `cargo fmt --all --check` · `clippy --all-targets --all-features --locked -D warnings` · `test --all --locked` (117 core tests + workspace) · `cargo deny check` all green. Interpretations filed as GitHub issue #13 (consolidated, for the next METHOD_VERSION bump); contract-schema gap filed as #14 (Epic 2).

### File List

- `core/src/ssg/mod.rs` (new — compute orchestration, flags, verdict facts, posture test)
- `core/src/ssg/types.rs` (new — JudgmentInputs/QuarterlyObservations/SsgOutputs + section outputs, typed keys, subset tests)
- `core/src/ssg/growth.rs` (new — §1; public `endpoints_cagr_pct`/`project`)
- `core/src/ssg/management.rs` (new — §2)
- `core/src/ssg/valuation.rs` (new — §3)
- `core/src/ssg/risk_reward.rs` (new — §4)
- `core/src/ssg/return_proj.rs` (new — §5)
- `core/tests/ssg_engine.rs` (new — worked example, §9 table, boundary comparators)
- `core/tests/ssg_metamorphic.rs` (new — determinism, NFR-C3, U/D ≥ 0, 1.7-handoff invariances through the engine)
- `core/tests/ssg_qa_e2e.rs` (new — QA gap-coverage suite, 9 tests: forecast-low options (b)/(c), positive flag firings, Neutral/Sell zones, out-of-bounds through the engine, direct-only low-EPS cascade, Up trend)
- `_bmad-output/initiative-steadyinvest/tickets/epic-proven-ssg-core-data-foundation/test-summary.md` (modified — Story 1.8 QA automation summary prepended)
- `core/src/lib.rs` (modified — `pub mod ssg;` + re-exports; probe/hash untouched)
- `core/src/normalize/types.rs` (modified — 3 calc-time `PlausibilityKey` variants + exhaustive catalog test + doc update; no 1.7 behavior change)
- `core/tests/normalize_metamorphic.rs` (modified — handoff comment now points at `ssg_metamorphic.rs`)
- `_bmad-output/initiative-steadyinvest/archive-v6/sprint-status.yaml` (modified — 1-8 transitions)
- `_bmad-output/initiative-steadyinvest/tickets/epic-proven-ssg-core-data-foundation/tickets/story-core-ssg-calculation-engine-plan.md` (modified — this record)

## Senior Developer Review (AI)

**Reviewer:** Guy (autonomous story-automator review) — 2026-06-11
**Outcome:** Approve — story status `review` → `done`.

### Scope reviewed

All 12 code files (7 `core/src/ssg/` modules, 3 test suites incl. the QA-generated `ssg_qa_e2e.rs`, `lib.rs`, `normalize/types.rs`) read in full and validated against the 10 ACs, the spec-§9 table, the pinned catalogs and the git working tree. Gates re-executed during review: `cargo fmt --all --check`, `clippy --all-targets --all-features --locked -D warnings`, `cargo test --all --locked` (126 core tests + workspace, 0 failures), `cargo deny check` — all green. `method_fingerprint_is_pinned_to_version`, `determinism_hash_matches_cross_os_contract` and the Spike-C digest pass unchanged. GitHub issues #13 (interpretations — all twelve Task-7 items present) and #14 (contract schema gap) verified open and complete.

### AC verification

- AC 1–8: IMPLEMENTED — every formula, §9 row, comparator and tri-state checked against code (`growth.rs`/`management.rs`/`valuation.rs`/`risk_reward.rs`/`return_proj.rs`/`mod.rs`). §9 positive-base guard confirmed BEFORE every `powd` (CAGR, annualised return); flag raise order matches the pinned catalog (with `high_debt` pinned as the only unraisable entry by test); findings emission order matches the `SsgOutputs` doc.
- AC 9: IMPLEMENTED — zones-ordered (NFR-C3), U/D ≥ 0 in-range, determinism/no-panic sweep over signed inputs, and the three 1.7-handoff invariances driven through `normalize → compute` with zero tolerance (terminating-thirds/terminating-payout construction).
- AC 10: IMPLEMENTED — no method constant touched, all gates green, interpretations filed as issues, never inline.

### Findings (1 Medium, 3 Low — all fixed in-review)

1. **[MEDIUM][fixed]** File List omitted `core/tests/ssg_qa_e2e.rs` and `tests/test-summary.md` (both in git, produced by the QA automation step) → File List completed.
2. **[LOW][fixed]** Change Log claimed "12 in-module unit tests"; actual count is 16 (2 mod + 3 types + 4 growth + 3 management + 2 risk_reward + 2 return_proj) → corrected.
3. **[LOW][fixed]** Dev Agent Record predated the QA pass (said 117 core tests; now 126) → QA pass recorded as its own Change Log entry.
4. **[LOW][fixed]** The FR13 posture-gate string inventory (`engine_emitted_strings_contain_no_banned_verbs`) is hand-maintained; a future `CalcFinding::context` string would silently escape it → `CalcFinding` doc now instructs adding new contexts to that inventory (`core/src/ssg/types.rs`).

No security, performance or correctness defects found: no I/O/float/rounding in the engine, every division `checked_div`, no panic path reachable (property-swept), no banned verb emitted, currency passthrough intact.

## Change Log

| Date | Change |
|------|--------|
| 2026-06-11 | Story 1.8 created (ready-for-dev): deterministic five-section SSG engine in `core::ssg` over 1.7's `CanonicalFinancials` — §1 CAGR/projections (§9-guarded `checked_powd`), §2 ratios+trends, §3 P/E history+relative value, §4 forecasts/zones/U-D, §5 return projection; raises the pinned quality flags + the 3 calc-time plausibility keys + low-confidence; neutral verdict facts (FullVerdict deferred to 1.11); property/metamorphic suite completing the 1.7 handoff; no METHOD_VERSION bump, fingerprint/hashes untouched; spec-thin interpretations to be filed as GitHub issues. Ultimate context engine analysis completed — comprehensive developer guide created. |
| 2026-06-11 | Story 1.8 implemented (review): `core::ssg` engine landed — 7 new modules (`mod`/`types`/`growth`/`management`/`valuation`/`risk_reward`/`return_proj`), 29 new integration tests (23 explicit + 6 properties) + 16 in-module unit tests; `PlausibilityKey` extended with the 3 calc-time keys (catalog test now exhaustive); 1.7 handoff completed through the engine with zero-tolerance metamorphic assertions; all gates green (fmt/clippy/test/deny), method fingerprint + determinism hash + Spike-C digest UNCHANGED; interpretations filed as GitHub issue #13, contract::Judgment schema gap as #14. |
| 2026-06-11 | QA automation pass: `core/tests/ssg_qa_e2e.rs` added (9 gap-coverage tests over `normalize → compute`: forecast-low options (b)/(c), positive firings of `eps_lags_sales`/`roe_low`/`roe_trend_declining`/`ud_below_target`, Neutral/Sell zones, `out_of_bounds_ratio` through the engine, direct-only low-EPS cascade, Up trend); core suite now 126 tests, all green. Summary in `tests/test-summary.md`. |
| 2026-06-11 | Senior Developer Review (AI) — adversarial review completed, story approved → done. 0 critical/high; 1 medium + 3 low findings, all fixed in-review: File List completed (QA suite + test-summary were undocumented), unit-test count corrected (12 → 16), QA pass recorded in this Change Log, `CalcFinding` doc now points new `context` strings at the FR13 posture-gate inventory. All 10 ACs verified IMPLEMENTED against code; every [x] task evidenced; gates re-run green (fmt/clippy/126 core tests + workspace/deny); fingerprint `f79e3c11…`, determinism hash and Spike-C digest unchanged; issues #13/#14 verified open and complete. |

## Criteria from the v6 epics file

Story 1.8, as `epics.md` stated it; merged here by the v6 to v7 migration.

As the developer,
I want the deterministic five-section SSG engine,
So that a study's canonical inputs produce the exact SSG output set, quality flags and verdict.

**Acceptance Criteria:**

**Given** canonical inputs and judgment inputs (future growth, forecast P/E, low-price method)
**When** the engine computes
**Then** it produces the full **SSG output set in native currency** (growth, management ratios, P/E
history, zoning, U/D ratio, 5-yr return projection) per the method spec, deterministically (FR4, FR5)
**And** it raises **quality flags** (Appendix-A thresholds) (FR7) and **plausibility warnings** (distinct
from quality flags) (FR10), and emits a **low-confidence** state when usable years < 5 (FR8)
**And** property invariants hold (zones ordered low<buy<hold<sell<high; U/D ≥ 0)
**And** the engine performs **no I/O / no UI / no SQL / no network** (Cardinal Rule) and recomputes on any input/judgment change (FR29).
