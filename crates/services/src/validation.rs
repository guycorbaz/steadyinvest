//! Validation of a study (E03-REQ-91 to 105): what blocks it, the validation itself, and the
//! state of a study against its latest validation.
//!
//! The blockers come from the open gates of the engine's own frame, so that a refusal names what
//! the verdict bar shows. A validation is a revision of kind `validation`, written under the lock
//! and on the version the member saw (AD-8), that keeps the Full verdict with its figures rounded
//! to 6 decimals (E03-REQ-99). Nothing is ever changed: a later validation is a later revision
//! (INV-4).

use crate::rescale::{SplitStep, facts_through, judgment_through, verdict_through};
use crate::studies::StudyView;
use crate::{Caller, Permission, Refusal, Services};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use steadyinvest_contract::{ForecastLowOption, FrozenVerdict, Judgment};
use steadyinvest_core::verdict::{GateState, GatedInput};
use steadyinvest_store::{NewEntry, Pinned, TYPED, Validation, YEARLY_KINDS};
use uuid::Uuid;

/// Draft, validated, or changed since its validation (E03-REQ-101).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudyState {
    /// Never validated.
    Draft,
    /// Unchanged since its latest validation.
    Validated,
    /// A judgment or an accepted fact changed since (E03-REQ-102).
    Changed,
}

impl StudyState {
    pub fn of(validation: Option<&ValidationView>) -> Self {
        match validation {
            None => StudyState::Draft,
            Some(v) if v.changed => StudyState::Changed,
            Some(_) => StudyState::Validated,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            StudyState::Draft => "draft",
            StudyState::Validated => "validated",
            StudyState::Changed => "changed",
        }
    }
}

/// The latest validation of a study, as its readers see it.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationView {
    /// The revision that holds it.
    pub number: i32,
    /// The validator (E03-REQ-98).
    pub by: String,
    pub at: jiff::Timestamp,
    /// The verdict kept then, figures rounded to 6 decimals.
    pub verdict: FrozenVerdict,
    /// A judgment or an accepted fact changed since (E03-REQ-102).
    pub changed: bool,
    /// Its reading under a later method, whose verdict is `verdict` (E01-REQ-36 to 41).
    pub rereading: Option<RereadingView>,
}

/// A validation read again under a later method (E01-REQ-36 to 41): the verdict kept at the
/// validation, on the shares of now, beside the one in force.
#[derive(Debug, Clone, PartialEq)]
pub struct RereadingView {
    /// What a confirmation names (E01-REQ-41).
    pub id: Uuid,
    pub method_version: String,
    pub at: jiff::Timestamp,
    /// The verdict kept at the validation, through the splits confirmed since.
    pub kept: FrozenVerdict,
    /// The forecast range moved (E01-REQ-40).
    pub range_moved: bool,
    /// The member who confirmed the moved range, and when (E01-REQ-41).
    pub confirmed: Option<(String, jiff::Timestamp)>,
}

impl RereadingView {
    /// The range moved and no member confirmed it yet: the study is to review (E01-REQ-40).
    pub fn to_review(&self) -> bool {
        self.range_moved && self.confirmed.is_none()
    }
}

impl ValidationView {
    /// Read again under a later method, its range moved and not confirmed yet (E01-REQ-40).
    pub fn to_review(&self) -> bool {
        self.rereading
            .as_ref()
            .is_some_and(RereadingView::to_review)
    }
}

