# Textes de l'application web, dans le même ordre que la version anglaise.

app-name = steadyinvest
app-notice = Outil pédagogique. Il énonce des faits et ne remplace pas un conseiller financier.
app-version = Version { $version }
loading = Chargement…
try-again = Réessayer

language = Langue
language-en = English
language-fr = Français

page-not-found = Il n'y a pas de page à cette adresse
page-failed = Cette page n'a pas pu être affichée
back-home = Retour à l'accueil

name = Nom
password = Mot de passe

sign-in-title = Connexion
sign-in-action = Se connecter
sign-out = Se déconnecter

setup-title = Créer le premier administrateur
setup-explanation = Cette installation n'a pas encore de compte. Le code d'installation est dans le journal du serveur.
setup-code = Code d'installation
setup-password-again = Confirmez le mot de passe
setup-password-hint = Au moins { $min } caractères. Une courte phrase convient bien.
setup-action = Créer le compte

home-title = Bienvenue, { $name }
home-empty = Il n'y a encore rien ici. Les études et le portefeuille arrivent avec les prochaines versions.
home-access-level = Votre niveau d'accès : { $level }
access-level-read-only = consultation
access-level-studies = études
access-level-administrator = administrateur

menu = Menu
menu-accounts = Comptes
menu-mail = E-mail
menu-backups = Sauvegardes
menu-provider = Fournisseur de données
menu-studies = Études
menu-watchlist = Liste de suivi
menu-own-account = Mon compte
menu-administration = Administration

password-new = Nouveau mot de passe
password-current = Mot de passe actuel
password-changed = Le mot de passe est changé. Vos autres sessions sont terminées.
password-change = Changer le mot de passe
password-temporary-title = Choisissez votre mot de passe
password-temporary-explanation = Un administrateur vous a donné un mot de passe provisoire. Remplacez-le par le vôtre pour continuer.

accounts-title = Comptes
accounts-you = vous
accounts-closed = fermé
accounts-access-level = Niveau d'accès
accounts-access-level-of = Niveau d'accès de { $name }
accounts-reset = Donner un mot de passe provisoire
accounts-reset-of = Donner un mot de passe provisoire à { $name }
accounts-reset-question = Donner un mot de passe provisoire à { $name } ? Son mot de passe actuel ne fonctionnera plus et ses sessions se termineront.
accounts-close = Fermer
accounts-close-of = Fermer le compte de { $name }
accounts-close-question = Fermer le compte de { $name } ? C'est définitif. Le nom reste dans l'historique et aucun nouveau compte ne pourra le prendre.
accounts-temporary = Mot de passe provisoire de { $name }
accounts-temporary-once = Il ne s'affiche que maintenant. À sa prochaine connexion, { $name } en choisira un autre.
accounts-level-save = Enregistrer
accounts-level-save-of = Enregistrer le niveau d'accès de { $name }
accounts-level-saved = { $name } a maintenant ce niveau d'accès : { $level }.
accounts-level-own-question = Retirer le niveau administrateur à votre propre compte ? Seul un autre administrateur pourra vous le rendre.
accounts-closed-now = Le compte de { $name } est fermé.
accounts-create-title = Créer un compte
accounts-create = Créer le compte
accounts-level-read-only = Consultation : voit tout, ne change rien
accounts-level-studies = Études : travaille aussi sur les études et saisit les opérations
accounts-level-administrator = Administrateur : gère aussi les comptes et les réglages

backups-title = Sauvegardes
backups-explanation = Le serveur sauvegarde la base chaque nuit. Les 30 dernières nuits restent dans le dossier de sauvegarde du serveur. Leur copie ailleurs revient à l'administrateur.
backups-none = Il n'y a pas encore de sauvegarde.
backups-last-good = Dernière sauvegarde : { $date }, réussie.
backups-last-failed = Dernière sauvegarde : { $date }, échouée. Raison : { $reason }
backups-folder-failed = Le dossier de sauvegarde est illisible. Raison : { $reason }
backups-make = Sauvegarder maintenant
backups-made = La sauvegarde est faite.
backups-made-download = La télécharger
backups-running = Une sauvegarde est en cours. Cette page en montre le résultat à la fin.
backups-stopped = interrompue par l'arrêt du serveur
backups-result-unknown = Le résultat de cette sauvegarde n'est pas connu. La ligne ci-dessus montre la dernière sauvegarde.
backups-download = Télécharger
backups-download-of = Télécharger la sauvegarde du { $date }
backups-size = { $size } ko
backups-private = Une sauvegarde contient toutes les données du groupe, sans les mots de passe ni la clé des réglages du serveur.
backups-kind-nightly = nocturne
backups-kind-requested = à la demande
backups-kind-before-update = avant une mise à jour
backups-kind-before-restore = avant une restauration

mail-title = E-mail
mail-explanation = steadyinvest envoie ses e-mails par votre propre serveur SMTP.
mail-host = Serveur SMTP
mail-port = Port
mail-encryption = Chiffrement
mail-encryption-tls = TLS (en général, port 465)
mail-encryption-starttls = STARTTLS (en général, port 587)
mail-encryption-none = Aucun : le mot de passe et les messages circulent en clair
mail-user = Utilisateur
mail-user-hint = Laissez vide si le serveur ne demande pas de connexion.
mail-sender = Adresse d'expédition
mail-password = Mot de passe SMTP
mail-password-hint = Il n'est plus jamais affiché, et aucune sauvegarde ne le contient.
mail-password-kept = Un mot de passe est enregistré. Laissez vide pour ne pas le changer. Un autre serveur, port, chiffrement ou utilisateur le demande de nouveau.
mail-save = Enregistrer
mail-saved = Les réglages sont enregistrés.
mail-test-title = E-mail de test
mail-test-explanation = Le test utilise les réglages enregistrés.
mail-test-to = Envoyer à
mail-test-send = Envoyer un e-mail de test
mail-test-sent = Le serveur SMTP a accepté l'e-mail. Regardez dans la boîte de réception et parmi les indésirables.
mail-test-subject = E-mail de test de steadyinvest
mail-test-body = Bonjour { $name }, ce test montre que steadyinvest peut envoyer des e-mails avec les réglages actuels.

provider-title = Fournisseur de données
provider-explanation = steadyinvest lit les comptes et les cours chez EODHD avec la clé de votre compte EODHD. Le serveur envoie une demande à la fois, avec une pause entre deux.
provider-key = Clé EODHD
provider-key-hint = Elle n'est plus jamais affichée, et aucune sauvegarde ne la contient.
provider-key-saved = Une clé est enregistrée. Tapez-en une autre pour la remplacer.
provider-key-none = Aucune clé n'est encore enregistrée.
provider-save = Enregistrer la clé
provider-saved = La clé est enregistrée.

budget-title = Budget d'appels par jour
budget-used = { $used } appels utilisés aujourd'hui sur { $budget }. La journée d'EODHD se termine à 00:00 UTC.
budget-limit-reached = EODHD indique que la limite du compte est atteinte. Le serveur n'envoie aucune demande avant 00:00 UTC.
budget-label = Appels par jour
budget-hint = EODHD compte 10 appels pour les comptes d'une société et 1 pour toute autre demande. Au-delà du budget, le serveur n'envoie aucune demande, ni pour les mises à jour ni pour les membres.
budget-save = Enregistrer le budget
budget-saved = Le budget est enregistré.

