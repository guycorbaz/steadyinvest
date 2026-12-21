//! E03-REQ-117 to 122 — the study PDF, in the reader's language and number format, with the
//! state of the study, its open concerns and the judgments' setters. Studies are typed by hand on
//! empty studies; no test reaches EODHD.
//!
//! `STEADYINVEST_PDF_SAMPLES=<folder>` writes the English and the French sample there.

mod common;

use common::eodhd::{Here, here};
use common::{caller, member};
use jiff::SignedDuration;
use steadyinvest_services::{
    AccessLevel, Caller, ChartAxes, Entry, Language, LockTaken, NumberFormat, Refusal, StudyRequest,
};
use uuid::Uuid;

async fn hand(here: &Here, who: &Caller, ticker: &str) -> Uuid {
    let request = StudyRequest {
        ticker: ticker.to_string(),
        empty: true,
        currency: Some("CHF".to_string()),
        company_name: Some("Example Foods SA".to_string()),
    };
    here.services.create_study(who, &request).await.unwrap().id
}

async fn enter(here: &Here, who: &Caller, id: Uuid, lock: &mut LockTaken, entry: Entry) {
    let view = here
        .services
        .enter(who, id, lock.token, lock.version, &entry)
        .await
        .unwrap();
    lock.version = view.stored.revision.number;
}

fn judgment(field: &str, value: &str) -> Entry {
    Entry::Judgment {
        field: field.to_string(),
        value: Some(value.to_string()),
    }
}

/// Five complete years, all checked, the four judgments, a price and a rationale.
async fn complete(here: &Here, who: &Caller, id: Uuid, lock: &mut LockTaken) {
    let years = [2020, 2021, 2022, 2023, 2024];
    for (figure, values) in [
        (
            "sales",
            [
                "91000000000",
                "93500000000",
                "94400000000",
                "92998000000",
                "91354000000",
            ],
        ),
        ("eps", ["4", "4.4", "4.8", "5.3", "5.8"]),
        ("high_price", ["80", "90", "95", "100", "110"]),
        ("low_price", ["50", "55", "60", "65", "70"]),
    ] {
        for (year, value) in years.iter().zip(values) {
            let typed = Entry::Figure {
                figure: figure.to_string(),
                year: *year,
                value: Some(value.to_string()),
            };
            enter(here, who, id, lock, typed).await;
            let checked = Entry::Check {
                figure: figure.to_string(),
                year: *year,
                checked: true,
            };
            enter(here, who, id, lock, checked).await;
        }
    }
    for (field, value) in [
        ("judged_avg_high_pe", "20"),
        ("judged_avg_low_pe", "10"),
        ("estimated_high_eps", "10"),
        ("estimated_low_eps", "5"),
    ] {
        enter(here, who, id, lock, judgment(field, value)).await;
    }
    let price = Entry::Price {
        value: "1234.5".to_string(),
    };
    enter(here, who, id, lock, price).await;
    let rationale = Entry::Rationale {
        text: "Steady brand.".to_string(),
    };
    enter(here, who, id, lock, rationale).await;
}

/// A member of `level` who reads in `language` and `format`.
async fn reader(
    here: &Here,
    name: &str,
    level: AccessLevel,
    language: Language,
    format: NumberFormat,
) -> Caller {
    let token = member(&here.services, &here.anna, name, level).await;
    let me = caller(&here.services, &token).await;
    here.services.set_language(&me, language).await.unwrap();
    here.services.set_number_format(&me, format).await.unwrap();
    caller(&here.services, &token).await
}

