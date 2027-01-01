//! Projets (notebook, LaTeX, Typst, site) vus par un client MCP : créer, lire, écrire (ADR 0027).
//!
//! Un projet lu en direct hors de Looty (site publié, page avec un lien public) ne s'écrit pas d'ici : chaque
//! enregistrement serait une publication. Avant tout remplacement ou suppression, le fichier d'avant est gardé
//! (`project_versions`).

use axum::extract::{Path, State};
use axum::Json;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use super::tools::Call;
use crate::access::AuthUser;
use crate::ai_pages::MAX_READ_CHARS;
use crate::error::{ApiError, ApiResult};
use crate::project_live::flush;
use crate::projects::{self, project_for, FileRow, Need, Origin};
use crate::state::AppState;

/// Cellules d'un notebook au plus.
const MAX_CELLS: usize = 500;

async fn file(pool: &PgPool, project: Uuid, path: &str) -> ApiResult<Option<FileRow>> {
    Ok(sqlx::query_as("SELECT id, path, is_dir, content, blob_path, mime FROM project_files WHERE project_id = $1 AND path = $2").bind(project).bind(path).fetch_optional(pool).await?)
}

/// Le fichier avec ce qui y est tapé en ce moment, même pas encore enregistré.
async fn fresh_file(pool: &PgPool, project: Uuid, path: &str) -> ApiResult<Option<FileRow>> {
    let Some(f) = file(pool, project, path).await? else { return Ok(None) };
    if f.is_dir || f.blob_path.is_some() {
        return Ok(Some(f));
    }
    flush(pool, f.id).await?;
    file(pool, project, path).await
}

/// Nouveau contenu calculé à partir de l'actuel : recalculé si quelqu'un a écrit entre les deux.
const TRIES: usize = 5;
fn changed_meanwhile(r: &ApiResult<Value>) -> bool {
    matches!(r, Err(ApiError::Conflict(m)) if m == "file_changed_meanwhile")
}

fn is_notebook(path: &str) -> bool {
    crate::public_project::is_notebook(path)
}

/// La personne peut écrire dans ce projet, et rien n'en est lu en direct hors de Looty.
pub(super) async fn writable(state: &AppState, user: &AuthUser, project: Uuid) -> ApiResult<()> {
    project_for(state, user, project, Need::Write).await?;
    let outside: bool = sqlx::query_scalar(
        "SELECT p.published OR EXISTS (SELECT 1 FROM pages_all g WHERE g.project_id = p.id AND g.is_public AND g.share_token IS NOT NULL) FROM projects p WHERE p.id = $1",
    )
    .bind(project)
    .fetch_one(&state.pool)
    .await?;
    if outside {
        return Err(ApiError::Conflict("project_is_public".into()));
    }
    Ok(())
}

pub(super) async fn list(pool: &PgPool, project: Uuid) -> ApiResult<Vec<Value>> {
    let rows: Vec<(String, bool, i64)> = sqlx::query_as(
        "SELECT path, blob_path IS NULL, CASE WHEN blob_path IS NULL THEN COALESCE(octet_length(content), 0)::bigint ELSE size END FROM project_files WHERE project_id = $1 AND NOT is_dir ORDER BY path LIMIT 1000",
    )
    .bind(project)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|(path, text, size)| json!({ "path": path, "text": text, "bytes": size })).collect())
}

pub(super) async fn create(c: &Call<'_>) -> ApiResult<Value> {
    let ws = c.workspace()?;
    let kind = match c.need_str("kind")? {
        "website" => "site",
        k @ ("notebook" | "latex" | "typst") => k,
        _ => return Err(ApiError::bad_request("kind must be notebook, latex, typst or website")),
    };
    let page: crate::page::CreatePage = serde_json::from_value(json!({ "title": c.need_str("title")?, "parent_id": super::tools::parent_of(c).await?, "project": { "kind": kind, "template": "blank" } })).map_err(|e| ApiError::Internal(e.to_string()))?;
    let (_, Json(page)) = crate::page::create_page(State(c.state.clone()), c.client.user, Path(ws), Json(page)).await?;
    let project = page.project_id.ok_or_else(|| ApiError::Internal("the page has no project".into()))?;
    let mut v = json!({ "project_id": project, "page_id": page.id, "title": page.title, "files": list(c.pool(), project).await?, "url": c.url(format!("/w/{ws}/doc/{}", page.id)) });
    super::tools::place_in_portal(c, &[page.id], &mut v).await?;
    Ok(v)
}

