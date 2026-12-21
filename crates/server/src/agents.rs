//! What agents reach: `/api/v1` and `/mcp`, with a key and never with a session (AD-15). One gate
//! stands before both, and records every request that passes or not.

use crate::answers::{Answer, RefusalCode};
use crate::routes::{Reply, Shared, header};
use axum::extract::{Extension, MatchedPath, Request, State};
use axum::http::header::{AUTHORIZATION, CACHE_CONTROL, ORIGIN};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, any, get};
use axum::{Json, Router};
use serde_json::{Value, json};
use steadyinvest_services::{AgentAnswer, AgentFunction, Caller, KEY_MARK, Refusal};
use tracing::Instrument;

pub(crate) const API: &str = "/api/v1";
pub(crate) const MCP: &str = "/mcp";

/// The address of a function, and what answers there.
fn route(function: AgentFunction) -> (&'static str, MethodRouter<Shared>) {
    match function {
        AgentFunction::WhoAmI => ("/api/v1/who-am-i", get(who_am_i)),
    }
}

/// Both surfaces of the agents, every unknown address of them included. `/mcp` holds nothing yet, and
/// its gate is there already. `nest` would leave `/api/v1/` to the pages of the web application.
pub(crate) fn surfaces(shared: &Shared) -> Router<Shared> {
    let mut all = Router::new();
    for function in AgentFunction::ALL {
        let (path, answer) = route(function);
        all = all.route(path, answer);
    }
    for surface in [API, MCP] {
        for rest in ["", "/", "/{*rest}"] {
            let unknown = any(async || Answer::new(StatusCode::NOT_FOUND, "not_found"));
            all = all.route(&format!("{surface}{rest}"), unknown);
        }
    }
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

/// The function that the router found for this address.
fn asked(request: &Request) -> Option<AgentFunction> {
    let path = request.extensions().get::<MatchedPath>()?;
    AgentFunction::ALL
        .into_iter()
        .find(|f| route(*f).0 == path.as_str())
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

async fn admit(shared: Shared, mut request: Request, next: Next) -> Result<Response, Refusal> {
    let function = asked(&request);
    let arrival = shared
        .services
        .agent_arrives(bearer(request.headers()))
        .await?;
    // Nothing further on needs the key: it cannot be written by mistake.
    request.headers_mut().remove(AUTHORIZATION);
    let response = if from_elsewhere(&shared, request.headers()) {
        Answer::other_address(shared.address.origin()).into_response()
    } else {
        match arrival.caller {
            Ok(caller) => {
                request.extensions_mut().insert(caller);
                next.run(request).await
            }
            Err(refusal) => Answer::from(refusal).into_response(),
        }
    };
    let answer = AgentAnswer {
        function,
        status: response.status().as_u16(),
        refusal: response.extensions().get::<RefusalCode>().map(|c| c.0),
    };
    shared
        .services
        .record_agent_request(arrival.at, arrival.key, answer)
        .await?;
    Ok(response)
}

/// What the log of the server keeps of a path: nothing from where a key would start, as an agent
/// set up wrongly may put its key in the address (E07-REQ-19).
pub(crate) fn without_key(path: &str) -> &str {
    let lower = path.to_ascii_lowercase();
    // An underscore may arrive as `%5F`: the mark is looked for without it.
    let mark = KEY_MARK.trim_end_matches('_');
    let key = lower.match_indices(mark).map(|(at, _)| at).find(|at| {
        let after = &lower[at + mark.len()..];
        after.starts_with('_') || after.starts_with('%')
    });
    key.map_or(path, |at| &path[..at])
}

/// E07-REQ-20
async fn who_am_i(
    State(shared): State<Shared>,
    Extension(caller): Extension<Caller>,
) -> Reply<Json<Value>> {
    let me = shared.services.who_am_i(&caller)?;
    Ok(Json(json!({
        "key": me.key,
        "member": me.member,
        "access_level": me.access_level.code(),
        "functions": me.functions,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn a_path_is_cut_where_a_key_starts() {
        for (path, kept) in [
            ("/api/v1/who-am-i", "/api/v1/who-am-i"),
            ("/api/v1/steadyinvest_01ab_cd", "/api/v1/"),
            ("/app/x/SteadyInvest%5F01ab", "/app/x/"),
            (
                "/app/backups/steadyinvest-20270314-020000-nightly.backup",
                "/app/backups/steadyinvest-20270314-020000-nightly.backup",
            ),
        ] {
            assert_eq!(without_key(path), kept);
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
