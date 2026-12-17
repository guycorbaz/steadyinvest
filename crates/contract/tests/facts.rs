//! Market facts stay outside the judgments (E01-REQ-02) and describe themselves (E01-REQ-03).

use rust_decimal::Decimal;
use steadyinvest_contract::{
    Freshness, Judgment, MarketFacts, Money, PriceFact, PriceOrigin, Source, Timestamp,
    TrailingEpsFact,
};

fn m(s: &str) -> Money {
    Money::from(Decimal::from_str_exact(s).unwrap())
}

/// Novartis: quoted in CHF, accounts in USD.
fn novartis() -> MarketFacts {
    MarketFacts {
        price: Some(PriceFact {
            value: m("104.52"),
            currency: "CHF".to_string(),
            provider: Some("eodhd".to_string()),
            origin: PriceOrigin {
                source: Source::Provider,
                at: Timestamp("2026-12-16T22:00:00Z".to_string()),
                session_date: Some("2026-12-16".to_string()),
                freshness: Freshness::Current,
                aged: false,
            },
        }),
        trailing_eps: Some(TrailingEpsFact {
            value: m("7.40"),
            currency: "USD".to_string(),
            provider: "eodhd".to_string(),
            period_start: "2025-10-01".to_string(),
            period_end: "2026-09-30".to_string(),
            at: Timestamp("2026-12-16T22:00:00Z".to_string()),
        }),
    }
}

#[test]
fn each_fact_states_its_date_or_period_its_currency_and_its_provider() {
    let facts = novartis();
    let json = serde_json::to_value(&facts).unwrap();
    let price = &json["price"];
    assert_eq!(price["value"], "104.52");
    assert_eq!(price["currency"], "CHF");
    assert_eq!(price["provider"], "eodhd");
    assert_eq!(price["origin"]["session_date"], "2026-12-16");
    let eps = &json["trailing_eps"];
    assert_eq!(eps["value"], "7.40");
    assert_eq!(eps["currency"], "USD");
    assert_eq!(eps["provider"], "eodhd");
    assert_eq!(eps["period_start"], "2025-10-01");
    assert_eq!(eps["period_end"], "2026-09-30");
    assert_eq!(serde_json::from_value::<MarketFacts>(json).unwrap(), facts);
}

#[test]
fn a_typed_price_round_trips_without_a_provider() {
    let mut facts = novartis();
    let price = facts.price.as_mut().unwrap();
    price.provider = None;
    price.origin = PriceOrigin {
        source: Source::Manual,
        at: Timestamp("2026-10-01T10:00:00Z".to_string()),
        session_date: None,
        freshness: Freshness::Stale,
        aged: false,
    };
    facts.trailing_eps = None;
    let json = serde_json::to_string(&facts).unwrap();
    assert_eq!(serde_json::from_str::<MarketFacts>(&json).unwrap(), facts);
    assert_eq!(
        serde_json::from_str::<MarketFacts>("{}").unwrap(),
        MarketFacts::default()
    );
}

#[test]
fn a_price_without_an_origin_is_refused() {
    let mut json = serde_json::to_value(novartis()).unwrap();
    json["price"].as_object_mut().unwrap().remove("origin");
    assert!(serde_json::from_value::<MarketFacts>(json).is_err());
}

#[test]
fn the_age_mark_is_never_serialized() {
    let mut facts = novartis();
    facts.price.as_mut().unwrap().origin.aged = true;
    let json = serde_json::to_string(&facts).unwrap();
    assert!(!json.contains("aged"), "{json}");
    let back: MarketFacts = serde_json::from_str(&json).unwrap();
    assert!(!back.price.unwrap().origin.aged);
}

#[test]
fn a_judgment_holds_no_fact_even_read_from_an_old_blob() {
    let old = r#"{"forecast_low_option":"avg_low_pe_times_eps","judged_avg_high_pe":"18",
        "current_price":"227.21","ttm_eps":"7.40","current_price_origin":{"source":"provider",
        "at":"2026-10-01T09:00:00Z","freshness":"current"}}"#;
    let judgment: Judgment = serde_json::from_str(old).unwrap();
    assert_eq!(judgment.judged_avg_high_pe, Some(m("18")));
    let json = serde_json::to_string(&judgment).unwrap();
    for key in ["price", "ttm", "trailing"] {
        assert!(!json.contains(key), "{key} in {json}");
    }
}
