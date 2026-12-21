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
menu-administration = Administration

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
backups-made-download = Download it
backups-running = A backup is under way. This page shows its result when it ends.
backups-stopped = stopped with the server
backups-result-unknown = The result of this backup is not known. The line above shows the last backup.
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

budget-title = Daily call budget
budget-used = { $used } of { $budget } calls used today. The day of EODHD ends at 00:00 UTC.
budget-limit-reached = EODHD says that the limit of the account is reached. The server sends no request before 00:00 UTC.
budget-label = Calls a day
budget-hint = EODHD counts 10 calls for the statements of a company and 1 for any other request. Past the budget, the server sends no request, for updates and members alike.
budget-save = Save the budget
budget-saved = The budget is saved.

pause-title = Pause between the requests of an update
pause-label = Seconds between two requests
pause-hint = From 1 to 60. An update waits this long after each request, so that EODHD never receives a long train of requests. A member's fetch keeps a pause of one second and goes between two requests of an update. Above about 20 seconds, "Update" on the watchlist and "Refresh price" end their 25-second wait before the update does, and say that it goes on.
pause-save = Save the pause
pause-saved = The pause is saved. It applies from the next update.
pause-length-seconds = An update of the { $securities } followed or studied securities takes about { $seconds } seconds.
pause-length-minutes = An update of the { $securities } followed or studied securities takes about { $minutes } minutes.
pause-length-rates = { $currencies ->
        [one] This includes one request for the rate of the currency in use.
       *[other] This includes one request for the rate of each of the { $currencies } currencies in use.
    }
pause-length-daily = This includes the statements of each security, two requests each, read at every update.
pause-length-weekly = The statements read once a week add two requests for each security whose statements are due.

statements-title = Statements of the companies
statements-explanation = Once a week, an update reads the statements of each security 7 days after their last reading; at every update, it reads them each time. The statements of a security take two requests, 11 calls of the daily budget (10 for the fundamentals, 1 for the daily prices). New results wait beside each study until a member reviews them; they never change a study.
statements-label = Fetch the statements
statements-weekly = Once a week
statements-daily = At every update
statements-save = Save the frequency
statements-saved = The frequency is saved. It applies from the next update.

schedule-title = Scheduled update
schedule-off = Off. Updates start only when you choose "Update now". Time zone of the installation: { $zone }.
schedule-zone-unknown = The saved time zone { $zone } is unknown to this server: no scheduled update starts until a time zone it knows is saved.
schedule-on = Every day at { $time }, time zone { $zone }.
schedule-next = Next update: { $date } at { $time }.
schedule-turn-on = Turn on
schedule-time = Update time
schedule-time-hint = In the time zone below. A saved time counts from the moment it is saved: if it has already passed today, the first update is tomorrow.
schedule-zone = Time zone
schedule-zone-hint = A name such as Europe/Zurich. The server counts the days in this zone.
schedule-save = Save the schedule
schedule-saved = The schedule is saved.
schedule-turn-off = Turn off

runs-title = Updates
runs-explanation = An update reads the new closing prices of every followed or studied security, of the securities selected on the watchlist, or of one security. It changes no judgment.
runs-start = Update now
runs-going = An update is under way. This page shows its result when it ends.
runs-done = The update has ended: { $updated } updated, { $failed } not updated.
runs-done-rates = { $count ->
        [one] One rate to CHF was not updated.
       *[other] { $count } rates to CHF were not updated.
    }
runs-failed-rates = { $count ->
        [one] and 1 rate
       *[other] and { $count } rates
    }
runs-done-statements = { $count ->
        [one] The statements of one security were not read.
       *[other] The statements of { $count } securities were not read.
    }
runs-failed-statements-count = { $count ->
        [one] and the statements of 1 security
       *[other] and the statements of { $count } securities
    }
runs-log = Last 30 updates
runs-none = There is no update yet.
runs-start-time = Start
runs-end-time = End
runs-kind = Kind
runs-kind-manual = all securities
runs-kind-selection = selection
runs-kind-one = one security
runs-kind-scheduled = scheduled
runs-updated = Updated
runs-failed = Not updated
runs-calls = Calls
runs-under-way = under way
runs-unknown = —
runs-stopped = Stopped: { $cause }
runs-last-stopped = Last update stopped before its end: { $cause }.
runs-failed-with = { $cause }: { $symbols }
runs-failed-splits = Split feed, { $cause }: { $symbols }
runs-failed-statements = Statements, { $cause }: { $symbols }
runs-failed-statements-plan = Statements not in the EODHD subscription: { $symbols }
runs-failed-rate = Rate { $currency } to CHF, { $cause }
runs-sessions = Sessions brought
runs-sessions-range = { $first } to { $last }
rates-title = Exchange rates to CHF
rates-none = No security followed or studied is quoted or reports in a currency other than CHF.
rates-currency = Currency
rates-rate = CHF for one unit
rates-session = Session
rates-missing = No rate stored yet

