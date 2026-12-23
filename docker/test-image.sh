#!/usr/bin/env bash
# Starts the image with the supplied compose file on an empty database and checks what an
# administrator relies on, with a browser (install it once: `npx playwright install chromium`).
#   docker/test-image.sh <image tag>
# It uses two ports of this machine: STEADYINVEST_PORT (18080) and the next one.
set -euo pipefail
cd "$(dirname "$0")"
export STEADYINVEST_VERSION=${1:?image tag}
export STEADYINVEST_PORT=${STEADYINVEST_PORT:-18080}
https_port=$((STEADYINVEST_PORT + 1))
project=steadyinvest-image-test-$STEADYINVEST_PORT
proxy=$project-proxy
mailbox=$project-mailbox
eodhd=$project-eodhd
files=$(mktemp -d)
http=http://localhost:$STEADYINVEST_PORT
https=https://localhost:$https_port
export STEADYINVEST_PUBLIC_ADDRESS=$http
export STEADYINVEST_BACKUPS=$files/backups
export DOWNLOADS=$files/downloads
export AGENT_KEY_FILE=$files/agent-key
# A copy, so that a browser test changes a split feed between two requests.
export EODHD_ANSWERS=$files/eodhd-stand-in
unset STEADYINVEST_DATABASE_PASSWORD
export SMTP_PASSWORD=smtp-only-for-this-test-5b2c
# Never a real key, and never the real EODHD: the server asks a stand-in that serves the answers
# of eodhd-stand-in/, constructed for this test for companies that do not exist.
export PROVIDER_KEY=TestKey.only-for-this-test-9c4e

compose() { docker compose --env-file /dev/null -p "$project" "${compose_files[@]}" "$@"; }
compose_files=(-f compose.yaml -f "$files/eodhd.yaml")
# The real providers lead nowhere from the container either: the /etc/hosts of the machine does
# not reach it.
cat >"$files/eodhd.yaml" <<END
services:
  server:
    environment: { STEADYINVEST_EODHD_ADDRESS: "http://eodhd" }
    extra_hosts: ["eodhd.com:127.0.0.1", "api.twelvedata.com:127.0.0.1"]
END
cp -r eodhd-stand-in "$EODHD_ANSWERS"
# The last sessions of EXMPL.SW and SPLT.SW, two days and one day before today in universal time:
# past and at most 7 days old in Zurich and in UTC for the whole test, whatever its day, with one
# more session for "Refresh price". The yearly figures come from earlier years. CUT.SW stays stale.
# The rates of EUR and USD to CHF, and FXCO.AS (quoted in EUR, reports in USD), the same way;
# RSLT.SW too, whose statements gain a year during the test (epic 4, story 6), and RVW.SW, its
# copy, whose new year a member reviews (story 7), and CNF.SW, another copy, whose split a member
# confirms (story 8); and JMP.SW, whose figures of 2024 a member checks (story 3.13); and the rate of
# JPY, the currency of a bank account that no security uses (epic 5, story 1).
# One reference day for the whole test, read once: the browser tests count "yesterday" from it
# (STAND_IN_TODAY, through `standInDay` of web/tests/browser/page.ts), never from their own clock, so
# that a test running past 00:00 UTC still agrees with the answers written here.
export STAND_IN_TODAY=$(date -u +%F)
session_2=$(date -u -d "$STAND_IN_TODAY - 2 days" +%F)
session_1=$(date -u -d "$STAND_IN_TODAY - 1 day" +%F)
for answer in eod/EXMPL.SW eod/SPLT.SW eod/FXCO.AS eod/RSLT.SW eod/RVW.SW eod/CNF.SW eod/JMP.SW \
  refresh/eod/EXMPL.SW refresh/eod/SPLT.SW refresh/eod/FXCO.AS refresh/eod/RSLT.SW refresh/eod/RVW.SW \
  refresh/eod/CNF.SW refresh/eod/JMP.SW refresh/eod/EURCHF.FOREX refresh/eod/USDCHF.FOREX \
  refresh/eod/JPYCHF.FOREX; do
  sed -i "s/2026-12-17/$session_2/; s/2026-12-18/$session_1/" "$EODHD_ANSWERS/$answer"
