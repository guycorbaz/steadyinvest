//! The key of the data provider, the fetch of a company and the watchlist (E03-REQ-01 to 15),
//! against a stand-in for EODHD with answers written for these tests.

mod common;

use common::caller;
use common::eodhd::{KEY, SetPaceClock, bars, fundamentals, here};
use jiff::SignedDuration;
use std::os::unix::fs::PermissionsExt;
use steadyinvest_services::{
    AccessLevel, CUT_PAUSE, Clock, EODHD_PAUSE, ProviderRefusal, Refusal, Services,
};

/// E03-REQ-01, E03-REQ-02 — kept in a file that only the server reads, shown as "saved".
#[tokio::test]
async fn the_key_is_kept_in_the_private_folder_and_never_shown() {
    let here = here().await;
    let state = here.services.provider_state(&here.anna).unwrap();
    assert!(!state.key_saved);
    for bad in ["", "two words", "key&fmt=xml"] {
        let refused = here.services.save_provider_key(&here.anna, bad).await;
        assert!(matches!(refused, Err(Refusal::InvalidProviderKey)), "{bad}");
    }
    here.services
        .save_provider_key(&here.anna, &format!(" {KEY} "))
        .await
        .unwrap();
    assert!(here.services.provider_state(&here.anna).unwrap().key_saved);
    let file = here.db.private_folder.join("eodhd-key.json");
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert!(std::fs::read_to_string(&file).unwrap().contains(KEY));
    let others: Vec<_> = std::fs::read_dir(&here.db.private_folder)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(others, ["eodhd-key.json"], "the SMTP file is not touched");

    for level in [AccessLevel::ReadOnly, AccessLevel::Studies] {
        let who = here.member(level.code(), level).await;
        assert!(matches!(
            here.services.provider_state(&who),
            Err(Refusal::NotAllowed)
        ));
        let refused = here.services.save_provider_key(&who, "Other1").await;
        assert!(matches!(refused, Err(Refusal::NotAllowed)));
    }
    assert!(std::fs::read_to_string(&file).unwrap().contains(KEY));
    here.db.remove().await;
}

/// E03-REQ-04, 05, 06, 09, 11 and 13 — the company first, its facts described, one request for
/// the fundamentals, and a watchlist line that a restart keeps.
#[tokio::test]
async fn a_fetched_company_is_described_followed_and_kept() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let company = here.services.look_up(&bob, "nesn.sw").await.unwrap();
    assert_eq!(company.symbol, "NESN.SW");
    let profile = &company.profile;
    assert_eq!(profile.name.as_deref(), Some("Example Foods SA"));
    assert_eq!(profile.exchange.as_deref(), Some("SW"));
    assert_eq!(profile.quote_currency, "CHF");
    assert_eq!(profile.statement_currency.as_deref(), Some("CHF"));

    let facts = here.services.facts(&bob, "NESN.SW").await.unwrap();
    let find = |kind: &str, period: &str| {
        facts
            .iter()
            .find(|f| f.kind == kind && f.period == period)
            .unwrap_or_else(|| panic!("{kind} {period}: {facts:?}"))
    };
    let sales = find("sales", "2024");
    assert_eq!(sales.value.to_string(), "9500");
    assert_eq!(sales.currency, "CHF");
    assert_eq!(sales.provider, "eodhd");
    assert_eq!(sales.first_seen_at, here.clock.now());
    assert_eq!(find("eps", "2024").value.to_string(), "9");
    assert_eq!(find("high_price", "2023").value.to_string(), "96");
    let price = find("price", "2026-12-17");
    assert_eq!(
        (price.value.to_string(), price.currency.as_str()),
        ("84.50".into(), "CHF")
    );

    here.services.follow(&bob, "NESN.SW").await.unwrap();
    assert_eq!(
        here.eodhd.count("fundamentals"),
        1,
        "{:?}",
        here.eodhd.seen()
    );
    assert_eq!(here.eodhd.seen().len(), 3, "fundamentals, prices, splits");

    // A new server on the same database.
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
    let anna = caller(
        &services,
        &common::sign_in(&services, "Anna", common::PASSWORD)
            .await
            .unwrap(),
    )
    .await;
    assert!(services.provider_state(&anna).unwrap().key_saved);
    let lines = services.watchlist(&anna).await.unwrap();
    assert_eq!(lines.len(), 1);
    let line = &lines[0];
    assert_eq!(line.symbol, "NESN.SW");
    let price = line.price.as_ref().unwrap();
    assert_eq!(
        (price.value.to_string(), price.session_date.as_str()),
        ("84.50".into(), "2026-12-17")
    );
    assert_eq!(line.followed_by, "Bob");
    assert_eq!(line.followed_at, here.clock.now());
    here.db.remove().await;
}

