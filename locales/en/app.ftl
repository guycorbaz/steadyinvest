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

menu = Menu
menu-accounts = Accounts
menu-mail = E-mail
menu-backups = Backups
menu-provider = Data provider
menu-studies = Studies
menu-watchlist = Watchlist
menu-own-account = My account

password-new = New password
password-current = Current password
password-changed = The password is changed. Your other sessions have ended.
password-change = Change the password
password-temporary-title = Choose your password
password-temporary-explanation = An administrator gave you a temporary password. Replace it with your own to continue.

accounts-title = Accounts
accounts-you = you
accounts-closed = closed
accounts-access-level = Access level
accounts-access-level-of = Access level of { $name }
accounts-reset = Give a temporary password
accounts-reset-of = Give a temporary password to { $name }
accounts-reset-question = Give { $name } a temporary password? Their present password stops working and their sessions end.
accounts-close = Close
accounts-close-of = Close the account of { $name }
accounts-close-question = Close the account of { $name }? This is final. The name stays on past records, and no new account can take it.
accounts-temporary = Temporary password of { $name }
accounts-temporary-once = It is shown only now. The next sign-in of { $name } asks for a new one.
accounts-level-save = Save
accounts-level-save-of = Save the access level of { $name }
accounts-level-saved = { $name } now has this access level: { $level }.
accounts-level-own-question = Take the administrator level from your own account? Only another administrator can give it back.
accounts-closed-now = The account of { $name } is closed.
accounts-create-title = Create an account
accounts-create = Create the account
accounts-level-read-only = Read-only: sees everything, changes nothing
accounts-level-studies = Studies: also works on studies and records trades
accounts-level-administrator = Administrator: also manages accounts and settings

backups-title = Backups
backups-explanation = The server saves the database each night and keeps 30 nights. The files are in the backup folder of the server. Copying them to another place is up to the administrator.
backups-none = There is no backup yet.
backups-last-good = Last backup: { $date }, successful.
backups-last-failed = Last backup: { $date }, failed. Reason: { $reason }
backups-folder-failed = The backup folder cannot be read. Reason: { $reason }
backups-make = Back up now
backups-made = The backup is written.
backups-download = Download
backups-download-of = Download the backup of { $date }
backups-size = { $size } kB
backups-private = A backup contains all data of the group, without the passwords and the key of the server's settings.
backups-kind-nightly = nightly
backups-kind-requested = on demand
backups-kind-before-update = before an update
backups-kind-before-restore = before a restore

mail-title = E-mail
mail-explanation = steadyinvest sends e-mail through your own SMTP server.
mail-host = SMTP server
mail-port = Port
mail-encryption = Encryption
mail-encryption-tls = TLS (usually port 465)
mail-encryption-starttls = STARTTLS (usually port 587)
mail-encryption-none = None: the password and the messages travel in clear
mail-user = User
mail-user-hint = Leave empty when the server asks for no sign-in.
mail-sender = Sender address
mail-password = SMTP password
mail-password-hint = It is never shown again, and no backup contains it.
mail-password-kept = A password is saved. Leave empty to keep it. Another server, port, encryption or user needs it again.
mail-save = Save
mail-saved = The settings are saved.
mail-test-title = Test e-mail
mail-test-explanation = The test uses the saved settings.
mail-test-to = Send to
mail-test-send = Send a test e-mail
mail-test-sent = The SMTP server accepted the e-mail. Look in the mailbox, and among the spam.
mail-test-subject = Test e-mail from steadyinvest
mail-test-body = Hello { $name }, this test shows that steadyinvest can send e-mail with the present settings.

provider-title = Data provider
provider-explanation = steadyinvest fetches statements and prices from EODHD with the key of your EODHD account. The server sends one request at a time, with a pause between two.
provider-key = EODHD key
provider-key-hint = It is never shown again, and no backup contains it.
provider-key-saved = A key is saved. Type another one to replace it.
provider-key-none = No key is saved yet.
provider-save = Save the key
provider-saved = The key is saved.

