//! Accords donnés à un client MCP (ADR 0027).
//!
//! - **Accord d'écriture** : demandé par un appel refusé, donné par la personne pour un jeton et un espace, de
//!   15 minutes à 24 heures. Au plus une demande en attente par jeton et par espace.
//! - **Accord de publication** : le client propose un contenu, Looty le garde, le montre, et l'écrit lui-même
//!   si la personne accepte. Il ne vaut qu'une fois et expire sans réponse au bout de 24 heures.
//!
//! Seul le propriétaire du jeton répond, depuis une session de navigateur : `token_guard.rs` ferme ces routes à
//! tout jeton, et `browser_only` le vérifie une seconde fois.

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::Client;
use crate::access::{member_perms, require_page_write, AuthUser};
use crate::ai_pages::Op;
use crate::ai_tools::Change;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Ajout de texte à une page qui a un lien public.
pub const PAGE_APPEND: &str = "page_append";
/// Correction d'un passage d'une page qui a un lien public ; contenu : JSON `[ancien, nouveau]`.
pub const PAGE_EDIT: &str = "page_edit";
/// Remplacement de tout le texte d'une page qui a un lien public.
pub const PAGE_REPLACE: &str = "page_replace";

/// Le changement que porte une proposition.
fn change_of<'a>(kind: &str, payload: &'a str, passage: &'a mut (String, String)) -> ApiResult<Change<'a>> {
    match kind {
        PAGE_APPEND => Ok(Change::Text(Op::Append, payload)),
        PAGE_REPLACE => Ok(Change::Text(Op::Replace, payload)),
        PAGE_EDIT => {
            *passage = serde_json::from_str(payload).map_err(|e| ApiError::Internal(e.to_string()))?;
            Ok(Change::Passage { old: &passage.0, new: &passage.1 })
        }
        other => Err(ApiError::Internal(format!("unknown publication {other}"))),
    }
}

/// Publication d'un portail (ADR 0028) : rien n'est gardé avec la demande. La page d'accord montre l'aperçu de
/// publication du moment, et la réponse porte son empreinte : si le portail a changé depuis, rien n'est publié.
pub const PORTAL: &str = "portal";

/// Durée d'un accord d'écriture, en minutes.
const MINUTES: std::ops::RangeInclusive<i32> = 15..=24 * 60;
/// Propositions en attente au plus par jeton.
const MAX_PROPOSALS: i64 = 20;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/agreements", get(list))
        .route("/agreements/{id}", get(get_agreement))
        .route("/agreements/{id}/accept", post(accept_agreement))
        .route("/agreements/{id}/refuse", post(refuse_agreement))
        .route("/agreements/{id}/stop", post(stop_agreement))
        .route("/publications/{id}", get(get_publication))
        .route("/publications/{id}/accept", post(accept_publication))
        .route("/publications/{id}/refuse", post(refuse_publication))
        .layer(axum::middleware::from_fn(browser_only))
}

/// Aucun jeton n'atteint ces routes, quelle que soit sa portée.
async fn browser_only(headers: HeaderMap, req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    if headers.contains_key(header::AUTHORIZATION) {
        return (StatusCode::FORBIDDEN, Json(json!({ "error": "token_not_allowed" }))).into_response();
    }
    next.run(req).await
}

fn agreement_url(state: &AppState, id: Uuid) -> String {
    format!("{}/agreement/write/{id}", state.base_url.trim_end_matches('/'))
}
pub fn publication_url(state: &AppState, id: Uuid) -> String {
    format!("{}/agreement/publish/{id}", state.base_url.trim_end_matches('/'))
}

