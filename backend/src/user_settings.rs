use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::access::{hash_token, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/profile", put(update_profile))
        .route("/preferences", put(update_preferences))
        .route("/tokens", get(list_tokens).post(create_token))
        .route("/tokens/{id}", delete(delete_token))
        .route("/identities", get(list_identities))
        .route("/identities/{provider}", delete(delete_identity))
}

fn check_avatar(url: &Option<String>) -> ApiResult<Option<String>> {
    match url.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(u) if (u.starts_with("/uploads/") && !u.contains("..")) || (u.starts_with("https://") && u.len() <= 1024) => {
            Ok(Some(u.to_string()))
        }
        _ => Err(ApiError::bad_request("invalid_avatar_url")),
    }
}

#[derive(Deserialize)]
struct UpdateProfileRequest {
    name: String,
    avatar_url: Option<String>,
}

async fn update_profile(
    State(pool): State<PgPool>,
    user: AuthUser,
    Json(p): Json<UpdateProfileRequest>,
) -> ApiResult<StatusCode> {
    let name = p.name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(ApiError::bad_request("invalid_name"));
    }
    if let Some(url) = check_avatar(&p.avatar_url)? {
        crate::file_access::mark_public(&pool, &user, &url).await?;
    }
    sqlx::query("UPDATE users SET name = $1, avatar_url = $2, updated_at = NOW() WHERE id = $3")
        .bind(name)
        .bind(check_avatar(&p.avatar_url)?)
        .bind(user.id)
        .execute(&pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct PreferencesRequest {
    /// Mode clair ou sombre ; le thème est `look`.
    theme: Option<String>,
    /// Thème et couleur pour tous ses espaces (`null` : comme chaque espace).
    #[serde(default, deserialize_with = "crate::board::double_option")]
    look: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::board::double_option")]
    accent: Option<Option<String>>,
    locale: Option<String>,
    /// Fuseau horaire IANA (« Europe/Paris »).
    timezone: Option<String>,
    /// Rappel par défaut avant l'échéance des tâches, en minutes (`null` : aucun).
    #[serde(default, deserialize_with = "crate::board::double_option")]
    default_reminder_minutes: Option<Option<i32>>,
}

async fn update_preferences(
    State(pool): State<PgPool>,
    user: AuthUser,
    Json(p): Json<PreferencesRequest>,
) -> ApiResult<StatusCode> {
    if let Some(t) = &p.theme {
        if !matches!(t.as_str(), "system" | "light" | "dark") {
            return Err(ApiError::bad_request("invalid_theme"));
        }
    }
    if let Some(l) = &p.locale {
        if !matches!(l.as_str(), "fr" | "en") {
            return Err(ApiError::bad_request("invalid_locale"));
        }
    }
    if let Some(Some(m)) = p.default_reminder_minutes {
        if !(0..=crate::reminders::MAX_MINUTES as i32).contains(&m) {
            return Err(ApiError::bad_request("invalid_reminder"));
        }
    }
    if let Some(tz) = &p.timezone {
        if tz.len() > 64 || tz.parse::<chrono_tz::Tz>().is_err() {
            return Err(ApiError::bad_request("invalid_timezone"));
        }
    }
    let (set_look, set_accent) = (p.look.is_some(), p.accent.is_some());
    let look = crate::theme::check(p.look.flatten(), crate::theme::THEMES)?;
    let accent = crate::theme::check(p.accent.flatten(), crate::theme::ACCENTS)?;
    sqlx::query("UPDATE users SET look = CASE WHEN $7 THEN $8 ELSE look END, accent = CASE WHEN $9 THEN $10 ELSE accent END, theme = COALESCE($1, theme), locale = COALESCE($2, locale), timezone = COALESCE($4, timezone), default_reminder_minutes = CASE WHEN $5 THEN $6 ELSE default_reminder_minutes END, updated_at = NOW() WHERE id = $3")
        .bind(p.theme)
        .bind(p.locale)
        .bind(user.id)
        .bind(p.timezone)
        .bind(p.default_reminder_minutes.is_some())
        .bind(p.default_reminder_minutes.flatten())
        .bind(set_look)
        .bind(look)
        .bind(set_accent)
        .bind(accent)
        .execute(&pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, sqlx::FromRow)]
struct ApiTokenDto {
    id: Uuid,
    name: String,
    scope: String,
    created_at: chrono::DateTime<chrono::Utc>,
    last_used_at: Option<chrono::DateTime<chrono::Utc>>,
    calendar_id: Option<Uuid>,
    access: String,
    expires_at: Option<chrono::DateTime<chrono::Utc>>,
    workspace_ids: Option<Vec<Uuid>>,
    include_personal: bool,
}

async fn list_tokens(State(pool): State<PgPool>, user: AuthUser) -> ApiResult<Json<Vec<ApiTokenDto>>> {
    Ok(Json(
        sqlx::query_as("SELECT id, name, scope, created_at, last_used_at, calendar_id, access, expires_at, workspace_ids, include_personal FROM api_tokens WHERE user_id = $1 ORDER BY created_at DESC")
            .bind(user.id)
            .fetch_all(&pool)
            .await?,
    ))
}

#[derive(Deserialize)]
struct CreateTokenRequest {
    name: String,
    /// 'api' (par défaut), 'caldav' (mot de passe d'application CalDAV), 'ics' (flux d'abonnement)
    /// ou 'mcp' (client MCP, ADR 0027).
    scope: Option<String>,
    /// Flux 'ics' : calendrier Looty limité (absent : tous les calendriers du membre).
    calendar_id: Option<Uuid>,
    /// Jeton 'api' : `read` (lecture seule) ou `write` (par défaut, comme avant).
    access: Option<String>,
    /// Jeton 'api' ou 'mcp' : validité en jours (1 à 3650) ; absent : sans expiration.
    expires_in_days: Option<i64>,
    /// Jeton 'api' : espaces autorisés ; absent ou vide : tous les espaces de la personne.
    /// Jeton 'mcp' : espaces lisibles, au moins un.
    workspace_ids: Option<Vec<Uuid>>,
    /// Jeton 'mcp' : lire aussi les éléments personnels gardés dans des espaces partagés.
    #[serde(default)]
    include_personal: bool,
}

async fn create_token(
    State(state): State<crate::state::AppState>,
    user: AuthUser,
    Json(p): Json<CreateTokenRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let pool = state.pool.clone();
    let name = p.name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(ApiError::bad_request("invalid_name"));
    }
    let scope = p.scope.as_deref().unwrap_or("api");
    if !matches!(scope, "api" | "caldav" | "ics" | "mcp") {
        return Err(ApiError::bad_request("invalid_scope"));
    }
    // Mots de passe d'application, flux d'abonnement et jetons MCP : indisponibles dans la démo (jetons d'API seulement).
    if state.demo && scope != "api" {
        return Err(ApiError::DemoUnavailable);
    }
    if p.calendar_id.is_some() && scope != "ics" {
        return Err(ApiError::bad_request("invalid_scope"));
    }
    if let Some(cal) = p.calendar_id {
        // Le membre ne peut limiter un flux qu'à un calendrier d'un de ses espaces.
        let member: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM looty_calendars c JOIN workspace_members wm ON wm.workspace_id = c.workspace_id AND wm.user_id = $2 WHERE c.id = $1)",
        )
        .bind(cal)
        .bind(user.id.to_string())
        .fetch_one(&pool)
        .await?;
        if !member {
            return Err(ApiError::NotFound);
        }
    }
    let access = p.access.as_deref().unwrap_or("write");
    if !matches!(access, "read" | "write") || (scope != "api" && p.access.is_some()) || (!matches!(scope, "api" | "mcp") && (p.expires_in_days.is_some() || p.workspace_ids.is_some())) || (scope != "mcp" && p.include_personal) {
        return Err(ApiError::bad_request("invalid_scope"));
    }
    let expires_at = match p.expires_in_days {
        Some(d) if (1..=3650).contains(&d) => Some(chrono::Utc::now() + chrono::Duration::days(d)),
        Some(_) => return Err(ApiError::bad_request("invalid_expiry")),
        None => None,
    };
    // Un jeton ne peut être limité qu'à des espaces dont la personne est membre.
    let mut spaces: Vec<Uuid> = p.workspace_ids.unwrap_or_default();
    spaces.sort();
    spaces.dedup();
    // Un client MCP ne lit que des espaces choisis : jamais « tous » (ADR 0027).
    if spaces.len() > 100 || (scope == "mcp" && spaces.is_empty()) {
        return Err(ApiError::bad_request("invalid_workspaces"));
    }
    if !spaces.is_empty() {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM workspace_members WHERE user_id = $1 AND workspace_id = ANY($2)")
            .bind(user.id.to_string())
            .bind(&spaces)
            .fetch_one(&pool)
            .await?;
        if n != spaces.len() as i64 {
            return Err(ApiError::NotFound);
        }
    }
    let raw = format!("looty_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let id: Uuid = sqlx::query_scalar("INSERT INTO api_tokens (user_id, name, token_hash, scope, calendar_id, access, expires_at, workspace_ids, include_personal) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id")
        .bind(user.id)
        .bind(name)
        .bind(hash_token(&raw))
        .bind(scope)
        .bind(p.calendar_id)
        // Un jeton MCP lit seulement ; écrire demande un accord.
        .bind(if scope == "mcp" { "read" } else { access })
        .bind(expires_at)
        .bind(if spaces.is_empty() { None } else { Some(spaces) })
        .bind(p.include_personal)
        .fetch_one(&pool)
        .await?;
    // Le jeton brut n'est renvoyé qu'une seule fois : seul son hash est stocké.
    Ok(Json(serde_json::json!({ "id": id, "token": raw })))
}

