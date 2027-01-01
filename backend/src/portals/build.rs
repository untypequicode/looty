//! Du portail en préparation à une version figée : quels documents sortent, avec quel contenu, et ce qui
//! change par rapport à la version en ligne. L'aperçu et la publication passent tous deux par `prepare` :
//! ce qui est montré est ce qui sera publié.

use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use uuid::Uuid;

use super::html::{self, LinkMap, Notes};
use super::store::Asset;
use super::Appearance;
use crate::access::{level, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub const MAX_DEPTH: usize = 8;
/// Documents d'un portail au plus.
pub const MAX_ITEMS: usize = 1000;

#[derive(sqlx::FromRow, Clone, Debug)]
pub struct Node {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub position: f64,
    pub kind: String,
    pub target_id: Option<Uuid>,
    pub title: Option<String>,
    pub icon: Option<String>,
    pub with_subpages: bool,
    pub offer_sources: bool,
    pub runnable: bool,
    pub hidden: bool,
    /// Montré sur l'accueil en tuiles.
    pub on_home: bool,
    /// Espace d'où vient le document, si ce n'est pas celui du portail.
    pub source_workspace: Option<Uuid>,
}

pub async fn nodes_of(pool: &PgPool, portal: Uuid) -> ApiResult<Vec<Node>> {
    Ok(sqlx::query_as("SELECT id, parent_id, position, kind, target_id, title, icon, with_subpages, offer_sources, runnable, hidden, on_home, source_workspace FROM portal_nodes WHERE portal_id = $1 ORDER BY position, created_at, id")
        .bind(portal)
        .fetch_all(pool)
        .await?)
}

/// Page de l'espace, telle que la structure en a besoin.
#[derive(sqlx::FromRow, Clone, Debug)]
pub struct PageMeta {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub title: String,
    pub icon: Option<String>,
    pub private_to: Option<Uuid>,
    pub default_view: String,
    pub project_id: Option<Uuid>,
    pub project_kind: Option<String>,
}

impl PageMeta {
    /// Ce que la page montre dans un portail ; `None` : elle ne peut pas y figurer.
    pub fn view(&self) -> Option<&'static str> {
        match (self.default_view.as_str(), self.project_kind.as_deref()) {
            ("portal", _) => None,
            (_, Some("latex")) => Some("latex"),
            (_, Some("typst")) => Some("typst"),
            (_, Some("notebook")) => Some("notebook"),
            (_, Some("site")) => Some("site"),
            ("slides", None) => Some("slides"),
            _ => Some("page"),
        }
    }
}

/// Icône montrée dans le menu : un emoji seulement (une image viendrait de l'espace).
pub fn emoji(icon: Option<&str>) -> Option<String> {
    icon.map(str::trim).filter(|i| !i.is_empty() && i.chars().count() <= 8 && !i.contains(['/', ':', '<'])).map(str::to_string)
}

/// Espace d'où viennent des documents reliés, autre que celui du portail.
#[derive(Serialize, Clone, Debug)]
pub struct Origin {
    pub id: Uuid,
    pub name: String,
    /// Pourquoi la personne ne peut rien en montrer : `no_share`, `personal_space`.
    #[serde(skip)]
    pub blocked: Option<&'static str>,
}

/// Cette personne peut-elle montrer des documents de `source` dans un portail de `ws` ? Il y faut le droit
/// « partager », et ni l'un ni l'autre n'est un espace personnel. `None` : espace supprimé.
pub async fn origin(pool: &PgPool, user: Uuid, ws: Uuid, source: Uuid) -> ApiResult<Option<Origin>> {
    let row: Option<(String, bool)> = sqlx::query_as("SELECT name, EXISTS(SELECT 1 FROM workspaces x WHERE x.id IN ($1, $2) AND x.personal_of IS NOT NULL) FROM workspaces WHERE id = $1").bind(source).bind(ws).fetch_optional(pool).await?;
    let Some((name, personal)) = row else { return Ok(None) };
    let share = crate::access::member_perms(pool, user, source).await?.is_some_and(|(_, p)| p.share);
    Ok(Some(Origin { id: source, name, blocked: if personal { Some("personal_space") } else { (!share).then_some("no_share") } }))
}

/// Page reliée qui n'est plus où elle était : pourquoi, et si la personne peut en connaître le titre.
pub struct Gone {
    pub reason: &'static str,
    pub readable: bool,
}

/// Les pages de l'espace (dans l'ordre de l'arbre) et l'accès de la personne à chacune ; pour un portail
/// (`for_portal`), celles aussi des espaces d'où viennent ses documents reliés.
pub struct Space {
    pub ws: Uuid,
    /// Espaces d'origine, sauf celui du portail.
    pub origins: HashMap<Uuid, Origin>,
    /// Pages reliées à la corbeille, déplacées ou supprimées.
    pub gone: HashMap<Uuid, Gone>,
    pub pages: HashMap<Uuid, PageMeta>,
    pub children: HashMap<Option<Uuid>, Vec<Uuid>>,
    pub levels: HashMap<Uuid, u8>,
}

impl Space {
    pub async fn load(pool: &PgPool, user: Uuid, ws: Uuid) -> ApiResult<Space> {
        let rows: Vec<PageMeta> = sqlx::query_as(
            "SELECT p.id, p.workspace_id, p.parent_id, p.title, p.icon, p.private_to, p.default_view, p.project_id, (SELECT kind FROM projects pr WHERE pr.id = p.project_id) AS project_kind
             FROM pages p WHERE p.workspace_id = $1 ORDER BY p.position, p.created_at",
        )
        .bind(ws)
        .fetch_all(pool)
        .await?;
        let levels = crate::access::visible_levels(pool, user, ws).await?;
        let mut children: HashMap<Option<Uuid>, Vec<Uuid>> = HashMap::new();
        for p in &rows {
            children.entry(p.parent_id).or_default().push(p.id);
        }
        Ok(Space { ws, origins: HashMap::new(), gone: HashMap::new(), pages: rows.into_iter().map(|p| (p.id, p)).collect(), children, levels })
    }

