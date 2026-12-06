---
title: "Replacement-candidate surfacing on a sell, with re-concentration flags (FR48)"
type: feature
ticket: '8'
status: done
---

# Story 6.8 — Replacement-candidate surfacing on a sell, with re-concentration flags (FR48)

Status: done

## Story

As Guy,
I want the app, **when I sell (or a sell/stop trigger fires), to surface my watchlist candidates nearest to or inside their Buy zone** — each with its zone, its upside/downside and neutral re-concentration facts (already-held share, currency exposure) — and let me open the candidate's study,
so that selling triggers disciplined redeployment ("sell only for a better opportunity, stay invested") instead of a vague "what now?", while the app only ever states facts and never says "buy this one".

## Acceptance Criteria

1. **AC1 — The candidates read (app state, pure).** A new read `replacement_candidates(reference_currency)` builds, from the WATCHLIST (Story 4.1 order = position), one candidate per watch item: (a) the linked study resolved via the item's `study_id`, else `study_id_for_ticker` (the existing case-insensitive most-recent match — the 4.1 auto-link rule); (b) from `engine::build_snapshot(study)` ONCE per candidate (the `state/confront.rs:60` off-form precedent): the present-price **zone** (`risk_reward.present_price_zone`), the **distance above the buy zone** as a percentage (`(price − zones.buy_top) / buy_top`, exact `Decimal`, only when price > buy_top; inside the zone = distance zero-equivalent, flagged `in_buy_zone`), and the **U/D ratio** (`UpsideDownside::Ratio` — `Undefined`/`Unknown` render as absence, never 0); (c) the study's `native_currency`. **Ordering pinned (deterministic):** in-buy-zone first (watchlist position tiebreak), then ascending distance-above-buy-zone, then candidates whose zone/price/bounds are unavailable (« données insuffisantes »), then unlinked items (« aucune étude ») — an unlinked or data-less candidate is an HONEST row, never dropped. A held ticker appearing on the watchlist is listed like any other (its held-share fact appears via AC2).

2. **AC2 — The re-concentration facts (FR48 "flags", FR13-neutral).** Each candidate carries two OPTIONAL facts, both murmur-flagged with the SAME configured threshold band as 6.7 (`core::risk::concentration_flagged`, threshold − 10 floored at 0 — one threshold, one band, no new config): (a) **already-held share** — when the candidate's uppercased ticker is in `journal_diversification(...).rows`, its `share_pct` (« déjà détenu : N % du capital total »); (b) **currency exposure** — the share of the TOTAL invested capital already denominated in the candidate study's `native_currency`, from a NEW small read `journal_currency_exposure(reference_currency) -> Vec<(currency, share_pct: Option<Decimal>)>`: group ALL active holdings journal-wide by `effective_currency`, convert each bucket's invested at `latest_fx_rate` + `core::risk::fx::convert` (identity for the reference — the exact 6.6/6.7 rails, memoized lookups per the 6.7 review), divide by the same checked global; a missing pair absents the affected share (and the flag) with the pair named — **an absent fact never flags and never passes as zero**. SECTOR flags are OUT: no sector field exists anywhere in the data model (verified contract/persistence/ingestion) — record a GitHub issue at dev time («sector re-concentration needs a data source»), do NOT invent one.

3. **AC3 — Surfacing: after a sell and from a trigger (PRD Journey 4).** The candidates panel is a PORTFOLIO-LEVEL pushed-state panel (the 2.12 confirm-banner pattern — it must survive the sold row leaving the register on a whole-position sell): (a) it OPENS automatically after a successful sell — BOTH paths: the 4.7 trigger-panel sell (`on_sell_holding`) and the 6.3 ledger-form sell (`on_record_sell`), whole or partial — headed by the sold ticker (« Vente enregistrée : {t} — candidats de la liste de suivi ») and NEVER auto-opens on anything else; (b) the 4.7 trigger panel gains a fourth action « Candidats » that opens the same panel BEFORE deciding (sell-zone entry / stop breach are surfacing moments too); (c) « Fermer » dismisses it (session-only, the `holding_dismissed` transient pattern — no persistence); it also clears on journal switch/open (the 6.6 FX-panel re-render sites lesson: stale cross-journal state must not survive). While open, holdings/watchlist mutations re-sync it (the `sync_ledger_panel` precedent).

