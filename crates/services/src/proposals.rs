//! Candidate securities and judgment values that agents propose, and the decisions of members
//! (epic 7, stories 4 and 5).
//!
//! An agent researches on the Internet with its own tools: steadyinvest sends no request to EODHD
//! for a proposal or its acceptance (E07-REQ-48). A candidate holds a symbol, a company name, the
//! agent's text and its source links, never a figure (E07-REQ-45). The text is untrusted: it is
//! stored as written, sent nowhere, and the page shows it as plain text.

use crate::agent_reads::HOW_TO_READ;
use crate::entry::{DECIMAL_JUDGMENTS, number};
use crate::provider::checked_ticker;
use crate::{Caller, Permission, Refusal, Services};
use rust_decimal::Decimal;
use serde::Serialize;
use steadyinvest_contract::{Judgment, Money};
use steadyinvest_store::{
    AgentRequest, CandidateAdded, CandidateLine, Decided, JudgmentAdded, JudgmentDecided,
    JudgmentFilter, JudgmentLine, NewCandidate, NewJudgmentProposal,
};
use utoipa::ToSchema;
use uuid::Uuid;

/// E07-REQ-46
pub const COMPANY_NAME_MAX: usize = 200;
/// E07-REQ-46
pub const TEXT_MAX: usize = 4_000;
/// E07-REQ-47
pub const LINKS_MAX: usize = 10;
/// One address; the longest that browsers and servers commonly take.
pub const LINK_MAX: usize = 2_000;
/// E07-REQ-49
pub const OPEN_PROPOSALS_MAX: i64 = 50;
/// The name of the function that proposes a candidate, in the log of the agents.
pub(crate) const PROPOSE_CANDIDATE: &str = "propose_candidate";
/// The name of the function that proposes a judgment value (story 5).
pub(crate) const PROPOSE_JUDGMENT: &str = "propose_judgment";

/// A candidate as an agent sends it, before its checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub symbol: String,
    pub company_name: String,
    pub text: String,
    pub links: Vec<String>,
}

/// Characters that may hide or reorder text on a screen: refused in what the page shows.
fn hidden(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}')
}

/// A line of text that the page shows, trimmed: 1 to `max` characters, no control character.
/// `lines`: line breaks and tabs are kept.
fn checked_text(
    text: &str,
    max: usize,
    lines: bool,
    input: &'static str,
) -> Result<String, Refusal> {
    let text = text.trim();
    let allowed = |c: char| !(c.is_control() && !(lines && matches!(c, '\n' | '\r' | '\t')));
    let count = text.chars().count();
    if count == 0 || count > max || !text.chars().all(|c| allowed(c) && !hidden(c)) {
        return Err(Refusal::InvalidInput { name: input });
    }
    Ok(text.to_string())
}

/// An `http` or `https` address with a host and no user or password, as the `url` crate writes it
/// (its host in punycode, so that a look-alike name shows as what it is) (E07-REQ-47).
fn checked_link(link: &str) -> Option<String> {
    let link = link.trim();
    // A backslash or a space inside would be rewritten by the parser into another address than
    // the one the agent wrote (`\` as `/`, a space as `%20`): refused, so that the page shows
    // what was sent.
    let odd = |c: char| c.is_control() || c.is_whitespace() || c == '\\';
    if link.is_empty() || link.chars().count() > LINK_MAX || link.chars().any(odd) {
        return None;
    }
    let url = url::Url::parse(link).ok()?;
    let plain = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some_and(|h| !h.is_empty())
        && url.username().is_empty()
        && url.password().is_none();
    let written = String::from(url);
    (plain && written.chars().count() <= LINK_MAX).then_some(written)
}

impl Candidate {
    /// E07-REQ-46, 47 — what is stored, or the input refused.
    fn checked(&self, key: Uuid) -> Result<NewCandidate, Refusal> {
        let symbol =
            checked_ticker(&self.symbol).map_err(|_| Refusal::InvalidInput { name: "symbol" })?;
        let company_name =
            checked_text(&self.company_name, COMPANY_NAME_MAX, false, "company_name")?;
        let text = checked_text(&self.text, TEXT_MAX, true, "text")?;
        if self.links.is_empty() || self.links.len() > LINKS_MAX {
            return Err(Refusal::InvalidInput { name: "links" });
        }
        let links = self
            .links
            .iter()
            .map(|l| checked_link(l))
            .collect::<Option<Vec<_>>>()
            .ok_or(Refusal::InvalidInput { name: "links" })?;
        Ok(NewCandidate {
            key,
            symbol,
            company_name,
            text,
            links,
        })
    }
}

