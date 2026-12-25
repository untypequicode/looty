//! Application GitHub de l'instance et comptes GitHub des membres (ADR 0026).

use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
    Json, Router,
};
use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64URL};
use base64::Engine;
use chrono::{DateTime, Utc};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::sync::OnceLock;
use std::time::Duration;
use tower_sessions::Session;
use uuid::Uuid;

use crate::access::AuthUser;
use crate::admin::require_super_admin;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

const FLOW_KEY: &str = "github_flow";

#[cfg(test)]
thread_local! {
    pub(crate) static TEST_BASE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn api_base() -> String {
    #[cfg(test)]
    if let Some(b) = TEST_BASE.with(|b| b.borrow().clone()) {
        return b;
    }
    "https://api.github.com".into()
}

fn web_base() -> String {
    #[cfg(test)]
    if let Some(b) = TEST_BASE.with(|b| b.borrow().clone()) {
        return b;
    }
    "https://github.com".into()
}

#[derive(Debug, PartialEq)]
pub(crate) enum GhError {
    Unreachable,
    Unauthorized,
    Forbidden,
    NotFound,
    RateLimited,
    Other(u16),
}

impl From<GhError> for ApiError {
    fn from(e: GhError) -> Self {
        ApiError::bad_request(match e {
            GhError::Unreachable => "github_unreachable",
            GhError::Unauthorized => "github_unauthorized",
            GhError::Forbidden => "github_no_permission",
            GhError::NotFound => "github_not_found",
            GhError::RateLimited => "github_rate_limited",
            GhError::Other(_) => "github_error",
        })
    }
}

pub(crate) fn http() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| reqwest::Client::builder().timeout(Duration::from_secs(15)).user_agent("looty").build().expect("http client"))
}

fn error_of(status: u16, headers: &HeaderMap) -> GhError {
    let limited = headers.get("x-ratelimit-remaining").is_some_and(|v| v == "0") || headers.contains_key("retry-after");
    match status {
        401 => GhError::Unauthorized,
        403 | 429 if limited => GhError::RateLimited,
        403 => GhError::Forbidden,
        404 | 410 => GhError::NotFound,
        s => GhError::Other(s),
    }
}

pub(crate) async fn send(req: reqwest::RequestBuilder) -> Result<(Value, HeaderMap), GhError> {
    let r = req
        .header("accept", "application/vnd.github.full+json")
        .header("x-github-api-version", "2022-11-28")
        .send()
        .await
        .map_err(|e| {
            tracing::warn!("github: {}", e.without_url());
            GhError::Unreachable
        })?;
    let (status, headers) = (r.status(), r.headers().clone());
    if !status.is_success() {
        return Err(error_of(status.as_u16(), &headers));
    }
    let body = r.bytes().await.map_err(|_| GhError::Unreachable)?;
    if body.is_empty() {
        return Ok((Value::Null, headers));
    }
    serde_json::from_slice(&body).map(|v| (v, headers)).map_err(|_| GhError::Other(status.as_u16()))
}

pub(crate) async fn get_json(path: &str, token: &str) -> Result<Value, GhError> {
    Ok(send(http().get(format!("{}{path}", api_base())).bearer_auth(token)).await?.0)
}

#[derive(sqlx::FromRow)]
pub(crate) struct App {
    app_id: i64,
    name: String,
    html_url: String,
    owner_login: Option<String>,
    client_id: String,
    client_secret_enc: String,
    private_key_enc: String,
    webhook_secret_enc: Option<String>,
    pub(crate) last_webhook_at: Option<DateTime<Utc>>,
}

impl App {
    pub(crate) fn install_url(&self) -> String {
        format!("{}/installations/new", self.html_url)
    }
}

pub(crate) async fn app(pool: &PgPool) -> ApiResult<Option<App>> {
    Ok(sqlx::query_as(
        "SELECT app_id, name, html_url, owner_login, client_id, client_secret_enc, private_key_enc, webhook_secret_enc, last_webhook_at
         FROM github_app WHERE id = 1",
    )
    .fetch_optional(pool)
    .await?)
}

pub(crate) async fn require_app(pool: &PgPool) -> ApiResult<App> {
    app(pool).await?.ok_or_else(|| ApiError::bad_request("github_not_configured"))
}

