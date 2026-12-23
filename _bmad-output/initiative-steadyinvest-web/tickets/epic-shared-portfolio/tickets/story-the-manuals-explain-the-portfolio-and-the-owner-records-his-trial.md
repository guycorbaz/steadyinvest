# Essai du propriétaire — portefeuille (E05-REQ-89)

À faire par Guy sur son installation, après la pré-version rc.5 (qui contient les histoires 1 à 7 et 9 de l'épopée « portefeuille »). Aucune étape n'a été faite par un agent. Le manuel de l'utilisateur, section *Portfolio*, donne la méthode de chaque calcul ; chaque chiffre attendu ci-dessous se tire de cette méthode et des relevés de la banque.

Pour chaque étape, noter : l'écriture, la valeur attendue (relevé ou calcul du manuel), la valeur affichée. Chaque écart non expliqué devient une issue.

## Avant de commencer

- [ ] Les relevés de la banque sous la main : les positions et les liquidités à la date de départ choisie, puis un versement, un achat et un dividende réels postérieurs.
- [ ] Après la mise à jour vers rc.5, **Sauvegardes** montre un fichier dont le nom finit par `before-update.backup` et porte la date de la mise à jour ; le serveur a démarré (les migrations 0024 à 0030 sont passées) et le bas de page affiche la version rc.5.
- [ ] Études et Liste de suivi s'affichent comme avant ; le menu montre **Portefeuille**.
- [ ] Les titres à saisir sont connus de steadyinvest avec leur monnaie de cotation (suivis, étudiés ou recherchés) ; sinon, les suivre d'abord sur la liste de suivi.

## Saisie

1. [ ] **Nouveau compte bancaire** : nom complet du compte de la banque, monnaie (un compte par monnaie). Attendu : liquidités 0.00, et, hors CHF, « pas de cours de change » jusqu'à la prochaine mise à jour.
2. [ ] **Position d'ouverture** pour chaque titre détenu à la date de départ : quantité, coût total en monnaie de cotation et en CHF, frais compris, tels que vos relevés les donnent. Attendu dans **Titres détenus** : la quantité, un coût moyen égal au coût total divisé par la quantité, et le coût en CHF tel que saisi (aucun cours n'est appliqué).
3. [ ] **Liquidités d'ouverture**, une écriture par membre qui a versé une part. Attendu : les liquidités du compte égalent la somme de ces écritures.
4. [ ] Un **Dépôt** réel. Avec un seul membre ouvert, le formulaire ne demande pas qui a versé. Attendu : liquidités + le montant.
5. [ ] Un **Achat** réel : prix, frais et montant réglé du relevé. Si le compte n'est pas dans la monnaie du titre, comparer le cours affiché par le formulaire avec celui du relevé. Attendu : liquidités − le montant réglé ; la quantité augmentée ; le coût moyen recalculé (moyenne pondérée des achats, frais compris) ; le coût en CHF augmenté du montant réglé au cours en CHF conservé avec l'achat.
6. [ ] Un **Dividende** réel : montant brut, impôt retenu (0 s'il n'y en a pas), pays, montant réglé. Attendu : liquidités + le montant réglé ; quantité et coût inchangés ; **Dividendes nets** du titre égal au montant réglé (en CHF, au cours de la date de paiement si le compte n'est pas en CHF).
7. [ ] Une correction : **Corriger** une des écritures (par exemple le montant du dépôt), avec une raison. Attendu : l'écriture d'origine reste dans la liste avec son auteur et son montant ; une contre-passation qui la nomme, avec la raison, et l'écriture de remplacement ; les liquidités (ou la quantité et le coût) suivent le remplacement. Une seconde correction de la même écriture est refusée et dit qui l'a corrigée.

## Valeurs

8. [ ] **Mettre à jour maintenant** sur la page *Fournisseur de données* (ou attendre la mise à jour programmée). Chaque titre détenu ajoute environ 2 appels par nuit au budget, une monnaie nouvelle 1 appel.
9. [ ] Pour chaque titre : valeur de marché = quantité × dernière clôture (en monnaie de cotation), et en CHF au dernier cours ; gain latent = valeur − coût, en CHF et en monnaie de cotation.
10. [ ] **Valeur du portefeuille** : valeur des titres + liquidités ; poids de chaque titre et des liquidités sur ce total. Si le titre dit « (incomplète) », chaque cause listée doit correspondre à un fait réel (clôture ou cours manquant ou de plus de 7 jours, split en attente).
11. [ ] Comparer avec le relevé de la banque : liquidités de chaque compte, quantités, coûts en CHF, valeurs de marché. Noter chaque écart.

## Facultatif, si l'occasion se présente

12. [ ] Un seuil suiveur sur un titre : il porte « Règle du club, hors méthode NAIC » ; niveau = plus haute clôture depuis la pose × (1 − pourcentage).
13. [ ] **Valeur et apports au fil du temps** : le point d'aujourd'hui égale le total de **Valeur du portefeuille** ; **Voir le tableau** liste les points.
14. [ ] Un split d'un titre détenu, s'il survient : tant qu'il attend, le titre n'a pas de valeur et le total est incomplet ; une fois confirmé, la quantité est multipliée par le rapport, le coût en CHF reste le même.
15. [ ] Sur un téléphone : la page se lit, sans saisie.

## Après l'essai

- [ ] Chaque écart noté devient une issue (écriture, attendu, affiché) ; les remarques de présentation de la page aussi, comme après rc.2 et rc.3.
- [ ] Si tout concorde : noter « E05-REQ-89 vérifié sur l'installation du propriétaire », avec la date et la version.
