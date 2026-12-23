//! E03-REQ-91 to 105 — what blocks a validation, the validation itself, the state of a study
//! against it, the band and the comparison; the columns of the lists. Studies are typed by hand
//! on empty studies, and every golden case is validated; no test reaches EODHD.

mod common;

use common::eodhd::{Here, closes, here};
use jiff::SignedDuration;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::str::FromStr;
use steadyinvest_services::{
    AccessLevel, Blocker, Caller, Clock, Entry, LockTaken, Refusal, Services, StudyRequest,
    StudyState, study_json,
};
use uuid::Uuid;

async fn hand(here: &Here, who: &Caller, ticker: &str) -> Uuid {
    let request = StudyRequest {
        ticker: ticker.to_string(),
        empty: true,
        currency: Some("CHF".to_string()),
        company_name: None,
    };
    here.services.create_study(who, &request).await.unwrap().id
}

fn judgment(field: &str, value: Option<&str>) -> Entry {
    Entry::Judgment {
        field: field.to_string(),
        value: value.map(str::to_string),
    }
}

fn check(figure: &str, year: i32, checked: bool) -> Entry {
    Entry::Check {
        figure: figure.to_string(),
        year,
        checked,
    }
}

fn price(value: &str) -> Entry {
    Entry::Price {
        value: value.to_string(),
    }
}

fn rationale(text: &str) -> Entry {
    Entry::Rationale {
        text: text.to_string(),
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

    async fn enter(&mut self, entry: Entry) -> Value {
        let view = self
            .services
            .enter(
                self.who,
                self.id,
                self.lock.token,
                self.lock.version,
                &entry,
            )
            .await
            .unwrap();
        self.lock.version = view.stored.revision.number;
        study_json(&view)
    }

    async fn validate(&mut self) -> Result<Value, Refusal> {
        let view = self
            .services
            .validate(self.who, self.id, self.lock.token, self.lock.version)
            .await?;
        self.lock.version = view.stored.revision.number;
        Ok(study_json(&view))
    }

    /// The refusal of a validation, with its blockers; nothing written.
    async fn blocked(&mut self) -> Vec<Blocker> {
        let before = self.services.study(self.who, self.id).await.unwrap();
        let blockers = match self.validate().await {
            Err(Refusal::ValidationBlocked(b)) => b,
            other => panic!("not blocked: {other:?}"),
        };
        let after = self.services.study(self.who, self.id).await.unwrap();
        assert_eq!(
            after.stored.revision.number, before.stored.revision.number,
            "a refused validation writes nothing"
        );
        assert_eq!(after.validation, before.validation);
        blockers
    }
}

const YEARS: [i32; 5] = [2020, 2021, 2022, 2023, 2024];

/// Five complete years, typed and trusted, and the four judgments of a range from 50 to 200 (zones
/// up to 87.50, 162.50 and 200). No price, no rationale. `suspicious`: the EPS of 2022 is 9, up
/// 104.5 % from 4.4, which a check flags (E03-REQ-129); 2023 then falls by 41 %, within the
/// threshold.
async fn complete<'a>(
    here: &'a Here,
    bob: &'a Caller,
    ticker: &str,
    suspicious: bool,
) -> Editing<'a> {
    let id = hand(here, bob, ticker).await;
    let mut editing = Editing::start(&here.services, bob, id).await;
    for (figure, values, checked) in [
        ("sales", ["100", "110", "121", "133", "146"], true),
        (
            "eps",
            [
                "4",
                "4.4",
                if suspicious { "9" } else { "4.8" },
                "5.3",
                "5.8",
            ],
            false,
        ),
        ("high_price", ["80", "90", "95", "100", "110"], true),
        ("low_price", ["50", "55", "60", "65", "70"], true),
    ] {
        for (year, value) in YEARS.iter().zip(values) {
            editing
                .enter(Entry::Figure {
                    figure: figure.to_string(),
                    year: *year,
                    value: Some(value.to_string()),
                })
                .await;
            if checked {
                editing.enter(check(figure, *year, true)).await;
            }
        }
    }
    for (field, value) in [
        ("judged_avg_high_pe", "20"),
        ("judged_avg_low_pe", "10"),
        ("estimated_high_eps", "10"),
        ("estimated_low_eps", "5"),
    ] {
        editing.enter(judgment(field, Some(value))).await;
    }
    editing
}

fn kinds(blockers: &[Blocker]) -> Vec<&'static str> {
    blockers
        .iter()
        .map(|b| match b {
            Blocker::WaitingSplit { .. } => "waiting_split",
            Blocker::Review => "review",
            Blocker::Suspicious { .. } => "suspicious",
            Blocker::ToReview { .. } => "to_review",
            Blocker::Missing { .. } => "missing",
            Blocker::Proposed { .. } => "proposed",
            Blocker::EmptyJudgment { .. } => "empty_judgment",
            Blocker::Rationale => "rationale",
            Blocker::StalePrice => "stale_price",
            Blocker::MissingPrice => "missing_price",
            Blocker::FewYears => "few_years",
            Blocker::Currency { .. } => "currency",
            Blocker::NoFigures => "no_figures",
            Blocker::NotFull => "not_full",
            Blocker::AlreadyValidated => "already_validated",
        })
        .collect()
}

/// E03-REQ-91, 93 to 97 — each blocker alone refuses the validation with its reason and writes
/// nothing; so does a validation without the lock or on an earlier version.
#[tokio::test]
async fn each_blocker_refuses_the_validation_with_its_reason() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let mut editing = complete(&here, &bob, "BLOCK.SW", true).await;

    // E03-REQ-128, 131, 185 — the typed figures are trusted, and a typed value counts as checked
    // even when it trips the 50 % rule (the EPS of 2022, +104.5 %): no price, no rationale block.
    // The study lists the same, and no "unchecked" item.
    let blockers = editing.blocked().await;
    assert_eq!(kinds(&blockers), ["rationale", "missing_price"]);
    let study = study_json(&here.services.study(&bob, editing.id).await.unwrap());
    assert_eq!(study["blockers"].as_array().unwrap().len(), 2);
    assert_eq!(study["state"], "draft");
    assert_eq!(study["years"][2]["cells"]["eps"]["suspicious"], Value::Null);
    assert_eq!(study["suspicious"], json!([]));

    editing.enter(price("100")).await;
    // E03-REQ-95 — the rationale alone.
    assert_eq!(editing.blocked().await, vec![Blocker::Rationale]);
    editing.enter(rationale("Steady brand.")).await;

    // A figure to review.
    editing.enter(check("eps", 2022, false)).await;
    assert_eq!(
        editing.blocked().await,
        vec![Blocker::ToReview {
            figure: "eps",
            year: 2022
        }]
    );
    editing.enter(check("eps", 2022, true)).await;

    // E03-REQ-94 — the high EPS proposed by the line, not given by a member.
    editing.enter(judgment("estimated_high_eps", None)).await;
    assert_eq!(
        editing.blocked().await,
        vec![Blocker::Proposed {
            field: "estimated_high_eps"
        }]
    );
    editing
        .enter(judgment("estimated_high_eps", Some("10")))
        .await;

    // E03-REQ-95 — an empty judgment the verdict uses; the input of the chosen forecast low.
    editing.enter(judgment("judged_avg_low_pe", None)).await;
    assert_eq!(
        editing.blocked().await,
        vec![Blocker::EmptyJudgment {
            field: "judged_avg_low_pe"
        }]
    );
    editing
        .enter(judgment("judged_avg_low_pe", Some("10")))
        .await;
    editing
        .enter(Entry::Option {
            letter: "c".to_string(),
        })
        .await;
    assert_eq!(
        editing.blocked().await,
        vec![Blocker::EmptyJudgment {
            field: "recent_severe_low"
        }]
    );
    editing
        .enter(Entry::Option {
            letter: "a".to_string(),
        })
        .await;

    // E03-REQ-97 — without the lock, with another token, on an earlier version.
    let stale = editing.lock.version - 1;
    let refused = here
        .services
        .validate(&bob, editing.id, editing.lock.token, stale)
        .await;
    assert!(matches!(refused, Err(Refusal::StaleVersion)), "{refused:?}");
    let refused = here
        .services
        .validate(&bob, editing.id, Uuid::new_v4(), editing.lock.version)
        .await;
    assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let refused = here
        .services
        .validate(&carl, editing.id, editing.lock.token, editing.lock.version)
        .await;
    assert!(matches!(refused, Err(Refusal::NoLock)), "{refused:?}");
    let dora = here.member("Dora", AccessLevel::ReadOnly).await;
    let refused = here
        .services
        .validate(&dora, editing.id, editing.lock.token, editing.lock.version)
        .await;
    assert!(matches!(refused, Err(Refusal::NotAllowed)), "{refused:?}");

    // E03-REQ-96 — eight days on, the price is stale (the lock ended meanwhile: taken again).
    here.clock.advance(SignedDuration::from_hours(24 * 8));
    let mut again = Editing::start(&here.services, &bob, editing.id).await;
    assert_eq!(again.blocked().await, vec![Blocker::StalePrice]);
    // A typed price of today makes it fresh: nothing blocks any more.
    again.enter(price("100")).await;
    assert_eq!(
        study_json(&here.services.study(&bob, again.id).await.unwrap())["blockers"],
        json!([])
    );
    again.validate().await.unwrap();
    here.db.remove().await;
}