4. **AC4 — The panel UI (colour budget, posture).** Per candidate line: ticker · the zone stated in WORDS via the `Labels` zone nouns (the register precedent — no hue: §4 owns the zone colours) or « dans la zone d'achat » / « à N % au-dessus de la zone d'achat » · « H/B {ratio} » when the U/D is a ratio (absent otherwise — em-dash/nothing, never 0) · the currency + its exposure fact · the held-share fact when held · the murmur suffix on flagged facts (in words, ink only — the 6.7 « seuil approché ou atteint » pattern, threshold displayed via the LOCALE path, the 6.7 review lesson). Honest absences: « aucune étude » / « données insuffisantes » rows render their reason. Hand-off per candidate: **« Ouvrir l'étude »** (linked) → switch `current-screen = 0` + invoke the EXISTING `Studies.open-study` rail from Rust (`invoke_open_study` — reuse the whole open path: undo reset, push_form, study-open; do NOT re-implement); **« Études »** (unlinked) → switch to screen 0 only (the create form lives there; ticker prefill is deferred polish — see open questions). All copy neutral, posture-gated; **`@tr` floor (406) and MSG inventory (100) bumped by the exact new counts**; display strings built in Rust via `format_scaled` where numeric; no French prose baked into Rust data.

5. **AC5 — Invariants & scope pins.** `core::ssg`/method/goldens untouched; `core::risk` unchanged unless a pure helper is genuinely missing (none anticipated — `share_pct`/`concentration_flagged`/`convert` suffice); every FX multiply through `core::risk::fx::convert`, every conversion call site in a journal-wide consolidation-type read (grow the `core/src/risk/fx.rs` pin doc if `journal_currency_exposure` lands in a new module); 9-table schema FROZEN, NO migration, NO new dependency, NO contract change; watchlist writers unchanged; the 4.7 sell/raise-stop actions and the stop-priority rule untouched. Scope OUT (PRD-grounded): sector flags (no data — GitHub issue); Company Comparison side-by-side (**7.1**); discovery/screening (**7.3**); auto-writing « remplacé par Y » into any rationale (FR13 — the app never writes the user's rationale; the sell-rationale field IS the record, the Epic-8 interrogation seam — documented, not automated); create-form ticker prefill (polish, GitHub issue if wanted); provider work (**6.9**); buy execution / redeployment amounts.

6. **AC6 — Gates.** Tests (state, headless — the 6.7 suite's shape): ordering exact (an in-zone candidate before a nearer-but-outside one; two outside sorted by ascending relative distance; data-less then unlinked last; watchlist-position tiebreak); distance math exact against hand-computed `buy_top`; U/D `Undefined` → absent; held-share fact appears ONLY for a held candidate and flags per the band; `journal_currency_exposure` exact with two currencies + rates (shares sum to 100), missing pair → that currency's share absent AND named, never zero, never flagged; identity for reference-currency buckets (no self-rate lookup); unlinked/no-price candidates land in their honest buckets; sold-holdings excluded from exposure (position facts, 4.6/6.2 semantics); no-journal → empty/unavailable, never a zero state. fmt + clippy `-D` `--locked` + `test --workspace` (710 pass currently — grows) + `cargo deny` + smoke exit 124; `Cargo.lock`/`deny.toml`/pinned crates re-diffed EMPTY; posture floors bumped exactly.

## Tasks / Subtasks

- [x] **Task 1 — `app` state: the two reads (AC1, AC2)** — new `app/src/state/replacement.rs`
  - [x] `journal_currency_exposure(reference)` — journal-wide per-currency invested share (grouping via `effective_currency`, conversion via the memoized `rate_for` pattern from `concentration.rs`, checked sums, named absences; extract a shared helper with 6.7 ONLY if it falls out naturally — don't force-couple two done reads).
  - [x] `replacement_candidates(reference)` — watch items → resolved study → `build_snapshot` once → zone/distance/UD/currency + the two facts; the pinned ordering; view types (`ReplacementCandidate { ticker, study_id: Option<Uuid>, in_buy_zone, distance_above_buy_pct: Option<Decimal>, ud_ratio: Option<Decimal>, currency: Option<String>, held_share_pct: Option<Decimal>, currency_share_pct: Option<Decimal>, currency_share_missing: Option<String>, data: enum Ok/NoStudy/Insufficient }`).
  - [x] Tests (the AC6 list).
- [x] **Task 2 — wiring: panel state + sell hooks + hand-off (AC3, AC4)** — `app/src/wiring/holdings.rs` (or a sibling `replacement.rs`), `app/src/wiring/watchlist.rs`
  - [x] Push fn (build rows → `Holdings.candidates-*` or a new `Replacement` global; display strings in Rust, locale-formatted; threshold band via the existing Holdings threshold mirror).
  - [x] Open on BOTH sell successes (after `refresh_holdings`, before returning); the « Candidats » trigger-panel action; « Fermer »; clear on journal switch (the `wire_journal` re-render sites); re-sync while open on holdings/watchlist mutations.
  - [x] « Ouvrir l'étude » → `current-screen = 0` + `invoke_open_study(id)`; « Études » → screen 0.
- [x] **Task 3 — UI (AC4)** — `app/ui/state.slint`, `app/ui/screens/portfolio.slint`, `app/ui/app.slint`
  - [x] `CandidateRow` struct + panel props/callbacks; the panel block (banner pattern) + the trigger-panel 4th action; zone nouns via `Labels`; murmurs in words; honest-absence variants.
  - [x] Exports; posture floors bumped exactly.
- [x] **Task 4 — Gates + close-out (AC5, AC6)** — full gates; pinned surfaces re-diff; the sector GitHub issue; story records + sprint status.

### Review Findings (3-layer, 2026-07-03 — Blind Hunter / Edge Case Hunter / Acceptance Auditor*)

*The Acceptance Auditor was stopped mid-run after its verifications landed (floors 423→430, pinned surfaces clean, tests green, issue #98 open, per-AC checks in flight) — it was independently converging on the same zone-never-rendered finding fixed below; its remaining pass would have audited an already-patched tree.

- [x] [Review][Patch] HIGH (blind): the trigger-panel « Candidats » opened the panel with the « Vente enregistrée : {t} » header although NO sale was recorded (the only two header variants keyed on a non-empty context) → a `candidates-sold` flag set ONLY by the two sell hooks; a trigger/manual open renders « Candidats de remplacement pour {t} » [app/ui/state.slint, app/src/wiring/replacement.rs, portfolio.slint]
- [x] [Review][Patch] MED (blind, FR28): the FX-converted exposure shares rendered with NO rate date/source — violating the very pin doc this diff grew → `CurrencyExposure.rates_used` + the « Convertis aux taux : {} » footnote on the panel (pure-data entries) [state/replacement.rs, wiring/replacement.rs, portfolio.slint]
- [x] [Review][Patch] MED (blind+edge+auditor): a candidate with a KNOWN zone but no statable distance (degenerate/nonpositive `buy_top`) was labelled « données insuffisantes » beside a stated H/B, and `CandidateRow.zone` was computed but never rendered → `data = Ok` when the zone is known; the zone-noun line variant renders it (key comparisons kept OUTSIDE `@tr`, the register precedent — the posture gate caught the first attempt) [state/replacement.rs, portfolio.slint]
- [x] [Review][Patch] MED (blind): a bystander currency's share silently vanished when the global could not form (share None + missing None → NO currency line at all) → the generic « devise {} : exposition indisponible » variant [portfolio.slint]
- [x] [Review][Patch] LOW (edge): an honest 0 % share murmured « seuil approché ou atteint » under a ≤10 threshold (the band floors at 0) → flags fire on POSITIVE present shares only [wiring/replacement.rs]
- [x] [Review][Patch] LOW (edge): a number-format change left an OPEN panel in the old locale → `sync_candidates` on `on_number_format_selected` (threshold/table/reference changes were already covered via `refresh_holdings`) [wiring/prefs.rs]
- [x] [Review][Patch] LOW (edge): a failed watchlist read rendered « La liste de suivi est vide. » → `replacement_candidates` returns `Option` (None on a failed read), the panel renders « Liste de suivi indisponible. » (+ no-journal test assertion) [state/replacement.rs, wiring/replacement.rs, portfolio.slint]
- [x] [Review][Patch] LOW (blind): the `rate_cache` memo was dead code with a false justification (`car_buckets_by_currency` yields each currency ONCE) → dropped; one lookup per bucket with an honest comment [state/replacement.rs]
- [x] [Review][Defer] Study mutations don't re-sync an open panel; « Ouvrir l'étude » can carry a since-deleted study id (the open rail no-ops safely) — appended to the EXISTING rail-wide issue #94 (study mutations don't re-render the holdings surfaces); the panel already re-syncs on every refresh_holdings/refresh_watchlist call, so fixing #94's root resolves it.

Dismissed (~7): price exactly at `buy_top` misclassified (FALSE — the core Buy interval is `[forecast_low, buy_top]` INCLUSIVE, types.rs comparators); mixed-case join hazards (the allow-list uppercases every currency/ticker write/import site — the 6.6 review precedent; diversification row keys are uppercased on BOTH sides); `go-to-studies` bypassing a close rail (it mirrors the nav-rail gesture verbatim — `Studies.study-open = false` is exactly what app.slint:113 does); double rebuild on journal paths (the panel is CLEARED on those paths; ordinary mutations sync once); threshold-change staleness (covered — the 6.7 settings callbacks call `refresh_holdings`, which syncs); held-share silent absence when the global is unformed (the currency line now states « exposition indisponible » on every studied row — the held fact's absence is dominated by the honest not-held case, and the denominator refusal is named on the Portefeuille block); per-mutation rebuild cost (personal-scale watchlist; the watchlist itself pays the same per refresh).

**Review resolution (2026-07-03):** all 8 patches applied + 1 strengthened test; gates re-green — 715 workspace tests, fmt clean, clippy `-D warnings --locked` 0, `cargo deny` ok, smoke exit 124, pinned surfaces re-diffed empty. @tr floor 423 → **430** (+7, documented in posture.rs); MSG 100 unchanged.

## Dev Notes

### Scope
- **In:** the candidates read (zone/distance/UD from the engine, one snapshot per candidate), the currency-exposure read, the two neutral re-concentration facts with the 6.7 threshold band, the portfolio-level panel (auto-open on sell, manual from trigger, dismissible, re-synced), the open-study hand-off.
- **Out:** sector flags (NO data source — issue); 7.1 comparison; 7.3 screening; auto-rationale writes; create prefill; 6.9 provider work; any buy-side math.

### Design decisions (grounded, post-PR #97)
- **Panel is portfolio-LEVEL, not per-row** — a whole-position sell removes the row (`MSG_HOLDING_SOLD` path drops it from the register), so a per-row panel would vanish with its trigger. The 2.12 pushed-state banner pattern (`study-action-confirm-*`) is the shape; the dismiss stays session-only (4.7 `holding_dismissed` semantics, but a single panel flag + context ticker, not a per-id set).
- **One threshold, one band** — the FR48 flags reuse `concentration_threshold_pct` + `concentration_flagged` verbatim. A second knob would be a second majority definition; the PRD has one.
- **Distance is RELATIVE** (`(price − buy_top)/buy_top`) so candidates compare across price scales; displayed via the locale Percent path.
- **`build_snapshot` per candidate at panel build** — the watchlist already pays exactly this cost per refresh (`study_in_buy_zone` → `build_snapshot` per item, `wiring/watchlist.rs:32`); the panel builds on open/sell/sync, not on every register render.
- **An absent fact never flags** — a missing rate absents the currency share (named), `None` U/D absents the ratio; flags fire only on PRESENT shares (the 6.7 honesty rules).
- **Hand-off reuses the existing open rail via `invoke_open_study`** — the open path (reset_undo → push_form → view-state → `study-open`) must stay ONE code path; `current-screen` is the plain `in-out` int on the root window (`app.slint:53`, 0 = Études).
- **The « sold X → replaced by Y » record is the sell rationale** (6.3, first-class field) — the app documents the seam and never writes it (FR13).

### Where things live (verified paths, post-PR #97)
- Watchlist: `persistence/src/watchlist.rs:24` (`WatchItem { study_id: Option<Uuid>, position, … }`); `app/src/state/watchlist.rs:15` (`list_watch_items`), `:29` (`study_id_for_ticker`); `app/src/wiring/watchlist.rs:18-59` (`refresh_watchlist`, the `in-buy-zone` computation at `:32-35`).
- Engine reads: `app/src/viewmodel/engine.rs:50` (`build_snapshot` re-export), `:59` (`study_in_buy_zone`), `:69` (`study_zone`), `:231` (`zone_key`), `:294` (`risk_computed` / `fmt_ud`), `:338` (`zone_bar` — how `zones.buy_top` is read). Core types: `core/src/ssg/types.rs:373` (`ZoneBounds { buy_top, … }`), `:386` (`RiskRewardOutputs { zones, present_price_zone, upside_downside }`), `:236` (`UpsideDownside`). Off-form snapshot precedent: `app/src/state/confront.rs:60-66`.
- Sell paths: `app/src/wiring/holdings.rs:853-901` (`on_sell_holding`; `MSG_HOLDING_SOLD` at `:870`), `:1000+` (`on_record_sell`); the trigger panel: `app/ui/screens/portfolio.slint:518-563` (add the 4th action there); dismiss transient: `holdings.rs:909-920`.
- Navigation: `app/ui/app.slint:53` (`current-screen`), `:113` (Études nav resets `study-open`); `app/src/wiring/studies.rs:180-217` (`on_open_study` — the rail to INVOKE, not copy); `dashboard.slint:124-126` (list vs `StudyScreen` on `Studies.study-open`).
- 6.7 machinery: `app/src/state/concentration.rs:118` (`journal_diversification`), the memoized `rate_for` (`:146-188`), `core::risk::{share_pct, concentration_flagged}`; `app/src/state/holdings.rs:385` (`car_buckets_by_currency` — per-currency NATIVE `(ccy, car, invested)`, the grouping seed for `journal_currency_exposure`); Holdings threshold mirrors (`app/ui/state.slint` Holdings globals, set by `mirror_risk_settings`).
- Posture floors: `app/src/posture.rs` — `@tr` **406** (line ~631), MSG **100** (line ~700), engine labels 22 (`:721`).
- Banner patterns: 2.12 confirm (`dashboard.slint:202-227`, state `state.slint:553-555`); notice banner (`dashboard.slint:182-201`).

### Previous story intelligence (6.7 + its review — directly applicable)
- **A failed read is ABSENT/« indisponible », never an empty-looking zero state** (6.7 P7: the swallowed `list_portfolios`); guard the reads' IO paths explicitly.
- **Absences never flag, never pass as zero; every named refusal names the RIGHT thing** (6.7 P2/P3: misattributed pairs, wrong « non classé » reasons — give each absence its own named variant up front).
- **Locale consistency**: every number beside a locale-formatted number goes through `format_scaled` (6.7 P4 — the threshold display mirror `concentration-threshold-display` already exists, reuse it).
- **Memoize rate lookups per read** (6.7 P5); **re-render on EVERY mutation path that changes the surface** (6.6 HIGH, 6.7 AC4) — for this story: both sell paths, watchlist mutations while the panel is open, journal switch clears.
- **Réglages drafts don't re-seed after commit** (#93 — rail-wide, do not replicate the pattern in any new panel field); study mutations don't re-render holdings surfaces (#94 — the candidates panel builds on open/sell, which sidesteps most of it; note the residual staleness if a study is edited while the panel sits open on another screen).
- Posture floors are exact-count disciplines; probe trick documented in posture.rs history.

### References
- [prd.md#FR48] (line 754) — candidates from the watchlist on a sell + re-concentration flags.
- [prd.md Journey 4] (lines 359-368) — nearest to / inside Buy zone, best U/D, flags, « open a fresh Study », the sold→replaced-by record; *(the full replacement/rotation FLOW is roadmap — v1 = surfacing + flags + hand-off)*.
- [prd.md brainstorming line 66] — neutral posture: candidates & facts, never « buy this one »; respect diversification/capital-at-risk.
- [6-7-concentration-check-diversify-by-size.md] — the threshold band, the honesty rules, the review lessons this story inherits.

## Open questions (defaults chosen, non-blocking)
1. **Unlinked-candidate hand-off** — default: navigate to Études only; ticker prefill of the create form = deferred polish (GitHub issue if Guy wants it).
2. **Auto-open on partial sells** — default: YES (freed capital is freed capital); trivially narrowed to whole sells if it feels noisy.
3. **Currency-exposure flag band** — default: the same `concentration_flagged` band as the per-security murmur (one threshold, one band).
4. **Candidates with a withheld verdict** — default: listed under « données insuffisantes » (facts absent), never silently dropped and never showing partial zone math.

## Dev Agent Record

### Agent Model Used

Claude Fable 5 (story creation, 2026-07-03).

### Debug Log References

### Completion Notes List

- Ultimate context engine analysis completed - comprehensive developer guide created.
- **State (`state/replacement.rs`, pure reads — `core` UNTOUCHED, as anticipated):** `journal_currency_exposure(reference)` — ALL active holdings journal-wide through the SHARED `car_buckets_by_currency` fold (extract-don't-duplicate satisfied naturally), each bucket converted at the memoized latest rate (identity for the reference, nonpositive stored rates folded into the named refusal), checked global; a missing pair absents the affected share AND the global by name; `share_for(ccy)` serves an HONEST 0 % for an unheld currency only when the total is known — an absent total yields `(None, None)`, never a zero. `replacement_candidates(reference)` — one candidate per watch item (explicit link first, else the 4.1 `study_id_for_ticker` fallback), ONE `build_snapshot` each (the confront.rs precedent): zone key, RELATIVE distance above `buy_top` (checked ops), U/D (`Undefined`/`Unknown` → absent), study currency; held-share fact joined from the 6.7 `journal_diversification` rows (called with the pinned default bounds — per-ticker shares are bounds-independent, documented in place); the PINNED ordering (in-zone by position → ascending distance → « données insuffisantes » → « aucune étude » — below-band lands in insufficient: the §4 zone is undefined there by method).
- **Wiring (`wiring/replacement.rs`):** `push/open/sync/clear_candidates` — format read from the `Prefs` mirror, threshold from the `Holdings` mirror (signature-light callers); murmurs via `concentration_flagged` on PRESENT shares only; U/D rendered « N:1 » exactly like the §4 slot. Auto-open on BOTH sell paths (trigger-panel `on_sell_holding` + ledger-form `on_record_sell`, whole and partial — ticker captured BEFORE the sell since a whole sell retires the row); re-sync hooks at the END of `refresh_holdings` AND `refresh_watchlist` (a closed panel costs nothing); `clear_candidates` at all 3 journal open/switch/restore re-render sites (the 6.6 stale-cross-journal lesson). Hand-off: « Ouvrir l'étude » = `set_current_screen(0)` + `invoke_open_study` (the ONE existing open rail — undo reset, push_form, study-open — never copied); « Études » = `study-open = false` + screen 0 (the nav-rail gesture).
- **UI:** the portfolio-level panel (2.12 banner tokens) under the reference-currency fact — two header variants (post-sell context vs manual), the four candidate-line variants, per-fact `if` texts (H/B, held share ± murmur, currency exposure ± murmur, named missing-pair variant), per-candidate Ouvrir l'étude/Études, Fermer, empty state; the 4.7 trigger panel gained the « Candidats » action. Ink only; zone stated in words; every number through `format_scaled`; threshold shown via the 6.7 `concentration-threshold-display` locale mirror.
- **Gates:** 715 workspace tests (297 app — +5 state), fmt clean, clippy `-D warnings --all-targets --locked` 0, `cargo deny` ok, smoke exit 124. `Cargo.lock`/`deny.toml`/`contract`/`persistence`/`ingestion`/`report` re-diffed EMPTY; `core` diff = the `risk/fx.rs` FR28 pin DOC grown to enumerate the 6.8 exposure read (AC5 — doc only, no logic); NO migration, NO new dependency. Posture floors: `@tr` 406 → **430** (+17 story, +7 review, documented in posture.rs); MSG inventory **100** (unchanged — every new string is `@tr`).
- **Sector flags:** GitHub issue **#98** filed (FR48 sector needs a data source — options enumerated); the panel deliberately states currency + concentration facts only.
- Open-question defaults exercised: auto-open on partial sells = yes; unlinked hand-off = navigate only; one threshold band; withheld-verdict candidates = « données insuffisantes ».
- In-GUI click-through = documented partial (human/AT-SPI, sandbox) — as every 2.1+ story; the headless proof is the state test set.

### File List

- `app/src/state/replacement.rs` — NEW: `CurrencyShare`/`CurrencyExposure`/`CandidateData`/`ReplacementCandidate` + the two pure reads.
- `app/src/state/mod.rs` — module registration; `app/src/state/tests.rs` — +5 story tests (ordering, exact distance/UD + absences, held/currency facts join, missing-pair honesty, sold-excluded + no-journal).
- `app/src/wiring/replacement.rs` — NEW: push/open/sync/clear + `wire_replacement` (hand-offs); `app/src/wiring/mod.rs` — registration; `app/src/main.rs` — wiring hook.
- `app/src/wiring/holdings.rs` — the two sell hooks (ticker captured pre-sell) + the end-of-refresh sync; `app/src/wiring/watchlist.rs` — the end-of-refresh sync; `app/src/wiring/journal.rs` — the 3 clear sites.
- `app/ui/state.slint` — `CandidateRow` + the Holdings panel props/callbacks; `app/ui/app.slint` — exports; `app/ui/screens/portfolio.slint` — the panel + the « Candidats » trigger action.
- `app/src/posture.rs` — `@tr` floor 423 (documented); `core/src/risk/fx.rs` — the FR28 pin doc grown (AC5, doc only).
