//! Ce que lit un visiteur (ADR 0028). Toutes ses requêtes (page, image, fichier, entraînement) passent par une
//! seule porte, `gate` : le portail est-il en ligne, et cette personne y entre-t-elle ? Une route ne reçoit
//! ensuite que la `Visit` de la version en ligne et n'y cherche que ses propres éléments : rien d'autre n'est
//! lu dans l'espace, même avec un identifiant ou un nom de fichier deviné.

use axum::{
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post},
    Extension, Json, Router,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

use super::domain::{self, AtDomain, Door};
use super::{html, messages, sites, store, visits};
use crate::access::{level, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Une visite admise : la version en ligne au moment de la requête.
#[derive(Clone, Debug)]
pub struct Visit {
    pub(super) portal: Uuid,
    pub(super) version: Uuid,
    code: String,
    /// Venue par le domaine du portail : ses adresses y commencent à la racine.
    at_domain: bool,
    title: String,
    user: Option<Uuid>,
    /// Entré par le mot de passe : la version de celui-ci.
    password_rev: Option<i32>,
    /// Lecture à compter ; pas celle qui remplit une copie (`?copy=1`).
    counted: bool,
}

/// `/api/portals/{code}/…`. Toute route ajoutée ici est derrière la porte (`route_layer` les couvre toutes).
pub fn routes(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/{code}", get(site))
        .route("/{code}/logo", get(logo))
        .route("/{code}/search", get(find))
        .route("/{code}/copy", get(copy))
        .route("/{code}/items/{key}", get(item))
        .route("/{code}/items/{key}/check", post(check))
        .route("/{code}/items/{key}/files/{*name}", get(file))
        .route("/{code}/items/{key}/comments", get(messages::comments).post(messages::comment))
        .route("/{code}/contributions", post(messages::contribute).layer(DefaultBodyLimit::max(messages::MAX_FILE + 256 * 1024)))
        .route_layer(axum::middleware::from_fn_with_state(state, gate))
        // Site figé : bac à sable sans cookies, qui passe par `admit` avec son laissez-passer.
        .route("/{code}/sites/{key}/{pass}/{*path}", get(sites::serve))
        // Seule route sans contrôle d'entrée : elle le donne (`access::unlock`).
        .route("/{code}/unlock", post(super::access::unlock))
}

/// Comment savoir que le mot de passe a été donné : le cookie de cet appareil, ou un laissez-passer (`sites`).
pub(super) enum Opened<'a> {
    Cookies(&'a HeaderMap),
    Rev(Option<i32>),
}

#[derive(Debug)]
pub(super) enum Refusal {
    /// Inconnu, coupé, à la corbeille : rien ne les distingue.
    NotFound,
    /// En ligne, mais il faut dire qui l'on est : le mot de passe, ou un compte. Rien du contenu n'est donné, pas
    /// même le titre ; l'apparence sert à l'écran d'entrée.
    Closed { status: StatusCode, code: &'static str, look: Value },
    Internal(ApiError),
}

impl From<ApiError> for Refusal {
    fn from(e: ApiError) -> Self {
        match e {
            ApiError::NotFound => Refusal::NotFound,
            e => Refusal::Internal(e),
        }
    }
}
impl From<sqlx::Error> for Refusal {
    fn from(e: sqlx::Error) -> Self {
        ApiError::from(e).into()
    }
}

#[derive(sqlx::FromRow)]
struct Gate {
    page_id: Uuid,
    title: String,
    current_version: Option<Uuid>,
    access_mode: String,
    password_rev: i32,
    accounts_scope: String,
}

/// La seule règle d'entrée d'un portail.
pub(super) async fn admit(pool: &PgPool, user: Option<&AuthUser>, code: &str, opened: Opened<'_>) -> Result<Visit, Refusal> {
    // La vue `pages` écarte la corbeille ; un portail personnel n'est jamais servi.
    let g: Gate = sqlx::query_as(
        "SELECT r.page_id, p.title, r.current_version, r.access_mode, r.password_rev, r.accounts_scope FROM portals r JOIN pages p ON p.id = r.page_id
         WHERE r.code = $1 AND portal_open(r) AND p.private_to IS NULL",
    )
    .bind(code)
    .fetch_optional(pool)
    .await?
    .ok_or(Refusal::NotFound)?;
    let version = g.current_version.ok_or(Refusal::NotFound)?;
    let mut visit = Visit { portal: g.page_id, version, code: code.to_string(), at_domain: false, title: g.title, user: user.map(|u| u.id), password_rev: None, counted: true };
    let open = match (g.access_mode.as_str(), user) {
        ("link", _) => true,
        ("password", _) => {
            let given = match opened {
                Opened::Cookies(h) => super::access::unlocked(h, g.page_id, g.password_rev),
                Opened::Rev(r) => r == Some(g.password_rev),
            };
            visit.password_rev = given.then_some(g.password_rev);
            given
        }
        ("accounts", Some(_)) if g.accounts_scope == "instance" => true,
        ("accounts", Some(u)) => super::access::chosen(pool, g.page_id, u.id).await?,
        _ => false,
    };
    if open {
        return Ok(visit);
    }
    // Un membre qui voit le portail dans l'espace en ouvre toujours la version en ligne.
    if let Some(u) = user {
        if crate::access::page_level(pool, u.id, g.page_id).await?.2 >= level::READ {
            return Ok(visit);
        }
    }
    let look: Value = sqlx::query_scalar("SELECT jsonb_build_object('theme', site->'theme', 'accent', site->'accent') FROM portal_versions WHERE id = $1").bind(version).fetch_one(pool).await?;
    let (status, code) = match (g.access_mode.as_str(), user) {
        ("password", _) => (StatusCode::UNAUTHORIZED, "portal_password"),
        (_, None) => (StatusCode::UNAUTHORIZED, "portal_sign_in"),
        _ => (StatusCode::FORBIDDEN, "portal_no_access"),
    };
    Err(Refusal::Closed { status, code, look })
}

async fn gate(State(state): State<AppState>, user: Option<AuthUser>, at: Option<Extension<AtDomain>>, Path(params): Path<HashMap<String, String>>, mut req: Request, next: Next) -> Response {
    let door = Door::new(at, params.get("code").map(String::as_str).unwrap_or(""));
    let mut res = match admit(&state.pool, user.as_ref(), &door.code, Opened::Cookies(req.headers())).await {
        Ok(mut v) => {
            v.at_domain = door.at_domain;
            v.counted = !req.uri().query().is_some_and(|q| q.split('&').any(|p| p == "copy=1"));
            req.extensions_mut().insert(v);
            next.run(req).await
        }
        Err(Refusal::NotFound) => (StatusCode::NOT_FOUND, Json(json!({ "error": "not_found" }))).into_response(),
        Err(Refusal::Closed { status, code, look }) => {
            let mut body = json!({ "error": code, "look": look });
            // Comptes : la session est à l'adresse habituelle, c'est là qu'on entre.
            if door.at_domain && code == "portal_sign_in" {
                body["address"] = json!(format!("{}/p/{}", state.base_url.trim_end_matches('/'), door.code));
            }
            // Mot de passe : demandé directement là où il servira.
            if !door.at_domain && code == "portal_password" {
                match domain::redirect(&state, &door.code).await {
                    Ok(to) => body["redirect"] = json!(to),
                    Err(e) => return e.into_response(),
                }
            }
            (status, Json(body)).into_response()
        }
        Err(Refusal::Internal(e)) => e.into_response(),
    };
    let h = res.headers_mut();
    // Ces réponses ne sont jamais indexées (la page d'un portail peut l'être, s'il le demande), ni gardées par un cache partagé ; l'accès est revérifié à chaque requête.
    h.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    if !h.contains_key(header::CACHE_CONTROL) {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    }
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("same-origin"));
    res
}

impl Visit {
    async fn count(&self, pool: &PgPool, key: &str) {
        if self.counted {
            visits::count(pool, self.portal, key, self.user).await;
        }
    }

    /// Début des adresses des documents, avec le nom actuel du portail ; vide sur son domaine.
    fn path(&self) -> String {
        if self.at_domain { String::new() } else { super::address(&self.title, &self.code) }
    }

    /// Domaine où continuer la visite. Qui voit le portail dans l'espace reste ici, où il est connecté.
    async fn redirect(&self, state: &AppState) -> ApiResult<Option<String>> {
        if self.at_domain || !self.counted {
            return Ok(None);
        }
        if let Some(u) = self.user {
            if crate::access::page_level(&state.pool, u, self.portal).await?.2 >= level::READ {
                return Ok(None);
            }
        }
        domain::redirect(state, &self.code).await
    }

    /// Début des routes de ce portail.
    fn base(&self) -> String {
        Door { code: self.code.clone(), at_domain: self.at_domain }.base()
    }

    /// Adresse de chaque élément de la version en ligne.
    async fn addresses(&self, pool: &PgPool) -> ApiResult<HashMap<String, String>> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, title FROM portal_items WHERE version_id = $1").bind(self.version).fetch_all(pool).await?;
        let base = self.path();
        Ok(rows.into_iter().map(|(k, t)| (k.clone(), item_path(&base, &t, &k))).collect())
    }
}

