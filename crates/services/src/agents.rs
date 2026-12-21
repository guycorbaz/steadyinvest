//! The keys of the agents, what a key opens, its pace and the log of its requests (epic 7).
//!
//! A key is `steadyinvest_<identifier>_<secret>`. The identifier, 32 hexadecimal digits, finds the
//! row and is no secret. The secret is 256 random bits, 64 hexadecimal digits. The database holds the
//! SHA-256 of the whole key: a fast hash is enough, as nobody can guess such a secret.

use crate::accounts::{checked_name, new_token};
use crate::secret::sha256;
use crate::{AccessLevel, Agent, Caller, Member, Permission, Refusal, Services};
use jiff::{SignedDuration, Timestamp};
use std::collections::{HashMap, VecDeque};
use std::sync::PoisonError;
use steadyinvest_store::{AgentRequest, KeyChange, NewAgentKey};
use subtle::ConstantTimeEq;
use uuid::Uuid;

/// How every key starts, so that a person or a scanner of secrets recognises one.
pub const KEY_MARK: &str = "steadyinvest_";
/// E07-REQ-16
pub const REQUESTS_A_MINUTE: usize = 60;
const MINUTE: SignedDuration = SignedDuration::from_mins(1);
/// E07-REQ-18 — the requests of each key that the page shows.
pub const REQUESTS_SHOWN: i64 = 50;
/// The requests of each key that the log keeps, and as many without a known key. Anyone who reaches
/// the server can add lines, so the log needs a bound.
pub const REQUESTS_KEPT: i64 = 10_000;
/// The older lines of a key are removed at its first request after a start, then once in so many.
const PURGE_EVERY: u64 = 100;

/// Everything that an agent may ask, the same list for `/api/v1` and `/mcp` (AD-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentFunction {
    WhoAmI,
}

impl AgentFunction {
    pub const ALL: [Self; 1] = [Self::WhoAmI];

    pub fn name(self) -> &'static str {
        match self {
            Self::WhoAmI => "who_am_i",
        }
    }

    fn needs(self) -> Permission {
        match self {
            Self::WhoAmI => Permission::KnowOneself,
        }
    }
}

/// A new key: its value is given once, to whoever created it. The database holds only its hash.
pub struct NewKey {
    pub name: String,
    pub value: String,
}

/// Without the value, wherever this is written.
impl std::fmt::Debug for NewKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewKey")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// A key as an administrator reads it.
#[derive(Debug)]
pub struct ListedKey {
    pub id: Uuid,
    pub name: String,
    pub member: Member,
    pub member_closed: bool,
    pub created_by: String,
    pub created_at: Timestamp,
    /// The administrator who revoked it, and when.
    pub revoked: Option<(String, Timestamp)>,
    /// Newest first. The first one is the last use, served or refused.
    pub requests: Vec<AgentRequest>,
}

#[derive(Debug)]
pub struct AgentKeys {
    pub keys: Vec<ListedKey>,
    /// The latest requests without a known key, newest first.
    pub unknown: Vec<AgentRequest>,
}

/// What the key of a request opens, with what its line in the log needs.
#[derive(Debug)]
pub struct AgentArrival {
    pub at: Timestamp,
    /// The key, when this installation knows it, even when the request is refused.
    pub key: Option<Uuid>,
    pub caller: Result<Caller, Refusal>,
    /// False past the pace of the requests without a known key, once the log says that it was
    /// reached: anyone can send them, and each line costs a write.
    pub recorded: bool,
}

/// How a request ended. No function: its address is none of an agent's.
#[derive(Debug, Clone, Copy)]
pub struct AgentAnswer {
    pub function: Option<AgentFunction>,
    pub status: u16,
    pub refusal: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct WhoAmI {
    pub key: String,
    pub member: String,
    pub access_level: AccessLevel,
    pub functions: Vec<&'static str>,
}

/// When the requests of the last minute were served, by key; without a known key, all together. In
/// memory: one server serves one database, and a restart forgets one minute at most.
#[derive(Default)]
pub(crate) struct Pace {
    served: HashMap<Option<Uuid>, VecDeque<Timestamp>>,
    /// When the log last said that the requests without a known key were too many.
    said: Option<Timestamp>,
}

impl Pace {
    /// Count one request, or say when the next one is served. At most `REQUESTS_A_MINUTE` are served
    /// in any minute. A refused request does not count: an agent that slows down is served again.
    fn admit(&mut self, key: Option<Uuid>, now: Timestamp) -> Result<(), Refusal> {
        let served = self.served.entry(key).or_default();
        served.retain(|at| near(*at, now));
        let first = served.iter().min();
        match first {
            Some(first) if served.len() >= REQUESTS_A_MINUTE => {
                let left = MINUTE - now.duration_since(*first);
                // Rounded up: never too early.
                let seconds = left.as_secs() + i64::from(left.subsec_nanos() > 0);
                Err(Refusal::TooManyRequests { seconds })
            }
            _ => {
                served.push_back(now);
                Ok(())
            }
        }
    }

