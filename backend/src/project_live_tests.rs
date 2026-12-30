//! Un onglet garde l'historique du fichier ; le remplacement, fusionné dedans, doit donner exactement le nouveau contenu.

use super::*;

fn state_of(text: &str) -> Vec<u8> {
    let doc = Doc::new();
    let t = doc.get_or_insert_text("content");
    t.insert(&mut doc.transact_mut(), 0, text);
    save(&doc)
}

fn text_of(doc: &Doc) -> String {
    let t = doc.get_or_insert_text("content");
    let s = t.get_string(&doc.transact());
    s
}

fn merge(doc: &Doc, state: &[u8]) {
    doc.transact_mut().apply_update(Update::decode_v1(state).unwrap()).unwrap();
}

#[test]
fn an_open_tab_ends_with_exactly_the_new_text() {
    let template = state_of("<h1>modèle</h1>\n");
    let tab = load(&template).unwrap();
    let mut state = template;
    for new in ["<h1>A 🎉</h1>\n<p>un</p>\n", "<h1>B 🎈</h1>\n<p>deux</p>\n", "", "fin"] {
        state = text_state(&state, new).unwrap();
        merge(&tab, &state);
        assert_eq!(text_of(&tab), new);
        assert_eq!(text_of(&load(&state).unwrap()), new);
    }
}

#[test]
fn what_an_offline_tab_typed_is_added_without_the_old_text() {
    let template = state_of("ancien texte");
    let tab = load(&template).unwrap();
    let t = tab.get_or_insert_text("content");
    t.insert(&mut tab.transact_mut(), 12, " FRAPPE");
    let first = text_state(&template, "premier jet").unwrap();
    let second = text_state(&first, "second jet").unwrap();
    merge(&tab, &second);
    let server = load(&second).unwrap();
    merge(&server, &save(&tab));
    let text = text_of(&server);
    assert_eq!(text, text_of(&tab));
    assert_eq!(text.replace(" FRAPPE", ""), "second jet");
    assert!(text.contains(" FRAPPE"));
}

#[test]
fn a_correction_leaves_typing_elsewhere_alone() {
    let state = state_of("début milieu fin");
    let tab = load(&state).unwrap();
    let t = tab.get_or_insert_text("content");
    t.insert(&mut tab.transact_mut(), 0, "» ");
    merge(&tab, &text_state(&state, "début centre fin").unwrap());
    assert_eq!(text_of(&tab), "» début centre fin");
}

fn notebook(cells: &[(&str, &str, &str)]) -> String {
    let cells: Vec<Value> = cells.iter().map(|(id, kind, source)| json!({ "id": id, "cell_type": kind, "metadata": {}, "source": source, "outputs": [{ "text": id }], "execution_count": 3 })).collect();
    json!({ "cells": cells, "metadata": {}, "nbformat": 4, "nbformat_minor": 5 }).to_string()
}

/// (identifiant, type, source) des cellules, et sorties de la première.
fn cells_of(doc: &Doc) -> (Vec<(String, String, String)>, String) {
    let cells = doc.get_or_insert_array("cells");
    let txn = doc.transact();
    let all: Vec<MapRef> = (0..cells.len(&txn)).map(|i| cell_at(&txn, &cells, i).unwrap()).collect();
    let source = |m: &MapRef| match m.get(&txn, "source") {
        Some(Out::YText(t)) => t.get_string(&txn),
        _ => panic!("no source"),
    };
    let first = all.first().and_then(|m| string(&txn, m, "outputs")).unwrap_or_default();
    (all.iter().map(|m| (string(&txn, m, "id").unwrap(), string(&txn, m, "type").unwrap(), source(m))).collect(), first)
}

fn expect(cells: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    cells.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect()
}

#[test]
fn cells_are_replaced_not_doubled() {
    let empty = save(&Doc::new());
    let mut state = notebook_state(&empty, &notebook(&[("a", "markdown", "# TP"), ("b", "code", "x = 1"), ("c", "code", "print(x)")])).unwrap();
    let tab = load(&state).unwrap();
    // Correction d'une cellule, retrait, ajout, puis ordre inversé.
    for next in [
        vec![("a", "markdown", "# TP 🎉"), ("b", "code", "x = 2"), ("c", "code", "print(x)")],
        vec![("d", "code", "1"), ("c", "code", "print(x)")],
        vec![("c", "code", "print(x)"), ("d", "raw", "1"), ("e", "code", "")],
    ] {
        state = notebook_state(&state, &notebook(&next)).unwrap();
        merge(&tab, &state);
        assert_eq!(cells_of(&tab).0, expect(&next));
        assert_eq!(cells_of(&tab).1, format!("[{{\"text\":\"{}\"}}]", next[0].0));
    }
    // Fichier illisible : un notebook d'une cellule vide, comme à l'ouverture.
    merge(&tab, &notebook_state(&state, "pas du JSON").unwrap());
    let (cells, _) = cells_of(&tab);
    assert_eq!((cells.len(), &cells[0].1[..], &cells[0].2[..]), (1, "code", ""));
}