## Splits that await a member

splits-title = Splits announced or awaiting a decision
split-waiting = Split { $ratio } of { $date } awaiting a decision. Price alerts suspended.
split-unlisted = Split { $ratio } of { $date } no longer listed by the provider, awaiting a decision. Price alerts suspended.
split-announced = Split { $ratio } of { $date } announced. Nothing is suspended before that day.
split-reject = Reject
split-reject-of = Reject the split { $ratio } of { $date }, { $symbol }
split-reject-title = Reject the split { $ratio } of { $date }, { $symbol }?
split-reject-explanation = Reject only an entry that is not a split of these shares, such as a spin-off. Confirm a genuine split.
split-in-use = It cannot be rejected: the stored yearly highs and lows are calculated with it. It stays in use until a member keeps it.
split-reject-final = No price and no judgment changes. A rejection is final: nothing takes it back.
split-rejected = Split { $ratio } of { $date } rejected, { $symbol }.
split-confirm = Confirm
split-confirm-of = Confirm the split { $ratio } of { $date }, { $symbol }
split-confirm-title = Confirm the split { $ratio } of { $date }, { $symbol }?
split-confirm-fetch = The statements of the security are fetched again from the provider, divided by the split.
split-confirm-explanation = The values per share of the study are divided by the split, in one revision under your name. The P/E ratios, the growth and the upside/downside stay the same.
split-confirm-no-study = No study of this security: only the statements change.
split-confirm-replaces = The figures are calculated with this split already: nothing is fetched and no value changes.
split-confirm-final = A confirmation is final: Undo does not take it back.
split-confirm-fetching = Fetching the statements…
split-confirmed = Split { $ratio } of { $date } confirmed, { $symbol }.
split-keep = Keep
split-keep-of = Keep the split { $ratio } of { $date }, { $symbol }
split-keep-title = Keep the split { $ratio } of { $date }, { $symbol }?
split-keep-explanation = The provider no longer lists this split, but the stored figures are calculated with it. Keeping it changes no value and ends the wait.
split-kept = Split { $ratio } of { $date } kept, { $symbol }.
split-keep-final = Keeping it is final: nothing takes it back.
split-confirm-unlisted = The provider no longer lists this split; confirming it applies it all the same.
split-error-study-locked = { $name } is editing this study. Wait until { $name } has finished, then confirm the split.
split-error-stale-version = The split or the study changed meanwhile. Close this question and open it again.
split-review-new-data = Review the new data
split-values = Values per share, before and after the split { $ratio } of { $date }
split-value = Value
split-before = Before
split-after = After

## Causes

cause-no-key = no key
cause-key-refused = key refused
cause-not-in-plan = not in the EODHD subscription
cause-splits-not-in-plan = split feeds not in the EODHD subscription
cause-rates-not-in-plan = exchange rates not in the EODHD subscription
cause-statements-not-in-plan = statements not in the EODHD subscription
cause-unknown-ticker = unknown ticker
cause-limit-reached = limit of the EODHD account reached
cause-budget-reached = daily budget reached
cause-network = EODHD does not answer
cause-provider-error = error at EODHD
cause-provider-refused = EODHD refuses the request
cause-unreadable-answer = unreadable answer
cause-no-close = no closing price in the answer
cause-no-unit = unit of the price unknown, fetch the company first
cause-server = error of the server, see its log
cause-server-stopped = the server was shut down or restarted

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
watchlist-date-stale = { $date }, stale
update-failed = Last update failed: { $cause }
update-failed-splits = Last update failed: split feed, { $cause }
update-not-found = Not found by the provider since { $date }. Updates of all securities leave it out until a member chooses "Fetch the company" for it again; "Update" still asks for it.
days-zone-unknown = The saved time zone { $zone } is unknown to this server: days are counted in Europe/Zurich.
watchlist-zone = Zone of the last validation
watchlist-added = Added
watchlist-added-by = By { $name }, { $date }
watchlist-remove = Remove
watchlist-remove-of = Remove { $symbol } from the watchlist
watchlist-removed = { $symbol } is no longer on the watchlist. A study of it stays as it is.
watchlist-update = Update
watchlist-update-of = Update { $symbol }
watchlist-select-of = Select { $symbol }
watchlist-select = Select
watchlist-update-selection = Update the selection
watchlist-update-all = Update all securities
watchlist-run-done = { $updated ->
        [one] 1 security updated.
       *[other] { $updated } securities updated.
    }