    /// L'espace du portail, et ceux d'où viennent ses documents reliés.
    pub async fn for_portal(pool: &PgPool, user: Uuid, ws: Uuid, nodes: &[Node]) -> ApiResult<Space> {
        let mut space = Space::load(pool, user, ws).await?;
        for source in nodes.iter().filter_map(|n| n.source_workspace).filter(|s| *s != ws).collect::<HashSet<_>>() {
            let Some(o) = origin(pool, user, ws, source).await? else { continue };
            let other = Space::load(pool, user, source).await?;
            space.origins.insert(source, o);
            space.pages.extend(other.pages);
            space.levels.extend(other.levels);
            for (parent, list) in other.children {
                space.children.entry(parent).or_default().extend(list);
            }
        }
        for n in nodes.iter().filter(|n| n.kind == "page") {
            let Some(t) = n.target_id else { continue };
            let expected = n.source_workspace.unwrap_or(ws);
            if space.pages.get(&t).is_some_and(|p| p.workspace_id == expected) {
                continue;
            }
            let gone = match crate::access::page_level_trash_included(pool, user, t).await? {
                Some((w, lv)) => Gone { reason: if w == expected { "trashed" } else { "moved" }, readable: lv >= level::READ },
                // Supprimé : plus aucun droit à lire. Le titre d'un document d'un autre espace n'est donc plus dit.
                None => Gone { reason: "deleted", readable: n.source_workspace.is_none() },
            };
            space.gone.insert(t, gone);
        }
        Ok(space)
    }

    /// Page à la place où elle a été reliée.
    pub fn page(&self, id: Uuid) -> Option<&PageMeta> {
        self.pages.get(&id).filter(|_| !self.gone.contains_key(&id))
    }

    /// La personne peut lire cette page (ou pouvait la lire avant la corbeille).
    pub fn reads(&self, id: Uuid) -> bool {
        self.gone.get(&id).map_or_else(|| self.level(id) >= level::READ, |g| g.readable)
    }

    fn is_foreign(&self, from: Option<Uuid>) -> bool {
        from.is_some_and(|w| w != self.ws)
    }

    /// Ce qui empêche de montrer un document de cet espace, en plus du droit de le modifier.
    fn blocked(&self, from: Option<Uuid>) -> Option<&'static str> {
        if self.is_foreign(from) { from.and_then(|w| self.origins.get(&w)).map_or(Some("no_share"), |o| o.blocked) } else { None }
    }

    pub fn level(&self, page: Uuid) -> u8 {
        self.levels.get(&page).copied().unwrap_or(level::NONE)
    }

    /// Pages rangées sous `root` (sans elle), parents d'abord. Un autre portail et son contenu n'en font pas partie.
    pub fn below(&self, root: Uuid) -> Vec<Uuid> {
        let mut out = Vec::new();
        let mut seen = HashSet::from([root]);
        let mut stack: Vec<Uuid> = self.children.get(&Some(root)).cloned().unwrap_or_default().into_iter().rev().collect();
        while let Some(id) = stack.pop() {
            if !seen.insert(id) || self.pages.get(&id).is_none_or(|p| p.default_view == "portal") {
                continue;
            }
            out.push(id);
            stack.extend(self.children.get(&Some(id)).into_iter().flatten().rev());
        }
        out
    }
}

/// Range dans la structure les pages propres qui n'y sont pas encore (créées depuis l'arbre), à la suite, sous
/// la page qui les porte.
pub async fn sync_own_pages(pool: &PgPool, portal: Uuid, space: &Space) -> ApiResult<()> {
    let own = space.below(portal);
    if own.is_empty() {
        return Ok(());
    }
    let known: HashMap<Uuid, Uuid> = sqlx::query_as::<_, (Uuid, Uuid)>("SELECT target_id, id FROM portal_nodes WHERE portal_id = $1 AND kind = 'page'").bind(portal).fetch_all(pool).await?.into_iter().collect();
    let mut placed = known;
    for id in own {
        if placed.contains_key(&id) {
            continue;
        }
        let Some(p) = space.pages.get(&id) else { continue };
        // La page personnelle d'une autre personne n'entre pas : sa place dirait qu'elle existe.
        if p.private_to.is_some() {
            continue;
        }
        let parent = p.parent_id.and_then(|x| placed.get(&x).copied());
        let node: Option<Uuid> = sqlx::query_scalar(
            "INSERT INTO portal_nodes (portal_id, parent_id, kind, target_id, position)
             VALUES ($1, $2, 'page', $3, (SELECT COALESCE(MAX(position), 0) + 65536 FROM portal_nodes WHERE portal_id = $1 AND parent_id IS NOT DISTINCT FROM $2))
             ON CONFLICT DO NOTHING RETURNING id",
        )
        .bind(portal)
        .bind(parent)
        .bind(id)
        .fetch_optional(pool)
        .await?;
        if let Some(n) = node {
            placed.insert(id, n);
        }
    }
    Ok(())
}

/// Ce que devient un document à la prochaine publication.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    New,
    Changed,
    Unchanged,
    /// Garde sa version en ligne.
    Kept,
    /// Ne sera pas en ligne.
    LeftOut,
    /// Titre de section : rien à publier.
    Section,
}

#[derive(Serialize, Clone, Debug)]
pub struct Entry {
    pub key: String,
    /// section | page | study | file
    pub kind: String,
    #[serde(rename = "type")]
    pub view: String,
    pub node_id: Option<Uuid>,
    #[serde(skip)]
    pub source: Option<Uuid>,
    /// Vide : la personne ne peut pas lire ce document.
    pub title: String,
    pub icon: Option<String>,
    pub status: Status,
    /// Pourquoi il est gardé ou laissé de côté : `excluded`, `no_right`, `trashed`, `deleted`, `moved`, `personal`, `unsupported`,
    /// et pour un document d'un autre espace : `no_share`, `personal_space`.
    pub reason: Option<&'static str>,
    pub notes: Notes,
    pub children: Vec<Entry>,
    /// Espace d'origine, si c'est un autre que celui du portail et que la personne peut lire le document.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<Origin>,
    /// La personne ne peut pas lire ce document : rien n'en est dit (`conceal`).
    #[serde(skip)]
    concealed: bool,
    #[serde(skip)]
    from: Option<Uuid>,
    #[serde(skip)]
    offer_sources: bool,
    #[serde(skip)]
    runnable: bool,
    #[serde(skip)]
    on_home: bool,
    #[serde(skip)]
    fresh: bool,
}

