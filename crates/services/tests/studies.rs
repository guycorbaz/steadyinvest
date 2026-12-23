//! E03-REQ-16 to 30 — a study created from a fetch or empty, read as the SSG form with the figures
//! of the server, its price refreshed, and its line on the watchlist. No test reaches EODHD.

mod common;

use common::eodhd::{bars, fundamentals, here};
use common::{PASSWORD, caller, sign_in};
use jiff::SignedDuration;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use steadyinvest_core::golden::GoldenStudy;
use steadyinvest_core::normalize::{RawFinancials, normalize};
use steadyinvest_core::ssg::{JudgmentInputs, MarketObservations};
use steadyinvest_services::{
    AccessLevel, Caller, Clock, OneUpdate, Refusal, Services, StudyRequest, study_json,
};
use steadyinvest_store::Profile;

fn from_fetch(ticker: &str) -> StudyRequest {
    StudyRequest {
        ticker: ticker.to_string(),
        ..Default::default()
    }
}

async fn read(services: &Services, who: &Caller, id: uuid::Uuid) -> Value {
    study_json(&services.study(who, id).await.unwrap())
}

/// E03-REQ-16, 17, 23, 24, 25 — the study uses the facts of the fetch, without a second request,
/// and a second creation opens it.
#[tokio::test]
async fn a_study_from_a_fetch_uses_its_facts_and_opens_once() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    here.services.look_up(&bob, "NESN.SW").await.unwrap();
    let opened = here
        .services
        .create_study(&bob, &from_fetch("nesn.sw"))
        .await
        .unwrap();
    assert!(!opened.existed);
    let again = here
        .services
        .create_study(&here.anna, &from_fetch("NESN.SW"))
        .await
        .unwrap();
    assert_eq!((again.id, again.existed), (opened.id, true));
    let empty = StudyRequest {
        empty: true,
        ..from_fetch("NESN.SW")
    };
    let third = here.services.create_study(&bob, &empty).await.unwrap();
    assert_eq!(third.id, opened.id, "one study for each security");
    assert_eq!(here.services.studies(&bob).await.unwrap().len(), 1);
    assert_eq!(here.eodhd.count("fundamentals"), 1, "creating asks nothing");
    let company = here.services.look_up(&bob, "NESN.SW").await.unwrap();
    assert_eq!(company.study, Some(opened.id));

    let study = read(&here.services, &bob, opened.id).await;
    assert_eq!(study["company_name"], "Example Foods SA");
    assert_eq!(
        (&study["quote_currency"], &study["statement_currency"]),
        (&json!("CHF"), &json!("CHF"))
    );
    assert_eq!(study["state"], "draft");
    assert_eq!(study["created_by"], "Bob");
    let years: Vec<i64> = study["years"]
        .as_array()
        .unwrap()
        .iter()
        .map(|y| y["year"].as_i64().unwrap())
        .collect();
    // The year under way has its prices only.
    assert_eq!(years, [2023, 2024, 2026]);
    assert_eq!(study["years"][2]["cells"]["sales"], Value::Null);
    let sales = &study["years"][1]["cells"]["sales"];
    assert_eq!(sales["value"], "9500");
    assert_eq!(sales["exact"], "9500");
    assert_eq!(sales["source"], "provider");
    assert_eq!(sales["author"], "Bob");
    assert_eq!(sales["at"], here.clock.now().to_string());
    assert_eq!(sales["earlier"], json!([]));
    assert_eq!(study["years"][1]["cells"]["eps"]["value"], "9.00");
    assert_eq!(study["price"]["value"], "84.50");
    assert_eq!(study["price"]["date"], "2026-12-17");
    // The revision names the facts it uses: seven kinds for two years, less the missing ones.
    let view = here.services.study(&bob, opened.id).await.unwrap();
    let used = view.stored.used.len();
    let cells: usize = view
        .years
        .iter()
        .map(|y| y.cells.iter().filter(|(_, c)| c.is_some()).count())
        .sum();
    assert_eq!(used, cells);
    assert!(used >= 10, "{used}");
    assert!(view.outputs.is_some());
    assert!(
        !study["figures"]["s3"]["rows"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    here.db.remove().await;
}

/// E03-REQ-200, 204 — « Créer l'étude » on a watchlist row: the study comes from the facts that the
/// fetch stored, with no request to EODHD, and the row then links to it; a second member's click
/// a moment later opens the same study and says that it existed.
#[tokio::test]
async fn a_study_from_a_watchlist_row_asks_the_provider_nothing() {
    let here = here().await.with_key().await;
    let ben = here.member("Ben", AccessLevel::Studies).await;
    here.services.look_up(&ben, "NESN.SW").await.unwrap();
    here.services.follow(&ben, "NESN.SW").await.unwrap();
    let row = |lines: &[steadyinvest_store::WatchLine]| {
        lines
            .iter()
            .find(|l| l.symbol == "NESN.SW")
            .cloned()
            .unwrap()
    };
    let before = row(&here.services.watchlist(&ben).await.unwrap());
    assert!(before.profile.is_some() && before.study.is_none());
    let requests = here.eodhd.seen().len();

    let opened = here
        .services
        .create_study(&ben, &from_fetch(&before.symbol))
        .await
        .unwrap();
    assert!(!opened.existed);
    assert_eq!(here.eodhd.seen().len(), requests, "no request to EODHD");
    let view = here.services.study(&ben, opened.id).await.unwrap();
    assert!(!view.stored.used.is_empty(), "built from the stored facts");
    let after = row(&here.services.watchlist(&ben).await.unwrap());
    assert_eq!(after.study, Some(opened.id));

    let again = here
        .services
        .create_study(&here.anna, &from_fetch("NESN.SW"))
        .await
        .unwrap();
    assert_eq!((again.id, again.existed), (opened.id, true));
    assert_eq!(here.eodhd.seen().len(), requests);
    assert_eq!(here.services.studies(&ben).await.unwrap().len(), 1);
    here.db.remove().await;
}

/// E03-REQ-18 — a fetch without dividends still makes a study; each missing cell is marked.
#[tokio::test]
async fn a_partial_fetch_marks_the_missing_cells() {
    let here = here().await.with_key().await;
    let mut partial = fundamentals("Example Partial SA", "CHF", "900");
    partial["Financials"]
        .as_object_mut()
        .unwrap()
        .remove("Cash_Flow");
    here.eodhd.serve("PART.SW", partial, bars("40"));
    here.services.look_up(&here.anna, "PART.SW").await.unwrap();
    let opened = here
        .services
        .create_study(&here.anna, &from_fetch("PART.SW"))
        .await
        .unwrap();
    let study = read(&here.services, &here.anna, opened.id).await;
    let years = study["years"].as_array().unwrap();
    for year in &years[..2] {
        assert_eq!(year["cells"]["dividend_per_share"], Value::Null, "{year}");
        assert_ne!(year["cells"]["sales"], Value::Null, "{year}");
    }
    here.db.remove().await;
}

/// E03-REQ-19 — an empty study, for figures typed by hand.
#[tokio::test]
async fn an_empty_study_holds_no_fact() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let mut request = StudyRequest {
        ticker: "HAND.SW".to_string(),
        empty: true,
        currency: Some("CH".to_string()),
        company_name: Some("  Example Hand AG ".to_string()),
    };
    assert!(matches!(
        here.services.create_study(&bob, &request).await,
        Err(Refusal::InvalidCurrency)
    ));
    request.currency = None;
    assert!(matches!(
        here.services.create_study(&bob, &request).await,
        Err(Refusal::InvalidCurrency)
    ));
    request.currency = Some("chf".to_string());
    let opened = here.services.create_study(&bob, &request).await.unwrap();
    let study = read(&here.services, &bob, opened.id).await;
    assert_eq!(study["company_name"], "Example Hand AG");
    assert_eq!(study["quote_currency"], "CHF");
    assert_eq!(study["statement_currency"], Value::Null);
    assert_eq!(study["years"], json!([]));
    assert_eq!(study["price"], Value::Null);
    assert!(
        matches!(
            here.services
                .create_study(&bob, &from_fetch("NONE.SW"))
                .await,
            Err(Refusal::UnknownSecurity)
        ),
        "a study from a fetch needs the fetch"
    );
    here.db.remove().await;
}