pub(super) fn item_path(base: &str, title: &str, key: &str) -> String {
    let s = super::slug(title);
    if s.is_empty() { format!("{base}/{key}") } else { format!("{base}/{s}-{key}") }
}

/// Menu sans les éléments retirés depuis la publication ; ce qu'ils portaient remonte d'un cran. Une section garde
/// l'adresse de sa page d'index (`index`), sous `base`.
pub(super) fn live_nav(nav: &Value, paths: &HashMap<String, String>, base: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for e in nav.as_array().into_iter().flatten() {
        let children = live_nav(&e["children"], paths, base);
        let section = e["type"] == "section";
        match e["key"].as_str().and_then(|k| paths.get(k)) {
            None if !section => out.extend(children),
            _ if section && children.is_empty() => {}
            path => {
                let mut e = e.clone();
                e["children"] = json!(children);
                e["path"] = json!(path);
                if section {
                    e["index"] = json!(item_path(base, e["title"].as_str().unwrap_or_default(), e["key"].as_str().unwrap_or_default()));
                }
                out.push(e);
            }
        }
    }
    out
}

/// Titre, menu et apparence de la version en ligne.
async fn site(State(state): State<AppState>, Extension(v): Extension<Visit>) -> ApiResult<Json<Value>> {
    type Row = (Value, chrono::DateTime<chrono::Utc>, bool, Option<chrono::DateTime<chrono::Utc>>, i64, bool, bool, bool);
    let (mut site, at, copies, closes, rev, indexed, comments, contributions): Row = sqlx::query_as("SELECT v.site, v.created_at, r.copies, r.closes_at, r.withdraw_rev, r.indexed AND r.access_mode = 'link', r.comments, r.contributions FROM portal_versions v JOIN portals r ON r.page_id = v.portal_id WHERE v.id = $1")
        .bind(v.version)
        .fetch_one(&state.pool)
        .await?;
    let paths = v.addresses(&state.pool).await?;
    site["nav"] = json!(live_nav(&site["nav"], &paths, &v.path()));
    if site["home"]["key"].as_str().is_some_and(|k| !paths.contains_key(k)) {
        site["home"]["key"] = Value::Null;
    }
    site["logo"] = match site["logo"]["hash"].as_str() {
        Some(h) => json!(format!("{}/logo?v={}", v.base(), &h[..h.len().min(12)])),
        None => Value::Null,
    };
    site["path"] = json!(if v.at_domain { "/".to_string() } else { v.path() });
    // Deux adresses pour le même contenu : les moteurs de recherche ne retiennent que le domaine.
    site["canonical"] = json!(domain::of(&state.pool, v.portal).await?.filter(|_| indexed).map(|d| domain::url(&state, &d)));
    site["published_at"] = json!(at);
    site["closes_at"] = json!(closes);
    site["copies"] = json!(copies);
    site["indexed"] = json!(indexed);
    site["comments"] = json!(comments);
    site["contributions"] = json!(contributions);
    if site["css"].is_string() && !crate::admin::portals_custom_css(&state.pool).await? {
        site["css"] = Value::Null;
    }
    // Change avec tout ce que lit un visiteur : une copie gardée sait si elle est à jour.
    site["stamp"] = json!(format!("{}-{rev}", v.version.simple()));
    site["redirect"] = json!(v.redirect(&state).await?);
    if site["redirect"].is_null() {
        v.count(&state.pool, "").await;
    }
    Ok(Json(site))
}