watchlist-run-ended = The update has ended.
watchlist-run-ended-link = The Data provider page says how.
watchlist-run-stopped = Stopped: { $cause }.
watchlist-run-failed = { $failed ->
        [one] 1 not updated: its line says why.
       *[other] { $failed } not updated: their lines say why.
    }
watchlist-update-hint = "Update" reads the split feed and the new closing prices of one security, with the pause of an update between two requests. Tick securities to update them together.
one-updating = Updating { $symbol }…
one-done = { $symbol } is updated.
one-going = The update of { $symbol } goes on. Read this page again in a moment for its result.
one-failed = { $symbol } is not updated: { $cause }.
one-failed-splits = { $symbol } is not updated: its split feed could not be read ({ $cause }), so no price was asked.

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
studies-from-fetch = From EODHD data
studies-create = Create the study
studies-empty-study = Empty study
studies-empty-explanation = For figures typed by hand. Nothing is fetched.
studies-create-empty = Create an empty study
studies-currency = Quote currency
studies-currency-hint = Three letters, such as CHF.
studies-empty-ticker = Ticker of the empty study, with its exchange suffix
studies-company-name = Company name (optional)

study-form-title = Stock selection guide
study-none = —
study-state-draft = Draft
study-state-validated = Validated
study-state-changed = Changed since validation
study-new-data-mark = New data waiting
new-data-year = { $year } results are available. Your judgments are unchanged.
new-data-revised = Revised figures are available. Your judgments are unchanged.
new-data-review = Review
new-data-explanation = The study keeps the values it uses. Each line shows the value that waits beside it.
new-data-figure = Figure
new-data-in-use = In use
new-data-waiting = Waiting
new-data-none = —
new-data-explanation-editing = Apply a value to use it in the study, or decline it. Once no line waits, confirm or change each judgment that the verdict uses; until then the verdict stays on the earlier figures.
new-data-decision = Decision
new-data-apply = Apply
new-data-apply-of = Apply { $figure } { $year }
new-data-decline = Decline
new-data-decline-of = Decline { $figure } { $year }
new-data-applied = { $figure } { $year } applied.
new-data-declined = { $figure } { $year } declined.
review-band = New data under review. Confirm or change each judgment marked below; until then the verdict stays on the earlier figures.
review-awaits = To confirm or change
review-done = Confirmed or changed
review-confirm = Confirm
review-confirm-of = Confirm { $judgment }
review-change = Change
review-change-of = Change { $judgment }
review-confirmed = { $judgment } confirmed.
review-finished = Review finished: the verdict uses the new figures.
study-price = Price
study-price-of = { $value } { $currency } of { $date }
study-price-of-stale = { $value } { $currency } of { $date }, stale
study-trailing-eps = Earnings per share, last 12 months
study-trailing-eps-of = { $value } { $currency }, to { $end }
study-prepared = Created
study-prepared-by = By { $name }, { $date }
study-currencies-differ = The statements are in { $statements } and the prices in { $quote }. The figures are not converted.
study-pdf = Download as PDF
study-pdf-hint = The PDF of the study, in your language and number format.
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
study-facts-hint = { $mark }: figure supplied by EODHD. Choose a figure to see its source, its date, its author and its earlier values.
study-facts-suspicious = « ! »: a suspicious figure, to check before validating. Figures without a mark are trusted.
study-facts-typed = « ✎ »: typed by hand; hover or focus it to see who typed it and what it replaces.
study-mark-provider = EOD
study-mark-typed = typed
study-mark-rescaled = split
study-year = Year
study-missing = missing
study-cell-label = ({ $figure } { $year }, { $source })
study-cell-suspicious = suspicious: { $reason }
study-cell-typed = typed by hand
study-kind-sales = Sales
study-kind-eps = Earnings per share
study-kind-high-price = High price
study-kind-low-price = Low price
study-kind-dividend = Dividend per share
study-kind-pre-tax-profit = Pre-tax profit
study-kind-book-value = Book value per share
study-source-provider = from EODHD
study-source-typed = typed by a member
study-source-rescaled = calculated for a split from the value in use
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
study-years = { $years ->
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
       *[limit] The EODHD account has reached its usage limit. The server sends no request before 00:00 UTC.
    }
