//! Candidate securities that agents propose, and the decisions of members (epic 7, story 4).
//!
//! An agent researches on the Internet with its own tools: steadyinvest sends no request to EODHD
//! for a proposal or its acceptance (E07-REQ-48). A candidate holds a symbol, a company name, the
//! agent's text and its source links, never a figure (E07-REQ-45). The text is untrusted: it is
//! stored as written, sent nowhere, and the page shows it as plain text.

use crate::agent_reads::HOW_TO_READ;
use crate::provider::checked_ticker;
use crate::{Caller, Permission, Refusal, Services};
use serde::Serialize;
use steadyinvest_store::{AgentRequest, CandidateAdded, CandidateLine, Decided, NewCandidate};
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
    /// One of: `candidate` (a security to follow).
    kind: &'static str,
    symbol: String,
    /// As the agent wrote it.
    company_name: String,
    /// Moment in universal time.
    proposed_at: String,
    /// One of: `open`, `accepted` (the security is on the watchlist of the club), `rejected`.
    state: &'static str,
    /// The member who accepted or rejected it. Null while it is open.
    decided_by: Option<String>,
    /// Moment in universal time. Null while it is open.
    decided_at: Option<String>,
}

fn state(line: &CandidateLine) -> &'static str {
    match line.decision.as_ref().map(|d| d.kind.as_str()) {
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
            company_name: line.company_name.clone(),
            proposed_at: line.proposed_at.to_string(),
            state: state(line),
            decided_by: line.decision.as_ref().map(|d| d.by.clone()),
            decided_at: line.decision.as_ref().map(|d| d.at.to_string()),
        }
    }
}

/// The Proposals page.
#[derive(Debug, Clone)]
pub struct ProposalsPage {
    pub lines: Vec<CandidateLine>,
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
        let lines = self.store.candidates(Some(agent.key)).await?;
        Ok(ProposalsAnswer {
            how_to_read: HOW_TO_READ,
            proposals: lines.iter().map(ProposalLine::from).collect(),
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
            Decided::UnknownProposal => Err(Refusal::UnknownProposal),
            Decided::AlreadyDecided(first) => Err(Refusal::AlreadyDecided {
                by: first.by,
                accepted: first.kind == "accepted",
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
