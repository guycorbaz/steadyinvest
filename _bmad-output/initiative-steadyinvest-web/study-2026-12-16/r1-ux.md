# Round 1: product and UX

**[V]** = verified in a file; everything else is inference or proposal. I read code and documents only: I did not run the app.

## 1. Facts that shape the design

1. [V] The UX was written for one expert at one desk: "not touch-optimized", no web, no mobile (`ux-design-specification.md:110-115, 1045`); multi-user is a PRD non-goal (`prd-steadyinvest.md:208`).
2. [V] NAIC asks for a **quarterly** review of each stock and warns against daily watching (`SSGHandbook.pdf`, "How Often?", around p. 71). Its Portfolio Management Guide form has "Prepared by" and "P/E Ratio **at Time of Meeting**".
3. [V] `current_price` and `ttm_eps` sit inside the `Judgment` type (`contract/src/study.rs:62-110`). "Judgments never change automatically" cannot be shown or tested while market facts live there.
4. [V] A validated (✓) cell is already frozen: a different provider value is parked beside it. A non-validated provider cell is overwritten (`app/src/state/refresh.rs:670-760`). A new fiscal year is counted but not added to an existing grid (`unmatched_years`, same file).
5. [V] The band can move under unchanged judgments: without a direct high EPS, it is latest EPS × judged growth (`core/src/ssg/growth.rs:181-186`). Forecast-low option (b), the average low of the last 5 years, also depends on data.
6. [V] "Le verdict actuel diffère du verdict figé" appears on any value difference (`report/src/frozen.rs:171`). With daily prices it would be on almost permanently, so nobody would read it.
7. [V] Undo restores whole-study snapshots from memory (`app/src/state/undo.rs:1-6`). On a server, an undo could bring back yesterday's price.
8. [V] A price is stale after 1 trading day, with no holiday calendar (method spec §5). After each holiday every verdict becomes provisional.

## 2. Screens

| Today | Web version |
|---|---|
| Études, study form, charts, history, frozen verdict, « Confronter » | **Keep.** Add author names, lock, reading mode by default |
| Quick screen, Criblage | **Keep**, grouped under « Liste de suivi » |
| Comparison, Revue, PDFs | **Keep**, partly after the first version (§11) |
| Portefeuille (several, one per bank) | **Change**: one club portfolio; hide add/rename/delete/switch |
| Propositions | **Change**: becomes a view of the new « Accueil » |
| Réglages | **Split**: « Mon compte » (theme, number format, e-mails) and « Administration » (members, provider, SMTP, club method settings, backup, MCP access) |
| Open/create/recent dossier, dossier lock, import/export of a dossier | **Remove** |
| — | **New**: sign-in, first-run setup, « Accueil », members, update log |

Navigation: Accueil · Études · Liste de suivi · Portefeuille · Revue · Administration (administrators only). Keep the validated rules for dialogs, bands and zone colours.

## 3. Journeys

- **Find a candidate.** Symbol, or AI proposal → quick screen → « Ajouter à la liste de suivi » or « Créer l'étude ». Accepting an AI *candidate* adds it to the watchlist; it does not create a study.
- **Make a study.** Create → fetch → check cells → judge → write the rationale → « Valider l'étude ». The frozen verdict now carries the validator's name.
- **Review together.** One member shares a screen or each opens the study in reading mode. Members add signed notes; a note can be marked **« Réserve »**. Only the lock holder edits.
- **Decide.** A « Décision » card on the study: outcome, reason, date, who took part, open reservations, link to the frozen verdict. The buy or sell is recorded afterwards from that card, prefilled. A decision without a transaction (« conserver », « ne pas acheter ») is kept too.
- **Weekly look, quarterly review.** Weekly: clear « Accueil » in about ten minutes, no study reopened by default. Quarterly, triggered by new results: the full review of that security. A weekly review asking for fresh judgments would contradict NAIC.

## 4. Lock, authorship, disagreement

- A study opens in **reading**. « Modifier » takes the lock. Band for others: « Marie modifie cette étude depuis 14:05 ; vous pouvez la lire et ajouter une note. »
- Every confirmed entry is saved at once, so losing a lock loses only the open field.
- After 15 minutes without input: warning, then release.
- **I challenge "an administrator can lift it".** If the administrator is absent, the club is blocked. Proposal: any « Études » member may take over an *inactive* lock; only an administrator may break an active one. Both are logged and shown to the previous holder.
- Notes need no lock. Accepting a proposal, validating and accepting parked data do.
- Show authors on judgments, validations, notes, transactions and decisions. For cells, the history is enough.
- **Disagreement:** one study, one set of judgments. Never average members' judgments. A reservation stays visible beside the verdict until its author withdraws it. It does not block.

## 5. Roles

| | Lecture | Études | Administrateur |
|---|---|---|---|
| Read everything, PDFs, own e-mails | yes | yes | yes |
| Notes, reservations, studies, watchlist, proposals | – | yes | yes |
| Buys, sells, dividends, stops | – | yes | yes |
| Club method settings, members, provider, SMTP, backup | – | – | yes |

I **accept** that « Études » records transactions: with 2-3 people a fourth role only adds friction. Correcting another member's transaction requires a reason and stays in the history. Hide actions a role never has; disable, with the reason, those blocked only for now.

## 6. AI proposals

