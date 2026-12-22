//! Entry of figures and judgments (E03-REQ-31 to 51), and undo inside an editing session
//! (E03-REQ-67).
//!
//! A member takes the lock of a study and receives a token. Every entry names that token and the
//! version of the study it was made on; the store checks both in the write transaction (AD-8) and
//! adds one whole revision with its author (AD-9). Judgments are written only here, by a signed-in
//! member's command (INV-1).

use crate::studies::{Reading, StudyView};
use crate::{Caller, Permission, Refusal, Services};
use jiff::{SignedDuration, Timestamp};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::str::FromStr;
use steadyinvest_contract::{ForecastLowOption, Judgment, Money};
use steadyinvest_core::METHOD_VERSION;
use steadyinvest_store::{
    AdminEnd, Fact, FactDecision, LockTaking, LockTime, NewEntry, NewFact, OpenSplit, Pinned,
    SessionEnd, Signal, StoredStudy, Written, YEARLY_KINDS,
};
use uuid::Uuid;

/// A lock ends after this long without input from its holder (AD-8, E03-REQ-57).
pub const IDLE: SignedDuration = SignedDuration::from_mins(15);
/// The page sends an activity signal at most once every 30 seconds (E03-REQ-54); the server
/// records one at most every 15 seconds, whatever a page sends.
pub const SIGNAL_GAP: SignedDuration = SignedDuration::from_secs(15);

/// The longest rationale, in characters.
pub const RATIONALE_MAX: usize = 4000;
/// The decimal judgments a member types (E03-REQ-45, E03-REQ-46).
pub(crate) const DECIMAL_JUDGMENTS: [&str; 8] = [
    "judged_avg_high_pe",
    "judged_avg_low_pe",
    "estimated_high_eps",
    "estimated_low_eps",
    "projected_sales_growth_pct",
    "projected_eps_growth_pct",
    "recent_severe_low",
    "present_full_year_dividend",
];
/// Every judgment that has a basis (E03-REQ-50).
const JUDGMENTS: [&str; 12] = [
    "judged_avg_high_pe",
    "judged_avg_low_pe",
    "estimated_high_eps",
    "estimated_low_eps",
    "projected_sales_growth_pct",
    "projected_eps_growth_pct",
    "recent_severe_low",
    "present_full_year_dividend",
    "forecast_low_option",
    "excluded_years",
    "projection_start",
    "rationale",
];
const YEARS: std::ops::RangeInclusive<i32> = 1900..=2200;
/// The judgments that a line proposes (AD-6).
const PROPOSED: [&str; 2] = ["projected_sales_growth_pct", "projected_eps_growth_pct"];
/// The judgments drawn as lines that a member drags on the charts (E03-REQ-85).
const LINES: [&str; 4] = [
    "judged_avg_high_pe",
    "judged_avg_low_pe",
    "projected_sales_growth_pct",
    "projected_eps_growth_pct",
];

/// One confirmed entry of the lock holder.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Entry {
    /// A yearly figure typed, or cleared with `None` (E03-REQ-35, E03-REQ-44).
    Figure {
        figure: String,
        year: i32,
        value: Option<String>,
    },
    /// ✓ set on one cell, or cleared: a cleared ✓ is "to review" (E03-REQ-41, E03-REQ-43).
    Check {
        figure: String,
        year: i32,
        checked: bool,
    },
    /// A decimal judgment, or cleared with `None` (E03-REQ-45, E03-REQ-46).
    Judgment {
        field: String,
        value: Option<String>,
    },
    /// The forecast-low option, `a` to `d` (E03-REQ-46).
    Option { letter: String },
    /// The starting point of the projections (E01-REQ-23): `trailing_twelve_months`,
    /// `latest_fiscal_year` or `trend_line`.
    Start { basis: String },
    /// A year left out of the lines, or taken back (E03-REQ-47).
    Excluded { year: i32, excluded: bool },
    /// The rationale (E03-REQ-48).
    Rationale { text: String },
    /// A price typed by the member (E03-REQ-44).
    Price { value: String },
    /// The proposed growth of a line taken as the member's judgment (E03-REQ-72): the server
    /// calculates it again; the page names only the field.
    Accept { field: String },
    /// A waiting fact revision applied: the study uses it in place of the one before (E04-REQ-74).
    /// `fact` names the revision the member saw: a newer one is refused, never applied unseen.
    Apply {
        figure: String,
        year: i32,
        fact: Uuid,
    },
    /// A waiting fact revision declined: it waits no more (E04-REQ-75).
    Decline {
        figure: String,
        year: i32,
        fact: Uuid,
    },
    /// A judgment that the verdict uses, confirmed unchanged after new data (E04-REQ-79).
    Confirm { field: String },
}

