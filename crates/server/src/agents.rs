//! What agents reach: `/api/v1` and `/mcp`, with a key and never with a session (AD-15). One gate
//! stands before both, and records every request that passes or not.

use crate::answers::{Answer, RefusalCode};
use crate::mcp::{LARGEST_MESSAGE, MCP_NAME, ToolOutcome};
use crate::routes::{Reply, Shared, header};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Extension, MatchedPath, Query, RawPathParams, Request, State};
use axum::http::Method;
use axum::http::header::{AUTHORIZATION, CACHE_CONTROL, ORIGIN};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, any, get, post};
use axum::{Json, Router};
use serde_json::{Map, Value};
use std::borrow::Cow;
use std::time::Duration;
use steadyinvest_services::{AgentAnswer, AgentFunction, AgentReading, Caller, KEY_MARK, Refusal};
use tracing::Instrument;

pub(crate) const API: &str = "/api/v1";
pub(crate) const MCP: &str = "/mcp";

/// The address of each function on `/api/v1`. A function that reads takes its inputs in the path,
/// with GET; one that writes takes them in a JSON body, with POST ([`AgentFunction::writes`]).
pub(crate) fn path(function: AgentFunction) -> &'static str {
    match function {
        AgentFunction::WhoAmI => "/api/v1/who-am-i",
        AgentFunction::ListStudies => "/api/v1/studies",
        AgentFunction::ReadStudy => "/api/v1/studies/{id}",
        AgentFunction::ReadNotes => "/api/v1/studies/{id}/notes",
        AgentFunction::ReadMethodRules => "/api/v1/method-rules",
        AgentFunction::ProposeCandidate => "/api/v1/proposals/candidates",
        AgentFunction::ProposeJudgment => "/api/v1/proposals/judgments",
        AgentFunction::ListMyProposals => "/api/v1/proposals",
    }
}

/// The method of a function's address.
pub(crate) fn method(function: AgentFunction) -> Method {
    if function.writes() {
        Method::POST
    } else {
        Method::GET
    }
}

/// Beside the answer of a function that wrote the line of its request itself, in the transaction of
/// what it stored: the gate writes no second one (note of story 1).
#[derive(Clone, Copy)]
pub(crate) struct Recorded;

/// The answer of a function, marked when it recorded its request itself.
fn reading(read: AgentReading) -> Response {
    let recorded = read.recorded();
    let mut response = Json(read).into_response();
    if recorded {
        response.extensions_mut().insert(Recorded);
    }
    response
}

/// The description of `/api/v1` (E07-REQ-33): it holds no data, and no key is asked for it.
pub(crate) const OPENAPI: &str = "/api/v1/openapi.json";
/// Its name in the log of the agents.
const OPENAPI_NAME: &str = "openapi";

/// Each function, read from its address or its body and answered (E07-REQ-35): the services decide
/// everything.
fn answer(function: AgentFunction) -> MethodRouter<Shared> {
    if function.writes() {
        return post(
            async move |State(shared): State<Shared>,
                        Extension(caller): Extension<Caller>,
                        sent: Result<Json<Map<String, Value>>, JsonRejection>|
                        -> Reply<Response> {
                let Json(given) = sent.map_err(|_| Refusal::InvalidInput { name: "body" })?;
                let call = function.call(&given)?;
                Ok(reading(shared.services.agent_call(&caller, call).await?))
            },
        );
    }
    get(
        async move |State(shared): State<Shared>,
                    Extension(caller): Extension<Caller>,
                    params: Result<RawPathParams, _>,
                    query: Result<Query<Vec<(String, String)>>, _>|
                    -> Reply<Response> {
            let params = params.map_err(|_| Refusal::InvalidInput { name: "path" })?;
            let Query(query) = query.map_err(|_| Refusal::InvalidInput { name: "query" })?;
            // The inputs that are required stand in the path; an optional one, such as
            // include_archived, in the query. Any other query parameter is ignored, as before,
            // and never stands for an input of the path.
            let optional = |key: &str| {
                function
                    .inputs()
                    .iter()
                    .any(|i| i.optional && i.name == key)
            };
            let given = query
                .into_iter()
                .filter(|(key, _)| optional(key))
                .map(|(key, value)| (key, Value::String(value)))
                .chain(
                    params
                        .iter()
                        .map(|(key, value)| (key.to_string(), Value::String(value.to_string()))),
                )
                .collect();
            let call = function.call(&given)?;
            Ok(reading(shared.services.agent_call(&caller, call).await?))
        },
    )
}