/// AD-3 — statements in another currency than the quote keep their own.
#[tokio::test]
async fn statements_and_prices_keep_their_own_currencies() {
    let here = here().await.with_key().await;
    here.eodhd.serve(
        "USDR.SW",
        fundamentals("Example Dollar AG", "USD", "900"),
        bars("50"),
    );
    let company = here.services.look_up(&here.anna, "USDR.SW").await.unwrap();
    assert_eq!(company.profile.quote_currency, "CHF");
    assert_eq!(company.profile.statement_currency.as_deref(), Some("USD"));
    let facts = here.services.facts(&here.anna, "USDR.SW").await.unwrap();
    for fact in &facts {
        let expected = if fact.kind.ends_with("price") {
            "CHF"
        } else {
            "USD"
        };
        assert_eq!(fact.currency, expected, "{fact:?}");
    }
    here.db.remove().await;
}

/// E03-REQ-10 — a changed value adds a revision; the earlier one stays readable.
#[tokio::test]
async fn a_second_fetch_adds_a_revision_for_a_changed_value() {
    let here = here().await.with_key().await;
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    let before = here.services.facts(&here.anna, "NESN.SW").await.unwrap();
    here.eodhd.serve(
        "NESN.SW",
        fundamentals("Example Foods SA", "CHF", "1000"),
        bars("84.50"),
    );
    here.clock.advance(SignedDuration::from_hours(24));
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    let after = here.services.facts(&here.anna, "NESN.SW").await.unwrap();
    let eps: Vec<_> = after
        .iter()
        .filter(|f| f.kind == "eps" && f.period == "2024")
        .collect();
    assert_eq!(eps.len(), 2);
    assert_eq!((eps[0].revision, eps[0].value.to_string()), (1, "9".into()));
    assert_eq!(
        (eps[1].revision, eps[1].value.to_string()),
        (2, "10".into())
    );
    assert!(eps[1].first_seen_at > eps[0].first_seen_at);
    assert_eq!(after.len(), before.len() + 1, "only the changed value");
    here.db.remove().await;
}

/// E03-REQ-07 — each failure gives its reason, stores nothing, and names neither the key nor an
/// address.
#[tokio::test]
async fn a_failed_fetch_gives_its_reason_and_stores_nothing() {
    let here = here().await;
    let anna = &here.anna;
    let refused = here.services.look_up(anna, "NESN.SW").await.unwrap_err();
    assert!(matches!(refused, Refusal::NoProviderKey), "{refused:?}");
    assert!(here.eodhd.seen().is_empty(), "no request without a key");
    for bad in ["NESN", "NESN.SW/../x", "NESN.SW?a=b"] {
        let refused = here.services.look_up(anna, bad).await.unwrap_err();
        assert!(matches!(refused, Refusal::InvalidTicker), "{bad}");
    }
    assert!(
        here.eodhd.seen().is_empty(),
        "no request for a malformed ticker"
    );

    here.services
        .save_provider_key(anna, "WrongKey123")
        .await
        .unwrap();
    let refused = here.services.look_up(anna, "NESN.SW").await.unwrap_err();
    assert!(
        matches!(refused, Refusal::ProviderRefused(ProviderRefusal::Key)),
        "{refused:?}"
    );
    let here = here.with_key().await;
    let refused = here
        .services
        .look_up(&here.anna, "NONE.SW")
        .await
        .unwrap_err();
    assert!(matches!(refused, Refusal::UnknownTicker), "{refused:?}");

    // Nobody answers at this address.
    let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let away = here
        .services
        .clone()
        .with_eodhd_at(&address, SetPaceClock::new());
    let refused = away.look_up(&here.anna, "NESN.SW").await.unwrap_err();
    assert!(
        matches!(refused, Refusal::ProviderUnreachable),
        "{refused:?}"
    );
    for text in [refused.to_string(), format!("{refused:?}")] {
        assert!(!text.contains(KEY) && !text.contains("http"), "{text}");
    }

    for symbol in ["NESN.SW", "NONE.SW"] {
        let facts = here.services.facts(&here.anna, symbol).await.unwrap();
        assert!(facts.is_empty(), "{symbol}");
        let refused = here.services.follow(&here.anna, symbol).await.unwrap_err();
        assert!(matches!(refused, Refusal::UnknownSecurity), "{symbol}");
    }
    here.db.remove().await;
}