/// The answer to a proposal: it is open, and members decide.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProposedAnswer {
    /// How to read this answer. Always the same text.
    how_to_read: [&'static str; 14],
    /// The identifier of the proposal, as list_my_proposals gives it.
    id: String,
    /// The symbol as stored: in capitals, with its exchange suffix.
    symbol: String,
    /// One of: `open`. Members of the club accept or reject it on their Proposals page; an agent
    /// cannot.
    state: &'static str,
    /// Moment in universal time.
    proposed_at: String,
}

/// The proposals of this key.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProposalsAnswer {
    /// How to read this answer. Always the same text.
    how_to_read: [&'static str; 14],
    /// Open ones first, newest first.
    proposals: Vec<ProposalLine>,
}

/// A proposal of this key and what members decided.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProposalLine {
    id: String,
    /// One of: `candidate` (a security to follow), `judgment` (a value for a judgment of a study).
    kind: &'static str,
    /// The symbol of the candidate, or of the security of the study.
    symbol: String,
    /// As the agent wrote it, for a candidate. Null for a judgment.
    company_name: Option<String>,
    /// The identifier of the study, for a judgment. Null for a candidate.
    study: Option<String>,
    /// The name of the judgment, as in read_study. Null for a candidate.
    judgment: Option<String>,
    /// The proposed value, for a judgment. Null for a candidate.
    value: Option<String>,
    /// The currency of a per-share value. Null for a P/E, a growth and a candidate.
    currency: Option<String>,
    /// Moment in universal time.
    proposed_at: String,
    /// One of: `open`, `accepted` (the security is on the watchlist of the club), `rejected`.
    state: &'static str,
    /// The member who accepted or rejected it. Null while it is open.
    decided_by: Option<String>,
    /// Moment in universal time. Null while it is open.
    decided_at: Option<String>,
}

fn state_of(decision: Option<&steadyinvest_store::Decision>) -> &'static str {
    match decision.map(|d| d.kind.as_str()) {
        None => "open",
        Some("accepted") => "accepted",
        Some(_) => "rejected",
    }
}

impl From<&CandidateLine> for ProposalLine {
    fn from(line: &CandidateLine) -> Self {
        Self {
            id: line.id.to_string(),
            kind: "candidate",
            symbol: line.symbol.clone(),
            company_name: Some(line.company_name.clone()),
            study: None,
            judgment: None,
            value: None,
            currency: None,
            proposed_at: line.proposed_at.to_string(),
            state: state_of(line.decision.as_ref()),
            decided_by: line.decision.as_ref().map(|d| d.by.clone()),
            decided_at: line.decision.as_ref().map(|d| d.at.to_string()),
        }
    }
}

impl From<&JudgmentLine> for ProposalLine {
    fn from(line: &JudgmentLine) -> Self {
        Self {
            id: line.id.to_string(),
            kind: "judgment",
            symbol: line.symbol.clone(),
            company_name: None,
            study: Some(line.study.to_string()),
            judgment: Some(line.field.clone()),
            value: Some(line.value.to_string()),
            currency: line.currency.clone(),
            proposed_at: line.proposed_at.to_string(),
            state: state_of(line.decision.as_ref()),
            decided_by: line.decision.as_ref().map(|d| d.by.clone()),
            decided_at: line.decision.as_ref().map(|d| d.at.to_string()),
        }
    }
}

/// The Proposals page.
#[derive(Debug, Clone)]
pub struct ProposalsPage {
    pub lines: Vec<CandidateLine>,
    /// The judgment proposals, open ones first, newest first (story 5).
    pub judgments: Vec<JudgmentLine>,
    /// The member may accept and reject (E07-REQ-63): the page shows the buttons.
    pub may_decide: bool,
}

/// A decision of a member on a proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalDecision {
    Accept,
    Reject,
}

/// What a decision did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionDone {
    pub symbol: String,
    /// Accepted while its symbol was on the watchlist already: nothing was added there.
    pub listed_before: bool,
}

