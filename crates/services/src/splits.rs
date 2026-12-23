//! The splits that a member has to decide, and what waits with them: the price alerts of the
//! security, the full verdict, the validation and the statements (E04-REQ-22 to 32, INV-6). A split
//! that is only announced suspends nothing before its date.

use crate::provider::{checked_ticker, facts, refusal};
use crate::rescale::{PER_SHARE_JUDGMENTS, PER_SHARE_KINDS, rescale, rescaled_judgment, target};
use crate::{Caller, Permission, Refusal, Services};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use steadyinvest_contract::Judgment;
use steadyinvest_ingestion::{SplitEntry, fetch_statements};
use steadyinvest_store::{
    Confirmation, Factor, FeedSplit, HoldingsRescale, NewFact, OpenSplit, Rejection,
    SplitConfirmation, SplitPlan, SplitState, StoredSplit, StoredStudy, StudyRescale, TYPED,
};
use uuid::Uuid;

/// A per-share value before and after a split, as the question shows it (E04-REQ-85).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RescaledValue {
    /// A judgment (`estimated_low_eps`…) or a typed figure (`eps`…).
    pub name: &'static str,
    /// The year of a typed figure.
    pub year: Option<i32>,
    pub before: Decimal,
    pub after: Decimal,
}

/// What confirming a split does, shown before a member confirms it (E04-REQ-85).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitQuestion {
    pub plan: SplitPlan,
    /// The per-share judgments and typed figures of the study, before and after.
    pub values: Vec<RescaledValue>,
}

/// The study revision of a confirmation, owned.
struct Rescaled {
    study: Uuid,
    expected: i32,
    target: String,
    judgment: String,
    rationale: Option<String>,
    basis: String,
    typed: Vec<(Uuid, Decimal)>,
    provider: Vec<(Uuid, Option<Decimal>)>,
}

fn too_large() -> Refusal {
    Refusal::Internal("a per-share figure does not fit on the new shares".to_string())
}

/// PURE: the per-share judgments and typed figures of a study on the new shares.
fn rescaled_values(
    stored: &StoredStudy,
    judgment: &Judgment,
    factor: Factor,
) -> Result<Vec<RescaledValue>, Refusal> {
    let mut values = Vec::new();
    let after = rescaled_judgment(judgment, factor).ok_or_else(too_large)?;
    let pairs = [
        (judgment.estimated_high_eps, after.estimated_high_eps),
        (judgment.estimated_low_eps, after.estimated_low_eps),
        (judgment.recent_severe_low, after.recent_severe_low),
        (
            judgment.present_full_year_dividend,
            after.present_full_year_dividend,
        ),
    ];
    for (name, pair) in PER_SHARE_JUDGMENTS.iter().zip(pairs) {
        if let (Some(before), Some(after)) = pair {
            values.push(RescaledValue {
                name,
                year: None,
                before: before.as_decimal(),
                after: after.as_decimal(),
            });
        }
    }
    let mut typed: Vec<&steadyinvest_store::Fact> = stored
        .facts
        .iter()
        .filter(|f| stored.used.contains(&f.id) && f.provider == TYPED)
        .filter(|f| PER_SHARE_KINDS.contains(&f.kind.as_str()))
        .collect();
    typed.sort_by(|a, b| (&a.period, &a.kind).cmp(&(&b.period, &b.kind)));
    for fact in typed {
        let name = PER_SHARE_KINDS
            .iter()
            .find(|k| **k == fact.kind)
            .ok_or_else(too_large)?;
        values.push(RescaledValue {
            name,
            year: fact.period.parse().ok(),
            before: fact.value,
            after: rescale(fact.value, factor).ok_or_else(too_large)?,
        });
    }
    Ok(values)
}

/// PURE (E04-REQ-88): the provider restated the latest year the study uses: its fetched EPS is
/// nearer the used one divided by the factor than the used one itself. A used EPS of zero tells
/// nothing and passes.
fn restated(used: Decimal, fetched: Decimal, factor: Factor) -> Option<bool> {
    if used.is_zero() {
        return Some(true);
    }
    let divided = rescale(used, factor)?;
    Some((fetched - divided).abs() < (fetched - used).abs())
}

