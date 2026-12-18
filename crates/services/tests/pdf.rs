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
    AccessLevel, Caller, Entry, Language, LockTaken, NumberFormat, Refusal, StudyRequest,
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

/// A study that does not exist is refused, as its page is.
#[tokio::test]
async fn an_unknown_study_has_no_pdf() {
    let here = here().await;
    let rita = here.member("Rita", AccessLevel::ReadOnly).await;
    let refused = here.services.study_pdf(&rita, Uuid::nil()).await;
    assert!(matches!(refused, Err(Refusal::UnknownStudy)), "{refused:?}");
    here.db.remove().await;
}
