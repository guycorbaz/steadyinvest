//! E03-REQ-123 to 143 — a study shows and calculates on the last ten fiscal years, trusts its
//! figures and asks only about suspicious ones; a figure typed by hand is listed with its author.
//! The studies are constructed: typed by hand on empty studies of tickers that do not exist
//! (`LONG.SW`, `GAP.SW`, `RIGHTS.SW`); no test reaches EODHD.

mod common;

use common::eodhd::{Here, here};
use serde_json::{Value, json};
use steadyinvest_services::{
    AccessLevel, Blocker, Caller, Entry, LockTaken, Refusal, StudyRequest, StudyView, blockers,
    study_json,
};
use uuid::Uuid;

async fn hand(here: &Here, who: &Caller, ticker: &str) -> Uuid {
    let request = StudyRequest {
        ticker: ticker.to_string(),
        empty: true,
        currency: Some("CHF".to_string()),
        company_name: None,
    };
    here.services.create_study(who, &request).await.unwrap().id
}

fn figure(figure: &str, year: i32, value: &str) -> Entry {
    Entry::Figure {
        figure: figure.to_string(),
        year,
        value: Some(value.to_string()),
    }
}

async fn enter(
    here: &Here,
    who: &Caller,
    id: Uuid,
    lock: &mut LockTaken,
    entry: Entry,
) -> StudyView {
    let view = here
        .services
        .enter(who, id, lock.token, lock.version, &entry)
        .await
        .unwrap();
    lock.version = view.stored.revision.number;
    view
}

fn years(study: &Value) -> Vec<i64> {
    study["years"]
        .as_array()
        .unwrap()
        .iter()
        .map(|y| y["year"].as_i64().unwrap())
        .collect()
}

/// Prices only from 1990 to 1993, sales and EPS from 2000 to 2013, a steady 5 % a year: the window
/// is 2004–2013, nothing before it shows, the older facts stay pinned, and a figure to review in
/// 2001 blocks nothing.
#[tokio::test]
async fn a_study_shows_and_calculates_on_the_last_ten_fiscal_years() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "LONG.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    for year in 1990..=1993 {
        enter(&here, &bob, id, &mut lock, figure("high_price", year, "20")).await;
        enter(&here, &bob, id, &mut lock, figure("low_price", year, "10")).await;
    }
    let mut value = 100.0_f64;
    for year in 2000..=2013 {
        let sales = format!("{value:.2}");
        let eps = format!("{:.4}", value / 25.0);
        let high = format!("{:.2}", value / 25.0 * 20.0);
        let low = format!("{:.2}", value / 25.0 * 10.0);
        for (kind, v) in [
            ("sales", &sales),
            ("eps", &eps),
            ("high_price", &high),
            ("low_price", &low),
        ] {
            enter(&here, &bob, id, &mut lock, figure(kind, year, v)).await;
        }
        value *= 1.05;
    }
    // E03-REQ-142 — a figure set to review on purpose, outside the window.
    let check = Entry::Check {
        figure: "eps".to_string(),
        year: 2001,
        checked: false,
    };
    let view = enter(&here, &bob, id, &mut lock, check).await;
    let study = study_json(&view);
    // E03-REQ-123, 124 — the last ten fiscal years, none before.
    assert_eq!(years(&study), (2004..=2013).collect::<Vec<_>>());
    let series: Vec<i64> = study["chart"]["series"]
        .as_array()
        .unwrap()
        .iter()
        .map(|y| y["year"].as_i64().unwrap())
        .collect();
    assert_eq!(series, (2004..=2013).collect::<Vec<_>>());
    // E03-REQ-127 — the line is fitted on the window; nothing older blocks.
    assert_eq!(study["figures"]["s1"]["eps_line"]["first"], 2004);
    assert!(
        blockers(&view)
            .iter()
            .all(|b| !matches!(b, Blocker::ToReview { .. } | Blocker::Suspicious { .. })),
        "{:?}",
        blockers(&view)
    );
    // E03-REQ-128 — the typed figures are trusted: no suspicious figure, none listed.
    assert_eq!(study["suspicious"], json!([]));
    // E03-REQ-126 — every fact stays pinned: 4 × 2 + 14 × 4 figures.
    assert_eq!(view.stored.used.len(), 64);
    // E03-REQ-141 — the typed figures of the window, with their author; those typed before it
    // (prices 1990–1993, figures 2000–2003) are listed first, as not used (review pass 2).
    let typed = study["typed"].as_array().unwrap();
    assert_eq!(typed.len(), 64);
    let outside = typed.iter().filter(|t| t["outside"] == true).count();
    assert_eq!(outside, 4 * 2 + 4 * 4);
    assert_eq!(
        (&typed[0]["figure"], &typed[0]["year"]),
        (&json!("high_price"), &json!(1990))
    );
    let first_inside = &typed[outside];
    assert_eq!(first_inside["figure"], "sales");
    assert_eq!(first_inside["year"], 2004);
    assert_eq!(first_inside["author"], "Bob");
    assert_eq!(first_inside["outside"], false);
    assert_eq!(study["first_year"], 2004);

    // Review pass 2 — a figure typed before the ten years is refused, nothing written; a later
    // year moves the window.
    for kind in ["sales", "high_price"] {
        let refused = here
            .services
            .enter(&bob, id, lock.token, lock.version, &figure(kind, 2003, "1"))
            .await;
        assert!(matches!(refused, Err(Refusal::OutsideWindow)), "{kind}");
    }
    let unchanged = here.services.study(&bob, id).await.unwrap();
    assert_eq!(unchanged.stored.revision.number, lock.version);
    let later = enter(&here, &bob, id, &mut lock, figure("sales", 2014, "200")).await;
    assert_eq!(
        years(&study_json(&later)),
        (2005..=2014).collect::<Vec<_>>()
    );
    here.db.remove().await;
}

