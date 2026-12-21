---
id: 10
type: story
title: "A study trusts EODHD figures and asks only about suspicious ones, over the last ten years"
parent: epic-shared-studies
covers: [E03-REQ-123, E03-REQ-124, E03-REQ-125, E03-REQ-126, E03-REQ-127, E03-REQ-128, E03-REQ-129, E03-REQ-130, E03-REQ-131, E03-REQ-132, E03-REQ-133, E03-REQ-134, E03-REQ-135, E03-REQ-136, E03-REQ-137, E03-REQ-138, E03-REQ-139, E03-REQ-140, E03-REQ-141, E03-REQ-142, E03-REQ-143]
invariants: [INV-1, INV-4, INV-8]
sources: ["owner's trial of 0.1.0-rc.2 on NESN.SW, 2026-12-21; owner decisions"]
context: [_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, docs/method/ssg-method-spec-v1.md]
after: [9]
hitl: false
risk: high
---

# A study trusts EODHD figures and asks only about suspicious ones, over the last ten years

## Description

The owner tried 0.1.0-rc.2 on NESN.SW. The study showed every year from 1987, although the
statements start in 1998, and "Before validating" said "Unchecked figures: 112", leading to a
table where nothing said what to do. The owner pays for EODHD so as not to check every figure by
hand: a study now trusts EODHD figures and asks a member only about the figures that automatic
plausibility checks find suspicious, one at a time, with the reason in words. The study and the
PDF show the last ten fiscal years, as the NAIC form does. A figure typed by hand is visible
everywhere, with its author. The two leftovers of the review of story 4.10 come first.

This story changes an epic-3 rule (E03-REQ-39 to 41, 93): see Notes.

## Requirements

### Ten years

- **E03-REQ-123 — Ten fiscal years:** The study page (table, chart, verdict inputs) and the PDF shall show the last 10 fiscal years, ending with the latest fiscal year that has sales or EPS, and shall offer no choice of the whole history.
- **E03-REQ-124 — No year before the statements:** The study page and the PDF shall show no year before the first fiscal year that has sales or EPS.
- **E03-REQ-125 — Gap year:** IF a year inside the window has no value, THEN the table shall show it as a row of missing figures and the chart shall leave a gap at that year.
- **E03-REQ-126 — Older data kept:** The server shall keep the facts older than the window stored and pinned to the study, and the comparison with a validation shall count them as before.
- **E03-REQ-127 — Calculations on the window:** The server shall calculate the trend lines, the averages of sections 2 and 3, the count of complete years and the verdict's year inputs from the years of the window only; an excluded year outside the window shall have no effect.

### Trusted figures

- **E03-REQ-128 — Trusted by default:** A figure without a tag that no check flags shall count as checked for the verdict and for validation, and the page shall not mark it as unchecked.
- **E03-REQ-129 — Suspicious figure:** The server shall flag a figure of the window as suspicious WHEN sales or EPS change by more than the threshold from the previous year that has the figure; WHEN EPS changes sign from that year; WHEN an interim period ending in that year does not add up to the year (sales and EPS); WHEN sales or EPS are missing between two years that have them; WHEN the yearly high is below the yearly low (the high is flagged).
- **E03-REQ-130 — Threshold:** The change threshold shall be one named constant, 50 %, the owner's starting value, stated in both manuals.
- **E03-REQ-131 — What blocks:** IF a suspicious figure has no tag, THEN the server shall refuse validation, and "Before validating" shall list "Suspicious figures: N"; a figure tagged "to review" or missing shall block as before; no "Unchecked figures" item shall exist.
- **E03-REQ-132 — Provisional verdict:** The verdict shall be provisional for a figure only WHILE that figure is suspicious without a tag, "to review" or missing.

### Check panel

