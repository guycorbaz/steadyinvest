//! E02-REQ-13 — the message catalogue: the same texts with the same values in both languages, and no
//! advice to buy or sell in either.

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use steadyinvest_core::method::{BANNED_VERBS_EN, BANNED_VERBS_FR, contains_word};

/// The starts of words that advise, in every form of the verb. The lists of `core` hold whole words,
/// mostly infinitives; a page speaks to its reader with "achetez" or "consider".
const ADVICE_EN: [&str; 8] = [
    "buy",
    "sell",
    "recommend",
    "suggest",
    "advis",
    "consider",
    "should",
    "ought",
];
const ADVICE_FR: [&str; 13] = [
    "achet",
    "achèt",
    "vend",
    "conserv",
    "gard",
    "recommand",
    "suggèr",
    "suggér",
    "conseil",
    "acqu",
    "devri",
    "devra",
    "invest",
];
/// Orders given to an investor, as whole words or short phrases.
const ORDERS_EN: [&str; 4] = ["avoid", "take profits", "take your profits", "keep this"];
const ORDERS_FR: [&str; 8] = [
    "allégez",
    "renforcez",
    "évitez",
    "cédez",
    "liquidez",
    "prenez vos bénéfices",
    "signal d'achat",
    "signal de vente",
];
/// Words that start like one of them and advise nothing. "investors" stands in the English name of
/// the NAIC, which the French glossary keeps (story 3.12).
const NEUTRAL: [&str; 9] = [
    "advisor",
    "advisors",
    "conseiller",
    "conseillers",
    "vendredi",
    "considerable",
    "acquis",
    "investissement",
    "investors",
];

/// The names of the three zones (screens, section 5): names of the bands of the forecast range,
/// never advice. Only these whole phrases are set aside; the same verbs elsewhere still count.
const ZONES_EN: [&str; 3] = ["buy zone", "hold zone", "sell zone"];
const ZONES_FR: [&str; 3] = ["zone d'achat", "zone de conservation", "zone de vente"];

/// The names of the kinds of entry that a member records in the portfolio, and of the buttons that
/// record them (epic 5, story 2): « Achat » / "Buy", « Vente » / "Sell" name a trade of the past, as
/// the bank's statement does, never advice. Only these labels are set aside; the same words in any
/// other text still count.
const ENTRY_KINDS: [&str; 4] = [
    "portfolio-new-buy",
    "portfolio-new-sell",
    "portfolio-kind-buy",
    "portfolio-kind-sell",
];

/// The words of a text in lower case, each zone name replaced by a space.
fn without_zone_names(words: &str, zones: &[&str]) -> String {
    let mut lower = words.to_lowercase();
    for zone in zones {
        lower = lower.replace(zone, " ");
    }
    lower
}

/// Each text of one file, with the values it takes and its plain words.
type Texts = BTreeMap<String, (BTreeSet<String>, String)>;

fn read_inline(inline: &InlineExpression<&str>, values: &mut BTreeSet<String>, words: &mut String) {
    match inline {
        InlineExpression::VariableReference { id } => {
            values.insert(id.name.to_string());
        }
        InlineExpression::StringLiteral { value } => words.push_str(value),
        InlineExpression::Placeable { expression } => read_expression(expression, values, words),
        InlineExpression::FunctionReference { arguments, .. } => {
            for argument in &arguments.positional {
                read_inline(argument, values, words);
            }
        }
        InlineExpression::NumberLiteral { .. }
        | InlineExpression::MessageReference { .. }
        | InlineExpression::TermReference { .. } => {}
    }
}

fn read_expression(
    expression: &Expression<&str>,
    values: &mut BTreeSet<String>,
    words: &mut String,
) {
    match expression {
        Expression::Inline(inline) => read_inline(inline, values, words),
        Expression::Select { selector, variants } => {
            read_inline(selector, values, words);
            for variant in variants {
                words.push(' ');
                read_pattern(&variant.value, values, words);
            }
        }
    }
}

fn read_pattern(pattern: &Pattern<&str>, values: &mut BTreeSet<String>, words: &mut String) {
    for element in &pattern.elements {
        match element {
            PatternElement::TextElement { value } => words.push_str(value),
            PatternElement::Placeable { expression } => read_expression(expression, values, words),
        }
    }
}

fn texts(source: &str) -> Texts {
    let resource = fluent_syntax::parser::parse(source).expect("the file reads as Fluent");
    let mut texts = Texts::new();
    for entry in resource.body {
        let (id, pattern, attributes) = match entry {
            Entry::Message(m) => (m.id.name.to_string(), m.value, m.attributes),
            Entry::Term(t) => (format!("-{}", t.id.name), Some(t.value), t.attributes),
            _ => continue,
        };
        assert!(attributes.is_empty(), "{id}: attributes are not checked");
        let (mut values, mut words) = (BTreeSet::new(), String::new());
        read_pattern(
            &pattern.unwrap_or_else(|| panic!("{id} has no text")),
            &mut values,
            &mut words,
        );
        let twice = texts.insert(id.clone(), (values, words));
        assert!(twice.is_none(), "{id} is there twice");
    }
    texts
}

