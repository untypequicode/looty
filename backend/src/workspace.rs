use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::access::{
    hash_token, require_member, require_ws_admin, visible_pages, AuthUser, PageAccess, Role,
};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

#[derive(Serialize, sqlx::FromRow)]
pub struct Workspace {
    pub id: Uuid,
    pub name: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct WorkspaceResponse {
    pub id: Uuid,
    pub name: String,
    pub role: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    /// Couleur du calendrier de l'espace (sinon la couleur d'accent).
    pub calendar_color: Option<String>,
    /// Espace perso du compte courant.
    #[sqlx(default)]
    pub personal: bool,
    /// Thème choisi par les administrateurs de l'espace (`None` : défaut de l'instance).
    #[sqlx(default)]
    pub theme: Option<String>,
    /// Couleur d'accent choisie par les administrateurs (`None` : défaut de l'instance).
    #[sqlx(default)]
    pub accent: Option<String>,
    /// Thème et couleur à afficher pour la personne, tous niveaux pris en compte (voir theme.rs).
    #[sqlx(skip)]
    pub appearance: Option<crate::theme::Appearance>,
}

#[derive(Deserialize)]
pub struct NamePayload {
    pub name: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct WorkspaceMemberResponse {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub avatar_url: Option<String>,
    pub role: String,
    pub joined_at: chrono::DateTime<chrono::Utc>,
    #[sqlx(default)]
    pub role_id: Option<Uuid>,
    #[sqlx(default)]
    pub role_name: Option<String>,
    #[sqlx(default)]
    pub role_color: Option<String>,
    #[sqlx(default)]
    pub group_tasks: Option<bool>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list_workspaces).post(create_workspace))
        .route("/personal", get(personal_space))
        .route("/{workspace_id}", get(get_workspace).put(update_workspace).delete(delete_workspace))
        .route("/{workspace_id}/latex", get(get_latex).put(put_latex))
        .route("/{workspace_id}/diagram-styles", get(crate::diagram_styles::get_styles).put(crate::diagram_styles::put_styles))
        .route("/{workspace_id}/calendar-color", put(put_calendar_color))
        .route("/{workspace_id}/appearance", put(crate::theme::put_workspace_appearance))
        .route("/{workspace_id}/members", get(list_members))
        .route("/{workspace_id}/guests", get(list_guests))
        .route("/{workspace_id}/members/{member_id}", put(update_member_role).delete(remove_member))
        .route("/{workspace_id}/leave", post(leave_workspace))
        .route("/{workspace_id}/invites", get(list_invites).post(create_invite))
        .route("/{workspace_id}/invites/{invite_id}", delete(revoke_invite))
        .route("/{workspace_id}/my_tasks", get(get_my_tasks))
        .route("/{workspace_id}/overview", get(get_overview))
        .route("/{workspace_id}/search", get(search_workspace))
}

pub fn invite_routes() -> Router<AppState> {
    Router::new()
        .route("/{token}", get(preview_invite))
        .route("/{token}/accept", post(accept_invite))
}

fn validate_name(name: &str) -> ApiResult<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 120 {
        return Err(ApiError::bad_request("invalid_name"));
    }
    Ok(n.to_string())
}

async fn list_workspaces(State(pool): State<PgPool>, user: AuthUser) -> ApiResult<Json<serde_json::Value>> {
    let mut ws: Vec<WorkspaceResponse> = sqlx::query_as(
        "SELECT w.id, w.name, wm.role, w.created_at, w.updated_at, w.calendar_color, w.personal_of IS NOT NULL AS personal, w.theme, w.accent
         FROM workspaces w JOIN workspace_members wm ON w.id = wm.workspace_id
         WHERE wm.user_id = $1
         UNION ALL
         -- Espaces où l'on est seulement invité (pages partagées avec soi).
         SELECT w.id, w.name, 'guest'::varchar, w.created_at, w.updated_at, w.calendar_color, false, w.theme, w.accent
         FROM workspaces w
         WHERE w.id IN (SELECT p.workspace_id FROM page_permissions pp JOIN pages p ON p.id = pp.page_id
                        WHERE pp.user_id = $2 AND pp.role NOT IN ('deny', 'blocked'))
           AND NOT EXISTS (SELECT 1 FROM workspace_members m WHERE m.workspace_id = w.id AND m.user_id = $1)
         ORDER BY created_at ASC",
    )
    .bind(user.id.to_string())
    .bind(user.id)
    .fetch_all(&pool)
    .await?;
    let mut looks = crate::theme::resolved(&pool, user.id, &ws.iter().map(|w| w.id).collect::<Vec<_>>()).await?;
    for w in &mut ws {
        w.appearance = looks.remove(&w.id);
    }
    Ok(Json(serde_json::json!({ "workspaces": ws })))
}

async fn get_workspace(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
) -> ApiResult<Json<WorkspaceResponse>> {
    let role = crate::access::require_member_or_guest(&pool, &user, workspace_id).await?;
    let w: Workspace = sqlx::query_as("SELECT id, name, created_at, updated_at FROM workspaces WHERE id = $1")
        .bind(workspace_id)
        .fetch_one(&pool)
        .await?;
    let (calendar_color, personal, theme, accent): (Option<String>, bool, Option<String>, Option<String>) =
        sqlx::query_as("SELECT calendar_color, personal_of IS NOT NULL, theme, accent FROM workspaces WHERE id = $1").bind(workspace_id).fetch_one(&pool).await?;
    Ok(Json(WorkspaceResponse {
        id: w.id,
        name: w.name,
        role: role.as_str().into(),
        created_at: w.created_at,
        updated_at: w.updated_at,
        calendar_color,
        personal,
        theme,
        accent,
        appearance: crate::theme::resolved(&pool, user.id, &[workspace_id]).await?.remove(&workspace_id),
    }))
}

/// Préférences de qui crée un espace : il le remplit, donc rien n'y est en lecture seule ; et la carte « Bien démarrer ».
pub fn creator_prefs() -> serde_json::Value {
    serde_json::json!({ "welcome": true, "modes": { "docs": "write", "boards": "write", "calendar": "write" }, "modesChosen": true })
}

/// Espace perso du compte : créé à la première demande, la personne en est la seule membre.
async fn personal_space(State(pool): State<PgPool>, user: AuthUser) -> ApiResult<Json<serde_json::Value>> {
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO workspaces (name, personal_of) VALUES ('Perso', $1) ON CONFLICT (personal_of) DO NOTHING")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    let id: Uuid = sqlx::query_scalar("SELECT id FROM workspaces WHERE personal_of = $1").bind(user.id).fetch_one(&mut *tx).await?;
    sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role, prefs) VALUES ($1, $2, 'owner', $3) ON CONFLICT DO NOTHING")
        .bind(id)
        .bind(user.id.to_string())
        .bind(creator_prefs())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({ "id": id })))
}

/// Refuse ce qui ferait entrer ou sortir quelqu'un d'un espace perso (invitations,
/// rôles, départ, suppression).
pub async fn forbid_personal(pool: &PgPool, workspace_id: Uuid) -> ApiResult<()> {
    let personal: Option<bool> = sqlx::query_scalar("SELECT personal_of IS NOT NULL FROM workspaces WHERE id = $1")
        .bind(workspace_id)
        .fetch_optional(pool)
        .await?;
    if personal == Some(true) {
        return Err(ApiError::Conflict("personal_space".into()));
    }
    Ok(())
}

async fn create_workspace(
    State(pool): State<PgPool>,
    user: AuthUser,
    Json(payload): Json<NamePayload>,
) -> ApiResult<Json<serde_json::Value>> {
    let name = validate_name(&payload.name)?;
    let mut tx = pool.begin().await?;
    let workspace: Workspace =
        sqlx::query_as("INSERT INTO workspaces (name) VALUES ($1) RETURNING id, name, created_at, updated_at")
            .bind(&name)
            .fetch_one(&mut *tx)
            .await?;
    sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role, prefs) VALUES ($1, $2, 'owner', $3)")
        .bind(workspace.id)
        .bind(user.id.to_string())
        .bind(creator_prefs())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({ "workspace": workspace })))
}