pause-title = Pause entre les requêtes d'une mise à jour
pause-label = Secondes entre deux requêtes
pause-hint = De 1 à 60. Une mise à jour attend ce temps après chaque requête, afin qu'EODHD ne reçoive jamais une longue suite de requêtes. La recherche d'un membre attend une seconde seulement et passe entre deux requêtes d'une mise à jour. Au-delà d'environ 20 secondes, « Mettre à jour » dans la liste de suivi et « Actualiser le cours » cessent d'attendre après 25 secondes, avant la fin de la mise à jour, et disent qu'elle se poursuit.
pause-save = Enregistrer la pause
pause-saved = La pause est enregistrée. Elle s'applique dès la prochaine mise à jour.
pause-length-seconds = Une mise à jour des { $securities } titres suivis ou étudiés dure environ { $seconds } secondes.
pause-length-minutes = Une mise à jour des { $securities } titres suivis ou étudiés dure environ { $minutes } minutes.
pause-length-rates = { $currencies ->
        [one] Ce temps compte une requête pour le cours de la monnaie utilisée.
       *[other] Ce temps compte une requête pour le cours de chacune des { $currencies } monnaies utilisées.
    }
pause-length-daily = Ce temps compte les comptes de chaque titre, deux requêtes chacun, lus à chaque mise à jour.
pause-length-weekly = Les comptes lus une fois par semaine ajoutent deux requêtes pour chaque titre dont les comptes sont dus.

statements-title = Comptes des sociétés
statements-explanation = Une fois par semaine, une mise à jour lit les comptes de chaque titre 7 jours après leur dernière lecture ; à chaque mise à jour, elle les lit chaque fois. Les comptes d'un titre demandent deux requêtes, 11 appels du budget quotidien (10 pour les comptes, 1 pour les cours quotidiens). Les nouveaux résultats attendent à côté de chaque étude qu'un membre les examine ; ils ne changent jamais une étude.
statements-label = Lire les comptes
statements-weekly = Une fois par semaine
statements-daily = À chaque mise à jour
statements-save = Enregistrer la fréquence
statements-saved = La fréquence est enregistrée. Elle s'applique dès la prochaine mise à jour.

schedule-title = Mise à jour planifiée
schedule-off = Désactivée. Les mises à jour ne partent que lorsque vous choisissez « Mettre à jour maintenant ». Fuseau horaire de l'installation : { $zone }.
schedule-zone-unknown = Le fuseau horaire enregistré { $zone } est inconnu de ce serveur : aucune mise à jour planifiée ne part tant qu'un fuseau horaire qu'il connaît n'est pas enregistré.
schedule-on = Chaque jour à { $time }, fuseau horaire { $zone }.
schedule-next = Prochaine mise à jour : le { $date } à { $time }.
schedule-turn-on = Activer
schedule-time = Heure de mise à jour
schedule-time-hint = Dans le fuseau horaire ci-dessous. Une heure enregistrée compte dès son enregistrement : si elle est déjà passée aujourd'hui, la première mise à jour a lieu demain.
schedule-zone = Fuseau horaire
schedule-zone-hint = Un nom comme Europe/Zurich. Le serveur compte les jours dans ce fuseau.
schedule-save = Enregistrer la planification
schedule-saved = La planification est enregistrée.
schedule-turn-off = Désactiver

runs-title = Mises à jour
runs-explanation = Une mise à jour lit les nouveaux cours de clôture de chaque titre suivi ou étudié, des titres sélectionnés dans la liste de suivi, ou d'un seul titre. Elle ne change aucun jugement.
runs-start = Mettre à jour maintenant
runs-going = Une mise à jour est en cours. Cette page montre son résultat à la fin.
runs-done = La mise à jour est terminée. Titres mis à jour : { $updated } ; non mis à jour : { $failed }.
runs-done-rates = { $count ->
        [one] Un cours en CHF n'est pas mis à jour.
       *[other] { $count } cours en CHF ne sont pas mis à jour.
    }
runs-failed-rates = { $count ->
        [one] et 1 cours
       *[other] et { $count } cours
    }
runs-done-statements = { $count ->
        [one] Les comptes d'un titre n'ont pas été lus.
       *[other] Les comptes de { $count } titres n'ont pas été lus.
    }
runs-failed-statements-count = { $count ->
        [one] et les comptes d'un titre
       *[other] et les comptes de { $count } titres
    }
runs-log = Les 30 dernières mises à jour
runs-none = Il n'y a encore aucune mise à jour.
runs-start-time = Début
runs-end-time = Fin
runs-kind = Genre
runs-kind-manual = tous les titres
runs-kind-selection = sélection
runs-kind-one = un titre
runs-kind-scheduled = planifiée
runs-updated = Mis à jour
runs-failed = Non mis à jour
runs-calls = Appels
runs-under-way = en cours
runs-unknown = —
runs-stopped = Arrêtée : { $cause }
runs-last-stopped = La dernière mise à jour s'est arrêtée avant la fin : { $cause }.
runs-failed-with = { $cause } : { $symbols }
runs-failed-splits = Liste des splits, { $cause } : { $symbols }
runs-failed-statements = Comptes, { $cause } : { $symbols }
runs-failed-statements-plan = Comptes hors de l'abonnement EODHD : { $symbols }
runs-failed-rate = Cours { $currency } en CHF, { $cause }
runs-sessions = Séances apportées
runs-sessions-range = du { $first } au { $last }
rates-title = Cours de change en CHF
rates-none = Aucun titre suivi ou étudié n'est coté ni ne publie ses comptes dans une autre monnaie que le CHF.
rates-currency = Monnaie
rates-rate = CHF pour une unité
rates-session = Séance
rates-missing = Aucun cours enregistré pour l'instant

## Splits that await a member

splits-title = Splits annoncés ou en attente de décision
split-waiting = Split { $ratio } du { $date } en attente de décision. Alertes de cours suspendues.
split-unlisted = Split { $ratio } du { $date } retiré de la liste du fournisseur, en attente de décision. Alertes de cours suspendues.
split-announced = Split { $ratio } du { $date } annoncé. Rien n'est suspendu avant ce jour.
split-reject = Rejeter
split-reject-of = Rejeter le split { $ratio } du { $date }, { $symbol }
split-reject-title = Rejeter le split { $ratio } du { $date }, { $symbol } ?
split-reject-explanation = Ne rejetez qu'une entrée qui n'est pas un split de ces actions, par exemple une scission. Confirmez un véritable split.
split-in-use = Il ne peut pas être rejeté : les cours hauts et bas annuels enregistrés sont calculés avec lui. Il reste utilisé jusqu'à ce qu'un membre le maintienne.
split-reject-final = Aucun cours et aucun jugement ne change. Un rejet est définitif : rien ne l'annule.
split-rejected = Split { $ratio } du { $date } rejeté, { $symbol }.
split-confirm = Confirmer
split-confirm-of = Confirmer le split { $ratio } du { $date }, { $symbol }
split-confirm-title = Confirmer le split { $ratio } du { $date }, { $symbol } ?
split-confirm-fetch = Les comptes du titre sont relus chez le fournisseur, divisés par le split.
split-confirm-explanation = Les valeurs par action de l'étude sont divisées par le split, en une révision à votre nom. Les C/B, la croissance et le rapport hausse/baisse ne changent pas.
split-confirm-no-study = Aucune étude de ce titre : seuls les comptes changent.
split-confirm-replaces = Les chiffres sont déjà calculés avec ce split : rien n'est relu et aucune valeur ne change.
split-confirm-final = Une confirmation est définitive : « Annuler la saisie » ne la reprend pas.
split-confirm-fetching = Lecture des comptes…
split-confirmed = Split { $ratio } du { $date } confirmé, { $symbol }.
split-keep = Maintenir
split-keep-of = Maintenir le split { $ratio } du { $date }, { $symbol }
split-keep-title = Maintenir le split { $ratio } du { $date }, { $symbol } ?
split-keep-explanation = Le fournisseur ne liste plus ce split, mais les chiffres enregistrés sont calculés avec lui. Le maintenir ne change aucune valeur et met fin à l'attente.
split-kept = Split { $ratio } du { $date } maintenu, { $symbol }.
split-keep-final = Le maintien est définitif : rien ne l'annule.
split-confirm-unlisted = Le fournisseur ne liste plus ce split ; le confirmer l'applique tout de même.
split-error-study-locked = { $name } modifie cette étude. Attendez que { $name } ait terminé, puis confirmez le split.
split-error-stale-version = Le split ou l'étude a changé entre-temps. Fermez cette question et ouvrez-la à nouveau.
split-review-new-data = Examiner les nouvelles données
split-values = Valeurs par action, avant et après le split { $ratio } du { $date }
split-value = Valeur
split-before = Avant
split-after = Après