fn problems(english: &Texts, french: &Texts) -> Vec<String> {
    let mut found = Vec::new();
    for id in english.keys().chain(french.keys()).collect::<BTreeSet<_>>() {
        match (english.get(id), french.get(id)) {
            (Some((en, _)), Some((fr, _))) if en != fr => {
                found.push(format!("{id}: values {en:?} and {fr:?}"));
            }
            (Some(_), Some(_)) => {}
            (None, _) => found.push(format!("{id}: missing in English")),
            (_, None) => found.push(format!("{id}: missing in French")),
        }
    }
    for (texts, banned, orders, starts, zones) in [
        (
            english,
            &BANNED_VERBS_EN[..],
            &ORDERS_EN[..],
            &ADVICE_EN[..],
            &ZONES_EN[..],
        ),
        (
            french,
            &BANNED_VERBS_FR[..],
            &ORDERS_FR[..],
            &ADVICE_FR[..],
            &ZONES_FR[..],
        ),
    ] {
        for (id, (_, words)) in texts {
            if ENTRY_KINDS.contains(&id.as_str()) {
                continue;
            }
            let lower = without_zone_names(words, zones);
            for verb in banned
                .iter()
                .chain(orders)
                .filter(|v| contains_word(&lower, v))
            {
                found.push(format!("{id}: \"{verb}\" reads as advice"));
            }
            for word in lower.split(|c: char| !c.is_alphanumeric()) {
                let advises = starts.iter().any(|s| word.starts_with(s));
                if advises && !banned.contains(&word) && !NEUTRAL.contains(&word) {
                    found.push(format!("{id}: \"{word}\" reads as advice"));
                }
            }
        }
    }
    found
}

#[test]
fn both_languages_hold_the_same_neutral_texts() {
    let locales = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
    let files = |language: &str| -> BTreeSet<String> {
        std::fs::read_dir(locales.join(language))
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect()
    };
    assert_eq!(files("en"), files("fr"));
    assert!(!files("en").is_empty());
    for file in files("en") {
        let read = |language: &str| {
            texts(&std::fs::read_to_string(locales.join(language).join(&file)).unwrap())
        };
        let found = problems(&read("en"), &read("fr"));
        assert!(found.is_empty(), "{file}: {found:#?}");
    }
}

/// The screen's and the PDF's texts load into one bundle: an identifier in both files of one
/// language would be refused or shadow the other (E03-REQ-118).
#[test]
fn no_identifier_is_in_both_the_screen_and_the_pdf_files() {
    let locales = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
    for language in ["en", "fr"] {
        let ids = |file: &str| -> BTreeSet<String> {
            texts(&std::fs::read_to_string(locales.join(language).join(file)).unwrap())
                .into_keys()
                .collect()
        };
        let (app, report) = (ids("app.ftl"), ids("report.ftl"));
        assert!(!report.is_empty());
        let shared: Vec<_> = app.intersection(&report).collect();
        assert!(shared.is_empty(), "{language}: {shared:?}");
    }
}

#[test]
fn each_kind_of_problem_is_found() {
    let check = |en: &str, fr: &str| problems(&texts(en), &texts(fr));
    assert!(check("a = One { $n }\n", "a = Un { $n }\n").is_empty());
    assert_eq!(check("a = One\nb = Two\n", "a = Un\n").len(), 1);
    assert_eq!(check("a = One\n", "a = Un\nb = Deux\n").len(), 1);
    assert_eq!(check("a = One { $n }\n", "a = Un { $m }\n").len(), 1);
    assert_eq!(check("a = Buy now\n", "a = Maintenant\n").len(), 1);
    assert_eq!(check("a = Now\n", "a = Il faut vendre\n").len(), 2);
    for advice in [
        "Achetez maintenant",
        "Vendez ce titre",
        "Conservez vos actions",
        "Nous recommandons ce titre",
        "Vous devriez attendre",
        "Évitez ce titre",
        "Signal de vente",
    ] {
        let found = check("a = Text\n", &format!("a = {advice}\n"));
        assert_eq!(found.len(), 1, "{advice}: {found:?}");
    }
    for advice in ["Buying is wise", "Consider it", "We recommended it"] {
        let found = check(&format!("a = {advice}\n"), "a = Texte\n");
        assert_eq!(found.len(), 1, "{advice}: {found:?}");
    }
    // The zone names are names (screens, section 5); advice beside them is still found.
    assert!(
        check(
            "a = Buy zone · in the hold zone · Sell zone\n",
            "a = Zone d'achat · dans la zone de conservation · Zone de vente\n"
        )
        .is_empty()
    );
    for (en, fr) in [
        ("a = Buy in the buy zone\n", "a = Texte\n"),
        ("a = Hold it, hold zone\n", "a = Texte\n"),
        ("a = Text\n", "a = Achetez dans la zone d'achat\n"),
        ("a = Text\n", "a = Conservez, zone de conservation\n"),
        ("a = Text\n", "a = Signal d'achat\n"),
    ] {
        let found = check(en, fr);
        assert_eq!(found.len(), 1, "{en}{fr}: {found:?}");
    }
    let plural = "a = { $n ->\n    [one] Buy it\n   *[other] Wait\n }\n";
    assert_eq!(check(plural, "a = { $n }\n").len(), 1, "inside a variant");
}

