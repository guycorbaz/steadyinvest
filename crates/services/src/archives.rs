//! Archiving a study and bringing it back (E03-REQ-187 to 192, owner decisions of 2026-12-22).
//!
//! An archiving is a recorded fact, never a deletion: the study keeps its revisions, validations,
//! notes and history (INV-4). Only the deletion of story 16 removes a study (E03-REQ-191 amended,
//! `deletions.rs`), and no agent function does. A member with the studies level archives and
//! brings back; no key does (INV-13).
//! A buy that brings a study back is decided in the portfolio's transaction (E03-REQ-197, 198).

use crate::{Caller, Permission, Refusal, Services};
use steadyinvest_store::{Archived, BroughtBack};
use uuid::Uuid;

/// The longest reason of an archiving, in characters (the database refuses more).
pub const ARCHIVE_REASON_MAX: usize = 500;

/// The reason of an archiving as it is kept: plain text without spaces around it, on one or more
/// lines; empty means none (E03-REQ-187, the rules of a note).
fn archive_reason(reason: Option<&str>) -> Result<Option<String>, Refusal> {
    let Some(reason) = reason else {
        return Ok(None);
    };
    // Every line break as one `\n`: a lone `\r` (old Mac, some pastes) is a line break, not a
    // character that would be refused with a text that speaks of something else.
    let reason = reason.replace("\r\n", "\n").replace('\r', "\n");
    let reason = reason.trim();
    if reason.is_empty() {
        return Ok(None);
    }
    if reason.chars().count() > ARCHIVE_REASON_MAX {
        return Err(Refusal::ArchiveReasonTooLong {
            max: ARCHIVE_REASON_MAX,
        });
    }
    if reason
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(Refusal::InvalidEntry);
    }
    Ok(Some(reason.to_string()))
}

impl Services {
    /// E03-REQ-187 to 189 — archive a study, with an optional reason. Refused while the portfolio
    /// holds its security, or while a member, the caller included, holds its edit lock.
    pub async fn archive_study(
        &self,
        caller: &Caller,
        id: Uuid,
        reason: Option<&str>,
    ) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::EditStudies)?;
        let reason = archive_reason(reason)?;
        match self
            .store
            .archive_study(id, member.id, reason.as_deref(), self.lock_time())
            .await?
        {
            Archived::Done => {
                tracing::info!(study = %id, "a study is archived");
                Ok(())
            }
            Archived::UnknownStudy => Err(Refusal::UnknownStudy),
            Archived::Already => Err(Refusal::StudyArchived),
            Archived::Held => Err(Refusal::SecurityHeld),
            Archived::Locked { by } => Err(Refusal::ArchiveLocked { by }),
        }
    }

    /// E03-REQ-190 — bring an archived study back: it is as it was before its archiving.
    pub async fn bring_back_study(&self, caller: &Caller, id: Uuid) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::EditStudies)?;
        match self
            .store
            .bring_back_study(id, member.id, self.clock.now())
            .await?
        {
            BroughtBack::Done => {
                tracing::info!(study = %id, "a study is brought back");
                Ok(())
            }
            BroughtBack::UnknownStudy => Err(Refusal::UnknownStudy),
            BroughtBack::NotArchived => Err(Refusal::NotArchived),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_is_optional_plain_text_of_at_most_500_characters() {
        assert_eq!(archive_reason(None).unwrap(), None);
        assert_eq!(archive_reason(Some("  \n ")).unwrap(), None);
        assert_eq!(
            archive_reason(Some(" Plus suivi\r\n ")).unwrap().as_deref(),
            Some("Plus suivi")
        );
        assert_eq!(
            archive_reason(Some("Trop chère\rPlus suivie"))
                .unwrap()
                .as_deref(),
            Some("Trop chère\nPlus suivie")
        );
        assert!(archive_reason(Some(&"é".repeat(ARCHIVE_REASON_MAX))).is_ok());
        assert!(matches!(
            archive_reason(Some(&"x".repeat(ARCHIVE_REASON_MAX + 1))),
            Err(Refusal::ArchiveReasonTooLong { .. })
        ));
        assert!(matches!(
            archive_reason(Some("a\u{1b}b")),
            Err(Refusal::InvalidEntry)
        ));
    }
}