fn cells_of(raw: &str) -> ApiResult<Value> {
    serde_json::from_str::<Value>(raw).ok().filter(|v| v["cells"].is_array()).ok_or_else(|| ApiError::Conflict("notebook_unreadable".into()))
}

fn source(cell: &Value) -> String {
    match &cell["source"] {
        Value::String(s) => s.clone(),
        Value::Array(l) => l.iter().filter_map(Value::as_str).collect(),
        _ => String::new(),
    }
}

/// Un fichier texte tel quel ; un notebook en cellules, sans ses sorties (souvent énormes).
pub(super) async fn read(c: &Call<'_>) -> ApiResult<Value> {
    let project = c.need_id("project_id")?;
    project_for(c.state, &c.client.user, project, Need::Read).await?;
    let path = projects::clean_path(c.need_str("path")?)?;
    let f = fresh_file(c.pool(), project, &path).await?.filter(|f| !f.is_dir).ok_or_else(|| ApiError::Conflict("no_such_file".into()))?;
    if let Some(blob) = &f.blob_path {
        // Une image (un énoncé de TP, une figure) se lit comme celles des pages.
        // Rangé sans type, ou avec un mauvais nom : ses premiers octets le disent.
        let head = super::reading::first_bytes(&std::path::PathBuf::from(crate::upload::UPLOAD_DIR).join(blob)).await?;
        if !super::reading::image_type(&path, &head).starts_with("image/") {
            return Err(ApiError::Conflict("file_not_text".into()));
        }
        let start = match c.args.get("start") {
            None | Some(Value::Null) => 0,
            Some(v) => v.as_u64().ok_or_else(|| ApiError::bad_request("start must be a positive integer"))? as usize,
        };
        let as_png = c.args.get("as_png").and_then(Value::as_bool).unwrap_or(false);
        let mut v = super::reading::picture(&std::path::PathBuf::from(crate::upload::UPLOAD_DIR).join(blob), &path, start, as_png).await?;
        v["path"] = json!(path);
        return Ok(v);
    }
    let raw = f.content.unwrap_or_default();
    let text = if is_notebook(&path) {
        let nb = cells_of(&raw)?;
        let cells: Vec<Value> = nb["cells"].as_array().into_iter().flatten().map(|x| json!({ "type": if x["cell_type"] == "code" { "code" } else { "text" }, "source": source(x), "has_outputs": x["outputs"].as_array().is_some_and(|o| !o.is_empty()) })).collect();
        json!(cells).to_string()
    } else {
        raw
    };
    let start = match c.args.get("start") {
        None | Some(Value::Null) => 0,
        Some(v) => v.as_u64().ok_or_else(|| ApiError::bad_request("start must be a positive integer"))? as usize,
    };
    let total = text.chars().count();
    let size = match c.args.get("length") {
        None | Some(Value::Null) => MAX_READ_CHARS,
        Some(v) => v.as_u64().map(|n| (n as usize).clamp(1000, MAX_READ_CHARS)).ok_or_else(|| ApiError::bad_request("length must be a positive integer"))?,
    };
    let mut v = json!({ "path": path, "total_chars": total, "content": text.chars().skip(start).take(size).collect::<String>() });
    if is_notebook(&path) {
        v["format"] = json!("JSON list of cells, without outputs");
    }
    if start.saturating_add(size) < total {
        v["next_start"] = json!(start + size);
    }
    Ok(v)
}

