//! Described market facts: the latest price and the trailing EPS of a security.
//!
//! They are **not** part of a [`Study`](crate::Study): the engine receives them beside the stored
//! judgments, so an update of the facts can never touch a judgment. Each fact states what it
//! stands for (a session or a period), its currency and its provider. `contract` only carries the
//! strings — the producing layers validate them (see [`crate::provenance`]).

use crate::cell::{Freshness, Source};
use crate::money::Money;
use crate::provenance::Timestamp;
use serde::{Deserialize, Serialize};

/// The market facts of one security; an absent fact is unknown, never `0`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketFacts {
    /// The latest price — the zone/verdict anchor.
    #[serde(default)]
    pub price: Option<PriceFact>,
    /// The trailing-twelve-months EPS — the current-P/E denominator (spec §3/§9).
    #[serde(default)]
    pub trailing_eps: Option<TrailingEpsFact>,
}

/// The latest price of a security.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceFact {
    /// The price, in `currency`.
    pub value: Money,
    /// ISO-4217-style currency the price is quoted in.
    pub currency: String,
    /// The provider's stable tag (`eodhd`…); `None` for a price typed by a member.
    #[serde(default)]
    pub provider: Option<String>,
    /// Where the price came from and when — always known.
    pub origin: PriceOrigin,
}

/// The earnings per share of the last twelve months.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrailingEpsFact {
    /// The EPS, in `currency`.
    pub value: Money,
    /// ISO-4217-style currency of the accounts, which can differ from the quote's.
    pub currency: String,
    /// The provider's stable tag (`eodhd`…).
    pub provider: String,
    /// First day of the twelve months (`YYYY-MM-DD`).
    pub period_start: String,
    /// Last day of the twelve months (`YYYY-MM-DD`).
    pub period_end: String,
    /// When the fact was obtained (RFC 3339 UTC, the app clock).
    pub at: Timestamp,
}

/// The origin of a price: who gave it, when, and how fresh it is (FR11/FR12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceOrigin {
    /// `Provider` (fetched) or `Manual` (typed by the owner).
    pub source: Source,
    /// When the price was written (RFC 3339 UTC, the app clock).
    pub at: Timestamp,
    /// The provider's trading-session date of the close (`YYYY-MM-DD`), when it supplied one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_date: Option<String>,
    /// `Stale` after a failed refresh (FR23); a successful refresh or a typed price is `Current`.
    pub freshness: Freshness,
    /// The FR23 **age horizon**, applied at read time (owner decision 2026-10-01): `true` when the
    /// price is older than the configured number of trading days on the day it is read
    /// (`report::price_age::apply_price_age`). **Never serialized** — the age depends on today and
    /// on a setting the owner can change, so it is recomputed on every read and can never be
    /// persisted.
    #[serde(skip)]
    pub aged: bool,
}

impl PriceOrigin {
    /// Stale for the verdict and the traceability (FR23): flagged by a failed refresh, or older
    /// than the age horizon on the read that produced this copy.
    pub fn is_stale(&self) -> bool {
        self.freshness == Freshness::Stale || self.aged
    }
}
