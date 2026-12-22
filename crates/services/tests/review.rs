//! E04-REQ-72 to 83 — a member reviews the new data line by line: applies or declines each waiting
//! value, then confirms or changes each judgment that the verdict uses; until then the verdict
//! stays on the facts accepted before. Every answer is constructed in this file in the shape of
//! EODHD's `/fundamentals`, `/eod` and `/splits`, for companies that do not exist (REVW.SW, LOCK.SW,
//! HAND.SW); no test reaches EODHD.

mod common;

use common::eodhd::{Here, here};
use serde_json::{Value, json};
use steadyinvest_services::{
    AccessLevel, Blocker, Caller, Entry, HistoryItem, LockTaken, Refusal, StudyRequest, StudyState,
    StudyView, blockers, study_json,
};
use uuid::Uuid;

/// One fiscal year of a constructed company: its end, sales and net profit, in francs.
type Year<'a> = (&'a str, &'a str, &'a str);

/// The fundamentals of a constructed company quoted in francs, with 100 shares.
fn company(years: &[Year]) -> Value {
    let mut income = serde_json::Map::new();
    let mut balance = serde_json::Map::new();
    let mut cash = serde_json::Map::new();
    for (end, sales, net) in years {
        income.insert(
            end.to_string(),
            json!({ "date": end, "filing_date": end, "currency_symbol": "CHF",
                "totalRevenue": sales, "incomeBeforeTax": "1200", "netIncome": net }),
        );
        balance.insert(
            end.to_string(),
            json!({ "date": end, "currency_symbol": "CHF",
                "totalStockholderEquity": "5000", "commonStockSharesOutstanding": "100" }),
        );
        cash.insert(
            end.to_string(),
            json!({ "date": end, "dividendsPaid": "-300" }),
        );
    }
    json!({
        "General": { "Code": "X", "Name": "Constructed Review SA", "Exchange": "SW",
            "CurrencyCode": "CHF" },
        "Financials": {
            "Income_Statement": { "yearly": income },
            "Balance_Sheet": { "yearly": balance },
            "Cash_Flow": { "yearly": cash },
        }
    })
}

/// Five years 2021 to 2025.
const FIVE: [Year; 5] = [
    ("2021-12-31", "1000", "400"),
    ("2022-12-31", "1100", "440"),
    ("2023-12-31", "1210", "480"),
    ("2024-12-31", "1330", "530"),
    ("2025-12-31", "1460", "580"),
];

/// The same company later: 2026 published, the earnings of 2024 restated (EPS 5.3 → 5.2).
fn with_2026() -> Vec<Year<'static>> {
    let mut years = FIVE.to_vec();
    years[3] = ("2024-12-31", "1330", "520");
    years.push(("2026-12-31", "1600", "640"));
    years
}

/// Later again: the earnings of 2024 restated once more (EPS 5.2 → 5.1).
fn restated_again() -> Vec<Year<'static>> {
    let mut years = with_2026();
    years[3] = ("2024-12-31", "1330", "510");
    years
}

/// A bar in each year from 2021, the last one two days before the set clock (14.03.2027).
fn yearly_bars() -> Value {
    json!([
        { "date": "2021-06-15", "high": "80", "low": "50", "close": "70" },
        { "date": "2022-06-15", "high": "90", "low": "55", "close": "80" },
        { "date": "2023-06-15", "high": "95", "low": "60", "close": "85" },
        { "date": "2024-06-15", "high": "100", "low": "65", "close": "90" },
        { "date": "2025-06-15", "high": "110", "low": "70", "close": "100" },
        { "date": "2026-06-15", "high": "115", "low": "75", "close": "105" },
        { "date": "2027-03-12", "high": "106", "low": "104", "close": "105" },
    ])
}

