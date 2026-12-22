//! E03-REQ-83 to 87 — the chart of section 1 from the frame of the verdict, and the preview of a
//! line while it is dragged: calculated, never stored. Studies are typed by hand; no test reaches
//! EODHD.

mod common;

use common::eodhd::{Here, here};
use serde_json::{Value, json};
use steadyinvest_services::{
    AccessLevel, Caller, Entry, LockTaken, Refusal, Services, StudyRequest, study_json,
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

impl Editing<'_> {
    async fn preview(&self, entry: Entry) -> Result<Value, Refusal> {
        let view = self
            .services
            .preview(
                self.who,
                self.id,
                self.lock.token,
                self.lock.version,
                &entry,
            )
            .await?;
        Ok(study_json(&view))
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

async fn revisions(here: &Here, id: Uuid) -> usize {
    here.db
        .shared_store()
        .await
        .revision_authors(id)
        .await
        .unwrap()
        .len()
}

/// E03-REQ-83, 84 — the series of the frame, the horizon five years after the latest usable year,
/// and each projection: along the line while proposed, at the judged growth once judged.
#[tokio::test]
async fn the_chart_draws_the_series_and_each_projection() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "CHART.SW").await;
    let empty = read(&here.services, &bob, id).await;
    assert_eq!(empty["chart"]["series"], json!([]));
    assert_eq!(empty["chart"]["horizon"], Value::Null);
    assert_eq!(empty["chart"]["eps"], Value::Null);

    let mut editing = Editing::start(&here.services, &bob, id).await;
    let typed = editing.eps_years(&FAST).await;
    let chart = &typed["chart"];
    assert_eq!(chart["series"].as_array().unwrap().len(), FAST.len());
    assert_eq!(
        chart["series"][5],
        // E03-REQ-144 — sales in millions on the chart (100 is 0.0001 million, never « 0 »).
        json!({ "year": 2024, "usable": true, "sales": "0.0001", "eps": "3.05",
            "high_price": "100.00", "low_price": "50.00",
            // E03-REQ-139 — typed by hand, each figure: another point shape.
            "typed": ["sales", "eps", "high_price", "low_price"] })
    );
    // …while the facts keep their full units.
    let last = typed["years"].as_array().unwrap().last().unwrap();
    assert_eq!(last["year"], 2024);
    assert_eq!(last["cells"]["sales"]["value"], "100");
    // E03-REQ-153 — the latest usable year's sales (millions) and EPS, beside the judgments.
    assert_eq!(
        typed["figures"]["s1"]["latest"],
        json!({ "sales": { "year": 2024, "value": "0.0001" }, "eps": { "year": 2024, "value": "3.05" } })
    );
    assert_eq!(chart["horizon"], 2029);
    // E03-REQ-84, E01-REQ-25 — not judged: the start grown at the line's growth, proposed. No
    // trailing twelve months: the latest fiscal year (here on the line), and why.
    assert_eq!(
        chart["eps"],
        json!({ "from": { "year": 2024, "value": "3.05", "basis": "latest_fiscal_year",
            "period_end": null }, "to": { "year": 2029, "value": "9.31" },
            "growth": "25.0", "proposed": true })
    );
    assert_eq!(
        typed["figures"]["s1"]["eps_start"],
        json!({ "basis": "latest_fiscal_year", "value": "3.05", "year": 2024,
            "period_end": null, "fallback": { "reason": "no_ttm" }, "left_out": [] })
    );
    assert_eq!(
        typed["figures"]["s1"]["sales_start"]["fallback"],
        json!({ "reason": "no_ttm_sales" })
    );
    assert_eq!(chart["sales"]["proposed"], true);
    assert_eq!(chart["sales"]["growth"], "0.0");
    // E03-REQ-144 — the sales line in millions too, from its start to the horizon.
    assert_eq!(
        chart["sales"]["from"],
        json!({ "year": 2024, "value": "0.0001", "basis": "latest_fiscal_year",
            "period_end": null })
    );
    assert_eq!(
        chart["sales"]["to"],
        json!({ "year": 2029, "value": "0.0001" })
    );

    // Judged: from the same start, at the member's growth, to the high EPS of the engine.
    let judged = editing
        .enter(judgment("projected_eps_growth_pct", Some("10")))
        .await
        .unwrap();
    assert_eq!(
        judged["chart"]["eps"],
        json!({ "from": { "year": 2024, "value": "3.05", "basis": "latest_fiscal_year",
            "period_end": null }, "to": { "year": 2029, "value": "4.91" },
            "growth": "10.0", "proposed": false })
    );
    assert_eq!(judged["figures"]["s4"]["high_eps"], "4.91");
    here.db.remove().await;
}

