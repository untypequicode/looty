//! Dupliquer un portail dans son espace : ses pages propres, son apparence et ses fichiers sont copiés, ses liens
//! vers les documents restent les mêmes. La copie n'est pas publiée, a sa propre adresse et aucun accès réglé.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use uuid::Uuid;

use super::build::{self, Space};
use super::{require_compose, row, store, Appearance};
use crate::access::{level, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

#[derive(Deserialize)]
pub struct DuplicateReq {
    title: Option<String>,
}

pub async fn duplicate(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, Json(b): Json<DuplicateReq>) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = &state.pool;
    require_compose(pool, &user, ws, id).await?;
    crate::access::require_perm(pool, &user, ws, |p| p.docs >= level::EDIT).await?;
    let source = row(pool, id).await?;
    let space = Space::load(pool, user.id, ws).await?;
    build::sync_own_pages(pool, id, &space).await?;
    // Sous la même page, si la personne peut y écrire ; sinon à la racine.
    let parent = space.pages.get(&id).and_then(|p| p.parent_id).filter(|p| space.level(*p) >= level::EDIT);
    let q = store::quota(pool, ws).await?;
    let weight: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(size), 0)::bigint FROM portal_files WHERE portal_id = $1 AND role <> 'contribution'").bind(id).fetch_one(pool).await?;
    if q.used + weight > q.limit {
        return Err(ApiError::bad_request("portal_quota"));
    }
    let title = super::clean_title(b.title.as_deref().unwrap_or(""))?.unwrap_or_else(|| source.title.clone());

    // Pages propres que la personne peut lire, parents d'abord ; une page masquée pour elle n'est pas copiée.
    let own: Vec<Uuid> = space.below(id).into_iter().filter(|p| space.level(*p) >= level::READ && space.pages.get(p).is_some_and(|m| m.private_to.is_none())).collect();
    let mut tx = pool.begin().await?;
    let copy: Uuid = sqlx::query_scalar(
        "INSERT INTO pages_all (workspace_id, parent_id, title, icon, created_by, updated_by, default_view, private_to, position)
         SELECT workspace_id, $2, $3, icon, $4, $4, 'portal', private_to, (SELECT COALESCE(MAX(position), 0) + 65536 FROM pages WHERE workspace_id = $5 AND parent_id IS NOT DISTINCT FROM $2)
         FROM pages_all WHERE id = $1 RETURNING id",
    )
    .bind(id)
    .bind(parent)
    .bind(&title)
    .bind(user.id)
    .bind(ws)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO portals (page_id, code) VALUES ($1, $2)").bind(copy).bind(super::new_code()).execute(&mut *tx).await?;
    let mut pages: HashMap<Uuid, Uuid> = HashMap::from([(id, copy)]);
    let mut projects: Vec<(Uuid, Uuid)> = Vec::new();
    for p in &own {
        let Some(under) = space.pages.get(p).and_then(|m| m.parent_id).and_then(|x| pages.get(&x)).copied() else { continue };
        let new: Uuid = sqlx::query_scalar(
            "INSERT INTO pages_all (workspace_id, parent_id, title, icon, content, yjs_state, created_by, updated_by, position, default_view, canvas_state, canvas_count, canvas_text, canvas_preview, canvas_updated_at,
                                    slides_state, slides_count, slides_text, slides_preview, slides_preview_at, slides_outline, slides_markdown, slides_updated_at, keywords, private_to)
             SELECT workspace_id, $2, title, icon, content, yjs_state, $3, $3, position, default_view, canvas_state, canvas_count, canvas_text, canvas_preview, canvas_updated_at,
                    slides_state, slides_count, slides_text, slides_preview, slides_preview_at, slides_outline, slides_markdown, slides_updated_at, keywords, (SELECT private_to FROM pages_all WHERE id = $2)
             FROM pages_all WHERE id = $1 RETURNING id",
        )
        .bind(p)
        .bind(under)
        .bind(user.id)
        .fetch_one(&mut *tx)
        .await?;
        pages.insert(*p, new);
        if let Some(project) = space.pages.get(p).and_then(|m| m.project_id) {
            let twin: Uuid = sqlx::query_scalar("INSERT INTO projects (workspace_id, kind, name, settings, created_by, private_to) SELECT workspace_id, kind, name, settings, $2, (SELECT private_to FROM pages_all WHERE id = $3) FROM projects WHERE id = $1 RETURNING id")
                .bind(project)
                .bind(user.id)
                .bind(new)
                .fetch_one(&mut *tx)
                .await?;
            sqlx::query("UPDATE pages_all SET project_id = $2 WHERE id = $1").bind(new).bind(twin).execute(&mut *tx).await?;
            projects.push((project, twin));
        }
    }
    // Liens entre pages propres : ceux de la copie mènent à la copie. Un identifiant garde sa longueur, l'état Yjs
    // reste donc lisible.
    let swaps: Vec<(Vec<u8>, Vec<u8>)> = pages.iter().map(|(a, b)| (a.to_string().into_bytes(), b.to_string().into_bytes())).collect();
    for p in own.iter().filter_map(|p| pages.get(p)) {
        type States = (Option<String>, Option<Vec<u8>>, Option<Vec<u8>>, Option<Vec<u8>>);
        let (content, yjs, slides, canvas): States = sqlx::query_as("SELECT content, yjs_state, slides_state, canvas_state FROM pages_all WHERE id = $1").bind(p).fetch_one(&mut *tx).await?;
        sqlx::query("UPDATE pages_all SET content = $2, yjs_state = $3, slides_state = $4, canvas_state = $5 WHERE id = $1")
            .bind(p)
            .bind(content.map(|c| String::from_utf8(swap(c.into_bytes(), &swaps)).unwrap_or_default()))
            .bind(yjs.map(|b| swap(b, &swaps)))
            .bind(slides.map(|b| swap(b, &swaps)))
            .bind(canvas.map(|b| swap(b, &swaps)))
            .execute(&mut *tx)
            .await?;
    }
    // Fichiers et logo.
    let mut files: HashMap<Uuid, Uuid> = HashMap::new();
    let rows: Vec<(Uuid, String, i64)> = sqlx::query_as("SELECT id, hash, size FROM portal_files WHERE portal_id = $1 AND role <> 'contribution'").bind(id).fetch_all(&mut *tx).await?;
    for (f, hash, size) in rows {
        let a = store::Asset { name: "file".into(), mime: String::new(), hash: hash.clone(), size, origin: store::Origin::File(store::blob(id, &hash)) };
        store::put(&mut tx, copy, &a).await?;
        let new: Uuid = sqlx::query_scalar("INSERT INTO portal_files (portal_id, name, mime, size, hash, role, created_by) SELECT $2, name, mime, size, hash, role, $3 FROM portal_files WHERE id = $1 RETURNING id")
            .bind(f)
            .bind(copy)
            .bind(user.id)
            .fetch_one(&mut *tx)
            .await?;
        files.insert(f, new);
    }
    let mut look = Appearance::read(&source.appearance);
    look.logo = look.logo.and_then(|l| files.get(&l).copied());
    look.home_page = look.home_page.map(|p| pages.get(&p).copied().unwrap_or(p));
    sqlx::query("UPDATE portals SET appearance = $2 WHERE page_id = $1").bind(copy).bind(json!(look)).execute(&mut *tx).await?;
    // Structure : mêmes documents reliés, pages propres et fichiers remplacés par leur copie.
    let nodes = build::nodes_of(pool, id).await?;
    // Dupliquer, c'est relier : un document d'un autre espace que la personne ne pourrait pas relier n'est pas repris.
    let mut refused = std::collections::HashSet::new();
    for n in &nodes {
        if !super::may_widen(pool, &user, ws, n).await? {
            refused.insert(n.id);
        }
    }
    let own_all: std::collections::HashSet<Uuid> = space.below(id).into_iter().collect();
    let mut placed: HashMap<Uuid, Option<Uuid>> = HashMap::new();
    let mut left: Vec<&build::Node> = nodes.iter().collect();
    while !left.is_empty() {
        let before = left.len();
        let mut wait = Vec::new();
        for n in left {
            let under = match n.parent_id {
                Some(p) => match placed.get(&p) {
                    Some(x) => *x,
                    None => {
                        wait.push(n);
                        continue;
                    }
                },
                None => None,
            };
            let target = match (n.kind.as_str(), n.target_id) {
                _ if refused.contains(&n.id) => None,
                ("page", Some(t)) if own_all.contains(&t) => pages.get(&t).copied(),
                ("file", Some(t)) => files.get(&t).copied(),
                (_, t) => t,
            };
            // Page propre non copiée : sa place aussi disparaît (ce qu'elle portait passe à son parent).
            if n.kind != "section" && target.is_none() {
                placed.insert(n.id, under);
                continue;
            }
            let new: Uuid = sqlx::query_scalar(
                "INSERT INTO portal_nodes (portal_id, parent_id, position, kind, target_id, title, icon, with_subpages, offer_sources, hidden, runnable, on_home, source_workspace) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) RETURNING id",
            )
            .bind(copy)
            .bind(under)
            .bind(n.position)
            .bind(&n.kind)
            .bind(target)
            .bind(&n.title)
            .bind(&n.icon)
            .bind(n.with_subpages)
            .bind(n.offer_sources)
            .bind(n.hidden)
            .bind(n.runnable)
            .bind(n.on_home)
            .bind(n.source_workspace)
            .fetch_one(&mut *tx)
            .await?;
            placed.insert(n.id, Some(new));
        }
        if wait.len() == before {
            break;
        }
        left = wait;
    }
    sqlx::query("INSERT INTO portal_exclusions (portal_id, page_id) SELECT $2, page_id FROM portal_exclusions WHERE portal_id = $1").bind(id).bind(copy).execute(&mut *tx).await?;
    for (from, to) in &projects {
        copy_project_files(&mut tx, *from, *to, user.id).await?;
    }
    tx.commit().await?;
    crate::activity::log_page(pool, copy, ws, user.id, "create").await;
    for p in pages.values() {
        let mut page: crate::page::Page = sqlx::query_as("SELECT p.*, (SELECT kind FROM projects pr WHERE pr.id = p.project_id) AS project_kind FROM pages p WHERE p.id = $1").bind(p).fetch_one(pool).await?;
        page.content = None;
        state.emit(ws, json!({ "type": "PAGE_CREATED", "page": page })).await;
    }
    Ok((StatusCode::CREATED, Json(json!({ "id": copy }))))
}