/// E04-REQ-30, 31 — a waiting split alone refuses the validation and takes the full verdict of a
/// validated study away; its rejection gives both back.
#[tokio::test]
async fn a_waiting_split_refuses_the_validation() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let mut editing = complete(&here, &bob, "SPLIT.SW", false).await;
    editing.enter(price("100")).await;
    editing.enter(rationale("Steady brand.")).await;
    let validated = editing.validate().await.unwrap();
    assert_eq!(validated["verdict"]["integrity"], "full");

    here.eodhd
        .serve_prices("SPLIT.SW", closes(&[("2027-03-12", "100")]));
    here.eodhd
        .serve_splits("SPLIT.SW", &[("2027-03-14", "2.000000/1.000000")]);
    here.update().await;
    let study = study_json(&here.services.study(&bob, editing.id).await.unwrap());
    assert_eq!(study["state"], "validated");
    assert_eq!(study["verdict"]["integrity"], "provisional");
    assert_eq!(study["verdict"]["reasons"], json!(["waiting_split"]));
    assert_eq!(
        study["verdict"]["position"],
        validated["verdict"]["position"]
    );
    let waits = Blocker::WaitingSplit {
        date: "2027-03-14".to_string(),
        new: "2".to_string(),
        old: "1".to_string(),
    };
    let blocked = editing.blocked().await;
    assert_eq!(blocked, [waits.clone(), Blocker::AlreadyValidated]);
    editing
        .enter(rationale("Steady brand, steady sales."))
        .await;
    assert_eq!(editing.blocked().await, [waits]);

    let split = here.services.open_splits(&bob).await.unwrap()[0].id;
    here.services.reject_split(&bob, split).await.unwrap();
    let validated = editing.validate().await.unwrap();
    assert_eq!(validated["verdict"]["integrity"], "full");
    here.db.remove().await;
}

/// Fewer than 5 complete years: the engine never gives a full verdict, so it blocks.
#[tokio::test]
async fn fewer_than_five_years_block_the_validation() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let mut editing = complete(&here, &bob, "FEW.SW", false).await;
    editing.enter(price("100")).await;
    editing.enter(rationale("Young company.")).await;
    for figure in ["sales", "eps", "high_price", "low_price"] {
        editing.enter(check(figure, 2020, false)).await;
        editing
            .enter(Entry::Figure {
                figure: figure.to_string(),
                year: 2020,
                value: None,
            })
            .await;
    }
    assert!(kinds(&editing.blocked().await).contains(&"few_years"));
    here.db.remove().await;
}

/// The deferred decision of story 3.3 — a figure typed in EUR before a fetch brought CHF blocks
/// the validation until it is typed again.
#[tokio::test]
async fn a_figure_typed_in_another_currency_blocks_the_validation() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let request = StudyRequest {
        ticker: "NESN.SW".to_string(),
        empty: true,
        currency: Some("EUR".to_string()),
        company_name: None,
    };
    let id = here.services.create_study(&bob, &request).await.unwrap().id;
    let mut editing = Editing::start(&here.services, &bob, id).await;
    editing
        .enter(Entry::Figure {
            figure: "high_price".to_string(),
            year: 2020,
            value: Some("80".to_string()),
        })
        .await;
    assert!(!kinds(&editing.blocked().await).contains(&"currency"));
    here.services.look_up(&bob, "NESN.SW").await.unwrap();
    let blockers = editing.blocked().await;
    assert!(
        blockers.contains(&Blocker::Currency {
            figure: "high_price",
            year: 2020,
            currency: "EUR".to_string()
        }),
        "{blockers:?}"
    );
    // Typed again, it takes the study's currency.
    editing
        .enter(Entry::Figure {
            figure: "high_price".to_string(),
            year: 2020,
            value: Some("81".to_string()),
        })
        .await;
    assert!(!kinds(&editing.blocked().await).contains(&"currency"));
    here.db.remove().await;
}

/// A complete study, priced at 100 (hold zone) and with its rationale, validated by Bob.
async fn validated<'a>(here: &'a Here, bob: &'a Caller, ticker: &str) -> (Editing<'a>, Value) {
    let mut editing = complete(here, bob, ticker, false).await;
    editing.enter(price("100")).await;
    editing.enter(rationale("Steady brand.")).await;
    let study = editing.validate().await.unwrap();
    (editing, study)
}

fn decimals(text: &str) -> u32 {
    Decimal::from_str(text).unwrap().scale()
}

/// E03-REQ-98, 99, 101 — the validation is a revision by its validator, the verdict kept with
/// figures of at most 6 decimals; the study is validated, with the same figures as now.
#[tokio::test]
async fn a_validation_keeps_the_verdict_with_the_validator_and_the_date() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let (editing, study) = validated(&here, &bob, "VALID.SW").await;
    assert_eq!(study["state"], "validated");
    let validation = &study["validation"];
    assert_eq!(validation["by"], "Bob");
    assert_eq!(validation["at"], here.clock.now().to_string());
    assert_eq!(validation["revision"], study["version"]);
    assert_eq!(validation["differences"], json!([]));
    let rows = validation["rows"].as_array().unwrap();
    assert!(rows.iter().all(|r| r["differs"] == false), "{rows:?}");
    let position = rows.iter().find(|r| r["key"] == "position").unwrap();
    assert_eq!(position["validated"], "hold");

    // The revision: kind validation, by Bob, the state of the one before.
    let store = here.db.shared_store().await;
    let revisions = store.revision_authors(editing.id).await.unwrap();
    let (number, author, target) = revisions.last().unwrap();
    assert_eq!(
        (*number, author.as_str(), target.as_deref()),
        (
            study["version"].as_i64().unwrap() as i32,
            "Bob",
            Some("validation")
        )
    );
    let view = here.services.study(&bob, editing.id).await.unwrap();
    assert_eq!(view.state(), StudyState::Validated);
    let kept = &view.validation.as_ref().unwrap().verdict;
    assert!(kept.inputs_hash.len() == 64);
    for figure in [
        kept.relative_value_pct,
        kept.projected_appreciation_pct,
        kept.total_return_pct,
        kept.zones.as_ref().map(|z| z.forecast_high),
    ]
    .into_iter()
    .flatten()
    {
        assert!(decimals(&figure.to_string()) <= 6, "{figure}");
    }
    // The present verdict is the same, figure by figure.
    assert_eq!(
        view.record.as_ref().unwrap().total_return_pct,
        kept.total_return_pct
    );
    // The judgments and the checks are those of the revision before (INV-1).
    assert_eq!(study["judgment"]["values"]["judged_avg_high_pe"], "20");
    assert_eq!(study["years"][0]["cells"]["sales"]["tag"], "validated");
    here.db.remove().await;
}

/// E03-REQ-102, 104, 105 — a price alone leaves the study validated, and shows the band only
/// when it moves the zone; a judgment makes it changed; a judgment that moves one criterion shows
/// the band, a small one does not; the comparison gives both figures.
#[tokio::test]
async fn a_change_marks_the_study_and_the_band_names_the_zone_and_the_criteria() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let (mut editing, _) = validated(&here, &bob, "CHANGE.SW").await;

    // A price in the same zone, every criterion as it was: validated, no band; the price row
    // differs.
    let study = editing.enter(price("99")).await;
    assert_eq!(study["state"], "validated");
    assert_eq!(study["validation"]["differences"], json!([]));
    let rows = study["validation"]["rows"].as_array().unwrap();
    let row = |rows: &[Value], key: &str| rows.iter().find(|r| r["key"] == key).unwrap().clone();
    assert_eq!(
        row(rows, "price"),
        json!({ "key": "price", "validated": "100.00", "present": "99.00", "differs": true })
    );

    // A price in the buy zone: still validated (E03-REQ-102), the band names the zone and the
    // criteria it moves.
    let study = editing.enter(price("60")).await;
    assert_eq!(study["state"], "validated");
    let differences = study["validation"]["differences"].as_array().unwrap();
    assert!(differences.contains(&json!("zone")), "{differences:?}");
    assert!(differences.contains(&json!("low_zone")), "{differences:?}");
    assert_eq!(
        row(study["validation"]["rows"].as_array().unwrap(), "position"),
        json!({ "key": "position", "validated": "hold", "present": "buy", "differs": true })
    );
    editing.enter(price("100")).await;

    // A small change of a judgment: changed, no band, the rows give both values.
    let study = editing
        .enter(judgment("judged_avg_high_pe", Some("20.01")))
        .await;
    assert_eq!(study["state"], "changed");
    assert_eq!(study["validation"]["differences"], json!([]));
    assert_eq!(
        row(
            study["validation"]["rows"].as_array().unwrap(),
            "forecast_high"
        ),
        json!({ "key": "forecast_high", "validated": "200.00", "present": "200.10", "differs": true })
    );

    // The high P/E down to 19: the appreciation is no longer double, the zone stays.
    let study = editing
        .enter(judgment("judged_avg_high_pe", Some("19")))
        .await;
    assert_eq!(study["state"], "changed");
    assert_eq!(study["validation"]["differences"], json!(["appreciation"]));
    assert_eq!(
        study["verdict"]["criteria"],
        json!({ "ratio": "unmet", "relative_value": study["verdict"]["criteria"]["relative_value"],
                "low_zone": "unmet", "appreciation": "unmet" })
    );
    assert_eq!(
        row(
            study["validation"]["rows"].as_array().unwrap(),
            "criterion_appreciation"
        ),
        json!({ "key": "criterion_appreciation", "validated": "met", "present": "unmet",
                "differs": true })
    );

    // Back to the validated value: the same judgments, validated again without a new validation.
    let study = editing
        .enter(judgment("judged_avg_high_pe", Some("20")))
        .await;
    assert_eq!(study["state"], "validated");
    // The rationale is a judgment too.
    let study = editing.enter(rationale("Steady brand, new plant.")).await;
    assert_eq!(study["state"], "changed");
    // A new validation is the reference from now on.
    let study = editing.validate().await.unwrap();
    assert_eq!(study["state"], "validated");
    here.db.remove().await;
}

