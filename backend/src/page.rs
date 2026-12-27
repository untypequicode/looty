use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post, put},
    Json, Router,
};
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::access::{
    require_page_read, require_page_write, visible_pages, AuthUser,
    PageAccess,
};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

#[derive(Serialize, Deserialize, FromRow, Clone)]
pub struct Page {
    pub id: Uuid,
    pub workspace_id: Uuid,
    /// Élément personnel : seule cette personne voit la page (GLOSSARY).
    #[sqlx(default)]
    #[serde(default)]
    pub private_to: Option<Uuid>,
    pub parent_id: Option<Uuid>,
    pub icon: Option<String>,
    pub title: String,
    pub content: Option<String>,
    pub created_by: Uuid,
    pub updated_by: Option<Uuid>,
    pub position: f64,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub share_token: Option<Uuid>,
    pub is_public: Option<bool>,
    /// Projet porté par la page (LaTeX, site, notebook).
    #[sqlx(default)]
    pub project_id: Option<Uuid>,
    #[sqlx(default)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_kind: Option<String>,
    /// Vue à l'ouverture : « doc » (texte), « canvas » ou « slides » (présentation, ADR 0023).
    #[sqlx(default)]
    pub default_view: String,
    /// Éléments du canevas (0 : canevas vide).
    #[sqlx(default)]
    pub canvas_count: i32,
    /// Dernière mise à jour de l'aperçu de la première diapositive (clé de cache des miniatures).
    #[sqlx(default)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slides_preview_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Présentation marquée « modèle » : proposée à tout l'espace à la création d'une présentation (#533).
    #[sqlx(default)]
    #[serde(default)]
    pub is_template: bool,
    // Champs calculés par utilisateur (absents de la table `pages`).
    #[sqlx(default)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_favorite: Option<bool>,
    #[sqlx(default)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_count: Option<i32>,
    #[sqlx(default)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_viewed_at: Option<chrono::DateTime<chrono::Utc>>,
    #[sqlx(default)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_view_count: Option<i64>,
    #[sqlx(skip)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_edit: Option<bool>,
    /// Niveau « gestion » sur la page : le dialogue de partage est ouvert à cette personne.
    #[sqlx(skip)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_manage: Option<bool>,
    /// Sous-pages permises par un partage (invités, rôles sans création de documents).
    #[sqlx(skip)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_add_child: Option<bool>,
    /// Permissions particulières sur la page (icône dans la barre latérale).
    #[sqlx(default)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_permissions: Option<bool>,
    /// Déplacement : qui gagne ou perd l'accès à la page (réponse de la mise à jour seulement).
    #[sqlx(skip)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_changes: Option<Vec<crate::access::AccessChange>>,
}

/// Version allégée pour les listes / l'arbre (sans le contenu HTML).
const PAGE_LIST_COLUMNS: &str = "p.id, p.workspace_id, p.private_to, p.parent_id, p.icon, p.title, NULL::text AS content,
    p.created_by, p.updated_by, p.position, p.created_at, p.updated_at, p.share_token, p.is_public,
    p.project_id, (SELECT kind FROM projects pr WHERE pr.id = p.project_id) AS project_kind, p.default_view, p.canvas_count, p.slides_preview_at, p.is_template,
    EXISTS(SELECT 1 FROM page_permissions pp WHERE pp.page_id = p.id) AS has_permissions";

/// Distingue un champ absent (`None`) d'un champ explicitement `null` (`Some(None)`).
fn double_option<'de, D, T>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

#[derive(Deserialize)]
pub struct CreatePage {
    /// Identifiant choisi par le client (application hors ligne) : création idempotente.
    pub id: Option<Uuid>,
    pub title: Option<String>,
    pub icon: Option<String>,
    pub parent_id: Option<Uuid>,
    pub content: Option<String>,
    /// Page qui porte un nouveau projet (LaTeX, site, notebook) créé avec elle.
    pub project: Option<NewProject>,
    /// « canvas » : la page s'ouvre sur son canevas ; « slides » : c'est une présentation ; « portal » : un portail.
    pub default_view: Option<String>,
    /// Page personnelle (GLOSSARY) : visible de son autrice seulement. Toute personne qui lit
    /// les documents peut en créer, même sous une page partagée qu'elle ne peut que lire.
    #[serde(default)]
    pub personal: bool,
    /// Modèle (GLOSSARY) : identifiant d'un modèle de l'espace, ou nom d'un modèle fourni. Le contenu,
    /// le titre et l'icône qu'il porte remplacent ce que la requête ne donne pas.
    pub template_id: Option<String>,
    /// Duplication d'une présentation : page dont on copie les diapositives (même espace, lisible par l'appelant).
    pub copy_slides_from: Option<Uuid>,
    /// Présentation construite par l'interface (modèle fourni ou modèle de l'espace) : état Yjs en base 64, nombre de diapositives, plan textuel.
    pub slides_state: Option<String>,
    pub slides_count: Option<i32>,
    pub slides_text: Option<String>,
    /// État Yjs du texte, quand le serveur l'a écrit lui-même (client MCP) : jamais lu dans une requête.
    #[serde(skip)]
    pub yjs_state: Option<Vec<u8>>,
}

#[derive(Deserialize)]
pub struct NewProject {
    pub kind: String,
    pub template: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdatePage {
    pub title: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub icon: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub parent_id: Option<Option<Uuid>>,
    pub content: Option<String>,
    pub position: Option<f64>,
    pub default_view: Option<String>,
    /// Marquer ou démarquer une présentation comme modèle de l'espace (administrateurs).
    pub is_template: Option<bool>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list_pages).post(create_page))
        .route("/slide-templates", get(list_slide_templates))
        .route("/slide-templates/{page_id}/state", get(slide_template_state))
        .route("/{page_id}", get(get_page).put(update_page).delete(delete_page))
        .route("/{page_id}/favorite", post(toggle_favorite))
        .route("/{page_id}/view", post(record_view))
        .route("/{page_id}/share", post(share_page).delete(revoke_share))
        .route("/{page_id}/permissions", get(get_page_permissions).put(set_page_permission))
        .route("/{page_id}/access-summary", get(crate::share::access_summary))
        .route("/{page_id}/access-requests", get(crate::share::list_requests))
        .route("/{page_id}/access-requests/{request_id}", post(crate::share::decide_request))
        .route("/{page_id}/mentionable", get(crate::share::mentionable))
        .route("/{page_id}/project", post(make_project))
        .route("/{page_id}/canvas-preview", put(save_canvas_preview))
        .route("/{page_id}/slides-preview", get(get_slides_preview).put(save_slides_preview))
        .route("/{page_id}/move", post(move_to_workspace))
        .route("/{page_id}/move-preview", get(move_preview))
        .merge(crate::slides_api::routes())
}

/// Routes hors workspace : contrôle d'accès pour le serveur de collaboration.
pub fn access_routes() -> Router<AppState> {
    Router::new().route("/{page_id}/access", get(page_access_check))
}

fn check_title(t: &str) -> ApiResult<String> {
    let t = t.trim();
    if t.chars().count() > 255 {
        return Err(ApiError::bad_request("title_too_long"));
    }
    Ok(t.to_string())
}