done
chmod 755 "$files" && chmod 644 "$files/eodhd.yaml"
# Read whole logs into a variable before searching: `logs | grep -q` can miss what it looks for.
logs() { compose logs --no-color --no-log-prefix "$@" 2>&1; }
fail() { echo "FAILED: $1" >&2; logs server >&2 || true; exit 1; }
up() { compose up -d --wait --wait-timeout 150 >/dev/null 2>&1 || fail "not healthy: $1"; }
health() { curl -fsS "http://127.0.0.1:$STEADYINVEST_PORT/health"; }
browse() { (cd ../web && STEADYINVEST_URL=$1 npm run test:browser -- "/$2.test.ts") || fail "browser: $2"; }
clean() {
  docker rm -f "$proxy" "$mailbox" "$eodhd" >/dev/null 2>&1 || true
  compose down --volumes --timeout 5 >/dev/null 2>&1 || true
}
# Run a command as root on the files of this test: the backup folder belongs to the server's user.
as_root() {
  docker run --rm --user root --network none -v "$files:/files" --entrypoint "$1" \
    "gcorbaz/steadyinvest:$STEADYINVEST_VERSION" "${@:2}"
}
trap 'clean; as_root rm -rf /files/backups; rm -rf "$files"' EXIT
clean

echo "Without a database password, the server names the setting and stops"
if out=$(compose run --rm --no-deps server 2>&1); then fail "it started"; fi
[[ $out == *"STEADYINVEST_DATABASE_PASSWORD is missing"* ]] || fail "setting not named: $out"

echo "With one command, server and database start"
export STEADYINVEST_DATABASE_PASSWORD=only-for-this-test-8d1f
up "first start"
answer=$(health) || fail "no health"
[[ $answer == *'"database":"ok"'* && $answer == *'"version":"'* ]] || fail "$answer"

echo "The port answers on this machine only"
published=$(docker port "$(compose ps -q server)")
[ "$published" = "8080/tcp -> 127.0.0.1:$STEADYINVEST_PORT" ] || fail "published: $published"
database=$(compose ps -q database)
[ -n "$database" ] || fail "no database container"
[ -z "$(docker port "$database")" ] || fail "database published"
for address in $(hostname -I); do
  case $address in *:*) address="[$address]" ;; esac
  if curl -fsS -m 2 "http://$address:$STEADYINVEST_PORT/health" >/dev/null 2>&1; then
    fail "answers on $address"
  fi
done

echo "The server does not run as root"
user=$(compose exec -T server id -u) || fail "no user"
[ "$user" = 10001 ] || fail "runs as $user"

echo "The log holds the setup code"
SETUP_CODE=$(logs server | grep -oE '[A-Z2-9]{5}(-[A-Z2-9]{5}){3}' | tail -1) || fail "no setup code"
export SETUP_CODE

echo "A browser goes from the first page to signing out"
browse "$http" first-day

# An SMTP server that asks for encryption, with a certificate that only its own authority signed.
(
  cd "$files"
  openssl req -x509 -newkey rsa:2048 -nodes -days 2 -keyout ca.key -out ca.pem -subj "/CN=Test"
  openssl req -newkey rsa:2048 -nodes -keyout key.pem -out request.pem -subj "/CN=mailbox"
  openssl x509 -req -in request.pem -CA ca.pem -CAkey ca.key -CAcreateserial -days 2 \
    -out cert.pem -extfile <(echo "subjectAltName=DNS:mailbox")
  echo "club:$SMTP_PASSWORD" >users
  cat >authority.yaml <<END
services:
  server:
    environment: { SSL_CERT_FILE: /authority.pem }
    volumes: ["$files/ca.pem:/authority.pem:ro"]
END
  cat >full.yaml <<END
services:
  server:
    volumes: [{ type: tmpfs, target: /backups, tmpfs: { size: 8192, mode: 0o1777 } }]
END
  chmod 755 . && chmod 644 ca.pem cert.pem key.pem users authority.yaml full.yaml
) 2>/dev/null || fail "no certificates"
docker run -d --name "$mailbox" --network "${project}_default" --network-alias mailbox \
  -v "$files:/files:ro" axllent/mailpit:v1.35 --smtp-tls-cert /files/cert.pem \
  --smtp-tls-key /files/key.pem --smtp-require-starttls --smtp-auth-file /files/users >/dev/null

echo "The administrator manages accounts and e-mail, and each level sees its own actions"
browse "$http" members

