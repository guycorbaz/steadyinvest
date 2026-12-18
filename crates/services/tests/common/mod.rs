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
    pub fn advance(&self, by: SignedDuration) {
        *self.0.lock().unwrap() += by;
    }
}

impl Clock for SetClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

pub async fn installation() -> (TestDatabase, Services, Arc<SetClock>) {
    let db = TestDatabase::create().await;
    let clock = Arc::new(SetClock(Mutex::new(
        "2027-03-14T08:00:00Z".parse().unwrap(),
    )));
    let services = Services::new(
        db.shared_store().await,
        clock.clone(),
        db.private_folder.clone(),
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
