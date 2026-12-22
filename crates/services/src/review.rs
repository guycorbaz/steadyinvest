//! The review of new data (E04-REQ-72 to 83): the lock holder applies or declines each waiting
//! value, then confirms or changes each judgment that the verdict uses. Every step is an entry, one
//! revision with its author and time (AD-8, AD-9); the review itself is never written: it is read
//! from the revisions that are not undone.
//!
//! While a review is unfinished, the confirmed result stays on the facts accepted before it
//! (E04-REQ-77): each fact applied in it, still in use, gives way to the one it replaced. A run
//! changes nothing of it (INV-1): only a member's entry opens, moves or ends a review.

use crate::rescale::{SplitStep, held_through};
use std::collections::HashSet;
use steadyinvest_contract::{ForecastLowOption, Judgment};
use steadyinvest_store::{Pinned, ReviewRecord, StoredStudy};
use uuid::Uuid;

/// Where a study stands in the review of new data.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Review {
    /// The revision whose apply or decline opened the unfinished review; `None` when no review is
    /// unfinished (E04-REQ-80).
    pub start: Option<i32>,
    /// The judgments that the verdict uses and that await "Confirm" or "Change", in the order of
    /// the form (E04-REQ-76).
    pub awaiting: Vec<&'static str>,
    /// Those already confirmed or changed in the review.
    pub done: Vec<&'static str>,
}

impl Review {
    /// From the first applied or declined line until each judgment is confirmed or changed.
    pub fn unfinished(&self) -> bool {
        self.start.is_some()
    }
}

/// PURE (E04-REQ-76): the judgments that the verdict uses, in the order of the form. The high and
/// low P/E and the low EPS always; the high EPS when a member typed it, otherwise the EPS growth
/// that gives it and the years left out of its line; the forecast-low option, and the input of the
/// option chosen. The sales growth and the rationale are no inputs of the verdict.
pub fn used_judgments(judgment: &Judgment) -> Vec<&'static str> {
    let typed_high = judgment.estimated_high_eps.is_some();
    let mut used = vec!["judged_avg_high_pe", "judged_avg_low_pe"];
    if typed_high {
        used.push("estimated_high_eps");
    }
    used.push("estimated_low_eps");
    if !typed_high {
        used.push("projected_eps_growth_pct");
    }
    match judgment.forecast_low_option {
        ForecastLowOption::RecentSevereLow => used.push("recent_severe_low"),
        ForecastLowOption::DividendSupported => used.push("present_full_year_dividend"),
        ForecastLowOption::AvgLowPeTimesEps | ForecastLowOption::AvgLowPriceLast5y => {}
    }
    used.push("forecast_low_option");
    if !typed_high {
        used.push("excluded_years");
        // A start the member chose (lead decision 2026-12-22): new figures move it most. The
        // default, the trailing twelve months, follows the new figures by itself.
        if judgment.projection_start != steadyinvest_contract::ProjectionStart::TrailingTwelveMonths
        {
            used.push("projection_start");
        }
    }
    used
}

/// The revisions that an undo took back: they count no more.
pub(crate) fn undone(record: &ReviewRecord) -> HashSet<i32> {
    record
        .revisions
        .iter()
        .filter(|r| r.kind == "undo")
        .filter_map(|r| r.undoes)
        .collect()
}

/// The fact revisions that a member declined for the study, in revisions not undone (E04-REQ-75).
pub(crate) fn declined(record: &ReviewRecord) -> HashSet<Uuid> {
    let undone = undone(record);
    record
        .decisions
        .iter()
        .filter(|d| !d.decision.applied && !undone.contains(&d.number))
        .map(|d| d.decision.fact)
        .collect()
}

/// The judgment that an entry confirms or changes, by its target.
fn judged(target: &str) -> Option<&str> {
    match target.split_once(':') {
        Some(("confirm" | "judgment" | "accept", field)) => Some(field),
        None if matches!(
            target,
            "forecast_low_option" | "excluded_years" | "projection_start"
        ) =>
        {
            Some(target)
        }
        _ => None,
    }
}