impl Services {
    /// E07-REQ-44 to 50, 12 — store an open candidate of this key, with the line of its request in
    /// the same transaction: the gate writes no second line (note of story 1). Nothing reaches the
    /// data provider.
    pub(crate) async fn propose_candidate(
        &self,
        caller: &Caller,
        candidate: &Candidate,
    ) -> Result<ProposedAnswer, Refusal> {
        caller.allowed(Permission::Propose)?;
        let Caller::Agent(agent) = caller else {
            return Err(Refusal::NotAllowed);
        };
        let new = candidate.checked(agent.key)?;
        let now = self.clock.now();
        let request = AgentRequest {
            key: Some(agent.key),
            function: Some(PROPOSE_CANDIDATE.to_string()),
            at: now,
            status: 200,
            refusal: None,
        };
        let added = self
            .store
            .add_candidate(&new, OPEN_PROPOSALS_MAX, &request, now)
            .await?;
        match added {
            CandidateAdded::Done(id) => {
                // Counted for the purge of the log, as a line of the gate.
                self.after_agent_line(Some(agent.key)).await;
                Ok(ProposedAnswer {
                    how_to_read: HOW_TO_READ,
                    id: id.to_string(),
                    symbol: new.symbol,
                    state: "open",
                    proposed_at: now.to_string(),
                })
            }
            CandidateAdded::TooMany => Err(Refusal::TooManyOpenProposals {
                max: OPEN_PROPOSALS_MAX,
            }),
            CandidateAdded::AlreadyProposed => Err(Refusal::AlreadyProposed),
        }
    }

    /// E07-REQ-64 — the proposals of this key, with each decision and its author.
    pub(crate) async fn my_proposals(&self, caller: &Caller) -> Result<ProposalsAnswer, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        let Caller::Agent(agent) = caller else {
            return Err(Refusal::NotAllowed);
        };
        let candidates = self.store.candidates(Some(agent.key)).await?;
        let judgments = self
            .store
            .judgment_proposals(JudgmentFilter {
                key: Some(agent.key),
                ..JudgmentFilter::default()
            })
            .await?;
        // Open ones first, newest first, both kinds together.
        let mut lines: Vec<(bool, jiff::Timestamp, Uuid, ProposalLine)> = candidates
            .iter()
            .map(|c| (c.decision.is_some(), c.proposed_at, c.id, c.into()))
            .chain(
                judgments
                    .iter()
                    .map(|j| (j.decision.is_some(), j.proposed_at, j.id, j.into())),
            )
            .collect();
        lines.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(b.2.cmp(&a.2)));
        Ok(ProposalsAnswer {
            how_to_read: HOW_TO_READ,
            proposals: lines.into_iter().map(|l| l.3).collect(),
        })
    }

    /// E07-REQ-51, 61 — every proposal for the Proposals page, open ones first, newest first.
    /// Every member reads it; only members, not keys, which read their own.
    pub async fn proposals(&self, caller: &Caller) -> Result<ProposalsPage, Refusal> {
        let member = caller.allowed(Permission::ReadStudies)?;
        if matches!(caller, Caller::Agent(_)) {
            return Err(Refusal::NotAllowed);
        }
        Ok(ProposalsPage {
            may_decide: member.may(Permission::DecideProposals),
            lines: self.store.candidates(None).await?,
            judgments: self
                .store
                .judgment_proposals(JudgmentFilter::default())
                .await?,
        })
    }

    /// E07-REQ-56 to 63 — accept or reject an open proposal. Accepting adds its symbol to the
    /// watchlist with the member and the moment, the security stored by its symbol alone when it is
    /// new, and creates no study; the next update describes and updates it (E07-REQ-58). No key
    /// can decide (INV-13).
    pub async fn decide_proposal(
        &self,
        caller: &Caller,
        proposal: Uuid,
        decision: ProposalDecision,
    ) -> Result<DecisionDone, Refusal> {
        let member = caller.allowed(Permission::DecideProposals)?.id;
        let now = self.clock.now();
        let accept = decision == ProposalDecision::Accept;
        match self
            .store
            .decide_candidate(proposal, member, accept, now)
            .await?
        {
            Decided::Done { symbol, listed } => Ok(DecisionDone {
                symbol,
                listed_before: listed,
            }),
            Decided::UnknownProposal => self.decide_judgment(member, proposal, accept).await,
            Decided::AlreadyDecided(first) => Err(Refusal::AlreadyDecided {
                by: first.by,
                accepted: first.kind == "accepted",
            }),
        }
    }
}

