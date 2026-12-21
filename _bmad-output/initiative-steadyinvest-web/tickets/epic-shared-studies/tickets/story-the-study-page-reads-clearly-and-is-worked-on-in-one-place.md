---
id: 11
type: story
title: "The study page reads clearly and is worked on in one place"
parent: epic-shared-studies
covers: [E03-REQ-144, E03-REQ-145, E03-REQ-146, E03-REQ-147, E03-REQ-148, E03-REQ-149, E03-REQ-150, E03-REQ-151, E03-REQ-152, E03-REQ-153, E03-REQ-154, E03-REQ-155, E03-REQ-156, E03-REQ-157, E03-REQ-158]
invariants: [INV-1, INV-5, INV-8]
sources: ["owner's trial of 0.1.0-rc.2 on NESN.SW, 2026-12-21; owner decisions"]
context: [_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, docs/method/ssg-method-spec-v1.md]
after: [10]
hitl: false
risk: medium
---

# The study page reads clearly and is worked on in one place

## Description

The owner tried 0.1.0-rc.2 on NESN.SW. On the growth chart one semi-log axis carried sales in
raw currency (about 9e10), earnings per share (about 4) and prices (about 80): eleven decades, so
every curve was flat, the tick labels overlapped and were cut off on the left, and the growth
lines could not be drawn. The judgment fields sat at the top of the page while the values they
need sat far below. Nothing on the page said what a field meant. He approved every point below.

The chart now shows sales in millions, as the NAIC form does, on an axis fitted to the values
drawn, with "One axis" or "Separate axes" as each member chooses. Each judgment shows the values
the form uses for it, in a panel that stays in view beside the chart and the table. Every field
and parameter has a help bubble. The flaky split test of the watchlist waits on the right signal.

## Requirements

### Growth chart

- **E03-REQ-144 — Sales in millions:** The growth chart, its axis title, its legend, its table of values and the PDF shall show sales in millions and say "millions"; the stored values, the figures grid where members type and every calculation shall keep full units.
- **E03-REQ-145 — Fitted axis:** Each axis of the growth chart shall cover the values it draws over the ten-year window and the horizon (history, growth lines, guide fan), from the 1-2-5 tick at or below the lowest to the 1-2-5 tick at or above the highest.
- **E03-REQ-146 — Ticks without overlap:** The ticks of each axis shall be the NAIC 1, 2 and 5 of each decade; a label that would come closer than the minimum vertical gap to a label kept shall be left out, and no label shall be cut off.
- **E03-REQ-147 — One axis or separate axes:** A member shall choose "One axis" or "Separate axes" beside the chart; with separate axes, sales shall be on the left axis and the per-share values (earnings per share, prices) on the right axis, each fitted; the choice shall be saved for that member and apply to the page and the PDF.
- **E03-REQ-148 — Equal slopes:** Both axes shall give a decade the same height, so that equal slopes mean equal growth on either axis, and the chart's explanation shall say so.
- **E03-REQ-149 — Lines on their axis:** The sales growth line shall move on the sales axis, and the earnings growth line and the 5–30 % guide fan on the per-share axis; dragging and the arrow keys shall work on either axis.
- **E03-REQ-150 — Year labels:** The year labels of the x axis shall never overlap; when the years are too close, every second (or third) year shall be labelled.
- **E03-REQ-151 — Series labels:** No text naming a series ("Sales", "EPS", "Proposed") shall overlap a curve or another label; the series shall be named in the legend and the axis titles.
- **E03-REQ-152 — Caption and spacing:** The caption of the chart's table for screen readers shall not show on screen, and the chart, its legend, its hint, the fields and the sections shall follow one vertical rhythm, at desktop width and at 390 px.

### Judgments beside their values

- **E03-REQ-153 — Reference values:** Each judgment shall show beside it the values the NAIC form uses for it, from the server: for a projected growth, the historical growth of its line, the latest value and the value the growth shown gives at the horizon; for the estimated high and low EPS, the latest EPS, the projected EPS at the horizon and the trailing EPS; for the average high and low P/E, the average of section 3 and the five yearly values it uses; for the forecast low price, the value each option (a)–(d) gives; for the recent severe low, the yearly low prices of section 3 and the value of option (c); for the present dividend, the yearly dividends of section 3 and the value of option (d).
- **E03-REQ-154 — One place:** At desktop width, the judgments panel shall stay in view beside the chart and the table while the page scrolls.
- **E03-REQ-155 — Phone:** Below 640 px, the judgments and their reference values shall read as a list under the verdict bar, without horizontal scrolling at 390 px.

### Help

