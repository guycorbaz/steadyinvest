//! An installation with a set clock, for the tests of the use cases.
#![allow(dead_code)] // each test file uses a part of it

pub mod eodhd;

use jiff::{SignedDuration, Timestamp};
use std::sync::{Arc, Mutex};
use steadyinvest_services::{AccessLevel, Caller, Clock, Language, Refusal, Services};
use steadyinvest_store::testing::TestDatabase;

pub const PASSWORD: &str = "correct horse battery";

pub struct SetClock(Mutex<Timestamp>);

impl SetClock {
    pub fn at(now: &str) -> Self {
        Self(Mutex::new(now.parse().unwrap()))
    }

    pub fn advance(&self, by: SignedDuration) {
        *self.0.lock().unwrap() += by;
    }
}

impl Clock for SetClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

/// A port where nothing answers: the EODHD of a test that names no stand-in. A request fails on
/// the network, and never reaches EODHD.
#[allow(dead_code)]
pub const NOWHERE: &str = "http://127.0.0.1:9";

pub async fn installation() -> (TestDatabase, Services, Arc<SetClock>) {
    let db = TestDatabase::create().await;
    let clock = Arc::new(SetClock(Mutex::new(
        "2027-03-14T08:00:00Z".parse().unwrap(),
    )));
    let services = Services::new(
        db.shared_store().await,
        clock.clone(),
        db.private_folder.clone(),
        NOWHERE,
    )
    .unwrap();
    (db, services, clock)
}

pub async fn set_up(services: &Services) -> String {
    let code = services.setup_code().await.unwrap().unwrap().shown();
    let session = services
        .set_up(&code, "Anna", PASSWORD.to_string(), Language::English)
        .await
        .unwrap();
    session.token
}

pub async fn sign_in(services: &Services, name: &str, password: &str) -> Result<String, Refusal> {
    services
        .sign_in(name, password.to_string())
        .await
        .map(|s| s.token)
}

pub async fn caller(services: &Services, token: &str) -> Caller {
    services.session(token).await.unwrap().expect("a session")
}

/// A member who has signed in and replaced the temporary password by `PASSWORD`.
pub async fn member(services: &Services, by: &Caller, name: &str, level: AccessLevel) -> String {
    let new = services.create_member(by, name, level).await.unwrap();
    let token = sign_in(services, name, &new.temporary_password)
        .await
        .unwrap();
    let me = caller(services, &token).await;
    services
        .change_password(&me, &token, None, PASSWORD.to_string())
        .await
        .unwrap();
    token
}

/// The facts of a fetch, as `services` stores them, from the canonical years of a golden case.
pub fn golden_facts(
    golden: &steadyinvest_core::golden::GoldenStudy,
) -> (String, Vec<steadyinvest_store::NewFact>) {
    use steadyinvest_core::normalize::{RawFinancials, normalize};
    use steadyinvest_core::ssg::MarketObservations;
    use steadyinvest_store::NewFact;
    let canonical = normalize(RawFinancials::from(&golden.input)).unwrap();
    let currency = golden.input.native_currency.clone();
    let mut facts = Vec::new();
    for year in &canonical.years {
        for (kind, value) in [
            ("sales", year.sales),
            ("eps", year.eps),
            ("high_price", year.high_price),
            ("low_price", year.low_price),
            ("dividend_per_share", year.dividend_per_share),
            ("pre_tax_profit", year.pre_tax_profit),
            ("book_value_per_share", year.book_value_per_share),
        ] {
            if let Some(value) = value {
                facts.push(NewFact {
                    kind: kind.to_string(),
                    period: year.year.to_string(),
                    value,
                    currency: currency.clone(),
                });
            }
        }
    }
    let observations = MarketObservations::from(&golden.input);
    if let Some(price) = observations.current_price {
        facts.push(NewFact {
            kind: "price".to_string(),
            period: "2027-03-12".to_string(),
            value: price,
            currency: currency.clone(),
        });
    }
    if let Some(eps) = observations.ttm_eps {
        facts.push(NewFact {
            kind: "trailing_eps".to_string(),
            period: "2026-01-01/2026-12-31".to_string(),
            value: eps,
            currency: currency.clone(),
        });
    }
    (currency, facts)
}