/// AD-11 — a venue that quotes in hundredths: without a fetch, the unit of a close is unknown,
/// so the price of an empty study there is not asked, and the cause says so (E04-REQ-106).
#[tokio::test]
async fn a_price_in_hundredths_needs_a_fetch_first() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let request = StudyRequest {
        ticker: "VOD.LSE".to_string(),
        empty: true,
        currency: Some("GBP".to_string()),
        company_name: None,
    };
    let opened = here.services.create_study(&bob, &request).await.unwrap();
    here.eodhd.serve_splits("VOD.LSE", &[]);
    let refreshed = here.services.refresh_price(&bob, opened.id).await.unwrap();
    assert_eq!(
        refreshed,
        OneUpdate::Failed {
            splits: false,
            cause: "no_unit".to_string()
        }
    );
    let paths: Vec<_> = here.eodhd.seen().into_iter().map(|s| s.path).collect();
    // The rate of its currency is asked all the same (E04-REQ-53).
    assert_eq!(
        paths,
        ["splits/VOD.LSE", "eod/GBPCHF.FOREX"],
        "no price is asked"
    );

    // Once a fetch described it, a line quoted in the major unit is refreshed.
    let mut company = fundamentals("Example Dollar Line", "USD", "900");
    company["General"]["CurrencyCode"] = json!("USD");
    here.eodhd.serve("USDL.LSE", company, bars("84.50"));
    here.services.look_up(&bob, "USDL.LSE").await.unwrap();
    let request = from_fetch("USDL.LSE");
    let study = here.services.create_study(&bob, &request).await.unwrap().id;
    let refreshed = here.services.refresh_price(&bob, study).await.unwrap();
    assert_eq!(refreshed, OneUpdate::Done);
    let shown = read(&here.services, &bob, study).await;
    assert_eq!(shown["price"]["value"], "84.50");
    here.db.remove().await;
}

