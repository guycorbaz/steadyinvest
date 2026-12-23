//! Notes, concerns and the history of a study (E03-REQ-106 to 115).
//!
//! A note needs no edit lock and never changes the study: it adds no revision and leaves the
//! version as it was (INV-3). Nothing is changed or deleted: "Correct" writes a new note that names
//! the earlier one, and a withdrawal is a record of its own (INV-4). Who may do what is decided
//! here; the store only adds the records.

use crate::studies::{Reading, StudyView};
use crate::{Caller, Member, Permission, Refusal, Services};
use jiff::Timestamp;
use steadyinvest_contract::Judgment;
use steadyinvest_store::{NewNote, Note, NoteAdded, RevisionLine};
use uuid::Uuid;

/// The longest note, in characters (the database refuses more).
pub const NOTE_MAX: usize = 4000;

/// A note as one member reads it, with what that member may do with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteView {
    pub note: Note,
    /// The note that corrects this one, if any (E03-REQ-108).
    pub corrected_by: Option<Uuid>,
    /// The reader may correct it: their own note, not corrected yet.
    pub can_correct: bool,
    /// The reader may withdraw its concern (E03-REQ-110, E03-REQ-111).
    pub can_withdraw: bool,
}

impl NoteView {
    /// The concern is open: it stands beside the verdict (E03-REQ-109).
    pub fn open_concern(&self) -> bool {
        self.note.concern && self.note.withdrawal.is_none()
    }
}

/// One line of the history of a study, newest first (E03-REQ-113).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryItem {
    Revision(RevisionLine),
    Note {
        id: Uuid,
        author: String,
        at: Timestamp,
        concern: bool,
        corrects: Option<Uuid>,
    },
    /// A concern withdrawn: by its author, or by an administrator for a closed account.
    Withdrawal {
        note: Uuid,
        by: String,
        at: Timestamp,
        author: String,
    },
    /// An archiving or a bringing back (E03-REQ-194); a bringing back by a portfolio entry names
    /// it (E03-REQ-198).
    Archive(steadyinvest_store::ArchiveEvent),
    /// A validation read again under a later method, by the application (E01-REQ-38): unchanged,
    /// or its range moved.
    Rereading(steadyinvest_store::RereadingLine),
    /// A member confirmed the moved range of a validation read again (E01-REQ-41).
    RereadingConfirmed {
        number: i32,
        method_version: String,
        by: String,
        at: Timestamp,
    },
}

impl HistoryItem {
    fn at(&self) -> Timestamp {
        match self {
            HistoryItem::Revision(r) => r.at,
            HistoryItem::Note { at, .. } | HistoryItem::Withdrawal { at, .. } => *at,
            HistoryItem::Archive(a) => a.at,
            HistoryItem::Rereading(r) => r.at,
            HistoryItem::RereadingConfirmed { at, .. } => *at,
        }
    }
}

/// A note or a withdrawal written while its study was deleted names a row that is gone: the study
/// is unknown now (E03-REQ-205), not a failure of the server.
fn deleted_meanwhile(error: steadyinvest_store::StoreError) -> Refusal {
    if error.names_a_deleted_row() {
        Refusal::UnknownStudy
    } else {
        error.into()
    }
}

/// The text of a note as it is kept: plain text, line breaks and tabs kept, no other control
/// character, without spaces around it.
fn note_text(text: &str) -> Result<String, Refusal> {
    let text = text.replace("\r\n", "\n");
    let text = text.trim();
    if text.is_empty() {
        return Err(Refusal::EmptyNote);
    }
    if text.chars().count() > NOTE_MAX {
        return Err(Refusal::NoteTooLong { max: NOTE_MAX });
    }
    if text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(Refusal::InvalidEntry);
    }
    Ok(text.to_string())
}

