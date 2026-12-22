//! The keys of the agents, what a key opens, its pace and the log of its requests (epic 7).
//!
//! A key is `steadyinvest_<identifier>_<secret>`. The identifier, 32 hexadecimal digits, finds the
//! row and is no secret. The secret is 256 random bits, 64 hexadecimal digits. The database holds the
//! SHA-256 of the whole key: a fast hash is enough, as nobody can guess such a secret.

use crate::accounts::{checked_name, new_token};
use crate::agent_reads::{NotesAnswer, StudiesAnswer, StudyAnswer};
use crate::method_rules::MethodRules;
use crate::proposals::{
    COMPANY_NAME_MAX, Candidate, JudgmentProposal, LINK_MAX, LINKS_MAX, PROPOSE_CANDIDATE,
    PROPOSE_JUDGMENT, ProposalsAnswer, ProposedAnswer, ProposedJudgmentAnswer, TEXT_MAX,
};
use crate::secret::sha256;
use crate::{AccessLevel, Agent, Caller, Member, Permission, Refusal, Services};
use jiff::{SignedDuration, Timestamp};
use serde::{Serialize, Serializer};
use std::collections::{HashMap, VecDeque};
use std::sync::PoisonError;
use steadyinvest_store::{AgentRequest, KeyChange, NewAgentKey};
use subtle::ConstantTimeEq;
use utoipa::ToSchema;
use utoipa::openapi::{RefOr, Schema};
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

/// Everything that an agent may ask, the same list for `/api/v1` and `/mcp` (AD-15). Both surfaces
/// offer each function by [`Self::name`] with [`Self::description`], [`Self::input_schema`] and
/// [`Self::answer_schema`], read what an agent sends with [`Self::call`], and run it with
/// [`Services::agent_call`]: a surface decides nothing of its own. No function accepts or rejects
/// a proposal, or writes anything but a proposal (INV-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentFunction {
    WhoAmI,
    ListStudies,
    ReadStudy,
    ReadNotes,
    ReadMethodRules,
    ProposeCandidate,
    ProposeJudgment,
    ListMyProposals,
}

/// What a value that a function needs holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Uuid,
    /// A ticker with the suffix of its exchange.
    Symbol,
    /// A text of 1 to `max` characters.
    Text {
        max: usize,
    },
    /// `min` to 10 `http` or `https` addresses.
    Links {
        min: usize,
    },
    /// A decimal written as a string: digits, an optional `-` and an optional `.`.
    Decimal,
    /// One of the eight numeric judgments of a study.
    Judgment,
    /// The number of a revision of a study.
    Revision,
    /// A currency code of three capital letters.
    Currency,
    /// `true` or `false`; in the address of a function that reads, as a query parameter.
    Boolean,
}

/// A value that a function needs. A function that only reads takes its inputs in the address; one
/// that proposes takes them in a JSON body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentInput {
    pub name: &'static str,
    pub description: &'static str,
    pub kind: InputKind,
    /// An input that may be left out (or sent as `null`).
    pub optional: bool,
}

impl AgentInput {
    /// Its JSON schema, the same in the OpenAPI description and in the MCP tool.
    pub fn schema(&self) -> serde_json::Value {
        use serde_json::json;
        let mut schema = match self.kind {
            InputKind::Uuid => json!({ "type": "string", "format": "uuid" }),
            InputKind::Symbol => json!({
                "type": "string",
                "maxLength": crate::provider::TICKER_MAX,
                "pattern": "^[A-Za-z0-9._-]+\\.[A-Za-z]+$",
            }),
            InputKind::Text { max } => {
                json!({ "type": "string", "minLength": 1, "maxLength": max })
            }
            InputKind::Decimal => json!({
                "type": "string",
                "pattern": "^-?[0-9]{1,15}(\\.[0-9]{1,10})?$",
            }),
            InputKind::Judgment => json!({
                "type": "string",
                "enum": crate::entry::DECIMAL_JUDGMENTS,
            }),
            InputKind::Revision => json!({ "type": "integer", "minimum": 1 }),
            InputKind::Currency => json!({ "type": ["string", "null"], "pattern": "^[A-Z]{3}$" }),
            InputKind::Boolean => json!({ "type": "boolean" }),
            InputKind::Links { min } => json!({
                "type": "array",
                "minItems": min,
                "maxItems": LINKS_MAX,
                "items": {
                    "type": "string",
                    "format": "uri",
                    "maxLength": LINK_MAX,
                    "pattern": "^[Hh][Tt][Tt][Pp][Ss]?://",
                },
            }),
        };
        schema["description"] = self.description.into();
        schema
    }
}

