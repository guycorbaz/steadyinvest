---
id: 15
type: story
title: "A member creates the study from the watchlist"
parent: epic-shared-studies
covers: [E03-REQ-200, E03-REQ-201, E03-REQ-202, E03-REQ-203, E03-REQ-204]
invariants: [INV-8]
sources: ["owner decisions 2026-12-22"]
context: [_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [14]
refined: true
hitl: false
risk: low
---

# A member creates the study from the watchlist

## Description

A security on the watchlist without a study shows its symbol, price and zone « — », but no way to
study it: the member goes to « Nouvelle étude », types the symbol again and fetches the company
again. The owner decided on 2026-12-22 that a watchlist row without a study offers « Créer
l'étude », which calls the existing creation with the row's symbol and opens the new study.

The code today: `create_study` builds the study from the stored facts of the security and "asks
the provider nothing" (`crates/services/src/studies.rs`, `Services::create_study`;
`crates/store/src/studies.rs`, `create_study`, which answers `UnknownSecurity` when no fetch
described the security). The page « Nouvelle étude » first calls `look_up`, which sends EODHD three
requests, the fundamentals, the daily prices and the split feed (`crates/services/src/provider.rs`,
`fetch_company`; 12 calls of the daily budget), then `create_study`. A watchlist row
already has its facts, from the member's fetch or from a run.

## Requirements

- **E03-REQ-200 — Create from the row:** Each watchlist row whose security has no study shall offer « Créer l'étude » / "Create the study" to a member with the studies level; it shall call the study creation from the stored facts with the row's symbol and open the study; IF another member created it meanwhile, THEN it shall open that study and say it already existed.
- **E03-REQ-201 — Not found:** IF the provider marks the security not found (`not_found_since`), THEN the button shall be disabled with the written reason « EODHD ne connaît pas ce symbole depuis le dd.mm.yyyy : pas d'étude possible. » / "EODHD has not known this symbol since dd.mm.yyyy: no study possible.", following the shared Button rules (the reason is read by keyboard and screen reader).
- **E03-REQ-202 — No data yet:** IF no fetch has described the security yet (a candidate accepted from an agent before the night's run), THEN the button shall be disabled with the reason « Pas encore de données : mettre à jour la ligne ou attendre la mise à jour de la nuit. » / "No data yet: update the row or wait for the night's update."
- **E03-REQ-203 — Who and where:** The button shall be absent for a read-only member and hidden below 640 px, like every entry of the watchlist (UX review, item 4); a row whose study exists, archived or not, shows its link and no button.
- **E03-REQ-204 — No provider request:** Creating from the row shall send no request to EODHD: it uses the stored facts only, where « Nouvelle étude » fetches the company first (three requests: fundamentals, daily prices, split feed; 12 calls of the budget).

## Invariants & Boundaries

- Binding invariants: `INV-8` (neutral wording, EN and FR, from the catalogue).
- Must not change: the creation rules of E03-REQ-16 to 19 (one study per security, the facts' latest revisions); « Nouvelle étude »; the watchlist's other buttons.
- Not here: creating an empty study from the row (a row always has a stored security); creating several studies at once.

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E03-REQ-200 | Studies member clicks « Créer l'étude » on a fetched row | Study created from the stored facts and opened; the row now links to it | Browser test; service test (DB) |
| E03-REQ-200 | Ben created the study a second before | Ann's click opens Ben's study and says it existed | Service test (DB) |
| E03-REQ-201 | Row marked not found since 10.12.2026 | Button disabled with the reason and date; reason reached by keyboard | Browser test |
| E03-REQ-202 | Row followed from an accepted candidate, never fetched | Button disabled with the reason; « Mettre à jour » still offered | Browser test |
| E03-REQ-203 | Read-only member; 390 px; row with an archived study | No button; no button; link « étude archivée » | Browser test |
| E03-REQ-204 | Click with a recording provider stub | Zero provider requests; the call counter unchanged | Service test with the provider stub |

Verify: The owner follows a new security from the watchlist, waits for its data, clicks « Créer
l'étude » on its row and lands on its study; the « Data provider » page shows no request for that
click.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-studies/epic-shared-studies.md
- source — owner decisions 2026-12-22
- code — {project-root}/crates/services/src/studies.rs (`create_study`), {project-root}/crates/store/src/studies.rs (`create_study`, `Creation::UnknownSecurity`), {project-root}/crates/services/src/provider.rs (`look_up`), {project-root}/crates/services/src/updates.rs (`not_found_since`), {project-root}/web/src/routes/watchlist/+page.svelte, {project-root}/web/src/routes/studies/new/+page.svelte
- predecessors — story 14 (a row's study may be archived)

## Notes

- Decision: 2026-12-22, owner decision 2026-12-22: « Créer l'étude » on watchlist rows without a study; studies level only; hidden on the phone; disabled with its written reason for a security that the provider does not know.
- Finding: 2026-12-22, planner, from the code: the creation costs no EODHD request (`create_study` reads stored facts), so the button is cheaper than « Nouvelle étude », whose `look_up` sends three requests (12 calls).
- Decision: 2026-12-22, planner: a row never fetched (no profile) disables the button with its own reason, because the creation would answer `unknown_security`.