/// Both surfaces of the agents, every unknown address of them included: `/api/v1` and its functions,
/// and `/mcp`, where the same functions are MCP tools (story 3). `nest` would leave `/api/v1/` to
/// the pages of the web application.
pub(crate) fn surfaces(shared: &Shared) -> Router<Shared> {
    let mut all = Router::new()
        .route(OPENAPI, get(crate::openapi::document))
        .route_service(MCP, crate::mcp::service(shared.services.clone()));
    for function in AgentFunction::ALL {
        all = all.route(path(function), answer(function));
    }
    for surface in [API, MCP] {
        for rest in ["", "/", "/{*rest}"] {
            let address = format!("{surface}{rest}");
            if address == MCP {
                continue;
            }
            let unknown = any(async || Answer::new(StatusCode::NOT_FOUND, "not_found"));
            all = all.route(&address, unknown);
        }
    }
    gated(all, shared)
}

fn gated(all: Router<Shared>, shared: &Shared) -> Router<Shared> {
    all.method_not_allowed_fallback(async || {
        Answer::new(StatusCode::METHOD_NOT_ALLOWED, "not_found")
    })
    .layer(middleware::from_fn_with_state(shared.clone(), gate))
    .layer(header(CACHE_CONTROL, "no-store"))
}

/// The key of `Authorization: Bearer <key>`. Two such headers are none: they do not say which key.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let mut sent = headers.get_all(AUTHORIZATION).iter();
    let (Some(one), None) = (sent.next(), sent.next()) else {
        return None;
    };
    let (scheme, value) = one.to_str().ok()?.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then_some(value.trim())
}

/// E07-REQ-15 — agents send no origin; a page of another site cannot hide its own.
fn from_elsewhere(shared: &Shared, headers: &HeaderMap) -> bool {
    let own = shared.address.origin().as_bytes();
    headers.get_all(ORIGIN).iter().any(|o| o.as_bytes() != own)
}

/// The name of the function that the router found for this address.
fn asked(request: &Request) -> Option<&'static str> {
    let matched = request.extensions().get::<MatchedPath>()?.as_str();
    if matched == OPENAPI {
        return Some(OPENAPI_NAME);
    }
    if matched == MCP {
        return Some(MCP_NAME);
    }
    let mut all = AgentFunction::ALL.into_iter();
    all.find(|f| path(*f) == matched).map(AgentFunction::name)
}

/// Read the key, refuse or pass, and record. The work goes on when the agent hangs up, so that a
/// request cannot escape the log. Without its line, a request gets no answer (E07-REQ-17).
async fn gate(State(shared): State<Shared>, request: Request, next: Next) -> Response {
    let work = tokio::spawn(admit(shared, request, next).in_current_span());
    match work.await {
        Ok(Ok(response)) => response,
        Ok(Err(refusal)) => Answer::from(refusal).into_response(),
        Err(e) => Answer::from(Refusal::Internal(e.to_string())).into_response(),
    }
}

