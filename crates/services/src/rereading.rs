//! The validations read again under the current method (E01-REQ-36 to 45, owner decision Q-C of
//! 2026-12-23: « on migre les études afin que toutes soient cohérentes »).
//!
//! Once, at the start of the server, after the migrations of the database and the backup before an
//! update, and before it answers anybody, the latest validation of each study that was made under an
//! earlier method is read again under the current one: its own judgments, the facts it pinned, the
//! price and the trailing EPS of its moment, through the engine of today. The verdict it gives is a
//! record of its own beside the validation, which stays as it was (INV-4) and in the history. When
//! the forecast range moves, the study is to review until a member confirms it; when it does not,
//! the history says « unchanged ».
//!
//! The start of the EPS projection: a validation that recorded one (from `ssg-1.7.0`) keeps it, the
//! member's choice or the default of its moment, so that new data never moves a validated range
//! (E01-REQ-27); one that recorded none (before `ssg-1.7.0`, the trend line was the rule) starts
//! from the current default, the trailing twelve months of its moment, with their fallbacks.

use crate::studies::{currencies, freeze, years};
use crate::{Caller, Permission, Refusal, Services, StudyView};
use steadyinvest_contract::{FrozenVerdict, FrozenZoneBounds, Judgment};
use steadyinvest_store::{NewRereading, ToReread};
use uuid::Uuid;

/// What a start of the server did with the validations made under an earlier method.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rereadings {
    /// Read again, their range unchanged.
    pub unchanged: usize,
    /// Read again, their range moved: to review.
    pub moved: usize,
    /// Not read again: the engine gave no full verdict of their moment, or another start recorded
    /// them first. The next start tries again.
    pub skipped: usize,
}

/// PURE (E01-REQ-40): whether two forecast ranges differ, compared by value (6 decimals as kept).
pub fn range_moved(kept: Option<&FrozenZoneBounds>, now: Option<&FrozenZoneBounds>) -> bool {
    match (kept, now) {
        (None, None) => false,
        (Some(a), Some(b)) => {
            let pairs = [
                (&a.forecast_low, &b.forecast_low),
                (&a.low_zone_top, &b.low_zone_top),
                (&a.middle_zone_top, &b.middle_zone_top),
                (&a.forecast_high, &b.forecast_high),
            ];
            pairs.iter().any(|(x, y)| x.as_decimal() != y.as_decimal())
        }
        _ => true,
    }
}

/// PURE (E01-REQ-40): the parts of a verdict, beside its forecast range, that a reading changes,
/// as keys: `quality` (quality-value candidate), `zone` (zone of the price), `ratio`,
/// `relative_value`, `low_zone`, `appreciation` (the four criteria), `total_return`.
pub fn other_changes(kept: &FrozenVerdict, now: &FrozenVerdict) -> Vec<&'static str> {
    let value = |m: &Option<steadyinvest_contract::Money>| m.as_ref().map(|m| m.as_decimal());
    let changed = [
        (
            "quality",
            kept.quality_value_candidate != now.quality_value_candidate,
        ),
        // The zone of the price follows a moved range: said by its bounds already.
        (
            "zone",
            kept.present_zone != now.present_zone
                && !range_moved(kept.zones.as_ref(), now.zones.as_ref()),
        ),
        (
            "ratio",
            kept.ud_at_or_above_target != now.ud_at_or_above_target,
        ),
        (
            "relative_value",
            kept.relative_value_below_ceiling != now.relative_value_below_ceiling,
        ),
        (
            "low_zone",
            kept.present_price_in_low_zone != now.present_price_in_low_zone,
        ),
        (
            "appreciation",
            kept.appreciation_at_or_above_double != now.appreciation_at_or_above_double,
        ),
        (
            "total_return",
            value(&kept.total_return_pct) != value(&now.total_return_pct)
                || value(&kept.appreciation_only_pct) != value(&now.appreciation_only_pct),
        ),
    ];
    changed
        .into_iter()
        .filter_map(|(key, changed)| changed.then_some(key))
        .collect()
}

/// What one reading did.
enum Read {
    /// Recorded: whether the range moved.
    Recorded(bool),
    /// Nothing to record: the study is gone, or another start recorded it first.
    Gone,
    /// No verdict under the method, and why.
    Skipped(&'static str),
}

impl Services {
    /// Whether a validation waits to be read again under the current method.
    pub(crate) async fn validations_wait_rereading(&self) -> Result<bool, Refusal> {
        let method = steadyinvest_core::METHOD_VERSION;
        let waiting = self.store.validations_to_reread(method).await?;
        Ok(waiting.iter().any(|to| {
            to.method_version
                .as_deref()
                .is_none_or(|v| older(v, method))
        }))
    }