async fn update_workspace(
    State(state): State<AppState>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
    Json(payload): Json<NamePayload>,
) -> ApiResult<Json<serde_json::Value>> {
    require_ws_admin(&state.pool, &user, workspace_id).await?;
    let name = validate_name(&payload.name)?;
    let ws: Workspace = sqlx::query_as(
        "UPDATE workspaces SET name = $1, updated_at = NOW() WHERE id = $2 RETURNING id, name, created_at, updated_at",
    )
    .bind(name)
    .bind(workspace_id)
    .fetch_one(&state.pool)
    .await?;
    state
        .emit(workspace_id, serde_json::json!({ "type": "WORKSPACE_UPDATED", "workspace": &ws }))
        .await;
    Ok(Json(serde_json::json!({ "workspace": ws })))
}

#[derive(Deserialize)]
struct ColorPayload {
    color: Option<String>,
}

/// Couleur du calendrier de l'espace (administrateurs) ; `null` = couleur d'accent.
async fn put_calendar_color(State(state): State<AppState>, user: AuthUser, Path(workspace_id): Path<Uuid>, Json(p): Json<ColorPayload>) -> ApiResult<StatusCode> {
    require_ws_admin(&state.pool, &user, workspace_id).await?;
    let color = match p.color {
        Some(c) if c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit()) => Some(c),
        Some(_) => return Err(ApiError::bad_request("invalid_value")),
        None => None,
    };
    sqlx::query("UPDATE workspaces SET calendar_color = $1 WHERE id = $2").bind(&color).bind(workspace_id).execute(&state.pool).await?;
    sqlx::query("UPDATE looty_calendars SET color = COALESCE($1, '#5e6ad2') WHERE workspace_id = $2 AND is_default").bind(&color).bind(workspace_id).execute(&state.pool).await?;
    state.emit(workspace_id, serde_json::json!({ "type": "WORKSPACE_UPDATED" })).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct LatexPayload {
    preamble: String,
}

/// Préambule LaTeX partagé par toutes les pages de l'espace.
async fn get_latex(State(pool): State<PgPool>, user: AuthUser, Path(workspace_id): Path<Uuid>) -> ApiResult<Json<serde_json::Value>> {
    crate::access::require_member_or_guest(&pool, &user, workspace_id).await?;
    let preamble: String = sqlx::query_scalar("SELECT latex_preamble FROM workspaces WHERE id = $1").bind(workspace_id).fetch_one(&pool).await?;
    Ok(Json(serde_json::json!({ "preamble": preamble })))
}

async fn put_latex(
    State(state): State<AppState>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
    Json(p): Json<LatexPayload>,
) -> ApiResult<Json<serde_json::Value>> {
    require_ws_admin(&state.pool, &user, workspace_id).await?;
    if p.preamble.len() > 20_000 {
        return Err(ApiError::bad_request("latex_preamble_too_long"));
    }
    sqlx::query("UPDATE workspaces SET latex_preamble = $1, updated_at = NOW() WHERE id = $2").bind(&p.preamble).bind(workspace_id).execute(&state.pool).await?;
    state.emit(workspace_id, serde_json::json!({ "type": "WORKSPACE_LATEX_UPDATED", "preamble": &p.preamble })).await;
    Ok(Json(serde_json::json!({ "preamble": p.preamble })))
}

async fn delete_workspace(
    State(state): State<AppState>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    // Seul un propriétaire peut supprimer un workspace.
    if require_member(&state.pool, &user, workspace_id).await? != Role::Owner {
        return Err(ApiError::Forbidden);
    }
    forbid_personal(&state.pool, workspace_id).await?;
    // Chacun garde ses éléments personnels, dans son espace perso.
    let members: Vec<String> = sqlx::query_scalar("SELECT user_id FROM workspace_members WHERE workspace_id = $1").bind(workspace_id).fetch_all(&state.pool).await?;
    for m in members.iter().filter_map(|m| Uuid::parse_str(m).ok()) {
        crate::personal::evacuate(&state, workspace_id, m).await?;
    }
    state.emit(workspace_id, serde_json::json!({ "type": "WORKSPACE_DELETED", "workspace_id": workspace_id })).await;
    sqlx::query("DELETE FROM workspaces WHERE id = $1").bind(workspace_id).execute(&state.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_members(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    // Invité : seulement les personnes liées à ses pages partagées (auteurs, dernière
    // modification, qui a partagé), avec nom et avatar — ni e-mail ni rôle.
    if crate::access::require_member_or_guest(&pool, &user, workspace_id).await? == Role::Guest {
        let visible: Vec<Uuid> = visible_pages(&pool, &user, workspace_id, Role::Guest)
            .await?
            .into_iter()
            .filter(|(_, a)| *a != PageAccess::None)
            .map(|(id, _)| id)
            .collect();
        let people: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
            "SELECT u.id, u.name, u.avatar_url FROM users u WHERE u.id IN (
                SELECT created_by FROM pages WHERE id = ANY($1)
                UNION SELECT updated_by FROM pages WHERE id = ANY($1)
                UNION SELECT created_by FROM page_permissions WHERE page_id = ANY($1) AND user_id = $2
                UNION SELECT $2)
             ORDER BY u.name",
        )
        .bind(&visible)
        .bind(user.id)
        .fetch_all(&pool)
        .await?;
        let members: Vec<serde_json::Value> = people
            .into_iter()
            .map(|(id, name, avatar)| serde_json::json!({ "user_id": id.to_string(), "name": name, "email": "", "avatar_url": avatar, "role": if id == user.id { "guest" } else { "member" }, "joined_at": chrono::Utc::now() }))
            .collect();
        return Ok(Json(serde_json::json!({ "members": members })));
    }
    let members: Vec<WorkspaceMemberResponse> = sqlx::query_as(
        "SELECT wm.user_id, u.name, u.email, u.avatar_url, wm.role, wm.joined_at, r.id AS role_id, r.name AS role_name, r.color AS role_color, wm.group_tasks
         FROM workspace_members wm JOIN users u ON wm.user_id = u.id::varchar
         LEFT JOIN workspace_roles r ON r.workspace_id = wm.workspace_id AND r.id = COALESCE(wm.role_id, (SELECT id FROM workspace_roles x WHERE x.workspace_id = wm.workspace_id AND x.preset = wm.role))
         WHERE wm.workspace_id = $1
         ORDER BY CASE wm.role WHEN 'owner' THEN 0 WHEN 'admin' THEN 1 WHEN 'member' THEN 2 ELSE 3 END, u.name",
    )
    .bind(workspace_id)
    .fetch_all(&pool)
    .await?;
    Ok(Json(serde_json::json!({ "members": members })))
}

/// Invités de l'espace (personnes extérieures à qui des pages sont partagées) : pour les
/// voir en ligne et dans l'activité. E-mail réservé à qui peut partager.
async fn list_guests(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    require_member(&pool, &user, workspace_id).await?;
    let share = crate::access::member_perms(&pool, user.id, workspace_id).await?.is_some_and(|(_, p)| p.share || p.admin);
    let rows: Vec<(Uuid, String, String, Option<String>, i64)> = sqlx::query_as(
        "SELECT u.id, u.name, u.email, u.avatar_url, count(DISTINCT pp.page_id)
         FROM page_permissions pp JOIN pages p ON p.id = pp.page_id JOIN users u ON u.id = pp.user_id
         WHERE p.workspace_id = $1 AND pp.role NOT IN ('deny', 'blocked')
           AND NOT EXISTS (SELECT 1 FROM workspace_members m WHERE m.workspace_id = $1 AND m.user_id = u.id::varchar)
         GROUP BY u.id, u.name, u.email, u.avatar_url ORDER BY u.name",
    )
    .bind(workspace_id)
    .fetch_all(&pool)
    .await?;
    let guests: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|(id, name, email, avatar, pages)| serde_json::json!({
            "user_id": id.to_string(), "name": name, "email": if share { email } else { String::new() }, "avatar_url": avatar, "role": "guest", "pages": pages,
        }))
        .collect();
    Ok(Json(serde_json::json!({ "guests": guests })))
}

