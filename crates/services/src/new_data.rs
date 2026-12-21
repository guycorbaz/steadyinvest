//! New data beside the confirmed study (E04-REQ-65 to 69): the yearly facts that a study does not
//! use yet. "New data waiting" is computed here from the facts and the revisions a study pins, and
//! never written on the study (E04-REQ-66).

use crate::{Caller, Permission, Refusal, Services};
use std::collections::{BTreeMap, HashMap, HashSet};
use steadyinvest_store::{Fact, STATEMENT_KINDS, StoredStudy, TYPED, YEARLY_KINDS, YearlyFact};
use uuid::Uuid;

/// A yearly fact that waits beside a study (E04-REQ-65).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingFact {
    pub kind: &'static str,
    pub year: i32,
    /// The provider's latest revision of the figure, which the study does not use.
    pub fact: Uuid,
    /// The revision of the same figure that the study uses, if any.
    pub in_use: Option<Uuid>,
    /// Its year has no statement figure that the study uses: a new year, not a revised figure.
    pub new_year: bool,
}

/// What waits beside a study; nothing when it uses the latest of every figure.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewData {
    /// Newest year first, each year in the order of the form.
    pub facts: Vec<WaitingFact>,
}

impl NewData {
    /// "New data waiting" (E04-REQ-66).
    pub fn waiting(&self) -> bool {
        !self.facts.is_empty()
    }

    /// The newest year that is new to the study, which the band names (E04-REQ-67); `None` when
    /// only revised figures wait.
    pub fn newest_year(&self) -> Option<i32> {
        self.facts
            .iter()
            .filter(|f| f.new_year)
            .map(|f| f.year)
            .max()
    }
}

/// PURE (E04-REQ-63, 65, 66, 75): the yearly facts that wait beside a study, from every revision
/// of the yearly facts of its security, the revisions that the study pins, and the provider
/// revisions that a member declined for it.
///
/// A figure waits when the latest revision that a provider gave is newer than any revision of it
/// that the study uses: a new period, or a restated value. A figure typed by a member after it
/// counts as used. A declined revision waits no more; a later revision of the same figure waits
/// again. A yearly high or low waits only for a year that has a statement figure: the price range
/// of the year under way moves with every run and is no result. A period is new by the fiscal year
/// it covers, never by a filing date.
///
/// Typed figures are judged one by one (review of PR #334): a figure whose used revision was typed
/// waits when a provider value was stored after it and differs from it. The store never stores a
/// provider value equal to the typed one after it, so a later revision is exactly that: a member
/// who typed 2026 from the annual report sees EODHD's 2026 when it differs. A figure that the
/// study does not use waits when its year is later than the latest year of the study, or when the
/// study uses a provider figure of that year; an earlier year that the study does not hold is not
/// offered, and a study that pins nothing yet waits for nothing.
pub fn new_data(facts: &[YearlyFact], used: &HashSet<Uuid>, declined: &HashSet<Uuid>) -> NewData {
    let latest_year = facts
        .iter()
        .filter(|f| used.contains(&f.id))
        .filter_map(|f| f.period.parse::<i32>().ok())
        .max();
    let mut figures: BTreeMap<(i32, usize), Vec<&YearlyFact>> = BTreeMap::new();
    let mut statement_years = HashSet::new();
    let mut used_statement_years = HashSet::new();
    // The years of which the study uses a provider figure.
    let mut provider_years = HashSet::new();
    for fact in facts {
        let (Some(place), Ok(year)) = (
            YEARLY_KINDS.iter().position(|k| *k == fact.kind),
            fact.period.parse::<i32>(),
        ) else {
            continue;
        };
        if STATEMENT_KINDS.contains(&fact.kind.as_str()) {
            if fact.provider != TYPED {
                statement_years.insert(year);
            }
            if used.contains(&fact.id) {
                used_statement_years.insert(year);
            }
        }
        if fact.provider != TYPED && used.contains(&fact.id) {
            provider_years.insert(year);
        }
        figures.entry((year, place)).or_default().push(fact);
    }
    let mut waiting = Vec::new();
    for ((year, place), revisions) in figures.iter().rev() {
        let kind = YEARLY_KINDS[*place];
        let Some(latest) = revisions
            .iter()
            .filter(|f| f.provider != TYPED)
            .max_by_key(|f| f.revision)
        else {
            continue;
        };
        if declined.contains(&latest.id) {
            continue;
        }
        let in_use = revisions
            .iter()
            .filter(|f| used.contains(&f.id))
            .max_by_key(|f| f.revision);
        if in_use.is_some_and(|u| u.revision >= latest.revision) {
            continue;
        }
        if !STATEMENT_KINDS.contains(&kind) && !statement_years.contains(year) {
            continue;
        }
        let follows = match in_use {
            // Typed or not, a later provider revision differs from it (see above).
            Some(_) => true,
            None => latest_year.is_some_and(|l| *year > l) || provider_years.contains(year),
        };
        if !follows {
            continue;
        }
        waiting.push(WaitingFact {
            kind,
            year: *year,
            fact: latest.id,
            in_use: in_use.map(|u| u.id),
            new_year: !used_statement_years.contains(year),
        });
    }
    // Newest year first, and in each year the order of the form.
    waiting.sort_by_key(|w| {
        let place = YEARLY_KINDS.iter().position(|k| *k == w.kind);
        (std::cmp::Reverse(w.year), place)
    });
    NewData { facts: waiting }
}