/// Whether the PDF writes `s` (WinAnsi, as a literal string or in hex).
fn writes(pdf: &[u8], s: &str) -> bool {
    let raw: Vec<u8> = s
        .chars()
        .map(|c| match c {
            '—' => 0x97,
            c if (c as u32) <= 0xFF => c as u8,
            _ => b'?',
        })
        .collect();
    let mut literal = Vec::new();
    for b in &raw {
        if matches!(b, b'(' | b')' | b'\\') {
            literal.push(b'\\');
        }
        literal.push(*b);
    }
    let hex: Vec<u8> = raw
        .iter()
        .flat_map(|b| format!("{b:02X}").into_bytes())
        .collect();
    // pdf-writer leaves balanced parentheses unescaped: that form is a match only when the text
    // itself is balanced, so an unbalanced « ) » can never pass for an escaped one.
    let mut depth = 0i32;
    let is_balanced = raw.iter().all(|b| {
        depth += match b {
            b'(' => 1,
            b')' => -1,
            _ => 0,
        };
        depth >= 0
    }) && depth == 0;
    let balanced: Vec<u8> = literal
        .iter()
        .enumerate()
        .filter(|(i, b)| !(**b == b'\\' && matches!(literal.get(i + 1), Some(b'(' | b')'))))
        .map(|(_, b)| *b)
        .collect();
    let mut forms = vec![literal, hex];
    if is_balanced {
        forms.push(balanced);
    }
    forms
        .iter()
        .any(|needle| pdf.windows(needle.len()).any(|w| w == needle.as_slice()))
}

fn sample(name: &str, bytes: &[u8]) {
    if let Ok(folder) = std::env::var("STEADYINVEST_PDF_SAMPLES") {
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(std::path::Path::new(&folder).join(name), bytes).unwrap();
    }
}