/// A fetched, followed security and its study.
async fn study(here: &Here, who: &Caller, ticker: &str) -> Uuid {
    here.eodhd.serve(ticker, company(&FIVE), yearly_bars());
    here.services.look_up(who, ticker).await.unwrap();
    here.services.follow(who, ticker).await.unwrap();
    let request = StudyRequest {
        ticker: ticker.to_string(),
        ..Default::default()
    };
    here.services.create_study(who, &request).await.unwrap().id
}

/// A run with the statements at every run brings 2026 and the restated 2024.
async fn results_arrive(here: &Here, ticker: &str) {
    here.eodhd
        .serve(ticker, company(&with_2026()), yearly_bars());
    here.services
        .save_statement_frequency(&here.anna, true)
        .await
        .unwrap();
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
}

/// An entry under the lock, which moves the version on.
async fn enter(
    here: &Here,
    who: &Caller,
    id: Uuid,
    lock: &mut LockTaken,
    entry: Entry,
) -> Result<StudyView, Refusal> {
    let view = here
        .services
        .enter(who, id, lock.token, lock.version, &entry)
        .await?;
    lock.version = view.stored.revision.number;
    Ok(view)
}

/// Check every figure that blocks.
async fn check_all(here: &Here, who: &Caller, id: Uuid, lock: &mut LockTaken, view: StudyView) {
    for blocker in blockers(&view) {
        if let Blocker::Suspicious { figure, year } = blocker {
            let check = Entry::Check {
                figure: figure.to_string(),
                year,
                checked: true,
            };
            enter(here, who, id, lock, check).await.unwrap();
        }
    }
}

/// Give the judgments and the rationale, check each figure, and validate.
async fn validated(here: &Here, who: &Caller, id: Uuid) {
    let mut lock = here.services.take_lock(who, id).await.unwrap();
    for (field, value) in [
        ("judged_avg_high_pe", "20"),
        ("judged_avg_low_pe", "10"),
        ("estimated_high_eps", "10"),
        ("estimated_low_eps", "5"),
    ] {
        let judgment = Entry::Judgment {
            field: field.to_string(),
            value: Some(value.to_string()),
        };
        enter(here, who, id, &mut lock, judgment).await.unwrap();
    }
    let rationale = Entry::Rationale {
        text: "Steady.".to_string(),
    };
    let view = enter(here, who, id, &mut lock, rationale).await.unwrap();
    check_all(here, who, id, &mut lock, view).await;
    let view = here
        .services
        .validate(who, id, lock.token, lock.version)
        .await
        .unwrap();
    assert_eq!(view.state(), StudyState::Validated);
    here.services.end_lock(who, id, lock.token).await.unwrap();
}

/// The apply or decline of a waiting line.
fn line(apply: bool, kind: &str, year: i32, fact: Uuid) -> Entry {
    let (figure, year) = (kind.to_string(), year);
    if apply {
        Entry::Apply { figure, year, fact }
    } else {
        Entry::Decline { figure, year, fact }
    }
}

/// The waiting revision of a figure.
fn waiting(view: &StudyView, kind: &str, year: i32) -> Uuid {
    let found = view
        .new_data
        .facts
        .iter()
        .find(|f| f.kind == kind && f.year == year);
    found.unwrap_or_else(|| panic!("{kind} {year} waits")).fact
}

/// What a run or a refused entry may not touch of a study, as rows.
async fn study_rows(here: &Here) -> Vec<String> {
    let mut rows = Vec::new();
    for table in [
        "study_revisions",
        "study_revision_facts",
        "study_validations",
        "study_fact_decisions",
    ] {
        rows.push(here.db.digest(table).await);
    }
    rows
}

