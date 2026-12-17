# The steadyinvest image: the server and the files of the web application.
# Build from the root of the repository: docker build -f docker/Dockerfile .

FROM rust:1.100-trixie AS server
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY locales locales
COPY crates crates
RUN cargo build --release --locked -p steadyinvest-server

FROM node:26-trixie-slim AS web
WORKDIR /src/web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY locales ../locales
COPY web ./
RUN npm run build

FROM debian:trixie-slim
LABEL org.opencontainers.image.source=https://github.com/guycorbaz/steadyinvest \
    org.opencontainers.image.licenses=GPL-3.0-or-later
# The certificates let the server check the data provider and the SMTP server.
# The PostgreSQL tools make and restore the backups: they must not be older than the database, and
# Debian's own are.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates postgresql-common \
    && /usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y \
    && apt-get install -y --no-install-recommends postgresql-client-18 \
    && rm -rf /var/lib/apt/lists/*
RUN groupadd --system --gid 10001 steadyinvest \
    && useradd --system --uid 10001 --gid steadyinvest --no-create-home steadyinvest
# A new volume takes the owner and the rights of this folder.
RUN install -d -o steadyinvest -m 700 /var/lib/steadyinvest
COPY --from=server /src/target/release/steadyinvest-server /usr/local/bin/
COPY --from=web /src/web/build /usr/share/steadyinvest/web
COPY LICENSE /usr/share/steadyinvest/
ENV STEADYINVEST_WEB_FOLDER=/usr/share/steadyinvest/web \
    STEADYINVEST_BACKUP_FOLDER=/backups \
    STEADYINVEST_POSTGRES_TOOLS=/usr/lib/postgresql/18/bin \
    STEADYINVEST_PRIVATE_FOLDER=/var/lib/steadyinvest
USER steadyinvest
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=10s --start-period=120s --start-interval=2s \
    CMD ["steadyinvest-server", "health"]
ENTRYPOINT ["steadyinvest-server"]