    /// Whether the log must say now that the limit is reached: once a minute.
    fn says(&mut self, now: Timestamp) -> bool {
        let silent = self.said.is_some_and(|at| near(at, now));
        if !silent {
            self.said = Some(now);
        }
        !silent
    }
}

/// Less than a minute apart. A moment slightly to come counts, so that a request read out of order
/// frees no place; one further away was written before the clock was set back, and says nothing.
fn near(at: Timestamp, now: Timestamp) -> bool {
    now.duration_since(at).abs() < MINUTE
}

/// The identifier that a value names, when it is written as a key.
fn identifier(value: &str) -> Option<Uuid> {
    let (id, secret) = value.strip_prefix(KEY_MARK)?.split_once('_')?;
    (id.len() == 32 && secret.len() == 64)
        .then(|| Uuid::try_parse(id).ok())
        .flatten()
}

fn outcome(change: KeyChange) -> Result<(), Refusal> {
    match change {
        KeyChange::Done => Ok(()),
        KeyChange::UnknownMember => Err(Refusal::UnknownMember),
        KeyChange::UnknownKey => Err(Refusal::UnknownKey),
        KeyChange::NameTaken => Err(Refusal::KeyNameTaken),
        KeyChange::NotAllowed => Err(Refusal::NotAllowed),
    }
}

impl Services {
    /// E07-REQ-01 to 04
    pub async fn create_agent_key(
        &self,
        caller: &Caller,
        name: &str,
        member: Uuid,
    ) -> Result<NewKey, Refusal> {
        let author = caller.allowed(Permission::ManageAgentKeys)?.id;
        let (name, name_key) = checked_name(name)?;
        let id = Uuid::now_v7();
        let value = format!("{KEY_MARK}{}_{}", id.simple(), new_token()?);
        let new = NewAgentKey {
            id,
            name: name.clone(),
            name_key,
            hash: sha256(&value),
            member,
        };
        outcome(
            self.store
                .add_agent_key(&new, author, self.clock.now())
                .await?,
        )?;
        Ok(NewKey { name, value })
    }

    /// E07-REQ-06 — it fails at its next request.
    pub async fn revoke_agent_key(&self, caller: &Caller, key: Uuid) -> Result<(), Refusal> {
        let author = caller.allowed(Permission::ManageAgentKeys)?.id;
        let now = self.clock.now();
        outcome(self.store.revoke_agent_key(key, author, now).await?)
    }

    /// E07-REQ-05, 18
    pub async fn agent_keys(&self, caller: &Caller) -> Result<AgentKeys, Refusal> {
        caller.allowed(Permission::ManageAgentKeys)?;
        let mut requests = self.store.latest_agent_requests(REQUESTS_SHOWN).await?;
        let keys = self
            .store
            .agent_keys()
            .await?
            .into_iter()
            .map(|line| {
                Ok(ListedKey {
                    requests: requests.remove(&Some(line.id)).unwrap_or_default(),
                    id: line.id,
                    name: line.name,
                    member: line.member.try_into()?,
                    member_closed: line.member_closed,
                    created_by: line.author,
                    created_at: line.created_at,
                    revoked: line.revoked,
                })
            })
            .collect::<Result<_, Refusal>>()?;
        Ok(AgentKeys {
            keys,
            unknown: requests.remove(&None).unwrap_or_default(),
        })
    }

    /// The clock is read once the place is ours: two requests at once are counted in order.
    fn admit(&self, key: Option<Uuid>) -> Result<(), Refusal> {
        let mut pace = self.pace.lock().unwrap_or_else(PoisonError::into_inner);
        pace.admit(key, self.clock.now())
    }

    /// Without a known key, whatever the reason: 60 requests a minute in total are answered and
    /// recorded, then one line says that they were too many.
    fn nobody(&self, at: Timestamp) -> AgentArrival {
        let (refusal, recorded) = match self.admit(None) {
            Ok(()) => (Refusal::SessionEnded, true),
            Err(refusal) => {
                let mut pace = self.pace.lock().unwrap_or_else(PoisonError::into_inner);
                (refusal, pace.says(self.clock.now()))
            }
        };
        AgentArrival {
            at,
            key: None,
            caller: Err(refusal),
            recorded,
        }
    }

    /// E07-REQ-07 to 10, 16 — who sends a request, read from the database each time. An error: the
    /// key could not be read, so nothing is known of the caller.
    pub async fn agent_arrives(&self, value: Option<&str>) -> Result<AgentArrival, Refusal> {
        let at = self.clock.now();
        let Some((value, id)) = value.and_then(|v| Some((v, identifier(v)?))) else {
            return Ok(self.nobody(at));
        };
        let Some(found) = self.store.agent_key(id).await? else {
            return Ok(self.nobody(at));
        };
        // Before anything else: who does not hold the secret learns nothing of the key.
        if !bool::from(sha256(value).as_slice().ct_eq(&found.hash)) {
            return Ok(self.nobody(at));
        }
        let open = if found.revoked {
            Err(Refusal::KeyRevoked)
        } else if found.member_closed {
            Err(Refusal::MemberClosed)
        } else if found.member.password_temporary {
            Err(Refusal::PasswordChangeNeeded)
        } else {
            self.admit(Some(id))
        };
        let caller = match open {
            Ok(()) => Ok(Caller::Agent(Agent {
                key: id,
                name: found.name,
                member: found.member.try_into()?,
            })),
            Err(refusal) => Err(refusal),
        };
        Ok(AgentArrival {
            at,
            key: Some(id),
            caller,
            recorded: true,
        })
    }