/// PURE (E04-REQ-88, 93): the fetched statements restate what the study uses. Each per-share
/// figure that the study takes from the provider is in the answer (absent, never wrong: it would
/// stay on the old shares), and the EPS of its latest year is divided.
fn check_restated(
    stored: &StoredStudy,
    fetched: &[NewFact],
    factor: Factor,
) -> Result<(), Refusal> {
    let in_use = stored
        .facts
        .iter()
        .filter(|f| stored.used.contains(&f.id) && f.provider != TYPED);
    let mut latest_eps: Option<&steadyinvest_store::Fact> = None;
    for fact in in_use {
        let Some(kind) = PER_SHARE_KINDS.iter().find(|k| **k == fact.kind) else {
            continue;
        };
        if !fetched
            .iter()
            .any(|f| f.kind == fact.kind && f.period == fact.period)
        {
            return Err(Refusal::SplitFigureMissing {
                figure: kind,
                year: fact.period.parse().unwrap_or_default(),
            });
        }
        if *kind == "eps" && latest_eps.is_none_or(|l| l.period < fact.period) {
            latest_eps = Some(fact);
        }
    }
    // The typed EPS of a later year counts as the latest the study uses, on the old shares too.
    let typed_eps = stored
        .facts
        .iter()
        .filter(|f| stored.used.contains(&f.id) && f.provider == TYPED && f.kind == "eps")
        .max_by(|a, b| a.period.cmp(&b.period));
    let latest = match (latest_eps, typed_eps) {
        (Some(p), Some(t)) if t.period > p.period => Some(t),
        (Some(p), _) => Some(p),
        (None, t) => t,
    };
    let Some(latest) = latest else {
        return Ok(());
    };
    let Some(fetched) = fetched
        .iter()
        .find(|f| f.kind == "eps" && f.period == latest.period)
    else {
        return Err(Refusal::SplitNotRestated);
    };
    match restated(latest.value, fetched.value, factor) {
        Some(true) => Ok(()),
        Some(false) => Err(Refusal::SplitNotRestated),
        None => Err(too_large()),
    }
}

/// PURE (review of #335, third pass): the provider's restated value is the exact rescale of the
/// value a member accepted. When the quotient terminates (5.3 ÷ 2 = 2.65), only that exact value
/// counts: 2.7 is also the half of 5.4, which may be a declined value. When it does not (a 3:1
/// split), the provider's value counts only with at least 4 decimal places, equal to the quotient
/// rounded half up to its own places. Otherwise the exact rescale enters the study and the
/// provider's value waits: one waiting line, never a value the member did not accept.
fn same_on_new_shares(fetched: Decimal, accepted: Decimal, factor: Factor) -> Option<bool> {
    let dividend = accepted.checked_mul(factor.old)?;
    let quotient = dividend.checked_div(factor.new)?;
    if terminates(dividend, factor.new)? {
        return Some(fetched == quotient);
    }
    let places = fetched.normalize().scale();
    if places < 4 {
        return Some(false);
    }
    // At most 20 places: beyond, two divisions round differently in their last digit.
    let compared = places.min(20);
    let round = |v: Decimal| {
        v.round_dp_with_strategy(
            compared,
            rust_decimal::RoundingStrategy::MidpointAwayFromZero,
        )
    };
    Some(round(quotient) == round(fetched))
}

/// PURE: the decimal quotient of two decimals ends: once reduced, its denominator has no other
/// prime factor than 2 and 5. Computed on the integers, as a product of decimals may round.
fn terminates(dividend: Decimal, divisor: Decimal) -> Option<bool> {
    let (a, b) = (dividend.normalize(), divisor.normalize());
    if b.is_zero() {
        return None;
    }
    // a / b = (ma · 10^sb) / (mb · 10^sa): the powers of ten end anyway, only mb matters.
    let (ma, mb) = (a.mantissa().unsigned_abs(), b.mantissa().unsigned_abs());
    let gcd = |mut x: u128, mut y: u128| {
        while y != 0 {
            (x, y) = (y, x % y);
        }
        x
    };
    let mut rest = mb / gcd(ma, mb).max(1);
    for p in [2, 5] {
        while rest % p == 0 {
            rest /= p;
        }
    }
    Some(rest == 1)
}

