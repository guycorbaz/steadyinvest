//! E04-REQ-84 to 99 — a member confirms a split and the study moves to the new shares. Every answer
//! is constructed in this file in the shape of EODHD's `/fundamentals`, `/eod` and `/splits`, for
//! companies that do not exist (CONF.SW, LATE.SW, FAIL.SW, HELD.SW, FREE.SW, MIDR.SW); no test
//! reaches EODHD. The figures are chosen so that 2 and 1.036 divide them exactly: the provider
//! restates them exactly, and the ratios of the verdict stay to the last place.

mod common;

use common::eodhd::{Here, here};
use jiff::SignedDuration;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::str::FromStr;
use steadyinvest_contract::{FrozenUpsideDownside, Money};
use steadyinvest_services::{
    AccessLevel, Blocker, Caller, Clock, Entry, HistoryItem, LockTaken, Refusal, StudyRequest,
    StudyState, StudyView, blockers, study_json,
};
use steadyinvest_store::{OpenSplit, SplitState};
use uuid::Uuid;

fn d(text: &str) -> Decimal {
    Decimal::from_str(text).unwrap()
}

/// The fundamentals of a constructed company quoted in francs: each year 2020 to 2025 (and 2026
/// when asked) with `shares` shares. Earnings, dividends and equity are multiples of 2.072, so that
/// 100, 200 and 207.2 shares give exact figures per share.
fn company(shares: &str, with_2026: bool) -> Value {
    let mut income = serde_json::Map::new();
    let mut balance = serde_json::Map::new();
    let mut cash = serde_json::Map::new();
    let mut years = vec![
        ("2020", "518"),
        ("2021", "621.6"),
        ("2022", "725.2"),
        ("2023", "828.8"),
        ("2024", "932.4"),
        ("2025", "1036"),
    ];
    if with_2026 {
        years.push(("2026", "1139.6"));
    }
    for (year, net) in years {
        let end = format!("{year}-12-31");
        income.insert(
            end.clone(),
            json!({ "date": end, "filing_date": end, "currency_symbol": "CHF",
                "totalRevenue": "10000", "incomeBeforeTax": "1500", "netIncome": net }),
        );
        balance.insert(
            end.clone(),
            json!({ "date": end, "currency_symbol": "CHF",
                "totalStockholderEquity": "10360", "commonStockSharesOutstanding": shares }),
        );
        cash.insert(
            end.clone(),
            json!({ "date": end, "dividendsPaid": "-207.2" }),
        );
    }
    json!({
        "General": { "Code": "X", "Name": "Constructed Split SA", "Exchange": "SW",
            "CurrencyCode": "CHF" },
        "Financials": {
            "Income_Statement": { "yearly": income },
            "Balance_Sheet": { "yearly": balance },
            "Cash_Flow": { "yearly": cash },
        }
    })
}

/// A bar in each year from 2020, as traded on the old shares; the last one on 12.03.2027, two days
/// before the set clock (14.03.2027) and before both splits.
fn bars() -> Value {
    let bar =
        |date: &str| json!({ "date": date, "high": "207.2", "low": "103.6", "close": "155.4" });
    let mut all: Vec<Value> = ["2020", "2021", "2022", "2023", "2024", "2025", "2026"]
        .iter()
        .map(|y| bar(&format!("{y}-06-15")))
        .collect();
    all.push(json!({ "date": "2027-03-12", "high": "208", "low": "206", "close": "207.2" }));
    Value::Array(all)
}