/// E05-REQ-102 (story 9) — the chart, its help and the glossary call the second series « Apports
/// nets cumulés », the difference « Gain ou perte du portefeuille » and the rate « Rendement
/// pondéré dans le temps »; « return » and « rendement » name that rate (owner decision
/// 2026-12-22), and no text of the portfolio speaks of "performance" or of a gain of the members.
#[test]
fn the_value_over_time_says_return_never_performance() {
    let locales = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
    for (language, words) in [
        (
            "en",
            [
                "Cumulative net contributions",
                "Portfolio gain or loss",
                "Time-weighted return",
            ],
        ),
        (
            "fr",
            [
                "Apports nets cumulés",
                "Gain ou perte du portefeuille",
                "Rendement pondéré dans le temps",
            ],
        ),
    ] {
        let texts =
            texts(&std::fs::read_to_string(locales.join(language).join("app.ftl")).unwrap());
        let text = |id: &str| texts.get(id).map(|(_, w)| w.as_str()).unwrap_or_default();
        assert_eq!(text("glossary-net-contributions"), words[0]);
        assert_eq!(text("portfolio-chart-contributions"), words[0]);
        assert_eq!(text("glossary-portfolio-gain"), words[1]);
        assert_eq!(text("portfolio-gain-now-title"), words[1]);
        assert_eq!(text("portfolio-chart-col-difference"), words[1]);
        assert_eq!(text("glossary-time-weighted-return"), words[2]);
        assert_eq!(text("portfolio-twr-title"), words[2]);
        for (id, (_, words)) in &texts {
            let portfolio = ["portfolio-", "help-portfolio-", "glossary-"]
                .iter()
                .any(|p| id.starts_with(p));
            let lower = words.to_lowercase();
            if portfolio {
                for banned in ["performance", "gain of the members", "gain des membres"] {
                    assert!(!lower.contains(banned), "{language} {id}: \"{banned}\"");
                }
            }
        }
    }
}

/// E05-REQ-76, INV-7 (story 6) — each stop is labelled the club's rule, not part of the NAIC
/// method, in both languages; French says « seuil suiveur », never « stop » alone.
#[test]
fn a_stop_is_the_clubs_rule_and_a_seuil_suiveur_in_french() {
    let locales = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
    let read = |language: &str| {
        texts(&std::fs::read_to_string(locales.join(language).join("app.ftl")).unwrap())
    };
    let (english, french) = (read("en"), read("fr"));
    let text = |texts: &Texts, id: &str| texts.get(id).map(|(_, w)| w.clone()).unwrap_or_default();
    assert_eq!(
        text(&english, "portfolio-stop-rule"),
        "Club rule, not part of the NAIC method"
    );
    assert_eq!(
        text(&french, "portfolio-stop-rule"),
        "Règle du club, hors méthode NAIC"
    );
    assert_eq!(text(&french, "portfolio-col-stop"), "Seuil suiveur");
    assert_eq!(text(&french, "glossary-trailing-stop"), "Seuil suiveur");
    for (id, (_, words)) in &french {
        assert!(
            !contains_word(&words.to_lowercase(), "stop"),
            "fr {id}: « stop » alone"
        );
    }
}

/// E03-REQ-209, 211, 216 (story 16) — the dialog of a deletion says that it is final and that only
/// a backup made before it brings the study back; the line of the log names the symbol, the member,
/// the day and the reason, and nothing else; a deletion is never called an archiving.
#[test]
fn a_deletion_says_it_is_final_and_names_the_backup() {
    let locales = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
    for (language, final_word, backup, line) in [
        ("en", "final", "backup", "Study  deleted by  on , reason: "),
        (
            "fr",
            "définitive",
            "sauvegarde",
            "Étude  supprimée par  le , raison : ",
        ),
    ] {
        let texts =
            texts(&std::fs::read_to_string(locales.join(language).join("app.ftl")).unwrap());
        let text = |id: &str| {
            texts
                .get(id)
                .map(|(_, w)| w.to_lowercase())
                .unwrap_or_default()
        };
        for id in [
            "study-delete-final",
            "help-study-delete",
            "glossary-study-deletion-text",
        ] {
            assert!(text(id).contains(final_word), "{language} {id}: final");
            assert!(text(id).contains(backup), "{language} {id}: backup");
        }
        let (values, words) = &texts["log-study-deleted"];
        assert_eq!(words, line, "{language}");
        let named: Vec<&str> = values.iter().map(String::as_str).collect();
        assert_eq!(named, ["date", "name", "reason", "symbol"], "{language}");
        for id in [
            "study-delete",
            "study-delete-title",
            "study-delete-final",
            "study-delete-confirm",
            "log-study-deleted",
            "studies-deleted",
        ] {
            assert!(
                !text(id).contains("archiv"),
                "{language} {id}: an archiving"
            );
        }
    }
}