- **E03-REQ-133 — Panel:** WHEN the lock holder chooses "Suspicious figures: N", the page shall open a check panel that shows one figure at a time: its name and year, its value in the member's number format with its source and date, the reason in words (for example "Sales 2009: −45 % from 2008"), its position ("2 of 3") and a sentence that says what to do.
- **E03-REQ-134 — Exact:** WHEN the lock holder chooses "Exact", the server shall tag the figure "validated", and the panel shall show the next suspicious figure, or say that none is left.
- **E03-REQ-135 — Correct:** WHEN the lock holder chooses "Correct", the panel shall open the typing of that figure; the value confirmed shall be stored as typed by that member.
- **E03-REQ-136 — Missing figure:** WHEN the lock holder chooses "Exact" on a missing figure, the server shall record the exclusion of that year as the member's judgment, and the panel shall say so before the choice.
- **E03-REQ-137 — Keyboard and reading:** The panel shall use the shared Button and its rules (story 4.10), take the focus on its heading when it opens, announce each new figure once, close with Escape and give the focus back to its item, in English and in French — not applicable on a phone, where studies are read only (E03-REQ-116); in the table, N shall move to the next suspicious or "to review" figure, and Space shall still check any figure.

### Figures typed by hand

- **E03-REQ-138 — Mark in the table:** The table shall mark a figure typed by hand with a word or an icon, never by colour alone; WHEN a member hovers, focuses or touches it, the page shall show who typed it, when, and the EODHD value it replaces.
- **E03-REQ-139 — Mark on the chart:** The chart shall draw a point typed by hand with a different shape, explained in the legend.
- **E03-REQ-140 — Mark in the PDF:** The PDF shall mark a figure typed by hand in the same way and name its author.
- **E03-REQ-141 — Summary line:** WHILE the window holds figures typed by hand, the study shall say at its top "N figures typed by hand: Sales 2019 (Anna), EPS 2020 (Guy)", each name a link to its figure.

### Tags and rights

- **E03-REQ-142 — Tags kept:** A figure tagged "validated" or "to review" shall keep that meaning, and the lock holder may still check any figure on purpose.
- **E03-REQ-143 — Rights:** IF a member without the lock or without the studies level asks to check or correct a figure, THEN the server shall refuse it and change nothing; the marks and the summary line shall show at every level.

## Invariants & Boundaries

- Binding invariants: `INV-1` (no automatic decision: a check flags, it never changes a figure or a tag), `INV-4` (older facts stay stored; nothing is deleted), `INV-8` (neutral wording, EN and FR).
- Not here (story B): chart scale, axes and spacing, judgments placed beside their values, help bubbles. GrowthChart changes only for the window and the typed-point shape.
- Must not change: the epic-1 reference cases (if the window changed one, the build stops and reports); the frozen verdict format; the order of the other blockers.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-123 | A constructed study with figures 1998–2025 and prices from 1987 | Years 2016–2025 in the JSON, the table, the chart series and the PDF annex | Automated test (services, report); browser test |
| E03-REQ-124 | Prices 1987–2025, sales and EPS from 2018 | First year 2018 | Automated test |
| E03-REQ-125 | 2021 without any value inside the window | A row 2021 with missing cells; the chart series has 2021 with no values | Automated test; unit test of the chart |
| E03-REQ-126 | The same study, validated then read | Pins unchanged; state "Validated" | Automated test |
| E03-REQ-127 | Usable years in 2005–2025 with an unchecked figure in 2008 | 2008 blocks nothing; the low-confidence count uses the window; excluded 2009 has no effect | Automated test |
| E03-REQ-128 | A fetched study with no suspicious figure | No blocker for figures; verdict not hatched for figures | Automated test; browser test |
| E03-REQ-129 | Sales −45 %; EPS +60 %; EPS sign change; interim `does_not_add_up`; a gap in EPS; high < low | Each flagged with its reason code and values | Unit tests of the checks; automated test |
| E03-REQ-130 | The constant and the manuals | `SUSPICIOUS_CHANGE_PCT = 50`; both manuals state 50 % | Review; unit test at 50 % and just above |
| E03-REQ-131 | One suspicious untagged; one to review | Blockers `suspicious` and `to_review`; no `unchecked`; validation refused | Automated test (services, http); browser test |
| E03-REQ-132 | The same study | Integrity reasons name the figures only for those cells | Automated test |
| E03-REQ-133 | "Suspicious figures: 3" chosen | Panel with name, year, value, source, date, reason, "1 of 3", what to do, EN and FR | Browser test; catalogue test |
| E03-REQ-134 | "Exact" | Figure tagged validated; "2 of 2" shown; at the end "No suspicious figure left" | Browser test; automated test |
| E03-REQ-135 | "Correct", type a value, Enter | Value stored as typed by the member | Browser test |
| E03-REQ-136 | Missing EPS 2021 between 2020 and 2022; "Exact" | Year 2021 excluded as the member's judgment | Automated test; browser test |
| E03-REQ-137 | Keyboard only; French | Focus on the heading (described by the reason), Escape back to the item, focus kept after the last « Exact »; N and Space work | Browser test with axe |
| E03-REQ-138 | A typed figure | Word mark and accessible name; tooltip with author, time and the EODHD value | Browser test |
| E03-REQ-139 | A typed EPS | A hollow circle (hollow square for sales, hollow bar for a price) and its legend entry | Unit test of the chart data; browser test |
| E03-REQ-140 | The PDF of a study with a typed figure | Mark and author in the annex | Automated test (report) |
| E03-REQ-141 | Two typed figures by two members | "2 figures typed by hand: Sales 2019 (Anna), EPS 2020 (Guy)", links focus each cell | Browser test |
| E03-REQ-142 | A ✓ figure; Space on a trusted figure | ✓ kept; Space tags it; clearing ✓ gives "to review" | Automated test; browser test |
| E03-REQ-143, levels | Read-only member; studies member without the lock | Check refused (403 / lock refusal); marks shown | Negative tests (services, http) |