async fn logo(State(state): State<AppState>, Extension(v): Extension<Visit>, headers: HeaderMap) -> ApiResult<Response> {
    let l: Option<Value> = sqlx::query_scalar("SELECT site->'logo' FROM portal_versions WHERE id = $1").bind(v.version).fetch_one(&state.pool).await?;
    let l = l.unwrap_or(Value::Null);
    let (Some(hash), Some(mime)) = (l["hash"].as_str(), l["mime"].as_str()) else { return Err(ApiError::NotFound) };
    crate::upload::serve_path(&store::blob(v.portal, hash), mime, hash, None, false, &headers).await
}

/// Contenu figé d'un élément de la version en ligne.
async fn item(State(state): State<AppState>, Extension(v): Extension<Visit>, Path((_, key)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    let pool = &state.pool;
    let (mut body, hash): (Value, String) = sqlx::query_as(
        "SELECT c.body, c.hash FROM portal_items i JOIN portal_contents c ON c.portal_id = i.portal_id AND c.hash = i.content_hash WHERE i.version_id = $1 AND i.key = $2",
    )
    .bind(v.version)
    .bind(&key)
    .fetch_optional(pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM portal_assets WHERE portal_id = $1 AND content_hash = $2").bind(v.portal).bind(&hash).fetch_all(pool).await?;
    render(&mut body, &key, &format!("{}/items/{key}/files/", v.base()), &names, &v.addresses(pool).await?);
    if body["project"]["kind"] == "site" {
        // Mot de passe déjà donné : il prime sur le compte, qui peut n'avoir aucun droit ici.
        body["site"] = json!(format!("{}/sites/{key}/{}/{}", v.base(), sites::pass(&v.code, v.user.filter(|_| v.password_rev.is_none()), v.password_rev), site_entry(&body)));
    }
    v.count(pool, &key).await;
    Ok(Json(body))
}

/// Tous les fichiers de la version en ligne, pour en garder une copie (si le portail le permet).
async fn copy(State(state): State<AppState>, Extension(v): Extension<Visit>) -> ApiResult<Json<Value>> {
    if !sqlx::query_scalar::<_, bool>("SELECT copies FROM portals WHERE page_id = $1").bind(v.portal).fetch_one(&state.pool).await? {
        return Err(ApiError::NotFound);
    }
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT i.key, a.name, b.size FROM portal_items i JOIN portal_assets a ON a.portal_id = i.portal_id AND a.content_hash = i.content_hash
         JOIN portal_blobs b ON b.portal_id = a.portal_id AND b.hash = a.blob_hash WHERE i.version_id = $1 ORDER BY i.key, a.name",
    )
    .bind(v.version)
    .fetch_all(&state.pool)
    .await?;
    let size: i64 = rows.iter().map(|r| r.2).sum();
    Ok(Json(json!({ "size": size, "files": rows.into_iter().map(|(key, name, size)| json!({ "key": key, "name": name, "size": size })).collect::<Vec<_>>() })))
}

/// Page d'entrée d'un projet « site », en adresse.
pub(super) fn site_entry(body: &Value) -> String {
    body["project"]["main"].as_str().unwrap_or("index.html").split('/').map(crate::auth::urlencode).collect::<Vec<_>>().join("/")
}

/// Contenu figé, prêt à afficher : ses fichiers et ses liens pointent vers le portail (en ligne, ou en préparation).
pub(super) fn render(body: &mut Value, key: &str, files: &str, names: &[String], paths: &HashMap<String, String>) {
    let uploads: HashSet<String> = names.iter().filter_map(|n| n.strip_prefix("u/")).map(str::to_string).collect();
    if let Some(h) = body["html"].as_str() {
        body["html"] = json!(html::serve(h, &uploads, &format!("{files}u/"), paths));
    }
    // Réponses attendues : avec la correction seulement (le verso d'une fiche fait partie de l'étude).
    if body["type"] == "study" {
        for i in body["items"].as_array_mut().into_iter().flatten().filter(|i| i["type"] != "flashcard") {
            i["answer"] = Value::Null;
            i["explanation"] = json!("");
        }
    }
    body["key"] = json!(key);
    body["files"] = json!(files);
}

#[derive(serde::Deserialize)]
pub(super) struct Answers {
    answers: HashMap<String, Value>,
}

/// Correction d'un entraînement, calculée puis oubliée : la progression reste dans le navigateur du visiteur.
pub(super) fn correct(body: &Value, given: &Answers) -> ApiResult<Json<Value>> {
    let items = body["items"].as_array().filter(|_| body["type"] == "study").ok_or(ApiError::NotFound)?;
    if given.answers.len() > crate::study::MAX_ITEMS {
        return Err(ApiError::bad_request("too_many_answers"));
    }
    let (mut score, mut max, mut out) = (0, 0, Vec::new());
    for i in items {
        let ok = crate::study::score_item(i["type"].as_str().unwrap_or(""), &i["answer"], i["id"].as_str().and_then(|id| given.answers.get(id)));
        max += i32::from(ok.is_some());
        score += i32::from(ok == Some(true));
        out.push(json!({ "item_id": i["id"], "correct": ok, "answer": i["answer"], "explanation": i["explanation"] }));
    }
    Ok(Json(json!({ "score": score, "max_score": max, "correction": out })))
}

async fn check(State(state): State<AppState>, Extension(v): Extension<Visit>, Path((_, key)): Path<(String, String)>, Json(given): Json<Answers>) -> ApiResult<Json<Value>> {
    let body: Value = sqlx::query_scalar("SELECT c.body FROM portal_items i JOIN portal_contents c ON c.portal_id = i.portal_id AND c.hash = i.content_hash WHERE i.version_id = $1 AND i.key = $2")
        .bind(v.version)
        .bind(&key)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(ApiError::NotFound)?;
    correct(&body, &given)
}

/// Recherche dans les titres et les textes de la version en ligne.
async fn find(State(state): State<AppState>, Extension(v): Extension<Visit>, Query(q): Query<super::search::SearchQuery>) -> ApiResult<Json<Value>> {
    let words = q.words();
    if words.is_empty() {
        return Ok(Json(json!([])));
    }
    let patterns: Vec<String> = words.iter().map(|w| format!("%{}%", w.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))).collect();
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT i.key, i.title, c.text FROM portal_items i JOIN portal_contents c ON c.portal_id = i.portal_id AND c.hash = i.content_hash
         WHERE i.version_id = $1 AND looty_fold(i.title || ' ' || c.text) LIKE ALL($2)
         ORDER BY (looty_fold(i.title) LIKE $3) DESC, i.title LIMIT 30",
    )
    .bind(v.version)
    .bind(&patterns)
    .bind(&patterns[0])
    .fetch_all(&state.pool)
    .await?;
    let paths = v.addresses(&state.pool).await?;
    Ok(Json(json!(rows.into_iter().map(|(k, t, text)| super::search::hit(&k, &t, &text, &words, paths.get(&k))).collect::<Vec<_>>())))
}