echo "An administrator saves the EODHD key, which no page shows again"
browse "$http" provider

echo "A member creates a study from a fetch and an empty one, and reads them"
docker run -d --name "$eodhd" --network "${project}_default" --network-alias eodhd \
  -v "$EODHD_ANSWERS:/srv:ro" -v "$PWD/eodhd-stand-in.Caddyfile:/etc/caddy/Caddyfile:ro" \
  caddy:2 >/dev/null
browse "$http" studies

echo "A member checks and types figures and types every judgment"
browse "$http" entry

echo "Two members share a study, one editor at a time"
browse "$http" shared

echo "A member accepts the proposed growth and reads the verdict bar in each zone"
browse "$http" verdict

echo "A member drags, moves with the keys and types the judgment lines of the charts"
browse "$http" chart

echo "A member validates a study and compares it with the validation"
browse "$http" validation

echo "Members add notes and concerns and read the history"
browse "$http" notes

echo "An administrator updates the prices by hand, one run at a time"
browse "$http" updates

echo "A split suspends its security on three pages until a member rejects it"
browse "$http" splits

echo "A failed update keeps the dated price and says why; a stopped run says so above the log"
browse "$http" failures

echo "The rates to CHF of the currencies in use arrive with an update and show on Data provider"
browse "$http" rates

echo "New results wait beside a study, marked in the studies and the watchlist, and change nothing"
browse "$http" new-results

echo "A member applies the new year line by line, confirms each judgment, and the history says it"
browse "$http" review

echo "A member confirms a split: the study moves to the new shares, the verdict stays"
browse "$http" confirm-split

echo "A study shows its last ten fiscal years, a gap year as a row"
browse "$http" window

echo "A large company's study reads clearly: fitted axes, one or separate, the judgments beside their values, help"
browse "$http" readable

echo "Every term of a study is explained: plain help bubbles, abbreviations, the glossary"
browse "$http" glossary

echo "The studies list shows the latest validation at today's price, sorted, with stale prices said"
browse "$http" list

echo "A validated study whose price became stale has a provisional zone, in words"
# Time alone would do it: the price of JMP.SW, validated by the test before, is dated earlier.
compose exec -T database psql -q -v ON_ERROR_STOP=1 -U steadyinvest steadyinvest -c \
  "UPDATE facts SET period = '2026-11-29' WHERE kind = 'price' AND security_id =
   (SELECT id FROM securities WHERE symbol = 'JMP.SW')" >/dev/null || fail "stale price"
browse "$http" stale

echo "An administrator gives an agent its key and revokes it; the agent is refused at once"
browse "$http" agent-keys

echo "An agent proposes candidates; members read them, and one who works on studies decides"
browse "$http" proposals

echo "A member creates the study of a security from its watchlist row"
browse "$http" watchlist-study

echo "An agent proposes judgment values; the member who holds Edit accepts one, another rejects one"
browse "$http" judgment-proposals

echo "Members keep the group's cash in bank accounts and correct an entry without erasing it"
browse "$http" portfolio

echo "A member archives a study, reads it, brings it back; a buy brings it back too"
browse "$http" archive

echo "A member deletes a study with its symbol typed again; the log of the administration says so"
browse "$http" deletion

echo "A member records a dividend with its tax withheld, a fee and a withholding refund"
browse "$http" dividends

echo "A member sets, changes and removes a trailing stop, labelled as the club's rule"
browse "$http" stops

echo "A saved time zone that the server does not know is said where today counts"
# As an update of the image could leave it; a known zone is saved again after the test.
zone() {
  compose exec -T database psql -q -v ON_ERROR_STOP=1 -U steadyinvest steadyinvest -c \
    "INSERT INTO update_schedules SELECT gen_random_uuid(), NULL, '$1', id, now() FROM members ORDER BY id LIMIT 1" \
    >/dev/null || fail "zone $1"
}
zone Mars/Olympus
browse "$http" unknown-zone
zone Europe/Zurich

first_log=   # of the containers that this test replaces
echo "An administrator makes a backup and downloads it"
for _ in $(seq 70); do
  [[ $(logs server) == *"nightly backup written"* ]] && break
  sleep 1