/// The lock given to a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockTaken {
    /// The editing session: a tab compares it with the open one (E03-REQ-60).
    pub session: Uuid,
    pub token: Uuid,
    pub version: i32,
}

/// Who holds the lock, as one member may see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockHolder {
    pub name: String,
    pub since: Timestamp,
    /// The caller holds it, perhaps in another tab.
    pub you: bool,
    /// The session, for its holder and for an administrator.
    pub session: Option<Uuid>,
    /// When the lock ends without more input (E03-REQ-56), for its holder only.
    pub ends_at: Option<Timestamp>,
    /// The holder's last input, for an administrator (E03-REQ-62) and the holder.
    pub last_input: Option<Timestamp>,
}

/// The lock and the version of a study, as a page asks for them every 5 seconds (E03-REQ-64).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockView {
    pub version: i32,
    /// The author of the latest revision (E03-REQ-66).
    pub saved_by: String,
    /// The clock of the server, so that a page counts from it and not from its own.
    pub now: Timestamp,
    pub holder: Option<LockHolder>,
    /// The end of the session that the caller named, if it is theirs and has ended (E03-REQ-58).
    pub ended: Option<SessionEnd>,
    /// The splits to decide of the security: a run or another member changes them while the page is
    /// open, and no new version of the study says so.
    pub open_splits: Vec<OpenSplit>,
    /// The open judgment proposals of agents for the study (epic 7, story 5): an agent proposes
    /// while the page is open, and no new version says so. The page reads them again when the
    /// list changes.
    pub proposals: Vec<Uuid>,
}

/// Who set a judgment, when, in which revision and under which method (E03-REQ-50).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Basis {
    pub author_id: Uuid,
    pub author: String,
    pub at: String,
    pub revision: i32,
    pub method_version: String,
}

/// The details of a judgment (E03-REQ-51): its basis and the facts it started from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgmentDetails {
    /// `None` while nobody set it.
    pub basis: Option<Basis>,
    pub facts: Vec<Fact>,
}

/// The lock state as the page reads it: times as RFC 3339, the reason of an end as a code.
pub fn lock_json(view: &LockView) -> serde_json::Value {
    serde_json::json!({
        "version": view.version,
        "saved_by": view.saved_by,
        "now": view.now.to_string(),
        "editor": view.holder.as_ref().map(|h| serde_json::json!({
            "name": h.name,
            "since": h.since.to_string(),
            "you": h.you,
            "session": h.session,
            "ends_at": h.ends_at.map(|t| t.to_string()),
            "last_input": h.last_input.map(|t| t.to_string()),
        })),
        "ended": view.ended.as_ref().map(|e| serde_json::json!({
            "at": e.at.to_string(),
            "reason": e.reason,
            "by": e.by,
        })),
        "open_splits": crate::splits::open_splits_json(&view.open_splits),
        "proposals": view.proposals,
    })
}

/// The basis of each judgment, as a revision stores it. Unreadable: refused, never taken as empty.
pub(crate) fn bases(json: &str) -> Result<BTreeMap<String, Basis>, Refusal> {
    serde_json::from_str(json).map_err(|e| Refusal::Internal(format!("basis of judgments: {e}")))
}

/// A decimal as the page sends it: digits, an optional sign and an optional point (the page turns
/// a comma into a point, E03-REQ-38). Never a float (INV-5).
pub(crate) fn number(text: &str) -> Result<Decimal, Refusal> {
    let text = text.trim();
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let fine = !whole.is_empty()
        && whole.len() <= 15
        && fraction.len() <= 10
        && whole.chars().all(|c| c.is_ascii_digit())
        && fraction.chars().all(|c| c.is_ascii_digit())
        && (fraction.is_empty() == !digits.contains('.'));
    if !fine {
        return Err(Refusal::InvalidNumber);
    }
    Decimal::from_str(text).map_err(|_| Refusal::InvalidNumber)
}

fn optional_number(text: Option<&str>) -> Result<Option<Decimal>, Refusal> {
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) => number(t).map(Some),
    }
}