/// PURE (INV-2, review of #335): for each per-share provider fact that the study uses, `None` when
/// the fetched statements restate it exactly (the pin moves to the provider's revision), or its
/// exact rescale, which the study takes instead; the provider's other value then waits.
fn provider_rescales(
    stored: &StoredStudy,
    fetched: &[NewFact],
    factor: Factor,
) -> Result<Vec<(Uuid, Option<Decimal>)>, Refusal> {
    let in_use = stored.facts.iter().filter(|f| {
        stored.used.contains(&f.id)
            && f.provider != TYPED
            && PER_SHARE_KINDS.contains(&f.kind.as_str())
    });
    let mut out = Vec::new();
    for fact in in_use {
        let exact = rescale(fact.value, factor).ok_or_else(too_large)?;
        let restated = match fetched
            .iter()
            .find(|f| f.kind == fact.kind && f.period == fact.period)
        {
            Some(f) => same_on_new_shares(f.value, fact.value, factor).ok_or_else(too_large)?,
            None => false,
        };
        out.push((fact.id, (!restated).then_some(exact)));
    }
    Ok(out)
}

/// PURE (review of #335): a value waits beside a per-share figure that the study uses. On the old
/// shares, it would make no sense once the study moves to the new ones: it is reviewed first.
fn review_first(waiting: &crate::NewData) -> bool {
    waiting
        .facts
        .iter()
        .any(|f| f.in_use.is_some() && PER_SHARE_KINDS.contains(&f.kind))
}

fn refused(confirmation: Confirmation) -> Refusal {
    match confirmation {
        Confirmation::Done => Refusal::Internal("a confirmation refused as done".to_string()),
        Confirmation::NotWaiting => Refusal::NoWaitingSplit,
        Confirmation::Announced => Refusal::AnnouncedSplit,
        Confirmation::BesideAnother(other) => {
            let (new, old) = shares(&other);
            Refusal::SplitBesideAnother {
                date: other.date.to_string(),
                ratio: format!("{new}:{old}"),
            }
        }
        Confirmation::Locked { by, since } => Refusal::StudyLocked {
            by,
            since: since.to_string(),
        },
        Confirmation::Stale => Refusal::StaleVersion,
        Confirmation::StudyArchived => Refusal::StudyArchived,
        Confirmation::Changed => Refusal::SplitChanged,
        Confirmation::LeavesBelowZero {
            account,
            date,
            left,
        } => Refusal::SplitLeavesBelowZero {
            account,
            on: date.to_string(),
            missing: (-left).normalize().to_string(),
        },
        Confirmation::PortfolioChanged => {
            Refusal::Internal("the portfolio kept changing during a confirmation".to_string())
        }
    }
}

/// Whether the price alerts of a security may speak (E04-REQ-28). The alerts ask here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PriceAlerts {
    Active,
    /// These splits await a member; there is at least one.
    Suspended(Vec<OpenSplit>),
}

/// The shares of a ratio as exact decimals in text, new shares first (AD-10): the page writes them
/// in the number format of the member.
pub(crate) fn shares(split: &FeedSplit) -> (String, String) {
    let text = |d: rust_decimal::Decimal| d.normalize().to_string();
    (text(split.new_shares), text(split.old_shares))
}

/// Splits to decide, as the pages show them.
pub fn open_splits_json<'a>(splits: impl IntoIterator<Item = &'a OpenSplit>) -> Value {
    splits
        .into_iter()
        .map(|w| {
            let (new, old) = shares(&w.split);
            json!({
                "id": w.id,
                "symbol": w.symbol,
                "study": w.study,
                "date": w.split.date.to_string(),
                "new_shares": new,
                "old_shares": old,
                "state": match w.state {
                    SplitState::Announced => "announced",
                    SplitState::Unlisted => "unlisted",
                    _ => "waiting",
                },
                "in_use": w.in_use,
                // "Keep": no longer listed and already in use, so that nothing moves; the
                // question says the same (review of #335).
                "keeps": w.state == SplitState::Unlisted && w.in_use,
            })
        })
        .collect()
}

