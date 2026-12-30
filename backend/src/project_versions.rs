//! Fichiers d'un projet avant qu'un client MCP les remplace ou les supprime : gardés 30 jours, restaurables dans le
//! projet (ADR 0027). L'édition à la main, elle, passe par le document partagé et n'en crée pas.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::access::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::projects::{project_for, save_text, Need, Origin};
use crate::state::AppState;

const KEEP_DAYS: i32 = 30;
/// Versions gardées au plus par fichier.
const KEEP_PER_FILE: i64 = 20;

/// Garde le contenu actuel d'un fichier texte (sans effet s'il n'existe pas ou est vide).
pub(crate) async fn keep(db: &mut PgConnection, project: Uuid, path: &str, user: Uuid, via: &str) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO project_file_versions (project_id, path, content, via, created_by)
         SELECT project_id, path, content, $3, $4 FROM project_files WHERE project_id = $1 AND path = $2 AND NOT is_dir AND blob_path IS NULL AND content <> ''",
    )
    .bind(project)
    .bind(path)
    .bind(via)
    .bind(user)
    .execute(&mut *db)
    .await?;
    sqlx::query("DELETE FROM project_file_versions WHERE project_id = $1 AND path = $2 AND id NOT IN (SELECT id FROM project_file_versions WHERE project_id = $1 AND path = $2 ORDER BY created_at DESC LIMIT $3)")
        .bind(project)
        .bind(path)
        .bind(KEEP_PER_FILE)
        .execute(&mut *db)
        .await?;
    Ok(())
}

pub(crate) async fn list(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Value>> {
    project_for(&state, &user, id, Need::Write).await?;
    let rows: Vec<(Uuid, String, String, Option<String>, DateTime<Utc>, i32)> = sqlx::query_as(
        "SELECT v.id, v.path, v.via, u.name, v.created_at, octet_length(v.content) FROM project_file_versions v LEFT JOIN users u ON u.id = v.created_by WHERE v.project_id = $1 ORDER BY v.created_at DESC LIMIT 200",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(json!(rows.into_iter().map(|(id, path, via, name, at, size)| json!({ "id": id, "path": path, "via": via, "author_name": name, "created_at": at, "size": size })).collect::<Vec<_>>())))
}

/// Remet le fichier tel qu'il était ; ce qu'il contient aujourd'hui est gardé à son tour.
pub(crate) async fn restore(State(state): State<AppState>, user: AuthUser, Path((id, version)): Path<(Uuid, Uuid)>) -> ApiResult<StatusCode> {
    project_for(&state, &user, id, Need::Write).await?;
    let (path, content, via): (String, String, String) =
        sqlx::query_as("SELECT path, content, via FROM project_file_versions WHERE id = $1 AND project_id = $2").bind(version).bind(id).fetch_optional(&state.pool).await?.ok_or(ApiError::NotFound)?;
    if let Some(file) = sqlx::query_scalar("SELECT id FROM project_files WHERE project_id = $1 AND path = $2").bind(id).bind(&path).fetch_optional(&state.pool).await? {
        crate::project_live::flush(&state.pool, file).await?;
    }
    save_text(&state, &user, id, &path, content, Origin { keep_via: Some(&via), expected: None }).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn prune(pool: &PgPool) {
    if let Err(e) = sqlx::query("DELETE FROM project_file_versions WHERE created_at < NOW() - make_interval(days => $1)").bind(KEEP_DAYS).execute(pool).await {
        tracing::warn!("project file versions: {e}");
    }
}