/// A validated study that nothing changed since is not validated again: "Validate" is blocked.
#[tokio::test]
async fn an_unchanged_validated_study_is_not_validated_again() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let (mut editing, study) = validated(&here, &bob, "AGAIN.SW").await;
    assert_eq!(study["blockers"], json!([{ "kind": "already_validated" }]));
    assert_eq!(editing.blocked().await, vec![Blocker::AlreadyValidated]);
    // A price alone leaves it validated: still nothing to validate.
    editing.enter(price("99")).await;
    assert_eq!(editing.blocked().await, vec![Blocker::AlreadyValidated]);
    here.db.remove().await;
}

impl Editing<'_> {
    async fn undo(&mut self) -> Value {
        let view = self
            .services
            .undo(self.who, self.id, self.lock.token, self.lock.version)
            .await
            .unwrap();
        self.lock.version = view.stored.revision.number;
        study_json(&view)
    }
}

/// E03-REQ-67, 102 — Undo never takes back a validation: it takes back the latest entry. An entry
/// made after the validation, undone, gives back the validated state; the entry before it,
/// undone, changes the study, and the validation stays where it is.
#[tokio::test]
async fn undo_after_a_validation_keeps_the_validation() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let (mut editing, study) = validated(&here, &bob, "UNDO.SW").await;
    let number = study["validation"]["revision"].clone();
    let study = editing
        .enter(judgment("judged_avg_low_pe", Some("11")))
        .await;
    assert_eq!(study["state"], "changed");
    let study = editing.undo().await;
    assert_eq!(study["state"], "validated");
    assert_eq!(study["validation"]["revision"], number);
    // Next comes the rationale, typed before the validation: the study changes.
    let study = editing.undo().await;
    assert_eq!(
        study["judgment"]["rationale"],
        Value::Null,
        "{}",
        study["judgment"]
    );
    assert_eq!(study["state"], "changed");
    assert_eq!(study["validation"]["revision"], number);
    here.db.remove().await;
}

/// E03-REQ-102 — a figure typed again pins another fact: the study changed. A check alone, or a
/// typed price, leaves it validated, in the study and in the list.
#[tokio::test]
async fn a_new_fact_changes_the_study_and_a_check_or_a_price_does_not() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let (mut editing, _) = validated(&here, &bob, "FACT.SW").await;
    let state = |lines: &[steadyinvest_services::ListedStudy], id: Uuid| {
        lines.iter().find(|l| l.line.id == id).unwrap().state()
    };
    editing.enter(price("101")).await;
    let lines = here.services.studies(&bob).await.unwrap();
    assert_eq!(state(&lines, editing.id), StudyState::Validated);
    let study = editing.enter(check("sales", 2020, false)).await;
    assert_eq!(study["state"], "validated");
    let study = editing
        .enter(Entry::Figure {
            figure: "sales".to_string(),
            year: 2020,
            value: Some("101".to_string()),
        })
        .await;
    assert_eq!(study["state"], "changed");
    let lines = here.services.studies(&bob).await.unwrap();
    assert_eq!(state(&lines, editing.id), StudyState::Changed);
    here.db.remove().await;
}

/// E03-REQ-20, E03-REQ-13 — the list gives the state, the zone and ratio of the validation, its
/// date and who edits now; the watchlist the zone of the validation.
#[tokio::test]
async fn the_lists_show_the_latest_validation_and_the_editor() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let draft = hand(&here, &bob, "DRAFT.SW").await;
    let (mut editing, study) = validated(&here, &bob, "LIST.SW").await;
    let lines = here.services.studies(&bob).await.unwrap();
    let line = lines.iter().find(|l| l.line.id == editing.id).unwrap();
    assert_eq!(line.state(), StudyState::Validated);
    assert_eq!(line.editor.as_deref(), Some("Bob"));
    let v = line.validation.as_ref().unwrap();
    assert_eq!(v.by, "Bob");
    assert_eq!(v.at.to_string(), study["validation"]["at"]);
    assert_eq!(
        steadyinvest_services::verdict_position(&v.verdict),
        Some("hold")
    );
    assert_eq!(
        steadyinvest_services::verdict_ratio(&v.verdict),
        json!({ "kind": "ratio", "value": "2.0" })
    );
    let other = lines.iter().find(|l| l.line.id == draft).unwrap();
    assert_eq!(other.state(), StudyState::Draft);
    assert!(other.validation.is_none() && other.editor.is_none());

    editing
        .enter(judgment("judged_avg_low_pe", Some("11")))
        .await;
    let lines = here.services.studies(&bob).await.unwrap();
    let line = lines.iter().find(|l| l.line.id == editing.id).unwrap();
    assert_eq!(line.state(), StudyState::Changed);
    // Past the idle time, nobody edits it any more, recorded or not.
    here.clock.advance(SignedDuration::from_mins(16));
    let lines = here.services.studies(&bob).await.unwrap();
    let line = lines.iter().find(|l| l.line.id == editing.id).unwrap();
    assert_eq!(line.editor, None);

    let positions = here.services.validated_positions(&bob).await.unwrap();
    assert_eq!(positions.get(&editing.id), Some(&Some("hold")));
    assert!(!positions.contains_key(&draft));
    here.db.remove().await;
}

/// The check of the story (high risk) — every golden case loaded as a study, each figure the
/// verdict uses checked, a rationale and a price of today: validated, and read again it stays
/// validated with no band and every compared figure the same.
#[tokio::test]
async fn every_golden_case_that_nothing_blocks_is_validated_and_stays_validated() {
    use steadyinvest_core::golden::GoldenStudy;
    use steadyinvest_store::Profile;
    let here = here().await;
    let store = here.db.shared_store().await;
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/golden");
    let mut files: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    let anna = here.anna.member();
    let anna_id = anna.id;
    let mut done = Vec::new();
    for (n, file) in files.iter().enumerate() {
        let text = std::fs::read_to_string(file).unwrap();
        let golden: GoldenStudy = serde_json::from_str(&text).unwrap();
        let raw: Value = serde_json::from_str(&text).unwrap();
        let symbol = format!("GOLD{n}.US");
        let (currency, facts) = common::golden_facts(&golden);
        let profile = Profile {
            name: Some(golden.meta.id.clone()),
            exchange: Some("US".to_string()),
            quote_currency: currency.clone(),
            statement_currency: Some(currency),
            provider: "eodhd".to_string(),
            listing_subunit: None,
        };
        store
            .record_fetch(&symbol, &profile, &facts, None, here.clock.now())
            .await
            .unwrap();
        let id = here
            .services
            .create_study(
                &here.anna,
                &StudyRequest {
                    ticker: symbol.clone(),
                    ..StudyRequest::default()
                },
            )
            .await
            .unwrap()
            .id;
        store
            .add_study_revision(
                id,
                "judgment",
                &raw["input"]["judgment"].to_string(),
                None,
                anna_id,
                here.clock.now(),
            )
            .await
            .unwrap()
            .unwrap();
        let mut editing = Editing::start(&here.services, &here.anna, id).await;
        let view = here.services.study(&here.anna, id).await.unwrap();
        if let Some(p) = &view.price {
            editing.enter(price(&p.value.to_string())).await;
        }
        editing.enter(rationale("Golden case.")).await;
        let blockers = match editing.validate().await {
            Ok(_) => Vec::new(),
            Err(Refusal::ValidationBlocked(b)) => b,
            Err(e) => panic!("{}: {e:?}", golden.meta.id),
        };
        // Check what the verdict uses, one cell at a time, then validate.
        for b in &blockers {
            if let Blocker::Suspicious { figure, year } | Blocker::ToReview { figure, year } = b {
                editing.enter(check(figure, *year, true)).await;
            }
        }
        if !blockers.is_empty() && editing.validate().await.is_err() {
            continue;
        }
        let view = here.services.study(&here.anna, id).await.unwrap();
        assert_eq!(view.state(), StudyState::Validated, "{}", golden.meta.id);
        let study = study_json(&view);
        assert_eq!(
            study["validation"]["differences"],
            json!([]),
            "{}",
            golden.meta.id
        );
        assert!(
            study["validation"]["rows"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["differs"] == false),
            "{}: {}",
            golden.meta.id,
            study["validation"]["rows"]
        );
        done.push(golden.meta.id.clone());
    }
    // g08 and g09 are degraded on purpose (too few years, a missing input): they stay drafts.
    assert_eq!(done.len(), files.len() - 2, "{done:?}");
    here.db.remove().await;
}

