//! E03-REQ-31 to 51 and E03-REQ-67 — the lock, confirmed entries saved as revisions with their
//! author, cell tags, typed facts, every judgment with its basis, undo inside an editing session,
//! and the currency decision of 2026-12-18. No test reaches EODHD.

mod common;

use common::eodhd::{Here, here};
use common::{PASSWORD, caller, sign_in};
use jiff::SignedDuration;
use serde_json::{Value, json};
use steadyinvest_services::{
    AccessLevel, Caller, Clock, Entry, LockTaken, Refusal, Services, StudyRequest, study_json,
};
use uuid::Uuid;

/// A study of NESN.SW from the stand-in's fetch, by Bob.
async fn fetched(here: &Here, bob: &Caller) -> Uuid {
    here.services.look_up(bob, "NESN.SW").await.unwrap();
    let request = StudyRequest {
        ticker: "NESN.SW".to_string(),
        ..Default::default()
    };
    here.services.create_study(bob, &request).await.unwrap().id
}

async fn read(services: &Services, who: &Caller, id: Uuid) -> Value {
    study_json(&services.study(who, id).await.unwrap())
}

fn judgment(field: &str, value: &str) -> Entry {
    Entry::Judgment {
        field: field.to_string(),
        value: Some(value.to_string()),
    }
}

fn check(figure: &str, year: i32, checked: bool) -> Entry {
    Entry::Check {
        figure: figure.to_string(),
        year,
        checked,
    }
}

fn figure(figure: &str, year: i32, value: Option<&str>) -> Entry {
    Entry::Figure {
        figure: figure.to_string(),
        year,
        value: value.map(str::to_string),
    }
}

/// One member editing: the lock, and the version the next entry names.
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

    async fn undo(&mut self) -> Result<Value, Refusal> {
        let view = self
            .services
            .undo(self.who, self.id, self.lock.token, self.lock.version)
            .await?;
        self.lock.version = view.stored.revision.number;
        Ok(study_json(&view))
    }
}

/// E03-REQ-31, 32, 33, INV-3 — a change without the lock, with a wrong token, from another
/// member or on an earlier version is refused and changes nothing.
#[tokio::test]
async fn only_the_lock_holder_on_the_latest_version_changes_a_study() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let id = fetched(&here, &bob).await;
    let entry = judgment("judged_avg_high_pe", "20");

    // Without the lock.
    let refused = here
        .services
        .enter(&bob, id, Uuid::new_v4(), 1, &entry)
        .await;
    assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    assert!(matches!(
        here.services.take_lock(&rita, id).await,
        Err(Refusal::NotAllowed)
    ));

    let mut editing = Editing::start(&here.services, &bob, id).await;
    assert_eq!(editing.lock.version, 1);
    let held = here.services.take_lock(&carl, id).await;
    assert!(
        matches!(&held, Err(Refusal::StudyLocked { by, .. }) if by == "Bob"),
        "{held:?}"
    );
    // Another member with the holder's token, or the holder with another token.
    let token = editing.lock.token;
    for (who, token) in [(&carl, token), (&bob, Uuid::new_v4())] {
        let refused = here.services.enter(who, id, token, 1, &entry).await;
        assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    }
    let before = read(&here.services, &bob, id).await;
    assert_eq!(before["version"], 1);
    assert_eq!(
        before["editor"],
        json!({ "name": "Bob", "since": here.clock.now().to_string(), "you": true,
            "session": editing.lock.session })
    );
    assert_eq!(
        read(&here.services, &carl, id).await["editor"]["you"],
        false
    );

    // Saved once; the same version a second time (a second tab) is refused.
    let saved = editing.enter(entry.clone()).await.unwrap();
    assert_eq!(saved["version"], 2);
    // An entry that changes nothing is refused too without the token.
    let same = here
        .services
        .enter(&bob, id, Uuid::new_v4(), 2, &entry)
        .await;
    assert!(matches!(same, Err(Refusal::NoLock)), "{same:?}");
    let stale = here
        .services
        .enter(&bob, id, token, 1, &judgment("judged_avg_high_pe", "25"))
        .await;
    assert!(matches!(stale, Err(Refusal::StaleVersion)), "{stale:?}");
    let after = read(&here.services, &bob, id).await;
    assert_eq!(after["version"], 2);
    assert_eq!(after["judgment"]["values"]["judged_avg_high_pe"], "20");
    let authors = here
        .db
        .shared_store()
        .await
        .revision_authors(id)
        .await
        .unwrap();
    assert_eq!(authors.len(), 2, "refusals add nothing");
    here.db.remove().await;
}

