//! Portails : composition, droits, publication, et surtout ce qu'un visiteur ne peut pas atteindre.
//! Tout passe par HTTP, avec ou sans session.

use axum::{body::Body, http::Request};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::collections::HashMap;
use time::{Duration, OffsetDateTime};
use tower::ServiceExt;
use tower_sessions::session::{Id, Record};
use tower_sessions::SessionStore;
use uuid::Uuid;

mod domain;

use crate::access::SESSION_USER_KEY;

pub(super) struct Res {
    pub status: u16,
    pub body: Value,
    pub raw: Vec<u8>,
    pub headers: axum::http::HeaderMap,
}

pub(super) struct World {
    app: axum::Router,
    hub: std::sync::Arc<crate::hub::Hub>,
    store: crate::session_store::PgSessionStore,
    pub pool: PgPool,
    pub ws: Uuid,
    /// ana : propriétaire ; ben : membre ; vic : lecteur ; gus : extérieur ; root : administrateur de l'instance.
    pub ana: Uuid,
    pub ben: Uuid,
    pub vic: Uuid,
    pub gus: Uuid,
    pub root: Uuid,
    pub portal: Uuid,
}

async fn user(pool: &PgPool, name: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO users (email, name) VALUES ($1, $2) RETURNING id").bind(format!("{name}@example.org")).bind(name).fetch_one(pool).await.unwrap()
}

impl World {
    pub async fn new(pool: PgPool) -> World {
        let store = crate::session_store::PgSessionStore::new(pool.clone());
        store.migrate().await.unwrap();
        let state = crate::state::AppState::new(pool.clone(), "http://localhost".into());
        let hub = state.hub.clone();
        let app = crate::app(state);
        let (ana, ben, vic, gus, root) = (user(&pool, "ana").await, user(&pool, "ben").await, user(&pool, "vic").await, user(&pool, "gus").await, user(&pool, "root").await);
        sqlx::query("UPDATE users SET is_super_admin = TRUE WHERE id = $1").bind(root).execute(&pool).await.unwrap();
        let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('Promo') RETURNING id").fetch_one(&pool).await.unwrap();
        for (u, role) in [(ana, "owner"), (ben, "member"), (vic, "viewer")] {
            sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, $3)").bind(ws).bind(u.to_string()).bind(role).execute(&pool).await.unwrap();
        }
        let mut w = World { app, hub, store, pool, ws, ana, ben, vic, gus, root, portal: Uuid::nil() };
        let r = w.call(Some(ana), "POST", &format!("/api/workspaces/{ws}/pages"), Some(json!({ "title": "L2 Info", "default_view": "portal" }))).await;
        assert_eq!(r.status, 201, "{}", r.body);
        w.portal = r.body["id"].as_str().unwrap().parse().unwrap();
        w
    }

    pub async fn send(&self, who: Option<Uuid>, mut req: axum::http::request::Builder, body: Body) -> Res {
        if let Some(who) = who {
            let mut data = HashMap::new();
            data.insert(SESSION_USER_KEY.to_string(), json!(who));
            let mut record = Record { id: Id::default(), data, expiry_date: OffsetDateTime::now_utc() + Duration::days(1) };
            self.store.create(&mut record).await.unwrap();
            req = req.header("cookie", format!("looty_session={}", record.id));
        }
        let res = self.app.clone().oneshot(req.header("origin", "http://localhost").body(body).unwrap()).await.unwrap();
        let (status, headers) = (res.status().as_u16(), res.headers().clone());
        let raw = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec();
        Res { status, body: serde_json::from_slice(&raw).unwrap_or(Value::Null), raw, headers }
    }

    pub async fn call(&self, who: Option<Uuid>, method: &str, path: &str, body: Option<Value>) -> Res {
        let mut req = Request::builder().method(method).uri(path);
        let body = match body {
            Some(b) => {
                req = req.header("content-type", "application/json");
                Body::from(b.to_string())
            }
            None => Body::empty(),
        };
        self.send(who, req, body).await
    }

    pub async fn page(&self, title: &str, html: &str, parent: Option<Uuid>) -> Uuid {
        sqlx::query_scalar("INSERT INTO pages (workspace_id, title, content, created_by, parent_id, position) VALUES ($1, $2, $3, $4, $5, (SELECT count(*) FROM pages_all)) RETURNING id")
            .bind(self.ws)
            .bind(title)
            .bind(html)
            .bind(self.ana)
            .bind(parent)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    pub fn url(&self, tail: &str) -> String {
        format!("/api/workspaces/{}/portals/{}{tail}", self.ws, self.portal)
    }

    pub async fn link(&self, who: Uuid, body: Value) -> Res {
        self.call(Some(who), "POST", &self.url("/nodes"), Some(body)).await
    }

    pub async fn preview(&self, who: Uuid, exclude: &[String]) -> Value {
        let r = self.call(Some(who), "POST", &self.url("/preview"), Some(json!({ "exclude": exclude }))).await;
        assert_eq!(r.status, 200, "{}", r.body);
        r.body
    }

    pub async fn publish_without(&self, who: Uuid, exclude: &[String]) -> Res {
        let p = self.preview(who, exclude).await;
        self.call(Some(who), "POST", &self.url("/publish"), Some(json!({ "exclude": exclude, "digest": p["digest"] }))).await
    }

    pub async fn publish(&self, who: Uuid) {
        let r = self.publish_without(who, &[]).await;
        assert_eq!(r.status, 200, "{}", r.body);
    }

    pub async fn code(&self) -> String {
        sqlx::query_scalar("SELECT code FROM portals WHERE page_id = $1").bind(self.portal).fetch_one(&self.pool).await.unwrap()
    }

    pub async fn visit(&self, who: Option<Uuid>, tail: &str) -> Res {
        self.call(who, "GET", &format!("/api/portals/{}{tail}", self.code().await), None).await
    }

    pub async fn nav(&self) -> Vec<Value> {
        self.visit(None, "").await.body["nav"].as_array().cloned().unwrap_or_default()
    }

    /// Clé publique du document de ce titre dans la version en ligne.
    pub async fn key(&self, title: &str) -> String {
        find(&self.nav().await, title).unwrap_or_else(|| panic!("{title} is not online"))
    }
}

fn flat(nav: &[Value]) -> Vec<Value> {
    nav.iter().flat_map(|e| std::iter::once(e.clone()).chain(flat(e["children"].as_array().map(Vec::as_slice).unwrap_or(&[])))).collect()
}

pub(super) fn find(nav: &[Value], title: &str) -> Option<String> {
    flat(nav).into_iter().find(|e| e["title"] == title).and_then(|e| e["key"].as_str().map(str::to_string))
}

pub(super) fn entry(preview: &Value, title: &str) -> Value {
    flat(preview["entries"].as_array().unwrap()).into_iter().find(|e| e["title"] == title).unwrap_or(Value::Null)
}

/// Un fichier envoyé, sur le disque des tests.
pub(super) async fn upload(ext: &str, bytes: &[u8]) -> String {
    tokio::fs::create_dir_all(crate::upload::UPLOAD_DIR).await.unwrap();
    let name = format!("{}.{ext}", Uuid::new_v4());
    tokio::fs::write(std::path::Path::new(crate::upload::UPLOAD_DIR).join(&name), bytes).await.unwrap();
    name
}

