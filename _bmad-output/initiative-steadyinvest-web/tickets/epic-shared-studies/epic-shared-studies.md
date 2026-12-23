---
type: epic
title: "Members study stocks together"
parent: "initiative-steadyinvest-web"
covers: [CAP-3]
okrs: []
invariants: [INV-1, INV-2, INV-3, INV-4, INV-5, INV-8, INV-9, INV-13]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
refined: true
risk: high
---

# Members study stocks together

## Description

A member fetches a company, makes and validates a study in the browser. The others read it, see who is editing and add signed notes.

## Outcome

A person alone or a small group completes validated studies in the browser.

## Invariants

- **INV-1 — Judgments are human:** Automatic jobs and AI clients shall never create, change or confirm a judgment in a study.
- **INV-2 — Accepted facts:** A study's verdict and zones shall use only company data that a member accepted, with the latest price and trailing EPS.
- **INV-3 — One editor:** The server shall refuse a study change from anyone who does not hold that study's lock.
- **INV-4 — Nothing erased:** Corrections to portfolio entries and studies shall add a record that names its author and keeps the earlier one. (S16: the owner decided on 2026-12-23 that a study created by mistake can be deleted completely; the log line keeps who, when and why.)
- **INV-5 — Exact amounts:** The server shall store and calculate prices, quantities, amounts and rates as exact decimals.
- **INV-8 — Neutral wording:** Screens, e-mails and PDFs shall state facts without buy or sell advice, in English and in French.
- **INV-9 — Secrets:** The server shall keep provider keys and the SMTP password out of the database, backups and logs.
- **INV-13 — Same rights for agents:** The MCP server and the API shall apply the same permission checks and offer no way to accept a proposal. (S14: no agent function archives or brings back a study; S16: none deletes one.)

## Requirements

### Provider key, fetch and watchlist

- **E03-REQ-01 — Provider key:** WHEN an administrator saves an EODHD key on the "Data provider" page, the server shall keep it in a file of its private folder.
- **E03-REQ-02 — Hidden key:** The web application shall show only whether a key is saved, never the key.
- **E03-REQ-03 — Key outside records:** The server shall keep the EODHD key out of the database, backups, logs and error messages.
- **E03-REQ-04 — Fetch:** WHEN a member with the studies level asks for a ticker with its exchange suffix, the server shall fetch its statements and prices from EODHD.
- **E03-REQ-05 — Company first:** WHEN a member types a ticker, the web application shall show the company name, exchange, quote currency and statement currency.
- **E03-REQ-06 — One fundamentals request:** The server shall request the fundamentals of a security once for one creation, and use that answer for the company and the facts.
- **E03-REQ-07 — Failed fetch:** IF a fetch fails, THEN the web application shall give the reason (unknown ticker, no key, provider refused, network) and keep the ticker.
- **E03-REQ-08 — Paced requests:** The server shall send EODHD requests one at a time, with a pause between two requests.
- **E03-REQ-09 — Described facts:** The server shall store each fetched fact with its security, period or session date, currency, provider and date first seen.
- **E03-REQ-10 — Fact revision:** IF a fetched value differs from the stored one, THEN the server shall add a revision and keep the earlier value.
- **E03-REQ-11 — Follow a security:** WHEN a member with the studies level adds a security to the watchlist, the server shall store it with that member's name and the date.
- **E03-REQ-12 — Studied securities:** The watchlist shall list every non-archived studied security, beside the securities that members follow. *(« non-archived » added on 2026-12-22 with story 14, E03-REQ-195.)*
- **E03-REQ-13 — Watchlist line:** The watchlist shall show for each security its price, the date of that price and the zone of its last validation.
- **E03-REQ-14 — Stop following:** WHEN a studies member removes a security from the watchlist, the server shall hide it there and add a record naming that member.
- **E03-REQ-15 — Study kept:** IF a removed security has a study, THEN the server shall keep that study unchanged.

### Study creation and reading

- **E03-REQ-16 — One study per security:** IF a study of the security exists, THEN the web application shall open that study instead of creating a second one.
- **E03-REQ-17 — New study:** WHEN a member creates a study after a fetch, the server shall fill its fact cells from the stored facts.
- **E03-REQ-18 — Partial fetch:** IF the fetch returns only part of the data, THEN the server shall create the study and mark each missing cell as missing.
- **E03-REQ-19 — Empty study:** WHEN a member creates an empty study, the server shall create it for figures typed by hand.
- **E03-REQ-20 — Studies list:** The web application shall list the studies with company, ticker, state, zone, upside/downside ratio, last validation, editor and number of notes.
- **E03-REQ-21 — Reading first:** The web application shall open a study for reading, as the SSG form with its header and sections 1 to 5.
- **E03-REQ-22 — Fold state:** The web application shall keep the fold state of each section per member and per study.
- **E03-REQ-23 — Source mark:** The web application shall show on each fact cell a mark of its source: provider or typed.
- **E03-REQ-24 — Cell details:** WHEN a member opens a cell, the web application shall show its source, date, author and earlier values.
- **E03-REQ-25 — Facts used:** The server shall record in each study revision which fact revisions the study uses.
- **E03-REQ-26 — Accepted facts kept:** WHEN a member fetches a studied security again, the server shall keep the fact revisions the study uses, except price and trailing EPS.
- **E03-REQ-27 — Refresh price:** WHEN a member with the studies level chooses "Refresh price", the server shall fetch the latest price with one paced request.
- **E03-REQ-28 — Server calculation:** The server shall calculate the zones, ratio and verdict from the facts the study uses, the latest price and the trailing EPS.
- **E03-REQ-29 — Number format:** WHEN a member chooses a number format in My account, the web application shall show numbers in that format.
- **E03-REQ-30 — Two currencies:** IF the statement currency differs from the quote currency, THEN the study header shall name both currencies.

### Entry of figures and judgments