/// E03-REQ-34 — a session runs from the taking of a lock to its end; a token of an ended session
/// writes nothing.
#[tokio::test]
async fn each_editing_session_has_its_start_and_its_end() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = fetched(&here, &bob).await;
    let mut first = Editing::start(&here.services, &bob, id).await;
    first
        .enter(judgment("judged_avg_low_pe", "11"))
        .await
        .unwrap();
    here.clock.advance(SignedDuration::from_mins(5));
    here.services
        .end_lock(&bob, id, first.lock.token)
        .await
        .unwrap();
    assert!(read(&here.services, &bob, id).await["editor"].is_null());
    let refused = first.enter(judgment("judged_avg_low_pe", "12")).await;
    assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    assert!(matches!(
        here.services.end_lock(&bob, id, first.lock.token).await,
        Err(Refusal::NoLock)
    ));
    here.clock.advance(SignedDuration::from_mins(1));
    let second = Editing::start(&here.services, &bob, id).await;
    assert_eq!(second.lock.version, 2);
    // "Edit" again by the holder replaces the session.
    let third = Editing::start(&here.services, &bob, id).await;
    assert_ne!(second.lock.token, third.lock.token);

    // E03-REQ-51: a judgment that nobody set has empty details.
    let never = here
        .services
        .judgment_details(&bob, id, "rationale")
        .await
        .unwrap();
    assert_eq!((never.basis, never.facts.len()), (None, 0));

    let sessions = here
        .db
        .shared_store()
        .await
        .edit_sessions(id)
        .await
        .unwrap();
    assert_eq!(sessions.len(), 3);
    let start = "2027-03-14T08:00:00Z".parse::<jiff::Timestamp>().unwrap();
    assert_eq!(sessions[0].member, "Bob");
    assert_eq!(sessions[0].started_at, start);
    assert_eq!(
        sessions[0].ended_at,
        Some(start + SignedDuration::from_mins(5))
    );
    assert_eq!(sessions[0].reason.as_deref(), Some("finished"));
    assert_eq!(sessions[1].reason.as_deref(), Some("replaced"));
    assert_eq!(sessions[2].ended_at, None);
    here.db.remove().await;
}

