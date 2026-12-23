//! Studies, their revisions and the facts each revision uses. Records are added, never changed
//! (INV-4); only the fold state of a member changes.

use crate::securities::{
    Fact, NewFact, Origin, add_facts, add_typed_fact, facts_of_study, insert_security,
    latest_profile, lock, profile_up_to, security,
};
use crate::splits::{Confirmation, SPLIT_RESCALE, StudyRescale};
use crate::{Store, StoreError};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::{PgConnection, Row};
use std::collections::HashMap;
use uuid::Uuid;

/// The yearly facts that a study uses. Price and trailing earnings follow the market (E03-REQ-26).
pub const YEARLY_KINDS: [&str; 7] = [
    "sales",
    "eps",
    "high_price",
    "low_price",
    "dividend_per_share",
    "pre_tax_profit",
    "book_value_per_share",
];

/// The yearly facts that statements give; the yearly high and low come from the daily prices.
pub const STATEMENT_KINDS: [&str; 5] = [
    "sales",
    "eps",
    "dividend_per_share",
    "pre_tax_profit",
    "book_value_per_share",
];

/// A yearly fact of a study's security, as the state "New data waiting" reads it (E04-REQ-66).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearlyFact {
    pub id: Uuid,
    pub kind: String,
    pub period: String,
    pub revision: i32,
    pub provider: String,
}

/// The yearly facts of each study's security and the fact revisions that its latest revision
/// pins: what "New data waiting" is computed from, never written (E04-REQ-66).
pub type StudyFacts = HashMap<
    Uuid,
    (
        Vec<YearlyFact>,
        std::collections::HashSet<Uuid>,
        std::collections::HashSet<Uuid>,
    ),
>;

/// What a member asks for when creating a study.
#[derive(Debug, Clone)]
pub struct NewStudy<'a> {
    pub symbol: &'a str,
    /// From the stored facts of a fetch (E03-REQ-17); otherwise empty (E03-REQ-19).
    pub from_facts: bool,
    /// The quote currency of an empty study of a security that no fetch described.
    pub quote_currency: Option<&'a str>,
    pub company_name: Option<&'a str>,
    /// The judgments of the first revision, as JSON.
    pub judgment: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Creation {
    Created(Uuid),
    /// The security has a study: this one (E03-REQ-16).
    Existing(Uuid),
    /// No fetch brought this security.
    UnknownSecurity,
    /// An empty study of a security that no fetch described needs its currency.
    NoCurrency,
}

/// One line of the list of studies (E03-REQ-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyLine {
    pub id: Uuid,
    pub symbol: String,
    pub company_name: Option<String>,
    pub created_by: String,
    pub created_at: Timestamp,
    /// The state of the latest revision: what a validation is compared with.
    pub latest: RevisionState,
    /// The latest validation, if any.
    pub validation: Option<Validation>,
    /// The open editing session, if any; the services count its idle time.
    pub editor: Option<Editor>,
    /// The number of notes, corrections included (E03-REQ-20).
    pub notes: i64,
    /// The archiving in force, if the study is archived (E03-REQ-193).
    pub archived: Option<crate::Archiving>,
}

/// The latest validation of a study (E03-REQ-98): who validated it, when, the verdict kept then
/// (JSON, figures rounded to 6 decimals), and the state it validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validation {
    pub number: i32,
    pub author: String,
    pub at: Timestamp,
    /// The verdict, as JSON.
    pub verdict: String,
    /// The judgments, as JSON.
    pub judgment: String,
    pub rationale: Option<String>,
    /// The fact revisions that the validated revision used.
    pub facts: Vec<Uuid>,
    /// Its latest reading under a later method (E01-REQ-36, owner decision Q-C): the verdict in
    /// force, beside the one kept at the validation.
    pub rereading: Option<crate::Rereading>,
}

impl Validation {
    /// The verdict in force, as JSON: that of its latest rereading under a later method, otherwise
    /// the one kept at the validation (E01-REQ-39).
    pub fn verdict_in_force(&self) -> &str {
        self.rereading
            .as_ref()
            .map_or(self.verdict.as_str(), |r| r.verdict.as_str())
    }
}

/// A revision of a study.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision {
    pub number: i32,
    pub kind: String,
    /// The judgments, as JSON.
    pub judgment: String,
    pub rationale: Option<String>,
    /// The basis of each judgment, as JSON (E03-REQ-50).
    pub basis: String,
    pub author: String,
    pub at: Timestamp,
}

/// A study as its latest revision gives it, with every fact of its security.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredStudy {
    pub id: Uuid,
    pub symbol: String,
    pub company_name: Option<String>,
    pub exchange: Option<String>,
    pub quote_currency: String,
    pub statement_currency: Option<String>,
    /// Whether a fetch described the security: without one, the unit of its quotes is unknown.
    pub fetched: bool,
    /// The provider's hundredths code (`GBX`…) of the last fetch; `None` then is the major unit.
    pub listing_subunit: Option<String>,
    pub created_by: String,
    /// The member who created it: who may delete it besides an administrator (E03-REQ-206).
    pub created_by_id: Uuid,
    pub created_at: Timestamp,
    pub revision: Revision,
    /// The fact revisions that the latest revision uses (E03-REQ-25).
    pub used: Vec<Uuid>,
    /// The tag of each used fact that has one: `to_review` or `validated` (E03-REQ-39 to 43).
    pub tags: HashMap<Uuid, String>,
    /// Every revision of every fact of the security.
    pub facts: Vec<Fact>,
    /// The currencies of the provider's latest profile, when a fetch described the security.
    pub provider_quote_currency: Option<String>,
    pub provider_statement_currency: Option<String>,
    /// The open editing session, if any (E03-REQ-31).
    pub editor: Option<Editor>,
    /// The latest validation, if any (E03-REQ-98).
    pub validation: Option<Validation>,
    /// The latest revision of each interim period of the security, oldest first: the check of
    /// periods that do not add up to their year reads them (E03-REQ-129).
    pub interims: Vec<crate::StoredInterim>,
    /// The archiving in force, if the study is archived (E03-REQ-194).
    pub archived: Option<crate::Archiving>,
}

/// An open editing session: who holds the lock, since when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    pub session: Uuid,
    pub member: Uuid,
    /// The token of the session: checked on every change, never sent to a page but its holder's.
    pub token: Uuid,
    pub name: String,
    pub since: Timestamp,
    /// The latest input of the session: its start, a confirmed entry or an activity signal
    /// (E03-REQ-55). The lock poll is never input.
    pub last_input: Timestamp,
}

/// The moment of a lock command and the rules of the services: a lock ends `idle` after this long
/// without input (E03-REQ-57), and an activity signal closer than `gap` to the last input adds no
/// record (E03-REQ-54).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockTime {
    pub now: Timestamp,
    pub idle: SignedDuration,
    pub gap: SignedDuration,
}

/// What an activity signal gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// Counted as input; `false` when it came within the gap and added no record.
    Counted(bool),
    /// The caller does not hold the lock with this token.
    NoLock,
    UnknownStudy,
}

/// What an administrator's end of a lock gave (E03-REQ-61).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdminEnd {
    /// The session ended; the name of its former holder.
    Ended(String),
    /// That session is not the open one any more.
    NotOpen,
    UnknownStudy,
}

/// How an editing session ended (E03-REQ-58, E03-REQ-63).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEnd {
    pub at: Timestamp,
    /// `finished`, `replaced`, `idle` or `administrator`.
    pub reason: String,
    /// Who ended it; nobody for `idle`.
    pub by: Option<String>,
}

/// The lock and the version of a study, as open pages ask for them (E03-REQ-64).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockState {
    /// The security of the study, whose splits the page follows too.
    pub symbol: String,
    pub version: i32,
    /// The author of the latest revision (E03-REQ-66).
    pub saved_by: String,
    pub editor: Option<Editor>,
    /// The end of the session that the caller asked about, when it is theirs and has ended.
    pub ended: Option<SessionEnd>,
}