Verify: The owner opens the study of NESN.SW and reads 10 years, none before 1998; reads "Suspicious figures: N" under "Before validating", opens the panel, reads "Sales 2009: −45 % from 2008" with "2 of 3", chooses "Exact" and reaches the next one; types a figure and finds it marked with his name in the table, on the chart, in the PDF and in the line at the top.

## References

- parent — _bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md
- source — owner's trial of 0.1.0-rc.2 on NESN.SW, 2026-12-21; owner decisions
- design — _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 4 (Facts and judgments, Validation)
- architecture — _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-4, AD-5, AD-6)
- method — docs/method/ssg-method-spec-v1.md (ten years, the last five usable years)
- review — the review of story 4.10 (PR #336): the watch of the watchlist, the count of starts in `updates.test.ts`

## Notes

- Decision: 2026-12-21, owner (changes E03-REQ-39 to 41 and 93): EODHD figures are trusted by default. They no longer need a member's check and no longer block validation; only suspicious figures do. The item "Unchecked figures: N" and the obligation to check each figure with Space are gone.
- Decision: 2026-12-21, owner: the study page and the PDF show the last 10 fiscal years, as the NAIC form does, with no "all history" choice; never a year before the first one with sales or EPS; a year without values inside the window stays visible as a gap; older data stays stored.
- Decision: 2026-12-21, owner: a figure typed by hand is visible everywhere (table, chart, PDF, a line at the top), with its author.
- Decision: 2026-12-21, owner: the change threshold starts at 50 %.
- Decision: 2026-12-21, lead: a figure typed by hand is trusted like an EODHD figure; the same checks apply to it.
- Decision: 2026-12-21, lead: EPS is not compared with net income over shares: the stored yearly EPS is already computed from them (AD-4), so the check could never fail.
- Decision: 2026-12-21, lead (amended by the review of PR #337): an interim period counts for the published fiscal year whose closing covers it (a year ending in June holds the autumn before), and a study reads the interim periods first seen by its revision: a run alone never makes a figure suspicious.
- Decision: 2026-12-21, lead: "Exact" on a missing figure excludes the year from the growth lines, the NAIC treatment of an abnormal year (Handbook p. 45, r1-naic), recorded as the member's judgment.
- Decision: 2026-12-21, lead: the year under way, which has its prices before its statements, follows the ten years as it is, without gap rows before it: it holds no sales or EPS and takes no part in a calculation, and its figures are typed in its row.
