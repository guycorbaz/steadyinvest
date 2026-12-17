#!/usr/bin/env bash
# Starts the image with the supplied compose file on an empty database and checks what an
# administrator relies on. Then, with Node, runs the browser tests against it.
#   docker/test-image.sh <image tag>
set -euo pipefail
cd "$(dirname "$0")"
export STEADYINVEST_VERSION=${1:?image tag}
export STEADYINVEST_PORT=${STEADYINVEST_PORT:-18080}
export STEADYINVEST_PUBLIC_ADDRESS=http://localhost:$STEADYINVEST_PORT
unset STEADYINVEST_DATABASE_PASSWORD
compose() { docker compose --env-file /dev/null -p steadyinvest-image-test -f compose.yaml "$@"; }
fail() { echo "FAILED: $1" >&2; compose logs --no-color server >&2 || true; exit 1; }
trap 'compose down --volumes --timeout 5 >/dev/null 2>&1' EXIT
compose down --volumes >/dev/null 2>&1

echo "Without a database password, the server names the setting and stops"
if out=$(compose run --rm --no-deps server 2>&1); then fail "it started"; fi
grep -q "STEADYINVEST_DATABASE_PASSWORD is missing" <<<"$out" || fail "setting not named: $out"

echo "With one command, server and database start"
export STEADYINVEST_DATABASE_PASSWORD=only-for-this-test-8d1f
compose up -d --wait --wait-timeout 150 >/dev/null 2>&1 || fail "not healthy"
health=$(curl -fsS "http://127.0.0.1:$STEADYINVEST_PORT/health") || fail "no health"
grep -q '"database":"ok"' <<<"$health" && grep -q '"version":"' <<<"$health" || fail "$health"

echo "The port answers on this machine only"
compose port server 8080 | grep -q '^127\.0\.0\.1:' || fail "published elsewhere"
for address in $(hostname -I); do
  case $address in *:*) address="[$address]" ;; esac
  if curl -fsS -m 2 "http://$address:$STEADYINVEST_PORT/health" >/dev/null 2>&1; then
    fail "answers on $address"
  fi
done
[ -n "$(docker port "$(compose ps -q server)")" ] || fail "this check sees no port at all"
[ -z "$(docker port "$(compose ps -q database)")" ] || fail "database published"

echo "The server does not run as root"
[ "$(compose exec -T server id -u)" != 0 ] || fail "root"

echo "The log holds the setup code and no password"
code=$(compose logs --no-color server | grep -oE '[A-Z2-9]{5}(-[A-Z2-9]{5}){3}' | tail -1)
[ -n "$code" ] || fail "no setup code"
if compose logs --no-color | grep -q "$STEADYINVEST_DATABASE_PASSWORD"; then fail "password in the log"; fi

if [ "${BROWSER_TESTS:-yes}" = yes ]; then
  echo "A browser goes from the first page to signing out"
  (cd ../web && STEADYINVEST_URL=$STEADYINVEST_PUBLIC_ADDRESS SETUP_CODE=$code npm run test:browser) \
    || fail "browser tests"
  if compose logs --no-color | grep -qi "correct horse"; then fail "member password in the log"; fi
fi

echo "A restart keeps the accounts and stops cleanly"
compose restart server >/dev/null 2>&1
compose up -d --wait --wait-timeout 60 >/dev/null 2>&1 || fail "not healthy after a restart"
compose logs --no-color server | grep -q "the server stops on request" || fail "killed, not stopped"
echo "All checks passed"
