//! The rates phase of a run (epic 4, story 5), against the stand-in for EODHD: the closing rate to
//! CHF of each currency in use, one request each, from its latest stored session. The answers for a
//! pair are constructed in the shape of EODHD's `/eod` (no recorded answer of a pair exists); no
//! test reaches the real service.

mod common;

use common::eodhd::{Here, bars, closes, fundamentals, here};
use jiff::SignedDuration;
use serde_json::Value;
use std::time::Duration;
use steadyinvest_services::{AccessLevel, OneUpdate, RunLine};

/// The pause of a run while no administrator saved one (E04-REQ-100).
const RUN_PAUSE: Duration = Duration::from_secs(5);

/// A company quoted in `quote` that reports in `statements`, fetched and followed.
async fn followed(here: &Here, ticker: &str, quote: &str, statements: &str) {
    let mut company = fundamentals("Example Company", statements, "900");
    company["General"]["CurrencyCode"] = Value::from(quote);
    here.eodhd.serve(ticker, company, bars("51"));
    here.services.look_up(&here.anna, ticker).await.unwrap();
    here.services.follow(&here.anna, ticker).await.unwrap();
}

/// The pair of `currency` on the stand-in, in EODHD's symbol.
fn pair(currency: &str) -> String {
    format!("{currency}CHF.FOREX")
}

/// The requests of the run that the stand-in saw after `before`, by path.
fn asked(here: &Here, before: usize) -> Vec<(String, Option<String>)> {
    let seen = here.eodhd.seen();
    seen[before..]
        .iter()
        .map(|s| (s.path.clone(), s.from.clone()))
        .collect()
}

/// Each currency of the page with its latest rate and session, as strings.
async fn shown(here: &Here) -> Vec<(String, Option<(String, String)>)> {
    let state = here.services.update_state(&here.anna).await.unwrap();
    state
        .rates
        .into_iter()
        .map(|line| {
            let latest = line
                .latest
                .map(|r| (r.rate.to_string(), r.session.to_string()));
            (line.currency, latest)
        })
        .collect()
}

fn rates_failed(run: &RunLine) -> Vec<(&str, &str)> {
    run.rates_failed
        .iter()
        .map(|f| (f.currency.as_str(), f.cause.as_str()))
        .collect()
}

