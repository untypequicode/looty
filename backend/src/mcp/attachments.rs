//! PDF et dessins posés dans une page, lus par un client MCP (#621) : le texte d'un PDF (sans OCR), et d'un dessin ses
//! textes et les flèches entre ses formes. Un énoncé de TD n'est parfois qu'un PDF joint.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use uuid::Uuid;

use super::reading::{local_upload, upload_in_reach};
use super::tools::Call;
use crate::access::require_page_read;
use crate::ai_pages::{self, MAX_READ_CHARS};
use crate::error::{ApiError, ApiResult};

/// PDF et dessins d'une page, dans l'ordre : (genre, adresse ou scène, nom).
pub(super) async fn of(c: &Call<'_>, page: Uuid) -> ApiResult<Vec<(&'static str, String, String)>> {
    let (state, html): (Option<Vec<u8>>, Option<String>) = sqlx::query_as("SELECT yjs_state, content FROM pages WHERE id = $1").bind(page).fetch_one(c.pool()).await?;
    let all = match state.filter(|s| !s.is_empty()) {
        Some(s) => ai_pages::attachments(&s).map_err(|e| ApiError::Internal(format!("yjs decode: {e}")))?,
        None => ai_pages::html_attachments(html.as_deref().unwrap_or("")),
    };
    // Un lien du texte vers un fichier envoyé de cette instance : un dessin, une image ou un PDF à lire.
    let mut out: Vec<(&'static str, String, String)> = Vec::new();
    for (kind, src, name) in all {
        if kind == "drawing" {
            out.push((kind, src, name));
            continue;
        }
        let local = local_upload(&c.state.base_url, &src);
        if kind != "link" {
            out.push((kind, local.unwrap_or(src), name));
            continue;
        }
        let Some(src) = local else { continue };
        let kind = match src.rsplit('.').next().map(str::to_ascii_lowercase).as_deref() {
            Some("pdf") => "pdf",
            Some("svg" | "png" | "jpg" | "jpeg" | "gif" | "webp") => "image",
            _ => continue,
        };
        if !out.iter().any(|(_, s, _)| *s == src) {
            // Sans texte de lien : le nom du fichier.
            let name = if name.trim().is_empty() { src.rsplit('/').next().unwrap_or("").to_string() } else { name.trim().to_string() };
            out.push((kind, src, name));
        }
    }
    Ok(out)
}

/// Ce que `read_page` en dit.
pub(super) async fn listed(list: &[(&'static str, String, String)]) -> Vec<Value> {
    let mut out = Vec::new();
    for (i, (kind, src, name)) in list.iter().enumerate() {
        let mut v = json!({ "number": i + 1, "type": kind, "name": name });
        if *kind != "drawing" {
            match src.strip_prefix("/uploads/") {
                None => v["outside_looty"] = json!(true),
                // Une page importée peut citer un fichier que l'import n'a pas apporté.
                Some(file) if missing(file).await => v["missing"] = json!(true),
                Some(_) => {}
            }
        }
        out.push(v);
    }
    out
}

/// Aucun fichier envoyé à ce nom : un nom à dossiers n'en est jamais un, et n'est pas cherché sur le disque.
async fn missing(file: &str) -> bool {
    !crate::upload::is_safe_name(file) || tokio::fs::metadata(PathBuf::from(crate::upload::UPLOAD_DIR).join(file)).await.is_err()
}

pub(super) async fn read(c: &Call<'_>) -> ApiResult<Value> {
    let (page, ws) = (c.need_id("page_id")?, c.workspace()?);
    require_page_read(c.pool(), &c.client.user, page).await?;
    let n = match c.args.get("number") {
        None | Some(Value::Null) => 1,
        Some(v) => v.as_u64().filter(|n| *n >= 1).ok_or_else(|| ApiError::bad_request("number must be 1 or more"))? as usize,
    };
    let start = match c.args.get("start") {
        None | Some(Value::Null) => 0,
        Some(v) => v.as_u64().ok_or_else(|| ApiError::bad_request("start must be a positive integer"))? as usize,
    };
    let list = of(c, page).await?;
    let (kind, src, name) = list.get(n - 1).cloned().ok_or_else(|| ApiError::bad_request(format!("this page has {} attachment(s), numbered from 1", list.len())))?;
    let as_png = c.args.get("as_png").and_then(Value::as_bool).unwrap_or(false);
    if let Some(file) = src.strip_prefix("/uploads/").filter(|_| kind != "drawing") {
        if missing(file).await {
            return Err(ApiError::bad_request("the page names this file, but Looty does not have it: an import did not bring it, or it was removed. The person can add it to the page in Looty"));
        }
    }
    if kind == "drawing" && as_png {
        if src.len() as u64 > super::reading::MAX_SVG_FILE {
            return Err(ApiError::bad_request("this drawing is over 8 MB, too large to draw here"));
        }
        let svg = super::scene::svg(&src).ok_or_else(|| ApiError::bad_request("this drawing is empty"))?;
        let mut v = super::reading::drawn(svg.into_bytes(), "Simplified drawing of the scene on a white background: lines, fonts and fills differ a little from the page. Call again without as_png for the exact texts.").await?;
        v["page_id"] = json!(page);
        v["number"] = json!(n);
        v["type"] = json!(kind);
        return Ok(v);
    }
    let text = if kind == "drawing" {
        drawing(&src)
    } else if kind == "image" {
        // Lié depuis le texte (un dessin SVG, une photo) : lu comme les images de la page.
        let file = src.trim_start_matches("/uploads/").to_string();
        upload_in_reach(c, page, ws, &file).await?;
        let path = PathBuf::from(crate::upload::UPLOAD_DIR).join(&file);
        let mut v = super::reading::picture(&path, &file, start, as_png).await?;
        v["page_id"] = json!(page);
        v["number"] = json!(n);
        v["type"] = json!(kind);
        v["name"] = json!(name);
        return Ok(v);
    } else {
        let Some(file) = src.strip_prefix("/uploads/").map(|s| s.split(['?', '#']).next().unwrap_or(s).to_string()) else {
            return Err(ApiError::bad_request("this PDF is hosted outside Looty, which does not fetch it"));
        };
        upload_in_reach(c, page, ws, &file).await?;
        let path = PathBuf::from(crate::upload::UPLOAD_DIR).join(&file);
        if tokio::fs::metadata(&path).await.map_err(|_| ApiError::NotFound)?.len() > crate::extract::MAX_FILE_BYTES as u64 {
            return Err(ApiError::bad_request("this PDF is over 25 MB, too large to read here"));
        }
        let bytes = tokio::fs::read(&path).await.map_err(|_| ApiError::NotFound)?;
        let read = tokio::task::spawn_blocking(move || crate::extract::extract(&file, "application/pdf", &bytes)).await.map_err(|e| ApiError::Internal(e.to_string()))?;
        match read {
            Ok(x) => x.pages.iter().enumerate().map(|(i, p)| format!("--- page {} ---\n{p}", i + 1)).collect::<Vec<_>>().join("\n\n"),
            Err(crate::extract::ExtractError::NoText) => return Err(ApiError::bad_request("this PDF has no text layer (a scan, for example): its text cannot be read here")),
            Err(_) => return Err(ApiError::bad_request("this PDF cannot be read (damaged or encrypted)")),
        }
    };
    let total = text.chars().count();
    let mut v = json!({ "page_id": page, "number": n, "type": kind, "name": name, "text": text.chars().skip(start).take(MAX_READ_CHARS).collect::<String>() });
    if start.saturating_add(MAX_READ_CHARS) < total {
        v["next_start"] = json!(start + MAX_READ_CHARS);
    }
    Ok(v)
}

/// Un dessin Excalidraw en texte : ses textes de haut en bas, puis ses flèches entre formes nommées.
pub(super) fn drawing(scene: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(scene) else { return String::new() };
    let all: Vec<&Value> = v["elements"].as_array().into_iter().flatten().filter(|e| e["isDeleted"] != true).collect();
    // Texte posé dans une forme : il la nomme.
    let mut label: HashMap<&str, String> = HashMap::new();
    for e in &all {
        if let (Some(t), Some(holder)) = (e["text"].as_str(), e["containerId"].as_str()) {
            label.insert(holder, t.trim().to_string());
        }
    }
    let mut texts: Vec<(f64, f64, &str)> = all.iter().filter(|e| e["type"] == "text" && e["containerId"].is_null()).filter_map(|e| Some((e["y"].as_f64()?, e["x"].as_f64()?, e["text"].as_str()?))).collect();
    texts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut shapes: Vec<(f64, f64, String)> = all.iter().filter(|e| !matches!(e["type"].as_str(), Some("arrow" | "line"))).filter_map(|e| Some((e["y"].as_f64()?, e["x"].as_f64()?, label.get(e["id"].as_str()?)?.clone()))).filter(|(_, _, l)| !l.is_empty()).collect();
    shapes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let name = |id: &str| label.get(id).cloned().filter(|l| !l.is_empty()).unwrap_or_else(|| "(sans texte)".into());
    let mut arrows = Vec::new();
    let mut lines = 0;
    for e in all.iter().filter(|e| matches!(e["type"].as_str(), Some("arrow" | "line"))) {
        match (e["startBinding"]["elementId"].as_str(), e["endBinding"]["elementId"].as_str()) {
            (Some(a), Some(b)) => {
                let sign = if e["type"] == "arrow" && !e["endArrowhead"].is_null() { "→" } else { "—" };
                let on = e["id"].as_str().and_then(|id| label.get(id)).map(|l| format!(" : {l}")).unwrap_or_default();
                arrows.push(format!("{} {sign} {}{on}", name(a), name(b)));
            }
            _ => lines += 1,
        }
    }
    let mut out = Vec::new();
    if !shapes.is_empty() {
        out.push(format!("Shapes with text:\n{}", shapes.iter().map(|s| format!("- {}", s.2.replace('\n', " "))).collect::<Vec<_>>().join("\n")));
    }
    if !arrows.is_empty() {
        out.push(format!("Arrows and links between shapes:\n{}", arrows.iter().map(|a| format!("- {}", a.replace('\n', " "))).collect::<Vec<_>>().join("\n")));
    }
    if !texts.is_empty() {
        out.push(format!("Other texts, top to bottom:\n{}", texts.iter().map(|t| format!("- {}", t.2.trim().replace('\n', " "))).collect::<Vec<_>>().join("\n")));
    }
    let free = all.iter().filter(|e| matches!(e["type"].as_str(), Some("freedraw" | "image"))).count() + lines;
    if free > 0 {
        out.push(format!("Also {free} free stroke(s), picture(s) or line(s) not attached to shapes, which words cannot describe: give `as_png` to see the drawing."));
    }
    if out.is_empty() {
        "This drawing is empty.".into()
    } else {
        out.join("\n\n")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_drawn_graph_reads_as_its_nodes_and_edges() {
        let scene = r#"{"elements":[
            {"id":"a","type":"ellipse","x":0,"y":0},{"id":"ta","type":"text","containerId":"a","text":"A","x":0,"y":0},
            {"id":"b","type":"ellipse","x":100,"y":0},{"id":"tb","type":"text","containerId":"b","text":"B","x":100,"y":0},
            {"id":"e","type":"arrow","x":0,"y":0,"startBinding":{"elementId":"a"},"endBinding":{"elementId":"b"},"endArrowhead":"arrow"},
            {"id":"te","type":"text","containerId":"e","text":"3","x":50,"y":0},
            {"id":"f","type":"line","x":0,"y":0,"startBinding":{"elementId":"b"},"endBinding":{"elementId":"a"}},
            {"id":"t","type":"text","text":"Graphe G","x":0,"y":-50},{"id":"d","type":"text","text":"gone","isDeleted":true,"x":0,"y":0},
            {"id":"p","type":"freedraw","x":0,"y":0}]}"#;
        let s = super::drawing(scene);
        for part in ["- A\n- B", "- A → B : 3", "- B — A", "Other texts, top to bottom:\n- Graphe G", "Also 1 free"] {
            assert!(s.contains(part), "{part}: {s}");
        }
        assert!(!s.contains("gone"));
        assert_eq!(super::drawing("{}"), "This drawing is empty.");
        assert_eq!(super::drawing("oops"), "");
    }
}