/// A fetched, followed security and its study.
async fn study(here: &Here, who: &Caller, ticker: &str) -> Uuid {
    here.eodhd.serve(ticker, company("100", false), bars());
    here.services.look_up(who, ticker).await.unwrap();
    here.services.follow(who, ticker).await.unwrap();
    let request = StudyRequest {
        ticker: ticker.to_string(),
        ..Default::default()
    };
    here.services.create_study(who, &request).await.unwrap().id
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

fn judgment(field: &str, value: &str) -> Entry {
    Entry::Judgment {
        field: field.to_string(),
        value: Some(value.to_string()),
    }
}

/// Every per-share judgment, a typed high price of 2023, the rationale, each figure checked, and
/// the study validated. The lock ends.
async fn validated(here: &Here, who: &Caller, id: Uuid) -> StudyView {
    let mut lock = here.services.take_lock(who, id).await.unwrap();
    for (field, value) in [
        ("judged_avg_high_pe", "20"),
        ("judged_avg_low_pe", "10"),
        ("estimated_high_eps", "20.72"),
        ("estimated_low_eps", "10.36"),
        ("recent_severe_low", "82.88"),
        ("present_full_year_dividend", "2.072"),
    ] {
        enter(here, who, id, &mut lock, judgment(field, value))
            .await
            .unwrap();
    }
    let typed = Entry::Figure {
        figure: "high_price".to_string(),
        year: 2023,
        value: Some("248.64".to_string()),
    };
    enter(here, who, id, &mut lock, typed).await.unwrap();
    let rationale = Entry::Rationale {
        text: "Steady.".to_string(),
    };
    let view = enter(here, who, id, &mut lock, rationale).await.unwrap();
    for blocker in blockers(&view) {
        if let Blocker::Suspicious { figure, year } = blocker {
            let check = Entry::Check {
                figure: figure.to_string(),
                year,
                checked: true,
            };
            enter(here, who, id, &mut lock, check).await.unwrap();
        }
    }
    let view = here
        .services
        .validate(who, id, lock.token, lock.version)
        .await
        .unwrap();
    assert_eq!(view.state(), StudyState::Validated);
    here.services.end_lock(who, id, lock.token).await.unwrap();
    view
}

/// A split listed after the first feed: it waits. Read by a run.
async fn split_arrives(here: &Here, ticker: &str, entries: &[(&str, &str)]) -> OpenSplit {
    here.eodhd.serve_splits(ticker, entries);
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let open = here.services.open_splits(&here.anna).await.unwrap();
    let last = entries.last().unwrap().0;
    let found = open
        .into_iter()
        .find(|o| o.symbol == ticker && o.split.date.to_string() == last);
    found.expect("the split waits")
}

/// The value of the used fact of a figure.
fn used(view: &StudyView, kind: &str, year: &str) -> (Decimal, String) {
    let fact = view
        .stored
        .facts
        .iter()
        .find(|f| view.stored.used.contains(&f.id) && f.kind == kind && f.period == year)
        .unwrap_or_else(|| panic!("{kind} {year} in use"));
    (fact.value, fact.provider.clone())
}

fn money(view_value: Option<Money>) -> Decimal {
    view_value.unwrap().as_decimal()
}

fn ratio(view: &StudyView) -> Decimal {
    match &view.record.as_ref().unwrap().upside_downside {
        FrozenUpsideDownside::Ratio(r) => r.as_decimal(),
        other => panic!("{other:?}"),
    }
}

/// What a refused confirmation may not touch, as rows.
async fn rows(here: &Here) -> Vec<String> {
    let mut rows = Vec::new();
    for table in [
        "facts",
        "split_decisions",
        "study_revisions",
        "study_revision_facts",
        "study_edit_sessions",
    ] {
        rows.push(here.db.digest(table).await);
    }
    rows
}

/// E04-REQ-84 to 86, 89 to 95, 97 to 99 — the owner's case: a validated study, a 2:1 split, then a
/// 1.036 one. Each confirmation fetches the statements once, adds one revision by the member with
/// the per-share judgments and the typed figure divided, accepts the restated figures of the years
/// in use and leaves 2026 pending. P/E, growth and the ratio stay, the study stays validated, its
/// comparison and band are read on the new shares, and the history names each split.
#[tokio::test]
async fn a_confirmed_split_moves_a_validated_study_to_the_new_shares() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = study(&here, &bob, "CONF.SW").await;
    let before = validated(&here, &bob, id).await;
    let open = split_arrives(&here, "CONF.SW", &[("2027-03-13", "2.000000/1.000000")]).await;
    assert_eq!(open.state, SplitState::Waiting);

    // E04-REQ-85 — the question: each per-share value before and after.
    let question = here.services.split_question(&bob, open.id).await.unwrap();
    let shown: Vec<(&str, Option<i32>, String, String)> = question
        .values
        .iter()
        .map(|v| (v.name, v.year, v.before.to_string(), v.after.to_string()))
        .collect();
    let value =
        |name, year, before: &str, after: &str| (name, year, before.to_string(), after.to_string());
    assert_eq!(
        shown,
        [
            value("estimated_high_eps", None, "20.72", "10.36"),
            value("estimated_low_eps", None, "10.36", "5.18"),
            value("recent_severe_low", None, "82.88", "41.44"),
            value("present_full_year_dividend", None, "2.072", "1.036"),
            value("high_price", Some(2023), "248.64", "124.32"),
        ]
    );
    assert!(question.plan.listed);

    // The provider restated its figures and published 2026.
    here.eodhd.serve("CONF.SW", company("200", true), bars());
    let (fundamentals, eod) = (here.eodhd.count("fundamentals"), here.eodhd.count("eod"));
    let revisions = here.services.history(&bob, id).await.unwrap().len();
    here.services.confirm_split(&bob, open.id).await.unwrap();
    // E04-REQ-86 — one fetch of the statements: the fundamentals, then the bars, one at a time.
    assert_eq!(here.eodhd.count("fundamentals"), fundamentals + 1);
    assert_eq!(here.eodhd.count("eod"), eod + 1);
    assert!(here.eodhd.seen().iter().all(|s| s.under_way == 1));
    // E04-REQ-84 — recorded with the member and the date; the suspension ends.
    let stored = here.services.splits(&bob, "CONF.SW").await.unwrap();
    let decided = stored.iter().find(|s| s.id == open.id).unwrap();
    assert_eq!(decided.state, SplitState::Confirmed);
    assert_eq!(
        decided.decided.as_ref().map(|(n, at)| (n.as_str(), *at)),
        Some(("Bob", here.clock.now()))
    );
    assert!(here.services.open_splits(&bob).await.unwrap().is_empty());

    // E04-REQ-90, 92, 94 — one revision by Bob, each per-share judgment divided by 2.
    let view = here.services.study(&bob, id).await.unwrap();
    assert_eq!(
        view.stored.revision.number,
        before.stored.revision.number + 1
    );
    assert_eq!(view.stored.revision.kind, "split");
    assert_eq!(view.stored.revision.author, "Bob");
    let j = &view.judgment;
    assert_eq!(money(j.estimated_high_eps), d("10.36"));
    assert_eq!(money(j.estimated_low_eps), d("5.18"));
    assert_eq!(money(j.recent_severe_low), d("41.44"));
    assert_eq!(money(j.present_full_year_dividend), d("1.036"));
    // E04-REQ-95 — P/E and growth unchanged.
    assert_eq!(j.judged_avg_high_pe, before.judgment.judged_avg_high_pe);
    assert_eq!(j.judged_avg_low_pe, before.judgment.judged_avg_low_pe);
    assert_eq!(
        j.projected_eps_growth_pct,
        before.judgment.projected_eps_growth_pct
    );
    // E04-REQ-91 — the typed price divided in the same revision, typed by Bob, still checked; the
    // typed value before stays a fact (INV-4).
    assert_eq!(
        used(&view, "high_price", "2023"),
        (d("124.32"), "member".into())
    );
    let typed = view
        .stored
        .facts
        .iter()
        .filter(|f| f.kind == "high_price" && f.period == "2023" && f.provider == "member");
    assert_eq!(typed.count(), 2);
    // E04-REQ-93 — the restated figures of the years in use, accepted; 2026 pending.
    assert_eq!(used(&view, "eps", "2025").0, d("5.18"));
    assert_eq!(used(&view, "dividend_per_share", "2020").0, d("1.036"));
    assert_eq!(used(&view, "book_value_per_share", "2024").0, d("51.8"));
    assert_eq!(used(&view, "low_price", "2021").0, d("51.8"));
    assert!(
        view.new_data
            .facts
            .iter()
            .any(|f| f.year == 2026 && f.kind == "eps")
    );
    assert!(view.new_data.facts.iter().all(|f| f.year == 2026));
    // The price of 12.03, before the split, reads on the new shares (story 8).
    assert_eq!(view.price.as_ref().unwrap().value, d("103.6"));
    // E04-REQ-95 — the ratio is the same.
    assert!((ratio(&view) - ratio(&before)).abs() <= d("0.000001"));
    assert!(
        view.integrity.as_ref().unwrap().full,
        "every figure stays checked"
    );
    // E04-REQ-97 — still validated; the comparison shows the rescaled figures as the same.
    assert_eq!(view.state(), StudyState::Validated);
    let json = study_json(&view);
    let compared = json["validation"]["rows"].as_array().unwrap();
    for key in [
        "price",
        "ratio",
        "forecast_low",
        "buy_top",
        "hold_top",
        "forecast_high",
    ] {
        let row = compared.iter().find(|r| r["key"] == key).unwrap();
        assert_eq!(row["differs"], false, "{key}: {row}");
    }
    // E04-REQ-98 — the validated band, rescaled.
    let band = |v: &StudyView| {
        v.validation
            .as_ref()
            .unwrap()
            .verdict
            .zones
            .clone()
            .unwrap()
    };
    assert_eq!(
        band(&view).forecast_high.as_decimal() * d("2"),
        band(&before).forecast_high.as_decimal()
    );
    assert_eq!(
        here.services.validated_band(&bob, id).await.unwrap(),
        Some(band(&view))
    );
    // E04-REQ-99 — the history names the split and the member.
    let history = here.services.history(&bob, id).await.unwrap();
    assert_eq!(history.len(), revisions + 1);
    match &history[0] {
        HistoryItem::Revision(r) => {
            assert_eq!(r.kind, "split");
            assert_eq!(r.target.as_deref(), Some("split:2027-03-13:2:1:2:1"));
            assert_eq!(r.author, "Bob");
        }
        other => panic!("{other:?}"),
    }

    // E04-REQ-89, 92 — then a 1.036 split: divided by 1.036, rounded half up to 6 places.
    let second = split_arrives(
        &here,
        "CONF.SW",
        &[
            ("2027-03-13", "2.000000/1.000000"),
            ("2027-03-14", "1.036000/1.000000"),
        ],
    )
    .await;
    here.eodhd.serve("CONF.SW", company("207.2", true), bars());
    here.services.confirm_split(&bob, second.id).await.unwrap();
    let view = here.services.study(&bob, id).await.unwrap();
    let j = &view.judgment;
    assert_eq!(money(j.estimated_high_eps), d("10"));
    assert_eq!(money(j.estimated_low_eps), d("5"));
    assert_eq!(money(j.recent_severe_low), d("40"));
    assert_eq!(money(j.present_full_year_dividend), d("1"));
    assert_eq!(used(&view, "high_price", "2023").0, d("120"));
    assert_eq!(used(&view, "eps", "2025").0, d("5"));
    assert_eq!(view.price.as_ref().unwrap().value, d("100"));
    assert!((ratio(&view) - ratio(&before)).abs() <= d("0.000001"));
    assert_eq!(view.state(), StudyState::Validated);
    assert_eq!(
        band(&view).forecast_high.as_decimal() * d("2.072"),
        band(&before).forecast_high.as_decimal()
    );
    // The list of studies says it too.
    let listed = here.services.studies(&bob).await.unwrap();
    assert_eq!(listed[0].state(), StudyState::Validated);
    here.db.remove().await;
}

