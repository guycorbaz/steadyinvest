# R2 - Software architect

[V] = checked in code. Everything else is design or inference.

## 1. Answers

**UX**
1. **Undo:** yes. Limit it to the current lock session and to the fields that member changed. It restores one field if its value is still the one they wrote, and records a new revision. Prices are outside the study, so undo cannot touch them.
2. **Update during a lock:** yes. The price lands live; fundamentals wait.
3. **Open pages:** polling every 10 seconds is enough for 2-3 users.

**NAIC**
1. **Facts behind a judgment:** yes. Each judgment stores its basis: starting EPS, last period seen, fundamentals snapshot, method version, who confirmed it and when. Staleness is computed from that.
2. **Quarterly facts:** yes, append-only, one row per security, period and revision, with the date first seen. EODHD coverage for Swiss companies must be tested first.

**Finance**
1. **Append-only ledger:** yes. The event and the derived position are written in one transaction, under a row lock on the holding.
2. **Past corrections:** keep the reported snapshot and add a recalculated revision; show the difference. **Units already issued never change silently**: a member would gain or lose. An adjustment is an explicit ledger event.
3. **Job order:** one run, fixed phases, each committed: splits → prices → rates → fundamentals → stops → valuation → alerts → digest. A failed security blocks its own alerts and marks the total incomplete. Missed days are replayed in date order.

## 2. Where I change my mind

- **Lock:** any "studies" member may take an inactive lock; only an administrator breaks an active one. UX is right.
- **Ledger:** I listed only transactions. Cash, splits, contributor, exchange rate used, separate fees and withholding, and bank label must exist from the first event.
- **Method first:** the NAIC and finance reports both found that a price above the forecast high raises no sell signal. Method corrections move before the job.

**Where I still disagree**
- **PERT as the main screen in 1.0:** not yet. Store quarterly facts early, build the screen after their quality is known.
- **Finance: "nothing new, no mail".** I side with UX: a weekly summary always goes out, otherwise a broken mailer looks like good news.

## 3. Open points

### New fiscal year: automatic or parked?
Both, by separating *showing* from *adopting*.

- The job adds the year to the company's facts.
- The study immediately shows the new column, marked new, and becomes **stale**.
- The server computes two results from the same judgments: **confirmed** (the accepted facts) and **with latest data** (windows rolled, starting EPS updated). They appear side by side.
- Verdict, frozen band and zone alerts use *confirmed*, with the live price, until a member accepts. One action accepts the year; each judgment is then confirmed or changed.
- A study never validated has nothing to protect: new years enter directly, except over manual or checked cells.

### Finance scope
Include the ledger, cash, market value, gains, daily valuation and unit value in 1.0. The data must be right from day one, and the calculation is small. Leave out money-weighted return, benchmark, member statements and the reconciliation assistant.

### Slices to 1.0

| Slice | Contents |
|---|---|
| **0. Rules** | Owner decides: NAIC edition, zones (thirds or 25/50/25), EPS starting point, price below the low. Fix the dividend-supported low and the missing signal above the high. One new method version, golden cases updated. Separate facts from judgments. Test EODHD on about ten Swiss, European and US securities |
| **1. Foundation** | Sign-in, three roles, two languages, setup, image, CI, release with PDFs, backup and tested restore |
| **2. Studies** | Manual fetch, grid, judgments with basis, lock, authors, notes, history, validation, study PDF, simple watchlist. Remove the Slint app |
| **3. Automatic data** | Nightly job, splits to confirm, quarterly facts stored, new year shown beside the confirmed result, update log, "Home" |
| **4. Portfolio** | Full append-only ledger with cash, splits and contributor; positions, gains in native currency and CHF, optional stops, weights at market value |
| **5. Valuation, alerts, mail** | Daily valuation, unit value, recorded alert events, digest and weekly summary, simple decision card |
| **1.0** | Trial month on real use, restore rehearsal, complete English manuals |

**1.1:** remote MCP (read, then propose). **1.2:** PERT, Portfolio Management Guide, average-P/E return, excluded years, preferred procedure. **Later:** benchmark, money-weighted return, comparison, batch screening, meeting pack, member statements.

Each slice is a pre-release. What each gives up: NAIC waits for PERT; finance waits for the benchmark and second return; UX accepts a fuller portfolio; I accept a larger 1.0 than I wanted. If 1.0 must shrink, cut the decision card first, never ledger fields.

## 4. Two languages

- **Codes, not sentences.** Services, alerts and the audit log store a code and parameters.
- **One shared catalogue**, English and French, used by web, PDF and e-mail. Kesh already uses Fluent files [V]; same format here. CI fails on a missing key or different parameters.
- **`report` changes more than I said.** It contains French literals: about 300 strings with accents, tests included [V]. They move to the catalogue, and the renderer receives the language.
- **PDFs** use the exporter's language, selectable; **e-mails** use each recipient's.
- **Neutrality tests** scan both catalogues. The banned-verb lists already exist in English and French [V: `app/src/posture.rs`]. Add a ban on literals outside the catalogue, and scan rendered PDFs and e-mails.
- **Never translated:** notes, rationales, decisions and AI text. Show them as written.
- **MCP:** codes plus English descriptions.
- **Manuals in English** need a short French-English glossary of screen terms.

## 5. To put to the owner

1. Which NAIC edition decides calculations, including zones?
2. Is "shown at once, adopted by a member" the right meaning of automatic company data?
3. Is a 1.0 without PERT and without remote MCP acceptable?