## Causes

cause-no-key = aucune clé
cause-key-refused = clé refusée
cause-not-in-plan = hors de l'abonnement EODHD
cause-splits-not-in-plan = listes de splits hors de l'abonnement EODHD
cause-rates-not-in-plan = cours de change hors de l'abonnement EODHD
cause-statements-not-in-plan = comptes hors de l'abonnement EODHD
cause-unknown-ticker = symbole inconnu
cause-limit-reached = limite du compte EODHD atteinte
cause-budget-reached = budget du jour atteint
cause-network = EODHD ne répond pas
cause-provider-error = erreur chez EODHD
cause-provider-refused = EODHD refuse la demande
cause-unreadable-answer = réponse illisible
cause-no-close = aucun cours de clôture dans la réponse
cause-no-unit = unité du cours inconnue, cherchez d'abord la société
cause-server = erreur du serveur, voir son journal
cause-server-stopped = le serveur a été éteint ou redémarré

watchlist-title = Liste de suivi
watchlist-ticker = Symbole avec le suffixe de sa bourse
watchlist-ticker-hint = Par exemple NESN.SW ou AAPL.US.
watchlist-look-up = Chercher la société
watchlist-symbol = Symbole
watchlist-exchange = Bourse
watchlist-quote-currency = Monnaie de cotation
watchlist-statement-currency = Monnaie des comptes
watchlist-unknown = —
watchlist-follow = Ajouter à la liste de suivi
watchlist-followed = { $symbol } est dans la liste de suivi.
watchlist-empty = Aucun titre n'est encore dans la liste de suivi.
watchlist-security = Titre
watchlist-price = Cours
watchlist-price-date = Date du cours
watchlist-date-stale = { $date }, périmé
update-failed = Dernière mise à jour échouée : { $cause }
update-failed-splits = Dernière mise à jour échouée : liste des splits, { $cause }
update-not-found = Introuvable chez le fournisseur depuis le { $date }. Les mises à jour de tous les titres le laissent de côté jusqu'à ce qu'un membre choisisse à nouveau « Chercher la société » ; « Mettre à jour » le demande toujours.
days-zone-unknown = Le fuseau horaire enregistré { $zone } est inconnu de ce serveur : les jours sont comptés selon Europe/Zurich.
watchlist-zone = Zone de la dernière validation
watchlist-added = Ajouté
watchlist-added-by = Par { $name }, { $date }
watchlist-remove = Retirer
watchlist-remove-of = Retirer { $symbol } de la liste de suivi
watchlist-removed = { $symbol } n'est plus dans la liste de suivi. Une étude de ce titre reste telle quelle.
watchlist-update = Mettre à jour
watchlist-update-of = Mettre à jour { $symbol }
watchlist-select-of = Sélectionner { $symbol }
watchlist-select = Sélectionner
watchlist-update-selection = Mettre à jour la sélection
watchlist-update-all = Mettre à jour tous les titres
watchlist-run-done = { $updated ->
        [one] 1 titre mis à jour.
       *[other] { $updated } titres mis à jour.
    }
watchlist-run-ended = La mise à jour est terminée.
watchlist-run-ended-link = La page Fournisseur de données dit comment.
watchlist-run-stopped = Arrêtée : { $cause }.
watchlist-run-failed = { $failed ->
        [one] 1 non mis à jour : sa ligne dit pourquoi.
       *[other] { $failed } non mis à jour : leurs lignes disent pourquoi.
    }
watchlist-update-hint = « Mettre à jour » lit la liste des splits et les nouveaux cours de clôture d'un titre, avec la pause d'une mise à jour entre deux requêtes. Cochez des titres pour les mettre à jour ensemble.
one-updating = Mise à jour de { $symbol }…
one-done = { $symbol } est mis à jour.
one-going = La mise à jour de { $symbol } se poursuit. Relisez cette page dans un moment pour en voir le résultat.
one-failed = { $symbol } n'est pas mis à jour : { $cause }.
one-failed-splits = { $symbol } n'est pas mis à jour : sa liste des splits n'a pas pu être lue ({ $cause }), aucun cours n'a donc été demandé.

number-format = Format des nombres
number-format-save = Enregistrer le format des nombres
number-format-saved = Les nombres suivent désormais ce format.

studies-title = Études
studies-new = Nouvelle étude
studies-empty = Aucune étude pour l'instant.
studies-company = Société
studies-ticker = Symbole
studies-state = État
studies-zone = Zone
studies-ratio = Hausse/baisse
studies-validated = Dernière validation
studies-editor = En cours de saisie
studies-notes = Notes
studies-from-fetch = À partir des données d'EODHD
studies-create = Créer l'étude
studies-empty-study = Étude vide
studies-empty-explanation = Pour des chiffres saisis à la main. Rien n'est lu chez EODHD.
studies-create-empty = Créer une étude vide
studies-currency = Monnaie de cotation
studies-currency-hint = Trois lettres, comme CHF.
studies-empty-ticker = Symbole de l'étude vide, avec le suffixe de sa bourse
studies-company-name = Nom de la société (facultatif)

study-form-title = Analyse de sélection de titre
study-none = —
study-state-draft = Brouillon
study-state-validated = Validée
study-state-changed = Modifiée depuis la validation
study-new-data-mark = Nouvelles données en attente
new-data-year = Les résultats { $year } sont disponibles. Vos jugements sont inchangés.
new-data-revised = Des chiffres révisés sont disponibles. Vos jugements sont inchangés.
new-data-review = Examiner
new-data-explanation = L'étude continue d'utiliser ses valeurs. Chaque ligne montre la valeur qui attend à côté.
new-data-figure = Chiffre
new-data-in-use = Utilisé
new-data-waiting = En attente
new-data-none = —
new-data-explanation-editing = Appliquez une valeur pour l'utiliser dans l'étude, ou écartez-la. Quand plus aucune ligne n'attend, confirmez ou modifiez chaque jugement que le verdict utilise ; jusque-là, le verdict reste sur les chiffres d'avant.
new-data-decision = Décision
new-data-apply = Appliquer
new-data-apply-of = Appliquer { $figure } { $year }
new-data-decline = Écarter
new-data-decline-of = Écarter { $figure } { $year }
new-data-applied = Valeur appliquée : { $figure } { $year }.
new-data-declined = Valeur écartée : { $figure } { $year }.
review-band = Nouvelles données en cours d'examen. Confirmez ou modifiez chaque jugement marqué ci-dessous ; jusque-là, le verdict reste sur les chiffres d'avant.
review-awaits = À confirmer ou modifier
review-done = Confirmé ou modifié
review-confirm = Confirmer
review-confirm-of = Confirmer : { $judgment }
review-change = Modifier
review-change-of = Modifier : { $judgment }
review-confirmed = { $judgment } : confirmé.
review-finished = Examen terminé : le verdict utilise les nouveaux chiffres.
study-price = Cours
study-price-of = { $value } { $currency } du { $date }
study-price-of-stale = { $value } { $currency } du { $date }, périmé
study-trailing-eps = Bénéfice par action, 12 derniers mois
study-trailing-eps-of = { $value } { $currency }, au { $end }
study-prepared = Créée
study-prepared-by = Par { $name }, le { $date }
study-currencies-differ = Les comptes sont en { $statements } et les cours en { $quote }. Les chiffres ne sont pas convertis.
study-pdf = Télécharger en PDF
study-pdf-hint = Le PDF de l'étude, dans votre langue et votre format de nombres.
study-refresh-price = Actualiser le cours
study-price-refreshed = Le cours est actualisé.
study-figures-unavailable = Les chiffres ne peuvent pas être calculés à partir de ces faits.
study-low-confidence = Moins de cinq années utilisables : les moyennes portent sur moins d'années.
study-s1-title = Analyse visuelle des ventes, bénéfices et cours
study-s2-title = Évaluation de la gestion
study-s3-title = Historique cours / bénéfice
study-s4-title = Risque et rendement sur 5 ans
study-s5-title = Potentiel à 5 ans
study-s1-summary = Ventes { $sales } par an · bénéfice par action { $eps } par an
study-s2-summary = Marge avant impôt { $a } · rendement des capitaux propres { $b }
study-s3-summary = C/B moyen { $average } · C/B actuel { $current }
study-s4-summary = Prix haut prévu { $high } · prix bas prévu { $low } · hausse/baisse { $ratio }
study-s5-summary = Rendement total { $total } par an
study-s1-historical-sales = (1) Croissance historique des ventes
study-s1-projected-sales = (2) Croissance estimée des ventes
study-s1-historical-eps = (3) Croissance historique du bénéfice par action
study-s1-projected-eps = (4) Croissance estimée du bénéfice par action
study-line = droite { $first }–{ $last } : { $growth } % par an, dispersion { $spread } %
study-line-not-positive = pas de droite : le chiffre de { $year } est nul ou négatif
study-line-too-few-years = pas de droite : { $kept ->
        [one] { $kept } année retenue
       *[other] { $kept } années retenues
    }, il en faut deux