/// A judgment value as an agent sends it, before its checks (story 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgmentProposal {
    pub study: Uuid,
    /// The revision of the study that the agent read, as read_study gives it.
    pub study_version: i64,
    pub field: String,
    pub value: String,
    /// The currency of a per-share value; none for a P/E or a growth.
    pub currency: Option<String>,
    pub text: String,
    pub links: Vec<String>,
}

/// What a judgment is measured in, as read_study names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    /// A P/E.
    Multiple,
    /// Percent a year.
    Percent,
    /// Per share, in the currency of the statements.
    StatementPerShare,
    /// Per share, in the currency of the quotes.
    QuotePerShare,
}

impl Unit {
    fn of(field: &str) -> Unit {
        match field {
            "judged_avg_high_pe" | "judged_avg_low_pe" => Unit::Multiple,
            "projected_sales_growth_pct" | "projected_eps_growth_pct" => Unit::Percent,
            "recent_severe_low" => Unit::QuotePerShare,
            _ => Unit::StatementPerShare,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Unit::Multiple => "multiple",
            Unit::Percent => "percent_a_year",
            Unit::StatementPerShare | Unit::QuotePerShare => "per_share",
        }
    }

    /// The range of a proposed value: within what a member may type, never beyond. A P/E and a
    /// recent severe low are above zero, a dividend is not below zero, a growth is above -100 % a
    /// year; earnings per share may be a loss.
    fn holds(field: &str, value: Decimal) -> bool {
        match field {
            "judged_avg_high_pe" | "judged_avg_low_pe" | "recent_severe_low" => {
                value > Decimal::ZERO
            }
            "present_full_year_dividend" => value >= Decimal::ZERO,
            "projected_sales_growth_pct" | "projected_eps_growth_pct" => {
                value > Decimal::NEGATIVE_ONE * Decimal::ONE_HUNDRED
            }
            _ => true,
        }
    }
}

/// The value of a numeric judgment in the judgments of a revision.
fn judged(judgment: &Judgment, field: &str) -> Option<Decimal> {
    let value: &Option<Money> = match field {
        "judged_avg_high_pe" => &judgment.judged_avg_high_pe,
        "judged_avg_low_pe" => &judgment.judged_avg_low_pe,
        "estimated_high_eps" => &judgment.estimated_high_eps,
        "estimated_low_eps" => &judgment.estimated_low_eps,
        "projected_sales_growth_pct" => &judgment.projected_sales_growth_pct,
        "projected_eps_growth_pct" => &judgment.projected_eps_growth_pct,
        "recent_severe_low" => &judgment.recent_severe_low,
        "present_full_year_dividend" => &judgment.present_full_year_dividend,
        _ => return None,
    };
    value.map(Money::as_decimal)
}

/// What can be checked without the study: the judgment, the value, the text and the links
/// (E07-REQ-66, 67).
fn checked_judgment(
    p: &JudgmentProposal,
) -> Result<(&'static str, Decimal, String, Vec<String>), Refusal> {
    let field = DECIMAL_JUDGMENTS
        .iter()
        .copied()
        .find(|f| *f == p.field)
        .ok_or(Refusal::InvalidInput { name: "field" })?;
    // The decimal that the study page sends, nothing else: no exponent, no comma (E07-REQ-67).
    let value = number(&p.value).map_err(|_| Refusal::InvalidInput { name: "value" })?;
    if !Unit::holds(field, value) {
        return Err(Refusal::InvalidInput { name: "value" });
    }
    let text = checked_text(&p.text, TEXT_MAX, true, "text")?;
    if p.links.len() > LINKS_MAX {
        return Err(Refusal::InvalidInput { name: "links" });
    }
    let links = p
        .links
        .iter()
        .map(|l| checked_link(l))
        .collect::<Option<Vec<_>>>()
        .ok_or(Refusal::InvalidInput { name: "links" })?;
    Ok((field, value, text, links))
}