/// E04-REQ-87 — the statements cannot be fetched: refused with the cause, nothing stored, the split
/// still waits. E04-REQ-88 — the provider has not divided the latest EPS yet: refused with the
/// reason, nothing stored, the split still waits.
#[tokio::test]
async fn a_split_waits_while_its_statements_fail_or_are_not_restated() {
    let here = here().await.with_key().await;
    let id = study(&here, &here.anna, "LATE.SW").await;
    let mut lock = here.services.take_lock(&here.anna, id).await.unwrap();
    enter(
        &here,
        &here.anna,
        id,
        &mut lock,
        judgment("estimated_low_eps", "10.36"),
    )
    .await
    .unwrap();
    here.services
        .end_lock(&here.anna, id, lock.token)
        .await
        .unwrap();
    let open = split_arrives(&here, "LATE.SW", &[("2027-03-13", "2.000000/1.000000")]).await;
    let untouched = rows(&here).await;

    here.eodhd.fail_fundamentals("LATE.SW", Some(500));
    let refused = here.services.confirm_split(&here.anna, open.id).await;
    assert!(
        matches!(
            refused,
            Err(Refusal::ProviderUnreachable | Refusal::ProviderAnswer)
        ),
        "{refused:?}"
    );
    assert_eq!(rows(&here).await, untouched);
    here.eodhd.fail_fundamentals("LATE.SW", None);

    // Served as before: EPS 2025 is still 10.36.
    let refused = here.services.confirm_split(&here.anna, open.id).await;
    assert!(
        matches!(refused, Err(Refusal::SplitNotRestated)),
        "{refused:?}"
    );
    assert_eq!(rows(&here).await, untouched);
    // Restated, but without the balance sheet of 2025: the figures per share of 2025 that the
    // study uses are missing. Refused, naming one; nothing stored (review of #335).
    let mut partial = company("200", false);
    partial["Financials"]["Balance_Sheet"]["yearly"]
        .as_object_mut()
        .unwrap()
        .remove("2025-12-31");
    here.eodhd.serve("LATE.SW", partial, bars());
    let refused = here.services.confirm_split(&here.anna, open.id).await;
    assert!(
        matches!(refused, Err(Refusal::SplitFigureMissing { year: 2025, .. })),
        "{refused:?}"
    );
    assert_eq!(rows(&here).await, untouched);
    let waiting = here.services.open_splits(&here.anna).await.unwrap();
    assert_eq!(waiting.iter().map(|o| o.id).collect::<Vec<_>>(), [open.id]);
    here.db.remove().await;
}

