//! E04-REQ-61 to 71 — the statements phase of a run, and the new data that wait beside a study.
//! Every answer is constructed in this file in the shape of EODHD's `/fundamentals` and `/eod`, for
//! companies that do not exist; no test reaches EODHD.

mod common;

use common::eodhd::{Here, here};
use jiff::SignedDuration;
use serde_json::{Value, json};
use steadyinvest_services::{
    AccessLevel, Blocker, Caller, Entry, LockTaken, OneUpdate, Refusal, StudyRequest, StudyState,
    StudyView, blockers, study_json,
};
use uuid::Uuid;

/// One fiscal year of a constructed company: its end, sales, net profit and currency.
type Year<'a> = (&'a str, &'a str, &'a str, &'a str);

/// The fundamentals of a constructed company quoted in francs, with 100 shares, a filing date for
/// each year, and the interim rows given.
fn company(years: &[Year], filed: &[(&str, &str)], interim: &[(&str, &str, &str)]) -> Value {
    let mut income = serde_json::Map::new();
    let mut balance = serde_json::Map::new();
    let mut cash = serde_json::Map::new();
    for (end, sales, net, currency) in years {
        let filing = filed
            .iter()
            .find(|(e, _)| e == end)
            .map_or(*end, |(_, f)| f);
        income.insert(
            end.to_string(),
            json!({ "date": end, "filing_date": filing, "currency_symbol": currency,
                "totalRevenue": sales, "incomeBeforeTax": "1200", "netIncome": net }),
        );
        balance.insert(
            end.to_string(),
            json!({ "date": end, "currency_symbol": currency,
                "totalStockholderEquity": "5000", "commonStockSharesOutstanding": "100" }),
        );
        cash.insert(
            end.to_string(),
            json!({ "date": end, "dividendsPaid": "-300" }),
        );
    }
    let mut quarterly = serde_json::Map::new();
    let mut quarterly_balance = serde_json::Map::new();
    for (end, sales, net) in interim {
        quarterly.insert(
            end.to_string(),
            json!({ "date": end, "currency_symbol": "CHF", "totalRevenue": sales,
                "netIncome": net }),
        );
        quarterly_balance.insert(
            end.to_string(),
            json!({ "date": end, "commonStockSharesOutstanding": "100" }),
        );
    }
    json!({
        "General": { "Code": "X", "Name": "Constructed Results SA", "Exchange": "SW",
            "CurrencyCode": "CHF" },
        "Financials": {
            "Income_Statement": { "yearly": income, "quarterly": quarterly },
            "Balance_Sheet": { "yearly": balance, "quarterly": quarterly_balance },
            "Cash_Flow": { "yearly": cash },
        }
    })
}

/// Five years 2021 to 2025, in francs.
const FIVE: [Year; 5] = [
    ("2021-12-31", "1000", "400", "CHF"),
    ("2022-12-31", "1100", "440", "CHF"),
    ("2023-12-31", "1210", "480", "CHF"),
    ("2024-12-31", "1330", "530", "CHF"),
    ("2025-12-31", "1460", "580", "CHF"),
];

/// A bar in each year from 2021, the last one two days before the set clock (14.03.2027), so that
/// the price is fresh.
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

/// The same company a week later: 2026 published (its filing date its period end), 2024 restated.
fn with_2026() -> Vec<Year<'static>> {
    let mut years = FIVE.to_vec();
    years[3] = ("2024-12-31", "1340", "530", "CHF");
    years.push(("2026-12-31", "1600", "640", "CHF"));
    years
}

async fn fetch(here: &Here, who: &Caller, ticker: &str) {
    here.services.look_up(who, ticker).await.unwrap();
    here.services.follow(who, ticker).await.unwrap();
}

async fn study_from_fetch(here: &Here, who: &Caller, ticker: &str) -> Uuid {
    let request = StudyRequest {
        ticker: ticker.to_string(),
        ..Default::default()
    };
    here.services.create_study(who, &request).await.unwrap().id
}

fn fundamentals_asked(here: &Here, ticker: &str) -> usize {
    let path = format!("fundamentals/{ticker}");
    here.eodhd.seen().iter().filter(|s| s.path == path).count()
}

/// Seven days on, in a new provider day: the statements of the fetches of today are due.
fn a_week_later(here: &Here) {
    here.clock.advance(SignedDuration::from_hours(7 * 24));
}