/// E03-REQ-35, 39, 41, 42, 43, 44 — fetched cells start untagged; ✓ one cell at a time; a cleared
/// ✓ is "to review"; a typed figure is a fact with the member as source and starts untagged; a
/// value that changes nothing adds no revision.
#[tokio::test]
async fn cells_are_checked_one_by_one_and_typed_figures_are_facts() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = fetched(&here, &bob).await;
    let study = read(&here.services, &bob, id).await;
    for year in study["years"].as_array().unwrap() {
        for (_, cell) in year["cells"].as_object().unwrap() {
            if !cell.is_null() {
                assert_eq!(cell["tag"], Value::Null, "{cell}");
            }
        }
    }
    let mut editing = Editing::start(&here.services, &bob, id).await;
    let study = editing.enter(check("sales", 2024, true)).await.unwrap();
    assert_eq!(study["years"][1]["cells"]["sales"]["tag"], "validated");
    assert_eq!(study["years"][0]["cells"]["sales"]["tag"], Value::Null);
    let study = editing.enter(check("sales", 2024, false)).await.unwrap();
    assert_eq!(study["years"][1]["cells"]["sales"]["tag"], "to_review");
    let study = editing.enter(check("sales", 2024, true)).await.unwrap();
    assert_eq!(study["years"][1]["cells"]["sales"]["tag"], "validated");
    let version = study["version"].clone();
    // The same tag again, and the same value again: nothing is added.
    let same = editing.enter(check("sales", 2024, true)).await.unwrap();
    assert_eq!(same["version"], version);
    let same = editing
        .enter(figure("sales", 2024, Some("9500.0")))
        .await
        .unwrap();
    assert_eq!(same["version"], version);
    // A missing cell cannot be checked; an unknown figure is refused.
    let missing = editing.enter(check("sales", 2026, true)).await;
    assert!(matches!(missing, Err(Refusal::InvalidEntry)), "{missing:?}");
    let unknown = editing.enter(figure("price", 2024, Some("1"))).await;
    assert!(matches!(unknown, Err(Refusal::InvalidEntry)), "{unknown:?}");
    let bad = editing.enter(figure("sales", 2024, Some("12,5"))).await;
    assert!(matches!(bad, Err(Refusal::InvalidNumber)), "{bad:?}");

    // A ✓ cell is protected: typing or clearing it is refused until the ✓ is cleared, which
    // leaves it to review.
    let refused = editing.enter(figure("sales", 2024, Some("9612.5"))).await;
    assert!(matches!(refused, Err(Refusal::CheckedCell)), "{refused:?}");
    let refused = editing.enter(figure("sales", 2024, None)).await;
    assert!(matches!(refused, Err(Refusal::CheckedCell)), "{refused:?}");
    let study = editing.enter(check("sales", 2024, false)).await.unwrap();
    assert_eq!(study["years"][1]["cells"]["sales"]["tag"], "to_review");

    // A typed figure replaces the one to review, untagged, with Bob as its source.
    here.clock.advance(SignedDuration::from_mins(1));
    let study = editing
        .enter(figure("sales", 2024, Some("9612.5")))
        .await
        .unwrap();
    let sales = &study["years"][1]["cells"]["sales"];
    assert_eq!(sales["exact"], "9612.5");
    assert_eq!(sales["source"], "typed");
    assert_eq!(sales["provider"], "member");
    assert_eq!(sales["author"], "Bob");
    assert_eq!(sales["at"], here.clock.now().to_string());
    assert_eq!(sales["tag"], Value::Null);
    assert_eq!(sales["earlier"][0]["value"], "9500");
    // A figure typed for a missing cell, and one cleared.
    let study = editing
        .enter(figure("sales", 2026, Some("10000")))
        .await
        .unwrap();
    // 2026 now has sales: the window ends there, and 2025 stays as a row of missing figures
    // (E03-REQ-125).
    assert_eq!(study["years"][2]["year"], 2025);
    assert_eq!(study["years"][2]["cells"]["sales"], Value::Null);
    assert_eq!(study["years"][3]["cells"]["sales"]["exact"], "10000");
    let study = editing.enter(figure("sales", 2026, None)).await.unwrap();
    assert_eq!(study["years"][2]["year"], 2026);
    assert_eq!(study["years"][2]["cells"]["sales"], Value::Null);
    here.db.remove().await;
}

/// E03-REQ-44, 49 — a typed price is a fact of today with the member as source; the figures use
/// it at once.
#[tokio::test]
async fn a_typed_price_is_a_fact_that_the_figures_use() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = fetched(&here, &bob).await;
    let mut editing = Editing::start(&here.services, &bob, id).await;
    editing
        .enter(judgment("judged_avg_high_pe", "20"))
        .await
        .unwrap();
    let before = editing
        .enter(judgment("estimated_high_eps", "12"))
        .await
        .unwrap();
    assert_ne!(before["figures"]["s4"]["target"], Value::Null);
    for bad in ["0", "-1", "abc"] {
        let refused = editing
            .enter(Entry::Price {
                value: bad.to_string(),
            })
            .await;
        assert!(matches!(refused, Err(Refusal::InvalidNumber)), "{bad}");
    }
    let study = editing
        .enter(Entry::Price {
            value: "101.5".to_string(),
        })
        .await
        .unwrap();
    assert_eq!(study["price"]["value"], "101.50");
    assert_eq!(study["price"]["source"], "typed");
    assert_eq!(study["price"]["author"], "Bob");
    assert_eq!(study["price"]["date"], "2027-03-14");
    assert_ne!(
        study["figures"]["s4"]["target"],
        before["figures"]["s4"]["target"]
    );
    let facts = here.db.shared_store().await.facts("NESN.SW").await.unwrap();
    let typed = facts.iter().find(|f| f.provider == "member").unwrap();
    assert_eq!(
        (typed.kind.as_str(), typed.author.as_deref()),
        ("price", Some("Bob"))
    );
    here.db.remove().await;
}