/// Remplace chaque identifiant par son double, sur place.
fn swap(mut data: Vec<u8>, swaps: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    const LEN: usize = 36;
    let mut i = 0;
    while i + LEN <= data.len() {
        // Forme d'un UUID : tirets à leur place, avant toute comparaison.
        if data[i + 8] == b'-' && data[i + 13] == b'-' {
            if let Some((_, to)) = swaps.iter().find(|(from, _)| data[i..i + LEN] == from[..]) {
                data[i..i + LEN].copy_from_slice(to);
                i += LEN;
                continue;
            }
        }
        i += 1;
    }
    data
}

/// Fichiers d'un projet : textes en base, binaires et dernier PDF recopiés sur le disque.
async fn copy_project_files(tx: &mut sqlx::PgConnection, from: Uuid, to: Uuid, by: Uuid) -> ApiResult<()> {
    let io = |e: std::io::Error| ApiError::Internal(e.to_string());
    let root = PathBuf::from(crate::upload::UPLOAD_DIR);
    let files: Vec<(String, bool, Option<String>, Option<String>, Option<String>, i64)> = sqlx::query_as("SELECT path, is_dir, content, blob_path, mime, size FROM project_files WHERE project_id = $1").bind(from).fetch_all(&mut *tx).await?;
    tokio::fs::create_dir_all(root.join("projects").join(to.to_string())).await.map_err(io)?;
    for (path, is_dir, content, blob, mime, size) in files {
        let new = match &blob {
            Some(b) => {
                let rel = format!("projects/{to}/{}", Uuid::new_v4());
                // Fichier déjà absent du disque : la copie le montre comme l'original, manquant.
                let _ = tokio::fs::copy(root.join(b), root.join(&rel)).await;
                Some(rel)
            }
            None => None,
        };
        sqlx::query("INSERT INTO project_files (project_id, path, is_dir, content, blob_path, mime, size, updated_by) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)")
            .bind(to)
            .bind(path)
            .bind(is_dir)
            .bind(content)
            .bind(new)
            .bind(mime)
            .bind(size)
            .bind(by)
            .execute(&mut *tx)
            .await?;
    }
    let _ = tokio::fs::copy(crate::latex::output_path(from), crate::latex::output_path(to)).await;
    Ok(())
}
