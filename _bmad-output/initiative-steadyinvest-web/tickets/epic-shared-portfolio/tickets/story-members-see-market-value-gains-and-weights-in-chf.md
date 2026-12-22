---
id: 4
type: story
title: "Members see market value, gains and weights in CHF, and an incomplete total says why"
parent: epic-shared-portfolio
covers: [E05-REQ-46, E05-REQ-47, E05-REQ-48, E05-REQ-49, E05-REQ-50, E05-REQ-51, E05-REQ-52, E05-REQ-53, E05-REQ-54, E05-REQ-55]
invariants: [INV-5, INV-8]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [3]
refined: true
hitl: false
risk: medium
---

# Members see market value, gains and weights in CHF, and an incomplete total says why

## Description

Each holding shows its latest close with its date, its market value and unrealised gain in CHF and in the quote currency, its weight in the whole portfolio, cash included, and the zone of its latest validation. A missing or stale price or rate marks the totals and the weights as incomplete and names the cause.

## Requirements

- **E05-REQ-46 — Market value:** The server shall compute each holding's market value as its quantity times the latest stored close, in the main currency for a price quoted in hundredths, times the latest stored rate to CHF.
- **E05-REQ-47 — Unrealised gain:** The Portfolio page shall show each holding's unrealised gain as market value minus cost, in CHF and in the quote currency, with its sign and a word, never by colour alone.
- **E05-REQ-48 — Weight:** The server shall compute each holding's weight, and the weight of cash, as a share of the portfolio's market value in CHF, cash included.
- **E05-REQ-49 — Totals:** The Portfolio page shall show the portfolio's market value, the cost of the holdings, their unrealised gain and the cash, in CHF.
- **E05-REQ-50 — Price shown:** The Portfolio page shall show each holding's latest close with the date of its session, and mark a stale price as stale (E04-REQ-50).
- **E05-REQ-51 — Stale rate:** The server shall count a rate as stale when its session is more than 7 calendar days before today.
- **E05-REQ-52 — Incomplete:** IF a holding has no price or a stale price, or a holding or a bank account has no rate to CHF or a stale one, THEN the Portfolio page shall mark the totals and the weights as incomplete and name each cause.
- **E05-REQ-53 — Zone:** The Portfolio page shall show for each holding the zone of its latest validation at the latest price, as the studies list reads it, or "—" without a validation.
- **E05-REQ-54 — Server values:** The server shall calculate every value, gain, weight and total of the Portfolio page; the browser shall calculate none.
- **E05-REQ-55 — Order:** The holdings list shall be ordered by weight, highest first, and each column shall be sortable as on the studies list.

## Invariants & Boundaries

- Binding invariants: `INV-5` (Exact amounts), `INV-8` (Neutral wording)
- Must not change: the zone, the position in the range and the stale rule as the studies list computes them (story 3.13, E04-REQ-50); one server computation serves both pages.
- Not here: the 20 % concentration mark and e-mail (epic 6); realised gains, returns and benchmark (not in 1.0); the provisional state of a holding with a waiting split (S7).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E05-REQ-46, 47 | 100 shares bought USD 100 at 0.90 (cost CHF 9,000); close USD 120, rate 0.72 | Value CHF 8,640; gain −360 CHF ("loss") and +2,000 USD ("gain") (worked example C) | Automated test; browser test |
| E05-REQ-46 | London share quoted 250 GBX, 100 shares, GBPCHF 1.10 | Value CHF 275.00 | Automated test |
| E05-REQ-48 | Ten holdings of cost 10,000, one now worth 60,000, others 10,000, no cash | Weight of the winner 40.0 % (worked example B), not 10 % | Automated test |
| E05-REQ-48, 49 | Holdings 9,000 and cash 1,000 | Weights 90 % and 10 %; totals shown | Automated test |
| E05-REQ-50, 52 | Close 8 days old (set clock); a holding never priced; a bank account in a currency without a rate | Each named under "Incomplete"; « (stale) » beside the date; totals and weights marked | Automated test; browser test |
| E05-REQ-51, 52 | Rate 8 days old | Counted stale; total incomplete | Automated test |
| E05-REQ-53 | Held security with a validated study in the buy zone; one without a study | "Buy zone" as on the studies list; "—" | Automated test; browser test |
| E05-REQ-54 | JSON of the page | Every value as an exact string from the server; the page code computes none | Code review; automated test |
| E05-REQ-55 | Default order; sort by gain, then by symbol | Highest weight first; each column sorts with `aria-sort` | Browser test |
| E05-REQ-47 | Screen in grey scale | A gain and a loss differ by sign and word | Browser test |

Verify: The owner opens the Portfolio page after the night's update and finds for each holding its close and date, value, gain and weight in CHF; he turns off the update for a week of set clock in a test installation and sees "Incomplete" with the stale prices named.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-portfolio/epic-shared-portfolio.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-10, AD-11, AD-12: a failed security marks the total as incomplete)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, section 3 (Studies list, built story 3.13, for the zone and the stale mark)
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r1-finance.md, section 2 (defect D3; worked examples B and C)
- code — {project-root}/crates/services/src/studies.rs (`PRICE_STALE_DAYS`, stale rule)

## Notes

- Assumption: the latest close is read through the confirmed splits, as on the studies list; S7 adds the waiting split.
- Assumption: a phone shows the holdings as cards with symbol, value, gain, weight and zone, unsorted (owner: no phone work beyond reading).
- Note (2026-12-22, story 2): trade prices and the quote currency of a trade are stored in the main unit (GBP), while the stored closes of a London security stay in GBX; a market value converts the close to the main unit first (`subunit_major`).
- Note (2026-12-22, story 4 build): checked in the code, the closes that a fetch or an update stores for a London security are already in GBP (`fetch_closes` divides by 100, labelled with the profile's GBP quote currency); only a price typed in a study created in GBX is stored in pence. The value reads each close by its own currency label, so neither case is converted twice.
