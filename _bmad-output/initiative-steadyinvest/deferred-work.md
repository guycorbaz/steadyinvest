# Deferred Work

Items surfaced during reviews that are real but not actionable in the originating story.

## Deferred from: code review of 1-1-workspace-scaffold-ci-gate-skeleton (2026-06-09)

- **macOS/Windows runners get no explicit Slint system-dependency step** (.github/workflows/ci.yml) — only Linux installs `libfontconfig1-dev`; the macOS/Windows `app` build relies on undocumented runner-image contents. Add explicit provisioning if/when those runners break. Non-blocking today.
- **`round_dp` uses banker's rounding (MidpointNearestEven), not NAIC half-up** (core/src/lib.rs) — the project's named rounding mode must be defined in the Story 1.2 method spec and applied consistently in `core`; revisit the probe/engine rounding then.
- **No overflow / `Result` handling in core decimal math** (core/src/lib.rs) — the scaffold probe can't overflow, but the real SSG compound-growth math (Story 1.8) over large share counts/years must use checked paths so the pure `core` never panics.
- **`concurrency.cancel-in-progress` keyed on `github.ref` can cancel in-flight `main` CI** (.github/workflows/ci.yml) — a green check on `main` could reflect a canceled (untested) commit; consider not cancelling on the default branch.
- **Cross-OS determinism assertion silently degrades to Linux-only** (.github/workflows/ci.yml) — if a non-Linux build breaks earlier in the `quality` job, the determinism step never runs on that OS with no signal that the cross-OS check was skipped. *(Partly mooted 2026-06-09 — CI is Linux-only for now.)*

## Deferred from: code review of 1-2-ssg-method-specification (2026-06-09)

- **Engine handling of degenerate inputs** (core, Story 1.8) — the method spec now *defines* the rules (U/D denominator ≤ 0, CAGR start ≤ 0 / sign-cross, TTM EPS ≤ 0, forecast-low option (d) needs dividend > 0, PTP gross-up needs tax_rate < 1); the actual computation/guards (Result/unknown propagation, no panics) land with the engine in Story 1.8.
- **`split_series_break` precision** (docs/method + Story 1.8) — the "inconsistent with sales" divergence threshold is unquantified and the down-split factor 0.67 is an inexact reciprocal of 1.5 (true 2/3 = 0.6667, not exactly representable in Decimal). Quantify/refine when the plausibility engine is implemented.
- **`EXPECTED` fingerprint regeneration can be rubber-stamped** (core/src/method/mod.rs) — inherent to snapshot gates; the gate forces attention on any method change but does not, by itself, force the coupled METHOD_VERSION bump. Acceptable for v1; revisit if a stronger version-coupling is wanted.

## Deferred from: code review of 1-3-contract-v1 (2026-06-09)

- **Unknown enum-value tolerance across schema versions** (contract) — by design, adding an enum variant (`Source`/`Review`/`Coverage`/`ForecastLowOption`) is a `schema_version` bump; an older build failing to deserialize a newer file's unknown enum value is the intended fail-loud behavior (domain correctness > silent fallback). No `#[non_exhaustive]`/`#[serde(other)]`. Revisit only if cross-version graceful enum degradation becomes a requirement.
- **Runtime validation of free-string contract fields** (contract or producers) — `Timestamp` (RFC3339 UTC), `native_currency` (ISO-4217), `hash_of_dependencies` (hex) are stored as unvalidated `String`s in v1. Add validating constructors / `TryFrom` when the producing layers land (app clock; ingestion in Epic 3).
- **Required-field forward-evolution** (contract) — current required (non-`serde(default)`) fields are intended mandatory; if any becomes optional later, add `#[serde(default)]` + a migration at that point.

## Deferred from: code review of 1-4-spike-a (2026-06-10)

_Throwaway spike (GO). These apply to the **Epic 2 production grid** (Stories 2.3/2.4), not the spike itself._

