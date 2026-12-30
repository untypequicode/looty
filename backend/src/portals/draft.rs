//! Le portail en préparation, dans l'interface du visiteur, pour qui le compose. Mêmes réponses que `site.rs`,
//! tirées de ce que `prepare` publierait pour cette personne : un document qu'elle ne peut pas modifier n'y est
//! que s'il est déjà en ligne, et un document qu'elle ne peut pas lire n'y est pas.

use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use uuid::Uuid;

use super::build::{self, Plan};
use super::{require_compose, site as visitor, store};
use crate::access::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

type Cache = dashmap::DashMap<(Uuid, Uuid), (Instant, Arc<Plan>)>;
/// Une page et ses images arrivent ensemble : la préparation du portail sert à toutes.
const TTL: Duration = Duration::from_secs(10);

/// `fresh` : relit l'espace (ouverture ou rechargement du menu). Le droit de composer est revérifié à chaque fois.
async fn plan(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid, fresh: bool) -> ApiResult<Arc<Plan>> {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let cache = CACHE.get_or_init(Cache::new);
    require_compose(&state.pool, user, ws, id).await?;
    if !fresh {
        if let Some(c) = cache.get(&(id, user.id)).filter(|c| c.0.elapsed() < TTL) {
            return Ok(c.1.clone());
        }
    }
    let p = Arc::new(build::prepare(state, user, id, &HashSet::new()).await?);
    cache.retain(|_, c| c.0.elapsed() < TTL);
    cache.insert((id, user.id), (Instant::now(), p.clone()));
    Ok(p)
}

/// Éléments montrés à cette personne.
fn shown(p: &Plan) -> impl Iterator<Item = &build::Item> {
    p.items.iter().filter(|i| !p.concealed.contains(&i.key))
}

fn paths(p: &Plan, ws: Uuid, id: Uuid) -> HashMap<String, String> {
    let base = format!("/w/{ws}/portal/{id}");
    shown(p).map(|i| (i.key.clone(), visitor::item_path(&base, &i.title, &i.key))).collect()
}