/// E04-REQ-96 — another member holds the lock: refused, the holder named, nothing stored. The
/// holder confirms it in their own session; Undo neither takes it back nor anything before it, and
/// an entry after it is undone as any other.
#[tokio::test]
async fn the_lock_holder_alone_confirms_and_undo_stops_at_the_split() {
    let here = here().await.with_key().await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let id = study(&here, &here.anna, "HELD.SW").await;
    let mut lock = here.services.take_lock(&carl, id).await.unwrap();
    enter(
        &here,
        &carl,
        id,
        &mut lock,
        judgment("estimated_low_eps", "10.36"),
    )
    .await
    .unwrap();
    let open = split_arrives(&here, "HELD.SW", &[("2027-03-13", "2.000000/1.000000")]).await;
    here.eodhd.serve("HELD.SW", company("200", false), bars());
    let untouched = rows(&here).await;
    let refused = here.services.confirm_split(&here.anna, open.id).await;
    assert!(
        matches!(&refused, Err(Refusal::StudyLocked { by, .. }) if by == "Carl"),
        "{refused:?}"
    );
    assert_eq!(rows(&here).await, untouched);

    here.services.confirm_split(&carl, open.id).await.unwrap();
    let view = here.services.study(&carl, id).await.unwrap();
    assert_eq!(money(view.judgment.estimated_low_eps), d("5.18"));
    assert!(view.editing, "the session goes on");
    lock.version = view.stored.revision.number;
    let undone = here
        .services
        .undo(&carl, id, lock.token, lock.version)
        .await;
    assert!(matches!(undone, Err(Refusal::NothingToUndo)), "{undone:?}");
    enter(
        &here,
        &carl,
        id,
        &mut lock,
        judgment("judged_avg_low_pe", "11"),
    )
    .await
    .unwrap();
    let view = here
        .services
        .undo(&carl, id, lock.token, lock.version)
        .await
        .unwrap();
    assert_eq!(view.judgment.judged_avg_low_pe, None);
    assert_eq!(money(view.judgment.estimated_low_eps), d("5.18"));
    here.db.remove().await;
}

