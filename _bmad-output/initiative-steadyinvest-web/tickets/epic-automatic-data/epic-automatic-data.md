---
type: epic
title: "Market data arrives by itself"
parent: "initiative-steadyinvest-web"
covers: [CAP-4]
okrs: []
invariants: [INV-1, INV-2, INV-3, INV-4, INV-5, INV-6, INV-8, INV-9, INV-10]
sources:
  - _bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/owner-decisions.md
companions:
  - _bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md
  - _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md
refined: true
risk: high
---

# Market data arrives by itself

## Description

Prices and exchange rates update every night. New results and splits are shown beside the confirmed study and wait until a member accepts them.

## Outcome

Members open steadyinvest each day on current data, with every judgment exactly as they left it.

## Invariants

- **INV-1 — Judgments are human:** Automatic jobs and AI clients shall never create, change or confirm a judgment in a study.
- **INV-2 — Accepted facts:** A study's verdict and zones shall use only company data that a member accepted, with the latest price and trailing EPS.
- **INV-3 — One editor:** The server shall refuse a study change from anyone who does not hold that study's lock.
- **INV-4 — Nothing erased:** Corrections to portfolio entries and studies shall add a record that names its author and keeps the earlier one.
- **INV-5 — Exact amounts:** The server shall store and calculate prices, quantities, amounts and rates as exact decimals.
- **INV-6 — Unconfirmed split:** IF a share split awaits confirmation, THEN the server shall suspend that security's price alerts.
- **INV-8 — Neutral wording:** Screens, e-mails and PDFs shall state facts without buy or sell advice, in English and in French.
- **INV-9 — Secrets:** The server shall keep provider keys and the SMTP password out of the database, backups and logs.
- **INV-10 — Alert basis:** Zone alerts shall use the forecast band of the last validated study.

## Requirements

### Manual run, pacing and daily budget

- **E04-REQ-01 — Update now:** WHEN an administrator chooses "Update now" on the "Data provider" page, the server shall start a run for every followed or studied security.
- **E04-REQ-02 — One run at a time:** IF a run is going, THEN the server shall refuse a second run with the reason "A run is going".
- **E04-REQ-03 — Phase order:** The server shall run the phases in the order splits, prices, exchange rates, statements, each phase committing its own results.
- **E04-REQ-04 — Prices:** During a run, the server shall fetch each security's closes from its latest stored session, that session included, and store them as traded.
- **E04-REQ-05 — Corrected close:** IF a fetched close differs from the stored close of its session, THEN the server shall add a revision and keep the earlier value.
- **E04-REQ-06 — First prices:** IF no run has stored a close of a security, THEN the server shall fetch its closes of the last 10 years, in one request.
- **E04-REQ-07 — One request at a time:** The server shall keep at most one EODHD request in flight, for runs and members' fetches together.
- **E04-REQ-08 — Pause:** The server shall start an EODHD request at least one second after the end of the previous one. A request of a run waits the longer run pause (E04-REQ-100).
- **E04-REQ-09 — No repeat:** IF an EODHD request of a run fails, THEN the server shall not send it again during that run.
- **E04-REQ-10 — Calls counted:** The server shall count, per provider day, 10 calls for a fundamentals request and 1 for any other request, failed requests included.
- **E04-REQ-11 — Daily budget:** WHEN an administrator saves a daily call budget on the "Data provider" page, the server shall use it in place of 10,000 calls.
- **E04-REQ-12 — Budget reached:** IF a request would pass the daily budget, THEN the server shall not send it, for runs and members' fetches alike.
- **E04-REQ-13 — Key refused:** IF EODHD refuses the key, THEN the server shall stop the run and record "key refused".
- **E04-REQ-14 — Provider limit:** IF EODHD says the account's limit is reached, THEN the server shall send no request before the next provider day, despite any retry delay.
- **E04-REQ-15 — Kept over a restart:** The server shall keep the provider day's call count and a stop until the next provider day across a restart.
- **E04-REQ-16 — Job writes:** The job's database role shall have write rights only on facts, splits, exchange rates, runs and the call count.
- **E04-REQ-17 — Nothing else:** IF the job's role writes study data, a lock, a note, a concern, the watchlist or an account, THEN PostgreSQL shall refuse it.
- **E04-REQ-18 — Judgments untouched:** A run shall never create, change or confirm a judgment, a study revision or a validation.
- **E04-REQ-19 — Run log:** The server shall record each run with its start, end, kind, securities updated, securities failed with their cause, and calls used.
- **E04-REQ-20 — Provider page:** The "Data provider" page shall show the budget, the calls used this provider day and the last 30 runs.
- **E04-REQ-21 — Price follows:** WHEN a run stores a newer close, the watchlist and the verdict bar shall show that price and its session date.

