---
id: 9
type: story
title: "A member updates one security, or an administrator a selection"
parent: epic-automatic-data
covers: [E04-REQ-102, E04-REQ-103, E04-REQ-104, E04-REQ-105, E04-REQ-106, E04-REQ-107, E04-REQ-108, E04-REQ-109]
invariants: [INV-1, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [3]
refined: true
hitl: false
risk: medium
---

# A member updates one security, or an administrator a selection

## Description

Besides the daily run of every security and "Update now", a member updates one security from its watchlist line, for example right after adding it, and an administrator updates the securities ticked on the watchlist. Both are runs, under every rule of the runs, and the log names the kind of each run. "Refresh price" in a study starts the same run for its security.

## Requirements

- **E04-REQ-102 — Update the selection:** WHEN an administrator ticks securities on the watchlist and chooses "Update the selection", the server shall start a run of kind "selection" over those securities only.
- **E04-REQ-103 — Update one:** WHEN a studies member or an administrator chooses "Update" on a watchlist line, the server shall start a run of kind "one" over that security only.
- **E04-REQ-104 — Same rules:** A run of kind "selection" or "one" shall follow every rule of a run: one run at a time (E04-REQ-02), the phase order (E04-REQ-03), the run pause (E04-REQ-100), the daily budget (E04-REQ-12), the provider-day stop (E04-REQ-14), no price without the split feed read in the same run, and the run log (E04-REQ-19).
- **E04-REQ-105 — Refresh price:** WHEN a studies member chooses "Refresh price" in a study, the server shall start a run of kind "one" over the study's security.
- **E04-REQ-106 — Result of one:** WHEN a run of kind "one" ends within 25 seconds of its start, the page shall show the new price, or the cause that kept the security from being updated; otherwise it shall say that the update goes on.
- **E04-REQ-107 — Kind shown:** The run log and the "Data provider" page shall show the kind of each run: all, selection, one or scheduled.
- **E04-REQ-108 — Levels:** IF a read-only member asks for a run of any kind, or a studies member for a run of kind "selection" or "all", THEN the server shall refuse it and start no run.
- **E04-REQ-109 — Selection checked:** IF a selection is empty or names a security that is neither followed nor studied, THEN the server shall refuse it and start no run.

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-8` (Neutral wording)
- Must not change: "Update now", the scheduled run and every rule of the runs (stories 1 to 3); "Fetch the company" stays the way to describe a new security and store its statements, outside the runs, and a run does not replace it.
- Changes: "Refresh price" keeps its button and its level, and becomes the run of kind "one" of its security: it waits the run pause between its two requests, appears in the run log, catches up from the latest stored session, and is refused with "A run is going" while another run goes.
- Read-only members see no update button and no box to tick; a studies member sees "Update" on each line and no box to tick.
- Not here: the cause of a failed update on the watchlist line and in the verdict bar (story 4); rates and statements in a run (stories 5 and 6), which join the runs of every kind as they come.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E04-REQ-102 | Administrator ticks two of three followed securities, "Update the selection" | One run of kind "selection"; requests for those two only, split feed before price | Automated test, stand-in |
| E04-REQ-103 | Studies member, "Update" on one line | One run of kind "one"; split feed then price of that security only | Automated test, stand-in |
| E04-REQ-104 | A run going, then "Update" or "Update the selection" | Refused with "A run is going"; no second run | Automated test; browser test |
| E04-REQ-104 | Selection of two, set clock | Run requests never less than the run pause apart | Automated test, set clock |
| E04-REQ-104 | Budget with room for one request | The run stops "daily budget reached"; nothing else sent | Automated test |
| E04-REQ-104 | Provider limit reached today | No request; the run stops "limit of the EODHD account reached" | Automated test |
| E04-REQ-104 | Split feed of the security fails | No price request; the cause names the split feed | Automated test |
| E04-REQ-105 | "Refresh price" in a study | A run of kind "one" of its security in the log; the new price shown | Automated test; browser test |
| E04-REQ-106 | Run ends at once / fails / still going after 25 s | New price shown / the cause shown / "The update goes on" | Automated test |
| E04-REQ-107 | Runs of the four kinds | The log shows all, selection, one and scheduled, in both languages | Automated test; browser test |
| E04-REQ-108 | Read-only member: one, selection, all; studies member: selection, all | Refused `not_allowed`, no run; no button nor box shown | Negative test; browser test |
| E04-REQ-109 | Empty selection; an unknown or unfollowed security | Refused, no run | Negative test |
| Flows | Selection and one, English and French, phone width | Buttons, boxes and messages work and read in both languages | Browser test |

Verify: The owner adds a security, chooses "Update" on its line and finds its closes and a run of kind "one" in the log; then ticks two securities and finds a run of kind "selection".

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-automatic-data/epic-automatic-data.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-7, AD-12)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 3 (Watchlist, Data provider)
- code — {project-root}/crates/services/src/updates.rs (`start_run`, `RunKind`, `Work::securities_of`)

## Notes

- Decision: 2026-12-20, owner request through the lead (owner to confirm): besides the daily run and "Update now", a member updates one security by hand and an administrator a selection. Each is a run of its own kind under every rule of the runs.
- Decision: 2026-12-20, built without a human (lead's mandate), owner to confirm: "Refresh price" in a study becomes the run of kind "one" of its security, so that one security is never updated two ways under two rules. Its button stays; it waits the run pause between its two requests, catches up from the latest stored session instead of the last days, appears in the log, and is refused while another run goes. The server waits up to 25 seconds for its end, then the page says that the update goes on.
- Decision: 2026-12-20, built without a human: "Fetch the company" stays a member's fetch outside the runs. It describes a security and stores its statements and one price; a run cannot do that for a security never fetched. After adding a security, "Update" brings its closes of the last 10 years: while no run has stored a close for a security, any run starts 10 years back, in one request, whatever a fetch stored (lead, 2026-12-21, E04-REQ-06 amended).
- Decision: 2026-12-20, built without a human: the kind "all" keeps its stored code `manual`; only its words change.
