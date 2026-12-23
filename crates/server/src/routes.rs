//! The addresses of the server: `/health`, the web application's commands under `/app`, those of
//! the agents (`agents.rs`), and the files of the web application everywhere else.

use crate::agents;
use crate::answers::Answer;
use crate::settings::PublicAddress;
use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{Path as InPath, Query, Request, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_SECURITY_POLICY, COOKIE, ORIGIN, REFERRER_POLICY,
    SET_COOKIE, X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS,
};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{AppendHeaders, IntoResponse, Response};
use axum::routing::{MethodRouter, any, get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use steadyinvest_services::{
    AccessLevel, AgentRequest, Caller, CashRequest, ChartAxes, DEFAULT_ZONE, Entry, Language,
    MailSettings, Member, NumberFormat, OneUpdate, Profile, ProposalDecision, Refusal, STOPPED,
    SUGGESTED_TIME, Services, Session, StudyRequest, at_price_json, open_splits_json,
};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use tracing::Instrument;
use uuid::Uuid;

const SESSION_COOKIE: &str = "steadyinvest_session";
/// The server decides when a session ends; browsers keep the cookie at most 400 days.
const COOKIE_SECONDS: u32 = 400 * 24 * 60 * 60;

#[derive(Clone)]
pub(crate) struct Shared {
    pub(crate) services: Services,
    pub(crate) address: Arc<PublicAddress>,
}

pub(crate) type Reply<T> = Result<T, Answer>;

/// Longer than any command takes: only a stalled request meets it.
const REQUEST_WAIT: Duration = Duration::from_secs(30);
/// What the log keeps of an address.
const LOGGED_PATH: usize = 120;

/// The whole server.
pub fn app(services: Services, address: PublicAddress, web_folder: &Path) -> Router {
    let shared = Shared {
        services,
        address: Arc::new(address),
    };
    let commands = Router::new()
        .route("/state", get(state))
        .route("/setup", post(set_up))
        .route("/sign-in", post(sign_in))
        .route("/sign-out", post(sign_out))
        .route("/language", put(set_language))
        .route("/password", put(change_password))
        .route("/members", get(members).post(create_member))
        .route("/members/{id}/access-level", put(set_access_level))
        .route("/members/{id}/password", post(reset_password))
        .route("/members/{id}/close", post(close_member))
        .route("/agent-keys", get(agent_keys).post(create_agent_key))
        .route("/agent-keys/{id}/revocation", post(revoke_agent_key))
        .route("/proposals", get(proposals))
        .route("/proposals/{id}/acceptance", post(accept_proposal))
        .route("/proposals/{id}/rejection", post(reject_proposal))
        .route("/portfolio", get(portfolio))
        .route("/portfolio/bank-accounts", post(create_bank_account))
        .route(
            "/portfolio/bank-accounts/{id}/names",
            post(rename_bank_account),
        )
        .route("/portfolio/entries", post(record_entry))
        .route("/portfolio/trade-preview", post(trade_preview))
        .route("/portfolio/entries/{id}/correction", post(correct_entry))
        .route("/portfolio/entries/{id}/cancellation", post(cancel_entry))
        .route("/portfolio/stops", post(set_stop))
        .route("/portfolio/stops/removal", post(remove_stop))
        .route("/portfolio/stops/preview", post(stop_preview))
        .route("/mail", get(mail).put(save_mail))
        .route("/mail/test", post(send_test_mail))
        .route("/log", get(log))
        .route("/backups", get(backups).post(request_backup))
        .route("/backups/{name}", get(download_backup))
        .route("/provider", get(provider).put(save_provider_key))
        .route("/provider/runs", get(runs).post(start_run))
        .route("/provider/budget", put(save_budget))
        .route("/provider/pause", put(save_run_pause))
        .route("/provider/statements", put(save_statement_frequency))
        .route("/provider/schedule", get(schedule).put(save_schedule))
        .route("/securities/fetch", post(look_up))
        .route("/securities/update", post(update_one))
        .route("/watchlist", get(watchlist).post(follow))
        .route("/watchlist/remove", post(stop_following))
        .route("/watchlist/update", post(update_selection))
        .route("/splits/{id}/rejection", post(reject_split))
        .route(
            "/splits/{id}/confirmation",
            get(split_question).post(confirm_split),
        )
        .route("/number-format", put(set_number_format))
        .route("/chart-axes", put(set_chart_axes))
        .route("/studies", get(studies).post(create_study))
        .route("/studies/{id}", get(study))
        .route("/studies/{id}/pdf", get(study_pdf))
        .route("/studies/{id}/price", post(refresh_price))
        .route("/studies/{id}/folds", put(fold))
        .route("/studies/{id}/lock", get(lock_state).post(take_lock))
        .route("/studies/{id}/lock/end", post(end_lock))
        .route("/studies/{id}/lock/activity", post(signal))
        .route("/studies/{id}/lock/end-for", post(end_lock_of))
        .route("/studies/{id}/entries", post(enter))
        .route("/studies/{id}/undo", post(undo))
        .route("/studies/{id}/validation", post(validate))
        .route(
            "/studies/{id}/rereading/confirmation",
            post(confirm_rereading),
        )
        .route("/studies/{id}/preview", post(preview))
        .route("/studies/{id}/judgments/{field}", get(judgment_details))
        .route("/studies/{id}/notes", post(add_note))
        .route("/studies/{id}/archive", post(archive_study))
        .route("/studies/{id}/bring-back", post(bring_back_study))
        .route("/studies/{id}/deletion", post(delete_study))
        .route(
            "/studies/{id}/notes/{note}/withdrawal",
            post(withdraw_concern),
        )
        .route("/studies/{id}/judgment-proposals", get(study_proposals))
        .route(
            "/studies/{id}/judgment-proposals/{proposal}/acceptance",
            post(accept_judgment),
        )
        .route("/studies/{id}/history", get(history))
        .route("/studies/{id}/revisions/{number}", get(revision))
        .fallback(async || Answer::new(StatusCode::NOT_FOUND, "not_found"))
        .method_not_allowed_fallback(async || {
            Answer::new(StatusCode::METHOD_NOT_ALLOWED, "not_found")
        })
        .layer(middleware::from_fn_with_state(shared.clone(), same_site))
        .layer(header(CACHE_CONTROL, "no-store"));

    // Every page of the application is one file; unknown addresses show it too.
    let page = ServeFile::new(web_folder.join("index.html"));
    let files = Router::new()
        // The parts of the application: a missing one is missing, not a page.
        .nest_service("/_app", ServeDir::new(web_folder.join("_app")))
        .fallback_service(ServeDir::new(web_folder).fallback(page))
        .layer(middleware::from_fn(file_cache));

    Router::new()
        .route("/health", get(health))
        // No sign-in by OAuth: an MCP or OAuth client that looks for it there learns that there is
        // none, instead of reading the page of the web application. Other files of this folder,
        // such as security.txt, stay free.
        .route("/.well-known/oauth-authorization-server", no_oauth())
        .route(
            "/.well-known/oauth-authorization-server/{*rest}",
            no_oauth(),
        )
        .route("/.well-known/oauth-protected-resource", no_oauth())
        .route("/.well-known/oauth-protected-resource/{*rest}", no_oauth())
        .route("/.well-known/openid-configuration", no_oauth())
        .route("/.well-known/openid-configuration/{*rest}", no_oauth())
        .nest("/app", commands)
        .merge(agents::surfaces(&shared))
        .merge(files)
        .layer(header(X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(header(X_FRAME_OPTIONS, "DENY"))
        .layer(header(REFERRER_POLICY, "same-origin"))
        // The page itself carries the rules for scripts and styles.
        .layer(header(CONTENT_SECURITY_POLICY, "frame-ancestors 'none'"))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_WAIT,
        ))
        .layer(middleware::from_fn(log_request))
        .with_state(shared)
}

fn no_oauth() -> MethodRouter<Shared> {
    any(async || Answer::new(StatusCode::NOT_FOUND, "not_found"))
}

pub(crate) fn header(
    name: axum::http::HeaderName,
    value: &'static str,
) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(name, HeaderValue::from_static(value))
}