### A new split suspends the security

- **E04-REQ-22 — Split feed:** During a run, the server shall fetch the split feed of each security.
- **E04-REQ-23 — New split:** WHEN the split feed holds a new entry, the server shall record it as awaiting confirmation, with its date, ratio and date first seen.
- **E04-REQ-24 — Earlier splits:** The server shall record as history, not awaiting confirmation, only the splits that the first split feed read for a security lists and that are dated before the first figure held for it.
- **E04-REQ-25 — Every entry:** The server shall ask confirmation for every new entry of the split feed, whatever its ratio.
- **E04-REQ-26 — Confirmed splits only:** The server shall rebase prices only with splits stored as history or confirmed, never with a waiting or rejected split.
- **E04-REQ-27 — Statements held:** WHILE a split of a security awaits confirmation, the statements phase shall skip that security.
- **E04-REQ-28 — Suspended alerts:** WHILE a split of a security awaits confirmation, the server shall mark that security's price alerts as suspended.
- **E04-REQ-29 — Split shown:** WHILE a split awaits confirmation, the watchlist, the study and the "Data provider" page shall show "Split <ratio> of <date> awaiting confirmation. Price alerts suspended."
- **E04-REQ-30 — Verdict hatched:** WHILE a split awaits confirmation, the verdict bar shall hatch the verdict and give the waiting split as its reason.
- **E04-REQ-31 — Validation refused:** IF a split of the security awaits confirmation, THEN the server shall refuse validation of its study with the reason.
- **E04-REQ-32 — Reject:** WHEN a studies member rejects a waiting split, the server shall record the rejection with the member and the date, and end the suspension.

### Scheduled runs

- **E04-REQ-33 — Off by default:** The server shall start no scheduled run until an administrator saves an update time.
- **E04-REQ-34 — Suggested time:** WHEN an administrator turns scheduling on, the "Data provider" page shall suggest 06:00 in the Europe/Zurich time zone.
- **E04-REQ-35 — Time zone:** WHEN an administrator saves the installation's time zone on the "Data provider" page, the server shall count days and the update time in that zone.
- **E04-REQ-36 — Scheduled run:** WHEN the saved update time arrives, the server shall start a run for every followed or studied security.
- **E04-REQ-37 — Scheduling off:** WHEN an administrator turns scheduling off, the server shall start no further scheduled run.
- **E04-REQ-38 — Next run:** The "Data provider" page shall show the update time, the time zone and the next scheduled run, or "Off".
- **E04-REQ-100 — Run pause:** The server shall start an EODHD request of a run at least the run pause after the end of the previous EODHD request, 5 s unless an administrator saves another between 1 and 60 s on the "Data provider" page; a member's request keeps the pause of E04-REQ-08 and goes between two requests of a run.
- **E04-REQ-101 — Run length:** The "Data provider" page shall show the estimated length of a run, two requests a followed or studied security, each after the run pause.

### One security or a selection

- **E04-REQ-102 — Update the selection:** WHEN an administrator ticks securities on the watchlist and chooses "Update the selection", the server shall start a run of kind "selection" over those securities only.
- **E04-REQ-103 — Update one:** WHEN a studies member or an administrator chooses "Update" on a watchlist line, the server shall start a run of kind "one" over that security only.
- **E04-REQ-104 — Same rules:** A run of kind "selection" or "one" shall follow every rule of a run: one run at a time (E04-REQ-02), the phase order (E04-REQ-03), the run pause (E04-REQ-100), the daily budget (E04-REQ-12), the provider-day stop (E04-REQ-14), no price without the split feed read in the same run, and the run log (E04-REQ-19).
- **E04-REQ-105 — Refresh price:** WHEN a studies member chooses "Refresh price" in a study, the server shall start a run of kind "one" over the study's security.
- **E04-REQ-106 — Result of one:** WHEN a run of kind "one" ends within 25 seconds of its start, the page shall show the new price, or the cause that kept the security from being updated; otherwise it shall say that the update goes on.
- **E04-REQ-107 — Kind shown:** The run log and the "Data provider" page shall show the kind of each run: all, selection, one or scheduled.
- **E04-REQ-108 — Levels:** IF a read-only member asks for a run of any kind, or a studies member for a run of kind "selection" or "all", THEN the server shall refuse it and start no run.
- **E04-REQ-109 — Selection checked:** IF a selection is empty or names a security that is neither followed nor studied, THEN the server shall refuse it and start no run.