done
browse "$http" backups
[ "$(ls "$DOWNLOADS" | wc -l)" = 2 ] || fail "no downloads"
for backup in $(ls "$DOWNLOADS"); do
  kept=$(compose exec -T server sha256sum "/backups/$backup") || fail "no file in the folder"
  [ "${kept%% *}" = "$(sha256sum <"$DOWNLOADS/$backup" | cut -d' ' -f1)" ] || fail "other content"
done
backup=$(cd "$DOWNLOADS" && ls *-requested.backup)

echo "A backup that cannot be written is shown"
as_root chown root /files/backups
export REASON="denied"
browse "$http" no-backup
as_root chown 10001 /files/backups
# Compose gives a container that it replaces the mounts of the old one: remove it first.
first_log+=$(logs)
compose rm --stop --force server >/dev/null 2>&1
small=("${compose_files[@]}" -f "$files/full.yaml")
docker compose --env-file /dev/null -p "$project" "${small[@]}" up -d --wait server \
  >/dev/null 2>&1 || fail "not healthy: full folder"
REASON="No space left" browse "$http" no-backup
[ -z "$(compose exec -T server ls -A /backups)" ] || fail "a partial file stays"
first_log+=$(logs)
compose rm --stop --force server >/dev/null 2>&1
up "the usual folder again"

echo "A running server, a missing confirmation, a damaged file and a missing safety copy stop a restore"
restore() { compose run --rm -T server restore "$1" 2>&1 <<<"$2"; }
if out=$(restore "$backup" RESTORE); then fail "restored under a running server"; fi
[[ $out == *"docker compose stop server"* ]] || fail "running server: $out"
compose stop server >/dev/null 2>&1
if out=$(restore "$backup" yes); then fail "restored without confirmation"; fi
[[ $out == *"Nothing has changed: not confirmed"* ]] || fail "confirmation: $out"
as_root sh -c "head -c 5000 '/files/backups/$backup' >/files/backups/cut; chmod 644 /files/backups/cut"
if out=$(restore cut RESTORE); then fail "restored a cut file"; fi
[[ $out == *"Nothing has changed: cut: the file is damaged"* ]] || fail "cut file: $out"
as_root chown root /files/backups   # the safety copy fails
if out=$(compose run --rm -T --no-deps server restore "$backup" 2>&1 <<<RESTORE); then
  fail "restored without the safety copy"
fi
[[ $out == *"Type WITHOUT COPY"* && $out == *"not confirmed"* ]] || fail "copy: $out"
out=$(compose run --rm -T --no-deps server restore "$backup" 2>&1 <<<$'RESTORE\nWITHOUT COPY') ||
  fail "restore without copy: $out"
up "start after the restores"
[ "$(stat -c %u "$files/backups")" = 10001 ] || fail "the folder is not given to the server"

echo "A folder that the server can use keeps its owner"
as_root chown 12345 /files/backups
as_root chmod 777 /files/backups
compose up -d --wait --force-recreate backup-folder >/dev/null 2>&1 || true
[ "$(stat -c %u "$files/backups")" = 12345 ] || fail "the folder changed its owner"

echo "A copy of the database holds no SMTP password"
dump=$(compose exec -T database pg_dump -U steadyinvest steadyinvest) || fail "no dump"
[[ $dump == *"club@example.org"* ]] || fail "this check sees no e-mail settings"
[[ $dump != *"$SMTP_PASSWORD"* ]] || fail "SMTP password in the database"
[[ $dump != *"$PROVIDER_KEY"* ]] || fail "EODHD key in the database"

echo "The SMTP password is in a file that only the server reads"
kept=$(compose exec -T server sh -c 'stat -c %a:%u "$0" && cat "$0"' \
  /var/lib/steadyinvest/smtp-password.json) || fail "no password file"
[[ $kept == "600:10001"* && $kept == *"$SMTP_PASSWORD"* ]] || fail "password file"

echo "The EODHD key is in a file that only the server reads"
kept=$(compose exec -T server sh -c 'stat -c %a:%u "$0" && cat "$0"' \
  /var/lib/steadyinvest/eodhd-key.json) || fail "no key file"
[[ $kept == "600:10001"* && $kept == *"$PROVIDER_KEY"* ]] || fail "key file"

