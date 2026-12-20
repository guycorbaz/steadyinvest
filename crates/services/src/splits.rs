//! The splits that a member has to decide, and what waits with them: the price alerts of the
//! security, the full verdict, the validation and the statements (E04-REQ-22 to 32, INV-6). A split
//! that is only announced suspends nothing before its date.

use crate::provider::checked_ticker;
use crate::{Caller, Permission, Refusal, Services};
use serde_json::{Value, json};
use steadyinvest_ingestion::SplitEntry;
use steadyinvest_store::{Confirmation, FeedSplit, OpenSplit, Rejection, SplitState, StoredSplit};
use uuid::Uuid;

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
            })
        })
        .collect()
}

pub(crate) fn to_store(feed: &[SplitEntry]) -> Vec<FeedSplit> {
    let one = |s: &SplitEntry| FeedSplit {
        date: s.date,
        new_shares: s.new_shares,
        old_shares: s.old_shares,
    };
    feed.iter().map(one).collect()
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

    /// A member confirms a split that waits, or keeps one no longer listed (story 8 adds the page
    /// and the rescaling). Refused beside another entry of the same ratio that is kept or
    /// confirmed and in use, which the refusal names.
    pub async fn confirm_split(&self, caller: &Caller, split: Uuid) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        let now = self.clock.now();
        match self.store.confirm_split(split, member, now).await? {
            Confirmation::Done => {
                tracing::info!(%split, "a split is confirmed");
                Ok(())
            }
            Confirmation::NotWaiting => Err(Refusal::NoWaitingSplit),
            Confirmation::Announced => Err(Refusal::AnnouncedSplit),
            Confirmation::BesideAnother(other) => {
                let (new, old) = shares(&other);
                Err(Refusal::SplitBesideAnother {
                    date: other.date.to_string(),
                    ratio: format!("{new}:{old}"),
                })
            }
        }
    }
}
