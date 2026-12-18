//! E03-REQ-68 to 82 — the proposed projection beside the growth judgments, "Accept", and the
//! verdict of the bar: where the price stands, the ratio, and whether the verdict is full or
//! provisional. Studies are typed by hand on empty studies; no test reaches EODHD.

mod common;

use common::eodhd::{Here, here};
use jiff::SignedDuration;
use serde_json::{Value, json};
use steadyinvest_services::{
    AccessLevel, Caller, Clock, Entry, LockTaken, Refusal, Services, StudyRequest, study_json,
};
use uuid::Uuid;

/// An empty study in CHF, for figures typed by hand.
async fn hand(here: &Here, who: &Caller, ticker: &str) -> Uuid {
    let request = StudyRequest {
        ticker: ticker.to_string(),
        empty: true,
        currency: Some("CHF".to_string()),
        company_name: None,
    };
    here.services.create_study(who, &request).await.unwrap().id
}

async fn read(services: &Services, who: &Caller, id: Uuid) -> Value {
    study_json(&services.study(who, id).await.unwrap())
}

fn judgment(field: &str, value: Option<&str>) -> Entry {
    Entry::Judgment {
        field: field.to_string(),
        value: value.map(str::to_string),
    }
}

fn accept(field: &str) -> Entry {
    Entry::Accept {
        field: field.to_string(),
    }
}

struct Editing<'a> {
    services: &'a Services,
    who: &'a Caller,
    id: Uuid,
    lock: LockTaken,
}

impl<'a> Editing<'a> {
    async fn start(services: &'a Services, who: &'a Caller, id: Uuid) -> Self {
        let lock = services.take_lock(who, id).await.unwrap();
        Self {
            services,
            who,
            id,
            lock,
        }
    }

    async fn enter(&mut self, entry: Entry) -> Result<Value, Refusal> {
        let view = self
            .services
            .enter(
                self.who,
                self.id,
                self.lock.token,
                self.lock.version,
                &entry,
            )
            .await?;
        self.lock.version = view.stored.revision.number;
        Ok(study_json(&view))
    }

    /// Type complete years (the line goes through usable years only): the EPS given, sales 100,
    /// high price 100 and low price 50.
    async fn eps_years(&mut self, eps: &[(i32, &str)]) -> Value {
        let filler = |value: &'static str| -> Vec<(i32, &'static str)> {
            eps.iter().map(|(year, _)| (*year, value)).collect()
        };
        self.years("sales", &filler("100"), false).await;
        self.years("high_price", &filler("100"), false).await;
        self.years("low_price", &filler("50"), false).await;
        self.years("eps", eps, false).await
    }

    /// Type a figure of each year, and check it (✓) when `checked`.
    async fn years(&mut self, figure: &str, rows: &[(i32, &str)], checked: bool) -> Value {
        let mut last = Value::Null;
        for (year, value) in rows {
            last = self
                .enter(Entry::Figure {
                    figure: figure.to_string(),
                    year: *year,
                    value: Some(value.to_string()),
                })
                .await
                .unwrap();
            if checked {
                last = self
                    .enter(Entry::Check {
                        figure: figure.to_string(),
                        year: *year,
                        checked: true,
                    })
                    .await
                    .unwrap();
            }
        }
        last
    }
}

/// EPS growing exactly 25 % a year, 2019 to 2024.
const FAST: [(i32, &str); 6] = [
    (2019, "1"),
    (2020, "1.25"),
    (2021, "1.5625"),
    (2022, "1.953125"),
    (2023, "2.44140625"),
    (2024, "3.0517578125"),
];

/// EPS going up and down: far from any line.
const IRREGULAR: [(i32, &str); 6] = [
    (2019, "1"),
    (2020, "2"),
    (2021, "1"),
    (2022, "2"),
    (2023, "1.1"),
    (2024, "2.4"),
];