fn secret(enc: &str) -> ApiResult<String> {
    crate::crypto::decrypt(enc).ok_or_else(|| ApiError::bad_request("github_secret_unreadable"))
}

fn app_jwt(app_id: i64, pem: &str, now: i64) -> ApiResult<String> {
    let bad = || ApiError::bad_request("github_secret_unreadable");
    let der = B64.decode(pem.lines().filter(|l| !l.starts_with("-----")).map(str::trim).collect::<String>()).map_err(|_| bad())?;
    let key = ring::signature::RsaKeyPair::from_der(&der).map_err(|_| bad())?;
    let head = B64URL.encode(r#"{"alg":"RS256","typ":"JWT"}"#);
    // Une minute de marge pour les horloges ; GitHub refuse plus de dix minutes de validité.
    let claims = B64URL.encode(json!({ "iat": now - 60, "exp": now + 540, "iss": app_id.to_string() }).to_string());
    let input = format!("{head}.{claims}");
    let mut sig = vec![0u8; key.public().modulus_len()];
    key.sign(&ring::signature::RSA_PKCS1_SHA256, &ring::rand::SystemRandom::new(), input.as_bytes(), &mut sig).map_err(|_| bad())?;
    Ok(format!("{input}.{}", B64URL.encode(sig)))
}

fn repo_tokens() -> &'static DashMap<i64, (String, DateTime<Utc>)> {
    static T: OnceLock<DashMap<i64, (String, DateTime<Utc>)>> = OnceLock::new();
    T.get_or_init(DashMap::new)
}

pub(crate) fn forget_repo_token(repo_id: i64) {
    repo_tokens().remove(&repo_id);
}

pub(crate) async fn repo_token(pool: &PgPool, repo_id: i64, repo: &str) -> ApiResult<String> {
    if let Some(t) = repo_tokens().get(&repo_id) {
        if t.1 > Utc::now() + chrono::Duration::minutes(5) {
            return Ok(t.0.clone());
        }
    }
    new_repo_token(pool, repo_id, repo).await
}

pub(crate) async fn new_repo_token(pool: &PgPool, repo_id: i64, repo: &str) -> ApiResult<String> {
    let app = require_app(pool).await?;
    let jwt = app_jwt(app.app_id, &secret(&app.private_key_enc)?, Utc::now().timestamp())?;
    let missing = |e: GhError| match e {
        GhError::NotFound | GhError::Forbidden => ApiError::bad_request("github_not_installed"),
        e => e.into(),
    };
    let install = get_json(&format!("/repos/{repo}/installation"), &jwt).await.map_err(missing)?;
    let id = install["id"].as_i64().ok_or(GhError::Other(200))?;
    let body = json!({ "repository_ids": [repo_id], "permissions": { "issues": "read", "metadata": "read" } });
    let (v, _) = send(http().post(format!("{}/app/installations/{id}/access_tokens", api_base())).bearer_auth(&jwt).json(&body)).await.map_err(missing)?;
    let token = v["token"].as_str().ok_or(GhError::Other(200))?.to_string();
    let until = v["expires_at"].as_str().and_then(|s| s.parse().ok()).unwrap_or_else(|| Utc::now() + chrono::Duration::minutes(50));
    repo_tokens().insert(repo_id, (token.clone(), until));
    Ok(token)
}

fn reachable(base: &str) -> bool {
    let Ok(u) = reqwest::Url::parse(base) else { return false };
    let host = u.host_str().unwrap_or_default().trim_matches(['[', ']']).to_lowercase();
    if u.scheme() != "https" {
        return false;
    }
    match host.parse::<std::net::IpAddr>() {
        Ok(ip) => !crate::caldav::is_private(ip),
        Err(_) => host.contains('.') && ![".local", ".lan", ".home", ".internal", ".home.arpa", ".localhost"].iter().any(|s| host.ends_with(s)),
    }
}

const EVENTS: [&str; 3] = ["issues", "sub_issues", "issue_comment"];

/// Événements qu'une application créée par une version précédente ne reçoit pas encore.
fn missing_events(app: &Value) -> Vec<&'static str> {
    let Some(on) = app["events"].as_array() else { return Vec::new() };
    EVENTS.into_iter().filter(|e| !on.iter().any(|o| o == e)).collect()
}