/// The notes of a study as this member reads them.
pub(crate) fn note_views(member: &Member, notes: Vec<Note>) -> Vec<NoteView> {
    let write = member.may(Permission::WriteNotes);
    let closed_accounts = member.may(Permission::WithdrawConcernsOfClosedAccounts);
    let corrections: Vec<(Uuid, Uuid)> = notes
        .iter()
        .filter_map(|n| Some((n.corrects?, n.id)))
        .collect();
    notes
        .into_iter()
        .map(|note| {
            let corrected_by = corrections
                .iter()
                .find(|(earlier, _)| *earlier == note.id)
                .map(|(_, by)| *by);
            let own = note.author_id == member.id;
            let open = note.concern && note.withdrawal.is_none();
            NoteView {
                can_correct: write && own && corrected_by.is_none(),
                can_withdraw: open
                    && ((write && own) || (closed_accounts && note.author_closed && !own)),
                corrected_by,
                note,
            }
        })
        .collect()
}

impl Services {
    async fn known_study(&self, id: Uuid) -> Result<(), Refusal> {
        if self.store.has_study(id).await? {
            Ok(())
        } else {
            Err(Refusal::UnknownStudy)
        }
    }

    /// The notes of a study as this member reads them.
    pub(crate) async fn notes_of(
        &self,
        member: &Member,
        id: Uuid,
    ) -> Result<Vec<NoteView>, Refusal> {
        Ok(note_views(member, self.store.notes(id).await?))
    }

    /// The notes of a study, oldest first, as the study page shows them (E07-REQ-26).
    pub async fn notes(&self, caller: &Caller, id: Uuid) -> Result<Vec<NoteView>, Refusal> {
        let member = caller.allowed(Permission::ReadStudies)?;
        self.known_study(id).await?;
        self.notes_of(member, id).await
    }

    /// Add a note, without the lock (E03-REQ-106); with `corrects`, a correction of one's own note
    /// that names it (E03-REQ-108). Correcting an open concern withdraws it. Gives the notes.
    pub async fn add_note(
        &self,
        caller: &Caller,
        id: Uuid,
        text: &str,
        concern: bool,
        corrects: Option<Uuid>,
    ) -> Result<Vec<NoteView>, Refusal> {
        let member = caller.allowed(Permission::WriteNotes)?;
        let text = note_text(text)?;
        self.known_study(id).await?;
        let mut withdraw_corrected = false;
        if let Some(earlier) = corrects {
            let notes = self.notes_of(member, id).await?;
            let earlier = notes
                .iter()
                .find(|n| n.note.id == earlier)
                .ok_or(Refusal::UnknownNote)?;
            if earlier.note.author_id != member.id {
                return Err(Refusal::NotAllowed);
            }
            if earlier.corrected_by.is_some() {
                return Err(Refusal::NoteCorrected);
            }
            withdraw_corrected = earlier.open_concern();
        }
        let new = NewNote {
            text: &text,
            concern,
            corrects,
            withdraw_corrected,
        };
        // Without the lock: a deletion of the study that came first leaves nothing to name.
        let added = self
            .store
            .add_note(id, member.id, &new, self.clock.now())
            .await
            .map_err(deleted_meanwhile)?;
        match added {
            NoteAdded::Added(_) => {
                tracing::info!(study = %id, "a note is added");
                self.notes_of(member, id).await
            }
            NoteAdded::AlreadyCorrected => Err(Refusal::NoteCorrected),
        }
    }

    /// Withdraw a concern (E03-REQ-110): its author, or an administrator when the author's account
    /// is closed (E03-REQ-111). The note stays; the withdrawal is a record. Gives the notes.
    pub async fn withdraw_concern(
        &self,
        caller: &Caller,
        id: Uuid,
        note: Uuid,
    ) -> Result<Vec<NoteView>, Refusal> {
        let member = caller.allowed(Permission::WriteNotes)?;
        self.known_study(id).await?;
        let notes = self.notes_of(member, id).await?;
        let concern = notes
            .iter()
            .find(|n| n.note.id == note)
            .ok_or(Refusal::UnknownNote)?;
        if !concern.open_concern() {
            return Err(Refusal::NoOpenConcern);
        }
        if !concern.can_withdraw {
            return Err(Refusal::NotAllowed);
        }
        if !self
            .store
            .withdraw_concern(note, member.id, self.clock.now())
            .await
            .map_err(deleted_meanwhile)?
        {
            return Err(Refusal::NoOpenConcern);
        }
        tracing::info!(study = %id, "a concern is withdrawn");
        self.notes_of(member, id).await
    }