error-budget-reached = The daily call budget is reached. The server sends no request to EODHD before 00:00 UTC. An administrator can change the budget on the Data provider page.
error-daily-budget-reached = Daily budget reached: { $used } calls of { $budget }. No update by hand before 00:00 UTC, unless an administrator raises the budget on the Data provider page.
error-invalid-budget = Type a whole number of calls between 1 and { $max }.
error-run-going = { $kind ->
        [manual] An update of all securities is going
        [selection] An update of a selection is going
        [one] An update of one security is going
        [scheduled] The scheduled update is going
       *[other] A run is going
    }{ $covers ->
        [yes] , and it covers this security. Its result appears when it ends.
        [maybe] . It may cover this security; if the price of this security has not changed once it has ended, try again.
       *[other] . Try again once it has ended.
    }
error-empty-selection = Tick at least one security.
error-no-waiting-split = This split no longer awaits a decision.
error-announced-split = This split applies from a later day. It can be decided from that day on.
error-invalid-run-pause = Type a whole number of seconds between { $min } and { $max }.
error-invalid-time = Type a time of day such as 06:00.
error-invalid-time-zone = This time zone is unknown. Type a name such as Europe/Zurich.
error-split-beside-another = Another split of the same ratio, { $ratio } of { $date }, is already in use: both would rescale the same figures.
error-split-in-use = This split cannot be rejected: the stored yearly highs and lows are calculated with it.
error-split-not-restated = The provider has not divided the earnings per share by this split yet. The split keeps waiting; confirm it after the provider's next update.
error-split-figure-missing = The provider no longer gives { $figure } { $year }, which the study uses. The split keeps waiting: type that figure from the company's report, then confirm the split again.
error-split-changed = The splits of this security changed meanwhile. The list is read again.
error-split-review-first = Review the new data of this study first, then confirm the split.
error-not-waiting = This value no longer waits: it was applied or declined, or a newer value arrived. The list is read again.
error-split-waiting = A split of this security awaits a decision. Decide the split before applying a value; a value can be declined now.
error-new-data-waiting = Apply or decline each waiting value first.
error-nothing-to-confirm = This judgment awaits no confirmation. An empty judgment is changed, not confirmed.
error-provider-unreachable = EODHD does not answer. Try again in a moment.
error-provider-busy = Other fetches from EODHD are under way. Try again in a moment.
error-provider-answer = The answer of EODHD cannot be read. The log of the server gives the reason.
error-unknown-security = Fetch this company first.
error-not-followed = This security is neither followed nor studied: no update serves it. Read the watchlist again.
error-unknown-study = This study does not exist. Open it from the list of studies.
error-unknown-section = The form has no such section. Reload the page.
error-invalid-currency = Type the quote currency as three letters, such as CHF.

# Entry of figures and judgments (epic 3, story 3)
study-edit = Edit
study-finish = Finish editing
study-undo = Undo
study-next-unchecked = Next to check (N)
study-editing-hint = Return, Tab or leaving a field saves it; Escape gives back the value before. Space sets ✓ on a figure, Space again sets it back to review; N goes to the next figure to check.
study-saving = Saving…
study-saved-at = Saved at { $time }
study-not-saved = Not saved
study-retry = Retry
study-all-checked = No figure is left to check.
study-tag-validated = validated
study-tag-to-review = to review
study-tag-none = not checked
study-cell-label-tagged = ({ $figure } { $year }, { $source }, { $tag })
study-cell-label-missing = ({ $figure } { $year })
study-add-year = Add a year
study-add-year-label = Year to add
study-typed-price = Type the price
study-typed-currency = EODHD quotes this security in { $quote }. The currency given when the study was created, { $typed }, no longer applies.
study-judgments = Judgments
study-judgments-rule = Updates change the facts, never your judgments.
study-j-judged-avg-high-pe = Average high P/E
study-j-judged-avg-low-pe = Average low P/E
study-j-estimated-high-eps = Estimated high earnings per share
study-j-estimated-low-eps = Estimated low earnings per share
study-j-projected-sales-growth-pct = Projected sales growth, % a year
study-j-projected-eps-growth-pct = Projected earnings per share growth, % a year
study-j-recent-severe-low = Recent severe low, for option (c)
study-j-present-full-year-dividend = Present full-year dividend, for option (d)
study-j-forecast-low-option = Forecast low price
study-j-option-a = (a) low P/E × estimated low EPS
study-j-option-b = (b) average low price of the last 5 years
study-j-option-c = (c) recent severe low
study-j-option-d = (d) price the dividend supports
study-j-excluded-years = Years left out of the lines
study-j-excluded-none = None
study-j-exclude-year = Leave { $year } out
study-j-rationale = Rationale
study-j-details = Details
study-j-details-of = Details of { $judgment }
study-j-not-set = Nobody has set this judgment yet.
study-j-set-by = Set by
study-j-set-at = Date
study-j-method = Method version
study-j-facts = Facts it started from
study-j-fact = { $figure } { $period }: { $value } { $currency } (revision { $revision })
study-j-no-facts = None
error-study-locked = { $name } is editing this study. You can read it.
error-no-lock = The lock of this study is no longer yours. Choose Edit to go on; a value not saved stays in its field.
error-stale-version = The study changed since this page read it. Reload the page; a value not saved stays in its field.
error-invalid-entry = This entry does not fit the study. Reload the page.
error-invalid-number = Type a number, with a point or a comma for the decimals.
error-rationale-too-long = The rationale can have at most { $max } characters.
error-nothing-to-undo = No entry of yours in this editing session is left to undo.
error-outside-window = Only the last ten fiscal years are studied; this year is before them.
error-checked-cell = This figure is checked (✓). Clear the ✓ first: the figure is then to review and can be typed.