const STUDY_ID: AgentInput = AgentInput {
    name: "id",
    description: "The identifier of a study, as list_studies gives it.",
    kind: InputKind::Uuid,
    optional: false,
};

const INCLUDE_ARCHIVED: AgentInput = AgentInput {
    name: "include_archived",
    description: "true to list the archived studies too, each with its archiving. Left out: archived studies are left out, as the members' list leaves them out.",
    kind: InputKind::Boolean,
    optional: true,
};

const CANDIDATE: [AgentInput; 4] = [
    AgentInput {
        name: "symbol",
        description: "The ticker with the suffix of its exchange, as EODHD writes it, such as ROG.SW or AAPL.US.",
        kind: InputKind::Symbol,
        optional: false,
    },
    AgentInput {
        name: "company_name",
        description: "The name of the company, 1 to 200 characters.",
        kind: InputKind::Text {
            max: COMPANY_NAME_MAX,
        },
        optional: false,
    },
    AgentInput {
        name: "text",
        description: "Why the club may want to study this company, 1 to 4000 characters of plain text. Members read it as written, marked as the agent's text. Put no figure in place of a source: a figure found on the Internet never enters a study.",
        kind: InputKind::Text { max: TEXT_MAX },
        optional: false,
    },
    AgentInput {
        name: "links",
        description: "The sources of the text: 1 to 10 http or https addresses.",
        kind: InputKind::Links { min: 1 },
        optional: false,
    },
];

const JUDGMENT: [AgentInput; 7] = [
    AgentInput {
        name: "study",
        description: "The identifier of the study, as list_studies gives it.",
        kind: InputKind::Uuid,
        optional: false,
    },
    AgentInput {
        name: "study_version",
        description: "The revision of the study that you read: `last_change.revision` in read_study. Members see the value of the judgment in that revision beside the one in use.",
        kind: InputKind::Revision,
        optional: false,
    },
    AgentInput {
        name: "field",
        description: "The judgment, by its name in read_study. Only these eight numeric judgments; never the rationale, the forecast-low option or the years left out.",
        kind: InputKind::Judgment,
        optional: false,
    },
    AgentInput {
        name: "value",
        description: "The value as a decimal string with a point, such as \"18.5\": in the unit of the judgment in read_study. A P/E is a multiple above 0; a growth is percent a year above -100; a recent severe low is above 0, in the currency of the quotes; a dividend is 0 or more and earnings per share may be negative, both in the currency of the statements.",
        kind: InputKind::Decimal,
        optional: false,
    },
    AgentInput {
        name: "currency",
        description: "The currency of a per-share value, as read_study gives it beside the judgment: required for the earnings per share, the dividend and the recent severe low; left out (or null) for a P/E or a growth. Nothing is converted.",
        kind: InputKind::Currency,
        optional: true,
    },
    AgentInput {
        name: "text",
        description: "Why you propose this value, 1 to 4000 characters of plain text. Members read it as written, marked as the agent's text.",
        kind: InputKind::Text { max: TEXT_MAX },
        optional: false,
    },
    AgentInput {
        name: "links",
        description: "The sources of the text, if any: 0 to 10 http or https addresses.",
        kind: InputKind::Links { min: 0 },
        optional: true,
    },
];

/// What an agent asks, its inputs read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentCall {
    WhoAmI,
    /// `true`: the archived studies too (E03-REQ-196).
    ListStudies(bool),
    ReadStudy(Uuid),
    ReadNotes(Uuid),
    ReadMethodRules,
    ProposeCandidate(Candidate),
    ProposeJudgment(JudgmentProposal),
    ListMyProposals,
}