/// PURE (E04-REQ-76 to 80): the review of a study from its revisions, oldest first. Only entries
/// that are not undone count. An applied or declined line opens a review, or starts its count again
/// when one is open: a judgment confirmed before a later line is confirmed again. A confirmed or
/// changed judgment is done; the review ends at the first revision where every judgment that its
/// own judgments use is done. An unreadable revision is an error, never an ended review.
pub fn walk(record: &ReviewRecord) -> Result<Review, String> {
    let undone = undone(record);
    let mut start = None;
    let mut done: Vec<&'static str> = Vec::new();
    let mut used = Vec::new();
    for revision in &record.revisions {
        if revision.kind != "entry" || undone.contains(&revision.number) {
            continue;
        }
        let target = revision.target.as_deref().unwrap_or_default();
        if target.starts_with("apply:") || target.starts_with("decline:") {
            start = start.or(Some(revision.number));
            done.clear();
        }
        if start.is_none() {
            continue;
        }
        let judgment: Judgment = serde_json::from_str(&revision.judgment)
            .map_err(|e| format!("judgments of revision {}: {e}", revision.number))?;
        used = used_judgments(&judgment);
        if let Some(field) = judged(target)
            && let Some(field) = used.iter().find(|u| **u == field)
            && !done.contains(field)
        {
            done.push(field);
        }
        if used.iter().all(|u| done.contains(u)) {
            start = None;
            done.clear();
        }
    }
    if start.is_none() {
        return Ok(Review::default());
    }
    let awaiting = used.iter().copied().filter(|u| !done.contains(u)).collect();
    // In the order of the form, as the judgments the verdict uses now.
    done.retain(|d| used.contains(d));
    done.sort_by_key(|d| used.iter().position(|u| u == d));
    Ok(Review {
        start,
        awaiting,
        done,
    })
}

