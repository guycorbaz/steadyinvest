//! Deleting a study completely (E03-REQ-205 to 216, owner decisions of 2026-12-23), and the log
//! of the administration that keeps each deletion.
//!
//! Archiving keeps a study (E03-REQ-187); a deletion removes it and everything that names it, and
//! keeps the data of its security. A member with the studies level deletes a study they created
//! that nobody ever validated; an administrator any study; no key (E03-REQ-214, INV-13).

use crate::{AccessLevel, Caller, Member, Permission, Refusal, Services};
use serde_json::{Value, json};
use steadyinvest_store::{Deleted, Deleter, DeletionLine};
use uuid::Uuid;

impl Member {
    /// Who this member is for a deletion (E03-REQ-206).
    pub(crate) fn deleter(&self) -> Deleter {
        Deleter {
            member: self.id,
            administrator: self.access_level >= AccessLevel::Administrator,
        }
    }
}

impl Services {
    /// E03-REQ-205 to 210 — delete a study with its symbol typed again and a reason; the symbol
    /// of its security. Refused outside the rules of E03-REQ-206, while the portfolio holds the
    /// security, while another member holds the edit lock, or when the symbol differs.
    pub async fn delete_study(
        &self,
        caller: &Caller,
        id: Uuid,
        symbol: &str,
        reason: &str,
    ) -> Result<String, Refusal> {
        let member = caller.allowed(Permission::DeleteStudies)?;
        let reason = crate::portfolio::checked_reason(reason)?;
        match self
            .store
            .delete_study(id, member.deleter(), symbol, &reason, self.lock_time())
            .await?
        {
            Deleted::Done(symbol) => {
                tracing::info!(study = %id, symbol, "a study is deleted");
                Ok(symbol)
            }
            Deleted::UnknownStudy => Err(Refusal::UnknownStudy),
            Deleted::NotAllowed => Err(Refusal::StudyDeletionNotAllowed),
            Deleted::WrongSymbol(symbol) => Err(Refusal::DeletionSymbolMismatch { symbol }),
            Deleted::Locked { by } => Err(Refusal::DeletionLocked { by }),
            Deleted::Held => Err(Refusal::SecurityHeldDeletion),
        }
    }

    /// E03-REQ-211 — the log of the administration, newest first: each deletion of a study.
    pub async fn log(&self, caller: &Caller) -> Result<Vec<DeletionLine>, Refusal> {
        caller.allowed(Permission::ReadLog)?;
        Ok(self.store.deletions().await?)
    }
}

/// The log as the page reads it.
pub fn log_json(lines: &[DeletionLine]) -> Value {
    let lines: Vec<Value> = lines
        .iter()
        .map(|l| {
            json!({
                "id": l.id,
                "kind": "study_deleted",
                "symbol": l.symbol,
                "by": l.by,
                "at": l.at.to_string(),
                "reason": l.reason,
            })
        })
        .collect();
    json!({ "lines": lines })
}