/// Écrit un fichier texte ; celui qu'il remplace (`before`, frappes en cours comprises) est gardé.
async fn save(c: &Call<'_>, project: Uuid, path: &str, before: Option<&FileRow>, expected: Option<&str>, content: String) -> ApiResult<Value> {
    if before.is_some_and(|f| f.is_dir || f.blob_path.is_some()) {
        return Err(ApiError::Conflict("file_not_text".into()));
    }
    // Un lien public ou une publication arrivés depuis le contrôle des droits.
    writable(c.state, &c.client.user, project).await?;
    projects::save_text(c.state, &c.client.user, project, path, content, Origin { keep_via: Some(&c.client.name), expected }).await?;
    Ok(json!({ "path": path, "created": before.is_none(), "saved": true, "note": if before.is_some() { "The previous version is kept for 30 days; the person can restore it in the project." } else { "" } }))
}

pub(super) async fn write(c: &Call<'_>) -> ApiResult<Value> {
    let path = projects::clean_path(c.need_str("path")?)?;
    if is_notebook(&path) {
        return Err(ApiError::Conflict("use_write_notebook".into()));
    }
    if !projects::is_text_path(&path) {
        return Err(ApiError::Conflict("file_not_text".into()));
    }
    let content = c.str("content")?.ok_or_else(|| ApiError::bad_request("content is required"))?;
    let project = c.need_id("project_id")?;
    let before = fresh_file(c.pool(), project, &path).await?;
    save(c, project, &path, before.as_ref(), None, content.to_string()).await
}

/// Remplace toutes les cellules. Une cellule de code dont le texte n'a pas changé garde ses sorties.
pub(super) async fn write_notebook(c: &Call<'_>) -> ApiResult<Value> {
    let mut r = try_write_notebook(c).await;
    for _ in 1..TRIES {
        if !changed_meanwhile(&r) {
            break;
        }
        r = try_write_notebook(c).await;
    }
    r
}

async fn try_write_notebook(c: &Call<'_>) -> ApiResult<Value> {
    let project = c.need_id("project_id")?;
    let path = projects::clean_path(c.str("path")?.unwrap_or("notebook.ipynb"))?;
    if !is_notebook(&path) {
        return Err(ApiError::bad_request("path must end with .ipynb"));
    }
    let cells = c.args.get("cells").and_then(Value::as_array).ok_or_else(|| ApiError::bad_request("cells must be a list"))?;
    if cells.len() > MAX_CELLS {
        return Err(ApiError::bad_request(format!("at most {MAX_CELLS} cells")));
    }
    let before = fresh_file(c.pool(), project, &path).await?;
    let raw = before.as_ref().and_then(|f| f.content.as_deref());
    let old = raw.and_then(|t| cells_of(t).ok());
    let mut kept: Vec<Value> = old.as_ref().and_then(|o| o["cells"].as_array().cloned()).unwrap_or_default();
    let mut out = Vec::new();
    for x in cells {
        let (kind, text) = match (x["type"].as_str(), x["source"].as_str()) {
            (Some("code"), Some(s)) => ("code", s),
            (Some("text"), Some(s)) => ("markdown", s),
            _ => return Err(ApiError::bad_request("each cell needs a type (code or text) and a source")),
        };
        if let Some(i) = kept.iter().position(|k| k["cell_type"] == kind && source(k) == text) {
            out.push(kept.remove(i));
            continue;
        }
        let mut cell = json!({ "id": Uuid::new_v4().simple().to_string()[..8], "cell_type": kind, "metadata": {}, "source": text });
        if kind == "code" {
            cell["outputs"] = json!([]);
            cell["execution_count"] = Value::Null;
        }
        out.push(cell);
    }
    let mut nb = old.unwrap_or_else(|| json!({ "metadata": { "kernelspec": { "name": "python3", "display_name": "Python 3 (Pyodide)", "language": "python" }, "language_info": { "name": "python" } }, "nbformat": 4, "nbformat_minor": 5 }));
    nb["cells"] = json!(out);
    save(c, project, &path, before.as_ref(), raw, serde_json::to_string_pretty(&nb).map_err(|e| ApiError::Internal(e.to_string()))? + "\n").await
}