    /// Read every validation made under an earlier method again under the current one
    /// (E01-REQ-36 to 42). The server calls it once at its start; no member, job or agent can ask
    /// for it. A validation read under the current method already is left as it is, so a second
    /// start reads nothing twice.
    pub async fn reread_validations(&self) -> Result<Rereadings, Refusal> {
        let method = steadyinvest_core::METHOD_VERSION;
        let mut done = Rereadings::default();
        for to in self.store.validations_to_reread(method).await? {
            // A validation of a later method than this server's (after going back to an earlier
            // version) is not read down to this one.
            if !to
                .method_version
                .as_deref()
                .is_none_or(|v| older(v, method))
            {
                continue;
            }
            let skipped = match self.reread(&to, method).await {
                Ok(Read::Recorded(true)) => {
                    done.moved += 1;
                    continue;
                }
                Ok(Read::Recorded(false)) => {
                    done.unchanged += 1;
                    continue;
                }
                Ok(Read::Gone) => {
                    done.skipped += 1;
                    continue;
                }
                Ok(Read::Skipped(reason)) => reason,
                // Its own figures do not read: recorded as such, not tried again.
                Err(Refusal::Internal(e)) => {
                    tracing::error!(study = %to.study, error = %e, "a validation is not read again");
                    "unreadable"
                }
                // Another failure (the database): one study that does not read again stops
                // neither the others nor the start, and the next start tries again.
                Err(e) => {
                    tracing::error!(study = %to.study, error = %e, "a validation is not read again");
                    done.skipped += 1;
                    continue;
                }
            };
            // E01-REQ-42 — an attempt that gave no verdict is recorded once: no later start tries
            // it again, nor writes a backup for it; the kept verdict stays in force.
            done.skipped += 1;
            if let Err(e) = self
                .store
                .add_rereading(&NewRereading {
                    revision: to.revision,
                    method_version: method,
                    verdict: None,
                    range_moved: false,
                    skipped: Some(skipped),
                    at: self.clock.now(),
                })
                .await
            {
                tracing::error!(study = %to.study, error = %e, "a skipped reading is not recorded");
            }
        }
        if done != Rereadings::default() {
            tracing::info!(
                method,
                unchanged = done.unchanged,
                moved = done.moved,
                skipped = done.skipped,
                "validations read again under the current method"
            );
        }
        Ok(done)
    }