Keep the existing decision dialog, « Actuel / Proposé », framed AI text, stale marking, no bulk accept, one pending proposal per target. Changes:
- Name the requester: « Proposée par {client} ({modèle}), accès de Marie ». Marie may accept it herself; the record shows both facts.
- Rejection takes an optional short reason, readable by the AI. The same candidate is refused for 90 days unless a member reopens it.
- At most 10 pending candidates; beyond that the AI receives a refusal.
- E-mail gives one count line, never the AI's text.

**Conflict to settle:** [V] today the AI can never read the portfolio or watchlist (`architecture-steadyinvest.md:114-115, 444`). A candidate search will then propose known securities. Default: the server answers « déjà connu du club », without saying held or watched. That still reveals something: the owner decides.

## 7. When an automatic update changes a result

Rule shown to users: **« Les mises à jour changent les faits, jamais vos jugements. »**

| Event | Effect | Screen |
|---|---|---|
| New price | Marker, U/D and return move | « Cours du 15/12, mis à jour automatiquement »; no band |
| Zone or criterion crossed | Verdict changes | « Depuis la validation du 02/11 : zone Conserver → Acheter. Cause : cours. Jugements inchangés. » |
| New results or a restated figure | **Parked**, not applied | « Résultats 2026 disponibles. » + « Examiner », then old/new side by side |
| Failed update | Last values kept | « Cours du 12/12, mise à jour échouée » |

Two changes follow. Once a study has been validated, automation writes only price and trailing EPS; everything else is parked, including non-validated cells. And the "differs from frozen" band appears only for a zone, criterion, method or parked-data change; small numeric differences stay behind « Voir la comparaison ».

Accepting new results keeps the judgments but marks them « antérieurs aux résultats 2026 », each with « Confirmer » or « Modifier ».

## 8. E-mail digest

Subject: « SteadyInvest — 3 faits nouveaux (NESN, ROG) ». Order: stop reached; zone entry; new results; studies now due for review; one line for proposals; one line for data health. Each line: security, fact, date, link.

Against fatigue:
1. Send an **event once**, when the state changes. « Accueil » shows the lasting state.
2. No event, no daily mail. One **weekly summary is always sent**, so silence never hides a broken mailer.
3. After a zone alert, the same zone alerts again only after 5 trading days outside it.
4. Buy-zone alerts for watched and held securities; sell-zone and stop alerts for held ones only.
5. Fetch failures: administrators after 2 failed runs; others see one line. Base this on the job result, not price age, or every holiday raises an alarm.
6. « Étude à revoir » once per quarter per study, not daily.
7. At most 15 lines, then « et 6 autres ».

Each member chooses daily (default), weekly or none, and may ask for stops immediately. Neutral facts, no advice, disclaimer. No quantities or amounts: e-mail leaves the house. Links work only on the club's network.

## 9. Desktop and phone

- **Desktop (≥ 1280 px):** everything, including column paste, keyboard entry and draggable lines with exact-value fields.
- **Phone:** Accueil, lists as cards, study summary (verdict, price, judgments, notes), add a note, mark an event as seen. No grid, judgment or transaction entry. Home network only, unless the owner adds a VPN.

## 10. Manuals (LaTeX, French first)

**User:** principles and limits · first sign-in · Accueil and e-mails · finding a candidate · making a study (worked example) · judging · deciding together · portfolio and stops · automatic updates and new results · AI proposals · PDFs · annexes (signs, glossary, formulas, messages).
**Administrator:** requirements · installation · first start · members and roles · EODHD and update schedule · SMTP and digest · club method settings · backup **and tested restore** · upgrade · MCP access · security · troubleshooting.

Reuse Kesh's structure and writing guide ([V] `kesh/docs/manual/`, `guide-de-redaction.md`). Write each chapter with its feature, not at the end.

## 11. Ranked proposals

**First version**
1. Separate market facts from judgments; park everything else after validation (§7).
2. Study form with reading mode, lock and authorship.
3. « Accueil »: shared events, « vu par Paul », studies due for review.
4. One portfolio, buys/sells/dividends/stops, with author.
5. Nightly prices, new-results detection, update log.
6. Digest with rules 1-5 and the weekly summary.
7. Signed notes with « Réserve »; a simple decision card.
8. Three roles, setup, study PDF, both manuals.

**Next:** remote MCP and candidates; Comparison; Criblage; portfolio Revue and their PDFs; phone refinements.
**Later:** judgment variants per member, members' shares (I agree), meeting minutes, other languages.

The suggested first version is too wide if "studies, portfolio" means every current screen. The quick screen covers one candidate at a time, so Comparison and Criblage can wait.

**I would not build:** live co-editing, chat, votes or quorum, push notifications, bulk acceptance, a phone study editor, member rankings.

## 12. Questions

**Architect**
1. Can undo be limited to one lock session and to fields that member changed, so it never reverts an automatic price?
2. If an update arrives while a study is locked, can price land live and the rest be parked?
3. Can lock and event changes reach open pages within seconds? Is polling enough?

**NAIC specialist**
4. When new annual results arrive, must judged growth and P/E be reconfirmed before the verdict is full again?
5. Where high EPS derives from growth, should the band stay fixed until a member accepts the new base year? Same for forecast-low option (b)?
6. Is « à revoir » due by calendar quarter or by each published result? Many European companies report half-yearly.
7. Which Portfolio Management Guide parts belong in Revue?

**Portfolio and risk specialist**
8. A text search finds no trailing stop in the SSG Handbook or Tutorial. How should a stop alert read when the security is in the buy zone?
9. Is 5 trading days outside the zone a sound re-arm rule, or is a price margin better?
10. Is a stop tested on the close only, and what happens after a split?
11. Must one portfolio still support several banks or accounts, as a label on each position?
