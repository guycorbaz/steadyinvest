# steadyinvest

A **web application in construction** for disciplined, self-directed investment decisions, for an
investment club or a single person. It reproduces the *method* of the NAIC/BetterInvesting Stock
Selection Guide (SSG) — the formulas, which are not protectable — with its own layouts and wording.

> **Independent project — not affiliated with NAIC / BetterInvesting / ICLUBcentral.**
> This software surfaces **facts, never recommendations**. It is **educational** and **does not
> replace a financial advisor**. The user is the sole decider. *(Design intent, not a legal opinion.)*

## Status

The server starts, creates its first administrator and signs members in, in English or French. Studies
and the portfolio are not there yet. No image is published: build it from this repository.

```sh
cd docker
cp .env.example .env          # then choose the database password in .env
docker compose -f compose.yaml -f compose.build.yaml up -d --build
docker compose logs server    # shows the setup code of the first administrator
```

Then open <http://localhost:8080>. The server speaks HTTP and answers on this machine only; a reverse
proxy such as Traefik makes it reachable from other machines and can add HTTPS. The comments of
[`docker/compose.yaml`](docker/compose.yaml) say how to connect it.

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

## License

[GPL-3.0](LICENSE). Dependency licenses are audited with `cargo deny`.