/// Contenu figé d'un élément.
#[derive(Clone, Debug)]
pub struct Item {
    pub key: String,
    pub kind: String,
    pub source: Uuid,
    /// Espace où le document a été lu.
    pub space: Uuid,
    pub title: String,
    pub hash: String,
    /// `None` : contenu déjà gardé (version en ligne), rien à écrire.
    pub content: Option<Content>,
}

#[derive(Clone, Debug)]
pub struct Content {
    pub body: Value,
    pub text: String,
    pub assets: Vec<Asset>,
    /// Ce qui identifie le contenu quand son encodage peut varier d'un calcul à l'autre (présentation).
    pub seed: Option<Vec<u8>>,
}

impl Content {
    fn hash(&self) -> String {
        let mut h = Sha256::new();
        match &self.seed {
            Some(s) => h.update(s),
            None => h.update(self.body.to_string().as_bytes()),
        }
        for a in &self.assets {
            h.update([0u8]);
            h.update(a.name.as_bytes());
            h.update([0u8]);
            h.update(a.hash.as_bytes());
        }
        hex::encode(h.finalize())
    }
}

#[derive(Clone, Debug)]
pub struct Base {
    pub key: String,
    pub kind: String,
    pub source: Uuid,
    pub title: String,
    pub hash: String,
}

pub struct Plan {
    pub entries: Vec<Entry>,
    pub items: Vec<Item>,
    /// En ligne aujourd'hui, absents de la prochaine version.
    pub removed: Vec<Base>,
    pub site: Value,
    pub site_changed: bool,
    pub logo: Option<Asset>,
    /// Empreinte de tout ce qui sera publié : la publication la redemande.
    pub digest: String,
    pub withdraw_rev: i64,
    /// Clés des documents que la personne ne peut pas lire : gardés en ligne, jamais montrés dans ses réponses.
    pub concealed: HashSet<String>,
    /// Octets à ajouter au portail.
    pub added_bytes: i64,
}

#[derive(sqlx::FromRow)]
struct PortalRow {
    workspace_id: Uuid,
    title: String,
    icon: Option<String>,
    appearance: Value,
    current_version: Option<Uuid>,
    withdraw_rev: i64,
    open: bool,
}

fn new_key() -> String {
    const A: &[u8] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let raw: [u8; 10] = rand::random();
    raw.iter().map(|b| A[*b as usize % A.len()] as char).collect()
}

struct Keys<'a> {
    pool: &'a PgPool,
    portal: Uuid,
    known: HashMap<(String, Uuid), String>,
}

impl Keys<'_> {
    async fn of(&mut self, kind: &str, source: Uuid) -> ApiResult<String> {
        if let Some(k) = self.known.get(&(kind.to_string(), source)) {
            return Ok(k.clone());
        }
        // `DO UPDATE` : deux aperçus simultanés reçoivent la même clé.
        let k: String = sqlx::query_scalar(
            "INSERT INTO portal_keys (portal_id, kind, source_id, key) VALUES ($1, $2, $3, $4)
             ON CONFLICT (portal_id, kind, source_id) DO UPDATE SET key = portal_keys.key RETURNING key",
        )
        .bind(self.portal)
        .bind(kind)
        .bind(source)
        .bind(new_key())
        .fetch_one(self.pool)
        .await?;
        self.known.insert((kind.to_string(), source), k.clone());
        Ok(k)
    }
}