watchlist-title = Watchlist
watchlist-ticker = Ticker with its exchange suffix
watchlist-ticker-hint = For example NESN.SW or AAPL.US.
watchlist-look-up = Fetch the company
watchlist-symbol = Ticker
watchlist-exchange = Exchange
watchlist-quote-currency = Quote currency
watchlist-statement-currency = Statement currency
watchlist-unknown = —
watchlist-follow = Add to the watchlist
watchlist-followed = { $symbol } is on the watchlist.
watchlist-empty = No security is on the watchlist yet.
watchlist-security = Security
watchlist-price = Price
watchlist-price-date = Date of the price
watchlist-zone = Zone of the last validation
watchlist-added = Added
watchlist-added-by = By { $name }, { $date }
watchlist-remove = Remove
watchlist-remove-of = Remove { $symbol } from the watchlist
watchlist-removed = { $symbol } is no longer on the watchlist. A study of it stays as it is.

number-format = Number format
number-format-save = Save the number format
number-format-saved = Numbers now follow this format.

studies-title = Studies
studies-new = New study
studies-empty = No study yet.
studies-company = Company
studies-ticker = Ticker
studies-state = State
studies-zone = Zone
studies-ratio = Upside/downside
studies-validated = Last validation
studies-editor = Editing now
studies-notes = Notes
studies-from-fetch = From the data of EODHD
studies-create = Create the study
studies-empty-study = Empty study
studies-empty-explanation = For figures typed by hand. Nothing is fetched.
studies-create-empty = Create an empty study
studies-currency = Quote currency
studies-currency-hint = Three letters, such as CHF. Not needed when the company was fetched.
studies-company-name = Company name (optional)

study-form-title = Stock selection guide
study-none = —
study-state-draft = Draft
study-state-validated = Validated
study-state-changed = Changed since validation
study-price = Price
study-price-of = { $value } { $currency } of { $date }
study-trailing-eps = Earnings per share, last 12 months
study-trailing-eps-of = { $value } { $currency }, to { $end }
study-prepared = Created
study-prepared-by = By { $name }, { $date }
study-currencies-differ = The statements are in { $statements } and the prices in { $quote }. The figures are not converted.
study-refresh-price = Refresh price
study-price-refreshed = The price is refreshed.
study-figures-unavailable = The figures cannot be calculated from these facts.
study-low-confidence = Fewer than five usable years: the averages rest on fewer years.
study-s1-title = Visual analysis of sales, earnings and price
study-s2-title = Evaluating management
study-s3-title = Price-earnings history
study-s4-title = Evaluating risk and reward over the next 5 years
study-s5-title = 5-year potential
study-s1-summary = Sales { $sales } a year · earnings per share { $eps } a year
study-s2-summary = Pre-tax profit on sales { $a } · return on equity { $b }
study-s3-summary = Average P/E { $average } · current P/E { $current }
study-s4-summary = Forecast high { $high } · forecast low { $low } · upside/downside { $ratio }
study-s5-summary = Total return { $total } a year
study-s1-historical-sales = (1) Historical sales growth
study-s1-projected-sales = (2) Projected sales growth
study-s1-historical-eps = (3) Historical earnings per share growth
study-s1-projected-eps = (4) Projected earnings per share growth
study-line = line { $first }–{ $last }: { $growth } % a year, spread { $spread } %
study-line-not-positive = no line: the figure of { $year } is zero or less
study-line-too-few-years = no line: { $kept ->
        [one] { $kept } year kept
       *[other] { $kept } years kept
    }, two are needed
study-line-out-of-range = no line: the figures are too large
study-trend-up = up
study-trend-even = even
study-trend-down = down
study-facts = Facts
study-no-facts = This study holds no fact yet.
study-facts-hint = { $mark } marks a figure from EODHD. Choose a figure to see its source, its date, its author and its earlier values.
study-mark-provider = EOD
study-mark-typed = typed
study-year = Year
study-missing = missing
study-cell-label = ({ $figure } { $year }, { $source })
study-kind-sales = Sales
study-kind-eps = Earnings per share
study-kind-high-price = High price
study-kind-low-price = Low price
study-kind-dividend = Dividend per share
study-kind-pre-tax-profit = Pre-tax profit
study-kind-book-value = Book value per share
study-source-provider = from EODHD
study-source-typed = typed by a member
study-details-title = { $figure } { $year }
study-details-close = Close
study-details-value = Value
study-details-source = Source
study-details-date = Date
study-details-author = Brought by
study-details-earlier = Earlier values
study-details-no-earlier = None
study-details-earlier-value = { $value } { $currency }, { $date }, { $name }
study-s2-a = A · % pre-tax profit on sales
study-s2-b = B · % return on equity
study-s2-legend = A = pre-tax profit ÷ sales × 100 · B = earnings per share ÷ book value per share × 100 · trend = latest year against the average
study-average = Average
study-average-of = Average of { $years ->
        [one] { $years } year
       *[other] { $years } years
    }
