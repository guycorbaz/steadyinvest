---
id: 12
type: story
title: "Every term of the study is explained in plain words"
parent: epic-shared-studies
covers: [E03-REQ-159, E03-REQ-160, E03-REQ-161, E03-REQ-162, E03-REQ-163, E03-REQ-164, E03-REQ-165, E03-REQ-166, E03-REQ-167, E03-REQ-168, E03-REQ-169]
invariants: [INV-1, INV-8]
sources: ["owner's request after rc.3, 2026-12-21"]
context: [_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, docs/method/ssg-method-spec-v1.md]
after: [11]
hitl: false
risk: medium
---

# Every term of the study is explained in plain words

## Description

After 0.1.0-rc.3 the owner reported that the help bubbles of story 11 use « C/B », « BPA » and
other terms without ever saying what they mean: they help only someone who already knows the NAIC
method. He approved the following.

Each bubble now says first, in plain words, what its value is, and spells out every abbreviation;
only then how the NAIC method uses it; and it links to its term in a glossary. The abbreviations of
the study page (table headers, legends, sections 1 to 5, the charts) show their full form on hover
and to screen readers. A glossary page, in the member's language, defines each term of the study in
one to three neutral sentences, and the user manual holds the same glossary as an appendix.

## Requirements

### Help bubbles

- **E03-REQ-159 — Plain first sentence:** Every help text, in English and French, shall begin with a sentence that says in plain words what the value is and spells out every abbreviation it uses (for example « Le C/B (cours ÷ bénéfice par action) indique combien d'années de bénéfice coûte une action. »).
- **E03-REQ-160 — Method second:** Only after that sentence shall a help text say how the NAIC method uses the value; it shall stay short (at most four sentences), neutral, and never advise.
- **E03-REQ-161 — Every field:** Every field and parameter of the study page shall have a help, including those still without one after story 11.
- **E03-REQ-162 — Glossary link:** Each help bubble shall end with a "Glossary" link to the anchor of the term it explains; the link shall be reachable with Tab from its "?", and the bubble shall stay open while the focus is inside it.

### Abbreviations

- **E03-REQ-163 — Full form:** Every abbreviation shown in the table headers, the legends, the rows of sections 1 to 5 and the charts of the study (EPS/BPA, P/E/C/B, Div., options (a)–(d) and the others found) shall show its full form, in the member's language, on hover and to screen readers.

### Glossary

- **E03-REQ-164 — Glossary page:** The application shall have a glossary page at `/glossary`, open to every signed-in member, in the member's language, with one anchor per term; it shall be usable with the keyboard alone and read without horizontal scrolling at 390 px.
- **E03-REQ-165 — Reaching it:** The study page and the studies list shall link to the glossary, and every help bubble shall link to its term (E03-REQ-162).
- **E03-REQ-166 — Terms:** The glossary shall define at least: earnings per share (EPS, BPA); the P/E ratio (C/B, « aussi appelé PER » in French); high and low P/E; average P/E; current P/E; relative value; dividend yield; payout ratio; pre-tax profit margin; return on equity; book value per share; growth rate; trend line; semi-logarithmic scale; five-year horizon; trailing twelve months (TTM); forecast high and low price; options (a)–(d) of the forecast low price; upside/downside ratio; buy, hold and sell zones; total return; split; suspicious figure; figure typed by hand (✎).
- **E03-REQ-167 — Definitions:** Each definition shall hold one to three plain sentences, neutral, consistent with the method specification and the screens document; the tables keep « C/B », as on the French NAIC form, and the glossary says « C/B, aussi appelé PER ».
- **E03-REQ-168 — Manual appendix:** The English user manual shall end with a glossary appendix that holds the same terms, each with its own label; a test shall fail when a term of the application is missing from the manual or the reverse.

### Checks

- **E03-REQ-169 — Catalogue checks:** Tests shall check that every help key exists in English and French, that every abbreviation used in a help text is spelled out in it or has a glossary term, and that every glossary term exists in both languages.

## Invariants & Boundaries

- Binding invariants: `INV-1` (a help or a definition never sets a judgment), `INV-8` (neutral wording, EN and FR, from the catalogue).
- Not here: the PDF's wording (its abbreviations stay as they are); a French user manual (only the English one exists); the calculations, the verdict, the chart's drawing.
- Must not change: the epic-1 reference cases; the labels of the judgment fields (they keep « C/B moyen haut »: their "?" spells it out); the existing help tests.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-159 | Every help text, EN and FR | First sentence holds the full form of each abbreviation the text uses | Unit test (catalogue) |
| E03-REQ-160 | Every help text | At most four sentences; the wording check passes | Unit test (catalogue); catalogue test (Rust, banned words) |
| E03-REQ-161 | The study page | Every input of the study page sits beside a "?" | Unit test (help keys in the page); browser test |
| E03-REQ-162 | Focus a "?", Tab, Enter | The bubble stays open, the focus reaches "Glossary", the glossary opens at the term | Browser test |
| E03-REQ-163 | French study page, section 3 header « C · BPA » | `abbr` with title « bénéfice par action », the same words read by a screen reader | Unit test (abbreviations); browser test |
| E03-REQ-164 | `/glossary` as a member, keyboard, 390 px | Every term with its anchor, in the member's language; no horizontal scroll; axe clean | Browser test |
| E03-REQ-165 | Study page, studies list | A "Glossary" link on each | Browser test |
| E03-REQ-166 | The glossary list | Every listed term present | Unit test |
| E03-REQ-167 | Every definition, EN and FR | 1–3 sentences; FR P/E term says « aussi appelé PER »; wording check | Unit test; catalogue test (Rust) |
| E03-REQ-168 | Glossary of the app and appendix of the manual | Same labels both ways | Unit test |
| E03-REQ-169 | The catalogue | The three checks pass | Unit test |

Verify: The owner opens the study of NESN.SW in French, hovers « C/B » in section 3 and reads « cours ÷ bénéfice par action »; opens the « ? » of the average high P/E, reads a first sentence that spells out C/B and BPA, follows « Glossaire » and lands on « C/B, aussi appelé PER »; the manual ends with the same glossary.

## References

- parent — _bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md
- source — owner's request after rc.3, 2026-12-21
- design — _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 1, 4 (Facts and judgments) and 6
- method — docs/method/ssg-method-spec-v1.md (§1–§5, §6 banned verbs)
- predecessor — story 11, the readable study page and its help bubbles (PR #338)

## Notes

- Decision: 2026-12-21, owner: bubbles that stand on their own (plain first sentence, every abbreviation spelled out, then the method), abbreviations with their full form, and a glossary page linked from the study and from each bubble, with an appendix in the user manual.
- Decision: 2026-12-21, owner: the tables keep « C/B », as on the French NAIC form; the glossary says « C/B, aussi appelé PER ».
