//! The study PDF (E03-REQ-117 to 122): any member who reads studies gets it in their own language
//! and number format, its texts from the catalogue (AD-16).

use crate::accounts::NumberFormat;
use crate::studies::{engine_study, market_facts};
use crate::texts::Catalogue;
use crate::validation::StudyState;
use crate::{Caller, Language, Permission, Refusal, Services};
use std::collections::BTreeMap;
use steadyinvest_report::{Concern, NumberStyle, Setter, StudyPdf, Typed, render_study_pdf};
use uuid::Uuid;

fn number_style(format: NumberFormat) -> NumberStyle {
    match format {
        NumberFormat::Apostrophe => NumberStyle::Apostrophe,
        NumberFormat::Comma => NumberStyle::Comma,
        NumberFormat::Space => NumberStyle::Space,
    }
}

/// The PDF of a study, with the name its file takes.
#[derive(Debug, Clone)]
pub struct StudyDocument {
    /// `NESN.SW-study.pdf` in the reader's language: the symbol, letters, digits, dots and hyphens
    /// only.
    pub file_name: String,
    pub bytes: Vec<u8>,
}

impl Services {
    /// The PDF of a study for its reader (E03-REQ-117): in the reader's language and number
    /// format, with the state of the study, its open concerns and who set each judgment. A
    /// read-only member gets it too.
    pub async fn study_pdf(&self, caller: &Caller, id: Uuid) -> Result<StudyDocument, Refusal> {
        let member = caller.allowed(Permission::ReadStudies)?;
        let view = self.study(caller, id).await?;
        // Every day of the PDF, the day it is printed included, in the installation's zone
        // (E04-REQ-39).
        let days = self.days().await?;
        let day = |at: jiff::Timestamp| days.of(at);
        // While a review of new data is unfinished, the verdict stays on the facts accepted before
        // it, as on the page (E04-REQ-77).
        let study = match &view.held {
            Some(held) => engine_study(held, &view.judgment, &crate::studies::years(held)),
            None => engine_study(&view.stored, &view.judgment, &view.years),
        };
        let facts = market_facts(
            view.price.as_ref(),
            view.trailing_eps.as_ref(),
            view.price_stale,
        );
        let state = match (&view.validation, view.state()) {
            (Some(v), StudyState::Validated) => steadyinvest_report::StudyState::Validated {
                by: v.by.clone(),
                on: day(v.at),
            },
            (Some(v), StudyState::Changed) => steadyinvest_report::StudyState::Changed {
                by: v.by.clone(),
                on: day(v.at),
                changed_by: view.stored.revision.author.clone(),
                changed_on: day(view.stored.revision.at),
            },
            _ => steadyinvest_report::StudyState::Draft,
        };
        // E01-REQ-38 to 41 — the latest validation read again under the current method.
        let reread = view.validation.as_ref().and_then(|v| {
            let r = v.rereading.as_ref()?;
            let range = match (r.kept.zones.as_ref(), v.verdict.zones.as_ref()) {
                (Some(a), Some(b)) => Some(steadyinvest_report::RangeMove {
                    low_from: a.forecast_low.as_decimal(),
                    low_to: b.forecast_low.as_decimal(),
                    buy_from: a.low_zone_top.as_decimal(),
                    buy_to: b.low_zone_top.as_decimal(),
                    hold_from: a.middle_zone_top.as_decimal(),
                    hold_to: b.middle_zone_top.as_decimal(),
                    high_from: a.forecast_high.as_decimal(),
                    high_to: b.forecast_high.as_decimal(),
                }),
                _ => None,
            };
            let others = crate::other_changes(&r.kept, &v.verdict);
            Some(steadyinvest_report::Reread {
                method: r.method_version.trim_start_matches("ssg-").to_string(),
                on: day(r.at),
                moved: r.range_moved,
                range,
                others: others.into_iter().map(str::to_string).collect(),
                confirmed: r.confirmed.as_ref().map(|(by, at)| (by.clone(), day(*at))),
            })
        });
        let concerns: Vec<Concern> = view
            .notes
            .iter()
            .filter(|n| n.open_concern())
            .map(|n| Concern {
                author: n.note.author.clone(),
                on: day(n.note.at),
                text: n.note.text.clone(),
            })
            .collect();
        let setters: BTreeMap<String, Setter> = view
            .bases
            .iter()
            .filter_map(|(field, basis)| {
                let at: jiff::Timestamp = basis.at.parse().ok()?;
                Some((
                    field.clone(),
                    Setter {
                        name: basis.author.clone(),
                        on: day(at),
                    },
                ))
            })
            .collect();
        // E03-REQ-140 — the figures typed by hand in the window, and the members' own tags: a
        // trusted figure reaches the engine as checked, and carries no mark (E03-REQ-128).
        let mut typed = Vec::new();
        let mut tags = BTreeMap::new();
        for year in &view.years {
            for (kind, cell) in &year.cells {
                let Some(cell) = cell else { continue };
                if cell.fact.provider == steadyinvest_store::TYPED {
                    typed.push(Typed {
                        figure: kind.to_string(),
                        year: year.year,
                        author: cell.fact.author.clone().unwrap_or_default(),
                    });
                }
                let tag = match cell.tag.as_deref() {
                    Some("validated") => steadyinvest_contract::Review::Validated,
                    Some("to_review") => steadyinvest_contract::Review::ToReview,
                    _ => continue,
                };
                tags.insert((year.year, kind.to_string()), tag);
            }
        }
        // E03-REQ-129 — a flagged figure that no member answered is marked « ! ».
        let suspicious: Vec<(i32, String)> = view
            .flags
            .iter()
            .filter(|f| !tags.contains_key(&(f.year, f.figure.to_string())))
            .map(|f| (f.year, f.figure.to_string()))
            .collect();
        let input = StudyPdf {
            study: &study,
            facts: &facts,
            numbers: number_style(member.number_format),
            exchange: view.stored.exchange.as_deref(),
            statement_currency: view.stored.statement_currency.as_deref(),
            created_by: &view.stored.created_by,
            created_on: day(view.stored.created_at),
            state: &state,
            concerns: &concerns,
            setters: &setters,
            waiting_split: view.suspended(),
            under_review: view.review.unfinished(),
            reread: reread.as_ref(),
            revision: u64::try_from(view.stored.revision.number).unwrap_or(0),
            printed_on: day(self.clock.now()),
            unknown_zone: days.unknown.as_deref(),
            typed: &typed,
            tags: Some(&tags),
            suspicious: &suspicious,
            separate_axes: member.chart_axes == crate::ChartAxes::Separate,
        };
        let catalogue = Catalogue::new(member.language);
        let bytes = render_study_pdf(&input, &catalogue);
        if let Some(id) = catalogue.missing() {
            return Err(Refusal::Internal(format!(
                "no text {id} in {}",
                member.language.code()
            )));
        }
        let file_name = file_name(member.language, &view.stored.symbol)?;
        Ok(StudyDocument { file_name, bytes })
    }
}

/// The download's name: the symbol (letters, digits, dots and hyphens only) and the reader's word
/// for a study; the word alone when nothing of the symbol is left.
fn file_name(language: Language, symbol: &str) -> Result<String, Refusal> {
    let symbol: String = symbol
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        .collect();
    if symbol.is_empty() {
        crate::texts::text(language, "pdf-file-name-plain", &[])
    } else {
        crate::texts::text(language, "pdf-file-name", &[("symbol", &symbol)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_name_keeps_only_safe_characters_and_never_starts_with_a_dash() {
        assert_eq!(
            file_name(Language::English, "NESN.SW").unwrap(),
            "NESN.SW-study.pdf"
        );
        assert_eq!(
            file_name(Language::French, "A\"/B C").unwrap(),
            "ABC-etude.pdf"
        );
        assert_eq!(file_name(Language::English, "\"/ é").unwrap(), "study.pdf");
        assert_eq!(file_name(Language::French, "").unwrap(), "etude.pdf");
    }
}
