---
id: 8
type: story
title: "A member confirms a split and the study moves to the new share basis"
parent: epic-automatic-data
covers: [E04-REQ-84, E04-REQ-85, E04-REQ-86, E04-REQ-87, E04-REQ-88, E04-REQ-89, E04-REQ-90, E04-REQ-91, E04-REQ-92, E04-REQ-93, E04-REQ-94, E04-REQ-95, E04-REQ-96, E04-REQ-97, E04-REQ-98, E04-REQ-99]
invariants: [INV-1, INV-3, INV-4, INV-5, INV-6, INV-10]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [7]
refined: true
hitl: true
risk: high
---

# A member confirms a split and the study moves to the new share basis

## Description

A member confirms a waiting split; the server fetches the statements again and adds one revision with the per-share judgments and typed values rescaled, in that member's name. P/E, growth and the ratio stay as they were.

## Requirements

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

## Invariants & Boundaries

- Binding invariants: `INV-1` (Judgments are human), `INV-3` (One editor), `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-6` (Unconfirmed split), `INV-10` (Alert basis)
- Not here: quantities, costs and stops; owner: epic-shared-portfolio. Zone alerts on the rescaled band (INV-10); owner: epic-warnings-and-reviews.
- Must not change: a split is rescaled once — provider per-share facts come restated from the new fetch, never multiplied a second time (epic Notes, source conflict).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E04-REQ-84 | Studies member confirms | Confirmation recorded with member and date; suspension ended | Automated test |
| E04-REQ-85 | Ask to confirm 2:1 | Dialog shows ratio, date and each per-share value before and after | Browser test |
| E04-REQ-86, E04-REQ-87 | Recorded statements answer; then a network failure | One paced request; on failure refused with the cause, split still waiting | Automated test on fixtures |
| E04-REQ-88 | Recorded answer whose latest EPS is not yet divided by 2 | Refused with the reason "The provider has not restated the figures yet"; split still waiting | Negative test |
| E04-REQ-89, E04-REQ-90, E04-REQ-92, E04-REQ-94 | Validated study, 2:1 and 1.036 | One revision; estimated EPS, severe low and dividend divided by 2 and by 1.036, rounded half up to 6 places; author = member | Automated test |
| E04-REQ-91 | A typed per-share price of a year | Divided by the ratio in the same revision | Automated test |
| E04-REQ-93 | Answer with restated 2020–2025 and a new 2026 | 2020–2025 restated revisions accepted; 2026 pending | Automated test |
| E04-REQ-95 | Same | P/E, growth and upside/downside ratio equal within 0.000001 | Automated test |
| E04-REQ-96 | Another member holds the lock | Refused; holder named | Negative test |
| E04-REQ-97, E04-REQ-98 | Same validated study | Stays "Validated"; the comparison shows rescaled figures as same; `services` gives the rescaled band | Automated test |
| E04-REQ-99 | History | "Split 2:1 of <date> confirmed by <member>" | Browser test |
| No study | Confirm a split of a followed security without study | Confirmation recorded; no revision | Automated test |

Verify: The owner confirms a real split of a studied security: the estimated EPS is divided by the ratio, the zone and the upside/downside ratio stay, the study stays validated, and the history names the split.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-automatic-data/epic-automatic-data.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-5, AD-8, AD-9, AD-11)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 4 (Reading and editing, Validation, History)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-naic.md (split: rescale every per-share figure, one confirmation, no new validation)

## Notes

- Step for a person: the owner confirms a real split, once EODHD shows one for a followed security, and checks the rescaled values against the company's announcement.
- Decision: 2026-12-18, lead: only periods already accepted take their restated revisions; typed per-share values are rescaled in the same revision; a provider not yet restated refuses the confirmation.
- Assumption: no new validation after a confirmed split (r2-naic); the validation is compared on rescaled figures (epic Notes).
- Assumption: the per-share judgments are estimated high and low EPS, recent severe low and present dividend (epic Notes).
- Assumption: the confirming member need not hold the lock beforehand; the server takes and ends it within the confirmation when nobody holds it.
- For this story: a split that the provider moves to another date exists as a pair, the old entry "no longer listed" and still in use, and the new one waiting. Confirming the new one replaces the old one; when the old one was history or confirmed already, the judgments are on the new shares and must not be rescaled a second time.
- For this story: confirming an entry no longer listed means "keep it": it records the decision and rescales nothing that it rescaled before. An announced split cannot be confirmed before its date.
- For this story: until it is built, the rejection dialog and the user manual tell members to leave a genuine split waiting; both change here.
- For this story (lead, 2026-12-20, review of PR #327): an entry no longer listed whose figures are in use (history or confirmed) cannot be rejected; it shows no "Reject" but a sentence saying why, and the server refuses with `split_in_use`. It waits, hatched, until this story adds "keep"; the page, both manuals and the refusal change here.
- For this story (lead, 2026-12-21, replaces the notes of 2026-12-20 on moved splits): same-ratio entries chained within 31 days are one split, and `judge` keeps at most one of them in use: the most recent member decision wins, else the history entry; the others are replaced (`MOVED_WITHIN_DAYS`, `crates/store/src/splits.rs`). Confirming beside a history entry replaces it. `Store::confirm_split` and `Services::confirm_split` (built ahead, no route yet) refuse beside an entry of the same split whose member decision stands and is in use (`Confirmation::BesideAnother`, `split_beside_another` {date, ratio}); the page must show that refusal with the date in the member's format, and say that confirming beside a history entry replaces it.
- Known limit (lead, 2026-12-21, after PR #328, no code change): chaining can merge two genuine same-ratio splits about 50 days apart into one split, through a stray entry dated between them (A near the stray, the stray near B, A and B more than 31 days apart). `judge` then keeps only one of them in use. This story leaves the rule as it is; a member who sees it leaves the second split waiting and tells an administrator. A fix, if one is needed, decides by listing and member decisions rather than by chaining.
- From story 7: apply and decline are refused with split_waiting while a split suspends the security; the rescaled revision opens no review of new data unless its target starts with apply: or decline: (services::review::walk), and a fact declined for a study (study_fact_decisions) stays declined after the confirmation unless story 8 decides otherwise.
- From the review of PR #334: services::review::held puts back, for each figure whose fact in use was applied since the review started, the pin and tag of revision start-1, matched by (kind, period). When story 8 repins rescaled facts during an unfinished review, held must still match figures by (kind, period) and should hold the rescaled counterpart of the start pin, not the pre-split fact; add a test with a split confirmed mid-review.