/// E04-REQ-61, 62 — the statements of a security come 7 days after their last fetch, not 6, and
/// at every run once an administrator chooses daily; only an administrator chooses.
#[tokio::test]
async fn statements_come_once_a_week_or_at_every_run() {
    let here = here().await.with_key().await;
    let bars = yearly_bars();
    for ticker in ["WEEK.SW", "SIXD.SW"] {
        here.eodhd
            .serve(ticker, company(&FIVE, &[], &[]), bars.clone());
    }
    fetch(&here, &here.anna, "WEEK.SW").await;
    here.clock.advance(SignedDuration::from_hours(24));
    fetch(&here, &here.anna, "SIXD.SW").await;
    here.clock.advance(SignedDuration::from_hours(6 * 24));
    // WEEK.SW was fetched 7 days ago, SIXD.SW 6 days ago.
    let run = here.update().await;
    assert_eq!(run.stop, None);
    assert_eq!(
        fundamentals_asked(&here, "WEEK.SW"),
        2,
        "the fetch, then the run"
    );
    assert_eq!(fundamentals_asked(&here, "SIXD.SW"), 1, "the fetch alone");
    // The next day, WEEK.SW has just been fetched by the run, SIXD.SW is 7 days old.
    here.clock.advance(SignedDuration::from_hours(24));
    here.update().await;
    assert_eq!(fundamentals_asked(&here, "WEEK.SW"), 2);
    assert_eq!(fundamentals_asked(&here, "SIXD.SW"), 2);

    // Only an administrator chooses the frequency.
    for level in [AccessLevel::ReadOnly, AccessLevel::Studies] {
        let who = here.member(&format!("M{level:?}"), level).await;
        let refused = here.services.save_statement_frequency(&who, true).await;
        assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
        let refused = here.services.update_state(&who).await;
        assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");
    }
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert!(!state.statements_daily, "once a week until chosen");
    here.services
        .save_statement_frequency(&here.anna, true)
        .await
        .unwrap();
    assert!(
        here.services
            .update_state(&here.anna)
            .await
            .unwrap()
            .statements_daily
    );
    for asked in [3, 4] {
        here.update().await;
        assert_eq!(fundamentals_asked(&here, "WEEK.SW"), asked);
        assert_eq!(fundamentals_asked(&here, "SIXD.SW"), asked);
    }
    // A run of one serves its own security alone.
    let one = here
        .services
        .update_one(&here.anna, "WEEK.SW")
        .await
        .unwrap();
    assert!(matches!(one, OneUpdate::Done), "{one:?}");
    assert_eq!(fundamentals_asked(&here, "WEEK.SW"), 5);
    assert_eq!(fundamentals_asked(&here, "SIXD.SW"), 4);
    // Back to once a week.
    here.services
        .save_statement_frequency(&here.anna, false)
        .await
        .unwrap();
    here.update().await;
    assert_eq!(fundamentals_asked(&here, "WEEK.SW"), 5);
    here.db.remove().await;
}

/// E04-REQ-12, 61 — the fundamentals leave only when they and the daily prices after them fit in
/// the budget: the security bears "budget reached", and the run stops as for prices.
#[tokio::test]
async fn the_budget_holds_the_statements_before_they_leave() {
    let here = here().await.with_key().await;
    here.eodhd
        .serve("BUDG.SW", company(&FIVE, &[], &[]), yearly_bars());
    fetch(&here, &here.anna, "BUDG.SW").await;
    a_week_later(&here);
    // The split feed and the prices cost 2 calls: 10 are left, and the statements need 11.
    here.services
        .save_daily_budget(&here.anna, 12)
        .await
        .unwrap();
    let run = here.update().await;
    assert_eq!(run.stop.as_deref(), Some("budget_reached"));
    assert_eq!(fundamentals_asked(&here, "BUDG.SW"), 1, "the fetch alone");
    assert_eq!(run.calls, 2);
    let failed: Vec<_> = run
        .failed
        .iter()
        .map(|f| (f.symbol.as_str(), f.phase.as_str(), f.cause.as_str()))
        .collect();
    assert_eq!(failed, [("BUDG.SW", "statements", "budget_reached")]);
    // Its prices were read: a failure of the statements alone leaves it updated.
    assert_eq!(run.updated, 1);
    // E04-REQ-46 — "budget reached" says nothing of the ticker: the next run asks again.
    here.services
        .save_daily_budget(&here.anna, 10_000)
        .await
        .unwrap();
    let run = here.update().await;
    assert_eq!(run.stop, None);
    assert_eq!(fundamentals_asked(&here, "BUDG.SW"), 2);
    here.db.remove().await;
}