- **E03-REQ-31 — Take the lock:** WHEN a member with the studies level chooses "Edit" on a study without a lock holder, the server shall give that member the lock.
- **E03-REQ-32 — Write without lock:** IF a study change comes without the valid lock, THEN the server shall refuse it and change nothing.
- **E03-REQ-33 — Version check:** IF a study change names an earlier study version, THEN the server shall refuse it and change nothing.
- **E03-REQ-34 — Editing session:** The server shall count an editing session from the taking of a lock to the end of that lock.
- **E03-REQ-35 — Confirmed entry:** WHEN the lock holder confirms a field by Enter, Tab or leaving it, the server shall save a new revision with author and time.
- **E03-REQ-36 — Escape:** WHEN the lock holder presses Escape in a field, the web application shall give back the previous value.
- **E03-REQ-37 — Save status:** The web application shall show "Saving…", "Saved at HH:MM" or "Not saved — Retry", and keep an unsaved value in its field.
- **E03-REQ-38 — Decimal input:** The web application shall accept a point or a comma as the decimal separator.
- **E03-REQ-39 — Untagged start:** The server shall store each fetched or typed cell without a tag. (amended by story 10: a figure without a tag is trusted unless suspicious, E03-REQ-128)
- **E03-REQ-40 — Next unchecked:** WHEN the lock holder chooses "Next unchecked" or presses N, the web application shall move to the next untagged or "to review" cell. (amended by story 10: the next suspicious or "to review" figure, E03-REQ-137)
- **E03-REQ-41 — Check a cell:** WHEN the lock holder presses Space on a cell, the server shall tag that cell "validated". (amended by story 10: a check is asked only for suspicious figures, E03-REQ-131; any figure may still be checked, E03-REQ-142)
- **E03-REQ-42 — No bulk check:** The web application shall offer no action that tags more than one cell "validated".
- **E03-REQ-43 — Protected cell:** IF the lock holder clears "validated" on a cell, THEN the server shall tag that cell "to review".
- **E03-REQ-44 — Typed price:** WHEN the lock holder types a price, the server shall store it as a fact with that member as its source and the date.
- **E03-REQ-45 — Typed judgments:** The lock holder shall type the high and low P/E, the estimated high and low EPS, and the projected sales and EPS growth.
- **E03-REQ-46 — Forecast-low option:** The web application shall let the lock holder choose the forecast-low option (a to d) and type its inputs: recent severe low and present dividend.
- **E03-REQ-47 — Excluded year:** WHEN the lock holder excludes a year, the server shall record the exclusion as a judgment.
- **E03-REQ-48 — Rationale:** The server shall store the rationale text as a judgment.
- **E03-REQ-49 — Recalculation:** WHEN a fact or a judgment changes, the server shall calculate the zones, ratio and verdict again and return them.
- **E03-REQ-50 — Judgment basis:** WHEN a member sets a judgment, the server shall store its author, its date, the facts it started from and the method version.
- **E03-REQ-51 — Judgment details:** WHEN a member opens a judgment's details, the web application shall show its author, date, starting facts and method version.

### Lock shared between members

- **E03-REQ-52 — Holder band:** WHILE a member holds the lock, the web application shall show the others the holder's name, the start time and what they may do.
- **E03-REQ-53 — Edit blocked:** WHILE another member holds the lock, the web application shall show "Edit" disabled, with the reason beside it.
- **E03-REQ-54 — Activity signal:** WHEN the holder types, confirms an entry or drags a line, the web application shall send an activity signal, at most every 30 seconds.
- **E03-REQ-55 — Input:** The server shall count confirmed entries and activity signals as input, and never the lock poll.
- **E03-REQ-56 — End warning:** WHEN two minutes remain before the 15 minutes without input, the web application shall show the end time with "Keep editing".
- **E03-REQ-57 — Idle release:** WHEN 15 minutes pass without input from the holder, the server shall end the lock.
- **E03-REQ-58 — Lock ended:** WHEN a lock ends, the web application shall say when and why, and keep the unconfirmed field visible.
- **E03-REQ-59 — Session or network lost:** IF the session ends or the network fails, THEN the web application shall keep the open field and say that it is not saved.
- **E03-REQ-60 — Second tab:** WHEN the holder opens the study in a second tab, the web application shall offer "Edit here", which moves the lock to that tab.
- **E03-REQ-61 — Administrator ends a lock:** WHEN an administrator confirms the end of another member's lock, the server shall end it and record who ended it.
- **E03-REQ-62 — Confirmation:** WHEN an administrator asks to end a lock, the web application shall show the holder's last input time and ask for confirmation.
- **E03-REQ-63 — Former holder told:** WHEN an administrator ends a lock, the former holder's page shall name that administrator.
- **E03-REQ-64 — Lock poll:** WHILE a study page is visible, the web application shall ask the server for the lock and the version every 5 seconds.
- **E03-REQ-65 — Hidden tab:** WHILE the tab is hidden, the web application shall not ask the server for the lock state.
- **E03-REQ-66 — Newer version:** WHEN a newer version exists, the web application shall keep the shown values and show a band "… saved changes — Show them".
- **E03-REQ-67 — Undo:** WHEN the lock holder chooses Undo, the server shall restore that member's previous entry of the same editing session as a new revision.

### Proposed projection and verdict bar

- **E03-REQ-68 — Proposed value:** The server shall return the least-squares projection as a proposed value and never store it as a judgment.
- **E03-REQ-69 — Proposed display:** The web application shall show the proposed growth as "Proposed: x % a year" beside the growth judgments.
- **E03-REQ-70 — Growth warning:** IF the proposed growth exceeds 20 % a year, THEN the web application shall show "Above 20 % a year" without blocking.
- **E03-REQ-71 — Irregular earnings:** IF the typical spread around the line exceeds 25 %, THEN the web application shall show "Earnings too irregular for a line (spread x %)".
- **E03-REQ-72 — Accept:** WHEN the lock holder chooses "Accept", the server shall store the proposed value as that member's judgment.
- **E03-REQ-73 — Own value:** WHEN the lock holder types a growth value, the server shall store it as that member's judgment in place of the proposal.
- **E03-REQ-74 — Line without a year:** WHEN the lock holder excludes a year, the server shall propose the line again without that year.
- **E03-REQ-75 — No line:** IF the engine gives a reason instead of a line, THEN the web application shall show that reason beside the growth field.
- **E03-REQ-76 — Gap to the line:** The web application shall show the gap between the line and the latest actual EPS.
- **E03-REQ-77 — Verdict bar:** The web application shall keep the zone, the price and its date, the upside/downside ratio and the projected return at the top of the study.
- **E03-REQ-78 — Zone names:** The web application shall name the zones "buy zone", "hold zone" and "sell zone", and never show a verb of advice.
- **E03-REQ-79 — Below the low:** IF the price is below the forecast low, THEN the verdict bar shall show "Forecast to review", without a favourable mark.
- **E03-REQ-80 — Above the high:** IF the price is above the forecast high, THEN the verdict bar shall show "Above the forecast high" as a signal.
- **E03-REQ-81 — Ratio signs:** The web application shall show "∞" for a ratio without downside and "—" for an unknown ratio.
- **E03-REQ-82 — Provisional verdict:** IF an input of the verdict is not "validated", is proposed or is stale, THEN the web application shall hatch the verdict and show "Provisional".

### Semi-log chart

- **E03-REQ-83 — Semi-log chart:** The web application shall draw past sales, earnings and prices on a semi-logarithmic chart.
- **E03-REQ-84 — Dotted proposal:** The web application shall draw a proposed projection as a dotted line labelled "Proposed".
- **E03-REQ-85 — Drag and type:** WHEN the lock holder drags a judgment line or types its value, the web application shall show the same value in both.
- **E03-REQ-86 — Dragged value:** WHEN the lock holder drags a growth line, the server shall store the value as that member's judgment in place of the proposal.
- **E03-REQ-87 — One request at a time:** WHILE a line is dragged, the web application shall send at most one calculation request at a time, the last value last.
- **E03-REQ-88 — Keyboard:** WHEN a judgment line has focus, the web application shall move it by one step for each arrow key.
- **E03-REQ-89 — Chart table:** The web application shall give each chart a table of its values for screen readers.
- **E03-REQ-90 — Announce:** WHEN a drag ends, the web application shall announce the new verdict to screen readers once.

