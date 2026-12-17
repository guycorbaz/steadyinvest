//! The texts that the server itself writes, such as e-mails, from the catalogue shared with the web
//! application.

use crate::{Language, Refusal};
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource};
use std::sync::LazyLock;
use unic_langid::LanguageIdentifier;

type Bundle = Option<FluentBundle<FluentResource>>;

static ENGLISH: LazyLock<Bundle> =
    LazyLock::new(|| bundle("en", include_str!("../../../locales/en/app.ftl")));
static FRENCH: LazyLock<Bundle> =
    LazyLock::new(|| bundle("fr", include_str!("../../../locales/fr/app.ftl")));

fn bundle(code: &str, source: &str) -> Bundle {
    let language: LanguageIdentifier = code.parse().ok()?;
    let mut bundle = FluentBundle::new_concurrent(vec![language]);
    bundle.set_use_isolating(false);
    let resource = FluentResource::try_new(source.to_string()).ok()?;
    bundle.add_resource(resource).ok()?;
    Some(bundle)
}

pub(crate) fn text(
    language: Language,
    id: &str,
    values: &[(&'static str, &str)],
) -> Result<String, Refusal> {
    let bundle = match language {
        Language::English => &ENGLISH,
        Language::French => &FRENCH,
    };
    let missing = || Refusal::Internal(format!("no text {id} in {}", language.code()));
    let bundle = bundle.as_ref().ok_or_else(missing)?;
    let pattern = bundle
        .get_message(id)
        .and_then(|m| m.value())
        .ok_or_else(missing)?;
    let mut arguments = FluentArgs::new();
    for (name, value) in values {
        arguments.set(*name, *value);
    }
    let mut errors = Vec::new();
    let text = bundle.format_pattern(pattern, Some(&arguments), &mut errors);
    if errors.is_empty() {
        Ok(text.into_owned())
    } else {
        Err(missing())
    }
}