/// What taking the lock gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockTaking {
    /// The new session, its token, and the version of the study.
    Taken {
        session: Uuid,
        token: Uuid,
        version: i32,
    },
    /// Another member holds it.
    Held {
        by: String,
        since: Timestamp,
    },
    /// The study is archived: it is read only until it is brought back (E03-REQ-192).
    Archived,
    UnknownStudy,
}

/// A fact that a revision uses, with the tag of its cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pinned {
    pub fact: Uuid,
    pub tag: Option<String>,
}

/// The state that a revision records: everything an undo gives back (E03-REQ-67).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionState {
    pub number: i32,
    pub judgment: String,
    pub rationale: Option<String>,
    pub basis: String,
    pub facts: Vec<Pinned>,
}

/// One confirmed entry, as a whole new state of the study.
#[derive(Debug, Clone)]
pub struct NewEntry<'a> {
    /// `entry` or `undo`.
    pub kind: &'a str,
    /// What changed: `judgment:judged_avg_high_pe`, `fact:sales:2024`, `tag:sales:2024`, `price`…
    pub target: &'a str,
    pub judgment: &'a str,
    pub rationale: Option<&'a str>,
    /// The basis of each judgment, as JSON (E03-REQ-50).
    pub basis: &'a str,
    /// The facts the new revision uses, with their tags.
    pub facts: Vec<Pinned>,
    /// A figure typed by the member: stored as a fact with the member as its source (E03-REQ-44).
    pub typed: Option<NewFact>,
    /// Whether the new revision uses the typed fact, untagged (a yearly figure; not a price).
    pub pin_typed: bool,
    /// The revision that an undo takes back.
    pub undoes: Option<i32>,
    /// The verdict that a validation keeps, as JSON (E03-REQ-98); `None` for any other entry.
    pub validation: Option<&'a str>,
    /// The fact revision that the entry applies or declines (E04-REQ-74, 75).
    pub decision: Option<FactDecision>,
    /// The judgment proposal of an agent that the entry accepts (epic 7, story 5): its decision is
    /// written in the same transaction, naming the new revision, or nothing is.
    pub proposal: Option<Uuid>,
}

/// A member's decision on a fact revision that waited beside a study (E04-REQ-74, 75).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactDecision {
    pub fact: Uuid,
    /// Applied, or declined.
    pub applied: bool,
    /// The revision of the same figure that the study used before an apply.
    pub replaced: Option<Uuid>,
}

/// A decision of one revision of a study, as the review reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionLine {
    /// The revision that holds it.
    pub number: i32,
    pub decision: FactDecision,
}

/// One revision as the review reads it: what it changed, what it undoes, and its judgments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRevision {
    pub number: i32,
    pub kind: String,
    pub target: Option<String>,
    pub undoes: Option<i32>,
    /// The judgments it records, as JSON.
    pub judgment: String,
}

/// What the review of new data reads of a study (E04-REQ-80): its revisions, oldest first, and the
/// decisions they hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewRecord {
    pub revisions: Vec<ReviewRevision>,
    pub decisions: Vec<DecisionLine>,
}

/// A revision that moved a study to new shares (story 8): its target, which names the split and
/// its factor, and each fact in use that it replaced, with the one that took its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitRevision {
    pub number: i32,
    pub target: String,
    pub swaps: Vec<(Uuid, Uuid)>,
}

/// What became of an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// The new version of the study.
    Saved(i32),
    /// The caller does not hold the lock with this token (INV-3).
    NoLock,
    /// The study is at this version, not the one the entry names (E03-REQ-33).
    Stale(i32),
    /// The proposal that the entry accepts was decided first, by this decision.
    AlreadyDecided(crate::Decision),
    /// The study is archived (E03-REQ-192).
    Archived,
}

/// An editing session, open or ended (E03-REQ-34).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditSession {
    pub id: Uuid,
    pub member: String,
    pub started_at: Timestamp,
    pub ended_at: Option<Timestamp>,
    pub reason: Option<String>,
}

/// One revision of an editing session, for undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRevision {
    pub number: i32,
    pub kind: String,
    pub target: Option<String>,
    pub undoes: Option<i32>,
}

/// The provider tag of a figure typed by a member.
pub const TYPED: &str = "member";

async fn study_of(db: &mut PgConnection, security: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM studies WHERE security_id = $1")
        .bind(security)
        .fetch_optional(db)
        .await
}

#[allow(clippy::too_many_arguments)]
async fn insert_revision(
    db: &mut PgConnection,
    study: Uuid,
    number: i32,
    kind: &str,
    judgment: &str,
    rationale: Option<&str>,
    author: Uuid,
    now: Timestamp,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO study_revisions (id, study_id, number, kind, judgment, rationale, author_id, \
         created_at) VALUES ($1, $2, $3, $4, $5::jsonb, $6, $7, $8)",
    )
    .bind(id)
    .bind(study)
    .bind(number)
    .bind(kind)
    .bind(judgment)
    .bind(rationale)
    .bind(author)
    .bind(now.to_sqlx())
    .execute(db)
    .await?;
    Ok(id)
}

async fn pinned(db: &mut PgConnection, revision: Uuid) -> Result<Vec<Pinned>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT fact_id, tag FROM study_revision_facts WHERE revision_id = $1 ORDER BY fact_id",
    )
    .bind(revision)
    .fetch_all(db)
    .await?;
    rows.iter()
        .map(|r| {
            Ok(Pinned {
                fact: r.try_get("fact_id")?,
                tag: r.try_get("tag")?,
            })
        })
        .collect()
}

/// The latest validation of a study up to a revision number (all of them with `None`).
/// Its rereading is the latest up to `then`, the time of that revision.
async fn last_validation(
    db: &mut PgConnection,
    study: Uuid,
    up_to: Option<i32>,
    then: Option<Timestamp>,
) -> Result<Option<Validation>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT r.id, r.number, r.created_at, v.verdict::text AS verdict, \
         r.judgment::text AS judgment, r.rationale, m.name FROM study_revisions r \
         JOIN study_validations v ON v.revision_id = r.id \
         JOIN members m ON m.id = r.author_id \
         WHERE r.study_id = $1 AND ($2::integer IS NULL OR r.number <= $2) \
         ORDER BY r.number DESC LIMIT 1",
    )
    .bind(study)
    .bind(up_to)
    .fetch_optional(&mut *db)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let id: Uuid = row.try_get("id")?;
    let at: jiff_sqlx::Timestamp = row.try_get("created_at")?;
    let facts = pinned(db, id).await?.into_iter().map(|p| p.fact).collect();
    let rereading = crate::rereadings::rereadings_of(db, &[id], then)
        .await?
        .remove(&id);
    Ok(Some(Validation {
        number: row.try_get("number")?,
        author: row.try_get("name")?,
        at: at.to_jiff(),
        verdict: row.try_get("verdict")?,
        judgment: row.try_get("judgment")?,
        rationale: row.try_get("rationale")?,
        facts,
        rereading,
    }))
}