/// What a function answers: one typed document, its fields in the order that reads best.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum AgentReading {
    WhoAmI(WhoAmI),
    Studies(StudiesAnswer),
    Study(Box<StudyAnswer>),
    Notes(NotesAnswer),
    MethodRules(MethodRules),
    Proposed(ProposedAnswer),
    ProposedJudgment(ProposedJudgmentAnswer),
    Proposals(ProposalsAnswer),
}

impl AgentReading {
    /// Whether its function wrote the line of its request itself, with what it stored, in one
    /// transaction: the gate then writes no second one (note of story 1).
    pub fn recorded(&self) -> bool {
        matches!(self, Self::Proposed(_) | Self::ProposedJudgment(_))
    }
}

/// The schemas that a document refers to, by name, in JSON.
pub type Schemas = serde_json::Map<String, serde_json::Value>;

/// The schema of `T` in JSON, and into `named` those that it refers to. An answer always holds each
/// of its fields, `null` when there is nothing to say: all are required. A description stands
/// beside its field, in one paragraph.
fn schema_of<T: ToSchema>(named: &mut Schemas) -> serde_json::Value {
    let mut others = Vec::new();
    T::schemas(&mut others);
    for (name, schema) in others {
        named.insert(name, tidy(schema));
    }
    tidy(T::schema())
}

fn tidy(schema: RefOr<Schema>) -> serde_json::Value {
    let mut schema = schema;
    if let RefOr::T(Schema::Object(object)) = &mut schema {
        object.required = object.properties.keys().cloned().collect();
    }
    let mut value = serde_json::to_value(schema).unwrap_or_default();
    lift_descriptions(&mut value);
    value
}

/// A nullable field is `oneOf` its type and `null`: its description goes up to the field itself.
/// The line breaks of a comment are no paragraphs.
fn lift_descriptions(value: &mut serde_json::Value) {
    use serde_json::Value;
    match value {
        Value::Object(object) => {
            let lifted = object
                .get_mut("oneOf")
                .and_then(Value::as_array_mut)
                .and_then(|choices| {
                    choices
                        .iter_mut()
                        .find_map(|c| c.as_object_mut()?.remove("description"))
                });
            if let Some(description) = lifted {
                object.entry("description").or_insert(description);
            }
            if let Some(Value::String(text)) = object.get_mut("description") {
                *text = text
                    .split("\n\n")
                    .map(|p| p.replace('\n', " "))
                    .collect::<Vec<_>>()
                    .join("\n\n");
            }
            object.values_mut().for_each(lift_descriptions);
        }
        Value::Array(items) => items.iter_mut().for_each(lift_descriptions),
        _ => {}
    }
}