    /// One validation read again.
    async fn reread(&self, to: &ToReread, method: &str) -> Result<Read, Refusal> {
        // The study as the validation left it: its judgments, its pins, the facts known then.
        let Some(mut at) = self.store.study_at(to.study, to.number).await? else {
            return Ok(Read::Gone);
        };
        currencies(&mut at);
        let Some(validation) = at.validation.clone().filter(|v| v.number == to.number) else {
            return Ok(Read::Gone);
        };
        let judgment: Judgment = serde_json::from_str(&validation.judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of a validation: {e}")))?;
        let kept: FrozenVerdict = serde_json::from_str(&validation.verdict)
            .map_err(|e| Refusal::Internal(format!("verdict of a validation: {e}")))?;
        // No recorded start enters it: the facts of the validation's moment give again the start
        // that its freeze computed, from the member's choice or, before ssg-1.7.0 (no choice in
        // its judgments), from the current default (review of #381: a recorded start is rounded,
        // and the engine projects it otherwise than the line it came from).
        // The price and the trailing EPS of its moment, as the validation read them.
        let then = validation.at;
        let (price, trailing) = self.market_known_at(&at, then).await?;
        let today = self.days().await?.of(then);
        let stale = price
            .as_ref()
            .is_some_and(|p| crate::studies::session_is_stale(&p.period, today));
        let years = years(&at);
        let Some(mut verdict) = freeze(
            &at,
            &judgment,
            &years,
            price.as_ref(),
            trailing.as_ref(),
            stale,
            then,
        ) else {
            tracing::warn!(study = %to.study, "a validation does not read again under the current method");
            return Ok(Read::Skipped("no_full_verdict"));
        };
        // The moment of the validation, as it kept it.
        verdict.frozen_at = kept.frozen_at.clone();
        // Compared with the verdict in force: under a later method, a range already read again
        // moves only if it moves from that reading.
        let in_force = match self.store.study(to.study).await? {
            Some(now) => now
                .validation
                .filter(|v| v.number == to.number)
                .and_then(|v| v.rereading)
                .map(|r| serde_json::from_str::<FrozenVerdict>(&r.verdict))
                .transpose()
                .map_err(|e| Refusal::Internal(format!("verdict of a rereading: {e}")))?,
            None => return Ok(Read::Gone),
        };
        let compared = in_force.as_ref().unwrap_or(&kept);
        let moved = range_moved(compared.zones.as_ref(), verdict.zones.as_ref());
        let json = serde_json::to_string(&verdict).map_err(|e| Refusal::Internal(e.to_string()))?;
        let added = self
            .store
            .add_rereading(&NewRereading {
                revision: to.revision,
                method_version: method,
                verdict: Some(&json),
                range_moved: moved,
                skipped: None,
                at: self.clock.now(),
            })
            .await?;
        Ok(if added {
            Read::Recorded(moved)
        } else {
            Read::Gone
        })
    }

    /// A member confirms the range of a validation read again under the current method
    /// (E01-REQ-41): the study is no longer to review. `rereading` names the reading the member
    /// saw: another one, a key, or nothing waiting is refused.
    pub async fn confirm_rereading(
        &self,
        caller: &Caller,
        id: Uuid,
        rereading: Uuid,
    ) -> Result<StudyView, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?;
        let (stored, typed) = self.stored_study(id).await?;
        let waiting = stored
            .validation
            .as_ref()
            .and_then(|v| v.rereading.as_ref())
            .filter(|r| r.id == rereading && r.range_moved && r.confirmed.is_none())
            .ok_or(Refusal::NothingToConfirm)?;
        let confirmed = self
            .store
            .confirm_rereading(waiting.id, member.id, self.clock.now())
            .await
            // The study was deleted meanwhile (E03-REQ-205).
            .map_err(|e| {
                if e.names_a_deleted_row() {
                    Refusal::UnknownStudy
                } else {
                    e.into()
                }
            })?;
        if !confirmed {
            return Err(Refusal::NothingToConfirm);
        }
        tracing::info!(study = %id, "a validation read again is confirmed");
        let (stored, _) = self.stored_study(id).await?;
        let judgment: Judgment = serde_json::from_str(&stored.revision.judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of study {id}: {e}")))?;
        self.view(member, stored, judgment, typed).await
    }
}

/// PURE: whether `version` (`ssg-1.6.0`) is earlier than `current`. An unreadable version counts as
/// earlier.
pub(crate) fn older(version: &str, current: &str) -> bool {
    let parse = |v: &str| -> Option<Vec<u32>> {
        v.strip_prefix("ssg-")?
            .split('.')
            .map(|n| n.parse().ok())
            .collect()
    };
    match (parse(version), parse(current)) {
        (Some(a), Some(b)) => a < b,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(low: &str, high: &str) -> FrozenZoneBounds {
        let m = |s: &str| {
            steadyinvest_contract::Money::from(s.parse::<rust_decimal::Decimal>().unwrap())
        };
        FrozenZoneBounds {
            forecast_low: m(low),
            low_zone_top: m("20"),
            middle_zone_top: m("30"),
            forecast_high: m(high),
        }
    }

    #[test]
    fn only_an_earlier_method_is_read_again() {
        assert!(older("ssg-1.6.0", "ssg-1.8.0"));
        assert!(older("ssg-1.7.9", "ssg-1.8.0"));
        assert!(older("ssg-1.8.0", "ssg-1.10.0"));
        assert!(older("unknown", "ssg-1.8.0"));
        assert!(!older("ssg-1.8.0", "ssg-1.8.0"));
        assert!(!older("ssg-1.9.0", "ssg-1.8.0"));
    }

    #[test]
    fn a_range_moves_when_one_bound_does() {
        assert!(!range_moved(None, None));
        assert!(!range_moved(
            Some(&bounds("10", "46.69")),
            Some(&bounds("10.000000", "46.690000"))
        ));
        assert!(range_moved(
            Some(&bounds("10", "46.69")),
            Some(&bounds("10", "50.44"))
        ));
        assert!(range_moved(None, Some(&bounds("10", "50.44"))));
        assert!(range_moved(Some(&bounds("10", "46.69")), None));
    }
}