echo "The server stops cleanly, even with an unfinished request"
exec 3<>"/dev/tcp/127.0.0.1/$STEADYINVEST_PORT"
printf 'POST /app/sign-in HTTP/1.1\r\nHost: localhost\r\nOrigin: %s\r\nContent-Type: application/json\r\nContent-Length: 100\r\n\r\n{' "$http" >&3
sleep 1
server=$(compose ps -q server)
compose stop server >/dev/null 2>&1
exec 3>&-
[ "$(docker inspect -f '{{.State.ExitCode}}' "$server")" = 0 ] || fail "killed, not stopped"
stopped=$(logs server)
[[ $stopped == *"a request did not finish in time"* ]] || fail "the request was not under way"

echo "Behind a proxy that adds HTTPS, the accounts are still there and a member signs in"
first_log+=$(logs)   # the new address makes a new container, and its log starts empty
export STEADYINVEST_PUBLIC_ADDRESS=$https
compose_files+=(-f "$files/authority.yaml")
up "second start"
state=$(curl -fsS "http://127.0.0.1:$STEADYINVEST_PORT/app/state")
[[ $state == *'"needs_setup":false'* ]] || fail "accounts lost: $state"
docker run -d --name "$proxy" --network host caddy:2 caddy reverse-proxy \
  --from "$https" --to "127.0.0.1:$STEADYINVEST_PORT" --internal-certs --disable-redirects >/dev/null
for _ in $(seq 30); do curl -fsSk "$https/health" >/dev/null 2>&1 && break; sleep 1; done
browse "$https" behind-https
received=$(docker exec "$mailbox" wget -qO- http://localhost:8025/api/v1/messages)
[[ $received == *'"total":1,'* && $received == *"Bonjour Anna"* ]] || fail "not received: $received"

echo "A command on the machine helps an administrator who is locked out"
reset() { compose exec -T server steadyinvest-server reset-password "$1" 2>&1; }
if out=$(reset Nobody); then fail "reset of nobody"; fi
[[ $out == *"Administrators: Anna"* ]] || fail "administrators not named: $out"
out=$(reset Anna) || fail "reset: $out"
TEMPORARY_PASSWORD=$(grep -oE '[A-Z2-9]{5}(-[A-Z2-9]{5}){3}' <<<"$out") || fail "no password: $out"
export TEMPORARY_PASSWORD
browse "$https" locked-out

echo "With another database password, the server names the setting"
good=$STEADYINVEST_DATABASE_PASSWORD
if out=$(STEADYINVEST_DATABASE_PASSWORD=another compose run --rm --no-deps server 2>&1); then
  fail "it started"
fi
[[ $out == *"refuses STEADYINVEST_DATABASE_PASSWORD"* ]] || fail "setting not named: $out"
[[ $out != *another* ]] || fail "password shown"

all=$first_log$(logs)

echo "On a new installation, the backup brings the members back"
docker rm -f "$mailbox" "$eodhd" >/dev/null
compose down --volumes --timeout 5 >/dev/null 2>&1
as_root find /files/backups -type f -delete
as_root cp "/files/downloads/$backup" "/files/backups/copy.backup"
out=$(restore copy.backup RESTORE) || fail "restore: $out"
up "start after the restore"
browse "$https" restored
all+=$(logs)

echo "No password is in the logs"
[[ $all == *"first administrator created"* ]] || fail "this check sees no log"
[[ $all != *"$good"* ]] || fail "database password in the log"
[[ $all != *"$SMTP_PASSWORD"* ]] || fail "SMTP password in the log"
[[ $all != *"$PROVIDER_KEY"* ]] || fail "EODHD key in the log"
[[ $all == *"a security is not updated"* ]] || fail "this check sees no failed update"
[[ $all != *"api_token"* ]] || fail "request address in the log"
[[ $all == *"the key of the data provider is saved"* ]] || fail "this check sees no saved key"
agent_key=$(cat "$AGENT_KEY_FILE") && [ -n "${agent_key##*_}" ] || fail "no key of an agent"
[[ $all == *"/api/v1/who-am-i"* ]] || fail "this check sees no request of an agent"
[[ $all != *"${agent_key##*_}"* ]] || fail "key of an agent in the log"
[[ $all != *"$TEMPORARY_PASSWORD"* ]] || fail "temporary password in the log"
[[ $all != *@example.org* ]] || fail "e-mail address in the log"
[[ ${all,,} != *"correct horse"* ]] || fail "member password in the log"
echo "All checks passed"