impl AgentFunction {
    pub const ALL: [Self; 8] = [
        Self::WhoAmI,
        Self::ListStudies,
        Self::ReadStudy,
        Self::ReadNotes,
        Self::ReadMethodRules,
        Self::ProposeCandidate,
        Self::ProposeJudgment,
        Self::ListMyProposals,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::WhoAmI => "who_am_i",
            Self::ListStudies => "list_studies",
            Self::ReadStudy => "read_study",
            Self::ReadNotes => "read_notes",
            Self::ReadMethodRules => "read_method_rules",
            Self::ProposeCandidate => PROPOSE_CANDIDATE,
            Self::ProposeJudgment => PROPOSE_JUDGMENT,
            Self::ListMyProposals => "list_my_proposals",
        }
    }

    /// For the agent that chooses a function.
    pub fn description(self) -> &'static str {
        match self {
            Self::WhoAmI => {
                "Tells which key this is, for which member it reads, and the functions it may use."
            }
            Self::ListStudies => {
                "Lists every study with its state, its zone and upside/downside ratio at the latest known price, its latest validation and who is editing it. Start here to find a study. Archived studies, which the club no longer follows, are left out unless include_archived is true."
            }
            Self::ReadStudy => {
                "Gives one study in full: yearly figures with their source, the judgments of the members and what is only proposed, the verdict and why it is provisional, the latest validation, sections 1 to 5, and the data that wait."
            }
            Self::ReadNotes => {
                "Gives the notes of one study with their authors, and the concerns that are still open."
            }
            Self::ReadMethodRules => {
                "Gives the rules of the NAIC method that steadyinvest applies: formulas, zones, warnings and what a validation needs, with the pages of the SSG Handbook. Read it before you interpret a study."
            }
            Self::ProposeCandidate => {
                "Proposes a company that the club may want to study: its symbol, its name, your text and the links to your sources. A candidate carries no figure: no price, ratio or other number as a field. Members see it on their Proposals page and accept it onto the watchlist or reject it; steadyinvest asks the data provider nothing for it. Needs a key of a member who works on studies; at most 50 open proposals for each key, and one open proposal for each symbol."
            }
            Self::ProposeJudgment => {
                "Proposes a value for one of the eight numeric judgments of a study, with your text and, if any, the links to your sources. It changes nothing in the study: the member who holds the edit of the study may accept it as their own entry, shown as proposed by this key, and any member who works on studies may reject it. Needs a key of a member who works on studies; at most 50 open proposals for each key, candidates included, and one open proposal for each judgment of a study."
            }
            Self::ListMyProposals => {
                "Lists the proposals of this key, candidates and judgment values, open ones first, with what members decided: accepted or rejected, by whom and when."
            }
        }
    }

    /// Whether it writes: it then takes its inputs in a JSON body, and is never repeated without
    /// effect. Only proposals are written (INV-13).
    pub fn writes(self) -> bool {
        match self {
            Self::ProposeCandidate | Self::ProposeJudgment => true,
            Self::WhoAmI
            | Self::ListStudies
            | Self::ReadStudy
            | Self::ReadNotes
            | Self::ReadMethodRules
            | Self::ListMyProposals => false,
        }
    }

    pub fn inputs(self) -> &'static [AgentInput] {
        match self {
            Self::ReadStudy | Self::ReadNotes => &[STUDY_ID],
            Self::ListStudies => &[INCLUDE_ARCHIVED],
            Self::ProposeCandidate => &CANDIDATE,
            Self::ProposeJudgment => &JUDGMENT,
            Self::WhoAmI | Self::ReadMethodRules | Self::ListMyProposals => &[],
        }
    }

    /// The JSON schema of all its inputs together: the body of a function that writes, and the
    /// input of its MCP tool. Every input is required unless it is optional, and no other is read.
    pub fn input_schema(self) -> serde_json::Value {
        let mut properties = serde_json::Map::new();
        for input in self.inputs() {
            properties.insert(input.name.to_string(), input.schema());
        }
        let required: Vec<&str> = self
            .inputs()
            .iter()
            .filter(|i| !i.optional)
            .map(|i| i.name)
            .collect();
        serde_json::json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        })
    }

    fn needs(self) -> Permission {
        match self {
            Self::WhoAmI => Permission::KnowOneself,
            Self::ListStudies
            | Self::ReadStudy
            | Self::ReadNotes
            | Self::ReadMethodRules
            | Self::ListMyProposals => Permission::ReadStudies,
            Self::ProposeCandidate | Self::ProposeJudgment => Permission::Propose,
        }
    }

    /// The schema of the answer, and into `named` those that it refers to.
    pub fn answer_schema(self, named: &mut Schemas) -> serde_json::Value {
        match self {
            Self::WhoAmI => schema_of::<WhoAmI>(named),
            Self::ListStudies => schema_of::<StudiesAnswer>(named),
            Self::ReadStudy => schema_of::<StudyAnswer>(named),
            Self::ReadNotes => schema_of::<NotesAnswer>(named),
            Self::ReadMethodRules => schema_of::<MethodRules>(named),
            Self::ProposeCandidate => schema_of::<ProposedAnswer>(named),
            Self::ProposeJudgment => schema_of::<ProposedJudgmentAnswer>(named),
            Self::ListMyProposals => schema_of::<ProposalsAnswer>(named),
        }
    }

    /// Read the inputs, given by name as an agent sent them: an input that the function does not
    /// take is refused, never ignored, so that no figure slips in beside a candidate (E07-REQ-45).
    pub fn call(
        self,
        given: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<AgentCall, Refusal> {
        if let Some(other) = given
            .keys()
            .find(|name| !self.inputs().iter().any(|i| i.name == name.as_str()))
        {
            return Err(Refusal::UnknownInput {
                name: other.chars().take(INPUT_NAME_SHOWN).collect(),
            });
        }
        let text = |input: &AgentInput| {
            given
                .get(input.name)
                .and_then(serde_json::Value::as_str)
                .ok_or(Refusal::InvalidInput { name: input.name })
        };
        let study = || {
            let id = text(&STUDY_ID).ok().and_then(|id| Uuid::try_parse(id).ok());
            id.ok_or(Refusal::InvalidInput {
                name: STUDY_ID.name,
            })
        };
        Ok(match self {
            Self::WhoAmI => AgentCall::WhoAmI,
            Self::ListStudies => {
                // Left out, or null: false. In the address it comes as text.
                let given = given.get(INCLUDE_ARCHIVED.name).filter(|v| !v.is_null());
                let include = match given {
                    None => false,
                    Some(serde_json::Value::Bool(b)) => *b,
                    Some(serde_json::Value::String(s)) if s == "true" => true,
                    Some(serde_json::Value::String(s)) if s == "false" => false,
                    Some(_) => {
                        return Err(Refusal::InvalidInput {
                            name: INCLUDE_ARCHIVED.name,
                        });
                    }
                };
                AgentCall::ListStudies(include)
            }
            Self::ReadStudy => AgentCall::ReadStudy(study()?),
            Self::ReadNotes => AgentCall::ReadNotes(study()?),
            Self::ReadMethodRules => AgentCall::ReadMethodRules,
            Self::ListMyProposals => AgentCall::ListMyProposals,
            Self::ProposeCandidate => {
                let [symbol, company_name, text_input, links] = &CANDIDATE;
                let links = given
                    .get(links.name)
                    .and_then(serde_json::Value::as_array)
                    .and_then(|all| {
                        all.iter()
                            .map(|l| l.as_str().map(str::to_string))
                            .collect::<Option<Vec<_>>>()
                    })
                    .ok_or(Refusal::InvalidInput { name: links.name })?;
                AgentCall::ProposeCandidate(Candidate {
                    symbol: text(symbol)?.to_string(),
                    company_name: text(company_name)?.to_string(),
                    text: text(text_input)?.to_string(),
                    links,
                })
            }
            Self::ProposeJudgment => {
                let [study, version, field, value, currency, text_input, links] = &JUDGMENT;
                let refused = |input: &AgentInput| Refusal::InvalidInput { name: input.name };
                // Left out, or null: the same.
                let present = |input: &AgentInput| given.get(input.name).filter(|v| !v.is_null());
                let study_id = text(study)
                    .ok()
                    .and_then(|id| Uuid::try_parse(id).ok())
                    .ok_or_else(|| refused(study))?;
                let study_version = given
                    .get(version.name)
                    .and_then(serde_json::Value::as_i64)
                    .ok_or_else(|| refused(version))?;
                let currency = match present(currency) {
                    None => None,
                    Some(v) => Some(v.as_str().ok_or_else(|| refused(currency))?.to_string()),
                };
                let links = match present(links) {
                    None => Vec::new(),
                    Some(v) => v
                        .as_array()
                        .and_then(|all| {
                            all.iter()
                                .map(|l| l.as_str().map(str::to_string))
                                .collect::<Option<Vec<_>>>()
                        })
                        .ok_or_else(|| refused(links))?,
                };
                AgentCall::ProposeJudgment(JudgmentProposal {
                    study: study_id,
                    study_version,
                    field: text(field)?.to_string(),
                    value: text(value)?.to_string(),
                    currency,
                    text: text(text_input)?.to_string(),
                    links,
                })
            }
        })
    }
}