async fn delete_token(State(pool): State<PgPool>, user: AuthUser, Path(id): Path<Uuid>) -> ApiResult<StatusCode> {
    sqlx::query("DELETE FROM api_tokens WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, sqlx::FromRow)]
struct IdentityDto {
    provider: String,
    provider_name: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
}

async fn list_identities(State(pool): State<PgPool>, user: AuthUser) -> ApiResult<Json<Vec<IdentityDto>>> {
    Ok(Json(
        sqlx::query_as(
            "SELECT i.provider, p.name AS provider_name, i.created_at FROM identities i
             LEFT JOIN oauth_providers p ON p.id::text = i.provider WHERE i.user_id = $1 ORDER BY i.created_at",
        )
        .bind(user.id)
        .fetch_all(&pool)
        .await?,
    ))
}

async fn delete_identity(State(pool): State<PgPool>, user: AuthUser, Path(provider): Path<String>) -> ApiResult<StatusCode> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM identities WHERE user_id = $1")
        .bind(user.id)
        .fetch_one(&pool)
        .await?;
    if count <= 1 {
        return Err(ApiError::Conflict("last_identity".into()));
    }
    sqlx::query("DELETE FROM identities WHERE user_id = $1 AND provider = $2")
        .bind(user.id)
        .bind(&provider)
        .execute(&pool)
        .await?;
    sqlx::query("DELETE FROM user_emails WHERE user_id = $1 AND source = 'oidc' AND provider = $2").bind(user.id).bind(&provider).execute(&pool).await?;
    Ok(StatusCode::NO_CONTENT)
}
