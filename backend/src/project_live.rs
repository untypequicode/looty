//! Contenu d'un fichier de projet remplacé hors de l'éditeur : client MCP, version restaurée, envoi, API (issue #651).
//!
//! Le fichier peut être ouvert, ou l'avoir été : chaque onglet garde l'historique Yjs du document. Un contenu neuf avec
//! un historique neuf s'ajouterait donc à l'ancien au lieu de le remplacer. Ici le remplacement est une modification de
//! l'état enregistré (`project_files.yjs_state`), dans le même historique ; le serveur de collaboration la fusionne dans
//! le document ouvert (NOTIFY `looty_file_reset`).
//!
//! Frappes en cours : `flush` fait d'abord enregistrer ce qui est tapé, qui entre ainsi dans la version gardée. Ce qui
//! est tapé pendant ou après le remplacement (onglet hors ligne compris) s'ajoute au nouveau contenu.

use serde_json::{json, Value};
use sqlx::postgres::PgListener;
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;
use yrs::updates::decoder::Decode;
use yrs::{Any, Array, ArrayRef, Doc, GetString, Map, MapPrelim, MapRef, OffsetKind, Options, Out, ReadTxn, StateVector, Text, TextPrelim, Transact, TransactionMut, Update};

use crate::error::{ApiError, ApiResult};

/// Serveur de collaboration arrêté : on n'attend pas plus longtemps ses frappes.
const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);
/// Comme `collaboration/notebook.js`.
const MAX_CELLS: usize = 2000;

/// Fait enregistrer ce qui est tapé dans un fichier ouvert, et l'attend. Sans effet sur un fichier jamais ouvert.
pub(crate) async fn flush(pool: &PgPool, file: Uuid) -> ApiResult<()> {
    let opened: Option<bool> = sqlx::query_scalar("SELECT yjs_state IS NOT NULL FROM project_files WHERE id = $1").bind(file).fetch_optional(pool).await?;
    if opened != Some(true) {
        return Ok(());
    }
    let nonce = Uuid::new_v4().to_string();
    let mut listener = PgListener::connect_with(pool).await?;
    listener.listen("looty_file_flushed").await?;
    sqlx::query("SELECT pg_notify('looty_file_flush', $1)").bind(format!("{file} {nonce}")).execute(&mut listener).await?;
    let answered = tokio::time::timeout(FLUSH_TIMEOUT, async {
        loop {
            if listener.recv().await?.payload() == nonce {
                return Ok::<_, sqlx::Error>(());
            }
        }
    })
    .await;
    match answered {
        Ok(r) => r?,
        Err(_) => tracing::warn!("project file {file}: the collaboration server did not answer, unsaved typing may be missing"),
    }
    Ok(())
}

/// Ce que devient le fichier.
#[derive(Default)]
pub(crate) struct Replace<'a> {
    /// Texte, ou rien pour un fichier binaire.
    pub content: Option<&'a str>,
    /// Fichier binaire, rangé sous uploads/ : (chemin, taille).
    pub blob: Option<(&'a str, i64)>,
    pub mime: Option<&'a str>,
    /// Garde le contenu remplacé dans les versions, au nom de ce client.
    pub keep_via: Option<&'a str>,
    /// Contenu à partir duquel le nouveau a été calculé : s'il a changé, rien n'est écrit (`file_changed_meanwhile`).
    pub expected: Option<&'a str>,
}