study-line-out-of-range = pas de droite : les chiffres sont trop grands
study-trend-up = en hausse
study-trend-even = stable
study-trend-down = en baisse
study-facts = Faits
study-no-facts = Cette étude ne contient encore aucun fait.
study-facts-hint = { $mark } : chiffre fourni par EODHD. Choisissez un chiffre pour voir sa source, sa date, son auteur et ses valeurs antérieures.
study-facts-suspicious = « ! » : chiffre suspect, à vérifier avant de valider. Les chiffres sans marque sont fiables.
study-facts-typed = « ✎ » : saisi à la main ; survolez-le ou placez-y le focus pour voir qui l'a saisi et ce qu'il remplace.
study-mark-provider = EOD
study-mark-typed = saisi
study-mark-rescaled = split
study-year = Année
study-missing = manquant
study-cell-label = ({ $figure } { $year }, { $source })
study-cell-suspicious = suspect : { $reason }
study-cell-typed = saisi à la main
study-kind-sales = Ventes
study-kind-eps = Bénéfice par action
study-kind-high-price = Cours haut
study-kind-low-price = Cours bas
study-kind-dividend = Dividende par action
study-kind-pre-tax-profit = Bénéfice avant impôt
study-kind-book-value = Valeur comptable par action
study-source-provider = d'EODHD
study-source-typed = saisi par un membre
study-source-rescaled = calculé pour un split à partir de la valeur utilisée
study-details-title = { $figure } { $year }
study-details-close = Fermer
study-details-value = Valeur
study-details-source = Source
study-details-date = Date
study-details-author = Apporté par
study-details-earlier = Valeurs antérieures
study-details-no-earlier = Aucune
study-details-earlier-value = { $value } { $currency }, { $date }, { $name }
study-s2-a = A · % marge avant impôt
study-s2-b = B · % rendement des c. propres
study-s2-legend = A = bénéfice avant impôt ÷ ventes × 100 · B = BPA ÷ valeur comptable par action × 100 · tendance = dernière année face à la moyenne
study-average = Moyenne
study-years = { $years ->
        [one] { $years } année
       *[other] { $years } années
    }
study-trend = Tendance
study-s3-a = A · Haut
study-s3-b = B · Bas
study-s3-c = C · BPA
study-s3-d = D · A÷C
study-s3-e = E · B÷C
study-s3-f = F · Div.
study-s3-g = G · F÷C %
study-s3-h = H · F÷B %
study-s3-average-pe = C/B moyen (D et E)
study-s3-current-pe = C/B actuel
study-s3-relative-value = Valeur relative
study-s4-a = A · Prix haut prévu
study-s4-a-value = C/B haut { $pe } × BPA estimé haut { $eps } = { $high }
study-s4-b = B · Prix bas prévu, quatre candidats
study-s4-b-a = (a) C/B bas { $pe } × BPA estimé bas { $eps } = { $value }
study-s4-b-b = (b) prix bas moyen des 5 dernières années = { $value }
study-s4-b-c = (c) plus bas sévère récent = { $value }
study-s4-b-d = (d) prix soutenu par le dividende = { $value }
study-s4-chosen = retenu
study-s4-low = Prix bas prévu
study-s4-c = C · Zonage
study-s4-c-value = { $low } · quart inférieur jusqu'à { $lower } · moitié centrale jusqu'à { $upper } · quart supérieur jusqu'à { $high }
study-s4-c-none = — (prévision incomplète ou plage nulle)
study-s4-d = D · Ratio hausse / baisse
study-s4-e = E · Objectif de cours, % au-dessus du cours
study-s5-present-yield = Rendement actuel
study-s5-average-yield = Rendement moyen
study-s5-average-eps = Bénéfice par action annuel moyen
study-s5-average-dividend = Dividende annuel moyen
study-s5-appreciation = Plus-value prévue
study-s5-annual-appreciation = Plus-value prévue par an
study-s5-total-return = Rendement total prévu par an

error-wrong-sign-in = Le nom ou le mot de passe est incorrect.
error-too-many-attempts = Trop d'essais pour ce nom. Réessayez dans { $minutes } minutes.
error-busy = Beaucoup de personnes se connectent en ce moment. Réessayez dans quelques secondes.
error-wrong-setup-code = Ce n'est pas le code d'installation. Le code actuel est dans le dernier journal du serveur.
error-already-set-up = Il existe déjà un administrateur. Rechargez la page pour vous connecter.
error-invalid-name = Le nom doit avoir entre 1 et { $max } caractères.
error-password-too-short = Le mot de passe doit avoir au moins { $min } caractères.
error-password-too-long = Le mot de passe peut avoir { $max } caractères au plus.
error-passwords-differ = Les deux mots de passe sont différents.
error-not-allowed = Votre niveau d'accès ne le permet pas.
error-not-signed-in = Votre session est terminée. Connectez-vous de nouveau.
error-other-address = Ouvrez steadyinvest à l'adresse { $address }. Le serveur n'accepte les changements que depuis cette adresse.
error-database-unreachable = La base de données ne répond pas. Réessayez dans un instant.
error-server-unreachable = Le serveur ne répond pas. Réessayez dans un instant.
error-not-found = Le serveur ne connaît pas cette commande. Rechargez la page.
error-invalid-request = Le serveur n'a pas pu lire cette demande. Rechargez la page.
error-internal = Le serveur a rencontré une erreur. Son journal en donne la raison.
error-own-account-closed = Votre compte est fermé.
error-password-change-needed = Choisissez d'abord votre propre mot de passe. Rechargez la page.
error-wrong-password = Le mot de passe actuel est incorrect.
error-same-password = C'est le mot de passe provisoire. Choisissez-en un autre.
error-name-taken = Un compte, ouvert ou fermé, porte déjà ce nom.
error-unknown-member = Ce compte n'existe plus ou il est fermé. Rechargez la page.
error-last-administrator = C'est le seul administrateur. Donnez d'abord ce niveau à un autre compte.
error-invalid-server = Le serveur doit avoir un nom ou une adresse sans espace, et un port entre 1 et 65535.
error-invalid-address = Ce n'est pas une adresse e-mail.
error-no-mail-settings = Enregistrez d'abord les réglages de l'e-mail.
error-no-mail-password = Saisissez le mot de passe de cet utilisateur. Un autre serveur, port, chiffrement ou utilisateur le demande de nouveau.
error-private-folder = Le serveur ne peut pas utiliser son dossier privé, qui contient le mot de passe SMTP et la clé EODHD. Son journal en donne la raison.
error-backup-running = Une sauvegarde est en cours. Réessayez dans un instant.
error-unknown-backup = Cette sauvegarde n'est plus là. Rechargez la page.
error-backup-failed = La sauvegarde a échoué. Raison : { $reason }
error-mail-unreachable = Le serveur SMTP ne répond pas. Vérifiez son nom, le port et le chiffrement. Raison : { $reason }
error-mail-encryption = Pas de connexion chiffrée avec le serveur SMTP. Vérifiez le chiffrement et le port. Raison : { $reason }
error-mail-sign-in = Le serveur SMTP refuse l'utilisateur ou le mot de passe. Raison : { $reason }
error-mail-refused = Le serveur SMTP refuse le message. Raison : { $reason }
error-invalid-provider-key = Tapez la clé telle qu'EODHD la donne : lettres, chiffres, points, traits d'union et soulignés, 200 caractères au plus.
error-no-provider-key = Aucune clé EODHD n'est enregistrée. Un administrateur la tape sur la page Fournisseur de données.
error-invalid-ticker = Tapez le symbole avec le suffixe de sa bourse, comme NESN.SW ou AAPL.US.
error-unknown-ticker = EODHD ne connaît pas ce symbole. Vérifiez le suffixe de la bourse.
error-provider-refused = { $reason ->
        [key] EODHD refuse la clé enregistrée. Un administrateur la vérifie sur la page Fournisseur de données.
        [plan] EODHD refuse cette demande : l'abonnement du compte EODHD ne la comprend pas.
       *[limit] Le compte EODHD a atteint sa limite d'utilisation. Le serveur n'envoie aucune demande avant 00:00 UTC.
    }
