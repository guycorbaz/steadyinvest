//! The first administrator, signing in and sessions, on a real PostgreSQL and with a set clock.

use jiff::{SignedDuration, Timestamp};
use std::sync::{Arc, Mutex};
use steadyinvest_services::{AccessLevel, Caller, Clock, Language, Refusal, Services};
use steadyinvest_store::testing::TestDatabase;

const PASSWORD: &str = "correct horse battery";

struct SetClock(Mutex<Timestamp>);

impl SetClock {
    fn advance(&self, by: SignedDuration) {
        *self.0.lock().unwrap() += by;
    }
}

impl Clock for SetClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

async fn installation() -> (TestDatabase, Services, Arc<SetClock>) {
    let db = TestDatabase::create().await;
    let clock = Arc::new(SetClock(Mutex::new(
        "2027-03-14T08:00:00Z".parse().unwrap(),
    )));
    let services = Services::new(db.store().await, clock.clone()).unwrap();
    (db, services, clock)
}

async fn set_up(services: &Services) -> String {
    let code = services.setup_code().await.unwrap().unwrap().shown();
    let session = services
        .set_up(&code, "Anna", PASSWORD.to_string(), Language::English)
        .await
        .unwrap();
    session.token
}

async fn sign_in(services: &Services, name: &str, password: &str) -> Result<String, Refusal> {
    services
        .sign_in(name, password.to_string())
        .await
        .map(|s| s.token)
}

/// E02-REQ-06
#[tokio::test]
async fn only_the_code_of_the_log_creates_the_first_administrator_and_once() {
    let (db, services, _) = installation().await;
    let try_code = async |code: &str| {
        services
            .set_up(code, "Anna", PASSWORD.to_string(), Language::French)
            .await
    };
    for wrong in ["", "AAAAA-AAAAA-AAAAA-AAAAA"] {
        assert!(matches!(
            try_code(wrong).await,
            Err(Refusal::WrongSetupCode)
        ));
    }
    assert!(services.needs_setup().await.unwrap());
    let code = services.setup_code().await.unwrap().unwrap().shown();
    let session = try_code(&code).await.unwrap();
    assert_eq!(session.member.access_level, AccessLevel::Administrator);
    assert_eq!(session.member.language, Language::French);
    assert!(matches!(try_code(&code).await, Err(Refusal::AlreadySetUp)));
    assert!(services.setup_code().await.unwrap().is_none());
    db.remove().await;
}

#[tokio::test]
async fn two_first_administrators_at_once_make_one() {
    let (db, services, _) = installation().await;
    let code = services.setup_code().await.unwrap().unwrap().shown();
    let create = |name| services.set_up(&code, name, PASSWORD.to_string(), Language::English);
    let (a, b) = tokio::join!(create("Anna"), create("Ben"));
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    db.remove().await;
}

#[tokio::test]
async fn a_short_password_or_an_empty_name_creates_nothing() {
    let (db, services, _) = installation().await;
    let code = services.setup_code().await.unwrap().unwrap().shown();
    let short = services
        .set_up(&code, "Anna", "elevenchars".to_string(), Language::English)
        .await;
    assert!(matches!(short, Err(Refusal::PasswordTooShort { min: 12 })));
    let unnamed = services
        .set_up(&code, " ", PASSWORD.to_string(), Language::English)
        .await;
    assert!(matches!(unnamed, Err(Refusal::InvalidName { .. })));
    assert!(services.needs_setup().await.unwrap());
    db.remove().await;
}

/// E02-REQ-07 and 08
#[tokio::test]
async fn the_right_password_opens_a_session_and_a_wrong_one_never_says_why() {
    let (db, services, _) = installation().await;
    set_up(&services).await;
    let token = sign_in(&services, " anna ", PASSWORD).await.unwrap();
    let Some(Caller::Member(member)) = services.session(&token).await.unwrap() else {
        panic!("a session");
    };
    assert_eq!(member.name, "Anna");
    for (name, password) in [("anna", "wrong"), ("nobody", PASSWORD), ("", "")] {
        assert!(matches!(
            sign_in(&services, name, password).await,
            Err(Refusal::WrongSignIn)
        ));
    }
    assert!(services.session("not a token").await.unwrap().is_none());
    db.remove().await;
}

