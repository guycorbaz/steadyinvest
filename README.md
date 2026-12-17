# steadyinvest

A **web application in construction** for disciplined, self-directed investment decisions, for an
investment club or a single person. It reproduces the *method* of the NAIC/BetterInvesting Stock
Selection Guide (SSG) — the formulas, which are not protectable — with its own layouts and wording.

> **Independent project — not affiliated with NAIC / BetterInvesting / ICLUBcentral.**
> This software surfaces **facts, never recommendations**. It is **educational** and **does not
> replace a financial advisor**. The user is the sole decider. *(Design intent, not a legal opinion.)*

## Status

There is nothing to run yet. The repository holds the parts that the web version keeps: the
calculation, the data contract, the reading of market data and the PDF. The server, the pages and the
Docker image follow.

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

## Build and test

```sh
cargo test --all
just ci          # format, clippy, tests and license audit, as in CI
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
