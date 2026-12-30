//! Portails (GLOSSARY, ADR 0028) : un mini-site composé dans l'arbre de l'espace. Un portail est une page
//! (`default_view = 'portal'`) ; ses pages propres sont rangées sous elle. Ici : la composition, l'aperçu, la
//! publication, l'accès et le retrait, pour les membres. Ce que lit un visiteur est dans `portals/site.rs`.
//!
//! Droits : composer = modifier la page du portail ; publier, régler l'accès, couper = en plus le droit
//! « partager » de l'espace ; un administrateur de l'espace peut toujours couper. Relier un document
//! demande de pouvoir le modifier, et la personne qui publie doit l'avoir aussi (`build::prepare`). S'il vient d'un
//! autre espace (#615), il y faut en plus le droit « partager » de cet espace-là, dans les deux cas.

mod access;
mod build;
pub(crate) mod client;
mod deck;
pub(crate) mod domain;
mod draft;
mod duplicate;
mod files;
mod html;
mod messages;
mod search;
pub mod site;
mod sites;
pub(crate) mod store;
pub(crate) mod visits;
#[cfg(test)]
mod tests;

use axum::{
    extract::{DefaultBodyLimit, Multipart, Path, State},
    http::StatusCode,
    routing::{get, patch, post, put},
    Extension, Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

use crate::access::{level, member_perms, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use build::{Node, Space, Status};

/// Versions publiées gardées.
const KEEP_VERSIONS: i64 = 5;
/// Espaces auxquels un jeton d'accès est limité (`token_guard`) ; absent : aucune limite.
#[derive(Clone)]
pub struct TokenSpaces(pub Vec<Uuid>);

const MAX_NODES: i64 = 1000;
const MAX_CSS: usize = 20_000;
const MAX_LOGO: usize = 2 * 1024 * 1024;

pub fn workspace_routes() -> Router<AppState> {
    Router::new()
        .route("/showing/{kind}/{source}", get(showing))
        .route("/settings", put(put_settings))
        .route("/{id}", get(overview).patch(update))
        .route("/{id}/sources", get(sources))
        .route("/{id}/nodes", post(add_node))
        .route("/{id}/nodes/{node}", patch(update_node).delete(remove_node))
        .route("/{id}/preview", post(preview))
        .route("/{id}/publish", post(publish))
        .route("/{id}/files", post(files::upload).layer(DefaultBodyLimit::max(files::MAX_REQUEST)))
        .route("/{id}/files/drive", post(files::from_drive))
        .route("/{id}/access", put(access::set))
        .route("/{id}/options", put(put_options))
        .route("/{id}/visits", get(visits::show))
        .route("/{id}/messages", get(messages::list))
        .route("/{id}/messages/{message}", axum::routing::delete(messages::remove))
        .route("/{id}/messages/{message}/approve", post(messages::approve))
        .route("/{id}/messages/{message}/file", get(messages::file))
        .route("/{id}/duplicate", post(duplicate::duplicate))
        .route("/{id}/versions", get(versions))
        .route("/{id}/versions/{version}/restore", post(restore_version))
        .route("/{id}/cut", post(cut))
        .route("/{id}/resume", post(resume))
        .route("/{id}/address", post(renew_address))
        .route("/{id}/withdraw", post(withdraw))
        .route("/{id}/draft", get(draft::site))
        .route("/{id}/draft/logo", get(draft::logo))
        .route("/{id}/draft/search", get(draft::search))
        .route("/{id}/draft/items/{key}", get(draft::item))
        .route("/{id}/draft/items/{key}/check", post(draft::check))
        .route("/{id}/draft/items/{key}/files/{*name}", get(draft::file))
        .route("/{id}/logo", put(put_logo).delete(delete_logo).layer(DefaultBodyLimit::max(MAX_LOGO + 64 * 1024)))
        .route("/{id}/logo/{file}", get(get_logo))
}

pub fn admin_routes() -> Router<AppState> {
    Router::new().route("/{id}/cut", post(admin_cut)).merge(domain::admin_routes())
}

// ---------------------------------------------------------------------------
// Apparence
// ---------------------------------------------------------------------------

fn default_theme() -> String {
    "nocturne".into()
}
fn default_accent() -> String {
    "theme".into()
}
fn default_menu() -> String {
    "left".into()
}
fn default_home() -> String {
    "first".into()
}
fn default_tiles() -> String {
    "flat".into()
}
fn yes() -> bool {
    true
}

/// Apparence guidée d'un portail : un thème de Looty, une couleur, un logo, l'accueil, le menu, le pied de page.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Appearance {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_accent")]
    pub accent: String,
    /// `left` : arborescence à gauche ; `top` : sections en haut.
    #[serde(default = "default_menu")]
    pub menu: String,
    /// `first` : premier document du menu ; `page` : `home_page` ; `tiles` : tuiles tirées des sections.
    #[serde(default = "default_home")]
    pub home: String,
    #[serde(default)]
    pub home_page: Option<Uuid>,
    /// Contenu d'une tuile. `flat` : les documents les moins profonds de la section ; `tree` : la même liste, dont les
    /// sous-sections et les documents qui en portent d'autres se déplient.
    #[serde(default = "default_tiles")]
    pub tiles: String,
    #[serde(default)]
    pub footer: String,
    /// Mention « Fait avec Looty ».
    #[serde(default = "yes")]
    pub credit: bool,
    #[serde(default)]
    pub logo: Option<Uuid>,
    /// Feuille de style libre : gardée ici, publiée et servie seulement si l'instance l'admet.
    #[serde(default)]
    pub css: String,
}

/// Feuille de style libre : rien n'y est chargé d'ailleurs (un visiteur ne contacte aucun autre site sans l'avoir
/// voulu). Les échappements sont refusés avec : ils cacheraient un `url(`.
fn css_ok(css: &str) -> bool {
    let c = css.to_ascii_lowercase();
    css.len() <= MAX_CSS
        && !["\\", "</", "@import", "image-set(", "image(", "src("].iter().any(|x| c.contains(x))
        && c.split("url(").skip(1).all(|u| u.trim_start().trim_start_matches(['"', '\'']).starts_with("data:image/"))
}

impl Appearance {
    pub fn read(v: &Value) -> Appearance {
        serde_json::from_value(v.clone()).unwrap_or_else(|_| serde_json::from_value(json!({})).expect("defaults"))
    }

    fn check(&self) -> ApiResult<()> {
        if !css_ok(&self.css) {
            return Err(ApiError::bad_request("portal_css"));
        }
        let ok = crate::theme::THEMES.contains(&self.theme.as_str())
            && crate::theme::ACCENTS.contains(&self.accent.as_str())
            && matches!(self.menu.as_str(), "left" | "top")
            && matches!(self.home.as_str(), "first" | "page" | "tiles")
            && matches!(self.tiles.as_str(), "flat" | "tree")
            && self.footer.chars().count() <= 500;
        if ok { Ok(()) } else { Err(ApiError::bad_request("invalid_value")) }
    }
}

// ---------------------------------------------------------------------------
// Portail et droits
// ---------------------------------------------------------------------------

/// Code secret d'une adresse : 22 caractères sans tiret (l'adresse est `<nom>-<code>`), plus de 128 bits.
fn new_code() -> String {
    const A: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz0123456789";
    let raw: [u8; 24] = rand::random();
    raw.iter().map(|b| A[*b as usize % A.len()] as char).collect()
}

/// Nom lisible de l'adresse, tiré du titre : lettres et chiffres sans accents, tirets.
pub fn slug(title: &str) -> String {
    let folded = crate::study::fold_answer(title);
    let s: String = folded.split(' ').map(|w| w.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
    let s: String = s.chars().take(60).collect();
    s.trim_matches('-').to_string()
}

/// Chemin de l'adresse publique : `/p/<nom>-<code>`.
pub fn address(title: &str, code: &str) -> String {
    let s = slug(title);
    if s.is_empty() { format!("/p/{code}") } else { format!("/p/{s}-{code}") }
}

/// Crée la fiche du portail porté par une page (création de la page faite par l'appelant).
pub async fn insert(pool: &PgPool, page: Uuid) -> ApiResult<()> {
    sqlx::query("INSERT INTO portals (page_id, code) VALUES ($1, $2) ON CONFLICT DO NOTHING").bind(page).bind(new_code()).execute(pool).await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct PortalRow {
    title: String,
    private_to: Option<Uuid>,
    code: String,
    /// Ouvert aux visiteurs (`portal_open`).
    online: bool,
    /// Plus en ligne parce que sa date de fin est passée.
    ended: bool,
    closes_at: Option<DateTime<Utc>>,
    copies: bool,
    indexed: bool,
    comments: bool,
    contributions: bool,
    must_publish: bool,
    current_version: Option<Uuid>,
    access_mode: String,
    appearance: Value,
    published_at: Option<DateTime<Utc>>,
    published_by: Option<String>,
    cut_at: Option<DateTime<Utc>>,
}

async fn row(pool: &PgPool, id: Uuid) -> ApiResult<PortalRow> {
    sqlx::query_as(
        "SELECT p.title, p.private_to, r.code, portal_open(r) AS online, r.online AND NOT portal_open(r) AS ended, r.closes_at, r.copies, r.indexed, r.comments, r.contributions, r.must_publish, r.current_version, r.access_mode, r.appearance, r.published_at, r.cut_at,
                (SELECT name FROM users u WHERE u.id = r.published_by) AS published_by
         FROM portals r JOIN pages p ON p.id = r.page_id WHERE r.page_id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(ApiError::NotFound)
}

struct Rights {
    compose: bool,
    publish: bool,
    cut: bool,
    /// Administre l'espace.
    admin: bool,
}

/// Droits sur le portail ; introuvable pour qui ne peut pas lire sa page.
async fn rights(pool: &PgPool, user: &AuthUser, ws: Uuid, id: Uuid) -> ApiResult<Rights> {
    let (pws, _, lv) = crate::access::require_page_level(pool, user, id, level::READ).await?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM portals WHERE page_id = $1)").bind(id).fetch_one(pool).await?;
    if pws != ws || !exists {
        return Err(ApiError::NotFound);
    }
    let perms = member_perms(pool, user.id, ws).await?.map(|(_, p)| p);
    let compose = lv >= level::EDIT;
    let publish = compose && perms.is_some_and(|p| p.share);
    Ok(Rights { compose, publish, cut: publish || perms.is_some_and(|p| p.admin), admin: perms.is_some_and(|p| p.admin) })
}

async fn require_compose(pool: &PgPool, user: &AuthUser, ws: Uuid, id: Uuid) -> ApiResult<Rights> {
    let r = rights(pool, user, ws, id).await?;
    if r.compose { Ok(r) } else { Err(ApiError::Forbidden) }
}

async fn require_publish(pool: &PgPool, user: &AuthUser, ws: Uuid, id: Uuid) -> ApiResult<()> {
    if rights(pool, user, ws, id).await?.publish { Ok(()) } else { Err(ApiError::Forbidden) }
}

/// Espace d'un document (page ou entraînement) que la personne peut modifier ; `None` : elle ne le peut pas.
async fn editable_source(pool: &PgPool, user: &AuthUser, kind: &str, id: Uuid) -> ApiResult<Option<Uuid>> {
    let r = match kind {
        "page" => crate::access::require_page_write(pool, user, id).await.map(|(w, _)| w),
        "study" => crate::study::load(pool, user, id, crate::study::SetAccess::Edit).await.map(|(s, _)| s.workspace_id),
        _ => return Ok(None),
    };
    match r {
        Ok(w) => Ok(Some(w)),
        Err(ApiError::NotFound | ApiError::Forbidden) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Espace d'un document et niveau de la personne, corbeille comprise ; `None` : il n'existe plus.
async fn source_level(pool: &PgPool, user: Uuid, kind: &str, id: Uuid) -> ApiResult<Option<(Uuid, u8)>> {
    if kind == "page" {
        return crate::access::page_level_trash_included(pool, user, id).await;
    }
    let row: Option<(Uuid, Option<Uuid>)> = sqlx::query_as("SELECT workspace_id, private_to FROM study_sets WHERE id = $1").bind(id).fetch_optional(pool).await?;
    let Some((ws, private)) = row.filter(|_| kind == "study") else { return Ok(None) };
    Ok(Some((
        ws,
        match crate::study::resolve_access(private, user, member_perms(pool, user, ws).await?) {
            crate::study::SetAccess::None => level::NONE,
            crate::study::SetAccess::View => level::READ,
            crate::study::SetAccess::Edit => level::EDIT,
        },
    )))
}

/// La personne peut-elle connaître le titre de ce document ? Un fichier du portail, ou un document supprimé de
/// l'espace du portail, n'a plus rien à cacher (celui d'un autre espace a quitté les versions avec lui).
async fn reads_source(pool: &PgPool, user: Uuid, kind: &str, id: Uuid) -> ApiResult<bool> {
    Ok(source_level(pool, user, kind, id).await?.is_none_or(|(_, lv)| lv >= level::READ))
}

/// Parmi ces clés publiques, celles des documents que la personne ne peut pas lire.
async fn unreadable_keys(pool: &PgPool, user: Uuid, portal: Uuid, keys: Vec<String>) -> ApiResult<HashSet<String>> {
    let rows: Vec<(String, String, Uuid)> = sqlx::query_as("SELECT key, kind, source_id FROM portal_keys WHERE portal_id = $1 AND key = ANY($2) AND kind IN ('page', 'study')").bind(portal).bind(keys).fetch_all(pool).await?;
    let mut out = HashSet::new();
    for (key, kind, source) in rows {
        if !reads_source(pool, user, &kind, source).await? {
            out.insert(key);
        }
    }
    Ok(out)
}

/// Espace d'origine à noter pour un document de `source` relié à un portail de `ws` ; `None` : le même espace.
async fn may_show_from(pool: &PgPool, user: &AuthUser, ws: Uuid, source: Uuid) -> ApiResult<Option<Uuid>> {
    if source == ws {
        return Ok(None);
    }
    match build::origin(pool, user.id, ws, source).await?.ok_or(ApiError::NotFound)?.blocked {
        None => Ok(Some(source)),
        Some("personal_space") => Err(ApiError::bad_request("portal_personal_space")),
        Some(_) => Err(ApiError::Forbidden),
    }
}

/// Remettre en ligne, revenir en arrière ou ouvrir plus largement un portail montre de nouveau ses documents : pour
/// ceux d'un autre espace, il y faut les droits de les publier. `except` : version dont le contenu est déjà en ligne.
async fn require_foreign_rights(pool: &PgPool, user: &AuthUser, ws: Uuid, version: Option<Uuid>, except: Option<Uuid>) -> ApiResult<()> {
    let rows: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT DISTINCT i.kind, i.source_id FROM portal_items i
         WHERE i.version_id = $1 AND i.kind IN ('page', 'study')
           AND COALESCE((SELECT workspace_id FROM pages_all WHERE id = i.source_id), (SELECT workspace_id FROM study_sets WHERE id = i.source_id), $2) <> $2
           AND NOT EXISTS (SELECT 1 FROM portal_items x WHERE x.version_id = $3 AND x.kind = i.kind AND x.source_id = i.source_id AND x.content_hash = i.content_hash)",
    )
    .bind(version)
    .bind(ws)
    .bind(except)
    .fetch_all(pool)
    .await?;
    for (kind, source) in rows {
        let ok = match source_level(pool, user.id, &kind, source).await? {
            Some((w, lv)) if lv >= level::EDIT => may_show_from(pool, user, ws, w).await.is_ok(),
            _ => false,
        };
        if !ok {
            return Err(ApiError::Conflict("portal_foreign_rights".into()));
        }
    }
    Ok(())
}

async fn changed(state: &AppState, ws: Uuid, id: Uuid) {
    state.emit(ws, json!({ "type": "PORTAL_UPDATED", "page_id": id })).await;
}

/// Autres espaces dont ce portail garde des documents.
async fn origins_of(pool: &PgPool, ws: Uuid, id: Uuid) -> ApiResult<HashSet<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT w FROM (SELECT COALESCE((SELECT workspace_id FROM pages_all WHERE id = i.source_id), (SELECT workspace_id FROM study_sets WHERE id = i.source_id)) AS w
         FROM portal_items i WHERE i.portal_id = $1 AND i.kind IN ('page', 'study')) x WHERE w <> $2",
    )
    .bind(id)
    .bind(ws)
    .fetch_all(pool)
    .await?
    .into_iter()
    .collect())
}

/// Prévient ces espaces que ce que montrent des portails d'ailleurs a changé : ni lequel, ni quel document.
async fn tell(state: &AppState, spaces: impl IntoIterator<Item = Uuid>) {
    for w in spaces {
        state.emit(w, json!({ "type": "PORTAL_SHOWING_UPDATED" })).await;
    }
}

async fn changed_online(state: &AppState, ws: Uuid, id: Uuid) -> ApiResult<()> {
    changed(state, ws, id).await;
    tell(state, origins_of(&state.pool, ws, id).await?).await;
    Ok(())
}

async fn touch(pool: &PgPool, id: Uuid) -> ApiResult<()> {
    sqlx::query("UPDATE portals SET updated_at = NOW() WHERE page_id = $1").bind(id).execute(pool).await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Composition
// ---------------------------------------------------------------------------

/// Le portail en préparation : structure, état en ligne, apparence, droits de la personne.
async fn overview(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Value>> {
    let pool = &state.pool;
    let r = rights(pool, &user, ws, id).await?;
    let p = row(pool, id).await?;
    if r.compose {
        build::sync_own_pages(pool, id, &Space::load(pool, user.id, ws).await?).await?;
    }
    let nodes = build::nodes_of(pool, id).await?;
    let space = Space::for_portal(pool, user.id, ws, &nodes).await?;
    let own: HashSet<Uuid> = space.below(id).into_iter().collect();
    let files = files::of(pool, id).await?;
    let sets = build::studies_of(pool, user.id, ws, &nodes).await?;
    let out: Vec<Value> = nodes.iter().map(|n| node_json(n, &space, &own, &files, &sets)).collect();
    let number: Option<i32> = match p.current_version {
        Some(v) => sqlx::query_scalar("SELECT number FROM portal_versions WHERE id = $1").bind(v).fetch_optional(pool).await?,
        None => None,
    };
    let q = store::quota(pool, ws).await?;
    // Accueil sur un document que la personne ne peut pas lire : son identifiant n'est pas dit (`update` le garde).
    let mut look = Appearance::read(&p.appearance);
    look.home_page = look.home_page.filter(|h| space.reads(*h));
    Ok(Json(json!({
        "id": id,
        "title": p.title,
        "personal": p.private_to.is_some(),
        "can_edit": r.compose,
        "can_publish": r.publish,
        "can_cut": r.cut,
        "online": p.online,
        "ended": p.ended,
        "closes_at": p.closes_at,
        "copies": p.copies,
        "indexed": p.indexed,
        "comments": p.comments,
        "contributions": p.contributions,
        "messages_pending": if r.compose { messages::pending(pool, id).await? } else { 0 },
        "css_allowed": crate::admin::portals_custom_css(pool).await?,
        "must_publish": p.must_publish,
        "version": number,
        "published_at": p.published_at,
        "published_by": p.published_by,
        "cut_at": p.cut_at,
        // L'adresse secrète n'est donnée qu'à qui compose ; un lecteur ouvre la version en ligne.
        "url": (p.online || r.compose).then(|| format!("{}{}", state.base_url.trim_end_matches('/'), address(&p.title, &p.code))),
        // Domaine attribué par l'administrateur de l'instance : public, donc montré à qui voit le portail.
        "domain": domain::describe(&state, id).await?,
        "can_set_domain": user.is_super_admin && !state.demo,
        "access": access::describe(pool, id, r.compose).await?,
        "appearance": look,
        "nodes": out,
        "quota": { "used": q.used, "limit": q.limit, "can_change": r.admin },
    })))
}

/// Un élément de la structure, sans rien dire d'un document que la personne ne peut pas lire : ni son titre dans le
/// portail, ni l'espace d'où il vient.
fn node_json(n: &Node, space: &Space, own: &HashSet<Uuid>, files: &HashMap<Uuid, build::FileRef>, sets: &HashMap<Uuid, build::StudyRef>) -> Value {
    let mut v = json!({
        "id": n.id, "parent_id": n.parent_id, "position": n.position, "kind": n.kind, "title": n.title, "hidden": n.hidden,
        "with_subpages": n.with_subpages, "offer_sources": n.offer_sources, "runnable": n.runnable, "on_home": n.on_home, "icon": build::emoji(n.icon.as_deref()),
        "type": n.kind, "readable": true, "own": false,
    });
    let foreign = n.source_workspace.filter(|w| *w != space.ws);
    // Peut-elle en connaître le titre ? Vrai aussi pour un document à la corbeille qu'elle pouvait lire.
    let mut known = true;
    if let ("page", Some(t)) = (n.kind.as_str(), n.target_id) {
        let page = space.page(t).filter(|_| space.level(t) >= level::READ);
        known = space.reads(t);
        v["own"] = json!(own.contains(&t));
        v["readable"] = json!(page.is_some());
        if let Some(p) = page {
            v["target_id"] = json!(t);
            v["source_title"] = json!(p.title);
            v["type"] = json!(p.view().unwrap_or("page"));
            v["can_edit"] = json!(space.level(t) >= level::EDIT);
            v["subpages"] = json!(space.children.get(&Some(t)).map(Vec::len).unwrap_or(0));
            if v["icon"].is_null() {
                v["icon"] = json!(build::emoji(p.icon.as_deref()));
            }
        }
    }
    if let ("study", Some(t)) = (n.kind.as_str(), n.target_id) {
        known = sets.get(&t).map_or(foreign.is_none(), |s| s.level >= level::READ);
        let set = sets.get(&t).filter(|s| known && !matches!(s.gone, Some("moved" | "trashed")));
        v["readable"] = json!(set.is_some());
        if let Some(s) = set {
            v["target_id"] = json!(t);
            v["source_title"] = json!(s.title);
            v["can_edit"] = json!(s.level >= level::EDIT);
        }
    }
    if let Some(f) = n.target_id.filter(|_| n.kind == "file").and_then(|t| files.get(&t)) {
        v["source_title"] = json!(f.name);
        v["size"] = json!(f.size);
    }
    if !known {
        for k in ["title", "icon"] {
            v[k] = Value::Null;
        }
    } else if let Some(o) = foreign.and_then(|w| space.origins.get(&w)) {
        v["workspace"] = json!(o);
    }
    v
}

#[derive(Deserialize)]
struct UpdateReq {
    appearance: Option<Appearance>,
}

async fn update(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, Json(b): Json<UpdateReq>) -> ApiResult<StatusCode> {
    require_compose(&state.pool, &user, ws, id).await?;
    if let Some(mut a) = b.appearance {
        a.check()?;
        // Le logo ne change que par son envoi : un identifiant d'un autre portail ne passe pas ici.
        let before = Appearance::read(&row(&state.pool, id).await?.appearance);
        a.logo = before.logo;
        if a.home == "page" && a.home_page.is_none() {
            a.home_page = before.home_page;
        }
        sqlx::query("UPDATE portals SET appearance = $2, updated_at = NOW() WHERE page_id = $1").bind(id).bind(json!(a)).execute(&state.pool).await?;
    }
    changed(&state, ws, id).await;
    Ok(StatusCode::NO_CONTENT)
}

fn clean_title(t: &str) -> ApiResult<Option<String>> {
    let t = t.trim();
    if t.chars().count() > 200 {
        return Err(ApiError::bad_request("title_too_long"));
    }
    Ok((!t.is_empty()).then(|| t.to_string()))
}

#[derive(Deserialize)]
struct AddNode {
    kind: String,
    target_id: Option<Uuid>,
    title: Option<String>,
    parent_id: Option<Uuid>,
    #[serde(default)]
    with_subpages: bool,
}

/// Le parent est un élément de ce portail, et la profondeur reste raisonnable.
async fn check_parent(pool: &PgPool, id: Uuid, node: Option<Uuid>, parent: Option<Uuid>) -> ApiResult<()> {
    let Some(parent) = parent else { return Ok(()) };
    let parents: HashMap<Uuid, Option<Uuid>> = sqlx::query_as::<_, (Uuid, Option<Uuid>)>("SELECT id, parent_id FROM portal_nodes WHERE portal_id = $1").bind(id).fetch_all(pool).await?.into_iter().collect();
    let (mut cur, mut depth) = (Some(parent), 0);
    while let Some(c) = cur {
        if Some(c) == node || depth >= build::MAX_DEPTH {
            return Err(ApiError::bad_request("invalid_parent"));
        }
        cur = *parents.get(&c).ok_or_else(|| ApiError::bad_request("invalid_parent"))?;
        depth += 1;
    }
    Ok(())
}

/// Espaces, autres que celui du portail, dont la personne peut relier des documents. Aucun si l'un des deux est
/// un espace personnel.
async fn sources(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, limits: Option<Extension<TokenSpaces>>) -> ApiResult<Json<Value>> {
    let pool = &state.pool;
    require_compose(pool, &user, ws, id).await?;
    let all: Vec<Uuid> = sqlx::query_scalar("SELECT w.id FROM workspaces w JOIN workspace_members m ON m.workspace_id = w.id WHERE m.user_id = $1 AND w.id <> $2 ORDER BY lower(w.name), w.id").bind(user.id.to_string()).bind(ws).fetch_all(pool).await?;
    let mut out = Vec::new();
    for w in all.into_iter().filter(|w| limits.as_ref().is_none_or(|l| l.0 .0.contains(w))) {
        out.extend(build::origin(pool, user.id, ws, w).await?.filter(|o| o.blocked.is_none()));
    }
    Ok(Json(json!(out)))
}

/// Ajoute une section, ou relie un document que la personne peut modifier (et partager, s'il est d'un autre espace).
async fn add_node(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, limits: Option<Extension<TokenSpaces>>, Json(b): Json<AddNode>) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = &state.pool;
    require_compose(pool, &user, ws, id).await?;
    check_parent(pool, id, None, b.parent_id).await?;
    let title = clean_title(b.title.as_deref().unwrap_or(""))?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM portal_nodes WHERE portal_id = $1").bind(id).fetch_one(pool).await?;
    if count >= MAX_NODES {
        return Err(ApiError::bad_request("portal_too_many_items"));
    }
    let from = match (b.kind.as_str(), b.target_id) {
        ("section", None) if title.is_some() => None,
        ("page", Some(t)) => check_link(&state, &user, ws, id, t).await?,
        ("study", Some(t)) => {
            let (set, _) = crate::study::load(pool, &user, t, crate::study::SetAccess::Edit).await?;
            if set.private_to.is_some() {
                return Err(ApiError::bad_request("portal_personal_item"));
            }
            may_show_from(pool, &user, ws, set.workspace_id).await?
        }
        _ => return Err(ApiError::bad_request("invalid_value")),
    };
    if from.is_some_and(|w| limits.is_some_and(|l| !l.0 .0.contains(&w))) {
        return Err(ApiError::Forbidden);
    }
    let node: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO portal_nodes (portal_id, parent_id, kind, target_id, title, with_subpages, source_workspace, position)
         VALUES ($1, $2, $3, $4, $5, $6, $7, (SELECT COALESCE(MAX(position), 0) + 65536 FROM portal_nodes WHERE portal_id = $1 AND parent_id IS NOT DISTINCT FROM $2))
         ON CONFLICT DO NOTHING RETURNING id",
    )
    .bind(id)
    .bind(b.parent_id)
    .bind(&b.kind)
    .bind(b.target_id)
    .bind(title)
    .bind(b.with_subpages && b.kind == "page")
    .bind(from)
    .fetch_optional(pool)
    .await?;
    let node = node.ok_or_else(|| ApiError::Conflict("portal_already_linked".into()))?;
    if let Some(t) = b.target_id {
        // Relié de nouveau à la main : un ancien retrait ne compte plus.
        sqlx::query("DELETE FROM portal_exclusions WHERE portal_id = $1 AND page_id = $2").bind(id).bind(t).execute(pool).await?;
    }
    touch(pool, id).await?;
    changed(&state, ws, id).await;
    Ok((StatusCode::CREATED, Json(json!({ "id": node }))))
}

/// Une page peut être reliée si elle n'est pas personnelle, se publie, et que la personne la modifie ; d'un autre
/// espace, si elle peut aussi la partager. Rend cet autre espace.
async fn check_link(state: &AppState, user: &AuthUser, ws: Uuid, portal: Uuid, page: Uuid) -> ApiResult<Option<Uuid>> {
    let source = editable_source(&state.pool, user, "page", page).await?.ok_or(ApiError::Forbidden)?;
    let from = may_show_from(&state.pool, user, ws, source).await?;
    let space = Space::load(&state.pool, user.id, source).await?;
    let p = space.pages.get(&page).ok_or(ApiError::NotFound)?;
    if p.private_to.is_some() {
        return Err(ApiError::bad_request("portal_personal_item"));
    }
    if page == portal || p.view().is_none() {
        return Err(ApiError::bad_request("portal_unsupported"));
    }
    Ok(from)
}

/// Montrer davantage d'un document d'un autre espace demande les mêmes droits que le relier.
async fn may_widen(pool: &PgPool, user: &AuthUser, ws: Uuid, n: &Node) -> ApiResult<bool> {
    let (Some(_), Some(t)) = (n.source_workspace, n.target_id) else { return Ok(true) };
    let Some(source) = editable_source(pool, user, &n.kind, t).await? else { return Ok(false) };
    Ok(may_show_from(pool, user, ws, source).await.is_ok())
}

fn double_option<'de, D, T>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

#[derive(Deserialize)]
struct UpdateNode {
    title: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    parent_id: Option<Option<Uuid>>,
    position: Option<f64>,
    with_subpages: Option<bool>,
    offer_sources: Option<bool>,
    runnable: Option<bool>,
    hidden: Option<bool>,
    on_home: Option<bool>,
}

async fn node_of(pool: &PgPool, id: Uuid, node: Uuid) -> ApiResult<Node> {
    build::nodes_of(pool, id).await?.into_iter().find(|n| n.id == node).ok_or(ApiError::NotFound)
}

async fn update_node(State(state): State<AppState>, user: AuthUser, Path((ws, id, node)): Path<(Uuid, Uuid, Uuid)>, Json(b): Json<UpdateNode>) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    require_compose(pool, &user, ws, id).await?;
    let n = node_of(pool, id, node).await?;
    if let Some(p) = b.parent_id {
        check_parent(pool, id, Some(node), p).await?;
    }
    let title = b.title.as_deref().map(clean_title).transpose()?;
    if n.kind == "section" && title == Some(None) {
        return Err(ApiError::bad_request("invalid_value"));
    }
    if [b.with_subpages, b.offer_sources, b.runnable].contains(&Some(true)) && !may_widen(pool, &user, ws, &n).await? {
        return Err(ApiError::Forbidden);
    }
    if b.position.is_some_and(|p| !p.is_finite()) {
        return Err(ApiError::bad_request("invalid_value"));
    }
    sqlx::query(
        "UPDATE portal_nodes SET title = CASE WHEN $2 THEN $3 ELSE title END, parent_id = CASE WHEN $4 THEN $5 ELSE parent_id END,
            position = COALESCE($6, position), with_subpages = COALESCE($7, with_subpages), hidden = COALESCE($8, hidden), offer_sources = COALESCE($9, offer_sources), runnable = COALESCE($10, runnable), on_home = COALESCE($11, on_home) WHERE id = $1",
    )
    .bind(node)
    .bind(title.is_some())
    .bind(title.flatten())
    .bind(b.parent_id.is_some())
    .bind(b.parent_id.flatten())
    .bind(b.position)
    .bind(b.with_subpages.filter(|_| n.kind == "page"))
    .bind(b.hidden)
    .bind(b.offer_sources.filter(|_| n.kind == "page"))
    .bind(b.runnable.filter(|_| n.kind == "page"))
    .bind(b.on_home)
    .execute(pool)
    .await?;
    touch(pool, id).await?;
    changed(&state, ws, id).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Retire un élément de la structure (la version en ligne ne change qu'à la prochaine publication). Ce qu'il
/// portait remonte d'un cran. Une page propre se masque ou se supprime comme une page : elle reviendrait sinon.
async fn remove_node(State(state): State<AppState>, user: AuthUser, Path((ws, id, node)): Path<(Uuid, Uuid, Uuid)>) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    require_compose(pool, &user, ws, id).await?;
    let n = node_of(pool, id, node).await?;
    if let ("page", Some(t)) = (n.kind.as_str(), n.target_id) {
        if Space::load(pool, user.id, ws).await?.below(id).contains(&t) {
            return Err(ApiError::Conflict("portal_own_page".into()));
        }
    }
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE portal_nodes SET parent_id = $2 WHERE parent_id = $1").bind(node).bind(n.parent_id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM portal_nodes WHERE id = $1").bind(node).execute(&mut *tx).await?;
    if n.kind == "file" {
        sqlx::query("DELETE FROM portal_files WHERE id = $1 AND portal_id = $2 AND role = 'file'").bind(n.target_id).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    if n.kind == "file" {
        store::collect(pool, id).await?;
    }
    touch(pool, id).await?;
    changed(&state, ws, id).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct OptionsReq {
    /// Moment où le portail cesse de répondre ; `null` : pas de fin.
    #[serde(default, deserialize_with = "double_option")]
    closes_at: Option<Option<DateTime<Utc>>>,
    copies: Option<bool>,
    /// Les moteurs de recherche peuvent l'indexer (portail ouvert à qui a l'adresse seulement).
    indexed: Option<bool>,
    /// Commentaires des visiteurs, affichés après validation ; dépôt de messages et de fichiers.
    comments: Option<bool>,
    contributions: Option<bool>,
    /// L'adresse habituelle mène les visiteurs au domaine du portail, s'il en a un.
    domain_redirect: Option<bool>,
}

/// Date de fin, copies, référencement et messages des visiteurs : effet immédiat, sans nouvelle publication.
async fn put_options(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, Json(b): Json<OptionsReq>) -> ApiResult<StatusCode> {
    require_publish(&state.pool, &user, ws, id).await?;
    if b.closes_at.flatten().is_some_and(|c| c <= Utc::now()) {
        return Err(ApiError::bad_request("portal_end_past"));
    }
    let p = row(&state.pool, id).await?;
    if b.indexed == Some(true) && p.access_mode != "link" {
        return Err(ApiError::bad_request("portal_index_link_only"));
    }
    let later = b.closes_at.is_some_and(|c| p.closes_at.is_some_and(|old| c.is_none_or(|c| c > old)));
    if (p.online || p.ended) && (later || b.indexed == Some(true) || b.copies == Some(true)) {
        require_foreign_rights(&state.pool, &user, ws, p.current_version, None).await?;
    }
    sqlx::query("UPDATE portals SET closes_at = CASE WHEN $2 THEN $3 ELSE closes_at END, copies = COALESCE($4, copies), indexed = COALESCE($5, indexed), comments = COALESCE($6, comments), contributions = COALESCE($7, contributions), domain_redirect = COALESCE($8, domain_redirect), updated_at = NOW() WHERE page_id = $1")
        .bind(id)
        .bind(b.closes_at.is_some())
        .bind(b.closes_at.flatten())
        .bind(b.copies)
        .bind(b.indexed)
        .bind(b.comments)
        .bind(b.contributions)
        .bind(b.domain_redirect)
        .execute(&state.pool)
        .await?;
    changed(&state, ws, id).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct SettingsReq {
    quota_mb: i32,
}

/// Place des portails de l'espace, réglée par ses administrateurs.
async fn put_settings(State(state): State<AppState>, user: AuthUser, Path(ws): Path<Uuid>, Json(b): Json<SettingsReq>) -> ApiResult<StatusCode> {
    crate::access::require_ws_admin(&state.pool, &user, ws).await?;
    if !(50..=1_000_000).contains(&b.quota_mb) {
        return Err(ApiError::bad_request("invalid_value"));
    }
    sqlx::query("UPDATE workspaces SET portal_quota_mb = $2 WHERE id = $1").bind(ws).bind(b.quota_mb).execute(&state.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Aperçu et publication
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
struct PreviewReq {
    /// Clés des documents décochés : ils gardent leur version en ligne.
    #[serde(default)]
    exclude: HashSet<String>,
}

/// Ce qui empêche de publier, dans l'ordre où le dire.
async fn blockers(state: &AppState, ws: Uuid, id: Uuid, plan: &build::Plan) -> ApiResult<Vec<&'static str>> {
    let p = row(&state.pool, id).await?;
    let q = store::quota(&state.pool, ws).await?;
    let mut out = Vec::new();
    if state.demo {
        out.push("demo");
    }
    if p.private_to.is_some() {
        out.push("personal");
    }
    if p.access_mode == "password" && !access::has_password(&state.pool, id).await? {
        out.push("no_password");
    }
    if p.access_mode != "accounts" && !crate::admin::portals_without_account(&state.pool).await? {
        out.push("accounts_required");
    }
    if p.closes_at.is_some_and(|c| c <= Utc::now()) {
        out.push("ended");
    }
    if plan.items.is_empty() {
        out.push("empty");
    }
    if q.used + plan.added_bytes > q.limit {
        out.push("quota");
    }
    Ok(out)
}

/// Aperçu de publication : ce qui change, ce qui sera exposé, ce qui est laissé de côté. Rien n'est écrit en ligne.
async fn preview(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, Json(b): Json<PreviewReq>) -> ApiResult<Json<Value>> {
    require_compose(&state.pool, &user, ws, id).await?;
    let plan = build::prepare(&state, &user, id, &b.exclude).await?;
    let mut counts: HashMap<&str, usize> = HashMap::new();
    count(&plan.entries, &mut counts);
    let changes = plan.site_changed || !plan.removed.is_empty() || counts.get("new").is_some_and(|n| *n > 0) || counts.get("changed").is_some_and(|n| *n > 0);
    Ok(Json(json!({
        "entries": plan.entries,
        "removed": plan.removed.iter().map(|b| json!({ "key": b.key, "title": b.title })).collect::<Vec<_>>(),
        "counts": counts,
        "site_changed": plan.site_changed,
        "changes": changes,
        "blockers": blockers(&state, ws, id, &plan).await?,
        "added_bytes": plan.added_bytes,
        "digest": plan.digest,
    })))
}

fn count(entries: &[build::Entry], into: &mut HashMap<&'static str, usize>) {
    for e in entries {
        let k = match e.status {
            Status::New => "new",
            Status::Changed => "changed",
            Status::Unchanged => "unchanged",
            Status::Kept => "kept",
            Status::LeftOut => "left_out",
            Status::Section => "section",
        };
        *into.entry(k).or_default() += 1;
        count(&e.children, into);
    }
}

#[derive(Deserialize)]
struct PublishReq {
    #[serde(default)]
    exclude: HashSet<String>,
    /// Empreinte de l'aperçu montré : si le portail a changé depuis, rien n'est publié.
    digest: String,
}

async fn publish(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, Json(b): Json<PublishReq>) -> ApiResult<Json<Value>> {
    if state.demo {
        return Err(ApiError::DemoUnavailable);
    }
    require_publish(&state.pool, &user, ws, id).await?;
    let plan = build::prepare(&state, &user, id, &b.exclude).await?;
    if plan.digest != b.digest {
        return Err(ApiError::Conflict("portal_changed".into()));
    }
    if let Some(b) = blockers(&state, ws, id, &plan).await?.first() {
        return Err(ApiError::bad_request(format!("portal_{b}")));
    }
    let before = origins_of(&state.pool, ws, id).await?;
    let number = write_version(&state.pool, &user, id, plan).await?;
    store::collect(&state.pool, id).await?;
    changed(&state, ws, id).await;
    tell(&state, before.union(&origins_of(&state.pool, ws, id).await?).copied()).await;
    let p = row(&state.pool, id).await?;
    // L'adresse à donner aux visiteurs : le domaine, sauf avec des comptes (la session est à l'adresse habituelle).
    let url = match domain::of(&state.pool, id).await?.filter(|_| p.access_mode != "accounts") {
        Some(d) => domain::url(&state, &d),
        None => format!("{}{}", state.base_url.trim_end_matches('/'), address(&p.title, &p.code)),
    };
    Ok(Json(json!({ "version": number, "url": url })))
}

/// Écrit et met en ligne la version préparée, d'un bloc. Un retrait arrivé entre-temps l'annule.
async fn write_version(pool: &PgPool, user: &AuthUser, id: Uuid, plan: build::Plan) -> ApiResult<i32> {
    let mut tx = pool.begin().await?;
    // Pages d'abord, portail ensuite : le même ordre que les déclencheurs, pour ne pas s'attendre l'un l'autre.
    // Lignes sources tenues jusqu'à la fin : une page rendue personnelle pendant la publication attend, puis son
    // déclencheur retire ce qui vient d'être écrit.
    // Une page passée dans un autre espace depuis l'aperçu n'y a pas été autorisée.
    let fresh = |kind: &str| -> HashMap<Uuid, Uuid> { plan.items.iter().filter(|i| i.kind == kind && i.content.is_some()).map(|i| (i.source, i.space)).collect() };
    let (pages, studies) = (fresh("page"), fresh("study"));
    type Held = (Uuid, Uuid, Option<Uuid>);
    let held: Vec<Held> = sqlx::query_as("SELECT id, workspace_id, private_to FROM pages_all WHERE id = ANY($1) AND deleted_at IS NULL ORDER BY id FOR SHARE").bind(pages.keys().copied().collect::<Vec<_>>()).fetch_all(&mut *tx).await?;
    let held_studies: Vec<Held> = sqlx::query_as("SELECT id, workspace_id, private_to FROM study_sets WHERE id = ANY($1) AND deleted_at IS NULL ORDER BY id FOR SHARE").bind(studies.keys().copied().collect::<Vec<_>>()).fetch_all(&mut *tx).await?;
    if held.len() != pages.len() || held_studies.len() != studies.len() || held.iter().any(|h| h.2.is_some() || pages.get(&h.0) != Some(&h.1)) || held_studies.iter().any(|h| h.2.is_some() || studies.get(&h.0) != Some(&h.1)) {
        return Err(ApiError::Conflict("portal_changed".into()));
    }
    let own: Option<Option<Uuid>> = sqlx::query_scalar("SELECT private_to FROM pages_all WHERE id = $1 AND deleted_at IS NULL FOR SHARE").bind(id).fetch_optional(&mut *tx).await?;
    if own != Some(None) {
        return Err(ApiError::Conflict("portal_changed".into()));
    }
    if store::lock(&mut tx, id).await? != plan.withdraw_rev {
        return Err(ApiError::Conflict("portal_changed".into()));
    }
    let number: i32 = sqlx::query_scalar("SELECT COALESCE(MAX(number), 0) + 1 FROM portal_versions WHERE portal_id = $1").bind(id).fetch_one(&mut *tx).await?;
    let version: Uuid = sqlx::query_scalar("INSERT INTO portal_versions (portal_id, number, site, published_by) VALUES ($1, $2, $3, $4) RETURNING id")
        .bind(id)
        .bind(number)
        .bind(&plan.site)
        .bind(user.id)
        .fetch_one(&mut *tx)
        .await?;
    if let Some(l) = &plan.logo {
        store::put(&mut tx, id, l).await?;
    }
    for i in &plan.items {
        if let Some(c) = &i.content {
            let new = sqlx::query("INSERT INTO portal_contents (portal_id, hash, body, text) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING")
                .bind(id)
                .bind(&i.hash)
                .bind(&c.body)
                .bind(c.text.replace('\0', ""))
                .execute(&mut *tx)
                .await?
                .rows_affected()
                > 0;
            for a in c.assets.iter().filter(|_| new) {
                store::put(&mut tx, id, a).await?;
                sqlx::query("INSERT INTO portal_assets (portal_id, content_hash, name, blob_hash, mime) VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING")
                    .bind(id)
                    .bind(&i.hash)
                    .bind(&a.name)
                    .bind(&a.hash)
                    .bind(&a.mime)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        sqlx::query("INSERT INTO portal_items (version_id, portal_id, key, kind, source_id, title, content_hash) VALUES ($1, $2, $3, $4, $5, $6, $7)")
            .bind(version)
            .bind(id)
            .bind(&i.key)
            .bind(&i.kind)
            .bind(i.source)
            .bind(&i.title)
            .bind(&i.hash)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE portals SET current_version = $2, online = TRUE, must_publish = FALSE, cut_at = NULL, published_at = NOW(), published_by = $3, updated_at = NOW() WHERE page_id = $1")
        .bind(id)
        .bind(version)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM portal_versions WHERE portal_id = $1 AND id <> $2 AND id NOT IN (SELECT id FROM portal_versions WHERE portal_id = $1 ORDER BY number DESC LIMIT $3)")
        .bind(id)
        .bind(version)
        .bind(KEEP_VERSIONS)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(number)
}

// ---------------------------------------------------------------------------
// En ligne, hors ligne, adresse, retrait
// ---------------------------------------------------------------------------

async fn take_offline(pool: &PgPool, id: Uuid) -> ApiResult<()> {
    sqlx::query("UPDATE portals SET online = FALSE, cut_at = NOW(), updated_at = NOW() WHERE page_id = $1 AND online").bind(id).execute(pool).await?;
    Ok(())
}

/// Coupe le portail : ses adresses ne répondent plus, aussitôt.
async fn cut(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>) -> ApiResult<StatusCode> {
    if !rights(&state.pool, &user, ws, id).await?.cut {
        return Err(ApiError::Forbidden);
    }
    take_offline(&state.pool, id).await?;
    changed_online(&state, ws, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Coupure par l'administrateur de l'instance, même sans être membre de l'espace.
async fn admin_cut(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> ApiResult<StatusCode> {
    crate::admin::require_super_admin(&user)?;
    let ws: Uuid = sqlx::query_scalar("SELECT p.workspace_id FROM portals r JOIN pages_all p ON p.id = r.page_id WHERE r.page_id = $1").bind(id).fetch_optional(&state.pool).await?.ok_or(ApiError::NotFound)?;
    take_offline(&state.pool, id).await?;
    changed_online(&state, ws, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Remet en ligne la version coupée, à la même adresse.
async fn resume(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>) -> ApiResult<StatusCode> {
    if state.demo {
        return Err(ApiError::DemoUnavailable);
    }
    require_publish(&state.pool, &user, ws, id).await?;
    let p = row(&state.pool, id).await?;
    if p.private_to.is_some() {
        return Err(ApiError::bad_request("portal_personal"));
    }
    if p.access_mode != "accounts" && !crate::admin::portals_without_account(&state.pool).await? {
        return Err(ApiError::bad_request("portal_accounts_required"));
    }
    if p.closes_at.is_some_and(|c| c <= Utc::now()) {
        return Err(ApiError::bad_request("portal_ended"));
    }
    require_foreign_rights(&state.pool, &user, ws, p.current_version, None).await?;
    let done = sqlx::query("UPDATE portals SET online = TRUE, cut_at = NULL, updated_at = NOW() WHERE page_id = $1 AND NOT must_publish AND current_version IS NOT NULL").bind(id).execute(&state.pool).await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::Conflict("portal_must_publish".into()));
    }
    changed_online(&state, ws, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Nouvelle adresse : l'ancienne ne répond plus.
async fn renew_address(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Value>> {
    require_publish(&state.pool, &user, ws, id).await?;
    let code: String = sqlx::query_scalar("UPDATE portals SET code = $2, updated_at = NOW() WHERE page_id = $1 RETURNING code").bind(id).bind(new_code()).fetch_one(&state.pool).await?;
    changed(&state, ws, id).await;
    let title = row(&state.pool, id).await?.title;
    Ok(Json(json!({ "url": format!("{}{}", state.base_url.trim_end_matches('/'), address(&title, &code)) })))
}

/// Versions gardées, la plus récente d'abord. Un retrait en a déjà ôté les documents retirés.
async fn versions(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Vec<Value>>> {
    require_compose(&state.pool, &user, ws, id).await?;
    let current = row(&state.pool, id).await?.current_version;
    let rows: Vec<(Uuid, i32, DateTime<Utc>, Option<String>, i64)> = sqlx::query_as(
        "SELECT v.id, v.number, v.created_at, u.name, (SELECT count(*) FROM portal_items i WHERE i.version_id = v.id)
         FROM portal_versions v LEFT JOIN users u ON u.id = v.published_by WHERE v.portal_id = $1 ORDER BY v.number DESC",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows.into_iter().map(|(v, n, at, by, items)| json!({ "id": v, "number": n, "published_at": at, "published_by": by, "items": items, "current": Some(v) == current })).collect()))
}

/// Retour en arrière : une version gardée redevient celle que lisent les visiteurs. Rien ne change dans l'espace.
async fn restore_version(State(state): State<AppState>, user: AuthUser, Path((ws, id, version)): Path<(Uuid, Uuid, Uuid)>) -> ApiResult<StatusCode> {
    if state.demo {
        return Err(ApiError::DemoUnavailable);
    }
    require_publish(&state.pool, &user, ws, id).await?;
    // Une version d'avant peut contenir un document d'un autre espace retiré depuis, ou son ancien texte.
    let p = row(&state.pool, id).await?;
    let kept: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM portal_versions WHERE id = $1 AND portal_id = $2)").bind(version).bind(id).fetch_one(&state.pool).await?;
    if kept && p.online {
        require_foreign_rights(&state.pool, &user, ws, Some(version), p.current_version).await?;
    }
    // Coupé, il le reste : revenir en arrière ne rouvre pas un portail.
    let done = sqlx::query("UPDATE portals SET current_version = $2, updated_at = NOW() WHERE page_id = $1 AND NOT must_publish AND EXISTS (SELECT 1 FROM portal_versions v WHERE v.id = $2 AND v.portal_id = $1)")
        .bind(id)
        .bind(version)
        .execute(&state.pool)
        .await?;
    if done.rows_affected() == 0 {
        return Err(if row(&state.pool, id).await?.must_publish { ApiError::Conflict("portal_must_publish".into()) } else { ApiError::NotFound });
    }
    changed_online(&state, ws, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct WithdrawReq {
    kind: String,
    source_id: Option<Uuid>,
    /// À défaut de `source_id` : la clé publique de l'élément (document que l'on ne peut plus lire).
    key: Option<String>,
}

/// Retire un document d'un portail, aussitôt et de toutes les versions gardées. Il suffit de pouvoir modifier le
/// document, même sans accès au portail ni à son espace (`ws` est alors celui du document) ; qui publie le portail
/// peut aussi le faire. À la corbeille, un document reste en ligne : on peut toujours l'en retirer.
async fn withdraw(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, Json(b): Json<WithdrawReq>) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    let publisher = match rights(pool, &user, ws, id).await {
        Ok(r) => r.publish,
        Err(ApiError::NotFound) => false,
        Err(e) => return Err(e),
    };
    let (kind, source) = match (b.source_id, &b.key) {
        (Some(s), _) => (b.kind.clone(), s),
        (None, Some(k)) if publisher => sqlx::query_as::<_, (String, Uuid)>("SELECT kind, source_id FROM portal_keys WHERE portal_id = $1 AND key = $2 AND kind <> 'section'")
            .bind(id)
            .bind(k)
            .fetch_optional(pool)
            .await?
            .ok_or(ApiError::NotFound)?,
        _ => return Err(ApiError::NotFound),
    };
    let home: Uuid = sqlx::query_scalar("SELECT p.workspace_id FROM portals r JOIN pages_all p ON p.id = r.page_id WHERE r.page_id = $1").bind(id).fetch_optional(pool).await?.ok_or(ApiError::NotFound)?;
    let place = source_level(pool, user.id, &kind, source).await?;
    if !publisher && !place.is_some_and(|(w, lv)| lv >= level::EDIT && (ws == w || ws == home)) {
        return Err(ApiError::NotFound);
    }
    let touched: Vec<Uuid> = sqlx::query_scalar("SELECT portal_withdraw($1, $2, $3, TRUE)").bind(&kind).bind(source).bind(id).fetch_all(pool).await?;
    if touched.is_empty() {
        return Err(ApiError::NotFound);
    }
    store::collect(pool, id).await?;
    changed(&state, home, id).await;
    tell(&state, place.map(|p| p.0).filter(|w| *w != home)).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Portails où ce document est en ligne (ou dans une version gardée), de cet espace ou d'un autre, pour qui peut le
/// modifier.
async fn showing(State(state): State<AppState>, user: AuthUser, Path((ws, kind, source)): Path<(Uuid, String, Uuid)>) -> ApiResult<Json<Vec<Value>>> {
    let pool = &state.pool;
    if editable_source(pool, &user, &kind, source).await? != Some(ws) {
        return Err(ApiError::NotFound);
    }
    let rows: Vec<(Uuid, Option<String>, bool, bool, String, Uuid, String)> = sqlx::query_as(
        "SELECT p.id, CASE WHEN p.private_to IS NULL OR p.private_to = $3 THEN p.title END, portal_open(r), EXISTS(SELECT 1 FROM portal_items i WHERE i.version_id = r.current_version AND i.kind = $1 AND i.source_id = $2), r.code, w.id, w.name
         FROM portals r JOIN pages p ON p.id = r.page_id JOIN workspaces w ON w.id = p.workspace_id
         WHERE EXISTS(SELECT 1 FROM portal_items i WHERE i.portal_id = r.page_id AND i.kind = $1 AND i.source_id = $2)
         ORDER BY p.title",
    )
    .bind(&kind)
    .bind(source)
    .bind(user.id)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::new();
    for (id, title, online, current, code, home, space) in rows {
        // La personne a le droit de savoir où son document est montré, même sans accès au portail.
        let readable = crate::access::page_level(pool, user.id, id).await?.2 >= level::READ;
        // L'adresse secrète d'un portail d'un autre espace n'est pas donnée à qui ne le voit pas.
        out.push(json!({ "id": id, "title": title, "online": online && current, "readable": readable, "workspace": (home != ws).then(|| json!({ "id": home, "name": space })),
            "url": (online && current && (home == ws || readable)).then(|| format!("{}{}", state.base_url.trim_end_matches('/'), address(title.as_deref().unwrap_or(""), &code))) }));
    }
    Ok(Json(out))
}

/// Portails en ligne (d'un espace, ou de l'instance), avec les liens publics de l'administration.
pub async fn online_list(state: &AppState, ws: Option<Uuid>) -> ApiResult<Vec<Value>> {
    type Row = (Uuid, String, Option<String>, String, String, Uuid, String, Option<DateTime<Utc>>, Option<String>, Option<String>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT p.id, p.title, p.icon, r.code, r.access_mode, w.id, w.name, r.published_at, u.name, (SELECT d.domain FROM portal_domains d WHERE d.portal_id = r.page_id)
         FROM portals r JOIN pages p ON p.id = r.page_id JOIN workspaces w ON w.id = p.workspace_id LEFT JOIN users u ON u.id = r.published_by
         WHERE portal_open(r) AND ($1::uuid IS NULL OR w.id = $1) ORDER BY r.published_at DESC LIMIT 500",
    )
    .bind(ws)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, title, icon, code, mode, wid, wname, at, by, domain)| {
            json!({ "id": id, "title": title, "icon": build::emoji(icon.as_deref()), "url": format!("{}{}", state.base_url.trim_end_matches('/'), address(&title, &code)), "access": mode,
                    "workspace_id": wid, "workspace_name": wname, "published_at": at, "published_by": by, "domain": domain.map(|d| json!({ "name": d, "url": domain::url(state, &d) })) })
        })
        .collect())
}

/// Documents de cet espace en ligne dans des portails d'autres espaces, pour ses administrateurs : lesquels, et où.
pub async fn shown_elsewhere(pool: &PgPool, ws: Uuid) -> ApiResult<Vec<Value>> {
    let rows: Vec<(String, Uuid, String, Uuid, String, String, String)> = sqlx::query_as(
        "SELECT * FROM (
            SELECT i.kind, i.source_id, COALESCE(g.title, s.title) AS doc, p.id, p.title, w.name, r.access_mode
            FROM portals r JOIN pages p ON p.id = r.page_id AND p.private_to IS NULL JOIN workspaces w ON w.id = p.workspace_id JOIN portal_items i ON i.version_id = r.current_version
            LEFT JOIN pages_all g ON i.kind = 'page' AND g.id = i.source_id LEFT JOIN study_sets s ON i.kind = 'study' AND s.id = i.source_id
            WHERE portal_open(r) AND COALESCE(g.workspace_id, s.workspace_id) = $1 AND p.workspace_id <> $1
         ) x ORDER BY lower(doc), title LIMIT 500",
    )
    .bind(ws)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(kind, source, doc, portal, title, space, mode)| json!({ "kind": kind, "source_id": source, "title": doc, "portal_id": portal, "portal_title": title, "workspace_name": space, "access": mode }))
        .collect())
}

// ---------------------------------------------------------------------------
// Logo
// ---------------------------------------------------------------------------

/// Images de logo acceptées (un SVG est servi en bac à sable, comme les envois).
fn logo_mime(name: &str) -> Option<&'static str> {
    crate::public_project::image_mime(name)
}

async fn put_logo(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, mut mp: Multipart) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    require_compose(pool, &user, ws, id).await?;
    while let Some(f) = mp.next_field().await.map_err(|e| ApiError::BadRequest(e.to_string()))? {
        let Some(name) = f.file_name().map(str::to_string) else { continue };
        let mime = logo_mime(&name).ok_or_else(|| ApiError::bad_request("portal_logo_type"))?;
        let data = f.bytes().await.map_err(|e| ApiError::BadRequest(e.to_string()))?;
        if data.is_empty() || data.len() > MAX_LOGO {
            return Err(ApiError::bad_request("portal_logo_size"));
        }
        let q = store::quota(pool, ws).await?;
        if q.used + data.len() as i64 > q.limit {
            return Err(ApiError::bad_request("portal_quota"));
        }
        let asset = store::Asset::bytes("logo", mime, data.to_vec());
        let mut look = Appearance::read(&row(pool, id).await?.appearance);
        let mut tx = pool.begin().await?;
        store::lock(&mut tx, id).await?;
        store::put(&mut tx, id, &asset).await?;
        sqlx::query("DELETE FROM portal_files WHERE portal_id = $1 AND role = 'logo'").bind(id).execute(&mut *tx).await?;
        let file: Uuid = sqlx::query_scalar("INSERT INTO portal_files (portal_id, name, mime, size, hash, role, created_by) VALUES ($1, $2, $3, $4, $5, 'logo', $6) RETURNING id")
            .bind(id)
            .bind(name.chars().take(200).collect::<String>())
            .bind(mime)
            .bind(asset.size)
            .bind(&asset.hash)
            .bind(user.id)
            .fetch_one(&mut *tx)
            .await?;
        look.logo = Some(file);
        sqlx::query("UPDATE portals SET appearance = $2, updated_at = NOW() WHERE page_id = $1").bind(id).bind(json!(look)).execute(&mut *tx).await?;
        tx.commit().await?;
        store::collect(pool, id).await?;
        changed(&state, ws, id).await;
        return Ok(StatusCode::NO_CONTENT);
    }
    Err(ApiError::bad_request("no_file"))
}

async fn delete_logo(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    require_compose(pool, &user, ws, id).await?;
    let mut look = Appearance::read(&row(pool, id).await?.appearance);
    look.logo = None;
    sqlx::query("DELETE FROM portal_files WHERE portal_id = $1 AND role = 'logo'").bind(id).execute(pool).await?;
    sqlx::query("UPDATE portals SET appearance = $2, updated_at = NOW() WHERE page_id = $1").bind(id).bind(json!(look)).execute(pool).await?;
    store::collect(pool, id).await?;
    changed(&state, ws, id).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Logo en préparation, pour qui lit la page du portail.
async fn get_logo(State(state): State<AppState>, user: AuthUser, Path((ws, id, file)): Path<(Uuid, Uuid, Uuid)>, headers: axum::http::HeaderMap) -> ApiResult<axum::response::Response> {
    rights(&state.pool, &user, ws, id).await?;
    let (hash, mime): (String, String) = sqlx::query_as("SELECT hash, mime FROM portal_files WHERE id = $1 AND portal_id = $2 AND role = 'logo'").bind(file).bind(id).fetch_optional(&state.pool).await?.ok_or(ApiError::NotFound)?;
    crate::upload::serve_path(&store::blob(id, &hash), &mime, &hash, None, false, &headers).await
}