# One editor at a time (epic 3, story 4)
study-edit-again = Edit again
study-edit-here = Edit here
study-held = { $name } has been editing this study since { $since }. You can read it.
study-held-admin = { $name } has been editing this study since { $since }. You can read it, add a note, or end this editing.
study-end-editing = End this editing
study-end-question = End the editing of { $name }? Their last input was at { $time }. Their confirmed entries are saved; a value they have not confirmed is not saved.
study-end-confirm = End the editing
study-end-cancel = Cancel
study-ended-by-you = The editing of { $name } has ended.
study-other-tab = You are editing this study in another tab.
study-ends-at = Editing ends at { $time } without more input.
study-attention = Attention:
study-time-left = (in { $minutes } min { $seconds } s)
study-keep-editing = Keep editing
study-ended-idle = Editing ended at { $time } after 15 minutes without input. Confirmed entries are saved.
study-ended-administrator = { $name } ended your editing at { $time }. Confirmed entries are saved.
study-ended-replaced = Your editing moved to another tab at { $time }. Confirmed entries are saved.
study-ended-finished = Your editing was finished elsewhere at { $time }. Confirmed entries are saved.
study-ended-unknown = Your editing has ended; the server did not say why. Confirmed entries are saved.
study-ended-fields = A value that was not confirmed stays in its field, not saved, so that you can copy it.
study-newer = { $name } saved changes.
study-show-them = Show them
study-signed-out = Your session has ended: what you type here is not saved. Sign in again in another tab, then choose Retry; or sign in on this page, which leaves this study.
study-sign-in-here = Sign in on this page
study-offline = The server does not answer: what you type now is not saved until it answers again.

# The proposed projection beside the growth judgments (E03-REQ-68 to 76) and the verdict bar
# (E03-REQ-77 to 82). Zones are names of the bands of the forecast range, never advice.
study-proposed = Proposed: { $growth } % a year
study-accept = Accept
study-accept-of = Accept the proposed { $judgment }
study-warning-fast-growth = Above 20 % a year
study-warning-irregular = Earnings too irregular for a line (spread { $spread } %)
study-gap-below = Latest earnings per share { $gap } % below the line
study-gap-above = Latest earnings per share { $gap } % above the line
study-gap-on = Latest earnings per share on the line
verdict-title = Verdict of the study
verdict-zone-buy = Buy zone
verdict-zone-hold = Hold zone
verdict-zone-sell = Sell zone
verdict-below-low = Forecast to review
verdict-above-high = Above the forecast high
verdict-zone-unknown = Zone unknown
verdict-price = Price { $value } { $currency } of { $date }
verdict-price-stale = Price { $value } { $currency } of { $date }, stale
verdict-no-price = No price
verdict-ratio = Upside/downside { $ratio }
verdict-return = Projected return { $value } a year
verdict-provisional = Provisional
verdict-full = Every input checked
verdict-data-of = data of { $date }
verdict-reason-missing = an input is missing
verdict-reason-to-review = figures not checked
verdict-reason-proposed = a proposed value
verdict-reason-stale = price older than 7 days
verdict-reason-low-confidence = fewer than 5 complete years
verdict-reason-waiting-split = a split awaits a decision
verdict-reason-review = new data under review
verdict-reason-draft = not validated
verdict-unavailable = No verdict: the figures of this study cannot be calculated together.
error-no-proposal = There is no line, so nothing is proposed. Type a value.
chart-growth-title = Sales, earnings per share and price on a semi-log scale
chart-growth-hint = Equal slopes are equal growth. The thin lines show 5 % to 30 % a year from the latest point of the earnings line.
chart-pe-title = High and low P/E by year
chart-edit-hint = Drag a line or type its value. A focused line moves by 0.1 for each arrow key.
chart-nothing = No complete year to draw yet.
chart-sales = Sales
chart-eps = EPS
chart-price = Price range
chart-proposed = Proposed
chart-typed-legend = hollow: typed by hand
chart-typed = Typed by hand
chart-average = Average
chart-not-set = not set
chart-high-pe = High P/E
chart-low-pe = Low P/E
chart-line-of = { $judgment }, line
chart-value-growth = { $value } % a year
chart-value-unset = not set, from { $value }
chart-table = Values of the chart: { $chart }
chart-year = Year
chart-projection = { $figure }: { $from } in { $first }, { $to } in { $last }, { $growth } % a year
chart-projection-proposed = { $figure }, proposed: { $from } in { $first }, { $to } in { $last }, { $growth } % a year
chart-judged = { $judgment }: { $value }