### Failures, days and staleness

- **E04-REQ-39 — One day:** The server shall take today's date in the installation's time zone for a typed price, "Refresh price", the PDF and the nightly backup.
- **E04-REQ-40 — Kept values:** IF a security's update fails, THEN the server shall keep its last stored values with their dates.
- **E04-REQ-41 — Cause:** The server shall record each failed security's cause: no key, key refused, unknown ticker, limit reached, budget reached, network, provider error or unreadable answer.
- **E04-REQ-42 — Cause on the watchlist:** IF the last update of a security failed, THEN the watchlist line shall show the price date and "Last update failed" with the cause.
- **E04-REQ-43 — Cause in the study:** IF the last update of a studied security failed, THEN the verdict bar shall show the cause beside the price date.
- **E04-REQ-44 — Stopped run:** IF a run stops before its end, THEN the "Data provider" page shall show the cause of the stop above the run log.
- **E04-REQ-45 — No key:** IF no EODHD key is saved, THEN the run shall send no request and record "no key".
- **E04-REQ-46 — Next try:** WHEN a run starts, the server shall try again every security whose last update failed, except those marked "not found".
- **E04-REQ-47 — Not found:** IF EODHD does not know a ticker on 7 runs in a row, THEN the server shall mark it "not found" and stop requesting it.
- **E04-REQ-48 — Asked again:** WHEN a member fetches a ticker marked "not found", the server shall include it in later runs again.
- **E04-REQ-49 — Not found shown:** WHILE a ticker is marked "not found", the watchlist shall show "Not found by the provider since <date>".
- **E04-REQ-50 — One stale rule:** The server shall count a price as stale when its session is more than 7 calendar days before today.
- **E04-REQ-51 — Stale shown:** IF a price is stale, THEN the watchlist line, the verdict bar and the PDF shall mark its date as stale.

### Exchange rates and catch-up

- **E04-REQ-52 — Rates:** During a run, the server shall store the closing rate to CHF of each currency in use, for each session since its latest stored one.
- **E04-REQ-53 — Currencies in use:** The server shall count as in use each quote and statement currency of a followed or studied security, other than CHF.
- **E04-REQ-54 — Rates shown:** The "Data provider" page shall show the latest rate of each currency in use with its session date.
- **E04-REQ-55 — Failed rate:** IF a rate cannot be fetched, THEN the server shall keep the last rate with its date and record the cause in the run log.
- **E04-REQ-56 — Catch-up:** WHEN the server starts after a scheduled update time passed without a finished run, the server shall start a run at once.
- **E04-REQ-57 — Since the last session:** During a catch-up run, the server shall fetch each security's closes and each rate from its latest stored session, in one request each.
- **E04-REQ-58 — Session order:** The server shall store the sessions of one answer oldest first.
- **E04-REQ-59 — Interrupted run:** IF the budget or the provider limit stops a run, THEN the next run shall fetch each security and rate from its latest stored session.
- **E04-REQ-60 — Sessions covered:** The run log shall name the first and the last session that a catch-up run brought.

### New results wait beside the confirmed study

- **E04-REQ-61 — Statements:** During a run, the server shall fetch the statements of each security whose last statements fetch is 7 days old or more.
- **E04-REQ-62 — Daily statements:** WHEN an administrator chooses daily statements on the "Data provider" page, the server shall fetch the statements in every run.
- **E04-REQ-63 — New period:** The server shall detect new results by a period not stored before, never by the provider's filing date.
- **E04-REQ-64 — Interim periods:** The server shall store each interim period with its measured length, and mark "to check" a period that contradicts its year.
- **E04-REQ-65 — Pending facts:** The server shall keep a new or restated yearly fact out of a study's accepted facts until a member applies it.
- **E04-REQ-66 — Computed state:** The server shall compute "New data waiting" from the pending facts, and never write it on the study.
- **E04-REQ-67 — Band:** WHILE a study has pending facts, the study page shall show "<year> results are available. Your judgments are unchanged." with "Review".
- **E04-REQ-68 — List mark:** The studies list and the watchlist shall mark each study that has pending facts.
- **E04-REQ-69 — Latest-data result:** The server shall calculate, from the same judgments, a result with the latest data beside the confirmed result.
- **E04-REQ-70 — Confirmed verdict:** The server shall take the zones, the verdict and the validation from the confirmed result only.
- **E04-REQ-71 — Drafts too:** The server shall keep new facts pending for a draft study as for a validated one.

### A member reviews new data