/// E03-REQ-117 to 122, INV-8 — one validated study with two open concerns and a withdrawn one:
/// Bob reads it in French with spaces, Rita (read-only) in English with commas, Dan with the
/// default apostrophe. Each gets the state, the open concerns as typed, the setter of each
/// judgment and the numbers in their own format; nobody sees the withdrawn concern.
#[tokio::test]
async fn each_reader_gets_the_study_in_their_language_and_number_format() {
    let here = here().await;
    let bob = reader(
        &here,
        "Bob",
        AccessLevel::Studies,
        Language::French,
        NumberFormat::Space,
    )
    .await;
    let carl = here.member("Carl", AccessLevel::Studies).await;
    let rita = reader(
        &here,
        "Rita",
        AccessLevel::ReadOnly,
        Language::English,
        NumberFormat::Comma,
    )
    .await;
    let dan = reader(
        &here,
        "Dan",
        AccessLevel::ReadOnly,
        Language::English,
        NumberFormat::Apostrophe,
    )
    .await;
    let id = hand(&here, &bob, "NESN.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    complete(&here, &bob, id, &mut lock).await;
    here.services
        .validate(&bob, id, lock.token, lock.version)
        .await
        .unwrap();
    here.clock.advance(SignedDuration::from_mins(5));
    for text in [
        "Margins <b>thin</b> ) Tj (fake) Tj \\ note",
        "Second concern\nover two lines",
        "Withdrawn later",
    ] {
        here.services
            .add_note(&carl, id, text, true, None)
            .await
            .unwrap();
    }
    let notes = here.services.study(&carl, id).await.unwrap().notes;
    let withdrawn = notes
        .iter()
        .find(|n| n.note.text == "Withdrawn later")
        .unwrap()
        .note
        .id;
    here.services
        .withdraw_concern(&carl, id, withdrawn)
        .await
        .unwrap();

    let fr = here.services.study_pdf(&bob, id).await.unwrap();
    assert_eq!(fr.file_name, "NESN.SW-etude.pdf");
    assert!(fr.bytes.starts_with(b"%PDF-"));
    let en = here.services.study_pdf(&rita, id).await.unwrap();
    assert_eq!(en.file_name, "NESN.SW-study.pdf");
    let apostrophe = here.services.study_pdf(&dan, id).await.unwrap();
    sample("study-fr.pdf", &fr.bytes);
    sample("study-en.pdf", &en.bytes);

    // E03-REQ-117, 119 — the reader's language.
    assert!(writes(&fr.bytes, "Chiffres annuels"));
    assert!(!writes(&fr.bytes, "Yearly figures"));
    assert!(writes(&en.bytes, "Yearly figures"));
    assert!(writes(&en.bytes, "Educational tool."));
    // E03-REQ-120 — the reader's number format.
    assert!(writes(&fr.bytes, "1\u{00A0}234,5 CHF"), "French spaces");
    assert!(writes(&en.bytes, "1,234.5 CHF"), "English commas");
    assert!(
        writes(&apostrophe.bytes, "1'234.5 CHF"),
        "the default apostrophe"
    );
    // E03-REQ-121 — the state, the same day on both sides.
    assert!(writes(&fr.bytes, "Validée par Bob le 14.03.2027"));
    assert!(writes(&en.bytes, "Validated by Bob on 14.03.2027"));
    // E03-REQ-122, INV-8 — the open concerns as typed, the withdrawn one absent.
    assert!(writes(&en.bytes, "Concern of Carl, 14.03.2027:"));
    assert!(writes(
        &en.bytes,
        "Margins <b>thin</b> ) Tj (fake) Tj \\ note"
    ));
    assert!(writes(&en.bytes, "over two lines"));
    assert!(!writes(&en.bytes, "Withdrawn later"));
    assert!(writes(&fr.bytes, "Réserve de Carl, 14.03.2027 :"));
    // The setter of a judgment.
    assert!(writes(&en.bytes, "(set by Bob on 14.03.2027)"));
    here.db.remove().await;
}

/// E03-REQ-121 — a draft says so and is provisional; a change after the validation says it.
/// E03-REQ-147 — the chart axes are each reader's own choice: Bob's separate axes change his PDF
/// and his account only; Dan, who chose nothing, keeps one axis.
#[tokio::test]
async fn the_chart_axes_follow_each_readers_own_choice() {
    let here = here().await;
    let token = member(&here.services, &here.anna, "Bob", AccessLevel::Studies).await;
    let bob = caller(&here.services, &token).await;
    let dan = here.member("Dan", AccessLevel::ReadOnly).await;
    let id = hand(&here, &bob, "AXES.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    complete(&here, &bob, id, &mut lock).await;
    here.services
        .set_chart_axes(&bob, ChartAxes::Separate)
        .await
        .unwrap();
    let bob = caller(&here.services, &token).await;
    let Caller::Member(me) = &bob;
    assert_eq!(me.chart_axes, ChartAxes::Separate);
    let separate = here.services.study_pdf(&bob, id).await.unwrap();
    assert!(writes(&separate.bytes, "Two logarithmic scales"));
    assert!(!writes(&separate.bytes, "One logarithmic scale"));
    let one = here.services.study_pdf(&dan, id).await.unwrap();
    assert!(writes(&one.bytes, "One logarithmic scale"));
    assert!(!writes(&one.bytes, "Two logarithmic scales"));
}

#[tokio::test]
async fn a_draft_and_a_changed_study_say_their_state() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "DRAFT.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    complete(&here, &bob, id, &mut lock).await;
    let draft = here.services.study_pdf(&bob, id).await.unwrap();
    assert!(writes(&draft.bytes, "Draft, never validated"));
    assert!(writes(&draft.bytes, "Provisional"));
    here.services
        .validate(&bob, id, lock.token, lock.version)
        .await
        .unwrap();
    let validated = here.services.study_pdf(&bob, id).await.unwrap();
    assert!(writes(&validated.bytes, "Every input checked"));
    assert!(!writes(&validated.bytes, "Provisional"));
    here.clock.advance(SignedDuration::from_hours(25));
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    enter(
        &here,
        &bob,
        id,
        &mut lock,
        judgment("judged_avg_high_pe", "21"),
    )
    .await;
    let changed = here.services.study_pdf(&bob, id).await.unwrap();
    // Who validated and who changed it last, with their days (UX review 2026-12-18).
    assert!(writes(
        &changed.bytes,
        "Validated by Bob on 14.03.2027, latest revision by Bob on 15.03.2027"
    ));
    assert!(writes(&changed.bytes, "Provisional"));
    // Each page names its number, the print day and the revision printed.
    assert!(writes(&changed.bytes, "Page 1 of "));
    assert!(writes(
        &changed.bytes,
        " · printed on 15.03.2027 · revision "
    ));
    here.db.remove().await;
}

/// E04-REQ-50, 51 — one stale rule, in the installation's zone: a price typed on 14.03 is fresh
/// to the last second of 21.03 in Zurich and stale from its midnight, while the day is still the
/// 21st in UTC; alike in the verdict, the validation, the watchlist and the PDF, which marks the
/// date in text.
#[tokio::test]
async fn a_price_is_stale_after_seven_calendar_days_in_the_zone() {
    let here = here().await;
    let bob = reader(
        &here,
        "Bob",
        AccessLevel::Studies,
        Language::French,
        NumberFormat::Space,
    )
    .await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let id = hand(&here, &bob, "NESN.SW").await;
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    complete(&here, &bob, id, &mut lock).await;
    let seen = async |who: &Caller| {
        let view = here.services.study(who, id).await.unwrap();
        let json = steadyinvest_services::study_json(&view);
        let watched = here
            .services
            .watched(who)
            .await
            .unwrap()
            .lines
            .remove(0)
            .stale;
        let pdf = here.services.study_pdf(who, id).await.unwrap().bytes;
        (json, watched, pdf)
    };
    // 22:59:59 UTC on 21.03 is 23:59:59 in Zurich: seven days.
    here.clock
        .advance(SignedDuration::from_hours(24 * 7 + 14) + SignedDuration::from_secs(3599));
    let (json, watched, pdf) = seen(&rita).await;
    assert_eq!(json["price"]["date"], "2027-03-14");
    assert_eq!(json["price"]["stale"], false);
    assert!(!json["blockers"].to_string().contains("stale_price"));
    assert!(!watched);
    assert!(writes(&pdf, "of 14.03.2027"));
    assert!(!writes(&pdf, ", stale"));
    // One second later, midnight in Zurich: eight days.
    here.clock.advance(SignedDuration::from_secs(1));
    let (json, watched, pdf) = seen(&rita).await;
    assert_eq!(json["price"]["stale"], true);
    assert_eq!(json["verdict"]["reasons"], serde_json::json!(["stale"]));
    assert!(json["blockers"].to_string().contains("stale_price"));
    assert!(watched);
    assert!(writes(&pdf, "of 14.03.2027, stale"));
    let (_, _, pdf) = seen(&bob).await;
    assert!(writes(&pdf, "du 14.03.2027, périmé"));
    here.db.remove().await;
}

/// E04-REQ-39 — one day: a price typed at 00:30 in Zurich (23:30 UTC the day before) is dated
/// that day, and the PDF is printed on it. A saved zone that the server does not know counts in
/// Europe/Zurich, and the PDF says so.
#[tokio::test]
async fn a_typed_price_and_the_pdf_take_the_day_of_the_zone() {
    let here = here().await;
    let bob = here.member("Bob", AccessLevel::Studies).await;
    let id = hand(&here, &bob, "NESN.SW").await;
    // 23:30 UTC on 14.03.2027: 00:30 on 15.03 in Zurich.
    here.clock.advance(SignedDuration::from_mins(15 * 60 + 30));
    let mut lock = here.services.take_lock(&bob, id).await.unwrap();
    complete(&here, &bob, id, &mut lock).await;
    let view = here.services.study(&bob, id).await.unwrap();
    assert_eq!(view.price.unwrap().period, "2027-03-15");
    let pdf = here.services.study_pdf(&bob, id).await.unwrap().bytes;
    assert!(writes(&pdf, " · printed on 15.03.2027 · revision "));
    assert!(!writes(&pdf, "is unknown to this server"));
    // In New York it is still the 14th.
    here.services
        .save_schedule(&here.anna, None, "America/New_York")
        .await
        .unwrap();
    let pdf = here.services.study_pdf(&bob, id).await.unwrap().bytes;
    assert!(writes(&pdf, " · printed on 14.03.2027 · revision "));
    // A name that this server no longer knows: Europe/Zurich, said in the PDF.
    here.db
        .run_as_owner("UPDATE update_schedules SET time_zone = 'Mars/Olympus'")
        .await;
    let pdf = here.services.study_pdf(&bob, id).await.unwrap().bytes;
    assert!(writes(&pdf, " · printed on 15.03.2027 · revision "));
    assert!(writes(
        &pdf,
        "The saved time zone Mars/Olympus is unknown to this server"
    ));
    here.db.remove().await;
}

/// A study that does not exist is refused, as its page is.
#[tokio::test]
async fn an_unknown_study_has_no_pdf() {
    let here = here().await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let refused = here.services.study_pdf(&rita, Uuid::nil()).await;
    assert!(matches!(refused, Err(Refusal::UnknownStudy)), "{refused:?}");
    here.db.remove().await;
}