/// E04-REQ-63, 71 — new results are a period not stored before: a 2026 filed on its period end is
/// new, a 2024 filed again later is not. A draft study keeps the new year waiting too.
#[tokio::test]
async fn a_new_period_counts_and_never_a_filing_date() {
    let here = here().await.with_key().await;
    let filed = [("2024-12-31", "2025-03-01")];
    here.eodhd
        .serve("FILE.SW", company(&FIVE, &filed, &[]), yearly_bars());
    fetch(&here, &here.anna, "FILE.SW").await;
    let id = study_from_fetch(&here, &here.anna, "FILE.SW").await;
    let before = here.services.study(&here.anna, id).await.unwrap();
    assert!(
        !before.new_data.waiting(),
        "a study from a fetch uses its facts"
    );
    assert_eq!(before.state(), StudyState::Draft);
    let facts_2024 =
        |facts: &[steadyinvest_services::Fact]| facts.iter().filter(|f| f.period == "2024").count();
    let stored_2024 = facts_2024(&here.services.facts(&here.anna, "FILE.SW").await.unwrap());

    // A week later: 2024 filed anew with the same figures, 2026 filed on its period end.
    let mut years = FIVE.to_vec();
    years.push(("2026-12-31", "1600", "640", "CHF"));
    let filed = [("2024-12-31", "2027-03-10"), ("2026-12-31", "2026-12-31")];
    here.eodhd
        .serve("FILE.SW", company(&years, &filed, &[]), yearly_bars());
    a_week_later(&here);
    let run = here.update().await;
    assert_eq!(run.stop, None);
    let facts = here.services.facts(&here.anna, "FILE.SW").await.unwrap();
    assert_eq!(facts_2024(&facts), stored_2024, "no revision of 2024");
    let after = here.services.study(&here.anna, id).await.unwrap();
    let waiting: Vec<_> = after
        .new_data
        .facts
        .iter()
        .map(|f| (f.year, f.new_year))
        .collect();
    assert!(!waiting.is_empty());
    assert!(waiting.iter().all(|w| *w == (2026, true)), "{waiting:?}");
    assert_eq!(after.new_data.newest_year(), Some(2026));
    // E04-REQ-71 — a draft keeps them waiting as a validated study would.
    assert_eq!(after.stored.used, before.stored.used);
    assert_eq!(after.stored.revision.number, before.stored.revision.number);
    // The form shows no figure of 2026 but the price range of the year that the study had.
    let sales_2026 = after
        .years
        .iter()
        .filter(|y| y.year == 2026)
        .flat_map(|y| y.cells.iter())
        .any(|(kind, cell)| *kind == "sales" && cell.is_some());
    assert!(!sales_2026);
    let json = study_json(&after);
    assert_eq!(json["new_data"]["year"], 2026);
    assert_eq!(json["state"], "draft");
    here.db.remove().await;
}

/// E04-REQ-64 — interim periods are stored with their measured length: half-years served as
/// quarters are 6 months long, and a year whose periods do not add up has them "to check".
#[tokio::test]
async fn interim_periods_are_stored_measured_and_checked() {
    let here = here().await.with_key().await;
    let years = [
        ("2023-12-31", "1000", "100", "CHF"),
        ("2024-12-31", "1000", "100", "CHF"),
        ("2025-12-31", "1100", "110", "CHF"),
    ];
    // Served as quarterly: two half-years in 2024 that add up, then 2025 with a stray quarter.
    let interim = [
        ("2024-06-30", "500", "50"),
        ("2024-12-31", "500", "50"),
        ("2025-06-30", "550", "55"),
        ("2025-09-30", "250", "25"),
        ("2025-12-31", "550", "55"),
    ];
    here.eodhd
        .serve("HALF.SW", company(&years, &[], &interim), yearly_bars());
    fetch(&here, &here.anna, "HALF.SW").await;
    a_week_later(&here);
    let run = here.update().await;
    assert_eq!(run.stop, None);
    let store = here.db.shared_store().await;
    let periods = store.interim_periods("HALF.SW").await.unwrap();
    let measured: Vec<_> = periods
        .iter()
        .map(|p| (p.end.to_string(), p.months, p.measure.as_str()))
        .collect();
    assert_eq!(
        measured,
        [
            ("2024-06-30".to_string(), 6, "confirmed"),
            ("2024-12-31".to_string(), 6, "confirmed"),
            ("2025-06-30".to_string(), 6, "does_not_add_up"),
            ("2025-09-30".to_string(), 3, "does_not_add_up"),
            ("2025-12-31".to_string(), 3, "does_not_add_up"),
        ]
    );
    assert!(periods.iter().all(|p| p.revision == 1));
    assert_eq!(periods[0].currency.as_deref(), Some("CHF"));
    // The same answer again stores nothing new.
    here.services
        .save_statement_frequency(&here.anna, true)
        .await
        .unwrap();
    here.update().await;
    let again = store.interim_periods("HALF.SW").await.unwrap();
    assert_eq!(again, periods);
    here.db.remove().await;
}

/// An entry under the lock, which moves the version on.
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

/// Check each figure that blocks, give the judgments, the rationale, and validate.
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
        enter(here, who, id, &mut lock, judgment).await;
    }
    let rationale = Entry::Rationale {
        text: "Steady.".to_string(),
    };
    let mut view = enter(here, who, id, &mut lock, rationale).await;
    for blocker in blockers(&view) {
        if let Blocker::Suspicious { figure, year } = blocker {
            let check = Entry::Check {
                figure: figure.to_string(),
                year,
                checked: true,
            };
            view = enter(here, who, id, &mut lock, check).await;
        }
    }
    assert_eq!(blockers(&view), [], "nothing blocks");
    let view = here
        .services
        .validate(who, id, lock.token, lock.version)
        .await
        .unwrap();
    assert_eq!(view.state(), StudyState::Validated);
    here.services.end_lock(who, id, lock.token).await.unwrap();
}