fn spread(study: &Value) -> f64 {
    study["figures"]["s1"]["eps_proposal"]["spread"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}

/// E03-REQ-68, 69, 70, INV-1 — without a growth judgment the server proposes the line's growth,
/// with its warning; reading stores nothing.
#[tokio::test]
async fn the_line_is_proposed_and_never_stored_by_reading() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "FAST.SW").await;
    let mut editing = Editing::start(&here.services, &bob, id).await;
    let typed = editing.eps_years(&FAST).await;
    let version = typed["version"].clone();

    let proposal = &typed["figures"]["s1"]["eps_proposal"];
    assert_eq!(proposal["growth"], "25.0");
    assert_eq!(proposal["warnings"], json!(["fast_growth"]));
    // The estimate of the verdict is the engine's own, and says so.
    assert_eq!(typed["figures"]["s4"]["high_eps_source"], "proposed");
    // Flat sales: their own proposal, without a warning.
    assert_eq!(
        typed["figures"]["s1"]["sales_proposal"],
        json!({ "growth": "0.0", "spread": "0.0", "warnings": [] })
    );

    // Reading, again and by another member, writes nothing and judges nothing.
    let carl = here.member("Carl", AccessLevel::ReadOnly).await;
    for who in [&bob, &carl, &bob] {
        let again = read(&here.services, who, id).await;
        assert_eq!(again["version"], version);
        assert_eq!(
            again["judgment"]["values"]["projected_eps_growth_pct"],
            Value::Null
        );
        assert_eq!(again["judgment"]["basis"], json!({}));
    }
    here.services.lock_state(&carl, id, None).await.unwrap();
    let revisions = here
        .db
        .shared_store()
        .await
        .revision_authors(id)
        .await
        .unwrap();
    // INV-1 — every revision is a member's entry; none is an "accept" nobody asked for.
    assert_eq!(revisions.len(), 1 + 4 * FAST.len());
    assert!(
        revisions.iter().skip(1).all(|(_, who, target)| who == "Bob"
            && target.as_deref().is_some_and(|t| t.starts_with("fact:"))),
        "{revisions:?}"
    );
    here.db.remove().await;
}

/// E03-REQ-71, 74 — irregular earnings are said with their spread; excluding a year proposes
/// the line again without it. Neither blocks an entry.
#[tokio::test]
async fn irregular_earnings_are_said_and_an_excluded_year_changes_the_proposal() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "WAVE.SW").await;
    let mut editing = Editing::start(&here.services, &bob, id).await;
    let typed = editing.eps_years(&IRREGULAR).await;
    let before = typed["figures"]["s1"]["eps_proposal"].clone();
    assert!(
        before["warnings"]
            .as_array()
            .unwrap()
            .contains(&json!("irregular")),
        "{before}"
    );
    assert!(spread(&typed) > 25.0, "{before}");

    let excluded = editing
        .enter(Entry::Excluded {
            year: 2024,
            excluded: true,
        })
        .await
        .unwrap();
    let after = &excluded["figures"]["s1"]["eps_proposal"];
    assert_ne!(after["growth"], before["growth"]);
    assert_eq!(excluded["figures"]["s1"]["eps_line"]["last"], 2023);
    // The warnings never block: the member types a growth all the same.
    let judged = editing
        .enter(judgment("projected_eps_growth_pct", Some("6")))
        .await
        .unwrap();
    assert_eq!(
        judged["judgment"]["values"]["projected_eps_growth_pct"],
        "6"
    );
    assert_eq!(judged["figures"]["s1"]["eps_proposal"], Value::Null);
    here.db.remove().await;
}