/// E03-REQ-25, 26 — a new fetch keeps the facts the study uses; price and trailing EPS follow.
#[tokio::test]
async fn a_new_fetch_keeps_the_facts_of_the_study_and_the_price_follows() {
    let here = here().await.with_key().await;
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    let opened = here
        .services
        .create_study(&here.anna, &from_fetch("NESN.SW"))
        .await
        .unwrap();
    let before = read(&here.services, &here.anna, opened.id).await;
    let mut changed = fundamentals("Example Foods SA", "CHF", "1000");
    changed["Financials"]["Income_Statement"]["yearly"]["2024-12-31"]["totalRevenue"] =
        json!("9900");
    let mut later = bars("84.50");
    later
        .as_array_mut()
        .unwrap()
        .push(json!({ "date": "2026-12-18", "high": "88", "low": "85", "close": "87.25" }));
    here.eodhd.serve("NESN.SW", changed, later);
    here.clock.advance(SignedDuration::from_hours(24));
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    let facts = here.services.facts(&here.anna, "NESN.SW").await.unwrap();
    assert!(
        facts
            .iter()
            .any(|f| f.kind == "sales" && f.period == "2024" && f.revision == 2),
        "the new figure is stored"
    );
    let after = read(&here.services, &here.anna, opened.id).await;
    assert_eq!(after["years"], before["years"], "the study keeps its facts");
    assert_eq!(after["years"][1]["cells"]["sales"]["value"], "9500");
    assert_eq!(after["price"]["value"], "87.25");
    assert_eq!(after["price"]["date"], "2026-12-18");
    here.db.remove().await;
}

/// E03-REQ-24 — a cell gives its earlier revisions: value, author and date.
#[tokio::test]
async fn a_cell_lists_its_earlier_revisions() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    let first_at = here.clock.now();
    let mut changed = fundamentals("Example Foods SA", "CHF", "1000");
    changed["Financials"]["Income_Statement"]["yearly"]["2024-12-31"]["totalRevenue"] =
        json!("9900");
    here.eodhd.serve("NESN.SW", changed, bars("84.50"));
    here.clock.advance(SignedDuration::from_hours(24));
    here.services.look_up(&bob, "NESN.SW").await.unwrap();
    let opened = here
        .services
        .create_study(&bob, &from_fetch("NESN.SW"))
        .await
        .unwrap();
    let study = read(&here.services, &bob, opened.id).await;
    let sales = &study["years"][1]["cells"]["sales"];
    assert_eq!(
        (&sales["value"], &sales["revision"], &sales["author"]),
        (&json!("9900"), &json!(2), &json!("Bob"))
    );
    assert_eq!(
        sales["earlier"],
        json!([{ "value": "9500", "currency": "CHF", "at": first_at.to_string(),
            "author": "Anna", "revision": 1 }])
    );
    here.db.remove().await;
}