/// PURE (E04-REQ-77): the study as the confirmed result reads it while a review is unfinished.
/// Each figure whose fact in use was applied in the review goes back to the fact and the tag that
/// it had when the review started (`before`, the pins of the revision before it), whatever the
/// order and the number of applies; a new year leaves. A figure typed or a cell checked meanwhile
/// stays as it is.
///
/// A split confirmed during the review (story 8) moved the study to new shares: a fact that its
/// revision put in place of an applied one stands for that one, and each figure held goes on the
/// new shares too, by the fact that the split revision put in place of its start pin, or else by
/// its value rescaled (`steps`, the split revisions after the start, in order). Figures are matched
/// by kind and period. `None` when a rescaled value does not fit.
pub(crate) fn held(
    stored: &StoredStudy,
    record: &ReviewRecord,
    start: i32,
    before: &[Pinned],
    steps: &[&SplitStep],
) -> Option<StoredStudy> {
    let undone = undone(record);
    let mut applied: HashSet<Uuid> = record
        .decisions
        .iter()
        .filter(|l| l.decision.applied && l.number >= start && !undone.contains(&l.number))
        .map(|l| l.decision.fact)
        .collect();
    for step in steps {
        for (old, new) in &step.swaps {
            if applied.contains(old) {
                applied.insert(*new);
            }
        }
    }
    let figure = |id: &Uuid| {
        stored
            .facts
            .iter()
            .find(|f| f.id == *id)
            .map(|f| (f.kind.clone(), f.period.clone()))
    };
    let mut held = stored.clone();
    let mut restored = Vec::new();
    for current in stored.used.iter().filter(|f| applied.contains(f)) {
        let Some(this) = figure(current) else {
            continue;
        };
        held.used.retain(|f| f != current);
        held.tags.remove(current);
        if let Some(pin) = before
            .iter()
            .find(|p| figure(&p.fact).as_ref() == Some(&this))
        {
            held.used.push(pin.fact);
            match &pin.tag {
                Some(tag) => held.tags.insert(pin.fact, tag.clone()),
                None => held.tags.remove(&pin.fact),
            };
            restored.push(pin.fact);
        }
    }
    held_through(&mut held, &restored, steps)?;
    Some(held)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use steadyinvest_store::ReviewRevision;

    fn judgment(high: Option<&str>, option: &str) -> String {
        let high = high.map_or("null".to_string(), |h| format!("\"{h}\""));
        format!(
            r#"{{"estimated_high_eps":{high},"estimated_low_eps":"2","projected_sales_growth_pct":null,
            "projected_eps_growth_pct":"7","judged_avg_high_pe":"20","judged_avg_low_pe":"12",
            "forecast_low_option":"{option}","recent_severe_low":"40",
            "present_full_year_dividend":null,"ai_placed":{{}},"excluded_years":[]}}"#
        )
    }

    fn revision(number: i32, kind: &str, target: &str, undoes: Option<i32>) -> ReviewRevision {
        ReviewRevision {
            number,
            kind: kind.to_string(),
            target: Some(target.to_string()),
            undoes,
            judgment: judgment(None, "avg_low_pe_times_eps"),
        }
    }

    fn record(revisions: Vec<ReviewRevision>) -> ReviewRecord {
        ReviewRecord {
            revisions,
            decisions: Vec::new(),
        }
    }

    const EACH: [&str; 6] = [
        "judged_avg_high_pe",
        "judged_avg_low_pe",
        "estimated_low_eps",
        "projected_eps_growth_pct",
        "forecast_low_option",
        "excluded_years",
    ];

    #[test]
    fn the_judgments_of_the_verdict_follow_the_high_estimate_and_the_option() {
        let parsed =
            |high, option| -> Judgment { serde_json::from_str(&judgment(high, option)).unwrap() };
        assert_eq!(used_judgments(&parsed(None, "avg_low_pe_times_eps")), EACH);
        assert_eq!(
            used_judgments(&parsed(Some("5"), "recent_severe_low")),
            [
                "judged_avg_high_pe",
                "judged_avg_low_pe",
                "estimated_high_eps",
                "estimated_low_eps",
                "recent_severe_low",
                "forecast_low_option",
            ]
        );
    }

    /// Lead decision 2026-12-22 — a start the member chose is re-confirmed with a derived high
    /// EPS; the default start and a typed high EPS ask nothing.
    #[test]
    fn a_chosen_start_joins_the_judgments_of_the_verdict() {
        let with = |high: Option<&str>, start: &str| -> Judgment {
            let mut j: Value =
                serde_json::from_str(&judgment(high, "avg_low_pe_times_eps")).unwrap();
            j["projection_start"] = Value::from(start);
            serde_json::from_value(j).unwrap()
        };
        let mut chosen = EACH.to_vec();
        chosen.push("projection_start");
        assert_eq!(used_judgments(&with(None, "latest_fiscal_year")), chosen);
        assert_eq!(used_judgments(&with(None, "trend_line")), chosen);
        assert_eq!(used_judgments(&with(None, "trailing_twelve_months")), EACH);
        assert!(!used_judgments(&with(Some("5"), "trend_line")).contains(&"projection_start"));
    }

    #[test]
    fn a_review_opens_with_a_line_and_ends_with_the_last_judgment() {
        let mut revisions = vec![
            revision(1, "created", "", None),
            revision(2, "entry", "judgment:judged_avg_high_pe", None),
        ];
        assert!(
            !walk(&record(revisions.clone())).unwrap().unfinished(),
            "no line"
        );
        revisions.push(revision(3, "entry", "apply:sales:2026", None));
        revisions.push(revision(4, "entry", "confirm:judged_avg_high_pe", None));
        // Changed: a typed value counts as much as a confirmation.
        revisions.push(revision(5, "entry", "judgment:judged_avg_low_pe", None));
        let review = walk(&record(revisions.clone())).unwrap();
        assert_eq!(review.start, Some(3));
        assert_eq!(review.done, ["judged_avg_high_pe", "judged_avg_low_pe"]);
        assert_eq!(review.awaiting, EACH[2..]);
        // A line declined later starts the count again.
        revisions.push(revision(6, "entry", "decline:eps:2024", None));
        let review = walk(&record(revisions.clone())).unwrap();
        assert_eq!((review.start, review.awaiting.len()), (Some(3), 6));
        for (n, field) in (7..).zip(EACH) {
            revisions.push(revision(n, "entry", &format!("confirm:{field}"), None));
        }
        assert_eq!(walk(&record(revisions.clone())).unwrap(), Review::default());
        // The undo of the last confirmation opens the review again; the confirmation of the sales
        // growth, which the verdict does not use, ends nothing.
        revisions.push(revision(13, "undo", "confirm:excluded_years", Some(12)));
        revisions.push(revision(
            14,
            "entry",
            "confirm:projected_sales_growth_pct",
            None,
        ));
        let review = walk(&record(revisions)).unwrap();
        assert_eq!(
            (review.start, review.awaiting),
            (Some(3), vec!["excluded_years"])
        );
    }

    #[test]
    fn an_undone_line_opens_nothing_and_an_ended_review_stays_ended() {
        let revisions = vec![
            revision(1, "created", "", None),
            revision(2, "entry", "apply:sales:2026", None),
            revision(3, "undo", "apply:sales:2026", Some(2)),
        ];
        assert!(!walk(&record(revisions)).unwrap().unfinished());
        // A judgment that the verdict comes to use after the review ended (another option) opens
        // nothing: each revision is read with its own judgments.
        let mut revisions = vec![revision(1, "entry", "apply:sales:2026", None)];
        for (n, field) in (2..).zip(EACH) {
            revisions.push(revision(n, "entry", &format!("confirm:{field}"), None));
        }
        let mut option = revision(9, "entry", "forecast_low_option", None);
        option.judgment = judgment(None, "recent_severe_low");
        revisions.push(option);
        assert!(!walk(&record(revisions)).unwrap().unfinished());
    }
}