/// E04-REQ-72, 74 to 83, INV-1, INV-2 — the owner applies the 2026 results of a validated study,
/// declines the restated 2024 EPS, confirms each judgment, sees the verdict switch, validates, and
/// finds each step in the history with their name.
#[tokio::test]
async fn a_member_applies_declines_and_confirms_and_the_verdict_switches_at_the_end() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = study(&here, &bob, "REVW.SW").await;
    validated(&here, &bob, id).await;
    let before = here.services.study(&bob, id).await.unwrap();
    results_arrive(&here, "REVW.SW").await;

    // E04-REQ-82 — pending data and no review: no blocker of the review, and the band of the
    // validation names the data waiting.
    let view = here.services.study(&bob, id).await.unwrap();
    assert!(view.new_data.waiting());
    assert!(!view.review.unfinished());
    assert_eq!(blockers(&view), [Blocker::AlreadyValidated]);
    let json = study_json(&view);
    assert_eq!(json["validation"]["differences"], json!(["new_data"]));
    assert_eq!(json["review"]["unfinished"], false);
    // E04-REQ-72 — one line per value, the value in use beside the waiting one, with its revision.
    let lines = json["new_data"]["lines"].as_array().unwrap().clone();
    let eps = lines
        .iter()
        .find(|l| l["kind"] == "eps" && l["year"] == 2024)
        .unwrap();
    assert_eq!(
        (&eps["in_use"]["value"], &eps["waiting"]["value"]),
        (&json!("5.30"), &json!("5.20"))
    );
    assert_eq!(eps["fact"], json!(waiting(&view, "eps", 2024)));
    assert!(
        lines
            .iter()
            .any(|l| l["kind"] == "sales" && l["year"] == 2026)
    );

    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    // "Confirm" before a review: nothing to confirm.
    let confirm = |field: &str| Entry::Confirm {
        field: field.to_string(),
    };
    let refused = enter(&here, &bob, id, &mut lock, confirm("judged_avg_high_pe")).await;
    assert!(
        matches!(refused, Err(Refusal::NothingToConfirm)),
        "{refused:?}"
    );

    // E04-REQ-74 — the 2026 sales applied: a revision by Bob, the study uses that revision.
    let sales = waiting(&view, "sales", 2026);
    let view = enter(&here, &bob, id, &mut lock, line(true, "sales", 2026, sales))
        .await
        .unwrap();
    assert!(view.stored.used.contains(&sales));
    assert!(view.review.unfinished());
    // A validated study changed by an accepted fact (E03-REQ-102).
    assert_eq!(view.state(), StudyState::Changed);
    // E04-REQ-77 — the verdict stays on the facts accepted before, provisional, "review".
    assert_eq!(view.outputs, before.outputs);
    assert_eq!(view.integrity.as_ref().unwrap().reasons[0], "review");
    assert!(!view.integrity.as_ref().unwrap().full);
    // E04-REQ-80, 81 — validation refused with "Review of new data".
    let refused = here
        .services
        .validate(&bob, id, lock.token, lock.version)
        .await;
    match refused {
        Err(Refusal::ValidationBlocked(list)) => assert!(list.contains(&Blocker::Review)),
        other => panic!("{other:?}"),
    }
    // E04-REQ-76 — no "Confirm" while a line waits.
    let refused = enter(&here, &bob, id, &mut lock, confirm("judged_avg_high_pe")).await;
    assert!(
        matches!(refused, Err(Refusal::NewDataWaiting)),
        "{refused:?}"
    );

    // E04-REQ-75 — the restated 2024 EPS declined: recorded, no longer waiting nor offered; the
    // study keeps its EPS of 2024.
    let restated = waiting(&view, "eps", 2024);
    let in_use = view.stored.used.clone();
    let view = enter(
        &here,
        &bob,
        id,
        &mut lock,
        line(false, "eps", 2024, restated),
    )
    .await
    .unwrap();
    assert!(view.new_data.facts.iter().all(|f| f.fact != restated));
    assert_eq!(view.stored.used, in_use, "a decline changes no fact in use");
    let again = enter(
        &here,
        &bob,
        id,
        &mut lock,
        line(true, "eps", 2024, restated),
    )
    .await;
    assert!(matches!(again, Err(Refusal::NotWaiting)), "{again:?}");
    // Every other line of 2026 applied.
    let mut view = view;
    while let Some(next) = view.new_data.facts.first().cloned() {
        view = enter(
            &here,
            &bob,
            id,
            &mut lock,
            line(true, next.kind, next.year, next.fact),
        )
        .await
        .unwrap();
    }
    assert!(!view.new_data.waiting());
    // E04-REQ-76 — every line handled: each judgment the verdict uses awaits.
    assert_eq!(
        view.review.awaiting,
        [
            "judged_avg_high_pe",
            "judged_avg_low_pe",
            "estimated_high_eps",
            "estimated_low_eps",
            "forecast_low_option",
        ]
    );
    assert_eq!(view.outputs, before.outputs, "still on the facts before");
    // A run during the review brings another revision of the 2024 EPS (5.20 → 5.10) and changes
    // nothing of the study (INV-1): it waits beside it, the declined one waits no more.
    let rows = study_rows(&here).await;
    here.eodhd
        .serve("REVW.SW", company(&restated_again()), yearly_bars());
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    assert_eq!(study_rows(&here).await, rows);
    let read = here.services.study(&bob, id).await.unwrap();
    assert_eq!(read.review, view.review);
    assert_eq!(read.outputs, before.outputs);
    assert_eq!(read.stored.used, view.stored.used);
    let later = waiting(&read, "eps", 2024);
    assert_ne!(later, restated);
    assert_eq!(read.new_data.facts.len(), 1);
    // "Confirm" waits for it; declined, the judgments await again as before.
    let refused = enter(&here, &bob, id, &mut lock, confirm("judged_avg_high_pe")).await;
    assert!(
        matches!(refused, Err(Refusal::NewDataWaiting)),
        "{refused:?}"
    );
    view = enter(&here, &bob, id, &mut lock, line(false, "eps", 2024, later))
        .await
        .unwrap();
    assert!(!view.new_data.waiting());
    assert_eq!(view.review.awaiting.len(), 5);

    // A judgment the verdict does not use awaits no confirmation.
    let refused = enter(
        &here,
        &bob,
        id,
        &mut lock,
        confirm("projected_sales_growth_pct"),
    )
    .await;
    assert!(
        matches!(refused, Err(Refusal::NothingToConfirm)),
        "{refused:?}"
    );
    // E04-REQ-78, 79 — four confirmed and one changed; the verdict switches at the last.
    for field in [
        "judged_avg_high_pe",
        "judged_avg_low_pe",
        "estimated_low_eps",
        "forecast_low_option",
    ] {
        view = enter(&here, &bob, id, &mut lock, confirm(field))
            .await
            .unwrap();
        assert!(view.review.unfinished(), "{field}");
        assert_eq!(view.outputs, before.outputs, "{field}");
    }
    let change = Entry::Judgment {
        field: "estimated_high_eps".to_string(),
        value: Some("11".to_string()),
    };
    let view = enter(&here, &bob, id, &mut lock, change).await.unwrap();
    assert!(!view.review.unfinished());
    assert_ne!(view.outputs, before.outputs, "the new facts count");
    assert!(!view.integrity.as_ref().unwrap().reasons.contains(&"review"));
    let results = here.services.study_results(&bob, id).await.unwrap();
    assert_eq!(
        results.confirmed.unwrap().outputs,
        results.latest_data.unwrap().outputs
    );
    // The confirmation of a judgment: Bob, the time, and the facts accepted.
    let details = here
        .services
        .judgment_details(&bob, id, "judged_avg_high_pe")
        .await
        .unwrap();
    let basis = details.basis.unwrap();
    assert_eq!(basis.author, "Bob");
    assert!(details.facts.iter().any(|f| f.id == sales));
    let authors = revisions(&here, id).await;
    assert!(authors.contains(&(
        basis.revision,
        "Bob".to_string(),
        Some("confirm:judged_avg_high_pe".to_string())
    )));

    // E04-REQ-80 — once each judgment is confirmed or changed, validation is possible: the cells
    // applied are checked first, like any fetched cell.
    check_all(&here, &bob, id, &mut lock, view).await;
    let view = here
        .services
        .validate(&bob, id, lock.token, lock.version)
        .await
        .unwrap();
    assert_eq!(view.state(), StudyState::Validated);
    here.services.end_lock(&bob, id, lock.token).await.unwrap();

    // E04-REQ-83 — the history lists each applied line, the declined one and the confirmations,
    // with their author and time.
    let history = here.services.history(&bob, id).await.unwrap();
    let targets: Vec<(String, String)> = history
        .iter()
        .filter_map(|item| match item {
            HistoryItem::Revision(r) => Some((r.target.clone()?, r.author.clone())),
            _ => None,
        })
        .collect();
    for target in [
        "apply:sales:2026",
        "apply:eps:2026",
        "decline:eps:2024",
        "confirm:judged_avg_high_pe",
        "confirm:forecast_low_option",
    ] {
        assert!(
            targets.contains(&(target.to_string(), "Bob".to_string())),
            "{target}: {targets:?}"
        );
    }
    here.db.remove().await;
}