/// The characters of an unknown input that a refusal repeats.
const INPUT_NAME_SHOWN: usize = 64;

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

/// How a request ended.
#[derive(Debug, Clone, Copy)]
pub struct AgentAnswer {
    /// The name of an [`AgentFunction`], or of a document that needs no key. `None`: the address is
    /// none of an agent's.
    pub function: Option<&'static str>,
    pub status: u16,
    pub refusal: Option<&'static str>,
}

/// The key itself, and what it opens.
#[derive(Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct WhoAmI {
    /// The name that an administrator gave to the key.
    pub key: String,
    /// The member for whom this key reads.
    pub member: String,
    /// The level of that member. One of: `read_only`, `studies`, `administrator`. A key only reads
    /// and proposes, whatever the level.
    #[serde(serialize_with = "as_code")]
    #[schema(value_type = String)]
    pub access_level: AccessLevel,
    /// The names of the functions that this key may use now.
    pub functions: Vec<&'static str>,
}

fn as_code<S: Serializer>(level: &AccessLevel, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(level.code())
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
                function: answer.function.map(str::to_string),
                at,
                status: answer.status,
                refusal: answer.refusal.map(str::to_string),
            })
            .await?;
        self.after_agent_line(key).await;
        Ok(())
    }

    /// Count a line of the log of `key`, and remove its older lines now and then.
    pub(crate) async fn after_agent_line(&self, key: Option<Uuid>) {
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
    }

    /// Run what an agent asks (E07-REQ-22 to 27, 35): the commands of the web application, with
    /// their permission checks. An agent reads one word for whatever does not exist (E07-REQ-32).
    pub async fn agent_call(
        &self,
        caller: &Caller,
        call: AgentCall,
    ) -> Result<AgentReading, Refusal> {
        let read = match call {
            AgentCall::WhoAmI => self.who_am_i(caller).map(AgentReading::WhoAmI),
            AgentCall::ListStudies(include_archived) => self.studies(caller).await.map(|mut s| {
                // E03-REQ-196 — as the members' list: archived ones only when asked for.
                if !include_archived {
                    s.retain(|l| l.line.archived.is_none());
                }
                AgentReading::Studies(s.into())
            }),
            AgentCall::ReadStudy(id) => self
                .study(caller, id)
                .await
                .map(|s| AgentReading::Study(Box::new((&s).into()))),
            AgentCall::ReadNotes(id) => match self.notes(caller, id).await {
                Ok(n) => match self.store.archiving(id).await {
                    Ok(archived) => Ok(AgentReading::Notes(NotesAnswer::of(
                        id,
                        archived.as_ref(),
                        n,
                    ))),
                    Err(e) => Err(e.into()),
                },
                Err(e) => Err(e),
            },
            AgentCall::ReadMethodRules => self.method_rules(caller).map(AgentReading::MethodRules),
            AgentCall::ProposeCandidate(candidate) => self
                .propose_candidate(caller, &candidate)
                .await
                .map(AgentReading::Proposed),
            AgentCall::ProposeJudgment(proposal) => self
                .propose_judgment(caller, &proposal)
                .await
                .map(AgentReading::ProposedJudgment),
            AgentCall::ListMyProposals => {
                self.my_proposals(caller).await.map(AgentReading::Proposals)
            }
        };
        read.map_err(|refusal| match refusal {
            Refusal::UnknownStudy => Refusal::NotFound,
            other => other,
        })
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

    /// E05-REQ-24, INV-14 — over the whole list of functions: none needs a permission of the
    /// portfolio, and every permission that one needs is open to agents, which those of the
    /// portfolio are not; so no function reads or writes bank accounts or entries.
    #[test]
    fn no_agent_function_reaches_the_portfolio() {
        for function in AgentFunction::ALL {
            let needs = function.needs();
            assert!(
                !matches!(needs, Permission::ReadPortfolio | Permission::RecordTrades),
                "{function:?}"
            );
            assert!(needs.open_to_agents(), "{function:?}");
        }
        assert!(!Permission::ReadPortfolio.open_to_agents());
        assert!(!Permission::RecordTrades.open_to_agents());
    }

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
