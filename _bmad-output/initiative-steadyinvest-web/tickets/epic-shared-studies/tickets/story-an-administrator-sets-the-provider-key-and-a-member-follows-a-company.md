---
id: 1
type: story
title: "An administrator sets the provider key and a member follows a company"
parent: epic-shared-studies
covers: [E03-REQ-01, E03-REQ-02, E03-REQ-03, E03-REQ-04, E03-REQ-05, E03-REQ-06, E03-REQ-07, E03-REQ-08, E03-REQ-09, E03-REQ-10, E03-REQ-11, E03-REQ-12, E03-REQ-13, E03-REQ-14, E03-REQ-15]
invariants: [INV-4, INV-5, INV-8, INV-9]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [epic-club-installation]
refined: true
hitl: true
risk: high
---

# An administrator sets the provider key and a member follows a company

## Description

An administrator types the EODHD key once. A member fetches a company, its facts are stored with their provider and date, and the member follows it on the watchlist.

## Requirements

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
- **E03-REQ-12 — Studied securities:** The watchlist shall list every studied security, beside the securities that members follow.
- **E03-REQ-13 — Watchlist line:** The watchlist shall show for each security its price, the date of that price and the zone of its last validation.
- **E03-REQ-14 — Stop following:** WHEN a studies member removes a security from the watchlist, the server shall hide it there and add a record naming that member.
- **E03-REQ-15 — Study kept:** IF a removed security has a study, THEN the server shall keep that study unchanged.

## Invariants & Boundaries

- Binding invariants: `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-8` (Neutral wording), `INV-9` (Secrets)
- Not here: the update time and the run log of the "Data provider" page; epic-automatic-data adds them.
- Must not change: the SMTP password file and its rules (E02-REQ-22).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-01, E03-REQ-02 | Key typed and saved | The page says that a key is saved and never shows it | Browser test |
| E03-REQ-03 | Key saved, then a fetch, a failed fetch and a backup | A database dump, the backup file and the logs do not hold the key; error texts hold no request address | Automated test |
| E03-REQ-04, E03-REQ-09 | Recorded EODHD answer for NESN.SW | Facts stored with security, period or date, currency, provider and date first seen | Automated test on recorded answers |
| E03-REQ-05, E03-REQ-06 | Ticker typed, then the study created | Company name, exchange and both currencies shown; one fundamentals request in total | Automated test counting requests |
| E03-REQ-07 | Unknown ticker; no key; provider error 401; no network | Each gives its reason; the ticker stays in the field; nothing stored | Negative test |
| E03-REQ-08 | Two members fetch at the same time | Requests leave one at a time, with the pause between them | Automated test with a set clock |
| E03-REQ-10 | Second fetch with one value changed | A new revision; the earlier value stays readable | Automated test |
| E03-REQ-11, E03-REQ-13 | Add, restart the server | The line survives the restart with price, date and "—" for the zone | Automated test |
| E03-REQ-12, E03-REQ-14, E03-REQ-15 | Remove a studied security from the watchlist | Hidden from the watchlist; a record names the member; the study is unchanged | Automated test |
| Levels | A read-only member calls fetch and watchlist commands | Refused; nothing changes | Negative test |

Verify: The owner types the key, adds NESN.SW to the watchlist and sees its price and date, also after a restart of the server.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-3, AD-16, AD-17)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 3 and 4 (Creating a study)
- decisions — {project-root}/_bmad-output/initiative-steadyinvest-web/owner-decisions.md

## Notes

- Step for a person: the owner types their EODHD key and fetches one real company, with few requests.
- Check beyond the criteria (high risk): search the whole private volume, the database dump and one day of logs for the key text.
- Assumption: the pause between two EODHD requests is at least one second (epic Notes).
- Assumption: until the portfolio epic, the watchlist shows every followed security and every studied one.