/// The answer to a judgment proposal: it is open, and the member who edits the study decides.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProposedJudgmentAnswer {
    /// How to read this answer. Always the same text.
    how_to_read: [&'static str; 14],
    /// The identifier of the proposal, as list_my_proposals gives it.
    id: String,
    /// The identifier of the study.
    study: String,
    /// The name of the judgment, as in read_study.
    judgment: &'static str,
    /// The value as stored.
    value: String,
    /// One of: `multiple` (a P/E), `percent_a_year`, `per_share` (an amount in `currency`).
    unit: &'static str,
    /// The currency of a per-share value. Null for a P/E and a growth.
    currency: Option<String>,
    /// The revision of the study that you read.
    study_version: i32,
    /// The value of the judgment in that revision. Null when no member had set it.
    value_then: Option<String>,
    /// One of: `open`. The member who holds the edit of the study accepts it as their own entry,
    /// or a member rejects it; an agent cannot.
    state: &'static str,
    /// Moment in universal time.
    proposed_at: String,
}

/// The unit of the study page: the currency that the study shows beside the judgment, none for a
/// ratio or a growth.
fn currency_of(stored: &crate::StoredStudy, unit: Unit) -> Option<String> {
    match unit {
        Unit::Multiple | Unit::Percent => None,
        Unit::QuotePerShare => Some(stored.quote_currency.clone()),
        Unit::StatementPerShare => Some(
            stored
                .statement_currency
                .clone()
                .unwrap_or_else(|| stored.quote_currency.clone()),
        ),
    }
}

impl Services {
    /// E07-REQ-65 to 68, 12 — store an open judgment proposal of this key, with the line of its
    /// request in the same transaction. The study is only read: no revision, no lock, no judgment,
    /// no validation changes (INV-1).
    pub(crate) async fn propose_judgment(
        &self,
        caller: &Caller,
        proposal: &JudgmentProposal,
    ) -> Result<ProposedJudgmentAnswer, Refusal> {
        caller.allowed(Permission::Propose)?;
        let Caller::Agent(agent) = caller else {
            return Err(Refusal::NotAllowed);
        };
        let (field, value, text, links) = checked_judgment(proposal)?;
        let (stored, _) = self.study_untouched(proposal.study).await?;
        // E03-REQ-192 — no new proposal on an archived study.
        if stored.archived.is_some() {
            return Err(Refusal::StudyArchived);
        }
        let unit = Unit::of(field);
        let expected = currency_of(&stored, unit);
        let given = proposal.currency.as_deref().map(str::trim);
        if given != expected.as_deref() {
            return Err(Refusal::InvalidInput { name: "currency" });
        }
        let latest = stored.revision.number;
        let version = i32::try_from(proposal.study_version)
            .ok()
            .filter(|v| (1..=latest).contains(v))
            .ok_or(Refusal::InvalidInput {
                name: "study_version",
            })?;
        let then_json = if version == latest {
            stored.revision.judgment.clone()
        } else {
            self.store
                .revision_state(stored.id, version)
                .await?
                .ok_or_else(|| Refusal::Internal(format!("study {} lacks a revision", stored.id)))?
                .judgment
        };
        let then: Judgment = serde_json::from_str(&then_json)
            .map_err(|e| Refusal::Internal(format!("judgments of study {}: {e}", stored.id)))?;
        let value_then = judged(&then, field);
        let now = self.clock.now();
        let new = NewJudgmentProposal {
            key: agent.key,
            study: stored.id,
            field,
            value,
            currency: expected.clone(),
            study_version: version,
            value_then,
            text,
            links,
        };
        let request = AgentRequest {
            key: Some(agent.key),
            function: Some(PROPOSE_JUDGMENT.to_string()),
            at: now,
            status: 200,
            refusal: None,
        };
        match self
            .store
            .add_judgment_proposal(&new, OPEN_PROPOSALS_MAX, &request, now)
            .await?
        {
            JudgmentAdded::Done(id) => {
                self.after_agent_line(Some(agent.key)).await;
                Ok(ProposedJudgmentAnswer {
                    how_to_read: HOW_TO_READ,
                    id: id.to_string(),
                    study: stored.id.to_string(),
                    judgment: field,
                    value: value.to_string(),
                    unit: unit.code(),
                    currency: expected,
                    study_version: version,
                    value_then: value_then.map(|v| v.to_string()),
                    state: "open",
                    proposed_at: now.to_string(),
                })
            }
            JudgmentAdded::TooMany => Err(Refusal::TooManyOpenProposals {
                max: OPEN_PROPOSALS_MAX,
            }),
            JudgmentAdded::AlreadyProposed => Err(Refusal::AlreadyProposed),
            JudgmentAdded::Archived => Err(Refusal::StudyArchived),
            JudgmentAdded::UnknownStudy => Err(Refusal::UnknownStudy),
        }
    }