error-budget-reached = Le budget d'appels du jour est atteint. Le serveur n'envoie aucune demande à EODHD avant 00:00 UTC. Un administrateur peut changer le budget sur la page Fournisseur de données.
error-daily-budget-reached = Budget du jour atteint : { $used } appels sur { $budget }. Aucune mise à jour à la main avant 00:00 UTC, sauf si un administrateur augmente le budget sur la page Fournisseur de données.
error-invalid-budget = Tapez un nombre entier d'appels entre 1 et { $max }.
error-run-going = { $kind ->
        [manual] Une mise à jour de tous les titres est en cours
        [selection] Une mise à jour d'une sélection est en cours
        [one] Une mise à jour d'un titre est en cours
        [scheduled] La mise à jour planifiée est en cours
       *[other] Une mise à jour est en cours
    }{ $covers ->
        [yes] {" "}et comprend ce titre. Son résultat paraîtra à la fin.
        [maybe] . Elle peut comprendre ce titre ; si le cours de ce titre n'a pas changé quand elle sera terminée, réessayez.
       *[other] . Réessayez quand elle sera terminée.
    }
error-empty-selection = Cochez au moins un titre.
error-no-waiting-split = Ce split n'attend plus de décision.
error-announced-split = Ce split s'applique à partir d'un jour ultérieur. Il peut être décidé dès ce jour.
error-invalid-run-pause = Tapez un nombre entier de secondes entre { $min } et { $max }.
error-invalid-time = Tapez une heure du jour, par exemple 06:00.
error-invalid-time-zone = Ce fuseau horaire est inconnu. Tapez un nom comme Europe/Zurich.
error-split-beside-another = Un autre split du même rapport, { $ratio } du { $date }, est déjà utilisé : les deux recalculeraient les mêmes chiffres.
error-split-in-use = Ce split ne peut pas être rejeté : les cours hauts et bas annuels enregistrés sont calculés avec lui.
error-split-not-restated = Le fournisseur n'a pas encore divisé le bénéfice par action par ce split. Le split reste en attente ; confirmez-le après la prochaine mise à jour du fournisseur.
error-split-figure-missing = Le fournisseur ne donne plus { $figure } { $year }, que l'étude utilise. Le split reste en attente : saisissez ce chiffre d'après le rapport de la société, puis confirmez à nouveau le split.
error-split-changed = Les splits de ce titre ont changé entre-temps. La liste est relue.
error-split-review-first = Examinez d'abord les nouvelles données de cette étude, puis confirmez le split.
error-not-waiting = Cette valeur n'attend plus : elle a été appliquée ou écartée, ou une valeur plus récente est arrivée. La liste est relue.
error-split-waiting = Un split de ce titre attend une décision. Décidez du split avant d'appliquer une valeur ; une valeur peut être écartée dès maintenant.
error-new-data-waiting = Appliquez ou écartez d'abord chaque valeur en attente.
error-nothing-to-confirm = Ce jugement n'attend aucune confirmation. Un jugement vide se modifie, il ne se confirme pas.
error-provider-unreachable = EODHD ne répond pas. Réessayez dans un moment.
error-provider-busy = D'autres lectures chez EODHD sont en cours. Réessayez dans un moment.
error-provider-answer = La réponse d'EODHD ne peut pas être lue. Le journal du serveur en donne la raison.
error-unknown-security = Cherchez d'abord cette société.
error-not-followed = Ce titre n'est ni suivi ni étudié : aucune mise à jour ne le sert. Relisez la liste de suivi.
error-unknown-study = Cette étude n'existe pas. Ouvrez-la depuis la liste des études.
error-unknown-section = Le formulaire n'a pas cette section. Rechargez la page.
error-invalid-currency = Tapez la monnaie de cotation en trois lettres, comme CHF.

# Saisie des chiffres et des jugements (épique 3, histoire 3)
study-edit = Modifier
study-finish = Terminer la modification
study-undo = Annuler la saisie
study-next-unchecked = Prochain à vérifier (N)
study-editing-hint = Entrée, Tab ou la sortie d'un champ l'enregistre ; Échap rend la valeur d'avant. Espace met ✓ sur un chiffre, Espace à nouveau le remet à revoir ; N va au prochain chiffre à vérifier.
study-saving = Enregistrement…
study-saved-at = Enregistré à { $time }
study-not-saved = Non enregistré
study-retry = Réessayer
study-all-checked = Il ne reste aucun chiffre à vérifier.
study-tag-validated = validé
study-tag-to-review = à revoir
study-tag-none = non vérifié
study-cell-label-tagged = ({ $figure } { $year }, { $source }, { $tag })
study-cell-label-missing = ({ $figure } { $year })
study-add-year = Ajouter une année
study-add-year-label = Année à ajouter
study-typed-price = Saisir le cours
study-typed-currency = EODHD cote ce titre en { $quote }. La monnaie donnée à la création de l'étude, { $typed }, ne s'applique plus.
study-judgments = Jugements
study-judgments-rule = Les mises à jour changent les faits, jamais vos jugements.
study-j-judged-avg-high-pe = C/B moyen haut
study-j-judged-avg-low-pe = C/B moyen bas
study-j-estimated-high-eps = Bénéfice par action estimé haut
study-j-estimated-low-eps = Bénéfice par action estimé bas
study-j-projected-sales-growth-pct = Croissance estimée des ventes, % par an
study-j-projected-eps-growth-pct = Croissance estimée du bénéfice par action, % par an
study-j-recent-severe-low = Plus bas sévère récent, pour l'option (c)
study-j-present-full-year-dividend = Dividende actuel sur l'année, pour l'option (d)
study-j-forecast-low-option = Prix bas prévu
study-j-option-a = (a) C/B bas × BPA estimé bas
study-j-option-b = (b) prix bas moyen des 5 dernières années
study-j-option-c = (c) plus bas sévère récent
study-j-option-d = (d) prix soutenu par le dividende
study-j-excluded-years = Années hors des droites
study-j-excluded-none = Aucune
study-j-exclude-year = Laisser { $year } de côté
study-j-rationale = Justification
study-j-details = Détails
study-j-details-of = Détails de { $judgment }
study-j-not-set = Personne n'a encore fixé ce jugement.
study-j-set-by = Fixé par
study-j-set-at = Date
study-j-method = Version de la méthode
study-j-facts = Faits de départ
study-j-fact = { $figure } { $period } : { $value } { $currency } (révision { $revision })
study-j-no-facts = Aucun
error-study-locked = { $name } modifie cette étude. Vous pouvez la lire.
error-no-lock = Vous ne tenez plus le verrou de cette étude. Choisissez Modifier pour continuer ; une valeur non enregistrée reste dans son champ.
error-stale-version = L'étude a changé depuis que cette page l'a lue. Rechargez la page ; une valeur non enregistrée reste dans son champ.
error-invalid-entry = Cette saisie ne correspond pas à l'étude. Rechargez la page.
error-invalid-number = Tapez un nombre, avec un point ou une virgule pour les décimales.
error-rationale-too-long = La justification peut compter au plus { $max } caractères.
error-nothing-to-undo = Il ne reste aucune saisie de votre part à annuler dans cette session de modification.
error-outside-window = Seules les dix dernières années fiscales sont étudiées ; cette année les précède.
error-checked-cell = Ce chiffre est vérifié (✓). Retirez d'abord le ✓ : le chiffre passe à revoir et peut être saisi.