/// No study: the confirmation is recorded and the restated figures stored, without a revision.
/// A read-only member is refused the question and the confirmation; an announced split is refused
/// before its day, and confirmed from it (UTC).
#[tokio::test]
async fn a_followed_security_without_study_and_the_levels() {
    let here = here().await.with_key().await;
    let iris = here.member("Iris", AccessLevel::ReadOnly).await;
    here.eodhd.serve("FREE.SW", company("100", false), bars());
    here.services.look_up(&here.anna, "FREE.SW").await.unwrap();
    here.services.follow(&here.anna, "FREE.SW").await.unwrap();
    let announced = split_arrives(&here, "FREE.SW", &[("2027-03-15", "2.000000/1.000000")]).await;
    assert_eq!(announced.state, SplitState::Announced);
    let refused = here.services.confirm_split(&here.anna, announced.id).await;
    assert!(
        matches!(refused, Err(Refusal::AnnouncedSplit)),
        "{refused:?}"
    );
    let refused = here.services.split_question(&iris, announced.id).await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
    let refused = here.services.confirm_split(&iris, announced.id).await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");

    // Its UTC day: 15.03 at 00:00 universal time.
    here.clock.advance(SignedDuration::from_hours(16));
    here.eodhd.serve("FREE.SW", company("200", false), bars());
    let revisions = here.db.digest("study_revisions").await;
    here.services
        .confirm_split(&here.anna, announced.id)
        .await
        .unwrap();
    assert_eq!(here.db.digest("study_revisions").await, revisions);
    let facts = here.services.facts(&here.anna, "FREE.SW").await.unwrap();
    let eps = facts
        .iter()
        .filter(|f| f.kind == "eps" && f.period == "2025")
        .max_by_key(|f| f.revision)
        .unwrap();
    assert_eq!(eps.value, d("5.18"));
    assert!(
        here.services
            .open_splits(&here.anna)
            .await
            .unwrap()
            .is_empty()
    );
    here.db.remove().await;
}

/// A split confirmed during an unfinished review (story 7's note on `held`): the confirmed result
/// stays on the facts of the start of the review, on the new shares: an EPS applied in the review
/// is held at the start value divided by the ratio, not at the restated value of the applied one,
/// nor at the start value on the old shares.
#[tokio::test]
async fn a_split_confirmed_mid_review_holds_the_start_on_the_new_shares() {
    let here = here().await.with_key().await;
    let id = study(&here, &here.anna, "MIDR.SW").await;
    let mut lock = here.services.take_lock(&here.anna, id).await.unwrap();
    for (field, value) in [
        ("judged_avg_high_pe", "20"),
        ("judged_avg_low_pe", "10"),
        ("estimated_high_eps", "20.72"),
        ("estimated_low_eps", "10.36"),
    ] {
        enter(&here, &here.anna, id, &mut lock, judgment(field, value))
            .await
            .unwrap();
    }
    let before = here.services.study(&here.anna, id).await.unwrap();
    // The provider restates the 2025 earnings on the old shares (10.36 → 11.396); a run brings it,
    // and Anna applies it: the review opens.
    let mut restated = company("100", false);
    restated["Financials"]["Income_Statement"]["yearly"]["2025-12-31"]["netIncome"] =
        json!("1139.6");
    here.eodhd.serve("MIDR.SW", restated.clone(), bars());
    here.services
        .save_statement_frequency(&here.anna, true)
        .await
        .unwrap();
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let view = here.services.study(&here.anna, id).await.unwrap();
    let line = view
        .new_data
        .facts
        .iter()
        .find(|f| f.kind == "eps" && f.year == 2025)
        .unwrap()
        .clone();
    let apply = Entry::Apply {
        figure: "eps".to_string(),
        year: 2025,
        fact: line.fact,
    };
    let view = enter(&here, &here.anna, id, &mut lock, apply)
        .await
        .unwrap();
    assert!(view.review.unfinished());
    let held_eps = |v: &StudyView| used_in(v.held.as_ref().unwrap(), "eps", "2025");
    assert_eq!(held_eps(&view), d("10.36"));

    // A 2:1 split, restated: the study's EPS of 2025 is now 5.698, the held one 5.18.
    let open = split_arrives(&here, "MIDR.SW", &[("2027-03-13", "2.000000/1.000000")]).await;
    let mut halved = company("200", false);
    halved["Financials"]["Income_Statement"]["yearly"]["2025-12-31"]["netIncome"] = json!("1139.6");
    here.eodhd.serve("MIDR.SW", halved, bars());
    here.services
        .confirm_split(&here.anna, open.id)
        .await
        .unwrap();
    let view = here.services.study(&here.anna, id).await.unwrap();
    assert!(view.review.unfinished(), "the split ends no review");
    assert_eq!(used(&view, "eps", "2025").0, d("5.698"));
    assert_eq!(held_eps(&view), d("5.18"));
    // Every other figure held is the restated one: the held verdict is the one before the review,
    // on the new shares.
    assert_eq!(
        used_in(view.held.as_ref().unwrap(), "eps", "2024"),
        d("4.662")
    );
    assert!((ratio(&view) - ratio(&before)).abs() <= d("0.000001"));
    here.db.remove().await;
}

