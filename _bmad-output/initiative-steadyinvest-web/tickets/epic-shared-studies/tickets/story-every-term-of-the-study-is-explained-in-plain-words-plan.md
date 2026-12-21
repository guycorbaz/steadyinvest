---
title: 'Every term of the study is explained in plain words'
type: feature
ticket: '12'
created: '2026-12-21'
status: built
baseline_revision: 'd71716494798ef5f5511e52791d12cb3c95a3cb8'
route: full
route_source: auto
risk: medium
review: none
review_source: pinned
lenses_ran: []
review_loop_iteration: 1
context:
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
  - docs/method/ssg-method-spec-v1.md
  - docs/review-checklist.md
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Traces:** E03-REQ-159, E03-REQ-160, E03-REQ-161, E03-REQ-162, E03-REQ-163, E03-REQ-164, E03-REQ-165, E03-REQ-166, E03-REQ-167, E03-REQ-168, E03-REQ-169; INV-1, INV-8.

**Problem:** The help bubbles of story 11 use « C/B », « BPA » and other terms without saying what they mean; the study's headers, legends and rows use the same abbreviations bare. Someone new to the NAIC method cannot read them.

**Approach:** Rewrite every help text (plain first sentence that spells out each abbreviation, then the method); one shared list of abbreviations marks them on the study page with `<abbr title>` and a visually hidden full form; a `/glossary` page from the catalogue, one anchor per term, linked from the study, the studies list and each bubble; the manual's appendix is generated from the same English texts and a unit test keeps both equal.

## Boundaries & Constraints

**Always:** INV-1 (help and definitions never set a judgment); INV-8 (neutral EN/FR, every visible string a catalogue entry, the Rust wording check passes). No request to EODHD; no server change needed.

**Never:** the PDF's wording; the labels of the judgment fields and the accessible names of figures and controls (they stay short; the "?" spells them out); the calculations, verdict, chart drawing; a French manual.

## I/O & Edge-Case Matrix

| ID | Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----|----------|--------------|---------------------------|----------------|
| E03-REQ-159 | first sentence | help text using « C/B » | the full form stands in the sentence of its first use | unit test fails, naming key and abbreviation |
| E03-REQ-162 | Tab from "?" | focus "?", Tab | focus on "Glossaire", bubble open; Enter opens /glossary#term | Escape in the bubble closes it, focus back on "?" |
| E03-REQ-163 | header « C · BPA » | French page | `<abbr title="bénéfice par action">BPA</abbr>` + hidden « (bénéfice par action) » | text without abbreviation renders unchanged |
| E03-REQ-164 | /glossary#pe | member, French | term « C/B, aussi appelé PER » focused at the top | unknown anchor: the page opens at its top |
| E03-REQ-168 | term added to the app only | glossary.tex stale | unit test fails; `npm run glossary` regenerates | — |

</frozen-after-approval>

## Code Map

- `web/src/lib/Help.svelte` -- bubble becomes a box: tooltip text (`aria-describedby`) + "Glossary" link; prop `key` (help key) replaces `text`; focus may move into the bubble.
- `web/src/lib/glossary.ts` (new) -- `TERMS` (ids, order), `HELP_TERMS` (help key → term), `ABBREVIATIONS` (code, spell-out or glossary), pure `abbreviated(text, list)` splitter.
- `web/src/lib/Terms.svelte` (new) -- renders a catalogue text with its abbreviations marked.
- `web/src/routes/glossary/+page.svelte` (new) -- the page; layout already gates sign-in.
- `web/src/routes/studies/[id]/+page.svelte` -- Help calls (l.741–743, 1675, 1736, 1778, 1825, 2011), add-year field (l.1977) gets a help, §2 legend, §3 headers and dl, §4 dd, section summaries through `Terms`; glossary link in the header.
- `GrowthChart.svelte` (legend l.428, axis titles l.312 via SVG `<title>`), `PeChart.svelte` (legend l.158, table headers l.170).
- `web/src/routes/studies/+page.svelte` -- glossary link.
- `locales/{en,fr}/app.ftl` -- help texts rewritten (l.940–958), `abbr-*`, `glossary-*`, `help-add-year`.
- `web/tests/unit/glossary.test.ts` (new); `web/tests/unit/texts.test.ts` (E03-REQ-156 test kept).
- `docs/manual/glossary.tex` (generated), `docs/manual/user-manual.tex` (appendix, help paragraph).
- `web/tests/browser/glossary.test.ts` (new), run after `readable` in `docker/test-image.sh`; `readable.test.ts` l.234 (role moves to the text), `entry.test.ts` l.135, `chart.test.ts` (PE table header) adjusted only where the hidden full form changes a text.
- `crates/services/tests/catalogue.rs` -- the wording check reads every new text; unchanged.