fn check_view(v: &str) -> ApiResult<String> {
    match v {
        "doc" | "canvas" | "slides" | "portal" => Ok(v.to_string()),
        _ => Err(ApiError::bad_request("invalid_value")),
    }
}

fn check_icon(icon: &str) -> ApiResult<()> {
    if icon.chars().count() > 32 {
        return Err(ApiError::bad_request("invalid_icon"));
    }
    Ok(())
}

async fn ensure_in_workspace(pool: &PgPool, page_id: Uuid, workspace_id: Uuid) -> ApiResult<()> {
    if crate::access::page_workspace(pool, page_id).await? != workspace_id {
        return Err(ApiError::NotFound);
    }
    Ok(())
}

async fn list_pages(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
) -> ApiResult<Json<Vec<Page>>> {
    crate::access::require_member_or_guest(&pool, &user, workspace_id).await?;
    let tree = crate::access::page_tree(&pool, workspace_id).await?;
    let grants = crate::access::subpage_grants_with_tree(&pool, user.id, workspace_id, Some(&tree)).await?;
    let levels = crate::access::visible_levels_with_tree(&pool, user.id, workspace_id, tree).await?;
    let visible: std::collections::HashMap<Uuid, PageAccess> = levels.iter().map(|(id, l)| (*id, crate::access::access_of(*l))).collect();

    let sql = format!(
        "SELECT {PAGE_LIST_COLUMNS},
            (pf.page_id IS NOT NULL) AS is_favorite,
            pv.view_count, pv.last_viewed_at,
            COALESCE(tv.total, 0) AS total_view_count
         FROM pages p
         LEFT JOIN (SELECT page_id, SUM(view_count) AS total FROM page_views WHERE page_id IN (SELECT id FROM pages WHERE workspace_id = $1) GROUP BY page_id) tv ON tv.page_id = p.id
         LEFT JOIN page_favorites pf ON pf.page_id = p.id AND pf.user_id = $2
         LEFT JOIN page_views pv ON pv.page_id = p.id AND pv.user_id = $2
         WHERE p.workspace_id = $1
         ORDER BY p.position ASC, p.created_at ASC"
    );
    let pages: Vec<Page> = sqlx::query_as(sqlx::AssertSqlSafe(sql.as_str())).bind(workspace_id).bind(user.id).fetch_all(&pool).await?;
    Ok(Json(
        pages
            .into_iter()
            .filter_map(|mut p| match visible.get(&p.id) {
                Some(PageAccess::None) | None => None,
                Some(a) => {
                    p.can_edit = Some(*a == PageAccess::Write);
                    p.can_manage = Some(levels.get(&p.id).is_some_and(|l| *l >= crate::access::level::MANAGE));
                    // Le lien public ne se lit que là où on peut le gérer (comme dans les événements temps réel).
                    if *a != PageAccess::Write {
                        p.share_token = None;
                    }
                    if grants.contains(&p.id) {
                        p.can_add_child = Some(true);
                    }
                    Some(p)
                }
            })
            .collect(),
    ))
}

