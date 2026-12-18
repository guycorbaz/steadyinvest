//! The words of the reports (AD-16, E03-REQ-118). The report crate holds no sentence: it names a
//! text of the shared catalogue by its id and gives its values; the caller (`services`) words it
//! in the reader's language from the Fluent catalogue that also serves the screens and e-mails.

/// A value given to a text of the catalogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    /// Already spelled: a figure in the reader's number format, a date, a name.
    Text(String),
    /// A count, which chooses the plural form of the text.
    Count(i64),
}

/// The catalogue as the renderer reads it: one text by its id, with its values.
pub trait Words {
    /// The text `id` with `args`. An implementation that cannot find it says so its own way (the
    /// renderer prints what it gets).
    fn text(&self, id: &str, args: &[(&str, Arg)]) -> String;
}

/// The shorthands the renderer uses over a [`Words`].
#[derive(Clone, Copy)]
pub(crate) struct Say<'w>(pub(crate) &'w dyn Words);

impl Say<'_> {
    /// A text without values.
    pub(crate) fn t(self, id: &str) -> String {
        self.0.text(id, &[])
    }

    /// A text with spelled values.
    pub(crate) fn with(self, id: &str, values: &[(&str, &str)]) -> String {
        let args: Vec<(&str, Arg)> = values
            .iter()
            .map(|(name, value)| (*name, Arg::Text((*value).to_string())))
            .collect();
        self.0.text(id, &args)
    }

    /// A text whose plural form follows `count`.
    pub(crate) fn count(self, id: &str, name: &str, count: usize) -> String {
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        self.0.text(id, &[(name, Arg::Count(count))])
    }

    /// « label: value », in the punctuation of the reader's language.
    pub(crate) fn pair(self, label: &str, value: &str) -> String {
        self.with("pdf-pair", &[("label", label), ("value", value)])
    }
}

/// The real catalogue, for the tests: the renderer's ids must exist in both languages, and the
/// tests read the PDF in the words a member reads.
#[cfg(test)]
pub(crate) mod testing {
    use super::{Arg, Say, Words};
    use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};

    pub(crate) struct Catalogue(FluentBundle<FluentResource>);

    impl Catalogue {
        pub(crate) fn new(language: &str) -> Self {
            let mut bundle = FluentBundle::new(vec![language.parse().unwrap()]);
            bundle.set_use_isolating(false);
            let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../locales");
            for file in ["app.ftl", "report.ftl"] {
                let source = std::fs::read_to_string(format!("{root}/{language}/{file}")).unwrap();
                bundle
                    .add_resource(FluentResource::try_new(source).unwrap())
                    .unwrap();
            }
            Catalogue(bundle)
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
            let message = self
                .0
                .get_message(id)
                .unwrap_or_else(|| panic!("no text {id}"));
            let mut errors = Vec::new();
            let text =
                self.0
                    .format_pattern(message.value().unwrap(), Some(&arguments), &mut errors);
            assert!(errors.is_empty(), "{id}: {errors:?}");
            text.into_owned()
        }
    }

    /// The English catalogue, for the whole run of a test.
    pub(crate) fn english() -> Say<'static> {
        // A FluentBundle is not Sync: each call builds its own and leaks it (tests only).
        Say(Box::leak(Box::new(Catalogue::new("en"))))
    }
}