/// What confirming a split does, as the question shows it: exact decimals in text (AD-10).
pub fn split_question_json(question: &SplitQuestion) -> Value {
    let plan = &question.plan;
    let text = |d: Decimal| d.normalize().to_string();
    let (new, old) = shares(&plan.split);
    let values: Vec<Value> = question
        .values
        .iter()
        .map(|v| {
            json!({
                "name": v.name,
                "year": v.year,
                "before": text(v.before),
                "after": text(v.after),
            })
        })
        .collect();
    json!({
        "id": plan.id,
        "symbol": plan.symbol,
        "study": plan.study,
        "date": plan.split.date.to_string(),
        "new_shares": new,
        "old_shares": old,
        "listed": plan.listed,
        "rescales": !plan.factor.is_one(),
        "keeps": !plan.listed && plan.in_use,
        "values": values,
    })
}

pub(crate) fn to_store(feed: &[SplitEntry]) -> Vec<FeedSplit> {
    let one = |s: &SplitEntry| FeedSplit {
        date: s.date,
        new_shares: s.new_shares,
        old_shares: s.old_shares,
    };
    feed.iter().map(one).collect()
}

/// The judgments of a study's latest revision. Unreadable: refused, never taken as empty.
fn judgment_of(stored: &StoredStudy) -> Result<Judgment, Refusal> {
    serde_json::from_str(&stored.revision.judgment)
        .map_err(|e| Refusal::Internal(format!("judgments of study {}: {e}", stored.id)))
}

pub(crate) fn from_store(splits: &[FeedSplit]) -> Vec<SplitEntry> {
    let one = |s: &FeedSplit| SplitEntry {
        date: s.date,
        new_shares: s.new_shares,
        old_shares: s.old_shares,
    };
    splits.iter().map(one).collect()
}