/// E03-REQ-125, 129, 136 — a year without any figure inside the series is a row of missing
/// figures and a gap; its sales and EPS are suspicious until the year is excluded. E03-REQ-185 —
/// a typed high below the low and a typed jump count as checked: not flagged. A typed figure says
/// which EODHD value it replaces (none here).
#[tokio::test]
async fn a_gap_and_implausible_figures_are_suspicious_until_answered() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "GAP.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    let rows = [
        (2019, "100", "4", "80", "50"),
        (2020, "105", "4.2", "84", "52"),
        (2022, "110", "8", "40", "60"),
        (2023, "115", "8.4", "100", "60"),
    ];
    for (year, sales, eps, high, low) in rows {
        for (kind, v) in [
            ("sales", sales),
            ("eps", eps),
            ("high_price", high),
            ("low_price", low),
        ] {
            enter(&here, &bob, id, &mut lock, figure(kind, year, v)).await;
        }
    }
    let view = here.services.study(&bob, id).await.unwrap();
    let study = study_json(&view);
    assert_eq!(years(&study), [2019, 2020, 2021, 2022, 2023]);
    assert!(
        study["years"][2]["cells"]
            .as_object()
            .unwrap()
            .values()
            .all(Value::is_null)
    );
    let listed: Vec<(String, i64, String)> = study["suspicious"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["figure"].as_str().unwrap().to_string(),
                s["year"].as_i64().unwrap(),
                s["reason"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let owned = |v: &[(&str, i64, &str)]| -> Vec<(String, i64, String)> {
        v.iter()
            .map(|(f, y, r)| (f.to_string(), *y, r.to_string()))
            .collect()
    };
    assert_eq!(
        listed,
        owned(&[("sales", 2021, "missing"), ("eps", 2021, "missing")])
    );
    assert_eq!(study["suspicious"][0]["before"], 2020);
    assert_eq!(study["suspicious"][0]["after"], 2022);
    assert_eq!(study["years"][3]["cells"]["eps"]["suspicious"], Value::Null);
    assert_eq!(
        study["years"][3]["cells"]["high_price"]["suspicious"],
        Value::Null
    );
    assert_eq!(study["years"][3]["cells"]["eps"]["replaces"], Value::Null);
    let suspicious = |view: &StudyView| {
        blockers(view)
            .into_iter()
            .filter(|b| matches!(b, Blocker::Suspicious { .. }))
            .count()
    };
    assert_eq!(suspicious(&view), 2);
    // E03-REQ-136 — "Exact" on a missing figure excludes the year: both gaps are answered.
    let exclude = Entry::Excluded {
        year: 2021,
        excluded: true,
    };
    enter(&here, &bob, id, &mut lock, exclude).await;
    let view = here.services.study(&bob, id).await.unwrap();
    assert_eq!(suspicious(&view), 0);
    assert_eq!(study_json(&view)["suspicious"], json!([]));
    here.db.remove().await;
}

/// E03-REQ-143 — a read-only member and a studies member without the lock cannot check or
/// correct a figure; nothing is written. Every level reads the typed figures.
#[tokio::test]
async fn only_the_lock_holder_checks_or_corrects_a_figure() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let dora = here.member("Dora", AccessLevel::ReadOnly).await;
    let id = hand(&here, &bob, "RIGHTS.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    enter(&here, &bob, id, &mut lock, figure("eps", 2020, "4")).await;
    enter(&here, &bob, id, &mut lock, figure("eps", 2021, "9")).await;
    let before = here.services.study(&bob, id).await.unwrap();
    let check = Entry::Check {
        figure: "eps".to_string(),
        year: 2021,
        checked: true,
    };
    let correct = figure("eps", 2021, "4.4");
    for entry in [&check, &correct] {
        let refused = here
            .services
            .enter(&dora, id, lock.token, lock.version, entry)
            .await;
        assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
        let refused = here
            .services
            .enter(&carl, id, lock.token, lock.version, entry)
            .await;
        assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    }
    let after = here.services.study(&dora, id).await.unwrap();
    assert_eq!(after.stored.revision.number, before.stored.revision.number);
    assert_eq!(after.stored.tags, before.stored.tags);
    let read = study_json(&after);
    assert_eq!(read["typed"].as_array().unwrap().len(), 2);
    // E03-REQ-185 — the typed jump counts as checked.
    assert_eq!(read["suspicious"], json!([]));
    here.db.remove().await;
}

/// The fundamentals of a constructed company quoted in francs with 100 shares: EPS 4, 4.4, 4.8,
/// then 10 in 2024 (+108.3 %, flagged), then 5.3 in 2025.
fn jumping_company() -> Value {
    let years = [
        ("2021-12-31", "1000", "400"),
        ("2022-12-31", "1100", "440"),
        ("2023-12-31", "1210", "480"),
        ("2024-12-31", "1330", "1000"),
        ("2025-12-31", "1460", "530"),
    ];
    let mut income = serde_json::Map::new();
    let mut balance = serde_json::Map::new();
    for (end, sales, net) in years {
        income.insert(
            end.to_string(),
            json!({ "date": end, "currency_symbol": "CHF", "totalRevenue": sales,
                "incomeBeforeTax": "1200", "netIncome": net }),
        );
        balance.insert(
            end.to_string(),
            json!({ "date": end, "currency_symbol": "CHF",
                "totalStockholderEquity": "5000", "commonStockSharesOutstanding": "100" }),
        );
    }
    json!({
        "General": { "Code": "X", "Name": "Constructed Jump SA", "Exchange": "SW",
            "CurrencyCode": "CHF" },
        "Financials": {
            "Income_Statement": { "yearly": income },
            "Balance_Sheet": { "yearly": balance },
        }
    })
}

/// E03-REQ-185 (owner decision of 2026-12-21) — a suspicious EODHD value blocks the validation
/// until « Exact » or a correction; a corrected value counts as checked even when it still trips
/// the 50 % rule: it no longer blocks, needs no « Exact », and stays marked as typed.
#[tokio::test]
async fn a_typed_value_counts_as_checked_and_a_provider_value_still_blocks() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let bars = json!([
        { "date": "2021-06-15", "high": "80", "low": "50", "close": "70" },
        { "date": "2022-06-15", "high": "90", "low": "55", "close": "80" },
        { "date": "2023-06-15", "high": "95", "low": "60", "close": "85" },
        { "date": "2024-06-15", "high": "100", "low": "65", "close": "90" },
        { "date": "2025-06-15", "high": "110", "low": "70", "close": "100" },
    ]);
    here.eodhd.serve("JUMP.SW", jumping_company(), bars);
    here.services.look_up(&bob, "JUMP.SW").await.unwrap();
    let request = StudyRequest {
        ticker: "JUMP.SW".to_string(),
        ..Default::default()
    };
    let id = here.services.create_study(&bob, &request).await.unwrap().id;
    let suspicious = |view: &StudyView| -> Vec<(&'static str, i32)> {
        blockers(view)
            .into_iter()
            .filter_map(|b| match b {
                Blocker::Suspicious { figure, year } => Some((figure, year)),
                _ => None,
            })
            .collect()
    };
    // The EODHD value blocks, with its reason.
    let view = here.services.study(&bob, id).await.unwrap();
    assert_eq!(suspicious(&view), [("eps", 2024)]);
    let study = study_json(&view);
    let eps_2024 = study["years"]
        .as_array()
        .unwrap()
        .iter()
        .find(|y| y["year"] == 2024)
        .unwrap()["cells"]["eps"]
        .clone();
    assert_eq!(eps_2024["suspicious"]["reason"], "change");
    assert_eq!(eps_2024["suspicious"]["from"], 2023);
    assert_eq!(eps_2024["suspicious"]["change"], "108.3");
    assert_eq!(study["suspicious"].as_array().unwrap().len(), 1);

    // « Correct » with 9: still +87.5 % from 4.8, yet checked by its author.
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    let view = enter(&here, &bob, id, &mut lock, figure("eps", 2024, "9")).await;
    assert_eq!(suspicious(&view), []);
    let study = study_json(&view);
    assert_eq!(study["suspicious"], json!([]));
    assert_eq!(
        study["typed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (t["figure"].as_str().unwrap(), t["year"].as_i64().unwrap()))
            .collect::<Vec<_>>(),
        [("eps", 2024)]
    );
    // The engine reads it as checked: no open gate on it.
    use steadyinvest_core::verdict::GatedInput;
    assert!(
        !view.open_gates.iter().any(|g| g.input
            == GatedInput::YearField {
                year: 2024,
                field: "eps"
            }),
        "{:?}",
        view.open_gates
    );
    here.db.remove().await;
}
