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
error-private-folder = Le serveur ne peut pas utiliser son dossier privé, qui contient le mot de passe SMTP. Son journal en donne la raison.
error-mail-unreachable = Le serveur SMTP ne répond pas. Vérifiez son nom, le port et le chiffrement. Raison : { $reason }
error-mail-encryption = Pas de connexion chiffrée avec le serveur SMTP. Vérifiez le chiffrement et le port. Raison : { $reason }
error-mail-sign-in = Le serveur SMTP refuse l'utilisateur ou le mot de passe. Raison : { $reason }
error-mail-refused = Le serveur SMTP refuse le message. Raison : { $reason }
