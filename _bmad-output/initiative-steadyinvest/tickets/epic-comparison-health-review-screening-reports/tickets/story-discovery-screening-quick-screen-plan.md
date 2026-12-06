---
title: "Examen rapide (Quick Screen / Stock Check List) + criblage de la liste de suivi"
type: feature
ticket: '3'
status: done
---

# Story 7.3 — Examen rapide (Quick Screen / Stock Check List) + criblage de la liste de suivi

Status: done (PR 1 — the examination, #231; PR 2 — the criblage, #232; final test on main 2026-09-24)

Spec: `_bmad-output/initiative-steadyinvest/story-7-3-quick-screen-spec/story-7-3-quick-screen-spec.md` (PR #229, merged by Guy
2026-09-24 without comment → the four defaults stand: the objective typed per session, the form's
five-year exponent, the criblage as PR 2, 7.5 to close as covered).

## Story

As Guy,
I want the beginner's check list on a ticker — six years of sales and EPS reduced to two compound
rates, five years of prices reduced to an average P/E, four conclusions against my own objective —
before a full study, and the same on my studies,
so that a first look costs one screen and the study starts from the data the look already fetched.

## Acceptance Criteria (from the spec §7)

1. **AC1 — The ladders.** Six usable years → the ten lines and the compound rate over the form's
   five years (`endpoints_cagr_pct` of the two-year averages); fewer → the real span, stated;
   fewer than three → « indisponible ».
2. **AC2 — The conclusions.** With an objective typed, lines 1 and 2 read « atteint » /
   « n'atteint pas » against it; without, « objectif non renseigné »; line 3 stays the reader's
   choice; line 4 words the P/E fact.
3. **AC3 — From a study.** « Examen rapide » on the open study uses its saved years without a
   fetch, hides « Créer l'étude », and « Retour » lands on the study.
4. **AC4 — From a fetch.** « Examiner un titre » on Études fetches through the configured chain,
   keeps the financials in the session, and « Créer l'étude » writes the study from them (one
   fetch); the in-progress fiscal year (no sales) is dropped as the study apply path does (#109).
5. **AC5 — Export.** A two-page portrait PDF in the study PDF's style, deterministic, neutral.
6. **AC6 — Posture.** New strings French inside `@tr()` / the report inventory; messages
   inventory 134 → 139; `@tr` floor re-based (768 → 850).

## Tasks / Subtasks

- [x] **Task 1 — core** `core/src/checklist.rs`: `quick_screen(years, present_price,
  present_eps) -> QuickScreenOutputs` (two `Ladder`s, `PriceRecord` with the five rows, totals,
  averages, the three facts, `PePosition`, `RateComparison`). Tests: the conversion table (27 % →
  5,0 %, 271 % → 30,0 %), a seven-year ladder, a short series' real span, the price record.
- [x] **Task 2 — report** `report/src/quick_screen.rs`: `QuickScreen` (formatted + keys) and
  `render_quick_screen` (A4 portrait). Tests: determinism / media box, empty + unavailable,
  templates, neutrality. `report/examples/render_quick_screen_demo.rs` for eyeballing.
- [x] **Task 3 — app**: `viewmodel/quick_screen.rs` (`quick_screen_view`, `meets_key`),
  the `QuickScreen` global + `QuickPriceRow`, `Studies.screen-open`,
  `screens/quick_screen.slint` (four cards, the reader's fields as `TextField` / `ChoiceChip`),
  the « Examiner un titre » card on Études, « Examen rapide » on the study screen,
  `wiring/quick_screen.rs` (examine / examine-study / close / objective-edited / create-study /
  export), `WorkerJob::QuickScreen` + `WorkerOutcome::QuickScreen` in the fetch worker, the
  `Session.quick_screen` slot.
- [x] **Task 4 — gates + headless verification** (below).
- [x] **Task 5 — PR 2, the criblage**: « Examiner la liste » on Liste de suivi (the batched run,
  the « Criblage » card, per-row « Ouvrir l'examen », the quota stop). `WorkerJob::Screening`
  (batch + row + the run's `stop` latch) / `WorkerOutcome::Screening` + `ScreeningSkipped`;
  `viewmodel/screening.rs` (row states, `years_used`, the formatted row — tested);
  `wiring/screening.rs` (plan, launch, outcome, open, close); the `QuickScreen.from-watchlist`
  origin; `@tr` floor 850 → 892; messages inventory unchanged (139 — every new word is `@tr`).
- [x] **Task 6 — the final check** (2026-09-24, on main, Guy's go to use his key): an examination
  from a study, the criblage with one real EODHD fetch (ROG.SW), « Examiner un titre » →
  « Créer l'étude » (2016–2025 CHF, no in-progress row), the PDFs.

## Dev Notes

- The form's conversion table is the fifth root even though the two-year averages sit four years
  apart; the screen states the base (« deux moyennes de deux ans, à 5 ans d'écart »).
- The present EPS is the TTM figure when the fetch or the study carries one, else the latest
  annual EPS; a non-positive EPS yields no P/E (never a negative multiple).
- Sales are the study's unit (full units when fetched — « 89 490 000 000 »), the same figure the
  size classification reads.
- The reader's fields (reasons, factors, P/E notes, objective, EPS outlook) live in the Slint
  global for the session; the PDF echoes them as typed.

### Verification (2026-09-24, headless on a copy of Guy's dossier)
- From the NESN.SW study: « Examen rapide » → the two ladders (2025/2024 vs 2020/2019, sales
  rate 0,4 %, EPS −4,4 % [corrected 2026-09-24: « −10,2 % » is the report crate's demo study (EPS 2025 3,56 · 2024 4,13), not Guy's dossier, whose EPS (2025 3,51 · 2024 6,95 vs 2020 4,29 · 2019 8,84) give −4,45 %, as the screen and the criblage show], « le BPA a augmenté moins vite »), the five-row price record
  (totals 120,1 / 93,5, averages 24,0 / 18,7, average of averages 21,4), the three facts
  (−40,2 % vs the 2021 high, sold as high in 5 of 5 years, P/E 26,7 above 21,4); objective « 1 »
  → both rates « n'atteint pas »; the « oui » chip; « Retour à l'étude » lands on the study.
- From a fetch: « Examiner un titre » ROG.SW / CHF → « Examen en cours… » → the examination
  « fournisseur : EODHD » (one real EODHD call ran through Guy's stored key — noted in the PR);
  « Créer l'étude » wrote ROG.SW with the fetched years (« L'étude a été créée avec les données
  récupérées ») and opened it. Finding fixed on the spot: the in-progress 2026 row (no sales,
  EPS 0) fed the EPS ladder and the price record — now dropped like the study apply path.
- The demo PDF: two portrait pages, the four sections, the reader's fields, the footer.
- Gates: fmt clean, clippy `-D warnings` clean, `cargo test --workspace` green.

### PR 2 — the criblage (2026-09-24)

Decisions taken in code (for Guy's review):
- **The quota stop is latched by the worker**, not the UI: the row whose fetch returns the usage
  limit and every row still queued behind it read « non examiné (limite d'usage) »; the card
  carries a band saying the limit interrupted the run. Any other failure → « indisponible » on
  that row only. The latch is per run (its own flag), independent of the holdings / FX cancel.
- **A studied ticker** = the linked study, else the newest same-ticker study (the watch link's own
  auto-match) — examined at once from its saved years, no fetch. « Étude : oui / non » reads that.
- **A fetched row has no currency** (a watch item carries none): its examination names none and
  offers no « Créer l'étude » (Études' « Examiner un titre » asks for the currency). The PDF head
  then names the ticker alone.
- **Re-launching** supersedes the run in flight (its queued rows drain unfetched, its late results
  are ignored by batch number); « Fermer le criblage » does the same. Nothing is persisted.
- **No provider** (« aucun ») → the unstudied rows read « indisponible » and the provider refusal
  is shown once; the studied rows stand.

Verification (headless, a copy of Guy's dossier with NESN.SW / ROG.SW / SCHN.SW watched, the
isolated config's provider set to « aucun » — no real fetch, see the key warning):
- « Examiner la liste » → the refusal « Aucun fournisseur de données n'est sélectionné… », then the
  card: NESN.SW 6 / 6 · 0,4 % · −4,4 % · moins vite · au-dessus · −40,2 % · oui; ROG.SW
  « indisponible » (no study, no provider), its « Ouvrir l'examen » disabled; SCHN.SW 6 / 6 ·
  0,2 % · 4,6 % · plus vite · voisin · −13,0 % · oui. Watchlist order kept, no sort control.
- « Ouvrir l'examen » on NESN.SW → the full examination « depuis l'étude », « ‹ Retour à la liste
  de suivi », no « Créer l'étude »; Retour → Liste de suivi with the card still shown; « Fermer le
  criblage » hides it; the Études nav lands on the list.
- Walk finding fixed: the column heads wrapped and did not line up with the cells → shared fixed
  column widths.
- Not driven: a real fetched row and a real quota stop (they need Guy's key) — covered by the row
  state tests (`failed_state`, the four row views); the worker's latch itself is inline in the
  worker loop.
- Gates: fmt clean, clippy `-D warnings` clean, `cargo test --workspace` green.

### Review Findings — G1 catch-up review (2026-09-25, #237)

3-layer adversarial review of PRs #231 and #232, checked against main 73a7b19. Decisions are
Guy's (2026-09-25).

- [x] [Review][Decision] The ladder's old pair is `recent−5 / recent−6` (seven years) while the spec reads six (Q2: midpoints 1,5 and 5,5); the fallback may take a non-consecutive or overlapping pair (n = 3) and leaves « il y a  ans » for spans > 5 — **six-year window (old pair n−4 / n−5), the form's exponent 5 kept (Q2); fallback = a consecutive pair disjoint from the recent one with the real span shown, else « indisponible »; labels (5) / (6) keep the form's wording** [core/src/checklist.rs:122-143, app/ui/screens/quick_screen.slint:59-66]
- [x] [Review][Decision] Free fields differ from spec §2 / §3 (one field + three chips; one P/E notes field) — **ratified (seen on screen)**
- [x] [Review][Patch] « Fermer le criblage » empties the slot, so the next run is batch 1 again: late outcomes of the old run land on the new run's rows; `on_fetched` has no Pending guard [app/src/wiring/screening.rs:101-119,185-191,267]
- [x] [Review][Patch] The examination's currency is read from the picker when the result arrives — « Créer l'étude » can write the study in the wrong currency [app/src/wiring/quick_screen.rs:211]
- [x] [Review][Patch] A quick-screen result is not tied to its request: Enter bypasses the `!fetching` / currency guard (double fetch, empty currency); a late result replaces a study or criblage examination [app/src/wiring/quick_screen.rs:185-220, app/ui/screens/dashboard.slint:406-416]
- [x] [Review][Patch] « Créer l'étude »: an `apply_provider_refresh` error shows the refusal AND the success notice, and opens an empty study [app/src/wiring/quick_screen.rs:399-407]
- [x] [Review][Patch] The reader's fields (reasons, answers, objective) carry over to the next examination and its PDF — answers reset on a new examination; the objective stays for the session (spec Q1) [app/src/wiring/quick_screen.rs:49-51,112,240-246]
- [x] [Review][Patch] Examination and criblage sessions survive a dossier switch / restore [app/src/wiring/journal.rs:130-145,446-449]
- [x] [Review][Patch] Quota stop only when the chain's FINAL error is a quota one [app/src/fetch.rs:402]
- [x] [Review][Patch] `plan()` swallows read failures (empty list « 0 valeur(s) »; a studied ticker fetched again, spending quota) [app/src/wiring/screening.rs:127-133]
- [x] [Review][Patch] The #109 price-only-year filter applies to the fetch path only; an empty-after-filter series passes the « no data » refusal — the empty-after-filter case fixed (PR A); the study path keeps its saved years (the apply path already drops the price-only row, so a saved study does not carry it) [app/src/wiring/quick_screen.rs:139-168,207, app/src/wiring/screening.rs:110]
- [x] [Review][Patch] Checklist arithmetic: `sum` overflow replaces the total by the last value; P/E totals / averages partial and over different subsets; `increase_pct` sign inverted on a negative base; « cinq ans » claimed over fewer rows, « 0 » when none [core/src/checklist.rs:152-157,190-243]
- [x] [Review][Patch] Conclusions: « atteint » decided on the raw rate while the rounded one is shown; « objectif non renseigné » when the RATE is absent; conclusion 4 says « PER actuel indisponible » when the 5-year average is missing, and the PDF drops it [app/src/viewmodel/quick_screen.rs:133-137, app/ui/screens/quick_screen.slint:296-313, report/src/quick_screen.rs:444-457]
- [x] [Review][Patch] Without a price the three §3 facts vanish instead of reading « — » (spec §6); the PDF's higher / lower word is parsed back from the formatted string [app/ui/screens/quick_screen.slint:263-271, report/src/quick_screen.rs:~400-425]
- [x] [Review][Patch] « Fermer le criblage » clears an unrelated watchlist notice (F4) [app/src/wiring/screening.rs:274]
- [x] [Review][Patch] Tests: n = 3 ladder, the two-page PDF, 27 % → 5,0 % through `quick_screen` (spec §6) [core/src/checklist.rs, report/src/quick_screen.rs]
- [x] [Review][Defer] Neutral §2 / §3 facts in a StatusBand with the « ◦ » glyph [app/ui/screens/quick_screen.slint] — deferred, cosmetic

### Story 7.5 — decision and PDF findings (G1, 2026-09-25)

- [x] [Review][Decision] Story 7.5 (FR53) was closed without its own story file, as covered by the 7.1 / 7.2 / 7.3 PDFs (spec Q4) and the layout fixes #233 / #234 — **ratified by Guy as a recorded decision**.
- [x] [Review][Decision] Study PDF vs the NAIC form (#207, PR #216): no shared semi-log grid (guides on the EPS scale only), §5 conversion table reduced to a footnote, always-« — » boxes; the opaque quarterly box hides plotted data — **the quarterly box moves out of the plot; the fidelity gaps are listed on #207 for Guy's side-by-side check (G9)**
- [x] [Review][Patch] `header_box` cuts values at 48 characters, not by width → text over the next cell; the review's dossier name is uncapped [report/src/pdf.rs:124,958-978, report/src/review.rs:384]
- [x] [Review][Patch] Numeric grid cells are wrapped / cut to « 1… » (§2 over ten years, annexe sales of JPY / KRW issuers) [report/src/pdf.rs:1056-1066,1603-1619]
- [x] [Review][Patch] §3 « Total » is a partial sum over the known years; `add_known` restarts after an overflow; « Moy. 5 ans » over fewer years; « saisie manuelle » also for derived cells [report/src/pdf.rs:211,553-558,587]
- [x] [Review][Patch] §4 / §5 `keep_together` reserves ignore wrapped lines [report/src/pdf.rs:525,632]
- [x] [Review][Patch] Chart: guides and projection start at the last positive EPS but end at the fixed horizon (drawn flatter than labelled; `CHART_SCALE_NOTE` then false); x axis by index (gap years collapse); the 30 % headroom value not filtered positive; a high-without-low year vanishes; the chart fills the page only on page 1 [report/src/pdf.rs:1202-1377]
- [x] [Review][Patch] WinAnsi 0x80–0x9F (œ “ ” • ‰ ™) print « ? »; glyph widths default to 556 (Æ œ ß © ®) [report/src/pdf.rs:1576-1594,1766-1782]
- [x] [Review][Patch] `fit` / `wrap_to_width` return wider text when the width is below « … »; wrapping on consecutive spaces [report/src/pdf.rs:1603-1619]
- [x] [Review][Patch] Tests for #216: §3 totals / averages, §4 candidates, the header box, the two-page split, the guides [report/src/pdf.rs]
- [x] [Review][Defer] PDF exports write in place (no temp + rename, no self-alias guard against the dossier file) — all exports, including the 5.6 study export [app/src/wiring/{studies,comparison,review,quick_screen}.rs] — deferred, pre-existing
- [x] [Review][Defer] Year and guide labels overlap on 30+ year studies [report/src/pdf.rs:1281-1287,1370-1377] — deferred, rare

Fixed in PR A (G1, branch `fix/g1-a-quick-screen-async`): the items checked above, plus decisions 1
(trigger sell: Enter records only a typed number) and 2 (six-year ladder). The n = 3 ladder test
landed with decision 2; the two other test items and the dossier-switch item are in later PRs.
Fixed in PR D (G1, branch `fix/g1-d-quick-screen-figures`): the checklist arithmetic, the
conclusions, the §3 facts without a price and the tests (27 % → 5 % at the form's whole-percent
precision; 27,6 % → « 5,0 % » at display precision). The PDF breaks before §3 while on page 1,
for the form's two pages (spec §5, §7).

Fixed in PR F (G1, branch `fix/g1-f-pdf-layout`): the study-PDF items above, decision 7 (the
quarterly box below the chart), plus the shared engine fixes for 7.1 (every header row repeated,
never orphaned) and 7.2 (a row and its note kept together) — checked off in those records once the
PRs are merged. Figures are never cut: a figure too wide is shrunk (floor 6 pt), printed whole.
Still open, pre-existing (5.6): the study PDF ignores the number locale (« 2.9 % »).

Fixed in PR G (G1, branch `fix/g1-g-dossier-switch`): every dossier change ends the examination
(fetch superseded, slot emptied, screen closed) and the criblage (run stopped, card hidden).

### Review Findings — G1 final review (2026-09-25, #237)

- [x] [Review][Patch] « BPA face aux ventes » decided on the raw rates, possibly over different periods — **decided on the rates as displayed, over the same four years only; different years read « années différentes » (screen, criblage, PDF)** [core/src/checklist.rs:341-346, app/src/viewmodel/{quick_screen,screening}.rs, report/src/quick_screen.rs]
- [x] [Review][Patch] An « Examiner » result landing off the studies list is lost (the rail closes it) and may cover an open study — **opens at once only over the list; elsewhere it is kept and named on the « Examiner un titre » card with « Ouvrir l'examen »** [app/src/wiring/quick_screen.rs:198-213, app/src/wiring/mod.rs:96-110]
- [x] [Review][Patch] « indisponible » / « < 4 / 6 » misstate the cause (the six-year window) — **the ladder band, the PDF and the criblage (« fenêtre incomplète ») name the window** [app/src/viewmodel/screening.rs:115-118, app/ui/screens/quick_screen.slint:70, report/src/quick_screen.rs]
- [x] [Review][Patch] The rate's « — » is unexplained when an average is ≤ 0 — **named under the rate, screen and PDF** [core/src/checklist.rs:187-190]
- [x] [Review][Dismiss] The primary's quota overrides the fallback's own cause on the latching row — deliberate (e10375c: the criblage stop keys off each member's final answer; the row that latched the stop reads « limite d'usage » like the rows behind it)
- [x] [Review][Patch] A number-format change does not re-render a finished criblage card — **the card (running or finished), the examination and the open comparison re-render** [app/src/wiring/prefs.rs:204-246]
- [x] [Review][Patch] « Ouvrir l'examen » (criblage) silently cancels an in-flight « Examiner » fetch — **no longer cancelled (nor from a study): its result is kept for the list** [app/src/wiring/screening.rs:303]
- [x] [Review][Patch] Unchecked `Decimal` arithmetic in the P/E « voisin » band [core/src/checklist.rs:292-295]
- [x] [Review][Patch] Nits: `MIN_LADDER_YEARS` unused with a misleading doc (removed); a French cause hard-coded in the rail (now `MSG_FETCH_WORKER_GONE`, also used by the two fetch rails) [core/src/checklist.rs:23, app/src/wiring/quick_screen.rs:443]

Fixed in the G1 final-review branch `fix/g1-m-comparison-screen`.

G3 review of the final-review branch: the kept « Examiner » outcome has one lifecycle (cleared by
a new request and by any examination shown, replaced by a newer kept one, opened only over the
list); a failure arriving over another screen is kept and named on the card, not a dialog; the
criblage says which ladder is short or absent and why a rate reads « — »; a number-format change
re-spells the objective.