/// What a run may not touch of a study, as rows.
async fn study_rows(here: &Here) -> Vec<String> {
    let mut rows = Vec::new();
    for table in [
        "studies",
        "study_revisions",
        "study_revision_facts",
        "study_validations",
        "study_edit_sessions",
    ] {
        rows.push(here.db.digest(table).await);
    }
    rows
}

/// E04-REQ-65, 66, 69, 70, INV-1 — a run brings 2026 and a restated 2024 to a validated study: its
/// revision, its facts, its judgments, its zone, its verdict and its state stay; "New data waiting"
/// is read from the facts, the list and the watchlist mark it, and `services` gives both results.
#[tokio::test]
async fn a_validated_study_keeps_its_verdict_beside_new_results() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    here.eodhd
        .serve("KEEP.SW", company(&FIVE, &[], &[]), yearly_bars());
    fetch(&here, &bob, "KEEP.SW").await;
    let id = study_from_fetch(&here, &bob, "KEEP.SW").await;
    validated(&here, &bob, id).await;
    let before = here.services.study(&bob, id).await.unwrap();
    let rows = study_rows(&here).await;

    // The same day, statements at every run: the price and its age stay as they were.
    here.eodhd
        .serve("KEEP.SW", company(&with_2026(), &[], &[]), yearly_bars());
    here.services
        .save_statement_frequency(&here.anna, true)
        .await
        .unwrap();
    let run = here.update().await;
    assert_eq!(run.stop, None);
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    assert_eq!(fundamentals_asked(&here, "KEEP.SW"), 2);

    // INV-1, E04-REQ-66 — no study row is written, no revision, no validation.
    assert_eq!(study_rows(&here).await, rows);
    let after = here.services.study(&bob, id).await.unwrap();
    assert_eq!(after.stored.revision, before.stored.revision);
    assert_eq!(
        after.stored.revision.judgment,
        before.stored.revision.judgment
    );
    assert_eq!(after.stored.used, before.stored.used);
    // E04-REQ-65, 70 — the facts in use, the zone, the verdict and the validation stay.
    assert_eq!(after.years, before.years);
    assert_eq!(after.state(), StudyState::Validated);
    let (now, then) = (study_json(&after), study_json(&before));
    assert_eq!(now["verdict"], then["verdict"]);
    assert_eq!(now["figures"], then["figures"]);
    assert_eq!(now["state"], "validated");
    // E04-REQ-66, 67 — computed from the facts: 2026 new, the sales of 2024 revised.
    let waiting = &after.new_data;
    assert_eq!(waiting.newest_year(), Some(2026));
    assert!(waiting.facts.iter().any(|f| f.year == 2026 && f.new_year));
    let revised: Vec<_> = waiting.facts.iter().filter(|f| !f.new_year).collect();
    assert_eq!(revised.len(), 1, "{revised:?}");
    assert_eq!((revised[0].kind, revised[0].year), ("sales", 2024));
    assert!(revised[0].in_use.is_some());
    let line = now["new_data"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["kind"] == "sales" && l["year"] == 2024)
        .cloned()
        .unwrap();
    assert_eq!(line["in_use"]["value"], "1330");
    assert_eq!(line["waiting"]["value"], "1340");
    // E04-REQ-68 — the list and the watchlist mark it.
    let listed = here.services.studies(&bob).await.unwrap();
    assert!(
        listed
            .iter()
            .find(|s| s.line.id == id)
            .unwrap()
            .new_data
            .waiting()
    );
    let watched = here.services.watched(&bob).await.unwrap();
    let line = watched.lines.iter().find(|l| l.line.symbol == "KEEP.SW");
    assert!(line.unwrap().new_data);
    // E04-REQ-69, 70 — both results from the same judgments; the confirmed one is the one shown.
    let results = here.services.study_results(&bob, id).await.unwrap();
    let confirmed = results.confirmed.expect("the confirmed result");
    let latest = results
        .latest_data
        .expect("the result with the latest data");
    assert_eq!(Some(&confirmed.record), after.record.as_ref());
    assert_eq!(Some(&confirmed.outputs), after.outputs.as_ref());
    assert_ne!(
        latest.series, confirmed.series,
        "2026 counts with the latest data"
    );
    assert!(latest.series.iter().any(|y| y.year == 2026));
    // A read-only member reads it too.
    let reader = here.member("Rita", AccessLevel::ReadOnly).await;
    assert!(here.services.study_results(&reader, id).await.is_ok());
    here.db.remove().await;
}