## Tasks & Acceptance

**Execution:**
- [x] `web/src/lib/glossary.ts`, `Terms.svelte`, `Help.svelte` -- terms, abbreviations, bubble with link.
- [x] `locales/{en,fr}/app.ftl` -- help texts, abbreviations, glossary terms.
- [x] glossary route; links from the study and the studies list; `Terms` on headers, legends, rows, charts; add-year help.
- [x] `web/tests/unit/glossary.test.ts` -- keys EN/FR, spelled-out abbreviations, sentence count, terms both languages, term list, PER, manual generated and equal.
- [x] `docs/manual` -- glossary appendix (generated), help and abbreviations paragraph; build the manual.
- [x] browser test `glossary.test.ts`; existing tests adjusted; screens document amended.

**Acceptance Criteria:**
- E03-REQ-161: WHEN the study page is edited, every input shall sit beside a "?".
- E03-REQ-165: WHEN a member opens a study or the studies list, a "Glossary" link shall lead to `/glossary`.

## Implementation Notes

- Implemented directly, not by a coding subagent: the machine rules of this run (shared target directory, one cargo command, no EODHD) are not in the plan, and a fresh agent would not have them.
- 32 terms (`TERMS`): the owner's list plus NAIC, sales, high and low price, dividend per share, ten years of the study, year left out of the lines, estimated high and low EPS, relative value and rationale, so that every bubble links to a term of its own subject. Recent severe low sits under the options (a)–(d).
- Help: `<Help label key />`, the term from `HELP_TERMS`; 20 helps (story 11's 19 and the year to add). The bubble is a `role="group"` box holding the tooltip (still the `aria-describedby`) and the link; Escape from the link gives the focus back to the "?" without opening it again.
- Abbreviations: `abbr-<code>` / `abbr-<code>-full`; options (a)–(d) keep the title only (`spoken: false`), as every line that shows one names it in words right after — this kept `entry.test.ts` l.139 unchanged. Applied to: section summaries, §2 legend, §3 headers and rows, §4 rows, chart legends, PE chart table headers, SVG axis titles (`<title>` of a group). Not to judgment labels, references, figure captions (accessible names).
- "First sentence" read as: each abbreviation is spelled out in the sentence where it first stands (the owner's example does so in the first); a help whose first sentence needs no abbreviation brings it later with its full form.
- Catalogue test: « investors » (the NAIC's English name, kept in the French full form) added to `NEUTRAL`.
- `Année à ajouter` now has a "?" whose name contains it: `verdict.test.ts` and `window.test.ts` use `exact: true`. `entry.test.ts` l.135 reads the §4 line with its hidden full forms; `readable.test.ts` finds the tooltip inside the bubble.
- Verified: `npm run check`, `npm test` (57), `cargo test --all -- --test-threads=4` (864 passed, golden included), clippy, fmt, manual build; CI run 50844259443 green with every browser test, `glossary.test.ts` included.
- Manual built locally (`build.sh 0.1.0-rc.3`, copy in the scratchpad): appendix A, 32 items, no missing character; ✎ through `\siTyped{}`, ÷ and × in math.

## Plan Change Log

- 2026-12-21: CI found two gaps the plan did not foresee. `studies.test.ts` read the section 3 summary as plain text: it now reads it with the hidden full forms. Svelte 5 removes the whitespace at the start of a tag, so the hidden full form stuck to its abbreviation (« C/B(cours ÷ … ) »): the space now sits in the expression, and `web/tests/unit/terms.test.ts` (server-side render) fails without it. Escape from the glossary link gave the focus back to the "?", which opened the bubble again: a flag keeps it closed.

## Review Triage Log

- Review pinned `none` by the lead's mandate: the lead runs the independent review of PR #340. No lens ran.
- Review pass 1 (lead, independent review of PR #340 at bfc13f1): no important defect; minor points, all fixed:

| # | Finding | Verdict | Fix |
|---|---------|---------|-----|
| 1 | Hidden full form spoken at every abbreviation; also in headers and the P/E chart | low | `TermsScope` per section (folded or not): spoken at the first occurrence only; `speak={false}` in §3 headers and the P/E chart; the title kept everywhere for the pointer (NVDA and VoiceOver ignore it, JAWS reads it only with « expand abbreviations »), stated in `Terms.svelte` and the screens document; `terms.test.ts` |
| 2 | Bubble group without a name; « Glossary » in a column name | low | `aria-label` « Help: <field> »; the column keeps its `aria-labelledby` name, checked with an open bubble in the browser test |
| 3 | LaTeX escaping could escape its own backslashes; dead « %» rule | low | one pass over each special character; rule removed; unit test |
| 4 | Suspicious-figure definition vague | low | EN/FR say: « Exact » clears it (a missing figure: the year leaves the lines, as an exclusion by hand); a corrected value clears it only if no check flags it, otherwise it stays suspicious and blocks until « Exact » (`validation.rs` l.281–291, `entry.rs` typed facts untagged, `CheckPanel.svelte` « Still unusual ») — behaviour unchanged |
| 5 | French: « avant impôt », split title, ten-years sentence | low | fixed; « rendement des capitaux propres » as in section 2; ten-years sentence with the 1998 example, EN too; appendix regenerated |
| 6 | Screens: glossary links and page | low | « Built (story 3.12) » paragraph in section 3 |
| 7 | Tests: Tab out of the link, English glossary, click from a hover, « ; » as a sentence end | low | three browser checks added; the spelled-out check now uses whole sentences |

## Design Notes

- Abbreviation method: `<abbr title="full">EPS</abbr><span class="sr-only"> (full)</span>`. Hover shows the title; a screen reader reads the hidden full form in every browser (the title alone is read unevenly). No tab stop per abbreviation: about twenty on a study page would lengthen the keyboard path; keyboard users get the full form from the "?" of the same field and from the glossary, both reachable by Tab. Applied to visible headers, legends and rows only, not to accessible names of figures and controls, which stay short.
- Abbreviations: EPS/BPA, P/E/C/B, Div., NAIC, (a)–(d). Spell-out kind (EPS, P/E, Div., TTM): a help text that uses one holds its full form in the sentence of first use. Glossary kind (NAIC, options): the text links to the glossary.
- Glossary: route `/glossary`, anchors are the term ids (`#eps`, `#pe`, …); on arrival the targeted term's heading takes the focus; a list of terms at the top links to each anchor. Terms from `glossary-<id>` / `glossary-<id>-text`.
- Manual: `docs/manual/glossary.tex` generated from the English catalogue by the unit test with `WRITE_GLOSSARY=1` (`npm run glossary`); without it the test compares and fails on any difference, so a term missing on either side is caught.
- Help API: `<Help label key />`; the term comes from `HELP_TERMS[key]`, so a help without a term fails the unit test.

## Verification

**Commands:**
- `cd web && npm run check && npm test` -- green
- `cargo test -p steadyinvest-services --test catalogue` -- green (wording, EN/FR parity)
- `docs/manual/build.sh 0.1.0-rc.3` -- builds, no missing character
- full `cargo test --all -- --test-threads=4`, clippy, fmt at the end; golden `cargo test -p steadyinvest-core`
- browser tests: CI (image build)