    /// E07-REQ-70 — the open judgment proposals of a study, for its page. Members only: a key reads
    /// its own with list_my_proposals.
    pub async fn study_judgment_proposals(
        &self,
        caller: &Caller,
        study: Uuid,
    ) -> Result<Vec<JudgmentLine>, Refusal> {
        caller.allowed(Permission::ReadStudies)?;
        if matches!(caller, Caller::Agent(_)) {
            return Err(Refusal::NotAllowed);
        }
        if !self.store.has_study(study).await? {
            return Err(Refusal::UnknownStudy);
        }
        Ok(self
            .store
            .judgment_proposals(JudgmentFilter {
                study: Some(study),
                open_only: true,
                ..JudgmentFilter::default()
            })
            .await?)
    }

    /// E07-REQ-71 to 74 — the lock holder accepts a judgment proposal: the value is saved as their
    /// own entry, by every rule of a typed judgment, in a new revision of the current version that
    /// names the proposal (INV-3, INV-4). Refused without the lock, on an earlier version, or
    /// when the proposal is decided; nothing changes then. No key can accept (INV-13).
    pub async fn accept_judgment_proposal(
        &self,
        caller: &Caller,
        study: Uuid,
        proposal: Uuid,
        token: Uuid,
        version: i32,
    ) -> Result<crate::StudyView, Refusal> {
        caller.allowed(Permission::EditStudies)?;
        caller.allowed(Permission::DecideProposals)?;
        let line = self
            .store
            .judgment_proposal(proposal)
            .await?
            .filter(|l| l.study == study)
            .ok_or(Refusal::UnknownProposal)?;
        if let Some(first) = line.decision {
            return Err(Refusal::AlreadyDecided {
                accepted: first.kind == "accepted",
                by: first.by,
            });
        }
        // The study may have changed its currency since the proposal, as a look-up at the provider
        // can: an amount in the old one is refused, never entered as if it were in the new one.
        let (stored, _) = self.study_untouched(study).await?;
        // E03-REQ-192 — no acceptance on an archived study.
        if stored.archived.is_some() {
            return Err(Refusal::StudyArchived);
        }
        let unit = Unit::of(&line.field);
        if line.currency != currency_of(&stored, unit) {
            return Err(Refusal::InvalidInput { name: "currency" });
        }
        let entry = crate::Entry::Judgment {
            field: line.field.clone(),
            value: Some(line.value.to_string()),
        };
        Box::pin(self.enter_unboxed(caller, study, token, version, &entry, Some(proposal))).await
    }

    /// The acceptance of a value that the study uses already: the decision alone, no revision.
    pub(crate) async fn accept_in_use(&self, member: Uuid, proposal: Uuid) -> Result<(), Refusal> {
        let now = self.clock.now();
        match self
            .store
            .decide_judgment_alone(proposal, member, true, now)
            .await?
        {
            JudgmentDecided::Done => Ok(()),
            JudgmentDecided::UnknownProposal => Err(Refusal::UnknownProposal),
            JudgmentDecided::AlreadyDecided(first) => Err(Refusal::AlreadyDecided {
                accepted: first.kind == "accepted",
                by: first.by,
            }),
        }
    }