pub async fn site(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Value>> {
    let p = plan(&state, &user, ws, id, true).await?;
    let mut s = p.site.clone();
    s["nav"] = json!(visitor::live_nav(&s["nav"], &paths(&p, ws, id), &format!("/w/{ws}/portal/{id}")));
    if s["home"]["key"].as_str().is_some_and(|k| p.concealed.contains(k)) {
        s["home"]["key"] = Value::Null;
    }
    s["logo"] = match &p.logo {
        Some(l) => json!(format!("/api/workspaces/{ws}/portals/{id}/draft/logo?v={}", &l.hash[..12])),
        None => Value::Null,
    };
    s["path"] = json!(format!("/w/{ws}/portal/{id}"));
    s["draft"] = json!(true);
    Ok(Json(s))
}

pub async fn logo(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, headers: HeaderMap) -> ApiResult<Response> {
    let p = plan(&state, &user, ws, id, false).await?;
    let l = p.logo.as_ref().ok_or(ApiError::NotFound)?;
    crate::upload::serve_path(&store::blob(id, &l.hash), &l.mime, &l.hash, None, false, &headers).await
}

pub async fn item(State(state): State<AppState>, user: AuthUser, Path((ws, id, key)): Path<(Uuid, Uuid, String)>) -> ApiResult<Json<Value>> {
    let p = plan(&state, &user, ws, id, false).await?;
    let i = shown(&p).find(|i| i.key == key).ok_or(ApiError::NotFound)?;
    let (mut body, names) = match &i.content {
        Some(c) => (c.body.clone(), c.assets.iter().map(|a| a.name.clone()).collect::<Vec<_>>()),
        None => {
            let body: Value = sqlx::query_scalar("SELECT body FROM portal_contents WHERE portal_id = $1 AND hash = $2").bind(id).bind(&i.hash).fetch_optional(&state.pool).await?.ok_or(ApiError::NotFound)?;
            let names = sqlx::query_scalar("SELECT name FROM portal_assets WHERE portal_id = $1 AND content_hash = $2").bind(id).bind(&i.hash).fetch_all(&state.pool).await?;
            (body, names)
        }
    };
    // Site en préparation : l'aperçu habituel du projet, que cette personne peut modifier.
    if let (true, Some(_)) = (body["project"]["kind"] == "site", &i.content) {
        let project: Option<Uuid> = sqlx::query_scalar("SELECT project_id FROM pages WHERE id = $1").bind(i.source).fetch_optional(&state.pool).await?.flatten();
        body["site"] = json!(project.map(|p| format!("{}{}", crate::projects::preview_base(p), visitor::site_entry(&body))));
    }
    visitor::render(&mut body, &key, &format!("/api/workspaces/{ws}/portals/{id}/draft/items/{key}/files/"), &names, &paths(&p, ws, id));
    Ok(Json(body))
}

pub async fn check(State(state): State<AppState>, user: AuthUser, Path((ws, id, key)): Path<(Uuid, Uuid, String)>, Json(given): Json<visitor::Answers>) -> ApiResult<Json<Value>> {
    let p = plan(&state, &user, ws, id, false).await?;
    let i = shown(&p).find(|i| i.key == key).ok_or(ApiError::NotFound)?;
    let body = match &i.content {
        Some(c) => c.body.clone(),
        None => sqlx::query_scalar("SELECT body FROM portal_contents WHERE portal_id = $1 AND hash = $2").bind(id).bind(&i.hash).fetch_optional(&state.pool).await?.ok_or(ApiError::NotFound)?,
    };
    visitor::correct(&body, &given)
}

/// Recherche dans ce qui serait publié ; un document gardé en ligne ne répond que par son titre.
pub async fn search(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, axum::extract::Query(q): axum::extract::Query<super::search::SearchQuery>) -> ApiResult<Json<Value>> {
    let p = plan(&state, &user, ws, id, false).await?;
    let words = q.words();
    let paths = paths(&p, ws, id);
    let hits: Vec<Value> = shown(&p)
        .filter(|_| !words.is_empty())
        .filter_map(|i| {
            let text = i.content.as_ref().map(|c| c.text.as_str()).unwrap_or("");
            let folded = crate::classes::fold(&format!("{} {text}", i.title));
            words.iter().all(|w| folded.contains(w.as_str())).then(|| super::search::hit(&i.key, &i.title, text, &words, paths.get(&i.key)))
        })
        .take(30)
        .collect();
    Ok(Json(json!(hits)))
}

pub async fn file(State(state): State<AppState>, user: AuthUser, Path((ws, id, key, name)): Path<(Uuid, Uuid, String, String)>, headers: HeaderMap) -> ApiResult<Response> {
    let p = plan(&state, &user, ws, id, false).await?;
    let i = shown(&p).find(|i| i.key == key).ok_or(ApiError::NotFound)?;
    if let Some(c) = &i.content {
        let a = c.assets.iter().find(|a| a.name == name).ok_or(ApiError::NotFound)?;
        return match &a.origin {
            store::Origin::File(path) => crate::upload::serve_path(path, &a.mime, &a.hash, None, false, &headers).await,
            // Archive des sources : faite à la publication seulement.
            store::Origin::Zip(_) => Err(ApiError::NotFound),
            store::Origin::Bytes(b) => Ok((
                [
                    (header::CONTENT_TYPE, a.mime.clone()),
                    (header::CONTENT_SECURITY_POLICY, crate::upload::SANDBOX_CSP.into()),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
                    (header::CACHE_CONTROL, "private, no-store".into()),
                ],
                Body::from(b.as_ref().clone()),
            )
                .into_response()),
        };
    }
    let (hash, mime): (String, String) = sqlx::query_as("SELECT blob_hash, mime FROM portal_assets WHERE portal_id = $1 AND content_hash = $2 AND name = $3").bind(id).bind(&i.hash).bind(&name).fetch_optional(&state.pool).await?.ok_or(ApiError::NotFound)?;
    crate::upload::serve_path(&store::blob(id, &hash), &mime, &hash, None, false, &headers).await
}