/// E03-REQ-45 to 51 — every judgment typed is stored with its author, date, starting facts and
/// method version; a changed P/E gives new zones, ratio and target at once.
#[tokio::test]
async fn every_judgment_is_stored_with_its_basis_and_recalculated() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = fetched(&here, &bob).await;
    let mut editing = Editing::start(&here.services, &bob, id).await;
    for (field, value) in [
        ("judged_avg_low_pe", "10"),
        ("estimated_high_eps", "12.5"),
        ("estimated_low_eps", "8"),
        ("projected_sales_growth_pct", "6"),
        ("projected_eps_growth_pct", "7.25"),
        ("recent_severe_low", "70"),
        ("present_full_year_dividend", "3.1"),
        ("judged_avg_high_pe", "18"),
    ] {
        let study = editing.enter(judgment(field, value)).await.unwrap();
        assert_eq!(study["judgment"]["values"][field], value, "{field}");
        let basis = &study["judgment"]["basis"][field];
        assert_eq!(basis["author"], "Bob", "{field}");
        assert_eq!(basis["method_version"], steadyinvest_core::METHOD_VERSION);
        assert_eq!(basis["at"], here.clock.now().to_string());
        assert_eq!(basis["revision"], study["version"]);
    }
    let before = read(&here.services, &bob, id).await;
    let s4 = &before["figures"]["s4"];
    assert_eq!(s4["high_pe"], "18.0");
    assert_eq!(s4["forecast_high"], "225.00");
    // E03-REQ-49: another P/E, new figures.
    let after = editing
        .enter(judgment("judged_avg_high_pe", "20"))
        .await
        .unwrap();
    let s4 = &after["figures"]["s4"];
    assert_eq!(s4["forecast_high"], "250.00");
    assert_ne!(s4["zones"], before["figures"]["s4"]["zones"]);
    assert_ne!(s4["ratio"], before["figures"]["s4"]["ratio"]);

    for letter in ["b", "c", "d", "a"] {
        let study = editing
            .enter(Entry::Option {
                letter: letter.to_string(),
            })
            .await
            .unwrap();
        assert_eq!(study["judgment"]["option"], letter);
        assert_eq!(study["figures"]["s4"]["option"], letter);
    }
    assert_eq!(
        after["figures"]["s4"]["candidates"]["c"], "70.00",
        "option (c) takes the recent severe low"
    );
    let refused = editing
        .enter(Entry::Option {
            letter: "e".to_string(),
        })
        .await;
    assert!(matches!(refused, Err(Refusal::InvalidEntry)));

    // E03-REQ-47: an excluded year is a judgment, and the line leaves it out.
    let study = editing
        .enter(Entry::Excluded {
            year: 2023,
            excluded: true,
        })
        .await
        .unwrap();
    assert_eq!(study["judgment"]["excluded_years"], json!([2023]));
    assert_eq!(
        study["judgment"]["basis"]["excluded_years"]["author"],
        "Bob"
    );
    assert_ne!(
        study["figures"]["s1"]["sales_line"],
        after["figures"]["s1"]["sales_line"]
    );

    // E03-REQ-48: the rationale.
    let study = editing
        .enter(Entry::Rationale {
            text: "Strong brands.\nSteady margins.".to_string(),
        })
        .await
        .unwrap();
    assert_eq!(
        study["judgment"]["rationale"],
        "Strong brands.\nSteady margins."
    );
    let long = editing
        .enter(Entry::Rationale {
            text: "x".repeat(4001),
        })
        .await;
    assert!(matches!(long, Err(Refusal::RationaleTooLong { max: 4000 })));

    // A cleared judgment is not set any more: its details are empty.
    let study = editing
        .enter(Entry::Judgment {
            field: "estimated_low_eps".to_string(),
            value: None,
        })
        .await
        .unwrap();
    assert_eq!(
        study["judgment"]["values"]["estimated_low_eps"],
        Value::Null
    );
    assert_eq!(study["judgment"]["basis"]["estimated_low_eps"], Value::Null);

    // E03-REQ-50, 51: the details name the facts the study used when the P/E was set.
    let details = here
        .services
        .judgment_details(&bob, id, "judged_avg_high_pe")
        .await
        .unwrap();
    let basis = details.basis.unwrap();
    assert_eq!(basis.author, "Bob");
    assert_eq!(basis.method_version, steadyinvest_core::METHOD_VERSION);
    let used = here.services.study(&bob, id).await.unwrap().stored.used;
    assert_eq!(details.facts.len(), used.len());
    assert!(details.facts.iter().all(|f| used.contains(&f.id)));
    let none = here
        .services
        .judgment_details(&bob, id, "judged_avg_low_pe")
        .await
        .unwrap();
    assert!(none.basis.is_some());
    let unknown = here.services.judgment_details(&bob, id, "price").await;
    assert!(matches!(unknown, Err(Refusal::InvalidEntry)));
    here.db.remove().await;
}

