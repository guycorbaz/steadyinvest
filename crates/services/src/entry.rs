//! Entry of figures and judgments (E03-REQ-31 to 51), and undo inside an editing session
//! (E03-REQ-67).
//!
//! A member takes the lock of a study and receives a token. Every entry names that token and the
//! version of the study it was made on; the store checks both in the write transaction (AD-8) and
//! adds one whole revision with its author (AD-9). Judgments are written only here, by a signed-in
//! member's command (INV-1).

use crate::studies::StudyView;
use crate::{Caller, Permission, Refusal, Services};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::str::FromStr;
use steadyinvest_contract::{ForecastLowOption, Judgment, Money};
use steadyinvest_core::METHOD_VERSION;
use steadyinvest_store::{
    Fact, LockTaking, NewEntry, NewFact, Pinned, StoredStudy, Written, YEARLY_KINDS,
};
use uuid::Uuid;

/// The longest rationale, in characters.
pub const RATIONALE_MAX: usize = 4000;
/// The decimal judgments a member types (E03-REQ-45, E03-REQ-46).
const DECIMAL_JUDGMENTS: [&str; 8] = [
    "judged_avg_high_pe",
    "judged_avg_low_pe",
    "estimated_high_eps",
    "estimated_low_eps",
    "projected_sales_growth_pct",
    "projected_eps_growth_pct",
    "recent_severe_low",
    "present_full_year_dividend",
];
/// Every judgment that has a basis (E03-REQ-50).
const JUDGMENTS: [&str; 11] = [
    "judged_avg_high_pe",
    "judged_avg_low_pe",
    "estimated_high_eps",
    "estimated_low_eps",
    "projected_sales_growth_pct",
    "projected_eps_growth_pct",
    "recent_severe_low",
    "present_full_year_dividend",
    "forecast_low_option",
    "excluded_years",
    "rationale",
];
const YEARS: std::ops::RangeInclusive<i32> = 1900..=2200;

/// One confirmed entry of the lock holder.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Entry {
    /// A yearly figure typed, or cleared with `None` (E03-REQ-35, E03-REQ-44).
    Figure {
        figure: String,
        year: i32,
        value: Option<String>,
    },
    /// ✓ set on one cell, or cleared: a cleared ✓ is "to review" (E03-REQ-41, E03-REQ-43).
    Check {
        figure: String,
        year: i32,
        checked: bool,
    },
    /// A decimal judgment, or cleared with `None` (E03-REQ-45, E03-REQ-46).
    Judgment {
        field: String,
        value: Option<String>,
    },
    /// The forecast-low option, `a` to `d` (E03-REQ-46).
    Option { letter: String },
    /// A year left out of the lines, or taken back (E03-REQ-47).
    Excluded { year: i32, excluded: bool },
    /// The rationale (E03-REQ-48).
    Rationale { text: String },
    /// A price typed by the member (E03-REQ-44).
    Price { value: String },
}

/// The lock given to a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockTaken {
    pub token: Uuid,
    pub version: i32,
}

/// Who set a judgment, when, in which revision and under which method (E03-REQ-50).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Basis {
    pub author_id: Uuid,
    pub author: String,
    pub at: String,
    pub revision: i32,
    pub method_version: String,
}

/// The details of a judgment (E03-REQ-51): its basis and the facts it started from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgmentDetails {
    /// `None` while nobody set it.
    pub basis: Option<Basis>,
    pub facts: Vec<Fact>,
}

/// The basis of each judgment, as a revision stores it. Unreadable: refused, never taken as empty.
pub(crate) fn bases(json: &str) -> Result<BTreeMap<String, Basis>, Refusal> {
    serde_json::from_str(json).map_err(|e| Refusal::Internal(format!("basis of judgments: {e}")))
}

/// A decimal as the page sends it: digits, an optional sign and an optional point (the page turns
/// a comma into a point, E03-REQ-38). Never a float (INV-5).
fn number(text: &str) -> Result<Decimal, Refusal> {
    let text = text.trim();
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let fine = !whole.is_empty()
        && whole.len() <= 15
        && fraction.len() <= 10
        && whole.chars().all(|c| c.is_ascii_digit())
        && fraction.chars().all(|c| c.is_ascii_digit())
        && (fraction.is_empty() == !digits.contains('.'));
    if !fine {
        return Err(Refusal::InvalidNumber);
    }
    Decimal::from_str(text).map_err(|_| Refusal::InvalidNumber)
}