/// Prochaine version du portail, vue par `user` : lui seul compte pour le droit de publier chaque document.
/// `exclude` : clés décochées dans l'aperçu.
pub async fn prepare(state: &AppState, user: &AuthUser, portal: Uuid, exclude: &HashSet<String>) -> ApiResult<Plan> {
    let pool = &state.pool;
    let row: PortalRow = sqlx::query_as(
        "SELECT p.workspace_id, p.title, p.icon, r.appearance, r.current_version, r.withdraw_rev, portal_open(r) AS open FROM portals r JOIN pages p ON p.id = r.page_id WHERE r.page_id = $1",
    )
    .bind(portal)
    .fetch_optional(pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    sync_own_pages(pool, portal, &Space::load(pool, user.id, row.workspace_id).await?).await?;
    let nodes = nodes_of(pool, portal).await?;
    let space = Space::for_portal(pool, user.id, row.workspace_id, &nodes).await?;
    let excluded_pages: HashSet<Uuid> = sqlx::query_scalar("SELECT page_id FROM portal_exclusions WHERE portal_id = $1").bind(portal).fetch_all(pool).await?.into_iter().collect();
    let base: HashMap<String, Base> = match row.current_version {
        Some(v) => sqlx::query_as::<_, (String, String, Uuid, String, String)>("SELECT key, kind, source_id, title, content_hash FROM portal_items WHERE version_id = $1")
            .bind(v)
            .fetch_all(pool)
            .await?
            .into_iter()
            .map(|(key, kind, source, title, hash)| (key.clone(), Base { key, kind, source, title, hash }))
            .collect(),
        None => HashMap::new(),
    };
    let known = sqlx::query_as::<_, (String, Uuid, String)>("SELECT kind, source_id, key FROM portal_keys WHERE portal_id = $1").bind(portal).fetch_all(pool).await?.into_iter().map(|(k, s, key)| ((k, s), key)).collect();
    let mut keys = Keys { pool, portal, known };

    // 1. Structure : sections, documents reliés, sous-pages dépliées.
    let mut b = Outline { space: &space, nodes: &nodes, linked: nodes.iter().filter(|n| n.kind == "page").filter_map(|n| n.target_id).collect(), excluded_pages: &excluded_pages, count: 0 };
    let mut entries = b.level(None, 0);
    if b.count > MAX_ITEMS {
        return Err(ApiError::bad_request("portal_too_many_items"));
    }
    let files: HashMap<Uuid, FileRef> = sqlx::query_as::<_, FileRef>("SELECT id, name, mime, size, hash FROM portal_files WHERE portal_id = $1 AND role = 'file'").bind(portal).fetch_all(pool).await?.into_iter().map(|f| (f.id, f)).collect();
    let studies = studies_of(pool, user.id, row.workspace_id, &nodes).await?;
    settle(&mut entries, &space, &files, &studies, &mut keys, exclude, &base, row.open).await?;

    // 2. Liens internes : tout ce qui sera en ligne a une adresse dans le portail.
    let mut links = LinkMap { keys: HashMap::new(), base_url: state.base_url.clone() };
    each(&entries, &mut |e| {
        if let (Some(s), true) = (e.source, e.status != Status::LeftOut) {
            links.keys.insert(s, e.key.clone());
            if let Some(p) = space.pages.get(&s).and_then(|p| p.project_id) {
                links.keys.insert(p, e.key.clone());
            }
        }
    });

    // 3. Contenus.
    let mut items = Vec::new();
    let preamble: String = sqlx::query_scalar("SELECT latex_preamble FROM workspaces WHERE id = $1").bind(row.workspace_id).fetch_one(pool).await?;
    let styles = json!(crate::diagram_styles::load(pool, row.workspace_id).await?);
    // Réglages de rendu d'un autre espace, quand ils diffèrent de ceux du portail : ses documents les emportent.
    let mut settings = HashMap::new();
    for w in space.origins.keys() {
        let own = json!({ "latex_preamble": sqlx::query_scalar::<_, String>("SELECT latex_preamble FROM workspaces WHERE id = $1").bind(w).fetch_one(pool).await?, "diagram_styles": crate::diagram_styles::load(pool, *w).await? });
        if own["latex_preamble"] != json!(preamble) || own["diagram_styles"] != styles {
            settings.insert(*w, own);
        }
    }
    let from = Sources { pool, portal, space: &space, files: &files, links: &links, settings: &settings };
    freeze_all(&from, &mut entries, &base, &mut items).await?;
    let online: HashSet<&str> = items.iter().map(|i: &Item| i.key.as_str()).collect();
    let mut removed: Vec<Base> = base.values().filter(|b| !online.contains(b.key.as_str())).cloned().collect();
    removed.sort_by(|a, b| a.title.cmp(&b.title));
    for b in &mut removed {
        if !super::reads_source(pool, user.id, &b.kind, b.source).await? {
            b.title.clear();
        }
    }

    // 4. Le site : titre, menu, apparence, réglages de rendu de l'espace.
    let look = Appearance::read(&row.appearance);
    let home = match (look.home.as_str(), look.home_page) {
        ("page", Some(p)) => keys.of("page", p).await.ok().filter(|k| online.contains(k.as_str())),
        _ => None,
    };
    let logo = match look.logo {
        Some(id) => sqlx::query_as::<_, (String, String, i64)>("SELECT hash, mime, size FROM portal_files WHERE id = $1 AND portal_id = $2 AND role = 'logo'")
            .bind(id)
            .bind(portal)
            .fetch_optional(pool)
            .await?
            .map(|(hash, mime, size)| Asset { name: "logo".into(), mime, size, origin: super::store::Origin::File(super::store::blob(portal, &hash)), hash }),
        None => None,
    };
    let mut site = json!({
        "title": row.title.trim(),
        "icon": emoji(row.icon.as_deref()),
        "nav": nav(&entries),
        "theme": look.theme,
        "accent": look.accent,
        "menu": look.menu,
        "home": { "type": look.home, "key": home },
        "footer": look.footer,
        "credit": look.credit,
        "logo": logo.as_ref().map(|l| json!({ "hash": l.hash, "mime": l.mime })),
        "latex_preamble": preamble,
        "diagram_styles": styles,
    });
    // Clés absentes par défaut (tuiles à plat, sans feuille de style) : une version d'avant reste identique.
    if look.tiles != "flat" {
        site["tiles"] = json!(look.tiles);
    }
    if !look.css.trim().is_empty() && crate::admin::portals_custom_css(pool).await? {
        site["css"] = json!(look.css);
    }
    let before: Option<Value> = match row.current_version {
        Some(v) => sqlx::query_scalar("SELECT site FROM portal_versions WHERE id = $1").bind(v).fetch_optional(pool).await?,
        None => None,
    };
    let mut h = Sha256::new();
    h.update(site.to_string().as_bytes());
    for i in &items {
        h.update(format!("\0{}\0{}\0{}", i.key, i.title, i.hash).as_bytes());
    }
    h.update(row.withdraw_rev.to_le_bytes());

    let stored = super::store::known(pool, portal).await?;
    let mut fresh: HashMap<&str, i64> = HashMap::new();
    for a in items.iter().filter_map(|i| i.content.as_ref()).flat_map(|c| &c.assets) {
        if !stored.contains(&a.hash) {
            fresh.insert(a.hash.as_str(), a.size);
        }
    }
    let added_bytes = fresh.values().sum();
    let mut concealed = HashSet::new();
    conceal(&mut entries, &mut concealed);
    Ok(Plan { entries, concealed, removed, site_changed: before.as_ref() != Some(&site), site, logo, digest: hex::encode(h.finalize()), withdraw_rev: row.withdraw_rev, added_bytes, items })
}

struct Outline<'a> {
    space: &'a Space,
    nodes: &'a [Node],
    /// Pages placées explicitement : jamais dépliées une seconde fois.
    linked: HashSet<Uuid>,
    excluded_pages: &'a HashSet<Uuid>,
    count: usize,
}