#[test]
fn an_unchanged_notebook_writes_nothing() {
    let nb = notebook(&[("a", "markdown", "# TP"), ("b", "code", "x = 1")]);
    let state = notebook_state(&save(&Doc::new()), &nb).unwrap();
    let before = load(&state).unwrap().transact().state_vector();
    let after = load(&notebook_state(&state, &nb).unwrap()).unwrap().transact().state_vector();
    assert_eq!(before, after);
}

async fn opened_file(pool: &PgPool, text: &str) -> (Uuid, Uuid) {
    let user: Uuid = sqlx::query_scalar("INSERT INTO users (email, name) VALUES ('ana@x.io', 'Ana') RETURNING id").fetch_one(pool).await.unwrap();
    let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('W') RETURNING id").fetch_one(pool).await.unwrap();
    let project: Uuid = sqlx::query_scalar("INSERT INTO projects (workspace_id, kind, name, created_by) VALUES ($1, 'site', 'P', $2) RETURNING id").bind(ws).bind(user).fetch_one(pool).await.unwrap();
    let file = sqlx::query_scalar("INSERT INTO project_files (project_id, path, content, yjs_state) VALUES ($1, 'index.html', $2, $3) RETURNING id").bind(project).bind(text).bind(state_of(text)).fetch_one(pool).await.unwrap();
    (file, user)
}

/// Le serveur de collaboration, réduit à sa réponse : il enregistre `typed`, puis le dit.
async fn collaboration(pool: &PgPool, file: Uuid, typed: &'static str) -> tokio::task::JoinHandle<()> {
    let pool = pool.clone();
    let mut l = PgListener::connect_with(&pool).await.unwrap();
    l.listen("looty_file_flush").await.unwrap();
    tokio::spawn(async move {
        let n = l.recv().await.unwrap();
        let (id, nonce) = n.payload().split_once(' ').unwrap();
        assert_eq!(id, file.to_string());
        sqlx::query("UPDATE project_files SET content = $2, yjs_state = $3 WHERE id = $1").bind(file).bind(typed).bind(state_of(typed)).execute(&pool).await.unwrap();
        sqlx::query("SELECT pg_notify('looty_file_flushed', $1)").bind(nonce).execute(&pool).await.unwrap();
    })
}

#[sqlx::test]
async fn unsaved_typing_goes_to_the_kept_version(pool: PgPool) {
    let (file, user) = opened_file(&pool, "modèle").await;
    let server = collaboration(&pool, file, "modèle et frappes").await;
    flush(&pool, file).await.unwrap();
    server.await.unwrap();
    let mut told = PgListener::connect_with(&pool).await.unwrap();
    told.listen("looty_file_reset").await.unwrap();
    replace(&pool, file, user, Replace { content: Some("neuf"), keep_via: Some("Claude"), ..Default::default() }).await.unwrap();
    assert_eq!(told.recv().await.unwrap().payload(), file.to_string());
    let (content, state): (String, Vec<u8>) = sqlx::query_as("SELECT content, yjs_state FROM project_files WHERE id = $1").bind(file).fetch_one(&pool).await.unwrap();
    assert_eq!((&content[..], &text_of(&load(&state).unwrap())[..]), ("neuf", "neuf"));
    let kept: Vec<String> = sqlx::query_scalar("SELECT content FROM project_file_versions").fetch_all(&pool).await.unwrap();
    assert_eq!(kept, ["modèle et frappes"]);
}

#[sqlx::test]
async fn a_text_computed_from_an_older_content_is_not_written(pool: PgPool) {
    let (file, user) = opened_file(&pool, "tapé entre-temps").await;
    let r = replace(&pool, file, user, Replace { content: Some("neuf"), expected: Some("lu avant"), keep_via: Some("Claude"), ..Default::default() }).await;
    assert!(matches!(r, Err(ApiError::Conflict(m)) if m == "file_changed_meanwhile"));
    let (content, versions): (String, i64) = sqlx::query_as("SELECT content, (SELECT count(*) FROM project_file_versions) FROM project_files WHERE id = $1").bind(file).fetch_one(&pool).await.unwrap();
    assert_eq!((&content[..], versions), ("tapé entre-temps", 0));
}

#[sqlx::test]
async fn a_binary_file_keeps_the_history_so_text_can_come_back(pool: PgPool) {
    let (file, user) = opened_file(&pool, "texte").await;
    let read = || async { sqlx::query_as::<_, (Option<String>, Option<String>, i64, Vec<u8>)>("SELECT content, blob_path, size, yjs_state FROM project_files WHERE id = $1").bind(file).fetch_one(&pool).await.unwrap() };
    let tab = load(&read().await.3).unwrap();
    replace(&pool, file, user, Replace { blob: Some(("projects/x", 9)), ..Default::default() }).await.unwrap();
    let (content, blob, size, _) = read().await;
    assert_eq!((content, blob.as_deref(), size), (None, Some("projects/x"), 9));
    replace(&pool, file, user, Replace { content: Some("retour"), ..Default::default() }).await.unwrap();
    let (content, blob, _, state) = read().await;
    assert_eq!((content.as_deref(), blob), (Some("retour"), None));
    merge(&tab, &state);
    assert_eq!(text_of(&tab), "retour");
}