/// One line for each request, with an identifier that the refusals logged on the way carry too.
async fn log_request(request: Request, next: Next) -> Response {
    let id = Uuid::now_v7();
    let method = request.method().clone();
    let path = agents::without_key(request.uri().path());
    let path: String = path.chars().take(LOGGED_PATH).collect();
    let span = tracing::info_span!("request", %id);
    async move {
        let start = Instant::now();
        let response = next.run(request).await;
        let status = response.status().as_u16();
        let ms = start.elapsed().as_millis();
        // Files and health checks would hide the commands.
        let command = ["/app/", agents::API, agents::MCP];
        if !command.iter().any(|c| path.starts_with(c)) && status < 500 {
            tracing::debug!(%method, path, status, ms, "answered");
        } else {
            tracing::info!(%method, path, status, ms, "answered");
        }
        response
    }
    .instrument(span)
    .await
}

/// File names that carry a hash of their content never change; the others are asked for again.
async fn file_cache(request: Request, next: Next) -> Response {
    let hashed = request.uri().path().starts_with("/_app/immutable/");
    let mut response = next.run(request).await;
    let is_page = response
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .is_some_and(|t| t.as_bytes().starts_with(b"text/html"));
    let value = if hashed && !is_page && response.status().is_success() {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static(value));
    response
}

/// E02-REQ-11 — a change must come from a page of this installation. Browsers name the origin of
/// every such request themselves; a page cannot forge it.
async fn same_site(State(shared): State<Shared>, request: Request, next: Next) -> Response {
    if request.method().is_safe() {
        return next.run(request).await;
    }
    let origin = request.headers().get(ORIGIN).map(HeaderValue::as_bytes);
    if origin == Some(shared.address.origin().as_bytes()) {
        return next.run(request).await;
    }
    Answer::other_address(shared.address.origin()).into_response()
}

/// Whether the database answers, and which version this is.
async fn health(State(shared): State<Shared>) -> impl IntoResponse {
    let answers = shared.services.database_answers().await;
    let status = if answers {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    let database = if answers { "ok" } else { "unreachable" };
    let body = json!({ "version": env!("CARGO_PKG_VERSION"), "database": database });
    (
        status,
        AppendHeaders([(CACHE_CONTROL, "no-store")]),
        Json(body),
    )
}

fn token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == SESSION_COOKIE)
        .map(|(_, value)| value)
}

/// `Secure` only where members arrive by HTTPS: browsers refuse such a cookie on plain HTTP.
fn cookie(shared: &Shared, value: &str, seconds: u32) -> AppendHeaders<[(HeaderName, String); 1]> {
    let secure = if shared.address.is_https() {
        "; Secure"
    } else {
        ""
    };
    AppendHeaders([(
        SET_COOKIE,
        format!(
            "{SESSION_COOKIE}={value}; Path=/; Max-Age={seconds}; HttpOnly; SameSite=Lax{secure}"
        ),
    )])
}

type HeaderName = axum::http::HeaderName;

async fn caller(shared: &Shared, headers: &HeaderMap) -> Reply<Caller> {
    match token(headers) {
        Some(token) => shared.services.session(token).await?,
        None => None,
    }
    .ok_or_else(Answer::not_signed_in)
}

fn member_json(member: &Member) -> Value {
    json!({
        "name": member.name,
        "access_level": member.access_level.code(),
        "language": member.language.code(),
        "must_change_password": member.must_change_password,
        "number_format": member.number_format.code(),
        "chart_axes": member.chart_axes.code(),
    })
}

fn signed_in(shared: &Shared, session: &Session) -> impl IntoResponse + use<> {
    (
        cookie(shared, &session.token, COOKIE_SECONDS),
        Json(json!({ "member": member_json(&session.member) })),
    )
}

fn body<T>(body: Result<Json<T>, JsonRejection>) -> Reply<T> {
    body.map(|Json(b)| b).map_err(|_| Answer::invalid_request())
}

fn language(code: &str) -> Reply<Language> {
    Language::from_code(code).ok_or_else(Answer::invalid_request)
}

/// What the web application needs to choose its first page.
async fn state(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let member = match token(&headers) {
        Some(token) => shared.services.session(token).await?,
        None => None,
    }
    .map(|caller| member_json(caller.member()));
    let needs_setup = member.is_none() && shared.services.needs_setup().await?;
    Ok(Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "needs_setup": needs_setup,
        "member": member,
    })))
}

#[derive(Deserialize)]
struct SetUp {
    code: String,
    name: String,
    password: String,
    language: String,
}

async fn set_up(
    State(shared): State<Shared>,
    sent: Result<Json<SetUp>, JsonRejection>,
) -> Reply<impl IntoResponse> {
    let sent = body(sent)?;
    let session = shared
        .services
        .set_up(
            &sent.code,
            &sent.name,
            sent.password,
            language(&sent.language)?,
        )
        .await?;
    tracing::info!(member = %session.member.id, "first administrator created");
    Ok(signed_in(&shared, &session))
}

#[derive(Deserialize)]
struct SignIn {
    name: String,
    password: String,
}

async fn sign_in(
    State(shared): State<Shared>,
    sent: Result<Json<SignIn>, JsonRejection>,
) -> Reply<impl IntoResponse> {
    let sent = body(sent)?;
    let session = shared.services.sign_in(&sent.name, sent.password).await?;
    Ok(signed_in(&shared, &session))
}

async fn sign_out(State(shared): State<Shared>, headers: HeaderMap) -> Reply<impl IntoResponse> {
    if let Some(token) = token(&headers) {
        shared.services.sign_out(token).await?;
    }
    Ok((cookie(&shared, "", 0), StatusCode::NO_CONTENT))
}

