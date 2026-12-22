---
id: 1
type: story
title: "Members keep the group's cash in bank accounts, and correct an entry without erasing it"
parent: epic-shared-portfolio
covers: [E05-REQ-01, E05-REQ-02, E05-REQ-03, E05-REQ-04, E05-REQ-05, E05-REQ-06, E05-REQ-07, E05-REQ-08, E05-REQ-09, E05-REQ-10, E05-REQ-11, E05-REQ-12, E05-REQ-13, E05-REQ-14, E05-REQ-15, E05-REQ-16, E05-REQ-17, E05-REQ-18, E05-REQ-19, E05-REQ-20, E05-REQ-21, E05-REQ-22, E05-REQ-23, E05-REQ-24, E05-REQ-25, E05-REQ-41, E05-REQ-90]
invariants: [INV-4, INV-5, INV-8, INV-13, INV-14]
context: [_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md, _bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md]
after: [epic-club-installation, epic-automatic-data, epic-local-ai-agents]
refined: true
hitl: false
risk: high
---

# Members keep the group's cash in bank accounts, and correct an entry without erasing it

## Description

A new "Portfolio" page holds the group's bank accounts, each in one currency, with deposits, withdrawals and transfers. A deposit names its contributor, chosen without asking when one member is open. Any entry is corrected or cancelled by a reversal that keeps it, and the entries list shows both with their authors.

## Requirements

- **E05-REQ-01 — Portfolio page:** The web application shall show a "Portfolio" page, reached from the top bar, to every signed-in member.
- **E05-REQ-02 — Create a bank account:** WHEN a member with the studies level creates a bank account with a name and a currency, the server shall store it with its author.
- **E05-REQ-03 — Bank account name:** IF a bank account name is empty, longer than 60 characters or already used by another bank account, THEN the server shall refuse it.
- **E05-REQ-04 — Bank account currency:** IF a bank account currency is not an active ISO 4217 currency code in three capital letters, THEN the server shall refuse it; since the currency never changes, the create form shall ask the member to confirm it.
- **E05-REQ-05 — Rename:** WHEN a member renames a bank account, the server shall add a record with the new name and its author and keep the earlier name.
- **E05-REQ-06 — One bank account:** WHILE the portfolio holds a single bank account, the entry forms shall use it without asking for one.
- **E05-REQ-07 — Deposit:** WHEN a member with the studies level records a deposit with a bank account, a date, an amount and a contributor, the server shall add the amount to that account's cash.
- **E05-REQ-08 — Withdrawal:** WHEN a member with the studies level records a withdrawal with a bank account, a date, an amount and the member it is paid to, the server shall take the amount from that account's cash.
- **E05-REQ-09 — Contributor:** The server shall accept as contributor of a deposit, or payee of a withdrawal, only a member account, open or closed.
- **E05-REQ-10 — One active member:** WHILE a single member account is open, the deposit and withdrawal forms shall name that member without asking.
- **E05-REQ-11 — Amount:** IF an amount is not positive or has more than 2 decimals, THEN the server shall refuse the entry.
- **E05-REQ-12 — Future date:** IF an entry is dated after today in the installation's time zone, THEN the server shall refuse it.
- **E05-REQ-13 — Transfer:** WHEN a member records a transfer with a date, the bank account it leaves, the amount leaving, the bank account it reaches and the amount arriving, the server shall move the cash between the two accounts.
- **E05-REQ-14 — Same currency:** IF a transfer joins two bank accounts of the same currency and the two amounts differ, THEN the server shall refuse it.
- **E05-REQ-15 — Cash shown:** The Portfolio page shall show each bank account's cash in its currency and in CHF, and the total cash in CHF.
- **E05-REQ-41 — Rates of the accounts:** Every run that reads rates shall read the rate to CHF of each bank account's currency other than CHF.
- **E05-REQ-90 — No rate yet:** IF a bank account's currency has no stored rate to CHF, THEN the Portfolio page shall show its cash in CHF as "no rate" and say that the total cash leaves it out.
- **E05-REQ-16 — Negative cash:** IF a bank account's cash falls below zero on any date, THEN the Portfolio page shall mark that account "negative cash" with the first date of its current or latest period below zero (and that period's end, if it ended), never a span that covers days above zero, and the server shall still record the entry.
- **E05-REQ-17 — Correct:** WHEN a member corrects an entry, the server shall add, in one transaction, a reversal that names the corrected entry and its author, and the replacement entry, and shall keep the corrected entry.
- **E05-REQ-18 — Cancel:** WHEN a member cancels an entry, the server shall add a reversal that names the cancelled entry and its author, without a replacement.
- **E05-REQ-19 — Reason:** IF a correction or a cancellation carries no reason, THEN the server shall refuse it.
- **E05-REQ-20 — Once:** IF an entry was already corrected or cancelled, THEN the server shall refuse another correction or cancellation of it and name who made the first one.
- **E05-REQ-21 — Entries:** The Portfolio page shall list every entry, newest first, with its kind, date, bank account, amounts, author, recorded moment and reason, and link each reversal to the entry it reverses and to its replacement.
- **E05-REQ-22 — Repeated command:** IF the same command key arrives twice, THEN the server shall record the entry once and answer the second request as the first.
- **E05-REQ-23 — Read-only:** IF a member with the read-only level records, corrects or cancels an entry or changes a bank account, THEN the server shall refuse it with `not_allowed`.
- **E05-REQ-24 — No agent:** The server shall offer no agent function that reads or writes portfolio data, bank accounts or entries.
- **E05-REQ-25 — Phone:** WHILE the screen is narrow, the Portfolio page shall be readable and shall offer no entry form.

