---
id: 13
type: story
title: "The studies list shows, at today's price, which security deserves a look"
parent: epic-shared-studies
covers: [E03-REQ-170, E03-REQ-171, E03-REQ-172, E03-REQ-173, E03-REQ-174, E03-REQ-175, E03-REQ-176, E03-REQ-177, E03-REQ-178, E03-REQ-179, E03-REQ-180, E03-REQ-181, E03-REQ-182, E03-REQ-183, E03-REQ-184, E03-REQ-185, E03-REQ-186]
invariants: [INV-1, INV-4, INV-8]
sources: ["owner's decisions 2026-12-21 after rc.3"]
context: [_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, docs/method/ssg-method-spec-v1.md]
after: [12]
hitl: false
risk: medium
---

# The studies list shows, at today's price, which security deserves a look

## Description

After 0.1.0-rc.3 the owner asked that a member spot an interesting security from the list of
studies alone, without opening the study. Today the list (E03-REQ-20) shows the zone and the
upside/downside ratio kept by the latest validation, at the price of that day: a study validated a
month ago still shows the zone of a month ago.

For a validated study the list now recomputes the zone, the ratio and the projected total annual
return (§5 of the NAIC form) at the latest known price, with the judgments and the facts of the
latest validation, and gives the date of that price and the judged EPS growth. Every column sorts
by its header; the default sort puts the highest projected total return first. A stale price marks
the zone « provisoire » and puts a clock before the company name, never a row colour. The column
« En cours de saisie » becomes « Modifiée par », with a help. The study page shows the same
computation as the list, from the same server function.

In the same story, a second owner decision of the same day: a value typed by a member counts as
checked. It no longer blocks validation and needs no « Exact »; it stays marked ✎ everywhere.

## Requirements

### Zone, ratio and return at today's price

- **E03-REQ-170 — Zone at today's price:** For a validated study, the studies list shall show the zone recomputed by the server at the latest known price of the security, with the judgments and the facts of the latest validation, read on the shares of now when a split was confirmed since; later draft edits and new data waiting beside the study shall not count. A study never validated shall show « — », and so shall a validated study without a price or whose facts do not calculate. A validated figure that was corrected or erased before a split was confirmed shall be read on the new shares too. A study that cannot be calculated shall show « — » without failing the list.
- **E03-REQ-171 — Validation record unchanged:** The validation record shall keep its own price and figures (INV-4): the comparison with the validation, the history and the PDF show them as before.
- **E03-REQ-172 — Price date:** The list shall show the session date of the latest known price of each study that has one, in the installation's time zone format of the lists (`dd.mm.yyyy`).
- **E03-REQ-173 — Ratio at today's price:** The upside/downside ratio of the list shall be recomputed in the same computation as the zone, so that a row never shows a ratio that contradicts its zone.
- **E03-REQ-174 — EPS growth column:** The list shall show the judged projected EPS growth of the latest validation, in percent a year; « — » for a study never validated or without that judgment.
- **E03-REQ-175 — Total return column:** The list shall show the projected total annual return of §5 (annualised appreciation to the forecast high over five years plus the average dividend yield), computed by the engine at the latest known price in the same computation as the zone; « — » when absent.

### Sorting

- **E03-REQ-176 — Sortable columns:** Every column of the list shall sort by a button inside its header, in both directions, following the shared Button rules; the header shall carry `aria-sort` (`ascending`, `descending`, or `none`). At 1280 px every column shall be in view without scrolling sideways, in this order: company, zone, position, upside/downside, total return, EPS growth, price date, ticker, state, last validation, edited by, notes.
- **E03-REQ-177 — Default sort:** Without a sort chosen in the session, the list shall sort by projected total return, highest first; rows without a value shall come last, in either direction.
- **E03-REQ-178 — Text order:** Company and ticker shall sort alphabetically in the member's language (locale-aware comparison).
- **E03-REQ-179 — Remembered sort:** The member's last sort shall be kept for the browser session (session storage) and applied when the list opens again.

### Stale price

