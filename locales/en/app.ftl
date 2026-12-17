# Texts of the web application. `crates/services/tests/catalogue.rs` checks that both languages hold
# the same texts with the same values, and no buy or sell advice.

app-name = steadyinvest
app-notice = Educational tool. It states facts and does not replace a financial advisor.
app-version = Version { $version }
loading = Loading…
try-again = Try again

language = Language
language-en = English
language-fr = Français

page-not-found = There is no page at this address
page-failed = This page could not be shown
back-home = Back to the home page

name = Name
password = Password

sign-in-title = Sign in
sign-in-action = Sign in
sign-out = Sign out

setup-title = Create the first administrator
setup-explanation = This installation has no account yet. The setup code is in the log of the server.
setup-code = Setup code
setup-password-again = Confirm the password
setup-password-hint = At least { $min } characters. A short sentence works well.
setup-action = Create the account

home-title = Welcome, { $name }
home-empty = There is nothing here yet. Studies and the portfolio come with the next versions.
home-access-level = Your access level: { $level }
access-level-read-only = read-only
access-level-studies = studies
access-level-administrator = administrator

error-wrong-sign-in = The name or the password is wrong.
error-too-many-attempts = Too many attempts for this name. Try again in { $minutes } minutes.
error-busy = Many people are signing in at this moment. Try again in a few seconds.
error-wrong-setup-code = This is not the setup code. The current one is in the latest log of the server.
error-already-set-up = An administrator exists already. Reload the page to sign in.
error-invalid-name = The name needs between 1 and { $max } characters.
error-password-too-short = The password needs at least { $min } characters.
error-password-too-long = The password can have at most { $max } characters.
error-passwords-differ = The two passwords are different.
error-not-allowed = Your access level does not allow this.
error-not-signed-in = Your session has ended. Sign in again.
error-other-address = Open steadyinvest at { $address }. The server accepts changes from that address only.
error-database-unreachable = The database does not answer. Try again in a moment.
error-server-unreachable = The server does not answer. Try again in a moment.
error-not-found = The server does not know this command. Reload the page.
error-invalid-request = The server could not read this request. Reload the page.
error-internal = The server failed. Its log gives the reason.
