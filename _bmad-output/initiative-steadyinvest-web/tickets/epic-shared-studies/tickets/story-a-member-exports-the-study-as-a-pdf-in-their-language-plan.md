---
title: "A member exports the study as a PDF in their language"
type: feature
ticket: 9
created: '2026-12-18'
status: built
baseline_revision: 'c2c17cd69370f07f8f5d9872d9214140dd64d88d'
route: full
route_source: auto
risk: medium
review: quick
review_source: pinned
lenses_ran: [quick]
review_loop_iteration: 0
context:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-117, E03-REQ-118, E03-REQ-119, E03-REQ-120, E03-REQ-121, E03-REQ-122; INV-8; epic-club-installation Non-goal "moving the French text of the study PDF into the catalogue; shared studies does it".

**Problem:** The study PDF of `crates/report` comes from the desktop application: every text is French in the code, it knows the desktop's frozen verdict, AI marks and label sets, not the web study's state, validator or concerns, and no route serves it.

**Approach:** `report` keeps its layout engine (grid, semi-log chart, zone bar) and takes every word from a `Words` trait that `services` backs with the Fluent catalogue, reusing the screen's keys and adding PDF-only keys in `locales/{en,fr}/report.ftl`. `services` builds the PDF of a study for any reader in that reader's language and number format, with the verdict box (full or hatched "Provisional", as on screen), the state, the open concerns with their authors, sections 1 to 5, the judgments and the figures with their tags. `GET /app/studies/{id}/pdf` serves it; the study page links to it.

## Boundaries & Constraints

**Always:** INV-8 (Neutral wording: zones are names, the wording test covers the new texts). The figures stay those of `report::form::build_frame` (the same frame as the screen); only words and separators change. Member texts (notes, rationale, names, company) are printed as plain text: never interpreted, never able to switch a colour or a font, characters outside the PDF font shown as "?". Rights in `services` (`ReadStudies`: read-only members get it). No SQL outside `crates/store` (none needed).

**Never:** the comparison, portfolio review and quick-screen PDFs (desktop features not in 1.0, screens §7: removed with their French texts; the tag before the desktop deletion keeps them); notes other than the open concerns; history; an embedded Unicode font; a contract change; a call to the real EODHD service.