- **E04-REQ-72 — Review lines:** WHEN a member chooses "Review", the study page shall show each pending value beside the value the study uses, one line each.
- **E04-REQ-73 — Lock needed:** IF a member without the study's lock applies or declines a line, THEN the server shall refuse it and change nothing.
- **E04-REQ-74 — Apply:** WHEN the lock holder applies a line, the server shall record that fact revision as accepted, with the member and the time.
- **E04-REQ-75 — Decline:** WHEN the lock holder declines a line, the server shall record the refusal and stop counting that fact revision as pending.
- **E04-REQ-76 — Confirm or change:** WHEN no line waits, the study page shall show "Confirm" and "Change" on each judgment that the verdict uses.
- **E04-REQ-77 — Verdict held:** WHILE a judgment awaits "Confirm" or "Change", the verdict shall use the facts accepted before the review, hatched with "New data under review".
- **E04-REQ-78 — Switch:** WHEN the last judgment is confirmed or changed, the server shall calculate the verdict from the newly accepted facts.
- **E04-REQ-79 — Confirmation recorded:** WHEN the lock holder confirms a judgment, the server shall record the confirmation with the member, the time and the facts accepted.
- **E04-REQ-80 — Unfinished review:** The server shall count a review as unfinished from its first applied or declined line until each judgment the verdict uses is confirmed or changed.
- **E04-REQ-81 — Validation refused:** IF a review is unfinished, THEN the server shall refuse validation and list "Review of new data" among the blockers.
- **E04-REQ-82 — Validation band:** IF a study holds pending facts, THEN the difference band of the validation shall name the data waiting.
- **E04-REQ-83 — History:** The history shall list each applied line, declined line and confirmed judgment with its author and time.

### A member confirms a split

- **E04-REQ-84 — Confirm:** WHEN a studies member confirms a waiting split, the server shall record the confirmation with the member and the date, and end the suspension.
- **E04-REQ-85 — Before confirming:** WHEN a member asks to confirm a split, the page shall show its ratio, its date and each per-share value before and after.
- **E04-REQ-86 — Statements again:** WHEN a member confirms a split, the server shall fetch the security's statements once, through the paced line.
- **E04-REQ-87 — Fetch failed:** IF the statements cannot be fetched, THEN the server shall refuse the confirmation with the cause and keep the split waiting.
- **E04-REQ-88 — Not yet restated:** IF the latest accepted year's fetched EPS is not yet divided by the ratio, THEN the server shall refuse the confirmation with the reason.
- **E04-REQ-89 — Ratio:** The server shall take a split's ratio as the new shares for one old share, 2 for a 2:1 split.
- **E04-REQ-90 — Rescaled judgments:** WHEN a split of a studied security is confirmed, the server shall add one study revision with each per-share judgment divided by the ratio.
- **E04-REQ-91 — Typed values:** The rescaled revision shall divide each typed per-share fact by the ratio.
- **E04-REQ-92 — Rounding:** The server shall round each rescaled value half up to 6 decimal places.
- **E04-REQ-93 — Accepted periods only:** The rescaled revision shall accept the restated revisions of the periods the study already uses, and leave new periods pending.
- **E04-REQ-94 — Author:** The server shall record the confirming member as the author of the rescaled revision.
- **E04-REQ-95 — Ratios unchanged:** The rescaled revision shall leave the P/E judgments, the growth judgments and the upside/downside ratio unchanged.
- **E04-REQ-96 — Lock held by another:** IF another member holds the study's lock, THEN the server shall refuse the confirmation and name the holder.
- **E04-REQ-97 — Validation kept:** The server shall compare a validation's per-share figures rescaled by the splits confirmed since that validation.
- **E04-REQ-98 — Rescaled band:** The server shall give the last validated forecast band rescaled by the splits confirmed since that validation.
- **E04-REQ-99 — Split in the history:** The history shall list the confirmed split with its ratio, its date and the confirming member.

### Buttons and outcomes (owner's trial of 0.1.0-rc.2)