/// E04-REQ-73, INV-3 — only the lock holder applies or declines: a read-only member, a member
/// without the lock, and a member beside another's lock are refused and nothing changes. A split
/// that waits holds the lines; an undo of an apply makes its value wait again and ends the review.
#[tokio::test]
async fn only_the_lock_holder_applies_or_declines_and_an_undo_takes_an_apply_back() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let id = study(&here, &bob, "LOCK.SW").await;
    results_arrive(&here, "LOCK.SW").await;
    let view = here.services.study(&bob, id).await.unwrap();
    let sales = waiting(&view, "sales", 2026);
    let rows = study_rows(&here).await;
    let version = view.stored.revision.number;

    // Read-only: refused before anything, with or without a lock.
    for apply in [true, false] {
        let refused = here
            .services
            .enter(
                &rita,
                id,
                Uuid::now_v7(),
                version,
                &line(apply, "sales", 2026, sales),
            )
            .await;
        assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
    }
    // A studies member without the lock.
    let refused = here
        .services
        .enter(
            &bob,
            id,
            Uuid::now_v7(),
            version,
            &line(true, "sales", 2026, sales),
        )
        .await;
    assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    // Anna holds the lock: Bob, with a token of his own or hers, is refused.
    let anna = here.services.take_lock(&here.anna, id).await.unwrap();
    for token in [Uuid::now_v7(), anna.token] {
        for apply in [true, false] {
            let refused = here
                .services
                .enter(&bob, id, token, version, &line(apply, "sales", 2026, sales))
                .await;
            assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
        }
    }
    let rita_lock = here.services.take_lock(&rita, id).await;
    assert!(
        matches!(rita_lock, Err(Refusal::NotAllowed)),
        "{rita_lock:?}"
    );
    assert_eq!(study_rows(&here).await, rows, "nothing changes");
    here.services
        .end_lock(&here.anna, id, anna.token)
        .await
        .unwrap();

    // An apply, then an undo in the same session: the value waits again, the review ends.
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    let view = enter(&here, &bob, id, &mut lock, line(true, "sales", 2026, sales))
        .await
        .unwrap();
    assert!(view.review.unfinished());
    let view = here
        .services
        .undo(&bob, id, lock.token, lock.version)
        .await
        .unwrap();
    lock.version = view.stored.revision.number;
    assert!(!view.review.unfinished());
    assert!(!view.stored.used.contains(&sales));
    assert_eq!(waiting(&view, "sales", 2026), sales);
    here.services.end_lock(&bob, id, lock.token).await.unwrap();

    // A split of the security waits: a line is not applied until it is decided; a decline brings
    // nothing in and goes through (review of #335).
    here.eodhd.serve_splits("LOCK.SW", &[("2027-03-01", "2/1")]);
    here.update().await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    let refused = enter(&here, &bob, id, &mut lock, line(true, "sales", 2026, sales)).await;
    assert!(matches!(refused, Err(Refusal::SplitWaiting)), "{refused:?}");
    let view = enter(
        &here,
        &bob,
        id,
        &mut lock,
        line(false, "sales", 2026, sales),
    )
    .await
    .unwrap();
    assert!(!view.stored.used.contains(&sales));
    here.services.end_lock(&bob, id, lock.token).await.unwrap();
    here.db.remove().await;
}