fn manifest(base: &str) -> Value {
    let base = base.trim_end_matches('/');
    let host = reqwest::Url::parse(base).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    let name: String = format!("Looty {host}").chars().take(34).collect();
    let mut m = json!({
        "name": name.trim(),
        "url": base,
        "redirect_url": format!("{base}/api/github/app/callback"),
        "callback_urls": [format!("{base}/api/github/callback")],
        "setup_url": format!("{base}/api/github/installed"),
        "setup_on_update": true,
        // Une application privée n'est utilisable que par les membres de l'organisation qui la possède.
        "public": true,
        "default_permissions": { "issues": "write", "metadata": "read" },
    });
    if reachable(base) {
        m["hook_attributes"] = json!({ "url": format!("{base}/api/github/webhook"), "active": true });
        m["default_events"] = json!(EVENTS);
    }
    m
}

/// Gardé en session : le retour n'est accepté que dans le navigateur, et pour la personne, qui a lancé l'étape.
#[derive(Serialize, Deserialize)]
struct Flow {
    kind: String,
    state: String,
    verifier: String,
    user: Uuid,
    back: String,
}

fn random_token() -> String {
    B64URL.encode(rand::random::<[u8; 32]>())
}

async fn begin(session: &Session, kind: &str, user: Uuid, back: Option<&str>) -> ApiResult<Flow> {
    let flow = Flow { kind: kind.into(), state: random_token(), verifier: random_token(), user, back: crate::auth::safe_redirect(back) };
    session.insert(FLOW_KEY, &flow).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(flow)
}

#[derive(Deserialize)]
struct Callback {
    code: Option<String>,
    state: Option<String>,
}

fn back_to(path: &str, key: &str, value: &str) -> Response {
    let sep = if path.contains('?') { '&' } else { '?' };
    Redirect::to(&format!("{path}{sep}{key}={value}")).into_response()
}

async fn resume(session: &Session, kind: &str, user: Option<AuthUser>, q: &Callback) -> Result<(Flow, AuthUser, String), Response> {
    let flow: Option<Flow> = session.remove(FLOW_KEY).await.ok().flatten();
    let Some(flow) = flow.filter(|f| f.kind == kind && q.state.as_deref() == Some(f.state.as_str())) else {
        return Err(back_to("/", "github_error", "github_flow_expired"));
    };
    let Some(user) = user.filter(|u| u.id == flow.user) else {
        return Err(back_to("/", "github_error", "github_flow_expired"));
    };
    let code = q.code.clone().filter(|c| !c.is_empty() && c.len() <= 200 && c.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)));
    match code {
        Some(code) => Ok((flow, user, code)),
        None => Err(back_to(&flow.back, "github_error", "github_cancelled")),
    }
}

fn finish(flow: &Flow, r: ApiResult<()>, done: &str) -> Response {
    match r {
        Ok(()) => back_to(&flow.back, "github", done),
        Err(ApiError::BadRequest(code) | ApiError::Conflict(code)) => back_to(&flow.back, "github_error", &code),
        Err(e) => {
            tracing::error!("github: {e:?}");
            back_to(&flow.back, "github_error", "github_error")
        }
    }
}

pub fn admin_routes() -> Router<AppState> {
    Router::new().route("/", get(admin_status).delete(forget_app)).route("/manifest", post(start_manifest)).route("/installations", get(installations))
}