/// The yearly facts of a stored study, as [`new_data`] reads them.
pub(crate) fn yearly(facts: &[Fact]) -> Vec<YearlyFact> {
    facts
        .iter()
        .filter(|f| YEARLY_KINDS.contains(&f.kind.as_str()))
        .map(|f| YearlyFact {
            id: f.id,
            kind: f.kind.clone(),
            period: f.period.clone(),
            revision: f.revision,
            provider: f.provider.clone(),
        })
        .collect()
}

/// What waits beside a study as stored, less the revisions declined for it.
pub(crate) fn of_study(stored: &StoredStudy, declined: &HashSet<Uuid>) -> NewData {
    let used: HashSet<Uuid> = stored.used.iter().copied().collect();
    new_data(&yearly(&stored.facts), &used, declined)
}

/// The study as it would read with the latest data: each waiting fact in place of the revision in
/// use, the same judgments (AD-5, E04-REQ-69).
pub(crate) fn with_latest_data(stored: &StoredStudy, waiting: &NewData) -> StoredStudy {
    let mut latest = stored.clone();
    for fact in &waiting.facts {
        if let Some(old) = fact.in_use {
            latest.used.retain(|id| *id != old);
        }
        latest.used.push(fact.fact);
    }
    latest
}

/// The two results of one set of judgments (AD-5, E04-REQ-69, 70): the confirmed one, from the
/// facts the study uses, which gives the zone, the verdict and the validation; and the one with
/// the latest data, which no page shows in 1.0.
#[derive(Debug, Clone)]
pub struct StudyResults {
    pub confirmed: Option<crate::studies::Figures>,
    pub latest_data: Option<crate::studies::Figures>,
    pub new_data: NewData,
}

impl Services {
    /// "New data waiting" of every study, by study (E04-REQ-68).
    pub(crate) async fn new_data_of_studies(&self) -> Result<HashMap<Uuid, NewData>, Refusal> {
        Ok(self
            .store
            .yearly_facts_of_studies()
            .await?
            .into_iter()
            .map(|(study, (facts, used, declined))| (study, new_data(&facts, &used, &declined)))
            .collect())
    }