/// Review of PR #334, point 4 — a study typed by hand, then fetched by a member: a typed figure
/// waits for a provider value that differs (sales 2024), not for an equal one (sales 2025, never
/// stored); a later year waits as new, an earlier year that the study does not hold is not
/// offered; an apply of a provider figure changes none of it.
#[tokio::test]
async fn a_study_typed_by_hand_waits_for_other_values_and_later_years_only() {
    let here = here().await.with_key().await;
    let id = here.empty_study("HAND.SW").await;
    let mut lock = here.services.take_lock(&here.anna, id).await.unwrap();
    for (year, value) in [(2024, "1300"), (2025, "1460")] {
        let figure = Entry::Figure {
            figure: "sales".to_string(),
            year,
            value: Some(value.to_string()),
        };
        enter(&here, &here.anna, id, &mut lock, figure)
            .await
            .unwrap();
    }
    here.eodhd
        .serve("HAND.SW", company(&with_2026()), yearly_bars());
    here.services.look_up(&here.anna, "HAND.SW").await.unwrap();
    let offered = |view: &StudyView| {
        let mut found: Vec<(&str, i32, bool)> = view
            .new_data
            .facts
            .iter()
            .filter(|f| f.year < 2026)
            .map(|f| (f.kind, f.year, f.new_year))
            .collect();
        found.sort();
        found
    };
    let view = here.services.study(&here.anna, id).await.unwrap();
    assert_eq!(offered(&view), [("sales", 2024, false)]);
    assert!(
        view.new_data
            .facts
            .iter()
            .any(|f| f.year == 2026 && f.new_year)
    );
    let sales = waiting(&view, "sales", 2026);
    let view = enter(
        &here,
        &here.anna,
        id,
        &mut lock,
        line(true, "sales", 2026, sales),
    )
    .await
    .unwrap();
    assert_eq!(offered(&view), [("sales", 2024, false)]);
    here.services
        .end_lock(&here.anna, id, lock.token)
        .await
        .unwrap();
    here.db.remove().await;
}