/// The value of the used fact of a figure in a stored study.
fn used_in(stored: &steadyinvest_store::StoredStudy, kind: &str, year: &str) -> Decimal {
    stored
        .facts
        .iter()
        .find(|f| stored.used.contains(&f.id) && f.kind == kind && f.period == year)
        .unwrap_or_else(|| panic!("{kind} {year} held"))
        .value
}

/// A split that the provider moved to another date: the history entry no longer listed and in use,
/// the new date waiting. Confirming the new date replaces the old one and rescales nothing a second
/// time: no fetch, the judgments and the facts as they were, one revision that names it.
#[tokio::test]
async fn confirming_a_moved_split_rescales_nothing_twice() {
    let here = here().await.with_key().await;
    here.eodhd
        .serve_splits("MOVD.SW", &[("2020-06-01", "2.000000/1.000000")]);
    let id = study(&here, &here.anna, "MOVD.SW").await;
    let mut lock = here.services.take_lock(&here.anna, id).await.unwrap();
    enter(
        &here,
        &here.anna,
        id,
        &mut lock,
        judgment("estimated_low_eps", "10.36"),
    )
    .await
    .unwrap();
    here.services
        .end_lock(&here.anna, id, lock.token)
        .await
        .unwrap();
    let before = here.services.study(&here.anna, id).await.unwrap();
    let moved = split_arrives(&here, "MOVD.SW", &[("2020-06-03", "2.000000/1.000000")]).await;
    let open = here.services.open_splits(&here.anna).await.unwrap();
    let states: Vec<_> = open.iter().map(|o| (o.state, o.in_use)).collect();
    assert_eq!(
        states,
        [(SplitState::Unlisted, true), (SplitState::Waiting, false)]
    );
    let question = here
        .services
        .split_question(&here.anna, moved.id)
        .await
        .unwrap();
    assert!(question.values.is_empty(), "nothing moves");

    let fundamentals = here.eodhd.count("fundamentals");
    here.services
        .confirm_split(&here.anna, moved.id)
        .await
        .unwrap();
    assert_eq!(here.eodhd.count("fundamentals"), fundamentals, "no fetch");
    let view = here.services.study(&here.anna, id).await.unwrap();
    assert_eq!(view.judgment, before.judgment);
    assert_eq!(view.stored.used, before.stored.used);
    assert_eq!(view.stored.revision.kind, "split");
    let target = here.services.history(&here.anna, id).await.unwrap();
    match &target[0] {
        HistoryItem::Revision(r) => {
            assert_eq!(r.target.as_deref(), Some("split:2020-06-03:2:1:1:1"));
        }
        other => panic!("{other:?}"),
    }
    assert!(
        here.services
            .open_splits(&here.anna)
            .await
            .unwrap()
            .is_empty()
    );
    here.db.remove().await;
}