async fn get_page(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Page>> {
    let (ws, _, level) = crate::access::page_access_level(&pool, &user, page_id).await?;
    let access = crate::access::access_of(level);
    if ws != workspace_id || access == PageAccess::None {
        return Err(ApiError::NotFound);
    }
    let mut page: Page = sqlx::query_as(
        "SELECT p.*, (SELECT kind FROM projects pr WHERE pr.id = p.project_id) AS project_kind,
            (pf.page_id IS NOT NULL) AS is_favorite,
            pv.view_count, pv.last_viewed_at,
            (SELECT COALESCE(SUM(view_count), 0) FROM page_views WHERE page_id = p.id) AS total_view_count
         FROM pages p
         LEFT JOIN page_favorites pf ON pf.page_id = p.id AND pf.user_id = $2
         LEFT JOIN page_views pv ON pv.page_id = p.id AND pv.user_id = $2
         WHERE p.id = $1",
    )
    .bind(page_id)
    .bind(user.id)
    .fetch_one(&pool)
    .await?;
    page.can_edit = Some(access == PageAccess::Write);
    page.can_manage = Some(level >= crate::access::level::MANAGE);
    if access != PageAccess::Write {
        page.share_token = None;
    }
    if crate::access::subpage_grants(&pool, user.id, workspace_id).await?.contains(&page_id) {
        page.can_add_child = Some(true);
    }
    Ok(Json(page))
}

pub(crate) async fn create_page(
    State(state): State<AppState>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
    Json(mut payload): Json<CreatePage>,
) -> ApiResult<(StatusCode, Json<Page>)> {
    let pool = &state.pool;
    // Rôle qui crée des documents, ou partage « sous-pages permises » sur la page parente.
    let role_edit = crate::access::member_perms(pool, user.id, workspace_id)
        .await?
        .is_some_and(|(_, p)| p.docs >= crate::access::level::EDIT);
    let mut via_share = false;
    let member_reads = crate::access::member_perms(pool, user.id, workspace_id).await?.is_some_and(|(_, p)| p.docs >= crate::access::level::READ);
    // Sous sa propre page personnelle : la nouvelle page l'est aussi, quel que soit le rôle.
    let under_own: bool = match payload.parent_id {
        Some(p) => sqlx::query_scalar::<_, Option<Uuid>>("SELECT private_to FROM pages WHERE id = $1").bind(p).fetch_optional(pool).await?.flatten() == Some(user.id),
        None => false,
    };
    match payload.parent_id {
        Some(parent) if (payload.personal || under_own) && member_reads => {
            let (ws, _, _) = crate::access::require_page_read(pool, &user, parent).await?;
            if ws != workspace_id {
                return Err(ApiError::NotFound);
            }
        }
        None if payload.personal && member_reads => {}
        Some(parent) if role_edit => {
            let (ws, _) = require_page_write(pool, &user, parent).await?;
            if ws != workspace_id {
                return Err(ApiError::NotFound);
            }
        }
        Some(parent) => {
            if !crate::access::subpage_grants(pool, user.id, workspace_id).await?.contains(&parent) {
                return Err(ApiError::Forbidden);
            }
            via_share = true;
        }
        None if role_edit => {}
        None => return Err(ApiError::Forbidden),
    }
    // Rejeu d'une création faite hors ligne : la page existe déjà ?
    if let Some(id) = payload.id {
        let existing: Option<Page> = sqlx::query_as("SELECT * FROM pages WHERE id = $1").bind(id).fetch_optional(pool).await?;
        if let Some(p) = existing {
            if p.workspace_id != workspace_id {
                return Err(ApiError::Conflict("id_taken".into()));
            }
            // Le contenu n'est renvoyé qu'à qui peut lire la page.
            return match require_page_read(pool, &user, p.id).await {
                Ok(_) => Ok((StatusCode::OK, Json(p))),
                Err(_) => Err(ApiError::Conflict("id_taken".into())),
            };
        }
    }
    if let Some(tid) = payload.template_id.clone() {
        if let crate::templates::Chosen::Page(t) = crate::templates::resolve(&state, user.id, workspace_id, &tid, "page").await? {
            if payload.title.as_deref().map(str::trim).unwrap_or("").is_empty() {
                payload.title = Some(t.title);
            }
            payload.icon = payload.icon.or(t.icon);
            payload.content = payload.content.or(Some(t.content));
        }
    }
    let title = check_title(payload.title.as_deref().unwrap_or(""))?;
    let default_view = check_view(payload.default_view.as_deref().unwrap_or("doc"))?;
    if default_view == "portal" && payload.project.is_some() {
        return Err(ApiError::bad_request("invalid_value"));
    }
    // Copie d'une présentation : la source doit être lisible, de cet espace, et une présentation (avant toute création).
    if let Some(src) = payload.copy_slides_from {
        let (src_ws, _, _) = crate::access::require_page_read(pool, &user, src).await?;
        let is_deck: Option<String> = sqlx::query_scalar("SELECT default_view FROM pages WHERE id = $1").bind(src).fetch_optional(pool).await?;
        if src_ws != workspace_id || is_deck.as_deref() != Some("slides") {
            return Err(ApiError::NotFound);
        }
    }
    // État de départ construit par l'interface : validé avant toute création.
    let deck_state: Option<Vec<u8>> = match &payload.slides_state {
        Some(b64) => {
            use base64::Engine;
            if default_view != "slides" || payload.copy_slides_from.is_some() {
                return Err(ApiError::bad_request("invalid_value"));
            }
            let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|_| ApiError::bad_request("invalid_value"))?;
            if bytes.is_empty() || bytes.len() > MAX_DECK_STATE {
                return Err(ApiError::bad_request("invalid_value"));
            }
            Some(bytes)
        }
        None => None,
    };
    if let Some(i) = &payload.icon {
        check_icon(i)?;
    }
    let position: f64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), 0) + 65536 FROM pages WHERE workspace_id = $1 AND parent_id IS NOT DISTINCT FROM $2",
    )
    .bind(workspace_id)
    .bind(payload.parent_id)
    .fetch_one(pool)
    .await?;

    let mut page: Page = sqlx::query_as(
        "INSERT INTO pages (id, workspace_id, parent_id, icon, title, content, created_by, updated_by, position, default_view, yjs_state)
         VALUES (COALESCE($8, gen_random_uuid()), $1, $2, $3, $4, $5, $6, $6, $7, $9, $10) RETURNING *",
    )
    .bind(workspace_id)
    .bind(payload.parent_id)
    .bind(payload.icon)
    .bind(title)
    .bind(payload.content)
    .bind(user.id)
    .bind(position)
    .bind(payload.id)
    .bind(default_view)
    .bind(&payload.yjs_state)
    .fetch_one(pool)
    .await?;
    // Personnelle si demandé, ou sous une page personnelle.
    let parent_owner: Option<Uuid> = match payload.parent_id {
        Some(p) => sqlx::query_scalar("SELECT private_to FROM pages WHERE id = $1").bind(p).fetch_one(pool).await?,
        None => None,
    };
    if let Some(owner) = parent_owner.or(payload.personal.then_some(user.id)) {
        sqlx::query("UPDATE pages_all SET private_to = $2 WHERE id = $1").bind(page.id).bind(owner).execute(pool).await?;
        page.private_to = Some(owner);
    }

    if via_share {
        // La nouvelle page reste accessible à son auteur, même si le partage parent ne couvre
        // pas les sous-pages.
        sqlx::query(
            "INSERT INTO page_permissions (page_id, user_id, role, inherit, allow_subpages, created_by) VALUES ($1, $2, 'editor', true, true, $2)
             ON CONFLICT (page_id, user_id) DO NOTHING",
        )
        .bind(page.id)
        .bind(user.id)
        .execute(pool)
        .await?;
    }
    // Copie d'une présentation : l'état des diapositives de la page source (version enregistrée).
    if let Some(src) = payload.copy_slides_from {
        let copied = sqlx::query(
            "UPDATE pages_all d SET default_view = 'slides', slides_state = s.slides_state, slides_count = s.slides_count, slides_text = s.slides_text, slides_preview = s.slides_preview, slides_preview_at = s.slides_preview_at, slides_outline = s.slides_outline, slides_markdown = s.slides_markdown, slides_updated_at = NOW()
             FROM pages s WHERE d.id = $1 AND s.id = $2 AND s.default_view = 'slides'",
        )
        .bind(page.id)
        .bind(src)
        .execute(pool)
        .await?;
        if copied.rows_affected() == 0 {
            return Err(ApiError::NotFound);
        }
        page.default_view = "slides".into();
    }
    // Présentation construite par l'interface (modèle fourni ou de l'espace) : état Yjs de départ.
    if let Some(bytes) = deck_state {
        let text: String = payload.slides_text.clone().unwrap_or_default().chars().take(200_000).collect();
        sqlx::query("UPDATE pages_all SET slides_state = $2, slides_count = $3, slides_text = NULLIF($4, ''), slides_updated_at = NOW() WHERE id = $1")
            .bind(page.id)
            .bind(bytes)
            .bind(payload.slides_count.unwrap_or(0).clamp(0, 300))
            .bind(text)
            .execute(pool)
            .await?;
    }
    if page.default_view == "portal" {
        crate::portals::insert(pool, page.id).await?;
    }
    // Page qui porte un projet : créé avec elle, au nom de la page.
    if let Some(np) = &payload.project {
        let name = if page.title.trim().is_empty() { "Sans titre".to_string() } else { page.title.clone() };
        let project = crate::projects::insert_project(&state, workspace_id, user.id, &np.kind, &name, np.template.as_deref()).await?;
        sqlx::query("UPDATE pages SET project_id = $2 WHERE id = $1").bind(page.id).bind(project.id).execute(pool).await?;
        sqlx::query("UPDATE projects SET private_to = $2 WHERE id = $1").bind(project.id).bind(page.private_to).execute(pool).await?;
        page.project_id = Some(project.id);
        page.project_kind = Some(project.kind);
    }
    if let Some(s) = &payload.yjs_state {
        crate::revisions::record_via(&mut *pool.acquire().await?, page.id, user.id, s).await?;
    }
    crate::activity::log_page(pool, page.id, workspace_id, user.id, "create").await;
    let mut lite = page.clone();
    lite.content = None;
    state.emit(workspace_id, serde_json::json!({ "type": "PAGE_CREATED", "page": lite })).await;
    if page.default_view == "slides" {
        crate::slides_api::announce_created(&state, page.id).await;
    }
    Ok((StatusCode::CREATED, Json(page)))
}