# Validation (E03-REQ-91 to 105). Zones are named as zones; criteria are stated as facts.
validation-title = Validation
validation-validate = Validate
validation-nothing-blocks = Nothing blocks the validation.
validation-blocker-suspicious = Suspicious figures: { $count }
validation-blocker-to-review = Figures to review: { $count }
validation-blocker-missing = Figures missing: { $count }
validation-blocker-currency = Figures typed in a currency that the study no longer uses: { $count }. Type them again.
validation-blocker-proposed = Proposed value used: { $judgment } (gives { $result })
validation-blockers-title = Before validating ({ $count }):
validation-blocker-empty = Judgment empty: { $judgment }
validation-blocker-rationale = Rationale empty
validation-blocker-review = Review of new data
validation-blocker-stale-price = Price older than 7 days: refresh it or type it
validation-blocker-missing-price = No price: refresh it or type it
validation-blocker-few-years = Fewer than 5 complete years
validation-blocker-no-figures = The figures do not calculate together
validation-blocker-not-full = Verdict not complete yet: the study is read again
validation-blocker-already-validated = Already validated, nothing changed since
validation-blocker-waiting-split = Split { $ratio } of { $date } awaiting a decision
validation-draft = Draft, never validated
validation-validated-by = Validated by { $name } on { $date }
validation-changed-by = Validated by { $name } on { $date }, latest revision by { $changer } on { $changed }
validation-compare = Compare with the validation
validation-compare-title = The validation of { $date } beside the present figures
validation-figure = Figure
validation-at-validation = At the validation
validation-now = Now
validation-same = same
validation-differs = differs
validation-band = Since the validation of { $date }: { $list }.
validation-difference-zone = the zone changed
validation-difference-criterion = the criterion “{ $criterion }” changed
validation-difference-method = the method version changed
validation-difference-new-data-year = { $year } results wait
validation-difference-new-data-revised = revised figures wait
validation-row-position = Zone
validation-row-price = Price
validation-row-ratio = Upside/downside
validation-row-relative-value = Relative value
validation-row-appreciation = Projected appreciation
validation-row-total-return = Projected return a year
validation-row-forecast-low = Forecast low price
validation-row-buy-top = Top of the buy zone
validation-row-hold-top = Top of the hold zone
validation-row-forecast-high = Forecast high price
validation-row-method = Method version
criteria-title = The four criteria
criterion-ratio = Upside/downside at least 3
criterion-relative-value = Relative value under its ceiling
criterion-low-zone = Price in the buy zone
criterion-appreciation = Appreciation at least double
criterion-met = met
criterion-unmet = not met
criterion-unknown = unknown, figures missing
criterion-withheld = not stated: the price is outside the forecast range
criterion-of = { $criterion }: { $value }
studies-validated-on = { $date }, { $name }
error-validation-blocked = The study cannot be validated yet: the list beside Validate says why.

