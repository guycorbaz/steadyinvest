//! Notes and concerns of members on a study, and the lines of its history (E03-REQ-106 to 113).
//! A note needs no edit lock and never changes the study: no revision, no version (INV-3).
//! Records are added, never changed (INV-4).

use crate::{Store, StoreError};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::Row;
use uuid::Uuid;

/// A note of a member on a study (E03-REQ-106).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: Uuid,
    pub author_id: Uuid,
    pub author: String,
    /// The author's account is closed (E03-REQ-111).
    pub author_closed: bool,
    pub at: Timestamp,
    pub text: String,
    /// Marked "Concern" when it was written (E03-REQ-109).
    pub concern: bool,
    /// The earlier note that this one corrects (E03-REQ-108).
    pub corrects: Option<Uuid>,
    /// The withdrawal of the concern, if any (E03-REQ-110).
    pub withdrawal: Option<Withdrawal>,
}

/// Who withdrew a concern, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Withdrawal {
    pub by_id: Uuid,
    pub by: String,
    pub at: Timestamp,
}

/// A note to add.
#[derive(Debug, Clone)]
pub struct NewNote<'a> {
    pub text: &'a str,
    pub concern: bool,
    /// The earlier note it corrects, of the same study and author (checked by the services).
    pub corrects: Option<Uuid>,
    /// That earlier note is an open concern: its author withdraws it with the correction.
    pub withdraw_corrected: bool,
}

/// What became of a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteAdded {
    Added(Uuid),
    /// The earlier note has a correction already.
    AlreadyCorrected,
}

/// One revision of a study, as the history lists it (E03-REQ-113).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionLine {
    pub number: i32,
    /// `created`, `entry`, `undo` or `validation`.
    pub kind: String,
    /// What an entry changed: `judgment:judged_avg_high_pe`, `fact:sales:2024`, `price`…
    pub target: Option<String>,
    /// The revision that an undo took back.
    pub undoes: Option<i32>,
    pub author: String,
    pub at: Timestamp,
    /// The name of the agent's key whose proposed value the author accepted in this revision
    /// (epic 7, story 5).
    pub proposed_by: Option<String>,
}

impl Store {
    /// Every note of a study, oldest first, with the withdrawal of each concern.
    pub async fn notes(&self, study: Uuid) -> Result<Vec<Note>, StoreError> {
        let rows = sqlx::query(
            "SELECT n.id, n.author_id, m.name, m.closed_at IS NOT NULL AS closed, n.created_at, \
             n.body, n.concern, n.corrects, w.withdrawn_by, wm.name AS withdrawn_name, \
             w.withdrawn_at FROM study_notes n JOIN members m ON m.id = n.author_id \
             LEFT JOIN study_concern_withdrawals w ON w.note_id = n.id \
             LEFT JOIN members wm ON wm.id = w.withdrawn_by \
             WHERE n.study_id = $1 ORDER BY n.created_at, n.id",
        )
        .bind(study)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let at: jiff_sqlx::Timestamp = r.try_get("created_at")?;
                let by: Option<Uuid> = r.try_get("withdrawn_by")?;
                let withdrawal = match by {
                    None => None,
                    Some(by_id) => {
                        let at: jiff_sqlx::Timestamp = r.try_get("withdrawn_at")?;
                        Some(Withdrawal {
                            by_id,
                            by: r.try_get("withdrawn_name")?,
                            at: at.to_jiff(),
                        })
                    }
                };
                Ok(Note {
                    id: r.try_get("id")?,
                    author_id: r.try_get("author_id")?,
                    author: r.try_get("name")?,
                    author_closed: r.try_get("closed")?,
                    at: at.to_jiff(),
                    text: r.try_get("body")?,
                    concern: r.try_get("concern")?,
                    corrects: r.try_get("corrects")?,
                    withdrawal,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// Add a note to a study, without the edit lock (E03-REQ-106). A correction names the earlier
    /// note (E03-REQ-108); when that note is an open concern, its withdrawal is recorded in the
    /// same transaction, by the same author.
    pub async fn add_note(
        &self,
        study: Uuid,
        author: Uuid,
        note: &NewNote<'_>,
        now: Timestamp,
    ) -> Result<NoteAdded, StoreError> {
        let mut tx = self.pool.begin().await?;
        let id = Uuid::now_v7();
        // A note is corrected once: a second correction of the same note adds nothing.
        let added: Option<Uuid> = sqlx::query_scalar(
            "INSERT INTO study_notes (id, study_id, author_id, created_at, body, concern, corrects) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (corrects) DO NOTHING RETURNING id",
        )
        .bind(id)
        .bind(study)
        .bind(author)
        .bind(now.to_sqlx())
        .bind(note.text)
        .bind(note.concern)
        .bind(note.corrects)
        .fetch_optional(&mut *tx)
        .await?;
        if added.is_none() {
            return Ok(NoteAdded::AlreadyCorrected);
        }
        if let (Some(earlier), true) = (note.corrects, note.withdraw_corrected) {
            sqlx::query(
                "INSERT INTO study_concern_withdrawals (note_id, withdrawn_by, withdrawn_at) \
                 VALUES ($1, $2, $3) ON CONFLICT (note_id) DO NOTHING",
            )
            .bind(earlier)
            .bind(author)
            .bind(now.to_sqlx())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(NoteAdded::Added(id))
    }

    /// Record the withdrawal of a concern (E03-REQ-110, E03-REQ-111). `false` when it was
    /// withdrawn already: the first record stays.
    pub async fn withdraw_concern(
        &self,
        note: Uuid,
        by: Uuid,
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        let added: Option<Uuid> = sqlx::query_scalar(
            "INSERT INTO study_concern_withdrawals (note_id, withdrawn_by, withdrawn_at) \
             VALUES ($1, $2, $3) ON CONFLICT (note_id) DO NOTHING RETURNING note_id",
        )
        .bind(note)
        .bind(by)
        .bind(now.to_sqlx())
        .fetch_optional(&self.pool)
        .await?;
        Ok(added.is_some())
    }

    /// Every revision of a study, oldest first, with its author and what it changed
    /// (E03-REQ-113).
    pub async fn revisions(&self, study: Uuid) -> Result<Vec<RevisionLine>, StoreError> {
        let rows = sqlx::query(
            "SELECT r.number, r.kind, r.target, r.undoes, m.name, r.created_at, \
             k.name AS proposed_by \
             FROM study_revisions r JOIN members m ON m.id = r.author_id \
             LEFT JOIN judgment_decisions d ON d.revision_id = r.id \
             LEFT JOIN judgment_proposals p ON p.id = d.proposal_id \
             LEFT JOIN agent_keys k ON k.id = p.key_id \
             WHERE r.study_id = $1 ORDER BY r.number",
        )
        .bind(study)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let at: jiff_sqlx::Timestamp = r.try_get("created_at")?;
                Ok(RevisionLine {
                    number: r.try_get("number")?,
                    kind: r.try_get("kind")?,
                    target: r.try_get("target")?,
                    undoes: r.try_get("undoes")?,
                    author: r.try_get("name")?,
                    at: at.to_jiff(),
                    proposed_by: r.try_get("proposed_by")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }
}

impl Store {
    /// Whether a study exists.
    pub async fn has_study(&self, study: Uuid) -> Result<bool, StoreError> {
        Ok(
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM studies WHERE id = $1)")
                .bind(study)
                .fetch_one(&self.pool)
                .await?,
        )
    }
}