/// Remplace un passage unique d'un fichier, ou d'une cellule de notebook (dont les sorties, périmées, sont vidées).
pub(super) async fn edit(c: &Call<'_>) -> ApiResult<Value> {
    let mut r = try_edit(c).await;
    for _ in 1..TRIES {
        if !changed_meanwhile(&r) {
            break;
        }
        r = try_edit(c).await;
    }
    r
}

async fn try_edit(c: &Call<'_>) -> ApiResult<Value> {
    let project = c.need_id("project_id")?;
    let path = projects::clean_path(c.need_str("path")?)?;
    let f = fresh_file(c.pool(), project, &path).await?.filter(|f| !f.is_dir).ok_or_else(|| ApiError::Conflict("no_such_file".into()))?;
    if f.blob_path.is_some() {
        return Err(ApiError::Conflict("file_not_text".into()));
    }
    let raw = f.content.clone().unwrap_or_default();
    let old = c.str("old_text")?.filter(|s| !s.is_empty()).ok_or_else(|| ApiError::bad_request("old_text is required"))?;
    let new = c.str("new_text")?.ok_or_else(|| ApiError::bad_request("new_text is required"))?;
    let only_one = |n: usize| match n {
        1 => Ok(()),
        0 => Err(ApiError::Conflict("passage_not_found".into())),
        n => Err(ApiError::Conflict(format!("passage_found_{n}_times"))),
    };
    let text = if is_notebook(&path) {
        let mut nb = cells_of(&raw)?;
        let cells = nb["cells"].as_array_mut().expect("checked by cells_of");
        only_one(cells.iter().map(|x| source(x).matches(old).count()).sum())?;
        for x in cells.iter_mut().filter(|x| source(x).contains(old)) {
            x["source"] = json!(source(x).replacen(old, new, 1));
            if x["cell_type"] == "code" {
                x["outputs"] = json!([]);
                x["execution_count"] = Value::Null;
            }
        }
        serde_json::to_string_pretty(&nb).map_err(|e| ApiError::Internal(e.to_string()))? + "\n"
    } else {
        only_one(raw.matches(old).count())?;
        raw.replacen(old, new, 1)
    };
    save(c, project, &path, Some(&f), Some(&raw), text).await
}

pub(super) async fn remove(c: &Call<'_>) -> ApiResult<Value> {
    let project = c.need_id("project_id")?;
    let path = projects::clean_path(c.need_str("path")?)?;
    let f = fresh_file(c.pool(), project, &path).await?.ok_or_else(|| ApiError::Conflict("no_such_file".into()))?;
    // Un dossier ou un fichier envoyé n'a pas de version gardée : sa suppression serait définitive.
    if f.is_dir || f.blob_path.is_some() {
        return Err(ApiError::Conflict("file_only_in_looty".into()));
    }
    writable(c.state, &c.client.user, project).await?;
    crate::project_versions::keep(&mut *c.pool().acquire().await?, project, &path, c.client.user.id, &c.client.name).await?;
    projects::delete_file(State(c.state.clone()), c.client.user, Path((project, f.id))).await?;
    Ok(json!({ "path": path, "removed": true, "note": "It is kept for 30 days; the person can restore it in the project." }))
}

/// Compile un projet LaTeX ou Typst : son PDF, celui que montre un portail, est refait.
pub(super) async fn compile(c: &Call<'_>) -> ApiResult<Value> {
    let Json(r) = crate::latex::compile(State(c.state.clone()), c.client.user, Path(c.need_id("project_id")?), None).await?;
    let log = r["log"].as_str().unwrap_or("");
    let tail: String = { let n = log.chars().count(); log.chars().skip(n.saturating_sub(4000)).collect() };
    let mut v = json!({ "ok": r["ok"], "pdf": r["pdf"], "issues": r["issues"] });
    if r["ok"] != true {
        v["end_of_log"] = json!(tail);
        v["missing_packages"] = r["missing"].clone();
    }
    Ok(v)
}
