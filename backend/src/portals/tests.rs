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

use crate::access::SESSION_USER_KEY;

pub(super) struct Res {
    pub status: u16,
    pub body: Value,
    pub raw: Vec<u8>,
    pub headers: axum::http::HeaderMap,
}

pub(super) struct World {
    app: axum::Router,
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
        let app = crate::app(crate::state::AppState::new(pool.clone(), "http://localhost".into()));
        let (ana, ben, vic, gus, root) = (user(&pool, "ana").await, user(&pool, "ben").await, user(&pool, "vic").await, user(&pool, "gus").await, user(&pool, "root").await);
        sqlx::query("UPDATE users SET is_super_admin = TRUE WHERE id = $1").bind(root).execute(&pool).await.unwrap();
        let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('Promo') RETURNING id").fetch_one(&pool).await.unwrap();
        for (u, role) in [(ana, "owner"), (ben, "member"), (vic, "viewer")] {
            sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, $3)").bind(ws).bind(u.to_string()).bind(role).execute(&pool).await.unwrap();
        }
        let mut w = World { app, store, pool, ws, ana, ben, vic, gus, root, portal: Uuid::nil() };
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