/// E04-REQ-61 — a figure typed over a fetched one, fetched again unchanged, adds no revision and
/// waits for nothing; a provider that restates it later makes it wait.
#[tokio::test]
async fn a_typed_figure_fetched_again_unchanged_waits_for_nothing() {
    let here = here().await.with_key().await;
    here.eodhd
        .serve("TYPE.SW", company(&FIVE, &[], &[]), yearly_bars());
    fetch(&here, &here.anna, "TYPE.SW").await;
    let id = study_from_fetch(&here, &here.anna, "TYPE.SW").await;
    let lock = here.services.take_lock(&here.anna, id).await.unwrap();
    let figure = Entry::Figure {
        figure: "sales".to_string(),
        year: 2023,
        value: Some("1250".to_string()),
    };
    here.services
        .enter(&here.anna, id, lock.token, lock.version, &figure)
        .await
        .unwrap();
    here.services
        .end_lock(&here.anna, id, lock.token)
        .await
        .unwrap();
    let revisions = async || {
        let facts = here.services.facts(&here.anna, "TYPE.SW").await.unwrap();
        facts
            .iter()
            .filter(|f| f.kind == "sales" && f.period == "2023")
            .count()
    };
    assert_eq!(revisions().await, 2);
    a_week_later(&here);
    here.update().await;
    assert_eq!(revisions().await, 2, "the provider says what it said");
    let view = here.services.study(&here.anna, id).await.unwrap();
    assert!(!view.new_data.waiting(), "{:?}", view.new_data);

    let mut years = FIVE.to_vec();
    years[2] = ("2023-12-31", "1215", "480", "CHF");
    here.eodhd
        .serve("TYPE.SW", company(&years, &[], &[]), yearly_bars());
    a_week_later(&here);
    here.update().await;
    assert_eq!(revisions().await, 3);
    let view = here.services.study(&here.anna, id).await.unwrap();
    let waiting: Vec<_> = view
        .new_data
        .facts
        .iter()
        .map(|f| (f.kind, f.year))
        .collect();
    assert_eq!(waiting, [("sales", 2023)]);
    assert_eq!(view.new_data.newest_year(), None, "a revised figure");

    // A member types 1300; the provider then says 1300 too: no revision, nothing waits.
    let lock = here.services.take_lock(&here.anna, id).await.unwrap();
    let figure = Entry::Figure {
        figure: "sales".to_string(),
        year: 2023,
        value: Some("1300".to_string()),
    };
    here.services
        .enter(&here.anna, id, lock.token, lock.version, &figure)
        .await
        .unwrap();
    here.services
        .end_lock(&here.anna, id, lock.token)
        .await
        .unwrap();
    assert_eq!(revisions().await, 4);
    years[2] = ("2023-12-31", "1300", "480", "CHF");
    here.eodhd
        .serve("TYPE.SW", company(&years, &[], &[]), yearly_bars());
    a_week_later(&here);
    here.update().await;
    assert_eq!(
        revisions().await,
        4,
        "the provider says what the member typed"
    );
    let view = here.services.study(&here.anna, id).await.unwrap();
    assert!(!view.new_data.waiting(), "{:?}", view.new_data);
    here.db.remove().await;
}

/// E04-REQ-27, 61 and the split rule — a security whose split feed this run could not read, or
/// whose split waits, gets no statements; three answers 403 in a row end the statements phase
/// alone, with `statements_not_in_plan` for the securities left.
#[tokio::test]
async fn statements_wait_for_the_split_feed_and_a_refused_plan_ends_their_phase() {
    let here = here().await.with_key().await;
    let tickers = ["AAA.SW", "BBB.SW", "CCC.SW", "DDD.SW", "EEE.SW", "FFF.SW"];
    for ticker in tickers {
        here.eodhd
            .serve(ticker, company(&FIVE, &[], &[]), yearly_bars());
        fetch(&here, &here.anna, ticker).await;
    }
    a_week_later(&here);
    // AAA.SW: its split feed fails. BBB.SW: a new split waits. CCC.SW to EEE.SW: no fundamentals
    // in the subscription.
    here.eodhd.fail_splits("AAA.SW", 500);
    here.eodhd.serve_splits("BBB.SW", &[("2027-03-01", "2/1")]);
    for ticker in ["CCC.SW", "DDD.SW", "EEE.SW"] {
        here.eodhd.fail_fundamentals(ticker, Some(403));
    }
    let run = here.update().await;
    assert_eq!(run.stop, None, "the run ends: the prices stay");
    for ticker in ["AAA.SW", "BBB.SW"] {
        assert_eq!(
            fundamentals_asked(&here, ticker),
            1,
            "{ticker}: the fetch alone"
        );
    }
    assert_eq!(
        fundamentals_asked(&here, "FFF.SW"),
        1,
        "after three refusals"
    );
    let statements: Vec<_> = run
        .failed
        .iter()
        .filter(|f| f.phase == "statements")
        .map(|f| (f.symbol.as_str(), f.cause.as_str()))
        .collect();
    assert_eq!(
        statements,
        [
            ("CCC.SW", "not_in_plan"),
            ("DDD.SW", "not_in_plan"),
            ("EEE.SW", "not_in_plan"),
            ("FFF.SW", "statements_not_in_plan"),
        ]
    );
    // A security whose statements were not asked, or whose phase ended before it, is due again
    // at the next run (E04-REQ-46). An answer about the ticker counts as a reading: a lasting
    // refusal costs its 11 calls once a week, not at every run.
    for ticker in ["CCC.SW", "DDD.SW", "EEE.SW"] {
        here.eodhd.fail_fundamentals(ticker, None);
    }
    here.eodhd.answer_splits("AAA.SW");
    here.clock.advance(SignedDuration::from_hours(24));
    here.update().await;
    for ticker in ["AAA.SW", "FFF.SW"] {
        assert_eq!(fundamentals_asked(&here, ticker), 2, "{ticker}");
    }
    for ticker in ["CCC.SW", "DDD.SW", "EEE.SW"] {
        assert_eq!(
            fundamentals_asked(&here, ticker),
            2,
            "{ticker}: refused a day ago"
        );
    }
    assert_eq!(
        fundamentals_asked(&here, "BBB.SW"),
        1,
        "its split still waits"
    );
    here.clock.advance(SignedDuration::from_hours(6 * 24));
    here.update().await;
    assert_eq!(
        fundamentals_asked(&here, "CCC.SW"),
        3,
        "7 days after the refusal"
    );
    here.db.remove().await;
}

