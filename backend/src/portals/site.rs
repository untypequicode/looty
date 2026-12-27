//! Ce que lit un visiteur (ADR 0028). Toutes ses requêtes (page, image, fichier, entraînement) passent par une
//! seule porte, `gate` : le portail est-il en ligne, et cette personne y entre-t-elle ? Une route ne reçoit
//! ensuite que la `Visit` de la version en ligne et n'y cherche que ses propres éléments : rien d'autre n'est
//! lu dans l'espace, même avec un identifiant ou un nom de fichier deviné.

use axum::{
    extract::{Path, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::get,
    Extension, Json, Router,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

use super::{html, store};
use crate::access::{level, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Une visite admise : la version en ligne au moment de la requête.
#[derive(Clone, Debug)]
pub struct Visit {
    portal: Uuid,
    version: Uuid,
    code: String,
    title: String,
}

/// `/api/portals/{code}/…`. Toute route ajoutée ici est derrière la porte (`route_layer` les couvre toutes).
pub fn routes(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/{code}", get(site))
        .route("/{code}/logo", get(logo))
        .route("/{code}/items/{key}", get(item))
        .route("/{code}/items/{key}/files/{*name}", get(file))
        .route_layer(axum::middleware::from_fn_with_state(state, gate))
}

#[derive(Debug)]
enum Refusal {
    /// Inconnu, coupé, à la corbeille : rien ne les distingue.
    NotFound,
    Internal(ApiError),
}

impl From<ApiError> for Refusal {
    fn from(e: ApiError) -> Self {
        match e {
            ApiError::NotFound => Refusal::NotFound,
            e => Refusal::Internal(e),
        }
    }
}
impl From<sqlx::Error> for Refusal {
    fn from(e: sqlx::Error) -> Self {
        ApiError::from(e).into()
    }
}

#[derive(sqlx::FromRow)]
struct Gate {
    page_id: Uuid,
    title: String,
    current_version: Option<Uuid>,
    access_mode: String,
}

/// La seule règle d'entrée d'un portail.
async fn admit(pool: &PgPool, user: Option<&AuthUser>, code: &str) -> Result<Visit, Refusal> {
    // La vue `pages` écarte la corbeille ; un portail personnel n'est jamais servi.
    let g: Gate = sqlx::query_as(
        "SELECT r.page_id, p.title, r.current_version, r.access_mode FROM portals r JOIN pages p ON p.id = r.page_id
         WHERE r.code = $1 AND r.online AND p.private_to IS NULL",
    )
    .bind(code)
    .fetch_optional(pool)
    .await?
    .ok_or(Refusal::NotFound)?;
    let version = g.current_version.ok_or(Refusal::NotFound)?;
    let visit = Visit { portal: g.page_id, version, code: code.to_string(), title: g.title };
    if g.access_mode == "link" {
        return Ok(visit);
    }
    // Un membre qui voit le portail dans l'espace en ouvre toujours la version en ligne.
    if let Some(u) = user {
        if crate::access::page_level(pool, u.id, g.page_id).await?.2 >= level::READ {
            return Ok(visit);
        }
    }
    Err(Refusal::NotFound)
}

async fn gate(State(state): State<AppState>, user: Option<AuthUser>, Path(params): Path<HashMap<String, String>>, mut req: Request, next: Next) -> Response {
    let code = params.get("code").map(String::as_str).unwrap_or("");
    let mut res = match admit(&state.pool, user.as_ref(), code).await {
        Ok(v) => {
            req.extensions_mut().insert(v);
            next.run(req).await
        }
        Err(Refusal::NotFound) => (StatusCode::NOT_FOUND, Json(json!({ "error": "not_found" }))).into_response(),
        Err(Refusal::Internal(e)) => e.into_response(),
    };
    let h = res.headers_mut();
    // Jamais indexé, jamais gardé par un cache partagé ; l'accès est revérifié à chaque requête.
    h.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    if !h.contains_key(header::CACHE_CONTROL) {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    }
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("same-origin"));
    res
}

impl Visit {
    /// Chemin de l'adresse, avec le nom actuel du portail.
    fn path(&self) -> String {
        super::address(&self.title, &self.code)
    }

    /// Adresse de chaque élément de la version en ligne.
    async fn addresses(&self, pool: &PgPool) -> ApiResult<HashMap<String, String>> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, title FROM portal_items WHERE version_id = $1").bind(self.version).fetch_all(pool).await?;
        let base = self.path();
        Ok(rows.into_iter().map(|(k, t)| (k.clone(), item_path(&base, &t, &k))).collect())
    }
}

pub(super) fn item_path(base: &str, title: &str, key: &str) -> String {
    let s = super::slug(title);
    if s.is_empty() { format!("{base}/{key}") } else { format!("{base}/{s}-{key}") }
}

/// Menu sans les éléments retirés depuis la publication ; ce qu'ils portaient remonte d'un cran.
pub(super) fn live_nav(nav: &Value, paths: &HashMap<String, String>) -> Vec<Value> {
    let mut out = Vec::new();
    for e in nav.as_array().into_iter().flatten() {
        let children = live_nav(&e["children"], paths);
        let section = e["type"] == "section";
        match e["key"].as_str().and_then(|k| paths.get(k)) {
            None if !section => out.extend(children),
            _ if section && children.is_empty() => {}
            path => {
                let mut e = e.clone();
                e["children"] = json!(children);
                e["path"] = json!(path);
                out.push(e);
            }
        }
    }
    out
}

/// Titre, menu et apparence de la version en ligne.
async fn site(State(state): State<AppState>, Extension(v): Extension<Visit>) -> ApiResult<Json<Value>> {
    let (mut site, at): (Value, chrono::DateTime<chrono::Utc>) = sqlx::query_as("SELECT site, created_at FROM portal_versions WHERE id = $1").bind(v.version).fetch_one(&state.pool).await?;
    let paths = v.addresses(&state.pool).await?;
    site["nav"] = json!(live_nav(&site["nav"], &paths));
    if site["home"]["key"].as_str().is_some_and(|k| !paths.contains_key(k)) {
        site["home"]["key"] = Value::Null;
    }
    site["logo"] = match site["logo"]["hash"].as_str() {
        Some(h) => json!(format!("/api/portals/{}/logo?v={}", v.code, &h[..h.len().min(12)])),
        None => Value::Null,
    };
    site["path"] = json!(v.path());
    site["published_at"] = json!(at);
    Ok(Json(site))
}

async fn logo(State(state): State<AppState>, Extension(v): Extension<Visit>, headers: HeaderMap) -> ApiResult<Response> {
    let l: Option<Value> = sqlx::query_scalar("SELECT site->'logo' FROM portal_versions WHERE id = $1").bind(v.version).fetch_one(&state.pool).await?;
    let l = l.unwrap_or(Value::Null);
    let (Some(hash), Some(mime)) = (l["hash"].as_str(), l["mime"].as_str()) else { return Err(ApiError::NotFound) };
    crate::upload::serve_path(&store::blob(v.portal, hash), mime, hash, None, false, &headers).await
}

/// Contenu figé d'un élément de la version en ligne.
async fn item(State(state): State<AppState>, Extension(v): Extension<Visit>, Path((_, key)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    let pool = &state.pool;
    let (mut body, hash): (Value, String) = sqlx::query_as(
        "SELECT c.body, c.hash FROM portal_items i JOIN portal_contents c ON c.portal_id = i.portal_id AND c.hash = i.content_hash WHERE i.version_id = $1 AND i.key = $2",
    )
    .bind(v.version)
    .bind(&key)
    .fetch_optional(pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM portal_assets WHERE portal_id = $1 AND content_hash = $2").bind(v.portal).bind(&hash).fetch_all(pool).await?;
    render(&mut body, &key, &format!("/api/portals/{}/items/{key}/files/", v.code), &names, &v.addresses(pool).await?);
    Ok(Json(body))
}

/// Contenu figé, prêt à afficher : ses fichiers et ses liens pointent vers le portail (en ligne, ou en préparation).
pub(super) fn render(body: &mut Value, key: &str, files: &str, names: &[String], paths: &HashMap<String, String>) {
    let uploads: HashSet<String> = names.iter().filter_map(|n| n.strip_prefix("u/")).map(str::to_string).collect();
    if let Some(h) = body["html"].as_str() {
        body["html"] = json!(html::serve(h, &uploads, &format!("{files}u/"), paths));
    }
    body["key"] = json!(key);
    body["files"] = json!(files);
}

/// Fichier d'un élément de la version en ligne, par le nom sous lequel il a été figé avec lui.
async fn file(State(state): State<AppState>, Extension(v): Extension<Visit>, Path((_, key, name)): Path<(String, String, String)>, headers: HeaderMap) -> ApiResult<Response> {
    let (hash, mime): (String, String) = sqlx::query_as(
        "SELECT a.blob_hash, a.mime FROM portal_items i JOIN portal_assets a ON a.portal_id = i.portal_id AND a.content_hash = i.content_hash
         WHERE i.version_id = $1 AND i.key = $2 AND a.name = $3",
    )
    .bind(v.version)
    .bind(&key)
    .bind(&name)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    crate::upload::serve_path(&store::blob(v.portal, &hash), &mime, &hash, None, false, &headers).await
}