/// E03-REQ-67 — undo gives back the member's previous entries of the session, one by one, as new
/// revisions; never a typed price, never across sessions.
#[tokio::test]
async fn undo_restores_the_own_entries_of_the_session() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = fetched(&here, &bob).await;
    let mut editing = Editing::start(&here.services, &bob, id).await;
    let nothing = editing.undo().await;
    assert!(
        matches!(nothing, Err(Refusal::NothingToUndo)),
        "{nothing:?}"
    );
    editing
        .enter(judgment("judged_avg_high_pe", "18"))
        .await
        .unwrap();
    editing.enter(check("eps", 2024, true)).await.unwrap();
    editing
        .enter(Entry::Price {
            value: "90".to_string(),
        })
        .await
        .unwrap();
    editing
        .enter(judgment("judged_avg_high_pe", "21"))
        .await
        .unwrap();

    let study = editing.undo().await.unwrap();
    assert_eq!(study["judgment"]["values"]["judged_avg_high_pe"], "18");
    assert_eq!(study["price"]["value"], "90.00", "the typed price stays");
    assert_eq!(study["years"][1]["cells"]["eps"]["tag"], "validated");
    let study = editing.undo().await.unwrap();
    assert_eq!(study["years"][1]["cells"]["eps"]["tag"], Value::Null);
    let study = editing.undo().await.unwrap();
    assert_eq!(
        study["judgment"]["values"]["judged_avg_high_pe"],
        Value::Null
    );
    assert_eq!(study["judgment"]["basis"], json!({}));
    assert!(matches!(editing.undo().await, Err(Refusal::NothingToUndo)));
    assert_eq!(study["version"], 8, "each undo is a revision");

    // A new entry, then a new session: nothing of the first session comes back.
    editing.enter(check("eps", 2023, true)).await.unwrap();
    let mut next = Editing::start(&here.services, &bob, id).await;
    assert!(matches!(next.undo().await, Err(Refusal::NothingToUndo)));
    here.db.remove().await;
}

/// The lead decision of 2026-12-18 — an empty study typed in EUR, then fetched in CHF: the
/// provider's currency applies and the page learns the typed one.
#[tokio::test]
async fn the_provider_currency_wins_over_the_typed_one() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let request = StudyRequest {
        ticker: "NESN.SW".to_string(),
        empty: true,
        currency: Some("EUR".to_string()),
        company_name: None,
    };
    let id = here.services.create_study(&bob, &request).await.unwrap().id;
    let study = read(&here.services, &bob, id).await;
    assert_eq!(study["quote_currency"], "EUR");
    assert_eq!(study["typed_currency"], Value::Null);
    here.services.look_up(&bob, "NESN.SW").await.unwrap();
    let study = read(&here.services, &bob, id).await;
    assert_eq!(study["quote_currency"], "CHF");
    assert_eq!(study["statement_currency"], "CHF");
    assert_eq!(study["typed_currency"], "EUR");
    assert_eq!(study["price"]["currency"], "CHF");
    // A price typed now is in the provider's currency.
    let mut editing = Editing::start(&here.services, &bob, id).await;
    let study = editing
        .enter(Entry::Price {
            value: "85".to_string(),
        })
        .await
        .unwrap();
    assert_eq!(study["price"]["currency"], "CHF");
    here.db.remove().await;
}

