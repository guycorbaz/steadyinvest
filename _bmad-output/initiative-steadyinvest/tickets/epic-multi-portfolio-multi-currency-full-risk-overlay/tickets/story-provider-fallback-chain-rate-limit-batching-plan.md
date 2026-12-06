---
title: "Provider fallback chain per field type + rate-limit batching (FR26, FR27)"
type: feature
ticket: '9'
status: done
---

# Story 6.9 — Provider fallback chain per field type + rate-limit batching (FR26, FR27)

Status: done

## Story

As Guy,
I want a **fallback chain per field type** (price, fundamentals, FX) — so a quota-hit or capability-limited provider fails over to the next one, with the **effective provider recorded** — and my watchlist/portfolio refreshes **paced within each provider's declared rate limits**,
so that one provider outage, quota or free-tier gap never blocks a refresh, and a batch refresh never burns through a quota — while every figure still says where it actually came from.

## Acceptance Criteria

1. **AC1 — Per-field-type fallback config (FR26; the 6.7 append-only pattern).** `AppConfig` gains three append-only `Option<String>` fields — `price_fallback_provider`, `fundamentals_fallback_provider`, `fx_fallback_provider` — each holding a provider WIRE name (validated: parses as a `ProviderChoice`, never `none`). The PRIMARY stays the existing global `preferred_provider` (FR26's "preferred provider" — unchanged). Accessors produce the **effective chain per field type**: `[primary]` + `[fallback]` when set, valid, **different from the primary**, and **capable of the field** — capability is a pinned static table (`supports(choice, field)`): Twelve Data does NOT serve fundamentals (its financial fields are `None` by design, story 7.4), EODHD serves all three, `None` serves nothing. An unset/damaged field falls back alone to "no fallback" (validate-before-trust, the `_or_default` rail). Internal shape = a `Vec` (generalizes beyond two providers later); the UI exposes primary + one fallback (two real adapters exist).

2. **AC2 — The worker fails over down the chain; the effective provider is RECORDED (FR26).** Each enqueue site resolves the field-type chain **with each member's own key** (`resolve_provider_key` per member — the keychain slots are per-provider already) and ships it in the request (`FetchRequest`/`FxRatesRequest` carry a chain, not a single provider). The worker tries members in order; **any `ProviderError` advances to the next member** (a `TickerNotFound` too — symbol coverage differs across providers); the LAST member's error is the surfaced one (the existing 3.5 `provider_failure_notice` mapping, unchanged). Recording, WITHOUT touching `contract`: (a) **cells** — `hash_of_dependencies` already flows through `dependency_digest(provider_tag, …)`; VERIFY the tag is a **readable prefix** (`"eodhd:…"`) of the stored digest string and make it so if it is only hashed in (the digest is an opaque `String` — reformatting its value is an app/ingestion change, NOT a contract change); (b) **FX rows** — `fx_rates.source` already stamps the wire name: stamp the EFFECTIVE member's wire, not the primary's; (c) **the user notice** — when the effective provider ≠ the primary, the refresh outcome notice names it (new posture-gated template « Récupéré via {p} (repli). » or equivalent), so a fallback is a visible event, never a silence.

3. **AC3 — Declared rate limits respected; batch fetches paced; quota retry-after honored (FR27).** Each adapter DECLARES its request pacing as a documented const (`min_request_interval()` on the ingestion `Provider` enum): Twelve Data free tier = 8 req/min → **7500 ms**; EODHD → **200 ms** (courtesy spacing; its quota is daily). The single worker thread keeps a last-request `Instant` per provider tag and **sleeps the remaining interval before each request** — an N-ticker watchlist/portfolio refresh (already enqueued as N per-ticker jobs) and the N-pair FX loop are thereby paced within the declared limits without changing the enqueue sites. On `ProviderError::Quota { retry_after_secs }`: wait `min(retry_after, 30 s)` and retry that member ONCE; a second quota (or a missing/oversized retry-after) advances the chain / surfaces `MSG_PROVIDER_QUOTA` as today. The pacing/retry DECISIONS are pure, unit-testable functions (`delay_before(now, last, interval)`, `quota_wait(retry_after)`-style) — NO sleep-based tests; the worker consumes them. Timing uses `Instant` (monotonic infra timing — ADD15 governs journal facts, not throttling). The `refresh_pending` latch and per-outcome marshalling stay untouched.

4. **AC4 — Réglages: the fallback pickers (FR63).** The provider panel gains three labelled rows — « Repli prix », « Repli fondamentaux », « Repli taux de change » — each a chip set (Aucun / EODHD / Twelve Data) persisted to the new config fields; picking the current primary is accepted at commit but neutralized by the accessor (chain dedups) — or refused with the existing chip disabled, dev's choice, documented. The fundamentals row's Twelve Data chip is DISABLED (capability table — the panel never offers an incapable fallback). Key management is unchanged (each provider keeps its own keychain slot; the key panel already exists per provider). All copy neutral, posture-gated; **`@tr` floor (430) and MSG inventory (100) bumped by the exact new counts**.

5. **AC5 — Invariants & scope pins.** `core`/*` untouched; `contract` UNTOUCHED (the digest-string reformat is app/ingestion-side; `Source` stays the bare enum); `persistence` schema frozen (9 tables), `fx_rates` writers' signatures unchanged (only the stamped source VALUE becomes the effective member); NO migration, NO new dependency (sleeps via `std::thread`/existing tokio; `Instant` is std); FR65 stays MANUAL-only (no background polling — pacing spaces user-initiated batches, it never schedules new ones); the 3.2 key rails and 3.5 failure notices unchanged in shape. Scope OUT (PRD-grounded): bulk/multi-ticker endpoints (EODHD `/eod-bulk-last-day` — a GitHub issue if wanted; per-ticker requests + pacing satisfy FR27's letter at personal scale); per-field-type PRIMARY providers (the primary stays global); persistent retry queues; provider health dashboards; any provider ADDITION (7.4 owns adapters).

6. **AC6 — Gates.** Tests: chain iteration — quota/network/not-found on member 1 lands member 2's result (FakeProvider-style doubles, the 3.x offline pattern); an incapable member is SKIPPED for fundamentals (twelvedata) but serves price/fx; the effective provider lands in the digest prefix (readable) and in `fx_rates.source` (effective ≠ primary case); the fallback notice fires only when effective ≠ primary; pacing math exact (`delay_before` boundaries: first request = no delay, elapsed ≥ interval = no delay, partial = exact remainder); quota retry decision (retry_after 5 → wait 5 s once; 3600 → capped/advance; None → advance); config round-trip + old-config-defaults + damaged-value fallback (the 6.7 config test shape); chain accessor dedups primary and drops incapable/invalid entries. fmt + clippy `-D` `--locked` + `test --workspace` (715 pass currently — grows) + `cargo deny` + smoke exit 124; `Cargo.lock`/`deny.toml`/`contract/`/`persistence/`/`core/`/`report/` re-diffed EMPTY (ingestion + app only); posture floors bumped exactly.

## Tasks / Subtasks

- [x] **Task 1 — ingestion: capabilities + pacing declarations (AC1, AC3)** — `ingestion/src/fetch.rs` (or `provider.rs`)
  - [x] `Provider::min_request_interval(&self) -> Duration` (documented consts: twelvedata 7500 ms, eodhd 200 ms, fake 0).
  - [x] Field-capability declaration (`FieldKind { Price, Fundamentals, Fx }` + `supports(&self, FieldKind) -> bool` — twelvedata: fundamentals = false).
  - [x] VERIFY/ensure `dependency_digest` yields a READABLE `"{tag}:{sha}"` string (the FR26 cell-level record); unit tests.
- [x] **Task 2 — app config: the three fallback fields (AC1)** — `app/src/config.rs`, `app/src/provider.rs`
  - [x] Fields + validator (parses via `ProviderChoice::parse`, ≠ `none`) + per-field chain accessor `provider_chain(field) -> Vec<ProviderChoice>` (primary first, fallback deduped + capability-filtered) + round-trip/old-config/damage tests.
- [x] **Task 3 — the worker: chain + pacing (AC2, AC3)** — `app/src/fetch.rs`, enqueue sites (`wiring/fetch.rs`, `wiring/holdings.rs`, `wiring/fx.rs`)
  - [x] Requests carry `Vec<(ProviderChoice, Option<String>)>` (member, key) per field type; enqueue sites build them via the config accessor + `resolve_provider_key` per member (a chain member without a required key is SKIPPED at enqueue with the existing no-key semantics — never a guaranteed-401 request).
  - [x] Worker: per-tag last-`Instant` map + `delay_before` sleep; chain loop (any error → next member; quota → bounded single retry via `quota_wait`); outcomes carry the EFFECTIVE provider (for the notice + the FX source stamp).
  - [x] Pure pacing/retry helpers + tests (NO sleeps in tests).
- [x] **Task 4 — recording + notices (AC2)** — `app/src/state/messages.rs`, `wiring/fetch.rs`, `app/src/state/fx.rs` path
  - [x] The fallback notice template (MSG inventory +1, neutral); outcome handlers surface it when effective ≠ primary; FX apply stamps the effective wire (the plumb-through — `FxRatesRequest.source` becomes per-result effective).
- [x] **Task 5 — Réglages pickers (AC4)** — `app/ui/screens/settings.slint`, `app/ui/state.slint`, `app/src/wiring/prefs.rs`, `app/src/main.rs`
  - [x] Three chip rows + Prefs props/callbacks (the provider-selected pattern); capability-disabled chip; startup mirror; posture floors bumped exactly.
- [x] **Task 6 — Gates + close-out (AC5, AC6)** — full gates; pinned surfaces re-diff; the bulk-endpoint GitHub issue (optional); story records + sprint status.

### Review Findings (3-layer, 2026-07-03 — Blind Hunter / Edge Case Hunter / Acceptance Auditor)

- [x] [Review][Patch] CRITICAL (blind+edge+auditor F1): a keyless PRIMARY was silently dropped at enqueue — the fallback shipped as chain[0], `fell_back` keyed off chain POSITION returned `None`, and the fallback served with zero UI signal (a regression of the pre-6.9 no-key refusal AND of « a fallback is a visible event ») → requests carry the CONFIGURED `primary` captured at enqueue; `run_chain` computes the fallback event by IDENTITY (`member.provider != primary`), never by index (+ test: a dropped primary still makes the fallback visible) [app/src/fetch.rs, wiring enqueue sites]
- [x] [Review][Patch] HIGH (blind+edge): an INCAPABLE primary was never capability-filtered — with primary = Twelve Data, its fundamentals fetch succeeds EMPTY by design and the configured EODHD fallback could never trigger (the diff articulated the blind spot and guarded only the fallback half) → `provider_chain` SUBSTITUTES a capable fallback for an incapable primary (and passes the primary through unchanged when no capable fallback exists — the 7.4 semantics); the substitution is visible via the identity-based notice (+ tests) [app/src/config.rs]
- [x] [Review][Patch] HIGH (blind+edge): the F4 rule regressed — the fallback notice overwrote a sibling ticker's failure notice in a holdings batch → the fallback notice only replaces the in-progress banner or an empty slot [app/src/wiring/fetch.rs]
- [x] [Review][Patch] HIGH (blind): an `Ok(None)` (no quote for the symbol/pair) counted as chain SUCCESS — coverage gaps never failed over while `TickerNotFound` did → the worker's price/FX calls convert `Ok(None)` to a coverage miss so the chain advances; an all-None chain surfaces as no-data, the same message as before (+ test) [app/src/fetch.rs]
- [x] [Review][Patch] MED (blind+edge): the quota retry bypassed the declared pacing — a 1 s retry-after fired inside Twelve Data's 7.5 s window and predictably burned the single retry → the retry is ALSO paced (`pace()` after the quota sleep — effective wait = max(retry_after, remaining interval)) [app/src/fetch.rs]
- [x] [Review][Patch] MED (blind+edge): a fallback equal to the primary was stored AND mirrored as an ACTIVE chip while the chain dedupped it away (dead config, contradictory Réglages) → `fallback_provider_or_none` filters primary-equality (the mirror now matches the EFFECTIVE chain) and a primary switch re-mirrors the fallback chips [app/src/config.rs, app/src/wiring/prefs.rs]
- [x] [Review][Patch] LOW (blind): the `FetchRequest` doc claimed the chain is always the FUNDAMENTALS chain — wrong for the holdings PRICE path → doc states the field-type-per-job rule [app/src/fetch.rs]
- [x] [Review][Defer] Long paced batches serialize on the single worker with no progress/cancel (N × 7.5 s + 30 s quota waits; the UI shows only the latched banner; queued jobs wait) — GitHub issue #100 [app/src/fetch.rs]
- [x] [Review][Defer] A configured fallback whose KEY is missing is silently dropped from the chain (the user believes failover exists) — GitHub issue #101 (a Réglages key-status murmur on the fallback rows) [app/src/wiring/fetch.rs]

Dismissed (5): the LAST-error-surfaces choice masking the primary's cause (documented deliberate — either attribution rule has miss cases; the exhausted-chain path is rare and the causes all actionable); the fallback notice lost when a fallback-served fetch fails APP-SIDE on apply (the save failure dominates the notice slot; the next successful apply names itself); digest 64-hex shape consumers (VERIFIED none — persistence stores TEXT, the only shape assertion was the ingestion test this story updated); the defensive English `"empty provider chain"` detail (unreachable through the guarded enqueue sites, by construction); unchanged-value cells keeping the previous digest (the deliberate 3.3 idempotency no-op — provenance rewrites only on real change, the documented rail; the auditor passed it).

**Review resolution (2026-07-03):** all 7 patches applied + 2 new tests + 1 test extended; gates re-green — 728 workspace tests (303 app), fmt clean, clippy `-D warnings --locked` 0, `cargo deny` ok, smoke exit 124, pinned surfaces re-diffed empty. Deferred → GitHub issues #100–#101. Auditor per-AC verdicts: AC1/AC3/AC4/AC5/AC6 PASS, AC2 PARTIAL on exactly the CRITICAL above — resolved by the identity-based fallback event.

## Dev Notes

### Scope
- **In:** per-field-type fallback chains (primary + one fallback at the UI, `Vec` internally), capability filtering, per-member key resolution, worker failover, effective-provider recording (digest prefix + FX source + notice), declared per-provider pacing, quota retry-after (bounded, once), the Réglages pickers.
- **Out:** bulk endpoints; per-field primaries; background/scheduled fetches (FR65 manual-only); retry persistence; new adapters (7.4); provider health UI.

### Design decisions (grounded, post-PR #99)
- **NO `contract` change.** FR26's "effective provider recorded" is satisfied durably by (a) the provider-tagged dependency digest already stored per refreshed cell (`hash_of_dependencies` is an opaque `String` — formatting its value `"{tag}:{sha}"` is app/ingestion territory) and (b) `fx_rates.source` (the 6.5 rail — stamp the effective member). A `Provenance.provider` field was considered and REJECTED: the 5.3 journal envelope rejects unknown fields (`deny_unknown_fields`), so even an "additive" contract field creates an export/import compatibility cliff — out of all proportion to this story.
- **Failover on EVERY `ProviderError`** — including `TickerNotFound` (symbol coverage differs per provider) and key errors (a misconfigured member must not block the chain). The LAST error surfaces through the unchanged 3.5 notice mapping.
- **Capability is declared, not discovered** — Twelve Data structurally cannot serve fundamentals (7.4: financial fields `None` by design); a success-but-empty response would never trigger error-based failover, so the chain must skip incapable members up front.
- **Pacing lives in the ONE worker loop** (`spawn_fetch_worker`'s `while let Ok(job)`) — the single choke point every job serializes through; enqueue sites stay untouched (N per-ticker jobs remain the batch shape; pacing makes them quota-safe, which IS FR27's requirement).
- **Keys per member at enqueue** — the worker never talks to the keychain (thread + NFR-S1 discipline); `resolve_provider_key` already handles the env fallback. A keyed member with no key is dropped from the shipped chain at enqueue (with the primary-only no-key behaviour unchanged: the existing `MSG_PROVIDER_NO_KEY` guard fires when the PRIMARY lacks its key and no capable fallback remains).
- **Pure decisions, dumb loop** — `delay_before`/`quota_wait` are pure functions; the worker only sleeps what they return. No test ever sleeps.
- **`Instant`, not the journal clock** — throttling is infrastructure timing; ADD15 (injected clock) governs journal facts only. Document in place.

### Where things live (verified paths, post-PR #99)
- Trait + errors: `ingestion/src/provider.rs:36` (`MarketDataProvider` — `fetch_fundamentals:39`, `fetch_latest_price:51`, `fetch_fx_rate:66`); `ingestion/src/error.rs:14` (`ProviderError` — `Quota { retry_after_secs }:21`, `Network:17`, `InvalidOrAbsentKey:25`, `Forbidden:32`, `TickerNotFound:36`).
- Enum dispatch: `ingestion/src/fetch.rs:28` (`Provider { Eodhd, TwelveData, Fake }`), `tag():39`, `fetch_canonical:89` / `fetch_price:110` / `fetch_fx_rate:122`, `dependency_digest:135` (the tag/sha seam to VERIFY), `FakeProvider:175`.
- Choice + keys: `app/src/provider.rs:15` (`ProviderChoice`, `wire():39`, `requires_key():49`); `app/src/keychain.rs` (slot `provider:{wire}`, `:36`); `app/src/wiring/fetch.rs:28` (`resolve_provider_key` + env fallback), `:55` (`mirror_provider_prefs`), `:88` (outcome handler install), notices at `:144/:207/:276`.
- Worker: `app/src/fetch.rs` — `FetchRequest:39`, `FxRatesRequest:57` (its comment already says "batching/fallback is Story 6.9"), `WorkerJob:66`, `WorkerOutcome:99`, `spawn_fetch_worker:137` (adapters built once `:149`, `select()` closure `:151`, loop `:155`, sequential FX pair loop `:186`).
- Enqueue sites: `wiring/holdings.rs:764+` (`on_refresh_prices` — N unique-ticker jobs, `refresh_pending` latch `:817`); `wiring/fx.rs:66/:82` (pairs + source stamp); `wiring/fetch.rs:357` (study refresh).
- Failure notices: `app/src/state/messages.rs:402` (`provider_failure_notice` — Quota→`MSG_PROVIDER_QUOTA:86`); FX apply: `app/src/state/fx.rs:73` (`apply_fx_fetch(base, quote, rate, source)`).
- Cell provenance: `app/src/state/refresh.rs:40` (`provider_provenance(digest)` → `hash_of_dependencies`), `:67` (`apply_provider_refresh`).
- Config precedent: `app/src/config.rs` — 6.7's fields/validators/accessors + tests (`concentration_threshold_pct_or_default:351`, `size_bounds_or_default:367`).
- Réglages provider panel: `app/ui/screens/settings.slint:171-190` (the three chips + key panel); `wiring/prefs.rs:336` (`on_provider_selected`).
- Posture floors: `app/src/posture.rs` — `@tr` **430** (~line 640), MSG **100** (~line 710). Workspace tests: **715**.

### Previous story intelligence (6.7/6.8 + reviews — directly applicable)
- **Append-only config discipline**: each field validates independently; accessors validate-before-trust; a half-specified pair must keep the entered half (6.7 review HIGH) — here each field stands alone, no pair coupling.
- **A failed/absent thing names itself**: a skipped chain member (no key, incapable) is a documented decision, not a silent drop — the notice names the effective provider on fallback; the LAST error surfaces honestly.
- **No unchecked assumptions about "recorded"**: VERIFY the digest tag is readable before claiming AC2(a) — if `dependency_digest` hashes the tag in, reformat the VALUE (unit-test the exact string shape).
- **Posture floors are exact counts** (probe trick in posture.rs history); French prose never baked into Rust data — the fallback notice is a registered MSG template, the chip labels are `@tr`.
- **Re-render/mirror rails**: new Prefs props mirror at startup (`main.rs`) + on commit (the `mirror_provider_prefs` / 6.7 `mirror_risk_settings` shape).
- **Rail-wide issues to not replicate**: #93 (drafts never re-seed — chips, not text fields, avoid it here); #95 (IO-error-vs-absence conflation — the chain surfaces the last REAL error, never a synthetic absence).

### References
- [prd.md#FR26/FR27] (lines 710-713); FR65 (manual-only refresh) and FR25 (key rails) as the unchanged neighbours.
- [architecture.md:394] — "P2 ticker-batching via concurrent tasks" note; `:899` (deferred-decision list naming this story's pair).
- [7-4-additional-provider-adapters.md] — the Twelve Data capability asymmetry + the explicit deferral of the fallback chain to 6.9.
- [3-5-graceful-provider-failure.md] — the failure-notice mapping this story must NOT reshape.
- [6-5-fx-acquisition-consolidation.md] — the `fx_rates.source` stamp rail.

## Open questions (defaults chosen, non-blocking)
1. **Failover on `InvalidOrAbsentKey`/`Forbidden`?** Default: YES (a misconfigured member must not block the chain); the key-status notices still fire when the chain EXHAUSTS on them.
2. **Quota wait cap** — default 30 s, single retry per member; longer retry-afters advance the chain (a user-initiated refresh must not hang minutes).
3. **Pacing consts** — twelvedata 7500 ms (free 8/min), eodhd 200 ms (courtesy; daily quota): documented code consts, NOT config (declared limits are facts about providers).
4. **Picking the primary as its own fallback** — default: accepted at commit, neutralized by the accessor (dedup) — simplest honest behaviour; a disabled chip is fine too if cleaner in Slint.

## Dev Agent Record

### Agent Model Used

Claude Fable 5 (story creation, 2026-07-03).

### Debug Log References

### Completion Notes List

- Ultimate context engine analysis completed - comprehensive developer guide created.
- **Ingestion (declarations):** `FieldKind { Price, Fundamentals, Fx }` + `supports(tag, field)` (declared table: twelvedata serves NO fundamentals — 7.4's by-design empty payload would never error-trigger failover) + `min_request_interval(tag)` (twelvedata **7500 ms** — free tier 8 req/min; eodhd **200 ms** courtesy; fake/unknown unpaced) — free functions keyed by the provenance tag so the app's config layer consults them without constructing adapters (+ `Provider` method delegates). **`dependency_digest` verified NOT readable (the tag was only hashed in) → the stored value is now `"{tag}:{sha256}"`** — the FR26 cell-level record is human-readable; pre-6.9 cells hold the bare hex, so their first post-upgrade refresh reads as a dependency change (visible, honest, one-time — documented in place). Digest tests updated + 2 new declaration tests.
- **Config:** three append-only `Option<String>` fields + `is_valid_fallback_provider` (parses, never `none`) + `fallback_provider_or_none(field)` (validated AND capability-filtered — a hand-edited `twelvedata` fundamentals fallback is dropped) + `provider_chain(field)` — `[primary]` + deduped capable fallback; a `None` primary yields an EMPTY chain (the existing `MSG_PROVIDER_NONE` guards own that state — a fallback never resurrects it silently). 3 new tests + the round-trip extended.
- **Worker (`app/src/fetch.rs`):** `ChainMember { provider, api_key }` — keys resolved per member AT ENQUEUE (`resolve_chain` in wiring/fetch.rs; a keyed member without a key is dropped, never a guaranteed-401; chain-empty ⇒ the unchanged `MSG_PROVIDER_NO_KEY` guard). `run_chain` (module-level, headless-tested): members in order, **paced per provider tag** before every request (`pace` → pure `delay_before`); a `Quota` with a waitable `retry_after` (pure `quota_wait`: positive, ≤ **30 s** cap) sleeps and retries that member ONCE; **any error advances** (coverage/quota/key/parse all differ per provider); the LAST error surfaces through the unchanged 3.5 notice mapping. Requests carry chains (`FetchRequest`/`FxRatesRequest`); FX runs the chain PER PAIR (a quota on one pair fails over per pair) with all requests paced through the shared per-tag map — the N-per-ticker batch shape at the enqueue sites is unchanged, the single worker loop paces the whole batch (FR27). `TestKey` stays deliberately single-provider (testing THIS key) but is paced too. `Instant` (monotonic infra timing; ADD15 governs journal facts) — documented. 6 new headless tests (pacing boundaries, quota-wait decisions, quota/not-found failover, honest last error, no-fallback-on-primary-success, single-member ≡ pre-6.9).
- **Recording + notices (FR26):** `FetchOutcome`/`HoldingPriceOutcome` carry `fell_back_to` (a success from a non-first member); `FxRateOutcome` carries `effective` (wire) and **`apply_fx_fetch` stamps each pair's EFFECTIVE member** — never the primary's name on a fallback's data (the request no longer ships a single enqueue-time source; `journal_id` capture unchanged). New `MSG_PROVIDER_FALLBACK` (« Données obtenues via {p} (fournisseur de repli). », MSG 100 → **101**) + `ProviderChoice::display_name()`; surfaced on the study summary, the holdings success path (instead of the silent banner clear) and the FX counts notice.
- **Réglages:** the « Fournisseur de repli » block inside the provider panel (hidden for the `none` primary): three rows — Prix / Fondamentaux / Taux de change — with Aucun repli/EODHD/Twelve Data chips; **the fundamentals row offers NO Twelve Data chip** (declared capability). `on_fallback_provider_selected` validates (`""` clears; wire must parse, never `none`, and must support the field — defensive), persists, re-mirrors; `mirror_fallback_prefs` at startup (main.rs) + on commit, from the VALIDATED accessors (chips, not text fields — the #93 draft pattern deliberately avoided).
- **Gates (post-review):** 728 workspace tests (303 app — +3 config, +8 fetch; ingestion — +2 declarations, digest tests updated), fmt clean, clippy `-D warnings --all-targets --locked` 0, `cargo deny` ok, smoke exit 124. `Cargo.lock`/`deny.toml`/`contract/`/`persistence/`/`core/`/`report/` re-diffed EMPTY (ingestion + app only, exactly as pinned — the NO-contract-change decision held); NO migration, NO new dependency. Posture floors: `@tr` 430 → **442** (+12, documented), MSG 100 → **101**.
- Open-question defaults exercised: failover on key errors = yes; quota cap 30 s / one retry; pacing consts as documented code facts; primary-as-fallback accepted + neutralized by the accessor (dedup).
- Bulk endpoints deliberately NOT wired (scope pin — per-ticker requests + pacing satisfy FR27 at personal scale); no GitHub issue filed (nothing broken to track — a future optimization belongs to a future story if ever needed).
- In-GUI click-through = documented partial (human/AT-SPI, sandbox) — as every 2.1+ story; the headless proof is the fetch/config/ingestion test set.

### File List

- `ingestion/src/fetch.rs` — `FieldKind`/`supports`/`min_request_interval`, the readable `"{tag}:{sha}"` digest + updated/new tests; `ingestion/src/lib.rs` — exports.
- `app/src/config.rs` — 3 fallback fields, validator, `fallback_provider_or_none`/`provider_chain` + 3 tests; `app/src/provider.rs` — `display_name`.
- `app/src/fetch.rs` — `ChainMember`, chain-carrying requests, `fell_back_to`/`effective` outcomes, `run_chain`/`pace`/`delay_before`/`quota_wait`/`QUOTA_WAIT_CAP_SECS` + 6 tests.
- `app/src/wiring/fetch.rs` — `resolve_chain`, the three handler surfaces (fallback notices, per-pair effective FX source), the study enqueue; `app/src/wiring/holdings.rs` — the price-batch enqueue; `app/src/wiring/fx.rs` — the FX enqueue.
- `app/src/state/messages.rs` — `MSG_PROVIDER_FALLBACK` + `provider_fallback_notice` (+ inventory); `app/src/wiring/prefs.rs` — `mirror_fallback_prefs` + the fallback callback; `app/src/main.rs` — startup mirror.
- `app/ui/state.slint` — Prefs fallback props/callback; `app/ui/screens/settings.slint` — the fallback rows; `app/src/posture.rs` — floors 442 / 101 (documented).