/// E04-REQ-52, 53, 58, INV-5 — NOVN.SW (CHF, reports in USD), ASML.AS (EUR, EUR) and a London line
/// in pence: one request for each of USD, EUR and GBP, none for CHF, each after the pause of a run;
/// the rates stored as exact decimals with their sessions, oldest first.
#[tokio::test]
async fn each_currency_in_use_gets_its_rate_to_chf() {
    let here = here().await.with_key().await;
    followed(&here, "NOVN.SW", "CHF", "USD").await;
    followed(&here, "ASML.AS", "EUR", "EUR").await;
    followed(&here, "ULVR.LSE", "GBX", "GBP").await;
    let usd = [("2027-03-10", "0.8812"), ("2027-03-12", "0.88150")];
    here.eodhd.serve_prices(&pair("USD"), closes(&usd));
    // Out of order: stored oldest first all the same.
    let eur = [("2027-03-12", "0.9421"), ("2027-03-11", "0.9410")];
    here.eodhd.serve_prices(&pair("EUR"), closes(&eur));
    let gbp = [("2027-03-12", "1.1230")];
    here.eodhd.serve_prices(&pair("GBP"), closes(&gbp));
    assert_eq!(
        here.services.update_state(&here.anna).await.unwrap().rates[0].latest,
        None,
        "absent before the first run, never zero"
    );
    let before = here.eodhd.seen().len();
    let run = here.update().await;
    assert_eq!((run.stop.as_deref(), rates_failed(&run)), (None, vec![]));
    let rates: Vec<_> = asked(&here, before)
        .into_iter()
        .filter(|(path, _)| path.ends_with(".FOREX"))
        .collect();
    // No rate stored yet: ten years back, like the first closes of a security.
    let from = Some("2017-03-14".to_string());
    assert_eq!(
        rates,
        [
            ("eod/EURCHF.FOREX".to_string(), from.clone()),
            ("eod/GBPCHF.FOREX".to_string(), from.clone()),
            ("eod/USDCHF.FOREX".to_string(), from),
        ]
    );
    assert!(here.eodhd.seen().iter().all(|s| !s.path.contains("CHFCHF")));
    // The same line as every request of a run: one at a time, each after the pause.
    let seen = here.eodhd.seen();
    for pair in seen[before..].windows(2) {
        assert!(pair[1].started >= pair[0].ended + RUN_PAUSE, "{pair:?}");
        assert_eq!(pair[1].under_way, 1);
    }
    assert_eq!(run.calls, 9, "three split feeds, three closes, three rates");
    // The closes repeat what the members' fetches stored: only the rates are brought.
    let (first, last) = run.sessions.unwrap();
    assert_eq!(
        (first.to_string(), last.to_string()),
        ("2027-03-10".into(), "2027-03-12".into())
    );
    assert_eq!(
        shown(&here).await,
        [
            ("EUR".into(), Some(("0.9421".into(), "2027-03-12".into()))),
            ("GBP".into(), Some(("1.1230".into(), "2027-03-12".into()))),
            ("USD".into(), Some(("0.88150".into(), "2027-03-12".into()))),
        ]
    );
    let store = here.db.shared_store().await;
    // Inserted oldest first: each identifier is later than the one before it.
    let disorder = "SELECT FROM (SELECT session_date, \
         lag(session_date) OVER (PARTITION BY base_currency ORDER BY id) AS before \
         FROM exchange_rates) x WHERE before >= session_date";
    assert_eq!(store.run_as_application(disorder).await.unwrap(), 0);
    let numeric = "SELECT FROM information_schema.columns WHERE table_name = 'exchange_rates' \
         AND column_name = 'rate' AND data_type = 'numeric'";
    assert_eq!(store.run_as_application(numeric).await.unwrap(), 1);
    let all = "SELECT FROM exchange_rates WHERE quote_currency = 'CHF' AND run_id IS NOT NULL";
    assert_eq!(store.run_as_application(all).await.unwrap(), 5);
    here.db.remove().await;
}

/// E04-REQ-52, 57, INV-4 — the next run asks each rate from its latest stored session, that session
/// included; a corrected rate adds a revision and keeps the earlier one.
#[tokio::test]
async fn the_next_run_resumes_each_rate_and_a_correction_adds_a_revision() {
    let here = here().await.with_key().await;
    followed(&here, "NOVN.SW", "CHF", "USD").await;
    let usd = [("2027-03-11", "0.8812"), ("2027-03-12", "0.8815")];
    here.eodhd.serve_prices(&pair("USD"), closes(&usd));
    here.update().await;
    let usd = [
        ("2027-03-12", "0.8816"),
        ("2027-03-15", "0.8820"),
        ("2027-03-16", "0.8790"),
    ];
    here.eodhd.serve_prices(&pair("USD"), closes(&usd));
    here.clock.advance(SignedDuration::from_hours(80));
    let before = here.eodhd.seen().len();
    let run = here.update().await;
    let asked = asked(&here, before);
    let rate = asked.iter().find(|(p, _)| p == "eod/USDCHF.FOREX").unwrap();
    assert_eq!(rate.1.as_deref(), Some("2027-03-12"));
    assert_eq!(
        asked.iter().filter(|(p, _)| p.ends_with(".FOREX")).count(),
        1
    );
    // The repeated session is no session brought: the log names 15 and 16 (E04-REQ-60).
    let (first, last) = run.sessions.unwrap();
    assert_eq!(
        (first.to_string(), last.to_string()),
        ("2027-03-15".into(), "2027-03-16".into())
    );
    let store = here.db.shared_store().await;
    let revised = "SELECT FROM exchange_rates WHERE base_currency = 'USD' \
         AND session_date = '2027-03-12' AND revision IN (1, 2)";
    assert_eq!(store.run_as_application(revised).await.unwrap(), 2);
    assert_eq!(
        shown(&here).await,
        [("USD".into(), Some(("0.8790".into(), "2027-03-16".into())))]
    );
    here.db.remove().await;
}