## Invariants & Boundaries

- Binding invariants: `INV-4` (Nothing erased), `INV-5` (Exact amounts), `INV-8` (Neutral wording), `INV-13` (Same rights for agents), `INV-14` (Portfolio access by key)
- Must not change: the agent surface (`AgentFunction::ALL`, `Permission::open_to_agents`) gains nothing; the top bar still holds on one line in French at 1280 px.
- Not here: buys, sells, holdings (S2), opening balances (S3), values in CHF beyond the cash (S4), dividends and fees (S5).

## Verification

| Case / ID | Input / Condition | Expected Observable Output | Check Method |
| --- | --- | --- | --- |
| E05-REQ-01 | Read-only, studies and administrator members sign in | "Portfolio" in the top bar for all three; the bar holds on one line in French at 1280 px | Browser test |
| E05-REQ-02, 03, 04 | Create "UBS CHF" in CHF; empty name; 61 characters; "ubs chf" again; currency "chf", "CHFX" | First stored with its author; the others refused, nothing stored | Automated test; negative test |
| E05-REQ-05 | Rename "UBS CHF" to "UBS club" | New name shown; history keeps both names with authors | Automated test |
| E05-REQ-06 | One bank account, deposit form | No bank account field; the deposit goes to that account | Browser test |
| E05-REQ-07, 08, 15 | Deposit CHF 10,000, withdrawal CHF 1,500 | Cash 8,500.00 in the account and in total | Automated test; browser test |
| E05-REQ-09, 10 | Two open members: deposit without contributor; contributor not a member. One open member, one closed | Refused; refused; with one open member the form shows no contributor field and records that member | Negative test; browser test |
| E05-REQ-11, 12 | Amount 0, −5, 10.005; date tomorrow (installation zone, set clock) | Refused, nothing stored | Negative test |
| E05-REQ-13, 14 | Transfer CHF 1,000 from "UBS club" to "UBS USD" arriving USD 1,130; transfer CHF to CHF with 1,000 and 999 | Both cashes move; the second refused | Automated test; negative test |
| E05-REQ-41, 90 | "UBS USD" bank account; before and after a run that reads rates (recorded answers) | Before: cash in CHF "no rate", total cash says it leaves it out; after: USDCHF read and the cash in CHF shown | Automated test; browser test |
| E05-REQ-16 | Withdrawal of 2,000 dated before the deposit of 10,000 | Recorded; the account shows "negative cash since <date>" until the deposit date | Automated test; browser test |
| E05-REQ-17, 21 | Correct the deposit of 10,000 to 12,000 with reason "typing error" | Three entries listed: the first, its reversal naming it and its author, the replacement; cash 10,500 | Automated test; browser test |
| E05-REQ-18 | Cancel the withdrawal with a reason | Reversal listed; cash back by 1,500 | Automated test |
| E05-REQ-19, 20 | Correction without reason; second correction of the same first entry | Refused; refused naming who corrected it first | Negative test |
| E05-REQ-22 | Same deposit sent twice with one command key (network retry) | One entry; the second answer equals the first | Automated test |
| E05-REQ-23 | Read-only member calls every command of this story | `not_allowed`; the page shows no entry button | Negative test; browser test |
| E05-REQ-24 | Test over `AgentFunction::ALL` and every `Permission`; key of an administrator calls each `/app/portfolio` route | No agent function reads or writes the new tables; `/app` refuses the key | Automated test; negative test |
| E05-REQ-25 | Page at 390 px | Accounts, cash and entries readable as cards or by scrolling; no form, no entry button | Browser test |
| INV-5 | Schema test; JSON of the page | No float column; amounts as strings with their currency | Automated test |
| Flows | Page in English and French | Both read and work; wording test passes | Browser test; catalogue test |

Verify: The owner creates a bank account, records a deposit without choosing a contributor, corrects its amount with a reason and finds the first entry, its reversal and the replacement with his name, and the right cash.

## References

- parent — {project-root}/_bmad-output/initiative-steadyinvest-web/tickets/epic-shared-portfolio/epic-shared-portfolio.md, section Requirements
- architecture — {project-root}/_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md (AD-9, AD-10, AD-14, AD-15, AD-16; Consistency conventions: repeated commands)
- design — {project-root}/_bmad-output/initiative-steadyinvest-web/screens-steadyinvest-web/screens-steadyinvest-web.md, sections 3, 5 and 6
- study — {project-root}/_bmad-output/initiative-steadyinvest-web/study-2026-12-16/r2-finance.md, section 3 (data model A, permission to record trades)
- code — {project-root}/crates/services/src/access.rs (`Permission::RecordTrades`)

## Notes

- Check beyond the criteria (high risk): the portfolio tables are history only (insert, no update or delete, the database role enforces it as for the studies); a property test replays random deposits, withdrawals, transfers, corrections and cancellations and compares the cash with a plain sum.
- Assumption: a new permission `ReadPortfolio` at the read-only level, never in `open_to_agents`; `RecordTrades` covers every write of the epic, bank accounts included (epic Notes).
- Assumption: the bank account currency list is not checked against EODHD here; a currency without a rate shows "no rate" (E05-REQ-90), and S4 marks the totals incomplete.
- Owner questions that shape this story: Q1 (one currency per bank account), Q5 (contributor a member account), Q9 (negative cash marked), Q10 (wording « Compte bancaire »).