/// The slot of a decimal judgment. Writing a field clears its "placed by AI" mark.
fn slot<'a>(judgment: &'a mut Judgment, field: &str) -> Option<&'a mut Option<Money>> {
    let marks = &mut judgment.ai_placed;
    let (value, mark) = match field {
        "judged_avg_high_pe" => (
            &mut judgment.judged_avg_high_pe,
            &mut marks.judged_avg_high_pe,
        ),
        "judged_avg_low_pe" => (
            &mut judgment.judged_avg_low_pe,
            &mut marks.judged_avg_low_pe,
        ),
        "estimated_high_eps" => (
            &mut judgment.estimated_high_eps,
            &mut marks.estimated_high_eps,
        ),
        "estimated_low_eps" => (
            &mut judgment.estimated_low_eps,
            &mut marks.estimated_low_eps,
        ),
        "projected_sales_growth_pct" => (
            &mut judgment.projected_sales_growth_pct,
            &mut marks.projected_sales_growth_pct,
        ),
        "projected_eps_growth_pct" => (
            &mut judgment.projected_eps_growth_pct,
            &mut marks.projected_eps_growth_pct,
        ),
        "recent_severe_low" => (
            &mut judgment.recent_severe_low,
            &mut marks.recent_severe_low,
        ),
        "present_full_year_dividend" => (
            &mut judgment.present_full_year_dividend,
            &mut marks.present_full_year_dividend,
        ),
        _ => return None,
    };
    *mark = None;
    Some(value)
}

fn option_of(letter: &str) -> Option<ForecastLowOption> {
    match letter {
        "a" => Some(ForecastLowOption::AvgLowPeTimesEps),
        "b" => Some(ForecastLowOption::AvgLowPriceLast5y),
        "c" => Some(ForecastLowOption::RecentSevereLow),
        "d" => Some(ForecastLowOption::DividendSupported),
        _ => None,
    }
}

/// The starting point of a name (E01-REQ-23).
fn start_of(name: &str) -> Option<steadyinvest_contract::ProjectionStart> {
    use steadyinvest_contract::ProjectionStart as P;
    match name {
        "trailing_twelve_months" => Some(P::TrailingTwelveMonths),
        "latest_fiscal_year" => Some(P::LatestFiscalYear),
        "trend_line" => Some(P::TrendLine),
        _ => None,
    }
}

/// A rationale as it is kept: without trailing spaces, `None` when empty.
fn rationale(text: &str) -> Result<Option<String>, Refusal> {
    let text = text.trim_end();
    if text.chars().count() > RATIONALE_MAX {
        return Err(Refusal::RationaleTooLong { max: RATIONALE_MAX });
    }
    let text = text.replace("\r\n", "\n");
    if text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(Refusal::InvalidEntry);
    }
    let text = text.trim_start_matches('\n');
    Ok((!text.trim().is_empty()).then(|| text.to_string()))
}

/// The used fact of a figure and year, if the study has one.
fn used_fact<'a>(stored: &'a StoredStudy, figure: &str, year: i32) -> Option<&'a Fact> {
    let period = year.to_string();
    stored
        .facts
        .iter()
        .filter(|f| stored.used.contains(&f.id))
        .find(|f| f.kind == figure && f.period == period)
}

fn yearly(figure: &str, year: i32) -> Result<&'static str, Refusal> {
    let kind = YEARLY_KINDS
        .iter()
        .find(|k| **k == figure)
        .ok_or(Refusal::InvalidEntry)?;
    if !YEARS.contains(&year) {
        return Err(Refusal::InvalidEntry);
    }
    Ok(kind)
}

/// The study after one entry: what the store adds, or `None` when nothing changes.
struct Change {
    target: String,
    judgment: Judgment,
    rationale: Option<String>,
    facts: Vec<Pinned>,
    typed: Option<NewFact>,
    pin_typed: bool,
    /// The judgment whose basis this entry sets.
    judged: Option<&'static str>,
    /// That judgment is now empty.
    cleared: bool,
    /// The fact revision applied or declined (E04-REQ-74, 75).
    decision: Option<FactDecision>,
}

/// What the entries of the review of new data are checked against (E04-REQ-73 to 79): what waits
/// beside the study, where its review stands, and whether a split suspends its security.
pub(crate) struct Reviewing<'a> {
    new_data: &'a crate::NewData,
    review: &'a crate::Review,
    suspended: bool,
}

impl Services {
    /// The moment of a lock command, with the rules of the lock.
    pub(crate) fn lock_time(&self) -> LockTime {
        LockTime {
            now: self.clock.now(),
            idle: IDLE,
            gap: SIGNAL_GAP,
        }
    }

