# Round 2: product and UX

**[V]** = verified in code; "reported" = from another report, not rechecked; the rest is proposal.

## 1. Answers

**Architect**
1. *"New data available, apply"?* Yes, for every study. Only price and trailing EPS update by themselves.
2. *Screens for 1.0:* sign-in and setup, Home, Studies, study form, quick screen, Watchlist, Portfolio, My account, Administration.
3. *Expired lock:* "Editing ended at 14:20 after 15 minutes without input. Confirmed entries are saved." Then « Resume editing », or "Paul has been editing since 14:25". An unconfirmed field stays visible to copy.

**NAIC**
1. *Facts changed, judgments kept:* one neutral band, "2026 results available. Your judgments are unchanged.", then old and new side by side.
2. *"Confirm unchanged":* one gesture per study, on a list showing each judgment beside the new facts; any line can be changed instead. Opening a study never confirms it.
3. *PERT for a read-only member:* same place and content, no action buttons.

**Finance**
4. *Stop and buy zone together:* two facts of equal weight, three choices, none preselected (section 4).
5. *Monthly reconciliation:* acceptable if optional, short and tied to the meeting. 1.0 shows quantities and cash per bank label; the recorded check comes in 1.1.
6. *Returns:* unit value first; money-weighted return in the detail view, with one sentence on why they differ.

## 2. Where I change my mind

- **Lock:** the server releases idle locks, so my takeover rule is unnecessary. An administrator lifts an active one.
- **Parking new data:** for all studies, not only validated ones.
- **Trades:** a separate permission, on by default. Still three roles.
- **Sale form:** prefill the security only, never the price.
- **Alerts:** I accept suspension until a split is confirmed, the weekly stop reminder until handled, and a monthly grouped line for stale studies.
- **My wording error:** « zone Conserver → Acheter » uses verbs the method spec bans ([V] §6). Use « Zone d'achat ».
- **Languages:** e-mails follow the recipient's language, PDFs the requester's; notes and AI text stay as written. Store events as codes, not sentences. Test neutral wording in both languages. The English manual needs an annex of French screen labels.

**I still disagree** on three points:
- *PERT as the main screen:* it answers "is the company on track?", not "what do we own?".
- *Unit value in 1.0:* it can be rebuilt later if ledger, closes and rates are complete from day one.
- *No message at all when nothing is new:* nobody would notice a broken mailer.

**For the owner:** I support the NAIC specialist on prices below the forecast low. A smiling face beside "below the band" gives two opposite messages; remove it there.

## 3. Open points

| Point | 1.0 | Later |
|---|---|---|
| **PERT** | Portfolio has two views, « Holdings » and « Follow-up » (zone, U/D, last confirmation, new results, responsible) | Quarterly growth against forecast, once EODHD's European coverage is checked |
| **New fiscal year** | Added automatically as a column « not used yet »; study marked to review; used after « Apply » | – |
| **Assigned member** | One optional « Responsible » per study, with a filter; no exclusive right | Meeting assignments and pack |
| **Market value** | Yes, with gain against cost; a missing or stale price marks the total incomplete | Price and currency effects |
| **Cash** | Yes: opening balance, deposits with contributor, withdrawals, fees | Reconciliation record |
| **Daily unit value, two returns** | Store the inputs, no screen: returns over a few weeks mislead | 1.1 |
| **Digest** | Daily: nothing new, nothing sent. Weekly « all is running »: on for administrators, optional for others | – |
| **Trade permission** | Yes | Second-person confirmation |

While new results wait, replace a buy-zone alert with the "to review" line. Stop and sell-zone alerts continue and say that the study predates the results.

Cash and market value enlarge 1.0. To make room, postpone Comparison, Criblage, the diversification Review and their PDFs.

## 4. Wording

Shown with the NAIC labels; the neutral set replaces "buy zone" with "low zone", and so on.

**Stop reached while the price is in the buy zone**

| | English | French |
|---|---|---|
| Fact 1 | The close of {date}, {price}, is at or below the trailing stop your club set ({level}). | La clôture du {date}, {price}, est égale ou inférieure au seuil suiveur fixé par votre club ({level}). |
| Fact 2 | This price is in the buy zone of the study confirmed on {date}. | Ce cours est dans la zone d'achat de l'étude confirmée le {date}. |
| Note | The stop follows the price only. The zone follows your judgments. | Le seuil suit uniquement le cours. La zone dépend de vos jugements. |
| Choices | Review the study · Record a sale… · No change, with a reason… | Examiner l'étude · Enregistrer une vente… · Aucun changement, avec un motif… |
| Digest | {TICKER}: trailing stop reached ({price} ≤ {level}); price in the buy zone. | {TICKER} : seuil suiveur atteint ({price} ≤ {level}) ; cours dans la zone d'achat. |

**Price above the forecast high**

| | English | French |
|---|---|---|
| Fact | The price ({price}) is above the forecast high ({high}), beyond the sell zone. | Le cours ({price}) dépasse le prix haut prévu ({high}), au-delà de la zone de vente. |
| Note | The forecast was last confirmed on {date}. | La prévision a été confirmée le {date}. |
| Choices | The same three; for a watched security, only « Review the study » | Les trois mêmes ; pour une valeur suivie, seulement « Examiner l'étude » |
| Digest | {TICKER}: price above the forecast high ({price} > {high}). | {TICKER} : cours au-dessus du prix haut prévu ({price} > {high}). |

This is its own state, but it raises the sell-zone alert.

Rename « Relever le stop… » (finance reports that it can lower the stop): « Change the trailing stop… » / « Modifier le seuil suiveur… ». The screen mixes « stop » and « seuil suiveur » ([V] `portfolio.slint:78, 585, 665`); keep the second.