#[derive(serde::Deserialize)]
pub(super) struct FileQuery {
    /// Téléchargement, sous un nom lisible.
    #[serde(default, deserialize_with = "crate::flag::flag")]
    pub download: bool,
}

/// Nom d'un fichier téléchargé : celui du fichier déposé, sinon le titre du document.
pub(super) fn download_name(asset: &str, title: &str, body_name: Option<&str>) -> String {
    let clean = |s: &str| s.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\') { '_' } else { c }).take(180).collect::<String>();
    if let ("file", Some(n)) = (asset, body_name) {
        return clean(n);
    }
    let last = asset.rsplit('/').next().unwrap_or(asset);
    let title = if title.trim().is_empty() { "document" } else { title.trim() };
    match asset {
        "output.pdf" => clean(&format!("{title}.pdf")),
        "sources.zip" => clean(&format!("{title}.zip")),
        _ => clean(last),
    }
}

/// Fichier d'un élément de la version en ligne, par le nom sous lequel il a été figé avec lui.
async fn file(State(state): State<AppState>, Extension(v): Extension<Visit>, Path((_, key, name)): Path<(String, String, String)>, crate::flag::Q(q): crate::flag::Q<FileQuery>, headers: HeaderMap) -> ApiResult<Response> {
    let (hash, mime, title, body_name): (String, String, String, Option<String>) = sqlx::query_as(
        "SELECT a.blob_hash, a.mime, i.title, c.body->>'name' FROM portal_items i JOIN portal_assets a ON a.portal_id = i.portal_id AND a.content_hash = i.content_hash
         JOIN portal_contents c ON c.portal_id = i.portal_id AND c.hash = i.content_hash
         WHERE i.version_id = $1 AND i.key = $2 AND a.name = $3",
    )
    .bind(v.version)
    .bind(&key)
    .bind(&name)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    let attachment = q.download.then(|| download_name(&name, &title, body_name.as_deref()));
    crate::upload::serve_path(&store::blob(v.portal, &hash), &mime, &hash, attachment.as_deref(), false, &headers).await
}
