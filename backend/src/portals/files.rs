//! Fichiers du portail (GLOSSARY) : envoyés, ou copiés depuis le Drive de l'espace. Ils n'expirent pas et
//! comptent dans la place des portails de l'espace, distincte de celle du Drive.

use axum::{
    extract::{Multipart, Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use super::build::FileRef;
use super::{changed, check_parent, require_compose, store};
use crate::access::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub const MAX_REQUEST: usize = 2 * 1024 * 1024 * 1024;

pub async fn of(pool: &PgPool, portal: Uuid) -> ApiResult<HashMap<Uuid, FileRef>> {
    let rows: Vec<FileRef> = sqlx::query_as("SELECT id, name, mime, size, hash FROM portal_files WHERE portal_id = $1 AND role = 'file'").bind(portal).fetch_all(pool).await?;
    Ok(rows.into_iter().map(|f| (f.id, f)).collect())
}

/// Range un fichier déjà copié (`tmp`, dans le dossier du portail) et lui donne une place dans la structure.
async fn keep(state: &AppState, user: &AuthUser, portal: Uuid, parent: Option<Uuid>, name: &str, mime: &str, tmp: PathBuf, hash: &str, size: i64) -> ApiResult<Value> {
    let mut tx = state.pool.begin().await?;
    store::lock(&mut tx, portal).await?;
    sqlx::query("INSERT INTO portal_blobs (portal_id, hash, size) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING").bind(portal).bind(hash).bind(size).execute(&mut *tx).await?;
    tokio::fs::rename(&tmp, store::blob(portal, hash)).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO portal_files (portal_id, name, mime, size, hash, created_by) VALUES ($1, $2, $3, $4, $5, $6) RETURNING id")
        .bind(portal)
        .bind(name)
        .bind(mime)
        .bind(size)
        .bind(hash)
        .bind(user.id)
        .fetch_one(&mut *tx)
        .await?;
    let node: Uuid = sqlx::query_scalar(
        "INSERT INTO portal_nodes (portal_id, parent_id, kind, target_id, position)
         VALUES ($1, $2, 'file', $3, (SELECT COALESCE(MAX(position), 0) + 65536 FROM portal_nodes WHERE portal_id = $1 AND parent_id IS NOT DISTINCT FROM $2)) RETURNING id",
    )
    .bind(portal)
    .bind(parent)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("UPDATE portals SET updated_at = NOW() WHERE page_id = $1").bind(portal).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(json!({ "id": node, "file_id": id, "name": name, "size": size }))
}

fn tmp_in(portal: Uuid) -> PathBuf {
    store::dir(portal).join(format!(".tmp-{}", Uuid::new_v4()))
}

fn io(e: std::io::Error) -> ApiError {
    ApiError::Internal(e.to_string())
}

/// Envoi (flux écrit directement sur le disque) : champ `parent_id` facultatif, puis fichiers.
pub async fn upload(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, mut mp: Multipart) -> ApiResult<(StatusCode, Json<Value>)> {
    require_compose(&state.pool, &user, ws, id).await?;
    tokio::fs::create_dir_all(store::dir(id)).await.map_err(io)?;
    let mut parent = None;
    let mut out = Vec::new();
    while let Some(mut f) = mp.next_field().await.map_err(|e| ApiError::BadRequest(e.to_string()))? {
        if f.name() == Some("parent_id") {
            parent = Uuid::parse_str(f.text().await.unwrap_or_default().trim()).ok();
            check_parent(&state.pool, id, None, parent).await?;
            continue;
        }
        let Some(raw) = f.file_name().map(str::to_string) else { continue };
        let name = crate::drive::clean_name(raw.rsplit(['/', '\\']).next().unwrap_or(&raw))?;
        let q = store::quota(&state.pool, ws).await?;
        let tmp = tmp_in(id);
        let mut file = tokio::fs::File::create(&tmp).await.map_err(io)?;
        let (mut size, mut hash) = (0i64, Sha256::new());
        let write = async {
            while let Some(chunk) = f.chunk().await.map_err(|e| ApiError::BadRequest(e.to_string()))? {
                size += chunk.len() as i64;
                if q.used + size > q.limit {
                    return Err(ApiError::bad_request("portal_quota"));
                }
                hash.update(&chunk);
                file.write_all(&chunk).await.map_err(io)?;
            }
            file.flush().await.map_err(io)
        }
        .await;
        if let Err(e) = write {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(e);
        }
        let mime = mime_guess::from_path(&name).first_or_octet_stream().essence_str().to_string();
        out.push(keep(&state, &user, id, parent, &name, &mime, tmp, &hex::encode(hash.finalize()), size).await?);
    }
    if out.is_empty() {
        return Err(ApiError::bad_request("no_file"));
    }
    changed(&state, ws, id).await;
    Ok((StatusCode::CREATED, Json(json!({ "files": out }))))
}

#[derive(Deserialize)]
pub struct FromDrive {
    file_id: Uuid,
    parent_id: Option<Uuid>,
}

/// Copie d'un fichier du Drive de l'espace, lisible par la personne : la copie n'expire pas.
pub async fn from_drive(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, Json(b): Json<FromDrive>) -> ApiResult<(StatusCode, Json<Value>)> {
    require_compose(&state.pool, &user, ws, id).await?;
    check_parent(&state.pool, id, None, b.parent_id).await?;
    let f = crate::drive::file_for(&state.pool, user.id, b.file_id).await?;
    if f.workspace_id != ws {
        return Err(ApiError::NotFound);
    }
    let src = PathBuf::from(crate::upload::UPLOAD_DIR).join(f.blob_path.as_deref().ok_or(ApiError::NotFound)?);
    let q = store::quota(&state.pool, ws).await?;
    if q.used + f.size > q.limit {
        return Err(ApiError::bad_request("portal_quota"));
    }
    tokio::fs::create_dir_all(store::dir(id)).await.map_err(io)?;
    let tmp = tmp_in(id);
    tokio::fs::copy(&src, &tmp).await.map_err(|_| ApiError::NotFound)?;
    let (hash, size) = store::hash_file(&tmp).await.ok_or(ApiError::NotFound)?;
    let mime = f.mime.unwrap_or_else(|| "application/octet-stream".into());
    let out = keep(&state, &user, id, b.parent_id, &f.name, &mime, tmp, &hash, size).await?;
    changed(&state, ws, id).await;
    Ok((StatusCode::CREATED, Json(out)))
}