/// E04-REQ-61 (reviews of PR #333, B10, and #334, point 5) — a transient answer 500 of
/// `/fundamentals` says nothing lasting of the ticker: its statements are asked again at the next
/// run, where an answer 404, or another 4xx such as 422, waits its 7 days.
#[tokio::test]
async fn a_failing_provider_retries_the_statements_and_an_unknown_ticker_waits_a_week() {
    let here = here().await.with_key().await;
    for ticker in ["FIVE.SW", "GONE.SW", "FOUR.SW"] {
        here.eodhd
            .serve(ticker, company(&FIVE, &[], &[]), yearly_bars());
        fetch(&here, &here.anna, ticker).await;
    }
    a_week_later(&here);
    here.eodhd.fail_fundamentals("FIVE.SW", Some(500));
    here.eodhd.fail_fundamentals("GONE.SW", Some(404));
    here.eodhd.fail_fundamentals("FOUR.SW", Some(422));
    let run = here.update().await;
    let mut statements: Vec<_> = run
        .failed
        .iter()
        .filter(|f| f.phase == "statements")
        .map(|f| (f.symbol.as_str(), f.cause.as_str()))
        .collect();
    statements.sort();
    assert_eq!(
        statements,
        [
            ("FIVE.SW", "provider_error"),
            ("FOUR.SW", "provider_refused"),
            ("GONE.SW", "unknown_ticker")
        ]
    );
    for ticker in ["FIVE.SW", "GONE.SW", "FOUR.SW"] {
        here.eodhd.fail_fundamentals(ticker, None);
    }
    here.clock.advance(SignedDuration::from_hours(24));
    here.update().await;
    assert_eq!(
        fundamentals_asked(&here, "FIVE.SW"),
        3,
        "asked again a day later"
    );
    assert_eq!(
        fundamentals_asked(&here, "GONE.SW"),
        2,
        "an answer about the ticker"
    );
    assert_eq!(
        fundamentals_asked(&here, "FOUR.SW"),
        2,
        "another refusal 4xx is an answer too"
    );
    here.db.remove().await;
}

/// E04-REQ-53 — the currency of the statements that a run brings counts as in use: the next run
/// asks its rate to CHF.
#[tokio::test]
async fn the_currency_of_new_statements_feeds_the_rates_in_use() {
    let here = here().await.with_key().await;
    here.eodhd
        .serve("CURR.SW", company(&FIVE, &[], &[]), yearly_bars());
    fetch(&here, &here.anna, "CURR.SW").await;
    let state = here.services.update_state(&here.anna).await.unwrap();
    assert!(state.rates.is_empty(), "francs only");
    let mut years = FIVE.to_vec();
    years.push(("2026-12-31", "1600", "640", "EUR"));
    here.eodhd
        .serve("CURR.SW", company(&years, &[], &[]), yearly_bars());
    a_week_later(&here);
    here.update().await;
    let state = here.services.update_state(&here.anna).await.unwrap();
    let currencies: Vec<_> = state.rates.iter().map(|r| r.currency.as_str()).collect();
    assert_eq!(currencies, ["EUR"]);
    here.db.remove().await;
}