impl Outline<'_> {
    fn level(&mut self, parent: Option<Uuid>, depth: usize) -> Vec<Entry> {
        if depth > MAX_DEPTH {
            return vec![];
        }
        let nodes: Vec<Node> = self.nodes.iter().filter(|n| n.parent_id == parent && !n.hidden).cloned().collect();
        nodes
            .into_iter()
            .map(|n| {
                self.count += 1;
                let mut children = self.level(Some(n.id), depth + 1);
                if let (true, "page", Some(p)) = (n.with_subpages, n.kind.as_str(), n.target_id) {
                    children.extend(self.subpages(p, n.source_workspace, depth + 1));
                }
                Entry { on_home: n.on_home, from: n.source_workspace, ..entry(&n.kind, Some(n.id), n.target_id, n.title.clone(), n.icon.clone(), n.offer_sources, n.runnable, children) }
            })
            .collect()
    }

    fn subpages(&mut self, page: Uuid, from: Option<Uuid>, depth: usize) -> Vec<Entry> {
        if depth > MAX_DEPTH || self.space.gone.contains_key(&page) {
            return vec![];
        }
        let ids = self.space.children.get(&Some(page)).cloned().unwrap_or_default();
        let mut out = Vec::new();
        for id in ids {
            let Some(p) = self.space.pages.get(&id) else { continue };
            // Un portail, une page personnelle, une sous-page retirée ou placée ailleurs : passée, avec ce qu'elle porte.
            if p.default_view == "portal" || p.private_to.is_some() || self.linked.contains(&id) || self.excluded_pages.contains(&id) {
                continue;
            }
            self.count += 1;
            let children = self.subpages(id, from, depth + 1);
            out.push(Entry { from, ..entry("page", None, Some(id), None, None, false, false, children) });
        }
        out
    }
}

fn entry(kind: &str, node_id: Option<Uuid>, source: Option<Uuid>, title: Option<String>, icon: Option<String>, offer_sources: bool, runnable: bool, children: Vec<Entry>) -> Entry {
    Entry { key: String::new(), kind: kind.into(), view: kind.into(), node_id, source, title: title.unwrap_or_default(), icon, status: Status::Section, reason: None, notes: Notes::default(), children, offer_sources, runnable, on_home: true, fresh: false, workspace: None, concealed: false, from: None }
}

fn each(entries: &[Entry], f: &mut impl FnMut(&Entry)) {
    for e in entries {
        f(e);
        each(&e.children, f);
    }
}

/// Donne à chaque entrée sa clé, son titre, et décide si elle sort : contenu frais, version en ligne gardée, ou rien.
fn settle<'a>(entries: &'a mut [Entry], space: &'a Space, files: &'a HashMap<Uuid, FileRef>, studies: &'a HashMap<Uuid, StudyRef>, keys: &'a mut Keys<'_>, exclude: &'a HashSet<String>, base: &'a HashMap<String, Base>, open: bool) -> std::pin::Pin<Box<dyn std::future::Future<Output = ApiResult<()>> + Send + 'a>> {
    Box::pin(async move {
        for e in entries.iter_mut() {
            let Some(source) = e.source else {
                e.key = keys.of("section", e.node_id.unwrap_or_default()).await?;
                e.icon = emoji(e.icon.as_deref());
                settle(&mut e.children, space, files, studies, keys, exclude, base, open).await?;
                continue;
            };
            e.key = keys.of(&e.kind, source).await?;
            let online = base.get(&e.key);
            let page = space.page(source);
            let lv = if e.kind == "study" { studies.get(&source).map_or(level::NONE, |s| s.level) } else { space.level(source) };
            let mut reason: Option<&'static str> = match (e.kind.as_str(), page) {
                ("page", None) => Some(space.gone.get(&source).map_or("deleted", |g| g.reason)),
                ("page", Some(p)) if p.private_to.is_some() => Some("personal"),
                ("page", Some(_)) if lv < level::EDIT => Some("no_right"),
                ("page", Some(p)) if p.view().is_none() => Some("unsupported"),
                ("page", Some(_)) => space.blocked(e.from),
                ("study", _) => match studies.get(&source) {
                    None => Some("deleted"),
                    Some(s) if s.gone.is_some() => s.gone,
                    Some(s) if s.level < level::EDIT => Some("no_right"),
                    Some(_) => space.blocked(e.from),
                },
                ("file", _) if files.contains_key(&source) => None,
                ("file", _) => Some("deleted"),
                _ => Some("unsupported"),
            };
            let named = !e.title.trim().is_empty();
            if let Some(p) = page {
                e.view = p.view().unwrap_or("page").into();
                if e.title.trim().is_empty() && lv >= level::READ {
                    e.title = p.title.trim().to_string();
                }
                e.icon = emoji(e.icon.as_deref()).or_else(|| emoji(p.icon.as_deref()).filter(|_| lv >= level::READ));
            }
            if reason.is_none() && exclude.contains(&e.key) {
                reason = Some("excluded");
            }
            if let Some(f) = files.get(&source).filter(|_| e.kind == "file") {
                if !named {
                    e.title = f.name.clone();
                }
                e.icon = emoji(e.icon.as_deref());
            }
            if let Some(s) = studies.get(&source).filter(|s| e.kind == "study" && s.level >= level::READ) {
                if !named {
                    e.title = s.title.clone();
                }
                e.icon = emoji(e.icon.as_deref());
            }
            // Version en ligne gardée : son titre aussi. C'est le seul montré à qui ne peut pas lire le document.
            if !named && (reason.is_some() || (e.kind != "file" && lv < level::READ)) {
                if let Some(b) = online {
                    e.title = b.title.clone();
                }
            }
            e.reason = reason;
            let foreign = space.is_foreign(e.from);
            e.concealed = match e.kind.as_str() {
                "page" => !space.reads(source),
                "study" => studies.get(&source).map_or(foreign, |s| s.level < level::READ),
                _ => false,
            };
            e.workspace = e.from.filter(|_| foreign && !e.concealed).and_then(|w| space.origins.get(&w)).cloned();
            e.fresh = reason.is_none();
            e.status = match (reason, online) {
                (None, _) => Status::New,
                (Some("personal" | "personal_space"), _) | (Some(_), None) => Status::LeftOut,
                // Hors ligne, rien n'est « gardé en ligne » : remettre un document d'un autre espace devant des
                // visiteurs demande les mêmes droits que le publier.
                (Some(r), Some(_)) if foreign && !open && r != "excluded" => Status::LeftOut,
                (Some(_), Some(_)) => Status::Kept,
            };
            settle(&mut e.children, space, files, studies, keys, exclude, base, open).await?;
        }
        Ok(())
    })
}