/// E04-REQ-18, INV-1 — a run brings a price and leaves the study, its revisions, its judgments,
/// the facts it accepts and its validation as they were.
#[tokio::test]
async fn an_update_leaves_a_validated_study_as_it_was() {
    const OF_MEMBERS: [&str; 12] = [
        "studies",
        "study_revisions",
        "study_revision_facts",
        "study_validations",
        "study_edit_sessions",
        "study_edit_session_ends",
        "study_edit_activity",
        "study_folds",
        "study_notes",
        "study_concern_withdrawals",
        "watchlist_events",
        "members",
    ];
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let mut editing = complete(&here, &bob, "DIGEST.SW", false).await;
    editing.enter(price("75")).await;
    editing.enter(rationale("Steady.")).await;
    editing.validate().await.unwrap();
    here.services
        .stop_following(&bob, "DIGEST.SW")
        .await
        .unwrap();
    let lock = editing.lock.token;
    here.clock.advance(SignedDuration::from_secs(20));
    here.services.signal(&bob, editing.id, lock).await.unwrap();
    here.services
        .end_lock(&bob, editing.id, lock)
        .await
        .unwrap();
    here.services.fold(&bob, editing.id, 1, true).await.unwrap();
    let note = here
        .services
        .add_note(&bob, editing.id, "A concern.", true, None);
    let note = note.await.unwrap()[0].note.id;
    let withdrawn = here.services.withdraw_concern(&bob, editing.id, note);
    withdrawn.await.unwrap();
    let state = async || {
        let view = here.services.study(&bob, editing.id).await.unwrap();
        view.state()
    };
    assert_eq!(state().await, StudyState::Validated);
    let digests = async || {
        let mut all = Vec::new();
        for table in OF_MEMBERS {
            all.push((table, here.db.digest(table).await));
        }
        all
    };
    let before = digests().await;
    here.eodhd
        .serve_prices("DIGEST.SW", closes(&[("2027-03-15", "76")]));
    assert_eq!(here.update().await.updated, 1);
    assert_eq!(digests().await, before);
    for (table, digest) in &before {
        assert!(
            !digest.starts_with("0:"),
            "{table} holds something to compare"
        );
    }
    assert_eq!(state().await, StudyState::Validated);
    let view = here.services.study(&bob, editing.id).await.unwrap();
    assert_eq!(view.price.unwrap().value.to_string(), "76");
    here.db.remove().await;
}

/// The list line of a study.
async fn listed(here: &Here, who: &Caller, id: Uuid) -> steadyinvest_services::ListedStudy {
    let lines = here.services.studies(who).await.unwrap();
    lines.into_iter().find(|l| l.line.id == id).unwrap()
}

fn dec(text: &str) -> Decimal {
    Decimal::from_str(text).unwrap()
}

/// Story 3.13 (E03-REQ-170 to 175, 180, 183, 186) — the list reads the latest validation at the
/// latest price: zone, ratio, §5 total return and position in the range from the engine, with the
/// validated judgments, never a later draft edit; the validation keeps its own price; the study
/// page reads the same computation; a stale price makes it provisional; a draft has none.
#[tokio::test]
async fn the_list_reads_the_validation_at_the_latest_price() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let draft = hand(&here, &bob, "NONE.SW").await;
    // A range from 50 to 200 (buy up to 87.50, hold up to 162.50), EPS growth 10 % a year.
    let mut editing = complete(&here, &bob, "TODAY.SW", false).await;
    editing
        .enter(judgment("projected_eps_growth_pct", Some("10")))
        .await;
    // Dividends, for the yield of §5.
    for (year, value) in YEARS.iter().zip(["1", "1.1", "1.2", "1.3", "1.4"]) {
        editing
            .enter(Entry::Figure {
                figure: "dividend_per_share".to_string(),
                year: *year,
                value: Some(value.to_string()),
            })
            .await;
    }
    editing.enter(price("100")).await;
    editing.enter(rationale("Steady brand.")).await;
    editing.validate().await.unwrap();

    let line = listed(&here, &bob, editing.id).await;
    let at = line.at_price.clone().unwrap();
    assert_eq!(at.position, Some("hold"));
    assert_eq!(at.eps_growth, Some(dec("10")));
    assert_eq!(
        at.range_pct.unwrap().round_dp(4),
        dec("33.3333"),
        "(100 − 50) ÷ 150"
    );
    assert!(!at.provisional);
    let price_line = line.price.clone().unwrap();
    assert!(!price_line.stale);
    assert_eq!(price_line.session, here.clock.now().to_string()[..10]);

    // A new price: buy zone, ratio (200 − 60) ÷ (60 − 50) = 14, the engine's §5 at 60.
    editing.enter(price("60")).await;
    let view = here.services.study(&bob, editing.id).await.unwrap();
    assert_eq!(view.state(), StudyState::Validated);
    let engine = view.outputs.as_ref().unwrap();
    let line = listed(&here, &bob, editing.id).await;
    let at = line.at_price.clone().unwrap();
    assert_eq!(at.position, Some("buy"));
    assert_eq!(
        at.ratio,
        steadyinvest_core::ssg::UpsideDownside::Ratio(dec("14"))
    );
    assert!(
        engine
            .returns
            .projected_total_annualized_return_pct
            .is_some()
    );
    assert_eq!(
        at.total_return, engine.returns.projected_total_annualized_return_pct,
        "the total return is the engine's §5 at the same price"
    );
    // The study page reads the same computation.
    assert_eq!(view.validated_at_price.as_ref(), Some(&at));
    let json = study_json(&view);
    assert_eq!(
        json["validation"]["at_price"],
        steadyinvest_services::at_price_json(&at)
    );
    assert_eq!(json["validation"]["at_price"]["position"], "buy");
    // The validation keeps its own price (INV-4).
    let kept = &view.validation.as_ref().unwrap().verdict;
    assert_eq!(kept.inputs["q.current_price"], "100");
    assert_eq!(steadyinvest_services::verdict_position(kept), Some("hold"));

    // A later draft edit changes the study, not the list's reading.
    editing
        .enter(judgment("judged_avg_high_pe", Some("30")))
        .await;
    let view = here.services.study(&bob, editing.id).await.unwrap();
    assert_eq!(view.state(), StudyState::Changed);
    assert_ne!(
        view.outputs.as_ref().unwrap().risk_reward.forecast_high,
        engine.risk_reward.forecast_high,
        "the draft has another range"
    );
    let line = listed(&here, &bob, editing.id).await;
    assert_eq!(line.at_price.as_ref(), Some(&at));
    assert_eq!(view.validated_at_price.as_ref(), Some(&at));

    // E03-REQ-186 — the boundaries of the zones, above the high and below the low, in agreement
    // with the zone.
    for (p, range, position) in [
        ("87.5", "25", Some("buy")),
        ("162.5", "75", Some("hold")),
        ("200", "100", Some("sell")),
        ("250", "133.3333", Some("above_forecast_high")),
        ("40", "-6.6667", Some("forecast_to_review")),
    ] {
        editing.enter(price(p)).await;
        let at = listed(&here, &bob, editing.id).await.at_price.unwrap();
        assert_eq!(at.range_pct.unwrap().round_dp(4), dec(range), "{p}");
        let zone = here.services.study(&bob, editing.id).await.unwrap();
        assert_eq!(
            at.position, position,
            "{p}: the zone of the same computation"
        );
        assert_eq!(zone.validated_at_price.unwrap().position, position);
    }

    // E03-REQ-180 — eight days on, the price is stale: provisional, on both pages.
    here.clock.advance(SignedDuration::from_hours(24 * 8));
    let line = listed(&here, &bob, editing.id).await;
    assert!(line.price.as_ref().unwrap().stale);
    let at = line.at_price.unwrap();
    assert!(at.provisional);
    let view = here.services.study(&bob, editing.id).await.unwrap();
    assert!(view.validated_at_price.unwrap().provisional);

    // A study never validated: nothing at today's price, and no price.
    let none = listed(&here, &bob, draft).await;
    assert_eq!(none.at_price, None);
    assert_eq!(none.price, None);
    here.db.remove().await;
}

/// Story 5 of the method epic (E01-REQ-17, owner decision 2026-12-22) — a study validated under
/// ssg-1.5.0, read after the change: the validation keeps its own figures, the draft and the list
/// show the new yield and return, the band names the method, and the study stays validated.
#[tokio::test]
async fn a_validation_under_the_former_method_keeps_its_figures() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let mut editing = complete(&here, &bob, "FORMER.SW", false).await;
    for (year, value) in YEARS.iter().zip(["1", "1.1", "1.2", "1.3", "1.4"]) {
        editing
            .enter(Entry::Figure {
                figure: "dividend_per_share".to_string(),
                year: *year,
                value: Some(value.to_string()),
            })
            .await;
    }
    editing.enter(price("100")).await;
    editing.enter(rationale("Steady brand.")).await;
    editing.validate().await.unwrap();
    // As a validation of ssg-1.5.0 recorded it: its method, and the total return of its formula.
    here.db
        .run_as_owner(
            r#"UPDATE study_validations SET verdict = verdict
               || '{"method_version": "ssg-1.5.0", "total_return_pct": "9.123456"}'::jsonb"#,
        )
        .await;

    let view = here.services.study(&bob, editing.id).await.unwrap();
    assert_eq!(view.state(), StudyState::Validated);
    let kept = &view.validation.as_ref().unwrap().verdict;
    assert_eq!(kept.method_version, "ssg-1.5.0");
    assert_eq!(kept.total_return_pct.unwrap().to_string(), "9.123456");
    let engine = view.outputs.as_ref().unwrap();
    let r = &engine.returns;
    assert_eq!(
        r.avg_yield_pct,
        Some(r.yield_payout_pct.unwrap() / r.yield_high_pe.unwrap()),
        "average payout ÷ judged average high P/E"
    );
    assert_eq!(r.yield_high_pe, Some(dec("20")));
    let json = study_json(&view);
    assert!(
        json["validation"]["differences"]
            .as_array()
            .unwrap()
            .contains(&json!("method")),
        "{}",
        json["validation"]
    );
    assert_eq!(json["state"], "validated");
    // The list and the draft read the validation with the present engine.
    let at = listed(&here, &bob, editing.id).await.at_price.unwrap();
    assert!(at.total_return.is_some());
    assert_eq!(at.total_return, r.projected_total_annualized_return_pct);
    assert_ne!(at.total_return, Some(dec("9.123456")));
    here.db.remove().await;
}