fn optional_number(text: Option<&str>) -> Result<Option<Decimal>, Refusal> {
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) => number(t).map(Some),
    }
}

/// The slot of a decimal judgment. Writing a field clears its "placed by AI" mark.
fn slot<'a>(judgment: &'a mut Judgment, field: &str) -> Option<&'a mut Option<Money>> {
    let marks = &mut judgment.ai_placed;
    let (value, mark) = match field {
        "judged_avg_high_pe" => (
            &mut judgment.judged_avg_high_pe,
            &mut marks.judged_avg_high_pe,
        ),
        "judged_avg_low_pe" => (
            &mut judgment.judged_avg_low_pe,
            &mut marks.judged_avg_low_pe,
        ),
        "estimated_high_eps" => (
            &mut judgment.estimated_high_eps,
            &mut marks.estimated_high_eps,
        ),
        "estimated_low_eps" => (
            &mut judgment.estimated_low_eps,
            &mut marks.estimated_low_eps,
        ),
        "projected_sales_growth_pct" => (
            &mut judgment.projected_sales_growth_pct,
            &mut marks.projected_sales_growth_pct,
        ),
        "projected_eps_growth_pct" => (
            &mut judgment.projected_eps_growth_pct,
            &mut marks.projected_eps_growth_pct,
        ),
        "recent_severe_low" => (
            &mut judgment.recent_severe_low,
            &mut marks.recent_severe_low,
        ),
        "present_full_year_dividend" => (
            &mut judgment.present_full_year_dividend,
            &mut marks.present_full_year_dividend,
        ),
        _ => return None,
    };
    *mark = None;
    Some(value)
}

fn option_of(letter: &str) -> Option<ForecastLowOption> {
    match letter {
        "a" => Some(ForecastLowOption::AvgLowPeTimesEps),
        "b" => Some(ForecastLowOption::AvgLowPriceLast5y),
        "c" => Some(ForecastLowOption::RecentSevereLow),
        "d" => Some(ForecastLowOption::DividendSupported),
        _ => None,
    }
}

/// A rationale as it is kept: without trailing spaces, `None` when empty.
fn rationale(text: &str) -> Result<Option<String>, Refusal> {
    let text = text.trim_end();
    if text.chars().count() > RATIONALE_MAX {
        return Err(Refusal::RationaleTooLong { max: RATIONALE_MAX });
    }
    let text = text.replace("\r\n", "\n");
    if text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(Refusal::InvalidEntry);
    }
    let text = text.trim_start_matches('\n');
    Ok((!text.trim().is_empty()).then(|| text.to_string()))
}

/// The used fact of a figure and year, if the study has one.
fn used_fact<'a>(stored: &'a StoredStudy, figure: &str, year: i32) -> Option<&'a Fact> {
    let period = year.to_string();
    stored
        .facts
        .iter()
        .filter(|f| stored.used.contains(&f.id))
        .find(|f| f.kind == figure && f.period == period)
}

fn yearly(figure: &str, year: i32) -> Result<&'static str, Refusal> {
    let kind = YEARLY_KINDS
        .iter()
        .find(|k| **k == figure)
        .ok_or(Refusal::InvalidEntry)?;
    if !YEARS.contains(&year) {
        return Err(Refusal::InvalidEntry);
    }
    Ok(kind)
}

/// The study after one entry: what the store adds, or `None` when nothing changes.
struct Change {
    target: String,
    judgment: Judgment,
    rationale: Option<String>,
    facts: Vec<Pinned>,
    typed: Option<NewFact>,
    pin_typed: bool,
    /// The judgment whose basis this entry sets.
    judged: Option<&'static str>,
    /// That judgment is now empty.
    cleared: bool,
}