    /// Take the lock of a study (E03-REQ-31): a new editing session and its token. The same member
    /// in another tab takes it over; the session before ends `replaced` (E03-REQ-60).
    pub async fn take_lock(&self, caller: &Caller, id: Uuid) -> Result<LockTaken, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        match self.store.take_lock(id, member, self.lock_time()).await? {
            LockTaking::Taken {
                session,
                token,
                version,
            } => {
                tracing::info!(study = %id, "an editing session starts");
                Ok(LockTaken {
                    session,
                    token,
                    version,
                })
            }
            LockTaking::Held { by, since } => Err(Refusal::StudyLocked {
                by,
                since: since.to_string(),
            }),
            LockTaking::Archived => Err(Refusal::StudyArchived),
            LockTaking::UnknownStudy => Err(Refusal::UnknownStudy),
        }
    }

    /// End the caller's editing session (E03-REQ-34).
    pub async fn end_lock(&self, caller: &Caller, id: Uuid, token: Uuid) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        self.stored_study(id).await?;
        if self
            .store
            .end_lock(id, member, token, self.lock_time())
            .await?
        {
            Ok(())
        } else {
            Err(Refusal::NoLock)
        }
    }

    /// An activity signal of the holder's page: a key typed, a line dragged, "Keep editing"
    /// (E03-REQ-54). It counts as input (E03-REQ-55).
    pub async fn signal(&self, caller: &Caller, id: Uuid, token: Uuid) -> Result<(), Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        match self
            .store
            .signal(id, member, token, self.lock_time())
            .await?
        {
            Signal::Counted(_) => Ok(()),
            Signal::NoLock => Err(Refusal::NoLock),
            Signal::UnknownStudy => Err(Refusal::UnknownStudy),
        }
    }

    /// End another member's lock (E03-REQ-61): the session that the administrator saw and
    /// confirmed, only while it is still the open one. Gives the former holder's name.
    pub async fn end_lock_of(
        &self,
        caller: &Caller,
        id: Uuid,
        session: Uuid,
    ) -> Result<String, Refusal> {
        let admin = caller.allowed(Permission::EndLocks)?.id;
        match self
            .store
            .end_lock_of(id, session, admin, self.lock_time())
            .await?
        {
            AdminEnd::Ended(holder) => {
                tracing::info!(study = %id, "an administrator ends an editing session");
                Ok(holder)
            }
            AdminEnd::NotOpen => Err(Refusal::NoLock),
            AdminEnd::UnknownStudy => Err(Refusal::UnknownStudy),
        }
    }

    /// The lock and the version of a study, and the end of the caller's session `session` if it
    /// ended (E03-REQ-58, E03-REQ-64). Asking is never input (E03-REQ-55); it records the release
    /// of an idle lock, which ends at its last input plus the idle time (E03-REQ-57).
    pub async fn lock_state(
        &self,
        caller: &Caller,
        id: Uuid,
        session: Option<Uuid>,
    ) -> Result<LockView, Refusal> {
        let member = caller.allowed(Permission::ReadStudies)?;
        let at = self.lock_time();
        self.store.release_idle(id, at).await?;
        let state = self
            .store
            .lock_state(id, member.id, session)
            .await?
            .ok_or(Refusal::UnknownStudy)?;
        let admin = caller.allowed(Permission::EndLocks).is_ok();
        let holder = state.editor.map(|e| {
            let you = e.member == member.id;
            LockHolder {
                name: e.name,
                since: e.since,
                you,
                // An administrator names the session that they end (E03-REQ-61).
                session: (you || admin).then_some(e.session),
                ends_at: you.then_some(e.last_input + IDLE),
                last_input: (you || admin).then_some(e.last_input),
            }
        });
        let open_splits = self.store.open_splits(Some(&state.symbol), at.now).await?;
        let proposals = self.store.open_judgment_proposals(id).await?;
        Ok(LockView {
            open_splits,
            proposals,
            version: state.version,
            saved_by: state.saved_by,
            now: at.now,
            holder,
            ended: state.ended,
        })
    }

    /// Save one confirmed entry as a new revision and give the study recalculated (E03-REQ-35,
    /// E03-REQ-49). Refused without the lock or on an earlier version; nothing changes then. An
    /// entry that changes nothing adds no revision.
    pub async fn enter(
        &self,
        caller: &Caller,
        id: Uuid,
        token: Uuid,
        version: i32,
        entry: &Entry,
    ) -> Result<StudyView, Refusal> {
        // A large future: on the heap, so that a debug build keeps room on the stack of the thread
        // that awaits it (a test overflowed its 2 MB in CI, review of #335).
        Box::pin(self.enter_unboxed(caller, id, token, version, entry, None)).await
    }

    /// `proposal`: the judgment proposal of an agent that this entry accepts (epic 7, story 5). Its
    /// decision is written with the revision, in one transaction; an entry that changes nothing
    /// records the decision alone.
    pub(crate) async fn enter_unboxed(
        &self,
        caller: &Caller,
        id: Uuid,
        token: Uuid,
        version: i32,
        entry: &Entry,
        proposal: Option<Uuid>,
    ) -> Result<StudyView, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?;
        let (stored, _) = self.stored_study(id).await?;
        self.holds(&stored, member.id, token, version)?;
        let today = self.today().await?;
        let reviewing = match entry {
            Entry::Apply { .. } | Entry::Decline { .. } | Entry::Confirm { .. } => {
                Some(self.study(caller, id).await?)
            }
            _ => None,
        };
        let reviewing = reviewing.as_ref().map(|view| Reviewing {
            new_data: &view.new_data,
            review: &view.review,
            suspended: view.suspended(),
        });
        let Some(change) = self.change(&stored, entry, today, reviewing.as_ref())? else {
            if let Some(proposal) = proposal {
                self.accept_in_use(member.id, proposal).await?;
            }
            return self.study(caller, id).await;
        };
        let mut bases = bases(&stored.revision.basis)?;
        // A cleared judgment is not set: its details are empty again.
        if let (Some(field), true) = (change.judged, change.cleared) {
            bases.remove(field);
        } else if let Some(field) = change.judged {
            bases.insert(
                field.to_string(),
                Basis {
                    author_id: member.id,
                    author: member.name.clone(),
                    at: self.clock.now().to_string(),
                    revision: version + 1,
                    method_version: METHOD_VERSION.to_string(),
                },
            );
        }
        let judgment = serde_json::to_string(&change.judgment)
            .map_err(|e| Refusal::Internal(e.to_string()))?;
        let basis = serde_json::to_string(&bases).map_err(|e| Refusal::Internal(e.to_string()))?;
        let new = NewEntry {
            kind: "entry",
            target: &change.target,
            judgment: &judgment,
            rationale: change.rationale.as_deref(),
            basis: &basis,
            facts: change.facts,
            typed: change.typed,
            pin_typed: change.pin_typed,
            undoes: None,
            validation: None,
            decision: change.decision,
            proposal,
        };
        self.write(caller, id, member.id, token, version, &new)
            .await
    }

    /// The study calculated as if a line judgment had this value, while its line is dragged
    /// (E03-REQ-87): nothing is stored, no revision is added (INV-1). Only the lock holder, on
    /// the latest version, previews (AD-8); the value is stored later by an ordinary entry.
    pub async fn preview(
        &self,
        caller: &Caller,
        id: Uuid,
        token: Uuid,
        version: i32,
        entry: &Entry,
    ) -> Result<StudyView, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?;
        let (stored, typed_currency) = self.stored_study(id).await?;
        self.holds(&stored, member.id, token, version)?;
        // A line is moved, never cleared: only a value of one of the four lines.
        match entry {
            Entry::Judgment {
                field,
                value: Some(_),
            } if LINES.contains(&field.as_str()) => {}
            _ => return Err(Refusal::InvalidEntry),
        }
        let today = self.today().await?;
        let judgment = match self.change(&stored, entry, today, None)? {
            Some(change) => change.judgment,
            None => serde_json::from_str(&stored.revision.judgment)
                .map_err(|e| Refusal::Internal(format!("judgments of study {id}: {e}")))?,
        };
        let now = self.clock.now();
        self.view_at(
            member,
            stored,
            judgment,
            typed_currency,
            now,
            Reading::Preview,
        )
        .await
    }

    /// Restore the state before the caller's latest entry of this editing session that is not
    /// undone, as a new revision (E03-REQ-67). A typed price is a fact and stays. A split
    /// confirmed in the session ends what can be undone.
    pub async fn undo(
        &self,
        caller: &Caller,
        id: Uuid,
        token: Uuid,
        version: i32,
    ) -> Result<StudyView, Refusal> {
        let member = caller.allowed(Permission::EditStudies)?.id;
        let (stored, _) = self.stored_study(id).await?;
        self.holds(&stored, member, token, version)?;
        let session = stored.editor.as_ref().ok_or(Refusal::NoLock)?.session;
        let revisions = self.store.session_revisions(session).await?;
        let undone: Vec<i32> = revisions.iter().filter_map(|r| r.undoes).collect();
        let last = revisions
            .iter()
            .rev()
            .find(|r| {
                r.kind == "entry"
                    && r.target.as_deref() != Some("price")
                    && !undone.contains(&r.number)
            })
            .ok_or(Refusal::NothingToUndo)?;
        // A confirmed split is not taken back, nor anything before it: the state before it is on
        // the old shares, and the split stays confirmed for its security (story 8).
        if revisions
            .iter()
            .any(|r| r.kind == "split" && r.number > last.number)
        {
            return Err(Refusal::NothingToUndo);
        }
        let before = self
            .store
            .revision_state(id, last.number - 1)
            .await?
            .ok_or_else(|| Refusal::Internal(format!("study {id} lacks a revision")))?;
        let new = NewEntry {
            kind: "undo",
            target: last.target.as_deref().unwrap_or_default(),
            judgment: &before.judgment,
            rationale: before.rationale.as_deref(),
            basis: &before.basis,
            facts: before.facts,
            typed: None,
            pin_typed: false,
            undoes: Some(last.number),
            validation: None,
            decision: None,
            proposal: None,
        };
        self.write(caller, id, member, token, version, &new).await
    }

    /// The details of a judgment (E03-REQ-51): its author, date and method version, and the facts
    /// that the study used when it was set.
    pub async fn judgment_details(
        &self,
        caller: &Caller,
        id: Uuid,
        field: &str,
    ) -> Result<JudgmentDetails, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        if !JUDGMENTS.contains(&field) {
            return Err(Refusal::InvalidEntry);
        }
        let (stored, _) = self.stored_study(id).await?;
        let Some(basis) = bases(&stored.revision.basis)?.remove(field) else {
            return Ok(JudgmentDetails {
                basis: None,
                facts: Vec::new(),
            });
        };
        let state = self
            .store
            .revision_state(id, basis.revision)
            .await?
            .ok_or_else(|| Refusal::Internal(format!("study {id} lacks a revision")))?;
        let mut facts: Vec<Fact> = stored
            .facts
            .iter()
            .filter(|f| state.facts.iter().any(|p| p.fact == f.id))
            .cloned()
            .collect();
        facts.sort_by(|a, b| (&a.kind, &a.period).cmp(&(&b.kind, &b.period)));
        Ok(JudgmentDetails {
            basis: Some(basis),
            facts,
        })
    }

    /// The caller holds the lock with this token and names the latest version: checked before any
    /// work, also for an entry that changes nothing, and again by the store in the write
    /// transaction.
    pub(crate) fn holds(
        &self,
        stored: &StoredStudy,
        member: Uuid,
        token: Uuid,
        version: i32,
    ) -> Result<(), Refusal> {
        // E03-REQ-192 — an archived study is read only, whatever the lock.
        if stored.archived.is_some() {
            return Err(Refusal::StudyArchived);
        }
        match &stored.editor {
            Some(editor) if editor.member == member && editor.token == token => {}
            _ => return Err(Refusal::NoLock),
        }
        if stored.revision.number != version {
            return Err(Refusal::StaleVersion);
        }
        Ok(())
    }

    pub(crate) async fn write(
        &self,
        caller: &Caller,
        id: Uuid,
        member: Uuid,
        token: Uuid,
        version: i32,
        new: &NewEntry<'_>,
    ) -> Result<StudyView, Refusal> {
        match self
            .store
            .add_entry(id, member, token, version, new, self.lock_time())
            .await?
        {
            Written::Saved(_) => self.study(caller, id).await,
            Written::NoLock => Err(Refusal::NoLock),
            Written::Archived => Err(Refusal::StudyArchived),
            Written::Stale(_) => Err(Refusal::StaleVersion),
            Written::AlreadyDecided(first) => Err(Refusal::AlreadyDecided {
                accepted: first.kind == "accepted",
                by: first.by,
            }),
        }
    }

    /// The study after an entry, or `None` when the entry changes nothing.
    fn change(
        &self,
        stored: &StoredStudy,
        entry: &Entry,
        today: jiff::civil::Date,
        reviewing: Option<&Reviewing<'_>>,
    ) -> Result<Option<Change>, Refusal> {
        // Unreadable judgments are refused: an entry never writes them back empty.
        let mut judgment: Judgment = serde_json::from_str(&stored.revision.judgment)
            .map_err(|e| Refusal::Internal(format!("judgments of study {}: {e}", stored.id)))?;
        let mut facts: Vec<Pinned> = stored
            .used
            .iter()
            .map(|id| Pinned {
                fact: *id,
                tag: stored.tags.get(id).cloned(),
            })
            .collect();
        let mut rationale_now = stored.revision.rationale.clone();
        // What the entry adds beside the new state: its target, a typed fact, a judgment's basis.
        let mut typed = None;
        let mut pin_typed = false;
        let mut judged: Option<&'static str> = None;
        let mut cleared = false;
        let mut decision = None;
        let target = match entry {
            Entry::Figure {
                figure,
                year,
                value,
            } => {
                let kind = yearly(figure, *year)?;
                let value = optional_number(value.as_deref())?;
                // Never a typed value that the study would not show (review pass 2 of story 3.10).
                if value.is_some()
                    && crate::studies::first_typable_year(stored, kind).is_some_and(|f| *year < f)
                {
                    return Err(Refusal::OutsideWindow);
                }
                let before = used_fact(stored, kind, *year);
                if before.map(|f| f.value) == value {
                    return Ok(None);
                }
                // A ✓ cell is protected: the member clears the ✓ first, which leaves it to review.
                if before.is_some_and(|f| {
                    stored.tags.get(&f.id).map(String::as_str) == Some("validated")
                }) {
                    return Err(Refusal::CheckedCell);
                }
                if let Some(before) = before {
                    facts.retain(|p| p.fact != before.id);
                }
                let currency = match kind {
                    "high_price" | "low_price" => stored.quote_currency.clone(),
                    _ => stored
                        .statement_currency
                        .clone()
                        .unwrap_or_else(|| stored.quote_currency.clone()),
                };
                typed = value.map(|value| NewFact {
                    kind: kind.to_string(),
                    period: year.to_string(),
                    value,
                    currency,
                });
                pin_typed = value.is_some();
                format!("fact:{kind}:{year}")
            }
            Entry::Check {
                figure,
                year,
                checked,
            } => {
                let kind = yearly(figure, *year)?;
                let fact = used_fact(stored, kind, *year).ok_or(Refusal::InvalidEntry)?;
                // A cleared ✓ is never back to untagged: the cell is to review (E03-REQ-43).
                let tag = if *checked { "validated" } else { "to_review" };
                let pinned = facts
                    .iter_mut()
                    .find(|p| p.fact == fact.id)
                    .ok_or(Refusal::InvalidEntry)?;
                if pinned.tag.as_deref() == Some(tag) {
                    return Ok(None);
                }
                pinned.tag = Some(tag.to_string());
                format!("tag:{kind}:{year}")
            }
            Entry::Judgment { field, value } => {
                let field = DECIMAL_JUDGMENTS
                    .iter()
                    .find(|f| **f == field)
                    .ok_or(Refusal::InvalidEntry)?;
                let value = optional_number(value.as_deref())?.map(Money::from);
                let slot = slot(&mut judgment, field).ok_or(Refusal::InvalidEntry)?;
                if slot.map(Money::as_decimal) == value.map(Money::as_decimal) {
                    return Ok(None);
                }
                *slot = value;
                cleared = value.is_none();
                judged = Some(*field);
                format!("judgment:{field}")
            }
            Entry::Option { letter } => {
                let option = option_of(letter).ok_or(Refusal::InvalidEntry)?;
                if judgment.forecast_low_option == option {
                    return Ok(None);
                }
                judgment.forecast_low_option = option;
                judgment.ai_placed.forecast_low_option = None;
                judged = Some("forecast_low_option");
                "forecast_low_option".to_string()
            }
            Entry::Start { basis } => {
                let start = start_of(basis).ok_or(Refusal::InvalidEntry)?;
                if judgment.projection_start == start {
                    return Ok(None);
                }
                judgment.projection_start = start;
                judged = Some("projection_start");
                "projection_start".to_string()
            }
            Entry::Excluded { year, excluded } => {
                if !YEARS.contains(year) {
                    return Err(Refusal::InvalidEntry);
                }
                if judgment.excluded_years.contains(year) == *excluded {
                    return Ok(None);
                }
                judgment.excluded_years.retain(|y| y != year);
                if *excluded {
                    judgment.excluded_years.push(*year);
                    judgment.excluded_years.sort_unstable();
                }
                judged = Some("excluded_years");
                "excluded_years".to_string()
            }
            Entry::Rationale { text } => {
                let text = rationale(text)?;
                if text == rationale_now {
                    return Ok(None);
                }
                cleared = text.is_none();
                rationale_now = text;
                judged = Some("rationale");
                "rationale".to_string()
            }
            Entry::Accept { field } => {
                let field = PROPOSED
                    .iter()
                    .find(|f| **f == field)
                    .ok_or(Refusal::InvalidEntry)?;
                // The line of the study as it stands, excluded years left out (E03-REQ-74); the
                // price plays no part in it.
                let years = crate::studies::years(stored);
                let now = self.clock.now();
                let figures =
                    crate::studies::figures(stored, &judgment, &years, None, None, false, now)
                        .ok_or(Refusal::NoProposal)?;
                let line = if *field == "projected_eps_growth_pct" {
                    &figures.outputs.growth.eps_line
                } else {
                    &figures.outputs.growth.sales_line
                };
                let value = line
                    .as_ref()
                    .map(crate::form::proposed_growth)
                    .map_err(|_| Refusal::NoProposal)?;
                let slot = slot(&mut judgment, field).ok_or(Refusal::InvalidEntry)?;
                // A judged growth hides the proposal: nothing is proposed beside it any more.
                if slot.is_some() {
                    return Err(Refusal::NoProposal);
                }
                *slot = Some(Money::from(value));
                judged = Some(*field);
                format!("accept:{field}")
            }
            Entry::Apply { figure, year, fact } | Entry::Decline { figure, year, fact } => {
                let kind = yearly(figure, *year)?;
                let reviewing = reviewing.ok_or(Refusal::InvalidEntry)?;
                // Per-share figures of two share bases never meet: the split is decided before a
                // value is applied (story 8). A decline brings nothing in: it is open, so that a
                // value on the old shares can leave the way before the split is confirmed (review
                // of #335, `split_review_first`).
                if reviewing.suspended && matches!(entry, Entry::Apply { .. }) {
                    return Err(Refusal::SplitWaiting);
                }
                let line = reviewing
                    .new_data
                    .facts
                    .iter()
                    .find(|w| w.kind == kind && w.year == *year && w.fact == *fact)
                    .ok_or(Refusal::NotWaiting)?;
                if matches!(entry, Entry::Apply { .. }) {
                    // The applied revision is checked like any fetched cell (E03-REQ-39); the one
                    // it replaces stays a fact, with its history (INV-4).
                    if let Some(old) = line.in_use {
                        facts.retain(|p| p.fact != old);
                    }
                    facts.push(Pinned {
                        fact: *fact,
                        tag: None,
                    });
                    decision = Some(FactDecision {
                        fact: *fact,
                        applied: true,
                        replaced: line.in_use,
                    });
                    format!("apply:{kind}:{year}")
                } else {
                    decision = Some(FactDecision {
                        fact: *fact,
                        applied: false,
                        replaced: None,
                    });
                    format!("decline:{kind}:{year}")
                }
            }
            Entry::Confirm { field } => {
                let reviewing = reviewing.ok_or(Refusal::InvalidEntry)?;
                let field = reviewing
                    .review
                    .awaiting
                    .iter()
                    .copied()
                    .find(|f| f == field)
                    .ok_or(Refusal::NothingToConfirm)?;
                // Each line is applied or declined first (E04-REQ-76).
                if reviewing.new_data.waiting() {
                    return Err(Refusal::NewDataWaiting);
                }
                // An empty judgment is changed, never confirmed.
                if slot(&mut judgment.clone(), field).is_some_and(|v| v.is_none()) {
                    return Err(Refusal::NothingToConfirm);
                }
                judged = Some(field);
                format!("confirm:{field}")
            }
            Entry::Price { value } => {
                let value = number(value)?;
                if value <= Decimal::ZERO {
                    return Err(Refusal::InvalidNumber);
                }
                // The day of the installation's zone (E04-REQ-39).
                typed = Some(NewFact {
                    kind: "price".to_string(),
                    period: today.to_string(),
                    value,
                    currency: stored.quote_currency.clone(),
                });
                "price".to_string()
            }
        };
        Ok(Some(Change {
            target,
            judgment,
            rationale: rationale_now,
            facts,
            typed,
            pin_typed,
            judged,
            cleared,
            decision,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_digits_with_an_optional_point() {
        for good in [
            "12.5",
            "-3",
            "0.000001",
            " 7 ",
            "123456789012345.1234567890",
        ] {
            assert!(number(good).is_ok(), "{good}");
        }
        for bad in [
            "", "12,5", "1'234", "1e3", "12.", ".5", "--1", "+1", "1 2", "NaN", "0x10",
        ] {
            assert!(matches!(number(bad), Err(Refusal::InvalidNumber)), "{bad}");
        }
        assert_eq!(number("12.50").unwrap(), Decimal::new(125, 1));
    }

    #[test]
    fn a_rationale_keeps_its_lines_and_refuses_other_controls() {
        assert_eq!(rationale("  \n").unwrap(), None);
        assert_eq!(
            rationale("Strong brand.\nSteady margins.  ")
                .unwrap()
                .as_deref(),
            Some("Strong brand.\nSteady margins.")
        );
        assert!(matches!(rationale("a\u{7}b"), Err(Refusal::InvalidEntry)));
        assert_eq!(rationale("a\r\nb").unwrap().as_deref(), Some("a\nb"));
        let long = "x".repeat(RATIONALE_MAX + 1);
        assert!(matches!(
            rationale(&long),
            Err(Refusal::RationaleTooLong { .. })
        ));
    }
}