/// Story 3.13 (review of #342) — a study that cannot be calculated leaves its own cells empty: the
/// rest of the list is read as before.
#[tokio::test]
async fn a_study_that_does_not_calculate_does_not_fail_the_list() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let (good, _) = validated(&here, &bob, "GOOD.SW").await;
    let (broken, _) = validated(&here, &bob, "BROKEN.SW").await;
    here.db
        .run_as_owner(&format!(
            "UPDATE study_validations SET verdict = '{{}}' WHERE revision_id = (SELECT v.revision_id FROM study_validations v \
             JOIN study_revisions r ON r.id = v.revision_id WHERE r.study_id = '{}')",
            broken.id
        ))
        .await;
    let line = listed(&here, &bob, broken.id).await;
    assert!(line.unreadable);
    assert_eq!((line.at_price, line.price), (None, None));
    assert!(line.line.validation.is_some(), "still said as validated");
    let line = listed(&here, &bob, good.id).await;
    assert!(!line.unreadable);
    assert!(line.at_price.is_some());
    assert_eq!(line.state(), StudyState::Validated);
    here.db.remove().await;
}

/// Epic 5, story 4 (E05-REQ-53) — a held security with a validated study in the buy zone shows
/// that zone on the Portfolio page, as the studies list reads it (one computation); a held
/// security whose study was never validated shows none. The close is the study's latest price.
#[tokio::test]
async fn a_holding_shows_the_zone_of_its_latest_validation() {
    let here = here().await.with_key().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let mut editing = complete(&here, &bob, "TODAY.SW", false).await;
    editing
        .enter(judgment("projected_eps_growth_pct", Some("10")))
        .await;
    editing.enter(price("100")).await;
    editing.enter(rationale("Steady brand.")).await;
    editing.validate().await.unwrap();
    editing.enter(price("60")).await;
    hand(&here, &bob, "NONE.SW").await;
    let chf = here
        .services
        .create_bank_account(&bob, Uuid::now_v7(), "UBS CHF", "CHF")
        .await
        .unwrap()
        .bank_account
        .unwrap();
    for symbol in ["TODAY.SW", "NONE.SW"] {
        let opening = steadyinvest_services::CashRequest {
            kind: "opening_holding".to_string(),
            date: "2027-03-01".to_string(),
            bank_account: Some(chf),
            security: Some(symbol.to_string()),
            quantity: Some("10".to_string()),
            cost: Some("500".to_string()),
            cost_chf: Some("500".to_string()),
            ..Default::default()
        };
        here.services
            .record_entry(&bob, Uuid::now_v7(), &opening)
            .await
            .unwrap();
    }
    let page = steadyinvest_services::portfolio_json(&here.services.portfolio(&bob).await.unwrap());
    let holding = |symbol: &str| {
        page["holdings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|h| h["symbol"] == symbol)
            .unwrap()
            .clone()
    };
    let today = holding("TODAY.SW");
    let line = listed(&here, &bob, editing.id).await;
    assert_eq!(line.at_price.as_ref().unwrap().position, Some("buy"));
    assert_eq!(today["validated"], true);
    assert_eq!(
        today["zone"],
        steadyinvest_services::at_price_json(line.at_price.as_ref().unwrap())
    );
    assert_eq!(today["zone"]["position"], "buy");
    assert_eq!(today["zone"]["provisional"], false);
    assert_eq!(today["close"]["close"], "60.00");
    assert_eq!(today["value_chf"], "600.00");
    assert_eq!(
        (&today["gain_chf"], &today["gain_chf_kind"]),
        (&json!("100.00"), &json!("gain"))
    );
    // Without a close of the provider, the typed price stands in, said with its author; the zone
    // reads the same price.
    assert_eq!(today["close"]["typed_by"], "Bob");
    assert_eq!(today["zone_price"], Value::Null);
    let none = holding("NONE.SW");
    assert_eq!(
        (&none["validated"], &none["zone"]),
        (&json!(false), &Value::Null)
    );

    // A close of the provider, older than the typed price: the value takes the close, the zone
    // stays the studies list's, at the typed price, which the page then names (lead decision
    // 2026-12-22).
    here.eodhd
        .serve_prices("TODAY.SW", closes(&[("2027-03-13", "70")]));
    here.update().await;
    let page = steadyinvest_services::portfolio_json(&here.services.portfolio(&bob).await.unwrap());
    let today = page["holdings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["symbol"] == "TODAY.SW")
        .unwrap()
        .clone();
    assert_eq!(
        today["close"],
        json!({ "close": "70.00", "session": "2027-03-13", "stale": false, "typed_by": null })
    );
    assert_eq!(today["value_chf"], "700.00");
    assert_eq!(today["zone"]["position"], "buy");
    assert_eq!(
        today["zone_price"],
        json!({ "session": "2027-03-14", "typed_by": "Bob" })
    );
    here.db.remove().await;
}

/// A golden case loaded as a study (its facts fetched, its judgments stored), priced, with a
/// rationale, and validated, checking what the verdict uses.
async fn golden_validated<'a>(here: &'a Here, file: &str, symbol: &str) -> Editing<'a> {
    use steadyinvest_core::golden::GoldenStudy;
    use steadyinvest_store::Profile;
    let store = here.db.shared_store().await;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../core/tests/golden")
        .join(file);
    let text = std::fs::read_to_string(path).unwrap();
    let golden: GoldenStudy = serde_json::from_str(&text).unwrap();
    let raw: Value = serde_json::from_str(&text).unwrap();
    let (currency, facts) = common::golden_facts(&golden);
    let profile = Profile {
        name: Some(golden.meta.id.clone()),
        exchange: Some("US".to_string()),
        quote_currency: currency.clone(),
        statement_currency: Some(currency),
        provider: "eodhd".to_string(),
        listing_subunit: None,
    };
    store
        .record_fetch(symbol, &profile, &facts, None, here.clock.now())
        .await
        .unwrap();
    let request = StudyRequest {
        ticker: symbol.to_string(),
        ..StudyRequest::default()
    };
    let id = here.services.create_study(&here.anna, &request).await;
    let id = id.unwrap().id;
    let judgment = raw["input"]["judgment"].to_string();
    let anna = here.anna.member().id;
    store
        .add_study_revision(id, "judgment", &judgment, None, anna, here.clock.now())
        .await
        .unwrap()
        .unwrap();
    let mut editing = Editing::start(&here.services, &here.anna, id).await;
    let view = here.services.study(&here.anna, id).await.unwrap();
    if let Some(p) = &view.price {
        editing.enter(price(&p.value.to_string())).await;
    }
    editing.enter(rationale("Golden case.")).await;
    editing
}

fn start_entry(basis: &str) -> Entry {
    Entry::Start {
        basis: basis.to_string(),
    }
}