- **E03-REQ-180 — Stale price:** When the latest price is stale by the rule of E04-REQ-50 (more than 7 calendar days before today in the installation's zone), the list shall mark the zone « provisoire » / "provisional" beside the price date, and put a small clock icon before the company name with a text alternative and a tooltip that hover and keyboard focus both reach (« Cours du 03.12.2026, périmé : zone provisoire »). No row shall be coloured. A waiting split shall make the zone provisional too, with its own reason.

### Columns, help and glossary

- **E03-REQ-181 — Edited by:** The column « En cours de saisie » shall be named « Modifiée par » (EN "Edited by"), with a "?" help that explains the edit hand (one member edits a study at a time) and its end after 15 minutes without input, linked to a glossary term.
- **E03-REQ-182 — Helps and glossary:** The zone at today's price, the EPS growth, the total return and the price date shall each have a "?" help linked to its glossary term (zones, growth rate, total return, a price-date term); every missing term shall be added to the glossary in English and French, and the manual's appendix regenerated with `npm run glossary`.

### The study page

- **E03-REQ-183 — The study page agrees:** For a validated study, the study page shall show the zone, the ratio and the total return of the latest validation at today's price, with the price date and « provisoire » when stale, from the same server computation as the list; the browser shall not compute them. When the draft differs from the validation, each of the two readings shall say its judgments; when it does not, the page shall say it once.
- **E03-REQ-184 — Phone:** Below 640 px the list keeps its cards; they may show the price date, the EPS growth and the total return.

### Typed values

- **E03-REQ-185 — A typed value is checked:** A yearly figure typed by a member shall count as checked: no plausibility check shall flag it, so it neither blocks validation nor needs « Exact », and it shall stay marked ✎ in the table, the line at the top, the chart and the PDF. A suspicious provider value shall still need « Exact » or a correction; the check panel's count and « Before validating » shall count only those. When the high of a year is typed and the low of the provider is above it, the low shall be flagged.

### Position in the forecast range

- **E03-REQ-186 — Position in the range:** For a validated study, the studies list (a sortable column; low to high puts the rows nearest or inside the buy zone first) and the study page, beside the zone, shall show where the latest known price stands between the forecast low and high price of the latest validation, recomputed in the same server computation as the zone: a small bar cut into the buy, hold and sell zones (25 / 50 / 25 % of the range) with a marker at the price, and beside it the position in words (« 28,0 % de la fourchette » with the zone name; 0 % the forecast low, 100 % the forecast high), which is also the bar's accessible name. Above the forecast high price the marker shall sit at the right end and the words say « Au-dessus du prix haut prévu » / "Above the forecast high price"; below the forecast low price the marker shall sit at the left end with an arrow outside the bar and the words say « Sous le prix bas prévu » / "Below the forecast low price" — a fact, never "undervalued"; the help shall say, as the method's rule, that the NAIC method then reads the forecast as to review (Handbook p. 52). The bar shall never rely on colour alone, and the stale-price « provisoire » shall apply to it. A study never validated, or without a forecast low or high price, shall show « — », the help saying why. The glossary shall define "position in the forecast range" in English and French. In the list, the bar shows the percentage alone beside it, as the zone has its column.

## Invariants & Boundaries

- Binding invariants: `INV-1` (no computation here sets a judgment), `INV-4` (the validation record is never changed), `INV-8` (neutral wording, EN and FR, from the catalogue; a zone is a name, never advice).
- Not here: the watchlist's zone (it keeps the zone of the validation, E03-REQ-13); the PDF; new figures on the phone beyond the cards; a request to EODHD.
- Must not change: the epic-1 reference cases; the comparison with the validation; the stale rule (E04-REQ-50); the verdict bar.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-170 | Validated study, a new price, then a draft edit of a judgment | Zone at the new price with the validated judgments; the draft edit changes nothing | Service test (DB) |
| E03-REQ-170 | Study never validated | Zone, ratio, growth, return « — » | Service test (DB); browser test |
| E03-REQ-171 | Validated study read at a new price | Stored validation verdict keeps its own price | Service test (DB) |
| E03-REQ-172 | Study with a price | Price date `dd.mm.yyyy` | Browser test |
| E03-REQ-173 | Same row | Ratio from the same computation as the zone | Service test (DB) |
| E03-REQ-174 | Validated study | Judged EPS growth of the validation | Service test (DB); browser test |
| E03-REQ-175 | Validated study at price P | Total return equal to the engine's §5 for P | Service test (DB) |
| E03-REQ-176 | Click a header twice | Order reversed; `aria-sort` follows | Browser test |
| E03-REQ-177 | First opening of the list | Sorted by total return, highest first, « — » last | Unit test (order); browser test |
| E03-REQ-178 | Sort by company | Locale-aware order | Unit test; browser test |
| E03-REQ-179 | Sort, leave, come back | Same sort | Browser test |
| E03-REQ-180 | Stale price (CUT.SW), validated study with a stale price | Clock icon with text, tooltip by keyboard; « provisoire » | Browser test; service test (DB) |
| E03-REQ-181 | List header | « Modifiée par » with its help | Browser test |
| E03-REQ-182 | Helps of the new columns; glossary | Each with its term; glossary.tex equal to the app | Unit test (glossary); browser test |
| E03-REQ-183 | Validated study: list and study page | Same zone, ratio and total return | Service test (DB); browser test |
| E03-REQ-184 | 390 px | Cards, no horizontal scroll | Browser test (existing) |
| E03-REQ-170 | Figures corrected after the validation, then two splits; without a split; a study whose validation is unreadable | The reading of the same study without a correction; the validated figures; « — » for that study only | Service tests (DB) |
| E03-REQ-176 | 1280 px, then 800 px | Total return in view, nothing scrolls; the company stays in view | Browser test |
| E03-REQ-180 | Waiting split; validated study with a stale price | « provisoire : split en attente de confirmation »; « zone provisoire » | Browser tests; unit test |
| E03-REQ-186 | Validated study at the boundaries (25 %, 75 %), above the high, below the low | Position equal to the range share; zone in agreement; marker clamped right above, arrow left below; accessible text; sort by position | Service test (DB); unit test; browser test |
| E03-REQ-185 | Typed value still past the 50 % rule; provider value past it | Typed: no blocker; provider: blocks | Service test (DB); browser test |

Verify: The owner opens the list of studies: the study with the highest projected total return stands first, each validated study shows its zone and ratio at the latest price with the date of that price, the judged EPS growth and the total return; he sorts by company, then back; a study with an old price shows a clock before its name that says the price date and « zone provisoire »; the study page shows the same zone, ratio and return as the list.

## References

- parent — _bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md
- source — owner's decisions 2026-12-21 after rc.3
- design — _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 3 and 4 (Validation, Facts and judgments)
- method — docs/method/ssg-method-spec-v1.md (§4, §5)
- predecessors — stories 11 and 12 (help bubbles, glossary)

## Notes

- Decision: 2026-12-21, owner: the list recomputes the zone, the ratio and the total return at the latest price with the latest validation's judgments; the record is unchanged; the list and the study page use one server computation.
- Decision: 2026-12-21, owner: a stale price is said in text and by a clock icon, never by a row colour (colour-blind members).
- Decision: 2026-12-21, owner: a value typed by a member counts as checked (E03-REQ-185).
- Decision: 2026-12-21, owner: the position of today's price in the forecast range, as a bar of the three zones with a marker, in the list and on the study page (E03-REQ-186).
