//! The texts that the server itself writes, such as e-mails and the study PDF, from the catalogue
//! shared with the web application (AD-16).

use crate::{Language, Refusal};
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use std::cell::RefCell;
use std::sync::LazyLock;
use steadyinvest_report::{Arg, Words};
use unic_langid::LanguageIdentifier;

type Bundle = Option<FluentBundle<FluentResource>>;

static ENGLISH: LazyLock<Bundle> = LazyLock::new(|| {
    bundle(
        "en",
        &[
            include_str!("../../../locales/en/app.ftl"),
            include_str!("../../../locales/en/report.ftl"),
        ],
    )
});
static FRENCH: LazyLock<Bundle> = LazyLock::new(|| {
    bundle(
        "fr",
        &[
            include_str!("../../../locales/fr/app.ftl"),
            include_str!("../../../locales/fr/report.ftl"),
        ],
    )
});

fn bundle(code: &str, sources: &[&str]) -> Bundle {
    let language: LanguageIdentifier = code.parse().ok()?;
    let mut bundle = FluentBundle::new_concurrent(vec![language]);
    bundle.set_use_isolating(false);
    for source in sources {
        let resource = FluentResource::try_new((*source).to_string()).ok()?;
        bundle.add_resource(resource).ok()?;
    }
    Some(bundle)
}

/// The text `id` in `language`, or `None` when the catalogue lacks it or a value it names.
fn format(language: Language, id: &str, arguments: &FluentArgs<'_>) -> Option<String> {
    let bundle = match language {
        Language::English => &ENGLISH,
        Language::French => &FRENCH,
    };
    let bundle = bundle.as_ref()?;
    let pattern = bundle.get_message(id)?.value()?;
    let mut errors = Vec::new();
    let text = bundle.format_pattern(pattern, Some(arguments), &mut errors);
    errors.is_empty().then(|| text.into_owned())
}

pub(crate) fn text(
    language: Language,
    id: &str,
    values: &[(&'static str, &str)],
) -> Result<String, Refusal> {
    let mut arguments = FluentArgs::new();
    for (name, value) in values {
        arguments.set(*name, *value);
    }
    format(language, id, &arguments)
        .ok_or_else(|| Refusal::Internal(format!("no text {id} in {}", language.code())))
}

/// The English sentence of the catalogue that the "Agent keys" page shows for a refusal of an
/// agent's request, by its code. The MCP server gives it beside the code of a tool error.
pub fn refusal_sentence(code: &str) -> Option<String> {
    let id = format!("agent-refusal-{}", code.replace('_', "-"));
    format(Language::English, &id, &FluentArgs::new())
}

/// The catalogue in one language as the PDF renderer reads it. A text it lacks is printed as its
/// id and remembered, so that the caller refuses the document instead of serving it
/// ([`Catalogue::missing`]).
pub(crate) struct Catalogue {
    language: Language,
    missing: RefCell<Vec<String>>,
}

impl Catalogue {
    pub(crate) fn new(language: Language) -> Self {
        Catalogue {
            language,
            missing: RefCell::new(Vec::new()),
        }
    }

    /// The first text the renderer asked for and the catalogue lacks.
    pub(crate) fn missing(&self) -> Option<String> {
        self.missing.borrow().first().cloned()
    }
}

impl Words for Catalogue {
    fn text(&self, id: &str, args: &[(&str, Arg)]) -> String {
        let mut arguments = FluentArgs::new();
        for (name, value) in args {
            let value = match value {
                Arg::Text(text) => FluentValue::from(text.clone()),
                Arg::Count(count) => FluentValue::from(*count),
            };
            arguments.set(name.to_string(), value);
        }
        format(self.language, id, &arguments).unwrap_or_else(|| {
            self.missing.borrow_mut().push(id.to_string());
            id.to_string()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// E03-REQ-118 — a text the catalogue lacks is remembered, so the PDF is refused rather than
    /// served with an id in it; a plural reads its number.
    #[test]
    fn a_missing_text_is_remembered_and_a_count_chooses_the_plural() {
        let catalogue = Catalogue::new(Language::French);
        assert_eq!(catalogue.missing(), None);
        assert_eq!(
            catalogue.text("study-years", &[("years", Arg::Count(1))]),
            "1 année"
        );
        assert_eq!(catalogue.missing(), None);
        assert_eq!(catalogue.text("no-such-text", &[]), "no-such-text");
        assert_eq!(catalogue.missing().as_deref(), Some("no-such-text"));
    }
}