**Decisions (lead session, on the owner's mandate, 2026-12-18):** dates of recorded events (creation, validation, concerns) are their UTC day, as every other server-side day until an installation time zone exists (deferred-work); "∞" and "✓" are drawn with the standard Symbol and ZapfDingbats fonts, so the PDF says what the screen says.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-117, 119 | Language | English and French members ask for one study | Each PDF in its member's language: header, verdict, sections 1 to 5, judgments, figures | unknown study → `unknown_study` |
| E03-REQ-118 | Catalogue | every text the renderer asks for | found in both catalogues; a missing key refuses (internal), never prints an id | source scan finds no sentence in `crates/report/src` |
| E03-REQ-120 | Numbers, dates | formats apostrophe, comma, space | `1'234.56`, `1,234.56`, `1 234,56`; dates `dd.mm.yyyy` | — |
| E03-REQ-121 | State | validated / draft / changed | "Validated by X on dd.mm.yyyy", full zone fill only if every input is checked and fresh; "Provisional" hatched for draft and changed | — |
| E03-REQ-122 | Concerns | two open concerns, one withdrawn | the two listed with author, date and text | — |
| Read-only | Read-only member | asks for the PDF | PDF given | no session → `not_signed_in` |
| INV-8 | Member text | a note holding markup, PDF syntax, private-use marker characters | printed as typed (escaped), no colour switch | — |

</frozen-after-approval>

## Code Map

- `crates/report/src/pdf.rs` -- keep `Doc` (grid, `growth_chart`, `zone_bar`, `wrap`, WinAnsi metrics); replace `render_study_pdf(_with)`, `StudyPdfExtras`, the French consts, `frozen_block`, AI marks, `DataSource`, price origin, quarterly box; `NumberStyle` → three formats as `services::NumberFormat`; footer from `app-notice`.
- `crates/report/src/{comparison,review,quick_screen,zones}.rs`, `examples/*` -- delete (unused by the web, French); prune what `Doc` only kept for them.
- `crates/report/src/frozen.rs` -- delete the French `CAUSE_*` and `causes` (desktop only); keep `rounded`, `differences`, `same_figure`, `upside_downside` (used by `services::form`).
- `crates/services/src/texts.rs` -- load `report.ftl` with `app.ftl`; a `Words` impl that records a missing key.
- `crates/services/src/pdf.rs` (new) -- `Services::study_pdf(caller, id)`: `study()` view → engine study + facts (`studies.rs` `engine_study`, `market_facts`), state, concerns, reasons → `report`.
- `crates/server/src/routes.rs` -- `GET /studies/{id}/pdf`, `application/pdf`, attachment named after the symbol.
- `web/src/routes/studies/[id]/+page.svelte` -- a "PDF" link; `locales/*/app.ftl` `study-pdf`.
- Tests: `crates/report` unit tests (with the real catalogue as dev-dependency), `crates/services/tests/pdf.rs` (new), `crates/server/tests/http.rs` (rights row + download), `web/tests/browser/` link check.

## Tasks & Acceptance

**Execution:**
- [x] `crates/report` -- `Words`, `StudyPdf` input, renderer from the catalogue, verdict box, concerns, judgments, tags, three number formats, Symbol/ZapfDingbats glyphs, plain member text; delete desktop PDFs; tests incl. source scan -- E03-REQ-118 to 122.
- [x] `locales/{en,fr}/report.ftl` -- PDF-only texts; wording test reads them -- E03-REQ-118, INV-8.
- [x] `crates/services` -- `study_pdf`, catalogue `Words`; `tests/pdf.rs` matrix rows; samples written when `STEADYINVEST_PDF_SAMPLES` is set -- E03-REQ-117 to 122.
- [x] `crates/server` -- route + http test -- E03-REQ-117, read-only row.
- [x] `web` -- link on the study page; browser test checks the download -- E03-REQ-117.
- [x] `docs/manual/user-manual.tex`, screens document (built decisions), `deferred-work.md` (time zone) -- record.

**Acceptance Criteria:**
- E03-REQ-117: WHEN a signed-in member chooses "PDF" on a study, the server shall answer a PDF in that member's language.
- E03-REQ-118: The report crate shall hold no sentence; every text it prints shall come from the catalogue.

## Implementation Notes

- `report::study` (new) renders the web study: header, verdict box (`Doc::verdict_box`, full or 135° hatched), state, open concerns, §1–§5, judgments with their setter (`pdf-judgment-set`), annex with « ✓ »/« ? » tags. `report::words` holds `Words`/`Arg` and the crate-private `Say` helper; its `testing::Catalogue` loads the real `.ftl` files so the renderer's tests panic on any missing id.
- Deleted: `comparison`, `review`, `quick_screen`, `zones`, the desktop examples, the desktop study PDF parts (frozen block, AI marks, price origin, data source, quarterly box, French consts) and `frozen::causes`. The pruned grid kept only what the study uses.
- `report::form::integrity` now holds the verdict's integrity reasons; `services::Integrity::of` calls it, so screen and PDF cannot drift.
- `NumberStyle` = `Apostrophe` (default) / `Comma` / `Space`, mapped 1:1 from `services::NumberFormat`.
- Glyphs: F2 Symbol (« ∞ » 0xA5) and F3 ZapfDingbats (« ✓ » a19 0x33) as runs inside `text_in`; widths measured. Member text goes through `plain()` (controls → space, private-use → « ? »), so a note cannot switch the judged colour.
- The axis's « billions » abbreviation comes from `pdf-axis-billions` (« bn » / « Md »).
- `services::texts` loads `report.ftl` beside `app.ftl` and gains `Catalogue: Words` (numbers as Fluent numbers for plurals); a missing id is recorded and `study_pdf` refuses with `Internal` rather than serve an id.
- The (2) and (4) growth lines are now a line each (the proposal made them overflow side by side); the chart reserves 3 lines below it.
- Title fitted to the page width (a 200-character ticker never reaches the PDF whole).
- Web: « Download as PDF » link in the study header (every level, also on a phone); `studyPdfAddress` in `commands.ts`; the notes browser test has Iris (read-only) download it.
- Server: `GET /app/studies/{id}/pdf`, `application/pdf`, `attachment; filename="<SYMBOL>-study.pdf"` (letters, digits, dots, hyphens only).
- Image: unchanged (no font or file added). `docker/test-image.sh` not run: on 2026-12-18 the Docker daemon of the build machine started no new container (`docker run --rm postgres:18 true` hung past 60 s), which also made `an_administrator_makes_and_downloads_a_backup` (pg_dump through `docker run`) answer 408; no code of this story touches backups.

## Plan Change Log

## Review Triage Log

Lens `quick` (independent subagent, same model), 2026-12-18.

| # | Finding | Verdict | Route | Evidence / action |
|---|---------|---------|-------|-------------------|
| 1 | State missing when the figures do not form a frame | medium | patch | Verified: `verdict()` only ran with a frame. `state_text` now also prints under `verdict-unavailable`; the unframeable test asserts « Draft, never validated ». |
| 2 | Source scan stopped at the first `#[cfg(test)]` (≈900 lines of `pdf.rs` unscanned) and let one-word labels through | medium | patch | Verified (line 1335 `page_index`). The scan now cuts at the test module only, skips a test-only item, and refuses a capitalised one-word literal (font and encoding names excepted); it then scanned the whole renderer clean. |
| 3 | No test of the missing-text refusal of the production `Words` | low | patch | `texts::tests` checks that a missing id is remembered (and a plural reads its count). |
| 4 | PDF link shown on a phone, beyond the summary that E03-REQ-116 lists | low | patch | Link hidden under `sm`, as the other header details; manual and screens say so. |
| 5 | Manual says « outside the Latin alphabets » but the limit is Latin-1 | low | patch | Manual now names Western European letters and examples (ł, č, Greek, Cyrillic, emoji). |
| 6 | Zone name lowercased in code; file name fixed in English | low | patch | Three keys `pdf-price-in-buy/hold/sell` and `pdf-file-name` (« -study.pdf » / « -etude.pdf »); tests updated. |
| 7 | Desktop comparison/quick-screen comments and the page-size generality left in `Doc` | low | patch (comments) / reject (generality) | Comments rewritten. The `page_w`/`page_h` fields and `with_page` stay: harmless and used by the y-flip; no caller can diverge. |

## Design Notes

- `report` stays free of Fluent: `trait Words { fn text(&self, id: &str, args: &[(&str, Arg)]) -> String }`, `Arg::Text | Arg::Count` (plurals). `services` implements it over the same bundles as e-mails.
- Member text goes through one `plain()` that drops the renderer's private-use colour markers and control characters (a line break starts a new line); `pdf-writer`'s `Str` escapes the rest.
- The verdict box mirrors `VerdictBar.svelte`/`verdict.ts`: same keys (`verdict-*`, `validation-*`), full fill (zone hue 17 %) only for a validated study with a full verdict, otherwise 135° stripes.

## Verification

**Commands:**
- `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (PostgreSQL at 127.0.0.1:55432) -- expected: green.
- `npm run check && npm test` in `web/` -- expected: green.
- `STEADYINVEST_PDF_SAMPLES=<scratchpad>/screens cargo test -p steadyinvest-services --test pdf` -- writes `study-en.pdf`, `study-fr.pdf` for inspection.

Independent review of PR #321 (lead session), 2026-12-18 — six minor findings, all patched:

| # | Finding | Action |
|---|---------|--------|
| 1 | `writes` in `services/tests/pdf.rs` accepted the unescaped-parentheses form for any text, so a real break-out could pass | That form is accepted only when the text's parentheses are balanced. |
| 2 | A validated, complete verdict outside any zone got a grey full fill; the screen keeps it white | `BoxFill::Plain`; test with a control in a zone. |
| 3 | No test of a validated study with a stale price | `a_validated_study_with_a_stale_price_is_provisional`: hatched, « price older than 7 days ». |
| 4 | A symbol with nothing left after the filter gave « -study.pdf » | `pdf-file-name-plain` (« study.pdf » / « etude.pdf »); unit test. |
| 5 | The link sent the browser to a JSON refusal | A button fetches the PDF; a refusal is said in the page's alert, otherwise the blob is downloaded. |
| 6 | Nothing stopped one identifier in both `app.ftl` and `report.ftl` | Catalogue test `no_identifier_is_in_both_the_screen_and_the_pdf_files`. |
