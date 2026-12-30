//! Ce qu'un client MCP fait d'un portail (ADR 0027 et 0028) : le lire, le composer sous un accord d'écriture,
//! et demander sa publication. Les gestes passent par les mêmes fonctions que l'interface, donc par les mêmes
//! droits. Ni accès, ni mot de passe, ni adresse, ni retrait, ni retour en arrière, ni coupure : rien ici ne les offre.

use super::*;

/// Chaque élément suivi de ce qu'il porte, comme dans le menu.
fn in_menu_order<'a>(nodes: &'a [Value], parent: &Value, out: &mut Vec<&'a Value>) {
    let mut here: Vec<&Value> = nodes.iter().filter(|n| n["parent_id"] == *parent).collect();
    here.sort_by(|a, b| a["position"].as_f64().unwrap_or(0.0).total_cmp(&b["position"].as_f64().unwrap_or(0.0)));
    for n in here {
        out.push(n);
        in_menu_order(nodes, &n["id"], out);
    }
}

/// Une page propre que le client vient d'écrire prend sa place avant ce qu'il ajoute ensuite.
async fn place_own_pages(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid) -> ApiResult<()> {
    require_compose(&state.pool, user, ws, id).await?;
    build::sync_own_pages(&state.pool, id, &Space::load(&state.pool, user.id, ws).await?).await
}

/// Document d'un autre espace, hors de la portée du jeton.
fn beyond(v: &Value, spaces: &[Uuid]) -> bool {
    v["workspace"]["id"].as_str().is_some_and(|w| !spaces.iter().any(|s| s.to_string() == w))
}

/// Structure du portail, pour un client. `personal` : le jeton voit les éléments personnels de cet espace.
/// `spaces` : espaces du jeton, un document relié depuis un autre n'est pas décrit. L'adresse secrète n'est pas donnée.
pub(crate) async fn read(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid, personal: bool, spaces: &[Uuid]) -> ApiResult<Value> {
    let Json(p) = overview(State(state.clone()), *user, Path((ws, id))).await?;
    let hidden: HashSet<Uuid> = if personal {
        HashSet::new()
    } else {
        sqlx::query_scalar(
            "SELECT n.id FROM portal_nodes n LEFT JOIN pages_all p ON n.kind = 'page' AND p.id = n.target_id LEFT JOIN study_sets s ON n.kind = 'study' AND s.id = n.target_id
             WHERE n.portal_id = $1 AND (p.private_to IS NOT NULL OR s.private_to IS NOT NULL)",
        )
        .bind(id)
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .collect()
    };
    let mut nodes: Vec<&Value> = Vec::new();
    in_menu_order(p["nodes"].as_array().map(Vec::as_slice).unwrap_or_default(), &Value::Null, &mut nodes);
    let items: Vec<Value> = nodes
        .into_iter()
        .map(|n| {
            let mut v = json!({ "item_id": n["id"], "kind": n["type"], "hidden": n["hidden"] });
            if n["on_home"] == false {
                v["on_home"] = json!(false);
            }
            if !n["parent_id"].is_null() {
                v["inside_item_id"] = n["parent_id"].clone();
            }
            let secret = n["id"].as_str().and_then(|s| Uuid::parse_str(s).ok()).is_some_and(|n| hidden.contains(&n));
            if n["readable"] != true || secret || beyond(n, spaces) {
                v["not_readable"] = json!(true);
                return v;
            }
            v["title"] = if n["title"].is_null() { n["source_title"].clone() } else { n["title"].clone() };
            if n["kind"] == "page" {
                v["page_id"] = n["target_id"].clone();
                v["own_page"] = n["own"].clone();
                v["with_subpages"] = n["with_subpages"].clone();
                v["person_can_edit"] = n["can_edit"].clone();
            }
            if !n["workspace"].is_null() {
                v["from_workspace_id"] = n["workspace"]["id"].clone();
            }
            v
        })
        .collect();
    Ok(json!({
        "portal_id": id, "title": p["title"], "online": p["online"], "published_version": p["version"],
        "person_can_compose": p["can_edit"], "person_can_publish": p["can_publish"], "items": items,
    }))
}

pub(crate) async fn may_compose(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid) -> ApiResult<()> {
    require_compose(&state.pool, user, ws, id).await.map(|_| ())
}

pub(crate) async fn may_publish(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid) -> ApiResult<()> {
    require_publish(&state.pool, user, ws, id).await
}