    /// A decision on a judgment proposal from the Proposals page: a rejection, which needs no lock
    /// as it changes no study (E07-REQ-75). Accepting happens in the study, under "Edit": here it
    /// is refused as an entry without the lock (E07-REQ-71).
    async fn decide_judgment(
        &self,
        member: Uuid,
        proposal: Uuid,
        accept: bool,
    ) -> Result<DecisionDone, Refusal> {
        let line = self
            .store
            .judgment_proposal(proposal)
            .await?
            .ok_or(Refusal::UnknownProposal)?;
        if let Some(first) = line.decision {
            return Err(Refusal::AlreadyDecided {
                accepted: first.kind == "accepted",
                by: first.by,
            });
        }
        if accept {
            return Err(Refusal::NoLock);
        }
        let now = self.clock.now();
        match self
            .store
            .decide_judgment_alone(proposal, member, false, now)
            .await?
        {
            JudgmentDecided::Done => Ok(DecisionDone {
                symbol: line.symbol,
                listed_before: false,
            }),
            JudgmentDecided::UnknownProposal => Err(Refusal::UnknownProposal),
            JudgmentDecided::AlreadyDecided(first) => Err(Refusal::AlreadyDecided {
                accepted: first.kind == "accepted",
                by: first.by,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate() -> Candidate {
        Candidate {
            symbol: " rog.sw ".to_string(),
            company_name: "Roche Holding AG".to_string(),
            text: "A long history of research.\nTwo divisions.".to_string(),
            links: vec![
                "https://www.roche.com/investors".to_string(),
                "http://example.org/a?b=c#d".to_string(),
            ],
        }
    }

    #[test]
    fn a_good_candidate_is_stored_as_written_with_its_symbol_in_capitals() {
        let new = candidate().checked(Uuid::nil()).unwrap();
        assert_eq!(new.symbol, "ROG.SW");
        assert_eq!(new.company_name, "Roche Holding AG");
        assert!(new.text.contains('\n'));
        assert_eq!(new.links[1], "http://example.org/a?b=c#d");
        let mut idn = candidate();
        idn.links = vec!["https://exämple.org/".to_string()];
        let new = idn.checked(Uuid::nil()).unwrap();
        assert_eq!(new.links, ["https://xn--exmple-cua.org/"]);
    }

    /// E07-REQ-46, 47 — each refusal names the input.
    #[test]
    fn each_bad_input_is_refused_by_its_name() {
        let refused = |change: &dyn Fn(&mut Candidate)| {
            let mut c = candidate();
            change(&mut c);
            match c.checked(Uuid::nil()) {
                Err(Refusal::InvalidInput { name }) => name,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(refused(&|c| c.symbol = "rog sw".into()), "symbol");
        assert_eq!(refused(&|c| c.symbol = "ROG".into()), "symbol");
        assert_eq!(refused(&|c| c.company_name = "  ".into()), "company_name");
        assert_eq!(
            refused(&|c| c.company_name = "a".repeat(COMPANY_NAME_MAX + 1)),
            "company_name"
        );
        assert_eq!(refused(&|c| c.company_name = "A\nB".into()), "company_name");
        assert_eq!(refused(&|c| c.text = String::new()), "text");
        assert_eq!(refused(&|c| c.text = "é".repeat(TEXT_MAX + 1)), "text");
        assert_eq!(refused(&|c| c.text = "abc\u{202E}def".into()), "text");
        assert_eq!(refused(&|c| c.text = "abc\u{0}".into()), "text");
        assert_eq!(refused(&|c| c.links = vec![]), "links");
        assert_eq!(
            refused(&|c| c.links = vec!["https://a.org/".into(); LINKS_MAX + 1]),
            "links"
        );
        for bad in [
            "javascript:alert(1)",
            "data:text/html,<script>",
            "ftp://example.org/",
            "https://user:secret@example.org/",
            "https://",
            "/relative",
            "example.org",
            "file:///etc/passwd",
            "https://a.org/\nb",
            "https://a.org\\evil.example/",
            "https:\\\\a.org/",
            "https://a.org/a b",
            "https://a.org/a\u{00A0}b",
            "https://a.org/a\tb",
        ] {
            assert_eq!(refused(&|c| c.links = vec![bad.into()]), "links", "{bad}");
        }
        let long = format!("https://a.org/{}", "a".repeat(LINK_MAX));
        assert_eq!(refused(&|c| c.links = vec![long.clone()]), "links");
        // At the limits, accepted.
        let mut c = candidate();
        c.company_name = "a".repeat(COMPANY_NAME_MAX);
        c.text = "é".repeat(TEXT_MAX);
        c.links = vec!["https://a.org/".into(); LINKS_MAX];
        assert!(c.checked(Uuid::nil()).is_ok());
    }
}