    /// E07-REQ-17 — one line for each request.
    pub async fn record_agent_request(
        &self,
        at: Timestamp,
        key: Option<Uuid>,
        answer: AgentAnswer,
    ) -> Result<(), Refusal> {
        self.store
            .record_agent_request(&AgentRequest {
                key,
                function: answer.function.map(|f| f.name().to_string()),
                at,
                status: answer.status,
                refusal: answer.refusal.map(str::to_string),
            })
            .await?;
        let lines = {
            let mut recorded = self.recorded.lock().unwrap_or_else(PoisonError::into_inner);
            let lines = recorded.entry(key).or_default();
            *lines += 1;
            *lines
        };
        if lines % PURGE_EVERY == 1 {
            // The line itself is kept: a later purge removes what this one could not.
            if let Err(e) = self.store.purge_agent_requests(key, REQUESTS_KEPT).await {
                tracing::warn!(error = %e, "the log of the agents is not purged");
            }
        }
        Ok(())
    }

    /// E07-REQ-20
    pub fn who_am_i(&self, caller: &Caller) -> Result<WhoAmI, Refusal> {
        let member = caller.allowed(Permission::KnowOneself)?;
        let Caller::Agent(agent) = caller else {
            return Err(Refusal::NotAllowed);
        };
        Ok(WhoAmI {
            key: agent.name.clone(),
            member: member.name.clone(),
            access_level: member.access_level,
            functions: AgentFunction::ALL
                .into_iter()
                .filter(|f| caller.allowed(f.needs()).is_ok())
                .map(AgentFunction::name)
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// E07-REQ-16 — never more than 60 served in any minute, whatever the start of the minute.
    #[test]
    fn sixty_requests_in_any_minute() {
        let t = |ms: i64| Timestamp::UNIX_EPOCH + SignedDuration::from_millis(ms);
        let (key, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let mut pace = Pace::default();
        for i in 0..60 {
            pace.admit(Some(key), t(30_000 + i * 100)).unwrap();
        }
        let refused = |pace: &mut Pace, ms| match pace.admit(Some(key), t(ms)) {
            Err(Refusal::TooManyRequests { seconds }) => Some(seconds),
            Err(e) => panic!("{e}"),
            Ok(()) => None,
        };
        assert_eq!(refused(&mut pace, 36_000), Some(54));
        assert_eq!(refused(&mut pace, 61_000), Some(29), "a new clock minute");
        assert_eq!(refused(&mut pace, 89_999), Some(1), "rounded up");
        pace.admit(Some(other), t(61_000)).unwrap();
        // The refused ones did not count: one place is free as the first request leaves the minute.
        assert_eq!(refused(&mut pace, 90_000), None);
        assert_eq!(refused(&mut pace, 90_000), Some(1));
        // A clock set back does not lock the key out.
        assert_eq!(refused(&mut pace, 1_000), None);
    }

    /// Requests that arrive together may be counted out of order: none frees the place of another.
    #[test]
    fn a_late_request_erases_no_newer_one() {
        let t = |ms: i64| Timestamp::UNIX_EPOCH + SignedDuration::from_millis(ms);
        let mut pace = Pace::default();
        let served = (0..200)
            .filter(|i| pace.admit(None, t(100_000 - i * 10)).is_ok())
            .count();
        assert_eq!(served, 60);
        assert!(pace.admit(None, t(100_000)).is_err());
        assert!(pace.says(t(100_000)) && !pace.says(t(99_000)) && !pace.says(t(159_999)));
        assert!(pace.says(t(160_000)));
    }

    #[test]
    fn a_value_names_a_key_only_in_its_exact_form() {
        let id = Uuid::now_v7();
        let secret = "a".repeat(64);
        let good = format!("{KEY_MARK}{}_{secret}", id.simple());
        assert_eq!(identifier(&good), Some(id));
        for wrong in [
            String::new(),
            KEY_MARK.to_string(),
            secret.clone(),
            good[1..].to_string(),
            good[..good.len() - 1].to_string(),
            format!("{good}a"),
            format!("{KEY_MARK}{id}_{secret}"),
            format!("{KEY_MARK}{}_{secret}", "é".repeat(16)),
        ] {
            assert_eq!(identifier(&wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_new_key_is_never_written_with_its_value() {
        let key = NewKey {
            name: "Claude laptop".to_string(),
            value: "the secret".to_string(),
        };
        let written = format!("{key:?}");
        assert!(written.contains("Claude laptop") && !written.contains("the secret"));
    }
}