/// E03-REQ-27, E04-REQ-105 — "Refresh price" is the run of kind "one" of the study's security: the
/// split feed, then the price, with the pause of a run, and the study shows the new price.
#[tokio::test]
async fn refreshing_the_price_asks_for_the_splits_then_the_price() {
    let here = here().await.with_key().await;
    let reader = here.member("Rita", AccessLevel::ReadOnly).await;
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    let opened = here
        .services
        .create_study(&here.anna, &from_fetch("NESN.SW"))
        .await
        .unwrap();
    assert!(matches!(
        here.services.refresh_price(&reader, opened.id).await,
        Err(Refusal::NotAllowed)
    ));
    let mut later = bars("84.50");
    later
        .as_array_mut()
        .unwrap()
        .push(json!({ "date": "2027-03-12", "high": "91", "low": "89", "close": "90.10" }));
    here.eodhd.serve(
        "NESN.SW",
        fundamentals("Example Foods SA", "CHF", "900"),
        later,
    );
    let seen = here.eodhd.seen().len();
    let refreshed = here.services.refresh_price(&here.anna, opened.id).await;
    assert_eq!(refreshed.unwrap(), OneUpdate::Done);
    let requests = &here.eodhd.seen()[seen..];
    let paths: Vec<_> = requests.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(paths, ["splits/NESN.SW", "eod/NESN.SW"]);
    let pause = requests[1].started - requests[0].ended;
    assert!(
        pause >= std::time::Duration::from_secs(5),
        "the pause of a run"
    );
    let run = here.services.update_state(&here.anna).await.unwrap().runs;
    assert_eq!((run[0].kind.as_str(), run[0].updated), ("one", 1));
    let study = read(&here.services, &reader, opened.id).await;
    assert_eq!(study["price"]["value"], "90.10");
    assert_eq!(study["price"]["date"], "2027-03-12");
    assert_eq!(study["price"]["author"], Value::Null, "brought by the run");
    assert_eq!(
        study["revision"]["number"], 1,
        "the study itself does not change"
    );
    here.db.remove().await;
}

/// E03-REQ-30 — a security quoted in GBP with statements in USD names both currencies.
#[tokio::test]
async fn the_header_names_both_currencies() {
    let here = here().await.with_key().await;
    let mut dollars = fundamentals("Example Pound plc", "USD", "900");
    dollars["General"]["CurrencyCode"] = json!("GBP");
    dollars["General"]["Exchange"] = json!("LSE");
    here.eodhd.serve("POUND.LSE", dollars, bars("12"));
    here.services
        .look_up(&here.anna, "POUND.LSE")
        .await
        .unwrap();
    let opened = here
        .services
        .create_study(&here.anna, &from_fetch("POUND.LSE"))
        .await
        .unwrap();
    let study = read(&here.services, &here.anna, opened.id).await;
    assert_eq!(study["quote_currency"], "GBP");
    assert_eq!(study["statement_currency"], "USD");
    here.db.remove().await;
}

/// E03-REQ-22, E03-REQ-12, E03-REQ-15, Done when — fold state per member, the studied security on
/// the watchlist, its removal there, and a restart that keeps all.
#[tokio::test]
async fn a_study_survives_a_restart_and_its_watchlist_line_goes_without_touching_it() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    here.services.look_up(&bob, "NESN.SW").await.unwrap();
    let opened = here
        .services
        .create_study(&bob, &from_fetch("NESN.SW"))
        .await
        .unwrap();
    here.services.fold(&bob, opened.id, 3, true).await.unwrap();
    assert!(matches!(
        here.services.fold(&bob, opened.id, 6, true).await,
        Err(Refusal::UnknownSection)
    ));
    let lines = here.services.watchlist(&bob).await.unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].study, Some(opened.id));
    let before = read(&here.services, &bob, opened.id).await;
    assert_eq!(before["folded"], json!([3]));
    assert_eq!(
        read(&here.services, &here.anna, opened.id).await["folded"],
        json!([])
    );

    here.services.stop_following(&bob, "NESN.SW").await.unwrap();
    assert!(here.services.watchlist(&bob).await.unwrap().is_empty());
    let history = here
        .services
        .watchlist_history(&bob, "NESN.SW")
        .await
        .unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(
        (history[0].0.as_str(), history[0].1.as_str()),
        ("Bob", "remove")
    );

    // A full start, as a new server makes it: the role gets a new password, so only this store
    // is used from here on.
    let restarted = here.db.store().await;
    let services = Services::new(
        restarted.clone(),
        here.clock.clone(),
        here.db.private_folder.clone(),
        &here.eodhd.address,
    )
    .unwrap();
    let bob = caller(
        &services,
        &sign_in(&services, "Bob", PASSWORD).await.unwrap(),
    )
    .await;
    assert_eq!(read(&services, &bob, opened.id).await, before);
    here.db.remove().await;
}