/// Story 6 (E01-REQ-22 to 29) — on g02, the earnings projection starts from the trailing twelve
/// months (1.74, the sum of its four quarters): estimated high EPS 1.74 × 1.1^5 = 2.8022874 (it
/// was 2.5937 from the trend line). The member chooses the latest fiscal year or the trend line
/// (1.61051 × 1.1^5 = 2.5937424601); the choice is a revision of the judgments. A validation keeps
/// its start: new trailing twelve months change the draft, not the state nor the list's reading,
/// and the comparison shows both starts.
#[tokio::test]
async fn the_projection_starts_from_the_trailing_twelve_months_and_a_validation_keeps_it() {
    use steadyinvest_core::ssg::{ProjectionStart, StartFallback};
    let here = here().await;
    let mut editing = golden_validated(&here, "g02-split-grossup-pipeline.json", "START.US").await;
    let view = here.services.study(&here.anna, editing.id).await.unwrap();
    let growth = &view.outputs.as_ref().unwrap().growth;
    let start = growth.eps_start.as_ref().unwrap();
    assert_eq!(start.basis, ProjectionStart::TrailingTwelveMonths);
    assert_eq!(start.value, dec("1.74"));
    assert_eq!(start.period_end.as_deref(), Some("2026-12-31"));
    assert_eq!(start.fallback, None);
    assert_eq!(growth.estimated_high_eps, Some(dec("2.8022874")));
    // A trailing EPS stored without any trailing sales (E01-REQ-32): the latest fiscal year's
    // sales, said to be not collected yet — not of other months.
    let sales = growth.sales_start.as_ref().unwrap();
    assert_eq!(sales.basis, ProjectionStart::LatestFiscalYear);
    assert_eq!(sales.fallback, Some(StartFallback::TtmSalesNotCollected));
    let json = study_json(&view);
    assert_eq!(
        json["judgment"]["projection_start"],
        "trailing_twelve_months"
    );
    assert_eq!(
        json["figures"]["s1"]["eps_start"]["basis"],
        "trailing_twelve_months"
    );

    // The member's choice, a revision of the study.
    let before = view.stored.revision.number;
    let study = editing.enter(start_entry("latest_fiscal_year")).await;
    assert_eq!(study["judgment"]["projection_start"], "latest_fiscal_year");
    let view = here.services.study(&here.anna, editing.id).await.unwrap();
    assert!(view.stored.revision.number > before);
    let growth = &view.outputs.as_ref().unwrap().growth;
    let start = growth.eps_start.as_ref().unwrap();
    assert_eq!(
        (start.basis, start.value, start.year),
        (ProjectionStart::LatestFiscalYear, dec("1.61051"), 2025)
    );
    assert_eq!(
        growth.estimated_high_eps.unwrap().round_dp(10),
        dec("2.5937424601")
    );
    editing.enter(start_entry("trend_line")).await;
    let view = here.services.study(&here.anna, editing.id).await.unwrap();
    let growth = &view.outputs.as_ref().unwrap().growth;
    assert_eq!(
        growth.eps_start.as_ref().unwrap().basis,
        ProjectionStart::TrendLine
    );
    assert_eq!(
        growth.estimated_high_eps.unwrap().round_dp(4),
        dec("2.5937")
    );
    editing.enter(start_entry("trailing_twelve_months")).await;

    // Validated from the trailing twelve months.
    let blockers = match editing.validate().await {
        Ok(_) => Vec::new(),
        Err(Refusal::ValidationBlocked(b)) => b,
        Err(e) => panic!("{e:?}"),
    };
    for b in &blockers {
        if let Blocker::Suspicious { figure, year } | Blocker::ToReview { figure, year } = b {
            editing.enter(check(figure, *year, true)).await;
        }
    }
    if !blockers.is_empty() {
        editing.validate().await.unwrap();
    }
    let view = here.services.study(&here.anna, editing.id).await.unwrap();
    assert_eq!(view.state(), StudyState::Validated);
    let kept = view
        .validation
        .as_ref()
        .unwrap()
        .verdict
        .projection_start
        .clone();
    let kept = kept.expect("the validation records its start");
    assert_eq!(kept.value.as_decimal(), dec("1.74"));
    let listed_before = listed(&here, &here.anna, editing.id)
        .await
        .at_price
        .unwrap();
    assert_eq!(listed_before.start.as_ref(), Some(&kept));
    assert!(!listed_before.start_of_its_rule);

    // New trailing twelve months: 2.00.
    here.clock.advance(SignedDuration::from_mins(1));
    let seen = here.clock.now();
    here.db
        .run_as_owner(&format!(
            "INSERT INTO facts (id, security_id, kind, period, revision, value, currency, \
             provider, first_seen_at) SELECT gen_random_uuid(), id, 'trailing_eps', \
             '2027-01-01/2027-12-31', 1, 2.00, 'USD', 'eodhd', '{seen}' FROM securities \
             WHERE symbol = 'START.US'"
        ))
        .await;
    let view = here.services.study(&here.anna, editing.id).await.unwrap();
    assert_eq!(view.state(), StudyState::Validated, "a new fact alone");
    let draft = view
        .outputs
        .as_ref()
        .unwrap()
        .growth
        .eps_start
        .clone()
        .unwrap();
    assert_eq!(draft.value, dec("2.00"));
    let listed_after = listed(&here, &here.anna, editing.id)
        .await
        .at_price
        .unwrap();
    assert_eq!(listed_after.start, listed_before.start);
    assert_eq!(listed_after.range_pct, listed_before.range_pct);
    assert_eq!(listed_after.position, listed_before.position);
    let json = study_json(&view);
    let rows = json["validation"]["rows"].as_array().unwrap();
    let row = rows.iter().find(|r| r["key"] == "start").unwrap();
    assert_eq!(row["differs"], true, "{row}");
    assert_eq!(row["validated"]["value"], "1.74", "{row}");
    assert_eq!(row["present"]["value"], "2.00", "{row}");

    // A validation of ssg-1.7.0 without a start (none could serve) is not said to follow an
    // earlier rule.
    here.db
        .run_as_owner("UPDATE study_validations SET verdict = verdict - 'projection_start'")
        .await;
    let at = listed(&here, &here.anna, editing.id)
        .await
        .at_price
        .unwrap();
    assert!(!at.start_of_its_rule);
    // A validation of ssg-1.6.0 recorded no start: read from the trend line, and said so.
    here.db
        .run_as_owner(
            r#"UPDATE study_validations SET verdict = verdict || '{"method_version": "ssg-1.6.0"}'::jsonb"#,
        )
        .await;
    let at = listed(&here, &here.anna, editing.id)
        .await
        .at_price
        .unwrap();
    assert!(at.start_of_its_rule);
    assert_eq!(at.start, None);
    let json = study_json(&here.services.study(&here.anna, editing.id).await.unwrap());
    assert_eq!(json["validation"]["at_price"]["start_of_its_rule"], true);
    here.db.remove().await;
}

/// g02 validated from `start` (the trailing twelve months by default), with the blockers of the
/// golden case settled as the story 6 test settles them.
async fn g02_validated<'a>(here: &'a Here, start: &str) -> Editing<'a> {
    let mut editing = golden_validated(here, "g02-split-grossup-pipeline.json", "START.US").await;
    if start != "trailing_twelve_months" {
        editing.enter(start_entry(start)).await;
    }
    let blockers = match editing.validate().await {
        Ok(_) => Vec::new(),
        Err(Refusal::ValidationBlocked(b)) => b,
        Err(e) => panic!("{e:?}"),
    };
    for b in &blockers {
        if let Blocker::Suspicious { figure, year } | Blocker::ToReview { figure, year } = b {
            editing.enter(check(figure, *year, true)).await;
        }
    }
    if !blockers.is_empty() {
        editing.validate().await.unwrap();
    }
    let view = here.services.study(&here.anna, editing.id).await.unwrap();
    assert_eq!(view.state(), StudyState::Validated);
    editing
}

/// The validation of the study as made under an earlier method: `version`, and, before ssg-1.7.0,
/// neither a recorded start nor a start among its judgments (they had none).
async fn made_under(here: &Here, id: Uuid, version: &str) {
    here.db
        .run_as_owner(&format!(
            "UPDATE study_validations v SET verdict = verdict || \
             jsonb_build_object('method_version', '{version}') FROM study_revisions r \
             WHERE r.id = v.revision_id AND r.study_id = '{id}'"
        ))
        .await;
    if version < "ssg-1.7.0" {
        here.db
            .run_as_owner(&format!(
                "UPDATE study_validations v SET verdict = verdict - 'projection_start' \
                 FROM study_revisions r WHERE r.id = v.revision_id AND r.study_id = '{id}'"
            ))
            .await;
        here.db
            .run_as_owner(&format!(
                "UPDATE study_revisions SET judgment = judgment - 'projection_start' \
                 WHERE study_id = '{id}'"
            ))
            .await;
    }
}

/// New trailing twelve months after the validation: 2.00.
async fn new_trailing_eps(here: &Here) {
    here.clock.advance(SignedDuration::from_mins(1));
    let seen = here.clock.now();
    here.db
        .run_as_owner(&format!(
            "INSERT INTO facts (id, security_id, kind, period, revision, value, currency, \
             provider, first_seen_at) SELECT gen_random_uuid(), id, 'trailing_eps', \
             '2027-01-01/2027-12-31', 1, 2.00, 'USD', 'eodhd', '{seen}' FROM securities \
             WHERE symbol = 'START.US'"
        ))
        .await;
}