/// Review of PR #334, point 1 — a chain of applies in one review: the 2024 EPS restated (r2)
/// applied, a run restates it again (r3), r3 applied in place of r2. The confirmed result stands
/// on the EPS and the tags held when the review started, never on r2.
#[tokio::test]
async fn a_chain_of_applies_holds_the_fact_of_the_start_of_the_review() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = study(&here, &bob, "CHAIN.SW").await;
    validated(&here, &bob, id).await;
    let before = here.services.study(&bob, id).await.unwrap();
    let start_pins = (before.stored.used.clone(), before.stored.tags.clone());
    results_arrive(&here, "CHAIN.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    let view = here.services.study(&bob, id).await.unwrap();
    let r2 = waiting(&view, "eps", 2024);
    let view = enter(&here, &bob, id, &mut lock, line(true, "eps", 2024, r2))
        .await
        .unwrap();
    assert!(view.review.unfinished());
    assert_eq!(view.outputs, before.outputs);
    here.eodhd
        .serve("CHAIN.SW", company(&restated_again()), yearly_bars());
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let view = here.services.study(&bob, id).await.unwrap();
    let r3 = waiting(&view, "eps", 2024);
    assert_ne!(r3, r2);
    // The line names r2 as the value in use: the apply replaces it.
    let line_in_use = view
        .new_data
        .facts
        .iter()
        .find(|f| f.fact == r3)
        .and_then(|f| f.in_use);
    assert_eq!(line_in_use, Some(r2));
    let view = enter(&here, &bob, id, &mut lock, line(true, "eps", 2024, r3))
        .await
        .unwrap();
    assert!(view.stored.used.contains(&r3) && !view.stored.used.contains(&r2));
    assert!(view.review.unfinished());
    assert_eq!(view.outputs, before.outputs, "the page stands on the start");
    let held = view.held.as_ref().unwrap();
    let mut used = held.used.clone();
    used.sort();
    let mut start_used = start_pins.0.clone();
    start_used.sort();
    assert_eq!(used, start_used);
    assert_eq!(held.tags, start_pins.1);
    let results = here.services.study_results(&bob, id).await.unwrap();
    assert_eq!(Some(results.confirmed.unwrap().outputs), before.outputs);
    here.services.end_lock(&bob, id, lock.token).await.unwrap();
    here.db.remove().await;
}