/// The open editing session of a study: the latest one, if it has no end. Its last input is the
/// latest of its start, its revisions and its activity signals (E03-REQ-55).
async fn editor(db: &mut PgConnection, study: Uuid) -> Result<Option<Editor>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT s.id, s.member_id, s.token, s.started_at, m.name, GREATEST(s.started_at, \
         (SELECT max(r.created_at) FROM study_revisions r WHERE r.session_id = s.id), \
         (SELECT max(a.at) FROM study_edit_activity a WHERE a.session_id = s.id)) AS last_input \
         FROM study_edit_sessions s JOIN members m ON m.id = s.member_id WHERE s.study_id = $1 \
         AND NOT EXISTS (SELECT FROM study_edit_session_ends e WHERE e.session_id = s.id) \
         ORDER BY s.started_at DESC, s.id DESC LIMIT 1",
    )
    .bind(study)
    .fetch_optional(db)
    .await?;
    row.map(|r| {
        let since: jiff_sqlx::Timestamp = r.try_get("started_at")?;
        let last: jiff_sqlx::Timestamp = r.try_get("last_input")?;
        Ok(Editor {
            session: r.try_get("id")?,
            member: r.try_get("member_id")?,
            token: r.try_get("token")?,
            name: r.try_get("name")?,
            since: since.to_jiff(),
            last_input: last.to_jiff(),
        })
    })
    .transpose()
}

/// The open session of each study being edited, as `editor` gives it for one study.
async fn open_editors(db: &mut PgConnection) -> Result<HashMap<Uuid, Editor>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT DISTINCT ON (s.study_id) s.study_id, s.id, s.member_id, s.token, s.started_at, \
         m.name, GREATEST(s.started_at, \
         (SELECT max(r.created_at) FROM study_revisions r WHERE r.session_id = s.id), \
         (SELECT max(a.at) FROM study_edit_activity a WHERE a.session_id = s.id)) AS last_input \
         FROM study_edit_sessions s JOIN members m ON m.id = s.member_id \
         WHERE NOT EXISTS (SELECT FROM study_edit_session_ends e WHERE e.session_id = s.id) \
         ORDER BY s.study_id, s.started_at DESC, s.id DESC",
    )
    .fetch_all(db)
    .await?;
    rows.iter()
        .map(|r| {
            let since: jiff_sqlx::Timestamp = r.try_get("started_at")?;
            let last: jiff_sqlx::Timestamp = r.try_get("last_input")?;
            Ok((
                r.try_get("study_id")?,
                Editor {
                    session: r.try_get("id")?,
                    member: r.try_get("member_id")?,
                    token: r.try_get("token")?,
                    name: r.try_get("name")?,
                    since: since.to_jiff(),
                    last_input: last.to_jiff(),
                },
            ))
        })
        .collect()
}

/// End the open session of a study when it had no input for the idle time (E03-REQ-57). It ends
/// at its last input plus that time, by nobody: the record is the same whenever it is written, so
/// no timer is needed. Called under the security's lock.
pub(crate) async fn release_if_idle(
    db: &mut PgConnection,
    study: Uuid,
    at: LockTime,
) -> Result<Option<Editor>, sqlx::Error> {
    let Some(open) = editor(db, study).await? else {
        return Ok(None);
    };
    let ends = open.last_input + at.idle;
    if ends > at.now {
        return Ok(Some(open));
    }
    end_session(db, open.session, "idle", None, ends).await?;
    Ok(None)
}

/// The symbol of a study's security, under the lock of that security: one write at a time.
pub(crate) async fn locked_study(
    db: &mut PgConnection,
    study: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    let row: Option<(String, Uuid)> = sqlx::query_as(
        "SELECT s.symbol, s.id FROM studies t JOIN securities s ON s.id = t.security_id \
         WHERE t.id = $1",
    )
    .bind(study)
    .fetch_optional(&mut *db)
    .await?;
    let Some((symbol, security)) = row else {
        return Ok(None);
    };
    lock(db, &symbol).await?;
    // Deleted while this one waited for the lock (E03-REQ-205): nothing to write to.
    let still: bool = sqlx::query_scalar("SELECT EXISTS (SELECT FROM studies WHERE id = $1)")
        .bind(study)
        .fetch_one(&mut *db)
        .await?;
    Ok(still.then_some(security))
}

async fn latest_number(db: &mut PgConnection, study: Uuid) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar("SELECT max(number) FROM study_revisions WHERE study_id = $1")
        .bind(study)
        .fetch_one(db)
        .await
}

async fn end_session(
    db: &mut PgConnection,
    session: Uuid,
    reason: &str,
    by: Option<Uuid>,
    now: Timestamp,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO study_edit_session_ends (session_id, ended_at, reason, ended_by) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(session)
    .bind(now.to_sqlx())
    .bind(reason)
    .bind(by)
    .execute(db)
    .await?;
    Ok(())
}

/// The rescaled revision of a study whose split a member confirms (E04-REQ-90 to 94), inside the
/// transaction of the confirmation, under the lock of the security. Refused when another member
/// holds the lock of the study (E04-REQ-96) or on another version. Only a value that a member
/// accepted, or its exact arithmetic, enters the study (INV-2, review of #335): each typed
/// per-share fact in use gives way to its value on the new shares, typed by the member; each
/// provider per-share fact in use either moves to the provider's restated revision, when that is
/// its exact rescale, or gives way to its exact rescale, stored before the fetched statements so
/// that the provider's other value comes after it and waits beside the study. Each keeps its tag,
/// and nothing is erased (INV-4). The member's open session holds the revision; without one, a
/// session is taken and ended in the same transaction.
pub(crate) async fn add_split_revision(
    db: &mut PgConnection,
    security: Uuid,
    split: Uuid,
    rescale: &StudyRescale<'_>,
    member: Uuid,
    at: LockTime,
    statements: Option<(&[NewFact], &str)>,
) -> Result<Result<i32, Confirmation>, sqlx::Error> {
    let now = at.now;
    let study = rescale.study;
    // An archived study is read only (E03-REQ-192): its split waits until it is brought back.
    if crate::archives::archiving(db, study).await?.is_some() {
        return Ok(Err(Confirmation::StudyArchived));
    }
    let open = release_if_idle(db, study, at).await?;
    if let Some(open) = open.as_ref().filter(|o| o.member != member) {
        return Ok(Err(Confirmation::Locked {
            by: open.name.clone(),
            since: open.since,
        }));
    }
    let latest = latest_number(db, study).await?;
    if latest != rescale.expected {
        return Ok(Err(Confirmation::Stale));
    }
    let last: Uuid =
        sqlx::query_scalar("SELECT id FROM study_revisions WHERE study_id = $1 AND number = $2")
            .bind(study)
            .bind(latest)
            .fetch_one(&mut *db)
            .await?;
    let mut pins = pinned(db, last).await?;
    let ids: Vec<Uuid> = pins.iter().map(|p| p.fact).collect();
    let used: Vec<(Uuid, String, String, String)> =
        sqlx::query_as("SELECT id, kind, period, currency FROM facts WHERE id = ANY($1)")
            .bind(&ids)
            .fetch_all(&mut *db)
            .await?;
    let figure = |id: Uuid| used.iter().find(|u| u.0 == id);
    // The exact rescales first: a provider value stored after one of them waits beside it.
    let mut moved = Vec::new();
    for pin in &mut pins {
        let Some((_, kind, period, currency)) = figure(pin.fact) else {
            continue;
        };
        if let Some((_, exact)) = rescale.provider.iter().find(|(id, _)| *id == pin.fact) {
            match exact {
                Some(value) => {
                    let id = Uuid::now_v7();
                    sqlx::query(
                        "INSERT INTO facts (id, security_id, kind, period, revision, value, \
                         currency, provider, first_seen_at, member_id, rescaled_from, split_id) \
                         SELECT $1, $2, $3, $4, coalesce(max(revision), 0) + 1, $5, $6, $7, $8, \
                         $9, $10, $11 FROM facts WHERE security_id = $2 AND kind = $3 \
                         AND period = $4",
                    )
                    .bind(id)
                    .bind(security)
                    .bind(kind)
                    .bind(period)
                    .bind(value)
                    .bind(currency)
                    .bind(SPLIT_RESCALE)
                    .bind(now.to_sqlx())
                    .bind(member)
                    .bind(pin.fact)
                    .bind(split)
                    .execute(&mut *db)
                    .await?;
                    pin.fact = id;
                }
                None => moved.push((kind.clone(), period.clone())),
            }
        }
    }
    if let Some((facts, provider)) = statements {
        let origin = Origin::Member(Some(member));
        add_facts(db, security, facts, provider, origin, now).await?;
    }
    // A typed figure after the statements: the provider's value, restated or not, is the one the
    // member overrode already, and does not wait beside it.
    for pin in &mut pins {
        let Some((_, kind, period, currency)) = figure(pin.fact) else {
            continue;
        };
        if let Some((_, value)) = rescale.typed.iter().find(|(id, _)| *id == pin.fact) {
            let fact = NewFact {
                kind: kind.clone(),
                period: period.clone(),
                value: *value,
                currency: currency.clone(),
            };
            pin.fact = add_typed_fact(db, security, &fact, TYPED, member, now).await?;
            continue;
        }
        if !moved.contains(&(kind.clone(), period.clone())) {
            continue;
        }
        // The provider's restated revision: the latest it gave of the figure.
        let restated: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM facts WHERE security_id = $1 AND kind = $2 AND period = $3 \
             AND provider NOT IN ($4, $5) ORDER BY revision DESC LIMIT 1",
        )
        .bind(security)
        .bind(kind)
        .bind(period)
        .bind(TYPED)
        .bind(SPLIT_RESCALE)
        .fetch_optional(&mut *db)
        .await?;
        if let Some(id) = restated {
            pin.fact = id;
        }
    }
    let (session, taken) = match open {
        Some(open) => (open.session, false),
        None => {
            let session = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO study_edit_sessions (id, study_id, member_id, token, started_at) \
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(session)
            .bind(study)
            .bind(member)
            .bind(Uuid::new_v4())
            .bind(now.to_sqlx())
            .execute(&mut *db)
            .await?;
            (session, true)
        }
    };
    let number = latest + 1;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO study_revisions (id, study_id, number, kind, judgment, rationale, \
         author_id, created_at, session_id, target, basis) \
         VALUES ($1, $2, $3, 'split', $4::jsonb, $5, $6, $7, $8, $9, $10::jsonb)",
    )
    .bind(id)
    .bind(study)
    .bind(number)
    .bind(rescale.judgment)
    .bind(rescale.rationale)
    .bind(member)
    .bind(now.to_sqlx())
    .bind(session)
    .bind(rescale.target)
    .bind(rescale.basis)
    .execute(&mut *db)
    .await?;
    for pin in &pins {
        sqlx::query(
            "INSERT INTO study_revision_facts (revision_id, fact_id, tag) VALUES ($1, $2, $3)",
        )
        .bind(id)
        .bind(pin.fact)
        .bind(&pin.tag)
        .execute(&mut *db)
        .await?;
    }
    if taken {
        end_session(db, session, "finished", Some(member), now).await?;
    }
    Ok(Ok(number))
}