/// E01-REQ-36, 37, 38, 42, 43 — a validation made under ssg-1.7.0 is read again under ssg-1.8.0
/// from the start it recorded (1.74), not from the trailing twelve months that came since (2.00):
/// its range is unchanged, the history says so, nothing is to review; the validation itself is not
/// changed. A second start, or a validation of the current method, reads nothing again.
#[tokio::test]
async fn a_validation_of_ssg_1_7_reads_again_unchanged_and_once() {
    let here = here().await;
    let editing = g02_validated(&here, "trailing_twelve_months").await;
    let id = editing.id;
    // A validation of the current method needs nothing.
    let none = here.services.reread_validations().await.unwrap();
    assert_eq!(none, steadyinvest_services::Rereadings::default());
    made_under(&here, id, "ssg-1.7.0").await;
    let kept = here.services.study(&here.anna, id).await.unwrap();
    let kept = kept.validation.unwrap().verdict;
    new_trailing_eps(&here).await;
    here.clock.advance(SignedDuration::from_mins(1));
    let done = here.services.reread_validations().await.unwrap();
    assert_eq!((done.unchanged, done.moved, done.skipped), (1, 0, 0));

    let view = here.services.study(&here.anna, id).await.unwrap();
    assert_eq!(view.state(), StudyState::Validated);
    let v = view.validation.as_ref().unwrap();
    let r = v.rereading.as_ref().unwrap();
    assert_eq!(r.method_version, "ssg-1.8.0");
    assert!(!r.range_moved && !r.to_review() && !v.to_review());
    assert_eq!(r.kept, kept, "the validation is not changed");
    assert_eq!(v.verdict.method_version, "ssg-1.8.0");
    assert_eq!(v.verdict.zones, kept.zones);
    assert_eq!(
        v.verdict
            .projection_start
            .as_ref()
            .unwrap()
            .value
            .as_decimal(),
        dec("1.74")
    );
    let json = study_json(&view);
    let reread = &json["validation"]["rereading"];
    assert_eq!(reread["method_version"], "1.8.0");
    assert_eq!(reread["range_moved"], false);
    assert_eq!(reread["other_changes"], json!([]));
    assert_eq!(reread["to_review"], false);
    assert!(
        !listed(&here, &here.anna, id)
            .await
            .validation
            .unwrap()
            .to_review()
    );
    let history = here.services.history(&here.anna, id).await.unwrap();
    let line = history
        .iter()
        .find_map(|h| match h {
            steadyinvest_services::HistoryItem::Rereading(r) => Some(r),
            _ => None,
        })
        .unwrap();
    assert!(!line.range_moved);
    // The validation keeps its revision in the history.
    assert!(history.iter().any(|h| matches!(
        h,
        steadyinvest_services::HistoryItem::Revision(r) if r.kind == "validation"
    )));

    // A restart reads nothing twice.
    let again = here.services.reread_validations().await.unwrap();
    assert_eq!(again, steadyinvest_services::Rereadings::default());
    let rows = here.db.shared_store().await.rereadings(id).await.unwrap();
    assert_eq!(rows.len(), 1);
    here.db.remove().await;
}

/// E01-REQ-37 — a start that the member chose (the latest fiscal year, 1.61051) is kept.
#[tokio::test]
async fn a_start_the_member_chose_is_kept_when_read_again() {
    let here = here().await;
    let editing = g02_validated(&here, "latest_fiscal_year").await;
    made_under(&here, editing.id, "ssg-1.7.0").await;
    let done = here.services.reread_validations().await.unwrap();
    assert_eq!((done.unchanged, done.moved), (1, 0));
    let view = here.services.study(&here.anna, editing.id).await.unwrap();
    let start = view.validation.unwrap().verdict.projection_start.unwrap();
    assert_eq!(
        start.basis,
        steadyinvest_contract::ProjectionStart::LatestFiscalYear
    );
    assert_eq!(start.value.as_decimal(), dec("1.61051"));
    here.db.remove().await;
}

/// E01-REQ-36 to 41, 44 — a validation made under ssg-1.6.0 (trend-line start, none recorded) is
/// read again from the trailing twelve months of its moment (1.74, not the 2.00 that came since):
/// the forecast high goes from 46.69 to 50.44, the study is to review in the list, on its page, in
/// the agents' answers and in the PDF until a member confirms; a key and a reader may not confirm;
/// once confirmed, nothing more to confirm. An administrator still deletes the study whole.
#[tokio::test]
async fn a_validation_of_ssg_1_6_moves_its_range_until_a_member_confirms() {
    let here = here().await;
    let editing = g02_validated(&here, "trend_line").await;
    let id = editing.id;
    made_under(&here, id, "ssg-1.6.0").await;
    let before = listed(&here, &here.anna, id).await.at_price.unwrap();
    assert!(before.start_of_its_rule);
    new_trailing_eps(&here).await;
    here.clock.advance(SignedDuration::from_mins(1));
    let done = here.services.reread_validations().await.unwrap();
    assert_eq!((done.unchanged, done.moved, done.skipped), (0, 1, 0));

    let view = here.services.study(&here.anna, id).await.unwrap();
    let v = view.validation.as_ref().unwrap();
    assert!(v.to_review());
    let start = v.verdict.projection_start.as_ref().unwrap();
    assert_eq!(start.value.as_decimal(), dec("1.74"));
    let json = study_json(&view);
    let reread = &json["validation"]["rereading"];
    assert_eq!(reread["to_review"], true, "{reread}");
    assert_eq!(reread["kept"]["high"], "46.69", "{reread}");
    assert_eq!(reread["now"]["high"], "50.44", "{reread}");
    assert_eq!(reread["change"]["high"], "3.75", "{reread}");
    // The forecast low (low P/E × estimated low EPS) does not use the start: 13.95 both times;
    // the zones follow the high: 22.13 and 38.50, then 23.07 and 41.32.
    assert_eq!(reread["kept"]["low"], "13.95", "{reread}");
    assert_eq!(reread["now"]["low"], "13.95", "{reread}");
    assert_eq!(reread["change"]["low"], "0.00", "{reread}");
    // Every bound that moved is said (E01-REQ-40), and the other parts of the verdict that moved.
    assert_eq!(
        (&reread["change"]["buy_top"], &reread["change"]["hold_top"]),
        (&json!("0.94"), &json!("2.82")),
        "{reread}"
    );
    assert!(
        reread["other_changes"]
            .as_array()
            .unwrap()
            .contains(&json!("total_return")),
        "{reread}"
    );
    assert_eq!(
        (&reread["kept"]["buy_top"], &reread["kept"]["hold_top"]),
        (&json!("22.13"), &json!("38.50"))
    );
    assert_eq!(
        (&reread["now"]["buy_top"], &reread["now"]["hold_top"]),
        (&json!("23.07"), &json!("41.32"))
    );
    // The list reads the verdict in force: from its recorded start, no longer the trend line.
    let line = listed(&here, &here.anna, id).await;
    assert!(line.validation.as_ref().unwrap().to_review());
    let at = line.at_price.unwrap();
    assert!(!at.start_of_its_rule);
    assert_eq!(at.start.unwrap().value.as_decimal(), dec("1.74"));
    let answer = steadyinvest_services::StudiesAnswer::from(
        here.services.studies(&here.anna).await.unwrap(),
    );
    let answer = serde_json::to_value(&answer).unwrap();
    assert_eq!(answer["studies"][0]["validation_to_review"], true);
    let history = here.services.history(&here.anna, id).await.unwrap();
    let history = steadyinvest_services::history_json(&history);
    let line = history
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["type"] == "rereading")
        .unwrap();
    assert_eq!(line["range_moved"], true);
    assert_eq!(line["method_version"], "1.8.0");

    // The watchlist reads the zone of the verdict in force too.
    let positions = here.services.validated_positions(&here.anna).await.unwrap();
    assert_eq!(
        positions[&id],
        steadyinvest_services::verdict_position(&v.verdict)
    );
    // Another reading than the one shown is not confirmed.
    let reading = v.rereading.as_ref().unwrap().id;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    assert!(matches!(
        here.services
            .confirm_rereading(&bob, id, Uuid::new_v4())
            .await,
        Err(Refusal::NothingToConfirm)
    ));
    // Neither a key nor a reader confirms.
    let key = here
        .services
        .create_agent_key(&here.anna, "Claude laptop", here.anna.member().id)
        .await
        .unwrap();
    let agent = here
        .services
        .agent_arrives(Some(&key.value))
        .await
        .unwrap()
        .caller
        .unwrap();
    assert!(matches!(
        here.services.confirm_rereading(&agent, id, reading).await,
        Err(Refusal::NotAllowed)
    ));
    let jade = here.member("Jade", AccessLevel::ReadOnly).await;
    assert!(matches!(
        here.services.confirm_rereading(&jade, id, reading).await,
        Err(Refusal::NotAllowed)
    ));
    // A member confirms: no longer to review, and said in the history.
    let view = here
        .services
        .confirm_rereading(&bob, id, reading)
        .await
        .unwrap();
    let v = view.validation.as_ref().unwrap();
    assert!(!v.to_review());
    let r = v.rereading.as_ref().unwrap();
    assert_eq!(r.confirmed.as_ref().unwrap().0, "Bob");
    assert!(
        !listed(&here, &here.anna, id)
            .await
            .validation
            .unwrap()
            .to_review()
    );
    assert!(matches!(
        here.services.confirm_rereading(&bob, id, reading).await,
        Err(Refusal::NothingToConfirm)
    ));
    let history = here.services.history(&here.anna, id).await.unwrap();
    assert!(history.iter().any(|h| matches!(
        h,
        steadyinvest_services::HistoryItem::RereadingConfirmed { by, .. } if by == "Bob"
    )));
    // A restart reads nothing again.
    let again = here.services.reread_validations().await.unwrap();
    assert_eq!(again, steadyinvest_services::Rereadings::default());
    // An administrator deletes the study whole, its rereading with it.
    here.services
        .delete_study(&here.anna, id, "START.US", "Created by mistake.")
        .await
        .unwrap();
    here.db.remove().await;
}

/// E01-REQ-37 — a validation of ssg-1.7.0 from the trend line, its high EPS derived from the line:
/// read again unchanged (review of #381: no recorded start, rounded, enters the reading).
#[tokio::test]
async fn a_trend_line_start_of_ssg_1_7_reads_again_unchanged() {
    let here = here().await;
    let editing = g02_validated(&here, "trend_line").await;
    made_under(&here, editing.id, "ssg-1.7.0").await;
    let done = here.services.reread_validations().await.unwrap();
    assert_eq!((done.unchanged, done.moved, done.skipped), (1, 0, 0));
    here.db.remove().await;
}