impl Services {
    pub async fn price_alerts(
        &self,
        caller: &Caller,
        ticker: &str,
    ) -> Result<PriceAlerts, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        let symbol = checked_ticker(ticker)?;
        let now = self.clock.now();
        let mut waiting = self.store.open_splits(Some(&symbol), now).await?;
        waiting.retain(OpenSplit::suspends);
        Ok(if waiting.is_empty() {
            PriceAlerts::Active
        } else {
            PriceAlerts::Suspended(waiting)
        })
    }

    /// The splits to decide of every followed or studied security, by symbol and date, announced
    /// ones too (E04-REQ-29).
    pub async fn open_splits(&self, caller: &Caller) -> Result<Vec<OpenSplit>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        Ok(self.store.open_splits(None, self.clock.now()).await?)
    }

    /// Every stored entry of the split feed of a security, with its state (E04-REQ-23, 24).
    pub async fn splits(&self, caller: &Caller, ticker: &str) -> Result<Vec<StoredSplit>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        let now = self.clock.now();
        Ok(self.store.splits(&checked_ticker(ticker)?, now).await?)
    }

    /// Reject a waiting split, with the member's name and the date (E04-REQ-32). No price and no
    /// judgment changes; no lock of a study is needed. A split no longer listed whose figures are
    /// in use is refused: rejecting it would bring back highs and lows on the old shares beside
    /// restated earnings per share.
    pub async fn reject_split(&self, caller: &Caller, split: Uuid) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        let now = self.clock.now();
        match self.store.reject_split(split, member, now).await? {
            Rejection::Done => {
                tracing::info!(%split, "a split is rejected");
                Ok(())
            }
            Rejection::NotWaiting => Err(Refusal::NoWaitingSplit),
            Rejection::Announced => Err(Refusal::AnnouncedSplit),
            Rejection::InUse => Err(Refusal::SplitInUse),
        }
    }

    /// What confirming (or keeping) a split does, before a member confirms it (E04-REQ-85): its
    /// factor, and each per-share judgment and typed figure of the study before and after. The
    /// provider's figures are fetched again on confirmation, restated by the provider.
    pub async fn split_question(
        &self,
        caller: &Caller,
        split: Uuid,
    ) -> Result<SplitQuestion, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        let now = self.clock.now();
        let plan = self
            .store
            .split_plan(split, member, now)
            .await?
            .map_err(refused)?;
        let values = match plan.study {
            Some(study) if !plan.factor.is_one() => {
                let (stored, _) = self.stored_study(study).await?;
                let judgment = judgment_of(&stored)?;
                rescaled_values(&stored, &judgment, plan.factor)?
            }
            _ => Vec::new(),
        };
        Ok(SplitQuestion { plan, values })
    }

    /// A member confirms a split that waits, or keeps one no longer listed (E04-REQ-84 to 96).
    /// When it moves figures, the statements are fetched once on the members' paced line, the
    /// yearly prices rebased with the split as confirmed (E04-REQ-86); a failure refuses with its
    /// cause and the split still waits (E04-REQ-87). Then, in one transaction: the decision with
    /// the member and the date, the restated facts, and for a study one revision by the member
    /// whose per-share judgments and typed figures are divided by the factor (E04-REQ-90 to 94).
    /// Nothing is stored when the provider has not restated the figures yet (E04-REQ-88), or while
    /// another member holds the lock of the study (E04-REQ-96).
    pub async fn confirm_split(&self, caller: &Caller, split: Uuid) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        let plan = self
            .store
            .split_plan(split, member, self.clock.now())
            .await?
            .map_err(refused)?;
        // An archived study is read only (E03-REQ-192): refused before any fetch.
        if let Some(study) = plan.study
            && self.store.archiving(study).await?.is_some()
        {
            return Err(Refusal::StudyArchived);
        }
        // A value waiting beside a per-share figure is reviewed first: refused before any fetch.
        if let (Some(study), false) = (plan.study, plan.factor.is_one()) {
            let (stored, _) = self.stored_study(study).await?;
            self.check_review_first(&stored).await?;
        }
        let statements = if plan.factor.is_one() {
            None
        } else {
            Some(self.restated_statements(&plan).await?)
        };
        // A member's entry may come between the reading and the write: read again, a few times.
        for _ in 0..3 {
            let rescaled = match plan.study {
                Some(study) => Some(self.rescaled(study, &plan, statements.as_ref()).await?),
                None => None,
            };
            let holdings = self.holdings_rescale(&plan).await?;
            let confirmation = SplitConfirmation {
                split,
                member,
                at: self.lock_time(),
                factor: Some(plan.factor),
                statements: statements.as_ref().map(|(f, p)| (f.as_slice(), p.as_str())),
                study: rescaled.as_ref().map(|r| StudyRescale {
                    study: r.study,
                    expected: r.expected,
                    target: &r.target,
                    judgment: &r.judgment,
                    rationale: r.rationale.as_deref(),
                    basis: &r.basis,
                    typed: r.typed.clone(),
                    provider: r.provider.clone(),
                }),
                holdings: Some(holdings),
            };
            match self.store.confirm_split_with(&confirmation).await? {
                Confirmation::Done => {
                    tracing::info!(%split, "a split is confirmed");
                    return Ok(());
                }
                Confirmation::Stale | Confirmation::PortfolioChanged => continue,
                other => return Err(refused(other)),
            }
        }
        Err(Refusal::StaleVersion)
    }

    /// What the confirmation does to the holdings of the split's security (E05-REQ-78, 79), read
    /// from the entries as they stand now; the store writes it only if no entry came since.
    async fn holdings_rescale(&self, plan: &SplitPlan) -> Result<HoldingsRescale, Refusal> {
        let entries = self.store.portfolio_entries().await?;
        let read_up_to = entries.iter().map(|e| e.number).max().unwrap_or(0);
        let security = entries
            .iter()
            .filter_map(|e| e.trade.as_ref())
            .find(|t| t.symbol == plan.symbol)
            .map(|t| t.security);
        let lines = match security {
            Some(security) => {
                let accounts = self.store.bank_accounts().await?;
                let before = self
                    .store
                    .splits_in_use(&plan.symbol, self.clock.now())
                    .await?;
                crate::portfolio::split_rescale(
                    &entries,
                    &accounts,
                    security,
                    plan.split.date,
                    &before,
                    &plan.accepted_after,
                )
            }
            None => Vec::new(),
        };
        Ok(HoldingsRescale {
            read_up_to,
            accepted_after: plan.accepted_after.clone(),
            lines,
        })
    }

    /// The statements of the split's security, fetched once on the members' paced line (fundamentals
    /// then daily prices), the yearly prices rebased by the splits in use once it is confirmed.
    async fn restated_statements(
        &self,
        plan: &SplitPlan,
    ) -> Result<(Vec<NewFact>, String), Refusal> {
        let key = self.provider_key()?;
        let provider = self.provider_for_members();
        let symbol = &plan.symbol;
        let fetching = fetch_statements(&provider, symbol, Some(&key));
        let company = self.within_wait(symbol, &key, fetching).await?;
        let today = crate::calls::provider_day(self.clock.now());
        let fetched = company
            .canonical(&from_store(&plan.accepted_after), today)
            .map_err(|e| refusal(&e, &key, symbol))?;
        // Closes are stored as traded, by the runs: no price here.
        let facts = facts(&fetched)
            .into_iter()
            .filter(|f| f.kind != "price")
            .collect();
        Ok((facts, company.provider().to_string()))
    }

    /// The rescaled revision of a study, on its latest version.
    async fn rescaled(
        &self,
        study: Uuid,
        plan: &SplitPlan,
        statements: Option<&(Vec<NewFact>, String)>,
    ) -> Result<Rescaled, Refusal> {
        let (stored, _) = self.stored_study(study).await?;
        let judgment = judgment_of(&stored)?;
        let factor = plan.factor;
        if !factor.is_one() {
            self.check_review_first(&stored).await?;
        }
        let provider = match statements {
            Some((fetched, _)) => {
                check_restated(&stored, fetched, factor)?;
                provider_rescales(&stored, fetched, factor)?
            }
            None => Vec::new(),
        };
        let rescaled = rescaled_judgment(&judgment, factor).ok_or_else(too_large)?;
        let typed = if factor.is_one() {
            Vec::new()
        } else {
            let typed = stored
                .facts
                .iter()
                .filter(|f| stored.used.contains(&f.id) && f.provider == TYPED)
                .filter(|f| PER_SHARE_KINDS.contains(&f.kind.as_str()));
            typed
                .map(|f| Ok((f.id, rescale(f.value, factor).ok_or_else(too_large)?)))
                .collect::<Result<_, Refusal>>()?
        };
        Ok(Rescaled {
            study,
            expected: stored.revision.number,
            target: target(&plan.split, factor),
            judgment: serde_json::to_string(&rescaled)
                .map_err(|e| Refusal::Internal(e.to_string()))?,
            rationale: stored.revision.rationale.clone(),
            basis: stored.revision.basis.clone(),
            typed,
            provider,
        })
    }

    /// Refused while a value waits beside a per-share figure that the study uses (review of #335).
    async fn check_review_first(&self, stored: &StoredStudy) -> Result<(), Refusal> {
        let record = self.store.review_record(stored.id).await?;
        let waiting = crate::new_data::of_study(stored, &crate::review::declined(&record));
        if review_first(&waiting) {
            return Err(Refusal::SplitReviewFirst);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    /// Review of #335, third pass — a terminating quotient counts only exactly; a recurring one
    /// with at least 4 places, rounded half up to them.
    #[test]
    fn a_restated_value_matches_its_exact_rescale_only_when_it_is_exact() {
        let by = |new: &str| Factor {
            new: d(new),
            old: d("1"),
        };
        let same = |fetched: &str, accepted: &str, f: Factor| {
            same_on_new_shares(d(fetched), d(accepted), f).unwrap()
        };
        // 5.3 ÷ 2 = 2.65 terminates: only 2.65; 2.7 is also the half of a declined 5.4.
        assert!(same("2.65", "5.3", by("2")));
        assert!(same("2.650", "5.3", by("2")));
        assert!(!same("2.7", "5.3", by("2")));
        assert!(!same("2.6", "5.3", by("2")));
        // Without decimals: only when it is the quotient.
        assert!(same("3", "6", by("2")));
        assert!(!same("3", "5", by("2")));
        assert!(!same("3", "5.3", by("2")));
        // 10 ÷ 3 recurs: 4 places or more, rounded half up to them.
        assert!(same("3.3333", "10", by("3")));
        assert!(same("6.6667", "20", by("3")));
        assert!(!same("6.6666", "20", by("3")));
        assert!(!same("3.33", "10", by("3")));
        // 10 ÷ 1.036 recurs, given to 28 digits by the provider.
        assert!(same("9.652509652509652509652509653", "10", by("1.036")));
        assert!(!same("9.65", "10.00", by("1.036")));
        assert!(!same("4.5", "9.324", by("2")));
        assert!(same("4.662", "9.324", by("2")));
    }
}