/// E03-REQ-129, story 3.10 review — a study reads the interim periods known at its revision: a run
/// that brings periods which do not add up makes nothing suspicious until a member writes a new
/// revision, and that revision flags the sales and EPS of their fiscal year. Constructed (PERI.SW).
#[tokio::test]
async fn interim_periods_count_from_the_revision_that_reads_them() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    here.eodhd
        .serve("PERI.SW", company(&FIVE, &[], &[]), yearly_bars());
    fetch(&here, &bob, "PERI.SW").await;
    let id = study_from_fetch(&here, &bob, "PERI.SW").await;
    validated(&here, &bob, id).await;

    // Two half-years in 2024 that add up, then 2025 with a stray quarter.
    let interim = [
        ("2024-06-30", "665", "265"),
        ("2024-12-31", "665", "265"),
        ("2025-06-30", "730", "290"),
        ("2025-09-30", "300", "100"),
        ("2025-12-31", "730", "290"),
    ];
    here.eodhd
        .serve("PERI.SW", company(&FIVE, &[], &interim), yearly_bars());
    // An hour after the validation (the test clock stands still otherwise).
    here.clock.advance(SignedDuration::from_hours(1));
    here.services
        .save_statement_frequency(&here.anna, true)
        .await
        .unwrap();
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let store = here.db.shared_store().await;
    let periods = store.interim_periods("PERI.SW").await.unwrap();
    assert!(
        periods
            .iter()
            .any(|p| p.measure == "does_not_add_up" && p.fiscal_year == Some(2025))
    );

    // The run alone: still validated, nothing suspicious.
    let after = here.services.study(&bob, id).await.unwrap();
    assert_eq!(after.flags, []);
    assert_eq!(after.state(), StudyState::Validated);

    // A member's revision reads them: sales and EPS of 2025 are suspicious.
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    let rationale = Entry::Rationale {
        text: "Steady, read again.".to_string(),
    };
    let view = enter(&here, &bob, id, &mut lock, rationale).await;
    let flagged: Vec<_> = view.flags.iter().map(|f| (f.figure, f.year)).collect();
    assert_eq!(flagged, [("sales", 2025), ("eps", 2025)]);
    assert!(blockers(&view).contains(&Blocker::Suspicious {
        figure: "sales",
        year: 2025
    }));
    here.db.remove().await;
}

/// Story 7 (E01-REQ-30, 31, 34, ssg-1.8.0) — the sales projection starts from the trailing twelve
/// months of sales written at the fetch with the trailing EPS, from the same quarters: 380 + 390 +
/// 400 + 410 = 1 580 to 30.09.2026 (fiscal year 2025: 1 460). A validation recorded under
/// ssg-1.7.0 keeps its frozen verdict and its reading at the price. Constructed (TTMS.SW).
#[tokio::test]
async fn the_sales_projection_starts_from_the_stored_quarters() {
    use steadyinvest_core::ssg::{ProjectionStart, StartFallback};
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    here.eodhd
        .serve("TTMS.SW", company(&FIVE, &[], &[]), yearly_bars());
    fetch(&here, &bob, "TTMS.SW").await;
    let id = study_from_fetch(&here, &bob, "TTMS.SW").await;
    validated(&here, &bob, id).await;
    // A validation recorded under the method before (review of #378): it stays frozen.
    here.db
        .run_as_owner(
            r#"UPDATE study_validations SET verdict = verdict || '{"method_version": "ssg-1.7.0"}'::jsonb"#,
        )
        .await;
    let before = here.services.study(&bob, id).await.unwrap();
    let frozen = before.stored.validation.as_ref().unwrap().verdict.clone();
    assert!(frozen.contains("ssg-1.7.0"), "{frozen}");
    let growth = &before.outputs.as_ref().unwrap().growth;
    let sales = growth.sales_start.as_ref().unwrap();
    assert_eq!(sales.basis, ProjectionStart::LatestFiscalYear);
    assert_eq!(sales.value.to_string(), "1460");
    assert_eq!(sales.fallback, Some(StartFallback::NoTtm));

    // The four quarters of 2025 add up to the year (1 460 and 580); three of 2026 follow.
    let interim = [
        ("2025-03-31", "350", "140"),
        ("2025-06-30", "360", "145"),
        ("2025-09-30", "370", "145"),
        ("2025-12-31", "380", "150"),
        ("2026-03-31", "390", "150"),
        ("2026-06-30", "400", "150"),
        ("2026-09-30", "410", "150"),
    ];
    here.eodhd
        .serve("TTMS.SW", company(&FIVE, &[], &interim), yearly_bars());
    here.clock.advance(SignedDuration::from_hours(1));
    here.services
        .save_statement_frequency(&here.anna, true)
        .await
        .unwrap();
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);

    let after = here.services.study(&bob, id).await.unwrap();
    // No new revision: the facts of the run serve the draft.
    assert_eq!(after.stored.revision.number, before.stored.revision.number);
    let growth = &after.outputs.as_ref().unwrap().growth;
    let sales = growth.sales_start.as_ref().unwrap();
    assert_eq!(sales.basis, ProjectionStart::TrailingTwelveMonths);
    assert_eq!(sales.value.to_string(), "1580");
    assert_eq!(sales.year, 2025);
    assert_eq!(sales.period_end.as_deref(), Some("2026-09-30"));
    assert_eq!(sales.fallback, None);
    // The trailing EPS ends on the same day: (150 × 4) / 100 shares.
    let eps = after.trailing_eps.as_ref().unwrap();
    assert_eq!(eps.period, "2025-10-01/2026-09-30");
    let json = study_json(&after);
    assert_eq!(
        json["figures"]["s1"]["sales_start"]["basis"],
        "trailing_twelve_months"
    );
    assert_eq!(
        json["figures"]["s1"]["sales_start"]["period_end"],
        "2026-09-30"
    );

    // E01-REQ-34 — the validation does not move: its frozen verdict, its state, its reading.
    assert_eq!(after.state(), StudyState::Validated);
    assert_eq!(
        after.stored.validation.as_ref().map(|v| &v.verdict),
        before.stored.validation.as_ref().map(|v| &v.verdict)
    );
    let (was, is) = (
        before.validated_at_price.as_ref().unwrap(),
        after.validated_at_price.as_ref().unwrap(),
    );
    assert_eq!(
        (is.position, is.ratio, is.range_pct),
        (was.position, was.ratio, was.range_pct)
    );
    assert_eq!(after.stored.validation.as_ref().unwrap().verdict, frozen);

    // The fourth quarter with a share count far off (ABB's case): no trailing EPS can be written,
    // so no trailing sales either, and both starts stay on 30.09.2026 — never two dates.
    let mut later = interim.to_vec();
    later.push(("2026-12-31", "420", "150"));
    let mut served = company(&FIVE, &[], &later);
    served["Financials"]["Balance_Sheet"]["quarterly"]["2026-12-31"]["commonStockSharesOutstanding"] =
        json!("200");
    here.eodhd.serve("TTMS.SW", served, yearly_bars());
    here.clock.advance(SignedDuration::from_hours(7 * 24));
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let store = here.db.shared_store().await;
    let periods = store.interim_periods("TTMS.SW").await.unwrap();
    assert_eq!(periods.last().unwrap().end.to_string(), "2026-12-31");
    let last = here.services.study(&bob, id).await.unwrap();
    assert_eq!(
        last.trailing_eps.as_ref().unwrap().period,
        "2025-10-01/2026-09-30"
    );
    let growth = &last.outputs.as_ref().unwrap().growth;
    let sales = growth.sales_start.as_ref().unwrap();
    assert_eq!(sales.basis, ProjectionStart::TrailingTwelveMonths);
    assert_eq!(sales.period_end.as_deref(), Some("2026-09-30"));
    assert_eq!(sales.value.to_string(), "1580");
    here.db.remove().await;
}