/// A 2:1 split of START.US dated 2027-03-15, the day after the validation, recorded then and confirmed by
/// Anna two days later. Returns the moments it was recorded and confirmed.
async fn split_after(here: &Here) -> (jiff::Timestamp, jiff::Timestamp) {
    let store = here.db.shared_store().await;
    // The installation starts on 2027-03-14 (common::installation).
    let date: jiff::civil::Date = "2027-03-15".parse().unwrap();
    here.clock.advance(SignedDuration::from_hours(1));
    let seen = here.clock.now();
    let split = steadyinvest_store::FeedSplit {
        date,
        new_shares: Decimal::TWO,
        old_shares: Decimal::ONE,
    };
    let anna = here.anna.member().id;
    assert!(
        store
            .record_splits("START.US", &[split], "eodhd", anna, seen)
            .await
            .unwrap()
    );
    here.clock.advance(SignedDuration::from_hours(48));
    let open = here.services.open_splits(&here.anna).await.unwrap();
    assert_eq!(open.len(), 1, "{open:?}");
    // The decision as a confirmation records it; the refetch it asks of the provider and the
    // rescaled revision of the study do not matter to the reading.
    let decided = here.clock.now();
    here.db
        .run_as_owner(&format!(
            "INSERT INTO split_decisions (id, split_id, kind, listed, member_id, decided_at) \
             VALUES (gen_random_uuid(), '{}', 'confirmed', true, '{anna}', '{decided}')",
            open[0].id
        ))
        .await;
    here.clock.advance(SignedDuration::from_mins(1));
    (seen, decided)
}

/// E01-REQ-37 — a split confirmed after the validation does not enter its reading: the reading is
/// on the validation's own shares, and the split rescales it once, as it does the kept verdict
/// (review of #381). A ssg-1.7.0 validation reads « fourchette inchangée »; a ssg-1.6.0 one moves
/// exactly as it does without the split (high 46.69 to 50.44, from 1.74 and not 0.87). The store gives the splits as known at a moment:
/// one decided before the validation is used, one recorded or decided after it is not.
#[tokio::test]
async fn a_split_decided_after_the_validation_counts_once() {
    let cases = [
        (
            "ssg-1.7.0",
            "trailing_twelve_months",
            false,
            "50.44",
            "50.44",
        ),
        ("ssg-1.6.0", "trend_line", true, "46.69", "50.44"),
    ];
    for (version, start, moved, kept_high, now_high) in cases {
        let here = here().await;
        let editing = g02_validated(&here, start).await;
        let id = editing.id;
        here.services
            .end_lock(&here.anna, id, editing.lock.token)
            .await
            .unwrap();
        made_under(&here, id, version).await;
        let validated = here.clock.now();
        let (seen, decided) = split_after(&here).await;
        let store = here.db.shared_store().await;
        let known = |at| {
            let store = store.clone();
            async move { store.splits_known_at("START.US", at).await.unwrap() }
        };
        assert_eq!(known(validated).await, (Vec::new(), Vec::new()));
        assert!(known(seen).await.1.is_empty(), "recorded, not decided");
        let (in_use, with_moment) = known(decided).await;
        assert_eq!(in_use.len(), 1);
        assert_eq!(with_moment[0].1, Some(decided));

        let done = here.services.reread_validations().await.unwrap();
        assert_eq!((done.moved == 1, done.skipped), (moved, 0), "{version}");
        let view = here.services.study(&here.anna, id).await.unwrap();
        let v = view.validation.as_ref().unwrap();
        let r = v.rereading.as_ref().unwrap();
        let high = |z: &Option<steadyinvest_contract::FrozenZoneBounds>| {
            z.as_ref().unwrap().forecast_high.as_decimal().round_dp(2)
        };
        let low = |z: &Option<steadyinvest_contract::FrozenZoneBounds>| {
            z.as_ref().unwrap().forecast_low.as_decimal().round_dp(2)
        };
        // The numbers of the same validation read again without the split (1.74, not 0.87).
        assert_eq!(high(&r.kept.zones), dec(kept_high), "{version}");
        assert_eq!(high(&v.verdict.zones), dec(now_high), "{version}");
        assert_eq!(low(&r.kept.zones), dec("13.95"), "{version}");
        assert_eq!(low(&v.verdict.zones), dec("13.95"), "{version}");
        assert_eq!(
            v.verdict
                .projection_start
                .as_ref()
                .unwrap()
                .value
                .as_decimal(),
            dec("1.74"),
            "{version}"
        );
        here.db.remove().await;
    }
}

/// The backups of `here`, written by a stand-in of pg_dump.
fn stand_in_backups(here: &Here) -> steadyinvest_store::Backups {
    use std::os::unix::fs::PermissionsExt;
    let real = here.db.backups();
    let tools = real.folder.join("tools");
    std::fs::create_dir(&tools).unwrap();
    let tool = tools.join("pg_dump");
    std::fs::write(&tool, "#!/bin/sh\necho data\n").unwrap();
    std::fs::set_permissions(&tool, PermissionsExt::from_mode(0o755)).unwrap();
    steadyinvest_store::Backups {
        tools: Some(tools),
        ..real
    }
}

/// The backups written before an update.
fn before(files: Vec<steadyinvest_store::BackupFile>) -> usize {
    use steadyinvest_store::Kind;
    files
        .iter()
        .filter(|f| f.kind == Kind::BeforeUpdate)
        .count()
}

/// E01-REQ-42 — a validation that the current method cannot read in full is recorded once as not
/// read, with its reason: a second start neither tries it again nor writes a second backup (review
/// of #381). The history says so; the kept verdict stays in force.
#[tokio::test]
async fn a_validation_that_does_not_read_is_skipped_once() {
    let here = here().await;
    let backups = stand_in_backups(&here);
    let services = here.services.clone().with_backups(backups.clone());
    let editing = g02_validated(&here, "trailing_twelve_months").await;
    let id = editing.id;
    made_under(&here, id, "ssg-1.7.0").await;
    // Without its high P/E, the method gives no full verdict of it.
    here.db
        .run_as_owner(&format!(
            "UPDATE study_revisions SET judgment = judgment - 'judged_avg_high_pe' \
             WHERE study_id = '{id}'"
        ))
        .await;
    let kept = here.services.study(&here.anna, id).await.unwrap();
    let kept = kept.validation.unwrap().verdict;
    for start in 0..2 {
        here.clock.advance(SignedDuration::from_mins(1));
        let done = services.reread_validations_at_start(false).await.unwrap();
        let skipped = usize::from(start == 0);
        assert_eq!((done.unchanged, done.moved, done.skipped), (0, 0, skipped));
        assert_eq!(before(backups.list().await.unwrap()), 1, "start {start}");
    }
    let view = here.services.study(&here.anna, id).await.unwrap();
    let v = view.validation.as_ref().unwrap();
    assert!(v.rereading.is_none() && !v.to_review());
    assert_eq!(v.verdict, kept);
    let history = here.services.history(&here.anna, id).await.unwrap();
    let skipped: Vec<_> = history
        .iter()
        .filter_map(|h| match h {
            steadyinvest_services::HistoryItem::Rereading(r) => Some(r.skipped.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(skipped, [Some("no_full_verdict".to_string())]);
    here.db.remove().await;
}

/// E01-REQ-42 — at a start that wrote no backup before an update, a backup of that kind is
/// written before any validation is read again; none when nothing waits, or when the start wrote
/// one already.
#[tokio::test]
async fn a_backup_comes_before_the_validations_read_again() {
    let here = here().await;
    let backups = stand_in_backups(&here);
    let services = here.services.clone().with_backups(backups.clone());
    // Nothing waits: no backup.
    services.reread_validations_at_start(false).await.unwrap();
    assert_eq!(before(backups.list().await.unwrap()), 0);

    let editing = g02_validated(&here, "trailing_twelve_months").await;
    made_under(&here, editing.id, "ssg-1.7.0").await;
    // The start wrote one already: none more.
    here.clock.advance(SignedDuration::from_mins(1));
    let done = services.reread_validations_at_start(true).await.unwrap();
    assert_eq!(done.unchanged, 1);
    assert_eq!(before(backups.list().await.unwrap()), 0);

    // As before that start: the validation waits again, and this start wrote no backup.
    here.db
        .run_as_owner("DELETE FROM validation_migrations")
        .await;
    here.clock.advance(SignedDuration::from_mins(1));
    let done = services.reread_validations_at_start(false).await.unwrap();
    assert_eq!(done.unchanged, 1);
    assert_eq!(before(backups.list().await.unwrap()), 1);
    here.db.remove().await;
}

/// E01-REQ-40 — a validation whose range did not move has nothing to confirm.
#[tokio::test]
async fn an_unchanged_range_has_nothing_to_confirm() {
    let here = here().await;
    let editing = g02_validated(&here, "trailing_twelve_months").await;
    made_under(&here, editing.id, "ssg-1.7.0").await;
    here.services.reread_validations().await.unwrap();
    let view = here.services.study(&here.anna, editing.id).await.unwrap();
    let reading = view.validation.unwrap().rereading.unwrap().id;
    assert!(matches!(
        here.services
            .confirm_rereading(&here.anna, editing.id, reading)
            .await,
        Err(Refusal::NothingToConfirm)
    ));
    here.db.remove().await;
}