/// Review of #335, INV-2 — only a value a member accepted, or its exact arithmetic, enters the
/// study. A restated EPS 2024 (9 beside the 9.324 in use) waits: the confirmation is refused until
/// it is reviewed. Declined, it never enters: the provider then restates 4.5 on the new shares,
/// which is not 9.324 ÷ 2, so the study takes 4.662, the exact rescale of its value, named as
/// such, and the provider's 4.5 waits beside it. The figures that the provider restated exactly
/// move to its revisions.
#[tokio::test]
async fn only_an_accepted_value_or_its_exact_rescale_enters_the_study() {
    let here = here().await.with_key().await;
    let id = study(&here, &here.anna, "RIDE.SW").await;
    let restated = |shares: &str, net: &str| {
        let mut company = company(shares, false);
        company["Financials"]["Income_Statement"]["yearly"]["2024-12-31"]["netIncome"] = json!(net);
        company
    };
    here.services
        .save_statement_frequency(&here.anna, true)
        .await
        .unwrap();
    here.eodhd.serve("RIDE.SW", restated("100", "900"), bars());
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let view = here.services.study(&here.anna, id).await.unwrap();
    let waiting = view
        .new_data
        .facts
        .iter()
        .find(|f| f.kind == "eps" && f.year == 2024)
        .expect("EPS 2024 waits")
        .clone();
    let open = split_arrives(&here, "RIDE.SW", &[("2027-03-13", "2.000000/1.000000")]).await;
    here.eodhd.serve("RIDE.SW", restated("200", "900"), bars());

    // A value waits beside a per-share figure in use: reviewed first, before any fetch. The
    // question is asked, so that it can lead to the review.
    let untouched = rows(&here).await;
    let fundamentals = here.eodhd.count("fundamentals");
    assert!(
        here.services
            .split_question(&here.anna, open.id)
            .await
            .is_ok()
    );
    let refused = here.services.confirm_split(&here.anna, open.id).await;
    assert_eq!(here.eodhd.count("fundamentals"), fundamentals, "no fetch");
    assert!(
        matches!(refused, Err(Refusal::SplitReviewFirst)),
        "{refused:?}"
    );
    assert_eq!(rows(&here).await, untouched);

    // Declined, then confirmed.
    let mut lock = here.services.take_lock(&here.anna, id).await.unwrap();
    let decline = Entry::Decline {
        figure: "eps".to_string(),
        year: 2024,
        fact: waiting.fact,
    };
    enter(&here, &here.anna, id, &mut lock, decline)
        .await
        .unwrap();
    here.services
        .end_lock(&here.anna, id, lock.token)
        .await
        .unwrap();
    here.services
        .confirm_split(&here.anna, open.id)
        .await
        .unwrap();
    let view = here.services.study(&here.anna, id).await.unwrap();
    assert_eq!(used(&view, "eps", "2024"), (d("4.662"), "split".into()));
    assert!(
        !view.stored.used.contains(&waiting.fact),
        "the declined value never enters"
    );
    let line = view
        .new_data
        .facts
        .iter()
        .find(|f| f.kind == "eps" && f.year == 2024)
        .expect("the provider's other value waits");
    let fact = view
        .stored
        .facts
        .iter()
        .find(|f| f.id == line.fact)
        .unwrap();
    assert_eq!(fact.value, d("4.5"));
    // Restated exactly: the provider's revision, as before.
    assert_eq!(used(&view, "eps", "2025").0, d("5.18"));
    assert_eq!(used(&view, "eps", "2025").1, "eodhd");
    assert!(view.integrity.as_ref().is_some());
    let json = study_json(&view);
    let year = json["years"]
        .as_array()
        .unwrap()
        .iter()
        .find(|y| y["year"] == 2024);
    assert_eq!(year.unwrap()["cells"]["eps"]["source"], "rescaled");
    here.db.remove().await;
}

/// `company` with the four quarters of 2026, whose trailing EPS is the profit of 2026 over the
/// latest share count: 1139.6 / `shares`, from 01.01.2026 to 31.12.2026.
fn company_with_quarters(shares: &str) -> Value {
    let mut answer = company(shares, true);
    let mut income = serde_json::Map::new();
    let mut balance = serde_json::Map::new();
    for end in ["2026-03-31", "2026-06-30", "2026-09-30", "2026-12-31"] {
        income.insert(
            end.to_string(),
            json!({ "date": end, "currency_symbol": "CHF", "totalRevenue": "2500",
                "netIncome": "284.9" }),
        );
        balance.insert(
            end.to_string(),
            json!({ "date": end, "commonStockSharesOutstanding": shares }),
        );
    }
    answer["Financials"]["Income_Statement"]["quarterly"] = Value::Object(income);
    answer["Financials"]["Balance_Sheet"]["quarterly"] = Value::Object(balance);
    answer
}

/// Review of #335 — a run brought the restated trailing EPS after the split day, before the
/// confirmation; the confirmation fetches the same value. It reads on the new shares from the
/// confirmation on, not only after the next quarter.
#[tokio::test]
async fn a_restated_trailing_eps_stored_before_the_confirmation_reads_after_it() {
    let here = here().await.with_key().await;
    let id = study(&here, &here.anna, "TTM.SW").await;
    let open = split_arrives(&here, "TTM.SW", &[("2027-03-13", "2.000000/1.000000")]).await;
    let seen = here.clock.now() - SignedDuration::from_mins(1);
    here.db
        .run_as_owner(&format!(
            "INSERT INTO facts (id, security_id, kind, period, revision, value, currency, \
             provider, first_seen_at) SELECT gen_random_uuid(), id, 'trailing_eps', \
             '2026-01-01/2026-12-31', 1, 5.698, 'CHF', 'eodhd', '{seen}' FROM securities \
             WHERE symbol = 'TTM.SW'"
        ))
        .await;
    // Seen after the split day: once the split is confirmed, only a value seen at or after the
    // confirmation reads on the new shares.
    here.eodhd
        .serve("TTM.SW", company_with_quarters("200"), bars());
    here.services
        .confirm_split(&here.anna, open.id)
        .await
        .unwrap();
    let after = here.services.study(&here.anna, id).await.unwrap();
    let trailing = after.trailing_eps.expect("on the new shares");
    assert_eq!(
        (trailing.value, trailing.period.as_str()),
        (d("5.698"), "2026-01-01/2026-12-31")
    );
    here.db.remove().await;
}