/// The revisions of a study: number, author, target.
async fn revisions(here: &Here, id: Uuid) -> Vec<(i32, String, Option<String>)> {
    let history = here.services.history(&here.anna, id).await.unwrap();
    history
        .into_iter()
        .filter_map(|item| match item {
            HistoryItem::Revision(r) => Some((r.number, r.author, r.target)),
            _ => None,
        })
        .collect()
}

/// Lead decision 2026-12-22 (E04-REQ-76, E01-REQ-23) — a member who chose the latest fiscal year as
/// the starting point re-confirms it once the 2026 results are applied: new figures move it. The
/// default start, the trailing twelve months, and a typed high EPS ask nothing.
#[tokio::test]
async fn a_chosen_start_is_confirmed_again_after_new_figures() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = study(&here, &bob, "STRT.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    for (field, value) in [
        ("judged_avg_high_pe", "20"),
        ("judged_avg_low_pe", "10"),
        ("estimated_low_eps", "5"),
        ("projected_eps_growth_pct", "10"),
    ] {
        let judgment = Entry::Judgment {
            field: field.to_string(),
            value: Some(value.to_string()),
        };
        enter(&here, &bob, id, &mut lock, judgment).await.unwrap();
    }
    let start = Entry::Start {
        basis: "latest_fiscal_year".to_string(),
    };
    enter(&here, &bob, id, &mut lock, start).await.unwrap();
    let rationale = Entry::Rationale {
        text: "Steady.".to_string(),
    };
    let view = enter(&here, &bob, id, &mut lock, rationale).await.unwrap();
    check_all(&here, &bob, id, &mut lock, view).await;
    let view = here
        .services
        .validate(&bob, id, lock.token, lock.version)
        .await
        .unwrap();
    assert_eq!(view.state(), StudyState::Validated);
    lock.version = view.stored.revision.number;

    results_arrive(&here, "STRT.SW").await;
    let mut view = here.services.study(&bob, id).await.unwrap();
    while let Some(fact) = view.new_data.facts.first().cloned() {
        view = enter(
            &here,
            &bob,
            id,
            &mut lock,
            line(true, fact.kind, fact.year, fact.fact),
        )
        .await
        .unwrap();
    }
    assert!(view.review.unfinished());
    assert!(
        view.review.awaiting.contains(&"projection_start"),
        "{:?}",
        view.review.awaiting
    );
    let json = study_json(&view);
    assert!(
        json["review"]["awaiting"]
            .as_array()
            .unwrap()
            .contains(&json!("projection_start"))
    );
    let confirm = Entry::Confirm {
        field: "projection_start".to_string(),
    };
    let view = enter(&here, &bob, id, &mut lock, confirm).await.unwrap();
    assert!(view.review.done.contains(&"projection_start"));
    assert!(!view.review.awaiting.contains(&"projection_start"));
    here.db.remove().await;
}