- **E04-REQ-110 — One button style:** Every button of the application shall take one of two shared styles, filled or outlined, with the pointer cursor, a clearly darker shade on hover and a visible pressed state.
- **E04-REQ-111 — Inactive button:** WHILE a button cannot act, the page shall show it with a grey background, grey text and the not-allowed cursor, mark it `aria-disabled="true"` so that it keeps the focus, and write the reason beside it, in English and in French.
- **E04-REQ-112 — No action when inactive:** IF a member chooses an inactive button, THEN the page shall do nothing.
- **E04-REQ-113 — Working:** WHILE the action of a button is under way, the button shall read "… in progress" and a second choice shall do nothing.
- **E04-REQ-114 — Focus and contrast:** Every button shall keep the focus-visible outline, and its text shall reach WCAG AA contrast (4.5:1) in each state, in light mode.
- **E04-REQ-115 — Budget reached:** IF a member or an administrator asks for a run of one security, of a selection or of all ("Refresh price" included) while the calls of the provider day reach the daily budget, THEN the server shall refuse it with the code `daily_budget_reached`, the calls used and the budget, before any run is created, and the page shall show "Daily budget reached: N calls of M" under the button.
- **E04-REQ-116 — Scheduled run unchanged:** A scheduled run shall keep starting when the budget is reached, and end as `budget_reached` in the log.
- **E04-REQ-117 — Watchlist outcome:** WHEN the watchlist starts a run of a selection or of all securities, it shall follow that run until it ends, show its outcome ("3 securities updated", or "Stopped: daily budget reached"), then read its lines again.
- **E04-REQ-118 — Update all from the watchlist:** The watchlist shall offer administrators "Update all securities" beside "Update the selection", which starts the same run as "Update now"; other members shall not see it, and the server shall refuse it to them.
- **E04-REQ-119 — Backup link:** WHEN the backup that the page asked for is made, the message "The backup is made" shall hold the download link of that backup.
- **E04-REQ-120 — Trailing EPS at confirmation:** WHEN a member confirms a split and the trailing EPS that the confirmation fetched equals the latest stored one, the server shall record it as seen at the confirmation, so that it reads on the new shares.
- **E04-REQ-121 — Latest decision of a split:** The server shall date the decision of a split in use by the latest member decision of the same date and ratio, as the judgment of the splits does.

## Story Coverage Matrix

| Story | Slice | Requirements | Invariants |
| --- | --- | --- | --- |
| **S1** | An administrator runs an update by hand, one paced request at a time, within a daily budget | E04-REQ-01 to 21 | INV-1, INV-4, INV-5, INV-8, INV-9 |
| **S2** | A new split suspends its security until a member decides | E04-REQ-22 to 32 | INV-1, INV-4, INV-6, INV-8 |
| **S3** | An administrator turns on the nightly run in the installation's time zone | E04-REQ-33 to 38, 100, 101 | INV-1 |
| **S9** | A member updates one security, or an administrator a selection (built after S3) | E04-REQ-102 to 109 | INV-1, INV-8 |
| **S4** | A failed update keeps the last dated values and says why | E04-REQ-39 to 51 | INV-2, INV-8, INV-9 |
| **S5** | Exchange rates arrive too, and a stopped server catches up | E04-REQ-52 to 60 | INV-1, INV-4, INV-5 |
| **S6** | New results wait beside the confirmed study | E04-REQ-61 to 71 | INV-1, INV-2, INV-4, INV-5, INV-8 |
| **S7** | A member reviews the new data line by line | E04-REQ-72 to 83 | INV-1, INV-2, INV-3, INV-4, INV-8 |
| **S8** | A member confirms a split and the study moves to the new share basis | E04-REQ-84 to 99 | INV-1, INV-3, INV-4, INV-5, INV-6, INV-10 |
| **S10** | Buttons say whether they act, and the pages say what an update did (owner's trial of 0.1.0-rc.2, built after S8) | E04-REQ-110 to 121 | INV-1, INV-8 |

## Done when

- After a nightly run, prices and rates are current and every stored judgment is unchanged.
- A new fiscal year appears beside the confirmed result and enters the study only after a member accepts it.
- A split suspends the price alerts of its security until a member confirms it.
- A failed update keeps the last dated values and its cause is visible.
- A server stopped for three days catches up, each security from its latest stored session, oldest session first.
- EODHD never receives two requests at once nor two within one second, a day's weighted calls stay within the budget, and a refused key or a reached limit stops the requests.

## Boundaries

- Non-goal: intraday prices and a second data provider.
- Not here: sending e-mails, the digest, the alerts themselves, the failure e-mail to administrators and Home; owner: epic-warnings-and-reviews. This epic records the suspension of a security's price alerts (INV-6) as a state that epic 6 reads, and gives it the rescaled validated band (INV-10).
- Not here: replaying missed days one by one for stops, valuation and alerts (AD-12); owners: epic-shared-portfolio and epic-warnings-and-reviews. This epic stores every missed session.
- Not here: rescaling quantities, costs and stops on a confirmed split, held securities in the run, values in CHF; owner: epic-shared-portfolio. The rates of this epic are its input.
- Not here: "review due" after new interim results; owner: epic-warnings-and-reviews. This epic stores interim periods only.
- Not here: the epic-2 carry-over (backup runs left out of backups, "Back up now" outside the 30-second limit; retrospective of epic 3, B1); the lead schedules it.
- Touch point: epic-shared-studies — the "Data provider" page, the paced line (E03-REQ-08), the fact revisions a study uses (E03-REQ-25, 26), the lock, the verdict bar, the validation blockers and the history.
- Touch point: epic-method-rules — interim periods measured and checked (AD-4) and trailing EPS come from `ingestion`.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md, section Capabilities
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-2, AD-3, AD-4, AD-5, AD-7, AD-8, AD-11, AD-12, AD-16, AD-17)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 3 (Data provider) and 4 (States of a study, Facts and judgments, Validation)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-architect.md, section 5
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-architect.md, section 3
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-naic.md (stale price, split, stale study)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/eodhd-test.md
- retrospective — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies-retrospective.md (G1, B5, duplications)
- deferred — {project-root}/_bmad-output/initiative-steadyinvest/deferred-work.md (two stale notions, UTC days, parked data band)