impl Services {
    /// Take the lock of a study (E03-REQ-31): a new editing session and its token.
    pub async fn take_lock(&self, caller: &Caller, id: Uuid) -> Result<LockTaken, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        match self.store.take_lock(id, member, self.clock.now()).await? {
            LockTaking::Taken { token, version } => {
                tracing::info!(study = %id, "an editing session starts");
                Ok(LockTaken { token, version })
            }
            LockTaking::Held { by, since } => Err(Refusal::StudyLocked {
                by,
                since: since.to_string(),
            }),
            LockTaking::UnknownStudy => Err(Refusal::UnknownStudy),
        }
    }

    /// End the caller's editing session (E03-REQ-34).
    pub async fn end_lock(&self, caller: &Caller, id: Uuid, token: Uuid) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        self.stored_study(id).await?;
        if self
            .store
            .end_lock(id, member, token, self.clock.now())
            .await?
        {
            Ok(())
        } else {
            Err(Refusal::NoLock)
        }
    }

    /// Save one confirmed entry as a new revision and give the study recalculated (E03-REQ-35,
    /// E03-REQ-49). Refused without the lock or on an earlier version; nothing changes then. An
    /// entry that changes nothing adds no revision.
    pub async fn enter(
        &self,
        caller: &Caller,
        id: Uuid,
        token: Uuid,
        version: i32,
        entry: &Entry,
    ) -> Result<StudyView, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?;
        let (stored, _) = self.stored_study(id).await?;
        self.holds(&stored, member.id, token, version)?;
        let Some(change) = self.change(&stored, entry)? else {
            return self.study(caller, id).await;
        };
        let mut bases = bases(&stored.revision.basis)?;
        // A cleared judgment is not set: its details are empty again.
        if let (Some(field), true) = (change.judged, change.cleared) {
            bases.remove(field);
        } else if let Some(field) = change.judged {
            bases.insert(
                field.to_string(),
                Basis {
                    author_id: member.id,
                    author: member.name.clone(),
                    at: self.clock.now().to_string(),
                    revision: version + 1,
                    method_version: METHOD_VERSION.to_string(),
                },
            );
        }
        let judgment = serde_json::to_string(&change.judgment)
            .map_err(|e| Refusal::Internal(e.to_string()))?;
        let basis = serde_json::to_string(&bases).map_err(|e| Refusal::Internal(e.to_string()))?;
        let new = NewEntry {
            kind: "entry",
            target: &change.target,
            judgment: &judgment,
            rationale: change.rationale.as_deref(),
            basis: &basis,
            facts: change.facts,
            typed: change.typed,
            pin_typed: change.pin_typed,
            undoes: None,
        };
        self.write(caller, id, member.id, token, version, &new)
            .await
    }

    /// Restore the state before the caller's latest entry of this editing session that is not
    /// undone, as a new revision (E03-REQ-67). A typed price is a fact and stays.
    pub async fn undo(
        &self,
        caller: &Caller,
        id: Uuid,
        token: Uuid,
        version: i32,
    ) -> Result<StudyView, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        let (stored, _) = self.stored_study(id).await?;
        self.holds(&stored, member, token, version)?;
        let session = stored.editor.as_ref().ok_or(Refusal::NoLock)?.session;
        let revisions = self.store.session_revisions(session).await?;
        let undone: Vec<i32> = revisions.iter().filter_map(|r| r.undoes).collect();
        let last = revisions
            .iter()
            .rev()
            .find(|r| {
                r.kind == "entry"
                    && r.target.as_deref() != Some("price")
                    && !undone.contains(&r.number)
            })
            .ok_or(Refusal::NothingToUndo)?;
        let before = self
            .store
            .revision_state(id, last.number - 1)
            .await?
            .ok_or_else(|| Refusal::Internal(format!("study {id} lacks a revision")))?;
        let new = NewEntry {
            kind: "undo",
            target: last.target.as_deref().unwrap_or_default(),
            judgment: &before.judgment,
            rationale: before.rationale.as_deref(),
            basis: &before.basis,
            facts: before.facts,
            typed: None,
            pin_typed: false,
            undoes: Some(last.number),
        };
        self.write(caller, id, member, token, version, &new).await
    }

    /// The details of a judgment (E03-REQ-51): its author, date and method version, and the facts
    /// that the study used when it was set.
    pub async fn judgment_details(
        &self,
        caller: &Caller,
        id: Uuid,
        field: &str,
    ) -> Result<JudgmentDetails, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        if !JUDGMENTS.contains(&field) {
            return Err(Refusal::InvalidEntry);
        }
        let (stored, _) = self.stored_study(id).await?;
        let Some(basis) = bases(&stored.revision.basis)?.remove(field) else {
            return Ok(JudgmentDetails {
                basis: None,
                facts: Vec::new(),
            });
        };
        let state = self
            .store
            .revision_state(id, basis.revision)
            .await?
            .ok_or_else(|| Refusal::Internal(format!("study {id} lacks a revision")))?;
        let mut facts: Vec<Fact> = stored
            .facts
            .iter()
            .filter(|f| state.facts.iter().any(|p| p.fact == f.id))
            .cloned()
            .collect();
        facts.sort_by(|a, b| (&a.kind, &a.period).cmp(&(&b.kind, &b.period)));
        Ok(JudgmentDetails {
            basis: Some(basis),
            facts,
        })
    }

    /// The caller holds the lock with this token and names the latest version: checked before any
    /// work, also for an entry that changes nothing, and again by the store in the write
    /// transaction.
    fn holds(
        &self,
        stored: &StoredStudy,
        member: Uuid,
        token: Uuid,
        version: i32,
    ) -> Result<(), Refusal> {
        match &stored.editor {
            Some(editor) if editor.member == member && editor.token == token => {}
            _ => return Err(Refusal::NoLock),
        }
        if stored.revision.number != version {
            return Err(Refusal::StaleVersion);
        }
        Ok(())
    }

    async fn write(
        &self,
        caller: &Caller,
        id: Uuid,
        member: Uuid,
        token: Uuid,
        version: i32,
        new: &NewEntry<'_>,
    ) -> Result<StudyView, Refusal> {
        match self
            .store
            .add_entry(id, member, token, version, new, self.clock.now())
            .await?
        {
            Written::Saved(_) => self.study(caller, id).await,
            Written::NoLock => Err(Refusal::NoLock),
            Written::Stale(_) => Err(Refusal::StaleVersion),
        }
    }

    /// The study after an entry, or `None` when the entry changes nothing.
    fn change(&self, stored: &StoredStudy, entry: &Entry) -> Result<Option<Change>, Refusal> {
        // Unreadable judgments are refused: an entry never writes them back empty.
        let mut judgment: Judgment = serde_json::from_str(&stored.revision.judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of study {}: {e}", stored.id)))?;
        let mut facts: Vec<Pinned> = stored
            .used
            .iter()
            .map(|id| Pinned {
                fact: *id,
                tag: stored.tags.get(id).cloned(),
            })
            .collect();
        let mut rationale_now = stored.revision.rationale.clone();
        // What the entry adds beside the new state: its target, a typed fact, a judgment's basis.
        let mut typed = None;
        let mut pin_typed = false;
        let mut judged: Option<&'static str> = None;
        let mut cleared = false;
        let target = match entry {
            Entry::Figure {
                figure,
                year,
                value,
            } => {
                let kind = yearly(figure, *year)?;
                let value = optional_number(value.as_deref())?;
                let before = used_fact(stored, kind, *year);
                if before.map(|f| f.value) == value {
                    return Ok(None);
                }
                // A ✓ cell is protected: the member clears the ✓ first, which leaves it to review.
                if before.is_some_and(|f| {
                    stored.tags.get(&f.id).map(String::as_str) == Some("validated")
                }) {
                    return Err(Refusal::CheckedCell);
                }
                if let Some(before) = before {
                    facts.retain(|p| p.fact != before.id);
                }
                let currency = match kind {
                    "high_price" | "low_price" => stored.quote_currency.clone(),
                    _ => stored
                        .statement_currency
                        .clone()
                        .unwrap_or_else(|| stored.quote_currency.clone()),
                };
                typed = value.map(|value| NewFact {
                    kind: kind.to_string(),
                    period: year.to_string(),
                    value,
                    currency,
                });
                pin_typed = value.is_some();
                format!("fact:{kind}:{year}")
            }
            Entry::Check {
                figure,
                year,
                checked,
            } => {
                let kind = yearly(figure, *year)?;
                let fact = used_fact(stored, kind, *year).ok_or(Refusal::InvalidEntry)?;
                // A cleared ✓ is never back to untagged: the cell is to review (E03-REQ-43).
                let tag = if *checked { "validated" } else { "to_review" };
                let pinned = facts
                    .iter_mut()
                    .find(|p| p.fact == fact.id)
                    .ok_or(Refusal::InvalidEntry)?;
                if pinned.tag.as_deref() == Some(tag) {
                    return Ok(None);
                }
                pinned.tag = Some(tag.to_string());
                format!("tag:{kind}:{year}")
            }
            Entry::Judgment { field, value } => {
                let field = DECIMAL_JUDGMENTS
                    .iter()
                    .find(|f| **f == field)
                    .ok_or(Refusal::InvalidEntry)?;
                let value = optional_number(value.as_deref())?.map(Money::from);
                let slot = slot(&mut judgment, field).ok_or(Refusal::InvalidEntry)?;
                if slot.map(Money::as_decimal) == value.map(Money::as_decimal) {
                    return Ok(None);
                }
                *slot = value;
                cleared = value.is_none();
                judged = Some(*field);
                format!("judgment:{field}")
            }
            Entry::Option { letter } => {
                let option = option_of(letter).ok_or(Refusal::InvalidEntry)?;
                if judgment.forecast_low_option == option {
                    return Ok(None);
                }
                judgment.forecast_low_option = option;
                judgment.ai_placed.forecast_low_option = None;
                judged = Some("forecast_low_option");
                "forecast_low_option".to_string()
            }
            Entry::Excluded { year, excluded } => {
                if !YEARS.contains(year) {
                    return Err(Refusal::InvalidEntry);
                }
                if judgment.excluded_years.contains(year) == *excluded {
                    return Ok(None);
                }
                judgment.excluded_years.retain(|y| y != year);
                if *excluded {
                    judgment.excluded_years.push(*year);
                    judgment.excluded_years.sort_unstable();
                }
                judged = Some("excluded_years");
                "excluded_years".to_string()
            }
            Entry::Rationale { text } => {
                let text = rationale(text)?;
                if text == rationale_now {
                    return Ok(None);
                }
                cleared = text.is_none();
                rationale_now = text;
                judged = Some("rationale");
                "rationale".to_string()
            }
            Entry::Price { value } => {
                let value = number(value)?;
                if value <= Decimal::ZERO {
                    return Err(Refusal::InvalidNumber);
                }
                let today = jiff::tz::TimeZone::UTC
                    .to_datetime(self.clock.now())
                    .date()
                    .to_string();
                typed = Some(NewFact {
                    kind: "price".to_string(),
                    period: today,
                    value,
                    currency: stored.quote_currency.clone(),
                });
                "price".to_string()
            }
        };
        Ok(Some(Change {
            target,
            judgment,
            rationale: rationale_now,
            facts,
            typed,
            pin_typed,
            judged,
            cleared,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_digits_with_an_optional_point() {
        for good in [
            "12.5",
            "-3",
            "0.000001",
            " 7 ",
            "123456789012345.1234567890",
        ] {
            assert!(number(good).is_ok(), "{good}");
        }
        for bad in [
            "", "12,5", "1'234", "1e3", "12.", ".5", "--1", "+1", "1 2", "NaN", "0x10",
        ] {
            assert!(matches!(number(bad), Err(Refusal::InvalidNumber)), "{bad}");
        }
        assert_eq!(number("12.50").unwrap(), Decimal::new(125, 1));
    }

    #[test]
    fn a_rationale_keeps_its_lines_and_refuses_other_controls() {
        assert_eq!(rationale("  \n").unwrap(), None);
        assert_eq!(
            rationale("Strong brand.\nSteady margins.  ")
                .unwrap()
                .as_deref(),
            Some("Strong brand.\nSteady margins.")
        );
        assert!(matches!(rationale("a\u{7}b"), Err(Refusal::InvalidEntry)));
        assert_eq!(rationale("a\r\nb").unwrap().as_deref(), Some("a\nb"));
        let long = "x".repeat(RATIONALE_MAX + 1);
        assert!(matches!(
            rationale(&long),
            Err(Refusal::RationaleTooLong { .. })
        ));
    }
}