pub(crate) async fn add_section(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid, title: &str, inside: Option<Uuid>) -> ApiResult<Value> {
    place_own_pages(state, user, ws, id).await?;
    let b = AddNode { kind: "section".into(), target_id: None, title: Some(title.into()), parent_id: inside, with_subpages: false };
    Ok(add_node(State(state.clone()), *user, Path((ws, id)), None, Json(b)).await?.1 .0)
}

pub(crate) async fn link_page(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid, page: Uuid, title: Option<&str>, inside: Option<Uuid>, with_subpages: bool) -> ApiResult<Value> {
    place_own_pages(state, user, ws, id).await?;
    let b = AddNode { kind: "page".into(), target_id: Some(page), title: title.map(str::to_string), parent_id: inside, with_subpages };
    Ok(add_node(State(state.clone()), *user, Path((ws, id)), None, Json(b)).await?.1 .0)
}

pub(crate) async fn link_training(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid, set: Uuid, title: Option<&str>, inside: Option<Uuid>) -> ApiResult<Value> {
    place_own_pages(state, user, ws, id).await?;
    let b = AddNode { kind: "study".into(), target_id: Some(set), title: title.map(str::to_string), parent_id: inside, with_subpages: false };
    Ok(add_node(State(state.clone()), *user, Path((ws, id)), None, Json(b)).await?.1 .0)
}

/// Portail d'un élément de sa structure.
pub(crate) async fn portal_of(pool: &PgPool, item: Uuid) -> ApiResult<Uuid> {
    sqlx::query_scalar("SELECT portal_id FROM portal_nodes WHERE id = $1").bind(item).fetch_optional(pool).await?.ok_or(ApiError::NotFound)
}

/// Range des pages propres du portail, tout juste créées, à la fin d'un élément. Rend leurs éléments.
pub(crate) async fn place(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid, pages: &[Uuid], inside: Uuid) -> ApiResult<Vec<Uuid>> {
    place_own_pages(state, user, ws, id).await?;
    let mut out = Vec::new();
    for p in pages {
        let item = build::nodes_of(&state.pool, id).await?.into_iter().find(|n| n.kind == "page" && n.target_id == Some(*p)).ok_or(ApiError::NotFound)?.id;
        arrange(state, user, ws, id, item, Change { spot: Some(Spot::Inside(inside)), ..Change::default() }).await?;
        out.push(item);
    }
    Ok(out)
}

/// Sort une section ou un document relié du portail ; ce qu'il portait remonte d'un cran. Un fichier déposé
/// n'existe nulle part ailleurs : le sortir le supprimerait, donc seule la personne le fait.
pub(crate) async fn unlink(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid, item: Uuid) -> ApiResult<()> {
    if node_of(&state.pool, id, item).await?.kind == "file" {
        return Err(ApiError::bad_request("portal_file_kept"));
    }
    remove_node(State(state.clone()), *user, Path((ws, id, item))).await.map(|_| ())
}

/// Change l'apparence, champ par champ. La feuille de style libre et le logo restent à la personne.
pub(crate) async fn set_look(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid, change: serde_json::Map<String, Value>) -> ApiResult<Value> {
    require_compose(&state.pool, user, ws, id).await?;
    if let Some(p) = change.get("home_page").and_then(Value::as_str) {
        let known = build::nodes_of(&state.pool, id).await?.iter().any(|n| n.kind == "page" && n.target_id.is_some_and(|t| t.to_string() == p));
        if !known {
            return Err(ApiError::bad_request("portal_home_not_inside"));
        }
    }
    let mut look = json!(Appearance::read(&row(&state.pool, id).await?.appearance));
    look.as_object_mut().expect("an appearance is an object").extend(change);
    let appearance: Appearance = serde_json::from_value(look.clone()).map_err(|e| ApiError::bad_request(e.to_string()))?;
    update(State(state.clone()), *user, Path((ws, id)), Json(UpdateReq { appearance: Some(appearance) })).await?;
    for k in ["css", "logo", "credit"] {
        look.as_object_mut().expect("an appearance is an object").remove(k);
    }
    Ok(look)
}