impl ValidationView {
    /// The validation against the present state of the study, its judgments as JSON.
    pub(crate) fn of(
        validation: &Validation,
        judgment: &str,
        rationale: Option<&String>,
        facts: impl Iterator<Item = Uuid>,
        steps: &[&SplitStep],
    ) -> Result<Self, Refusal> {
        let judgment: Judgment = serde_json::from_str(judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of a study: {e}")))?;
        Self::of_judgment(validation, &judgment, rationale, facts, steps)
    }

    /// The validation against the present state of the study (E03-REQ-102): its judgments (by
    /// value), its rationale and the fact revisions it uses. Tags, the price and the trailing EPS
    /// do not count: they follow the market or the checks, not the judgments.
    ///
    /// A split confirmed since the validation is no change (E04-REQ-97): the validation is read on
    /// the new shares through each split revision after it (`steps`, oldest first), its per-share
    /// judgments and kept figures rescaled as that revision rescaled them, and each fact that it
    /// replaced read as the one that took its place. Its band is the band on the new shares
    /// (E04-REQ-98).
    pub(crate) fn of_judgment(
        validation: &Validation,
        judgment: &Judgment,
        rationale: Option<&String>,
        facts: impl Iterator<Item = Uuid>,
        steps: &[&SplitStep],
    ) -> Result<Self, Refusal> {
        let since: Vec<&SplitStep> = steps
            .iter()
            .copied()
            .filter(|s| s.number > validation.number)
            .collect();
        let too_large = || Refusal::Internal("a validated figure does not fit".to_string());
        let validated: Judgment = serde_json::from_str(&validation.judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of a validation: {e}")))?;
        let validated = judgment_through(&validated, &since).ok_or_else(too_large)?;
        let read = |json: &str| -> Result<FrozenVerdict, Refusal> {
            let verdict: FrozenVerdict = serde_json::from_str(json)
                .map_err(|e| Refusal::Internal(format!("verdict of a validation: {e}")))?;
            verdict_through(&verdict, &since).ok_or_else(too_large)
        };
        // E01-REQ-39 — the verdict in force: that of its reading under a later method, if any.
        let verdict = read(validation.verdict_in_force())?;
        let rereading = match &validation.rereading {
            Some(r) => Some(RereadingView {
                id: r.id,
                method_version: r.method_version.clone(),
                at: r.at,
                kept: read(&validation.verdict)?,
                range_moved: r.range_moved,
                confirmed: r.confirmed.clone(),
            }),
            None => None,
        };
        let now: BTreeSet<Uuid> = facts.collect();
        let then: BTreeSet<Uuid> = facts_through(validation.facts.iter().copied(), &since)
            .into_iter()
            .collect();
        let changed =
            *judgment != validated || rationale != validation.rationale.as_ref() || now != then;
        Ok(ValidationView {
            number: validation.number,
            by: validation.author.clone(),
            at: validation.at,
            verdict,
            changed,
            rereading,
        })
    }
}

/// One thing that blocks a validation (E03-REQ-91, 93 to 96), with the place it leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocker {
    /// A split of the security awaits a member (E04-REQ-31): its new and old shares.
    WaitingSplit {
        date: String,
        new: String,
        old: String,
    },
    /// A review of new data is unfinished (E04-REQ-81): "Review of new data".
    Review,
    /// A figure of the window that a plausibility check flags, not checked yet (E03-REQ-131).
    Suspicious { figure: &'static str, year: i32 },
    /// A figure that the verdict uses, "to review".
    ToReview { figure: &'static str, year: i32 },
    /// A figure that the verdict uses, missing.
    Missing { figure: &'static str, year: i32 },
    /// The verdict uses a value that the engine proposes, not a member (AD-6).
    Proposed { field: &'static str },
    /// A judgment that the verdict uses is empty.
    EmptyJudgment { field: &'static str },
    /// The rationale is empty.
    Rationale,
    /// The price is older than 7 days: refresh it or type it (E03-REQ-96).
    StalePrice,
    /// There is no price.
    MissingPrice,
    /// Fewer than 5 complete years: the engine never gives a full verdict.
    FewYears,
    /// A figure typed in another currency than the study's: typed again, it takes the study's.
    Currency {
        figure: &'static str,
        year: i32,
        currency: String,
    },
    /// The figures of the study do not calculate together.
    NoFigures,
    /// Nothing blocks by the gates, yet the engine gives no Full verdict: the page reads the
    /// study again.
    NotFull,
    /// Validated, and nothing changed since: a second validation would say nothing new.
    AlreadyValidated,
}

impl Blocker {
    /// The code of what blocks.
    pub fn kind(&self) -> &'static str {
        match self {
            Blocker::WaitingSplit { .. } => "waiting_split",
            Blocker::Review => "review",
            Blocker::Suspicious { .. } => "suspicious",
            Blocker::ToReview { .. } => "to_review",
            Blocker::Missing { .. } => "missing",
            Blocker::Proposed { .. } => "proposed",
            Blocker::EmptyJudgment { .. } => "empty_judgment",
            Blocker::Rationale => "rationale",
            Blocker::StalePrice => "stale_price",
            Blocker::MissingPrice => "missing_price",
            Blocker::FewYears => "few_years",
            Blocker::Currency { .. } => "currency",
            Blocker::NoFigures => "no_figures",
            Blocker::NotFull => "not_full",
            Blocker::AlreadyValidated => "already_validated",
        }
    }

    /// A code and the values of its place; the page writes the sentence (AD-16).
    pub fn json(&self) -> Value {
        let mut value = match self {
            Blocker::WaitingSplit { date, new, old } => {
                json!({ "date": date, "new_shares": new, "old_shares": old })
            }
            Blocker::Suspicious { figure, year }
            | Blocker::ToReview { figure, year }
            | Blocker::Missing { figure, year } => json!({ "figure": figure, "year": year }),
            Blocker::Proposed { field } | Blocker::EmptyJudgment { field } => {
                json!({ "field": field })
            }
            Blocker::Currency {
                figure,
                year,
                currency,
            } => json!({ "figure": figure, "year": year, "currency": currency }),
            _ => json!({}),
        };
        value["kind"] = json!(self.kind());
        value
    }
}

/// What blocks the validation of a study as it stands (E03-REQ-91), in the order of the form: a
/// waiting split, an unfinished review of new data, whatever else there is to say, the figures,
/// the judgments, the rationale, the price. Empty when it can be validated.
pub fn blockers(view: &StudyView) -> Vec<Blocker> {
    let mut out: Vec<Blocker> = view
        .open_splits
        .iter()
        .filter(|w| w.suspends())
        .map(|w| {
            let (new, old) = crate::splits::shares(&w.split);
            Blocker::WaitingSplit {
                date: w.split.date.to_string(),
                new,
                old,
            }
        })
        .collect();
    // E04-REQ-81 — an unfinished review blocks; data that wait without a review do not (epic
    // Notes).
    if view.review.unfinished() {
        out.push(Blocker::Review);
    }
    // Unchanged since its latest validation: nothing new to validate.
    if view.state() == StudyState::Validated {
        out.push(Blocker::AlreadyValidated);
        return out;
    }
    let Some(integrity) = &view.integrity else {
        out.push(Blocker::NoFigures);
        return out;
    };
    let cell = |year: i32, figure: &str| {
        view.years
            .iter()
            .find(|y| y.year == year)
            .and_then(|y| y.cells.iter().find(|(k, _)| *k == figure))
            .and_then(|(_, c)| c.as_ref())
    };
    let mut price = None;
    for gate in &view.open_gates {
        let blocker = match gate.input {
            GatedInput::YearField { year, field } => {
                let Some(figure) = YEARLY_KINDS.iter().copied().find(|k| *k == field) else {
                    continue;
                };
                match cell(year, figure) {
                    None => Blocker::Missing { figure, year },
                    Some(_) if gate.state == GateState::Missing => {
                        Blocker::Missing { figure, year }
                    }
                    Some(c) if c.tag.as_deref() == Some("to_review") => {
                        Blocker::ToReview { figure, year }
                    }
                    // Untagged and flagged: said below, with every suspicious figure.
                    Some(_) => continue,
                }
            }
            GatedInput::JudgmentInput {
                name: "current_price",
            } => {
                // Said after the judgments and the rationale, as on the form.
                price = Some(if gate.state == GateState::Missing {
                    Blocker::MissingPrice
                } else {
                    Blocker::StalePrice
                });
                continue;
            }
            GatedInput::JudgmentInput { name } if gate.state == GateState::Proposed => {
                Blocker::Proposed { field: name }
            }
            GatedInput::JudgmentInput { name } => Blocker::EmptyJudgment { field: name },
        };
        out.push(blocker);
    }
    // E03-REQ-131 — every figure of the window that a check flags and that no member checked,
    // whether the verdict uses it or not: the table, the chart and the PDF show it. One « to
    // review » blocks as before, from the gates above, and is not said twice.
    let mut figures: Vec<Blocker> = Vec::new();
    for flag in &view.flags {
        match cell(flag.year, flag.figure) {
            Some(c) if c.tag.as_deref() == Some("validated") => {}
            Some(c) if c.tag.as_deref() == Some("to_review") => {}
            _ => figures.push(Blocker::Suspicious {
                figure: flag.figure,
                year: flag.year,
            }),
        }
    }
    out.extend(figures);
    // The input of the chosen forecast low is a judgment the verdict uses (E03-REQ-46).
    let j = &view.judgment;
    match j.forecast_low_option {
        ForecastLowOption::RecentSevereLow if j.recent_severe_low.is_none() => {
            out.push(Blocker::EmptyJudgment {
                field: "recent_severe_low",
            });
        }
        ForecastLowOption::DividendSupported if j.present_full_year_dividend.is_none() => {
            out.push(Blocker::EmptyJudgment {
                field: "present_full_year_dividend",
            });
        }
        _ => {}
    }
    if view.stored.revision.rationale.is_none() {
        out.push(Blocker::Rationale);
    }
    out.extend(price);
    if integrity.reasons.contains(&"low_confidence") {
        out.push(Blocker::FewYears);
    }
    // A figure typed before a fetch brought another currency (deferred work of story 3.3): the
    // member types it again, in the study's currency.
    for year in &view.years {
        for (figure, c) in &year.cells {
            let Some(c) = c else { continue };
            let expected = match *figure {
                "high_price" | "low_price" => &view.stored.quote_currency,
                _ => view
                    .stored
                    .statement_currency
                    .as_ref()
                    .unwrap_or(&view.stored.quote_currency),
            };
            if c.fact.provider == TYPED && &c.fact.currency != expected {
                out.push(Blocker::Currency {
                    figure,
                    year: year.year,
                    currency: c.fact.currency.clone(),
                });
            }
        }
    }
    let mut seen = Vec::new();
    out.retain(|b| {
        let new = !seen.contains(b);
        if new {
            seen.push(b.clone());
        }
        new
    });
    out
}

impl Services {
    /// The forecast band of the last validation of a study, on the shares of now: rescaled by each
    /// split confirmed since (E04-REQ-98, INV-10). `None` for a study never validated, or whose
    /// validation kept no band. The zone alerts read it (epic-warnings-and-reviews).
    pub async fn validated_band(
        &self,
        caller: &Caller,
        id: Uuid,
    ) -> Result<Option<steadyinvest_contract::FrozenZoneBounds>, Refusal> {
        let view = self.study(caller, id).await?;
        Ok(view.validation.and_then(|v| v.verdict.zones))
    }

    /// Validate a study (E03-REQ-98): refused without the lock or on an earlier version
    /// (E03-REQ-97), and with every blocker while one remains (E03-REQ-93 to 96); otherwise a new
    /// revision that keeps the Full verdict, figures rounded to 6 decimals, with the validator
    /// and the date. Gives the study as it is then.
    pub async fn validate(
        &self,
        caller: &Caller,
        id: Uuid,
        token: Uuid,
        version: i32,
    ) -> Result<StudyView, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?;
        let (stored, typed_currency) = self.stored_study(id).await?;
        self.holds(&stored, member.id, token, version)?;
        let judgment: Judgment = serde_json::from_str(&stored.revision.judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of study {id}: {e}")))?;
        let view = self
            .view(member, stored, judgment.clone(), typed_currency)
            .await?;
        let blockers = blockers(&view);
        if !blockers.is_empty() {
            return Err(Refusal::ValidationBlocked(blockers));
        }
        let now = self.clock.now();
        let verdict = crate::studies::freeze(
            &view.stored,
            &judgment,
            &view.years,
            view.price.as_ref(),
            view.trailing_eps.as_ref(),
            view.price_stale,
            now,
        )
        .ok_or_else(|| {
            tracing::warn!(study = %id, "nothing blocks, yet the verdict is not full");
            Refusal::ValidationBlocked(vec![Blocker::NotFull])
        })?;
        let verdict =
            serde_json::to_string(&verdict).map_err(|e| Refusal::Internal(e.to_string()))?;
        let stored = &view.stored;
        // The state of the revision before, unchanged: a validation changes no judgment (INV-1).
        let facts = stored
            .used
            .iter()
            .map(|fact| Pinned {
                fact: *fact,
                tag: stored.tags.get(fact).cloned(),
            })
            .collect();
        let new = NewEntry {
            kind: "validation",
            target: "validation",
            judgment: &stored.revision.judgment,
            rationale: stored.revision.rationale.as_deref(),
            basis: &stored.revision.basis,
            facts,
            typed: None,
            pin_typed: false,
            undoes: None,
            validation: Some(&verdict),
            decision: None,
            proposal: None,
        };
        let validated = self
            .write(caller, id, member.id, token, version, &new)
            .await?;
        tracing::info!(study = %id, "a study is validated");
        Ok(validated)
    }
}