/// Review of #336 — a trailing EPS seen on or before the split day is on the old shares. The
/// confirmation fetches the same value, not restated yet: it is not recorded again, and it reads
/// divided by the split.
#[tokio::test]
async fn an_unrestated_trailing_eps_seen_before_the_split_day_stays_divided() {
    let here = here().await.with_key().await;
    let id = study(&here, &here.anna, "OLD.SW").await;
    let open = split_arrives(&here, "OLD.SW", &[("2027-03-13", "2.000000/1.000000")]).await;
    here.db
        .run_as_owner(
            "INSERT INTO facts (id, security_id, kind, period, revision, value, currency, \
             provider, first_seen_at) SELECT gen_random_uuid(), id, 'trailing_eps', \
             '2026-01-01/2026-12-31', 1, 11.396, 'CHF', 'eodhd', '2027-03-10T12:00:00Z' \
             FROM securities WHERE symbol = 'OLD.SW'",
        )
        .await;
    // The yearly figures are restated; the quarters still count the old shares: 1139.6 / 100.
    let mut answer = company_with_quarters("200");
    for quarter in answer["Financials"]["Balance_Sheet"]["quarterly"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        quarter["commonStockSharesOutstanding"] = json!("100");
    }
    here.eodhd.serve("OLD.SW", answer, bars());
    here.services
        .confirm_split(&here.anna, open.id)
        .await
        .unwrap();
    let after = here.services.study(&here.anna, id).await.unwrap();
    let trailing = after.trailing_eps.expect("divided by the split");
    assert_eq!(
        (trailing.value, trailing.period.as_str()),
        (d("5.698"), "2026-01-01/2026-12-31")
    );
    here.db.remove().await;
}

/// Story 3.13 (E03-REQ-170) — figures corrected or erased between the validation and the split are
/// not replaced by the split revision: the validated ones still read on the new shares, so that the
/// list gives what the same study without a correction gives. Two splits, one after the other.
#[tokio::test]
async fn the_validation_at_the_price_reads_corrected_figures_on_the_new_shares() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let plain = study(&here, &bob, "SAME.SW").await;
    let corrected = study(&here, &bob, "CORR.SW").await;
    for id in [plain, corrected] {
        // The judged growth, for the yield of the total return.
        let mut lock = here.services.take_lock(&bob, id).await.unwrap();
        let growth = judgment("projected_eps_growth_pct", "10");
        enter(&here, &bob, id, &mut lock, growth).await.unwrap();
        here.services.end_lock(&bob, id, lock.token).await.unwrap();
        validated(&here, &bob, id).await;
    }
    let at = async |id: Uuid| {
        let lines = here.services.studies(&bob).await.unwrap();
        let line = lines.into_iter().find(|l| l.line.id == id).unwrap();
        let page = here.services.study(&bob, id).await.unwrap();
        assert_eq!(
            page.validated_at_price, line.at_price,
            "the page as the list"
        );
        (line.state(), line.at_price.unwrap())
    };
    let before = at(plain).await.1;
    assert!(before.total_return.is_some() && before.range_pct.is_some());

    let mut lock = here.services.take_lock(&bob, corrected).await.unwrap();
    for (figure, year, value) in [
        ("eps", 2025, Some("10.5")),
        ("dividend_per_share", 2024, None),
        ("high_price", 2023, Some("300")),
        ("low_price", 2022, Some("90")),
    ] {
        let entry = Entry::Figure {
            figure: figure.to_string(),
            year,
            value: value.map(str::to_string),
        };
        enter(&here, &bob, corrected, &mut lock, entry)
            .await
            .unwrap();
    }
    here.services
        .end_lock(&bob, corrected, lock.token)
        .await
        .unwrap();
    // Without a split: the list keeps the validated figures.
    assert_eq!(at(corrected).await, (StudyState::Changed, before.clone()));

    let mut splits = vec![("2027-03-13", "2.000000/1.000000")];
    for shares in ["200", "207.2"] {
        let mut open = Vec::new();
        for ticker in ["SAME.SW", "CORR.SW"] {
            open.push(split_arrives(&here, ticker, &splits).await);
        }
        let waiting = at(corrected).await.1;
        assert!(waiting.provisional && waiting.split_waiting);
        for split in open {
            here.eodhd
                .serve(&split.symbol, company(shares, false), bars());
            here.services.confirm_split(&bob, split.id).await.unwrap();
        }
        let (state, same) = at(plain).await;
        assert_eq!(state, StudyState::Validated);
        assert!(!same.provisional && !same.split_waiting);
        assert_eq!(at(corrected).await, (StudyState::Changed, same.clone()));
        assert_eq!(same.position, before.position);
        assert_eq!(
            same.range_pct.unwrap().round_dp(6),
            before.range_pct.unwrap().round_dp(6)
        );
        assert_eq!(
            same.total_return.unwrap().round_dp(6),
            before.total_return.unwrap().round_dp(6)
        );
        splits.push(("2027-03-14", "1.036000/1.000000"));
    }
    here.db.remove().await;
}
