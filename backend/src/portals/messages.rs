//! Ce que les visiteurs envoient (ADR 0028, #618) : commentaires d'un document, affichés une fois validés, et
//! contributions (message ou fichier), lues par les seules personnes qui composent le portail. Rien n'est publié sans
//! elles. Du visiteur, seul le nom qu'il donne est gardé ; son adresse ne sert qu'à limiter les envois, un jour au plus.

use axum::{
    extract::{Multipart, Path, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    Extension, Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use super::site::Visit;
use super::{changed, require_compose, store, touch, unreadable_keys};
use crate::access::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

const MAX_AUTHOR: usize = 60;
const MAX_BODY: usize = 4000;
pub(super) const MAX_FILE: usize = 20 * 1024 * 1024;
const WINDOW_MINUTES: i32 = 15;
/// Envois par adresse, puis toutes adresses confondues, par quart d'heure.
const IP_MESSAGES: i64 = 5;
const PORTAL_MESSAGES: i64 = 100;
/// En attente de lecture : au-delà, le portail n'en reçoit plus.
const MAX_PENDING: i64 = 200;
const SHOWN: i64 = 200;

/// Texte simple : ni caractères de contrôle, ni longueur démesurée.
fn clean(s: &str, max: usize) -> ApiResult<String> {
    let s: String = s.replace("\r\n", "\n").chars().filter(|c| !c.is_control() || *c == '\n').collect();
    let s = s.trim();
    if s.chars().count() > max { Err(ApiError::bad_request("portal_message_length")) } else { Ok(s.to_string()) }
}
fn clean_author(s: &str) -> ApiResult<String> {
    clean(&s.replace(['\n', '\r'], " "), MAX_AUTHOR)
}

async fn allowed(pool: &PgPool, portal: Uuid, what: &str) -> ApiResult<()> {
    let (comments, contributions): (bool, bool) = sqlx::query_as("SELECT comments, contributions FROM portals WHERE page_id = $1").bind(portal).fetch_one(pool).await?;
    if if what == "comment" { comments } else { contributions } { Ok(()) } else { Err(ApiError::NotFound) }
}

/// Compte l'envoi et refuse au-delà des limites.
async fn throttle(pool: &PgPool, portal: Uuid, headers: &HeaderMap) -> ApiResult<()> {
    let (by_ip, all) = (format!("portal-msg:{portal}:{}", crate::local_auth::client_ip(headers)), format!("portal-msg:{portal}"));
    if crate::local_auth::failures(pool, &by_ip, WINDOW_MINUTES).await? >= IP_MESSAGES || crate::local_auth::failures(pool, &all, WINDOW_MINUTES).await? >= PORTAL_MESSAGES {
        return Err(ApiError::Conflict("too_many_messages".into()));
    }
    let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM portal_messages WHERE portal_id = $1 AND approved_at IS NULL").bind(portal).fetch_one(pool).await?;
    if pending >= MAX_PENDING {
        return Err(ApiError::Conflict("portal_messages_full".into()));
    }
    crate::local_auth::record(pool, &[&by_ip, &all]).await;
    Ok(())
}

async fn in_version(pool: &PgPool, v: &Visit, key: &str) -> ApiResult<()> {
    if sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM portal_items WHERE version_id = $1 AND key = $2)").bind(v.version).bind(key).fetch_one(pool).await? { Ok(()) } else { Err(ApiError::NotFound) }
}

/// Commentaires validés d'un document en ligne.
pub(super) async fn comments(State(state): State<AppState>, Extension(v): Extension<Visit>, Path((_, key)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    allowed(&state.pool, v.portal, "comment").await?;
    in_version(&state.pool, &v, &key).await?;
    let rows: Vec<(String, String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT author, body, created_at FROM (SELECT author, body, created_at FROM portal_messages WHERE portal_id = $1 AND kind = 'comment' AND key = $2 AND approved_at IS NOT NULL ORDER BY created_at DESC LIMIT $3) x ORDER BY created_at",
    )
    .bind(v.portal)
    .bind(&key)
    .bind(SHOWN)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(json!(rows.into_iter().map(|(author, body, at)| json!({ "author": author, "body": body, "at": at })).collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub(super) struct CommentReq {
    #[serde(default)]
    author: String,
    body: String,
    /// Champ invisible : seul un robot le remplit.
    #[serde(default)]
    website: String,
}

pub(super) async fn comment(State(state): State<AppState>, Extension(v): Extension<Visit>, Path((_, key)): Path<(String, String)>, headers: HeaderMap, Json(b): Json<CommentReq>) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    allowed(pool, v.portal, "comment").await?;
    in_version(pool, &v, &key).await?;
    let (author, body) = (clean_author(&b.author)?, clean(&b.body, MAX_BODY)?);
    if body.is_empty() {
        return Err(ApiError::bad_request("portal_message_empty"));
    }
    if !b.website.is_empty() {
        return Ok(StatusCode::ACCEPTED);
    }
    throttle(pool, v.portal, &headers).await?;
    sqlx::query("INSERT INTO portal_messages (portal_id, kind, key, author, body) VALUES ($1, 'comment', $2, $3, $4)").bind(v.portal).bind(&key).bind(author).bind(body).execute(pool).await?;
    received(&state, v.portal).await?;
    Ok(StatusCode::ACCEPTED)
}

fn io(e: std::io::Error) -> ApiError {
    ApiError::Internal(e.to_string())
}

/// Dépôt d'un message, d'un fichier, ou des deux. Champs de texte d'abord, fichier ensuite.
pub(super) async fn contribute(State(state): State<AppState>, Extension(v): Extension<Visit>, headers: HeaderMap, mut mp: Multipart) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    allowed(pool, v.portal, "contribution").await?;
    throttle(pool, v.portal, &headers).await?;
    let (mut author, mut body, mut robot, mut file) = (String::new(), String::new(), false, None);
    let bad = |e: axum::extract::multipart::MultipartError| ApiError::BadRequest(e.to_string());
    let read = async {
        while let Some(mut f) = mp.next_field().await.map_err(bad)? {
            match f.name() {
                Some("author") => author = clean_author(&f.text().await.map_err(bad)?)?,
                Some("body") => body = clean(&f.text().await.map_err(bad)?, MAX_BODY)?,
                Some("website") => robot = !f.text().await.map_err(bad)?.is_empty(),
                Some("file") if file.is_none() => {
                    let Some(raw) = f.file_name().map(str::to_string).filter(|n| !n.is_empty()) else { continue };
                    let name = crate::drive::clean_name(raw.rsplit(['/', '\\']).next().unwrap_or(&raw))?;
                    let ws: Uuid = sqlx::query_scalar("SELECT workspace_id FROM pages_all WHERE id = $1").bind(v.portal).fetch_one(pool).await?;
                    let q = store::quota(pool, ws).await?;
                    tokio::fs::create_dir_all(store::dir(v.portal)).await.map_err(io)?;
                    let tmp = store::dir(v.portal).join(format!(".tmp-{}", Uuid::new_v4()));
                    let mut out = tokio::fs::File::create(&tmp).await.map_err(io)?;
                    let (mut size, mut hash) = (0i64, Sha256::new());
                    file = Some((tmp, name, String::new(), 0));
                    while let Some(chunk) = f.chunk().await.map_err(bad)? {
                        size += chunk.len() as i64;
                        if size > MAX_FILE as i64 {
                            return Err(ApiError::bad_request("portal_file_too_big"));
                        }
                        if q.used + size > q.limit {
                            return Err(ApiError::Conflict("portal_messages_full".into()));
                        }
                        hash.update(&chunk);
                        out.write_all(&chunk).await.map_err(io)?;
                    }
                    out.flush().await.map_err(io)?;
                    if let Some(x) = &mut file {
                        (x.2, x.3) = (hex::encode(hash.finalize()), size);
                    }
                }
                _ => {}
            }
        }
        if body.is_empty() && file.is_none() { Err(ApiError::bad_request("portal_message_empty")) } else { Ok(()) }
    }
    .await;
    if read.is_err() || robot {
        if let Some((tmp, ..)) = &file {
            let _ = tokio::fs::remove_file(tmp).await;
        }
        return read.map(|()| StatusCode::ACCEPTED);
    }
    let mut tx = pool.begin().await?;
    store::lock(&mut tx, v.portal).await?;
    let mut file_id: Option<Uuid> = None;
    if let Some((tmp, name, hash, size)) = file {
        sqlx::query("INSERT INTO portal_blobs (portal_id, hash, size) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING").bind(v.portal).bind(&hash).bind(size).execute(&mut *tx).await?;
        tokio::fs::rename(&tmp, store::blob(v.portal, &hash)).await.map_err(io)?;
        let mime = mime_guess::from_path(&name).first_or_octet_stream().essence_str().to_string();
        file_id = Some(
            sqlx::query_scalar("INSERT INTO portal_files (portal_id, name, mime, size, hash, role) VALUES ($1, $2, $3, $4, $5, 'contribution') RETURNING id")
                .bind(v.portal)
                .bind(name)
                .bind(mime)
                .bind(size)
                .bind(hash)
                .fetch_one(&mut *tx)
                .await?,
        );
    }
    sqlx::query("INSERT INTO portal_messages (portal_id, kind, author, body, file_id) VALUES ($1, 'contribution', $2, $3, $4)").bind(v.portal).bind(author).bind(body).bind(file_id).execute(&mut *tx).await?;
    tx.commit().await?;
    received(&state, v.portal).await?;
    Ok(StatusCode::ACCEPTED)
}

/// Prévient la personne qui a publié et celle qui a créé le portail, une fois par série : tant qu'un autre message
/// attend déjà, elles le savent.
async fn received(state: &AppState, portal: Uuid) -> ApiResult<()> {
    let (ws, title, waiting): (Uuid, String, i64) =
        sqlx::query_as("SELECT p.workspace_id, p.title, (SELECT count(*) FROM portal_messages m WHERE m.portal_id = p.id AND m.approved_at IS NULL) FROM pages_all p WHERE p.id = $1").bind(portal).fetch_one(&state.pool).await?;
    changed(state, ws, portal).await;
    if waiting > 1 {
        return Ok(());
    }
    let people: Vec<Uuid> = sqlx::query_scalar("SELECT DISTINCT x FROM pages_all p JOIN portals r ON r.page_id = p.id, LATERAL (VALUES (p.created_by), (r.published_by)) v(x) WHERE p.id = $1 AND x IS NOT NULL").bind(portal).fetch_all(&state.pool).await?;
    for u in people {
        if crate::access::page_level(&state.pool, u, portal).await?.2 >= crate::access::level::EDIT {
            crate::notifications::notify(&state.pool, &state.hub, ws, u, None, "portal_message", &format!("page:{portal}"), json!({ "title": title })).await;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Pour qui compose
// ---------------------------------------------------------------------------

pub(super) async fn pending(pool: &PgPool, id: Uuid) -> ApiResult<i64> {
    Ok(sqlx::query_scalar("SELECT count(*) FROM portal_messages WHERE portal_id = $1 AND approved_at IS NULL").bind(id).fetch_one(pool).await?)
}

/// En attente d'abord (les plus anciens en premier), puis les commentaires affichés.
pub(super) async fn list(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Value>> {
    require_compose(&state.pool, &user, ws, id).await?;
    type Row = (Uuid, String, String, String, DateTime<Utc>, bool, Option<String>, Option<i64>, Option<String>, Option<String>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT m.id, m.kind, m.author, m.body, m.created_at, m.approved_at IS NOT NULL, f.name, f.size,
                (SELECT i.title FROM portal_items i JOIN portal_versions x ON x.id = i.version_id WHERE i.portal_id = $1 AND i.key = m.key ORDER BY x.number DESC LIMIT 1), m.key
         FROM portal_messages m LEFT JOIN portal_files f ON f.id = m.file_id WHERE m.portal_id = $1
         ORDER BY m.approved_at IS NOT NULL, CASE WHEN m.approved_at IS NULL THEN m.created_at END, m.created_at DESC LIMIT 1000",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    let hidden = unreadable_keys(&state.pool, user.id, id, rows.iter().filter_map(|r| r.9.clone()).collect()).await?;
    Ok(Json(json!(rows
        .into_iter()
        .map(|(id, kind, author, body, at, approved, file, size, doc, key)| json!({ "id": id, "kind": kind, "author": author, "body": body, "at": at, "approved": approved, "file": file.map(|n| json!({ "name": n, "size": size })), "document": doc.filter(|_| !key.is_some_and(|k| hidden.contains(&k))) }))
        .collect::<Vec<_>>())))
}

/// Affiche un commentaire, ou range le fichier déposé dans le portail (en ligne à la prochaine publication).
pub(super) async fn approve(State(state): State<AppState>, user: AuthUser, Path((ws, id, message)): Path<(Uuid, Uuid, Uuid)>) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    require_compose(pool, &user, ws, id).await?;
    let mut tx = pool.begin().await?;
    store::lock(&mut tx, id).await?;
    let (kind, file): (String, Option<Uuid>) = sqlx::query_as("SELECT kind, file_id FROM portal_messages WHERE id = $1 AND portal_id = $2 AND approved_at IS NULL").bind(message).bind(id).fetch_optional(&mut *tx).await?.ok_or(ApiError::NotFound)?;
    match (kind.as_str(), file) {
        ("comment", _) => {
            sqlx::query("UPDATE portal_messages SET approved_at = NOW(), approved_by = $2 WHERE id = $1").bind(message).bind(user.id).execute(&mut *tx).await?;
        }
        (_, Some(f)) => {
            sqlx::query("UPDATE portal_files SET role = 'file', created_by = $2 WHERE id = $1").bind(f).bind(user.id).execute(&mut *tx).await?;
            sqlx::query("INSERT INTO portal_nodes (portal_id, kind, target_id, position) VALUES ($1, 'file', $2, (SELECT COALESCE(MAX(position), 0) + 65536 FROM portal_nodes WHERE portal_id = $1 AND parent_id IS NULL))").bind(id).bind(f).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM portal_messages WHERE id = $1").bind(message).execute(&mut *tx).await?;
        }
        _ => return Err(ApiError::bad_request("invalid_value")),
    }
    tx.commit().await?;
    touch(pool, id).await?;
    changed(&state, ws, id).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Supprime un message, affiché ou non, et le fichier qui l'accompagne.
pub(super) async fn remove(State(state): State<AppState>, user: AuthUser, Path((ws, id, message)): Path<(Uuid, Uuid, Uuid)>) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    require_compose(pool, &user, ws, id).await?;
    let file: Option<Uuid> = sqlx::query_scalar("DELETE FROM portal_messages WHERE id = $1 AND portal_id = $2 RETURNING file_id").bind(message).bind(id).fetch_optional(pool).await?.ok_or(ApiError::NotFound)?;
    if let Some(f) = file {
        sqlx::query("DELETE FROM portal_files WHERE id = $1 AND role = 'contribution'").bind(f).execute(pool).await?;
        store::collect(pool, id).await?;
    }
    changed(&state, ws, id).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Fichier déposé : toujours en téléchargement, jamais ouvert dans Looty.
pub(super) async fn file(State(state): State<AppState>, user: AuthUser, Path((ws, id, message)): Path<(Uuid, Uuid, Uuid)>, headers: HeaderMap) -> ApiResult<Response> {
    require_compose(&state.pool, &user, ws, id).await?;
    let (hash, name): (String, String) = sqlx::query_as("SELECT f.hash, f.name FROM portal_messages m JOIN portal_files f ON f.id = m.file_id WHERE m.id = $1 AND m.portal_id = $2").bind(message).bind(id).fetch_optional(&state.pool).await?.ok_or(ApiError::NotFound)?;
    crate::upload::serve_path(&store::blob(id, &hash), "application/octet-stream", &hash, Some(&name), false, &headers).await
}