## Notes

- Decision: 2026-12-18, owner constraint given through the lead: the account is a paid EODHD account; the server sends one request at a time with a pause between two, so that the account is never blocked. The first story makes it testable: one request in flight, at least one second between the end of one and the start of the next, a weighted daily call budget kept across restarts, and a stop on a refused key or a reached limit, tested on recorded EODHD answers without real calls.
- Decision: 2026-12-18, owner constraint given through the lead: a split suspends its security's price alerts until confirmed (INV-6). The alerts belong to epic-warnings-and-reviews; this epic builds the waiting split, its suspension state, its display, and its confirmation or rejection.
- Decision: 2026-12-18, owner constraint given through the lead: e-mails, the digest and the alerts belong to epic-warnings-and-reviews, not here.
- Decision: 2026-12-18, slicing, lead after an independent review: eight stories in build order. The manual run comes first and the scheduler stays off until an administrator saves a time, so the first real run is the owner's "Update now". The split story comes second, before history gathers prices rebased with an unconfirmed split. Scheduling comes third, with the time zone it needs; failures, rates and catch-up, pending results, their review and the split confirmation follow.
- Decision: 2026-12-18, lead: the study-page stories form one lane; the split story (the first of them) starts by moving the lock/poll state and the save queue out of the study page (retrospective of epic 3, G1 and B5).
- Decision: 2026-12-18, lead: the job's role is denied by default (AD-7) and may write only facts, splits, exchange rates, runs and the call count; "New data waiting" is a computed state, never written on the study.
- Decision: 2026-12-18, lead: catch-up works per security from its latest stored session; the day-by-day replay of AD-12 belongs to epics 5 and 6.
- Decision: 2026-12-18, lead: no "Not confirmed" verdict beside the confirmed one; the screens (section 4) do not show it. The latest-data result of AD-5 is calculated for later epics only.
- Decision: 2026-12-18, owner decision applies over r2-architect: a new fiscal year waits for a member even on a draft study. r2-architect proposed that a never-validated study takes new years directly; owner-decisions.md says "enters the study only when a member accepts it" and wins.
- Decision: 2026-12-18, one stale rule (deferred-work, story 3.5; retrospective duplication): a price is stale after 7 calendar days in the installation's time zone (initiative Notes; r2-naic: "one trading day is too strict and breaks on holidays"). `report::price_age` and its trading-day rule give way.
- Decision: 2026-12-18, one day (deferred-work, stories 3.3 and 3.9; retrospective duplication): every "today" of the server comes from one helper in the installation's time zone.
- Decision: 2026-12-18, the "parked data" item of the validation band (screens, section 4, Validation) is the "Validation band" requirement of the review story.
- Source conflict: AD-11 says that `store` keeps prices as traded, while `ingestion` puts each year's high and low price into the shares of the fetch day (`adapters/common.rs`, `rebase_price`, issue #217). Resolution, lead 2026-12-18: daily closes are stored as traded; `ingestion` rebases only with splits stored as history or confirmed, never with a waiting or rejected split; the statements phase skips a security whose split waits; a confirmed split brings the restated facts of the periods already accepted, never a second rescaling.
- Assumption (owner to confirm): statements are checked weekly by default; an administrator may choose daily.
- Assumption (owner to confirm against the subscription): the daily budget is 10,000 weighted calls by default, configurable; 10 calls for fundamentals, 1 for any other request, failed requests included.
- Assumption (owner to confirm): the pause between two EODHD requests is one second.
- Assumption (owner to confirm): a ticker unknown to EODHD on 7 runs in a row is marked "not found" and no longer requested until a member fetches it again.
- Assumption (owner to confirm): an unfinished review blocks validation; pending data without a review does not.
- Assumption (owner to confirm): a confirmed split needs no new validation (r2-naic: "One confirmation, no new validation"); the validation is compared on rescaled figures.
- Assumption (owner to confirm): draft studies keep new data pending too.
- Assumption (owner to confirm): exchange rates are taken against CHF, the currency of the portfolio.
- Assumption (owner to confirm): 06:00 in Europe/Zurich is the time suggested when an administrator turns scheduling on.
- Assumption (owner to confirm): the provider day is the UTC day, on which EODHD resets its daily count.
- Assumption: a security's first prices reach back 10 years; later runs fetch from the latest stored session, that session included.
- Assumption: a run covers the followed and the studied securities; epic-shared-portfolio adds the held ones.
- Assumption: EODHD's daily `close` is the price as traded; the first story checks it on a recorded answer around a known split.
- Assumption: the per-share judgments are the estimated high and low EPS, the recent severe low and the present dividend; P/E and growth have no share basis. Rescaled values are rounded half up to 6 decimal places, as validated figures are (E03-REQ-99).
- Assumption: a studies member confirms or rejects a split; an administrator has that level too.
- Step for a person: the owner chooses "Update now" for the first real run on a few securities and compares the calls used on the "Data provider" page with the EODHD dashboard. Builders use recorded answers and the stand-in only; no provider call with the real key without the owner's say-so.
- Step for a person: the owner confirms a real split once EODHD shows one for a followed security.
- Decision: 2026-12-18, the lead session approved the requirements and the eight stories on the owner's mandate, after the independent review and its corrections.
- Decision: 2026-12-20, lead, owner to confirm after the first real run: an EODHD answer 403 fails its security with the cause "not in the subscription", and the run goes on; after three in a row, the run stops as "key refused". An answer 401 stops the run at once.
- Decision: 2026-12-20, lead, owner to confirm: a split is history only when the first split feed recorded for its security lists it and it is dated before the first figure held for the security (earliest fact, typed or fetched, or its study). Every other entry waits, whatever its date, a corrected ratio of a history entry too. An installation that held figures before it read split feeds follows the same rule at its first feed.
- Decision: 2026-12-20, lead, owner to confirm: a history or confirmed entry that a later feed no longer lists waits again, "no longer listed by the provider", with the verdict hatched. The stored figures stay, and prices are still rebased with it until a member decides. A split moved to another date is never applied twice.
- Decision: 2026-12-20, lead, owner to confirm: an entry dated in the future is shown as announced. It suspends, hatches and blocks from its date (UTC) on, and cannot be rejected before.
- Decision: 2026-12-20, lead, owner to confirm: a security's price is stored only after its split feed was read in the same run. When the feed fails, the price request is not sent, the last values stay and the cause names the split feed; three answers 403 in a row on split feeds stop the run (amended below). "Refresh price" reads the split feed first, on the same line and budget.
- Decision: 2026-12-20, lead, after the last reviews of PR #327: an entry no longer listed whose figures are in use (history or confirmed) cannot be rejected: rejecting it would silently bring back highs and lows on the old shares beside restated earnings per share. It stays waiting, with the verdict hatched, until story 8 adds the decision "keep". The page shows no "Reject" for it and says why in a plain sentence; the server refuses a rejection with `split_in_use`. An entry no longer listed that nothing uses can still be rejected.
- Decision: 2026-12-21, lead (replaces the decisions of 2026-12-20 on moved splits): entries of the same ratio dated within 31 days of each other, chained (A near B and B near C), are one split, whatever the listing. At most one of them is in use: the one with the most recent member decision (a confirmation or a keep); with none, the history entry; every other one in use is replaced, and so is an entry no longer listed that nothing uses beside a decided one. Waiting entries are never in use. Further apart, it is another split of the same ratio, and both may be in use. Confirming beside a history entry of the same split is the member's choice and replaces it. Confirming or keeping beside an entry of the same split whose member decision stands (confirmed and listed, or kept) and in use is refused with `split_beside_another`, which names the other entry; a member undoes nothing by mistake. This is an invariant of `judge`, not only a check at confirmation.
- Decision: 2026-12-20, lead: three answers 403 in a row on split feeds stop the run as "split feeds not in the subscription" (`splits_not_in_plan`), not "key refused"; on prices they stop it as "key refused"; an answer 401 stops it at once as "key refused".
- Decision: 2026-12-20, lead: the title of the list on "Data provider" reads "Splits announced or awaiting a decision", as it lists announced splits too.
- Decision: 2026-12-20, built in story 3 without a human (lead's mandate): one scheduled run for each day of the installation's zone (`runs.scheduled_for`, unique). The run of a day is due at the first moment at or after its update time: on the night the clock goes forward 02:30 arrives as 03:30, on the night an hour repeats the first 02:30. A time saved applies from its next arrival; a day already served gets no second run when the time moves later; a run going at the update time delays the scheduled one until it ends. Turning scheduling off lets a run under way end. A server stopped at the update time does not run on start (story 5). After the review of PR #328: a schedule saved again unchanged keeps counting from its last change; a zone moved far westward after the day's run may leave the next day without a run (manual); a saved zone the server no longer knows starts no run, is logged once and named on the page, and days are then counted in Europe/Zurich. The nightly backup keeps 02:00 UTC until story 4. The image bundles the time zone database.
- Decision: 2026-12-20, lead at the owner's request (owner to confirm the default): runs, scheduled or "Update now", never send long trains of requests at the 1 s pace, so that the account is not blocked as the securities grow. A run waits at least 5 s between the end of one EODHD request and the start of the next, settable from 1 to 60 s on "Data provider" and kept like the budget (E04-REQ-100); the page estimates a run's length (E04-REQ-101). A member's fetch keeps 1 s and gets the line between two run requests, without shortening the run's pause: the run's next request waits its whole pause after the member's ends. The 10 s pause after a cut request and at the start of a process stay. Everything goes through the one line.
- Known limit: 2026-12-21, lead, after PR #328 (no code change): chaining same-ratio entries within 31 days can merge two genuine splits of one ratio about 50 days apart into one, through a stray entry dated between them; only one of them is then in use. Recorded in story 8, which keeps the rule as it is.
- Decision: 2026-12-20, owner request through the lead (owner to confirm): besides the daily automatic run of all securities and "Update now", a member updates one security by hand (for example right after creating it) and an administrator a chosen selection. Selection: an administrator ticks securities on the watchlist and chooses "Update the selection", which starts a run of kind "selection" over those securities only. One security: an "Update" button on each watchlist line, for studies members and administrators, starts a run of kind "one". Both follow every rule of the runs: one run at a time (a second one is refused with "A run is going"), phases in order (splits, then prices; later phases follow as they come), the run pause, the daily budget, the provider-day stop, no price without the split feed read in the same run, and the run log. The log and the "Data provider" page show the kind of each run: all, selection, one, scheduled. Read-only members see no button and the server refuses every kind to them. Story 9 (E04-REQ-102 to 109), built after story 3.
- Decision: 2026-12-20, built in story 9 without a human (lead's mandate), owner to confirm: "Refresh price" in a study becomes the run of kind "one" of its security, so that one security is never updated two ways under two rules; its button and level stay. It now waits the run pause, catches up from the latest stored session, appears in the log and is refused while another run goes; the server waits up to 25 seconds for its end. "Fetch the company" stays a member's fetch outside the runs: it describes a security and stores its statements. The kind "all" keeps its stored code `manual`.
- Decision: 2026-12-21, lead after the review of PR #329 (amends E04-REQ-06 and the story 1 note on where a security starts): while no run has stored a close for a security, any run starts 10 years back, still in one request. The one close of a member's fetch does not count, so that "Update" right after adding a security brings its closes of the last 10 years (the owner's case).
- Decision: 2026-12-21, lead after the review of PR #329: a run refused while another goes names the kind of the run going (all, selection, one, scheduled) and, for a security asked for, whether that run covers it. A run pause above about 20 s makes the 25 s wait of a run of one end with "goes on"; the manuals and the page say so.
- Follow-up, not built (lead, 2026-12-21): a member lane for a run of one beside a long run, so that "Update" and "Refresh price" need not wait for the end of a run of all. To be built when runs regularly exceed about 10 minutes.
- Decision: 2026-12-21, owner's trial of 0.1.0-rc.2, through the lead: one button style for the whole application (inactive in grey with its reason beside it, `aria-disabled`, a working label, hover and press shown); a run asked by hand while the day's budget is reached is refused before it is created (`daily_budget_reached`), the scheduled run keeping its behaviour; the watchlist follows the run it started and offers "Update all securities" to administrators; the backup message holds its link. Story 10 (E04-REQ-110 to 121), with the two leftovers of the review of story 8.
