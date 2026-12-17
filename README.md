# steadyinvest

A **web application in construction** for disciplined, self-directed investment decisions, for an
investment club or a single person. It reproduces the *method* of the NAIC/BetterInvesting Stock
Selection Guide (SSG) — the formulas, which are not protectable — with its own layouts and wording.

> **Independent project — not affiliated with NAIC / BetterInvesting / ICLUBcentral.**
> This software surfaces **facts, never recommendations**. It is **educational** and **does not
> replace a financial advisor**. The user is the sole decider. *(Design intent, not a legal opinion.)*

## Status

The server can be installed: accounts, e-mail and backups work, in English and French. Studies and the
portfolio are not there yet. Each
[release](https://github.com/guycorbaz/steadyinvest/releases) holds the compose file and two manuals as
PDFs; the administrator manual explains the installation.

To build the image from this repository instead:

```sh
cd docker
cp .env.example .env          # then choose the database password in .env
docker compose -f compose.yaml -f compose.build.yaml up -d --build
docker compose logs server    # shows the setup code of the first administrator
```

Then open <http://localhost:8080>.

- [Plan of the web version](_bmad-output/initiative-steadyinvest-web/initiative-steadyinvest-web.md)
- [Owner decisions](_bmad-output/initiative-steadyinvest-web/owner-decisions.md)
- [Draft architecture](_bmad-output/initiative-steadyinvest-web/arch-spine-steadyinvest-web/arch-spine-steadyinvest-web.md)

A first version was a desktop application. It was removed in December 2026. The tag `desktop-final`
keeps its code and its guides; its planning documents stay in
[`_bmad-output/initiative-steadyinvest/`](_bmad-output/initiative-steadyinvest/).

## Crates

| Crate | Role |
|-------|------|
| `core` | Deterministic SSG calculation on exact decimals, without files, network or storage |
| `contract` | Versioned data contract, independent of storage and transport |
| `ingestion` | Market data providers and normalization (accounting standards, splits, fiscal periods, currency) |
| `report` | PDF output, readable in grayscale |
| `mail` | Sending e-mail through the SMTP server of the group |
| `store` | PostgreSQL storage, the only crate with SQL |
| `services` | Use cases and permissions, shared by every entry point |
| `server` | HTTP, sign-in and the files of the web application |

`web/` holds the web application (SvelteKit), `locales/` its texts in English and French, and `docker/`
the image and the compose file.

## Build and test

```sh
just test-db     # starts the PostgreSQL server of the tests in Docker
cargo test --all
just ci          # everything the CI checks, including the image
```

Linux is the verified platform. The build needs a C compiler (TLS library) and the
`mold` linker.

## Documentation

| Document | Content |
|---|---|
| [docs/method/ssg-method-spec-v1.md](docs/method/ssg-method-spec-v1.md) | The SSG method as implemented |
| [docs/review-checklist.md](docs/review-checklist.md) | Development rules |
| [docs/manual](docs/manual) | LaTeX sources of the administrator and user manuals; `docs/manual/build.sh <version>` builds the PDFs |

## Release

Write the version in `Cargo.toml`, merge, and push the tag `v<version>` of that commit. The CI then runs
every check, publishes the tested image on Docker Hub and creates the GitHub release with the manuals.
A version such as `1.2.0-rc.1` is a pre-release and does not move the image tag `latest`.

## License

[GPL-3.0](LICENSE). Dependency licenses are audited with `cargo deny`.
