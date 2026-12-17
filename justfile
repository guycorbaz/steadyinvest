# Dev task runner (https://github.com/casey/just). Mirrors the CI gates so they reproduce locally.
# Install once: `cargo install just`.

# Start the PostgreSQL server that the storage tests use. Its data lives in memory.
test-db:
    docker start steadyinvest-test-db 2>/dev/null || docker run -d --name steadyinvest-test-db \
        -e POSTGRES_PASSWORD=steadyinvest-test -p 127.0.0.1:55432:5432 \
        --tmpfs /var/lib/postgresql postgres:18

# Run the whole test suite (incl. the cross-OS determinism-hash test in core). Needs `just test-db`.
test:
    cargo test --all

# Format + lint exactly as CI does.
lint:
    cargo fmt --all --check
    cargo clippy --all-targets --all-features -- -D warnings

# Check the web application (needs Node 22.17 or later).
web:
    cd web && npm ci --no-audit --no-fund && npm run check && npm test && npm audit --audit-level=high

# Build the image, start it on an empty database and spend its first day in a browser.
image: web
    cd web && npx playwright install chromium
    docker build -f docker/Dockerfile -t gcorbaz/steadyinvest:test .
    docker/test-image.sh test

# Full local CI (needs `cargo install cargo-deny` and Docker).
ci: lint test web image
    cargo deny check

# Week-1 precision/determinism go/no-go spike (Story 1.6 — exact-decimal CAGR + pinned hash).
# Headless (no display needed); the measured deviations print to stderr.
spike-c:
    cargo test -p steadyinvest-core --test spike_c_cagr_precision -- --nocapture