/// Tait ce que la personne ne peut pas lire. Fait à la fin : la version préparée, elle, garde les vrais titres.
fn conceal(entries: &mut [Entry], keys: &mut HashSet<String>) {
    for e in entries {
        if e.concealed {
            keys.insert(e.key.clone());
            e.title.clear();
            e.icon = None;
            e.view.clone_from(&e.kind);
            e.notes = Notes::default();
        }
        conceal(&mut e.children, keys);
    }
}

/// Entraînement relié, et le niveau de la personne (celui des documents de son rôle, ADR 0011).
#[derive(Clone, Debug)]
pub struct StudyRef {
    pub title: String,
    pub kind: String,
    pub level: u8,
    /// Pourquoi il ne peut pas sortir.
    pub gone: Option<&'static str>,
}

pub async fn studies_of(pool: &PgPool, user: Uuid, ws: Uuid, nodes: &[Node]) -> ApiResult<HashMap<Uuid, StudyRef>> {
    use crate::study::SetAccess;
    let ids: Vec<Uuid> = nodes.iter().filter(|n| n.kind == "study").filter_map(|n| n.target_id).collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let expected: HashMap<Uuid, Uuid> = nodes.iter().filter_map(|n| Some((n.target_id?, n.source_workspace.unwrap_or(ws)))).collect();
    let rows: Vec<(Uuid, String, String, Uuid, Option<Uuid>, bool)> = sqlx::query_as("SELECT id, title, kind, workspace_id, private_to, deleted_at IS NOT NULL FROM study_sets WHERE id = ANY($1)").bind(&ids).fetch_all(pool).await?;
    let mut members = HashMap::new();
    for w in rows.iter().map(|r| r.3).collect::<HashSet<_>>() {
        members.insert(w, crate::access::member_perms(pool, user, w).await?);
    }
    Ok(rows
        .into_iter()
        .map(|(id, title, kind, w, private, trashed)| {
            let gone = if private.is_some() {
                Some("personal")
            } else if expected.get(&id) != Some(&w) {
                Some("moved")
            } else if trashed {
                Some("trashed")
            } else {
                None
            };
            let level = match crate::study::resolve_access(private, user, members[&w]) {
                SetAccess::None => level::NONE,
                SetAccess::View => level::READ,
                SetAccess::Edit => level::EDIT,
            };
            (id, StudyRef { title, kind, level, gone })
        })
        .collect())
}

/// Fichier déposé dans le portail.
#[derive(sqlx::FromRow, Clone, Debug)]
pub struct FileRef {
    pub id: Uuid,
    pub name: String,
    pub mime: String,
    pub size: i64,
    pub hash: String,
}

struct Sources<'a> {
    pool: &'a PgPool,
    portal: Uuid,
    space: &'a Space,
    files: &'a HashMap<Uuid, FileRef>,
    links: &'a LinkMap,
    /// Par espace d'origine : préambule LaTeX et styles de diagramme, s'ils diffèrent de ceux du portail.
    settings: &'a HashMap<Uuid, Value>,
}

fn freeze_all<'a>(from: &'a Sources<'a>, entries: &'a mut [Entry], base: &'a HashMap<String, Base>, items: &'a mut Vec<Item>) -> std::pin::Pin<Box<dyn std::future::Future<Output = ApiResult<()>> + Send + 'a>> {
    Box::pin(async move {
        for e in entries.iter_mut() {
            if let Some(source) = e.source {
                let online = base.get(&e.key);
                let space = e.from.unwrap_or(from.space.ws);
                if e.fresh {
                    let (mut content, notes) = freeze(from, e, source).await?;
                    if let Some(s) = from.settings.get(&space) {
                        content.body["latex_preamble"] = s["latex_preamble"].clone();
                        content.body["diagram_styles"] = s["diagram_styles"].clone();
                        if let Some(seed) = &mut content.seed {
                            seed.extend_from_slice(s.to_string().as_bytes());
                        }
                    }
                    let hash = content.hash();
                    e.notes = notes;
                    e.status = match online {
                        None => Status::New,
                        Some(b) if b.hash == hash && b.title == e.title => Status::Unchanged,
                        Some(_) => Status::Changed,
                    };
                    items.push(Item { key: e.key.clone(), kind: e.kind.clone(), source, space, title: e.title.clone(), hash, content: Some(content) });
                } else if let (Status::Kept, Some(b)) = (e.status, online) {
                    items.push(Item { key: e.key.clone(), kind: e.kind.clone(), source, space, title: e.title.clone(), hash: b.hash.clone(), content: None });
                }
            }
            freeze_all(from, &mut e.children, base, items).await?;
        }
        Ok(())
    })
}

