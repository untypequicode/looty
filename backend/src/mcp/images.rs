//! Images envoyées dans une page par un client MCP (#621). Un modèle ne recopie pas une grosse image caractère par
//! caractère : sans contenu, l'outil donne une adresse à usage unique où déposer le fichier (`curl -T`). Le dépôt
//! revérifie tout (jeton, interrupteur, portée, accord, droits) : l'adresse seule n'autorise rien.

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use base64::Engine;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use uuid::Uuid;

use super::tools::{within_reach, Call, Kind};
use super::{agreements, Client};
use crate::access::hash_token;
use crate::ai_tools::{self, Change};
use crate::error::{ApiError, ApiResult};
use crate::file_access::{self, Binding};
use crate::state::AppState;

pub(super) const MAX: usize = 10 * 1024 * 1024;
const TTL: Duration = Duration::from_secs(15 * 60);
const MAX_WAITING: usize = 500;

struct Ticket {
    secret: String,
    token: Uuid,
    page: Uuid,
    alt: String,
    after: Option<String>,
    at: Instant,
}

/// Dépôts attendus, en mémoire : un redémarrage les oublie, le client redemande une adresse.
fn waiting() -> &'static Mutex<Vec<Ticket>> {
    static W: OnceLock<Mutex<Vec<Ticket>>> = OnceLock::new();
    W.get_or_init(Mutex::default)
}

/// Extension d'après les premiers octets : le nom annoncé ne prouve rien.
fn kind(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        _ if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" => Some("webp"),
        _ => None,
    }
}

fn check(b: &[u8]) -> ApiResult<&'static str> {
    if b.len() > MAX {
        return Err(ApiError::bad_request("the image is over 10 MB"));
    }
    kind(b).ok_or_else(|| ApiError::bad_request("only PNG, JPEG, GIF and WebP images are accepted"))
}

/// Écrit le fichier, le rattache à la page, puis l'y insère ; rien n'en reste si la page n'a pas pu changer.
async fn insert(state: &AppState, client: &Client, ws: Uuid, page: Uuid, bytes: &[u8], alt: &str, after: Option<&str>) -> ApiResult<()> {
    let ext = check(bytes)?;
    let name = format!("{}.{ext}", Uuid::new_v4());
    let path = PathBuf::from(crate::upload::UPLOAD_DIR).join(&name);
    tokio::fs::create_dir_all(crate::upload::UPLOAD_DIR).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    tokio::fs::write(&path, bytes).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    let done = async {
        file_access::register(&state.pool, &name, client.user.id, "upload", Binding { workspace_id: Some(ws), page_id: Some(page), task_id: None }).await?;
        let src = format!("/uploads/{name}");
        ai_tools::change_for_client(&state.pool, &client.user, page, Change::Image { src: &src, alt, after }, false).await
    }
    .await;
    if let Err(e) = done {
        let _ = tokio::fs::remove_file(&path).await;
        let _ = sqlx::query("DELETE FROM upload_files WHERE name = $1").bind(&name).execute(&state.pool).await;
        return Err(e);
    }
    crate::page::announce_edit(state, page, client.user.id).await;
    Ok(())
}

fn fields<'a>(c: &'a Call<'_>) -> ApiResult<(&'a str, Option<&'a str>)> {
    let alt = c.need_str("description")?;
    if alt.chars().count() > 500 {
        return Err(ApiError::bad_request("description: at most 500 characters"));
    }
    Ok((alt, c.str("after_text")?.filter(|s| !s.trim().is_empty())))
}

/// Dit avant tout accord ce qui échouerait : passage introuvable, image illisible.
pub(super) async fn allowed(c: &Call<'_>) -> ApiResult<()> {
    let (alt, after) = fields(c)?;
    if let Some(raw) = c.str("image_base64")? {
        check(&decode(raw)?)?;
    }
    ai_tools::check_change(c.pool(), c.need_id("page_id")?, Change::Image { src: "/uploads/x.png", alt, after }).await
}

fn decode(raw: &str) -> ApiResult<Vec<u8>> {
    let raw = raw.split_once(";base64,").map_or(raw, |(_, d)| d);
    let clean: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD.decode(clean).map_err(|_| ApiError::bad_request("image_base64 is not valid base64"))
}

pub(super) async fn add(c: &Call<'_>) -> ApiResult<Value> {
    let (ws, page) = (c.workspace()?, c.need_id("page_id")?);
    let (alt, after) = fields(c)?;
    if let Some(raw) = c.str("image_base64")? {
        insert(c.state, c.client, ws, page, &decode(raw)?, alt, after).await?;
        return Ok(json!({ "page_id": page, "changed": true, "url": c.url(format!("/w/{ws}/doc/{page}")) }));
    }
    let secret = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    {
        let mut w = waiting().lock().unwrap_or_else(|e| e.into_inner());
        w.retain(|t| t.at.elapsed() < TTL);
        if w.len() >= MAX_WAITING {
            return Err(ApiError::Conflict("too many images are waiting, try again in a few minutes".into()));
        }
        w.push(Ticket { secret: hash_token(&secret), token: c.client.token, page, alt: alt.into(), after: after.map(str::to_string), at: Instant::now() });
    }
    let url = c.url(format!("/api/mcp/images/{secret}"));
    Ok(json!({ "page_id": page, "changed": false, "upload_url": url, "how": format!("Send the file itself within 15 minutes, once: curl -T image.png {url}"), "accepted": "PNG, JPEG, GIF or WebP, 10 MB at most" }))
}

/// `PUT /api/mcp/images/{secret}` : le fichier attendu.
pub(super) async fn receive(State(state): State<AppState>, Path(secret): Path<String>, body: Bytes) -> ApiResult<(StatusCode, Json<Value>)> {
    if !crate::admin::mcp_enabled(&state.pool).await? {
        return Err(ApiError::Forbidden);
    }
    // Un fichier refusé laisse l'adresse utilisable ; elle ne sert plus dès que l'écriture commence.
    let hash = hash_token(&secret);
    let known = waiting().lock().unwrap_or_else(|e| e.into_inner()).iter().any(|t| t.secret == hash && t.at.elapsed() < TTL);
    if !known {
        return Err(ApiError::NotFound);
    }
    check(&body)?;
    let ticket = {
        let mut w = waiting().lock().unwrap_or_else(|e| e.into_inner());
        let i = w.iter().position(|t| t.secret == hash).ok_or(ApiError::NotFound)?;
        w.swap_remove(i)
    };
    let client = Client::load(&state.pool, ticket.token).await?.ok_or(ApiError::NotFound)?;
    let ws = within_reach(&state.pool, &client, Kind::Page, ticket.page).await?;
    if !agreements::active(&state.pool, &client, ws).await? {
        return Err(ApiError::Conflict("write_agreement_ended".into()));
    }
    crate::activity::VIA.scope(client.name.clone(), insert(&state, &client, ws, ticket.page, &body, &ticket.alt, ticket.after.as_deref())).await?;
    Ok((StatusCode::CREATED, Json(json!({ "page_id": ticket.page, "changed": true }))))
}
