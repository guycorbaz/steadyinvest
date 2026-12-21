---
title: "steadyinvest web: screens"
status: draft
date: 2026-12-17
author: Claude, on the owner's mandate of 2026-12-17 (owner reviews on return)
sources:
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-ux.md
  - _bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-ux.md
  - _bmad-output/initiative-steadyinvest/ux-design-specification/ux-design-specification.md
  - _bmad-output/initiative-steadyinvest/ux-entry-dialogs-refusals-cards/ux-entry-dialogs-refusals-cards.md
---

# steadyinvest web: screens

The owner asked for a short screen design before the shared studies epic. The owner was away, so Claude wrote it on the owner's mandate. Every point marked **[OWNER]** is a choice the owner should check first. The stories of epics 3 to 7 refer to this file.

## 1. What carries over from the desktop design

The owner validated these rules for the desktop application. They stay, adapted to the browser:

- **The study is the SSG form.** One page with the header and sections 1 to 5 from top to bottom, each one foldable, with a one-line summary when folded. Lettered columns, the visible grid and the semi-log chart stay. Fold state is kept per member and per study. A PDF shows every section.
  Built (story 3.9, 2026-12-18, lead decisions on the owner's mandate): « Download as PDF » at the top of the study, for every level (on a phone too since the review of 2026-12-18, section 8), in the reader's language and number format. The PDF holds the header, the verdict as the bar shows it (full colour only when validated and every input checked, else hatched « Provisional » with the reasons), the state, the open concerns (author, day, text as typed), sections 1 to 5, the judgments with who set each one, and the yearly figures with their tags (« ✓ » checked, « ? » to review). It uses the screen's own texts; the PDF-only ones are in `locales/*/report.ftl`. Days are UTC (deferred-work). The desktop comparison, review and quick-screen PDFs are gone with the desktop code they served. Since the review of 2026-12-18: a provisional verdict box is hatched on a left strip only, never behind its text; a changed study says « Validated by A on d1, latest revision by B on d2 »; each page's footer gives « Page x of y », the print day and the revision.
- **Sticky verdict bar** at the top of the study: zone, price and its date, upside/downside ratio, projected return.
- **Judgment lines** on the charts are dragged or typed. Both stay in step. Zones, ratio and verdict recalculate at once. The server calculates, and the page shows the result (AD-10). A drag sends at most one request at a time, and the last value wins.
- **The application never places a line for the member.** The least-squares default (owner decision) is shown as a **proposed** value: dotted, labelled « Proposed », with one action « Accept ». Validation refuses a study that still holds a proposed value (AD-6).
- **Colour budget.** Saturated colour is spent on the three zones only, with the Okabe-Ito hues: buy `#009E73`, hold `#E69F00` (lighter), sell `#D55E00` (deeper). Every other state uses shape, texture or text. No colour shows a sign.
- **Verdict integrity.** Full zone colour only when every input that the verdict uses is validated and not stale. Otherwise the verdict is hatched and says the date of its data.
- **Tri-state cell tag:** none, `?` (to review) and `✓` (validated). A `✓` cell is protected: clearing the `✓` turns it back into `?`.
- **Messages:** a refusal says what happened and what the member can do, in neutral words. One alert line in the header for errors that concern the whole page, as epic 2 does.
- **`∞`** for an upside/downside ratio without downside, and `—` for an unknown one. Dates and times of recorded events are shown in the member's local time.

## 2. Theme

**[OWNER]** The desktop design chose a dark theme by default. The web pages of epic 2 are light. The web version keeps the light theme for 1.0 and adds a dark theme as a member's choice later. The zone hues stay the same in both, with the fill opacity of the light theme (15–18 % with a full-colour edge).

## 3. Navigation and screens of 1.0

A top bar, as in epic 2: **Home · Studies · Watchlist · Portfolio**, then the administrator's pages, then the member's own account, the language and « Sign out ».
Built (review of 2026-12-18): the administrator's pages (Accounts, E-mail, Backups, Data provider) sit under one « Administration » disclosure in the bar (a button with `aria-expanded`; Tab moves through its links, Escape closes it and gives the focus back), so that the bar holds on one line in French at 1280 px.


| Screen | Epic | Content |
| --- | --- | --- |
| Sign-in, setup, own password | 2 (built) | — |
| Accounts, E-mail, Backups | 2 (built) | Administrators only |
| **Data provider** | 3, 4 | Administrators: EODHD key (typed, never shown again, kept outside the database; epic 3), update time and last runs (epic 4) |
| **Studies** | 3 | List: company, ticker, study state (section 4), zone, position in the forecast range, upside/downside, judged EPS growth, projected total return, price date, last validation, who edits (« Edited by »), notes count; every column sortable (story 3.13) |
| **Study** | 3 | The SSG form (section 4 below) |
| **Watchlist** | 3 | Securities followed without a study yet, and studied ones not held. A quick look per security: price, its date, zone of the last validation |
| **Home** | 6 | Events not yet marked as seen by this member (section 4, Reviews) |
| **Portfolio** | 5 | Holdings (quantity, cost, value, weight, zone, stop) and cash per bank label; buy, sell, dividend, deposit, withdrawal, fee; correction by reversal |
| **My account** | 2 (built), 3, 6 | Password, language, number format (epic 3); e-mail digest: daily (default), weekly or none (epic 6) |
| **Glossary** | 3 (story 12) | Every term of a study in one to three plain sentences, in the member's language, one anchor per term (`/glossary#pe`); linked from the studies list, the study and each help bubble, not from the top bar |

The AI keys and Proposals screens come in 1.1 (section 7). Owner, 2026-12-21: they enter 1.0, without portfolio access: « Agent keys » under « Administration », and « Proposals » in the top bar for every member (epic-local-ai-agents).

Built (story 3.12, owner's request after rc.3, 2026-12-21): a « Glossary » link stands beside the title of the studies list and at the top of a study, beside « Download as PDF »; each help bubble ends with a « Glossary » link to its own term. The page `/glossary`, open to every signed-in member and in the member's language, gives the list of terms at the top (each a link to its anchor) and then each term under its own heading, one to three plain sentences; the anchor is the term's id (`/glossary#pe`), and the heading of the term reached takes the focus. It is not in the top bar, which holds on one line in French at 1280 px.

Built (epic 4, story 1, 2026-12-20): « Data provider » also holds the daily call budget with the calls used today (the day of EODHD, in universal time), « Update now » and the last 30 runs: start, end, kind, securities updated, securities not updated with their causes, calls. « Update now » stays enabled during a run, so that another window reads the refusal « A run is going ».
Built (epic 4, story 3, 2026-12-20): « Scheduled update » on « Data provider » says « Off » until « Turn on » proposes 06:00 and Europe/Zurich; once saved it shows « Every day at 06:00, time zone Europe/Zurich. » and « Next update: 21.12.2026 at 06:00. », in that zone, with « Turn off ». The run log names such a run « scheduled ».
Built (epic 4, story 9, 2026-12-20): each line and card of the watchlist has « Update » for the studies level; an administrator also ticks lines (a box on each line or card) and chooses « Update the selection » above the list, disabled while nothing is ticked. « Update » waits up to 25 seconds and says « NESN.SW is updated. », the cause that kept it from being updated, or that the update goes on; « Update the selection » said at first that the update had started and that « Data provider » showed its result (story 10 makes the watchlist follow it, below). « Refresh price » in a study is the same update of its security. The run log names the kinds « all securities », « selection », « one security » and « scheduled ». Read-only members see no button and no box.
Built (epic 4, story 5, 2026-12-21): « Exchange rates to CHF » on « Data provider » lists each currency in use other than CHF with its latest rate (« CHF for one unit ») and the date of its session, or « No rate stored yet »; without such a currency it says so in one sentence. The run log gains « Sessions brought » (« 15.01.2027 to 19.01.2027 »), and a rate not read is listed under « Not updated » as « Rate EUR to CHF, <cause> ». The estimated length counts one request per currency in use and says so.
Built (epic 4, story 6, 2026-12-21): « Statements of the companies » on « Data provider » chooses « Once a week » (default) or « At every update ». A study with new data waiting shows above its verdict bar « 2026 results are available. Your judgments are unchanged. », or « Revised figures are available. Your judgments are unchanged. » for restated figures alone, with « Review », which lists each waiting value beside the value in use (read only; applying comes with story 7). The studies list (beside the state) and the watchlist (beside the zone), rows and cards, mark it « New data waiting ». The log of the runs names failed statements « Statements, <cause>: <symbols> ».
Built (epic 4, story 7, 2026-12-21): under « Edit », each line of « Review » has « Apply » and « Decline » (wide screen; the lines stay for reading on a phone and for other members); the focus goes to the next line, and once none is left to the band « New data under review. Confirm or change each judgment marked below; until then the verdict stays on the earlier figures. ». Each judgment that the verdict uses is then marked « To confirm or change » or « Confirmed or changed », with « Confirm » (not on an empty judgment) and « Change », which focuses its field. The verdict is hatched with « new data under review » until the last one; « Before validating » lists « Review of new data »; the band of the validation names « 2026 results wait » or « revised figures wait ». The history says « Value applied: Sales 2026 », « Value declined: … », « Judgment confirmed: … ». While a split waits, « Apply » and « Decline » are disabled with « A split of this security awaits a decision… » beside them. The marks show only once no line waits; after « Confirm » the focus goes to the next one, after the last to the verdict; « Review of new data » in « Before validating » leads to « Review », then to the first « Confirm » (review of PR #334).
Built (epic 4, story 2, 2026-12-20): « Split 2:1 of 16.03.2027 awaiting a decision. Price alerts suspended. » stands on the line or card of the watchlist, in a box under the verdict bar of the study, and in a list of « Data provider » whose link leads to the study, or to the watchlist without one. « Reject » is on the first two, for the studies level, hidden on a phone; a dialog asks first, as nothing takes a rejection back. It needs no lock: it changes no study. The dialog says that it is only for an entry that is not a split of these shares; nothing closes it while the answer is awaited, and the focus then goes to the message. An entry that EODHD no longer lists says so and can be rejected too, unless the yearly highs and lows use it: it then shows no button and says that it cannot be rejected, until story 8 lets a member keep it (lead, 2026-12-20). The list of « Data provider » is titled « Splits announced or awaiting a decision »; a future one says « announced », without a button and without a hatch. An open study learns of a change within 5 seconds. The verdict is hatched with the split as its first reason, on the PDF too; the split is the first item of « Before validating ».

Members with read-only access see the same screens without action buttons. A button that a level never has is hidden. A button blocked only for now (a study locked by someone else) is shown disabled, with the reason beside it (r1-ux §5).

Built (epic 4, story 10, owner's trial of 0.1.0-rc.2, 2026-12-21): one button style app-wide, outlined or filled, with a pointer, a darker shade on hover and a pressed look. A button that cannot act now is grey (`aria-disabled`, not-allowed cursor), with its reason written beside it, for example « Tick at least one security » or « An update is in progress », and a choice of it does nothing; a working one reads « Update in progress… » and does nothing on a second choice. Answers stand under the button that asked. The watchlist follows the update of a selection, or of all securities (« Update all securities », administrators only), until its end and says « 3 securities updated. » or « Stopped: daily budget reached. »; its buttons wait for an update started elsewhere. An update asked by hand when the day's budget is spent is refused at once, under its button, with the count. The message « The backup is made. » holds the link of that backup.

**Phone (narrow screen):** Home, the lists as cards, a study's summary (verdict bar, judgments, notes) and « Add a note ». No grid entry, no line dragging, no trade entry.
Built (story 3.13, owner's decisions 2026-12-21 after rc.3): for a validated study the list reads the latest validation at the latest known price — its judgments and the facts it pinned, through confirmed splits, never a later draft edit nor waiting data — and shows the zone, the position in the forecast range, the upside/downside ratio and the projected total return (§5) from that one server computation, beside the judged EPS growth of the validation and the date of the price; the stored validation keeps its own price. A study never validated shows « — ». The position is a small bar cut 25 / 50 / 25 % into the buy, hold and sell zones, with a marker at the price and words beside it (« 28,0 % de la fourchette · Zone de conservation »), one image for a screen reader named by the same words; above the forecast high price the marker is held at the right end (« Au-dessus du prix haut prévu »), below the forecast low price at the left end with an arrow outside the bar (« Sous le prix bas prévu »; the help says the method reads the forecast as to review, Handbook p. 52). Every header holds a sort button (the shared Button) and `aria-sort`; the default order is the projected total return, highest first, rows without a value last in either direction; texts sort in the member's language; the last order is kept in the browser session (`sessionStorage`, not the URL). A stale price (E04-REQ-50) writes « (périmé) » beside the date and « provisoire » beside the zone and the position, and puts a clock button before the company name whose name and tooltip (hover and focus, Escape closes it) say « Cours du 30.11.2026, périmé : zone provisoire » (without « zone provisoire » for a draft); no row is coloured (owner, for colour-blind members). « En cours de saisie » is now « Modifiée par » / « Edited by ». The zone, position, ratio, EPS growth, total return, price date and editor columns each have a « ? » help linked to a glossary term (new terms: position in the forecast range, price date and stale price, edit hand). The study page shows the same reading on its verdict bar, under the state line: « Avec les jugements validés, au cours du … : zone · hausse/baisse · rendement total » with the same bar. The cards of a phone show the same values in the same order.

Built (review of 2026-12-18): below 640 px the studies list and the watchlist show each line as a card (studies: company and ticker, state, zone, upside/downside, last validation, who edits, notes; watchlist: symbol and company, price with its date, zone of the last validation); « New study » and the watchlist's fetch form are hidden there (a phone reads and adds notes); « Download as PDF » stays. Dates of the lists are written `dd.mm.yyyy` (`dd.mm.yyyy HH:MM` for a moment).

## 4. The study page

### Creating a study

- « New study » asks for a ticker with its exchange suffix (`NESN.SW`, `AAPL.US`). The page shows the company name, the exchange, the quote currency and the statement currency before the fetch, from one provider request.
- If a study of that security exists, the page opens it instead of creating a second one.
- A study can also start empty, for figures typed by hand.
- A failed fetch says why (unknown ticker, no key, provider refused, network) and keeps the ticker. A partial fetch creates the study, and each missing cell shows as missing.

### States of a study

| State | Meaning | Verdict bar | List |
| --- | --- | --- | --- |
| **Draft** | Never validated | Hatched verdict, « Provisional » | « Draft » |
| **Validated** | Unchanged since its validation | Full zone colour, « Validated by Marie on 02.11.2026 » | Date of validation |
| **Changed since validation** | A judgment or a fact accepted after the validation | Hatched verdict, « Provisional », and below it « Validated by Marie on 02.11.2026, latest revision by Paul on 05.11.2026 » (review of 2026-12-18) | « Changed » |
| **New data waiting** | Added to one of the three above (epic 4) | A band above the bar | A mark beside the state |

Full zone colour needs also that every input used by the verdict is `✓` and not stale. Otherwise the verdict is hatched and says « Provisional » in text, never by colour alone.

### Reading and editing

- A study opens **for reading**. « Edit » takes the lock for this member (AD-8).
- Others then see a band that fits their access level: « Marie has been editing this study since 14:05. You can read it and add a note. » (studies level) or « … You can read it. » (read-only). The disabled « Edit » takes this band as its description. Since story 10 of epic 4 (owner's trial of 0.1.0-rc.2), it also says « Marie is editing this study » beside it, which overrides « the holder is not named a second time » of the review of 2026-12-18: every inactive button says why beside it.
- **Confirmed entry:** Enter, Tab or leaving the field confirms and saves it at once. Escape gives back the previous value. A status line says « Saving… », « Saved at 14:07 » or « Not saved — Retry ». A value that was not saved stays in its field.
- **Input** means a confirmed entry, a key typed in a field, or a line dragged. Clicks and scrolling are not input.
- Two minutes before the 15 minutes without input, a band says « Editing ends at 14:20 » with « Keep editing ». Built as a warning (review of 2026-12-18): error border and tint, « ⚠ Attention: » in text, and a countdown « (in 1 min 40 s) » that screen readers do not hear each second. At 14:20: « Editing ended at 14:20 after 15 minutes without input. Confirmed entries are saved. » Then « Edit again », or the name of the member who took the lock since. A field that was not confirmed stays visible, so it can be copied.
- When the session ends or the network fails, the page keeps the open field and says so. Nothing is saved without the lock.
- The same member in a second tab sees: « You are editing this study in another tab. » with « Edit here », which moves the lock.
- An administrator may end someone else's lock. The page shows the holder's last input time and asks for confirmation. The former holder's page says who ended it. **[OWNER]** r1-ux proposed that any studies member may take over a lock idle for some minutes. The 15-minute release makes it less needed: not built unless the owner asks.
- Open study pages ask the server for the lock and version every 5 seconds, and stop asking while the tab is hidden.
- A reader never sees values change under their eyes. When a newer version exists, a band says « Marie saved changes — Show them ». Focus never moves for a band.
- Undo works inside one editing session, on that member's own entries only. It never brings back an older automatic price (r1-ux §12 q1).

### Facts and judgments

- **Facts** (statements, price, shares) come from EODHD or are typed. Each cell carries a small visible mark of its source (provider, typed). Click, tap or Enter on a cell opens a details panel: source, date, author, earlier values.
- Fetched and typed cells start untagged. ~~An untagged cell is tinted grey-blue with a dotted underline … Space sets `✓`.~~ Replaced by the owner's decision of 2026-12-21 (story 3.10): a figure without a tag is **trusted**, EODHD or typed, unless an automatic plausibility check flags it as **suspicious**: sales or EPS changing by more than 50 % from the previous year with the figure (one constant, `SUSPICIOUS_CHANGE_PCT`), EPS changing sign, interim periods that do not add up to the year, sales or EPS missing between two years that have them, a yearly high below the low. Only a suspicious figure without a tag is marked in the table (« ! » with its reason in words for a screen reader) and blocks validation. « Before validating » lists « Suspicious figures: N »; the item opens a **check panel** that shows one figure at a time: name and year, value in the member's format with source and date, the reason (« Sales 2009: −45 % from 2008 »), the position (« 2 of 3 ») and what to do, with « Exact » (sets `✓`, then the next one) and « Correct » (opens its typing). On a missing figure « Exact » excludes the year from the lines, as the member's judgment. `N` moves to the next suspicious or `?` figure, and Space still sets `✓` on any figure. No action sets `✓` on many cells at once. Amended by the owner's decision of 2026-12-21 (story 3.13, E03-REQ-185): a value typed by a member counts as checked; no check flags it, so it never blocks validation nor needs « Exact », even when it still differs by more than 50 % from the year before, and it keeps its « ✎ ». « Correct » therefore always clears the figure, and the panel moves to the next one; only a suspicious EODHD value asks for « Exact » or a correction.
- A figure typed by hand is marked « ✎ » with the word « typed » for a screen reader; hover, focus or touch shows who typed it, when, and the EODHD value it replaces. Escape closes the tooltip, which is never cut by the scrolling table. The chart draws it as the hollow shape of its own series (hollow square for sales, hollow circle for EPS, hollow bar for a price), explained in the legend; the PDF marks it and names the author, and marks « ! » a suspicious figure not checked yet. A line at the top of the study lists them: « 2 figures typed by hand: Sales 2019 (Anna), EPS 2020 (Guy) », each a link to its figure; beyond five, « 12 figures typed by hand. See the list », the list behind the disclosure (story 3.10).
- **Ten years** (owner, 2026-12-21, story 3.10): the table, the charts, the verdict inputs and the PDF hold the last 10 fiscal years, ending with the latest one that has sales or EPS, never a year before the first one with sales or EPS; a year without values inside them stays a row of missing figures and a gap on the chart. There is no « all history » choice; older facts stay stored.
- **Judgments**: projected growth of sales and EPS, high and low P/E, the low-price method, excluded years, the rationale text. The details panel of a judgment shows its author, its date and the facts it started from.
- **One panel, beside the work** (owner's trial of 0.1.0-rc.2, story 3.11, 2026-12-21): from the `lg` width the judgments are a column right of the sections, sticky under the verdict bar and scrolling on its own when taller than the window; the page widens to 88rem there so that the chart and the tables keep their room. The panel comes first in the page's order, so from `lg` too the keyboard reaches the judgments before the sections. Below `lg` the panel comes before the sections; on a phone it is the reading list. It stays one panel, not a judgment in each section: one keyboard order, one target for « Before validating », the review marks and « Details », and nothing lost when a section is folded or hidden on a phone.
- **The values a judgment uses** stand under it, in grey, all from the server: historical growth, latest sales or EPS, the value five years ahead at the growth shown (« (proposed growth) » while proposed) for a projected growth; latest EPS, the five-year value and the trailing twelve months for an estimated EPS; the section 3 average and the P/E of each of its years for an average P/E; the low prices of those years and option (c) for the recent severe low; the dividends of those years and option (d) for the present dividend; the low of each option (a)–(d) for the forecast low option.
- **Help** (story 3.11): a « ? » beside each judgment, each yearly-figure column and the chart-axes choice; it opens on hover, focus, click or touch, stays while hovered, closes with Escape or a touch elsewhere (WCAG 1.4.13), is the `aria-describedby` of its button (`role="tooltip"`, kept in the DOM) and is placed fixed like the typed-figure tooltip of story 3.10. Text: what it is, how the NAIC method uses it, a usual range when one exists; neutral, never advice.
- **Plain words** (owner's request after rc.3, story 3.12, 2026-12-21): each help text first says in plain words what the value is and spells out every abbreviation in the sentence of its first use (« Le C/B (cours ÷ bénéfice par action) indique combien d'années de bénéfice coûte une action. »), then how the NAIC method uses it, in at most four sentences; the « ? » of the year to add has one too. The bubble is a group that holds the tooltip (still the `aria-describedby` of its « ? ») and a « Glossary » link to its term; Tab from the « ? » reaches the link, the bubble stays open while the focus is inside it, and Escape there closes it and gives the focus back to the « ? ». The abbreviations of headers, legends, the rows and summaries of sections 1 to 5 and the charts (EPS/BPA, P/E/C/B, Div., NAIC, options (a)–(d)) are `<abbr title>` with their full form, followed, at their first occurrence in each section only and never in a table header or the P/E chart, by the full form in hidden words for screen readers (not for the options, named in words right after); the title stays on every one for the pointer, as NVDA and VoiceOver do not read it and JAWS only with « expand abbreviations » on; they take no focus, the « ? » and the glossary give the full form to the keyboard. An SVG axis title carries the full forms in the `<title>` of its group. Field labels and accessible names of figures and controls keep the short form. The tables keep « C/B », as on the French NAIC form; the glossary says « C/B, aussi appelé PER ».
- **The rule shown to members:** « Updates change the facts, never your judgments. »
- **New facts** (a new fiscal year, a restated figure) are **parked** (epic 4). A neutral band says « 2026 results are available. Your judgments are unchanged. », with « Review ». Review shows old and new values side by side, one line per value. Each line is applied or declined. Then each judgment shows « Confirm » or « Change ». **The verdict stays on the confirmed result (AD-5), hatched, until each judgment is confirmed or changed.** Epic 3 shows facts fetched on demand only.
- The price and trailing earnings follow the market without parking. The verdict bar says « Price of 15.12.2026 ».

### Proposed projection

- The least-squares default appears beside the growth judgments as « Proposed: 8.4 % a year », dotted on the chart.
- Beside it, in text and never blocking (owner decisions): « Above 20 % a year » when the proposed growth exceeds 20 %, and « Earnings too irregular for a line (spread 31 %) » when the typical spread exceeds 25 %.
- « Accept » takes the proposed value as the member's judgment. Typing a value or dragging the line does the same with the member's value. Either way the judgment then belongs to that member.
- « Accept » stores the value as shown, with one decimal; the server calculates it again and the page sends only which growth is accepted (story 3.5, 2026-12-18). A growth judged this way makes the high estimate a member's input: the verdict can be in full colour.
- A verdict that misses an input is shown hatched with « Provisional » too, and the bar names what it rests on: suspicious figures (story 3.10), a proposed value, a price older than 7 days, an input missing, fewer than 5 complete years (story 3.5).

- The charts (story 3.6, 2026-12-18): section 1 is the semi-log chart of sales, EPS and the price range of each year, each growth dashed from the latest point of its line to five years after the latest complete year, dotted « Proposed » while not judged, with a 5–30 % guide fan; section 3 draws the high and low P/E by year with their averages and the judged P/E as lines. An unset P/E line starts at the average, hollow, « not set ». Lines move by 0.1 (growth % a year, P/E).
- **Fitted axes** (story 3.11): the chart shows sales in millions (axis title, legend, table, PDF; never the grid or the calculations). Each axis runs from the 1-2-5 tick at or below the lowest value drawn over the ten years (series, projections, fan ends) to the tick at or above the highest; a tick label closer than its text height to the one kept before it is dropped, year labels thin out to every second year or more when they would touch, and no series is named inside the plot (the legend does). « Chart axes: One axis | Separate axes » is kept per member (default One axis, as on the paper form) and followed by the PDF: separate puts sales on the left and EPS, prices and the fan on the right, each fitted, both widened to the same number of decades so that a decade has the same height and equal slopes stay equal growth; the hint under the title says so. The growth lines drag along their own axis.
- While a line moves, the server previews each position without storing it, one request at a time; the value is stored once, by the ordinary entry, when the line is released, when the arrow keys rest (0.8 s) or when the line loses the focus (story 3.6).

### Validation

- In edit mode, a panel beside « Validate », titled « Before validating (5): », lists what still blocks it, one item a line (review of 2026-12-18: the disabled « Validate » is a grey outline with readable text; a proposed high estimate reads « Proposed value used: Projected earnings per share growth (gives Estimated high earnings per share) » and leads to that growth; a place reached from the panel scrolls clear of the sticky verdict bar), for example « 3 cells to review · 1 proposed value · rationale empty ». Each item leads to its place. « Validate » stays disabled until the list is empty.
- « Validate » records the verdict with the name of the validator and the date.
- Story 3.13 (E03-REQ-183): under the state line, the verdict bar reads the latest validation at the latest known price — zone, position in the forecast range, upside/downside, projected total return, « provisoire » when the price is stale or a split waits — from the computation of the studies list, so that both agree; the record keeps its own price, which the comparison shows.
- A later difference with the validated verdict shows a band only when the zone, a criterion, the method version or parked data changed (r1-ux §7). Small numeric differences stay behind « Compare with the validation ».
- What blocks (story 3.7, 2026-12-18; story 3.10, 2026-12-21): a suspicious figure without a tag, a figure to review, or a figure the verdict uses missing; a value proposed by the line that the verdict uses (a proposal beside a growth that the verdict does not use does not block); an empty judgment that the verdict uses, the input of the chosen forecast-low option included; an empty rationale; a missing price or one older than 7 days, with « Refresh price » beside it; fewer than 5 complete years (the engine gives no full verdict then); a figure typed in a currency that the study no longer uses, to be typed again. The panel counts the figures of each kind and leads to the first.
- « Changed since validation » (story 3.7): the judgments, the rationale or the facts the study uses differ from those of the latest validation; going back to the validated values makes it « Validated » again. The validation is a revision; « Undo » never takes it back.
- Colour (story 3.7, lead decision on the owner's mandate, 2026-12-18): as the table « States of a study » says, the bar has the full colour of its zone only when the study is validated and every input it uses is checked and fresh; a draft and a study changed since its validation are hatched, with « Provisional » and why in text (« not validated » for a draft; since the review of 2026-12-18 a changed study is said by its state line, « Validated by A on d1, latest revision by B on d2 »). Who validated it and when is said below the bar.
- The band names the zone, each of the four criteria and the method version (parked data: epic 4). Review of 2026-12-18: the integrity line no longer repeats « changed since the validation »; the state line and the band say it; the header's state is a filled tag, not a bordered one that looks like a button. Section 4 states the four criteria; the comparison is a table of every validated figure beside its present value, with « differs » or « same » in text.

### Notes

- Any member with the studies level adds a note **without the lock**. A note shows its author and its date and is never edited. « Correct » writes a new note that names the earlier one (INV-4).
- A note may be marked **« Concern »** (« Réserve »). A concern stays beside the verdict until its author withdraws it. It never blocks validation. Withdrawing adds a record; nothing is deleted.
- One study holds one set of judgments. Members' judgments are never averaged.
- Built (story 3.8, 2026-12-18, lead decisions on the owner's mandate): « Correct » is offered on one's own note only, once (a corrected note is corrected by the newest one); correcting an open concern withdraws it with a record, and the correction carries its own « Concern » choice. An administrator withdraws a concern only when its author's account is closed. A note is plain text of 1 to 4000 characters, line breaks kept. The open concerns stand in a box right under the verdict bar, each linking to its note. The list of studies counts every note, corrections included (« 0 » when none). Notes reach an open page when it reads the study again (its own entries, « Show them », a reload); they are not pushed to it.

### Reviews

- « Record a review » on a study writes who, when, and one outcome: « No change », « Judgments changed », or « Study to redo », with an optional text. This clears « due for review » for the quarter (epic 6).
- Home (epic 6) lists events that the member has not marked as seen. « Seen » is per member and per event. An event links to its study or position, and its study can record a review from there.

### History

A « History » panel lists the revisions (review of 2026-12-18: checks made in a row by one member are one line, « 42 checks by Anna », whose button opens them; a « Show » choice keeps all, judgments, notes or validations; a validation line is bold with a dark left edge; an opened revision takes the focus and scrolls into view): who, when, what changed (judgment, fact accepted, validation, note, review). Opening an old revision shows it for reading, with its verdict. Each judgment there offers « Copy this value » for use in editing.

Built (story 3.8, 2026-12-18): the panel is folded at the end of the study and read when opened; the newest change comes first, and a revision, a note, a correction and a withdrawn concern are each a line. An old revision shows its judgments, its rationale and its verdict, calculated with the facts known at its time (its price, stale or not against its own date) and the validation in force then. « Copy this value » (lock holder only) puts the value in the field of the judgment, unsaved, for the eight numeric judgments and the rationale; the forecast-low option and the excluded years are shown for reading.

**Phone (story 3.8):** below 640 px, a study keeps its name, the verdict bar with the open concerns (each wrapped in full, review of 2026-12-18), the judgments and the notes with « Add a note », and « Download as PDF »; the header details, « Edit », the lock bands, the comparison, sections 1 to 5 and the history are hidden.

## 5. Words

- **Zones.** The Handbook calls the zones « Buy », « Hold » and « Sell » (25/50/25, owner decision). The screens show them as zone names, « buy zone », never as advice: « The price is in the buy zone of the study validated on … », not « Buy ». French: « zone d'achat », « zone de conservation », « zone de vente ».
- **Below the forecast low:** the verdict bar says « Forecast to review » in place of a zone name, without a favourable mark (owner decision).
- **Above the forecast high:** the verdict bar says « Above the forecast high » in place of a zone name, as a signal (owner decision).
- « Trailing stop » / « seuil suiveur », never « stop » alone in French.
- « Concern » / « Réserve » for a note that holds a reservation.
- Every text is in the catalogue, in both languages, and the wording test applies (E02-REQ-13).
- Risk management texts say « Club rule, not part of the NAIC method » (owner decision).

## 6. Numbers, dates and accessibility

- **Number format** is a setting of My account, separate from the language: `1'234.56` (default) **[OWNER]**, `1,234.56` or `1 234,56`. Inputs accept both decimal separators.
- **Dates** use `dd.mm.yyyy`, times `HH:MM`, in the member's local time.
- Money shows its currency code. A statement currency different from the quote currency is named on the study header (AD-3).
- Every draggable line has a labelled number field; the arrow keys move a focused line by one step.
- Each chart has a table of its values for screen readers.
- `?` and `✓` have accessible names (« to review », « validated »).
- A recalculated verdict is announced politely once a drag ends, not during it.
- Text on the hold zone fill is dark ink, so the light amber keeps a sufficient contrast.

## 7. What this document leaves to later

- **1.1:** AI keys (administrators create and revoke a key and set its portfolio access: none, weights only, full) and Proposals (candidates and proposed judgments, each with « Accept » or « Reject »). Owner decision: AI access comes in 1.1.
  Owner, 2026-12-21: replaced. « Agent keys » and « Proposals » enter 1.0 without portfolio access (epic-local-ai-agents); the portfolio levels of a key wait for epic 5.
- **Not in 1.0** (owner decision): comparison, batch screening, diversification review, returns and the full PERT report.
- **Never planned:** meeting minutes, votes, live co-editing.

## 8. Reviews of this document

- 2026-12-17: independent UX review before epic 3; all 15 suggestions applied. The lock takeover by any member (section 4) is left to the owner.
- 2026-12-18: second review, on the built screens of epic 3 (screenshots at 1280 and 390 px); see « Built-screens review 2026-12-18 » below.

## Built-screens review 2026-12-18

An ergonomics review of the built epic-3 screens made 18 suggestions; the lead applied all of them (plan `tickets/epic-shared-studies/tickets/ux-pass-epic3-plan.md`), with one adjustment: an unchecked figure is shown by a tint and a dotted underline, never « ? ». In short: the proposed-value blocker names the judgment it leads to; the blocker panel has a counted title and one item a line; the lists are cards on a phone and the phone has no entry controls (PDF allowed); a concern wraps; a changed study says who validated it and who made its latest revision, once, in the bar and the PDF; the lock holder is named once; the lock-end band is a warning with a countdown; unchecked figures are tinted; the history groups checks, filters by kind and marks validations; places reached from the panel clear the sticky bar; the administrator's pages are under « Administration »; targets are at least 24 px (32 px on a phone); list dates are short; the create form names its two tickers apart and its blocks « From EODHD data » and « Empty study »; « EOD : chiffre fourni par EODHD » in French; the typed price sits on the line of « Refresh price »; the PDF hatches a strip only and its footer gives page, print day and revision. Three points went to the owner (`deferred-work.md`): the negative upside/downside ratio, the PDF chart scales, the French number-format default.
