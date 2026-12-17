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
files=$(mktemp -d)
http=http://localhost:$STEADYINVEST_PORT
https=https://localhost:$https_port
export STEADYINVEST_PUBLIC_ADDRESS=$http
unset STEADYINVEST_DATABASE_PASSWORD
export SMTP_PASSWORD=smtp-only-for-this-test-5b2c

compose() { docker compose --env-file /dev/null -p "$project" "${compose_files[@]}" "$@"; }
compose_files=(-f compose.yaml)
# Read whole logs into a variable before searching: `logs | grep -q` can miss what it looks for.
logs() { compose logs --no-color --no-log-prefix "$@" 2>&1; }
fail() { echo "FAILED: $1" >&2; logs server >&2 || true; exit 1; }
up() { compose up -d --wait --wait-timeout 150 >/dev/null 2>&1 || fail "not healthy: $1"; }
health() { curl -fsS "http://127.0.0.1:$STEADYINVEST_PORT/health"; }
browse() { (cd ../web && STEADYINVEST_URL=$1 npm run test:browser -- "$2") || fail "browser: $2"; }
clean() {
  docker rm -f "$proxy" "$mailbox" >/dev/null 2>&1 || true
  compose down --volumes --timeout 5 >/dev/null 2>&1 || true
}
trap 'clean; rm -rf "$files"' EXIT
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
  chmod 755 . && chmod 644 ./*
) 2>/dev/null
docker run -d --name "$mailbox" --network "${project}_default" --network-alias mailbox \
  -v "$files:/files:ro" axllent/mailpit:v1.35 --smtp-tls-cert /files/cert.pem \
  --smtp-tls-key /files/key.pem --smtp-require-starttls --smtp-auth-file /files/users >/dev/null

echo "The administrator manages accounts and e-mail, and each level sees its own actions"
browse "$http" members

echo "A copy of the database holds no SMTP password"
dump=$(compose exec -T database pg_dump -U steadyinvest steadyinvest) || fail "no dump"
[[ $dump == *"club@example.org"* ]] || fail "this check sees no e-mail settings"
[[ $dump != *"$SMTP_PASSWORD"* ]] || fail "SMTP password in the database"

echo "The SMTP password is in a file that only the server reads"
kept=$(compose exec -T server sh -c 'stat -c %a:%u "$0" && cat "$0"' \
  /var/lib/steadyinvest/smtp-password.json) || fail "no password file"
[[ $kept == "600:10001"* && $kept == *"$SMTP_PASSWORD"* ]] || fail "password file"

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
first_log=$(logs)   # the new address makes a new container, and its log starts empty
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

echo "No password is in the logs"
all=$first_log$(logs)
[[ $all == *"first administrator created"* ]] || fail "this check sees no log"
[[ $all != *"$good"* ]] || fail "database password in the log"
[[ $all != *"$SMTP_PASSWORD"* ]] || fail "SMTP password in the log"
[[ $all != *"$TEMPORARY_PASSWORD"* ]] || fail "temporary password in the log"
[[ $all != *@example.org* ]] || fail "e-mail address in the log"
[[ ${all,,} != *"correct horse"* ]] || fail "member password in the log"
echo "All checks passed"