/// E03-REQ-12 — a security removed from the watchlist, then studied by another member: listed
/// again, under the creator of the study and its date, never under the removal.
#[tokio::test]
async fn a_study_after_a_removal_lists_the_security_under_its_creator() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    here.services.look_up(&bob, "NESN.SW").await.unwrap();
    here.services.follow(&bob, "NESN.SW").await.unwrap();
    here.clock.advance(SignedDuration::from_hours(1));
    here.services.stop_following(&bob, "NESN.SW").await.unwrap();
    assert!(here.services.watchlist(&bob).await.unwrap().is_empty());
    here.clock.advance(SignedDuration::from_hours(1));
    let created_at = here.clock.now();
    let opened = here
        .services
        .create_study(&here.anna, &from_fetch("NESN.SW"))
        .await
        .unwrap();
    let lines = here.services.watchlist(&bob).await.unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(
        (
            lines[0].followed_by.as_str(),
            lines[0].followed_at,
            lines[0].study
        ),
        ("Anna", created_at, Some(opened.id))
    );
    here.db.remove().await;
}

/// E03-REQ-28 — every golden case loaded as a study: the server's figures are the engine's.
/// Studies carry no quarterly figures yet, so only the two quarterly changes are left out.
#[tokio::test]
async fn every_golden_case_loaded_as_a_study_gives_the_engine_figures() {
    let here = here().await;
    let store = here.db.shared_store().await;
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/golden");
    let mut files: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    assert!(files.len() >= 11, "{files:?}");
    let anna = here.anna.member();
    let anna_id = anna.id;
    for (n, file) in files.iter().enumerate() {
        let text = std::fs::read_to_string(file).unwrap();
        let golden: GoldenStudy = serde_json::from_str(&text).unwrap();
        let raw: Value = serde_json::from_str(&text).unwrap();
        let symbol = format!("GOLD{n}.US");
        let (currency, facts) = common::golden_facts(&golden);
        let profile = Profile {
            name: Some(golden.meta.id.clone()),
            exchange: Some("US".to_string()),
            quote_currency: currency.clone(),
            statement_currency: Some(currency),
            provider: "eodhd".to_string(),
            listing_subunit: None,
        };
        let now = here.clock.now();
        store
            .record_fetch(&symbol, &profile, &facts, None, now)
            .await
            .unwrap();
        let opened = here
            .services
            .create_study(&here.anna, &from_fetch(&symbol))
            .await
            .unwrap();
        // The judgments of the case, as the entry of judgments will store them.
        let judgment = raw["input"]["judgment"].to_string();
        store
            .add_study_revision(opened.id, "judgment", &judgment, None, anna_id, now)
            .await
            .unwrap()
            .unwrap();
        let view = here.services.study(&here.anna, opened.id).await.unwrap();
        let mut server = view.outputs.clone().expect("figures");

        let canonical = normalize(RawFinancials::from(&golden.input)).unwrap();
        let engine = steadyinvest_core::compute(
            &canonical,
            &JudgmentInputs::from(&golden.input.judgment),
            &MarketObservations::from(&golden.input),
        );
        server.growth.quarterly_sales_change_pct = engine.growth.quarterly_sales_change_pct;
        server.growth.quarterly_eps_change_pct = engine.growth.quarterly_eps_change_pct;
        // E01-REQ-26 — the stored trailing EPS names the end of its period; the fixture does not.
        if let Ok(start) = server.growth.eps_start.as_mut()
            && start.period_end.is_some()
        {
            assert_eq!(start.period_end.as_deref(), Some("2026-12-31"));
            start.period_end = None;
        }
        // E01-REQ-32 — the stored trailing EPS comes without trailing sales, not collected, which
        // the server says; the fixture has no trailing sales at all.
        if let Ok(start) = server.growth.sales_start.as_mut()
            && start.fallback == Some(steadyinvest_core::ssg::StartFallback::TtmSalesNotCollected)
        {
            start.fallback = Some(steadyinvest_core::ssg::StartFallback::NoTtm);
        }
        assert_eq!(server, engine, "{}", golden.meta.id);
        // And the engine still gives the golden figures.
        let report = steadyinvest_core::golden::check(&golden);
        assert!(report.passed, "{report:?}");
        // The form shows what the engine gives, rounded for display only.
        let form = study_json(&view);
        if let Some(high) = engine.risk_reward.forecast_high {
            let shown =
                Decimal::from_str_exact(form["figures"]["s4"]["forecast_high"].as_str().unwrap())
                    .unwrap();
            assert!(
                (shown - high).abs() <= Decimal::new(5, 3),
                "{}",
                golden.meta.id
            );
        }
    }
    here.db.remove().await;
}