#[sqlx::test]
async fn own_pages_and_linked_documents_go_online_in_the_chosen_order(pool: PgPool) {
    let w = World::new(pool).await;
    let course = w.page("Analyse", "<p>Cours</p>", None).await;
    let ch1 = w.page("Chapitre 1", "<p>Un</p>", Some(course)).await;
    let welcome = w.page("Bienvenue", &format!(r#"<p>Voir <a href="/w/{}/doc/{ch1}">le chapitre</a></p>"#, w.ws), Some(w.portal)).await;
    let s = w.link(w.ana, json!({ "kind": "section", "title": "Semestre 1" })).await;
    assert_eq!(s.status, 201, "{}", s.body);
    let l = w.link(w.ana, json!({ "kind": "page", "target_id": course, "parent_id": s.body["id"], "with_subpages": true })).await;
    assert_eq!(l.status, 201, "{}", l.body);
    assert_eq!(w.link(w.ana, json!({ "kind": "page", "target_id": course })).await.body["error"], "portal_already_linked");

    // Avant la publication : rien à l'adresse.
    assert_eq!(w.visit(None, "").await.status, 404);
    let p = w.preview(w.ana, &[]).await;
    assert_eq!((entry(&p, "Analyse")["status"].clone(), entry(&p, "Chapitre 1")["status"].clone()), (json!("new"), json!("new")));
    assert_eq!(p["blockers"], json!([]));
    w.publish(w.ana).await;

    let site = w.visit(None, "").await;
    assert_eq!(site.status, 200);
    assert_eq!(site.headers["x-robots-tag"], "noindex, nofollow");
    let nav = site.body["nav"].as_array().unwrap();
    // La page propre vient après la section : elle est entrée dans la structure en dernier.
    assert_eq!((nav[0]["title"].as_str(), nav[0]["children"][0]["title"].as_str(), nav[0]["children"][0]["children"][0]["title"].as_str(), nav[1]["title"].as_str()), (Some("Semestre 1"), Some("Analyse"), Some("Chapitre 1"), Some("Bienvenue")));
    let raw = String::from_utf8_lossy(&site.raw).into_owned();
    for id in [course, ch1, welcome, w.portal, w.ws, w.ana] {
        assert!(!raw.contains(&id.to_string()), "no workspace identifier leaves: {raw}");
    }
    let item = w.visit(None, &format!("/items/{}", w.key("Bienvenue").await)).await;
    assert!(item.body["html"].as_str().unwrap().contains(&format!("href=\"/p/l2-info-{}/chapitre-1-{}\"", w.code().await, w.key("Chapitre 1").await)), "{}", item.body);
}

#[sqlx::test]
async fn the_workspace_can_change_without_touching_what_is_online(pool: PgPool) {
    let w = World::new(pool).await;
    let img = upload("png", b"PNG-1").await;
    let doc = w.page("Fiche", &format!(r#"<p>Version 1</p><img src="/uploads/{img}">"#), None).await;
    w.link(w.ana, json!({ "kind": "page", "target_id": doc })).await;
    w.publish(w.ana).await;
    let key = w.key("Fiche").await;
    let file = format!("/items/{key}/files/u/{img}");
    assert_eq!(w.visit(None, &file).await.raw, b"PNG-1");

    // Modifié, image effacée du disque, page mise à la corbeille puis supprimée : rien ne bouge en ligne.
    sqlx::query("UPDATE pages SET content = '<p>Version 2</p>', title = 'Autre' WHERE id = $1").bind(doc).execute(&w.pool).await.unwrap();
    tokio::fs::remove_file(std::path::Path::new(crate::upload::UPLOAD_DIR).join(&img)).await.unwrap();
    assert!(w.visit(None, &format!("/items/{key}")).await.body["html"].as_str().unwrap().contains("Version 1"));
    assert_eq!(w.visit(None, &file).await.raw, b"PNG-1");
    let p = w.preview(w.ana, &[]).await;
    assert_eq!((entry(&p, "Autre")["status"].clone(), p["changes"].clone()), (json!("changed"), json!(true)));

    assert_eq!(w.call(Some(w.ana), "DELETE", &format!("/api/workspaces/{}/pages/{doc}", w.ws), None).await.status, 204);
    let p = w.preview(w.ana, &[]).await;
    assert_eq!((entry(&p, "Fiche")["status"].clone(), entry(&p, "Fiche")["reason"].clone()), (json!("kept"), json!("trashed")));
    // Publier de nouveau garde aussi ce qui était en ligne.
    w.page("Bienvenue", "<p>x</p>", Some(w.portal)).await;
    w.publish(w.ana).await;
    assert!(w.visit(None, &format!("/items/{key}")).await.body["html"].as_str().unwrap().contains("Version 1"));
    assert_eq!(w.visit(None, &file).await.status, 200);
    sqlx::query("DELETE FROM pages_all WHERE id = $1").bind(doc).execute(&w.pool).await.unwrap();
    assert_eq!(w.visit(None, &file).await.status, 200);
}

#[sqlx::test]
async fn a_visitor_reaches_nothing_outside_the_online_version(pool: PgPool) {
    let w = World::new(pool).await;
    let (shown, hidden) = (upload("png", b"SHOWN").await, upload("png", b"HIDDEN").await);
    let secret = w.page("Secret", &format!(r#"<img src="/uploads/{hidden}">"#), None).await;
    let doc = w.page("Cours", &format!(r#"<p>Cours <a href="/w/{}/doc/{secret}">notes du jury</a></p><img src="/uploads/{shown}">"#, w.ws), None).await;
    w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    w.link(w.ana, json!({ "kind": "page", "target_id": doc })).await;
    w.publish(w.ana).await;
    let (key, home) = (w.key("Cours").await, w.key("Accueil").await);
    let item = w.visit(None, &format!("/items/{key}")).await;
    assert!(!String::from_utf8_lossy(&item.raw).contains(&secret.to_string()));
    assert!(item.body["html"].as_str().unwrap().contains("<p>Cours notes du jury</p>"));

    // Identifiants de l'espace, noms de fichiers devinés, chemins : rien.
    for tail in [
        format!("/items/{secret}"),
        format!("/items/{doc}"),
        format!("/items/{key}/files/u/{hidden}"),
        format!("/items/{home}/files/u/{shown}"),
        format!("/items/{key}/files/{shown}"),
        format!("/items/{key}/files/u/..%2F{hidden}"),
        format!("/items/{key}/files/../../../../{hidden}"),
        "/logo".into(),
    ] {
        assert_eq!(w.visit(None, &tail).await.status, 404, "{tail}");
    }
    assert_eq!(w.visit(None, &format!("/items/{key}/files/u/{shown}")).await.raw, b"SHOWN");
    // Le fichier d'origine reste fermé, même avec le code du portail en guise de jeton.
    assert_eq!(w.call(None, "GET", &format!("/uploads/{shown}"), None).await.status, 401);
    assert_eq!(w.call(Some(w.gus), "GET", &format!("/uploads/{shown}"), None).await.status, 404);

    // Un document en préparation dans un second portail n'est pas lisible par l'adresse du premier.
    let other = w.call(Some(w.ana), "POST", &format!("/api/workspaces/{}/pages", w.ws), Some(json!({ "title": "Autre", "default_view": "portal" }))).await.body["id"].as_str().unwrap().to_string();
    let base = format!("/api/workspaces/{}/portals/{other}", w.ws);
    w.call(Some(w.ana), "POST", &format!("{base}/nodes"), Some(json!({ "kind": "page", "target_id": secret }))).await;
    let p = w.call(Some(w.ana), "POST", &format!("{base}/preview"), Some(json!({}))).await.body;
    w.call(Some(w.ana), "POST", &format!("{base}/publish"), Some(json!({ "digest": p["digest"] }))).await;
    let foreign: String = sqlx::query_scalar("SELECT key FROM portal_keys WHERE source_id = $1").bind(secret).fetch_one(&w.pool).await.unwrap();
    assert_eq!(w.visit(None, &format!("/items/{foreign}")).await.status, 404);
    assert_eq!(w.visit(None, &format!("/items/{foreign}/files/u/{hidden}")).await.status, 404);

    // Retiré de la structure puis publié : l'ancienne clé ne répond plus.
    let node = w.call(Some(w.ana), "GET", &w.url(""), None).await.body["nodes"].as_array().unwrap().iter().find(|n| n["source_title"] == "Cours").unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(w.call(Some(w.ana), "DELETE", &w.url(&format!("/nodes/{node}")), None).await.status, 204);
    assert_eq!(w.visit(None, &format!("/items/{key}")).await.status, 200, "still online until published");
    w.publish(w.ana).await;
    assert_eq!(w.visit(None, &format!("/items/{key}")).await.status, 404);
    assert_eq!(w.visit(None, &format!("/items/{key}/files/u/{shown}")).await.status, 404);
}

#[sqlx::test]
async fn linking_and_publishing_need_the_right_to_edit_each_document(pool: PgPool) {
    let w = World::new(pool).await;
    let open = w.page("Ouvert", "<p>1</p>", None).await;
    let reserved = w.page("Réservé", "<p>1</p>", None).await;
    sqlx::query("INSERT INTO page_permissions (page_id, user_id, role, inherit, created_by) VALUES ($1, $2, 'read', TRUE, $3)").bind(reserved).bind(w.ben).bind(w.ana).execute(&w.pool).await.unwrap();
    // Ben lit « Réservé » sans pouvoir le modifier.
    assert_eq!(w.link(w.ben, json!({ "kind": "page", "target_id": reserved })).await.status, 403);
    assert_eq!(w.link(w.ben, json!({ "kind": "page", "target_id": open })).await.status, 201);
    assert_eq!(w.link(w.ana, json!({ "kind": "page", "target_id": reserved })).await.status, 201);
    // Lecteur, extérieur : ni composer, ni voir l'aperçu, ni publier.
    assert_eq!(w.link(w.vic, json!({ "kind": "section", "title": "x" })).await.status, 403);
    assert_eq!(w.call(Some(w.vic), "POST", &w.url("/preview"), Some(json!({}))).await.status, 403);
    assert_eq!(w.call(Some(w.vic), "POST", &w.url("/publish"), Some(json!({ "digest": "" }))).await.status, 403);
    assert_eq!(w.call(Some(w.gus), "GET", &w.url(""), None).await.status, 404);
    assert_eq!(w.call(None, "GET", &w.url(""), None).await.status, 401);

    // Ben publie : « Réservé » est laissé de côté, et dit.
    let p = w.preview(w.ben, &[]).await;
    assert_eq!((entry(&p, "Réservé")["status"].clone(), entry(&p, "Réservé")["reason"].clone()), (json!("left_out"), json!("no_right")));
    w.publish(w.ben).await;
    assert!(find(&w.nav().await, "Réservé").is_none());
    // Ana le met en ligne ; Ben publie ensuite sans toucher à cette version-là.
    w.publish(w.ana).await;
    let key = w.key("Réservé").await;
    sqlx::query("UPDATE pages SET content = '<p>2</p>' WHERE id = ANY($1)").bind(vec![open, reserved]).execute(&w.pool).await.unwrap();
    w.publish(w.ben).await;
    assert_eq!(w.visit(None, &format!("/items/{key}")).await.body["html"], "<p>1</p>");
    assert_eq!(w.visit(None, &format!("/items/{}", w.key("Ouvert").await)).await.body["html"], "<p>2</p>");
    // Sans le droit « partager », composer reste possible, pas publier ni couper.
    sqlx::query("UPDATE workspace_roles SET permissions = '{\"share\": false}' WHERE workspace_id = $1 AND preset = 'member'").bind(w.ws).execute(&w.pool).await.unwrap();
    assert_eq!(w.call(Some(w.ben), "POST", &w.url("/preview"), Some(json!({}))).await.status, 200);
    assert_eq!(w.call(Some(w.ben), "POST", &w.url("/publish"), Some(json!({ "digest": p["digest"] }))).await.status, 403);
    for tail in ["/cut", "/resume", "/address"] {
        assert_eq!(w.call(Some(w.ben), "POST", &w.url(tail), None).await.status, 403, "{tail}");
    }
}

#[sqlx::test]
async fn personal_items_never_go_online(pool: PgPool) {
    let w = World::new(pool).await;
    let mine: Uuid = sqlx::query_scalar("INSERT INTO pages (workspace_id, title, content, created_by, private_to) VALUES ($1, 'Journal', '<p>x</p>', $2, $2) RETURNING id").bind(w.ws).bind(w.ana).fetch_one(&w.pool).await.unwrap();
    assert_eq!(w.link(w.ana, json!({ "kind": "page", "target_id": mine })).await.body["error"], "portal_personal_item");
    let doc = w.page("Cours", "<p>x</p>", None).await;
    let sub = w.page("Partie", "<p>y</p>", Some(doc)).await;
    w.link(w.ana, json!({ "kind": "page", "target_id": doc, "with_subpages": true })).await;
    w.publish(w.ana).await;
    let key = w.key("Partie").await;
    // Rendue personnelle : retirée aussitôt, et le reste du portail continue.
    let r = w.call(Some(w.ana), "PUT", &format!("/api/personal/page/{sub}"), Some(json!({ "personal": true }))).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(w.visit(None, &format!("/items/{key}")).await.status, 404);
    assert!(find(&w.nav().await, "Partie").is_none() && find(&w.nav().await, "Cours").is_some());
    w.publish(w.ana).await;
    assert!(find(&w.nav().await, "Partie").is_none());
    // Un portail personnel se prépare, mais ne se publie pas ; en ligne, il est coupé.
    assert_eq!(w.call(Some(w.ana), "PUT", &format!("/api/personal/page/{}", w.portal), Some(json!({ "personal": true }))).await.status, 200);
    assert_eq!(w.visit(None, "").await.status, 404);
    assert_eq!(w.preview(w.ana, &[]).await["blockers"], json!(["personal"]));
    assert_eq!(w.publish_without(w.ana, &[]).await.body["error"], "portal_personal");
    assert_eq!(w.call(Some(w.ana), "POST", &w.url("/resume"), None).await.status, 400);
}

#[sqlx::test]
async fn a_withdrawal_is_immediate_and_covers_every_kept_version(pool: PgPool) {
    let w = World::new(pool).await;
    let img = upload("png", b"IMG").await;
    let doc = w.page("Annale", &format!(r#"<img src="/uploads/{img}">"#), None).await;
    let own = w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    w.link(w.ana, json!({ "kind": "page", "target_id": doc })).await;
    w.publish(w.ana).await;
    let key = w.key("Annale").await;
    sqlx::query("UPDATE pages SET content = content || '<p>suite</p>' WHERE id = $1").bind(doc).execute(&w.pool).await.unwrap();
    w.publish(w.ana).await;
    // Le portail devient invisible pour Ben, qui peut toujours modifier la page.
    sqlx::query("INSERT INTO page_permissions (page_id, user_id, role, inherit, created_by) VALUES ($1, $2, 'deny', TRUE, $3)").bind(w.portal).bind(w.ben).bind(w.ana).execute(&w.pool).await.unwrap();
    assert_eq!(w.call(Some(w.ben), "GET", &w.url(""), None).await.status, 404);
    let showing = w.call(Some(w.ben), "GET", &format!("/api/workspaces/{}/portals/showing/page/{doc}", w.ws), None).await.body;
    assert_eq!((showing[0]["title"].clone(), showing[0]["online"].clone(), showing[0]["readable"].clone()), (json!("L2 Info"), json!(true), json!(false)));
    // Un aperçu préparé avant le retrait ne publie plus rien.
    let before = w.preview(w.ana, &[]).await;
    // Vic lit la page sans la modifier, Gus est extérieur : ni l'un ni l'autre ne retire.
    for who in [w.vic, w.gus] {
        assert_eq!(w.call(Some(who), "POST", &w.url("/withdraw"), Some(json!({ "kind": "page", "source_id": doc }))).await.status, 404);
    }
    assert_eq!(w.call(Some(w.ben), "POST", &w.url("/withdraw"), Some(json!({ "kind": "page", "source_id": doc }))).await.status, 204);
    assert_eq!(w.visit(None, &format!("/items/{key}")).await.status, 404);
    assert_eq!(w.visit(None, &format!("/items/{key}/files/u/{img}")).await.status, 404);
    assert!(find(&w.nav().await, "Annale").is_none());
    let left: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM portal_items WHERE source_id = $1) + (SELECT count(*) FROM portal_assets) + (SELECT count(*) FROM portal_blobs)").bind(doc).fetch_one(&w.pool).await.unwrap();
    assert_eq!(left, 0, "no version keeps it, and its files are gone");
    assert_eq!(w.call(Some(w.ana), "POST", &w.url("/publish"), Some(json!({ "digest": before["digest"] }))).await.body["error"], "portal_changed");
    w.publish(w.ana).await;
    assert!(find(&w.nav().await, "Annale").is_none());
    // Une page propre retirée reste dans la structure, masquée.
    assert_eq!(w.call(Some(w.ana), "POST", &w.url("/withdraw"), Some(json!({ "kind": "page", "source_id": own }))).await.status, 204);
    let nodes = w.call(Some(w.ana), "GET", &w.url(""), None).await.body["nodes"].clone();
    assert_eq!((nodes.as_array().unwrap().len(), nodes[0]["hidden"].clone()), (1, json!(true)));
}

#[sqlx::test]
async fn cutting_and_renewing_the_address_take_effect_at_once(pool: PgPool) {
    let w = World::new(pool).await;
    w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    w.publish(w.ana).await;
    let (old, key) = (w.code().await, w.key("Accueil").await);
    // Coupé : page, menu et membres compris.
    assert_eq!(w.call(Some(w.ana), "POST", &w.url("/cut"), None).await.status, 204);
    assert_eq!(w.visit(None, "").await.status, 404);
    assert_eq!(w.visit(None, &format!("/items/{key}")).await.status, 404);
    assert_eq!(w.visit(Some(w.ana), "").await.status, 404);
    assert_eq!(w.call(Some(w.ana), "POST", &w.url("/resume"), None).await.status, 204);
    assert_eq!(w.visit(None, "").await.status, 200);
    let r = w.call(Some(w.ana), "POST", &w.url("/address"), None).await;
    assert!(r.body["url"].as_str().unwrap().starts_with("http://localhost/p/l2-info-"));
    assert_eq!(w.call(None, "GET", &format!("/api/portals/{old}"), None).await.status, 404);
    assert_eq!(w.visit(None, "").await.status, 200);
    // Corbeille : hors ligne, et restauré il attend une publication.
    let page = format!("/api/workspaces/{}/pages/{}", w.ws, w.portal);
    assert_eq!(w.call(Some(w.ana), "DELETE", &page, None).await.status, 204);
    assert_eq!(w.visit(None, "").await.status, 404);
    sqlx::query("UPDATE pages_all SET deleted_at = NULL, trash_batch = NULL WHERE workspace_id = $1").bind(w.ws).execute(&w.pool).await.unwrap();
    assert_eq!(w.visit(None, "").await.status, 404);
    assert_eq!(w.call(Some(w.ana), "POST", &w.url("/resume"), None).await.body["error"], "portal_must_publish");
    w.publish(w.ana).await;
    assert_eq!(w.visit(None, "").await.status, 200);
    // Administrateur de l'instance, sans être membre ; administrateur de l'espace par le même droit.
    assert_eq!(w.call(Some(w.ben), "POST", &format!("/api/admin/portals/{}/cut", w.portal), None).await.status, 403);
    let listed = w.call(Some(w.root), "GET", "/api/admin/insights/public-links", None).await.body;
    assert_eq!(listed["portals"][0]["title"], "L2 Info");
    assert_eq!(w.call(Some(w.root), "POST", &format!("/api/admin/portals/{}/cut", w.portal), None).await.status, 204);
    assert_eq!(w.visit(None, "").await.status, 404);
}

#[sqlx::test]
async fn moving_the_portal_to_another_space_leaves_nothing_online(pool: PgPool) {
    let w = World::new(pool).await;
    let doc = w.page("Cours", "<p>x</p>", None).await;
    w.link(w.ana, json!({ "kind": "page", "target_id": doc })).await;
    w.publish(w.ana).await;
    let other: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('Autre') RETURNING id").fetch_one(&w.pool).await.unwrap();
    sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'owner')").bind(other).bind(w.ana.to_string()).execute(&w.pool).await.unwrap();
    let r = w.call(Some(w.ana), "POST", &format!("/api/workspaces/{}/pages/{}/move", w.ws, w.portal), Some(json!({ "workspace_id": other }))).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(w.visit(None, "").await.status, 404);
    let versions: i64 = sqlx::query_scalar("SELECT count(*) FROM portal_versions").fetch_one(&w.pool).await.unwrap();
    assert_eq!(versions, 0);
    let p = w.call(Some(w.ana), "POST", &format!("/api/workspaces/{other}/portals/{}/preview", w.portal), Some(json!({}))).await.body;
    assert_eq!(p["entries"][0]["reason"], "moved");
}

#[sqlx::test]
async fn exclusions_keep_the_online_version_and_unchanged_content_is_stored_once(pool: PgPool) {
    let w = World::new(pool).await;
    let img = upload("png", &vec![7u8; 1000]).await;
    let a = w.page("A", &format!(r#"<p>1</p><img src="/uploads/{img}">"#), None).await;
    let b = w.page("B", "<p>1</p>", None).await;
    for t in [a, b] {
        w.link(w.ana, json!({ "kind": "page", "target_id": t })).await;
    }
    w.publish(w.ana).await;
    let (ka, kb) = (w.key("A").await, w.key("B").await);
    sqlx::query("UPDATE pages SET content = '<p>2</p>' WHERE id = $1").bind(b).execute(&w.pool).await.unwrap();
    let c = w.page("C", "<p>1</p>", None).await;
    w.link(w.ana, json!({ "kind": "page", "target_id": c })).await;
    let kc = entry(&w.preview(w.ana, &[]).await, "C")["key"].as_str().unwrap().to_string();
    let p = w.preview(w.ana, &[kb.clone(), kc.clone()]).await;
    assert_eq!((entry(&p, "B")["status"].clone(), entry(&p, "C")["status"].clone(), entry(&p, "A")["status"].clone()), (json!("kept"), json!("left_out"), json!("unchanged")));
    assert_eq!(w.publish_without(w.ana, &[kb.clone(), kc]).await.status, 200);
    assert_eq!(w.visit(None, &format!("/items/{kb}")).await.body["html"], "<p>1</p>");
    assert!(find(&w.nav().await, "C").is_none());
    for i in 0..8 {
        sqlx::query("UPDATE pages SET content = $2 WHERE id = $1").bind(b).bind(format!("<p>v{i}</p>")).execute(&w.pool).await.unwrap();
        w.publish(w.ana).await;
    }
    let (versions, blobs, a_copies): (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM portal_versions), (SELECT count(*) FROM portal_blobs), (SELECT count(DISTINCT content_hash) FROM portal_items WHERE key = $1)",
    )
    .bind(&ka)
    .fetch_one(&w.pool)
    .await
    .unwrap();
    assert_eq!((versions, blobs, a_copies), (5, 1, 1));
}

#[sqlx::test]
async fn the_storage_limit_refuses_a_publication(pool: PgPool) {
    let w = World::new(pool).await;
    sqlx::query("UPDATE workspaces SET portal_quota_mb = 1").execute(&w.pool).await.unwrap();
    let img = upload("png", &vec![1u8; 1_100_000]).await;
    let doc = w.page("Lourd", &format!(r#"<img src="/uploads/{img}">"#), None).await;
    w.link(w.ana, json!({ "kind": "page", "target_id": doc })).await;
    assert_eq!(w.preview(w.ana, &[]).await["blockers"], json!(["quota"]));
    assert_eq!(w.publish_without(w.ana, &[]).await.body["error"], "portal_quota");
    assert_eq!(w.visit(None, "").await.status, 404);
}

#[sqlx::test]
async fn members_do_not_learn_about_documents_they_cannot_read(pool: PgPool) {
    let w = World::new(pool).await;
    let doc = w.page("Sujet du partiel", "<p>x</p>", None).await;
    sqlx::query("INSERT INTO page_permissions (page_id, user_id, role, inherit, created_by) VALUES ($1, $2, 'deny', TRUE, $3)").bind(doc).bind(w.ben).bind(w.ana).execute(&w.pool).await.unwrap();
    w.link(w.ana, json!({ "kind": "page", "target_id": doc })).await;
    for r in [w.call(Some(w.ben), "GET", &w.url(""), None).await, w.call(Some(w.ben), "POST", &w.url("/preview"), Some(json!({}))).await] {
        assert_eq!(r.status, 200);
        let raw = String::from_utf8_lossy(&r.raw).into_owned();
        assert!(!raw.contains("partiel") && !raw.contains(&doc.to_string()), "{raw}");
    }
}

#[sqlx::test]
async fn a_page_does_not_turn_into_a_portal_nor_the_reverse(pool: PgPool) {
    let w = World::new(pool).await;
    let doc = w.page("Cours", "<p>x</p>", None).await;
    for (id, view) in [(doc, "portal"), (w.portal, "doc")] {
        assert_eq!(w.call(Some(w.ana), "PUT", &format!("/api/workspaces/{}/pages/{id}", w.ws), Some(json!({ "default_view": view }))).await.status, 400);
    }
    assert_eq!(w.link(w.ana, json!({ "kind": "page", "target_id": w.portal })).await.body["error"], "portal_unsupported");
    // Parent : jamais soi-même, jamais l'élément d'un autre portail.
    let s = w.link(w.ana, json!({ "kind": "section", "title": "S" })).await.body["id"].as_str().unwrap().to_string();
    let t = w.link(w.ana, json!({ "kind": "section", "title": "T", "parent_id": s })).await.body["id"].as_str().unwrap().to_string();
    assert_eq!(w.call(Some(w.ana), "PATCH", &w.url(&format!("/nodes/{s}")), Some(json!({ "parent_id": t }))).await.status, 400);
    assert_eq!(w.call(Some(w.ana), "PATCH", &w.url(&format!("/nodes/{s}")), Some(json!({ "parent_id": Uuid::new_v4() }))).await.status, 400);
    assert_eq!(w.call(Some(w.ana), "PATCH", &w.url(&format!("/nodes/{t}")), Some(json!({ "parent_id": null, "position": 1.0 }))).await.status, 204);
}

#[sqlx::test]
async fn the_draft_is_for_people_who_compose_and_shows_what_would_be_published(pool: PgPool) {
    let w = World::new(pool).await;
    let img = upload("png", b"DRAFT").await;
    let doc = w.page("Cours", &format!(r#"<img src="/uploads/{img}">"#), None).await;
    let reserved = w.page("Réservé", "<p>1</p>", None).await;
    sqlx::query("INSERT INTO page_permissions (page_id, user_id, role, inherit, created_by) VALUES ($1, $2, 'read', TRUE, $3)").bind(reserved).bind(w.ben).bind(w.ana).execute(&w.pool).await.unwrap();
    for t in [doc, reserved] {
        w.link(w.ana, json!({ "kind": "page", "target_id": t })).await;
    }
    let site = w.call(Some(w.ben), "GET", &w.url("/draft"), None).await;
    assert_eq!(site.status, 200, "{}", site.body);
    let nav = site.body["nav"].as_array().unwrap().clone();
    assert!(find(&nav, "Réservé").is_none());
    let key = find(&nav, "Cours").unwrap();
    let item = w.call(Some(w.ben), "GET", &w.url(&format!("/draft/items/{key}")), None).await.body;
    let src = item["files"].as_str().unwrap().to_string() + "u/" + &img;
    assert!(item["html"].as_str().unwrap().contains(&src));
    assert_eq!(w.call(Some(w.ben), "GET", &src, None).await.raw, b"DRAFT");
    for (who, status) in [(Some(w.vic), 403), (Some(w.gus), 404), (None, 401)] {
        assert_eq!(w.call(who, "GET", &src, None).await.status, status);
        assert_eq!(w.call(who, "GET", &w.url("/draft"), None).await.status, status);
    }
}

#[sqlx::test]
async fn the_logo_is_published_with_its_version(pool: PgPool) {
    const SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'><path d='M0 0h10v10z'/></svg>";
    let w = World::new(pool).await;
    w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    let put = |who, name: &'static str, data: &'static str| {
        let body = format!("--B\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\r\n{data}\r\n--B--\r\n");
        let req = Request::builder().method("PUT").uri(w.url("/logo")).header("content-type", "multipart/form-data; boundary=B");
        w.send(Some(who), req, Body::from(body))
    };
    assert_eq!(put(w.vic, "l.png", "A").await.status, 403);
    assert_eq!(put(w.ana, "l.html", "A").await.body["error"], "portal_logo_type");
    assert_eq!(put(w.ana, "l.png", "FIRST").await.status, 204);
    w.publish(w.ana).await;
    assert!(w.visit(None, "").await.body["logo"].as_str().unwrap().contains("/logo?v="));
    assert_eq!(w.visit(None, "/logo").await.raw, b"FIRST");
    // Changé en préparation : l'ancien reste en ligne jusqu'à la publication.
    assert_eq!(put(w.ana, "l.svg", SVG).await.status, 204);
    assert_eq!(w.visit(None, "/logo").await.raw, b"FIRST");
    assert_eq!(w.call(Some(w.ana), "GET", &w.url("/draft/logo"), None).await.raw, SVG.as_bytes());
    w.publish(w.ana).await;
    let r = w.visit(None, "/logo").await;
    assert!(r.raw == SVG.as_bytes() && r.headers["content-security-policy"].to_str().unwrap().starts_with("sandbox"));
    // Compressé par le serveur (SVG) : la réponse arrive entière.
    let req = Request::builder().uri(format!("/api/portals/{}/logo", w.code().await)).header("accept-encoding", "gzip");
    assert_eq!(w.send(None, req, Body::empty()).await.status, 200);
    assert_eq!(w.call(Some(w.ana), "DELETE", &w.url("/logo"), None).await.status, 204);
    w.publish(w.ana).await;
    assert_eq!(w.visit(None, "/logo").await.status, 404);
}

#[sqlx::test]
async fn a_deleted_portal_leaves_nothing_behind(pool: PgPool) {
    let w = World::new(pool).await;
    w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    w.publish(w.ana).await;
    let code = w.code().await;
    sqlx::query("DELETE FROM pages_all WHERE id = $1").bind(w.portal).execute(&w.pool).await.unwrap();
    assert_eq!(w.call(None, "GET", &format!("/api/portals/{code}"), None).await.status, 404);
    let left: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM portals) + (SELECT count(*) FROM portal_items) + (SELECT count(*) FROM portal_contents) + (SELECT count(*) FROM portal_blobs)").fetch_one(&w.pool).await.unwrap();
    assert_eq!(left, 0);
}

// ---------------------------------------------------------------------------
// Projets, présentations, fichiers
// ---------------------------------------------------------------------------

impl World {
    async fn project(&self, title: &str, kind: &str, files: &[(&str, &str)]) -> (Uuid, Uuid) {
        let page = self.page(title, "<p>Notes</p>", None).await;
        let project: Uuid = sqlx::query_scalar("INSERT INTO projects (workspace_id, kind, name) VALUES ($1, $2, 'P') RETURNING id").bind(self.ws).bind(kind).fetch_one(&self.pool).await.unwrap();
        sqlx::query("UPDATE pages SET project_id = $2 WHERE id = $1").bind(page).bind(project).execute(&self.pool).await.unwrap();
        for (path, content) in files {
            sqlx::query("INSERT INTO project_files (project_id, path, content) VALUES ($1, $2, $3)").bind(project).bind(path).bind(content).execute(&self.pool).await.unwrap();
        }
        (page, project)
    }

    async fn node(&self, title: &str) -> String {
        let r = self.call(Some(self.ana), "GET", &self.url(""), None).await.body;
        r["nodes"].as_array().unwrap().iter().find(|n| n["source_title"] == title).unwrap()["id"].as_str().unwrap().to_string()
    }

    async fn send_file(&self, who: Uuid, name: &str, data: &str) -> Res {
        let body = format!("--B\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\r\n{data}\r\n--B--\r\n");
        let req = Request::builder().method("POST").uri(self.url("/files")).header("content-type", "multipart/form-data; boundary=B");
        self.send(Some(who), req, Body::from(body)).await
    }

    async fn access(&self, who: Uuid, body: Value) -> Res {
        self.call(Some(who), "PUT", &self.url("/access"), Some(body)).await
    }
}

#[sqlx::test]
async fn projects_show_their_result_and_their_sources_only_on_request(pool: PgPool) {
    let w = World::new(pool).await;
    let (tex, project) = w.project("Rapport", "latex", &[("main.tex", "\\documentclass{article}"), ("secret.txt", "chut")]).await;
    let nb = r#"{"cells":[{"cell_type":"markdown","source":["Intégrale"]}]}"#;
    let (note, _) = w.project("TP 1", "notebook", &[("notebook.ipynb", nb), ("images/a.png", "PNG"), ("data.csv", "a,b")]).await;
    let (typ, typst) = w.project("Notice", "typst", &[("main.typ", "= Notice")]).await;
    let typst_out = crate::latex::output_path(typst);
    tokio::fs::create_dir_all(typst_out.parent().unwrap()).await.unwrap();
    tokio::fs::write(&typst_out, b"%PDF-typst").await.unwrap();
    for t in [tex, note, typ] {
        assert_eq!(w.link(w.ana, json!({ "kind": "page", "target_id": t })).await.status, 201);
    }
    assert_eq!(entry(&w.preview(w.ana, &[]).await, "Rapport")["notes"]["no_pdf"], true);
    let out = crate::latex::output_path(project);
    tokio::fs::create_dir_all(out.parent().unwrap()).await.unwrap();
    tokio::fs::write(&out, b"%PDF-1").await.unwrap();
    w.publish(w.ana).await;
    let (kt, kn) = (w.key("Rapport").await, w.key("TP 1").await);
    let body = w.visit(None, &format!("/items/{kt}")).await.body;
    assert_eq!((body["type"].clone(), body["project"]["has_pdf"].clone(), body["project"]["sources"].clone()), (json!("latex"), json!(true), json!(false)));
    let ky = w.key("Notice").await;
    assert_eq!(w.visit(None, &format!("/items/{ky}")).await.body["type"], json!("typst"));
    assert_eq!(w.visit(None, &format!("/items/{ky}/files/output.pdf")).await.raw, b"%PDF-typst");
    assert_eq!(w.visit(None, &format!("/items/{ky}/files/main.typ")).await.status, 404);
    let _ = tokio::fs::remove_dir_all(typst_out.parent().unwrap()).await;
    let body = w.visit(None, &format!("/items/{kn}")).await.body;
    assert_eq!((body["project"]["main"].clone(), body["project"]["notebooks"].clone()), (json!("notebook.ipynb"), json!(["notebook.ipynb"])));
    assert_eq!(w.visit(None, &format!("/items/{kn}/files/nb/notebook.ipynb")).await.raw, nb.as_bytes());
    assert_eq!(w.visit(None, &format!("/items/{kn}/files/img/images/a.png")).await.raw, b"PNG");
    // Recompilé : l'ancien PDF reste en ligne.
    tokio::fs::write(&out, b"%PDF-2 longer").await.unwrap();
    let pdf = w.visit(None, &format!("/items/{kt}/files/output.pdf?download=1")).await;
    assert!(pdf.raw == b"%PDF-1" && pdf.headers["content-disposition"].to_str().unwrap().contains("Rapport.pdf"));
    for tail in [format!("/items/{kn}/files/data.csv"), format!("/items/{kn}/files/nb/data.csv"), format!("/items/{kn}/files/img/data.csv"), format!("/items/{kt}/files/main.tex"), format!("/items/{kt}/files/sources.zip"), format!("/items/{kn}/files/sources.zip")] {
        assert_eq!(w.visit(None, &tail).await.status, 404, "{tail}");
    }
    // Sources proposées : l'archive arrive avec la publication suivante.
    let node = w.node("Rapport").await;
    assert_eq!(w.call(Some(w.ana), "PATCH", &w.url(&format!("/nodes/{node}")), Some(json!({ "offer_sources": true }))).await.status, 204);
    assert_eq!(w.visit(None, &format!("/items/{kt}/files/sources.zip")).await.status, 404);
    w.publish(w.ana).await;
    let zip = w.visit(None, &format!("/items/{kt}/files/sources.zip")).await;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip.raw)).unwrap();
    let mut names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().to_string()).collect();
    names.sort();
    assert_eq!(names, vec!["main.tex", "secret.txt"]);
    assert_eq!(entry(&w.preview(w.ana, &[]).await, "Rapport")["status"], "unchanged");
    let _ = tokio::fs::remove_dir_all(out.parent().unwrap()).await;
}

#[sqlx::test]
async fn slides_go_online_without_speaker_notes_nor_workspace_items(pool: PgPool) {
    use base64::Engine;
    let w = World::new(pool).await;
    tokio::fs::create_dir_all(crate::upload::UPLOAD_DIR).await.unwrap();
    tokio::fs::write(std::path::Path::new(crate::upload::UPLOAD_DIR).join("fond.jpg"), b"JPG").await.unwrap();
    let deck = w.page("Exposé", "", None).await;
    sqlx::query("UPDATE pages SET default_view = 'slides', slides_state = $2 WHERE id = $1").bind(deck).bind(super::deck::tests::sample()).execute(&w.pool).await.unwrap();
    assert_eq!(w.link(w.ana, json!({ "kind": "page", "target_id": deck })).await.status, 201);
    let p = w.preview(w.ana, &[]).await;
    assert_eq!((entry(&p, "Exposé")["notes"]["embeds"].clone(), entry(&p, "Exposé")["type"].clone()), (json!(2), json!("slides")));
    w.publish(w.ana).await;
    let key = w.key("Exposé").await;
    let body = w.visit(None, &format!("/items/{key}")).await.body;
    let state = base64::engine::general_purpose::STANDARD.decode(body["state"].as_str().unwrap()).unwrap();
    let raw = String::from_utf8_lossy(&state);
    assert!(raw.contains("Théorème") && !raw.contains("fuit") && !raw.contains("titre-board"));
    assert_eq!(w.visit(None, &format!("/items/{key}/files/u/fond.jpg")).await.raw, b"JPG");
    assert_eq!(entry(&w.preview(w.ana, &[]).await, "Exposé")["status"], "unchanged", "the same deck gives the same fingerprint");
    // Illisible : rien de brut ne sort.
    sqlx::query("UPDATE pages SET slides_state = '\\xffff00'::bytea || 'secret'::bytea WHERE id = $1").bind(deck).execute(&w.pool).await.unwrap();
    w.publish(w.ana).await;
    assert!(w.visit(None, &format!("/items/{key}")).await.body["state"].is_null());
}

#[sqlx::test]
async fn files_stay_with_the_portal_and_count_in_its_space(pool: PgPool) {
    let w = World::new(pool).await;
    assert_eq!(w.send_file(w.vic, "a.pdf", "x").await.status, 403);
    assert_eq!(w.send_file(w.ana, "a:b.pdf", "x").await.status, 400);
    let r = w.send_file(w.ana, "Annales 2025.pdf", "%PDF annales").await;
    assert_eq!(r.status, 201, "{}", r.body);
    // Copié depuis le Drive : il reste quand l'original expire.
    let dir = crate::drive::drive_dir(w.ws);
    tokio::fs::create_dir_all(&dir).await.unwrap();
    let blob = format!("drive/{}/{}", w.ws, Uuid::new_v4());
    tokio::fs::write(std::path::Path::new(crate::upload::UPLOAD_DIR).join(&blob), b"DRIVE").await.unwrap();
    let drive: Uuid = sqlx::query_scalar("INSERT INTO drive_files (workspace_id, name, blob_path, size, uploaded_by, expires_at, mime) VALUES ($1, 'data.zip', $2, 5, $3, NOW() + interval '1 day', 'application/zip') RETURNING id").bind(w.ws).bind(&blob).bind(w.ana).fetch_one(&w.pool).await.unwrap();
    assert_eq!(w.call(Some(w.ana), "POST", &w.url("/files/drive"), Some(json!({ "file_id": drive }))).await.status, 201);
    sqlx::query("DELETE FROM drive_files WHERE id = $1").bind(drive).execute(&w.pool).await.unwrap();
    tokio::fs::remove_dir_all(&dir).await.unwrap();
    w.publish(w.ana).await;
    let (a, d) = (w.key("Annales 2025.pdf").await, w.key("data.zip").await);
    let r = w.visit(None, &format!("/items/{a}/files/file?download=1")).await;
    assert!(r.raw == b"%PDF annales" && r.headers["content-disposition"].to_str().unwrap().contains("Annales%202025.pdf"));
    assert_eq!(w.visit(None, &format!("/items/{d}/files/file")).await.raw, b"DRIVE");
    // Retiré de la structure : en ligne jusqu'à la publication, puis effacé avec ses octets quand plus aucune version ne le garde.
    let node = w.node("data.zip").await;
    assert_eq!(w.call(Some(w.ana), "DELETE", &w.url(&format!("/nodes/{node}")), None).await.status, 204);
    assert_eq!(w.visit(None, &format!("/items/{d}/files/file")).await.status, 200);
    w.publish(w.ana).await;
    assert_eq!(w.visit(None, &format!("/items/{d}/files/file")).await.status, 404);
    // Limite de place, réglée par les administrateurs de l'espace.
    let settings = format!("/api/workspaces/{}/portals/settings", w.ws);
    assert_eq!(w.call(Some(w.ben), "PUT", &settings, Some(json!({ "quota_mb": 5000 }))).await.status, 403);
    assert_eq!(w.call(Some(w.ana), "PUT", &settings, Some(json!({ "quota_mb": 50 }))).await.status, 204);
    sqlx::query("UPDATE workspaces SET portal_quota_mb = 0").execute(&w.pool).await.unwrap();
    assert_eq!(w.send_file(w.ana, "b.txt", "trop").await.body["error"], "portal_quota");
}

// ---------------------------------------------------------------------------
// Accès
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn without_the_password_nothing_is_served(pool: PgPool) {
    let w = World::new(pool).await;
    let img = upload("png", b"IMG").await;
    let doc = w.page("Cours", &format!(r#"<img src="/uploads/{img}">"#), None).await;
    w.link(w.ana, json!({ "kind": "page", "target_id": doc })).await;
    w.publish(w.ana).await;
    let key = w.key("Cours").await;
    assert_eq!(w.access(w.vic, json!({ "mode": "link" })).await.status, 403);
    assert_eq!(w.access(w.ana, json!({ "mode": "password" })).await.body["error"], "portal_no_password");
    assert_eq!(w.access(w.ana, json!({ "mode": "password", "password": "abc" })).await.body["error"], "portal_password_length");
    assert_eq!(w.access(w.ana, json!({ "mode": "password", "password": "promo-2026" })).await.status, 204);
    let tails = ["".to_string(), "/logo".into(), format!("/items/{key}"), format!("/items/{key}/files/u/{img}")];
    for t in &tails {
        for who in [None, Some(w.gus)] {
            let r = w.visit(who, t).await;
            assert_eq!((r.status, r.body["error"].clone()), (401, json!("portal_password")), "{t}");
            assert!(!String::from_utf8_lossy(&r.raw).contains("Cours") && !String::from_utf8_lossy(&r.raw).contains("L2 Info"));
        }
    }
    // Un membre qui voit le portail dans l'espace l'ouvre sans mot de passe.
    assert_eq!(w.visit(Some(w.vic), "").await.status, 200);

    let base = format!("/api/portals/{}", w.code().await);
    let unlock = |password: &'static str, ip: &'static str| {
        let req = Request::builder().method("POST").uri(format!("{base}/unlock")).header("content-type", "application/json").header("x-forwarded-for", ip);
        w.send(None, req, Body::from(json!({ "password": password }).to_string()))
    };
    let with = |cookie: String, tail: String| w.send(None, Request::builder().uri(format!("{base}{tail}")).header("cookie", cookie), Body::empty());
    assert_eq!(unlock("faux", "1.1.1.1").await.body["error"], "portal_wrong_password");
    let ok = unlock("promo-2026", "1.1.1.1").await;
    assert_eq!(ok.status, 204);
    let set = ok.headers["set-cookie"].to_str().unwrap().to_string();
    assert!(set.contains("HttpOnly") && set.contains("SameSite=Lax"));
    let cookie = set.split(';').next().unwrap().to_string();
    for t in tails.iter().filter(|t| *t != "/logo") {
        assert_eq!(with(cookie.clone(), t.clone()).await.status, 200, "{t}");
    }
    // Falsifié, expiré, ou d'avant un changement de mot de passe : refusé.
    let (name, value) = cookie.split_once('=').unwrap();
    let mac = value.split_once('.').unwrap().1;
    for forged in [format!("{name}=99999999999.{mac}"), format!("{name}=1.{mac}"), format!("{name}=x"), format!("{name}=")] {
        assert_eq!(with(forged, String::new()).await.status, 401);
    }
    assert_eq!(w.access(w.ana, json!({ "mode": "password", "password": "nouveau-code" })).await.status, 204);
    assert_eq!(with(cookie, String::new()).await.status, 401);
    // Essais limités par adresse, même avec le bon mot de passe ensuite.
    for _ in 0..10 {
        unlock("faux", "2.2.2.2").await;
    }
    assert_eq!(unlock("nouveau-code", "2.2.2.2").await.body["error"], "too_many_attempts");
    assert_eq!(unlock("nouveau-code", "3.3.3.3").await.status, 204);
    // Coupé : plus rien ne dit qu'il existait.
    w.call(Some(w.ana), "POST", &w.url("/cut"), None).await;
    assert_eq!(unlock("nouveau-code", "3.3.3.3").await.status, 404);
}

#[sqlx::test]
async fn accounts_mode_admits_only_the_people_and_groups_chosen(pool: PgPool) {
    let w = World::new(pool).await;
    w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    w.publish(w.ana).await;
    let zoe = user(&w.pool, "zoe").await;
    assert_eq!(w.access(w.ana, json!({ "mode": "accounts", "scope": "instance" })).await.status, 204);
    assert_eq!(w.visit(None, "").await.body["error"], "portal_sign_in");
    assert_eq!(w.visit(Some(w.gus), "").await.status, 200);
    let group: Uuid = sqlx::query_scalar("INSERT INTO instance_groups (name) VALUES ('Promo') RETURNING id").fetch_one(&w.pool).await.unwrap();
    assert_eq!(w.access(w.ana, json!({ "mode": "accounts", "scope": "chosen", "users": [w.gus], "groups": [group] })).await.status, 204);
    assert_eq!(w.visit(Some(w.gus), "").await.status, 200);
    let r = w.visit(Some(zoe), "").await;
    assert_eq!((r.status, r.body["error"].clone()), (403, json!("portal_no_access")));
    sqlx::query("INSERT INTO instance_group_members (group_id, user_id) VALUES ($1, $2)").bind(group).bind(zoe).execute(&w.pool).await.unwrap();
    assert_eq!(w.visit(Some(zoe), "").await.status, 200);
    // Le détail des personnes ne sort que pour qui compose.
    assert_eq!(w.call(Some(w.ana), "GET", &w.url(""), None).await.body["access"]["people"][0]["name"], "gus");
    assert!(w.call(Some(w.vic), "GET", &w.url(""), None).await.body["access"].get("people").is_none());
    // Retiré, ou suspendu : l'effet est immédiat.
    assert_eq!(w.access(w.ana, json!({ "mode": "accounts", "users": [] })).await.status, 204);
    assert_eq!(w.visit(Some(w.gus), "").await.status, 403);
    sqlx::query("UPDATE users SET is_suspended = TRUE WHERE id = $1").bind(zoe).execute(&w.pool).await.unwrap();
    crate::access::evict_user(zoe);
    assert_eq!(w.visit(Some(zoe), "").await.status, 401);
}

#[sqlx::test]
async fn an_instance_can_forbid_portals_without_accounts(pool: PgPool) {
    let w = World::new(pool).await;
    w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    w.publish(w.ana).await;
    let mut settings = w.call(Some(w.root), "GET", "/api/admin/settings", None).await.body;
    assert_eq!(settings["portals_without_account"], true);
    settings["portals_without_account"] = json!(false);
    assert_eq!(w.call(Some(w.ana), "PUT", "/api/admin/settings", Some(settings.clone())).await.status, 403);
    assert_eq!(w.call(Some(w.root), "PUT", "/api/admin/settings", Some(settings)).await.status, 200);
    assert_eq!(w.visit(None, "").await.status, 404, "cut at once");
    assert_eq!(w.preview(w.ana, &[]).await["blockers"], json!(["accounts_required"]));
    assert_eq!(w.call(Some(w.ana), "POST", &w.url("/resume"), None).await.body["error"], "portal_accounts_required");
    assert_eq!(w.access(w.ana, json!({ "mode": "password", "password": "promo-2026" })).await.body["error"], "portal_accounts_required");
    assert_eq!(w.access(w.ana, json!({ "mode": "accounts" })).await.status, 204);
    assert_eq!(w.call(Some(w.ana), "POST", &w.url("/resume"), None).await.status, 204);
    assert_eq!((w.visit(None, "").await.status, w.visit(Some(w.gus), "").await.status), (401, 200));
}

// ---------------------------------------------------------------------------
// Entraînements, recherche, versions, duplication
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn trainings_are_played_without_an_account_and_nothing_is_recorded(pool: PgPool) {
    let w = World::new(pool).await;
    let items = json!([
        { "type": "single", "prompt": "1 + 1 ?", "choices": [{ "id": "a", "text": "2" }, { "id": "b", "text": "3" }], "answer": { "choice": "a" }, "explanation": "Parce que." },
        { "type": "text", "prompt": "Capitale ?", "answer": { "accepted": ["Paris"] } }
    ]);
    let set = w.call(Some(w.ana), "POST", "/api/study/sets", Some(json!({ "title": "QCM 1", "kind": "questionnaire", "workspace_id": w.ws, "items": items }))).await.body["id"].as_str().unwrap().to_string();
    assert_eq!(w.link(w.vic, json!({ "kind": "study", "target_id": set })).await.status, 403);
    assert_eq!(w.link(w.ana, json!({ "kind": "study", "target_id": set })).await.status, 201);
    w.publish(w.ana).await;
    let key = w.key("QCM 1").await;
    let r = w.visit(None, &format!("/items/{key}")).await;
    let raw = String::from_utf8_lossy(&r.raw).into_owned();
    assert!(!raw.contains("Paris") && !raw.contains("Parce que") && !raw.contains("\"a\"}"), "{raw}");
    let source_item: Uuid = sqlx::query_scalar("SELECT id FROM study_items LIMIT 1").fetch_one(&w.pool).await.unwrap();
    assert!(!raw.contains(&source_item.to_string()) && !raw.contains(&set));
    let ids: Vec<String> = r.body["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_string()).collect();
    let check = |who, answers: Value| {
        let (w, key) = (&w, key.clone());
        async move { w.call(who, "POST", &format!("/api/portals/{}/items/{key}/check", w.code().await), Some(json!({ "answers": answers }))).await }
    };
    let c = check(None, json!({ &ids[0]: "a", &ids[1]: "lyon" })).await;
    assert_eq!((c.body["score"].clone(), c.body["max_score"].clone(), c.body["correction"][0]["explanation"].clone()), (json!(1), json!(2), json!("Parce que.")));
    check(Some(w.vic), json!({ &ids[0]: "a" })).await;
    let kept: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM study_attempts) + (SELECT count(*) FROM study_card_state)").fetch_one(&w.pool).await.unwrap();
    assert_eq!(kept, 0);
    // L'accès vaut aussi pour la correction ; les identifiants restent les mêmes à la publication suivante.
    sqlx::query("UPDATE study_items SET prompt = 'Deux ?' WHERE id = $1").bind(source_item).execute(&w.pool).await.unwrap();
    w.publish(w.ana).await;
    assert_eq!(w.visit(None, &format!("/items/{key}")).await.body["items"][0]["id"], json!(ids[0]));
    w.access(w.ana, json!({ "mode": "password", "password": "promo-2026" })).await;
    assert_eq!(check(None, json!({ &ids[0]: "a" })).await.status, 401);
    // Rendu personnel : retiré aussitôt.
    w.access(w.ana, json!({ "mode": "link" })).await;
    sqlx::query("UPDATE study_sets SET private_to = $2 WHERE id = $1::uuid").bind(&set).bind(w.ana).execute(&w.pool).await.unwrap();
    assert_eq!(check(None, json!({})).await.status, 404);
}

#[sqlx::test]
async fn search_covers_the_online_version_only(pool: PgPool) {
    let w = World::new(pool).await;
    let doc = w.page("Analyse", "<p>Le théorème de <b>Rolle</b> et 100% de réussite</p>", None).await;
    w.page("Brouillon", "<p>Rolle, note privée</p>", None).await;
    w.link(w.ana, json!({ "kind": "page", "target_id": doc })).await;
    w.publish(w.ana).await;
    sqlx::query("UPDATE pages SET content = '<p>secret nouveau</p>' WHERE id = $1").bind(doc).execute(&w.pool).await.unwrap();
    let find = |q: &'static str| {
        let w = &w;
        async move { w.visit(None, &format!("/search?q={q}")).await.body }
    };
    let r = find("theoreme%20ROLLE").await;
    assert_eq!((r.as_array().unwrap().len(), r[0]["match"].clone()), (1, json!("théorème")));
    assert!(r[0]["path"].as_str().unwrap().contains("/analyse-"));
    for q in ["secret", "privee", "%25%25", "a_e", ""] {
        assert_eq!(find(q).await, json!([]), "{q}");
    }
    assert_eq!(find("100%25").await.as_array().unwrap().len(), 1);
    assert_eq!(w.call(Some(w.ana), "GET", &w.url("/draft/search?q=nouveau"), None).await.body.as_array().unwrap().len(), 1);
}

#[sqlx::test]
async fn going_back_never_brings_a_withdrawn_document_back(pool: PgPool) {
    let w = World::new(pool).await;
    let a = w.page("A", "<p>1</p>", None).await;
    let b = w.page("B", "<p>1</p>", None).await;
    for t in [a, b] {
        w.link(w.ana, json!({ "kind": "page", "target_id": t })).await;
    }
    w.publish(w.ana).await;
    let (ka, kb) = (w.key("A").await, w.key("B").await);
    sqlx::query("UPDATE pages SET content = '<p>2</p>' WHERE id = $1").bind(a).execute(&w.pool).await.unwrap();
    w.publish(w.ana).await;
    let list = w.call(Some(w.ana), "GET", &w.url("/versions"), None).await.body;
    assert_eq!((list[0]["number"].clone(), list[0]["current"].clone(), list[1]["items"].clone()), (json!(2), json!(true), json!(2)));
    let first = list[1]["id"].as_str().unwrap().to_string();
    assert_eq!(w.call(Some(w.ben), "POST", &w.url("/withdraw"), Some(json!({ "kind": "page", "source_id": b }))).await.status, 204);
    let restore = w.url(&format!("/versions/{first}/restore"));
    assert_eq!(w.call(Some(w.vic), "POST", &restore, None).await.status, 403);
    assert_eq!(w.call(Some(w.ana), "POST", &restore, None).await.status, 204);
    assert_eq!(w.visit(None, &format!("/items/{ka}")).await.body["html"], "<p>1</p>");
    assert_eq!(w.visit(None, &format!("/items/{kb}")).await.status, 404);
    assert!(find(&w.nav().await, "B").is_none());
    // La version remplacée reste gardée ; la suivante prend un nouveau numéro et repart de ce qui est en ligne.
    assert_eq!(entry(&w.preview(w.ana, &[]).await, "A")["status"], "changed");
    w.publish(w.ana).await;
    assert_eq!(w.call(Some(w.ana), "GET", &w.url("/versions"), None).await.body[0]["number"], 3);
    assert_eq!(w.call(Some(w.ana), "POST", &w.url(&format!("/versions/{}/restore", Uuid::new_v4())), None).await.status, 404);
}

#[sqlx::test]
async fn a_duplicate_is_a_separate_unpublished_portal(pool: PgPool) {
    let w = World::new(pool).await;
    let doc = w.page("Cours", "<p>x</p>", None).await;
    let first = w.page("Accueil", "", Some(w.portal)).await;
    let second = w.page("Suite", "<p>suite</p>", Some(first)).await;
    sqlx::query("UPDATE pages SET content = $2 WHERE id = $1").bind(first).bind(format!(r#"<p><a href="/w/{}/doc/{second}">suite</a></p>"#, w.ws)).execute(&w.pool).await.unwrap();
    let s = w.link(w.ana, json!({ "kind": "section", "title": "Semestre" })).await.body["id"].clone();
    w.link(w.ana, json!({ "kind": "page", "target_id": doc, "parent_id": s })).await;
    assert_eq!(w.send_file(w.ana, "a.txt", "fichier").await.status, 201);
    w.access(w.ana, json!({ "mode": "password", "password": "promo-2026" })).await;
    w.publish(w.ana).await;
    assert_eq!(w.call(Some(w.vic), "POST", &w.url("/duplicate"), Some(json!({}))).await.status, 403);
    let r = w.call(Some(w.ana), "POST", &w.url("/duplicate"), Some(json!({ "title": "L2 Info (copie)" }))).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let old_code = w.code().await;
    let copy = World { portal: r.body["id"].as_str().unwrap().parse().unwrap(), ..w };
    let o = copy.call(Some(copy.ana), "GET", &copy.url(""), None).await.body;
    assert_eq!((o["title"].clone(), o["online"].clone(), o["version"].clone(), o["access"]["mode"].clone(), o["access"]["has_password"].clone()), (json!("L2 Info (copie)"), json!(false), json!(null), json!("link"), json!(false)));
    let titles: Vec<&str> = o["nodes"].as_array().unwrap().iter().map(|n| n["title"].as_str().or(n["source_title"].as_str()).unwrap()).collect();
    assert_eq!(titles.len(), 5, "{titles:?}");
    copy.publish(copy.ana).await;
    assert_ne!(copy.code().await, old_code);
    // Les pages propres sont celles de la copie, leurs liens aussi ; le document relié est le même.
    let html = copy.visit(None, &format!("/items/{}", copy.key("Accueil").await)).await.body["html"].as_str().unwrap().to_string();
    assert!(html.contains(&format!("suite-{}", copy.key("Suite").await)), "{html}");
    assert_eq!(copy.visit(None, &format!("/items/{}/files/file", copy.key("a.txt").await)).await.raw, b"fichier");
    sqlx::query("UPDATE pages SET content = '<p>original changé</p>' WHERE id = $1").bind(second).execute(&copy.pool).await.unwrap();
    assert_eq!(copy.preview(copy.ana, &[]).await["changes"], false);
    let shared: i64 = sqlx::query_scalar("SELECT count(*) FROM portal_nodes WHERE target_id = $1").bind(doc).fetch_one(&copy.pool).await.unwrap();
    assert_eq!(shared, 2);
}

// ---------------------------------------------------------------------------
// Date de fin, visites, copies
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn past_its_end_date_a_portal_answers_nothing(pool: PgPool) {
    let w = World::new(pool).await;
    w.page("Cours", "<p>x</p>", Some(w.portal)).await;
    w.publish(w.ana).await;
    let key = w.key("Cours").await;
    let set = async |who: Uuid, at: Value| w.call(Some(who), "PUT", &w.url("/options"), Some(json!({ "closes_at": at }))).await.status;
    assert_eq!(set(w.vic, Value::Null).await, 403);
    assert_eq!(set(w.ana, json!("2020-01-01T00:00:00Z")).await, 400);
    assert_eq!(set(w.ana, json!("2099-01-01T00:00:00Z")).await, 204);
    assert_eq!(w.visit(None, "").await.body["closes_at"], "2099-01-01T00:00:00Z");
    sqlx::query("UPDATE portals SET closes_at = NOW() - INTERVAL '1 second'").execute(&w.pool).await.unwrap();
    // Personne n'entre, pas même un membre ; ni page, ni recherche, ni fichier.
    for who in [None, Some(w.ana)] {
        for tail in ["".to_string(), format!("/items/{key}"), "/search?q=cours".into(), "/copy".into(), "/logo".into()] {
            assert_eq!(w.visit(who, &tail).await.status, 404, "{tail}");
        }
    }
    let o = w.call(Some(w.ana), "GET", &w.url(""), None).await.body;
    assert_eq!((&o["online"], &o["ended"]), (&json!(false), &json!(true)));
    assert_eq!(w.preview(w.ana, &[]).await["blockers"], json!(["ended"]));
    assert_eq!(w.publish_without(w.ana, &[]).await.status, 400);
    assert_eq!(w.call(Some(w.ana), "POST", &w.url("/resume"), None).await.status, 400);
    // Sans date, il répond de nouveau. L'autre option n'a pas bougé.
    assert_eq!(set(w.ana, Value::Null).await, 204);
    assert_eq!(w.visit(None, "").await.status, 200);
}

#[sqlx::test]
async fn visits_are_counted_without_anything_about_the_visitor(pool: PgPool) {
    let w = World::new(pool).await;
    w.page("Cours", "<p>x</p>", Some(w.portal)).await;
    w.publish(w.ana).await;
    let key = w.key("Cours").await; // une arrivée
    for _ in 0..3 {
        w.visit(None, &format!("/items/{key}")).await;
    }
    w.visit(Some(w.gus), "").await;
    // Ni qui compose, ni une copie en cours, ni un document inconnu.
    w.visit(Some(w.ana), "").await;
    w.visit(None, &format!("/items/{key}?copy=1")).await;
    w.visit(None, "/items/nothere").await;
    let r = w.call(Some(w.ana), "GET", &w.url("/visits?days=7"), None).await.body;
    assert_eq!((&r["visits"], &r["reads"]), (&json!(2), &json!(3)), "{r}");
    assert_eq!(r["days"].as_array().unwrap().len(), 7);
    assert_eq!(r["days"][6]["visits"], 2);
    assert_eq!(r["top"], json!([{ "key": key, "count": 3, "title": "Cours" }]));
    assert_eq!(w.call(Some(w.vic), "GET", &w.url("/visits"), None).await.status, 403);
    sqlx::query("UPDATE portal_visits SET day = day - 365").execute(&w.pool).await.unwrap();
    super::visits::prune(&w.pool).await;
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM portal_visits").fetch_one(&w.pool).await.unwrap(), 0);
}

#[sqlx::test]
async fn copies_are_offered_only_when_allowed_and_list_the_online_files(pool: PgPool) {
    let w = World::new(pool).await;
    assert_eq!(w.send_file(w.ana, "notes.txt", "abc").await.status, 201);
    w.publish(w.ana).await;
    assert_eq!(w.visit(None, "").await.body["copies"], false);
    assert_eq!(w.visit(None, "/copy").await.status, 404);
    assert_eq!(w.call(Some(w.ana), "PUT", &w.url("/options"), Some(json!({ "copies": true }))).await.status, 204);
    let r = w.visit(None, "/copy").await.body;
    assert_eq!(r["size"], 3);
    assert_eq!(r["files"][0]["name"], "file");
    // Un retrait change l'empreinte : une copie gardée sait qu'elle n'est plus à jour.
    let (stamp, key) = (w.visit(None, "").await.body["stamp"].clone(), w.key("notes.txt").await);
    assert_eq!(w.call(Some(w.ana), "POST", &w.url("/withdraw"), Some(json!({ "kind": "file", "key": key }))).await.status, 204);
    assert_ne!(w.visit(None, "").await.body["stamp"], stamp);
}

// ---------------------------------------------------------------------------
// Sites HTML et notebooks exécutables
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn a_website_is_frozen_isolated_and_behind_the_same_door(pool: PgPool) {
    let w = World::new(pool).await;
    let (page, project) = w.project("Site", "site", &[("index.html", "<script type=module src=js/a.js></script>"), ("js/a.js", "1"), ("doc/index.html", "doc")]).await;
    assert_eq!(w.link(w.ana, json!({ "kind": "page", "target_id": page })).await.status, 201);
    assert_eq!(entry(&w.preview(w.ana, &[]).await, "Site")["notes"]["site_files"], 3);
    w.publish(w.ana).await;
    let key = w.key("Site").await;
    let item = w.visit(None, &format!("/items/{key}")).await.body;
    let url = item["site"].as_str().unwrap().to_string();
    let get = async |url: &str| w.call(None, "GET", url, None).await;
    let r = get(&url).await;
    assert_eq!(r.status, 200);
    // Sans origine : ni la session, ni le stockage de Looty ne sont à sa portée.
    let csp = r.headers["content-security-policy"].to_str().unwrap().to_string();
    assert!(csp.starts_with("sandbox ") && !csp.contains("allow-same-origin") && csp.contains("frame-ancestors 'self'"), "{csp}");
    assert_eq!((r.headers["x-frame-options"].to_str().unwrap(), r.headers["content-type"].to_str().unwrap()), ("SAMEORIGIN", "text/html; charset=utf-8"));
    assert!(!r.headers.contains_key("content-disposition"), "affiché, pas téléchargé");
    let base = url.trim_end_matches("index.html").to_string();
    assert_eq!((get(&format!("{base}js/a.js")).await.raw, get(&format!("{base}doc/")).await.raw), (b"1".to_vec(), b"doc".to_vec()));
    assert_eq!(get(&format!("{base}doc")).await.headers["location"], "doc/");
    // Figé : l'espace peut changer.
    sqlx::query("UPDATE project_files SET content = 'x' WHERE project_id = $1").bind(project).execute(&w.pool).await.unwrap();
    assert_eq!(get(&format!("{base}js/a.js")).await.raw, b"1");
    // Rien d'autre que ses fichiers, et jamais sans laissez-passer valable pour ce portail.
    for bad in [format!("{base}../../logo"), format!("{base}%2e%2e/output.pdf"), url.replace("a.", "b."), url.replace(&key, "zzzz")] {
        assert_eq!(get(&bad).await.status, 404, "{bad}");
    }
    // Mot de passe : l'ancienne adresse ne suffit plus, et tombe quand il change.
    let set = async |p: &str| assert_eq!(w.access(w.ana, json!({ "mode": "password", "password": p })).await.status, 204);
    set("premier").await;
    assert_eq!(get(&url).await.status, 404);
    let code = w.code().await;
    let opened = w.call(None, "POST", &format!("/api/portals/{code}/unlock"), Some(json!({ "password": "premier" }))).await;
    let cookie = opened.headers["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_string();
    let item = w.send(None, Request::builder().uri(format!("/api/portals/{code}/items/{key}")).header("cookie", cookie), Body::empty()).await.body;
    let url = item["site"].as_str().unwrap().to_string();
    assert_eq!(get(&url).await.status, 200);
    set("second").await;
    assert_eq!(get(&url).await.status, 404);
    // Comptes choisis : le laissez-passer est celui de la personne, revérifié à chaque fichier.
    assert_eq!(w.access(w.ana, json!({ "mode": "accounts", "scope": "chosen", "users": [w.gus] })).await.status, 204);
    let url = w.visit(Some(w.gus), &format!("/items/{key}")).await.body["site"].as_str().unwrap().to_string();
    assert_eq!(get(&url).await.status, 200);
    assert_eq!(w.access(w.ana, json!({ "mode": "accounts", "scope": "chosen", "users": [] })).await.status, 204);
    assert_eq!(get(&url).await.status, 404);
    // Coupé : plus rien, même pour un membre.
    let url = w.visit(Some(w.ana), &format!("/items/{key}")).await.body["site"].as_str().unwrap().to_string();
    assert_eq!(get(&url).await.status, 200);
    w.call(Some(w.ana), "POST", &w.url("/cut"), None).await;
    assert_eq!(get(&url).await.status, 404);
}

#[sqlx::test]
async fn a_notebook_shares_its_other_files_only_when_visitors_may_run_it(pool: PgPool) {
    let w = World::new(pool).await;
    let nb = r#"{"cells":[],"metadata":{},"nbformat":4,"nbformat_minor":5}"#;
    let (page, _) = w.project("TP", "notebook", &[("notebook.ipynb", nb), ("data/mesures.csv", "1;2"), ("outils.py", "x = 1")]).await;
    assert_eq!(w.link(w.ana, json!({ "kind": "page", "target_id": page })).await.status, 201);
    w.publish(w.ana).await;
    let key = w.key("TP").await;
    assert!(w.visit(None, &format!("/items/{key}")).await.body["project"]["run"].is_null());
    assert_eq!(w.visit(None, &format!("/items/{key}/files/data/outils.py")).await.status, 404);
    let node = w.node("TP").await;
    assert_eq!(w.call(Some(w.ana), "PATCH", &w.url(&format!("/nodes/{node}")), Some(json!({ "runnable": true }))).await.status, 204);
    // Dit dans l'aperçu avant de sortir.
    let e = entry(&w.preview(w.ana, &[]).await, "TP");
    assert_eq!((&e["status"], &e["notes"]["run_files"]), (&json!("changed"), &json!(2)));
    w.publish(w.ana).await;
    let run = w.visit(None, &format!("/items/{key}")).await.body["project"]["run"].clone();
    let names: Vec<&str> = run.as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["data/data/mesures.csv", "data/outils.py"]);
    assert_eq!(w.visit(None, &format!("/items/{key}/files/data/outils.py")).await.raw, b"x = 1");
}

// ---------------------------------------------------------------------------
// Référencement et feuille de style libre
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn only_a_portal_open_to_anyone_can_be_indexed(pool: PgPool) {
    let w = World::new(pool).await;
    w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    w.publish(w.ana).await;
    assert_eq!(w.visit(None, "").await.body["indexed"], false, "hidden by default");
    let index = async |who, on: bool| w.call(Some(who), "PUT", &w.url("/options"), Some(json!({ "indexed": on }))).await;
    assert_eq!(index(w.vic, true).await.status, 403);
    assert_eq!(index(w.ana, true).await.status, 204);
    assert_eq!(w.visit(None, "").await.body["indexed"], true);
    // Refermé : le choix tombe, et rouvrir ne le ramène pas.
    assert_eq!(w.access(w.ana, json!({ "mode": "password", "password": "promo-2026" })).await.status, 204);
    assert_eq!(index(w.ana, true).await.body["error"], "portal_index_link_only");
    assert_eq!(w.access(w.ana, json!({ "mode": "link" })).await.status, 204);
    assert_eq!(w.visit(None, "").await.body["indexed"], false);
}

#[sqlx::test]
async fn free_css_needs_the_instance_and_loads_nothing_from_elsewhere(pool: PgPool) {
    let w = World::new(pool).await;
    w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    let look = async |css: &str| w.call(Some(w.ana), "PATCH", &w.url(""), Some(json!({ "appearance": { "css": css } }))).await;
    for bad in ["@IMPORT 'https://x.fr/a.css';", "a { background: URL( 'https://x.fr/p.png') }", "a { background: u\\72l(//x.fr) }", "a { background: image-set('https://x.fr/p' 1x) }", "</style><script>", "a { background: url(data:image/png;base64,AA) url(//x.fr) }"] {
        assert_eq!(look(bad).await.body["error"], "portal_css", "{bad}");
    }
    let css = ".psite-head h1 { color: red; background: url(\"data:image/png;base64,AA\") }";
    assert_eq!(look(css).await.status, 204);
    w.publish(w.ana).await;
    assert!(w.visit(None, "").await.body["css"].is_null(), "not allowed by default");
    let allow = async |on: bool| {
        let mut s = w.call(Some(w.root), "GET", "/api/admin/settings", None).await.body;
        s["portals_custom_css"] = json!(on);
        assert_eq!(w.call(Some(w.root), "PUT", "/api/admin/settings", Some(s)).await.status, 200);
    };
    allow(true).await;
    w.publish(w.ana).await;
    assert_eq!(w.visit(None, "").await.body["css"], css);
    allow(false).await;
    assert!(w.visit(None, "").await.body["css"].is_null(), "withdrawn at once");
}

// ---------------------------------------------------------------------------
// Commentaires et contributions
// ---------------------------------------------------------------------------

async fn contribute(w: &World, ip: &str, fields: &[(&str, &str)], file: Option<(&str, &[u8])>) -> Res {
    let mut body = Vec::new();
    for (k, v) in fields {
        body.extend(format!("--B\r\ncontent-disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes());
    }
    if let Some((name, bytes)) = file {
        body.extend(format!("--B\r\ncontent-disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\r\n").as_bytes());
        body.extend(bytes);
        body.extend(b"\r\n");
    }
    body.extend(b"--B--\r\n");
    let req = Request::builder().method("POST").uri(format!("/api/portals/{}/contributions", w.code().await)).header("content-type", "multipart/form-data; boundary=B").header("x-forwarded-for", ip);
    w.send(None, req, Body::from(body)).await
}

#[sqlx::test]
async fn a_comment_shows_only_once_approved(pool: PgPool) {
    let w = World::new(pool).await;
    w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    w.publish(w.ana).await;
    let key = w.key("Accueil").await;
    let at = format!("/items/{key}/comments");
    let code = w.code().await;
    let say = async |ip: &str, key: &str, body: Value| {
        let req = Request::builder().method("POST").uri(format!("/api/portals/{code}/items/{key}/comments")).header("content-type", "application/json").header("x-forwarded-for", ip);
        w.send(None, req, Body::from(body.to_string())).await
    };
    // Rien tant que ce n'est pas demandé.
    assert_eq!((w.visit(None, &at).await.status, say("1", &key, json!({ "body": "x" })).await.status), (404, 404));
    assert_eq!(w.call(Some(w.vic), "PUT", &w.url("/options"), Some(json!({ "comments": true }))).await.status, 403);
    assert_eq!(w.call(Some(w.ana), "PUT", &w.url("/options"), Some(json!({ "comments": true }))).await.status, 204);
    assert_eq!(say("1", &key, json!({ "author": " Zoé\n", "body": "Merci <b>beaucoup</b>" })).await.status, 202);
    assert_eq!(say("1", "zzzz", json!({ "body": "x" })).await.status, 404);
    assert_eq!(say("1", &key, json!({ "body": "  " })).await.body["error"], "portal_message_empty");
    assert_eq!(say("1", &key, json!({ "body": "x".repeat(4001) })).await.body["error"], "portal_message_length");
    // Un robot croit avoir réussi.
    assert_eq!(say("1", &key, json!({ "body": "pub", "website": "http://x" })).await.status, 202);
    assert_eq!(w.visit(None, &at).await.body, json!([]), "waiting");
    // Une seule notification par série.
    say("1", &key, json!({ "body": "Encore" })).await;
    let told: i64 = sqlx::query_scalar("SELECT count(*) FROM notifications WHERE kind = 'portal_message' AND user_id = $1").bind(w.ana).fetch_one(&w.pool).await.unwrap();
    assert_eq!(told, 1);

    assert_eq!(w.call(Some(w.vic), "GET", &w.url("/messages"), None).await.status, 403);
    let list = w.call(Some(w.ana), "GET", &w.url("/messages"), None).await.body;
    assert_eq!((list.as_array().unwrap().len(), &list[0]["author"], &list[0]["document"]), (2, &json!("Zoé"), &json!("Accueil")));
    let id = list[0]["id"].as_str().unwrap();
    assert_eq!(w.call(Some(w.vic), "POST", &w.url(&format!("/messages/{id}/approve")), None).await.status, 403);
    assert_eq!(w.call(Some(w.ana), "POST", &w.url(&format!("/messages/{id}/approve")), None).await.status, 204);
    let shown = w.visit(None, &at).await.body;
    assert_eq!((shown.as_array().unwrap().len(), &shown[0]["body"]), (1, &json!("Merci <b>beaucoup</b>")));
    assert_eq!(w.call(Some(w.ana), "GET", &w.url(""), None).await.body["messages_pending"], 1);
    // Trop d'envois d'une même adresse ; une autre passe.
    for _ in 0..3 {
        say("1", &key, json!({ "body": "x" })).await;
    }
    assert_eq!(say("1", &key, json!({ "body": "x" })).await.body["error"], "too_many_messages");
    assert_eq!(say("2", &key, json!({ "body": "x" })).await.status, 202);
    // Supprimé : plus affiché.
    assert_eq!(w.call(Some(w.ana), "DELETE", &w.url(&format!("/messages/{id}")), None).await.status, 204);
    assert_eq!(w.visit(None, &at).await.body, json!([]));
    // La porte vaut aussi pour écrire.
    w.access(w.ana, json!({ "mode": "password", "password": "promo-2026" })).await;
    assert_eq!(say("3", &key, json!({ "body": "x" })).await.status, 401);
}

#[sqlx::test]
async fn a_contribution_stays_private_until_it_is_added_and_published(pool: PgPool) {
    let w = World::new(pool).await;
    w.page("Accueil", "<p>x</p>", Some(w.portal)).await;
    w.publish(w.ana).await;
    assert_eq!(contribute(&w, "1", &[("body", "x")], None).await.status, 404);
    w.call(Some(w.ana), "PUT", &w.url("/options"), Some(json!({ "contributions": true }))).await;
    assert_eq!(contribute(&w, "1", &[("author", "Léo"), ("body", "Mes notes")], Some(("notes.html", b"<script>1</script>"))).await.status, 202);
    assert_eq!(contribute(&w, "1", &[("author", "Léo")], None).await.body["error"], "portal_message_empty");
    let big = vec![0u8; super::messages::MAX_FILE + 1];
    assert_eq!(contribute(&w, "2", &[], Some(("gros.bin", &big))).await.body["error"], "portal_file_too_big");
    let m = w.call(Some(w.ana), "GET", &w.url("/messages"), None).await.body[0].clone();
    assert_eq!((&m["kind"], &m["file"]["name"], &m["body"]), (&json!("contribution"), &json!("notes.html"), &json!("Mes notes")));
    let file = w.url(&format!("/messages/{}/file", m["id"].as_str().unwrap()));
    assert_eq!(w.call(Some(w.vic), "GET", &file, None).await.status, 403);
    let r = w.call(Some(w.ana), "GET", &file, None).await;
    assert_eq!(r.raw, b"<script>1</script>");
    assert!(r.headers["content-disposition"].to_str().unwrap().starts_with("attachment") && r.headers["content-type"] == "application/octet-stream");
    // Ni publié, ni proposé à la publication, ni copié avec le portail.
    w.publish(w.ana).await;
    assert!(find(&w.nav().await, "notes.html").is_none());
    // Le nettoyage garde un fichier en attente.
    super::store::collect(&w.pool, w.portal).await.unwrap();
    assert_eq!(w.call(Some(w.ana), "GET", &file, None).await.status, 200);
    assert_eq!(w.call(Some(w.ana), "POST", &w.url(&format!("/messages/{}/approve", m["id"].as_str().unwrap())), None).await.status, 204);
    assert!(find(&w.nav().await, "notes.html").is_none(), "added, not online yet");
    w.publish(w.ana).await;
    assert!(find(&w.nav().await, "notes.html").is_some());
    // Refusé : les octets partent aussi.
    contribute(&w, "3", &[], Some(("autre.txt", b"rien"))).await;
    let m = w.call(Some(w.ana), "GET", &w.url("/messages"), None).await.body[0]["id"].as_str().unwrap().to_string();
    assert_eq!(w.call(Some(w.ana), "DELETE", &w.url(&format!("/messages/{m}")), None).await.status, 204);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM portal_files WHERE role = 'contribution'").fetch_one(&w.pool).await.unwrap();
    let blobs: i64 = sqlx::query_scalar("SELECT count(*) FROM portal_blobs WHERE size = 4").fetch_one(&w.pool).await.unwrap();
    assert_eq!((left, blobs), (0, 0));
}

#[sqlx::test]
async fn an_item_can_stay_off_the_tiles_home_and_tiles_can_unfold(pool: PgPool) {
    let w = World::new(pool).await;
    let course = w.page("Analyse", "<p>Cours</p>", None).await;
    w.page("Chapitre 1", "<p>Un</p>", Some(course)).await;
    let s = w.link(w.ana, json!({ "kind": "section", "title": "L1" })).await.body["id"].clone();
    let l = w.link(w.ana, json!({ "kind": "page", "target_id": course, "parent_id": s, "with_subpages": true })).await.body["id"].clone();
    w.publish(w.ana).await;
    let before: Value = sqlx::query_scalar("SELECT v.site FROM portal_versions v JOIN portals p ON p.current_version = v.id WHERE p.page_id = $1").bind(w.portal).fetch_one(&w.pool).await.unwrap();
    // Par défaut tout va sur l'accueil, en tuiles à plat : aucune clé de plus dans la version.
    assert!(before.get("tiles").is_none() && !before["nav"].to_string().contains("\"home\""), "{before}");
    let r = w.call(Some(w.ana), "PATCH", &w.url(&format!("/nodes/{}", l.as_str().unwrap())), Some(json!({ "on_home": false }))).await;
    assert_eq!(r.status, 204, "{}", r.body);
    let r = w.call(Some(w.ana), "PATCH", &w.url(""), Some(json!({ "appearance": { "home": "tiles", "tiles": "tree" } }))).await;
    assert_eq!(r.status, 204, "{}", r.body);
    assert_eq!(w.call(Some(w.ana), "PATCH", &w.url(""), Some(json!({ "appearance": { "tiles": "grid" } }))).await.status, 400);
    w.publish(w.ana).await;
    let site = w.visit(None, "").await.body;
    assert_eq!((&site["tiles"], &site["home"]["type"]), (&json!("tree"), &json!("tiles")));
    let analyse = &site["nav"][0]["children"][0];
    assert_eq!((&analyse["title"], &analyse["home"], analyse["children"][0].get("home")), (&json!("Analyse"), &json!(false), None), "{site}");
    // Une section a l'adresse de sa page d'index, dans le portail ; un document n'en a pas.
    let index = site["nav"][0]["index"].as_str().unwrap();
    assert_eq!(index, format!("/p/l2-info-{}/l1-{}", w.code().await, site["nav"][0]["key"].as_str().unwrap()));
    assert!(analyse.get("index").is_none());
}

// ---------------------------------------------------------------------------
// Documents d'un autre espace (#615)
// ---------------------------------------------------------------------------

/// Un second espace, « Labo » : ana y est membre, ben n'en est pas, lea en est la propriétaire.
struct Lab {
    w: World,
    lab: Uuid,
    lea: Uuid,
}

impl Lab {
    async fn new(pool: PgPool) -> Lab {
        let w = World::new(pool).await;
        let lea = user(&w.pool, "lea").await;
        let lab: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name, latex_preamble) VALUES ('Labo', '\\newcommand{\\R}{\\mathbb{R}}') RETURNING id").fetch_one(&w.pool).await.unwrap();
        let l = Lab { w, lab, lea };
        l.join(l.lab, l.lea, "owner").await;
        l.join(l.lab, l.w.ana, "member").await;
        l
    }

    async fn join(&self, ws: Uuid, who: Uuid, role: &str) {
        sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, $3) ON CONFLICT (workspace_id, user_id) DO UPDATE SET role = EXCLUDED.role").bind(ws).bind(who.to_string()).bind(role).execute(&self.w.pool).await.unwrap();
    }

    async fn leave(&self, ws: Uuid, who: Uuid) {
        sqlx::query("DELETE FROM workspace_members WHERE workspace_id = $1 AND user_id = $2").bind(ws).bind(who.to_string()).execute(&self.w.pool).await.unwrap();
    }

    /// Droit « partager » des membres du Labo.
    async fn share(&self, on: bool) {
        sqlx::query("UPDATE workspace_roles SET permissions = jsonb_set(permissions, '{share}', to_jsonb($2)) WHERE workspace_id = $1 AND preset = 'member'").bind(self.lab).bind(on).execute(&self.w.pool).await.unwrap();
    }

    async fn page(&self, title: &str, html: &str, parent: Option<Uuid>) -> Uuid {
        sqlx::query_scalar("INSERT INTO pages (workspace_id, title, content, created_by, parent_id, position) VALUES ($1, $2, $3, $4, $5, (SELECT count(*) FROM pages_all)) RETURNING id")
            .bind(self.lab)
            .bind(title)
            .bind(html)
            .bind(self.lea)
            .bind(parent)
            .fetch_one(&self.w.pool)
            .await
            .unwrap()
    }

    async fn grant(&self, page: Uuid, who: Uuid, role: &str) {
        sqlx::query("INSERT INTO page_permissions (page_id, user_id, role, inherit, created_by) VALUES ($1, $2, $3, TRUE, $4) ON CONFLICT (page_id, user_id) DO UPDATE SET role = EXCLUDED.role").bind(page).bind(who).bind(role).bind(self.lea).execute(&self.w.pool).await.unwrap();
    }

    /// « Rapport secret », relié et mis en ligne par ana, sous un titre qui le trahit aussi.
    async fn online(&self) -> Uuid {
        self.w.page("Accueil", "<p>x</p>", Some(self.w.portal)).await;
        let doc = self.page("Rapport secret", "<p>Teneur secrète</p>", None).await;
        let r = self.w.link(self.w.ana, json!({ "kind": "page", "target_id": doc, "title": "Bilan secret" })).await;
        assert_eq!(r.status, 201, "{}", r.body);
        self.w.publish(self.w.ana).await;
        doc
    }

    /// Appel à une route du portail.
    async fn at(&self, who: Uuid, method: &str, tail: &str, body: Option<Value>) -> Res {
        self.w.call(Some(who), method, &self.w.url(tail), body).await
    }

    /// Lecture d'une route de l'espace d'origine.
    async fn in_lab(&self, who: Uuid, tail: &str) -> Res {
        self.w.call(Some(who), "GET", &format!("/api/workspaces/{}{tail}", self.lab), None).await
    }

    /// Texte que lisent les visiteurs.
    async fn html(&self, key: &str) -> Value {
        self.w.visit(None, &format!("/items/{key}")).await.body["html"].clone()
    }

    async fn is_online(&self, title: &str) -> bool {
        find(&self.w.nav().await, title).is_some()
    }

    async fn withdraw(&self, who: Uuid, via: Uuid, kind: &str, source: Uuid) -> u16 {
        self.w.call(Some(who), "POST", &format!("/api/workspaces/{via}/portals/{}/withdraw", self.w.portal), Some(json!({ "kind": kind, "source_id": source }))).await.status
    }
}

#[sqlx::test]
async fn linking_from_another_space_needs_to_edit_and_to_share_there(pool: PgPool) {
    let l = Lab::new(pool).await;
    let doc = l.page("Rapport", "<p>x</p>", None).await;
    let link = || l.w.link(l.w.ana, json!({ "kind": "page", "target_id": doc }));
    // Modifier sans partager, partager sans modifier, être invité : refusé.
    l.share(false).await;
    assert_eq!(link().await.status, 403);
    assert_eq!(l.w.call(Some(l.w.ana), "GET", &l.w.url("/sources"), None).await.body, json!([]));
    l.share(true).await;
    l.grant(doc, l.w.ana, "read").await;
    assert_eq!(link().await.status, 403);
    l.grant(doc, l.w.ana, "edit").await;
    l.leave(l.lab, l.w.ana).await;
    assert_eq!(link().await.status, 403, "a guest who edits the page has no right to share its space");
    // Modifier ailleurs ne donne rien sur le portail ; ben ne connaît pas le document.
    assert_eq!(l.w.link(l.lea, json!({ "kind": "page", "target_id": doc })).await.status, 404);
    assert_eq!(l.w.link(l.w.ben, json!({ "kind": "page", "target_id": doc })).await.status, 403);
    let nodes: i64 = sqlx::query_scalar("SELECT count(*) FROM portal_nodes").fetch_one(&l.w.pool).await.unwrap();
    assert_eq!(nodes, 0);
    l.join(l.lab, l.w.ana, "member").await;
    assert_eq!(l.w.call(Some(l.w.ana), "GET", &l.w.url("/sources"), None).await.body, json!([{ "id": l.lab, "name": "Labo" }]));
    assert_eq!(link().await.status, 201);
    // Entraînement : même règle.
    let set: Uuid = sqlx::query_scalar("INSERT INTO study_sets (owner_id, workspace_id, title, kind) VALUES ($1, $2, 'Quiz', 'qcm') RETURNING id").bind(l.lea).bind(l.lab).fetch_one(&l.w.pool).await.unwrap();
    let quiz = json!({ "kind": "study", "target_id": set });
    l.share(false).await;
    assert_eq!(l.w.link(l.w.ana, quiz.clone()).await.status, 403);
    assert_eq!(l.w.link(l.w.ben, quiz.clone()).await.status, 404);
    l.share(true).await;
    assert_eq!(l.w.link(l.w.ana, quiz).await.status, 201);
    l.w.publish(l.w.ana).await;
    assert!(l.is_online("Rapport").await && l.is_online("Quiz").await);
    let item = l.w.visit(None, &format!("/items/{}", l.w.key("Rapport").await)).await;
    assert_eq!(item.body["latex_preamble"], "\\newcommand{\\R}{\\mathbb{R}}", "the document keeps its own LaTeX commands");
    assert!(!String::from_utf8_lossy(&item.raw).contains(&l.lab.to_string()));
}

#[sqlx::test]
async fn a_personal_space_exchanges_nothing_with_portals_elsewhere(pool: PgPool) {
    let l = Lab::new(pool).await;
    let perso: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name, personal_of) VALUES ('Perso', $1) RETURNING id").bind(l.w.ana).fetch_one(&l.w.pool).await.unwrap();
    l.join(perso, l.w.ana, "owner").await;
    let mine: Uuid = sqlx::query_scalar("INSERT INTO pages (workspace_id, title, created_by) VALUES ($1, 'Journal', $2) RETURNING id").bind(perso).bind(l.w.ana).fetch_one(&l.w.pool).await.unwrap();
    assert_eq!(l.w.link(l.w.ana, json!({ "kind": "page", "target_id": mine })).await.body["error"], "portal_personal_space");
    assert_eq!(l.w.call(Some(l.w.ana), "GET", &l.w.url("/sources"), None).await.body, json!([{ "id": l.lab, "name": "Labo" }]));
    // Page personnelle du Labo.
    let private: Uuid = sqlx::query_scalar("INSERT INTO pages (workspace_id, title, created_by, private_to) VALUES ($1, 'Brouillon', $2, $2) RETURNING id").bind(l.lab).bind(l.w.ana).fetch_one(&l.w.pool).await.unwrap();
    assert_eq!(l.w.link(l.w.ana, json!({ "kind": "page", "target_id": private })).await.body["error"], "portal_personal_item");
    // Dans l'autre sens : un portail de l'espace personnel ne montre que ses documents.
    let doc = l.page("Rapport", "<p>x</p>", None).await;
    let own = l.w.call(Some(l.w.ana), "POST", &format!("/api/workspaces/{perso}/pages"), Some(json!({ "title": "À moi", "default_view": "portal" }))).await.body["id"].as_str().unwrap().to_string();
    let base = format!("/api/workspaces/{perso}/portals/{own}");
    assert_eq!(l.w.call(Some(l.w.ana), "POST", &format!("{base}/nodes"), Some(json!({ "kind": "page", "target_id": doc }))).await.body["error"], "portal_personal_space");
    assert_eq!(l.w.call(Some(l.w.ana), "GET", &format!("{base}/sources"), None).await.body, json!([]));
    // En ligne, puis rangé dans l'espace personnel, ou rendu personnel : retiré aussitôt.
    let set: Uuid = sqlx::query_scalar("INSERT INTO study_sets (owner_id, workspace_id, title, kind) VALUES ($1, $2, 'Quiz', 'qcm') RETURNING id").bind(l.lea).bind(l.lab).fetch_one(&l.w.pool).await.unwrap();
    let other = l.page("Annexe", "<p>y</p>", None).await;
    l.w.page("Accueil", "<p>x</p>", Some(l.w.portal)).await;
    for (kind, t) in [("page", doc), ("page", other), ("study", set)] {
        assert_eq!(l.w.link(l.w.ana, json!({ "kind": kind, "target_id": t })).await.status, 201);
    }
    l.w.publish(l.w.ana).await;
    assert!(l.is_online("Rapport").await && l.is_online("Annexe").await && l.is_online("Quiz").await);
    sqlx::query("UPDATE pages_all SET workspace_id = $2 WHERE id = $1").bind(doc).bind(perso).execute(&l.w.pool).await.unwrap();
    sqlx::query("UPDATE study_sets SET workspace_id = $2 WHERE id = $1").bind(set).bind(perso).execute(&l.w.pool).await.unwrap();
    sqlx::query("UPDATE pages_all SET private_to = $2 WHERE id = $1").bind(other).bind(l.w.ana).execute(&l.w.pool).await.unwrap();
    assert!(!l.is_online("Rapport").await && !l.is_online("Annexe").await && !l.is_online("Quiz").await && l.is_online("Accueil").await);
    l.w.publish(l.w.ana).await;
    assert!(!l.is_online("Rapport").await && !l.is_online("Annexe").await && !l.is_online("Quiz").await);
}

#[sqlx::test]
async fn publishing_a_document_from_elsewhere_needs_both_rights_too(pool: PgPool) {
    let l = Lab::new(pool).await;
    l.w.page("Accueil", "<p>x</p>", Some(l.w.portal)).await;
    let doc = l.page("Rapport", "<p>1</p>", None).await;
    l.w.link(l.w.ana, json!({ "kind": "page", "target_id": doc })).await;
    // Ben publie le portail sans rien pouvoir sur le Labo : laissé de côté.
    l.w.publish(l.w.ben).await;
    assert!(!l.is_online("Rapport").await);
    // Même s'il peut modifier la page, il lui manque le droit de partager.
    l.grant(doc, l.w.ben, "edit").await;
    let e = entry(&l.w.preview(l.w.ben, &[]).await, "Rapport");
    assert_eq!((e["status"].clone(), e["reason"].clone()), (json!("left_out"), json!("no_share")));
    l.w.publish(l.w.ben).await;
    assert!(!l.is_online("Rapport").await);
    l.w.publish(l.w.ana).await;
    let key = l.w.key("Rapport").await;
    assert_eq!(l.html(&key).await, "<p>1</p>");

    // Droit perdu après coup par la personne qui a relié et publié : la version en ligne reste, rien de neuf ne sort.
    sqlx::query("UPDATE pages SET content = '<p>2</p>' WHERE id = $1").bind(doc).execute(&l.w.pool).await.unwrap();
    for lost in ["share", "edit", "member"] {
        match lost {
            "share" => l.share(false).await,
            "edit" => {
                l.share(true).await;
                l.grant(doc, l.w.ana, "read").await;
            }
            _ => {
                l.grant(doc, l.w.ana, "edit").await;
                l.leave(l.lab, l.w.ana).await;
            }
        }
        let e = entry(&l.w.preview(l.w.ana, &[]).await, "Rapport");
        assert_eq!((e["status"].clone(), e["reason"].clone()), (json!("kept"), json!(if lost == "edit" { "no_right" } else { "no_share" })), "{lost}");
        l.w.publish(l.w.ana).await;
        assert_eq!(l.html(&key).await, "<p>1</p>", "{lost}");
    }
    // Droits revenus : à jour.
    l.join(l.lab, l.w.ana, "member").await;
    l.w.publish(l.w.ana).await;
    assert_eq!(l.html(&key).await, "<p>2</p>");
    // Droit perdu entre l'aperçu et la publication : l'aperçu ne vaut plus.
    sqlx::query("UPDATE pages SET content = '<p>3</p>' WHERE id = $1").bind(doc).execute(&l.w.pool).await.unwrap();
    let p = l.w.preview(l.w.ana, &[]).await;
    l.share(false).await;
    assert_eq!(l.w.call(Some(l.w.ana), "POST", &l.w.url("/publish"), Some(json!({ "digest": p["digest"] }))).await.body["error"], "portal_changed");
    assert_eq!(l.html(&key).await, "<p>2</p>");
}

#[sqlx::test]
async fn sub_pages_from_elsewhere_follow_the_rights_of_each(pool: PgPool) {
    let l = Lab::new(pool).await;
    let root = l.page("Thèse", "<p>x</p>", None).await;
    let closed = l.page("Relecture", "<p>y</p>", Some(root)).await;
    l.page("Chapitre", "<p>z</p>", Some(root)).await;
    l.grant(closed, l.w.ana, "read").await;
    let node = l.w.link(l.w.ana, json!({ "kind": "page", "target_id": root })).await.body["id"].as_str().unwrap().to_string();
    let path = format!("/nodes/{node}");
    let patch = async |who: Uuid, body: Value| l.at(who, "PATCH", &path, Some(body)).await.status;
    // Ben range l'élément, mais n'en montre pas davantage.
    for what in ["with_subpages", "offer_sources", "runnable"] {
        assert_eq!(patch(l.w.ben, json!({ what: true })).await, 403, "{what}");
    }
    assert_eq!(patch(l.w.ben, json!({ "hidden": true })).await, 204);
    assert_eq!(patch(l.w.ana, json!({ "hidden": false, "with_subpages": true })).await, 204);
    let p = l.w.preview(l.w.ana, &[]).await;
    assert_eq!((entry(&p, "Chapitre")["status"].clone(), entry(&p, "Relecture")["reason"].clone(), entry(&p, "Chapitre")["workspace"]["name"].clone()), (json!("new"), json!("no_right"), json!("Labo")));
    l.w.publish(l.w.ana).await;
    assert!(l.is_online("Thèse").await && l.is_online("Chapitre").await && !l.is_online("Relecture").await);
}

#[sqlx::test]
async fn members_who_cannot_read_a_document_from_elsewhere_learn_nothing_of_it(pool: PgPool) {
    let l = Lab::new(pool).await;
    let doc = l.online().await;
    let key = l.w.key("Bilan secret").await;
    sqlx::query("UPDATE portals SET comments = TRUE WHERE page_id = $1").bind(l.w.portal).execute(&l.w.pool).await.unwrap();
    assert_eq!(l.w.call(None, "POST", &format!("/api/portals/{}/items/{key}/comments", l.w.code().await), Some(json!({ "body": "Merci" }))).await.status, 202);
    l.w.visit(None, &format!("/items/{key}")).await;
    let silent = |what: &str, r: &Res| {
        let raw = String::from_utf8_lossy(&r.raw).to_lowercase();
        assert!(r.status < 300, "{what}: {} {raw}", r.status);
        for word in ["secret", "labo", &doc.to_string(), &l.lab.to_string()] {
            assert!(!raw.contains(word), "{what} says « {word} »: {raw}");
        }
    };
    let get = |tail: &'static str| l.at(l.w.ben, "GET", tail, None);
    // Accueil sur ce document : son identifiant n'est pas dit non plus, et survit à un réglage fait par ben.
    let look = |home: &str, page: Value| json!({ "appearance": { "home": home, "home_page": page } });
    assert_eq!(l.at(l.w.ana, "PATCH", "", Some(look("page", json!(doc)))).await.status, 204);
    assert_eq!(l.at(l.w.ben, "PATCH", "", Some(look("page", json!(null)))).await.status, 204);
    assert_eq!(l.at(l.w.ana, "GET", "", None).await.body["appearance"]["home_page"], json!(doc));
    // En ligne, puis modifié, à la corbeille, retiré de la structure : jamais un mot.
    for step in ["online", "changed", "trashed", "unlinked"] {
        match step {
            "changed" => drop(sqlx::query("UPDATE pages SET title = 'Rapport secret 2' WHERE id = $1").bind(doc).execute(&l.w.pool).await.unwrap()),
            "trashed" => drop(sqlx::query("UPDATE pages_all SET deleted_at = NOW() WHERE id = $1").bind(doc).execute(&l.w.pool).await.unwrap()),
            "unlinked" => drop(sqlx::query("DELETE FROM portal_nodes WHERE target_id = $1").bind(doc).execute(&l.w.pool).await.unwrap()),
            _ => {}
        }
        for tail in ["", "/draft", "/draft/search?q=secret", "/draft/search?q=teneur", "/visits", "/messages", "/versions"] {
            silent(&format!("{step} {tail}"), &get(tail).await);
        }
        silent(&format!("{step} preview"), &l.w.call(Some(l.w.ben), "POST", &l.w.url("/preview"), Some(json!({}))).await);
        for tail in ["", "/check", "/files/x"] {
            let (method, body) = if tail == "/check" { ("POST", Some(json!({ "answers": {} }))) } else { ("GET", None) };
            assert_eq!(l.w.call(Some(l.w.ben), method, &l.w.url(&format!("/draft/items/{key}{tail}")), body).await.status, 404);
        }
        // Vic lit le portail sans le composer.
        silent(&format!("{step} reader"), &l.w.call(Some(l.w.vic), "GET", &l.w.url(""), None).await);
    }
    assert_eq!(get("/visits").await.body["top"][0]["unreadable"], true);
    // Ana, elle, voit tout, et d'où vient le document.
    sqlx::query("UPDATE pages_all SET deleted_at = NULL WHERE id = $1").bind(doc).execute(&l.w.pool).await.unwrap();
    l.w.link(l.w.ana, json!({ "kind": "page", "target_id": doc })).await;
    let nodes = l.w.call(Some(l.w.ana), "GET", &l.w.url(""), None).await.body["nodes"].clone();
    assert!(nodes.as_array().unwrap().iter().any(|n| n["source_title"] == "Rapport secret 2" && n["workspace"]["name"] == "Labo"), "{nodes}");
    assert!(l.w.call(Some(l.w.ana), "GET", &l.w.url("/draft/search?q=secret"), None).await.body[0]["title"].is_string());
}

#[sqlx::test]
async fn a_reader_who_publishes_keeps_the_real_title_online(pool: PgPool) {
    let l = Lab::new(pool).await;
    l.online().await;
    l.w.page("Suite", "<p>y</p>", Some(l.w.portal)).await;
    l.w.publish(l.w.ben).await;
    assert!(l.is_online("Bilan secret").await && l.is_online("Suite").await, "hidden from ben, unchanged for visitors");
}

#[sqlx::test]
async fn a_deleted_document_from_elsewhere_leaves_with_its_title(pool: PgPool) {
    let l = Lab::new(pool).await;
    let doc = l.online().await;
    sqlx::query("DELETE FROM pages_all WHERE id = $1").bind(doc).execute(&l.w.pool).await.unwrap();
    assert!(!l.is_online("Bilan secret").await, "nobody could withdraw it any more");
    for who in [l.w.ana, l.w.ben] {
        let r = l.w.call(Some(who), "GET", &l.w.url(""), None).await;
        assert!(!String::from_utf8_lossy(&r.raw).contains("secret"));
    }
    // Avec tout son espace aussi.
    let doc = l.page("Autre secret", "<p>x</p>", None).await;
    l.w.link(l.w.ana, json!({ "kind": "page", "target_id": doc })).await;
    l.w.publish(l.w.ana).await;
    assert!(l.is_online("Autre secret").await);
    sqlx::query("DELETE FROM workspaces WHERE id = $1").bind(l.lab).execute(&l.w.pool).await.unwrap();
    assert!(!l.is_online("Autre secret").await && l.is_online("Accueil").await);
    l.w.publish(l.w.ana).await;
}

#[sqlx::test]
async fn anyone_who_edits_the_document_sees_where_it_is_and_withdraws_it_at_once(pool: PgPool) {
    let l = Lab::new(pool).await;
    let doc = l.online().await;
    let path = format!("/portals/showing/page/{doc}");
    let showing = |who: Uuid| l.in_lab(who, &path);
    let key = l.w.key("Bilan secret").await;
    // Lea ne voit pas le portail : elle sait où, sans recevoir l'adresse secrète.
    let r = showing(l.lea).await;
    let s = &r.body[0];
    assert_eq!((s["title"].clone(), s["workspace"]["name"].clone(), s["online"].clone(), s["readable"].clone(), s["url"].clone()), (json!("L2 Info"), json!("Promo"), json!(true), json!(false), json!(null)));
    assert!(!String::from_utf8_lossy(&r.raw).contains(&l.w.code().await));
    assert!(showing(l.w.ana).await.body[0]["url"].is_string());
    // Administratrice du Labo : la liste, sans l'adresse. Un membre ne l'a pas.
    let links = |who: Uuid| l.in_lab(who, "/admin/public-links");
    let r = links(l.lea).await;
    let e = &r.body["shown_elsewhere"][0];
    assert_eq!((e["title"].clone(), e["portal_title"].clone(), e["workspace_name"].clone(), e["source_id"].clone()), (json!("Rapport secret"), json!("L2 Info"), json!("Promo"), json!(doc)));
    assert!(!String::from_utf8_lossy(&r.raw).contains(&l.w.code().await));
    assert_eq!(links(l.w.ana).await.status, 403);
    // L'espace du portail ne liste pas les documents d'ailleurs parmi les siens.
    assert_eq!(l.w.call(Some(l.w.ana), "GET", &format!("/api/workspaces/{}/admin/public-links", l.w.ws), None).await.body["shown_elsewhere"], json!([]));

    // Lecteur du Labo, extérieur, mauvais espace : ni voir, ni retirer.
    let rey = user(&l.w.pool, "rey").await;
    l.join(l.lab, rey, "viewer").await;
    for who in [rey, l.w.gus, l.w.vic] {
        assert_eq!(showing(who).await.status, 404);
        for via in [l.lab, l.w.ws] {
            assert_eq!(l.withdraw(who, via, "page", doc).await, 404);
        }
    }
    let third: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('Tiers') RETURNING id").fetch_one(&l.w.pool).await.unwrap();
    assert_eq!(l.withdraw(l.lea, third, "page", doc).await, 404);
    assert!(l.is_online("Bilan secret").await);
    // Une invitée qui peut modifier la page, sans partager ni voir le portail : aussitôt, de toutes les versions.
    l.grant(doc, rey, "edit").await;
    l.leave(l.lab, rey).await;
    l.w.publish(l.w.ana).await;
    assert_eq!(showing(rey).await.body[0]["title"], "L2 Info");
    let before = l.w.preview(l.w.ana, &[]).await;
    assert_eq!(l.withdraw(rey, l.lab, "page", doc).await, 204);
    assert!(!l.is_online("Bilan secret").await);
    assert_eq!(l.w.visit(None, &format!("/items/{key}")).await.status, 404);
    let left: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM portal_items WHERE source_id = $1) + (SELECT count(*) FROM portal_nodes WHERE target_id = $1)").bind(doc).fetch_one(&l.w.pool).await.unwrap();
    assert_eq!(left, 0);
    assert_eq!(l.w.call(Some(l.w.ana), "POST", &l.w.url("/publish"), Some(json!({ "digest": before["digest"] }))).await.body["error"], "portal_changed");
    assert_eq!(links(l.lea).await.body["shown_elsewhere"], json!([]));
}

#[sqlx::test]
async fn a_document_in_the_trash_can_still_be_withdrawn(pool: PgPool) {
    let l = Lab::new(pool).await;
    let doc = l.online().await;
    assert_eq!(l.w.call(Some(l.lea), "DELETE", &format!("/api/workspaces/{}/pages/{doc}", l.lab), None).await.status, 204);
    assert!(l.is_online("Bilan secret").await, "tidying does not break the site");
    let e = &l.w.call(Some(l.lea), "GET", &format!("/api/workspaces/{}/admin/public-links", l.lab), None).await.body["shown_elsewhere"][0];
    assert_eq!(e["source_id"], json!(doc), "its administrators still see it");
    assert_eq!(l.withdraw(l.w.vic, l.lab, "page", doc).await, 404);
    assert_eq!(l.withdraw(l.lea, l.lab, "page", doc).await, 204);
    assert!(!l.is_online("Bilan secret").await);
}

#[sqlx::test]
async fn putting_back_or_opening_wider_needs_the_rights_on_documents_from_elsewhere(pool: PgPool) {
    let l = Lab::new(pool).await;
    l.online().await;
    let post = |who: Uuid, tail: &'static str| l.at(who, "POST", tail, None);
    let access = |who: Uuid, body: Value| l.w.access(who, body);
    let options = |who: Uuid, body: Value| l.at(who, "PUT", "/options", Some(body));
    let refused = |r: Res| assert_eq!((r.status, r.body["error"].clone()), (409, json!("portal_foreign_rights")));
    // Restreindre et couper : toujours possible. Rouvrir, élargir : non.
    assert_eq!(access(l.w.ben, json!({ "mode": "accounts", "scope": "chosen", "users": [l.w.gus], "groups": [] })).await.status, 204);
    refused(access(l.w.ben, json!({ "mode": "link" })).await);
    refused(access(l.w.ben, json!({ "mode": "accounts", "scope": "instance" })).await);
    refused(access(l.w.ben, json!({ "mode": "accounts", "scope": "chosen", "users": [l.w.gus, l.w.vic] })).await);
    assert_eq!(access(l.w.ben, json!({ "mode": "accounts", "scope": "chosen", "users": [] })).await.status, 204);
    assert_eq!(access(l.w.ana, json!({ "mode": "link" })).await.status, 204);
    refused(options(l.w.ben, json!({ "indexed": true })).await);
    refused(options(l.w.ben, json!({ "copies": true })).await);
    assert_eq!(options(l.w.ben, json!({ "closes_at": "2099-01-01T00:00:00Z" })).await.status, 204);
    refused(options(l.w.ben, json!({ "closes_at": null })).await);
    assert_eq!(options(l.w.ana, json!({ "closes_at": null })).await.status, 204);
    assert_eq!(post(l.w.ben, "/cut").await.status, 204);
    refused(post(l.w.ben, "/resume").await);
    assert_eq!(l.w.visit(None, "").await.status, 404);
    // Publier de nouveau le portail coupé remet le reste en ligne, sans ce document.
    l.w.publish(l.w.ben).await;
    assert!(l.is_online("Accueil").await && !l.is_online("Bilan secret").await);
    // Et une version d'avant ne le ramène pas non plus.
    let versions = l.w.call(Some(l.w.ben), "GET", &l.w.url("/versions"), None).await.body;
    let first = versions.as_array().unwrap().last().unwrap()["id"].as_str().unwrap().to_string();
    let back = format!("/versions/{first}/restore");
    refused(l.at(l.w.ben, "POST", &back, None).await);
    assert!(!l.is_online("Bilan secret").await);
    assert_eq!(l.at(l.w.ana, "POST", &back, None).await.status, 204);
    assert!(l.is_online("Bilan secret").await);
    assert_eq!(post(l.w.ana, "/cut").await.status, 204);
    assert_eq!(post(l.w.ana, "/resume").await.status, 204);
}

#[sqlx::test]
async fn duplicating_a_portal_does_not_link_for_someone_without_the_rights(pool: PgPool) {
    let l = Lab::new(pool).await;
    let doc = l.online().await;
    let linked = async |who: Uuid| {
        let r = l.at(who, "POST", "/duplicate", Some(json!({}))).await;
        let id: Uuid = r.body["id"].as_str().unwrap().parse().unwrap();
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM portal_nodes WHERE portal_id = $1 AND target_id = $2 AND source_workspace = $3").bind(id).bind(doc).bind(l.lab).fetch_one(&l.w.pool).await.unwrap()
    };
    assert_eq!(linked(l.w.ben).await, 0);
    assert_eq!(linked(l.w.ana).await, 1);
}

#[sqlx::test]
async fn a_document_moved_to_a_third_space_must_be_linked_again(pool: PgPool) {
    let l = Lab::new(pool).await;
    let doc = l.online().await;
    let third: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('Tiers') RETURNING id").fetch_one(&l.w.pool).await.unwrap();
    l.join(third, l.w.ana, "owner").await;
    sqlx::query("UPDATE pages_all SET workspace_id = $2, content = '<p>neuf</p>' WHERE id = $1").bind(doc).bind(third).execute(&l.w.pool).await.unwrap();
    let e = entry(&l.w.preview(l.w.ana, &[]).await, "Bilan secret");
    assert_eq!((e["status"].clone(), e["reason"].clone()), (json!("kept"), json!("moved")));
    // Ses nouvelles administratrices le voient en ligne, et le retirent.
    assert_eq!(l.w.call(Some(l.w.ana), "GET", &format!("/api/workspaces/{third}/admin/public-links"), None).await.body["shown_elsewhere"][0]["source_id"], json!(doc));
    assert_eq!(l.withdraw(l.lea, l.lab, "page", doc).await, 404, "the former space has no say any more");
    assert_eq!(l.withdraw(l.w.ana, third, "page", doc).await, 204);
}

#[sqlx::test]
async fn realtime_events_say_nothing_of_the_document_nor_of_the_portal(pool: PgPool) {
    let l = Lab::new(pool).await;
    let (mut lab, mut promo) = (l.w.hub.room(l.lab).await.subscribe(), l.w.hub.room(l.w.ws).await.subscribe());
    let doc = l.online().await;
    l.withdraw(l.lea, l.lab, "page", doc).await;
    let seen = |rx: &mut tokio::sync::broadcast::Receiver<crate::hub::Envelope>| std::iter::from_fn(|| rx.try_recv().ok()).map(|e| e.payload.to_string()).filter(|e| e.contains("PORTAL_")).collect::<Vec<_>>();
    let (lab, promo) = (seen(&mut lab), seen(&mut promo));
    assert!(lab.len() >= 2 && lab.iter().all(|e| serde_json::from_str::<Value>(e).unwrap() == json!({ "type": "PORTAL_SHOWING_UPDATED" })), "{lab:?}");
    assert!(!promo.is_empty() && promo.iter().all(|e| serde_json::from_str::<Value>(e).unwrap() == json!({ "type": "PORTAL_UPDATED", "page_id": l.w.portal })), "{promo:?}");
}

#[sqlx::test]
async fn a_token_limited_to_some_spaces_does_not_reach_documents_from_elsewhere(pool: PgPool) {
    let l = Lab::new(pool).await;
    let doc = l.page("Rapport", "<p>x</p>", None).await;
    let token = async |spaces: Vec<Uuid>| {
        let raw = format!("looty_{}", Uuid::new_v4().simple());
        sqlx::query("INSERT INTO api_tokens (user_id, name, token_hash, scope, access, workspace_ids) VALUES ($1, 't', $2, 'api', 'write', $3)").bind(l.w.ana).bind(crate::access::hash_token(&raw)).bind(spaces).execute(&l.w.pool).await.unwrap();
        raw
    };
    let (narrow, wide) = (token(vec![l.w.ws]).await, token(vec![l.w.ws, l.lab]).await);
    let call = |raw: &str, method: &str, tail: &str, body: Value| {
        let req = Request::builder().method(method).uri(l.w.url(tail)).header("authorization", format!("Bearer {raw}")).header("content-type", "application/json");
        l.w.send(None, req, if method == "GET" { Body::empty() } else { Body::from(body.to_string()) })
    };
    assert_eq!(call(&narrow, "GET", "/sources", json!(null)).await.body, json!([]));
    assert_eq!(call(&narrow, "POST", "/nodes", json!({ "kind": "page", "target_id": doc })).await.status, 403);
    assert_eq!(call(&wide, "POST", "/nodes", json!({ "kind": "page", "target_id": doc })).await.status, 201);
    for (method, tail) in [("GET", ""), ("POST", "/preview"), ("GET", "/draft"), ("POST", "/publish")] {
        let r = call(&narrow, method, tail, json!({ "digest": "" })).await;
        assert_eq!((r.status, r.body["error"].clone()), (403, json!("token_workspace_scope")), "{tail}");
    }
    assert_eq!(call(&wide, "GET", "", json!(null)).await.status, 200);
}