/// E03-REQ-123, 126, story 3.10 review — ten years 2016 to 2025 in a validated study: a run that
/// brings 2026 moves nothing; the member's Apply of the 2026 figures moves the window to 2017–2026.
/// Constructed (MOVE.SW).
#[tokio::test]
async fn the_window_moves_only_when_a_member_applies_a_new_year() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let ten: Vec<(String, String, String)> = (2016..=2025)
        .map(|y| {
            let step = y - 2016;
            (
                format!("{y}-12-31"),
                (1000 + 50 * step).to_string(),
                (400 + 20 * step).to_string(),
            )
        })
        .collect();
    let years = |extra: bool| -> Vec<Year> {
        let mut out: Vec<Year> = ten
            .iter()
            .map(|(e, s, n)| (e.as_str(), s.as_str(), n.as_str(), "CHF"))
            .collect();
        if extra {
            out.push(("2026-12-31", "1500", "600", "CHF"));
        }
        out
    };
    here.eodhd
        .serve("MOVE.SW", company(&years(false), &[], &[]), yearly_bars());
    fetch(&here, &bob, "MOVE.SW").await;
    let id = study_from_fetch(&here, &bob, "MOVE.SW").await;
    validated(&here, &bob, id).await;
    let first = |view: &StudyView| view.years.first().map(|y| y.year);
    let has_sales = |view: &StudyView, year: i32| {
        view.years
            .iter()
            .any(|y| y.year == year && y.cells.iter().any(|(k, c)| *k == "sales" && c.is_some()))
    };
    let before = here.services.study(&bob, id).await.unwrap();
    assert_eq!(first(&before), Some(2016));

    here.eodhd
        .serve("MOVE.SW", company(&years(true), &[], &[]), yearly_bars());
    here.services
        .save_statement_frequency(&here.anna, true)
        .await
        .unwrap();
    let run = here.update().await;
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    let after = here.services.study(&bob, id).await.unwrap();
    assert_eq!(first(&after), Some(2016), "a run moves nothing");
    assert!(!has_sales(&after, 2026));
    assert_eq!(after.state(), StudyState::Validated);

    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    let mut view = after;
    for kind in ["sales", "eps"] {
        let fact = view
            .new_data
            .facts
            .iter()
            .find(|f| f.kind == kind && f.year == 2026)
            .unwrap_or_else(|| panic!("{kind} 2026 waits"))
            .fact;
        let apply = Entry::Apply {
            figure: kind.to_string(),
            year: 2026,
            fact,
        };
        view = enter(&here, &bob, id, &mut lock, apply).await;
    }
    assert_eq!(first(&view), Some(2017), "the member's Apply moves it");
    assert!(has_sales(&view, 2026));
    here.db.remove().await;
}
