//! Écriture par lots et entraînements par un client MCP (#621). Chaque geste passe par la fonction de l'interface.

use axum::extract::{Path, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use super::tools::{add_problems, describe_item, parent_of, place_in_portal, Call};
use crate::ai_tools;
use crate::error::{ApiError, ApiResult};
use crate::portals::client as portals;
use crate::study;

pub(super) const MAX_PAGES: usize = 30;
const MAX_TOTAL: usize = 400_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewPage {
    title: String,
    #[serde(default)]
    markdown: String,
    /// Rang (à partir de 1) d'une page précédente de la même liste, sous laquelle ranger celle-ci. Jamais un
    /// identifiant : seuls ceux déclarés dans `refs` sont vérifiés.
    under: Option<usize>,
}

/// Tout est vérifié avant d'écrire la première page.
fn new_pages(c: &Call<'_>) -> ApiResult<Vec<NewPage>> {
    let pages: Vec<NewPage> = serde_json::from_value(c.args.get("pages").cloned().unwrap_or(Value::Null)).map_err(|e| ApiError::bad_request(format!("pages: {e}")))?;
    if pages.is_empty() || pages.len() > MAX_PAGES {
        return Err(ApiError::bad_request(format!("pages: give 1 to {MAX_PAGES} pages per call")));
    }
    if pages.iter().map(|p| p.markdown.len()).sum::<usize>() > MAX_TOTAL {
        return Err(ApiError::bad_request(format!("pages: at most {MAX_TOTAL} bytes of text per call, send them in several calls")));
    }
    for (i, p) in pages.iter().enumerate() {
        let n = i + 1;
        if p.title.trim().is_empty() || p.title.chars().count() > 255 {
            return Err(ApiError::bad_request(format!("page {n}: a title of 1 to 255 characters is required")));
        }
        if p.under.is_some_and(|u| u == 0 || u >= n) {
            return Err(ApiError::bad_request(format!("page {n}: `under` must be the number of an earlier page of the list, counted from 1")));
        }
    }
    Ok(pages)
}

pub(super) fn check_pages(c: &Call<'_>) -> ApiResult<()> {
    new_pages(c).map(|_| ())
}

pub(super) async fn create_pages(c: &Call<'_>) -> ApiResult<Value> {
    let (ws, root) = (c.workspace()?, parent_of(c).await?);
    let mut made: Vec<(Uuid, String)> = Vec::new();
    let pages = new_pages(c)?;
    let top: Vec<bool> = pages.iter().map(|p| p.under.is_none()).collect();
    let mut wrong: Vec<Value> = Vec::new();
    for (i, p) in pages.into_iter().enumerate() {
        let mut check = json!({});
        add_problems(c, ws, &p.markdown, "", &mut check).await?;
        if let Some(l) = check["problems"].as_array() {
            wrong.extend(l.iter().map(|x| json!(format!("page {}, {}", i + 1, x.as_str().unwrap_or("")))));
        }
        let parent = p.under.map(|u| made[u - 1].0).or(root);
        let one = async {
            let mut page: crate::page::CreatePage = serde_json::from_value(json!({ "title": p.title.trim(), "parent_id": parent })).map_err(|e| ApiError::Internal(e.to_string()))?;
            if !p.markdown.trim().is_empty() {
                let (state, html) = ai_tools::markdown_to_state(p.markdown).await?;
                (page.content, page.yjs_state) = (html, Some(state));
            }
            crate::page::create_page(State(c.state.clone()), c.client.user, Path(ws), Json(page)).await
        };
        match one.await {
            Ok((_, Json(page))) => made.push((page.id, page.title)),
            Err(e) if made.is_empty() => return Err(e),
            // Celles d'avant existent : le client doit le savoir pour ne pas les refaire.
            Err(e) => {
                tracing::warn!("mcp create_pages: {e:?}");
                break;
            }
        }
    }
    let roots: Vec<Uuid> = made.iter().zip(&top).filter(|(_, t)| **t).map(|(m, _)| m.0).collect();
    let total = c.args["pages"].as_array().map_or(0, Vec::len);
    let mut v = json!({ "pages": made.iter().enumerate().map(|(i, (id, title))| json!({ "number": i + 1, "page_id": id, "title": title, "url": c.url(format!("/w/{ws}/doc/{id}")) })).collect::<Vec<_>>() });
    place_in_portal(c, &roots, &mut v).await?;
    if !wrong.is_empty() {
        v["problems"] = json!(wrong);
    }
    if made.len() < total {
        v["not_created"] = json!(((made.len() + 1)..=total).collect::<Vec<_>>());
        v["note"] = json!("Creation stopped on an error. The pages listed exist: only send the others again.");
    }
    Ok(v)
}

// ---------------------------------------------------------------------------
// Entraînements : QCM, questionnaires, fiches
// ---------------------------------------------------------------------------

pub(super) fn items_schema() -> Value {
    json!({
        "type": "array", "minItems": 1, "maxItems": study::MAX_ITEMS,
        "items": {
            "type": "object",
            "properties": {
                "type": { "type": "string", "enum": ["single", "multi", "text", "flashcard"], "description": "single and multi: a question with choices, one or several right answers. text: a typed answer. flashcard: a card to turn over" },
                "prompt": { "type": "string", "description": "Question, or front of the card, in Markdown (LaTeX, tables, code and diagrams allowed)" },
                "choices": { "type": "array", "description": "single and multi only: 2 to 10 choices", "items": { "type": "object", "properties": { "id": { "type": "string", "description": "Short name, like a" }, "text": { "type": "string" } }, "required": ["id", "text"] } },
                "answer": { "type": "object", "description": "single: {\"choice\": \"a\"}. multi: {\"choices\": [\"a\", \"c\"]}. text: {\"accepted\": [\"Paris\"]}, compared without case or accents. flashcard: {\"back\": \"Markdown\"}" },
                "explanation": { "type": "string", "description": "Shown with the correction, in Markdown" }
            },
            "required": ["type", "prompt", "answer"], "additionalProperties": false
        }
    })
}

fn training(c: &Call<'_>) -> ApiResult<Vec<study::ItemIn>> {
    study::validate_title(c.need_str("title")?)?;
    let kind = c.need_str("kind")?;
    if !study::KINDS.contains(&kind) {
        return Err(ApiError::bad_request("study_invalid_kind"));
    }
    let raw = c.args.get("items").and_then(Value::as_array).filter(|i| !i.is_empty()).ok_or_else(|| ApiError::bad_request("items is required"))?;
    if raw.len() > study::MAX_ITEMS {
        return Err(ApiError::bad_request(format!("items: at most {}", study::MAX_ITEMS)));
    }
    // Le rang fautif : sur cent questions, « une réponse est fausse » n'aide pas à corriger.
    raw.iter()
        .enumerate()
        .map(|(i, v)| {
            let item: study::ItemIn = serde_json::from_value(v.clone()).map_err(|e| ApiError::bad_request(format!("item {}: {e}", i + 1)))?;
            study::validate_item(kind, &item).map_err(|e| match e {
                ApiError::BadRequest(m) => ApiError::bad_request(format!("item {}: {}", i + 1, why(&m, kind))),
                e => e,
            })?;
            Ok(item)
        })
        .collect()
}

fn why(code: &str, kind: &str) -> String {
    match code {
        "study_item_type" => format!("this type is not allowed in a {kind}; allowed: {}", study::allowed_types(kind).join(", ")),
        "study_item_prompt" => "the prompt must have 1 to 2000 characters, the explanation 4000 at most".into(),
        "study_item_choices" => "single and multi need 2 to 10 choices with distinct ids of 16 characters at most; the other types take none".into(),
        "study_item_answer" => "the answer does not match its type or names a choice that does not exist".into(),
        m => m.to_string(),
    }
}

pub(super) async fn check_training(c: &Call<'_>) -> ApiResult<()> {
    training(c)?;
    study::can_create(c.pool(), &c.client.user, c.workspace()?, c.id("parent_page_id")).await
}

pub(super) async fn create_training(c: &Call<'_>) -> ApiResult<Value> {
    let ws = c.workspace()?;
    let items = training(c)?;
    let n = items.len();
    let set = study::create_for(c.state, &c.client.user, ws, c.id("parent_page_id"), c.need_str("title")?, c.need_str("kind")?, items).await?;
    Ok(json!({ "training_id": set, "items": n, "url": c.url(format!("/study/{set}")) }))
}

pub(super) async fn list_trainings(c: &Call<'_>) -> ApiResult<Value> {
    let ws = c.workspace()?;
    let personal = c.client.sees_personal(ws);
    let sets: Vec<Value> = study::list_for(c.pool(), &c.client.user, Some(ws))
        .await?
        .into_iter()
        .filter(|s| s["workspace_id"] == json!(ws) && (personal || s["private_to"].is_null()))
        .map(|s| json!({ "training_id": s["id"], "title": s["title"], "kind": s["kind"], "personal": !s["private_to"].is_null() }))
        .collect();
    Ok(json!({ "trainings": sets }))
}

// ---------------------------------------------------------------------------
// Portails
// ---------------------------------------------------------------------------

pub(super) async fn link_training(c: &Call<'_>) -> ApiResult<Value> {
    let portal = c.need_id("portal_id")?;
    let made = portals::link_training(c.state, &c.client.user, c.workspace()?, portal, c.need_id("training_id")?, c.str("title")?, c.id("inside_item_id")).await?;
    describe_item(c, portal, &made["id"]).await
}

pub(super) async fn unlink_item(c: &Call<'_>) -> ApiResult<Value> {
    let portal = c.need_id("portal_id")?;
    let item = c.need_id("item_id")?;
    portals::unlink(c.state, &c.client.user, c.workspace()?, portal, item).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM portal_nodes WHERE portal_id = $1").bind(portal).fetch_one(c.pool()).await?;
    Ok(json!({ "portal_id": portal, "taken_out": item, "removed_item_id": item, "item_count": count }))
}

pub(super) async fn set_look(c: &Call<'_>) -> ApiResult<Value> {
    let portal = c.need_id("portal_id")?;
    let mut change = serde_json::Map::new();
    for k in ["theme", "accent", "menu", "footer", "tiles"] {
        if let Some(v) = c.str(k)? {
            change.insert(k.into(), json!(v));
        }
    }
    match (c.id("home_page_id"), c.str("home")?) {
        (Some(_), Some(_)) => return Err(ApiError::bad_request("give either home or home_page_id")),
        (Some(p), None) => change.extend([("home".to_string(), json!("page")), ("home_page".to_string(), json!(p))]),
        (None, Some(h)) if matches!(h, "first" | "tiles") => change.extend([("home".to_string(), json!(h)), ("home_page".to_string(), Value::Null)]),
        (None, Some(_)) => return Err(ApiError::bad_request("home must be first or tiles; for a page, give home_page_id")),
        (None, None) => {}
    }
    if change.is_empty() {
        return Err(ApiError::bad_request("nothing to change"));
    }
    let look = portals::set_look(c.state, &c.client.user, c.workspace()?, portal, change).await?;
    Ok(json!({ "portal_id": portal, "look": look, "note": "Visitors see it after the next publication." }))
}

pub(super) async fn preview(c: &Call<'_>) -> ApiResult<Value> {
    let (ws, portal) = (c.workspace()?, c.need_id("portal_id")?);
    let mut v = portals::preview_for(c.state, &c.client.user, ws, portal, c.client.sees_personal(ws), &c.client.spaces).await?;
    v["preview_url"] = json!(c.url(format!("/w/{ws}/portal/{portal}")));
    Ok(v)
}