- **Typed-edit path is not `Decimal`-validated** (app grid, Epic 2) — in the spike, typing `1.2.3` / `--` / `,` produces a `filled=true` cell that is not a valid number; only the *paste* path is validated. The production entry grid must validate on commit so the "missing ≠ 0 / never a bad number" guarantee holds for manual typing too. [spike ref: app/examples/spike_a_grid.rs:434]
- **Locale / thousands-separator parsing** (app grid, Story 2.4) — `1 234.50`, `1,234.50`, `$1234`, and the CH/EU decimal comma `1,5` are all rejected by the canonical `from_str_exact`. A realistically-formatted spreadsheet column would leave many cells empty. Production needs locale-aware parsing; the spike's GO test used raw unformatted numbers. [spike ref: app/examples/spike_a_grid.rs:391]
- **Spreadsheet-grade navigation** (app grid, Epic 2) — Tab/Enter clamp at edges with no row-wrap, no Shift+Tab, and no explicit "commit" (live editing makes it vacuous in the spike). Define wrap/commit/backward-tab semantics for the real grid.
- **i18n entry: multi-codepoint / IME / non-ASCII digits** (app grid, Epic 2) — `type_char` ignores anything that isn't a single ASCII digit/`.`/`,`/`-`; IME-composed or localized-digit input is dropped. Handle in production entry. [spike ref: app/examples/spike_a_grid.rs:436]
- **Silent overflow at grid bottom** (app grid, Epic 2) — paste clips when it runs past the fixed grid height with only a (currently inconsistent) status count; the production virtualized model must grow or surface overflow. Also note: the spike's full-model `refresh` does **not** exercise virtualization, so the production `TableModel` + virtualized `ListView` nav/paste behavior remains unproven by this spike.

## Deferred from: code review of story-2.8 (2026-06-14)

> Filed as GitHub issues **#25–#31** (the canonical tracking source): #25 axis 1→200 vs sub-$1/>$200 EPS · #26 orphan grip (all-None EPS) · #27 single-point series renders nothing · #28 slider a11y keyboard step · #29 grip/endpoint offset + dead `judgment_x` · #30 mouse-y fixed-height coupling · #31 derived→direct forecast conversion.

