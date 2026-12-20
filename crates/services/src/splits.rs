//! The splits that await a member, and what waits with them: the price alerts of the security, the
//! full verdict, the validation and the statements (E04-REQ-22 to 32, INV-6).

use crate::provider::checked_ticker;
use crate::{Caller, Permission, Refusal, Services};
use serde_json::{Value, json};
use steadyinvest_ingestion::SplitEntry;
use steadyinvest_store::{FeedSplit, Rejection, StoredSplit, WaitingSplit};
use uuid::Uuid;

/// Whether the price alerts of a security may speak (E04-REQ-28). The alerts ask here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PriceAlerts {
    Active,
    /// These splits await confirmation; there is at least one.
    Suspended(Vec<WaitingSplit>),
}

/// A ratio as members read it, new shares first: `2:1`, `1.036:1`.
pub fn split_ratio(split: &FeedSplit) -> String {
    let (new, old) = (split.new_shares.normalize(), split.old_shares.normalize());
    format!("{new}:{old}")
}

/// Waiting splits as the pages show them.
pub fn waiting_splits_json<'a>(splits: impl IntoIterator<Item = &'a WaitingSplit>) -> Value {
    splits
        .into_iter()
        .map(|w| {
            json!({
                "id": w.id,
                "symbol": w.symbol,
                "study": w.study,
                "date": w.split.date.to_string(),
                "ratio": split_ratio(&w.split),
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
        let waiting = self.store.waiting_splits(Some(&symbol)).await?;
        Ok(if waiting.is_empty() {
            PriceAlerts::Active
        } else {
            PriceAlerts::Suspended(waiting)
        })
    }

    /// The waiting splits of every followed or studied security, by symbol and date (E04-REQ-29).
    pub async fn waiting_splits(&self, caller: &Caller) -> Result<Vec<WaitingSplit>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        Ok(self.store.waiting_splits(None).await?)
    }

    /// Every stored entry of the split feed of a security, with its state (E04-REQ-23, 24).
    pub async fn splits(&self, caller: &Caller, ticker: &str) -> Result<Vec<StoredSplit>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        Ok(self.store.splits(&checked_ticker(ticker)?).await?)
    }

    /// Reject a waiting split, with the member's name and the date (E04-REQ-32). No price and no
    /// judgment changes; no lock of a study is needed.
    pub async fn reject_split(&self, caller: &Caller, split: Uuid) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        let now = self.clock.now();
        match self.store.reject_split(split, member, now).await? {
            Rejection::Done => {
                tracing::info!(%split, "a split is rejected");
                Ok(())
            }
            Rejection::NotWaiting => Err(Refusal::NoWaitingSplit),
        }
    }
}