/// E02-REQ-09
#[tokio::test]
async fn ten_failures_refuse_that_name_for_15_minutes_and_no_other() {
    let (db, services, clock) = installation().await;
    set_up(&services).await;
    for _ in 0..10 {
        assert!(matches!(
            sign_in(&services, "Anna", "wrong").await,
            Err(Refusal::WrongSignIn)
        ));
    }
    // A name nobody has is refused in the same way: the answer does not tell which accounts exist.
    for _ in 0..10 {
        let _ = sign_in(&services, "nobody", "wrong").await;
    }
    for name in ["Anna", "ANNA", "nobody"] {
        assert!(matches!(
            sign_in(&services, name, PASSWORD).await,
            Err(Refusal::TooManyAttempts { minutes: 15 })
        ));
    }
    assert!(matches!(
        sign_in(&services, "Ben", "wrong").await,
        Err(Refusal::WrongSignIn)
    ));
    clock.advance(SignedDuration::from_secs(15 * 60 - 1));
    assert!(matches!(
        sign_in(&services, "Anna", PASSWORD).await,
        Err(Refusal::TooManyAttempts { minutes: 1 })
    ));
    clock.advance(SignedDuration::from_secs(1));
    sign_in(&services, "Anna", PASSWORD).await.unwrap();
    // The success starts a new count.
    for _ in 0..9 {
        let _ = sign_in(&services, "Anna", "wrong").await;
    }
    sign_in(&services, "Anna", PASSWORD).await.unwrap();
    db.remove().await;
}

#[tokio::test]
async fn simultaneous_attempts_all_count() {
    let (db, services, _) = installation().await;
    set_up(&services).await;
    let tries: Vec<_> = (0..14)
        .map(|_| {
            let services = services.clone();
            tokio::spawn(async move { sign_in(&services, "Anna", "wrong").await })
        })
        .collect();
    let mut refused = 0;
    for t in tries {
        if matches!(t.await.unwrap(), Err(Refusal::TooManyAttempts { .. })) {
            refused += 1;
        }
    }
    assert_eq!(refused, 4);
    db.remove().await;
}

/// A flood of attempts, each with another name, is turned away at once instead of piling up.
#[tokio::test]
async fn a_flood_of_names_gets_busy_and_does_not_pile_up() {
    let (db, services, _) = installation().await;
    set_up(&services).await;
    let tries: Vec<_> = (0..200)
        .map(|i| {
            let services = services.clone();
            tokio::spawn(async move { sign_in(&services, &format!("name {i}"), "wrong").await })
        })
        .collect();
    let mut busy = 0;
    for t in tries {
        if matches!(t.await.unwrap(), Err(Refusal::Busy)) {
            busy += 1;
        }
    }
    assert!(busy >= 100, "{busy} of 200 turned away");
    sign_in(&services, "Anna", PASSWORD).await.unwrap();
    db.remove().await;
}

/// E02-REQ-10
#[tokio::test]
async fn signing_out_ends_that_session_only() {
    let (db, services, _) = installation().await;
    let first = set_up(&services).await;
    let second = sign_in(&services, "Anna", PASSWORD).await.unwrap();
    services.sign_out(&first).await.unwrap();
    assert!(services.session(&first).await.unwrap().is_none());
    assert!(services.session(&second).await.unwrap().is_some());
    db.remove().await;
}

#[tokio::test]
async fn a_session_ends_after_thirty_days_without_use() {
    let (db, services, clock) = installation().await;
    let token = set_up(&services).await;
    let days = |n: i64| SignedDuration::from_hours(24 * n);
    clock.advance(days(29));
    assert!(services.session(&token).await.unwrap().is_some());
    clock.advance(days(29));
    assert!(
        services.session(&token).await.unwrap().is_some(),
        "each use starts the thirty days again"
    );
    clock.advance(days(31));
    assert!(services.session(&token).await.unwrap().is_none());
    db.remove().await;
}

/// E02-REQ-12
#[tokio::test]
async fn the_chosen_language_stays_for_the_next_session() {
    let (db, services, _) = installation().await;
    let token = set_up(&services).await;
    let caller = services.session(&token).await.unwrap().unwrap();
    services
        .set_language(&caller, Language::French)
        .await
        .unwrap();
    services.sign_out(&token).await.unwrap();
    let next = services
        .sign_in("Anna", PASSWORD.to_string())
        .await
        .unwrap();
    assert_eq!(next.member.language, Language::French);
    db.remove().await;
}