# Notes, concerns and history (E03-REQ-106 to 116)
study-held-note = { $name } has been editing this study since { $since }. You can read it and add a note.
notes-title = Notes
notes-none = No note yet.
notes-concern = Concern
notes-concerns = Open concerns
notes-concern-of = Concern of { $name }, { $date }:
notes-corrects = Corrects the note of { $name } of { $date }
notes-corrects-unknown = Corrects an earlier note
notes-corrected-by = Corrected by a later note
notes-withdrawn-by = Concern withdrawn by { $name } on { $date }.
notes-withdrawn-closed = Concern withdrawn by { $name } on { $date }, as the account of { $author } is closed.
notes-correct = Correct
notes-correct-of = Correct your note of { $date }
notes-withdraw = Withdraw the concern
notes-withdraw-of = Withdraw the concern of { $name } of { $date }
notes-new = New note
notes-mark-concern = Concern
notes-concern-hint = A concern stays beside the verdict until its author withdraws it. It does not block the validation. A note is never edited: "Correct" writes a new note that names the earlier one.
notes-add = Add a note
notes-save-correction = Save the correction
notes-cancel = Cancel
notes-correcting = Correction of your note of { $date }. The earlier note stays.
notes-added = The note is added.
notes-corrected = The correction is added; the earlier note stays.
notes-withdrawn = The concern is withdrawn; the note stays.
history-title = History
history-when = When
history-who = Who
history-what = What
history-open = Revision
history-open-revision = Open revision { $number }
history-see-note = See the note
history-created = Study created
history-validation = Validation
history-undo = Undo of revision { $number }
history-split = Split { $ratio } of { $date } confirmed
history-judgment = Judgment: { $judgment }
history-accept = Proposal accepted: { $judgment }
history-apply = Value applied: { $figure } { $year }
history-decline = Value declined: { $figure } { $year }
history-confirm = Judgment confirmed: { $judgment }
history-figure = Figure typed: { $figure } { $year }
history-check = Check: { $figure } { $year }
history-checked = { $count } checks by { $name }
history-checked-show = Show the { $count } checks of { $name }
history-filter = Show
history-filter-all = All
history-filter-judgments = Judgments
history-filter-notes = Notes
history-filter-validations = Validations
history-filter-none = Nothing of this kind yet.
history-price = Price typed
history-entry = Entry
history-note = Note
history-concern = Concern
history-correction = Correction of a note
history-withdrawal = Concern of { $author } withdrawn
history-revision-of = Revision { $number }, by { $name }, { $date }
history-for-reading = For reading: the study as this revision left it, with the price of its time.
history-verdict-of = Verdict of revision { $number }
history-copy = Copy this value
history-copy-of = Copy this value: { $judgment }
error-empty-note = The note is empty.
error-note-too-long = A note holds at most { $max } characters.
error-unknown-note = This note does not exist.
error-note-corrected = This note has a correction already: correct the latest one.
error-no-open-concern = This concern is withdrawn already.
error-unknown-revision = This revision does not exist.

# The buttons (owner's trial of 0.1.0-rc.2): what a working button reads, and why an inactive one
# does not act, written beside it.
button-working = In progress…
button-updating = Update in progress…
button-backing-up = Backup in progress…
button-downloading = Download in progress…
button-reason-tick = Tick at least one security
button-reason-updating = An update is in progress
button-reason-backup-running = A backup is in progress
button-reason-wait = Waiting for the answer of the server
button-reason-split-changed = The splits changed: close and ask again
button-reason-held = { $name } is editing this study
button-reason-blockers = Settle the items listed beside first

## Check of suspicious figures (story 3.10)
check-title = Check a suspicious figure
check-position = { $position } of { $total }
check-value = { $value } { $currency }
check-source = { $source }, { $date }
check-what = Compare this figure with the company's annual report. If it is right, choose « Exact ». If it is wrong, choose « Correct » and type the right value.
check-what-missing = This figure is missing. If the company published it, choose « Correct » and type it. If it published none, choose « Exact »: the year is then left out of the growth lines.
check-exact = Exact
check-correct = Correct
check-close = Close
check-none-left = No suspicious figure is left.
check-done = { $figure } { $year } checked.
suspicious-change = { $figure } { $year }: { $change } % from { $from }
suspicious-sign-change = { $figure } { $year }: the sign changed from { $from }
suspicious-missing = { $figure } { $year }: missing between { $before } and { $after }
suspicious-does-not-add-up = { $figure } { $year }: the interim periods do not add up to the year
suspicious-high-below-low = { $figure } { $year }: below the low of the year
typed-summary = { $count ->
    [one] 1 figure typed by hand:
   *[other] { $count } figures typed by hand:
}
check-still = Still unusual: confirm it with « Exact » if the value is right.
typed-summary-many = { $count } figures typed by hand.
typed-see-list = See the list
typed-outside = outside the ten years, not used
typed-item = { $figure } { $year } ({ $author })
typed-by = Typed by { $author } on { $date }.
typed-replaces = It replaces { $value } from EODHD.
typed-replaces-none = There was no EODHD value before.