#[derive(Deserialize)]
struct SetLanguage {
    language: String,
}

async fn set_language(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SetLanguage>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let chosen = language(&body(sent)?.language)?;
    shared.services.set_language(&caller, chosen).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ChangePassword {
    current: Option<String>,
    password: String,
}

async fn change_password(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<ChangePassword>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let token = token(&headers).unwrap_or_default();
    shared
        .services
        .change_password(&caller, token, sent.current, sent.password)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

type Id = Result<InPath<Uuid>, PathRejection>;

fn id(id: Id) -> Reply<Uuid> {
    id.map(|InPath(id)| id)
        .map_err(|_| Answer::invalid_request())
}

fn access_level(code: &str) -> Reply<AccessLevel> {
    AccessLevel::from_code(code).ok_or_else(Answer::invalid_request)
}

async fn members(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let me = caller.member();
    let members: Vec<Value> = shared
        .services
        .members(&caller)
        .await?
        .into_iter()
        .map(|listed| {
            json!({
                "id": listed.member.id,
                "name": listed.member.name,
                "access_level": listed.member.access_level.code(),
                "closed": listed.closed,
                "you": listed.member.id == me.id,
            })
        })
        .collect();
    Ok(Json(json!({ "members": members })))
}

#[derive(Deserialize)]
struct CreateMember {
    name: String,
    access_level: String,
}

async fn create_member(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<CreateMember>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let level = access_level(&sent.access_level)?;
    let new = shared
        .services
        .create_member(&caller, &sent.name, level)
        .await?;
    Ok(Json(json!({
        "name": new.member.name,
        "temporary_password": new.temporary_password,
    })))
}

#[derive(Deserialize)]
struct SetAccessLevel {
    access_level: String,
}

async fn set_access_level(
    State(shared): State<Shared>,
    headers: HeaderMap,
    member: Id,
    sent: Result<Json<SetAccessLevel>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let level = access_level(&body(sent)?.access_level)?;
    shared
        .services
        .set_access_level(&caller, id(member)?, level)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn reset_password(
    State(shared): State<Shared>,
    headers: HeaderMap,
    member: Id,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let password = shared.services.reset_password(&caller, id(member)?).await?;
    Ok(Json(json!({ "temporary_password": password })))
}

async fn close_member(
    State(shared): State<Shared>,
    headers: HeaderMap,
    member: Id,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    shared.services.close_member(&caller, id(member)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn requests_json(requests: &[AgentRequest]) -> Vec<Value> {
    requests
        .iter()
        .map(|r| {
            json!({
                "at": r.at.to_string(),
                "function": r.function,
                "status": r.status,
                "refusal": r.refusal,
            })
        })
        .collect()
}

/// E07-REQ-05, 18 — every key without its value, and the latest requests.
async fn agent_keys(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let found = shared.services.agent_keys(&caller).await?;
    let keys: Vec<Value> = found
        .keys
        .iter()
        .map(|key| {
            json!({
                "id": key.id,
                "name": key.name,
                "member": key.member.name,
                "access_level": key.member.access_level.code(),
                "member_closed": key.member_closed,
                "password_temporary": key.member.must_change_password,
                "created_by": key.created_by,
                "created_at": key.created_at.to_string(),
                "last_used_at": key.requests.first().map(|r| r.at.to_string()),
                "revoked": key.revoked.as_ref()
                    .map(|(by, at)| json!({ "by": by, "at": at.to_string() })),
                "requests": requests_json(&key.requests),
            })
        })
        .collect();
    Ok(Json(json!({
        "keys": keys,
        "unknown_requests": requests_json(&found.unknown),
    })))
}

#[derive(Deserialize)]
struct CreateAgentKey {
    name: String,
    member: Uuid,
}

/// E07-REQ-01, 02 — the only answer that ever holds the value of the key.
async fn create_agent_key(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<CreateAgentKey>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let new = shared
        .services
        .create_agent_key(&caller, &sent.name, sent.member)
        .await?;
    Ok(Json(json!({ "name": new.name, "value": new.value })))
}

/// E07-REQ-06
async fn revoke_agent_key(
    State(shared): State<Shared>,
    headers: HeaderMap,
    key: Id,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    shared.services.revoke_agent_key(&caller, id(key)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// E07-REQ-51, 52, 61 — every proposal, for every member. The agent's text travels as it was
/// written; the page shows it as plain text.
async fn proposals(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let found = shared.services.proposals(&caller).await?;
    // Open ones first, newest first, candidates and judgment values together.
    let mut order: Vec<(bool, jiff::Timestamp, Uuid, Value)> = found
        .judgments
        .iter()
        .map(|p| (p.decision.is_some(), p.proposed_at, p.id, judgment_json(p)))
        .collect();
    let candidates = found.lines.iter().map(|p| {
        (
            p.decision.is_some(),
            p.proposed_at,
            p.id,
            json!({
                "id": p.id,
                "kind": "candidate",
                "symbol": p.symbol,
                "company_name": p.company_name,
                "text": p.text,
                "links": p.links,
                "key": { "name": p.key_name, "revoked": p.key_revoked },
                "proposed_at": p.proposed_at.to_string(),
                "decision": p.decision.as_ref().map(|d| json!({
                    "kind": d.kind,
                    "by": d.by,
                    "at": d.at.to_string(),
                })),
                "listed": p.listed,
            }),
        )
    });
    order.extend(candidates);
    order.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(b.2.cmp(&a.2)));
    let proposals: Vec<Value> = order.into_iter().map(|(_, _, _, line)| line).collect();
    Ok(Json(
        json!({ "proposals": proposals, "may_decide": found.may_decide }),
    ))
}

/// A judgment proposal as the pages read it (epic 7, story 5): the agent's text travels as it was
/// written; the value in use is the judgment of the latest revision of the study.
fn judgment_json(p: &steadyinvest_services::JudgmentLine) -> Value {
    json!({
        "id": p.id,
        "kind": "judgment",
        "study": p.study,
        "symbol": p.symbol,
        "company_name": p.company_name,
        "field": p.field,
        "value": p.value.to_string(),
        "currency": p.currency,
        "study_version": p.study_version,
        "value_then": p.value_then.map(|v| v.to_string()),
        "value_now": p.value_now,
        "version_now": p.version_now,
        "text": p.text,
        "links": p.links,
        "key": { "name": p.key_name, "revoked": p.key_revoked },
        "proposed_at": p.proposed_at.to_string(),
        "decision": p.decision.as_ref().map(|d| json!({
            "kind": d.kind,
            "by": d.by,
            "at": d.at.to_string(),
            "revision": p.accepted_revision,
        })),
    })
}

/// E07-REQ-70 — the open judgment proposals of a study, for its page.
async fn study_proposals(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let lines = shared
        .services
        .study_judgment_proposals(&caller, id(study)?)
        .await?;
    let proposals: Vec<Value> = lines.iter().map(judgment_json).collect();
    Ok(Json(json!({ "proposals": proposals })))
}

/// The lock and the version that an acceptance is made on (AD-8).
#[derive(Deserialize)]
struct Held {
    token: Uuid,
    version: i32,
}

/// E07-REQ-71 to 74 — the lock holder accepts a judgment proposal as their own entry; the answer is
/// the study, recalculated.
async fn accept_judgment(
    State(shared): State<Shared>,
    headers: HeaderMap,
    path: Result<InPath<(Uuid, Uuid)>, PathRejection>,
    sent: Result<Json<Held>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let InPath((study, proposal)) = path.map_err(|_| Answer::invalid_request())?;
    let sent = body(sent)?;
    let view = shared
        .services
        .accept_judgment_proposal(&caller, study, proposal, sent.token, sent.version)
        .await?;
    Ok(Json(steadyinvest_services::study_json(&view)))
}

async fn decide(
    shared: &Shared,
    headers: &HeaderMap,
    proposal: Id,
    decision: ProposalDecision,
) -> Reply<Json<Value>> {
    let caller = caller(shared, headers).await?;
    let done = shared
        .services
        .decide_proposal(&caller, id(proposal)?, decision)
        .await?;
    Ok(Json(
        json!({ "symbol": done.symbol, "listed_before": done.listed_before }),
    ))
}

/// E07-REQ-56, 57, 59 — the symbol goes on the watchlist; no study, no request to EODHD.
async fn accept_proposal(
    State(shared): State<Shared>,
    headers: HeaderMap,
    proposal: Id,
) -> Reply<Json<Value>> {
    decide(&shared, &headers, proposal, ProposalDecision::Accept).await
}

/// E07-REQ-60
async fn reject_proposal(
    State(shared): State<Shared>,
    headers: HeaderMap,
    proposal: Id,
) -> Reply<Json<Value>> {
    decide(&shared, &headers, proposal, ProposalDecision::Reject).await
}

/// E05-REQ-01, 15, 16, 21, 90 — the Portfolio page, for every member.
async fn portfolio(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let view = shared.services.portfolio(&caller).await?;
    Ok(Json(steadyinvest_services::portfolio_json(&view)))
}

/// A trailing stop set or changed: the symbol of its security and its percentage.
#[derive(Deserialize)]
struct SentStop {
    key: Uuid,
    security: String,
    percentage: String,
}

/// E05-REQ-67, 68, 71
async fn set_stop(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SentStop>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let done = shared
        .services
        .set_stop(&caller, sent.key, &sent.security, &sent.percentage)
        .await?;
    Ok(Json(steadyinvest_services::recorded_json(&done)))
}

/// The percentage being typed in the stop form, for its security.
#[derive(Deserialize)]
struct StopTyped {
    security: String,
    percentage: String,
}

/// E05-REQ-71 — the level that the percentage typed would give; nothing is written.
async fn stop_preview(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<StopTyped>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let preview = shared
        .services
        .stop_preview(&caller, &sent.security, &sent.percentage)
        .await?;
    Ok(Json(steadyinvest_services::stop_preview_json(&preview)))
}

/// A trailing stop removed: the symbol of its security.
#[derive(Deserialize)]
struct StopRemoval {
    key: Uuid,
    security: String,
}

/// E05-REQ-72
async fn remove_stop(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<StopRemoval>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let done = shared
        .services
        .remove_stop(&caller, sent.key, &sent.security)
        .await?;
    Ok(Json(steadyinvest_services::recorded_json(&done)))
}

/// Every change of the portfolio carries the command key of the page (E05-REQ-22).
#[derive(Deserialize)]
struct NewBankAccount {
    key: Uuid,
    name: String,
    currency: String,
}

/// E05-REQ-02, 03, 04
async fn create_bank_account(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<NewBankAccount>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let done = shared
        .services
        .create_bank_account(&caller, sent.key, &sent.name, &sent.currency)
        .await?;
    Ok(Json(steadyinvest_services::recorded_json(&done)))
}

#[derive(Deserialize)]
struct NewName {
    key: Uuid,
    name: String,
}

/// E05-REQ-05
async fn rename_bank_account(
    State(shared): State<Shared>,
    headers: HeaderMap,
    account: Id,
    sent: Result<Json<NewName>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let account = id(account)?;
    let sent = body(sent)?;
    let done = shared
        .services
        .rename_bank_account(&caller, sent.key, account, &sent.name)
        .await?;
    Ok(Json(steadyinvest_services::recorded_json(&done)))
}

/// An entry of cash as the page sends it; the services check every value.
#[derive(Deserialize)]
struct SentEntry {
    kind: String,
    date: String,
    bank_account: Option<Uuid>,
    /// Absent for an opening holding, which moves no cash; a missing amount elsewhere is refused
    /// as an amount, not as a body.
    #[serde(default)]
    amount: String,
    to_bank_account: Option<Uuid>,
    to_amount: Option<String>,
    member: Option<Uuid>,
    #[serde(default)]
    security: Option<String>,
    #[serde(default)]
    quantity: Option<String>,
    #[serde(default)]
    price: Option<String>,
    #[serde(default)]
    fees: Option<String>,
    #[serde(default)]
    rate: Option<String>,
    /// For the trade preview of a correction: the entry it replaces.
    #[serde(default)]
    corrects: Option<Uuid>,
    /// An opening holding: its total cost in the quote currency and in CHF.
    #[serde(default)]
    cost: Option<String>,
    #[serde(default)]
    cost_chf: Option<String>,
    /// A dividend: the currency of its gross amount and tax withheld, the two amounts, the
    /// country that withheld the tax and the ex-dividend date.
    #[serde(default)]
    currency: Option<String>,
    #[serde(default)]
    gross: Option<String>,
    #[serde(default)]
    withheld: Option<String>,
    #[serde(default)]
    country: Option<String>,
    #[serde(default)]
    ex_date: Option<String>,
    /// A fee or other income: what it is for.
    #[serde(default)]
    description: Option<String>,
    /// Other income: a withholding refund, and the dividend it refunds.
    #[serde(default)]
    refund: bool,
    #[serde(default)]
    refunds: Option<Uuid>,
}

impl From<SentEntry> for CashRequest {
    fn from(e: SentEntry) -> Self {
        CashRequest {
            kind: e.kind,
            date: e.date,
            bank_account: e.bank_account,
            amount: e.amount,
            to_bank_account: e.to_bank_account,
            to_amount: e.to_amount,
            member: e.member,
            security: e.security,
            quantity: e.quantity,
            price: e.price,
            fees: e.fees,
            rate: e.rate,
            corrects: e.corrects,
            cost: e.cost,
            cost_chf: e.cost_chf,
            currency: e.currency,
            gross: e.gross,
            withheld: e.withheld,
            country: e.country,
            ex_date: e.ex_date,
            description: e.description,
            refund: e.refund,
            refunds: e.refunds,
            confirm_archived: false,
        }
    }
}

/// E05-REQ-30, 31, 35, 36 — what the trade form shows while the member types; nothing is written.
async fn trade_preview(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SentEntry>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let preview = shared.services.trade_preview(&caller, &sent.into()).await?;
    Ok(Json(steadyinvest_services::trade_preview_json(&preview)))
}

#[derive(Deserialize)]
struct NewEntry {
    key: Uuid,
    entry: SentEntry,
    /// E03-REQ-197 — the member confirmed that the entry brings back an archived study.
    #[serde(default)]
    confirm_archived: bool,
}

/// E05-REQ-07 to 14
async fn record_entry(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<NewEntry>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let request = CashRequest {
        confirm_archived: sent.confirm_archived,
        ..sent.entry.into()
    };
    let done = shared
        .services
        .record_entry(&caller, sent.key, &request)
        .await?;
    Ok(Json(steadyinvest_services::recorded_json(&done)))
}

#[derive(Deserialize)]
struct Correction {
    key: Uuid,
    reason: String,
    entry: SentEntry,
    #[serde(default)]
    confirm_archived: bool,
}

/// E05-REQ-17, 19, 20
async fn correct_entry(
    State(shared): State<Shared>,
    headers: HeaderMap,
    entry: Id,
    sent: Result<Json<Correction>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let entry = id(entry)?;
    let sent = body(sent)?;
    let request = CashRequest {
        confirm_archived: sent.confirm_archived,
        ..sent.entry.into()
    };
    let done = shared
        .services
        .correct_entry(&caller, sent.key, entry, &sent.reason, &request)
        .await?;
    Ok(Json(steadyinvest_services::recorded_json(&done)))
}

#[derive(Deserialize)]
struct Cancellation {
    key: Uuid,
    reason: String,
    #[serde(default)]
    confirm_archived: bool,
}

/// E05-REQ-18, 19, 20
async fn cancel_entry(
    State(shared): State<Shared>,
    headers: HeaderMap,
    entry: Id,
    sent: Result<Json<Cancellation>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let entry = id(entry)?;
    let sent = body(sent)?;
    let done = shared
        .services
        .cancel_entry_confirmed(
            &caller,
            sent.key,
            entry,
            &sent.reason,
            sent.confirm_archived,
        )
        .await?;
    Ok(Json(steadyinvest_services::recorded_json(&done)))
}

async fn mail(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let state = shared.services.mail_state(&caller).await?;
    let settings = state.settings.map(|s| {
        json!({
            "host": s.host,
            "port": s.port,
            "encryption": s.encryption_code(),
            "user": s.user.as_deref().unwrap_or_default(),
            "sender": s.sender,
        })
    });
    Ok(Json(
        json!({ "settings": settings, "password_set": state.password_set }),
    ))
}

#[derive(Deserialize)]
struct SaveMail {
    host: String,
    port: u16,
    encryption: String,
    user: String,
    sender: String,
    #[serde(default)]
    password: String,
}

async fn save_mail(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SaveMail>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let settings = MailSettings {
        host: sent.host,
        port: sent.port,
        encryption: MailSettings::encryption_from_code(&sent.encryption)
            .ok_or_else(Answer::invalid_request)?,
        user: Some(sent.user),
        sender: sent.sender,
    };
    shared
        .services
        .save_mail_settings(&caller, settings, Some(sent.password))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct SendTestMail {
    to: String,
}

async fn send_test_mail(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SendTestMail>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    shared
        .services
        .send_test_mail(&caller, &body(sent)?.to)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn backups(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let state = shared.services.backup_state(&caller).await?;
    let last = state.last.map(|run| {
        let reason = run.result.err();
        json!({
            "at": run.at.to_string(),
            // The page names this reason in its language.
            "stopped": reason.as_deref() == Some(STOPPED),
            "reason": reason,
        })
    });
    let (files, reason) = match state.files {
        Ok(files) => (files, None),
        Err(reason) => (Vec::new(), Some(reason)),
    };
    let files: Vec<Value> = files
        .into_iter()
        .map(|file| {
            json!({
                "name": file.name,
                "kind": file.kind.code(),
                "at": file.at.to_string(),
                "bytes": file.bytes,
            })
        })
        .collect();
    Ok(Json(json!({
        "last": last,
        "files": files,
        "folder_reason": reason,
        "running": state.running,
    })))
}

/// Answers once the backup has started, not when it ends: a large database takes longer than
/// `REQUEST_WAIT`. The page follows `running`, then finds the result under the moment given here.
async fn request_backup(
    State(shared): State<Shared>,
    headers: HeaderMap,
) -> Reply<(StatusCode, Json<Value>)> {
    let caller = caller(&shared, &headers).await?;
    let (at, work) = shared.services.start_backup(&caller)?;
    tokio::spawn(
        async move {
            match work.await {
                Ok(Ok(file)) => tracing::info!(file = file.name, "backup written"),
                Ok(Err(e)) => tracing::error!(error = %e, "backup failed"),
                Err(e) => tracing::error!(error = %e, "the backup stopped"),
            }
        }
        .in_current_span(),
    );
    Ok((StatusCode::ACCEPTED, Json(json!({ "at": at.to_string() }))))
}

async fn download_backup(
    State(shared): State<Shared>,
    headers: HeaderMap,
    name: Result<InPath<String>, PathRejection>,
    request: Request,
) -> Reply<Response> {
    let caller = caller(&shared, &headers).await?;
    let InPath(name) = name.map_err(|_| Answer::invalid_request())?;
    let path = shared.services.backup_path(&caller, &name).await?;
    let mut response = ServeFile::new(path)
        .try_call(request)
        .await
        .map_err(|e| Answer::from(Refusal::Backup(e.into())))?
        .into_response();
    // A listed name holds letters, digits, dots and hyphens only.
    let disposition = format!("attachment; filename=\"{name}\"");
    if let Ok(value) = HeaderValue::from_str(&disposition) {
        response.headers_mut().insert(CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

async fn provider(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let state = shared.services.provider_state(&caller)?;
    Ok(Json(json!({ "key_saved": state.key_saved })))
}

#[derive(Deserialize)]
struct SaveProviderKey {
    key: String,
}

async fn save_provider_key(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SaveProviderKey>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    shared
        .services
        .save_provider_key(&caller, &sent.key)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn runs(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let state = shared.services.update_state(&caller).await?;
    let runs: Vec<Value> = state
        .runs
        .into_iter()
        .map(|run| {
            let failed: Vec<Value> = run
                .failed
                .into_iter()
                .map(|f| json!({ "symbol": f.symbol, "phase": f.phase, "cause": f.cause }))
                .collect();
            json!({
                "id": run.id,
                "kind": run.kind,
                "started_at": run.started_at.to_string(),
                "ended_at": run.ended_at.map(|at| at.to_string()),
                "stop": run.stop,
                "updated": run.updated,
                "failed": failed,
                "rates_failed": run.rates_failed.iter()
                    .map(|f| json!({ "currency": f.currency, "cause": f.cause }))
                    .collect::<Vec<_>>(),
                "calls": run.calls,
                "sessions": run.sessions.map(|(first, last)| {
                    json!({ "first": first.to_string(), "last": last.to_string() })
                }),
            })
        })
        .collect();
    // Exact decimals carried as strings (INV-5); a currency without a rate has none (E04-REQ-54).
    let rates: Vec<Value> = state
        .rates
        .iter()
        .map(|line| {
            json!({
                "currency": line.currency,
                "rate": line.latest.as_ref().map(|r| r.rate.to_string()),
                "session": line.latest.as_ref().map(|r| r.session.to_string()),
            })
        })
        .collect();
    Ok(Json(json!({
        "budget": state.budget,
        "run_pause": state.run_pause,
        "statements_daily": state.statements_daily,
        "securities": state.securities,
        "rates": rates,
        "calls_today": state.calls_today,
        "limit_reached": state.limit_reached,
        "running": state.running,
        "runs": runs,
        "open_splits": open_splits_json(&state.open_splits),
    })))
}

/// "Update now": answers once the run has started. The page follows it under the identifier given
/// here.
async fn start_run(
    State(shared): State<Shared>,
    headers: HeaderMap,
) -> Reply<(StatusCode, Json<Value>)> {
    let caller = caller(&shared, &headers).await?;
    let (id, _) = shared.services.start_update(&caller).await?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
struct SaveRunPause {
    seconds: i64,
}

/// E04-REQ-100 — the pause of a run between two requests.
async fn save_run_pause(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SaveRunPause>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    shared
        .services
        .save_run_pause(&caller, sent.seconds)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct SaveStatementFrequency {
    daily: bool,
}

/// E04-REQ-62 — the statements at every run, or once a week.
async fn save_statement_frequency(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SaveStatementFrequency>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let daily = body(sent)?.daily;
    shared
        .services
        .save_statement_frequency(&caller, daily)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct SaveBudget {
    daily_calls: i64,
}

async fn save_budget(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SaveBudget>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    shared
        .services
        .save_daily_budget(&caller, sent.daily_calls)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// E04-REQ-38 — the update time, the zone and the next run, in that zone; `time` null while off.
async fn schedule(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let view = shared.services.schedule(&caller).await?;
    let hours = |t: jiff::civil::Time| format!("{:02}:{:02}", t.hour(), t.minute());
    Ok(Json(json!({
        "time": view.time.map(hours),
        "zone": view.zone,
        "zone_known": view.zone_known,
        "next": view.next.map(|(day, time)| json!({ "day": day.to_string(), "time": hours(time) })),
        "suggested_time": hours(SUGGESTED_TIME),
        "suggested_zone": DEFAULT_ZONE,
    })))
}

#[derive(Deserialize)]
struct SaveSchedule {
    /// `06:00`; null turns scheduling off.
    time: Option<String>,
    zone: String,
}

/// E04-REQ-35, 37 — save the update time and the zone, or turn scheduling off.
async fn save_schedule(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SaveSchedule>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    shared
        .services
        .save_schedule(&caller, sent.time.as_deref(), &sent.zone)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Ticker {
    ticker: String,
}

fn profile_json(profile: &Profile) -> Value {
    json!({
        "name": profile.name,
        "exchange": profile.exchange,
        "quote_currency": profile.quote_currency,
        "statement_currency": profile.statement_currency,
    })
}

async fn look_up(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<Ticker>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let company = shared
        .services
        .look_up(&caller, &body(sent)?.ticker)
        .await?;
    let mut answer = profile_json(&company.profile);
    answer["symbol"] = json!(company.symbol);
    answer["study"] = json!(company.study);
    Ok(Json(answer))
}

async fn watchlist(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let positions = shared.services.validated_positions(&caller).await?;
    let open = shared.services.open_splits(&caller).await?;
    // E04-REQ-42, 49 to 51 — the last update of each line and the age of its price, counted in
    // the installation's zone.
    let watched = shared.services.watched(&caller).await?;
    let days = watched.days;
    let lines: Vec<Value> = watched
        .lines
        .into_iter()
        .map(|watched| {
            let (line, stale, update) = (watched.line, watched.stale, watched.last_update);
            let new_data = watched.new_data;
            let failed = update
                .failed
                .map(|f| json!({ "cause": f.cause, "splits": f.splits }));
            let not_found = update.not_found_since.map(|at| days.of(at).to_string());
            // E03-REQ-13 — the zone of the latest validation, or where the price stood outside
            // the forecast range then.
            let zone = line
                .study
                .and_then(|study| positions.get(&study).copied().flatten());
            // Decimals travel as strings (AD-10).
            let price = line.price.map(|p| {
                json!({ "value": p.value.to_string(), "currency": p.currency, "date": p.session_date })
            });
            json!({
                "symbol": line.symbol,
                "company": line.profile.as_ref().map(profile_json),
                "price": price,
                "stale": stale,
                "last_update": failed,
                "not_found_since": not_found,
                "zone": zone,
                "followed_by": line.followed_by,
                "followed_at": line.followed_at.to_string(),
                "study": line.study,
                // E03-REQ-195, 203 — a followed security keeps the link of its archived study.
                "study_archived": line.study_archived,
                // E04-REQ-68 — its study has new data waiting.
                "new_data": new_data,
                "open_splits":
                    open_splits_json(open.iter().filter(|w| w.symbol == line.symbol)),
            })
        })
        .collect();
    Ok(Json(
        json!({ "securities": lines, "unknown_zone": days.unknown }),
    ))
}

async fn follow(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<Ticker>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    shared.services.follow(&caller, &body(sent)?.ticker).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// E04-REQ-103, 106 — "Update" on a watchlist line: the run of kind "one" of that security.
async fn update_one(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<Ticker>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let done = shared
        .services
        .update_one(&caller, &body(sent)?.ticker)
        .await?;
    Ok(Json(one_update_json(&done)))
}

#[derive(Deserialize)]
struct Tickers {
    tickers: Vec<String>,
}

/// E04-REQ-102 — "Update the selection": answers once the run has started, like "Update now".
async fn update_selection(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<Tickers>, JsonRejection>,
) -> Reply<(StatusCode, Json<Value>)> {
    let caller = caller(&shared, &headers).await?;
    let tickers = body(sent)?.tickers;
    let (id, _) = shared.services.update_selection(&caller, &tickers).await?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "id": id }))))
}

async fn stop_following(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<Ticker>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    shared
        .services
        .stop_following(&caller, &body(sent)?.ticker)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// E04-REQ-32 — a member rejects a waiting split.
async fn reject_split(
    State(shared): State<Shared>,
    headers: HeaderMap,
    split: Id,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    shared.services.reject_split(&caller, id(split)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// E04-REQ-85 — what confirming a split does: its factor, and each per-share judgment and typed
/// figure of the study before and after, as exact decimals in text (AD-10).
async fn split_question(
    State(shared): State<Shared>,
    headers: HeaderMap,
    split: Id,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let question = shared.services.split_question(&caller, id(split)?).await?;
    Ok(Json(steadyinvest_services::split_question_json(&question)))
}

/// E04-REQ-84 — a member confirms a waiting split, or keeps one no longer listed.
async fn confirm_split(
    State(shared): State<Shared>,
    headers: HeaderMap,
    split: Id,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    shared.services.confirm_split(&caller, id(split)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct SetNumberFormat {
    number_format: String,
}

async fn set_number_format(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SetNumberFormat>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let format =
        NumberFormat::from_code(&body(sent)?.number_format).ok_or_else(Answer::invalid_request)?;
    shared.services.set_number_format(&caller, format).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct SetChartAxes {
    chart_axes: String,
}

/// E03-REQ-147 — one axis or separate axes on the growth chart, saved for the member.
async fn set_chart_axes(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<SetChartAxes>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let axes = ChartAxes::from_code(&body(sent)?.chart_axes).ok_or_else(Answer::invalid_request)?;
    shared.services.set_chart_axes(&caller, axes).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn studies(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let lines: Vec<Value> = shared
        .services
        .studies(&caller)
        .await?
        .into_iter()
        .map(|listed| {
            // E03-REQ-20 — the state, the date of the latest validation, who edits now, the number
            // of notes. Story 3.13 — the latest validation at the latest price (zone, ratio,
            // total return, EPS growth, position in the range), and the date of that price.
            let validated = listed.line.validation.as_ref();
            let at = listed.at_price.as_ref().map(at_price_json);
            let field = |key: &str| at.as_ref().map_or(Value::Null, |a| a[key].clone());
            json!({
                "id": listed.line.id,
                "symbol": listed.line.symbol,
                "company_name": listed.line.company_name,
                // `null` when the study could not be calculated: the log says why.
                "state": (!listed.unreadable).then(|| listed.state().code()),
                "zone": field("position"),
                "ratio": field("ratio"),
                "return": field("return"),
                "eps_growth": field("eps_growth"),
                "range": field("range"),
                "provisional": field("provisional"),
                "split_waiting": field("split_waiting"),
                "price_date": listed.price.as_ref().map(|p| p.session.clone()),
                "price_stale": listed.price.as_ref().is_some_and(|p| p.stale),
                "validated_at": validated.map(|v| v.at.to_string()),
                "validated_by": validated.map(|v| v.author.clone()),
                "editor": listed.editor,
                "notes": listed.line.notes,
                // E04-REQ-68 — new data waits beside it.
                "new_data": listed.new_data.waiting(),
                // E01-REQ-40 — read again under the current method, its range moved: to review.
                "to_review": listed.validation.as_ref().is_some_and(|v| v.to_review()),
                "created_by": listed.line.created_by,
                "created_at": listed.line.created_at.to_string(),
                // E03-REQ-193 — the page leaves it out unless « Show archived » is ticked.
                "archived": steadyinvest_services::archiving_json(listed.line.archived.as_ref()),
            })
        })
        .collect();
    Ok(Json(json!({ "studies": lines })))
}

#[derive(Deserialize)]
struct CreateStudy {
    ticker: String,
    #[serde(default)]
    empty: bool,
    #[serde(default)]
    currency: Option<String>,
    #[serde(default)]
    company_name: Option<String>,
}

async fn create_study(
    State(shared): State<Shared>,
    headers: HeaderMap,
    sent: Result<Json<CreateStudy>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let request = StudyRequest {
        ticker: sent.ticker,
        empty: sent.empty,
        currency: sent.currency,
        company_name: sent.company_name,
    };
    let opened = shared.services.create_study(&caller, &request).await?;
    Ok(Json(json!({ "id": opened.id, "existed": opened.existed })))
}

async fn study(State(shared): State<Shared>, headers: HeaderMap, study: Id) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let view = shared.services.study(&caller, id(study)?).await?;
    Ok(Json(steadyinvest_services::study_json(&view)))
}

/// E03-REQ-117 — the PDF of a study, in the reader's language, as a download.
async fn study_pdf(State(shared): State<Shared>, headers: HeaderMap, study: Id) -> Reply<Response> {
    let caller = caller(&shared, &headers).await?;
    let document = shared.services.study_pdf(&caller, id(study)?).await?;
    let mut response = (
        [(axum::http::header::CONTENT_TYPE, "application/pdf")],
        document.bytes,
    )
        .into_response();
    // The name holds letters, digits, dots and hyphens only.
    let disposition = format!("attachment; filename=\"{}\"", document.file_name);
    if let Ok(value) = HeaderValue::from_str(&disposition) {
        response.headers_mut().insert(CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

/// E04-REQ-105, 106 — "Refresh price": the run of kind "one" of the study's security, and how it
/// went.
async fn refresh_price(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let done = shared.services.refresh_price(&caller, id(study)?).await?;
    Ok(Json(one_update_json(&done)))
}

/// How a run of one security went: `done`, `failed` with the code of its cause and whether it was
/// the split feed's, or `going`.
fn one_update_json(done: &OneUpdate) -> Value {
    match done {
        OneUpdate::Done => json!({ "state": "done" }),
        OneUpdate::Failed { splits, cause } => {
            json!({ "state": "failed", "splits": splits, "cause": cause })
        }
        OneUpdate::Going => json!({ "state": "going" }),
    }
}

#[derive(Deserialize)]
struct Fold {
    section: i16,
    folded: bool,
}

async fn fold(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<Fold>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    shared
        .services
        .fold(&caller, id(study)?, sent.section, sent.folded)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// E03-REQ-31 — "Edit": the lock, its token and the version of the study.
async fn take_lock(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let taken = shared.services.take_lock(&caller, id(study)?).await?;
    Ok(Json(json!({
        "session": taken.session,
        "token": taken.token,
        "version": taken.version,
    })))
}

#[derive(Deserialize)]
struct AskedSession {
    #[serde(default)]
    session: Option<Uuid>,
}

/// E03-REQ-64 — the lock and the version, asked every 5 seconds by an open page; with `session`,
/// the end of that session of the caller (E03-REQ-58). Never counted as input (E03-REQ-55).
async fn lock_state(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    asked: Result<Query<AskedSession>, QueryRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let Query(asked) = asked.map_err(|_| Answer::invalid_request())?;
    let view = shared
        .services
        .lock_state(&caller, id(study)?, asked.session)
        .await?;
    Ok(Json(steadyinvest_services::lock_json(&view)))
}

/// E03-REQ-54 — an activity signal of the holder's page.
async fn signal(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<Lock>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    shared
        .services
        .signal(&caller, id(study)?, sent.token)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct EndFor {
    session: Uuid,
}

/// E03-REQ-61 — an administrator ends the session they confirmed.
async fn end_lock_of(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<EndFor>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    shared
        .services
        .end_lock_of(&caller, id(study)?, sent.session)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Lock {
    token: Uuid,
}

async fn end_lock(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<Lock>, JsonRejection>,
) -> Reply<StatusCode> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    shared
        .services
        .end_lock(&caller, id(study)?, sent.token)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A change of the study names the lock token and the version it was made on (AD-8).
#[derive(Deserialize)]
struct Change {
    token: Uuid,
    version: i32,
    #[serde(default)]
    entry: Option<Entry>,
}

/// E03-REQ-35, E03-REQ-49 — one confirmed entry; the answer is the study, recalculated.
async fn enter(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<Change>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let entry = sent.entry.ok_or_else(Answer::invalid_request)?;
    let view = shared
        .services
        .enter(&caller, id(study)?, sent.token, sent.version, &entry)
        .await?;
    Ok(Json(steadyinvest_services::study_json(&view)))
}

/// E03-REQ-87 — the study calculated with a line where the member drags it; nothing is stored.
async fn preview(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<Change>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let entry = sent.entry.ok_or_else(Answer::invalid_request)?;
    let view = shared
        .services
        .preview(&caller, id(study)?, sent.token, sent.version, &entry)
        .await?;
    Ok(Json(steadyinvest_services::study_json(&view)))
}

/// E03-REQ-67 — undo the caller's latest entry of this editing session.
async fn undo(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<Change>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let view = shared
        .services
        .undo(&caller, id(study)?, sent.token, sent.version)
        .await?;
    Ok(Json(steadyinvest_services::study_json(&view)))
}

/// E03-REQ-98 — validate the study: refused with what blocks it, or a new revision that keeps
/// the verdict with the validator and the date.
async fn validate(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<Change>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let view = shared
        .services
        .validate(&caller, id(study)?, sent.token, sent.version)
        .await?;
    Ok(Json(steadyinvest_services::study_json(&view)))
}

/// The reading that the member saw, which a confirmation names.
#[derive(Deserialize)]
struct ConfirmRereading {
    rereading: Uuid,
}

/// E01-REQ-41 — a member confirms the moved range of a validation read again under the current
/// method: the study is no longer to review.
async fn confirm_rereading(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<ConfirmRereading>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let view = shared
        .services
        .confirm_rereading(&caller, id(study)?, sent.rereading)
        .await?;
    Ok(Json(steadyinvest_services::study_json(&view)))
}

/// E03-REQ-51 — who set a judgment, when, under which method, from which facts.
async fn judgment_details(
    State(shared): State<Shared>,
    headers: HeaderMap,
    path: Result<InPath<(Uuid, String)>, PathRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let InPath((study, field)) = path.map_err(|_| Answer::invalid_request())?;
    let details = shared
        .services
        .judgment_details(&caller, study, &field)
        .await?;
    let facts: Vec<Value> = details
        .facts
        .iter()
        .map(|f| {
            json!({
                "kind": f.kind,
                "period": f.period,
                "value": f.value.to_string(),
                "currency": f.currency,
                "revision": f.revision,
            })
        })
        .collect();
    Ok(Json(json!({
        "basis": details.basis.map(|b| json!({
            "author": b.author,
            "at": b.at,
            "revision": b.revision,
            "method_version": b.method_version,
        })),
        "facts": facts,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewNote {
    text: String,
    #[serde(default)]
    concern: bool,
    #[serde(default)]
    corrects: Option<Uuid>,
}

/// E03-REQ-106, 108, 109 — a note, without the lock; with `corrects`, the correction of one's own
/// note. The answer is the notes of the study.
async fn add_note(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<NewNote>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let sent = body(sent)?;
    let notes = shared
        .services
        .add_note(&caller, id(study)?, &sent.text, sent.concern, sent.corrects)
        .await?;
    Ok(Json(
        json!({ "notes": steadyinvest_services::notes_json(&notes) }),
    ))
}

#[derive(Deserialize)]
struct Archiving {
    #[serde(default)]
    reason: Option<String>,
}

/// E03-REQ-187 to 189 — archive a study, with an optional reason. The answer is the study.
async fn archive_study(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<Archiving>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let id = id(study)?;
    let sent = body(sent)?;
    shared
        .services
        .archive_study(&caller, id, sent.reason.as_deref())
        .await?;
    let view = shared.services.study(&caller, id).await?;
    Ok(Json(steadyinvest_services::study_json(&view)))
}

/// E03-REQ-190 — bring an archived study back. The answer is the study.
async fn bring_back_study(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let id = id(study)?;
    shared.services.bring_back_study(&caller, id).await?;
    let view = shared.services.study(&caller, id).await?;
    Ok(Json(steadyinvest_services::study_json(&view)))
}

#[derive(Deserialize)]
struct Deletion {
    /// The symbol of the study's security, typed again (E03-REQ-209).
    symbol: String,
    reason: String,
}

/// E03-REQ-205 to 210 — delete a study completely, with its symbol typed again and a reason. The
/// answer is the symbol of its security.
async fn delete_study(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
    sent: Result<Json<Deletion>, JsonRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let id = id(study)?;
    let sent = body(sent)?;
    let symbol = shared
        .services
        .delete_study(&caller, id, &sent.symbol, &sent.reason)
        .await?;
    Ok(Json(json!({ "symbol": symbol })))
}

/// E03-REQ-211 — the log of the administration, newest first.
async fn log(State(shared): State<Shared>, headers: HeaderMap) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let lines = shared.services.log(&caller).await?;
    Ok(Json(steadyinvest_services::log_json(&lines)))
}

/// E03-REQ-110, 111 — withdraw a concern; the note stays. The answer is the notes of the study.
async fn withdraw_concern(
    State(shared): State<Shared>,
    headers: HeaderMap,
    path: Result<InPath<(Uuid, Uuid)>, PathRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let InPath((study, note)) = path.map_err(|_| Answer::invalid_request())?;
    let notes = shared
        .services
        .withdraw_concern(&caller, study, note)
        .await?;
    Ok(Json(
        json!({ "notes": steadyinvest_services::notes_json(&notes) }),
    ))
}

/// E03-REQ-113 — the revisions, notes and withdrawals of a study, newest first.
async fn history(
    State(shared): State<Shared>,
    headers: HeaderMap,
    study: Id,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let items = shared.services.history(&caller, id(study)?).await?;
    Ok(Json(
        json!({ "items": steadyinvest_services::history_json(&items) }),
    ))
}

/// E03-REQ-114 — an earlier revision of a study, for reading, with its verdict.
async fn revision(
    State(shared): State<Shared>,
    headers: HeaderMap,
    path: Result<InPath<(Uuid, i32)>, PathRejection>,
) -> Reply<Json<Value>> {
    let caller = caller(&shared, &headers).await?;
    let InPath((study, number)) = path.map_err(|_| Answer::invalid_request())?;
    let view = shared.services.revision(&caller, study, number).await?;
    Ok(Json(steadyinvest_services::study_json(&view)))
}