/// Contenu d'un document, tel que le visiteur le lira.
async fn freeze(from: &Sources<'_>, e: &Entry, source: Uuid) -> ApiResult<(Content, Notes)> {
    if e.kind == "file" {
        let f = from.files.get(&source).ok_or(ApiError::NotFound)?;
        let asset = Asset { name: "file".into(), mime: f.mime.clone(), hash: f.hash.clone(), size: f.size, origin: super::store::Origin::File(super::store::blob(from.portal, &f.hash)) };
        let body = json!({ "type": "file", "title": e.title, "icon": e.icon, "name": f.name, "mime": f.mime, "size": f.size });
        return Ok((Content { body, text: format!("{} {}", e.title, f.name), assets: vec![asset], seed: None }, Notes::default()));
    }
    if e.kind == "study" {
        return freeze_study(from, e, source).await;
    }
    let page = from.space.pages.get(&source).ok_or(ApiError::NotFound)?;
    if e.view == "slides" {
        return freeze_deck(from, e, page).await;
    }
    freeze_page(from, e, page).await
}

/// Entraînement complet, réponses comprises : `site` ne les donne qu'avec la correction. Ses éléments reçoivent un
/// identifiant propre au portail, stable d'une version à l'autre (la progression du visiteur s'y rattache).
async fn freeze_study(from: &Sources<'_>, e: &Entry, set: Uuid) -> ApiResult<(Content, Notes)> {
    let kind: String = sqlx::query_scalar("SELECT kind FROM study_sets WHERE id = $1").bind(set).fetch_one(from.pool).await?;
    let mut notes = Notes::default();
    let mut text = String::new();
    let mut items = Vec::new();
    for i in crate::study::items_of(from.pool, set).await? {
        let id = hex::encode(&Sha256::digest(format!("{}|{}", from.portal, i.id).as_bytes())[..10]);
        // Texte cherché : les énoncés, jamais les réponses.
        text.push_str(&i.prompt);
        text.push(' ');
        let mut md = |s: &str| html::freeze_markdown(s, from.links, &mut notes);
        let choices = i.choices.as_ref().and_then(Value::as_array).map(|l| l.iter().map(|c| json!({ "id": c["id"], "text": md(c["text"].as_str().unwrap_or("")) })).collect::<Vec<_>>());
        let mut answer = i.answer.clone();
        if let Some(back) = answer["back"].as_str() {
            answer["back"] = json!(md(back));
        }
        items.push(json!({ "id": id, "type": i.kind, "prompt": md(&i.prompt), "choices": choices, "answer": answer, "explanation": md(&i.explanation) }));
    }
    let body = json!({ "type": "study", "title": e.title, "icon": e.icon, "kind": kind, "items": items });
    Ok((Content { body, text, assets: vec![], seed: None }, notes))
}

/// Présentation : diapositives sans notes ni éléments de l'espace (voir `deck`).
async fn freeze_deck(from: &Sources<'_>, e: &Entry, page: &PageMeta) -> ApiResult<(Content, Notes)> {
    use base64::Engine;
    let state: Option<Vec<u8>> = sqlx::query_scalar("SELECT slides_state FROM pages WHERE id = $1").bind(page.id).fetch_one(from.pool).await?;
    let mut body = json!({ "type": "slides", "title": e.title, "icon": e.icon, "state": null });
    let mut seed = format!("slides\0{}\0{:?}\0", e.title, e.icon).into_bytes();
    let Some(state) = state else { return Ok((Content { body, text: String::new(), assets: vec![], seed: Some(seed) }, Notes::default())) };
    seed.extend_from_slice(&state);
    let base_url = from.links.base_url.clone();
    // Décodage d'un document entier : hors des tâches asynchrones.
    let deck = tokio::task::spawn_blocking(move || super::deck::freeze(&state, &LinkMap { keys: HashMap::new(), base_url })).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    // Illisible : rien ne sort, plutôt que l'état brut et ses notes.
    let Some(deck) = deck else { return Ok((Content { body, text: String::new(), assets: vec![], seed: Some(seed) }, Notes { missing: 1, ..Notes::default() })) };
    let mut notes = deck.notes;
    let assets = named_uploads(deck.uploads.iter().map(String::as_str), &mut notes).await;
    body["state"] = json!(base64::engine::general_purpose::STANDARD.encode(&deck.state));
    Ok((Content { body, text: deck.text, assets, seed: Some(seed) }, notes))
}

/// Page : son texte, l'aperçu de son canevas, et le projet qu'elle porte (dernier PDF, ou notebooks et images).
async fn freeze_page(from: &Sources<'_>, e: &Entry, page: &PageMeta) -> ApiResult<(Content, Notes)> {
    let (raw, preview): (Option<String>, Option<String>) = sqlx::query_as("SELECT content, CASE WHEN default_view = 'canvas' THEN canvas_preview END FROM pages WHERE id = $1").bind(page.id).fetch_one(from.pool).await?;
    let (html, mut notes) = html::freeze(raw.as_deref().unwrap_or(""), from.links);
    let mut assets = uploads_in(&html, &mut notes).await;
    let mut body = json!({ "type": e.view, "title": e.title, "icon": e.icon, "html": html });
    let mut text = html::plain(&html);
    if let Some(svg) = preview.filter(|s| !s.trim().is_empty() && page.project_id.is_none()) {
        assets.push(Asset::bytes("canvas.svg", "image/svg+xml", svg.into_bytes()));
        body["canvas"] = json!(true);
    }
    if let (Some(project), "latex" | "typst" | "notebook" | "site") = (page.project_id, e.view.as_str()) {
        body["project"] = freeze_project(from.pool, project, e, &mut assets, &mut text, &mut notes).await?;
    }
    Ok((Content { body, text, assets, seed: None }, notes))
}