study-trend = Trend
study-s3-a = A · High
study-s3-b = B · Low
study-s3-c = C · EPS
study-s3-d = D · A÷C
study-s3-e = E · B÷C
study-s3-f = F · Div.
study-s3-g = G · F÷C %
study-s3-h = H · F÷B %
study-s3-average-pe = Average P/E (D and E)
study-s3-current-pe = Current P/E
study-s3-relative-value = Relative value
study-s4-a = A · Forecast high price
study-s4-a-value = high P/E { $pe } × estimated high EPS { $eps } = { $high }
study-s4-b = B · Forecast low price, four candidates
study-s4-b-a = (a) low P/E { $pe } × estimated low EPS { $eps } = { $value }
study-s4-b-b = (b) average low price of the last 5 years = { $value }
study-s4-b-c = (c) recent severe low = { $value }
study-s4-b-d = (d) price the dividend supports = { $value }
study-s4-chosen = chosen
study-s4-low = Forecast low price
study-s4-c = C · Zoning
study-s4-c-value = { $low } · lower quarter to { $lower } · middle half to { $upper } · upper quarter to { $high }
study-s4-c-none = — (incomplete forecast or no range)
study-s4-d = D · Upside/downside ratio
study-s4-e = E · Price target, % above the price
study-s5-present-yield = Present yield
study-s5-average-yield = Average yield
study-s5-average-eps = Average yearly earnings per share
study-s5-average-dividend = Average yearly dividend
study-s5-appreciation = Projected appreciation
study-s5-annual-appreciation = Projected appreciation a year
study-s5-total-return = Projected total return a year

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
error-own-account-closed = Your account is closed.
error-password-change-needed = Choose your own password first. Reload the page.
error-wrong-password = The current password is wrong.
error-same-password = This is the temporary password. Choose another one.
error-name-taken = An account already has this name, open or closed.
error-unknown-member = There is no open account like this any more. Reload the page.
error-last-administrator = This is the only administrator. Give another account this level first.
error-invalid-server = The server needs a name or an address without spaces, and a port between 1 and 65535.
error-invalid-address = This is not an e-mail address.
error-no-mail-settings = Save the e-mail settings first.
error-no-mail-password = Type the password of this user. Another server, port, encryption or user needs it again.
error-private-folder = The server cannot use its private folder, where it keeps the SMTP password and the EODHD key. Its log gives the reason.
error-backup-running = A backup is under way. Try again in a moment.
error-unknown-backup = This backup is not there any more. Reload the page.
error-backup-failed = The backup failed. Reason: { $reason }
error-mail-unreachable = The SMTP server does not answer. Check its name, the port and the encryption. Reason: { $reason }
error-mail-encryption = No encrypted connection with the SMTP server. Check the encryption and the port. Reason: { $reason }
error-mail-sign-in = The SMTP server refuses the user or the password. Reason: { $reason }
error-mail-refused = The SMTP server refuses the message. Reason: { $reason }
error-invalid-provider-key = Type the key as EODHD gives it: letters, digits, dots, hyphens and underscores, at most 200 characters.
error-no-provider-key = No EODHD key is saved. An administrator types it on the Data provider page.
error-invalid-ticker = Type the ticker with its exchange suffix, such as NESN.SW or AAPL.US.
error-unknown-ticker = EODHD does not know this ticker. Check the exchange suffix.
error-provider-refused = { $reason ->
        [key] EODHD refuses the saved key. An administrator checks it on the Data provider page.
        [plan] EODHD refuses this request: the plan of the EODHD account does not include it.
       *[limit] The EODHD account has reached its usage limit. Try again later.
    }
error-provider-unreachable = EODHD does not answer. Try again in a moment.
error-provider-busy = Other fetches from EODHD are under way. Try again in a moment.
error-provider-answer = The answer of EODHD cannot be read. The log of the server gives the reason.
error-unknown-security = Fetch this company first.
error-unknown-study = This study does not exist. Open it from the list of studies.
error-unknown-section = The form has no such section. Reload the page.
error-invalid-currency = Type the quote currency as three letters, such as CHF.
error-no-recent-price = EODHD has no price of this security for the last two weeks.