## Story 3.11 — the chart's axes, the references beside each judgment, and the help of each field.
chart-axes = Axes of the chart
chart-axes-one = One axis
chart-axes-separate = Separate axes
chart-axis-one = Sales (millions), EPS and price
chart-axis-sales = Sales, millions
chart-axis-per-share = EPS and price
chart-sales-millions = Sales, millions
chart-growth-line = Growth line
chart-growth-hint-one = One semi-log axis: equal slopes are equal growth. The thin lines show 5 % to 30 % a year from the latest point of the earnings line.
chart-growth-hint-separate = Sales on the left axis, earnings per share and price on the right axis. Both axes give a decade the same height, so equal slopes are equal growth on either. The thin lines show 5 % to 30 % a year from the latest point of the earnings line.
chart-axes-refused = The choice of axes was not saved: { $reason }
ref-title = Values used
ref-historical = Historical growth: { $value }
ref-latest = { $year }: { $value }
ref-latest-sales = Sales { $year }: { $value } million
ref-latest-eps = EPS { $year }: { $value }
ref-horizon-sales = Sales { $year } at this growth: { $value } million
ref-horizon-eps = EPS { $year } at this growth: { $value }
ref-horizon-proposed = { $text } (proposed growth)
ref-trailing-eps = EPS of the last 12 months: { $value }
ref-average-high-pe = Average high P/E, section 3: { $value }
ref-average-low-pe = Average low P/E, section 3: { $value }
ref-yearly = { $year }: { $value }
ref-high-pe-years = High P/E by year:
ref-low-pe-years = Low P/E by year:
ref-low-prices = Low price by year:
ref-dividends = Dividend per share by year:
ref-option = { $option } gives { $value }
ref-option-c = Option (c) gives { $value }
ref-option-d = Option (d) gives { $value }
ref-none = no value yet
help-of = Help: { $label }
help-chart-axes = One axis draws sales, earnings per share and prices on the same semi-log scale, as on the NAIC form. Separate axes draw sales on the left and the per-share values on the right, each fitted to its values; both axes give a decade the same height, so equal slopes are equal growth. The choice is kept for you, on the page and in the PDF.
help-figure-sales = The company's yearly revenue as published, in the statement currency. The chart shows it in millions. The NAIC method reads its growth on the semi-log chart; a steady line means steady growth.
help-figure-eps = Earnings per share of the fiscal year: net income divided by the shares. The NAIC method projects it five years ahead and multiplies it by a P/E to give the forecast prices. The study warns when the line's growth is above 20 % a year or its spread above 25 %.
help-figure-high-price = The highest price of the fiscal year. Divided by the year's earnings per share, it gives the high P/E of section 3.
help-figure-low-price = The lowest price of the fiscal year. Divided by the year's earnings per share, it gives the low P/E of section 3; option (b) averages the low prices of the last five years.
help-figure-dividend-per-share = The dividend paid for each share in the fiscal year. Section 3 compares it with the earnings (payout) and with the low price (high yield); option (d) uses the highest yield.
help-figure-pre-tax-profit = Profit before taxes of the fiscal year. Section 2 divides it by sales: the pre-tax profit margin, read with its five-year average and its trend.
help-figure-book-value-per-share = Shareholders' equity divided by the shares. Section 2 divides the EPS by this value: the return on equity, read with its five-year average and its trend.
help-j-projected-sales-growth-pct = The yearly growth of sales that you judge likely for the next five years, in percent. The NAIC method compares it with the historical growth of the line; the chart draws it from the latest point of the line to the horizon.
help-j-projected-eps-growth-pct = The yearly growth of earnings per share that you judge likely for the next five years, in percent. It gives the estimated high EPS when you type none. The study warns above 20 % a year.
help-j-estimated-high-eps = The earnings per share expected at the horizon, five years after the latest complete year. Multiplied by the average high P/E, it gives the forecast high price. Without a value, the study uses the projected growth.
help-j-estimated-low-eps = The earnings per share in a poor year over the next five years. The NAIC method takes it at the latest EPS or below, not on the growth line. Multiplied by the average low P/E, it gives option (a) of the forecast low price.
help-j-judged-avg-high-pe = The high P/E that you judge likely over the next five years. The NAIC method starts from the average of the yearly high P/Es of section 3; multiplied by the estimated high EPS it gives the forecast high price.
help-j-judged-avg-low-pe = The low P/E that you judge likely over the next five years. The NAIC method starts from the average of the yearly low P/Es of section 3; multiplied by the estimated low EPS it gives option (a).
help-j-recent-severe-low = A low price reached in a recent market fall, for option (c) of the forecast low price. The low prices of section 3 show the yearly lows.
help-j-present-full-year-dividend = The dividend of the present fiscal year, per share. It gives the present yield of section 5, and option (d): the price at which it would match the highest yield of section 3.
help-j-forecast-low-option = How the forecast low price is set: (a) low P/E × estimated low EPS; (b) the average low price of the last five years; (c) a recent severe low; (d) the price the dividend supports. The NAIC method keeps the forecast low at or below the present price.
help-j-excluded-years = Years left out of the trend lines of sales and EPS, such as a year with an unusual event. The other years keep their dates; the same years are left out of both lines.
help-j-rationale = The rationale of your judgments, in your own words. It is kept with the study and its history; a study is validated only with a rationale.