/// Réponses et propositions anciennes : rien à garder (le texte proposé non plus).
async fn forget_old(pool: &PgPool, token: Uuid) -> ApiResult<()> {
    sqlx::query("DELETE FROM mcp_agreements WHERE token_id = $1 AND requested_at < NOW() - interval '30 days'").bind(token).execute(pool).await?;
    sqlx::query("DELETE FROM mcp_publications WHERE token_id = $1 AND created_at < NOW() - interval '30 days'").bind(token).execute(pool).await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Côté client MCP
// ---------------------------------------------------------------------------

/// Demande faite à la personne.
pub struct Asked {
    pub workspace: String,
    pub url: String,
    /// Le dernier accord de ce jeton dans cet espace : sa fin, et s'il a été arrêté par la personne.
    pub ended: Option<(DateTime<Utc>, bool)>,
}

/// Ce client peut-il écrire dans cet espace en ce moment ?
pub async fn active(pool: &PgPool, client: &Client, workspace: Uuid) -> ApiResult<bool> {
    Ok(sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mcp_agreements WHERE token_id = $1 AND workspace_id = $2 AND status = 'active' AND expires_at > NOW())")
        .bind(client.token)
        .bind(workspace)
        .fetch_one(pool)
        .await?)
}

/// `None` : un accord est en cours pour ce jeton et cet espace. Sinon la demande en attente, créée au besoin :
/// une demande répétée garde le même lien.
pub async fn require(state: &AppState, client: &Client, workspace: Uuid) -> ApiResult<Option<Asked>> {
    let pool = &state.pool;
    if active(pool, client, workspace).await? {
        return Ok(None);
    }
    forget_old(pool, client.token).await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO mcp_agreements (token_id, user_id, workspace_id) VALUES ($1, $2, $3)
         ON CONFLICT (token_id, workspace_id) WHERE status = 'pending' DO UPDATE SET requested_at = NOW() RETURNING id",
    )
    .bind(client.token)
    .bind(client.user.id)
    .bind(workspace)
    .fetch_one(pool)
    .await?;
    let name: String = sqlx::query_scalar("SELECT name FROM workspaces WHERE id = $1").bind(workspace).fetch_one(pool).await?;
    let ended: Option<(DateTime<Utc>, bool)> = sqlx::query_as(
        "SELECT CASE WHEN status = 'stopped' THEN decided_at ELSE expires_at END, status = 'stopped' FROM mcp_agreements
         WHERE token_id = $1 AND workspace_id = $2 AND status IN ('active', 'stopped') AND expires_at IS NOT NULL ORDER BY decided_at DESC LIMIT 1",
    )
    .bind(client.token)
    .bind(workspace)
    .fetch_optional(pool)
    .await?;
    Ok(Some(Asked { workspace: name, url: agreement_url(state, id), ended }))
}

/// Garde un contenu à publier. Le même contenu proposé deux fois garde le même lien.
pub async fn propose(state: &AppState, client: &Client, workspace: Uuid, kind: &str, target: Uuid, payload: &str) -> ApiResult<Uuid> {
    let pool = &state.pool;
    forget_old(pool, client.token).await?;
    let pending: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT id, (kind = $2 AND target_id = $3 AND payload = $4) FROM mcp_publications
         WHERE token_id = $1 AND status = 'pending' AND created_at > NOW() - interval '24 hours'",
    )
    .bind(client.token)
    .bind(kind)
    .bind(target)
    .bind(payload)
    .fetch_all(pool)
    .await?;
    if let Some((id, _)) = pending.iter().find(|(_, same)| *same) {
        return Ok(*id);
    }
    if pending.len() as i64 >= MAX_PROPOSALS {
        return Err(ApiError::Conflict("too many texts are waiting for the person's answer: ask them to answer those first".into()));
    }
    Ok(sqlx::query_scalar("INSERT INTO mcp_publications (token_id, user_id, workspace_id, kind, target_id, payload) VALUES ($1, $2, $3, $4, $5, $6) RETURNING id")
        .bind(client.token)
        .bind(client.user.id)
        .bind(workspace)
        .bind(kind)
        .bind(target)
        .bind(payload)
        .fetch_one(pool)
        .await?)
}