pub(crate) async fn update_page(
    State(state): State<AppState>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<UpdatePage>,
) -> ApiResult<Json<Page>> {
    let pool = &state.pool;
    let (ws, _) = require_page_write(pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }

    let title = payload.title.as_deref().map(check_title).transpose()?;
    if let Some(Some(i)) = &payload.icon {
        check_icon(i)?;
    }

    // Un portail le reste, et une page ne le devient pas : sa fiche est créée avec lui (ADR 0028).
    if let Some(v) = payload.default_view.as_deref() {
        let current: String = sqlx::query_scalar("SELECT default_view FROM pages WHERE id = $1").bind(page_id).fetch_one(pool).await?;
        if v != current && (v == "portal" || current == "portal") {
            return Err(ApiError::bad_request("invalid_value"));
        }
    }

    // Modèle de présentation : réservé aux administrateurs, pour une présentation de l'espace (jamais personnelle).
    if let Some(flag) = payload.is_template {
        let (view, private, current): (String, Option<Uuid>, bool) =
            sqlx::query_as("SELECT default_view, private_to, is_template FROM pages WHERE id = $1").bind(page_id).fetch_one(pool).await?;
        if flag && (view != "slides" || private.is_some()) {
            return Err(ApiError::bad_request("invalid_value"));
        }
        if flag != current {
            crate::access::require_ws_admin(pool, &user, workspace_id).await?;
        }
    }

    // Remonter une page à la racine : réservé aux rôles qui créent des documents (un invité ou
    // un partage « sous-pages permises » sortirait sinon la page des droits hérités du parent).
    if payload.parent_id == Some(None) {
        let current_parent: Option<Uuid> = sqlx::query_scalar("SELECT parent_id FROM pages WHERE id = $1").bind(page_id).fetch_one(pool).await?;
        let role_edit = crate::access::member_perms(pool, user.id, workspace_id)
            .await?
            .is_some_and(|(_, p)| p.docs >= crate::access::level::EDIT);
        if current_parent.is_some() && !role_edit {
            return Err(ApiError::Forbidden);
        }
    }

    // Déplacement : le nouveau parent doit être modifiable, du même workspace,
    // et ne pas être la page elle-même ni l'un de ses descendants.
    if let Some(Some(new_parent)) = payload.parent_id {
        let (pws, _) = require_page_write(pool, &user, new_parent).await?;
        if pws != workspace_id || new_parent == page_id {
            return Err(ApiError::bad_request("invalid_parent"));
        }
        let creates_cycle: bool = sqlx::query_scalar(
            "WITH RECURSIVE anc AS (
                SELECT id, parent_id, 0 AS depth FROM pages WHERE id = $1
                UNION ALL
                SELECT p.id, p.parent_id, anc.depth + 1 FROM pages p JOIN anc ON p.id = anc.parent_id WHERE anc.depth < 64
             ) SELECT EXISTS(SELECT 1 FROM anc WHERE id = $2)",
        )
        .bind(new_parent)
        .bind(page_id)
        .fetch_one(pool)
        .await?;
        if creates_cycle {
            return Err(ApiError::bad_request("invalid_parent"));
        }
    }

    let before: Option<(String, Option<Uuid>, Option<String>)> = sqlx::query_as("SELECT title, parent_id, content FROM pages WHERE id = $1").bind(page_id).fetch_optional(pool).await?;
    // Déplacement : les accès hérités de l'ancien parent sont remplacés par ceux du nouveau ; on les compare avant d'écrire.
    let access_changes = match (payload.parent_id, &before) {
        (Some(np), Some((_, old, _))) if *old != np => Some(crate::access::move_access_changes(pool, page_id, np).await?),
        _ => None,
    };
    let page: Page = sqlx::query_as(
        "UPDATE pages SET
            title = COALESCE($1, title),
            icon = CASE WHEN $2 THEN $3 ELSE icon END,
            parent_id = CASE WHEN $4 THEN $5 ELSE parent_id END,
            content = COALESCE($6, content),
            position = COALESCE($7, position),
            default_view = COALESCE($10, default_view),
            is_template = COALESCE($11, is_template),
            updated_by = $8,
            updated_at = CURRENT_TIMESTAMP
         WHERE id = $9 RETURNING *",
    )
    .bind(&title)
    .bind(payload.icon.is_some())
    .bind(payload.icon.clone().flatten())
    .bind(payload.parent_id.is_some())
    .bind(payload.parent_id.flatten())
    .bind(&payload.content)
    .bind(payload.position)
    .bind(user.id)
    .bind(page_id)
    .bind(payload.default_view.as_deref().map(check_view).transpose()?)
    .bind(payload.is_template)
    .fetch_one(pool)
    .await?;
    // Rangée sous une page personnelle : elle et ses sous-pages le deviennent aussi.
    let mut page = page;
    page.access_changes = access_changes.clone().filter(|c| !c.is_empty());
    if let Some(Some(parent)) = payload.parent_id {
        let owner: Option<Uuid> = sqlx::query_scalar("SELECT private_to FROM pages WHERE id = $1").bind(parent).fetch_one(pool).await?;
        if owner.is_some() && page.private_to != owner {
            let ids: Vec<Uuid> = sqlx::query_scalar(
                "WITH RECURSIVE sub AS (SELECT id, 0 AS depth FROM pages_all WHERE id = $1
                    UNION ALL SELECT p.id, sub.depth + 1 FROM pages_all p JOIN sub ON p.parent_id = sub.id WHERE sub.depth < 64)
                 UPDATE pages_all SET private_to = $2 WHERE id IN (SELECT id FROM sub) RETURNING id",
            )
            .bind(page_id)
            .bind(owner)
            .fetch_all(pool)
            .await?;
            sqlx::query("UPDATE study_sets SET private_to = $2 WHERE parent_id = ANY($1)").bind(&ids).bind(owner).execute(pool).await?;
            sqlx::query("DELETE FROM page_permissions WHERE page_id = ANY($1)").bind(&ids).execute(pool).await?;
            for p in &ids {
                state.emit(workspace_id, serde_json::json!({ "type": "PAGE_DELETED", "page_id": p, "except": owner })).await;
            }
            state.emit(workspace_id, serde_json::json!({ "type": "PAGE_PERMISSIONS_UPDATED", "page_id": page_id })).await;
            page.private_to = owner;
        }
    }
    if let Some((old_title, old_parent, old_content)) = before {
        if old_title != page.title {
            crate::activity::log_page(pool, page_id, workspace_id, user.id, "rename").await;
        }
        if old_parent != page.parent_id {
            crate::activity::log_page(pool, page_id, workspace_id, user.id, "move").await;
            // Les droits hérités de l'ancien parent changent : sessions de collaboration et vues temps réel revérifiées.
            state.emit(workspace_id, serde_json::json!({ "type": "PAGE_PERMISSIONS_UPDATED", "page_id": page_id })).await;
        }
        // L'éditeur réenregistre parfois un HTML identique à l'ouverture : pas une modification.
        if payload.content.is_some() && payload.content != old_content {
            crate::activity::log_page(pool, page_id, workspace_id, user.id, "edit").await;
        }
    }

    let mut lite = page.clone();
    lite.content = None;
    lite.access_changes = None;
    state.emit(workspace_id, serde_json::json!({ "type": "PAGE_UPDATED", "page": lite })).await;
    Ok(Json(page))
}

/// Texte modifié par le serveur (client MCP) : activité, listes ouvertes et webhooks suivent, comme après
/// une modification dans l'éditeur.
pub(crate) async fn announce_edit(state: &AppState, page_id: Uuid, user_id: Uuid) {
    // Le texte est déjà écrit : une erreur ici ne doit pas faire croire le contraire.
    let mut page: Page = match sqlx::query_as("SELECT * FROM pages WHERE id = $1").bind(page_id).fetch_one(&state.pool).await {
        Ok(p) => p,
        Err(e) => return tracing::warn!("announce_edit: {e}"),
    };
    page.content = None;
    crate::activity::log_page(&state.pool, page_id, page.workspace_id, user_id, "edit").await;
    state.emit(page.workspace_id, serde_json::json!({ "type": "PAGE_UPDATED", "page": page })).await;
}

#[derive(Deserialize)]
struct MoveToWorkspace {
    workspace_id: Uuid,
    /// Page d'accueil dans l'espace cible (sinon à la racine).
    parent_id: Option<Uuid>,
}