### Validation

- **E03-REQ-91 — Blockers:** WHILE the lock holder edits, the web application shall list what blocks validation, each item leading to its place.
- **E03-REQ-92 — Validate disabled:** WHILE the list of blockers is not empty, the web application shall keep "Validate" disabled.
- **E03-REQ-93 — Unchecked cell:** IF a cell that the verdict uses is untagged, "to review" or missing, THEN the server shall refuse validation with the reason. (amended by story 10: "untagged" reads "suspicious without a tag", E03-REQ-131)
- **E03-REQ-94 — Proposed value:** IF the study holds a proposed value, THEN the server shall refuse validation with the reason.
- **E03-REQ-95 — Empty judgment:** IF a judgment that the verdict uses or the rationale is empty, THEN the server shall refuse validation with the reason.
- **E03-REQ-96 — Stale price:** IF the price is stale, THEN the server shall refuse validation and offer "Refresh price" or a typed price.
- **E03-REQ-97 — No lock:** IF the member does not hold the lock, THEN the server shall refuse validation.
- **E03-REQ-98 — Validate:** WHEN the lock holder validates a study, the server shall record the verdict with the validator's name and the date.
- **E03-REQ-99 — Rounded figures:** The server shall store the figures of a validated verdict rounded to 6 decimal places.
- **E03-REQ-100 — Tolerance:** The server shall count two verdict figures as equal when they differ by at most 0.000001.
- **E03-REQ-101 — Study state:** The web application shall show each study as "Draft", "Validated" or "Changed since validation".
- **E03-REQ-102 — Changed:** WHEN a judgment, or an accepted fact other than price and trailing EPS, changes after the validation, the server shall mark the study changed.
- **E03-REQ-103 — Criteria:** The web application shall name four SSG criteria: upside/downside at least 3, relative value under its ceiling, price in buy zone, appreciation at least double.
- **E03-REQ-104 — Difference band:** IF the zone, the method version or one of the four criteria differs from the validation, THEN the web application shall show a band.
- **E03-REQ-105 — Compare:** WHEN a member chooses "Compare with the validation", the web application shall show each validated figure beside its present value.

### Notes, concerns and history

- **E03-REQ-106 — Note:** WHEN a member with the studies level adds a note, the server shall store it with its author and date, without the lock.
- **E03-REQ-107 — Note kept:** IF a request changes or deletes a note, THEN the server shall refuse it.
- **E03-REQ-108 — Correct a note:** WHEN a member chooses "Correct" on a note, the server shall store a new note that names the earlier one.
- **E03-REQ-109 — Concern:** WHEN a member marks a note as "Concern", the web application shall show it beside the verdict until it is withdrawn.
- **E03-REQ-110 — Withdraw:** WHEN the author withdraws a concern, the server shall add a record and keep the note.
- **E03-REQ-111 — Concern of a closed account:** WHEN an administrator withdraws the concern of a closed account, the server shall add a record that names that administrator.
- **E03-REQ-112 — Concern does not block:** The server shall accept a validation while concerns are open.
- **E03-REQ-113 — History:** The web application shall list the revisions of a study with author, time and kind of change.
- **E03-REQ-114 — Earlier revision:** WHEN a member opens an earlier revision, the web application shall show it for reading, with its verdict.
- **E03-REQ-115 — Copy a value:** WHEN the lock holder chooses "Copy this value" on an earlier judgment, the web application shall put that value in its field.
- **E03-REQ-116 — Narrow screen:** IF the screen is narrow, THEN the web application shall show only the verdict bar, the judgments, the notes and "Add a note".

### Study PDF

- **E03-REQ-117 — PDF:** WHEN a signed-in member asks for the PDF of a study, the server shall produce it in that member's language.
- **E03-REQ-118 — PDF text:** The server shall take every PDF text from the shared catalogue in English and in French.
- **E03-REQ-119 — PDF content:** The PDF shall show the header and sections 1 to 5 of the study.
- **E03-REQ-120 — PDF numbers:** The PDF shall show numbers in the member's number format and dates as dd.mm.yyyy.
- **E03-REQ-121 — PDF validation:** The PDF shall name the validator and the date, or show "Provisional" for a draft or changed study.
- **E03-REQ-122 — PDF concerns:** The PDF shall list the open concerns with their authors.

### Trusted figures over ten years (owner's trial of 0.1.0-rc.2)

#### Ten years

- **E03-REQ-123 — Ten fiscal years:** The study page (table, chart, verdict inputs) and the PDF shall show the last 10 fiscal years, ending with the latest fiscal year that has sales or EPS, and shall offer no choice of the whole history.
- **E03-REQ-124 — No year before the statements:** The study page and the PDF shall show no year before the first fiscal year that has sales or EPS.
- **E03-REQ-125 — Gap year:** IF a year inside the window has no value, THEN the table shall show it as a row of missing figures and the chart shall leave a gap at that year.
- **E03-REQ-126 — Older data kept:** The server shall keep the facts older than the window stored and pinned to the study, and the comparison with a validation shall count them as before.
- **E03-REQ-127 — Calculations on the window:** The server shall calculate the trend lines, the averages of sections 2 and 3, the count of complete years and the verdict's year inputs from the years of the window only; an excluded year outside the window shall have no effect.

#### Trusted figures

- **E03-REQ-128 — Trusted by default:** A figure without a tag that no check flags shall count as checked for the verdict and for validation, and the page shall not mark it as unchecked.
- **E03-REQ-129 — Suspicious figure:** The server shall flag a figure of the window as suspicious WHEN sales or EPS change by more than the threshold from the previous year that has the figure; WHEN EPS changes sign from that year; WHEN an interim period ending in that year does not add up to the year (sales and EPS); WHEN sales or EPS are missing between two years that have them; WHEN the yearly high is below the yearly low (the high is flagged).
- **E03-REQ-130 — Threshold:** The change threshold shall be one named constant, 50 %, the owner's starting value, stated in both manuals.
- **E03-REQ-131 — What blocks:** IF a suspicious figure has no tag, THEN the server shall refuse validation, and "Before validating" shall list "Suspicious figures: N"; a figure tagged "to review" or missing shall block as before; no "Unchecked figures" item shall exist.
- **E03-REQ-132 — Provisional verdict:** The verdict shall be provisional for a figure only WHILE that figure is suspicious without a tag, "to review" or missing.

#### Check panel