/// What an MCP message is, for the log of the agents.
#[derive(Debug, PartialEq, Eq)]
enum Message {
    /// A message that opens a conversation or lists the tools: no function, no line when served.
    Protocol,
    /// A call of this function, or of a tool that does not exist (`MCP_NAME`).
    Tool(&'static str),
    /// Anything else, unreadable ones included: a line, as any request.
    Other,
}

/// What `/mcp` reads of a message. A field written twice makes it unreadable: the log must not name
/// one method while rmcp reads another.
#[derive(serde::Deserialize)]
struct Read {
    method: String,
    params: Option<ReadParams>,
}

#[derive(serde::Deserialize)]
struct ReadParams {
    name: Option<String>,
}

/// The messages that are no function: opening a conversation (`initialize`, or `server/discover`
/// from the version 2026-07-28 of MCP, which Claude Code sends), its notifications, a ping, the list.
fn is_protocol(method: &str) -> bool {
    matches!(
        method,
        "initialize" | "server/discover" | "ping" | "tools/list"
    ) || method.starts_with("notifications/")
}

fn classify(bytes: &[u8]) -> Message {
    let Ok(read) = serde_json::from_slice::<Read>(bytes) else {
        return Message::Other;
    };
    if read.method == "tools/call" {
        let name = read.params.and_then(|p| p.name);
        let mut all = AgentFunction::ALL.into_iter();
        let function = all.find(|f| name.as_deref() == Some(f.name()));
        Message::Tool(function.map_or(MCP_NAME, AgentFunction::name))
    } else if is_protocol(&read.method) {
        Message::Protocol
    } else {
        Message::Other
    }
}

/// How long a client may take to send one message.
const MESSAGE_WAIT: Duration = Duration::from_secs(10);

/// Read an MCP message, once its key is known good: at most `LARGEST_MESSAGE` bytes, within
/// `MESSAGE_WAIT`, then given back to rmcp.
async fn mcp_message(request: Request) -> Result<(Request, Message), Refusal> {
    if request.method() != Method::POST {
        return Ok((request, Message::Other));
    }
    let (parts, body) = request.into_parts();
    let read = tokio::time::timeout(MESSAGE_WAIT, axum::body::to_bytes(body, LARGEST_MESSAGE));
    let Ok(Ok(bytes)) = read.await else {
        return Err(Refusal::InvalidInput { name: "body" });
    };
    let message = classify(&bytes);
    Ok((
        Request::from_parts(parts, axum::body::Body::from(bytes)),
        message,
    ))
}

async fn admit(shared: Shared, mut request: Request, next: Next) -> Result<Response, Refusal> {
    let mut function = asked(&request);
    let arrival = shared
        .services
        .agent_arrives(bearer(request.headers()))
        .await?;
    // Nothing further on needs the key: it cannot be written by mistake.
    request.headers_mut().remove(AUTHORIZATION);
    if !arrival.recorded {
        // Too many requests without a known key: no write for these.
        return Err(arrival.caller.err().unwrap_or(Refusal::SessionEnded));
    }
    // A served MCP message that opens a conversation or lists the tools leaves no line: it is no
    // function, and would hide the calls. Every other request leaves one (E07-REQ-17, 38).
    let mut quiet = false;
    let mut tool = None;
    let crowd =
        arrival.key.is_none() && matches!(arrival.caller, Err(Refusal::TooManyRequests { .. }));
    let response = if !crowd && from_elsewhere(&shared, request.headers()) {
        Answer::other_address(shared.address.origin()).into_response()
    } else {
        // The description asks no key: it holds no data (story 2). Under the pace and the log of the
        // requests without a known key, all the same.
        let open = function == Some(OPENAPI_NAME)
            && [Method::GET, Method::HEAD].contains(request.method());
        let mut caller = match arrival.caller {
            Err(Refusal::SessionEnded) if open && arrival.key.is_none() => Ok(None),
            Ok(caller) => Ok(Some(caller)),
            Err(refusal) => Err(refusal),
        };
        // An MCP message is read only with a good key: nobody else makes the server wait.
        if caller.is_ok() && function == Some(MCP_NAME) {
            match mcp_message(request).await {
                Ok((read, message)) => {
                    request = read;
                    match message {
                        Message::Protocol => quiet = true,
                        Message::Tool(called) => {
                            function = Some(called);
                            let outcome = ToolOutcome::default();
                            // rmcp answers a tool that it does not list before any of ours runs.
                            if called == MCP_NAME {
                                outcome.refuse("not_found");
                            }
                            request.extensions_mut().insert(outcome.clone());
                            tool = Some(outcome);
                        }
                        Message::Other => {}
                    }
                }
                Err(refused) => {
                    caller = Err(refused);
                    request = Request::new(axum::body::Body::empty());
                }
            }
        }
        match caller {
            Ok(caller) => {
                if let Some(caller) = caller {
                    request.extensions_mut().insert(caller);
                }
                // On its own, so that a function that panics leaves its line too.
                let work = tokio::spawn(next.run(request).in_current_span());
                work.await.unwrap_or_else(|e| {
                    Answer::from(Refusal::Internal(e.to_string())).into_response()
                })
            }
            Err(refusal) => Answer::from(refusal).into_response(),
        }
    };
    let refusal = response.extensions().get::<RefusalCode>().map(|c| c.0);
    let refusal = refusal.or_else(|| tool.as_ref().and_then(ToolOutcome::refusal));
    if quiet && response.status().is_success() {
        return Ok(response);
    }
    // Its function wrote the line with what it stored, in one transaction.
    let recorded = response.extensions().get::<Recorded>().is_some()
        || tool.as_ref().is_some_and(ToolOutcome::recorded);
    if recorded && response.status().is_success() {
        return Ok(response);
    }
    let answer = AgentAnswer {
        function,
        status: response.status().as_u16(),
        refusal,
    };
    shared
        .services
        .record_agent_request(arrival.at, arrival.key, answer)
        .await?;
    Ok(response)
}

/// The bytes of a path once `%41` is read as `A`.
fn decoded(path: &[u8]) -> Vec<u8> {
    let hex = |b: &u8| char::from(*b).to_digit(16);
    let mut read = Vec::with_capacity(path.len());
    let mut rest = path;
    while let [first, after @ ..] = rest {
        let byte = match rest {
            [b'%', a, b, ..] => hex(a).zip(hex(b)).map(|(a, b)| a * 16 + b),
            _ => None,
        };
        if let Some(byte) = byte.and_then(|b| u8::try_from(b).ok()) {
            read.push(byte);
            rest = &rest[3..];
        } else {
            read.push(*first);
            rest = after;
        }
    }
    read
}

/// Where a key starts, or a secret without its beginning.
fn key_start(path: &[u8]) -> Option<usize> {
    let mark = KEY_MARK.as_bytes();
    let marked = path
        .windows(mark.len())
        .position(|w| w.eq_ignore_ascii_case(mark));
    let secret = path
        .windows(32)
        .position(|w| w.iter().all(u8::is_ascii_hexdigit));
    marked.into_iter().chain(secret).min()
}

/// What the log of the server keeps of a path: nothing from where a key would start, as an agent
/// set up wrongly may put its key in the address (E07-REQ-19), encoded once or several times.
pub(crate) fn without_key(path: &str) -> Cow<'_, str> {
    let mut read = path.as_bytes().to_vec();
    loop {
        if let Some(at) = key_start(&read) {
            return String::from_utf8_lossy(&read[..at]).into_owned().into();
        }
        let next = decoded(&read);
        // Each decoding shortens the path, until there is nothing left to decode.
        if next.len() == read.len() {
            return path.into();
        }
        read = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn a_path_is_cut_where_a_key_starts() {
        let hex = "0123456789abcdef".repeat(4);
        for (path, kept) in [
            ("/api/v1/who-am-i", "/api/v1/who-am-i"),
            ("/api/v1/steadyinvest_01ab_cd", "/api/v1/"),
            ("/app/x/SteadyInvest%5F01ab", "/app/x/"),
            ("/app/%73teadyinvest_01ab", "/app/"),
            ("/app/x/%2573teadyinvest%255f01ab", "/app/x/"),
            (
                &format!("/mcp/teadyinvest_{hex}_{hex}"),
                "/mcp/teadyinvest_",
            ),
            (&format!("/mcp/%30{}", &hex[1..]), "/mcp/%"),
            ("/app/100%/%zz/%c3%a9", "/app/100%/%zz/%c3%a9"),
            (
                "/app/backups/steadyinvest-20270314-020000-nightly.backup",
                "/app/backups/steadyinvest-20270314-020000-nightly.backup",
            ),
            (
                "/app/studies/01a29a43-befa-742f-a993-16d34efc2d3a",
                "/app/studies/01a29a43-befa-742f-a993-16d34efc2d3a",
            ),
        ] {
            assert_eq!(without_key(path), kept);
        }
    }

    /// E07-REQ-17 — a function that panics answers an error, and leaves its line.
    #[tokio::test]
    async fn a_panic_leaves_its_line() {
        use steadyinvest_services::{Language, Services, SystemClock};
        let db = steadyinvest_store::testing::TestDatabase::create().await;
        let services = Services::new(
            db.shared_store().await,
            std::sync::Arc::new(SystemClock),
            db.private_folder.clone(),
            "http://127.0.0.1:9",
        )
        .unwrap();
        let code = services.setup_code().await.unwrap().unwrap().shown();
        let password = "correct horse battery".to_string();
        let session = services
            .set_up(&code, "Anna", password, Language::English)
            .await
            .unwrap();
        let anna = services.session(&session.token).await.unwrap().unwrap();
        let key = services
            .create_agent_key(&anna, "Claude", anna.member().id)
            .await
            .unwrap();
        let shared = Shared {
            services: services.clone(),
            address: std::sync::Arc::new(
                crate::settings::PublicAddress::parse("http://localhost").unwrap(),
            ),
        };
        async fn broken() -> StatusCode {
            panic!("on purpose")
        }
        let app = gated(
            Router::new().route("/api/v1/who-am-i", get(broken)),
            &shared,
        )
        .with_state(shared);
        let request = Request::get("/api/v1/who-am-i")
            .header(AUTHORIZATION, format!("Bearer {}", key.value))
            .body(axum::body::Body::empty())
            .unwrap();
        let answer = tower::ServiceExt::oneshot(app, request).await.unwrap();
        assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let found = services.agent_keys(&anna).await.unwrap();
        let line = &found.keys[0].requests[0];
        assert_eq!(
            (line.status, line.refusal.as_deref()),
            (500, Some("internal"))
        );
        assert_eq!(line.function.as_deref(), Some("who_am_i"));
        db.remove().await;
    }

    /// Only the messages known to be no function are silent; a field written twice, a batch or
    /// anything unread leaves a line.
    #[test]
    fn a_message_is_silent_only_when_it_is_known() {
        let read = |text: &str| classify(text.as_bytes());
        for method in [
            "initialize",
            "server/discover",
            "ping",
            "tools/list",
            "notifications/initialized",
            "notifications/cancelled",
        ] {
            let text = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}"}}"#);
            assert_eq!(read(&text), Message::Protocol, "{method}");
        }
        let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"read_study","arguments":{}}}"#;
        assert_eq!(read(call), Message::Tool("read_study"));
        let unknown = r#"{"method":"tools/call","params":{"name":"accept_proposal"}}"#;
        assert_eq!(read(unknown), Message::Tool(MCP_NAME));
        for other in [
            r#"{"method":"tools/list","method":"tools/call","params":{"name":"who_am_i"}}"#,
            r#"{"method":"tools/call","method":"tools/list"}"#,
            r#"{"method":"tools/call","params":{"name":"who_am_i","name":"read_study"}}"#,
            r#"[{"method":"tools/list"},{"method":"tools/call","params":{"name":"who_am_i"}}]"#,
            r#"{"method":"resources/list"}"#,
            r#"{"id":1,"result":{}}"#,
            "tools/list",
            "",
        ] {
            assert_eq!(read(other), Message::Other, "{other}");
        }
    }

    #[test]
    fn one_bearer_header_gives_the_key() {
        let read = |values: &[&str]| {
            let mut headers = HeaderMap::new();
            for value in values {
                headers.append(AUTHORIZATION, HeaderValue::from_str(value).unwrap());
            }
            bearer(&headers).map(str::to_string)
        };
        assert_eq!(read(&["Bearer abc"]).as_deref(), Some("abc"));
        assert_eq!(read(&["bearer  abc "]).as_deref(), Some("abc"));
        for wrong in [&[][..], &["abc"], &["Basic abc"], &["Bearer a", "Bearer a"]] {
            assert_eq!(read(wrong), None, "{wrong:?}");
        }
    }
}