# Un seul rédacteur à la fois (épique 3, histoire 4)
study-edit-again = Modifier à nouveau
study-edit-here = Modifier ici
study-held = { $name } modifie cette étude depuis { $since }. Vous pouvez la lire.
study-held-admin = { $name } modifie cette étude depuis { $since }. Vous pouvez la lire, ajouter une note, ou mettre fin à cette modification.
study-end-editing = Mettre fin à cette modification
study-end-question = Mettre fin à la modification de { $name } ? Sa dernière saisie date de { $time }. Ses saisies confirmées sont enregistrées ; une valeur non confirmée n'est pas enregistrée.
study-end-confirm = Mettre fin à la modification
study-end-cancel = Annuler
study-ended-by-you = La modification de { $name } a pris fin.
study-other-tab = Vous modifiez cette étude dans un autre onglet.
study-ends-at = La modification prend fin à { $time } sans nouvelle saisie.
study-attention = Attention :
study-time-left = (dans { $minutes } min { $seconds } s)
study-keep-editing = Continuer la modification
study-ended-idle = La modification a pris fin à { $time } après 15 minutes sans saisie. Les saisies confirmées sont enregistrées.
study-ended-administrator = { $name } a mis fin à votre modification à { $time }. Les saisies confirmées sont enregistrées.
study-ended-replaced = Votre modification est passée dans un autre onglet à { $time }. Les saisies confirmées sont enregistrées.
study-ended-finished = Votre modification a été terminée ailleurs à { $time }. Les saisies confirmées sont enregistrées.
study-ended-unknown = Votre modification a pris fin ; le serveur n'a pas dit pourquoi. Les saisies confirmées sont enregistrées.
study-ended-fields = Une valeur non confirmée reste dans son champ, non enregistrée, pour que vous puissiez la copier.
study-newer = { $name } a enregistré des modifications.
study-show-them = Les afficher
study-signed-out = Votre session est terminée : ce que vous saisissez ici n'est pas enregistré. Connectez-vous de nouveau dans un autre onglet, puis choisissez Réessayer ; ou connectez-vous sur cette page, ce qui quitte cette étude.
study-sign-in-here = Se connecter sur cette page
study-offline = Le serveur ne répond pas : ce que vous saisissez maintenant n'est pas enregistré tant qu'il ne répond pas.

# La projection proposée à côté des jugements de croissance (E03-REQ-68 à 76) et la barre du
# verdict (E03-REQ-77 à 82). Les zones sont des noms de bandes de la fourchette prévue, jamais des conseils.
study-proposed = Proposé : { $growth } % par an
study-accept = Accepter
study-accept-of = Accepter la valeur proposée : { $judgment }
study-warning-fast-growth = Plus de 20 % par an
study-warning-irregular = Bénéfices trop irréguliers pour une droite (dispersion { $spread } %)
study-gap-below = Dernier bénéfice par action { $gap } % sous la droite
study-gap-above = Dernier bénéfice par action { $gap } % au-dessus de la droite
study-gap-on = Dernier bénéfice par action sur la droite
verdict-title = Verdict de l'étude
verdict-zone-buy = Zone d'achat
verdict-zone-hold = Zone de conservation
verdict-zone-sell = Zone de vente
verdict-below-low = Prévision à revoir
verdict-above-high = Au-dessus du prix haut prévu
verdict-zone-unknown = Zone inconnue
verdict-price = Cours { $value } { $currency } du { $date }
verdict-price-stale = Cours { $value } { $currency } du { $date }, périmé
verdict-no-price = Pas de cours
verdict-ratio = Hausse/baisse { $ratio }
verdict-return = Rendement prévu { $value } par an
verdict-provisional = Provisoire
verdict-full = Toutes les données vérifiées
verdict-data-of = données du { $date }
verdict-reason-missing = une donnée manque
verdict-reason-to-review = chiffres non vérifiés
verdict-reason-proposed = une valeur proposée
verdict-reason-stale = cours de plus de 7 jours
verdict-reason-low-confidence = moins de 5 années complètes
verdict-reason-waiting-split = un split attend une décision
verdict-reason-review = nouvelles données en cours d'examen
verdict-reason-draft = non validée
verdict-unavailable = Pas de verdict : les chiffres de cette étude ne se calculent pas ensemble.
error-no-proposal = Il n'y a pas de droite, donc rien n'est proposé. Saisissez une valeur.
chart-growth-title = Ventes, bénéfice par action et cours sur une échelle semi-logarithmique
chart-growth-hint = Des pentes égales sont des croissances égales. Les lignes fines montrent 5 % à 30 % par an depuis le dernier point de la droite des bénéfices.
chart-pe-title = C/B haut et bas par année
chart-edit-hint = Faites glisser une ligne ou saisissez sa valeur. Une ligne active se déplace de 0,1 à chaque touche fléchée.
chart-nothing = Pas encore d'année complète à tracer.
chart-sales = Ventes
chart-eps = BPA
chart-price = Fourchette de cours
chart-proposed = Proposé
chart-typed-legend = creux : saisi à la main
chart-typed = Saisi à la main
chart-average = Moyenne
chart-not-set = non fixé
chart-high-pe = C/B haut
chart-low-pe = C/B bas
chart-line-of = { $judgment }, ligne
chart-value-growth = { $value } % par an
chart-value-unset = non fixé, depuis { $value }
chart-table = Valeurs du graphique : { $chart }
chart-year = Année
chart-projection = { $figure } : { $from } en { $first }, { $to } en { $last }, { $growth } % par an
chart-projection-proposed = { $figure }, proposé : { $from } en { $first }, { $to } en { $last }, { $growth } % par an
chart-judged = { $judgment } : { $value }