/// Personne retirée de l'espace (ou partie) : ses permissions par page disparaissent aussi,
/// sinon elle resterait invitée sur ces pages sans que personne ne l'ait voulu.
async fn drop_member_page_permissions(pool: &PgPool, workspace_id: Uuid, user_id: Uuid) -> ApiResult<()> {
    sqlx::query("DELETE FROM page_permissions pp USING pages_all p WHERE p.id = pp.page_id AND p.workspace_id = $1 AND pp.user_id = $2")
        .bind(workspace_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn owner_count(pool: &PgPool, workspace_id: Uuid) -> ApiResult<i64> {
    Ok(sqlx::query_scalar("SELECT count(*) FROM workspace_members WHERE workspace_id = $1 AND role = 'owner'")
        .bind(workspace_id)
        .fetch_one(pool)
        .await?)
}

#[derive(Deserialize)]
pub struct UpdateMemberRolePayload {
    pub role: Option<String>,
    /// Rôle de l'espace (préréglage ou créé) ; prioritaire sur `role`.
    pub role_id: Option<Uuid>,
}

async fn update_member_role(
    State(state): State<AppState>,
    user: AuthUser,
    Path((workspace_id, member_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<UpdateMemberRolePayload>,
) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    forbid_personal(pool, workspace_id).await?;
    if let Some(role_id) = payload.role_id {
        crate::roles::assign_role(&state, &user, workspace_id, member_id, role_id).await?;
        return Ok(StatusCode::NO_CONTENT);
    }
    let my_role = require_ws_admin(pool, &user, workspace_id).await?;
    let new_role = Role::parse(payload.role.as_deref().unwrap_or("")).ok_or_else(|| ApiError::bad_request("invalid_role"))?;
    let target_role = crate::access::workspace_role(pool, member_id, workspace_id)
        .await?
        .ok_or(ApiError::NotFound)?;

    // Un admin ne peut ni promouvoir en owner, ni toucher à un owner/admin.
    if my_role != Role::Owner && (new_role >= Role::Admin || target_role >= Role::Admin) {
        return Err(ApiError::Forbidden);
    }
    // On ne retire jamais le dernier propriétaire.
    if target_role == Role::Owner && new_role != Role::Owner && owner_count(pool, workspace_id).await? <= 1 {
        return Err(ApiError::Conflict("last_owner".into()));
    }

    sqlx::query(
        "UPDATE workspace_members SET role = $1, role_id = (SELECT id FROM workspace_roles WHERE workspace_id = $2 AND preset = $1)
         WHERE workspace_id = $2 AND user_id = $3",
    )
        .bind(new_role.as_str())
        .bind(workspace_id)
        .bind(member_id.to_string())
        .execute(pool)
        .await?;
    state
        .emit(
            workspace_id,
            serde_json::json!({ "type": "MEMBERS_UPDATED", "user_id": member_id, "role": new_role.as_str() }),
        )
        .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_member(
    State(state): State<AppState>,
    user: AuthUser,
    Path((workspace_id, member_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    let my_role = require_ws_admin(pool, &user, workspace_id).await?;
    let target_role = crate::access::workspace_role(pool, member_id, workspace_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if my_role != Role::Owner && target_role >= Role::Admin {
        return Err(ApiError::Forbidden);
    }
    if target_role == Role::Owner && owner_count(pool, workspace_id).await? <= 1 {
        return Err(ApiError::Conflict("last_owner".into()));
    }
    crate::personal::evacuate(&state, workspace_id, member_id).await?;
    sqlx::query("DELETE FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
        .bind(workspace_id)
        .bind(member_id.to_string())
        .execute(pool)
        .await?;
    drop_member_page_permissions(pool, workspace_id, member_id).await?;
    state
        .emit(workspace_id, serde_json::json!({ "type": "MEMBERS_UPDATED", "user_id": member_id, "removed": true }))
        .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn leave_workspace(
    State(state): State<AppState>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let role = require_member(&state.pool, &user, workspace_id).await?;
    forbid_personal(&state.pool, workspace_id).await?;
    if role == Role::Owner && owner_count(&state.pool, workspace_id).await? <= 1 {
        return Err(ApiError::Conflict("last_owner".into()));
    }
    crate::personal::evacuate(&state, workspace_id, user.id).await?;
    sqlx::query("DELETE FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
        .bind(workspace_id)
        .bind(user.id.to_string())
        .execute(&state.pool)
        .await?;
    drop_member_page_permissions(&state.pool, workspace_id, user.id).await?;
    state
        .emit(workspace_id, serde_json::json!({ "type": "MEMBERS_UPDATED", "user_id": user.id, "removed": true }))
        .await;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Invitations
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
struct InviteDto {
    id: Uuid,
    role: String,
    created_by_name: Option<String>,
    expires_at: Option<chrono::DateTime<chrono::Utc>>,
    max_uses: Option<i32>,
    uses: i32,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize)]
struct CreateInvite {
    role: Option<String>,
    role_id: Option<Uuid>,
    expires_in_days: Option<i64>,
    max_uses: Option<i32>,
}

async fn list_invites(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
) -> ApiResult<Json<Vec<InviteDto>>> {
    crate::access::require_perm(&pool, &user, workspace_id, |p| p.invite).await?;
    Ok(Json(
        sqlx::query_as(
            "SELECT i.id, i.role, u.name AS created_by_name, i.expires_at, i.max_uses, i.uses, i.created_at
             FROM workspace_invites i LEFT JOIN users u ON u.id = i.created_by
             WHERE i.workspace_id = $1 AND i.revoked_at IS NULL
               AND (i.expires_at IS NULL OR i.expires_at > NOW())
               AND (i.max_uses IS NULL OR i.uses < i.max_uses)
             ORDER BY i.created_at DESC",
        )
        .bind(workspace_id)
        .fetch_all(&pool)
        .await?,
    ))
}

async fn create_invite(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
    Json(body): Json<CreateInvite>,
) -> ApiResult<Json<serde_json::Value>> {
    let (my_role, _) = crate::access::require_perm(&pool, &user, workspace_id, |p| p.invite).await?;
    forbid_personal(&pool, workspace_id).await?;
    let (role, role_id) = match body.role_id {
        Some(id) => {
            let (preset, perms) = crate::roles::role_info(&pool, workspace_id, id).await?;
            if perms.admin && my_role != Role::Owner {
                return Err(ApiError::Forbidden);
            }
            (crate::roles::base_of(preset.as_deref(), &perms), Some(id))
        }
        None => (Role::parse(body.role.as_deref().unwrap_or("member")).ok_or_else(|| ApiError::bad_request("invalid_role"))?, None),
    };
    if role == Role::Owner || (role == Role::Admin && my_role != Role::Owner) {
        return Err(ApiError::Forbidden);
    }
    let days = body.expires_in_days.unwrap_or(7).clamp(0, 365);
    let expires = (days > 0).then(|| chrono::Utc::now() + chrono::Duration::days(days));
    let max_uses = body.max_uses.filter(|m| *m > 0);

    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO workspace_invites (workspace_id, token_hash, role, created_by, expires_at, max_uses, role_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(workspace_id)
    .bind(hash_token(&token))
    .bind(role.as_str())
    .bind(user.id)
    .bind(expires)
    .bind(max_uses)
    .bind(role_id)
    .fetch_one(&pool)
    .await?;
    // Le jeton brut n'est renvoyé qu'une seule fois.
    Ok(Json(serde_json::json!({ "id": id, "token": token, "role": role.as_str(), "expires_at": expires })))
}

async fn revoke_invite(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path((workspace_id, invite_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    crate::access::require_perm(&pool, &user, workspace_id, |p| p.invite).await?;
    sqlx::query("UPDATE workspace_invites SET revoked_at = NOW() WHERE id = $1 AND workspace_id = $2")
        .bind(invite_id)
        .bind(workspace_id)
        .execute(&pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(sqlx::FromRow)]
struct ValidInvite {
    id: Uuid,
    workspace_id: Uuid,
    workspace_name: String,
    role: String,
    member_count: i64,
    #[sqlx(default)]
    role_id: Option<Uuid>,
}

async fn find_invite(pool: &PgPool, token: &str) -> ApiResult<ValidInvite> {
    sqlx::query_as(
        "SELECT i.id, i.workspace_id, w.name AS workspace_name, i.role, i.role_id,
                (SELECT count(*) FROM workspace_members m WHERE m.workspace_id = w.id) AS member_count
         FROM workspace_invites i JOIN workspaces w ON w.id = i.workspace_id
         WHERE i.token_hash = $1 AND i.revoked_at IS NULL
           AND (i.expires_at IS NULL OR i.expires_at > NOW())
           AND (i.max_uses IS NULL OR i.uses < i.max_uses)",
    )
    .bind(hash_token(token))
    .fetch_optional(pool)
    .await?
    .ok_or(ApiError::NotFound)
}

async fn preview_invite(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(token): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let inv = find_invite(&pool, &token).await?;
    let already = crate::access::workspace_role(&pool, user.id, inv.workspace_id).await?.is_some();
    Ok(Json(serde_json::json!({
        "workspace_id": inv.workspace_id,
        "workspace_name": inv.workspace_name,
        "role": inv.role,
        "member_count": inv.member_count,
        "already_member": already,
    })))
}

async fn accept_invite(
    State(state): State<AppState>,
    user: AuthUser,
    Path(token): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let inv = find_invite(&state.pool, &token).await?;
    let mut tx = state.pool.begin().await?;
    let inserted = sqlx::query(
        "INSERT INTO workspace_members (workspace_id, user_id, role, role_id) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
    )
    .bind(inv.workspace_id)
    .bind(user.id.to_string())
    .bind(&inv.role)
    .bind(inv.role_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if inserted > 0 {
        sqlx::query("UPDATE workspace_invites SET uses = uses + 1 WHERE id = $1")
            .bind(inv.id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    if inserted > 0 {
        state
            .emit(inv.workspace_id, serde_json::json!({ "type": "MEMBERS_UPDATED", "user_id": user.id }))
            .await;
    }
    Ok(Json(serde_json::json!({ "workspace_id": inv.workspace_id })))
}

// ---------------------------------------------------------------------------
// Mes tâches & recherche
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
pub struct MyTaskResponse {
    pub id: Uuid,
    pub title: String,
    pub due_date: Option<chrono::DateTime<chrono::Utc>>,
    pub priority: i32,
    pub is_completed: bool,
    pub board_id: Uuid,
    pub board_name: String,
    pub column_name: String,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    /// Validation individuelle : chaque assigné valide sa part.
    pub is_per_person: bool,
    pub assigned_to_me: bool,
    /// Ma part est faite (tâche individuelle que j'ai validée), d'autres n'ont pas fini.
    pub done_by_me: bool,
    /// Attend une autre tâche encore ouverte (GLOSSARY : dépendance).
    pub is_blocked: bool,
    pub assignees: Vec<String>,
    /// Étiquettes du tableau posées sur la tâche : [{ id, name, color }].
    pub labels: serde_json::Value,
}

#[derive(Deserialize)]
struct MyTasksQuery {
    /// `mine` (défaut) : ce qu'il me reste à faire ; `all` : tout ce qui est en cours dans l'espace.
    scope: Option<String>,
}

async fn get_my_tasks(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
    Query(q): Query<MyTasksQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    require_member(&pool, &user, workspace_id).await?;
    if !can_see_boards(&pool, &user, workspace_id).await? {
        return Ok(Json(serde_json::json!({ "tasks": [] })));
    }
    let all = q.scope.as_deref() == Some("all");
    let tasks: Vec<MyTaskResponse> = sqlx::query_as(
        "SELECT * FROM (
            SELECT t.id, t.title, t.due_date, t.priority, t.is_completed, b.id AS board_id, b.name AS board_name,
                c.name AS column_name, t.updated_at, COALESCE(t.is_per_person, FALSE) AS is_per_person,
                EXISTS(SELECT 1 FROM task_assignees ta WHERE ta.task_id = t.id AND ta.user_id = $1) AS assigned_to_me,
                EXISTS(SELECT 1 FROM task_validations v WHERE v.task_id = t.id AND v.user_id = $1) AS done_by_me,
                EXISTS(SELECT 1 FROM live_task_dependencies d JOIN tasks o ON o.id = d.blocker_id WHERE d.task_id = t.id AND NOT o.is_completed) AS is_blocked,
                ARRAY(SELECT ta.user_id FROM task_assignees ta WHERE ta.task_id = t.id ORDER BY ta.user_id) AS assignees,
                COALESCE((SELECT json_agg(json_build_object('id', l.id, 'name', l.name, 'color', l.color) ORDER BY l.name)
                          FROM task_labels tl JOIN labels l ON l.id = tl.label_id WHERE tl.task_id = t.id), '[]'::json) AS labels
            FROM tasks t
            JOIN board_columns c ON c.id = t.column_id
            JOIN boards b ON b.id = c.board_id
            WHERE b.workspace_id = $2 AND (t.private_to IS NULL OR t.private_to::text = $1) AND (t.is_completed = false
                -- Validation collective terminée par les autres : reste à faire pour qui n'y participe pas.
                OR (COALESCE(t.is_per_person, FALSE)
                    AND NOT COALESCE((SELECT m.group_tasks FROM workspace_members m WHERE m.workspace_id = $2 AND m.user_id = $1), TRUE)
                    AND EXISTS(SELECT 1 FROM task_assignees ta WHERE ta.task_id = t.id AND ta.user_id = $1)
                    AND NOT EXISTS(SELECT 1 FROM task_validations v WHERE v.task_id = t.id AND v.user_id = $1)))
         ) x
         WHERE $3 OR (x.assigned_to_me AND NOT x.done_by_me)
         ORDER BY x.due_date ASC NULLS LAST, x.priority = 0, x.priority ASC
         LIMIT 1000",
    )
    .bind(user.id.to_string())
    .bind(workspace_id)
    .bind(all)
    .fetch_all(&pool)
    .await?;
    Ok(Json(serde_json::json!({ "tasks": tasks })))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct SearchResult {
    pub id: Uuid,
    pub title: String,
    pub r#type: String,
    pub icon: Option<String>,
    pub snippet: Option<String>,
    /// Tableau d'une tâche, page parente, calendrier d'un événement.
    pub parent_id: Option<Uuid>,
    /// Début d'un événement.
    pub date: Option<chrono::DateTime<chrono::Utc>>,
    /// Dossier d'un fichier du Drive.
    pub folder: Option<String>,
    /// Mot-clé de l'élément qui correspond à la recherche.
    #[sqlx(default)]
    pub keyword: Option<String>,
    /// Chemin affichable : titres des pages parentes, tableau d'une tâche, calendrier d'un événement.
    #[sqlx(default)]
    pub path: Vec<String>,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
}

/// Motif LIKE sans majuscules ni accents, à comparer à `looty_fold(colonne)` ;
/// métacaractères (`%`, `_`, `\`) échappés.
fn like_pattern(q: &str) -> String {
    format!("%{}%", escape_like(&crate::classes::fold(q)))
}

fn escape_like(folded: &str) -> String {
    folded.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// Terme de recherche → (motif LIKE, mots-clés seulement). `#partiel` ne cherche que les
/// éléments qui ont exactement ce mot-clé (sans casse ni accents) ; sinon titres, contenus
/// et mots-clés qui contiennent le terme.
fn search_terms(q: &str) -> (String, bool) {
    let q: String = q.chars().take(200).collect();
    match q.strip_prefix('#').map(|k| k.split_whitespace().collect::<Vec<_>>().join(" ")) {
        Some(k) if !k.is_empty() => (escape_like(&crate::classes::fold(&k)), true),
        _ => (like_pattern(&q), false),
    }
}

/// Complète `path` : titres des pages parentes (pages, entraînements, projets d'une page), nom du
/// tableau d'une tâche, nom du calendrier d'un événement. Les parents que la personne ne voit pas
/// sont omis, avec ce qui les surmonte.
pub async fn fill_paths(pool: &PgPool, workspace_id: Uuid, visible: &std::collections::HashMap<Uuid, PageAccess>, results: &mut [SearchResult]) -> ApiResult<()> {
    use std::collections::HashMap;
    if results.iter().any(|r| matches!(r.r#type.as_str(), "page" | "study" | "project")) {
        let rows: Vec<(Uuid, Option<Uuid>, String)> = sqlx::query_as("SELECT id, parent_id, title FROM pages WHERE workspace_id = $1").bind(workspace_id).fetch_all(pool).await?;
        let pages: HashMap<Uuid, (Option<Uuid>, String)> = rows.into_iter().map(|(id, parent, title)| (id, (parent, title))).collect();
        for r in results.iter_mut() {
            let start = match r.r#type.as_str() {
                "page" => pages.get(&r.id).and_then(|p| p.0),
                "study" => r.parent_id,
                // Le projet d'une page : le chemin est celui de cette page.
                "project" => r.parent_id.and_then(|pg| pages.get(&pg).and_then(|p| p.0)),
                _ => continue,
            };
            let mut chain = Vec::new();
            let mut cur = start;
            while let Some(id) = cur {
                if chain.len() >= 12 || !visible.get(&id).is_some_and(|a| *a != PageAccess::None) {
                    break;
                }
                let Some((parent, title)) = pages.get(&id) else { break };
                chain.push(title.clone());
                cur = *parent;
            }
            chain.reverse();
            r.path = chain;
        }
    }
    let boards: Vec<Uuid> = results.iter().filter(|r| r.r#type == "task").filter_map(|r| r.parent_id).collect();
    if !boards.is_empty() {
        let names: HashMap<Uuid, String> = sqlx::query_as::<_, (Uuid, String)>("SELECT id, name FROM boards WHERE id = ANY($1)").bind(&boards).fetch_all(pool).await?.into_iter().collect();
        for r in results.iter_mut().filter(|r| r.r#type == "task") {
            r.path = r.parent_id.and_then(|b| names.get(&b)).cloned().into_iter().collect();
        }
    }
    let cals: Vec<Uuid> = results.iter().filter(|r| r.r#type == "event").filter_map(|r| r.parent_id).collect();
    if !cals.is_empty() {
        let names: HashMap<Uuid, String> = sqlx::query_as::<_, (Uuid, String)>("SELECT id, name FROM looty_calendars WHERE id = ANY($1)").bind(&cals).fetch_all(pool).await?.into_iter().collect();
        for r in results.iter_mut().filter(|r| r.r#type == "event") {
            r.path = r.parent_id.and_then(|c| names.get(&c)).cloned().into_iter().collect();
        }
    }
    Ok(())
}

async fn search_workspace(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
    Query(params): Query<SearchQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({ "results": search(&pool, &user, workspace_id, params.q.as_deref().unwrap_or_default(), true).await? })))
}

/// Recherche dans un espace avec les droits de la personne. `own` : ses éléments personnels compris
/// (un jeton MCP ne les voit que si la case a été cochée, ADR 0027).
pub(crate) async fn search(pool: &PgPool, user: &AuthUser, workspace_id: Uuid, q: &str, own: bool) -> ApiResult<Vec<SearchResult>> {
    // Invité : la recherche couvre ses pages partagées seulement (les autres domaines exigent un droit d'espace).
    let role = crate::access::require_member_or_guest(pool, user, workspace_id).await?;
    let q = q.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    // Propriétaire des éléments personnels montrés : l'identifiant nul n'est celui de personne.
    let mine = if own { user.id } else { Uuid::nil() };
    // $2 : motif ; $3 : mots-clés seulement. Ordre : titre, puis mot-clé, puis contenu.
    let (pattern, kw_only) = search_terms(q);
    let perms = crate::access::member_perms(pool, user.id, workspace_id).await?.map(|(_, p)| p);
    let level_of = |f: fn(&crate::access::Perms) -> u8| perms.as_ref().map(f).unwrap_or(crate::access::level::NONE);

    let mut visible = visible_pages(pool, user, workspace_id, role).await?;
    if !own {
        let private: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM pages WHERE workspace_id = $1 AND private_to IS NOT NULL").bind(workspace_id).fetch_all(pool).await?;
        visible.retain(|id, _| !private.contains(id));
    }
    let page_visible = |id: &Uuid| visible.get(id).is_some_and(|a| *a != PageAccess::None);
    // Le contenu HTML est nettoyé des balises pour l'extrait.
    let pages: Vec<SearchResult> = sqlx::query_as(
        "SELECT id, title, 'page' AS type, icon,
                substring(regexp_replace(coalesce(content, ''), '<[^>]*>', ' ', 'g') from 1 for 160) AS snippet,
                parent_id, NULL::timestamptz AS date, NULL::text AS folder, looty_keyword(keywords, $2) AS keyword
         FROM pages
         WHERE workspace_id = $1 AND ((NOT $3 AND (looty_fold(title) LIKE $2 OR looty_fold(content) LIKE $2 OR looty_fold(canvas_text) LIKE $2 OR looty_fold(slides_text) LIKE $2))
                                      OR looty_keyword(keywords, $2) IS NOT NULL)
           AND id = ANY($4)
         ORDER BY (NOT $3 AND looty_fold(title) LIKE $2) DESC, (looty_keyword(keywords, $2) IS NOT NULL) DESC, updated_at DESC
         LIMIT 40",
    )
    .bind(workspace_id)
    .bind(&pattern)
    .bind(kw_only)
    .bind(visible.iter().filter(|(_, a)| **a != PageAccess::None).map(|(id, _)| *id).collect::<Vec<Uuid>>())
    .fetch_all(pool)
    .await?;
    let mut results: Vec<SearchResult> = pages.into_iter().filter(|p| page_visible(&p.id)).take(20).collect();

    if level_of(|p| p.boards) > crate::access::level::NONE {
        let boards: Vec<SearchResult> = sqlx::query_as(
            "SELECT id, name AS title, 'board' AS type, NULL::varchar AS icon, NULL::text AS snippet,
                    NULL::uuid AS parent_id, NULL::timestamptz AS date, NULL::text AS folder, looty_keyword(keywords, $2) AS keyword
             FROM boards
             WHERE workspace_id = $1 AND ((NOT $3 AND looty_fold(name) LIKE $2) OR looty_keyword(keywords, $2) IS NOT NULL)
               AND (private_to IS NULL OR private_to = $4)
             ORDER BY (NOT $3 AND looty_fold(name) LIKE $2) DESC, name
             LIMIT 10",
        )
        .bind(workspace_id)
        .bind(&pattern)
        .bind(kw_only)
        .bind(mine)
        .fetch_all(pool)
        .await?;
        results.extend(boards);

        let tasks: Vec<SearchResult> = sqlx::query_as(
            "SELECT t.id, t.title, 'task' AS type, NULL::varchar AS icon,
                    substring(regexp_replace(coalesce(t.description, ''), '<[^>]*>', ' ', 'g') from 1 for 160) AS snippet,
                    b.id AS parent_id, NULL::timestamptz AS date, NULL::text AS folder, looty_keyword(t.keywords, $2) AS keyword
             FROM tasks t JOIN board_columns c ON c.id = t.column_id JOIN boards b ON b.id = c.board_id
             WHERE b.workspace_id = $1 AND ((NOT $3 AND (looty_fold(t.title) LIKE $2 OR looty_fold(t.description) LIKE $2))
                                            OR looty_keyword(t.keywords, $2) IS NOT NULL)
               AND (t.private_to IS NULL OR t.private_to = $4)
             ORDER BY (NOT $3 AND looty_fold(t.title) LIKE $2) DESC, (looty_keyword(t.keywords, $2) IS NOT NULL) DESC, t.updated_at DESC
             LIMIT 20",
        )
        .bind(workspace_id)
        .bind(&pattern)
        .bind(kw_only)
        .bind(mine)
        .fetch_all(pool)
        .await?;
        results.extend(tasks);
    }

    // Projets : ceux portés par une page suivent l'accès à la page (parent_id), les autres
    // le droit de lire les documents.
    let projects: Vec<SearchResult> = sqlx::query_as(
        "SELECT p.id, COALESCE(NULLIF(pg.title, ''), p.name) AS title, 'project' AS type, pg.icon, p.kind::text AS snippet,
                pg.id AS parent_id, NULL::timestamptz AS date, NULL::text AS folder, looty_keyword(p.keywords, $2) AS keyword
         FROM projects p LEFT JOIN pages_all pg ON pg.project_id = p.id
         WHERE p.workspace_id = $1 AND pg.deleted_at IS NULL
           AND ((NOT $3 AND looty_fold(p.name) LIKE $2) OR looty_keyword(p.keywords, $2) IS NOT NULL)
           AND (p.private_to IS NULL OR p.private_to = $4)
         ORDER BY (NOT $3 AND looty_fold(p.name) LIKE $2) DESC, p.updated_at DESC
         LIMIT 20",
    )
    .bind(workspace_id)
    .bind(&pattern)
    .bind(kw_only)
    .bind(mine)
    .fetch_all(pool)
    .await?;
    let read_docs = level_of(|p| p.docs) >= crate::access::level::READ;
    results.extend(
        projects
            .into_iter()
            .filter(|p| match p.parent_id {
                Some(page) => page_visible(&page),
                None => read_docs,
            })
            .take(10),
    );

    // Événements de l'espace (si le rôle donne accès à l'agenda), puis ceux des calendriers
    // intégrés de l'espace ou du membre : une série n'y apparaît qu'une fois, à sa prochaine
    // occurrence (sinon la dernière passée). Ces derniers n'ont pas de mots-clés.
    let ws_calendar = level_of(|p| p.calendar) >= crate::access::level::READ;
    if ws_calendar {
        let events: Vec<SearchResult> = sqlx::query_as(
            "SELECT e.id, e.summary AS title, 'event' AS type, NULL::varchar AS icon, NULL::text AS snippet,
                    e.calendar_id AS parent_id, e.starts_at AS date, NULL::text AS folder, looty_keyword(e.keywords, $2) AS keyword
             FROM workspace_events e
             WHERE e.workspace_id = $1 AND ((NOT $3 AND looty_fold(e.summary) LIKE $2) OR looty_keyword(e.keywords, $2) IS NOT NULL)
               -- Sans le calendrier du tableau personnel d'autrui.
               AND NOT EXISTS (SELECT 1 FROM looty_calendars lc JOIN boards b ON b.id = lc.board_id
                               WHERE lc.id = e.calendar_id AND b.private_to IS NOT NULL AND b.private_to <> $4)
             ORDER BY (NOT $3 AND looty_fold(e.summary) LIKE $2) DESC, (e.starts_at >= NOW() OR e.recurring) DESC, e.starts_at DESC
             LIMIT 10",
        )
        .bind(workspace_id)
        .bind(&pattern)
        .bind(kw_only)
        .bind(mine)
        .fetch_all(pool)
        .await?;
        results.extend(events);
    }
    if !kw_only {
        let subscribed: Vec<SearchResult> = sqlx::query_as(
            "SELECT id, title, type, icon, snippet, parent_id, date, folder, NULL::text AS keyword FROM (
                SELECT DISTINCT ON (e.calendar_id, e.uid)
                       e.id, e.summary AS title, 'calendar_event' AS type, NULL::varchar AS icon, e.location AS snippet,
                       e.calendar_id AS parent_id, e.starts_at AS date, NULL::text AS folder, (e.ends_at < NOW()) AS past
                FROM calendar_events e JOIN calendars c ON c.id = e.calendar_id
                WHERE c.enabled AND ((c.workspace_id = $1 AND $4) OR c.user_id = $3)
                  AND (looty_fold(e.summary) LIKE $2 OR looty_fold(e.location) LIKE $2 OR looty_fold(e.description) LIKE $2)
                ORDER BY e.calendar_id, e.uid, (e.ends_at < NOW()),
                         CASE WHEN e.ends_at < NOW() THEN -extract(epoch FROM e.starts_at) ELSE extract(epoch FROM e.starts_at) END
             ) s
             ORDER BY past, abs(extract(epoch FROM date - NOW()))
             LIMIT 10",
        )
        .bind(workspace_id)
        .bind(&pattern)
        .bind(mine)
        .bind(ws_calendar)
        .fetch_all(pool)
        .await?;
        results.extend(subscribed);
    }

    // Entraînements : même droit que pour les ouvrir (lire les documents) ; un entraînement
    // personnel n'apparaît qu'à son propriétaire. Pas de mots-clés : rien pour `#mot`.
    if read_docs && !kw_only {
        let sets: Vec<SearchResult> = sqlx::query_as(
            "SELECT id, title, 'study' AS type, NULL::varchar AS icon, kind AS snippet,
                    parent_id, NULL::timestamptz AS date, NULL::text AS folder, NULL::text AS keyword
             FROM study_sets
             WHERE workspace_id = $1 AND deleted_at IS NULL AND looty_fold(title) LIKE $2 AND (private_to IS NULL OR private_to = $3)
             ORDER BY updated_at DESC
             LIMIT 10",
        )
        .bind(workspace_id)
        .bind(&pattern)
        .bind(mine)
        .fetch_all(pool)
        .await?;
        results.extend(sets);
    }

    // Fichiers et dossiers du Drive (même droit que pour le parcourir : lire les documents).
    if read_docs {
        let files: Vec<SearchResult> = sqlx::query_as(
            "SELECT id, name AS title, CASE WHEN is_dir THEN 'folder' ELSE 'file' END AS type, NULL::varchar AS icon,
                    NULLIF(folder, '') AS snippet, NULL::uuid AS parent_id, NULL::timestamptz AS date, folder::text AS folder,
                    looty_keyword(keywords, $2) AS keyword
             FROM drive_files
             WHERE workspace_id = $1 AND ((NOT $3 AND looty_fold(name) LIKE $2) OR looty_keyword(keywords, $2) IS NOT NULL)
               AND (expires_at IS NULL OR expires_at > NOW()) AND (private_to IS NULL OR private_to = $4)
             ORDER BY (NOT $3 AND looty_fold(name) LIKE $2) DESC, is_dir DESC, created_at DESC
             LIMIT 10",
        )
        .bind(workspace_id)
        .bind(&pattern)
        .bind(kw_only)
        .bind(mine)
        .fetch_all(pool)
        .await?;
        results.extend(files);

        // Contenu des fichiers dont le texte a été extrait (mots entiers ou débuts de mot) : mêmes règles d'accès
        // que ci-dessus (fichier non expiré, non privé à un autre) ; l'extrait est tiré du texte lui-même.
        let words: Vec<String> = crate::classes::fold(q).split(|c: char| !(c.is_alphabetic() || c.is_ascii_digit())).filter(|w| !w.is_empty()).take(6).map(String::from).collect();
        if !kw_only && !words.is_empty() {
            let tsquery = words.iter().map(|w| format!("'{w}':*")).collect::<Vec<_>>().join(" & ");
            let hits: Vec<SearchResult> = sqlx::query_as(
                "SELECT f.id, f.name AS title, 'file' AS type, NULL::varchar AS icon,
                        '… ' || substring(t.search_text from greatest(position($3 in t.search_text) - 50, 1) for 160) || ' …' AS snippet,
                        NULL::uuid AS parent_id, NULL::timestamptz AS date, f.folder::text AS folder, NULL::text AS keyword
                 FROM drive_file_text t JOIN drive_files f ON f.id = t.file_id
                 WHERE f.workspace_id = $1 AND NOT f.is_dir AND t.search_tsv @@ to_tsquery('simple', $2)
                   AND (f.expires_at IS NULL OR f.expires_at > NOW()) AND (f.private_to IS NULL OR f.private_to = $4)
                   AND NOT (f.id = ANY($5))
                 ORDER BY f.created_at DESC
                 LIMIT 10",
            )
            .bind(workspace_id)
            .bind(&tsquery)
            .bind(&words[0])
            .bind(mine)
            .bind(results.iter().map(|r| r.id).collect::<Vec<_>>())
            .fetch_all(pool)
            .await?;
            results.extend(hits);
        }
    }
    fill_paths(pool, workspace_id, &visible, &mut results).await?;
    Ok(results)
}

// ---------------------------------------------------------------------------
// Vue d'ensemble (page d'accueil)
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
struct BoardStats {
    id: Uuid,
    name: String,
    total: i64,
    done: i64,
    overdue: i64,
    due_soon: i64,
    updated_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Serialize, sqlx::FromRow)]
struct ActivityItem {
    id: Uuid,
    task_id: Uuid,
    task_title: String,
    board_id: Uuid,
    board_name: String,
    user_id: Uuid,
    user_name: Option<String>,
    activity_type: String,
    new_value: Option<serde_json::Value>,
    created_at: chrono::DateTime<chrono::Utc>,
    /// Client MCP qui a agi pour la personne.
    via: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct MyCounts {
    open: i64,
    overdue: i64,
    due_week: i64,
    completed_week: i64,
}

async fn get_overview(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    let role = require_member(&pool, &user, workspace_id).await?;
    let see_boards = can_see_boards(&pool, &user, workspace_id).await?;
    let boards: Vec<BoardStats> = sqlx::query_as(
        "SELECT b.id, b.name,
            count(t.id) FILTER (WHERE t.parent_id IS NULL) AS total,
            count(t.id) FILTER (WHERE t.parent_id IS NULL AND t.is_completed) AS done,
            count(t.id) FILTER (WHERE t.parent_id IS NULL AND NOT t.is_completed AND t.due_date < NOW()) AS overdue,
            count(t.id) FILTER (WHERE t.parent_id IS NULL AND NOT t.is_completed AND t.due_date BETWEEN NOW() AND NOW() + INTERVAL '7 days') AS due_soon,
            max(t.updated_at) AS updated_at
         FROM boards b
         LEFT JOIN board_columns c ON c.board_id = b.id
         LEFT JOIN tasks t ON t.column_id = c.id AND (t.private_to IS NULL OR t.private_to = $2)
         WHERE b.workspace_id = $1 AND (b.private_to IS NULL OR b.private_to = $2)
         GROUP BY b.id ORDER BY max(t.updated_at) DESC NULLS LAST, b.created_at",
    )
    .bind(workspace_id)
    .bind(user.id)
    .fetch_all(&pool)
    .await?;

    let me = user.id.to_string();
    let counts: MyCounts = sqlx::query_as(
        "SELECT
            count(*) FILTER (WHERE NOT t.done) AS open,
            count(*) FILTER (WHERE NOT t.done AND t.due_date < NOW()) AS overdue,
            count(*) FILTER (WHERE NOT t.done AND t.due_date BETWEEN NOW() AND NOW() + INTERVAL '7 days') AS due_week,
            count(*) FILTER (WHERE t.completed_at > NOW() - INTERVAL '7 days') AS completed_week
         FROM (
            -- « Fait » pour moi : tâche terminée, ou ma part validée (tâche individuelle, ou parente validée pour moi).
            SELECT t.*, (t.is_completed OR EXISTS(SELECT 1 FROM task_validations v WHERE v.task_id = t.id AND v.user_id = $2)) AS done
            FROM tasks t
         ) t
         JOIN task_assignees ta ON ta.task_id = t.id AND ta.user_id = $2
         JOIN board_columns c ON c.id = t.column_id JOIN boards b ON b.id = c.board_id
         WHERE b.workspace_id = $1",
    )
    .bind(workspace_id)
    .bind(&me)
    .fetch_one(&pool)
    .await?;

    let activity: Vec<ActivityItem> = sqlx::query_as(
        "SELECT a.id, a.task_id, t.title AS task_title, b.id AS board_id, b.name AS board_name,
                a.user_id, u.name AS user_name, a.activity_type, a.new_value, a.created_at, a.via
         FROM task_activities a
         JOIN tasks t ON t.id = a.task_id
         JOIN board_columns c ON c.id = t.column_id JOIN boards b ON b.id = c.board_id
         LEFT JOIN users u ON u.id = a.user_id
         WHERE b.workspace_id = $1 AND a.activity_type IN ('create', 'move_column', 'toggle_validation', 'add_assignee', 'update_title')
           AND (t.private_to IS NULL OR t.private_to = $2)
         ORDER BY a.created_at DESC LIMIT 25",
    )
    .bind(workspace_id)
    .bind(user.id)
    .fetch_all(&pool)
    .await?;

    let visible = visible_pages(&pool, &user, workspace_id, role).await?;
    let week_ago = chrono::Utc::now() - chrono::Duration::days(7);
    let recent_pages: Vec<(Uuid, chrono::DateTime<chrono::Utc>)> =
        sqlx::query_as("SELECT id, updated_at FROM pages WHERE workspace_id = $1 AND updated_at > $2")
            .bind(workspace_id)
            .bind(week_ago)
            .fetch_all(&pool)
            .await?;
    let (boards, activity) = if see_boards { (boards, activity) } else { (Vec::new(), Vec::new()) };
    let docs_updated_week = recent_pages
        .iter()
        .filter(|(id, _)| visible.get(id).is_some_and(|a| *a != PageAccess::None))
        .count();

    Ok(Json(serde_json::json!({
        "boards": boards,
        "my": counts,
        "activity": activity,
        "docs_updated_week": docs_updated_week,
    })))
}

/// Le rôle donne accès aux tableaux (un rôle « documents seulement » n'y voit rien).
async fn can_see_boards(pool: &PgPool, user: &AuthUser, workspace_id: Uuid) -> ApiResult<bool> {
    Ok(crate::access::member_perms(pool, user.id, workspace_id)
        .await?
        .is_some_and(|(_, p)| p.boards > crate::access::level::NONE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_pattern_ignores_case_and_accents() {
        assert_eq!(like_pattern("Algèbre"), "%algebre%");
        assert_eq!(like_pattern("RÉUNION"), "%reunion%");
        assert_eq!(like_pattern("50%_a\\b"), "%50\\%\\_a\\\\b%");
    }

    #[sqlx::test]
    async fn search_paths_show_visible_parent_titles_and_the_board(pool: PgPool) {
        use std::collections::HashMap;
        let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('W') RETURNING id").fetch_one(&pool).await.unwrap();
        let uid: Uuid = sqlx::query_scalar("INSERT INTO users (email, name) VALUES ('a@example.org', 'a') RETURNING id").fetch_one(&pool).await.unwrap();
        let mut ids = vec![];
        let mut parent: Option<Uuid> = None;
        for title in ["Cours", "Algèbre", "Fiche"] {
            let id: Uuid = sqlx::query_scalar("INSERT INTO pages (workspace_id, title, parent_id, created_by) VALUES ($1, $2, $3, $4) RETURNING id").bind(ws).bind(title).bind(parent).bind(uid).fetch_one(&pool).await.unwrap();
            ids.push(id);
            parent = Some(id);
        }
        let board: Uuid = sqlx::query_scalar("INSERT INTO boards (workspace_id, name) VALUES ($1, 'Sprint') RETURNING id").bind(ws).fetch_one(&pool).await.unwrap();
        let hit = |id: Uuid, kind: &str, parent_id: Option<Uuid>| SearchResult { id, title: String::new(), r#type: kind.into(), icon: None, snippet: None, parent_id, date: None, folder: None, keyword: None, path: vec![] };
        let mut visible: HashMap<Uuid, PageAccess> = ids.iter().map(|i| (*i, PageAccess::Write)).collect();
        let task = Uuid::new_v4();
        let mut results = vec![hit(ids[2], "page", Some(ids[1])), hit(Uuid::new_v4(), "study", Some(ids[1])), hit(task, "task", Some(board))];
        fill_paths(&pool, ws, &visible, &mut results).await.unwrap();
        assert_eq!(results[0].path, vec!["Cours", "Algèbre"]);
        assert_eq!(results[1].path, vec!["Cours", "Algèbre"]);
        assert_eq!(results[2].path, vec!["Sprint"]);
        // Un parent invisible coupe le chemin : on n'en révèle pas le titre.
        visible.insert(ids[1], PageAccess::None);
        let mut results = vec![hit(ids[2], "page", Some(ids[1]))];
        fill_paths(&pool, ws, &visible, &mut results).await.unwrap();
        assert!(results[0].path.is_empty());
    }

    #[sqlx::test]
    async fn a_creator_edits_at_once_and_a_newcomer_gets_the_welcome_card(pool: PgPool) {
        let mut users = vec![];
        for name in ["a", "b"] {
            let id: Uuid = sqlx::query_scalar("INSERT INTO users (email, name) VALUES ($1, $1) RETURNING id").bind(name).fetch_one(&pool).await.unwrap();
            users.push(id);
        }
        let as_user = |id: Uuid| AuthUser { id, is_super_admin: false };
        let Json(v) = create_workspace(State(pool.clone()), as_user(users[0]), Json(NamePayload { name: "W".into() })).await.unwrap();
        let ws: Uuid = serde_json::from_value(v["workspace"]["id"].clone()).unwrap();
        sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'member')").bind(ws).bind(users[1].to_string()).execute(&pool).await.unwrap();
        let own = personal_space(State(pool.clone()), as_user(users[0])).await.unwrap().0;
        let mine: Uuid = serde_json::from_value(own["id"].clone()).unwrap();
        for (ws, user, expected) in [(ws, users[0], creator_prefs()), (ws, users[1], serde_json::json!({ "welcome": true })), (mine, users[0], creator_prefs())] {
            let prefs: serde_json::Value = sqlx::query_scalar("SELECT prefs FROM workspace_members WHERE workspace_id = $1 AND user_id = $2").bind(ws).bind(user.to_string()).fetch_one(&pool).await.unwrap();
            assert_eq!(prefs, expected);
        }
    }

    #[sqlx::test]
    async fn search_finds_words_inside_extracted_file_text_within_drive_access(pool: PgPool) {
        let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('W') RETURNING id").fetch_one(&pool).await.unwrap();
        let mut users = vec![];
        for name in ["a", "b"] {
            let id: Uuid = sqlx::query_scalar("INSERT INTO users (email, name) VALUES ($1, $2) RETURNING id").bind(format!("{name}@example.org")).bind(name).fetch_one(&pool).await.unwrap();
            sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'owner')").bind(ws).bind(id.to_string()).execute(&pool).await.unwrap();
            users.push(AuthUser { id, is_super_admin: false });
        }
        for (name, private, text) in [("cours.pdf", None, "Le théorème de Pythagore"), ("secret.pdf", Some(users[0].id), "pythagore en cachette")] {
            let id: Uuid = sqlx::query_scalar("INSERT INTO drive_files (workspace_id, folder, name, mime, size, uploaded_by, private_to) VALUES ($1, '', $2, 'application/pdf', 10, $3, $4) RETURNING id")
                .bind(ws)
                .bind(name)
                .bind(users[0].id)
                .bind(private)
                .fetch_one(&pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO drive_file_text (file_id, pages, outline, chars, search_text, search_tsv) VALUES ($1, $2, '[]', 10, $3, looty_safe_tsv($3))").bind(id).bind(serde_json::json!([text])).bind(crate::classes::fold(text)).execute(&pool).await.unwrap();
        }
        let find = |user: &AuthUser, q: &str| {
            let (pool, user, q) = (pool.clone(), AuthUser { id: user.id, is_super_admin: false }, q.to_string());
            async move {
                let Json(v) = search_workspace(State(pool), user, Path(ws), Query(SearchQuery { q: Some(q) })).await.unwrap();
                v["results"].as_array().unwrap().clone()
            }
        };
        let mine = find(&users[0], "pythagor").await;
        assert_eq!(mine.len(), 2);
        let theirs = find(&users[1], "THEOREME pyth").await;
        assert_eq!(theirs.len(), 1, "{theirs:?}");
        assert_eq!(theirs[0]["title"], "cours.pdf");
        assert!(theirs[0]["snippet"].as_str().unwrap().contains("pythagore"));
        assert_eq!(find(&users[1], "cachette").await.len(), 0);
        // Jetons étranges : jamais une erreur ; sans mot exploitable la branche contenu est sautée.
        for q in ["½", "²", "&", "|", "!", "'", "\"", "½ pyth & | ! '", "pyth:*", "(pyth)", "a<->b", "\\"] {
            let _ = find(&users[0], q).await;
        }
        assert_eq!(find(&users[0], "½ pythagor ! &").await.len(), 2);
    }

    #[test]
    fn hash_searches_keywords_only() {
        assert_eq!(search_terms("#Algèbre  linéaire"), ("algebre lineaire".into(), true));
        assert_eq!(search_terms("#"), ("%#%".into(), false));
        assert_eq!(search_terms("TP_1"), ("%tp\\_1%".into(), false));
    }

    /// `looty_fold` (SQL) et `classes::fold` (Rust) doivent plier les mêmes caractères.
    #[test]
    fn sql_fold_matches_rust_fold() {
        let sql = include_str!("../migrations/20261104120000_search_fold.sql");
        let quoted: Vec<&str> = sql.split('\'').skip(1).step_by(2).collect();
        let (from, to) = (quoted[quoted.len() - 2], quoted[quoted.len() - 1]);
        assert_eq!(from.chars().count(), to.chars().count());
        for (a, b) in from.chars().zip(to.chars()) {
            assert_eq!(crate::classes::fold(&a.to_string()), b.to_string(), "{a}");
        }
        for c in "àáâãäåçèéêëìíîïñòóôõöùúûüýÿœæ".chars() {
            assert!(from.contains(c), "{c} manque dans looty_fold");
        }
    }
}