async fn admin_status(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Value>> {
    require_super_admin(&user)?;
    let app = app(&state.pool).await?;
    let (accounts, boards): (i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM github_accounts), (SELECT count(DISTINCT board_id) FROM github_boards)").fetch_one(&state.pool).await?;
    Ok(Json(json!({
        "app": app.map(|a| json!({
            "name": a.name, "html_url": a.html_url, "owner": a.owner_login,
            "webhook": a.webhook_secret_enc.is_some(), "last_webhook_at": a.last_webhook_at,
        })),
        "reachable": reachable(&state.base_url),
        "accounts": accounts,
        "boards": boards,
    })))
}

async fn get_as_app(pool: &PgPool, path: &str) -> ApiResult<Value> {
    let app = require_app(pool).await?;
    let jwt = app_jwt(app.app_id, &secret(&app.private_key_enc)?, Utc::now().timestamp())?;
    Ok(get_json(path, &jwt).await?)
}

async fn installations(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Value>> {
    require_super_admin(&user)?;
    let list = get_as_app(&state.pool, "/app/installations?per_page=100").await?;
    let app = get_as_app(&state.pool, "/app").await?;
    let missing = if require_app(&state.pool).await?.webhook_secret_enc.is_some() { missing_events(&app) } else { Vec::new() };
    let settings = app["slug"].as_str().map(|slug| {
        let of = app["owner"]["login"].as_str().filter(|_| app["owner"]["type"] == "Organization").map(|o| format!("/organizations/{o}")).unwrap_or_default();
        format!("{}{of}/settings/apps/{slug}/permissions", web_base())
    });
    Ok(Json(json!({
        "accounts": list.as_array().into_iter().flatten().filter_map(|i| i["account"]["login"].as_str()).collect::<Vec<_>>(),
        "missing_events": missing, "events_url": settings,
    })))
}

/// Code du problème, vide si tout va bien.
pub(crate) async fn diagnose(pool: &PgPool) -> Option<(&'static str, String)> {
    let app = app(pool).await.ok().flatten()?;
    Some(match get_as_app(pool, "/app").await {
        Err(ApiError::BadRequest(m)) if m == "github_secret_unreadable" => ("github_secret", app.name),
        Err(ApiError::BadRequest(m)) if m == "github_unauthorized" || m == "github_not_found" => ("github_app_refused", app.name),
        Err(_) => ("github_unreachable", app.name),
        Ok(_) if app.webhook_secret_enc.is_none() => ("github_no_webhook", app.name),
        Ok(_) if app.last_webhook_at.is_none() => ("github_no_message", app.name),
        Ok(v) if !missing_events(&v).is_empty() => ("github_missing_events", app.name),
        Ok(_) => ("", app.name),
    })
}

#[derive(Deserialize)]
struct ManifestReq {
    organization: Option<String>,
    redirect: Option<String>,
}

async fn start_manifest(State(state): State<AppState>, session: Session, user: AuthUser, Json(p): Json<ManifestReq>) -> ApiResult<Json<Value>> {
    require_super_admin(&user)?;
    if app(&state.pool).await?.is_some() {
        return Err(ApiError::Conflict("github_app_exists".into()));
    }
    let org = p.organization.as_deref().map(str::trim).filter(|o| !o.is_empty());
    if org.is_some_and(|o| o.len() > 39 || !o.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
        return Err(ApiError::bad_request("github_invalid_organization"));
    }
    let flow = begin(&session, "app", user.id, p.redirect.as_deref()).await?;
    let owner = org.map(|o| format!("/organizations/{o}")).unwrap_or_default();
    Ok(Json(json!({
        "action": format!("{}{owner}/settings/apps/new?state={}", web_base(), flow.state),
        "manifest": manifest(&state.base_url).to_string(),
    })))
}

async fn app_callback(State(state): State<AppState>, session: Session, user: Option<AuthUser>, Query(q): Query<Callback>) -> Response {
    let (flow, user, code) = match resume(&session, "app", user, &q).await {
        Ok(f) => f,
        Err(r) => return r,
    };
    let r = async {
        require_super_admin(&user)?;
        let (v, _) = send(http().post(format!("{}/app-manifests/{code}/conversions", api_base()))).await?;
        save_app(&state.pool, &v).await
    };
    finish(&flow, r.await, "created")
}

async fn save_app(pool: &PgPool, v: &Value) -> ApiResult<()> {
    let text = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).ok_or_else(|| ApiError::from(GhError::Other(200)));
    let n = sqlx::query(
        "INSERT INTO github_app (id, app_id, name, html_url, owner_login, client_id, client_secret_enc, private_key_enc, webhook_secret_enc)
         VALUES (1, $1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT (id) DO NOTHING",
    )
    .bind(v["id"].as_i64().ok_or(GhError::Other(200))?)
    .bind(text("name")?)
    .bind(text("html_url")?)
    .bind(v["owner"]["login"].as_str())
    .bind(text("client_id")?)
    .bind(crate::crypto::encrypt(text("client_secret")?))
    .bind(crate::crypto::encrypt(text("pem")?))
    .bind(v["webhook_secret"].as_str().filter(|s| !s.is_empty()).map(crate::crypto::encrypt))
    .execute(pool)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::Conflict("github_app_exists".into()));
    }
    Ok(())
}