/// Déplace une page et toutes ses sous-pages vers un autre espace (perso compris) : contenu,
/// projet, canevas, commentaires et historique suivent. Les partages individuels et les
/// liens vers des éléments de l'ancien espace sont retirés.
async fn move_to_workspace(
    State(state): State<AppState>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<MoveToWorkspace>,
) -> ApiResult<Json<serde_json::Value>> {
    use crate::access::level::EDIT;
    let pool = &state.pool;
    let target = payload.workspace_id;
    let (ws, _) = require_page_write(pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    if target == workspace_id {
        return Err(ApiError::bad_request("invalid_value"));
    }
    // Sortir une page de son espace, comme la remonter à la racine : rôles qui créent des documents.
    crate::access::require_perm(pool, &user, workspace_id, |p| p.docs >= EDIT).await?;
    crate::access::require_perm(pool, &user, target, |p| p.docs >= EDIT).await?;
    if let Some(parent) = payload.parent_id {
        let (pws, _) = require_page_write(pool, &user, parent).await?;
        if pws != target {
            return Err(ApiError::bad_request("invalid_parent"));
        }
    }

    // Sous-pages, corbeille comprise : une page restaurée doit retrouver son parent.
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "WITH RECURSIVE sub AS (SELECT id, 0 AS depth FROM pages_all WHERE id = $1
            UNION ALL SELECT p.id, sub.depth + 1 FROM pages_all p JOIN sub ON p.parent_id = sub.id WHERE sub.depth < 64)
         SELECT id FROM sub ORDER BY depth",
    )
    .bind(page_id)
    .fetch_all(pool)
    .await?;
    let live: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM pages WHERE id = ANY($1)").bind(&ids).fetch_all(pool).await?;
    // On ne déplace pas une sous-page qu'on ne peut pas modifier (masquée, en lecture seule).
    for id in &live {
        if require_page_write(pool, &user, *id).await.is_err() {
            return Err(ApiError::Conflict("move_restricted_subpages".into()));
        }
    }

    // Les partages ne suivent pas la page : on le dit à la personne qui déplace.
    let dropped_shares: i64 = sqlx::query_scalar("SELECT count(*) FROM page_permissions WHERE page_id = ANY($1)").bind(&ids).fetch_one(pool).await?;
    move_tree(pool, workspace_id, page_id, &ids, target, payload.parent_id, user.id).await?;

    crate::activity::log_page(pool, page_id, target, user.id, "move").await;
    for id in live.iter().rev() {
        state.emit(workspace_id, serde_json::json!({ "type": "PAGE_DELETED", "page_id": id })).await;
    }
    // Documents ouverts ailleurs : le serveur de collaboration revérifie les droits.
    state.emit(workspace_id, serde_json::json!({ "type": "PAGE_PERMISSIONS_UPDATED", "page_id": page_id })).await;
    let moved: Vec<Page> = sqlx::query_as("SELECT * FROM pages WHERE id = ANY($1)").bind(&live).fetch_all(pool).await?;
    for mut p in moved {
        p.content = None;
        state.emit(target, serde_json::json!({ "type": "PAGE_CREATED", "page": p })).await;
    }
    Ok(Json(serde_json::json!({ "workspace_id": target, "page_id": page_id, "moved": live.len(), "dropped_shares": dropped_shares })))
}

/// Déplace une page (et `ids`, elle et ses sous-pages) vers un autre espace, sous `parent`
/// (ou à la racine) : projet, commentaires et historique suivent ; partages individuels et
/// liens vers l'ancien espace retirés.
pub(crate) async fn move_tree(pool: &PgPool, workspace_id: Uuid, page_id: Uuid, ids: &[Uuid], target: Uuid, parent: Option<Uuid>, actor: Uuid) -> ApiResult<()> {
    let ids = ids.to_vec();
    // Entraînements personnels dont la personne n'est pas membre de l'espace cible : ils ne
    // doivent pas y rester orphelins, ils rejoignent son espace perso (comme à son départ).
    let strays: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, private_to FROM study_sets WHERE parent_id = ANY($1) AND private_to IS NOT NULL
           AND NOT EXISTS (SELECT 1 FROM workspace_members m WHERE m.workspace_id = $2 AND m.user_id = study_sets.private_to::text)",
    )
    .bind(&ids)
    .bind(target)
    .fetch_all(pool)
    .await?;
    let mut homes: Vec<(Uuid, Uuid)> = Vec::new();
    for (set, owner) in &strays {
        homes.push((*set, crate::personal::personal_space(pool, *owner).await?));
    }
    let stray_ids: Vec<Uuid> = strays.iter().map(|(s, _)| *s).collect();
    let mut tx = pool.begin().await?;
    sqlx::query(
        "UPDATE pages_all SET parent_id = $2, updated_by = $4, updated_at = NOW(),
            position = COALESCE((SELECT MAX(position) FROM pages WHERE workspace_id = $3 AND parent_id IS NOT DISTINCT FROM $2), 0) + 65536
         WHERE id = $1",
    )
    .bind(page_id)
    .bind(parent)
    .bind(target)
    .bind(actor)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE pages_all SET workspace_id = $2 WHERE id = ANY($1)").bind(&ids).bind(target).execute(&mut *tx).await?;
    // Entraînements rangés sous ces pages (corbeille comprise) : ils changent d'espace avec elles ;
    // leurs liens vers l'ancien espace sont retirés, ceux vers les pages déplacées restent.
    let sets: Vec<Uuid> = sqlx::query_scalar("UPDATE study_sets SET workspace_id = $2 WHERE parent_id = ANY($1) AND NOT (id = ANY($3)) RETURNING id")
        .bind(&ids)
        .bind(target)
        .bind(&stray_ids)
        .fetch_all(&mut *tx)
        .await?;
    for (set, home) in &homes {
        sqlx::query("UPDATE study_sets SET workspace_id = $2, parent_id = NULL, private_to = NULL WHERE id = $1").bind(set).bind(home).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM study_links WHERE set_id = $1").bind(set).execute(&mut *tx).await?;
    }
    sqlx::query("DELETE FROM study_links WHERE set_id = ANY($1) AND NOT (target_kind = 'page' AND target_id = ANY($2))").bind(&sets).bind(&ids).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM study_links WHERE target_kind = 'page' AND target_id = ANY($1) AND NOT (set_id = ANY($2))").bind(&ids).bind(&sets).execute(&mut *tx).await?;
    sqlx::query("UPDATE projects SET workspace_id = $2 WHERE id IN (SELECT project_id FROM pages_all WHERE id = ANY($1) AND project_id IS NOT NULL)")
        .bind(&ids)
        .bind(target)
        .execute(&mut *tx)
        .await?;
    // Les partages et restrictions valaient pour les membres de l'ancien espace.
    sqlx::query("DELETE FROM page_permissions WHERE page_id = ANY($1)").bind(&ids).execute(&mut *tx).await?;
    sqlx::query("UPDATE item_comments SET workspace_id = $2 WHERE target_kind = 'page' AND target_id = ANY($1)").bind(&ids).bind(target).execute(&mut *tx).await?;
    sqlx::query("UPDATE page_activities SET workspace_id = $2 WHERE page_id = ANY($1)").bind(&ids).bind(target).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM class_links WHERE page_id = ANY($1)").bind(&ids).execute(&mut *tx).await?;
    // Relations manuelles : gardées entre pages déplacées, retirées vers l'ancien espace.
    sqlx::query("UPDATE item_links SET workspace_id = $2 WHERE source_id = ANY($1) AND target_id = ANY($1)").bind(&ids).bind(target).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM item_links WHERE workspace_id = $2 AND (source_id = ANY($1) OR target_id = ANY($1))").bind(&ids).bind(workspace_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