# Validation (E03-REQ-91 à 105). Les zones sont nommées comme des zones ; les critères sont des faits.
validation-title = Validation
validation-validate = Valider
validation-nothing-blocks = Rien n'empêche la validation.
validation-blocker-suspicious = Chiffres suspects : { $count }
validation-blocker-to-review = Chiffres à revoir : { $count }
validation-blocker-missing = Chiffres manquants : { $count }
validation-blocker-currency = Chiffres saisis dans une monnaie que l'étude n'utilise plus : { $count }. Saisissez-les à nouveau.
validation-blocker-proposed = Valeur proposée utilisée : { $judgment } (donne { $result })
validation-blockers-title = Avant de valider ({ $count }) :
validation-blocker-empty = Jugement vide : { $judgment }
validation-blocker-rationale = Justification vide
validation-blocker-review = Examen des nouvelles données
validation-blocker-stale-price = Cours de plus de 7 jours : actualisez-le ou saisissez-le
validation-blocker-missing-price = Pas de cours : actualisez-le ou saisissez-le
validation-blocker-few-years = Moins de 5 années complètes
validation-blocker-no-figures = Les chiffres ne se calculent pas ensemble
validation-blocker-not-full = Verdict pas encore complet : l'étude est relue
validation-blocker-already-validated = Déjà validée, rien n'a changé depuis
validation-blocker-waiting-split = Split { $ratio } du { $date } en attente de décision
validation-draft = Brouillon, jamais validée
validation-validated-by = Validée par { $name } le { $date }
validation-changed-by = Validée par { $name } le { $date }, dernière révision par { $changer } le { $changed }
validation-compare = Comparer avec la validation
validation-compare-title = La validation du { $date } à côté des chiffres actuels
validation-figure = Chiffre
validation-at-validation = À la validation
validation-now = Aujourd'hui
validation-same = identique
validation-differs = diffère
validation-band = Depuis la validation du { $date } : { $list }.
validation-difference-zone = la zone a changé
validation-difference-criterion = le critère « { $criterion } » a changé
validation-difference-method = la version de la méthode a changé
validation-difference-new-data-year = les résultats { $year } attendent
validation-difference-new-data-revised = des chiffres révisés attendent
validation-row-position = Zone
validation-row-price = Cours
validation-row-ratio = Hausse/baisse
validation-row-relative-value = Valeur relative
validation-row-appreciation = Plus-value prévue
validation-row-total-return = Rendement prévu par an
validation-row-forecast-low = Prix bas prévu
validation-row-buy-top = Haut de la zone d'achat
validation-row-hold-top = Haut de la zone de conservation
validation-row-forecast-high = Prix haut prévu
validation-row-method = Version de la méthode
criteria-title = Les quatre critères
criterion-ratio = Hausse/baisse d'au moins 3
criterion-relative-value = Valeur relative sous son plafond
criterion-low-zone = Cours dans la zone d'achat
criterion-appreciation = Plus-value d'au moins le double
criterion-met = rempli
criterion-unmet = non rempli
criterion-unknown = inconnu, chiffres manquants
criterion-withheld = non indiqué : le cours est hors de la fourchette prévue
criterion-of = { $criterion } : { $value }
studies-validated-on = { $date }, { $name }
error-validation-blocked = L'étude ne peut pas encore être validée : la liste à côté de Valider dit pourquoi.

# Notes, réserves et historique (E03-REQ-106 à 116)
study-held-note = { $name } modifie cette étude depuis { $since }. Vous pouvez la lire et ajouter une note.
notes-title = Notes
notes-none = Aucune note pour l'instant.
notes-concern = Réserve
notes-concerns = Réserves ouvertes
notes-concern-of = Réserve de { $name }, { $date } :
notes-corrects = Corrige la note de { $name } du { $date }
notes-corrects-unknown = Corrige une note antérieure
notes-corrected-by = Corrigée par une note ultérieure
notes-withdrawn-by = Réserve retirée par { $name } le { $date }.
notes-withdrawn-closed = Réserve retirée par { $name } le { $date }, le compte de { $author } étant fermé.
notes-correct = Corriger
notes-correct-of = Corriger votre note du { $date }
notes-withdraw = Retirer la réserve
notes-withdraw-of = Retirer la réserve de { $name } du { $date }
notes-new = Nouvelle note
notes-mark-concern = Réserve
notes-concern-hint = Une réserve reste à côté du verdict jusqu'à ce que son auteur la retire. Elle n'empêche pas la validation. Une note n'est jamais modifiée : « Corriger » écrit une nouvelle note qui nomme la précédente.
notes-add = Ajouter une note
notes-save-correction = Enregistrer la correction
notes-cancel = Annuler
notes-correcting = Correction de votre note du { $date }. La note précédente reste.
notes-added = La note est ajoutée.
notes-corrected = La correction est ajoutée ; la note précédente reste.
notes-withdrawn = La réserve est retirée ; la note reste.
history-title = Historique
history-when = Quand
history-who = Qui
history-what = Quoi
history-open = Révision
history-open-revision = Ouvrir la révision { $number }
history-see-note = Voir la note
history-created = Étude créée
history-validation = Validation
history-undo = Annulation de la révision { $number }
history-split = Split { $ratio } du { $date } confirmé
history-judgment = Jugement : { $judgment }
history-accept = Proposition acceptée : { $judgment }
history-apply = Valeur appliquée : { $figure } { $year }
history-decline = Valeur écartée : { $figure } { $year }
history-confirm = Jugement confirmé : { $judgment }
history-figure = Chiffre saisi : { $figure } { $year }
history-check = Vérification : { $figure } { $year }
history-checked = { $count } vérifications par { $name }
history-checked-show = Afficher les { $count } vérifications par { $name }
history-filter = Afficher
history-filter-all = Tout
history-filter-judgments = Jugements
history-filter-notes = Notes
history-filter-validations = Validations
history-filter-none = Rien de ce genre pour l'instant.
history-price = Cours saisi
history-entry = Saisie
history-note = Note
history-concern = Réserve
history-correction = Correction d'une note
history-withdrawal = Réserve de { $author } retirée
history-revision-of = Révision { $number }, par { $name }, { $date }
history-for-reading = En lecture : l'étude telle que cette révision l'a laissée, avec le cours de son époque.
history-verdict-of = Verdict de la révision { $number }
history-copy = Copier cette valeur
history-copy-of = Copier cette valeur : { $judgment }
error-empty-note = La note est vide.
error-note-too-long = Une note compte au plus { $max } caractères.
error-unknown-note = Cette note n'existe pas.
error-note-corrected = Cette note a déjà une correction : corrigez la plus récente.
error-no-open-concern = Cette réserve est déjà retirée.
error-unknown-revision = Cette révision n'existe pas.

# Les boutons (essai de 0.1.0-rc.2 par le propriétaire) : ce que lit un bouton à l'œuvre, et
# pourquoi un bouton inactif n'agit pas, écrit à côté de lui.
button-working = En cours…
button-updating = Mise à jour en cours…
button-backing-up = Sauvegarde en cours…
button-downloading = Téléchargement en cours…
button-reason-tick = Cochez au moins un titre
button-reason-updating = Une mise à jour est en cours
button-reason-backup-running = Une sauvegarde est en cours
button-reason-wait = En attente de la réponse du serveur
button-reason-split-changed = Les splits ont changé : fermez et redemandez
button-reason-held = { $name } modifie cette étude
button-reason-blockers = Réglez d'abord les points de la liste à côté