- **E03-REQ-133 — Panel:** WHEN the lock holder chooses "Suspicious figures: N", the page shall open a check panel that shows one figure at a time: its name and year, its value in the member's number format with its source and date, the reason in words (for example "Sales 2009: −45 % from 2008"), its position ("2 of 3") and a sentence that says what to do.
- **E03-REQ-134 — Exact:** WHEN the lock holder chooses "Exact", the server shall tag the figure "validated", and the panel shall show the next suspicious figure, or say that none is left.
- **E03-REQ-135 — Correct:** WHEN the lock holder chooses "Correct", the panel shall open the typing of that figure; the value confirmed shall be stored as typed by that member.
- **E03-REQ-136 — Missing figure:** WHEN the lock holder chooses "Exact" on a missing figure, the server shall record the exclusion of that year as the member's judgment, and the panel shall say so before the choice.
- **E03-REQ-137 — Keyboard and reading:** The panel shall use the shared Button and its rules (story 4.10), take the focus on its heading when it opens, announce each new figure once, close with Escape and give the focus back to its item, in English and in French — not applicable on a phone, where studies are read only (E03-REQ-116); in the table, N shall move to the next suspicious or "to review" figure, and Space shall still check any figure.

#### Figures typed by hand

- **E03-REQ-138 — Mark in the table:** The table shall mark a figure typed by hand with a word or an icon, never by colour alone; WHEN a member hovers, focuses or touches it, the page shall show who typed it, when, and the EODHD value it replaces.
- **E03-REQ-139 — Mark on the chart:** The chart shall draw a point typed by hand with a different shape, explained in the legend.
- **E03-REQ-140 — Mark in the PDF:** The PDF shall mark a figure typed by hand in the same way and name its author.
- **E03-REQ-141 — Summary line:** WHILE the window holds figures typed by hand, the study shall say at its top "N figures typed by hand: Sales 2019 (Anna), EPS 2020 (Guy)", each name a link to its figure.

#### Tags and rights

- **E03-REQ-142 — Tags kept:** A figure tagged "validated" or "to review" shall keep that meaning, and the lock holder may still check any figure on purpose.
- **E03-REQ-143 — Rights:** IF a member without the lock or without the studies level asks to check or correct a figure, THEN the server shall refuse it and change nothing; the marks and the summary line shall show at every level.

#### Growth chart

- **E03-REQ-144 — Sales in millions:** The growth chart, its axis title, its legend, its table of values and the PDF shall show sales in millions and say "millions"; the stored values, the figures grid where members type and every calculation shall keep full units.
- **E03-REQ-145 — Fitted axis:** Each axis of the growth chart shall cover the values it draws over the ten-year window and the horizon (history, growth lines, guide fan), from the 1-2-5 tick at or below the lowest to the 1-2-5 tick at or above the highest.
- **E03-REQ-146 — Ticks without overlap:** The ticks of each axis shall be the NAIC 1, 2 and 5 of each decade; a label that would come closer than the minimum vertical gap to a label kept shall be left out, and no label shall be cut off.
- **E03-REQ-147 — One axis or separate axes:** A member shall choose "One axis" or "Separate axes" beside the chart; with separate axes, sales shall be on the left axis and the per-share values (earnings per share, prices) on the right axis, each fitted; the choice shall be saved for that member and apply to the page and the PDF.
- **E03-REQ-148 — Equal slopes:** Both axes shall give a decade the same height, so that equal slopes mean equal growth on either axis, and the chart's explanation shall say so.
- **E03-REQ-149 — Lines on their axis:** The sales growth line shall move on the sales axis, and the earnings growth line and the 5–30 % guide fan on the per-share axis; dragging and the arrow keys shall work on either axis.
- **E03-REQ-150 — Year labels:** The year labels of the x axis shall never overlap; when the years are too close, every second (or third) year shall be labelled.
- **E03-REQ-151 — Series labels:** No text naming a series ("Sales", "EPS", "Proposed") shall overlap a curve or another label; the series shall be named in the legend and the axis titles.
- **E03-REQ-152 — Caption and spacing:** The caption of the chart's table for screen readers shall not show on screen, and the chart, its legend, its hint, the fields and the sections shall follow one vertical rhythm, at desktop width and at 390 px.

#### Judgments beside their values

- **E03-REQ-153 — Reference values:** Each judgment shall show beside it the values the NAIC form uses for it, from the server: for a projected growth, the historical growth of its line, the latest value and the value the growth shown gives at the horizon; for the estimated high and low EPS, the latest EPS, the projected EPS at the horizon and the trailing EPS; for the average high and low P/E, the average of section 3 and the five yearly values it uses; for the forecast low price, the value each option (a)–(d) gives; for the recent severe low, the yearly low prices of section 3 and the value of option (c); for the present dividend, the yearly dividends of section 3 and the value of option (d).
- **E03-REQ-154 — One place:** At desktop width, the judgments panel shall stay in view beside the chart and the table while the page scrolls.
- **E03-REQ-155 — Phone:** Below 640 px, the judgments and their reference values shall read as a list under the verdict bar, without horizontal scrolling at 390 px.

#### Help

- **E03-REQ-156 — Help texts:** Every judgment, every yearly figure and the axis choice shall have a help text in English and French that says what it is, how the NAIC method uses it and a typical range when the method gives one, in neutral words that never advise.
- **E03-REQ-157 — Help control:** A "?" control beside each label shall open its help on hover, focus, click or touch; Escape shall close it without moving the focus (WCAG 1.4.13); the help shall be linked to its control by `aria-describedby` and announced as a disclosure.

#### Leftover

- **E03-REQ-158 — Split test:** The browser test of the splits shall pass every time: after a rejection on the watchlist, it shall wait for the list read again, not for the message said first.

#### Every term explained (owner's request after rc.3)

##### Help bubbles