/// The splits in use, oldest first, and the same with the moment a member decided each.
pub type KnownSplits = (
    Vec<crate::FeedSplit>,
    Vec<(crate::FeedSplit, Option<Timestamp>)>,
);

impl Store {
    /// Give the lock of a study to a member: a new editing session with its token (E03-REQ-31,
    /// E03-REQ-34). A member who holds it already gets a new session; the old one ends `replaced`.
    pub async fn take_lock(
        &self,
        study: Uuid,
        member: Uuid,
        at: LockTime,
    ) -> Result<LockTaking, StoreError> {
        let now = at.now;
        let mut tx = self.pool.begin().await?;
        if locked_study(&mut tx, study).await?.is_none() {
            return Ok(LockTaking::UnknownStudy);
        }
        if crate::archives::archiving(&mut tx, study).await?.is_some() {
            return Ok(LockTaking::Archived);
        }
        if let Some(open) = release_if_idle(&mut tx, study, at).await? {
            if open.member != member {
                // An idle release found on the way is kept.
                tx.commit().await?;
                return Ok(LockTaking::Held {
                    by: open.name,
                    since: open.since,
                });
            }
            end_session(&mut tx, open.session, "replaced", Some(member), now).await?;
        }
        let token = Uuid::new_v4();
        let session = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO study_edit_sessions (id, study_id, member_id, token, started_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(session)
        .bind(study)
        .bind(member)
        .bind(token)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        let version = latest_number(&mut tx, study).await?;
        tx.commit().await?;
        Ok(LockTaking::Taken {
            session,
            token,
            version,
        })
    }

    /// Record the release of an idle lock, if the open session of a study had no input for the
    /// idle time (E03-REQ-57).
    pub async fn release_idle(&self, study: Uuid, at: LockTime) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        // Most reads find a lock with recent input, or none: they write nothing and wait for nobody.
        if editor(&mut tx, study)
            .await?
            .is_none_or(|open| open.last_input + at.idle > at.now)
        {
            return Ok(());
        }
        if locked_study(&mut tx, study).await?.is_some() {
            release_if_idle(&mut tx, study, at).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Count an activity signal of the holder as input (E03-REQ-54, E03-REQ-55). A signal closer
    /// than the gap to the last input adds no record, so a page cannot fill the table.
    pub async fn signal(
        &self,
        study: Uuid,
        member: Uuid,
        token: Uuid,
        at: LockTime,
    ) -> Result<Signal, StoreError> {
        let mut tx = self.pool.begin().await?;
        if locked_study(&mut tx, study).await?.is_none() {
            return Ok(Signal::UnknownStudy);
        }
        let Some(open) = release_if_idle(&mut tx, study, at).await? else {
            tx.commit().await?;
            return Ok(Signal::NoLock);
        };
        if open.member != member || open.token != token {
            tx.commit().await?;
            return Ok(Signal::NoLock);
        }
        let counted = at.now.duration_since(open.last_input) >= at.gap;
        if counted {
            sqlx::query("INSERT INTO study_edit_activity (session_id, at) VALUES ($1, $2)")
                .bind(open.session)
                .bind(at.now.to_sqlx())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(Signal::Counted(counted))
    }

    /// End another member's lock for an administrator (E03-REQ-61): the session that the
    /// administrator confirmed, only while it is the open one.
    pub async fn end_lock_of(
        &self,
        study: Uuid,
        session: Uuid,
        by: Uuid,
        at: LockTime,
    ) -> Result<AdminEnd, StoreError> {
        let mut tx = self.pool.begin().await?;
        if locked_study(&mut tx, study).await?.is_none() {
            return Ok(AdminEnd::UnknownStudy);
        }
        let open = release_if_idle(&mut tx, study, at).await?;
        let Some(open) = open.filter(|o| o.session == session) else {
            tx.commit().await?;
            return Ok(AdminEnd::NotOpen);
        };
        end_session(&mut tx, open.session, "administrator", Some(by), at.now).await?;
        tx.commit().await?;
        Ok(AdminEnd::Ended(open.name))
    }

    /// The lock and the version of a study, and the end of one session of this member if it has
    /// ended (E03-REQ-58, E03-REQ-64). `None` for an unknown study.
    pub async fn lock_state(
        &self,
        study: Uuid,
        member: Uuid,
        session: Option<Uuid>,
    ) -> Result<Option<LockState>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let latest: Option<(i32, String, String)> = sqlx::query_as(
            "SELECT r.number, m.name, s.symbol FROM study_revisions r \
             JOIN members m ON m.id = r.author_id JOIN studies t ON t.id = r.study_id \
             JOIN securities s ON s.id = t.security_id WHERE r.study_id = $1 ORDER BY r.number DESC LIMIT 1",
        )
        .bind(study)
        .fetch_optional(&mut *db)
        .await?;
        let Some((version, saved_by, symbol)) = latest else {
            return Ok(None);
        };
        let editor = editor(&mut db, study).await?;
        let ended = match session {
            None => None,
            Some(session) => {
                let row = sqlx::query(
                    "SELECT e.ended_at, e.reason, m.name FROM study_edit_session_ends e \
                     JOIN study_edit_sessions s ON s.id = e.session_id \
                     LEFT JOIN members m ON m.id = e.ended_by \
                     WHERE e.session_id = $1 AND s.study_id = $2 AND s.member_id = $3",
                )
                .bind(session)
                .bind(study)
                .bind(member)
                .fetch_optional(&mut *db)
                .await?;
                row.map(|r| {
                    let at: jiff_sqlx::Timestamp = r.try_get("ended_at")?;
                    Ok::<_, sqlx::Error>(SessionEnd {
                        at: at.to_jiff(),
                        reason: r.try_get("reason")?,
                        by: r.try_get("name")?,
                    })
                })
                .transpose()?
            }
        };
        Ok(Some(LockState {
            symbol,
            version,
            saved_by,
            editor,
            ended,
        }))
    }

    /// End the caller's editing session. `false` when this member holds no lock with this token.
    pub async fn end_lock(
        &self,
        study: Uuid,
        member: Uuid,
        token: Uuid,
        at: LockTime,
    ) -> Result<bool, StoreError> {
        let mut tx = self.pool.begin().await?;
        if locked_study(&mut tx, study).await?.is_none() {
            return Ok(false);
        }
        release_if_idle(&mut tx, study, at).await?;
        let Some(open) = self.holding(&mut tx, study, member, token).await? else {
            tx.commit().await?;
            return Ok(false);
        };
        end_session(&mut tx, open, "finished", Some(member), at.now).await?;
        tx.commit().await?;
        Ok(true)
    }

    /// The open session of a study when this member holds it with this token.
    async fn holding(
        &self,
        db: &mut PgConnection,
        study: Uuid,
        member: Uuid,
        token: Uuid,
    ) -> Result<Option<Uuid>, sqlx::Error> {
        let Some(open) = editor(db, study).await? else {
            return Ok(None);
        };
        let held: Uuid = sqlx::query_scalar("SELECT token FROM study_edit_sessions WHERE id = $1")
            .bind(open.session)
            .fetch_one(db)
            .await?;
        Ok((open.member == member && held == token).then_some(open.session))
    }

    /// Add one confirmed entry as a new revision (E03-REQ-35), after checking in the same
    /// transaction that the member holds the lock with this token (E03-REQ-32) and that the study
    /// is at the version the entry names (E03-REQ-33). Nothing changes otherwise.
    pub async fn add_entry(
        &self,
        study: Uuid,
        member: Uuid,
        token: Uuid,
        expected: i32,
        entry: &NewEntry<'_>,
        at: LockTime,
    ) -> Result<Written, StoreError> {
        let now = at.now;
        let mut tx = self.pool.begin().await?;
        let Some(security) = locked_study(&mut tx, study).await? else {
            return Ok(Written::NoLock);
        };
        if crate::archives::archiving(&mut tx, study).await?.is_some() {
            return Ok(Written::Archived);
        }
        // An entry after the idle time finds the lock ended, never kept alive (E03-REQ-57).
        release_if_idle(&mut tx, study, at).await?;
        let Some(session) = self.holding(&mut tx, study, member, token).await? else {
            tx.commit().await?;
            return Ok(Written::NoLock);
        };
        let latest = latest_number(&mut tx, study).await?;
        if latest != expected {
            return Ok(Written::Stale(latest));
        }
        let mut facts = entry.facts.clone();
        if let Some(typed) = &entry.typed {
            let id = add_typed_fact(&mut tx, security, typed, TYPED, member, now).await?;
            if entry.pin_typed {
                facts.push(Pinned {
                    fact: id,
                    tag: None,
                });
            }
        }
        let number = latest + 1;
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO study_revisions (id, study_id, number, kind, judgment, rationale, \
             author_id, created_at, session_id, target, undoes, basis) \
             VALUES ($1, $2, $3, $4, $5::jsonb, $6, $7, $8, $9, $10, $11, $12::jsonb)",
        )
        .bind(id)
        .bind(study)
        .bind(number)
        .bind(entry.kind)
        .bind(entry.judgment)
        .bind(entry.rationale)
        .bind(member)
        .bind(now.to_sqlx())
        .bind(session)
        .bind(entry.target)
        .bind(entry.undoes)
        .bind(entry.basis)
        .execute(&mut *tx)
        .await?;
        if let Some(verdict) = entry.validation {
            sqlx::query(
                "INSERT INTO study_validations (revision_id, verdict) VALUES ($1, $2::jsonb)",
            )
            .bind(id)
            .bind(verdict)
            .execute(&mut *tx)
            .await?;
        }
        if let Some(proposal) = entry.proposal {
            // The key of the table decides between two members at once: the first one stays.
            let added = sqlx::query(
                "INSERT INTO judgment_decisions (proposal_id, member_id, kind, decided_at, \
                 revision_id) VALUES ($1, $2, 'accepted', $3, $4) ON CONFLICT DO NOTHING",
            )
            .bind(proposal)
            .bind(member)
            .bind(now.to_sqlx())
            .bind(id)
            .execute(&mut *tx)
            .await?;
            if added.rows_affected() == 0 {
                drop(tx);
                let mut db = self.pool.acquire().await?;
                let first = crate::proposals::judgment_decision(&mut db, proposal).await?;
                let first = first.ok_or(sqlx::Error::RowNotFound)?;
                return Ok(Written::AlreadyDecided(first));
            }
        }
        if let Some(decision) = entry.decision {
            sqlx::query(
                "INSERT INTO study_fact_decisions (revision_id, fact_id, decision, \
                 replaced_fact_id) VALUES ($1, $2, $3, $4)",
            )
            .bind(id)
            .bind(decision.fact)
            .bind(if decision.applied {
                "applied"
            } else {
                "declined"
            })
            .bind(decision.replaced)
            .execute(&mut *tx)
            .await?;
        }
        for pinned in &facts {
            sqlx::query(
                "INSERT INTO study_revision_facts (revision_id, fact_id, tag) VALUES ($1, $2, $3)",
            )
            .bind(id)
            .bind(pinned.fact)
            .bind(&pinned.tag)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(Written::Saved(number))
    }

    /// The state a revision of a study records, if it exists.
    pub async fn revision_state(
        &self,
        study: Uuid,
        number: i32,
    ) -> Result<Option<RevisionState>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let row = sqlx::query(
            "SELECT id, judgment::text AS judgment, rationale, basis::text AS basis \
             FROM study_revisions WHERE study_id = $1 AND number = $2",
        )
        .bind(study)
        .bind(number)
        .fetch_optional(&mut *db)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let id: Uuid = row.try_get("id")?;
        Ok(Some(RevisionState {
            number,
            judgment: row.try_get("judgment")?,
            rationale: row.try_get("rationale")?,
            basis: row.try_get("basis")?,
            facts: pinned(&mut db, id).await?,
        }))
    }

    /// The revisions of an editing session, oldest first.
    pub async fn session_revisions(
        &self,
        session: Uuid,
    ) -> Result<Vec<SessionRevision>, StoreError> {
        let rows = sqlx::query(
            "SELECT number, kind, target, undoes FROM study_revisions WHERE session_id = $1 \
             ORDER BY number",
        )
        .bind(session)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(SessionRevision {
                    number: r.try_get("number")?,
                    kind: r.try_get("kind")?,
                    target: r.try_get("target")?,
                    undoes: r.try_get("undoes")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// The revisions of a study, oldest first, and the decisions on new facts that they hold
    /// (E04-REQ-80).
    pub async fn review_record(&self, study: Uuid) -> Result<ReviewRecord, StoreError> {
        let mut db = self.pool.acquire().await?;
        let rows = sqlx::query(
            "SELECT number, kind, target, undoes, judgment::text AS judgment FROM study_revisions \
             WHERE study_id = $1 ORDER BY number",
        )
        .bind(study)
        .fetch_all(&mut *db)
        .await?;
        let revisions = rows
            .iter()
            .map(|r| {
                Ok(ReviewRevision {
                    number: r.try_get("number")?,
                    kind: r.try_get("kind")?,
                    target: r.try_get("target")?,
                    undoes: r.try_get("undoes")?,
                    judgment: r.try_get("judgment")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()?;
        let rows = sqlx::query(
            "SELECT r.number, d.fact_id, d.decision, d.replaced_fact_id \
             FROM study_fact_decisions d JOIN study_revisions r ON r.id = d.revision_id \
             WHERE r.study_id = $1 ORDER BY r.number",
        )
        .bind(study)
        .fetch_all(&mut *db)
        .await?;
        let decisions = rows
            .iter()
            .map(|r| {
                let decision: String = r.try_get("decision")?;
                Ok(DecisionLine {
                    number: r.try_get("number")?,
                    decision: FactDecision {
                        fact: r.try_get("fact_id")?,
                        applied: decision == "applied",
                        replaced: r.try_get("replaced_fact_id")?,
                    },
                })
            })
            .collect::<Result<_, sqlx::Error>>()?;
        Ok(ReviewRecord {
            revisions,
            decisions,
        })
    }

    /// The revisions that moved a study to new shares, oldest first, each with the facts it
    /// replaced: the same figure (kind and period) pinned before it under another revision.
    pub async fn split_revisions(&self, study: Uuid) -> Result<Vec<SplitRevision>, StoreError> {
        type Row = (i32, Option<String>, Option<Uuid>, Option<Uuid>);
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT r.number, r.target, s.old_id, s.new_id FROM study_revisions r \
             JOIN study_revisions p ON p.study_id = r.study_id AND p.number = r.number - 1 \
             LEFT JOIN LATERAL (SELECT pb.fact_id AS old_id, pa.fact_id AS new_id \
               FROM study_revision_facts pb JOIN facts fb ON fb.id = pb.fact_id \
               JOIN study_revision_facts pa ON pa.revision_id = r.id \
               JOIN facts fa ON fa.id = pa.fact_id AND fa.kind = fb.kind \
                 AND fa.period = fb.period \
               WHERE pb.revision_id = p.id AND pa.fact_id <> pb.fact_id) s ON true \
             WHERE r.study_id = $1 AND r.kind = 'split' ORDER BY r.number, s.old_id",
        )
        .bind(study)
        .fetch_all(&self.pool)
        .await?;
        let mut out: Vec<SplitRevision> = Vec::new();
        for (number, target, old, new) in rows {
            if out.last().is_none_or(|r| r.number != number) {
                out.push(SplitRevision {
                    number,
                    target: target.unwrap_or_default(),
                    swaps: Vec::new(),
                });
            }
            if let (Some(old), Some(new), Some(last)) = (old, new, out.last_mut()) {
                last.swaps.push((old, new));
            }
        }
        Ok(out)
    }

    /// The splits that rebase prices now, oldest first (E04-REQ-26): a price stored before one of
    /// them is on the old shares.
    pub async fn splits_in_use(
        &self,
        symbol: &str,
        now: Timestamp,
    ) -> Result<Vec<crate::FeedSplit>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let Some(id) = security(&mut db, symbol).await? else {
            return Ok(Vec::new());
        };
        Ok(crate::splits::accepted_splits(&mut db, id, now).await?)
    }

    /// The splits in use of a security, each with the moment a member decided it, if any.
    pub async fn decided_splits(
        &self,
        symbol: &str,
        now: Timestamp,
    ) -> Result<Vec<(crate::FeedSplit, Option<Timestamp>)>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let Some(id) = security(&mut db, symbol).await? else {
            return Ok(Vec::new());
        };
        Ok(crate::splits::decided_splits(&mut db, id, now, false).await?)
    }

    /// The splits of a security as they were known at `then` (E01-REQ-37): those in use, oldest
    /// first, and the same with the moment a member decided each. Entries first seen, listings
    /// seen and decisions taken later are left out.
    pub async fn splits_known_at(
        &self,
        symbol: &str,
        then: Timestamp,
    ) -> Result<KnownSplits, StoreError> {
        let mut db = self.pool.acquire().await?;
        let Some(id) = security(&mut db, symbol).await? else {
            return Ok((Vec::new(), Vec::new()));
        };
        let in_use = crate::splits::accepted_splits_known(&mut db, id, then, true).await?;
        let decided = crate::splits::decided_splits(&mut db, id, then, true).await?;
        Ok((in_use, decided))
    }

    /// Every editing session of a study, oldest first (E03-REQ-34).
    pub async fn edit_sessions(&self, study: Uuid) -> Result<Vec<EditSession>, StoreError> {
        let rows = sqlx::query(
            "SELECT s.id, m.name, s.started_at, e.ended_at, e.reason \
             FROM study_edit_sessions s JOIN members m ON m.id = s.member_id \
             LEFT JOIN study_edit_session_ends e ON e.session_id = s.id \
             WHERE s.study_id = $1 ORDER BY s.started_at, s.id",
        )
        .bind(study)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                let started: jiff_sqlx::Timestamp = r.try_get("started_at")?;
                let ended: Option<jiff_sqlx::Timestamp> = r.try_get("ended_at")?;
                Ok(EditSession {
                    id: r.try_get("id")?,
                    member: r.try_get("name")?,
                    started_at: started.to_jiff(),
                    ended_at: ended.map(|e| e.to_jiff()),
                    reason: r.try_get("reason")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// The revisions of a study, oldest first: number, author, target. For checks.
    pub async fn revision_authors(
        &self,
        study: Uuid,
    ) -> Result<Vec<(i32, String, Option<String>)>, StoreError> {
        Ok(sqlx::query_as(
            "SELECT r.number, m.name, r.target FROM study_revisions r \
             JOIN members m ON m.id = r.author_id WHERE r.study_id = $1 ORDER BY r.number",
        )
        .bind(study)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Create the study of a security, or give the one it has (E03-REQ-16). A study from a fetch
    /// uses the latest revision of each yearly fact (E03-REQ-17, E03-REQ-25).
    pub async fn create_study(
        &self,
        new: &NewStudy<'_>,
        member: Uuid,
        now: Timestamp,
    ) -> Result<Creation, StoreError> {
        let mut tx = self.pool.begin().await?;
        lock(&mut tx, new.symbol).await?;
        let security = match security(&mut tx, new.symbol).await? {
            Some(id) => id,
            None if new.from_facts => return Ok(Creation::UnknownSecurity),
            None => {
                let Some(_) = new.quote_currency else {
                    return Ok(Creation::NoCurrency);
                };
                insert_security(&mut tx, new.symbol, now).await?
            }
        };
        if let Some(id) = study_of(&mut tx, security).await? {
            return Ok(Creation::Existing(id));
        }
        let profile = latest_profile(&mut tx, security).await?;
        if new.from_facts && profile.is_none() {
            return Ok(Creation::UnknownSecurity);
        }
        // What the provider says of the company wins over what a member typed for an empty study.
        let (name, quote, statements) = match &profile {
            Some(p) => (
                p.name.clone(),
                p.quote_currency.clone(),
                p.statement_currency.clone(),
            ),
            None => match new.quote_currency {
                Some(quote) => (
                    new.company_name.map(str::to_string),
                    quote.to_string(),
                    None,
                ),
                None => return Ok(Creation::NoCurrency),
            },
        };
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO studies (id, security_id, company_name, quote_currency, \
             statement_currency, created_by, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(security)
        .bind(&name)
        .bind(&quote)
        .bind(&statements)
        .bind(member)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        let revision =
            insert_revision(&mut tx, id, 1, "created", new.judgment, None, member, now).await?;
        if new.from_facts {
            sqlx::query(
                "INSERT INTO study_revision_facts (revision_id, fact_id) \
                 SELECT $1, f.id FROM (SELECT DISTINCT ON (kind, period) id, kind FROM facts \
                   WHERE security_id = $2 ORDER BY kind, period, revision DESC) f \
                 WHERE f.kind = ANY($3)",
            )
            .bind(revision)
            .bind(security)
            .bind(&YEARLY_KINDS[..])
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(Creation::Created(id))
    }

    /// Add a revision with these judgments; it uses the same facts as the one before. `None` when
    /// there is no such study.
    #[cfg(feature = "testing")]
    pub async fn add_study_revision(
        &self,
        study: Uuid,
        kind: &str,
        judgment: &str,
        rationale: Option<&str>,
        author: Uuid,
        now: Timestamp,
    ) -> Result<Option<i32>, StoreError> {
        let mut tx = self.pool.begin().await?;
        let symbol: Option<String> = sqlx::query_scalar(
            "SELECT s.symbol FROM studies t JOIN securities s ON s.id = t.security_id \
             WHERE t.id = $1",
        )
        .bind(study)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(symbol) = symbol else {
            return Ok(None);
        };
        lock(&mut tx, &symbol).await?;
        let (last, number): (Uuid, i32) = sqlx::query_as(
            "SELECT id, number FROM study_revisions WHERE study_id = $1 \
             ORDER BY number DESC LIMIT 1",
        )
        .bind(study)
        .fetch_one(&mut *tx)
        .await?;
        let revision = insert_revision(
            &mut tx,
            study,
            number + 1,
            kind,
            judgment,
            rationale,
            author,
            now,
        )
        .await?;
        sqlx::query(
            "INSERT INTO study_revision_facts (revision_id, fact_id, tag) \
             SELECT $1, fact_id, tag FROM study_revision_facts WHERE revision_id = $2",
        )
        .bind(revision)
        .bind(last)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Some(number + 1))
    }

    /// The study of a security, if it has one.
    pub async fn study_of(&self, symbol: &str) -> Result<Option<Uuid>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let Some(security) = security(&mut db, symbol).await? else {
            return Ok(None);
        };
        Ok(study_of(&mut db, security).await?)
    }

    /// Every study, by symbol, with its latest state, its latest validation and its editor
    /// (E03-REQ-20). A fixed number of queries, whatever the number of studies.
    pub async fn studies(&self) -> Result<Vec<StudyLine>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let rows = sqlx::query(
            "SELECT t.id, s.symbol, t.company_name, m.name AS created_by, t.created_at \
             FROM studies t JOIN securities s ON s.id = t.security_id \
             JOIN members m ON m.id = t.created_by ORDER BY s.symbol",
        )
        .fetch_all(&mut *db)
        .await?;
        // The latest revision of each study.
        let latest = sqlx::query(
            "SELECT DISTINCT ON (study_id) study_id, id, number, judgment::text AS judgment, \
             rationale, basis::text AS basis FROM study_revisions \
             ORDER BY study_id, number DESC",
        )
        .fetch_all(&mut *db)
        .await?;
        // The latest validation of each validated study.
        let validations = sqlx::query(
            "SELECT DISTINCT ON (r.study_id) r.study_id, r.id, r.number, r.created_at, \
             v.verdict::text AS verdict, r.judgment::text AS judgment, r.rationale, m.name \
             FROM study_revisions r JOIN study_validations v ON v.revision_id = r.id \
             JOIN members m ON m.id = r.author_id ORDER BY r.study_id, r.number DESC",
        )
        .fetch_all(&mut *db)
        .await?;
        // The facts that those revisions pin, in one read.
        let mut revisions: Vec<Uuid> = Vec::with_capacity(latest.len() + validations.len());
        for r in latest.iter().chain(validations.iter()) {
            revisions.push(r.try_get("id")?);
        }
        let pins = sqlx::query(
            "SELECT revision_id, fact_id, tag FROM study_revision_facts \
             WHERE revision_id = ANY($1) ORDER BY revision_id, fact_id",
        )
        .bind(&revisions)
        .fetch_all(&mut *db)
        .await?;
        let mut pinned: HashMap<Uuid, Vec<Pinned>> = HashMap::new();
        for r in &pins {
            pinned
                .entry(r.try_get("revision_id")?)
                .or_default()
                .push(Pinned {
                    fact: r.try_get("fact_id")?,
                    tag: r.try_get("tag")?,
                });
        }
        let mut states: HashMap<Uuid, RevisionState> = HashMap::new();
        for r in &latest {
            let id: Uuid = r.try_get("id")?;
            states.insert(
                r.try_get("study_id")?,
                RevisionState {
                    number: r.try_get("number")?,
                    judgment: r.try_get("judgment")?,
                    rationale: r.try_get("rationale")?,
                    basis: r.try_get("basis")?,
                    facts: pinned.get(&id).cloned().unwrap_or_default(),
                },
            );
        }
        let validation_ids = validations
            .iter()
            .map(|r| r.try_get("id"))
            .collect::<Result<Vec<Uuid>, _>>()?;
        let mut rereadings =
            crate::rereadings::rereadings_of(&mut db, &validation_ids, None).await?;
        let mut validated: HashMap<Uuid, Validation> = HashMap::new();
        for r in &validations {
            let id: Uuid = r.try_get("id")?;
            let at: jiff_sqlx::Timestamp = r.try_get("created_at")?;
            validated.insert(
                r.try_get("study_id")?,
                Validation {
                    number: r.try_get("number")?,
                    author: r.try_get("name")?,
                    at: at.to_jiff(),
                    verdict: r.try_get("verdict")?,
                    judgment: r.try_get("judgment")?,
                    rationale: r.try_get("rationale")?,
                    facts: pinned
                        .get(&id)
                        .map(|p| p.iter().map(|p| p.fact).collect())
                        .unwrap_or_default(),
                    rereading: rereadings.remove(&id),
                },
            );
        }
        let mut editors = open_editors(&mut db).await?;
        let notes: HashMap<Uuid, i64> =
            sqlx::query_as("SELECT study_id, count(*) FROM study_notes GROUP BY study_id")
                .fetch_all(&mut *db)
                .await?
                .into_iter()
                .collect();
        let archived = sqlx::query(
            "SELECT a.study_id, m.name, a.happened_at, a.reason FROM archived_studies a \
             JOIN members m ON m.id = a.member_id",
        )
        .fetch_all(&mut *db)
        .await?;
        let mut archived: HashMap<Uuid, crate::Archiving> = archived
            .iter()
            .map(|r| {
                let at: jiff_sqlx::Timestamp = r.try_get("happened_at")?;
                Ok::<_, sqlx::Error>((
                    r.try_get("study_id")?,
                    crate::Archiving {
                        by: r.try_get("name")?,
                        at: at.to_jiff(),
                        reason: r.try_get("reason")?,
                    },
                ))
            })
            .collect::<Result<_, _>>()?;
        let mut lines = Vec::with_capacity(rows.len());
        for r in &rows {
            let id: Uuid = r.try_get("id")?;
            let at: jiff_sqlx::Timestamp = r.try_get("created_at")?;
            let latest = states
                .remove(&id)
                .ok_or_else(|| sqlx::Error::Protocol(format!("study {id} has no revision")))?;
            lines.push(StudyLine {
                id,
                symbol: r.try_get("symbol")?,
                company_name: r.try_get("company_name")?,
                created_by: r.try_get("created_by")?,
                created_at: at.to_jiff(),
                latest,
                validation: validated.remove(&id),
                editor: editors.remove(&id),
                notes: notes.get(&id).copied().unwrap_or(0),
                archived: archived.remove(&id),
            });
        }
        Ok(lines)
    }

    /// The yearly facts of every study's security, every revision, the facts that its latest
    /// revision pins, and the facts that a member declined for it in a revision not undone
    /// (E04-REQ-66, 68, 75). Three reads, whatever the number of studies.
    pub async fn yearly_facts_of_studies(&self) -> Result<StudyFacts, StoreError> {
        let mut db = self.pool.acquire().await?;
        let rows = sqlx::query(
            "SELECT t.id AS study_id, f.id, f.kind, f.period, f.revision, f.provider \
             FROM studies t JOIN facts f ON f.security_id = t.security_id \
             WHERE f.kind = ANY($1) ORDER BY t.id, f.kind, f.period, f.revision",
        )
        .bind(&YEARLY_KINDS[..])
        .fetch_all(&mut *db)
        .await?;
        let mut studies: StudyFacts = HashMap::new();
        for r in &rows {
            let fact = YearlyFact {
                id: r.try_get("id")?,
                kind: r.try_get("kind")?,
                period: r.try_get("period")?,
                revision: r.try_get("revision")?,
                provider: r.try_get("provider")?,
            };
            studies
                .entry(r.try_get("study_id")?)
                .or_default()
                .0
                .push(fact);
        }
        let pins: Vec<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT r.study_id, p.fact_id FROM (SELECT DISTINCT ON (study_id) study_id, id \
               FROM study_revisions ORDER BY study_id, number DESC) r \
             JOIN study_revision_facts p ON p.revision_id = r.id",
        )
        .fetch_all(&mut *db)
        .await?;
        for (study, fact) in pins {
            studies.entry(study).or_default().1.insert(fact);
        }
        let declined: Vec<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT r.study_id, d.fact_id FROM study_fact_decisions d \
             JOIN study_revisions r ON r.id = d.revision_id \
             WHERE d.decision = 'declined' AND NOT EXISTS (SELECT 1 FROM study_revisions u \
               WHERE u.study_id = r.study_id AND u.kind = 'undo' AND u.undoes = r.number)",
        )
        .fetch_all(&mut *db)
        .await?;
        for (study, fact) in declined {
            studies.entry(study).or_default().2.insert(fact);
        }
        Ok(studies)
    }

    /// The verdict of the latest validation of each validated study, as JSON (E03-REQ-13).
    pub async fn last_validations(&self) -> Result<HashMap<Uuid, String>, StoreError> {
        let rows: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT DISTINCT ON (r.study_id) r.study_id, COALESCE((SELECT g.verdict::text \
             FROM validation_migrations g WHERE g.revision_id = r.id AND g.verdict IS NOT NULL \
             ORDER BY g.migrated_at DESC, g.id DESC LIMIT 1), v.verdict::text) FROM study_revisions r \
             JOIN study_validations v ON v.revision_id = r.id ORDER BY r.study_id, r.number DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().collect())
    }

    /// A study with its latest revision and the facts of its security.
    pub async fn study(&self, id: Uuid) -> Result<Option<StoredStudy>, StoreError> {
        self.study_up_to(id, None).await
    }

    /// A study as revision `number` left it, for reading (E03-REQ-114): its judgments and the
    /// facts it used, the facts known at its time, the validation in force then, and no editor.
    /// `None` when the study or that revision does not exist.
    pub async fn study_at(&self, id: Uuid, number: i32) -> Result<Option<StoredStudy>, StoreError> {
        self.study_up_to(id, Some(number)).await
    }

    async fn study_up_to(
        &self,
        id: Uuid,
        number: Option<i32>,
    ) -> Result<Option<StoredStudy>, StoreError> {
        let mut db = self.pool.acquire().await?;
        let row = sqlx::query(
            "SELECT t.*, s.symbol, m.name AS creator FROM studies t \
             JOIN securities s ON s.id = t.security_id JOIN members m ON m.id = t.created_by \
             WHERE t.id = $1",
        )
        .bind(id)
        .fetch_optional(&mut *db)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let security: Uuid = row.try_get("security_id")?;
        let revision = sqlx::query(
            "SELECT r.*, r.judgment::text AS judgment_text, r.basis::text AS basis_text, \
             m.name AS author FROM study_revisions r JOIN members m ON m.id = r.author_id \
             WHERE r.study_id = $1 AND ($2::integer IS NULL OR r.number = $2) \
             ORDER BY r.number DESC LIMIT 1",
        )
        .bind(id)
        .bind(number)
        .fetch_optional(&mut *db)
        .await?;
        let Some(revision) = revision else {
            return Ok(None);
        };
        let revision_id: Uuid = revision.try_get("id")?;
        let at: jiff_sqlx::Timestamp = revision.try_get("created_at")?;
        let at = at.to_jiff();
        let pinned = pinned(&mut db, revision_id).await?;
        let used = pinned.iter().map(|p| p.fact).collect();
        let tags = pinned
            .into_iter()
            .filter_map(|p| Some((p.fact, p.tag?)))
            .collect();
        // The profile and the facts known when the revision was written, for an earlier one.
        let then = number.map(|_| at);
        let profile = profile_up_to(&mut db, security, then).await?;
        // For an earlier revision, the facts known when it was written: its price and trailing EPS
        // were the latest of then.
        let facts = facts_of_study(&mut db, security, then).await?;
        let editor = match number {
            None => editor(&mut db, id).await?,
            // An earlier revision is for reading: nobody edits it.
            Some(_) => None,
        };
        let validation = last_validation(&mut db, id, number, then).await?;
        // The interim periods known when the revision was written: an update alone never makes a
        // figure of the study suspicious, and an earlier revision reads them as they were.
        let interims = crate::updates::interims_of(&mut db, security, Some(at)).await?;
        let created: jiff_sqlx::Timestamp = row.try_get("created_at")?;
        let archived = crate::archives::archiving(&mut db, id).await?;
        Ok(Some(StoredStudy {
            id,
            symbol: row.try_get("symbol")?,
            company_name: row.try_get("company_name")?,
            exchange: profile.as_ref().and_then(|p| p.exchange.clone()),
            quote_currency: row.try_get("quote_currency")?,
            statement_currency: row.try_get("statement_currency")?,
            provider_quote_currency: profile.as_ref().map(|p| p.quote_currency.clone()),
            provider_statement_currency: profile
                .as_ref()
                .and_then(|p| p.statement_currency.clone()),
            fetched: profile.is_some(),
            listing_subunit: profile.and_then(|p| p.listing_subunit),
            created_by: row.try_get("creator")?,
            created_by_id: row.try_get("created_by")?,
            created_at: created.to_jiff(),
            revision: Revision {
                number: revision.try_get("number")?,
                kind: revision.try_get("kind")?,
                judgment: revision.try_get("judgment_text")?,
                rationale: revision.try_get("rationale")?,
                basis: revision.try_get("basis_text")?,
                author: revision.try_get("author")?,
                at,
            },
            used,
            tags,
            facts,
            editor,
            validation,
            interims,
            archived,
        }))
    }

    /// Keep a section of a study folded or open for a member (E03-REQ-22).
    pub async fn set_fold(
        &self,
        member: Uuid,
        study: Uuid,
        section: i16,
        folded: bool,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO study_folds (member_id, study_id, section, folded) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (member_id, study_id, section) DO UPDATE SET folded = EXCLUDED.folded",
        )
        .bind(member)
        .bind(study)
        .bind(section)
        .bind(folded)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The sections of a study that a member keeps folded.
    pub async fn folded(&self, member: Uuid, study: Uuid) -> Result<Vec<i16>, StoreError> {
        Ok(sqlx::query_scalar(
            "SELECT section FROM study_folds WHERE member_id = $1 AND study_id = $2 AND folded \
             ORDER BY section",
        )
        .bind(member)
        .bind(study)
        .fetch_all(&self.pool)
        .await?)
    }
}