/// E04-REQ-55 — the stand-in refuses the EUR pair: the last EUR rate and its date stay, the cause
/// is in the log, and USD is updated.
#[tokio::test]
async fn a_refused_rate_keeps_the_last_one_and_names_its_cause() {
    let here = here().await.with_key().await;
    followed(&here, "NOVN.SW", "CHF", "USD").await;
    followed(&here, "ASML.AS", "EUR", "EUR").await;
    here.eodhd
        .serve_prices(&pair("EUR"), closes(&[("2027-03-12", "0.9421")]));
    here.eodhd
        .serve_prices(&pair("USD"), closes(&[("2027-03-12", "0.8815")]));
    here.update().await;
    here.clock.advance(SignedDuration::from_hours(24));
    here.eodhd.fail(&pair("EUR"), Some(403));
    here.eodhd
        .serve_prices(&pair("USD"), closes(&[("2027-03-15", "0.8830")]));
    let run = here.update().await;
    assert_eq!(rates_failed(&run), [("EUR", "not_in_plan")]);
    assert_eq!(run.stop, None, "one refused rate does not stop the run");
    assert_eq!(run.updated, 2, "the securities are updated");
    assert_eq!(
        shown(&here).await,
        [
            ("EUR".into(), Some(("0.9421".into(), "2027-03-12".into()))),
            ("USD".into(), Some(("0.8830".into(), "2027-03-15".into()))),
        ]
    );
    // A pair EODHD does not know, or that gives no rate, names itself too.
    here.eodhd.fail(&pair("EUR"), None);
    here.eodhd.know(&pair("EUR"), None);
    here.eodhd.serve_prices(&pair("USD"), closes(&[]));
    let run = here.update().await;
    assert_eq!(
        rates_failed(&run),
        [("EUR", "unknown_ticker"), ("USD", "no_close")]
    );
    // The watchlist reads splits and prices only: a failed rate marks no security.
    let lines = here.services.last_updates(&here.anna).await.unwrap();
    assert!(lines.values().all(|line| line.failed.is_none()));
    here.db.remove().await;
}

/// The run of one security, or of a selection, asks the rates of its own currencies only; a read-only
/// member reads the page of no rate.
#[tokio::test]
async fn one_security_asks_its_own_currencies() {
    let here = here().await.with_key().await;
    followed(&here, "NOVN.SW", "CHF", "USD").await;
    followed(&here, "ASML.AS", "EUR", "EUR").await;
    here.eodhd
        .serve_prices(&pair("USD"), closes(&[("2027-03-12", "0.8815")]));
    here.eodhd
        .serve_prices(&pair("EUR"), closes(&[("2027-03-12", "0.9421")]));
    let before = here.eodhd.seen().len();
    let done = here.services.update_one(&here.anna, "NOVN.SW").await;
    assert_eq!(done.unwrap(), OneUpdate::Done);
    let paths: Vec<_> = asked(&here, before).into_iter().map(|a| a.0).collect();
    assert_eq!(paths, ["splits/NOVN.SW", "eod/NOVN.SW", "eod/USDCHF.FOREX"]);
    let iris = here.member("Iris", AccessLevel::ReadOnly).await;
    assert!(here.services.update_state(&iris).await.is_err());
    here.db.remove().await;
}