/// Ce que la prochaine publication montrerait, ce qu'elle laisserait de côté et pourquoi.
pub(crate) async fn preview_for(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid, personal: bool, spaces: &[Uuid]) -> ApiResult<Value> {
    place_own_pages(state, user, ws, id).await?;
    let Json(p) = preview(State(state.clone()), *user, Path((ws, id)), Json(PreviewReq::default())).await?;
    fn walk(entries: &Value, personal: bool, spaces: &[Uuid], inside: Option<&str>, out: &mut Vec<Value>) {
        for e in entries.as_array().into_iter().flatten() {
            // Le titre d'un élément personnel ne sort pas vers un jeton qui ne les voit pas.
            let far = beyond(e, spaces);
            let title = if far { "(another workspace)" } else if !personal && e["reason"] == "personal" { "(personal)" } else { e["title"].as_str().unwrap_or("") };
            let mut v = json!({ "title": title, "kind": e["type"], "status": e["status"] });
            if let Some(i) = inside {
                v["inside"] = json!(i);
            }
            if !e["reason"].is_null() {
                v["reason"] = e["reason"].clone();
            }
            let notes: serde_json::Map<String, Value> = e["notes"].as_object().into_iter().flatten().filter(|(_, n)| **n != json!(0)).map(|(k, n)| (k.clone(), n.clone())).collect();
            if !notes.is_empty() && !far {
                v["notes"] = json!(notes);
            }
            out.push(v);
            walk(&e["children"], personal, spaces, Some(title), out);
        }
    }
    let mut items = Vec::new();
    walk(&p["entries"], personal, spaces, None, &mut items);
    Ok(json!({ "portal_id": id, "changes": p["changes"], "blockers": p["blockers"], "items": items, "removed": p["removed"].as_array().map_or(0, Vec::len) }))
}

/// Où ranger un élément : à la fin d'un autre, ou juste avant ou après lui.
#[derive(Clone, Copy)]
pub(crate) enum Spot {
    Inside(Uuid),
    Before(Uuid),
    After(Uuid),
}

#[derive(Default)]
pub(crate) struct Change {
    pub title: Option<String>,
    pub hidden: Option<bool>,
    pub with_subpages: Option<bool>,
    pub on_home: Option<bool>,
    pub spot: Option<Spot>,
}

pub(crate) async fn arrange(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid, item: Uuid, c: Change) -> ApiResult<()> {
    // Un accord vaut pour l'espace du portail : un client ne montre pas davantage d'un document d'un autre espace.
    if c.with_subpages == Some(true) && node_of(&state.pool, id, item).await?.source_workspace.is_some() {
        return Err(ApiError::bad_request("portal_other_space"));
    }
    let (mut parent_id, mut position) = (None, None);
    if let Some(spot) = c.spot {
        let nodes = build::nodes_of(&state.pool, id).await?;
        let of = |n: Uuid| nodes.iter().find(|x| x.id == n).ok_or(ApiError::NotFound);
        let siblings = |parent: Option<Uuid>| {
            let mut s: Vec<f64> = nodes.iter().filter(|n| n.parent_id == parent && n.id != item).map(|n| n.position).collect();
            s.sort_by(f64::total_cmp);
            s
        };
        let (parent, at) = match spot {
            Spot::Inside(p) => (Some(of(p)?.id), siblings(Some(p)).last().map_or(65536.0, |l| l + 65536.0)),
            Spot::Before(n) | Spot::After(n) => {
                if n == item {
                    return Err(ApiError::bad_request("invalid_parent"));
                }
                let n = of(n)?;
                let around = siblings(n.parent_id);
                let at = match spot {
                    Spot::Before(_) => around.iter().rev().find(|p| **p < n.position).map_or(n.position - 65536.0, |p| (p + n.position) / 2.0),
                    _ => around.iter().find(|p| **p > n.position).map_or(n.position + 65536.0, |p| (p + n.position) / 2.0),
                };
                (n.parent_id, at)
            }
        };
        (parent_id, position) = (Some(parent), Some(at));
    }
    let b = UpdateNode { title: c.title, parent_id, position, with_subpages: c.with_subpages, offer_sources: None, runnable: None, hidden: c.hidden, on_home: c.on_home };
    update_node(State(state.clone()), *user, Path((ws, id, item)), Json(b)).await.map(|_| ())
}

/// Vérifie qu'il y a quelque chose à publier et que rien ne l'empêche : sinon la personne ouvrirait le lien pour rien.
pub(crate) async fn ready(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid) -> ApiResult<()> {
    let Json(p) = preview(State(state.clone()), *user, Path((ws, id)), Json(PreviewReq::default())).await?;
    if let Some(b) = p["blockers"][0].as_str() {
        return Err(ApiError::bad_request(format!("portal_{b}")));
    }
    if p["changes"] != true {
        return Err(ApiError::bad_request("portal_nothing_to_publish"));
    }
    Ok(())
}

/// Publie ce que la personne vient de voir dans l'accord de publication : `digest` est l'empreinte de cet aperçu.
pub(crate) async fn publish_shown(state: &AppState, user: &AuthUser, ws: Uuid, id: Uuid, exclude: HashSet<String>, digest: String) -> ApiResult<()> {
    publish(State(state.clone()), *user, Path((ws, id)), Json(PublishReq { exclude, digest })).await.map(|_| ())
}