/// E03-REQ-72, 73, 75, 76 — "Accept" stores the proposal as shown as the member's judgment,
/// with its basis; a typed value replaces it with a new basis; without a line there is nothing
/// to accept, and nothing is written.
#[tokio::test]
async fn accept_and_type_store_the_members_judgment_and_no_line_proposes_nothing() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "WAVE.SW").await;
    let mut editing = Editing::start(&here.services, &bob, id).await;
    let typed = editing.eps_years(&IRREGULAR).await;
    let shown = typed["figures"]["s1"]["eps_proposal"]["growth"]
        .as_str()
        .unwrap()
        .to_string();
    // E03-REQ-76 — the latest EPS against the line.
    assert!(typed["figures"]["s1"]["eps_gap"].is_string());

    let accepted = editing
        .enter(accept("projected_eps_growth_pct"))
        .await
        .unwrap();
    let stored = accepted["judgment"]["values"]["projected_eps_growth_pct"]
        .as_str()
        .unwrap();
    assert_eq!(
        stored.parse::<rust_decimal::Decimal>().unwrap(),
        shown.parse::<rust_decimal::Decimal>().unwrap(),
        "what the member saw"
    );
    let basis = &accepted["judgment"]["basis"]["projected_eps_growth_pct"];
    assert_eq!(basis["author"], "Bob");
    assert_eq!(basis["at"], here.clock.now().to_string());
    assert_eq!(accepted["figures"]["s1"]["eps_proposal"], Value::Null);
    assert_eq!(
        accepted["figures"]["s4"]["high_eps_source"],
        "judged_growth"
    );
    // Once the growth is judged, nothing is proposed beside it: Accept is refused, nothing
    // written.
    assert!(matches!(
        editing.enter(accept("projected_eps_growth_pct")).await,
        Err(Refusal::NoProposal)
    ));
    assert_eq!(
        read(&here.services, &bob, id).await["version"],
        accepted["version"]
    );

    here.clock.advance(SignedDuration::from_mins(1));
    let own = editing
        .enter(judgment("projected_eps_growth_pct", Some("7")))
        .await
        .unwrap();
    assert_eq!(own["judgment"]["values"]["projected_eps_growth_pct"], "7");
    assert_eq!(
        own["judgment"]["basis"]["projected_eps_growth_pct"]["at"],
        here.clock.now().to_string()
    );
    let authors = here
        .db
        .shared_store()
        .await
        .revision_authors(id)
        .await
        .unwrap();
    assert_eq!(
        authors.last().unwrap().2.as_deref(),
        Some("judgment:projected_eps_growth_pct")
    );
    assert_eq!(
        authors[authors.len() - 2].2.as_deref(),
        Some("accept:projected_eps_growth_pct")
    );

    // A field that no line proposes, or a study with one year only.
    assert!(matches!(
        editing.enter(accept("judged_avg_high_pe")).await,
        Err(Refusal::InvalidEntry)
    ));
    let single = hand(&here, &bob, "ONE.SW").await;
    let mut one = Editing::start(&here.services, &bob, single).await;
    let typed = one.eps_years(&FAST[..1]).await;
    assert_eq!(typed["figures"]["s1"]["eps_proposal"], Value::Null);
    assert_eq!(
        typed["figures"]["s1"]["eps_line"],
        json!({ "reason": "too_few_years", "kept": 1 })
    );
    let version = typed["version"].clone();
    assert!(matches!(
        one.enter(accept("projected_eps_growth_pct")).await,
        Err(Refusal::NoProposal)
    ));
    assert_eq!(read(&here.services, &bob, single).await["version"], version);
    here.db.remove().await;
}

/// Five complete years, each figure checked, and the judgments of a range from 50 to 200:
/// zones 50 · 87.50 · 162.50 · 200.
async fn ranged<'a>(here: &'a Here, bob: &'a Caller) -> Editing<'a> {
    let id = hand(here, bob, "RANGE.SW").await;
    let mut editing = Editing::start(&here.services, bob, id).await;
    let years: Vec<i32> = (2020..=2024).collect();
    let rows = |values: [&'static str; 5]| -> Vec<(i32, &'static str)> {
        years.iter().copied().zip(values).collect()
    };
    editing
        .years("sales", &rows(["100", "110", "121", "133", "146"]), true)
        .await;
    editing
        .years("eps", &rows(["4", "4.4", "4.8", "5.3", "5.8"]), true)
        .await;
    editing
        .years("high_price", &rows(["80", "90", "95", "100", "110"]), true)
        .await;
    editing
        .years("low_price", &rows(["50", "55", "60", "65", "70"]), true)
        .await;
    for (field, value) in [
        ("judged_avg_high_pe", "20"),
        ("judged_avg_low_pe", "10"),
        ("estimated_high_eps", "10"),
        ("estimated_low_eps", "5"),
    ] {
        editing.enter(judgment(field, Some(value))).await.unwrap();
    }
    editing
}

async fn priced(editing: &mut Editing<'_>, price: &str) -> Value {
    editing
        .enter(Entry::Price {
            value: price.to_string(),
        })
        .await
        .unwrap()
}