/// E04-REQ-59 — the budget stops a run after the price of the second security: the rates phase
/// sends nothing, and the next run asks the third security and the rate from their latest stored
/// sessions.
#[tokio::test]
async fn a_run_stopped_by_the_budget_resumes_from_the_latest_stored_sessions() {
    let here = here().await.with_key().await;
    here.empty_study("A.SW").await;
    here.empty_study("B.SW").await;
    followed(&here, "C.SW", "USD", "USD").await;
    let first = closes(&[("2027-03-11", "50"), ("2027-03-12", "51")]);
    for ticker in ["A.SW", "B.SW", "C.SW", "USDCHF.FOREX"] {
        here.eodhd.serve_prices(ticker, first.clone());
    }
    here.update().await;
    let next = closes(&[("2027-03-12", "51"), ("2027-03-15", "52")]);
    for ticker in ["A.SW", "B.SW", "C.SW", "USDCHF.FOREX"] {
        here.eodhd.serve_prices(ticker, next.clone());
    }
    // Three split feeds and two prices.
    here.clock.advance(SignedDuration::from_hours(24));
    here.services
        .save_daily_budget(&here.anna, 5)
        .await
        .unwrap();
    let before = here.eodhd.seen().len();
    let run = here.update().await;
    assert_eq!(run.stop.as_deref(), Some("budget_reached"));
    let paths: Vec<_> = asked(&here, before).into_iter().map(|a| a.0).collect();
    assert!(!paths.iter().any(|p| p.contains("FOREX")), "{paths:?}");
    assert_eq!(run.rates_failed, [], "the rates phase was not reached");

    here.clock.advance(SignedDuration::from_hours(24));
    let saved = here.services.save_daily_budget(&here.anna, 10_000).await;
    saved.unwrap();
    let before = here.eodhd.seen().len();
    let run = here.update().await;
    assert_eq!(run.stop, None);
    let asked = asked(&here, before);
    let from = |path: &str| {
        let found = asked.iter().find(|(p, _)| p == path).unwrap();
        found.1.clone().unwrap()
    };
    assert_eq!(from("eod/C.SW"), "2027-03-12", "its latest stored session");
    assert_eq!(from("eod/USDCHF.FOREX"), "2027-03-12");
    assert_eq!(from("eod/A.SW"), "2027-03-15", "stored by the stopped run");
    here.db.remove().await;
}

/// Three rates refused in a row as outside the subscription end the rates phase alone: the
/// currency left bears `rates_not_in_plan` without a request, and the run ends without a stop.
#[tokio::test]
async fn three_refused_rates_end_the_rates_phase_alone() {
    let here = here().await.with_key().await;
    followed(&here, "ASML.AS", "EUR", "GBP").await;
    followed(&here, "TYO.T", "JPY", "USD").await;
    for currency in ["EUR", "GBP", "JPY"] {
        here.eodhd.fail(&pair(currency), Some(403));
    }
    here.eodhd
        .serve_prices(&pair("USD"), closes(&[("2027-03-12", "0.8815")]));
    let run = here.update().await;
    assert_eq!(
        rates_failed(&run),
        [
            ("EUR", "not_in_plan"),
            ("GBP", "not_in_plan"),
            ("JPY", "not_in_plan"),
            ("USD", "rates_not_in_plan"),
        ]
    );
    assert_eq!(run.stop, None, "the key still serves the prices");
    assert_eq!(run.updated, 2);
    assert_eq!(here.eodhd.count("eod/USDCHF.FOREX"), 0);
    here.db.remove().await;
}

/// The budget, then the limit of the account, stop a run in its rates phase: the currencies left
/// bear the cause and get no request.
#[tokio::test]
async fn the_budget_or_the_limit_stops_the_rates_phase() {
    let here = here().await.with_key().await;
    followed(&here, "NOVN.SW", "CHF", "USD").await;
    followed(&here, "ASML.AS", "EUR", "EUR").await;
    for currency in ["EUR", "USD"] {
        let rate = closes(&[("2027-03-12", "0.9")]);
        here.eodhd.serve_prices(&pair(currency), rate);
    }
    // Two split feeds, two prices and one rate.
    here.clock.advance(SignedDuration::from_hours(24));
    here.services
        .save_daily_budget(&here.anna, 5)
        .await
        .unwrap();
    let run = here.update().await;
    assert_eq!(run.stop.as_deref(), Some("budget_reached"));
    assert_eq!(rates_failed(&run), [("USD", "budget_reached")]);
    assert_eq!(here.eodhd.count("eod/USDCHF.FOREX"), 0);

    here.clock.advance(SignedDuration::from_hours(24));
    let saved = here.services.save_daily_budget(&here.anna, 10_000).await;
    saved.unwrap();
    here.eodhd.fail(&pair("EUR"), Some(429));
    let run = here.update().await;
    assert_eq!(run.stop.as_deref(), Some("limit_reached"));
    assert_eq!(
        rates_failed(&run),
        [("EUR", "limit_reached"), ("USD", "limit_reached")]
    );
    assert_eq!(here.eodhd.count("eod/USDCHF.FOREX"), 0);
    here.db.remove().await;
}