// ---------------------------------------------------------------------------
// Côté personne
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
struct Agreement {
    id: Uuid,
    #[serde(skip)]
    token_id: Uuid,
    /// Nom du jeton.
    client: String,
    workspace_id: Uuid,
    workspace: String,
    /// `pending`, `active`, `refused`, `stopped` ou `expired`.
    status: String,
    requested_at: DateTime<Utc>,
    expires_at: Option<DateTime<Utc>>,
}

const AGREEMENT: &str = "SELECT a.id, a.token_id, t.name AS client, a.workspace_id, w.name AS workspace,
        CASE WHEN a.status = 'pending' AND a.requested_at <= NOW() - interval '24 hours' THEN 'expired'
             WHEN a.status = 'active' AND a.expires_at <= NOW() THEN 'expired' ELSE a.status END AS status,
        a.requested_at, a.expires_at
    FROM mcp_agreements a JOIN api_tokens t ON t.id = a.token_id JOIN workspaces w ON w.id = a.workspace_id
    WHERE a.user_id = $1";

#[derive(Serialize, sqlx::FromRow)]
struct Publication {
    id: Uuid,
    #[serde(skip)]
    token_id: Uuid,
    client: String,
    workspace_id: Uuid,
    workspace: String,
    kind: String,
    target_id: Uuid,
    /// Titre de la page (vide si elle n'existe plus).
    title: String,
    /// `pending`, `accepted`, `refused` ou `expired`.
    status: String,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

const PUBLICATION: &str = "SELECT x.id, x.token_id, t.name AS client, x.workspace_id, w.name AS workspace, x.kind, x.target_id,
        COALESCE(p.title, '') AS title,
        CASE WHEN x.status = 'pending' AND x.created_at <= NOW() - interval '24 hours' THEN 'expired' ELSE x.status END AS status,
        x.created_at, x.created_at + interval '24 hours' AS expires_at
    FROM mcp_publications x JOIN api_tokens t ON t.id = x.token_id JOIN workspaces w ON w.id = x.workspace_id
    LEFT JOIN pages p ON p.id = x.target_id
    WHERE x.user_id = $1";

async fn agreement(pool: &PgPool, user: &AuthUser, id: Uuid) -> ApiResult<Agreement> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{AGREEMENT} AND a.id = $2"))).bind(user.id).bind(id).fetch_optional(pool).await?.ok_or(ApiError::NotFound)
}

async fn publication(pool: &PgPool, user: &AuthUser, id: Uuid) -> ApiResult<Publication> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{PUBLICATION} AND x.id = $2"))).bind(user.id).bind(id).fetch_optional(pool).await?.ok_or(ApiError::NotFound)
}