/// Done when — read again by new services over the same database, every confirmed entry is
/// there with its author; and the check
/// beyond the criteria: 200 random entries, whose last revision equals the study rebuilt from
/// them.
#[tokio::test]
async fn random_entries_are_read_again_by_new_services_and_rebuild_the_study() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = fetched(&here, &bob).await;
    let mut editing = Editing::start(&here.services, &bob, id).await;
    // The expected state: what each entry should leave, with the states that undo goes back to.
    let mut state = Model::of(&read(&here.services, &bob, id).await);
    let mut undo: Vec<Model> = Vec::new();
    let mut seed: u64 = 0x5eed_1234;
    let mut next = |n: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    let fields = [
        "judged_avg_high_pe",
        "judged_avg_low_pe",
        "estimated_low_eps",
    ];
    let cells = [
        ("sales", 2023),
        ("sales", 2024),
        ("eps", 2024),
        ("low_price", 2023),
    ];
    let mut saved = 0;
    for _ in 0..200 {
        let before = state.clone();
        let choice = next(6);
        let entry = match choice {
            0 => {
                let field = fields[next(3) as usize];
                let value = format!("{}.{}", 5 + next(20), 1 + next(9));
                state.judgments.insert(field.to_string(), value.clone());
                Some(judgment(field, &value))
            }
            1 => {
                let (kind, year) = cells[next(4) as usize];
                let checked = next(2) == 0;
                let key = format!("{kind}:{year}");
                let tag = if checked { "validated" } else { "to_review" };
                state.tags.insert(key, tag.to_string());
                Some(check(kind, year, checked))
            }
            2 => {
                let (kind, year) = cells[next(4) as usize];
                let value = format!("{}", 1 + next(9000));
                let key = format!("{kind}:{year}");
                let protected = state.tags.get(&key).map(String::as_str) == Some("validated");
                if state.figures.get(&key) != Some(&value) {
                    if protected {
                        // A ✓ cell is refused and nothing changes.
                        let refused = editing.enter(figure(kind, year, Some(&value))).await;
                        assert!(matches!(refused, Err(Refusal::CheckedCell)), "{refused:?}");
                        continue;
                    }
                    state.figures.insert(key.clone(), value.clone());
                    state.tags.remove(&key);
                }
                Some(figure(kind, year, Some(&value)))
            }
            3 => {
                let text = format!("Reason {}", next(5));
                state.rationale = Some(text.clone());
                Some(Entry::Rationale { text })
            }
            4 => {
                let year = 2023 + next(2) as i32;
                let excluded = next(2) == 0;
                state.excluded.retain(|y| *y != year);
                if excluded {
                    state.excluded.push(year);
                    state.excluded.sort_unstable();
                }
                Some(Entry::Excluded { year, excluded })
            }
            _ => None,
        };
        match entry {
            Some(entry) => {
                editing.enter(entry).await.unwrap();
                if state != before {
                    undo.push(before);
                    saved += 1;
                }
            }
            None => match editing.undo().await {
                Ok(_) => state = undo.pop().expect("an entry to undo"),
                Err(Refusal::NothingToUndo) => assert!(undo.is_empty()),
                Err(e) => panic!("{e}"),
            },
        }
    }
    assert!(saved > 100, "{saved}");
    let last = read(&here.services, &bob, id).await;
    assert_eq!(Model::of(&last), state);

    // A new server over the same database: the same study, every revision with Bob as its author.
    // A full start gives the role a new password, so only this store is used from here on.
    let restarted = here.db.store().await;
    let services = Services::new(
        restarted.clone(),
        here.clock.clone(),
        here.db.private_folder.clone(),
        &here.eodhd.address,
    )
    .unwrap();
    let bob = caller(
        &services,
        &sign_in(&services, "Bob", PASSWORD).await.unwrap(),
    )
    .await;
    assert_eq!(read(&services, &bob, id).await, last);
    let authors = restarted.revision_authors(id).await.unwrap();
    assert_eq!(authors.len() as i64, last["version"].as_i64().unwrap());
    assert!(authors.iter().all(|(_, name, _)| name == "Bob"));
    here.db.remove().await;
}

/// What the random test follows of a study.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Model {
    judgments: std::collections::BTreeMap<String, String>,
    tags: std::collections::BTreeMap<String, String>,
    figures: std::collections::BTreeMap<String, String>,
    rationale: Option<String>,
    excluded: Vec<i32>,
}

impl Model {
    fn of(study: &Value) -> Self {
        let mut model = Model {
            judgments: Default::default(),
            tags: Default::default(),
            figures: Default::default(),
            rationale: study["judgment"]["rationale"].as_str().map(str::to_string),
            excluded: study["judgment"]["excluded_years"]
                .as_array()
                .unwrap()
                .iter()
                .map(|y| y.as_i64().unwrap() as i32)
                .collect(),
        };
        for (field, value) in study["judgment"]["values"].as_object().unwrap() {
            if let Some(v) = value.as_str() {
                model.judgments.insert(field.clone(), v.to_string());
            }
        }
        for year in study["years"].as_array().unwrap() {
            for (kind, cell) in year["cells"].as_object().unwrap() {
                if cell.is_null() {
                    continue;
                }
                let key = format!("{kind}:{}", year["year"]);
                model
                    .figures
                    .insert(key.clone(), cell["exact"].as_str().unwrap().to_string());
                if let Some(tag) = cell["tag"].as_str() {
                    model.tags.insert(key, tag.to_string());
                }
            }
        }
        model
    }
}