    /// The history of a study, newest first (E03-REQ-113): its revisions, its notes, the
    /// withdrawals of concerns, its archivings and bringings back (E03-REQ-194) and the readings of
    /// its validations under a later method with their confirmations (E01-REQ-38, 41), each with
    /// who and when.
    pub async fn history(&self, caller: &Caller, id: Uuid) -> Result<Vec<HistoryItem>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        self.known_study(id).await?;
        let mut items: Vec<HistoryItem> = self
            .store
            .revisions(id)
            .await?
            .into_iter()
            .map(HistoryItem::Revision)
            .collect();
        for note in self.store.notes(id).await? {
            if let Some(w) = &note.withdrawal {
                items.push(HistoryItem::Withdrawal {
                    note: note.id,
                    by: w.by.clone(),
                    at: w.at,
                    author: note.author.clone(),
                });
            }
            items.push(HistoryItem::Note {
                id: note.id,
                author: note.author,
                at: note.at,
                concern: note.concern,
                corrects: note.corrects,
            });
        }
        items.extend(
            self.store
                .archive_events(id)
                .await?
                .into_iter()
                .map(HistoryItem::Archive),
        );
        for line in self.store.rereadings(id).await? {
            if let Some((by, at)) = &line.confirmed {
                items.push(HistoryItem::RereadingConfirmed {
                    number: line.number,
                    method_version: line.method_version.clone(),
                    by: by.clone(),
                    at: *at,
                });
            }
            items.push(HistoryItem::Rereading(line));
        }
        // Newest first; at the same moment, the one added last first.
        let mut items: Vec<(usize, HistoryItem)> = items.into_iter().enumerate().collect();
        items.sort_by(|(i, a), (j, b)| b.at().cmp(&a.at()).then(j.cmp(i)));
        Ok(items.into_iter().map(|(_, item)| item).collect())
    }

    /// An earlier revision of a study, for reading, with its verdict (E03-REQ-114): its own
    /// judgments and facts, the price of its time, the validation in force then.
    pub async fn revision(
        &self,
        caller: &Caller,
        id: Uuid,
        number: i32,
    ) -> Result<StudyView, Refusal> {
        let member = caller.allowed(Permission::ReadStudies)?;
        let Some(mut stored) = self.store.study_at(id, number).await? else {
            self.known_study(id).await?;
            return Err(Refusal::UnknownRevision);
        };
        let typed_currency = crate::studies::currencies(&mut stored);
        let judgment: Judgment = serde_json::from_str(&stored.revision.judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of study {id}: {e}")))?;
        let at = stored.revision.at;
        self.view_at(
            member,
            stored,
            judgment,
            typed_currency,
            at,
            Reading::Earlier,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_plain_text_with_its_lines() {
        assert!(matches!(note_text(" \n "), Err(Refusal::EmptyNote)));
        assert_eq!(
            note_text("  First line.\r\nSecond.\t \n").unwrap(),
            "First line.\nSecond."
        );
        assert!(matches!(note_text("a\u{1b}b"), Err(Refusal::InvalidEntry)));
        assert_eq!(note_text("<b>bold</b>").unwrap(), "<b>bold</b>");
        assert!(note_text(&"é".repeat(NOTE_MAX)).is_ok());
        assert!(matches!(
            note_text(&"x".repeat(NOTE_MAX + 1)),
            Err(Refusal::NoteTooLong { .. })
        ));
    }
}