- **E03-REQ-159 — Plain first sentence:** Every help text, in English and French, shall begin with a sentence that says in plain words what the value is and spells out every abbreviation it uses (for example « Le C/B (cours ÷ bénéfice par action) indique combien d'années de bénéfice coûte une action. »).
- **E03-REQ-160 — Method second:** Only after that sentence shall a help text say how the NAIC method uses the value; it shall stay short (at most four sentences), neutral, and never advise.
- **E03-REQ-161 — Every field:** Every field and parameter of the study page shall have a help, including those still without one after story 11.
- **E03-REQ-162 — Glossary link:** Each help bubble shall end with a "Glossary" link to the anchor of the term it explains; the link shall be reachable with Tab from its "?", and the bubble shall stay open while the focus is inside it.

##### Abbreviations

- **E03-REQ-163 — Full form:** Every abbreviation shown in the table headers, the legends, the rows of sections 1 to 5 and the charts of the study (EPS/BPA, P/E/C/B, Div., options (a)–(d) and the others found) shall show its full form, in the member's language, on hover and to screen readers.

##### Glossary

- **E03-REQ-164 — Glossary page:** The application shall have a glossary page at `/glossary`, open to every signed-in member, in the member's language, with one anchor per term; it shall be usable with the keyboard alone and read without horizontal scrolling at 390 px.
- **E03-REQ-165 — Reaching it:** The study page and the studies list shall link to the glossary, and every help bubble shall link to its term (E03-REQ-162).
- **E03-REQ-166 — Terms:** The glossary shall define at least: earnings per share (EPS, BPA); the P/E ratio (C/B, « aussi appelé PER » in French); high and low P/E; average P/E; current P/E; relative value; dividend yield; payout ratio; pre-tax profit margin; return on equity; book value per share; growth rate; trend line; semi-logarithmic scale; five-year horizon; trailing twelve months (TTM); forecast high and low price; options (a)–(d) of the forecast low price; upside/downside ratio; buy, hold and sell zones; total return; split; suspicious figure; figure typed by hand (✎).
- **E03-REQ-167 — Definitions:** Each definition shall hold one to three plain sentences, neutral, consistent with the method specification and the screens document; the tables keep « C/B », as on the French NAIC form, and the glossary says « C/B, aussi appelé PER ».
- **E03-REQ-168 — Manual appendix:** The English user manual shall end with a glossary appendix that holds the same terms, each with its own label; a test shall fail when a term of the application is missing from the manual or the reverse.

##### Checks

- **E03-REQ-169 — Catalogue checks:** Tests shall check that every help key exists in English and French, that every abbreviation used in a help text is spelled out in it or has a glossary term, and that every glossary term exists in both languages.

#### The studies list at today's price (owner's decisions 2026-12-21 after rc.3)

##### Zone, ratio and return at today's price

- **E03-REQ-170 — Zone at today's price:** For a validated study, the studies list shall show the zone recomputed by the server at the latest known price of the security, with the judgments and the facts of the latest validation, read on the shares of now when a split was confirmed since; later draft edits and new data waiting beside the study shall not count. A study never validated shall show « — », and so shall a validated study without a price or whose facts do not calculate. A validated figure that was corrected or erased before a split was confirmed shall be read on the new shares too. A study that cannot be calculated shall show « — » without failing the list.
- **E03-REQ-171 — Validation record unchanged:** The validation record shall keep its own price and figures (INV-4): the comparison with the validation, the history and the PDF show them as before.
- **E03-REQ-172 — Price date:** The list shall show the session date of the latest known price of each study that has one, in the installation's time zone format of the lists (`dd.mm.yyyy`).
- **E03-REQ-173 — Ratio at today's price:** The upside/downside ratio of the list shall be recomputed in the same computation as the zone, so that a row never shows a ratio that contradicts its zone.
- **E03-REQ-174 — EPS growth column:** The list shall show the judged projected EPS growth of the latest validation, in percent a year; « — » for a study never validated or without that judgment.
- **E03-REQ-175 — Total return column:** The list shall show the projected total annual return of §5 (annualised appreciation to the forecast high over five years plus the average dividend yield), computed by the engine at the latest known price in the same computation as the zone; « — » when absent.

##### Sorting

- **E03-REQ-176 — Sortable columns:** Every column of the list shall sort by a button inside its header, in both directions, following the shared Button rules; the header shall carry `aria-sort` (`ascending`, `descending`, or `none`). At 1280 px every column shall be in view without scrolling sideways, in this order: company, zone, position, upside/downside, total return, EPS growth, price date, ticker, state, last validation, edited by, notes.
- **E03-REQ-177 — Default sort:** Without a sort chosen in the session, the list shall sort by projected total return, highest first; rows without a value shall come last, in either direction.
- **E03-REQ-178 — Text order:** Company and ticker shall sort alphabetically in the member's language (locale-aware comparison).
- **E03-REQ-179 — Remembered sort:** The member's last sort shall be kept for the browser session (session storage) and applied when the list opens again.

##### Stale price

- **E03-REQ-180 — Stale price:** When the latest price is stale by the rule of E04-REQ-50 (more than 7 calendar days before today in the installation's zone), the list shall mark the zone « provisoire » / "provisional" beside the price date, and put a small clock icon before the company name with a text alternative and a tooltip that hover and keyboard focus both reach (« Cours du 03.12.2026, périmé : zone provisoire »). No row shall be coloured. A waiting split shall make the zone provisional too, with its own reason.

##### Columns, help and glossary

- **E03-REQ-181 — Edited by:** The column « En cours de saisie » shall be named « Modifiée par » (EN "Edited by"), with a "?" help that explains the edit hand (one member edits a study at a time) and its end after 15 minutes without input, linked to a glossary term.
- **E03-REQ-182 — Helps and glossary:** The zone at today's price, the EPS growth, the total return and the price date shall each have a "?" help linked to its glossary term (zones, growth rate, total return, a price-date term); every missing term shall be added to the glossary in English and French, and the manual's appendix regenerated with `npm run glossary`.

##### The study page

- **E03-REQ-183 — The study page agrees:** For a validated study, the study page shall show the zone, the ratio and the total return of the latest validation at today's price, with the price date and « provisoire » when stale, from the same server computation as the list; the browser shall not compute them. When the draft differs from the validation, each of the two readings shall say its judgments; when it does not, the page shall say it once.
- **E03-REQ-184 — Phone:** Below 640 px the list keeps its cards; they may show the price date, the EPS growth and the total return.

##### Typed values

- **E03-REQ-185 — A typed value is checked:** A yearly figure typed by a member shall count as checked: no plausibility check shall flag it, so it neither blocks validation nor needs « Exact », and it shall stay marked ✎ in the table, the line at the top, the chart and the PDF. A suspicious provider value shall still need « Exact » or a correction; the check panel's count and « Before validating » shall count only those. When the high of a year is typed and the low of the provider is above it, the low shall be flagged.

##### Position in the forecast range

- **E03-REQ-186 — Position in the range:** For a validated study, the studies list (a sortable column; low to high puts the rows nearest or inside the buy zone first) and the study page, beside the zone, shall show where the latest known price stands between the forecast low and high price of the latest validation, recomputed in the same server computation as the zone: a small bar cut into the buy, hold and sell zones (25 / 50 / 25 % of the range) with a marker at the price, and beside it the position in words (« 28,0 % de la fourchette » with the zone name; 0 % the forecast low, 100 % the forecast high), which is also the bar's accessible name. Above the forecast high price the marker shall sit at the right end and the words say « Au-dessus du prix haut prévu » / "Above the forecast high price"; below the forecast low price the marker shall sit at the left end with an arrow outside the bar and the words say « Sous le prix bas prévu » / "Below the forecast low price" — a fact, never "undervalued"; the help shall say, as the method's rule, that the NAIC method then reads the forecast as to review (Handbook p. 52). The bar shall never rely on colour alone, and the stale-price « provisoire » shall apply to it. A study never validated, or without a forecast low or high price, shall show « — », the help saying why. The glossary shall define "position in the forecast range" in English and French. In the list, the bar shows the percentage alone beside it, as the zone has its column.

#### Archiving a study (story 14, owner decisions 2026-12-22)

- **E03-REQ-187 — Archive:** WHEN a member with the studies level archives a study, with an optional reason of at most 500 characters, the server shall record a fact naming the study, the member, the moment and the reason, and the study shall be archived; its revisions, judgments, validations, notes, history and facts shall stay as they are.
- **E03-REQ-188 — Held security:** IF the study's security is held in the portfolio (a quantity above zero in any bank account, opening holdings included), THEN the server shall refuse to archive it with `security_held`: « Ce titre est détenu dans le portefeuille : son étude ne peut pas être archivée. » / "This security is held in the portfolio: its study cannot be archived."
- **E03-REQ-189 — Edit hand:** IF a member holds the study's edit hand, the caller included, THEN the server shall refuse to archive it and name that member (« Anna modifie cette étude : elle ne peut pas être archivée maintenant. »).
- **E03-REQ-190 — Bring back:** WHEN a member with the studies level brings back (« Ressortir » / "Bring back") an archived study, the server shall record a fact naming the member and the moment, and the study shall be as it was before its archiving.
- **E03-REQ-191 — No deletion:** No screen, API route or agent function shall delete a study; archiving is the only way out of the list. *(Amended on 2026-12-23 with story 16, E03-REQ-214: the deletion of E03-REQ-205 to 213 is the only way to delete a study; no agent function or route of the agent API deletes one.)*
- **E03-REQ-192 — Archived, read only:** WHILE a study is archived, the server shall refuse its edit hand, every change of figure or judgment and every validation with `study_archived` (« Étude archivée : la ressortir pour la modifier. »), refuse a new judgment proposal of an agent and the acceptance of a waiting one, and still accept notes.
- **E03-REQ-193 — Studies list:** The studies list shall leave out archived studies by default; a checkbox « Afficher les archivées » / "Show archived" shall add them, each marked « Archivée le dd.mm.yyyy » in words in its state column, never by colour alone, sorted with the others; the choice shall be kept for the browser session, as the sort is (E03-REQ-179).
- **E03-REQ-194 — Study page:** An archived study's page shall say « Archivée par Anna le 22.12.2026 » with the reason, offer « Ressortir » to a member with the studies level (hidden below 640 px, like every entry), and its history shall list each archiving and bringing back with its author, moment and reason.
- **E03-REQ-195 — Runs and watchlist:** An archived study shall no longer keep its security in the runs (it stays there only while it is followed or held, E04-REQ-01, E05-REQ-40) nor on the watchlist (it stays there only while it is followed; E03-REQ-12 becomes "every non-archived studied security"). A followed security keeps its watchlist row, whose study link says « étude archivée ».
- **E03-REQ-196 — Agents:** `list_studies` shall leave out archived studies unless the agent asks for them with `include_archived: true`, and then mark each with its archiving record; `read_study` and `read_notes` shall answer for an archived study and say it is archived; no agent function shall archive or bring back a study (INV-13).
- **E03-REQ-197 — Warning before a buy:** WHEN a member records a buy or an opening holding of a security whose study is archived, the form shall warn before recording, « L'étude de ce titre est archivée. L'achat la ressortira. Confirmer ? » / "The study of this security is archived. The buy will bring it back. Confirm?", and record only after an explicit confirmation; the server shall refuse such an entry without its confirmation flag, with `study_archived_confirm` and the same words, so that an API call cannot skip it.
- **E03-REQ-198 — Brought back by the buy:** WHEN such a buy or opening holding is recorded, the server shall bring the study back in the same transaction, recorded with the member who recorded the entry, the entry and the reason « ressortie automatiquement : titre acheté » / "brought back automatically: security bought".
- **E03-REQ-199 — Texts:** The user manual (studies list, study page, portfolio buy), the glossary (« Étude archivée » / "Archived study") and the help of the checkbox and of « Archiver » shall say what archiving keeps, that a held security's study cannot be archived, and that a buy brings it back, in English and in French.

#### Creating the study from the watchlist (story 15, owner decision 2026-12-22)

- **E03-REQ-200 — Create from the row:** Each watchlist row whose security has no study shall offer « Créer l'étude » / "Create the study" to a member with the studies level; it shall call the study creation from the stored facts with the row's symbol and open the study; IF another member created it meanwhile, THEN it shall open that study and say it already existed.
- **E03-REQ-201 — Not found:** IF the provider marks the security not found (`not_found_since`), THEN the button shall be disabled with the written reason « EODHD ne connaît pas ce symbole depuis le dd.mm.yyyy : pas d'étude possible. » / "EODHD has not known this symbol since dd.mm.yyyy: no study possible.", following the shared Button rules (the reason is read by keyboard and screen reader).
- **E03-REQ-202 — No data yet:** IF no fetch has described the security yet (a candidate accepted from an agent before the night's run), THEN the button shall be disabled with the reason « Pas encore de données : mettre à jour la ligne ou attendre la mise à jour de la nuit. » / "No data yet: update the row or wait for the night's update."
- **E03-REQ-203 — Who and where:** The button shall be absent for a read-only member and hidden below 640 px, like every entry of the watchlist (UX review, item 4); a row whose study exists, archived or not, shows its link and no button.
- **E03-REQ-204 — No provider request:** Creating from the row shall send no request to EODHD: it uses the stored facts only, where « Nouvelle étude » fetches the company first (three requests: fundamentals, daily prices, split feed; 12 calls of the budget).

#### Deleting a study (story 16, owner decisions 2026-12-23)

- **E03-REQ-205 — Delete:** WHEN a member allowed by E03-REQ-206 deletes a study, with the study's symbol typed again and a reason, the server shall remove in one transaction the study and everything that belongs to it — its revisions and the facts each one uses, validations, notes and concern withdrawals, review decisions of new data, judgment proposals of agents and their decisions, archiving records, editing sessions with their activity and ends, and the sections that members keep folded — and leave no row that names the study.
- **E03-REQ-206 — Who:** A member with the studies level may delete a study that they created and that was never validated; a study that was validated once, or that another member created, may be deleted only by an administrator; IF any other member tries, THEN the server shall refuse with `study_deletion_not_allowed`: « Seul un administrateur peut supprimer une étude validée ou créée par un autre membre. » / "Only an administrator can delete a study that was validated or that another member created." A read-only member and every agent key are refused `not_allowed`.
- **E03-REQ-207 — Held security:** IF the study's security is held in the portfolio now (`held_now`, read under the lock of the portfolio and then that of the security), THEN the server shall refuse with `security_held_deletion`: « Ce titre est détenu dans le portefeuille : son étude ne peut pas être supprimée. » / "This security is held in the portfolio: its study cannot be deleted." A security held once and sold since does not prevent the deletion; an archived study can be deleted under the same rules.
- **E03-REQ-208 — Edit hand:** IF another member holds the study's edit hand, THEN the server shall refuse with `deletion_locked` and name that member (« Anna modifie cette étude : elle ne peut pas être supprimée maintenant. »). An edit hand left idle is released first, as everywhere (E03-REQ-57).
- **E03-REQ-209 — Confirmation:** « Supprimer l'étude » / "Delete the study" shall open a dialog that says the deletion is final and cannot be undone, except by restoring a backup made before it, and asks for the symbol and a reason; its button shall stay inactive, with its reason written, until the symbol typed equals the study's; the server shall refuse a deletion whose `symbol` differs from the study's symbol (spaces around it and the case aside) with `deletion_symbol_mismatch`, naming the symbol.
- **E03-REQ-210 — Reason:** The reason shall follow the rules of a portfolio correction (E05-REQ-19): 1 to 500 characters once trimmed, line breaks allowed, no other control character; otherwise the server refuses with `invalid_reason`.
- **E03-REQ-211 — The log:** WHEN a study is deleted, the server shall add in the same transaction one line to a log that nothing changes or removes, with the symbol, the member, the moment and the reason, and nothing of the study's content; a « Journal » / "Log" page of the Administration menu shall show its lines to administrators, newest first, as « Étude NESN.SW supprimée par Anna le 23.12.2026, raison : Créée par erreur » / "Study NESN.SW deleted by Anna on 23.12.2026, reason: Created by mistake".
- **E03-REQ-212 — What stays:** The deletion shall keep every fact, profile, price, statement, split and split decision of the security, its watchlist events, the portfolio, and the candidate proposals of agents (which name a symbol, not a study); the security stays on the watchlist while a member follows it; a new study of the same security can be created afterwards.
- **E03-REQ-213 — Where:** The study page shall offer « Supprimer l'étude » beside « Archiver », and beside « Ressortir » for an archived study, only to a member whom E03-REQ-206 allows (the study answers `may_delete`), never while the reader edits or another member holds the edit hand, and not below 640 px, like every entry; once the study is deleted, the page shall open the Studies list, which says « L'étude de NESN.SW est supprimée. » / "The study of NESN.SW is deleted.".
- **E03-REQ-214 — Agents:** No agent function, MCP tool or route of the agent API shall delete a study (INV-13). E03-REQ-191 is amended: the deletion of E03-REQ-205 to 213 is the only way to delete a study.
- **E03-REQ-215 — Database rights:** The application role shall still hold no DELETE right on any table of a study: it shall delete through one function of the database that removes one whole study and writes its log line, and nothing else; the role of the job shall neither run that function nor read the log; the application role shall not add a log line by itself.
- **E03-REQ-216 — Texts:** The help of « Supprimer l'étude », the glossary (« Suppression d'une étude » / "Study deletion"), the user manual (study page: who may delete, what goes, what stays, the refusals, that a backup made before the deletion still holds the study and that restoring one is the only way to undo it) and the administrator manual (the Log page, its line, backups and restore) shall say so, in English and in French where the application speaks.

## Story Coverage Matrix

| Story | Slice | Requirements | Invariants |
| --- | --- | --- | --- |
| **S1** | An administrator sets the provider key and a member follows a company | E03-REQ-01 to 15 | INV-4, INV-5, INV-8, INV-9 |
| **S2** | A member creates a study and reads it | E03-REQ-16 to 30 | INV-2, INV-4, INV-5, INV-8 |
| **S3** | A member enters figures and judgments | E03-REQ-31 to 51 | INV-1, INV-3, INV-4, INV-5, INV-8 |
| **S4** | Two members share a study, one editor at a time | E03-REQ-52 to 67 | INV-3, INV-4, INV-8 |
| **S5** | The proposed projection and the verdict bar | E03-REQ-68 to 82 | INV-1, INV-2, INV-5, INV-8 |
| **S6** | A member moves the judgment lines on the semi-log chart | E03-REQ-83 to 90 | INV-1, INV-5, INV-8 |
| **S7** | A member validates a study and compares with the validation | E03-REQ-91 to 105 | INV-1, INV-3, INV-4, INV-5, INV-8 |
| **S8** | Members add notes and concerns and read the history | E03-REQ-106 to 116 | INV-1, INV-4, INV-8 |
| **S9** | A member exports the study as a PDF in their language | E03-REQ-117 to 122 | INV-8 |
| **S10** | A study trusts EODHD figures and asks only about suspicious ones, over the last ten years (owner's trial of 0.1.0-rc.2, built after S9) | E03-REQ-123 to 143 | INV-1, INV-4, INV-8 |
| **S11** | The study page reads clearly and is worked on in one place (owner's trial of 0.1.0-rc.2, built after S10) | E03-REQ-144 to 158 | INV-1, INV-5, INV-8 |
| **S12** | Every term of the study is explained in plain words (owner's request after rc.3, built after S11) | E03-REQ-159 to 169 | INV-1, INV-8 |
| **S13** | The studies list shows, at today's price, which security deserves a look (owner's decisions 2026-12-21 after rc.3, built after S12) | E03-REQ-170 to 186 | INV-1, INV-4, INV-8 |
| **S14** | A member archives a study and brings it back (owner decisions 2026-12-22) | E03-REQ-187 to 199 | INV-1, INV-3, INV-4, INV-8, INV-13 |
| **S15** | A member creates the study from the watchlist (owner decision 2026-12-22) | E03-REQ-200 to 204 | INV-8 |
| **S16** | A member deletes a study completely (owner decisions 2026-12-23) | E03-REQ-205 to 216 | INV-3, INV-4, INV-8, INV-13 |

## Done when

- A single user completes and validates a study from an EODHD fetch to the PDF without any group step.
- While one member edits, a second member can read and add a note but cannot change the study.
- An edit lock left idle is released, and no confirmed entry is lost.
- Each judgment shows the facts it was based on, its author and its date.
- The study and the watchlist survive a restart.
- An archived study leaves the list and the runs, keeps its history, validations and notes, and comes back with « Ressortir » or with a buy of its security; a held security's study cannot be archived (S14).
- A watchlist row creates its study without a request to EODHD (S15).
- A study created by mistake is deleted completely, with its symbol typed again and a reason, and one line in Administration › Journal says who, when and why; a held security's study cannot be deleted (S16).

## Boundaries

- Non-goal: live co-editing, votes and one set of judgments per member.
- Not here: automatic refresh, the parking of new facts after a fetch (« Apply »), the update time and the run log of the "Data provider" page; owner: epic-automatic-data.
- Not here: « Record a review », Home and the events seen per member; owner: epic-warnings-and-reviews.
- Not here: hiding held securities from the watchlist; owner: epic-shared-portfolio.
- Not here: the AI keys and Proposals screens; owner: epic-local-ai-agents (1.1).
- Not here: the takeover of an idle lock by any studies member; left to the owner (screens, section 4).
- Touch point: epic-club-installation — access levels, sessions, the message catalogue and its wording check, the private folder of the SMTP password.
- Touch point: epic-method-rules — zones, forecast-low rules, the default projection and its warnings come from the engine; this epic shows them.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-2, AD-3, AD-5, AD-6, AD-8, AD-9, AD-10, AD-16, AD-17)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 1, 3, 4, 5 and 6
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-ux.md, sections 2 to 5
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-ux.md, sections 1 to 3

## Notes

- Frozen verdicts are compared digit for digit, and a library update can change the last digits of growth rates (about 2e-23, seen with rust_decimal 1.43 on 2026-12-17). E03-REQ-99 rounds the stored figures to 6 decimal places, and E03-REQ-100 compares them with a tolerance of one unit of the sixth decimal.
- Decision: 2026-12-17, on the owner's mandate: the EODHD key is typed by an administrator on a "Data provider" page, never shown again, kept in a file of the private folder like the SMTP password, never in the database, backups or logs. The page belongs to this epic; its update time and run log belong to epic-automatic-data.
- Decision: 2026-12-17, on the owner's mandate: the server sends EODHD requests one at a time with a pause, never in bursts, so that the owner's account is not blocked.
- Decision: 2026-12-17, on the owner's mandate: a lock ends after 15 minutes without input; an administrator can end another member's lock; open pages ask for the lock state every few seconds (5 seconds in the screens document).
- Decision: 2026-12-17, on the owner's mandate: notes need no lock and are never edited; a correction is a new note that names the earlier one. A note may be marked "Concern" (« Réserve »); withdrawing it adds a record.
- Decision: 2026-12-17, on the owner's mandate: facts are fetched on demand only in this epic. Parking new facts after a fetch belongs to epic-automatic-data, but each study revision records which fact revisions it uses (AD-5). A new fetch keeps the fact revisions a study uses; only price and trailing EPS follow.
- Decision: 2026-12-17, on the owner's mandate: the watchlist belongs to this epic. Studied securities appear in it; removing one there never touches its study.
- Decision: 2026-12-17, on the owner's mandate: no separate product document for this epic. The owner's decisions, the study, the shared architecture and the screens document settle its rules.
- Decision: 2026-12-17, lead session on the owner's mandate: a stale price blocks validation; the member refreshes or types the price.
- Decision: 2026-12-17, lead session on the owner's mandate: "without any group step" in Done when accepts that a single user chooses "Edit" once; there is no automatic edit mode.
- Decision: 2026-12-17, lead session on the owner's mandate: an administrator may withdraw the concern of a closed account, with a record.
- Decision: 2026-12-17, slicing: nine stories in build order. An independent review found the first cut of six stories too large for one session each and listed missing requirements. Study creation and entry, projection and chart, validation and notes are now separate stories. The lock shared between two members stays its own story, because it needs two browsers to check. The watchlist goes with the first fetch, so that a fetched company is visible before any study exists.
- Decision: 2026-12-17, the lead session approved the requirements and the nine stories on the owner's mandate, after the independent review and its corrections.
- Source conflict: the present `Study` type of the contract crate comes from the desktop application: its notes can change and its frozen verdict keeps exact figures. E03-REQ-99 and E03-REQ-107 replace both behaviours.
- Assumption: the pause between two EODHD requests is at least one second.
- Assumption: the page sends an activity signal at most once every 30 seconds (E03-REQ-54).
- Assumption: one study for each security; a second creation opens the first (screens, section 4).
- Assumption: a price is stale after 7 calendar days (initiative Notes), for E03-REQ-82 and E03-REQ-96.
- Assumption: until epic-shared-portfolio, the watchlist shows every followed security and every studied one.
- Assumption: a value typed by a member is a fact with that member as its source, kept with its revisions like a fetched one.
- Step for a person: the owner types the EODHD key on the "Data provider" page and fetches one real company, with few requests.
- Decision: 2026-12-21, owner's trial of 0.1.0-rc.2 on NESN.SW, through the lead (changes E03-REQ-39 to 41 and 93): EODHD figures are trusted by default; only figures that automatic plausibility checks flag (a change above 50 % of sales or EPS, a sign change of EPS, interim periods that do not add up, a value missing inside the series, a high below the low) need a member's check and block validation, through a check panel. The study and the PDF show the last 10 fiscal years, never a year before the first one with sales or EPS; older facts stay stored. A figure typed by hand is marked everywhere with its author. Story 10 (E03-REQ-123 to 143).
- Decision: 2026-12-21, owner's trial of 0.1.0-rc.2 on NESN.SW, through the lead: the growth chart shows sales in millions on axes fitted to the values drawn, with "One axis" (default, the NAIC grid) or "Separate axes" (sales left, per-share values right, same height per decade) chosen and saved per member, page and PDF; each judgment shows beside it the values the NAIC form uses for it, in a panel kept in view; every field and parameter has a help bubble, EN and FR. Story 11 (E03-REQ-144 to 158).
- Decision: 2026-12-21, owner's request after 0.1.0-rc.3, through the lead: help bubbles that stand on their own (a plain first sentence that spells out every abbreviation, then the method), abbreviations with their full form on hover and to screen readers, and a glossary page linked from the study and from each bubble, kept consistent with an appendix of the user manual; the tables keep « C/B », the glossary says « C/B, aussi appelé PER ». Story 12 (E03-REQ-159 to 169).
- Decision: 2026-12-22, owner decisions 2026-12-22: a study can be archived as a recorded fact and brought back; no deletion ever; a study whose security is held cannot be archived; a buy or an opening holding of an archived study's security is confirmed after a warning and brings the study back automatically. Story 14 (E03-REQ-187 to 199).
- Decision: 2026-12-22, owner decision 2026-12-22: « Créer l'étude » on watchlist rows without a study, studies level, not on the phone, disabled with its reason for a symbol that EODHD does not know. Story 15 (E03-REQ-200 to 204); the code shows that it costs no EODHD request.
- Owner question Q-D, with the planner's recommended default (2026-12-22): a correction or cancellation of a portfolio entry that makes an archived study's security held again (cancelling a sell) — default: treated like a buy (warning, confirmation flag, bringing back). Alternative: only buys and opening holdings warn; the bringing back still happens.
- Decision: 2026-12-23, owner decisions 2026-12-23: a study can be deleted completely, besides archiving. A studies member deletes a study they created that nobody ever validated; otherwise only an administrator; agents never. Everything of the study goes (entries, validations, notes, proposals of agents, archiving records, review decisions, editing sessions); the security's data stay and a study can be created again. One line in the administration log, without the study's content, with a required reason (rules of a portfolio correction). A dialog says the deletion is final and asks for the symbol, which the server checks. Refused while the security is held now (portfolio lock, then security lock), while another member holds the edit hand, or outside these rules; a security sold out does not prevent it; an archived study can be deleted. A backup made before the deletion still holds the study: restoring it is the only way back. Story 16 (E03-REQ-205 to 216); E03-REQ-191 amended.