## Vérification des chiffres suspects (story 3.10)
check-title = Vérifier un chiffre suspect
check-position = { $position } sur { $total }
check-value = { $value } { $currency }
check-source = { $source }, { $date }
check-what = Comparez ce chiffre avec le rapport annuel de l'entreprise. S'il est juste, choisissez « Exact ». S'il est faux, choisissez « Corriger » et saisissez la bonne valeur.
check-what-missing = Ce chiffre manque. Si l'entreprise l'a publié, choisissez « Corriger » et saisissez-le. Si elle n'en a publié aucun, choisissez « Exact » : l'année est alors écartée des droites de croissance.
check-exact = Exact
check-correct = Corriger
check-close = Fermer
check-none-left = Il ne reste aucun chiffre suspect.
check-done = { $figure } { $year } vérifié.
suspicious-change = { $figure } { $year } : { $change } % depuis { $from }
suspicious-sign-change = { $figure } { $year } : le signe a changé depuis { $from }
suspicious-missing = { $figure } { $year } : manque entre { $before } et { $after }
suspicious-does-not-add-up = { $figure } { $year } : les périodes intermédiaires ne s'additionnent pas à l'année
suspicious-high-below-low = { $figure } { $year } : sous le cours bas de l'année
typed-summary = { $count ->
    [one] 1 chiffre saisi à la main :
   *[other] { $count } chiffres saisis à la main :
}
check-still = Toujours inhabituel : confirmez-le avec « Exact » si la valeur est juste.
typed-summary-many = { $count } chiffres saisis à la main.
typed-see-list = Voir la liste
typed-outside = hors des dix ans, non utilisé
typed-item = { $figure } { $year } ({ $author })
typed-by = Saisi par { $author } le { $date }.
typed-replaces = Il remplace { $value } d'EODHD.
typed-replaces-none = Il n'y avait pas de valeur d'EODHD avant.

## Story 3.11 — les axes du graphique, les valeurs de référence de chaque jugement et l'aide de chaque champ.
chart-axes = Axes du graphique
chart-axes-one = Un axe
chart-axes-separate = Axes séparés
chart-axis-one = Ventes (millions), BPA et cours
chart-axis-sales = Ventes, millions
chart-axis-per-share = BPA et cours
chart-sales-millions = Ventes, millions
chart-growth-line = Ligne de croissance
chart-growth-hint-one = Un axe semi-logarithmique : des pentes égales sont des croissances égales. Les lignes fines montrent 5 % à 30 % par an depuis le dernier point de la droite des bénéfices.
chart-growth-hint-separate = Les ventes sur l'axe de gauche, le bénéfice par action et le cours sur l'axe de droite. Les deux axes donnent la même hauteur à une décade : des pentes égales sont des croissances égales sur l'un comme sur l'autre. Les lignes fines montrent 5 % à 30 % par an depuis le dernier point de la droite des bénéfices.
chart-axes-refused = Le choix des axes n'est pas enregistré : { $reason }
ref-title = Valeurs utilisées
ref-historical = Croissance historique : { $value }
ref-latest = { $year } : { $value }
ref-latest-sales = Ventes { $year } : { $value } millions
ref-latest-eps = BPA { $year } : { $value }
ref-horizon-sales = Ventes { $year } à cette croissance : { $value } millions
ref-horizon-eps = BPA { $year } à cette croissance : { $value }
ref-horizon-proposed = { $text } (croissance proposée)
ref-trailing-eps = BPA des 12 derniers mois : { $value }
ref-average-high-pe = C/B moyen haut, section 3 : { $value }
ref-average-low-pe = C/B moyen bas, section 3 : { $value }
ref-yearly = { $year } : { $value }
ref-high-pe-years = C/B haut par année :
ref-low-pe-years = C/B bas par année :
ref-low-prices = Cours bas par année :
ref-dividends = Dividende par action par année :
ref-option = { $option } donne { $value }
ref-option-c = L'option (c) donne { $value }
ref-option-d = L'option (d) donne { $value }
ref-none = pas encore de valeur
help-of = Aide : { $label }
help-chart-axes = Un axe trace les ventes, le bénéfice par action et les cours sur la même échelle semi-logarithmique, comme sur le formulaire NAIC. Les axes séparés tracent les ventes à gauche et les valeurs par action à droite, chacun ajusté à ses valeurs ; les deux axes donnent la même hauteur à une décade, si bien que des pentes égales sont des croissances égales. Le choix est enregistré pour vous, sur la page et dans le PDF.
help-figure-sales = Le chiffre d'affaires annuel publié par la société, dans la monnaie des comptes. Le graphique le montre en millions. La méthode NAIC lit sa croissance sur le graphique semi-logarithmique ; une droite régulière signifie une croissance régulière.
help-figure-eps = Le bénéfice par action de l'exercice : le bénéfice net divisé par le nombre d'actions. La méthode NAIC le projette à cinq ans et le multiplie par un C/B pour donner les prix prévus. L'étude signale une croissance de la droite au-dessus de 20 % par an ou une dispersion au-dessus de 25 %.
help-figure-high-price = Le cours le plus haut de l'exercice. Divisé par le bénéfice par action de l'année, il donne le C/B haut de la section 3.
help-figure-low-price = Le cours le plus bas de l'exercice. Divisé par le bénéfice par action de l'année, il donne le C/B bas de la section 3 ; l'option (b) fait la moyenne des cours bas des cinq dernières années.
help-figure-dividend-per-share = Le dividende versé pour chaque action sur l'exercice. La section 3 le compare au bénéfice (taux de distribution) et au cours bas (rendement haut) ; l'option (d) utilise le rendement le plus haut.
help-figure-pre-tax-profit = Le bénéfice avant impôt de l'exercice. La section 2 le divise par les ventes : la marge avant impôt, lue avec sa moyenne sur cinq ans et sa tendance.
help-figure-book-value-per-share = Les fonds propres divisés par le nombre d'actions. La section 2 divise le BPA par cette valeur : le rendement des fonds propres, lu avec sa moyenne sur cinq ans et sa tendance.
help-j-projected-sales-growth-pct = La croissance annuelle des ventes que vous jugez probable pour les cinq prochaines années, en pour cent. La méthode NAIC la compare à la croissance historique de la droite ; le graphique la trace du dernier point de la droite jusqu'à l'horizon.
help-j-projected-eps-growth-pct = La croissance annuelle du bénéfice par action que vous jugez probable pour les cinq prochaines années, en pour cent. Elle donne le BPA estimé haut quand vous n'en saisissez pas. L'étude la signale au-dessus de 20 % par an.
help-j-estimated-high-eps = Le bénéfice par action attendu à l'horizon, cinq ans après la dernière année complète. Multiplié par le C/B moyen haut, il donne le prix haut prévu. Sans valeur, l'étude utilise la croissance estimée.
help-j-estimated-low-eps = Le bénéfice par action d'une mauvaise année dans les cinq prochaines. La méthode NAIC le prend au dernier BPA ou en dessous, pas sur la ligne de croissance. Multiplié par le C/B moyen bas, il donne l'option (a) du prix bas prévu.
help-j-judged-avg-high-pe = Le C/B haut que vous jugez probable pour les cinq prochaines années. La méthode NAIC part de la moyenne des C/B hauts annuels de la section 3 ; multiplié par le BPA estimé haut, il donne le prix haut prévu.
help-j-judged-avg-low-pe = Le C/B bas que vous jugez probable pour les cinq prochaines années. La méthode NAIC part de la moyenne des C/B bas annuels de la section 3 ; multiplié par le BPA estimé bas, il donne l'option (a).
help-j-recent-severe-low = Un cours bas atteint lors d'une baisse récente du marché, pour l'option (c) du prix bas prévu. Les cours bas de la section 3 montrent les plus bas de chaque année.
help-j-present-full-year-dividend = Le dividende de l'exercice en cours, par action. Il donne le rendement actuel de la section 5 et l'option (d) : le prix auquel il égalerait le rendement le plus haut de la section 3.
help-j-forecast-low-option = La façon de fixer le prix bas prévu : (a) C/B bas × BPA estimé bas ; (b) le cours bas moyen des cinq dernières années ; (c) un plus bas sévère récent ; (d) le prix que soutient le dividende. La méthode NAIC maintient le prix bas prévu au niveau du cours actuel ou en dessous.
help-j-excluded-years = Les années laissées hors des droites de tendance des ventes et du BPA, par exemple une année marquée par un événement inhabituel. Les autres années restent à leur date ; les mêmes années sont laissées hors des deux droites.
help-j-rationale = La justification de vos jugements, dans vos mots. Elle est enregistrée avec l'étude et son historique ; une étude n'est validée qu'avec une justification.