/// E03-REQ-08 — two members fetch at the same moment: the requests leave one at a time, with
/// the pause between them.
#[tokio::test]
async fn requests_of_two_members_leave_one_at_a_time() {
    let here = here().await.with_key().await;
    here.eodhd.serve(
        "OTHR.SW",
        fundamentals("Other Example SA", "CHF", "700"),
        bars("12"),
    );
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let (a, b) = tokio::join!(
        here.services.look_up(&here.anna, "NESN.SW"),
        here.services.look_up(&bob, "OTHR.SW"),
    );
    a.unwrap();
    b.unwrap();
    let seen = here.eodhd.seen();
    assert_eq!(seen.len(), 6);
    assert!(seen.iter().all(|s| s.under_way == 1), "{seen:?}");
    for pair in seen.windows(2) {
        assert!(pair[1].started >= pair[0].ended + EODHD_PAUSE, "{seen:?}");
    }
    here.db.remove().await;
}

/// E03-REQ-12, 14 and 15 — a removed security leaves the watchlist with a record naming the
/// member; its facts stay.
#[tokio::test]
async fn a_removed_security_is_hidden_with_a_record_and_its_facts_stay() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    here.services.look_up(&bob, "NESN.SW").await.unwrap();
    here.services.follow(&bob, "NESN.SW").await.unwrap();
    here.services.follow(&here.anna, "NESN.SW").await.unwrap(); // already there: no record
    let facts = here.services.facts(&bob, "NESN.SW").await.unwrap();
    here.clock.advance(SignedDuration::from_hours(1));
    here.services
        .stop_following(&here.anna, "NESN.SW")
        .await
        .unwrap();
    assert!(here.services.watchlist(&bob).await.unwrap().is_empty());
    let history = here
        .services
        .watchlist_history(&bob, "NESN.SW")
        .await
        .unwrap();
    let named: Vec<_> = history
        .iter()
        .map(|(who, kind, _)| (who.as_str(), kind.as_str()))
        .collect();
    assert_eq!(named, [("Bob", "follow"), ("Anna", "remove")]);
    assert_eq!(history[1].2, here.clock.now());
    assert_eq!(here.services.facts(&bob, "NESN.SW").await.unwrap(), facts);
    here.db.remove().await;
}

/// Levels — a read-only member reads the watchlist and changes nothing.
#[tokio::test]
async fn a_read_only_member_cannot_fetch_or_change_the_watchlist() {
    let here = here().await.with_key().await;
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    here.services.follow(&here.anna, "NESN.SW").await.unwrap();
    let requests = here.eodhd.seen().len();
    let carl = here.member("Carl", AccessLevel::ReadOnly).await;
    assert!(matches!(
        here.services.look_up(&carl, "NESN.SW").await,
        Err(Refusal::NotAllowed)
    ));
    assert!(matches!(
        here.services.stop_following(&carl, "NESN.SW").await,
        Err(Refusal::NotAllowed)
    ));
    assert!(matches!(
        here.services.follow(&carl, "NESN.SW").await,
        Err(Refusal::NotAllowed)
    ));
    assert_eq!(here.eodhd.seen().len(), requests);
    assert_eq!(here.services.watchlist(&carl).await.unwrap().len(), 1);
    let history = here.services.watchlist_history(&carl, "NESN.SW").await;
    assert_eq!(history.unwrap().len(), 1);
    here.db.remove().await;
}

/// A fetch that waits in line past the limit of a request says so: EODHD did answer the others.
#[tokio::test]
async fn a_fetch_that_waits_in_line_past_the_limit_is_told_apart() {
    let here = here().await.with_key().await;
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    let requests = here.eodhd.seen().len();
    here.pace.stick(); // the line ahead never moves
    tokio::time::pause(); // the limit of the fetch passes at once
    let refused = here.services.look_up(&here.anna, "NESN.SW").await;
    tokio::time::resume();
    assert!(matches!(refused, Err(Refusal::ProviderBusy)), "{refused:?}");
    assert_eq!(here.eodhd.seen().len(), requests, "no request left");
    here.db.remove().await;
}

/// A member's fetch past its limit asks the long pause of the next one, which still gets its answer
/// within its own.
#[tokio::test]
async fn a_fetch_behind_one_that_was_cut_waits_the_long_pause() {
    let here = here().await.with_key().await;
    here.eodhd.hold("SLOW.SW");
    let services = here.services.clone();
    let anna = here.anna.clone();
    let slow = tokio::spawn(async move { services.look_up(&anna, "SLOW.SW").await });
    while here.eodhd.seen().is_empty() {
        tokio::task::yield_now().await;
    }
    tokio::time::pause(); // the limit of the fetch passes at once
    let cut = slow.await.unwrap();
    tokio::time::resume();
    assert!(matches!(cut, Err(Refusal::ProviderUnreachable)), "{cut:?}");
    here.services.look_up(&here.anna, "NESN.SW").await.unwrap();
    let seen = here.eodhd.seen();
    assert!(seen[1].started >= seen[0].ended + CUT_PAUSE, "{seen:?}");
    here.db.remove().await;
}