/// E03-REQ-77 to 81 — the position of the price, the ratio with ∞ and —, and the return.
#[tokio::test]
async fn the_verdict_names_the_zone_or_the_place_outside_the_range() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let mut editing = ranged(&here, &bob).await;
    let without = read(&here.services, &bob, editing.id).await;
    assert_eq!(without["verdict"]["position"], Value::Null);
    assert_eq!(without["verdict"]["ratio"]["kind"], "unknown");

    for (price, position, ratio) in [
        (
            "60",
            json!("buy"),
            json!({ "kind": "ratio", "value": "14.0" }),
        ),
        (
            "100",
            json!("hold"),
            json!({ "kind": "ratio", "value": "2.0" }),
        ),
        (
            "180",
            json!("sell"),
            json!({ "kind": "ratio", "value": "0.2" }),
        ),
        ("50", json!("buy"), json!({ "kind": "unbounded" })),
        (
            "40",
            json!("forecast_to_review"),
            json!({ "kind": "unknown" }),
        ),
        (
            "250",
            json!("above_forecast_high"),
            json!({ "kind": "ratio", "value": "-0.3" }),
        ),
    ] {
        // (200 − 250) ÷ (250 − 50) = −0.25, shown with one decimal like every ratio.
        let study = priced(&mut editing, price).await;
        let verdict = &study["verdict"];
        assert_eq!(verdict["position"], position, "{price}");
        assert_eq!(verdict["ratio"], ratio, "{price}");
        // The projected return of section 5, the same figure.
        assert_eq!(
            verdict["return"], study["figures"]["s5"]["total_return"],
            "{price}"
        );
        assert_eq!(study["price"]["value"], format!("{price}.00"));
        assert_eq!(study["price"]["date"], "2027-03-14");
    }
    here.db.remove().await;
}

/// E03-REQ-82 — full only when every input is ✓, given by a member and fresh; a cell to review,
/// a proposed value or a price 8 days old makes it provisional, each named.
#[tokio::test]
async fn the_verdict_is_provisional_until_every_input_is_checked_given_and_fresh() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let mut editing = ranged(&here, &bob).await;
    let study = priced(&mut editing, "100").await;
    assert_eq!(study["verdict"]["integrity"], "full");
    assert_eq!(study["verdict"]["reasons"], json!([]));
    assert_eq!(study["price"]["stale"], false);

    // A cell back to review.
    let study = editing
        .enter(Entry::Check {
            figure: "eps".to_string(),
            year: 2022,
            checked: false,
        })
        .await
        .unwrap();
    assert_eq!(study["verdict"]["integrity"], "provisional");
    assert_eq!(study["verdict"]["reasons"], json!(["to_review"]));
    editing
        .enter(Entry::Check {
            figure: "eps".to_string(),
            year: 2022,
            checked: true,
        })
        .await
        .unwrap();

    // The high estimate cleared: the engine proposes one.
    let study = editing
        .enter(judgment("estimated_high_eps", None))
        .await
        .unwrap();
    assert_eq!(study["figures"]["s4"]["high_eps_source"], "proposed");
    assert_eq!(study["verdict"]["integrity"], "provisional");
    assert_eq!(study["verdict"]["reasons"], json!(["proposed"]));
    // Accepting the proposed growth makes it the member's: full again.
    let study = editing
        .enter(accept("projected_eps_growth_pct"))
        .await
        .unwrap();
    assert_eq!(study["figures"]["s4"]["high_eps_source"], "judged_growth");
    assert_eq!(study["verdict"]["integrity"], "full");

    // Seven days on, the price is still fresh; eight days on, it is stale.
    here.clock.advance(SignedDuration::from_hours(24 * 7));
    let study = read(&here.services, &bob, editing.id).await;
    assert_eq!(study["verdict"]["integrity"], "full");
    here.clock.advance(SignedDuration::from_hours(24));
    let study = read(&here.services, &bob, editing.id).await;
    assert_eq!(study["price"]["stale"], true);
    assert_eq!(study["verdict"]["integrity"], "provisional");
    assert_eq!(study["verdict"]["reasons"], json!(["stale"]));
    here.db.remove().await;
}