/// Ce qui attend une réponse et ce qui est en cours, pour les réglages.
async fn list(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<serde_json::Value>> {
    let all: Vec<Agreement> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{AGREEMENT} AND a.status IN ('pending', 'active') ORDER BY a.requested_at DESC"))).bind(user.id).fetch_all(&state.pool).await?;
    let publications: Vec<Publication> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{PUBLICATION} AND x.status = 'pending' AND x.created_at > NOW() - interval '24 hours' ORDER BY x.created_at DESC"))).bind(user.id).fetch_all(&state.pool).await?;
    let (requests, rest): (Vec<_>, Vec<_>) = all.into_iter().filter(|a| a.status != "expired").partition(|a| a.status == "pending");
    Ok(Json(json!({ "requests": requests, "active": rest, "publications": publications })))
}

async fn get_agreement(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Agreement>> {
    Ok(Json(agreement(&state.pool, &user, id).await?))
}

/// Le jeton qui a demandé est-il encore valable, et le serveur MCP ouvert ?
async fn live_client(state: &AppState, token: Uuid, workspace: Uuid) -> ApiResult<Client> {
    if !crate::admin::mcp_enabled(&state.pool).await? {
        return Err(ApiError::Conflict("mcp_disabled".into()));
    }
    Client::load(&state.pool, token).await?.filter(|c| c.spaces.contains(&workspace)).ok_or_else(|| ApiError::Conflict("mcp_token_expired".into()))
}

#[derive(Deserialize)]
struct AcceptReq {
    /// Durée de l'accord : 15 minutes à 24 heures (défaut : 1 heure).
    minutes: Option<i32>,
}

async fn accept_agreement(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>, Json(p): Json<AcceptReq>) -> ApiResult<Json<Agreement>> {
    let pool = &state.pool;
    let minutes = p.minutes.unwrap_or(60);
    if !MINUTES.contains(&minutes) {
        return Err(ApiError::bad_request("invalid_duration"));
    }
    let a = agreement(pool, &user, id).await?;
    if a.status != "pending" {
        return Err(ApiError::Conflict("agreement_not_pending".into()));
    }
    live_client(&state, a.token_id, a.workspace_id).await?;
    // La personne a pu quitter l'espace depuis la demande. Chaque écriture revérifie ses droits de toute façon.
    if member_perms(pool, user.id, a.workspace_id).await?.is_none() {
        return Err(ApiError::Forbidden);
    }
    let done = sqlx::query("UPDATE mcp_agreements SET status = 'active', decided_at = NOW(), expires_at = NOW() + make_interval(mins => $3) WHERE id = $1 AND user_id = $2 AND status = 'pending'")
        .bind(id)
        .bind(user.id)
        .bind(minutes)
        .execute(pool)
        .await?;
    if done.rows_affected() != 1 {
        return Err(ApiError::Conflict("agreement_not_pending".into()));
    }
    Ok(Json(agreement(pool, &user, id).await?))
}

async fn refuse_agreement(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Agreement>> {
    change(&state.pool, "UPDATE mcp_agreements SET status = 'refused', decided_at = NOW() WHERE id = $1 AND user_id = $2 AND status = 'pending'", &user, id).await?;
    Ok(Json(agreement(&state.pool, &user, id).await?))
}

async fn stop_agreement(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Agreement>> {
    change(&state.pool, "UPDATE mcp_agreements SET status = 'stopped', decided_at = NOW() WHERE id = $1 AND user_id = $2 AND status = 'active'", &user, id).await?;
    Ok(Json(agreement(&state.pool, &user, id).await?))
}

async fn change(pool: &PgPool, sql: &'static str, user: &AuthUser, id: Uuid) -> ApiResult<()> {
    match sqlx::query(sql).bind(id).bind(user.id).execute(pool).await?.rows_affected() {
        1 => Ok(()),
        _ => Err(ApiError::Conflict("agreement_not_pending".into())),
    }
}

/// La page, le texte exact et son rendu : ce que la personne lit avant de répondre.
async fn get_publication(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<serde_json::Value>> {
    let x = publication(&state.pool, &user, id).await?;
    if x.kind == PORTAL {
        return Ok(Json(serde_json::to_value(&x).map_err(|e| ApiError::Internal(e.to_string()))?));
    }
    let payload: String = sqlx::query_scalar("SELECT payload FROM mcp_publications WHERE id = $1").bind(id).fetch_one(&state.pool).await?;
    let share_token: Option<Uuid> = sqlx::query_scalar("SELECT share_token FROM pages WHERE id = $1 AND is_public").bind(x.target_id).fetch_optional(&state.pool).await?.flatten();
    let mut passage = Default::default();
    let (removed, payload) = match change_of(&x.kind, &payload, &mut passage)? {
        Change::Text(_, md) => (None, md.to_string()),
        Change::Passage { old, new } => (Some(old.to_string()), new.to_string()),
        // Une image n'est jamais proposée : l'outil refuse une page publique.
        Change::Image { .. } => return Err(ApiError::Internal("an image is never a publication".into())),
    };
    let (_, html) = crate::ai_tools::markdown_to_state(payload.clone()).await?;
    let mut v = serde_json::to_value(&x).map_err(|e| ApiError::Internal(e.to_string()))?;
    v["removed"] = json!(removed);
    v["text"] = json!(payload);
    v["html"] = json!(html);
    v["share_token"] = json!(share_token);
    Ok(Json(v))
}

/// Aperçu accepté (portail) : ce qui était décoché, et l'empreinte de ce qui était montré.
#[derive(Deserialize)]
struct Shown {
    #[serde(default)]
    exclude: std::collections::HashSet<String>,
    digest: Option<String>,
}

/// Écrit ou publie ce qui a été montré, une seule fois. Les droits sont revérifiés ; aucun accord d'écriture
/// n'est nécessaire, celui-ci est plus étroit.
async fn accept_publication(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>, Json(shown): Json<Shown>) -> ApiResult<Json<Publication>> {
    let pool = &state.pool;
    let x = publication(pool, &user, id).await?;
    if x.status != "pending" {
        return Err(ApiError::Conflict("agreement_not_pending".into()));
    }
    let client = live_client(&state, x.token_id, x.workspace_id).await?;
    match x.kind.as_str() {
        // Droit de publier et espace : revérifiés par la publication elle-même.
        PORTAL if shown.digest.is_none() => return Err(ApiError::bad_request("invalid_value")),
        PORTAL => {}
        PAGE_APPEND | PAGE_EDIT | PAGE_REPLACE => {
            // La page a pu changer d'espace, devenir personnelle ou partir à la corbeille.
            let (ws, _) = require_page_write(pool, &user, x.target_id).await?;
            let personal: bool = sqlx::query_scalar("SELECT private_to IS NOT NULL FROM pages WHERE id = $1").bind(x.target_id).fetch_one(pool).await?;
            if ws != x.workspace_id || (personal && !client.sees_personal(ws)) {
                return Err(ApiError::NotFound);
            }
        }
        other => return Err(ApiError::Internal(format!("unknown publication {other}"))),
    }
    // Réservée avant d'écrire : deux clics n'écrivent pas deux fois. Rendue si l'écriture échoue.
    let payload: Option<String> = sqlx::query_scalar("UPDATE mcp_publications SET status = 'accepted', decided_at = NOW() WHERE id = $1 AND user_id = $2 AND status = 'pending' RETURNING payload")
        .bind(id)
        .bind(user.id)
        .fetch_optional(pool)
        .await?;
    let payload = payload.ok_or_else(|| ApiError::Conflict("agreement_not_pending".into()))?;
    let written: ApiResult<()> = crate::activity::VIA
        .scope(client.name.clone(), async {
            if x.kind == PORTAL {
                return crate::portals::client::publish_shown(&state, &user, x.workspace_id, x.target_id, shown.exclude, shown.digest.unwrap_or_default()).await;
            }
            let mut passage = Default::default();
            crate::ai_tools::change_for_client(pool, &user, x.target_id, change_of(&x.kind, &payload, &mut passage)?, true).await?;
            crate::page::announce_edit(&state, x.target_id, user.id).await;
            Ok(())
        })
        .await;
    if let Err(e) = written {
        sqlx::query("UPDATE mcp_publications SET status = 'pending', decided_at = NULL WHERE id = $1").bind(id).execute(pool).await?;
        return Err(match e {
            ApiError::Conflict(m) if m.starts_with("page_not_convertible") => ApiError::Conflict("mcp_page_not_convertible".into()),
            // Le passage a changé, ou la page contient maintenant autre chose que du texte.
            ApiError::Conflict(m) if m.starts_with("page_changed_meanwhile") || m.starts_with("passage_") || m == "page_has_more_than_text" => ApiError::Conflict("mcp_page_changed".into()),
            e => e,
        });
    }
    Ok(Json(publication(pool, &user, id).await?))
}

async fn refuse_publication(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Json<Publication>> {
    change(&state.pool, "UPDATE mcp_publications SET status = 'refused', decided_at = NOW() WHERE id = $1 AND user_id = $2 AND status = 'pending'", &user, id).await?;
    Ok(Json(publication(&state.pool, &user, id).await?))
}
