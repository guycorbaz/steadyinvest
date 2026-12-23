//! steadyinvest-contract — versioned serde data contract.
//!
//! The single shared vocabulary across `core`, `ingestion`, `report` and the
//! future web server. It is decoupled from storage and transport (serde / rust_decimal /
//! uuid only — no I/O).
//!
//! Conventions (binding — see `architecture.md` Format Patterns): serde JSON with `snake_case`
//! fields; new fields use `#[serde(default)]`; journal types do NOT use `deny_unknown_fields`
//! (forward-compatibility); money is exact [`Money`] serialized as a string; timestamps are RFC3339
//! UTC strings; tri-state review is an enum, never `0/1/2`.
//!
//! **Forward-compatibility policy.** New *fields* are tolerated in both directions (`#[serde(default)]`
//! together with no `deny_unknown_fields`). New *enum variants* are NOT silently tolerated: adding a
//! variant to any contract enum is a `schema_version` bump, and an older build encountering an unknown
//! enum value will fail to deserialize **on purpose** (fail-loud — an unknown `Source`/`Review` is a
//! data-correctness problem, not something to silently coerce to a fallback). Hence no
//! `non_exhaustive` / `serde(other)` on the domain enums.

pub mod ai;
pub mod cell;
pub mod draft;
pub mod draftable;
pub mod export;
pub mod facts;
pub mod frozen;
pub mod money;
pub mod provenance;
pub mod study;
pub mod text;
pub mod versioning;

// Portfolio / FX types arrive with their epics (Epic 4/6 portfolio & FX).

pub use ai::{AiOrigin, DraftOrigin};
pub use cell::{Cell, Coverage, Freshness, PendingProvider, Review, Source};
pub use draft::{
    DRAFT_PAYLOAD_VERSION, DraftKind, DraftPayload, DraftStatus, DraftTarget, UnknownDraftValue,
};
pub use draftable::{
    DraftField, DraftFieldKind, DraftUnit, DraftValue, DraftValueProblem, FINGERPRINT_VERSION,
    MAX_PROPOSAL_ABS, MAX_PROPOSAL_DECIMALS, draft_fingerprint, option_name,
};
pub use export::{ImportError, StudyExport, from_export_json, sha256_hex, to_export_json};
pub use facts::{MarketFacts, PriceFact, PriceOrigin, TrailingEpsFact};
pub use frozen::{
    FrozenCriterion, FrozenUpsideDownside, FrozenVerdict, FrozenZone, FrozenZoneBounds,
};
pub use money::Money;
pub use provenance::{Provenance, Timestamp};
pub use study::{
    AiPlaced, ForecastLowOption, Judgment, Note, ProjectionStart, RecordedStart, StartFallback,
    Study, TrailingSales, YearData,
};
pub use text::is_blank;
pub use versioning::SCHEMA_VERSION;