/// E03-REQ-86, 87, INV-1, INV-3 — a preview gives the study calculated with the dragged value and
/// stores nothing; only the lock holder on the latest version previews, a line only; the value
/// released is stored by an entry as that member's judgment, in place of the proposal.
#[tokio::test]
async fn a_preview_calculates_and_stores_nothing_then_the_entry_judges() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let ann = here.member("Ann", AccessLevel::Studies).await;
    let carl = here.member("Carl", AccessLevel::ReadOnly).await;
    let id = hand(&here, &bob, "DRAG.SW").await;
    let mut editing = Editing::start(&here.services, &bob, id).await;
    let typed = editing.eps_years(&FAST).await;
    let count = revisions(&here, id).await;

    for value in ["12.5", "9.3"] {
        let seen = editing
            .preview(judgment("projected_eps_growth_pct", Some(value)))
            .await
            .unwrap();
        assert_eq!(seen["version"], typed["version"]);
        assert_eq!(seen["chart"]["eps"]["proposed"], false);
        assert_eq!(seen["figures"]["s4"]["high_eps_source"], "judged_growth");
        assert_eq!(
            seen["judgment"]["values"]["projected_eps_growth_pct"],
            value
        );
    }
    let high = editing
        .preview(judgment("judged_avg_high_pe", Some("21.4")))
        .await
        .unwrap();
    assert_eq!(high["figures"]["s4"]["high_pe"], "21.4");
    // INV-1 — nothing stored, nothing judged.
    assert_eq!(revisions(&here, id).await, count);
    let stored = read(&here.services, &bob, id).await;
    assert_eq!(stored["version"], typed["version"]);
    assert_eq!(
        stored["judgment"]["values"]["projected_eps_growth_pct"],
        Value::Null
    );
    assert_eq!(
        stored["judgment"]["values"]["judged_avg_high_pe"],
        Value::Null
    );
    assert_eq!(stored["judgment"]["basis"], json!({}));

    // Only lines, and never cleared.
    for entry in [
        judgment("projected_eps_growth_pct", None),
        judgment("estimated_high_eps", Some("5")),
        Entry::Rationale {
            text: "x".to_string(),
        },
    ] {
        assert!(matches!(
            editing.preview(entry).await,
            Err(Refusal::InvalidEntry)
        ));
    }
    // INV-3 — without the lock, below the studies level, or on an earlier version.
    let line = judgment("judged_avg_low_pe", Some("9"));
    let lock = editing.lock;
    assert!(matches!(
        here.services
            .preview(&ann, id, lock.token, lock.version, &line)
            .await,
        Err(Refusal::NoLock)
    ));
    assert!(matches!(
        here.services
            .preview(&carl, id, lock.token, lock.version, &line)
            .await,
        Err(Refusal::NotAllowed)
    ));
    assert!(matches!(
        here.services
            .preview(&bob, id, lock.token, lock.version - 1, &line)
            .await,
        Err(Refusal::StaleVersion)
    ));
    assert_eq!(revisions(&here, id).await, count);

    // E03-REQ-86 — released at 9.3: Bob's judgment in place of the proposal.
    let judged = editing
        .enter(judgment("projected_eps_growth_pct", Some("9.3")))
        .await
        .unwrap();
    assert_eq!(
        judged["judgment"]["values"]["projected_eps_growth_pct"],
        "9.3"
    );
    assert_eq!(
        judged["judgment"]["basis"]["projected_eps_growth_pct"]["author"],
        "Bob"
    );
    assert_eq!(judged["figures"]["s1"]["eps_proposal"], Value::Null);
    assert_eq!(judged["chart"]["eps"]["proposed"], false);
    assert_eq!(revisions(&here, id).await, count + 1);
    here.db.remove().await;
}