/// Remplace le contenu d'un fichier existant ; les éditeurs ouverts le reçoivent en direct.
pub(crate) async fn replace(pool: &PgPool, file: Uuid, user: Uuid, new: Replace<'_>) -> ApiResult<()> {
    let mut tx = pool.begin().await?;
    let (project, path, before, live): (Uuid, String, Option<String>, Option<Vec<u8>>) =
        sqlx::query_as("SELECT project_id, path, content, yjs_state FROM project_files WHERE id = $1 AND NOT is_dir FOR UPDATE").bind(file).fetch_optional(&mut *tx).await?.ok_or(ApiError::NotFound)?;
    if new.expected.is_some_and(|e| e != before.as_deref().unwrap_or("")) {
        return Err(ApiError::Conflict("file_changed_meanwhile".into()));
    }
    if let Some(via) = new.keep_via {
        crate::project_versions::keep(&mut tx, project, &path, user, via).await?;
    }
    let text = new.content.unwrap_or("");
    // Jamais ouvert : pas d'historique à suivre. Illisible : personne n'a pu l'ouvrir, il sera reconstruit.
    let live = live.filter(|s| !s.is_empty()).and_then(|s| {
        let next = if crate::public_project::is_notebook(&path) { notebook_state(&s, text) } else { text_state(&s, text) };
        next.map_err(|e| tracing::error!("project file {file}: unreadable live state: {e}")).ok()
    });
    sqlx::query("UPDATE project_files SET content = $2, blob_path = $3, mime = COALESCE($4, mime), size = $5, yjs_state = $6, updated_at = NOW(), updated_by = $7 WHERE id = $1")
        .bind(file)
        .bind(new.content)
        .bind(new.blob.map(|b| b.0))
        .bind(new.mime)
        .bind(new.blob.map_or(text.len() as i64, |b| b.1))
        .bind(live)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    sqlx::query("SELECT pg_notify('looty_file_reset', $1)").bind(file.to_string()).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

fn load(state: &[u8]) -> Result<Doc, String> {
    let doc = Doc::with_options(Options { offset_kind: OffsetKind::Utf16, ..Options::default() });
    let update = Update::decode_v1(state).map_err(|e| e.to_string())?;
    doc.transact_mut().apply_update(update).map_err(|e| e.to_string())?;
    Ok(doc)
}

fn save(doc: &Doc) -> Vec<u8> {
    doc.transact().encode_state_as_update_v1(&StateVector::default())
}

fn units(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// Ne touche que le passage qui diffère : le reste, et ce qui y est tapé au même moment, ne bouge pas.
fn set_text<T: Text + GetString>(txn: &mut TransactionMut, text: &T, new: &str) {
    let old = text.get_string(txn);
    if old == new {
        return;
    }
    let start: usize = old.chars().zip(new.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    let end: usize = old[start..].chars().rev().zip(new[start..].chars().rev()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    let at = units(&old[..start]);
    let gone = units(&old[start..old.len() - end]);
    if gone > 0 {
        text.remove_range(txn, at, gone);
    }
    let added = &new[start..new.len() - end];
    if !added.is_empty() {
        text.insert(txn, at, added);
    }
}

fn text_state(state: &[u8], new: &str) -> Result<Vec<u8>, String> {
    let doc = load(state)?;
    let text = doc.get_or_insert_text("content");
    set_text(&mut doc.transact_mut(), &text, new);
    Ok(save(&doc))
}

/// Cellule nbformat, dans la forme du document partagé (`collaboration/notebook.js`).
struct Cell {
    id: String,
    kind: &'static str,
    source: String,
    outputs: Value,
    count: Option<f64>,
    meta: Value,
    attachments: Option<Value>,
}

impl Cell {
    fn from_json(c: &Value) -> Self {
        let filled = |v: &Value| v.as_object().is_some_and(|o| !o.is_empty());
        Cell {
            id: c["id"].as_str().filter(|s| !s.is_empty()).map_or_else(|| Uuid::new_v4().simple().to_string()[..8].to_string(), |s| s.chars().take(64).collect()),
            kind: match c["cell_type"].as_str() {
                Some("markdown") => "markdown",
                Some("raw") => "raw",
                _ => "code",
            },
            source: match &c["source"] {
                Value::String(s) => s.clone(),
                Value::Array(l) => l.iter().filter_map(Value::as_str).collect(),
                _ => String::new(),
            },
            outputs: if c["outputs"].is_array() { c["outputs"].clone() } else { json!([]) },
            count: c["execution_count"].as_f64(),
            meta: if c["metadata"].is_object() { c["metadata"].clone() } else { json!({}) },
            attachments: Some(&c["attachments"]).filter(|a| filled(a)).cloned(),
        }
    }

    /// Met la cellule du document dans cet état ; un champ inchangé n'est pas réécrit.
    fn write(&self, txn: &mut TransactionMut, map: &MapRef) {
        match map.get(txn, "source") {
            Some(Out::YText(t)) => set_text(txn, &t, &self.source),
            _ => {
                map.insert(txn, "source", TextPrelim::new(self.source.clone()));
            }
        }
        for (key, value) in [("id", &self.id[..]), ("type", self.kind)] {
            if string(txn, map, key).as_deref() != Some(value) {
                map.insert(txn, key, value);
            }
        }
        let count = match map.get(txn, "count") {
            Some(Out::Any(Any::Number(n))) => n.as_f64(),
            _ => None,
        };
        if count != self.count || !map.contains_key(txn, "count") {
            map.insert(txn, "count", self.count.map_or(Any::Null, Any::from));
        }
        set_json(txn, map, "outputs", &self.outputs);
        set_json(txn, map, "meta", &self.meta);
        match &self.attachments {
            Some(a) => set_json(txn, map, "attachments", a),
            None if map.contains_key(txn, "attachments") => {
                map.remove(txn, "attachments");
            }
            None => {}
        }
    }
}

fn string<T: ReadTxn>(txn: &T, map: &MapRef, key: &str) -> Option<String> {
    match map.get(txn, key) {
        Some(Out::Any(Any::String(s))) => Some(s.to_string()),
        _ => None,
    }
}

fn set_json(txn: &mut TransactionMut, map: &MapRef, key: &str, value: &Value) {
    if string(txn, map, key).and_then(|s| serde_json::from_str::<Value>(&s).ok()).as_ref() != Some(value) {
        map.insert(txn, key, value.to_string());
    }
}

fn cell_at<T: ReadTxn>(txn: &T, cells: &ArrayRef, i: u32) -> Option<MapRef> {
    match cells.get(txn, i) {
        Some(Out::YMap(m)) => Some(m),
        _ => None,
    }
}

/// Une cellule est reconnue à son identifiant : gardée, elle ne change que là où elle diffère.
fn notebook_state(state: &[u8], new: &str) -> Result<Vec<u8>, String> {
    let nb: Value = serde_json::from_str(new).unwrap_or(Value::Null);
    // Vide ou illisible : un notebook d'une cellule, comme à l'ouverture.
    let wanted: Vec<Cell> = match nb["cells"].as_array() {
        Some(l) => l.iter().take(MAX_CELLS).map(Cell::from_json).collect(),
        None => vec![Cell::from_json(&json!({}))],
    };
    let mut metadata = if nb["metadata"].is_object() { nb["metadata"].clone() } else { json!({}) };
    if metadata["kernelspec"].is_null() {
        metadata["kernelspec"] = json!({ "name": "python3", "display_name": "Python 3 (Pyodide)", "language": "python" });
    }
    if metadata["language_info"].is_null() {
        metadata["language_info"] = json!({ "name": "python" });
    }

    let doc = load(state)?;
    let cells = doc.get_or_insert_array("cells");
    let meta = doc.get_or_insert_map("meta");
    let mut txn = doc.transact_mut();
    let old: Vec<Option<String>> = (0..cells.len(&txn)).map(|i| cell_at(&txn, &cells, i).and_then(|m| string(&txn, &m, "id"))).collect();
    let same = |i: usize, j: usize| old[i].as_deref() == Some(&wanted[j].id[..]);
    // Plus longue suite commune : `common[i][j]` pour les cellules à partir de i (avant) et j (après).
    let (n, m) = (old.len(), wanted.len());
    let mut common = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            common[i][j] = if same(i, j) { common[i + 1][j + 1] + 1 } else { common[i + 1][j].max(common[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut at) = (0, 0, 0u32);
    while i < n || j < m {
        if i < n && j < m && same(i, j) {
            if let Some(map) = cell_at(&txn, &cells, at) {
                wanted[j].write(&mut txn, &map);
            }
            (i, j, at) = (i + 1, j + 1, at + 1);
        } else if i < n && (j == m || common[i + 1][j] >= common[i][j + 1]) {
            cells.remove(&mut txn, at);
            i += 1;
        } else {
            let map = cells.insert(&mut txn, at, MapPrelim::default());
            wanted[j].write(&mut txn, &map);
            (j, at) = (j + 1, at + 1);
        }
    }
    set_json(&mut txn, &meta, "nb", &json!({ "metadata": metadata, "nbformat": 4, "nbformat_minor": 5 }));
    drop(txn);
    Ok(save(&doc))
}

#[cfg(test)]
#[path = "project_live_tests.rs"]
mod tests;
