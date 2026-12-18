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
watchlist-zone = Zone de la dernière validation
watchlist-added = Ajouté
watchlist-added-by = Par { $name }, { $date }
watchlist-remove = Retirer
watchlist-remove-of = Retirer { $symbol } de la liste de suivi
watchlist-removed = { $symbol } n'est plus dans la liste de suivi. Une étude de ce titre reste telle quelle.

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
studies-currency-hint = Trois lettres, comme CHF. Inutile quand la société a été cherchée.
studies-company-name = Nom de la société (facultatif)

study-form-title = Analyse de sélection de titre
study-none = —
study-state-draft = Brouillon
study-state-validated = Validée
study-state-changed = Modifiée depuis la validation
study-price = Cours
study-price-of = { $value } { $currency } du { $date }
study-trailing-eps = Bénéfice par action, 12 derniers mois
study-trailing-eps-of = { $value } { $currency }, au { $end }
study-prepared = Créée
study-prepared-by = Par { $name }, le { $date }
study-currencies-differ = Les comptes sont en { $statements } et les cours en { $quote }. Les chiffres ne sont pas convertis.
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
study-facts-hint = { $mark } signale un chiffre d'EODHD. Choisissez un chiffre pour voir sa source, sa date, son auteur et ses valeurs antérieures.
study-mark-provider = EOD
study-mark-typed = saisi
study-year = Année
study-missing = manquant
study-cell-label = ({ $figure } { $year }, { $source })
study-kind-sales = Ventes
study-kind-eps = Bénéfice par action
study-kind-high-price = Cours haut
study-kind-low-price = Cours bas
study-kind-dividend = Dividende par action
study-kind-pre-tax-profit = Bénéfice avant impôt
study-kind-book-value = Valeur comptable par action
study-source-provider = d'EODHD
study-source-typed = saisi par un membre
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
study-average-of = Moyenne { $years ->
        [one] d'{ $years } année
       *[other] de { $years } années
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
       *[limit] Le compte EODHD a atteint sa limite d'utilisation. Réessayez plus tard.
    }
error-provider-unreachable = EODHD ne répond pas. Réessayez dans un moment.
error-provider-busy = D'autres lectures chez EODHD sont en cours. Réessayez dans un moment.
error-provider-answer = La réponse d'EODHD ne peut pas être lue. Le journal du serveur en donne la raison.
error-unknown-security = Cherchez d'abord cette société.
error-unknown-study = Cette étude n'existe pas. Ouvrez-la depuis la liste des études.
error-unknown-section = Le formulaire n'a pas cette section. Rechargez la page.
error-invalid-currency = Tapez la monnaie de cotation en trois lettres, comme CHF.
error-no-recent-price = EODHD n'a aucun cours de ce titre pour les deux dernières semaines.