async fn forget_app(State(state): State<AppState>, user: AuthUser) -> ApiResult<StatusCode> {
    require_super_admin(&user)?;
    let boards: Vec<(Uuid, Uuid)> = sqlx::query_as("SELECT DISTINCT g.board_id, b.workspace_id FROM github_boards g JOIN boards b ON b.id = g.board_id").fetch_all(&state.pool).await?;
    let mut tx = state.pool.begin().await?;
    for table in ["github_boards", "github_accounts", "github_app"] {
        sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table}"))).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    repo_tokens().clear();
    for (board, ws) in boards {
        crate::github_sync::announce(&state, ws, board).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub fn user_routes() -> Router<AppState> {
    Router::new().route("/", get(my_account).delete(disconnect)).route("/connect", post(connect))
}

pub(crate) async fn login_of(pool: &PgPool, user: Uuid) -> ApiResult<Option<(String, bool)>> {
    Ok(sqlx::query_as("SELECT login, broken FROM github_accounts WHERE user_id = $1").bind(user).fetch_optional(pool).await?)
}

async fn my_account(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Value>> {
    let account = login_of(&state.pool, user.id).await?;
    let app = app(&state.pool).await?;
    Ok(Json(json!({
        "available": app.is_some(),
        "install_url": app.map(|a| a.install_url()),
        "account": account.map(|(login, broken)| json!({ "login": login, "broken": broken })),
    })))
}

#[derive(Deserialize)]
struct ConnectReq {
    redirect: Option<String>,
}

async fn connect(State(state): State<AppState>, session: Session, user: AuthUser, Json(p): Json<ConnectReq>) -> ApiResult<Json<Value>> {
    let app = require_app(&state.pool).await?;
    let flow = begin(&session, "account", user.id, p.redirect.as_deref()).await?;
    let mut url = reqwest::Url::parse(&format!("{}/login/oauth/authorize", web_base())).map_err(|e| ApiError::Internal(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("client_id", &app.client_id)
        .append_pair("redirect_uri", &format!("{}/api/github/callback", state.base_url.trim_end_matches('/')))
        .append_pair("state", &flow.state)
        .append_pair("code_challenge", &B64URL.encode(Sha256::digest(flow.verifier.as_bytes())))
        .append_pair("code_challenge_method", "S256");
    Ok(Json(json!({ "url": url.to_string() })))
}

struct Tokens {
    access: String,
    refresh: Option<String>,
    expires_at: Option<DateTime<Utc>>,
}

/// GitHub répond 200 avec `error` quand il refuse.
async fn exchange(app: &App, extra: &[(&str, &str)]) -> ApiResult<Tokens> {
    let client_secret = secret(&app.client_secret_enc)?;
    let mut form = vec![("client_id", app.client_id.as_str()), ("client_secret", client_secret.as_str())];
    form.extend_from_slice(extra);
    let r = http().post(format!("{}/login/oauth/access_token", web_base())).header("accept", "application/json").form(&form).send().await.map_err(|_| GhError::Unreachable)?;
    if r.status().is_server_error() {
        return Err(GhError::Unreachable.into());
    }
    let v: Value = r.json().await.map_err(|_| GhError::Unreachable)?;
    let Some(access) = v["access_token"].as_str() else {
        tracing::warn!("github: token refused ({})", v["error"].as_str().unwrap_or("?"));
        return Err(GhError::Unauthorized.into());
    };
    Ok(Tokens {
        access: access.into(),
        refresh: v["refresh_token"].as_str().map(str::to_string),
        expires_at: v["expires_in"].as_i64().map(|s| Utc::now() + chrono::Duration::seconds(s)),
    })
}

async fn account_callback(State(state): State<AppState>, session: Session, user: Option<AuthUser>, Query(q): Query<Callback>) -> Response {
    let (flow, user, code) = match resume(&session, "account", user, &q).await {
        Ok(f) => f,
        Err(r) => return r,
    };
    finish(&flow, save_account(&state, user.id, &code, &flow.verifier).await, "connected")
}

async fn save_account(state: &AppState, user: Uuid, code: &str, verifier: &str) -> ApiResult<()> {
    let app = require_app(&state.pool).await?;
    let redirect = format!("{}/api/github/callback", state.base_url.trim_end_matches('/'));
    let t = exchange(&app, &[("code", code), ("redirect_uri", &redirect), ("code_verifier", verifier)]).await?;
    let me = get_json("/user", &t.access).await?;
    let (Some(id), Some(login)) = (me["id"].as_i64(), me["login"].as_str()) else { return Err(GhError::Other(200).into()) };
    let taken: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM github_accounts WHERE github_id = $1 AND user_id <> $2)").bind(id).bind(user).fetch_one(&state.pool).await?;
    if taken {
        return Err(ApiError::Conflict("github_account_taken".into()));
    }
    sqlx::query(
        "INSERT INTO github_accounts (user_id, github_id, login, token_enc, refresh_enc, expires_at) VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (user_id) DO UPDATE SET github_id = $2, login = $3, token_enc = $4, refresh_enc = $5, expires_at = $6, broken = FALSE",
    )
    .bind(user)
    .bind(id)
    .bind(login)
    .bind(crate::crypto::encrypt(&t.access))
    .bind(t.refresh.as_deref().map(crate::crypto::encrypt))
    .bind(t.expires_at)
    .execute(&state.pool)
    .await?;
    Ok(())
}

async fn disconnect(State(state): State<AppState>, user: AuthUser) -> ApiResult<StatusCode> {
    let token: Option<String> = sqlx::query_scalar("DELETE FROM github_accounts WHERE user_id = $1 RETURNING token_enc").bind(user.id).fetch_optional(&state.pool).await?;
    if let (Some(token), Some(app)) = (token.and_then(|t| crate::crypto::decrypt(&t)), app(&state.pool).await?) {
        let req = http().delete(format!("{}/applications/{}/grant", api_base(), app.client_id)).basic_auth(&app.client_id, Some(secret(&app.client_secret_enc)?)).json(&json!({ "access_token": token }));
        if let Err(e) = send(req).await {
            tracing::info!("github: grant not revoked: {e:?}");
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `used` : le jeton refusé. S'il vient d'être renouvelé par une autre requête, le compte reste valable.
pub(crate) async fn mark_broken(pool: &PgPool, user: Uuid, used: &str) {
    let enc: Option<String> = sqlx::query_scalar("SELECT token_enc FROM github_accounts WHERE user_id = $1").bind(user).fetch_optional(pool).await.ok().flatten();
    if let Some(enc) = enc.filter(|e| crate::crypto::decrypt(e).as_deref() == Some(used)) {
        let _ = sqlx::query("UPDATE github_accounts SET broken = TRUE WHERE user_id = $1 AND token_enc = $2").bind(user).bind(enc).execute(pool).await;
    }
}

pub(crate) async fn user_token(pool: &PgPool, user: Uuid) -> ApiResult<String> {
    // Ligne verrouillée jusqu'au bout : un jeton de renouvellement ne sert qu'une fois, deux requêtes
    // simultanées déconnecteraient la personne.
    let mut tx = pool.begin().await?;
    let row: Option<(String, Option<String>, Option<DateTime<Utc>>, bool)> =
        sqlx::query_as("SELECT token_enc, refresh_enc, expires_at, broken FROM github_accounts WHERE user_id = $1 FOR UPDATE").bind(user).fetch_optional(&mut *tx).await?;
    let Some((token, refresh, expires_at, broken)) = row else { return Err(ApiError::bad_request("github_not_connected")) };
    let reconnect = || ApiError::bad_request("github_reconnect");
    if broken {
        return Err(reconnect());
    }
    if expires_at.is_none_or(|e| e > Utc::now() + chrono::Duration::minutes(5)) {
        return crate::crypto::decrypt(&token).ok_or_else(reconnect);
    }
    let app = require_app(pool).await?;
    let renewed = match refresh.as_deref().and_then(crate::crypto::decrypt) {
        Some(r) => exchange(&app, &[("grant_type", "refresh_token"), ("refresh_token", &r)]).await,
        None => Err(GhError::Unauthorized.into()),
    };
    match renewed {
        Ok(t) => {
            sqlx::query("UPDATE github_accounts SET token_enc = $2, refresh_enc = $3, expires_at = $4 WHERE user_id = $1")
                .bind(user)
                .bind(crate::crypto::encrypt(&t.access))
                .bind(t.refresh.as_deref().map(crate::crypto::encrypt))
                .bind(t.expires_at)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            Ok(t.access)
        }
        Err(ApiError::BadRequest(m)) if m == "github_unauthorized" => {
            sqlx::query("UPDATE github_accounts SET broken = TRUE WHERE user_id = $1").bind(user).execute(&mut *tx).await?;
            tx.commit().await?;
            Err(reconnect())
        }
        Err(e) => Err(e),
    }
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/app/callback", get(app_callback)).route("/callback", get(account_callback)).route("/installed", get(installed)).route("/webhook", post(webhook))
}

#[derive(Deserialize)]
struct Installed {
    state: Option<String>,
    setup_action: Option<String>,
}

/// `installation_id` peut être falsifié : on ne s'en sert pas.
async fn installed(Query(q): Query<Installed>) -> Response {
    let done = if q.setup_action.as_deref() == Some("request") { "requested" } else { "installed" };
    back_to(&crate::auth::safe_redirect(q.state.as_deref()), "github", done)
}

fn signed(secret: &str, header: Option<&str>, body: &[u8]) -> bool {
    let Some(got) = header.and_then(|h| h.strip_prefix("sha256=")).and_then(|h| hex::decode(h).ok()) else { return false };
    let want = crate::webhooks::hmac_sha256(secret.as_bytes(), body);
    got.len() == want.len() && got.iter().zip(want).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0
}

/// Simple signal : l'issue est relue par l'API, après la réponse (GitHub attend moins de dix secondes).
async fn webhook(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> ApiResult<StatusCode> {
    let head = |k: &str| headers.get(k).and_then(|v| v.to_str().ok());
    let key = app(&state.pool).await?.and_then(|a| a.webhook_secret_enc).and_then(|s| crate::crypto::decrypt(&s)).ok_or(ApiError::NotFound)?;
    if !signed(&key, head("x-hub-signature-256"), &body) {
        return Err(ApiError::Unauthorized);
    }
    sqlx::query("UPDATE github_app SET last_webhook_at = NOW() WHERE id = 1").execute(&state.pool).await?;
    let v: Value = serde_json::from_slice(&body).map_err(|_| ApiError::bad_request("invalid_payload"))?;
    match head("x-github-event") {
        Some("issues" | "sub_issues" | "issue_comment") => crate::github_sync::on_issue_event(state, v),
        Some("github_app_authorization") if v["action"] == "revoked" => {
            sqlx::query("DELETE FROM github_accounts WHERE github_id = $1").bind(v["sender"]["id"].as_i64()).execute(&state.pool).await?;
        }
        _ => {}
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webhook_is_only_offered_to_a_public_https_address() {
        for ok in ["https://looty.example.org", "https://looty.example.org/", "https://8.8.8.8"] {
            assert!(reachable(ok), "{ok}");
        }
        for ko in ["http://looty.example.org", "https://localhost", "https://192.168.1.4", "https://nas.local", "https://looty", "nope"] {
            assert!(!reachable(ko), "{ko}");
        }
        assert!(manifest("https://looty.example.org")["hook_attributes"]["active"].as_bool().unwrap());
        let private = manifest("http://localhost:3000");
        assert!(private.get("hook_attributes").is_none() && private.get("default_events").is_none());
        assert!(manifest("https://a-very-long-host-name-for-looty.example.org")["name"].as_str().unwrap().len() <= 34);
    }

    #[test]
    fn signature_must_match_the_exact_body() {
        let sig = "sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17";
        assert!(signed("It's a Secret to Everybody", Some(sig), b"Hello, World!"));
        assert!(!signed("It's a Secret to Everybody", Some(sig), b"Hello, World"));
        assert!(!signed("other", Some(sig), b"Hello, World!"));
        assert!(!signed("other", Some("sha256="), b"Hello, World!"));
        assert!(!signed("other", None, b"Hello, World!"));
    }
}
