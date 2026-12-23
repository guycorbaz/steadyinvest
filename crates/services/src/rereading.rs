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

use crate::studies::{before_recorded_starts, currencies, freeze_from, years};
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

impl Services {
    /// Read every validation made under an earlier method again under the current one
    /// (E01-REQ-36 to 42). The server calls it once at its start; no member, job or agent can ask
    /// for it. A validation read under the current method already is left as it is, so a second
    /// start reads nothing twice.
    pub async fn reread_validations(&self) -> Result<Rereadings, Refusal> {
        let method = steadyinvest_core::METHOD_VERSION;
        let mut done = Rereadings::default();
        for to in self.store.validations_to_reread(method).await? {
            match self.reread(&to, method).await {
                Ok(Some(true)) => done.moved += 1,
                Ok(Some(false)) => done.unchanged += 1,
                Ok(None) => done.skipped += 1,
                // One study that does not read again stops neither the others nor the start.
                Err(e) => {
                    tracing::error!(study = %to.study, error = %e, "a validation is not read again");
                    done.skipped += 1;
                }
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

    /// One validation read again: `Some(moved)` when recorded, `None` when not.
    async fn reread(&self, to: &ToReread, method: &str) -> Result<Option<bool>, Refusal> {
        // The study as the validation left it: its judgments, its pins, the facts known then.
        let Some(mut at) = self.store.study_at(to.study, to.number).await? else {
            return Ok(None);
        };
        currencies(&mut at);
        let Some(validation) = at.validation.clone().filter(|v| v.number == to.number) else {
            return Ok(None);
        };
        let judgment: Judgment = serde_json::from_str(&validation.judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of a validation: {e}")))?;
        let kept: FrozenVerdict = serde_json::from_str(&validation.verdict)
            .map_err(|e| Refusal::Internal(format!("verdict of a validation: {e}")))?;
        let start = if before_recorded_starts(&kept.method_version) {
            None
        } else {
            kept.projection_start.clone()
        };
        // The price and the trailing EPS of its moment, as the validation read them.
        let then = validation.at;
        let (price, trailing) = self.present_market(&at, then).await?;
        let today = self.days().await?.of(then);
        let stale = price
            .as_ref()
            .is_some_and(|p| crate::studies::session_is_stale(&p.period, today));
        let years = years(&at);
        let Some(mut verdict) = freeze_from(
            &at,
            &judgment,
            &years,
            price.as_ref(),
            trailing.as_ref(),
            stale,
            then,
            start.as_ref(),
        ) else {
            tracing::warn!(study = %to.study, "a validation does not read again under the current method");
            return Ok(None);
        };
        // The moment of the validation, as it kept it.
        verdict.frozen_at = kept.frozen_at.clone();
        let moved = range_moved(kept.zones.as_ref(), verdict.zones.as_ref());
        let json = serde_json::to_string(&verdict).map_err(|e| Refusal::Internal(e.to_string()))?;
        let added = self
            .store
            .add_rereading(&NewRereading {
                revision: to.revision,
                method_version: method,
                verdict: &json,
                range_moved: moved,
                at: self.clock.now(),
            })
            .await?;
        Ok(added.then_some(moved))
    }

    /// A member confirms the range of a validation read again under the current method
    /// (E01-REQ-41): the study is no longer to review. Refused to a key, and when nothing waits.
    pub async fn confirm_rereading(&self, caller: &Caller, id: Uuid) -> Result<StudyView, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?;
        let (stored, typed) = self.stored_study(id).await?;
        let rereading = stored
            .validation
            .as_ref()
            .and_then(|v| v.rereading.as_ref())
            .filter(|r| r.range_moved && r.confirmed.is_none())
            .ok_or(Refusal::NothingToConfirm)?;
        if !self
            .store
            .confirm_rereading(rereading.id, member.id, self.clock.now())
            .await?
        {
            return Err(Refusal::NothingToConfirm);
        }
        tracing::info!(study = %id, "a validation read again is confirmed");
        let (stored, _) = self.stored_study(id).await?;
        let judgment: Judgment = serde_json::from_str(&stored.revision.judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of study {id}: {e}")))?;
        self.view(member, stored, judgment, typed).await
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