- **Drag converts a growth-%-derived forecast into a direct `est_high_eps`** — when the forecast EPS is derived from `projected_eps_growth_pct`, the line is drawn but a drag writes the direct `est_high_eps` field, silently shadowing the growth-% link. Spec Q2 chose `est_high_eps` as the handle, so this is by design; revisit if a smarter mapping is wanted. [app/src/viewmodel/chart.rs, app/src/main.rs]
- **1→200 axis can't represent sub-$1 or >$200 EPS** — a stock with est-high-EPS < 1.00 or > 200 can't be set by drag (the line pins to an edge) and a drag/commit can snap a typed sub-dollar forecast to 1.00. Strengthens the per-series axis-scaling refinement (deferred item #1). [app/src/viewmodel/chart.rs value_for_y]
- **Drag strip a11y** — `accessible-role: slider` with no keyboard step handler; the keyboard path is the exact-value JudgmentField (NFR-U2 satisfied), but AT announces an adjustable slider that arrows can't move. Add arrow-key stepping or adjust the role. [app/ui/components/growth_chart.slint]
- **Orphan grip on an all-`None`-EPS series** — if every year's EPS is `None` but a forecast est-high-EPS is set, the grip + label render with no anchored trend line (line gated on non-empty commands, handle gated on judgment-y). Rare degenerate. [chart.rs / growth_chart.slint]
- **Single-point series renders nothing** — a 1-year study (or a series with one non-`None` point) emits a lone `M` command → blank plot, no isolated-point marker. [app/src/viewmodel/chart.rs path_commands]
- **Grip vs line-endpoint offset + dead `judgment_x`** — the grip sits centered in the right strip while the trend-line endpoint renders at the plot's right edge; `judgment_x` (always `CHART_W`) is exported but unused. Cosmetic; GUI polish deferred post-MVP. [growth_chart.slint / chart.rs]
- **mouse-y→viewbox-y coupling to fixed height** — the 1:1 drag mapping holds only because the plot is rendered at exactly `CHART_H` px; add a guard/test before making the chart responsive/zoomable. [chart.rs / growth_chart.slint]

## Deferred from: code review of story-2.9 (2026-06-14)

- **Scenario-compare alternate input is a placeholder, not a pre-filled value** — the seeded est-high-EPS binds to `placeholder:` (ghost hint) rather than `text:`, so the field looks empty on open. Minor UX; bind the seed as the editable value. [app/ui/components/scenario_compare.slint]
- **Alternate placement varies only est-high-EPS (Phase-1)** — current price / est-low-EPS / forecast-low option can't be varied in the alternate (Q4 exact-value default). Broaden if richer what-if is wanted (Phase-2 multi-scenario territory). [app/src/main.rs, app/src/viewmodel/engine.rs]
- **Keyboard undo path (AC3) lacks automated coverage + FocusScope focus-order unverified** — the form-wrapping study-screen `FocusScope` relies on key bubbling; manual AT-SPI pass needed on Ctrl+Z with (a) no focus, (b) a validated cell focused, (c) the compare TextField focused. [app/ui/screens/study_screen.slint]
- **Blank/negative/non-numeric alternate input is silently calm** — collapses to an em-dash / withheld alternate column with no rejection signal, indistinguishable from a legitimately missing input. Calm-by-design; consider a neutral "valeur non reconnue" hint. [app/src/main.rs on_set_alternate]

## Deferred from: code review of story-4.6 (2026-06-29)

- **Decimal overflow → panic on unbounded manual qty/price** — `core::risk::{capital_at_risk,total_invested}` multiply/`.sum()` panic if a product or running sum exceeds `Decimal::MAX` (~7.9e28). `validate_holding_amounts` checks only sign (qty>0, price>=0), never magnitude, so an absurd persisted holding crashes the Portefeuille screen on every render/refresh. Pre-existing write-side validation gap; trigger is unrealistic for a real portfolio but it is crash-class (not a neutral notice). Fix belongs on the write validator (cap magnitude) or via checked Decimal arithmetic. [app/src/state.rs:1837 validate_holding_amounts; core/src/risk/mod.rs]
- **`0,0 % du capital investi` shown when no stop is set** — spec-compliant (AC3: no-at-risk holdings -> figure 0; % omitted only when invested=0), but a portfolio with stops absent on every holding shows "0 % du capital investi", which can read as "no downside exposure" rather than "no stop-loss protection". Product/UX decision for Guy — surface un-stopped exposure separately, or suppress the % when CaR=0? [app/src/main.rs:336-344]

## Deferred from: code review of story-5.3 (2026-06-29)

- **Whole-journal import of an older file has no version arbitration** — `import_journal` is an identity-preserving merge (upsert by id) with no version check. Re-importing an OLDER envelope after local changes resurrects a sold holding (`sold_at` → NULL while a SELL transaction still references it — a contradictory ledger) and un-archives a study, silently losing local lifecycle state. Deferred → **GitHub #65**: this is Story 5.4 (restore-from-backup, FR61) territory — integrity + version-compatibility checks BEFORE overwrite, surfacing a stale backup ("you saw v57, this is v41"). The envelope already carries `(journal_id, logical_version)` and `import_journal` returns `source_logical_version`, so 5.4 has the inputs. [persistence/src/export.rs import_journal — holdings `sold_at = excluded.sold_at`, studies `status = excluded.status`]

## Deferred from: code review of story-5.4 (2026-06-30)

- **Un-checkpointed external backup can silently drop -wal data** — `inspect_backup` (immutable=1) + `restore_journal_file` (main-file-only) ignore a backup's sibling `-wal`. A hand-rolled raw copy of a live journal without its `-wal` loses WAL-resident commits silently. App-made backups checkpoint first (safe). Deferred → **GitHub #67**. [persistence/src/restore.rs]
- **Backups land in the default data dir, not beside a user-selected journal** — `create_backup` writes to `ProjectDirs.data_dir()/backups`, ignoring `self.path`. Moot today (the journal IS at the default path); becomes relevant once **Story 5.5** adds user-selectable journal location — backups should then follow the journal. [app/src/state.rs create_backup]

## Deferred from: G1 catch-up review of Epic 7 (2026-09-25, #237)

- **PDF exports write in place** — every export (`studies.rs`, `comparison.rs`, `review.rs`, `quick_screen.rs`) calls `std::fs::write` on the picked path: no temp + rename (a failed write truncates an existing file) and no self-alias guard (picking the open dossier's file would overwrite the live journal). Pre-existing since 5.6. [app/src/wiring/*.rs]
- **Hard-coded French in Rust outside the message inventory** — e.g. « le service de récupération est indisponible », the rfd dialog titles. Pre-existing debt, reproduced in 7.x. [app/src/wiring/quick_screen.rs:301,425, fetch.rs:624,728]
- **Magic screen indices** — `set_current_screen(n)` / `== n` across the wiring; Settings moved 3 → 4 in 7.2. A named constant table would stop the next reorder from misrouting. [app/src/wiring/*.rs, app/ui/app.slint]
- **Focus through a 30 ms timer** — the Slint 1.17 workaround for `focus()` in `init` of a conditional element. Revisit on a Slint upgrade. [app/ui/components/action_button.slint]
- **Same-day ledger order by entry time** — dates are day-granular; a back-dated buy entered after a same-day sale replays after it and is refused as an oversell. [persistence/src/transactions.rs:464,516]
- **Label overlap on 30+ year studies** — year labels and the six guide labels in the study PDF chart. [report/src/pdf.rs:1281-1287,1370-1377]
- **Cosmetic state rendering** — some states still plain text (candidates panel, watchlist « Aucune étude liée », consolidation rows); Études success notices and neutral quick-screen facts in a StatusBand. [portfolio.slint:201, watchlist.slint:123, dashboard.slint:264, quick_screen.slint]
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/story-a-member-creates-a-study-and-reads-it-plan.md`
  summary: An empty study keeps its typed quote currency and no statement currency after a later fetch; when the fetch gives another currency, the price and trailing EPS are dropped from the figures without a word.
  evidence: `studies` rows are history (quote_currency fixed at creation); `engine_study` passes `stored.quote_currency` to `Study::new` and `report::form` drops observations in another currency. Which currency wins (typed or fetched) is an owner decision; story 3.3 (entry) is the natural place.
  decision (lead session, on the owner's mandate, 2026-12-18): when a later fetch brings a currency other than the one typed on an empty study, the provider's currency wins and the page says so. To build in story 3.3, not in 3.2.

- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/story-a-member-enters-figures-and-judgments-plan.md`
  summary: Figures typed on an empty study before a fetch in another currency keep their typed currency and still feed the engine unconverted once the provider's currency applies.
  evidence: `engine_study` builds cells from `Fact.value` only (story 3.2 design: statements pass unconverted); AD-3 asks `services` to convert before any comparison. A typed EUR high/low price beside a CHF price can shift the zones. Needs an owner rule (convert, mark, or ask the member to retype) — a fit for the FX work or story 3.7 blockers.
  done (story 3.7, 2026-12-18, on the owner's mandate): a typed yearly figure whose currency is not the study's blocks the validation (`currency`), and the panel asks the member to type it again; the bar still uses it unconverted until then.
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/story-a-member-enters-figures-and-judgments-plan.md`
  summary: A typed price, like "Refresh price", is dated by the UTC day, so a price typed between midnight and 01:00 (02:00 in summer) Swiss time carries the day before.
  evidence: `services::entry` and `refresh_price` use `TimeZone::UTC.to_datetime(now).date()`; the conventions show dates in the installation's time zone. Settle with the installation time zone setting (none exists yet).
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/story-a-member-enters-figures-and-judgments-plan.md`
  summary: Until story 3.4 a lock never ends unless its holder finishes (no idle release, no administrator end), so a forgotten lock blocks the study for everyone else; story 3.4 must ship before any release tag.
  evidence: `study_edit_session_ends.reason` accepts only `finished` and `replaced`; nothing else ends a session (independent review of PR #315).
  done (story 3.4, 2026-12-18): a lock ends `idle` 15 minutes after its last input, recorded by the server from its own clock whenever the lock is looked at or written, and an administrator can end another member's lock (`end_lock_of`); migration 0007 widens the reasons.
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/story-two-members-share-a-study-one-editor-at-a-time-plan.md`
  summary: The holder band tells studies and read-only members alike "You can read it." (`study-held`); once notes exist (story 3.8), the studies level gets the screens' "You can read it and add a note."
  evidence: E03-REQ-52 asks for the text of each level; promising a note before notes exist would be false (INV-8). The ticket note could not be added: story 3.8 already has a plan file.
  done (story 3.8, 2026-12-18): `study-held-note` "…You can read it and add a note." for the studies level, `study-held` "…You can read it." for read-only; the administrator's band adds "add a note".
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/story-the-proposed-projection-and-the-verdict-bar-plan.md`
  summary: Two notions of a stale price exist: the web verdict counts 7 calendar days by the UTC date (`services::studies::PRICE_STALE_DAYS`), while `report::price_age` counts trading days in the owner's time zone; epic-automatic-data must unify them.
  evidence: Story 3.5 follows the epic Notes (7 calendar days) and marks the read copy `aged`; `report::price_age::apply_price_age` (desktop rule, default 1 trading day) is not called by `services`. Independent review of PR #317.
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/story-members-add-notes-and-concerns-and-read-the-history-plan.md`
  summary: A note or a withdrawn concern reaches another open page only when it reads the study again (its own entry, "Show them", a reload); the lock poll does not announce it.
  evidence: A note adds no revision (INV-3), so the version that the 5-second poll compares does not move. A count of notes in the lock state would let the page read the notes again; left to the UX review at the end of epic 3.
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/story-a-member-exports-the-study-as-a-pdf-in-their-language-plan.md`
  summary: The study PDF dates recorded events (creation, validation, concerns, judgments) and its print day (page footer) by their UTC day, so an event between midnight and 01:00 (02:00 in summer) Swiss time carries the day before.
  evidence: `services::pdf::utc_day` uses `TimeZone::UTC`, as every day the server states today (typed price, "Refresh price"); the screen shows moments in the browser's zone. Settle with the installation time zone setting (none exists yet), together with the typed-price entry above.
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/story-a-member-exports-the-study-as-a-pdf-in-their-language-plan.md`
  summary: The study PDF uses the standard Helvetica (WinAnsi): a note or a name holding a character outside Latin-1 (Greek, Cyrillic, CJK, most emoji) prints as « ? ».
  evidence: `report::pdf::winansi_byte` maps the rest to « ? »; only « ∞ » and « ✓ » come from Symbol and ZapfDingbats. Embedding a Unicode font (with its licence and the image size) is the fix if members write in other scripts.
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/ux-pass-epic3-plan.md`
  summary: OWNER — a negative upside/downside ratio ("-0.1" when the price is above the forecast high) reads oddly; show "— (price above forecast high)" or the NAIC "x to 1" wording.
  evidence: Ergonomics review of the built epic-3 screens, 2026-12-18, section "For the owner" (screenshots 10, 11b, 13b). A NAIC display choice, not applied by the UX pass.
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/ux-pass-epic3-plan.md`
  summary: OWNER — the PDF chart graduates only the EPS axis, sales and price have their own unlabelled log scales; the NAIC form uses one shared semi-log grid.
  evidence: Ergonomics review of the built epic-3 screens, 2026-12-18, section "For the owner" (screenshots 13, 13b). A method/form choice, not applied by the UX pass.
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/ux-pass-epic3-plan.md`
  summary: OWNER — French number format: the default `1'234.56` (owner decision) may call for a default per language (`1 234,56` for French).
  evidence: Ergonomics review of the built epic-3 screens, 2026-12-18, section "For the owner" (French screenshots). An owner decision, not applied by the UX pass.
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/ux-pass-epic3-plan.md`
  summary: Text reconciliation — E03-REQ-116 (a phone shows only the verdict bar, judgments, notes and "Add a note") and E03-REQ-53 ("Edit" disabled "with the reason beside it") no longer match the built screens after the ergonomics pass of 2026-12-18 ("Download as PDF" on a phone; the holder band below is the reason of the disabled "Edit", by `aria-describedby`).
  evidence: Review of the UX pass; the requirement texts are validated by the owner, so the pass did not rewrite them. The screens document and the manuals state the built behaviour.
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/tickets/ux-pass-epic3-plan.md`
  summary: OWNER — the changed state names the author of the latest revision ("latest revision by B"), which may be a check or a price, not the change of a judgment or a fact that made the study changed; naming the author of the latest counting change would need the server to find that revision.
  evidence: Review of the UX pass: `ValidationView::of_judgment` (crates/services/src/validation.rs) does not count tags, price or trailing EPS, while every one is a revision. The wording was made exact ("latest revision by") rather than "last changed by".
- source_plan: `_bmad-output/initiative-steadyinvest-web/tickets/epic-automatic-data/tickets/story-a-new-split-suspends-its-security-until-a-member-decides-plan.md`
  summary: A member's fetch stores the latest close rebased when an accepted split is dated after the last bar of the series, while a run and "Refresh price" store the same session as traded (AD-11).
  evidence: `latest_eod_close_rebased` in `crates/ingestion/src/adapters/eodhd.rs`, kept from the desktop version (its review G1, M2). It needs a split dated after the last bar, so it concerns above all a confirmed split: to settle with story 8 (confirmation and rescaling).