/// Projet en lecture : jamais de compilation, et ses autres fichiers seulement si leur téléchargement est proposé.
async fn freeze_project(pool: &PgPool, project: Uuid, e: &Entry, assets: &mut Vec<Asset>, text: &mut String, notes: &mut Notes) -> ApiResult<Value> {
    use super::store::Source;
    use crate::public_project::{image_mime, is_notebook};
    let files: Vec<crate::projects::FileRow> = sqlx::query_as("SELECT id, path, is_dir, content, blob_path, mime FROM project_files WHERE project_id = $1 AND NOT is_dir ORDER BY path").bind(project).fetch_all(pool).await?;
    let on_disk = |b: &str| PathBuf::from(crate::upload::UPLOAD_DIR).join(b);
    let (mut notebooks, mut images, mut has_pdf, mut main) = (Vec::new(), Vec::new(), false, None);
    // Autres fichiers d'un notebook que le visiteur peut exécuter : son code les lit.
    let mut data: Vec<Value> = Vec::new();
    let frozen = async |f: &crate::projects::FileRow, name: String, mime: &str| match &f.blob_path {
        Some(b) => Asset::file(&name, mime, on_disk(b)).await,
        None => Some(Asset::bytes(&name, mime, f.content.clone().unwrap_or_default().into_bytes())),
    };
    if matches!(e.view.as_str(), "latex" | "typst") {
        match Asset::file("output.pdf", "application/pdf", crate::latex::output_path(project)).await {
            Some(a) => {
                has_pdf = true;
                assets.push(a);
            }
            None => notes.no_pdf = true,
        }
    } else if e.view == "site" {
        for f in &files {
            let mime = mime_guess::from_path(&f.path).first_or_octet_stream();
            match frozen(f, format!("site/{}", f.path), mime.essence_str()).await {
                Some(a) => {
                    notes.site_files += 1;
                    assets.push(a);
                }
                None => notes.missing += 1,
            }
        }
        let entry: Option<String> = sqlx::query_scalar("SELECT COALESCE(settings->>'entry', 'index.html') FROM projects WHERE id = $1").bind(project).fetch_optional(pool).await?;
        main = entry.filter(|m| files.iter().any(|f| f.path == *m)).or_else(|| files.iter().find(|f| f.path == "index.html").map(|f| f.path.clone()));
    } else {
        for f in &files {
            let guess = mime_guess::from_path(&f.path).first_or_octet_stream();
            let (name, mime) = match image_mime(&f.path) {
                Some(m) => (format!("img/{}", f.path), m),
                None if is_notebook(&f.path) => (format!("nb/{}", f.path), "application/x-ipynb+json"),
                None if e.runnable => (format!("data/{}", f.path), guess.essence_str()),
                None => continue,
            };
            let asset = frozen(f, name.clone(), mime).await;
            let Some(asset) = asset else {
                notes.missing += 1;
                continue;
            };
            if e.runnable && !is_notebook(&f.path) {
                data.push(json!({ "path": f.path, "name": name, "size": asset.size, "hash": asset.hash }));
                notes.run_files += u32::from(name.starts_with("data/"));
            }
            if is_notebook(&f.path) {
                notebooks.push(f.path.clone());
                text.push(' ');
                text.push_str(&notebook_text(f.content.as_deref().unwrap_or("")));
            } else if name.starts_with("img/") {
                images.push(f.path.clone());
            }
            assets.push(asset);
        }
        let wanted: Option<String> = sqlx::query_scalar("SELECT COALESCE(settings->>'main', 'notebook.ipynb') FROM projects WHERE id = $1").bind(project).fetch_optional(pool).await?;
        main = wanted.filter(|m| notebooks.contains(m)).or_else(|| notebooks.first().cloned());
    }
    if e.offer_sources && !files.is_empty() {
        let list = files.iter().map(|f| (f.path.clone(), f.blob_path.as_deref().map(|b| Source::File(on_disk(b))).unwrap_or_else(|| Source::Text(f.content.clone().unwrap_or_default())))).collect();
        assets.push(Asset::zip("sources.zip", list).await);
    }
    if e.view == "notebook" && e.runnable {
        // Marque absente autrement : un notebook en lecture garde son empreinte d'avant.
        return Ok(json!({ "kind": e.view, "main": main, "notebooks": notebooks, "images": images, "has_pdf": false, "sources": e.offer_sources, "run": data }));
    }
    Ok(json!({ "kind": e.view, "main": main, "notebooks": notebooks, "images": images, "has_pdf": has_pdf, "sources": e.offer_sources && !files.is_empty() }))
}

/// Texte et code des cellules d'un notebook (recherche), sans les sorties.
fn notebook_text(raw: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(raw) else { return String::new() };
    let mut out = String::new();
    for c in v["cells"].as_array().into_iter().flatten() {
        match &c["source"] {
            Value::String(s) => out.push_str(s),
            Value::Array(l) => l.iter().filter_map(Value::as_str).for_each(|s| out.push_str(s)),
            _ => {}
        }
        out.push(' ');
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200_000).collect()
}

/// Fichiers de Looty cités par un contenu, tels qu'ils sont sur le disque.
async fn uploads_in(text: &str, notes: &mut Notes) -> Vec<Asset> {
    named_uploads(crate::storage::upload_refs(text).into_iter(), notes).await
}

async fn named_uploads(names: impl Iterator<Item = &str>, notes: &mut Notes) -> Vec<Asset> {
    let names: std::collections::BTreeSet<&str> = names.filter(|n| crate::upload::is_safe_name(n)).collect();
    let mut out = Vec::new();
    for n in names {
        let mime = mime_guess::from_path(n).first_or_octet_stream().essence_str().to_string();
        match Asset::file(&format!("u/{n}"), &mime, PathBuf::from(crate::upload::UPLOAD_DIR).join(n)).await {
            Some(a) => out.push(a),
            None => notes.missing += 1,
        }
    }
    out
}

/// Menu du visiteur : les documents laissés de côté disparaissent (ce qu'ils portent remonte d'un cran), les
/// sections vides aussi.
fn nav(entries: &[Entry]) -> Vec<Value> {
    let mut out = Vec::new();
    for e in entries {
        let children = nav(&e.children);
        match e.status {
            Status::LeftOut => out.extend(children),
            Status::Section if children.is_empty() => {}
            _ => {
                let mut v = json!({ "key": e.key, "type": e.view, "title": e.title, "icon": e.icon, "children": children });
                // Clé absente quand l'élément va sur l'accueil : une version d'avant reste identique.
                if !e.on_home {
                    v["home"] = json!(false);
                }
                out.push(v);
            }
        }
    }
    out
}