- **E03-REQ-156 — Help texts:** Every judgment, every yearly figure and the axis choice shall have a help text in English and French that says what it is, how the NAIC method uses it and a typical range when the method gives one, in neutral words that never advise.
- **E03-REQ-157 — Help control:** A "?" control beside each label shall open its help on hover, focus, click or touch; Escape shall close it without moving the focus (WCAG 1.4.13); the help shall be linked to its control by `aria-describedby` and announced as a disclosure.

### Leftover

- **E03-REQ-158 — Split test:** The browser test of the splits shall pass every time: after a rejection on the watchlist, it shall wait for the list read again, not for the message said first.

## Invariants & Boundaries

- Binding invariants: `INV-1` (a reference value or a help never sets a judgment), `INV-5` (every figure shown comes from the server; the page only places and formats), `INV-8` (neutral wording, EN and FR).
- Not here: the P/E chart's scale (its axis is linear); the calculations; the verdict; the ten-year window (story 10).
- Must not change: the epic-1 reference cases; stored values and calculations (sales stay in full units); the frozen verdict format.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-144 | Constructed security with sales about 9e10 | Chart ticks and the chart's table in millions, "millions" in axis title, legend, table header and PDF; stored sales and the grid unchanged | Unit test (chart); automated test (services JSON keeps full units); report test; browser test |
| E03-REQ-145 | Sales 8e10–9.5e10, EPS 3–4.5, prices 60–110 | Each axis from the 1-2-5 tick below to the one above; curves use more than half the plot height | Unit test (domain); browser test (bounding boxes) |
| E03-REQ-146 | The same, one axis | No two tick labels closer than the gap; none left of the SVG | Unit test (thinning); browser test (bounding boxes) |
| E03-REQ-147 | Choose "Separate axes", reload; PDF | Choice kept for that member, not for another; PDF draws two graduated axes | Automated test (services, http); browser test; report test |
| E03-REQ-148 | Separate axes | Same pixels per decade on both axes; the explanation says equal slopes are equal growth | Unit test; catalogue test |
| E03-REQ-149 | Separate axes, drag the EPS line, arrow key | The field and the preview follow on the right axis | Browser test |
| E03-REQ-150 | 15 axis years at 390 px and at desktop | No two year labels overlap | Browser test (bounding boxes); unit test |
| E03-REQ-151 | The constructed study | No series label inside the plot; legend names each series | Browser test |
| E03-REQ-152 | Desktop and 390 px | The caption box has no size on screen; gaps between blocks on one scale | Browser test |
| E03-REQ-153 | A study with every value | Each judgment shows its reference values, matching the server's figures | Automated test (services JSON); browser test |
| E03-REQ-154 | Desktop, scroll to the table | The judgments panel stays in the viewport | Browser test |
| E03-REQ-155 | 390 px | Judgments and reference values readable, no horizontal scroll | Browser test |
| E03-REQ-156 | Every help key | Present in EN and FR, wording check passes | Catalogue test |
| E03-REQ-157 | Tab to a "?", Escape; hover; click | Help shown, described by; Escape hides it, focus stays | Browser test with axe |
| E03-REQ-158 | The splits test | Waits for one waiting split before reading its text | Browser test (CI) |

Verify: The owner opens the study of NESN.SW: the chart's curves fill its height with readable ticks, sales in millions; he switches to separate axes and drags the EPS line on the right axis; beside each judgment he reads the values it needs while the chart stays in view; a "?" beside each field explains it and Escape closes it.

## References

- parent — _bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md
- source — owner's trial of 0.1.0-rc.2 on NESN.SW, 2026-12-21; owner decisions
- design — _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 1, 3 (Phone), 4 (Facts and judgments) and 6
- method — docs/method/ssg-method-spec-v1.md (§1, §3, §4, §5)
- predecessor — story 10, trusted figures and the ten-year window (PR #337)
- CI — run 50774199945, the splits test on main

## Notes

- Decision: 2026-12-21, owner: sales are shown in millions, as on the NAIC form; display only.
- Decision: 2026-12-21, owner: a member chooses one axis or separate axes (sales left, per-share values right), saved per member; equal slopes stay equal growth on each axis.
- Decision: 2026-12-21, owner: each judgment shows the values the NAIC form uses for it; help bubbles on every field and parameter, EN and FR, neutral.
- Decision: 2026-12-21, lead: the default is "One axis", the NAIC form's single grid; with sales in millions and a fitted axis it reads on NESN.SW.
- Decision: 2026-12-21, lead: the PDF follows the member's axis choice; this settles the deferred owner item on the PDF chart's scales (one graduated EPS axis, unlabelled sales and price scales).