async fn delete_page(
    State(state): State<AppState>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let (ws, _) = crate::access::require_page_delete(&state.pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    crate::trash::trash_page(&state, workspace_id, page_id, Some(user.id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn share_page(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Page>> {
    let (ws, _) = require_page_write(&pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    crate::access::require_perm(&pool, &user, workspace_id, |p| p.share).await?;
    Ok(Json(
        sqlx::query_as(
            "UPDATE pages SET share_token = COALESCE(share_token, gen_random_uuid()), is_public = true
             WHERE id = $1 RETURNING *",
        )
        .bind(page_id)
        .fetch_one(&pool)
        .await?,
    ))
}

async fn revoke_share(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Page>> {
    let (ws, _) = require_page_write(&pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    Ok(Json(
        sqlx::query_as("UPDATE pages SET share_token = NULL, is_public = false WHERE id = $1 RETURNING *")
            .bind(page_id)
            .fetch_one(&pool)
            .await?,
    ))
}

#[derive(Serialize, FromRow)]
pub struct PublicPage {
    pub id: Uuid,
    pub title: String,
    pub icon: Option<String>,
    pub content: Option<String>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    /// Préambule LaTeX de l'espace, pour un rendu identique des formules.
    pub latex_preamble: String,
    /// Styles de diagramme de l'espace, pour un rendu identique des diagrammes.
    #[sqlx(skip)]
    pub diagram_styles: crate::diagram_styles::DiagramStyles,
    #[serde(skip)]
    pub workspace_id: Uuid,
    /// Projet notebook ou LaTeX porté par la page (lien public : notebook lisible, dernier PDF).
    #[sqlx(skip)]
    pub project: Option<crate::public_project::PublicProject>,
    /// Vue d'ouverture (`slides` : présentation lisible sans compte, ADR 0023).
    #[sqlx(skip)]
    pub default_view: String,
    /// État Yjs d'une présentation (base64), pour la lire en lecture seule.
    #[sqlx(skip)]
    pub slides_state: Option<String>,
}

pub async fn get_public_page(State(pool): State<PgPool>, Path(token): Path<Uuid>) -> ApiResult<Json<PublicPage>> {
    let mut page: PublicPage = sqlx::query_as(
        "SELECT p.id, p.title, p.icon, p.content, p.updated_at, w.latex_preamble, p.workspace_id
         FROM pages p JOIN workspaces w ON w.id = p.workspace_id
         WHERE p.share_token = $1 AND p.is_public = true",
    )
    .bind(token)
    .fetch_optional(&pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    page.diagram_styles = crate::diagram_styles::load(&pool, page.workspace_id).await?;
    page.project = crate::public_project::summary(&pool, token).await?;
    // Images de la page : lisibles avec le jeton du lien public seulement (voir `file_access`).
    page.content = page.content.map(|c| crate::file_access::tag_public_links(&c, token));
    page.icon = page.icon.map(|c| crate::file_access::tag_public_links(&c, token));
    let (view, state): (String, Option<Vec<u8>>) = sqlx::query_as("SELECT default_view, slides_state FROM pages WHERE id = $1").bind(page.id).fetch_one(&pool).await?;
    if view == "slides" {
        use base64::Engine;
        page.slides_state = state.map(|s| base64::engine::general_purpose::STANDARD.encode(s));
    }
    page.default_view = view;
    Ok(Json(page))
}

#[derive(Deserialize)]
pub struct SetPagePermissionReq {
    /// La personne visée, ou `group_id` (groupe d'instance) : l'un des deux.
    pub user_id: Option<Uuid>,
    pub group_id: Option<Uuid>,
    pub role: String,
    /// Sous-pages comprises (par défaut) ou page seule.
    pub inherit: Option<bool>,
    /// La personne peut créer des sous-pages (avec le rôle `editor`).
    pub allow_subpages: Option<bool>,
}

async fn get_page_permissions(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<serde_json::Value>>> {
    let (ws, _) = crate::access::require_page_manage(&pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    // Permissions de la page et celles héritées d'un ancêtre (« sous-pages comprises »).
    let rows: Vec<(Uuid, String, String, Option<String>, String, bool, Uuid, String, i32, bool, bool, Option<Uuid>, Option<String>)> = sqlx::query_as(
        "WITH RECURSIVE anc AS (
            SELECT id, parent_id, title, 0 AS depth FROM pages WHERE id = $1
            UNION ALL SELECT p.id, p.parent_id, p.title, anc.depth + 1 FROM pages p JOIN anc ON p.id = anc.parent_id WHERE anc.depth < 64
         )
         SELECT pp.user_id, u.name, u.email, u.avatar_url, pp.role, pp.inherit, anc.id, anc.title, anc.depth, pp.allow_subpages,
                EXISTS(SELECT 1 FROM workspace_members m WHERE m.workspace_id = $2 AND m.user_id = pp.user_id::varchar) AS is_member, pp.via_group, ig.name
         FROM anc JOIN page_permissions pp ON pp.page_id = anc.id JOIN users u ON u.id = pp.user_id LEFT JOIN instance_groups ig ON ig.id = pp.via_group
         WHERE anc.depth = 0 OR pp.inherit
         ORDER BY anc.depth, u.name",
    )
    .bind(page_id)
    .bind(workspace_id)
    .fetch_all(&pool)
    .await?;
    let readable = crate::access::visible_levels(&pool, user.id, workspace_id).await?;
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (uid, name, email, avatar, role, inherit, from, from_title, depth, allow_subpages, is_member, via_group, via_group_name) in rows {
        // La permission la plus proche s'applique ; les plus lointaines sont masquées.
        if !seen.insert(uid) {
            continue;
        }
        let grant = crate::access::Grant::parse(&role).unwrap_or(crate::access::Grant::Deny);
        out.push(serde_json::json!({
            "user_id": uid, "name": name, "email": email, "avatar_url": avatar, "role": grant.legacy_name(), "level": grant.name(), "inherit": inherit, "allow_subpages": allow_subpages,
            "is_member": is_member, "via_group": via_group.map(|g| serde_json::json!({ "id": g, "name": via_group_name })), "inherited_from": if depth == 0 { None } else if readable.get(&from).is_some_and(|l| *l > crate::access::level::NONE) { Some(serde_json::json!({ "id": from, "title": from_title })) } else { Some(serde_json::json!({ "id": null, "title": "" })) },
        }));
    }
    Ok(Json(out))
}

async fn set_page_permission(
    State(state): State<AppState>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<SetPagePermissionReq>,
) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    ensure_in_workspace(pool, page_id, workspace_id).await?;
    // Administrateur de l'espace, ou niveau « gestion » sur la page (invité compris).
    crate::access::require_page_manage(pool, &user, page_id).await?;
    let inherit = payload.inherit.unwrap_or(true);
    // Une seule cible : une personne ou un groupe d'instance.
    let target = match (payload.user_id, payload.group_id) {
        (Some(u), None) => Ok(u),
        (None, Some(g)) => Err(g),
        _ => return Err(ApiError::bad_request("invalid_target")),
    };
    match payload.role.as_str() {
        "none" | "read" | "comment" | "edit" | "manage" | "deny" | "viewer" | "editor" | "blocked" => {}
        _ => return Err(ApiError::bad_request("invalid_role")),
    }
    // `viewer` (anciens clients) : lecture et commentaire, comme avant les niveaux ; la personne dont
    // le rôle ne permet pas de commenter garde la lecture seule.
    let stored = match payload.role.as_str() {
        "viewer" => {
            let docs = match target {
                Ok(u) => crate::access::member_perms(pool, u, workspace_id).await?.map(|(_, p)| p.docs),
                Err(_) => None,
            };
            if docs.is_some_and(|d| d < crate::access::level::COMMENT) { "read" } else { "comment" }
        }
        other => crate::access::Grant::parse(other).map(|g| g.name()).unwrap_or(other),
    };
    let allow_subpages = matches!(crate::access::Grant::parse(stored), Some(crate::access::Grant::Level(l)) if l >= crate::access::level::EDIT) && payload.allow_subpages.unwrap_or(false);
    match target {
        Ok(uid) if payload.role == "none" => crate::share::revoke_user(&state, user.id, workspace_id, page_id, uid).await?,
        // Niveaux : lecture, commentaire, modification, gestion, ou refus (membres et personnes extérieures).
        Ok(uid) => crate::share::grant_user(&state, user.id, workspace_id, page_id, uid, stored, inherit, allow_subpages).await?,
        Err(gid) if payload.role == "none" => crate::share::grant_group(&state, user.id, workspace_id, page_id, gid, "none", inherit, false).await?,
        Err(gid) => crate::share::grant_group(&state, user.id, workspace_id, page_id, gid, stored, inherit, allow_subpages).await?,
    }
    state.emit(workspace_id, serde_json::json!({ "type": "PAGE_PERMISSIONS_UPDATED", "page_id": page_id })).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct MovePreviewQuery {
    /// Nouveau parent ; absent : racine de l'espace.
    parent_id: Option<Uuid>,
}

/// Qui gagne ou perd l'accès à la page si elle est rangée sous `parent_id` (sans rien changer).
async fn move_preview(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
    Query(q): Query<MovePreviewQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let (ws, _) = require_page_write(&pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    if let Some(p) = q.parent_id {
        let (pws, _) = require_page_write(&pool, &user, p).await?;
        if pws != workspace_id || p == page_id {
            return Err(ApiError::bad_request("invalid_parent"));
        }
    }
    let changes = crate::access::move_access_changes(&pool, page_id, q.parent_id).await?;
    Ok(Json(serde_json::json!({ "changes": changes })))
}

async fn toggle_favorite(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<serde_json::Value>> {
    let (ws, _, _) = require_page_read(&pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    let removed = sqlx::query("DELETE FROM page_favorites WHERE page_id = $1 AND user_id = $2")
        .bind(page_id)
        .bind(user.id)
        .execute(&pool)
        .await?
        .rows_affected();
    if removed == 0 {
        sqlx::query("INSERT INTO page_favorites (page_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(page_id)
            .bind(user.id)
            .execute(&pool)
            .await?;
    }
    Ok(Json(serde_json::json!({ "is_favorite": removed == 0 })))
}

async fn record_view(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let (ws, _, _) = require_page_read(&pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    sqlx::query(
        "INSERT INTO page_views (page_id, user_id, last_viewed_at, view_count) VALUES ($1, $2, CURRENT_TIMESTAMP, 1)
         ON CONFLICT (page_id, user_id)
         DO UPDATE SET last_viewed_at = CURRENT_TIMESTAMP, view_count = page_views.view_count + 1",
    )
    .bind(page_id)
    .bind(user.id)
    .execute(&pool)
    .await?;
    crate::analytics::track(&pool, workspace_id, user.id, "view", Some(page_id)).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct AccessCheck {
    user_id: Uuid,
    name: String,
    can_write: bool,
    /// Niveau précis : `read`, `comment`, `edit` ou `manage`.
    level: &'static str,
    can_comment: bool,
}

/// Utilisé par le serveur Hocuspocus (cookie de session transmis) pour autoriser
/// la connexion à un document et décider du mode lecture seule.
async fn page_access_check(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(page_id): Path<Uuid>,
) -> ApiResult<Json<AccessCheck>> {
    let (_, _, lv) = crate::access::require_page_level(&pool, &user, page_id, crate::access::level::READ).await?;
    let name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = $1")
        .bind(user.id)
        .fetch_one(&pool)
        .await?;
    Ok(Json(AccessCheck { user_id: user.id, name, can_write: lv >= crate::access::level::EDIT, level: crate::access::level::name(lv), can_comment: crate::access::can_comment_level(lv) }))
}

/// La page devient un projet (LaTeX, site, notebook) : son texte reste dans l'onglet Notes.
async fn make_project(
    State(state): State<AppState>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
    Json(np): Json<NewProject>,
) -> ApiResult<Json<Page>> {
    let pool = &state.pool;
    let (ws, _) = require_page_write(pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    let (title, current): (String, Option<Uuid>) = sqlx::query_as("SELECT title, project_id FROM pages WHERE id = $1").bind(page_id).fetch_one(pool).await?;
    if current.is_some() {
        return Err(ApiError::Conflict("page_has_project".into()));
    }
    let portal: bool = sqlx::query_scalar("SELECT default_view = 'portal' FROM pages WHERE id = $1").bind(page_id).fetch_one(pool).await?;
    if portal {
        return Err(ApiError::bad_request("invalid_value"));
    }
    let name = if title.trim().is_empty() { "Sans titre".to_string() } else { title };
    let project = crate::projects::insert_project(&state, workspace_id, user.id, &np.kind, &name, np.template.as_deref()).await?;
    let mut page: Page = sqlx::query_as("UPDATE pages SET project_id = $2, updated_at = NOW() WHERE id = $1 RETURNING *")
        .bind(page_id)
        .bind(project.id)
        .fetch_one(pool)
        .await?;
    page.project_kind = Some(project.kind);
    let mut lite = page.clone();
    lite.content = None;
    state.emit(workspace_id, serde_json::json!({ "type": "PAGE_UPDATED", "page": lite })).await;
    Ok(Json(page))
}

/// Canevas de l'espace (section dédiée) : pages ouvertes en canevas ou dont le canevas
/// n'est pas vide, lisibles par la personne.
const MAX_DECK_STATE: usize = 4_000_000;

#[derive(Serialize, FromRow)]
struct SlideTemplateDto {
    id: Uuid,
    title: String,
    icon: Option<String>,
    slides_count: i32,
}

/// Modèles de présentation de l'espace (présentations marquées « modèle »), pour qui peut créer des documents.
async fn list_slide_templates(State(pool): State<PgPool>, user: AuthUser, Path(workspace_id): Path<Uuid>) -> ApiResult<Json<Vec<SlideTemplateDto>>> {
    let (_, perms) = crate::access::member_perms(&pool, user.id, workspace_id).await?.ok_or(ApiError::NotFound)?;
    if perms.docs < crate::access::level::EDIT {
        return Ok(Json(vec![]));
    }
    let rows: Vec<SlideTemplateDto> = sqlx::query_as(
        "SELECT id, title, icon, slides_count FROM pages WHERE workspace_id = $1 AND is_template AND default_view = 'slides' AND private_to IS NULL ORDER BY title LIMIT 100",
    )
    .bind(workspace_id)
    .fetch_all(&pool)
    .await?;
    Ok(Json(rows))
}

#[derive(Serialize)]
struct SlideTemplateState {
    state: Option<String>,
}

/// État des diapositives d'un modèle (la copie sans donnée personnelle est faite par l'interface). Un modèle est
/// partagé avec tous ceux qui peuvent créer des documents ; toute autre page répond « introuvable ».
async fn slide_template_state(State(pool): State<PgPool>, user: AuthUser, Path((workspace_id, page_id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<SlideTemplateState>> {
    use base64::Engine;
    let (_, perms) = crate::access::member_perms(&pool, user.id, workspace_id).await?.ok_or(ApiError::NotFound)?;
    if perms.docs < crate::access::level::EDIT {
        return Err(ApiError::NotFound);
    }
    let row: Option<Option<Vec<u8>>> = sqlx::query_scalar(
        "SELECT slides_state FROM pages WHERE id = $1 AND workspace_id = $2 AND is_template AND default_view = 'slides' AND private_to IS NULL",
    )
    .bind(page_id)
    .bind(workspace_id)
    .fetch_optional(&pool)
    .await?;
    let state = row.ok_or(ApiError::NotFound)?;
    Ok(Json(SlideTemplateState { state: state.map(|s| base64::engine::general_purpose::STANDARD.encode(s)) }))
}

pub fn canvas_routes() -> Router<AppState> {
    Router::new().route("/", get(list_canvases))
}

#[derive(Serialize, FromRow)]
struct CanvasSummary {
    id: Uuid,
    title: String,
    icon: Option<String>,
    parent_id: Option<Uuid>,
    default_view: String,
    canvas_count: i32,
    canvas_preview: Option<String>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

async fn list_canvases(State(pool): State<PgPool>, user: AuthUser, Path(workspace_id): Path<Uuid>) -> ApiResult<Json<Vec<CanvasSummary>>> {
    let role = crate::access::require_member_or_guest(&pool, &user, workspace_id).await?;
    let visible = visible_pages(&pool, &user, workspace_id, role).await?;
    let rows: Vec<CanvasSummary> = sqlx::query_as(
        "SELECT id, title, icon, parent_id, default_view, canvas_count, canvas_preview, COALESCE(canvas_updated_at, updated_at) AS updated_at
         FROM pages WHERE workspace_id = $1 AND (default_view = 'canvas' OR canvas_count > 0)
         ORDER BY COALESCE(canvas_updated_at, updated_at) DESC LIMIT 500",
    )
    .bind(workspace_id)
    .fetch_all(&pool)
    .await?;
    Ok(Json(rows.into_iter().filter(|r| visible.get(&r.id).is_some_and(|a| *a != PageAccess::None)).collect()))
}

#[derive(Deserialize)]
struct CanvasPreview {
    svg: String,
}

/// Aperçu du canevas (SVG produit par l'interface, affiché seulement en <img>).
async fn save_canvas_preview(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
    Json(p): Json<CanvasPreview>,
) -> ApiResult<StatusCode> {
    let (ws, _) = require_page_write(&pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    let svg = p.svg.trim();
    if svg.len() > 600_000 || !(svg.is_empty() || svg.starts_with("<svg")) {
        return Err(ApiError::bad_request("invalid_value"));
    }
    sqlx::query("UPDATE pages SET canvas_preview = NULLIF($2, '') WHERE id = $1").bind(page_id).bind(svg).execute(&pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct SlidesPreviewOut {
    svg: Option<String>,
}

/// Aperçu de la première diapositive : chargé à la demande par les listes (pas dans la liste des pages).
async fn get_slides_preview(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<SlidesPreviewOut>> {
    let (ws, _, _) = crate::access::require_page_read(&pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    let svg: Option<Option<String>> = sqlx::query_scalar("SELECT slides_preview FROM pages WHERE id = $1").bind(page_id).fetch_optional(&pool).await?;
    Ok(Json(SlidesPreviewOut { svg: svg.flatten() }))
}

/// Aperçu de la première diapositive (SVG produit par l'interface, affiché seulement en <img>).
async fn save_slides_preview(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path((workspace_id, page_id)): Path<(Uuid, Uuid)>,
    Json(p): Json<CanvasPreview>,
) -> ApiResult<StatusCode> {
    let (ws, _) = require_page_write(&pool, &user, page_id).await?;
    if ws != workspace_id {
        return Err(ApiError::NotFound);
    }
    let svg = p.svg.trim();
    if svg.len() > 600_000 || !(svg.is_empty() || svg.starts_with("<svg")) {
        return Err(ApiError::bad_request("invalid_value"));
    }
    sqlx::query("UPDATE pages SET slides_preview = NULLIF($2, ''), slides_preview_at = NOW() WHERE id = $1 AND default_view = 'slides'").bind(page_id).bind(svg).execute(&pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod slides_tests {
    use super::*;

    #[test]
    fn a_presentation_is_a_page_view() {
        assert_eq!(check_view("slides").unwrap(), "slides");
        assert!(check_view("doc").is_ok() && check_view("canvas").is_ok());
        assert!(check_view("presentation").is_err() && check_view("").is_err());
    }

    #[sqlx::test]
    async fn slides_pages_store_their_outline_and_the_view_is_checked(pool: PgPool) {
        let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('W') RETURNING id").fetch_one(&pool).await.unwrap();
        let uid: Uuid = sqlx::query_scalar("INSERT INTO users (email, name) VALUES ('a@example.org', 'a') RETURNING id").fetch_one(&pool).await.unwrap();
        let id: Uuid = sqlx::query_scalar("INSERT INTO pages (workspace_id, title, created_by, default_view) VALUES ($1, 'Deck', $2, 'slides') RETURNING id").bind(ws).bind(uid).fetch_one(&pool).await.unwrap();
        sqlx::query("UPDATE pages SET slides_state = '\\x00', slides_count = 2, slides_text = $2 WHERE id = $1").bind(id).bind("## 1\nQuarterly review").execute(&pool).await.unwrap();
        let (view, count, text): (String, i32, Option<String>) = sqlx::query_as("SELECT default_view, slides_count, slides_text FROM pages WHERE id = $1").bind(id).fetch_one(&pool).await.unwrap();
        assert_eq!((view.as_str(), count, text.as_deref()), ("slides", 2, Some("## 1\nQuarterly review")));
        // La corbeille garde les colonnes (la vue `pages` les expose).
        sqlx::query("UPDATE pages_all SET deleted_at = NOW() WHERE id = $1").bind(id).execute(&pool).await.unwrap();
        let kept: Option<i32> = sqlx::query_scalar("SELECT slides_count FROM pages_all WHERE id = $1").bind(id).fetch_optional(&pool).await.unwrap();
        assert_eq!(kept, Some(2));
        let bad = sqlx::query("UPDATE pages_all SET default_view = 'bogus' WHERE id = $1").bind(id).execute(&pool).await;
        assert!(bad.is_err());
    }
}