    /// The confirmed result of a study and the result with the latest data, from the same
    /// judgments and the same price (E04-REQ-69). While a review is unfinished, the confirmed
    /// result stays on the facts accepted before it (E04-REQ-77).
    pub async fn study_results(&self, caller: &Caller, id: Uuid) -> Result<StudyResults, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        let view = self.study(caller, id).await?;
        let confirmed_study = view.held.as_ref().unwrap_or(&view.stored);
        let latest = with_latest_data(&view.stored, &view.new_data);
        let years = crate::studies::years(&latest);
        let latest_data = crate::figures(
            &latest,
            &view.judgment,
            &years,
            view.price.as_ref(),
            view.trailing_eps.as_ref(),
            view.price_stale,
            self.clock.now(),
        );
        let confirmed = crate::figures(
            confirmed_study,
            &view.judgment,
            &crate::studies::years(confirmed_study),
            view.price.as_ref(),
            view.trailing_eps.as_ref(),
            view.price_stale,
            self.clock.now(),
        );
        Ok(StudyResults {
            confirmed,
            latest_data,
            new_data: view.new_data,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(n: u128, kind: &str, period: &str, revision: i32, provider: &str) -> YearlyFact {
        YearlyFact {
            id: Uuid::from_u128(n),
            kind: kind.to_string(),
            period: period.to_string(),
            revision,
            provider: provider.to_string(),
        }
    }

    #[test]
    fn a_new_year_and_a_restated_figure_wait_and_nothing_else() {
        let facts = [
            fact(1, "sales", "2024", 1, "eodhd"),
            fact(2, "sales", "2024", 2, "eodhd"),
            fact(3, "eps", "2024", 1, "eodhd"),
            fact(4, "sales", "2025", 1, "eodhd"),
            fact(5, "high_price", "2025", 1, "eodhd"),
            // The range of the year under way: no statement of 2026 yet.
            fact(6, "high_price", "2026", 1, "eodhd"),
            fact(7, "low_price", "2026", 2, "eodhd"),
        ];
        let used: HashSet<Uuid> = [1, 3].map(Uuid::from_u128).into();
        let data = new_data(&facts, &used, &HashSet::new());
        let found: Vec<_> = data
            .facts
            .iter()
            .map(|f| (f.kind, f.year, f.fact.as_u128(), f.new_year))
            .collect();
        assert_eq!(
            found,
            [
                ("sales", 2025, 4, true),
                ("high_price", 2025, 5, true),
                ("sales", 2024, 2, false),
            ]
        );
        assert_eq!(data.newest_year(), Some(2025));
        assert_eq!(data.facts[2].in_use, Some(Uuid::from_u128(1)));
    }

    #[test]
    fn a_typed_figure_counts_as_used_and_a_later_provider_revision_waits() {
        // A study from a fetch: it pins the provider's sales.
        let typed = [
            fact(1, "eps", "2024", 1, "eodhd"),
            fact(2, "eps", "2024", 2, TYPED),
            fact(4, "sales", "2024", 1, "eodhd"),
        ];
        let used: HashSet<Uuid> = [2, 4].map(Uuid::from_u128).into();
        assert!(!new_data(&typed, &used, &HashSet::new()).waiting());
        let restated = [
            typed[0].clone(),
            typed[1].clone(),
            typed[2].clone(),
            fact(3, "eps", "2024", 3, "eodhd"),
        ];
        let data = new_data(&restated, &used, &HashSet::new());
        assert_eq!(data.facts.len(), 1);
        assert_eq!(data.newest_year(), None, "a revised figure, not a new year");
        // A typed figure that the study no longer uses (an undo) is no new result.
        assert!(
            !new_data(
                &[fact(9, "eps", "2023", 1, TYPED)],
                &HashSet::new(),
                &HashSet::new()
            )
            .waiting()
        );
    }

    /// A study typed by hand: the provider's later values of its typed years wait as revised, a
    /// later year waits as new, an earlier year that it does not hold does not.
    #[test]
    fn a_study_typed_by_hand_waits_for_later_values_and_years_only() {
        let facts = [
            fact(1, "sales", "2023", 1, TYPED),
            fact(2, "sales", "2024", 1, TYPED),
            // Fetched later by another member: other values for the years the study typed.
            fact(3, "sales", "2022", 1, "eodhd"),
            fact(4, "sales", "2023", 2, "eodhd"),
            fact(5, "sales", "2024", 2, "eodhd"),
            fact(6, "sales", "2025", 1, "eodhd"),
            fact(7, "high_price", "2025", 1, "eodhd"),
        ];
        let used: HashSet<Uuid> = [1, 2].map(Uuid::from_u128).into();
        let data = new_data(&facts, &used, &HashSet::new());
        let found: Vec<_> = data
            .facts
            .iter()
            .map(|f| (f.kind, f.year, f.new_year))
            .collect();
        assert_eq!(
            found,
            [
                ("sales", 2025, true),
                ("high_price", 2025, true),
                ("sales", 2024, false),
                ("sales", 2023, false),
            ]
        );
        assert_eq!(data.newest_year(), Some(2025));
        // A study that pins nothing yet has no year to follow.
        assert!(!new_data(&facts, &HashSet::new(), &HashSet::new()).waiting());
    }

    #[test]
    fn a_declined_revision_waits_no_more_and_a_later_one_waits_again() {
        let facts = [
            fact(1, "eps", "2024", 1, "eodhd"),
            fact(2, "eps", "2024", 2, "eodhd"),
            fact(3, "sales", "2024", 1, "eodhd"),
        ];
        let used: HashSet<Uuid> = [1, 3].map(Uuid::from_u128).into();
        let declined: HashSet<Uuid> = [Uuid::from_u128(2)].into();
        assert!(new_data(&facts, &used, &HashSet::new()).waiting());
        assert!(!new_data(&facts, &used, &declined).waiting());
        let restated = [
            facts[0].clone(),
            facts[1].clone(),
            facts[2].clone(),
            fact(4, "eps", "2024", 3, "eodhd"),
        ];
        let data = new_data(&restated, &used, &declined);
        assert_eq!(data.facts.len(), 1);
        assert_eq!(data.facts[0].fact, Uuid::from_u128(4));
    }

    /// Review of PR #334: a member types the 2026 figures from the annual report; EODHD
    /// publishes 2026 later, with another EPS: it waits; its sales, equal to the typed ones, were
    /// never stored and do not.
    #[test]
    fn a_typed_year_waits_for_a_later_provider_value_that_differs() {
        let facts = [
            fact(1, "sales", "2025", 1, "eodhd"),
            fact(2, "eps", "2025", 1, "eodhd"),
            fact(3, "sales", "2026", 1, TYPED),
            fact(4, "eps", "2026", 1, TYPED),
        ];
        let used: HashSet<Uuid> = [1, 2, 3, 4].map(Uuid::from_u128).into();
        assert!(!new_data(&facts, &used, &HashSet::new()).waiting());
        let published = [
            facts[0].clone(),
            facts[1].clone(),
            facts[2].clone(),
            facts[3].clone(),
            fact(5, "eps", "2026", 2, "eodhd"),
        ];
        let data = new_data(&published, &used, &HashSet::new());
        let found: Vec<_> = data
            .facts
            .iter()
            .map(|f| (f.kind, f.year, f.fact.as_u128(), f.new_year))
            .collect();
        assert_eq!(found, [("eps", 2026, 5, false)]);
        // Typed over a provider value, a figure follows the provider's later revisions too.
        let corrected = [
            fact(1, "sales", "2024", 1, "eodhd"),
            fact(2, "sales", "2024", 2, TYPED),
            fact(3, "sales", "2024", 3, "eodhd"),
        ];
        let used: HashSet<Uuid> = [Uuid::from_u128(2)].into();
        assert_eq!(new_data(&corrected, &used, &HashSet::new()).facts.len(), 1);
    }

    #[test]
    fn the_latest_data_take_the_place_of_the_revisions_in_use() {
        let facts = [
            fact(1, "sales", "2024", 1, "eodhd"),
            fact(2, "sales", "2024", 2, "eodhd"),
            fact(3, "sales", "2025", 1, "eodhd"),
        ];
        let used: HashSet<Uuid> = [Uuid::from_u128(1)].into();
        let data = new_data(&facts, &used, &HashSet::new());
        let mut latest = used.clone();
        for f in &data.facts {
            if let Some(old) = f.in_use {
                latest.remove(&old);
            }
            latest.insert(f.fact);
        }
        assert_eq!(latest, [2, 3].map(Uuid::from_u128).into());
    }
}
