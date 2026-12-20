//! The closes of a run, as traded (E04-REQ-04, AD-11).
//!
//! `eodhd-eod-split-constructed.json` is CONSTRUCTED: the shape is the documented one of `/eod`,
//! the closes are the public ones of Apple around its 4:1 split of 2020-08-31, the adjusted ones
//! are rounded inventions. No recorded answer of EODHD around a split is in this repository yet.

use jiff::civil::date;
use rust_decimal::Decimal;
use serde_json::json;
use steadyinvest_ingestion::adapters::eodhd::eod_closes;
use steadyinvest_ingestion::{ProviderError, SessionClose};

#[test]
fn a_close_before_a_split_stays_as_it_was_traded() {
    let body = include_str!("fixtures/eodhd-eod-split-constructed.json");
    let closes = eod_closes(&serde_json::from_str(body).unwrap()).unwrap();
    let expected = [
        (date(2020, 8, 27), "500.04"),
        (date(2020, 8, 28), "499.23"),
        (date(2020, 8, 31), "129.04"),
        (date(2020, 9, 1), "134.18"),
    ]
    .map(|(session, close)| SessionClose {
        session,
        close: Decimal::from_str_exact(close).unwrap(),
    });
    assert_eq!(closes, expected);
}

#[test]
fn sessions_come_oldest_first_and_a_bar_without_a_close_is_absent() {
    let closes = eod_closes(&json!([
        { "date": "2026-12-18", "close": "85.10" },
        { "date": "2026-12-16", "close": null },
        { "date": "2026-12-15", "close": 0 },
        { "date": "2026-12-17", "close": 84.5 },
    ]))
    .unwrap();
    let found: Vec<_> = closes
        .iter()
        .map(|c| format!("{} {}", c.session, c.close))
        .collect();
    assert_eq!(found, ["2026-12-17 84.5", "2026-12-18 85.10"]);
    assert!(eod_closes(&json!([])).unwrap().is_empty());
    for unreadable in [json!({ "error": "x" }), json!([{ "day": "2026-12-17" }])] {
        assert!(matches!(
            eod_closes(&unreadable),
            Err(ProviderError::Parse { .. })
        ));
    }
}
