//! Le serveur MCP vu de l'extérieur : requêtes HTTP complètes, un test par refus de l'ADR 0027.

use super::*;
use axum::body::Body;
use axum::http::Request as HttpRequest;
use serde_json::{json, Value};
use sqlx::PgPool;
use time::OffsetDateTime;
use tower::ServiceExt;
use tower_sessions::session::{Id, Record};
use tower_sessions::SessionStore;

struct World {
    app: axum::Router,
    pool: PgPool,
    /// Ana, propriétaire des espaces.
    ana: Uuid,
    /// Ben, membre de `ws`.
    ben: Uuid,
    ws: Uuid,
    other: Uuid,
    board: Uuid,
    todo: Uuid,
    done: Uuid,
}

async fn user(pool: &PgPool, name: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO users (email, name) VALUES ($1, $2) RETURNING id").bind(format!("{}@example.org", name.to_lowercase())).bind(name).fetch_one(pool).await.unwrap()
}

async fn join(pool: &PgPool, ws: Uuid, user: Uuid, role: &str) {
    sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, $3)").bind(ws).bind(user.to_string()).bind(role).execute(pool).await.unwrap();
}

async fn space(pool: &PgPool, name: &str, owner: Uuid) -> Uuid {
    let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ($1) RETURNING id").bind(name).fetch_one(pool).await.unwrap();
    join(pool, ws, owner, "owner").await;
    ws
}

/// Tableau avec « À faire » et « Terminé » (colonne qui termine les tâches).
async fn board(pool: &PgPool, ws: Uuid, name: &str, private_to: Option<Uuid>) -> (Uuid, Uuid, Uuid) {
    let b: Uuid = sqlx::query_scalar("INSERT INTO boards (workspace_id, name, private_to) VALUES ($1, $2, $3) RETURNING id").bind(ws).bind(name).bind(private_to).fetch_one(pool).await.unwrap();
    let mut cols = Vec::new();
    for (i, c) in ["À faire", "Terminé"].iter().enumerate() {
        cols.push(sqlx::query_scalar::<_, Uuid>("INSERT INTO board_columns (board_id, name, position) VALUES ($1, $2, $3) RETURNING id").bind(b).bind(c).bind(i as f64 + 1.0).fetch_one(pool).await.unwrap());
    }
    sqlx::query("UPDATE boards SET automations = $2 WHERE id = $1").bind(b).bind(json!({ "on_complete_move_to": cols[1], "auto_validate_on_move": true })).execute(pool).await.unwrap();
    (b, cols[0], cols[1])
}

async fn task(pool: &PgPool, column: Uuid, title: &str, private_to: Option<Uuid>) -> Uuid {
    sqlx::query_scalar("INSERT INTO tasks_all (column_id, title, position, private_to) VALUES ($1, $2, 1, $3) RETURNING id").bind(column).bind(title).bind(private_to).fetch_one(pool).await.unwrap()
}

async fn page(pool: &PgPool, ws: Uuid, author: Uuid, title: &str, md: &str, private_to: Option<Uuid>) -> Uuid {
    let (state, html) = crate::ai_tools::markdown_to_state(md.to_string()).await.unwrap();
    sqlx::query_scalar("INSERT INTO pages_all (workspace_id, title, created_by, yjs_state, content, private_to) VALUES ($1, $2, $3, $4, $5, $6) RETURNING id")
        .bind(ws)
        .bind(title)
        .bind(author)
        .bind(state)
        .bind(html)
        .bind(private_to)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn token(pool: &PgPool, user: Uuid, name: &str, scope: &str, spaces: &[Uuid], personal: bool) -> String {
    let raw = format!("looty_{}", Uuid::new_v4().simple());
    sqlx::query("INSERT INTO api_tokens (user_id, name, token_hash, scope, access, workspace_ids, include_personal) VALUES ($1, $2, $3, $4, $5, $6, $7)")
        .bind(user)
        .bind(name)
        .bind(hash_token(&raw))
        .bind(scope)
        .bind(if scope == "mcp" { "read" } else { "write" })
        .bind(if spaces.is_empty() { None } else { Some(spaces.to_vec()) })
        .bind(personal)
        .execute(pool)
        .await
        .unwrap();
    raw
}

fn with_state(state: AppState) -> axum::Router {
    crate::app(state)
}

async fn world(pool: &PgPool) -> World {
    crate::session_store::PgSessionStore::new(pool.clone()).migrate().await.unwrap();
    let (ana, ben) = (user(pool, "Ana").await, user(pool, "Ben").await);
    let (ws, other) = (space(pool, "Équipe", ana).await, space(pool, "Autre", ana).await);
    join(pool, ws, ben, "member").await;
    let (board, todo, done) = board(pool, ws, "Projet", None).await;
    World { app: with_state(AppState::new(pool.clone(), "http://localhost:3000".into())), pool: pool.clone(), ana, ben, ws, other, board, todo, done }
}

impl World {
    async fn send(&self, req: HttpRequest<Body>) -> (u16, Value) {
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status().as_u16();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    /// Requête d'un client MCP d'avant 2026-07-28, sans session.
    async fn rpc(&self, headers: &[(&str, &str)], method: &str, params: Value) -> (u16, Value) {
        let mut req = HttpRequest::builder().method("POST").uri("/api/mcp").header("host", "localhost:3000").header("content-type", "application/json").header("accept", "application/json, text/event-stream").header("mcp-protocol-version", "2025-06-18");
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        self.send(req.body(Body::from(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string())).unwrap()).await
    }

    /// Appelle un outil : `Ok` ou `Err` selon `isError`, avec le texte rendu au modèle.
    async fn tool(&self, token: &str, name: &str, args: Value) -> Result<String, String> {
        let (status, body) = self.rpc(&[("authorization", &format!("Bearer {token}"))], "tools/call", json!({ "name": name, "arguments": args })).await;
        assert_eq!(status, 200, "{name}: {body}");
        let text = body["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{name}: {body}")).to_string();
        if body["result"]["isError"] == true { Err(text) } else { Ok(text) }
    }

    async fn json(&self, token: &str, name: &str, args: Value) -> Value {
        let text = self.tool(token, name, args).await.unwrap_or_else(|e| panic!("{name}: {e}"));
        serde_json::from_str(&text).unwrap()
    }

    /// Requête d'un navigateur où `user` est connecté.
    async fn browser(&self, user: Uuid, method: &str, path: &str, body: Value) -> (u16, Value) {
        let data = std::collections::HashMap::from([(crate::access::SESSION_USER_KEY.to_string(), json!(user))]);
        let mut record = Record { id: Id::default(), data, expiry_date: OffsetDateTime::now_utc() + time::Duration::days(1) };
        crate::session_store::PgSessionStore::new(self.pool.clone()).create(&mut record).await.unwrap();
        let req = HttpRequest::builder().method(method).uri(path).header("content-type", "application/json").header("cookie", format!("looty_session={}", record.id));
        self.send(req.body(if body.is_null() { Body::empty() } else { Body::from(body.to_string()) }).unwrap()).await
    }

    async fn api(&self, token: &str, method: &str, path: &str, body: Value) -> (u16, Value) {
        let req = HttpRequest::builder().method(method).uri(path).header("content-type", "application/json").header("authorization", format!("Bearer {token}"));
        self.send(req.body(Body::from(body.to_string())).unwrap()).await
    }

    /// Demande un accord d'écriture puis l'accepte dans le navigateur ; renvoie son identifiant.
    async fn agree(&self, user: Uuid, token: &str, ws: Uuid, minutes: i32) -> String {
        let refusal = self.tool(token, "create_event", json!({ "workspace_id": ws, "title": "x", "start": "2027-01-01", "end": "2027-01-01" })).await.unwrap_err();
        let id = link(&refusal, "write");
        let (status, body) = self.browser(user, "POST", &format!("/api/mcp/agreements/{id}/accept"), json!({ "minutes": minutes })).await;
        assert_eq!((status, body["status"].as_str()), (200, Some("active")), "{body}");
        id
    }

    async fn count(&self, table: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}"))).fetch_one(&self.pool).await.unwrap()
    }

    async fn markdown(&self, page: Uuid) -> String {
        crate::ai_tools::page_markdown(&self.pool, page).await.unwrap().1
    }
}

/// Identifiant du lien donné au modèle.
fn link(text: &str, kind: &str) -> String {
    let start = format!("http://localhost:3000/agreement/{kind}/");
    let at = text.find(&start).unwrap_or_else(|| panic!("no {kind} link: {text}")) + start.len();
    text[at..at + 36].to_string()
}

const NOT_FOUND: &str = "Not found: it does not exist, or this token has no access to it.";

#[sqlx::test]
async fn a_client_connects_lists_the_tools_and_calls_them(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let auth = format!("Bearer {t}");
    // Client d'une version à poignée de main.
    let (status, init) = w.rpc(&[("authorization", &auth)], "initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } })).await;
    assert_eq!(status, 200, "{init}");
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "looty");
    assert!(init["result"]["instructions"].as_str().unwrap().contains("agreement"));
    let (_, list) = w.rpc(&[("authorization", &auth)], "tools/list", json!({})).await;
    let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names.len(), tools::TOOLS.len(), "{names:?}");
    assert!(names.contains(&"append_to_page"));
    // Client de la version sans session : chaque requête porte sa version.
    let meta = json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" }, "io.modelcontextprotocol/clientCapabilities": {} });
    let modern = |method: &'static str, name: Option<&'static str>, params: Value| {
        let mut req = HttpRequest::builder().method("POST").uri("/api/mcp").header("host", "localhost:3000").header("content-type", "application/json").header("accept", "application/json, text/event-stream");
        req = req.header("mcp-protocol-version", "2026-07-28").header("mcp-method", method).header("authorization", &auth);
        if let Some(n) = name {
            req = req.header("mcp-name", n);
        }
        req.body(Body::from(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string())).unwrap()
    };
    let (status, found) = w.send(modern("server/discover", None, json!({ "_meta": meta }))).await;
    assert_eq!(status, 200, "{found}");
    assert!(found["result"]["supportedVersions"].as_array().unwrap().contains(&json!("2026-07-28")), "{found}");
    let (status, called) = w.send(modern("tools/call", Some("list_workspaces"), json!({ "name": "list_workspaces", "arguments": {}, "_meta": meta }))).await;
    assert_eq!(status, 200, "{called}");
    assert!(called["result"]["content"][0]["text"].as_str().unwrap().contains("Équipe"));
    // Derrière le relais de l'interface, `Accept` n'arrive pas jusqu'ici.
    let bare = HttpRequest::builder().method("POST").uri("/api/mcp").header("host", "looty").header("content-type", "application/json").header("authorization", &auth);
    let (status, _) = w.send(bare.body(Body::from(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} }).to_string())).unwrap()).await;
    assert_eq!(status, 200);
    let used: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar("SELECT last_used_at FROM api_tokens WHERE name = 'Claude'").fetch_one(&pool).await.unwrap();
    assert!(used.is_some());
}

#[sqlx::test]
async fn only_a_live_mcp_token_opens_the_server_and_it_opens_nothing_else(pool: PgPool) {
    let w = world(&pool).await;
    let ask = |auth: Option<String>| {
        let w = &w;
        async move {
            let headers: Vec<(&str, &str)> = auth.iter().map(|a| ("authorization", a.as_str())).collect();
            w.rpc(&headers, "tools/list", json!({})).await.0
        }
    };
    let good = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    assert_eq!(ask(Some(format!("Bearer {good}"))).await, 200);
    assert_eq!(ask(None).await, 401, "no token");
    assert_eq!(ask(Some("Bearer looty_unknown".into())).await, 401, "unknown token");
    assert_eq!(ask(Some(format!("Basic {good}"))).await, 401, "not a bearer token");
    for scope in ["api", "caldav", "ics"] {
        let t = token(&pool, w.ana, scope, scope, &[], false).await;
        assert_eq!(ask(Some(format!("Bearer {t}"))).await, 401, "{scope}");
    }
    // Lecture seule ou limité à des espaces : même réponse, pas celle du filtre des jetons d'API.
    let narrow = token(&pool, w.ana, "narrow", "api", &[w.ws], false).await;
    sqlx::query("UPDATE api_tokens SET access = 'read' WHERE name = 'narrow'").execute(&pool).await.unwrap();
    assert_eq!(ask(Some(format!("Bearer {narrow}"))).await, 401);
    // Le jeton MCP est refusé partout ailleurs.
    for (method, path) in [
        ("GET", "/api/workspaces".to_string()),
        ("GET", "/api/auth/me".into()),
        ("GET", format!("/api/workspaces/{}/boards", w.ws)),
        ("POST", format!("/api/workspaces/{}/pages", w.ws)),
        ("GET", "/api/user/tokens".into()),
        ("GET", "/api/ai/conversations".into()),
        ("GET", "/api/mcp/agreements".into()),
    ] {
        let (status, body) = w.api(&good, method, &path, json!({})).await;
        assert!(status == 401 || status == 403 || body["authenticated"] == false, "{method} {path}: {status} {body}");
    }
    // Expiré, puis révoqué, puis compte suspendu.
    sqlx::query("UPDATE api_tokens SET expires_at = NOW() - interval '1 minute' WHERE name = 'Claude'").execute(&pool).await.unwrap();
    assert_eq!(ask(Some(format!("Bearer {good}"))).await, 401, "expired");
    sqlx::query("DELETE FROM api_tokens WHERE name = 'Claude'").execute(&pool).await.unwrap();
    assert_eq!(ask(Some(format!("Bearer {good}"))).await, 401, "revoked");
    let bens = token(&pool, w.ben, "Ben's", "mcp", &[w.ws], false).await;
    sqlx::query("UPDATE users SET is_suspended = true WHERE id = $1").bind(w.ben).execute(&pool).await.unwrap();
    assert_eq!(ask(Some(format!("Bearer {bens}"))).await, 401, "suspended");
}

#[sqlx::test]
async fn a_foreign_origin_the_switch_and_the_demo_refuse_every_call(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let auth = format!("Bearer {t}");
    let (status, body) = w.rpc(&[("authorization", &auth), ("origin", "https://evil.example")], "tools/list", json!({})).await;
    assert_eq!((status, body["error"].as_str()), (403, Some("invalid_origin")));
    assert_eq!(w.rpc(&[("origin", "https://evil.example")], "tools/list", json!({})).await.0, 403, "even without a token");
    assert_eq!(w.rpc(&[("authorization", &auth), ("origin", "http://localhost:3000")], "tools/list", json!({})).await.0, 200);
    // Interrupteur d'administration : tout est coupé, le jeton reste et remarche ensuite.
    let agreement = w.tool(&t, "create_event", json!({ "workspace_id": w.ws, "title": "x", "start": "2027-01-01", "end": "2027-01-01" })).await.unwrap_err();
    let switch = |on: bool| sqlx::query("INSERT INTO global_settings (id, app_name, mcp_enabled) VALUES (1, 'Looty', $1) ON CONFLICT (id) DO UPDATE SET mcp_enabled = $1").bind(on).execute(&pool);
    switch(false).await.unwrap();
    for method in ["initialize", "tools/list", "tools/call"] {
        let (status, body) = w.rpc(&[("authorization", &auth)], method, json!({ "name": "list_workspaces" })).await;
        assert_eq!((status, body["error"].as_str()), (403, Some("mcp_disabled")), "{method}");
    }
    let (status, body) = w.browser(w.ana, "POST", &format!("/api/mcp/agreements/{}/accept", link(&agreement, "write")), json!({})).await;
    assert_eq!((status, body["error"].as_str()), (409, Some("mcp_disabled")));
    switch(true).await.unwrap();
    assert_eq!(w.rpc(&[("authorization", &auth)], "tools/list", json!({})).await.0, 200);
    // Démo : appels, accords et création de jeton refusés par le serveur.
    let mut state = AppState::new(pool.clone(), "http://localhost:3000".into());
    state.demo = true;
    let demo = World { app: with_state(state), ..world_parts(&w) };
    let (status, body) = demo.rpc(&[("authorization", &auth)], "tools/list", json!({})).await;
    assert_eq!((status, body["error"].as_str()), (403, Some("demo_unavailable")));
    let (status, body) = demo.browser(w.ana, "GET", "/api/mcp/agreements", Value::Null).await;
    assert_eq!((status, body["error"].as_str()), (403, Some("demo_unavailable")));
    let (status, body) = demo.browser(w.ana, "POST", "/api/user/tokens", json!({ "name": "Claude", "scope": "mcp", "workspace_ids": [w.ws] })).await;
    assert_eq!((status, body["error"].as_str()), (403, Some("demo_unavailable")));
}

fn world_parts(w: &World) -> World {
    World { app: w.app.clone(), pool: w.pool.clone(), ..*w }
}

#[sqlx::test]
async fn an_mcp_token_names_its_workspaces_and_only_reads(pool: PgPool) {
    let w = world(&pool).await;
    let create = |body: Value| w.browser(w.ana, "POST", "/api/user/tokens", body);
    let (status, body) = create(json!({ "name": "Claude", "scope": "mcp" })).await;
    assert_eq!((status, body["error"].as_str()), (400, Some("invalid_workspaces")), "at least one workspace");
    assert_eq!(create(json!({ "name": "Claude", "scope": "mcp", "workspace_ids": [] })).await.0, 400);
    let foreign = space(&pool, "Ailleurs", w.ben).await;
    assert_eq!(create(json!({ "name": "Claude", "scope": "mcp", "workspace_ids": [foreign] })).await.0, 404, "not a member");
    assert_eq!(create(json!({ "name": "Claude", "scope": "mcp", "workspace_ids": [w.ws], "access": "write" })).await.0, 400, "no permanent write access");
    assert_eq!(create(json!({ "name": "x", "workspace_ids": [w.ws], "include_personal": true })).await.0, 400, "only an MCP token has this box");
    let (status, made) = create(json!({ "name": "Claude", "scope": "mcp", "workspace_ids": [w.ws], "expires_in_days": 90 })).await;
    assert_eq!(status, 200, "{made}");
    let (_, list) = w.browser(w.ana, "GET", "/api/user/tokens", Value::Null).await;
    assert_eq!((list[0]["scope"].as_str(), list[0]["access"].as_str(), list[0]["include_personal"].as_bool()), (Some("mcp"), Some("read"), Some(false)));
    assert!(list[0]["expires_at"].is_string());
    // Un espace rejoint plus tard n'est pas compris.
    space(&pool, "Plus tard", w.ana).await;
    let seen = w.json(made["token"].as_str().unwrap(), "list_workspaces", json!({})).await;
    let names: Vec<&str> = seen["workspaces"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Équipe"]);
}

#[sqlx::test]
async fn nothing_outside_the_tokens_workspaces_is_read_or_changed(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let (other_board, other_todo, _) = board(&pool, w.other, "Secret board", None).await;
    let other_task = task(&pool, other_todo, "Secret task", None).await;
    let other_page = page(&pool, w.other, w.ana, "Secret page", "secret", None).await;
    let project: Uuid = sqlx::query_scalar("INSERT INTO projects (workspace_id, kind, name, slug, created_by) VALUES ($1, 'latex', 'Secret project', 'secret', $2) RETURNING id").bind(w.other).bind(w.ana).fetch_one(&pool).await.unwrap();
    let full = token(&pool, w.ana, "Wide", "mcp", &[w.ws, w.other], false).await;
    w.agree(w.ana, &full, w.other, 60).await;
    let event = w.json(&full, "create_event", json!({ "workspace_id": w.other, "title": "Secret event", "start": "2027-01-04T09:00:00Z", "end": "2027-01-04T10:00:00Z" })).await["event_id"].clone();
    let mine = task(&pool, w.todo, "Visible", None).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    // Même avec un accord en cours, un identifiant deviné ne dit rien.
    for (name, args) in [
        ("list_pages", json!({ "workspace_id": w.other })),
        ("list_boards", json!({ "workspace_id": w.other })),
        ("list_events", json!({ "workspace_id": w.other })),
        ("list_projects", json!({ "workspace_id": w.other })),
        ("search", json!({ "query": "secret", "workspace_id": w.other })),
        ("read_page", json!({ "page_id": other_page })),
        ("read_board", json!({ "board_id": other_board })),
        ("read_task", json!({ "task_id": other_task })),
        ("read_event", json!({ "event_id": event })),
        ("read_project", json!({ "project_id": project })),
        ("create_page", json!({ "workspace_id": w.other, "title": "x", "markdown": "x" })),
        ("create_page", json!({ "workspace_id": w.ws, "title": "x", "markdown": "x", "parent_page_id": other_page })),
        ("append_to_page", json!({ "page_id": other_page, "markdown": "x" })),
        ("create_task", json!({ "column_id": other_todo, "title": "x" })),
        ("update_task", json!({ "task_id": other_task, "title": "x" })),
        ("move_task", json!({ "task_id": other_task, "column_id": w.done })),
        ("move_task", json!({ "task_id": mine, "column_id": other_todo })),
        ("create_event", json!({ "workspace_id": w.other, "title": "x", "start": "2027-01-01", "end": "2027-01-01" })),
        ("read_page", json!({ "page_id": Uuid::new_v4() })),
    ] {
        assert_eq!(w.tool(&t, name, args.clone()).await.unwrap_err(), NOT_FOUND, "{name} {args}");
    }
    assert_eq!(w.json(&t, "search", json!({ "query": "secret" })).await["results"], json!([]));
    assert!(w.json(&full, "search", json!({ "query": "secret" })).await["results"].as_array().unwrap().len() >= 4);
    // Un appel ne mélange pas deux espaces, même permis tous les deux.
    let e = w.tool(&full, "move_task", json!({ "task_id": mine, "column_id": other_todo })).await.unwrap_err();
    assert!(e.contains("same workspace"), "{e}");
    // La personne quitte l'espace : le jeton ne donne plus rien.
    sqlx::query("DELETE FROM workspace_members WHERE workspace_id = $1 AND user_id = $2").bind(w.ws).bind(w.ana.to_string()).execute(&pool).await.unwrap();
    assert_eq!(w.json(&t, "list_workspaces", json!({})).await["workspaces"], json!([]));
    assert_eq!(w.tool(&t, "read_task", json!({ "task_id": mine })).await.unwrap_err(), NOT_FOUND);
    assert_eq!(w.tool(&t, "create_task", json!({ "column_id": w.todo, "title": "x" })).await.unwrap_err(), NOT_FOUND);
}

#[sqlx::test]
async fn personal_items_stay_out_unless_the_box_was_ticked(pool: PgPool) {
    let w = world(&pool).await;
    let shy = token(&pool, w.ana, "Shy", "mcp", &[w.ws], false).await;
    let open = token(&pool, w.ana, "Open", "mcp", &[w.ws], true).await;
    let (pb, pcol, _) = board(&pool, w.ws, "Perso board", Some(w.ana)).await;
    let in_board = task(&pool, pcol, "Perso dedans", Some(w.ana)).await;
    let alone = task(&pool, w.todo, "Perso seule", Some(w.ana)).await;
    let parent = task(&pool, w.todo, "Commune", None).await;
    sqlx::query("UPDATE tasks_all SET parent_id = $2 WHERE id = $1").bind(alone).bind(parent).execute(&pool).await.unwrap();
    let doc = page(&pool, w.ws, w.ana, "Perso page", "perso", Some(w.ana)).await;
    let project: Uuid = sqlx::query_scalar("INSERT INTO projects (workspace_id, kind, name, slug, created_by, private_to) VALUES ($1, 'latex', 'Perso project', 'perso', $2, $2) RETURNING id").bind(w.ws).bind(w.ana).fetch_one(&pool).await.unwrap();
    // Projet d'une page devenue personnelle en changeant de place : marquée sur la page seulement.
    let moved: Uuid = sqlx::query_scalar("INSERT INTO projects (workspace_id, kind, name, slug, created_by) VALUES ($1, 'latex', 'Perso déplacé', 'perso-2', $2) RETURNING id").bind(w.ws).bind(w.ana).fetch_one(&pool).await.unwrap();
    sqlx::query("UPDATE pages_all SET project_id = $2 WHERE id = $1").bind(doc).bind(moved).execute(&pool).await.unwrap();
    let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:p@looty\r\nSUMMARY:Perso event\r\nDTSTART:20270104T090000Z\r\nDTEND:20270104T100000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let event: Uuid = sqlx::query_scalar(
        "INSERT INTO workspace_events (workspace_id, uid, ics, summary, starts_at, series_end, created_by, calendar_id)
         VALUES ($1, 'p@looty', $2, 'Perso event', '2027-01-04T09:00:00Z', '2027-01-04T10:00:00Z', $3, (SELECT id FROM looty_calendars WHERE board_id = $4)) RETURNING id",
    )
    .bind(w.ws)
    .bind(ics)
    .bind(w.ana)
    .bind(pb)
    .fetch_one(&pool)
    .await
    .unwrap();
    // Éléments personnels de Ben : invisibles des deux jetons d'Ana.
    let bens = page(&pool, w.ws, w.ben, "Perso de Ben", "perso", Some(w.ben)).await;
    let bens_task = task(&pool, w.todo, "Perso de Ben", Some(w.ben)).await;

    let reads = [
        ("read_page", json!({ "page_id": doc })),
        ("read_board", json!({ "board_id": pb })),
        ("read_task", json!({ "task_id": in_board })),
        ("read_task", json!({ "task_id": alone })),
        ("read_event", json!({ "event_id": event })),
        ("read_project", json!({ "project_id": project })),
        ("read_project", json!({ "project_id": moved })),
    ];
    for (name, args) in &reads {
        assert_eq!(w.tool(&shy, name, args.clone()).await.unwrap_err(), NOT_FOUND, "{name}");
        assert!(w.tool(&open, name, args.clone()).await.is_ok(), "{name}");
    }
    let lists = [
        ("list_pages", json!({ "workspace_id": w.ws })),
        ("list_boards", json!({ "workspace_id": w.ws })),
        ("list_projects", json!({ "workspace_id": w.ws })),
        ("list_events", json!({ "workspace_id": w.ws, "from": "2027-01-01", "to": "2027-01-31" })),
        ("read_board", json!({ "board_id": w.board })),
        ("read_task", json!({ "task_id": parent })),
        ("search", json!({ "query": "perso" })),
    ];
    for (name, args) in &lists {
        let (hidden, shown) = (w.tool(&shy, name, args.clone()).await.unwrap(), w.tool(&open, name, args.clone()).await.unwrap());
        assert!(!hidden.contains("Perso"), "{name}: {hidden}");
        assert!(shown.contains("Perso") && !shown.contains("Ben"), "{name}: {shown}");
    }
    let kinds: std::collections::HashSet<String> = w.json(&open, "search", json!({ "query": "perso" })).await["results"].as_array().unwrap().iter().map(|r| r["kind"].as_str().unwrap().to_string()).collect();
    assert_eq!(kinds.len(), 5, "{kinds:?}");
    for t in [&shy, &open] {
        assert_eq!(w.tool(t, "read_page", json!({ "page_id": bens })).await.unwrap_err(), NOT_FOUND);
        assert_eq!(w.tool(t, "read_task", json!({ "task_id": bens_task })).await.unwrap_err(), NOT_FOUND);
    }
    // Écrire dedans non plus, même pendant un accord.
    w.agree(w.ana, &shy, w.ws, 60).await;
    for (name, args) in [("append_to_page", json!({ "page_id": doc, "markdown": "x" })), ("create_task", json!({ "column_id": pcol, "title": "x" })), ("update_task", json!({ "task_id": alone, "title": "x" }))] {
        assert_eq!(w.tool(&shy, name, args).await.unwrap_err(), NOT_FOUND, "{name}");
    }
    // L'espace perso, choisi à la création, se lit en entier sans la case.
    let own = crate::personal::personal_space(&pool, w.ana).await.unwrap();
    let note = page(&pool, own, w.ana, "Journal", "cher journal", None).await;
    let marked = page(&pool, own, w.ana, "Marquée", "x", Some(w.ana)).await;
    assert_eq!(w.tool(&shy, "read_page", json!({ "page_id": note })).await.unwrap_err(), NOT_FOUND, "not chosen");
    let with_own = token(&pool, w.ana, "Own", "mcp", &[own], false).await;
    for p in [note, marked] {
        assert!(w.tool(&with_own, "read_page", json!({ "page_id": p })).await.is_ok());
    }
}

/// Portail avec une page propre, et l'élément qui la porte.
async fn portal(w: &World, author: Uuid, title: &str, private_to: Option<Uuid>) -> (Uuid, Uuid) {
    let p = page(&w.pool, w.ws, author, title, "", private_to).await;
    sqlx::query("UPDATE pages_all SET default_view = 'portal' WHERE id = $1").bind(p).execute(&w.pool).await.unwrap();
    crate::portals::insert(&w.pool, p).await.unwrap();
    let own = page(&w.pool, w.ws, author, "Accueil", "Bienvenue", private_to).await;
    sqlx::query("UPDATE pages_all SET parent_id = $2 WHERE id = $1").bind(own).bind(p).execute(&w.pool).await.unwrap();
    let item = sqlx::query_scalar("INSERT INTO portal_nodes (portal_id, kind, target_id, position) VALUES ($1, 'page', $2, 65536) RETURNING id").bind(p).bind(own).fetch_one(&w.pool).await.unwrap();
    (p, item)
}

/// Page qui porte un projet, avec un fichier : (page, projet).
async fn project(w: &World, kind: &str, private_to: Option<Uuid>) -> (Uuid, Uuid) {
    let p = page(&w.pool, w.ws, w.ana, "Projet", "", private_to).await;
    let id: Uuid = sqlx::query_scalar("INSERT INTO projects (workspace_id, kind, name, created_by) VALUES ($1, $2, 'Projet', $3) RETURNING id").bind(w.ws).bind(kind).bind(w.ana).fetch_one(&w.pool).await.unwrap();
    sqlx::query("UPDATE pages_all SET project_id = $2 WHERE id = $1").bind(p).bind(id).execute(&w.pool).await.unwrap();
    sqlx::query("INSERT INTO project_files (project_id, path, content) VALUES ($1, 'notes.txt', 'avant')").bind(id).execute(&w.pool).await.unwrap();
    (p, id)
}

/// Un appel valable de chaque outil d'écriture.
async fn writes(w: &World) -> Vec<(&'static str, Value)> {
    let t = task(&w.pool, w.todo, "Tâche", None).await;
    let p = page(&w.pool, w.ws, w.ana, "Page", "Départ", None).await;
    let (portal, item) = portal(w, w.ana, "Portail", None).await;
    let project = project(w, "latex", None).await.1;
    let section: Uuid = sqlx::query_scalar("INSERT INTO portal_nodes (portal_id, kind, title, position) VALUES ($1, 'section', 'À sortir', 131072) RETURNING id").bind(portal).fetch_one(&w.pool).await.unwrap();
    let set: Uuid = sqlx::query_scalar("INSERT INTO study_sets (owner_id, workspace_id, position, title, kind) VALUES ($1, $2, 1, 'QCM', 'qcm') RETURNING id").bind(w.ana).bind(w.ws).fetch_one(&w.pool).await.unwrap();
    vec![
        ("create_page", json!({ "workspace_id": w.ws, "title": "Nouvelle", "markdown": "# Bonjour" })),
        ("create_pages", json!({ "workspace_id": w.ws, "pages": [{ "title": "Une" }, { "title": "Deux", "under": 1 }] })),
        ("create_training", json!({ "workspace_id": w.ws, "title": "Fiches", "kind": "flashcards", "items": [{ "type": "flashcard", "prompt": "a", "answer": { "back": "b" } }] })),
        ("add_image_to_page", json!({ "page_id": p, "description": "Un point", "image_base64": "iVBORw0KGgo=" })),
        ("append_to_page", json!({ "page_id": p, "markdown": "Ajout" })),
        ("edit_page", json!({ "page_id": p, "old_text": "Départ", "new_text": "Arrivée" })),
        ("rename_page", json!({ "page_id": p, "title": "Autre nom" })),
        ("rewrite_page", json!({ "page_id": p, "markdown": "Tout neuf" })),
        ("trash_page", json!({ "page_id": page(&w.pool, w.ws, w.ana, "À jeter", "x", None).await })),
        ("create_project", json!({ "workspace_id": w.ws, "kind": "notebook", "title": "TP" })),
        ("write_project_file", json!({ "project_id": project, "path": "main.tex", "content": "Un deux" })),
        ("edit_project_file", json!({ "project_id": project, "path": "main.tex", "old_text": "deux", "new_text": "trois" })),
        ("write_notebook", json!({ "project_id": project, "cells": [{ "type": "code", "source": "1" }] })),
        ("remove_project_file", json!({ "project_id": project, "path": "main.tex" })),
        ("compile_latex", json!({ "project_id": project })),
        ("create_task", json!({ "column_id": w.todo, "title": "Créée" })),
        ("update_task", json!({ "task_id": t, "title": "Changée" })),
        ("move_task", json!({ "task_id": t, "column_id": w.done })),
        ("create_event", json!({ "workspace_id": w.ws, "title": "Réunion", "start": "2027-01-04T09:00:00+01:00", "end": "2027-01-04T10:00:00+01:00" })),
        ("create_portal", json!({ "workspace_id": w.ws, "title": "Autre portail" })),
        ("add_portal_section", json!({ "portal_id": portal, "title": "Semestre 1" })),
        ("link_page_to_portal", json!({ "portal_id": portal, "page_id": p })),
        ("arrange_portal_item", json!({ "portal_id": portal, "item_id": item, "hidden": true })),
        ("link_training_to_portal", json!({ "portal_id": portal, "training_id": set })),
        ("set_portal_look", json!({ "portal_id": portal, "theme": "sumi" })),
        ("unlink_portal_item", json!({ "portal_id": portal, "item_id": section })),
    ]
}

#[sqlx::test]
async fn every_write_waits_for_an_agreement_given_to_this_client_in_this_workspace(pool: PgPool) {
    let w = world(&pool).await;
    let claude = token(&pool, w.ana, "Claude", "mcp", &[w.ws, w.other], false).await;
    let editor = token(&pool, w.ana, "Éditeur", "mcp", &[w.ws], false).await;
    let writes = writes(&w).await;
    // `propose_portal_publication` n'écrit jamais, même pendant un accord : il a ses propres tests.
    assert_eq!(writes.len() + 1, tools::TOOLS.iter().filter(|t| t.definition().annotations.unwrap().read_only_hint == Some(false)).count(), "a write tool is not covered");
    let snapshot = || async {
        let state: Vec<String> = sqlx::query_scalar(
            "SELECT 't' || t::text FROM (SELECT id, title, column_id, updated_at FROM tasks_all ORDER BY id) t UNION ALL SELECT 'p' || p::text FROM (SELECT id, title, content, updated_at FROM pages_all ORDER BY id) p UNION ALL SELECT 'e' || e::text FROM (SELECT id FROM workspace_events ORDER BY id) e
             UNION ALL SELECT 'n' || n::text FROM (SELECT * FROM portal_nodes ORDER BY id) n UNION ALL SELECT 'r' || r::text FROM (SELECT * FROM portals ORDER BY page_id) r UNION ALL SELECT 's' || s::text FROM (SELECT * FROM study_sets ORDER BY id) s",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        state
    };
    let before = snapshot().await;
    let mut links = std::collections::HashSet::new();
    for (name, args) in &writes {
        let text = w.tool(&claude, name, args.clone()).await.unwrap_err();
        assert!(text.contains("Nothing was written") && text.contains("Équipe"), "{name}: {text}");
        links.insert(link(&text, "write"));
    }
    assert_eq!(links.len(), 1, "one pending request per token and workspace");
    assert_eq!(snapshot().await, before, "nothing was written");
    let id = links.into_iter().next().unwrap();
    let (_, listed) = w.browser(w.ana, "GET", "/api/mcp/agreements", Value::Null).await;
    assert_eq!((listed["requests"].as_array().unwrap().len(), listed["active"].as_array().unwrap().len()), (1, 0));
    // La demande : le client, l'espace ; seule sa propriétaire la voit et y répond.
    let (_, seen) = w.browser(w.ana, "GET", &format!("/api/mcp/agreements/{id}"), Value::Null).await;
    assert_eq!((seen["client"].as_str(), seen["workspace"].as_str(), seen["status"].as_str()), (Some("Claude"), Some("Équipe"), Some("pending")));
    for (m, path) in [("GET", ""), ("POST", "/accept"), ("POST", "/refuse"), ("POST", "/stop")] {
        let status = w.browser(w.ben, m, &format!("/api/mcp/agreements/{id}{path}"), if m == "GET" { Value::Null } else { json!({}) }).await.0;
        assert!(matches!(status, 404 | 409), "{path}: {status}");
    }
    for minutes in [0, 14, 1441, -5] {
        assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/agreements/{id}/accept"), json!({ "minutes": minutes })).await.0, 400, "{minutes}");
    }
    let (status, active) = w.browser(w.ana, "POST", &format!("/api/mcp/agreements/{id}/accept"), json!({})).await;
    assert_eq!(status, 200, "{active}");
    let minutes: f64 = sqlx::query_scalar("SELECT extract(epoch FROM expires_at - decided_at)::float8 / 60 FROM mcp_agreements WHERE status = 'active'").fetch_one(&pool).await.unwrap();
    assert_eq!(minutes.round(), 60.0, "one hour by default");
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/agreements/{id}/accept"), json!({ "minutes": 1440 })).await.0, 409, "answered once");
    // Il ne vaut ni pour un autre client, ni pour un autre espace.
    for (name, args) in &writes {
        assert!(w.tool(&editor, name, args.clone()).await.unwrap_err().contains("Nothing was written"), "{name}");
    }
    let elsewhere = w.tool(&claude, "create_event", json!({ "workspace_id": w.other, "title": "x", "start": "2027-01-01", "end": "2027-01-01" })).await.unwrap_err();
    assert_ne!(link(&elsewhere, "write"), id);
    for (name, args) in &writes {
        let done = w.tool(&claude, name, args.clone()).await;
        // La machine de test n'a pas LaTeX, et main.tex vient d'être retiré.
        assert!(done.is_ok() || (*name == "compile_latex" && !done.as_ref().unwrap_err().contains("Nothing was written")), "{name}: {done:?}");
    }
    assert_ne!(snapshot().await, before);
}

#[sqlx::test]
async fn an_agreement_that_ended_or_was_stopped_blocks_the_next_write(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let add = json!({ "column_id": w.todo, "title": "T" });
    let id = w.agree(w.ana, &t, w.ws, 15).await;
    assert!(w.tool(&t, "create_task", add.clone()).await.is_ok());
    assert!(w.json(&t, "list_workspaces", json!({})).await["workspaces"][0]["write_agreement_until"].is_string());
    let (status, stopped) = w.browser(w.ana, "POST", &format!("/api/mcp/agreements/{id}/stop"), json!({})).await;
    assert_eq!((status, stopped["status"].as_str()), (200, Some("stopped")));
    assert!(w.tool(&t, "create_task", add.clone()).await.is_err(), "stopped");
    w.agree(w.ana, &t, w.ws, 15).await;
    assert!(w.tool(&t, "create_task", add.clone()).await.is_ok());
    sqlx::query("UPDATE mcp_agreements SET expires_at = NOW() - interval '1 second' WHERE status = 'active'").execute(&pool).await.unwrap();
    let refusal = w.tool(&t, "create_task", add.clone()).await.unwrap_err();
    assert_eq!(w.count("tasks").await, 2);
    // Refusée : le client peut redemander, avec un autre lien.
    let id = link(&refusal, "write");
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/agreements/{id}/refuse"), json!({})).await.0, 200);
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/agreements/{id}/accept"), json!({})).await.0, 409);
    let again = link(&w.tool(&t, "create_task", add.clone()).await.unwrap_err(), "write");
    assert_ne!(again, id);
    // Une demande sans réponse depuis un jour ne s'accepte plus ; jeton expiré : non plus.
    sqlx::query("UPDATE mcp_agreements SET requested_at = NOW() - interval '25 hours' WHERE status = 'pending'").execute(&pool).await.unwrap();
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/agreements/{again}/accept"), json!({})).await.0, 409);
    assert_eq!(link(&w.tool(&t, "create_task", add.clone()).await.unwrap_err(), "write"), again, "asked again, same link");
    sqlx::query("UPDATE api_tokens SET expires_at = NOW()").execute(&pool).await.unwrap();
    let (status, body) = w.browser(w.ana, "POST", &format!("/api/mcp/agreements/{again}/accept"), json!({})).await;
    assert_eq!((status, body["error"].as_str()), (409, Some("mcp_token_expired")));
    // Révoquer le jeton emporte ses demandes.
    sqlx::query("DELETE FROM api_tokens").execute(&pool).await.unwrap();
    assert_eq!(w.count("mcp_agreements").await, 0);
}

#[sqlx::test]
async fn no_token_ever_gives_an_agreement(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let api = token(&pool, w.ana, "Script", "api", &[], false).await;
    let caldav = token(&pool, w.ana, "Phone", "caldav", &[], false).await;
    let id = link(&w.tool(&t, "create_task", json!({ "column_id": w.todo, "title": "T" })).await.unwrap_err(), "write");
    let public = page(&pool, w.ws, w.ana, "Publique", "Départ", None).await;
    sqlx::query("UPDATE pages SET is_public = true, share_token = gen_random_uuid() WHERE id = $1").bind(public).execute(&pool).await.unwrap();
    let proposal = link(&w.tool(&t, "append_to_page", json!({ "page_id": public, "markdown": "x" })).await.unwrap(), "publish");
    for raw in [&t, &api, &caldav, &"looty_unknown".to_string(), &"other".to_string()] {
        for path in [format!("agreements/{id}"), format!("agreements/{id}/accept"), "agreements".into(), format!("publications/{proposal}"), format!("publications/{proposal}/accept")] {
            let method = if path.ends_with("accept") { "POST" } else { "GET" };
            assert_eq!(w.api(raw, method, &format!("/api/mcp/{path}"), json!({})).await.0, 403, "{path}");
        }
    }
    // Un jeton joint à une session valable ne passe pas non plus ; sans rien : connexion requise.
    assert_eq!(w.send(HttpRequest::builder().method("POST").uri(format!("/api/mcp/agreements/{id}/accept")).header("content-type", "application/json").body(Body::from("{}")).unwrap()).await.0, 401);
    let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM mcp_agreements WHERE status = 'pending'").fetch_one(&pool).await.unwrap();
    assert_eq!((pending, w.count("tasks").await), (1, 0));
}

#[sqlx::test]
async fn a_client_never_exceeds_the_rights_of_the_person(pool: PgPool) {
    let w = world(&pool).await;
    let hidden = page(&pool, w.ws, w.ana, "Restreinte", "secret", None).await;
    let readonly = page(&pool, w.ws, w.ana, "Lecture", "lisible", None).await;
    for (p, role) in [(hidden, "deny"), (readonly, "read")] {
        sqlx::query("INSERT INTO page_permissions (page_id, user_id, role, inherit) VALUES ($1, $2, $3, true)").bind(p).bind(w.ben).bind(role).execute(&pool).await.unwrap();
    }
    let t = token(&pool, w.ben, "Claude", "mcp", &[w.ws], true).await;
    assert_eq!(w.tool(&t, "read_page", json!({ "page_id": hidden })).await.unwrap_err(), NOT_FOUND);
    assert!(!w.tool(&t, "list_pages", json!({ "workspace_id": w.ws })).await.unwrap().contains("Restreinte"));
    assert_eq!(w.json(&t, "search", json!({ "query": "secret" })).await["results"], json!([]));
    assert!(w.tool(&t, "read_page", json!({ "page_id": readonly })).await.is_ok());
    // Pas de droit d'écrire là : refus sans lien, donc sans demande.
    let forbidden = "Refused: the person does not have the right to do this in Looty.";
    assert_eq!(w.tool(&t, "append_to_page", json!({ "page_id": hidden, "markdown": "x" })).await.unwrap_err(), NOT_FOUND);
    for (name, args) in [("append_to_page", json!({ "page_id": readonly, "markdown": "x" })), ("create_page", json!({ "workspace_id": w.ws, "title": "x", "markdown": "x", "parent_page_id": readonly }))] {
        assert_eq!(w.tool(&t, name, args).await.unwrap_err(), forbidden, "{name}");
    }
    let calls = writes(&w).await;
    let viewer = user(&pool, "Vera").await;
    join(&pool, w.ws, viewer, "viewer").await;
    let v = token(&pool, viewer, "Claude", "mcp", &[w.ws], false).await;
    for (name, args) in &calls {
        assert_eq!(w.tool(&v, name, args.clone()).await.unwrap_err(), forbidden, "{name}");
    }
    assert_eq!(w.count("mcp_agreements").await, 0, "no request for what the person cannot do");
    // Droit retiré pendant un accord : la prochaine écriture est refusée.
    w.agree(w.ben, &t, w.ws, 60).await;
    assert!(w.tool(&t, "create_task", json!({ "column_id": w.todo, "title": "ok" })).await.is_ok());
    sqlx::query("UPDATE workspace_members SET role = 'viewer' WHERE user_id = $1").bind(w.ben.to_string()).execute(&pool).await.unwrap();
    for (name, args) in &calls {
        assert_eq!(w.tool(&t, name, args.clone()).await.unwrap_err(), forbidden, "{name}");
    }
}

#[sqlx::test]
async fn text_for_a_public_page_waits_and_is_written_exactly_as_shown(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let p = page(&pool, w.ws, w.ana, "Publique", "Départ", None).await;
    let share: Uuid = sqlx::query_scalar("UPDATE pages SET is_public = true, share_token = gen_random_uuid() WHERE id = $1 RETURNING share_token").bind(p).fetch_one(&pool).await.unwrap();
    // Même pendant un accord d'écriture, rien n'est écrit.
    w.agree(w.ana, &t, w.ws, 60).await;
    let text = "## Résultats\n\nUn **gras** et $x^2$.";
    let answer = w.tool(&t, "append_to_page", json!({ "page_id": p, "markdown": text })).await.unwrap();
    assert!(answer.contains("Not written yet"), "{answer}");
    let id = link(&answer, "publish");
    assert_eq!(w.markdown(p).await, "Départ");
    let again = w.tool(&t, "append_to_page", json!({ "page_id": p, "markdown": text })).await.unwrap();
    assert_eq!(link(&again, "publish"), id, "the same text keeps its link");
    let other = link(&w.tool(&t, "append_to_page", json!({ "page_id": p, "markdown": "Autre" })).await.unwrap(), "publish");
    let path = format!("/api/mcp/publications/{id}");
    let (status, shown) = w.browser(w.ana, "GET", &path, Value::Null).await;
    assert_eq!(status, 200, "{shown}");
    assert_eq!((shown["text"].as_str(), shown["title"].as_str(), shown["client"].as_str(), shown["status"].as_str()), (Some(text), Some("Publique"), Some("Claude"), Some("pending")));
    assert_eq!(shown["share_token"], json!(share));
    assert!(shown["html"].as_str().unwrap().contains("Résultats"));
    assert_eq!(w.browser(w.ben, "GET", &path, Value::Null).await.0, 404);
    assert_eq!(w.browser(w.ben, "POST", &format!("{path}/accept"), json!({})).await.0, 404);
    let (status, done) = w.browser(w.ana, "POST", &format!("{path}/accept"), json!({})).await;
    assert_eq!((status, done["status"].as_str()), (200, Some("accepted")), "{done}");
    assert_eq!(w.markdown(p).await, format!("Départ\n\n{text}"));
    assert_eq!(w.browser(w.ana, "POST", &format!("{path}/accept"), json!({})).await.0, 409, "worth one time only");
    assert_eq!(w.markdown(p).await, format!("Départ\n\n{text}"));
    let public: String = sqlx::query_scalar("SELECT content FROM pages WHERE id = $1").bind(p).fetch_one(&pool).await.unwrap();
    assert!(public.contains("Résultats"), "the public copy follows");
    // Refusée, puis expirée : rien n'est écrit.
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/publications/{other}/refuse"), json!({})).await.0, 200);
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/publications/{other}/accept"), json!({})).await.0, 409);
    let late = link(&w.tool(&t, "append_to_page", json!({ "page_id": p, "markdown": "Tard" })).await.unwrap(), "publish");
    sqlx::query("UPDATE mcp_publications SET created_at = NOW() - interval '24 hours' WHERE status = 'pending'").execute(&pool).await.unwrap();
    let (_, seen) = w.browser(w.ana, "GET", &format!("/api/mcp/publications/{late}"), Value::Null).await;
    assert_eq!(seen["status"], "expired");
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/publications/{late}/accept"), json!({})).await.0, 409);
    assert_eq!(w.markdown(p).await, format!("Départ\n\n{text}"));
}

#[sqlx::test]
async fn a_publication_needs_no_write_agreement_and_checks_the_rights_again(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ben, "Claude", "mcp", &[w.ws], false).await;
    let p = page(&pool, w.ws, w.ana, "Publique", "Départ", None).await;
    sqlx::query("UPDATE pages SET is_public = true, share_token = gen_random_uuid() WHERE id = $1").bind(p).execute(&pool).await.unwrap();
    let ask = |md: &'static str| w.tool(&t, "append_to_page", json!({ "page_id": p, "markdown": md }));
    let id = link(&ask("un").await.unwrap(), "publish");
    let late = link(&ask("deux").await.unwrap(), "publish");
    assert_eq!(w.count("mcp_agreements").await, 0);
    assert_eq!(w.browser(w.ben, "POST", &format!("/api/mcp/publications/{id}/accept"), json!({})).await.0, 200);
    assert_eq!(w.markdown(p).await, "Départ\n\nun");
    sqlx::query("INSERT INTO page_permissions (page_id, user_id, role, inherit) VALUES ($1, $2, 'read', true)").bind(p).bind(w.ben).execute(&pool).await.unwrap();
    assert_eq!(w.browser(w.ben, "POST", &format!("/api/mcp/publications/{late}/accept"), json!({})).await.0, 403, "no longer allowed to edit");
    assert_eq!(w.markdown(p).await, "Départ\n\nun");
    let status: String = sqlx::query_scalar("SELECT status FROM mcp_publications WHERE payload = 'deux'").fetch_one(&pool).await.unwrap();
    assert_eq!(status, "pending", "still unanswered");
}

#[sqlx::test]
async fn a_public_link_made_meanwhile_is_seen_by_the_transaction_that_writes(pool: PgPool) {
    let w = world(&pool).await;
    let ana = AuthUser { id: w.ana, is_super_admin: false };
    let p = page(&pool, w.ws, w.ana, "Page", "Départ", None).await;
    // Le lien est créé après le contrôle de l'outil, dans une transaction que l'écriture doit attendre.
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("UPDATE pages SET is_public = true, share_token = gen_random_uuid() WHERE id = $1").bind(p).execute(&mut *tx).await.unwrap();
    let write = tokio::spawn({
        let pool = pool.clone();
        async move { crate::ai_tools::change_for_client(&pool, &ana, p, crate::ai_tools::Change::Text(crate::ai_pages::Op::Append, "Ajout"), false).await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!write.is_finished(), "the write waits for the link");
    tx.commit().await.unwrap();
    let refused = write.await.unwrap();
    assert!(matches!(&refused, Err(crate::error::ApiError::Conflict(m)) if m == crate::ai_tools::PAGE_IS_PUBLIC), "{refused:?}");
    assert_eq!(w.markdown(p).await, "Départ");
    assert_eq!(w.count("page_revisions").await, 0);
}

#[sqlx::test]
async fn a_task_linked_to_github_is_left_alone_and_says_why(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let linked = task(&pool, w.todo, "Issue", None).await;
    link_issue(&pool, w.board, w.todo, linked).await;
    for agreed in [false, true] {
        if agreed {
            w.agree(w.ana, &t, w.ws, 60).await;
        }
        for (name, args) in [("update_task", json!({ "task_id": linked, "title": "Renommée" })), ("update_task", json!({ "task_id": linked, "completed": true })), ("move_task", json!({ "task_id": linked, "column_id": w.done }))] {
            let e = w.tool(&t, name, args).await.unwrap_err();
            assert!(e.contains("GitHub issue"), "{e}");
        }
    }
    let (title, column, done): (String, Uuid, bool) = sqlx::query_as("SELECT title, column_id, is_completed FROM tasks WHERE id = $1").bind(linked).fetch_one(&pool).await.unwrap();
    assert_eq!((title.as_str(), column, done), ("Issue", w.todo, false));
    assert!(w.json(&t, "read_task", json!({ "task_id": linked })).await["github_issue"].is_string());
}

#[sqlx::test]
async fn a_version_is_kept_before_each_addition_and_everything_is_signed(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let ana = AuthUser { id: w.ana, is_super_admin: false };
    let p = page(&pool, w.ws, w.ana, "Page", "Départ", None).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    // Ana vient de modifier la page à la main : le client n'est pas confondu avec elle.
    crate::activity::log_page(&pool, p, w.ws, w.ana, "edit").await;
    w.tool(&t, "append_to_page", json!({ "page_id": p, "markdown": "Un" })).await.unwrap();
    w.tool(&t, "append_to_page", json!({ "page_id": p, "markdown": "Deux" })).await.unwrap();
    crate::activity::log_page(&pool, p, w.ws, w.ana, "edit").await;
    let edits: Vec<Option<String>> = sqlx::query_scalar("SELECT via FROM page_activities WHERE page_id = $1 AND kind = 'edit' ORDER BY via NULLS FIRST").bind(p).fetch_all(&pool).await.unwrap();
    assert_eq!(edits, [None, Some("Claude".into())], "grouped by quarter of an hour, but never together");
    let (_, revs) = w.browser(w.ana, "GET", &format!("/api/pages/{p}/revisions"), Value::Null).await;
    let revs = revs.as_array().unwrap();
    assert_eq!(revs.len(), 4, "before and after each addition");
    assert!(revs.iter().all(|r| r["via"] == "Claude" && r["author_name"] == "Ana"));
    assert_eq!((revs[0]["kind"].as_str(), revs[1]["kind"].as_str()), (Some("auto"), Some("restore")));
    // Restaurer l'instantané d'avant le premier ajout rend le texte d'origine.
    let first: Uuid = revs[3]["id"].as_str().unwrap().parse().unwrap();
    crate::ai_tools::restore_page_revision(&pool, &ana, first).await.unwrap();
    assert_eq!(w.markdown(p).await, "Départ");
    // Tâches, événements et pages créés portent la même signature, lisible après la fin du jeton.
    let made = w.json(&t, "create_task", json!({ "column_id": w.todo, "title": "Préparer", "description": "## Plan\n\n- un\n- deux", "priority": "high", "due_date": "2027-02-01", "assign_to_me": true })).await;
    assert_eq!((made["priority"].as_str(), made["assignees"][0].as_str(), made["due_date"].as_str()), (Some("high"), Some("Ana"), Some("2027-02-01T12:00:00Z")));
    let task: Uuid = made["task_id"].as_str().unwrap().parse().unwrap();
    let moved = w.json(&t, "move_task", json!({ "task_id": task, "column_id": w.done })).await;
    assert_eq!(moved["completed"], true, "the done column completes it");
    let cleared = w.json(&t, "update_task", json!({ "task_id": task, "due_date": null, "description": null, "completed": false })).await;
    assert!(cleared["due_date"].is_null() && cleared["description"].is_null() && cleared["completed"] == false, "{cleared}");
    let new_page = w.json(&t, "create_page", json!({ "workspace_id": w.ws, "title": "Compte rendu", "markdown": "Bonjour", "parent_page_id": p })).await;
    let event = w.json(&t, "create_event", json!({ "workspace_id": w.ws, "title": "Séminaire", "start": "2027-03-01", "end": "2027-03-02", "repeat": { "freq": "weekly", "until": "2027-04-30" } })).await;
    sqlx::query("DELETE FROM api_tokens").execute(&pool).await.unwrap();
    let (_, acts) = w.browser(w.ana, "GET", &format!("/api/boards/tasks/{task}/activities"), Value::Null).await;
    assert!(acts.as_array().unwrap().len() >= 4 && acts.as_array().unwrap().iter().all(|a| a["via"] == "Claude"), "{acts}");
    let (_, feed) = w.browser(w.ana, "GET", &format!("/api/workspaces/{}/activity", w.ws), Value::Null).await;
    let created = feed["items"].as_array().unwrap().iter().find(|i| i["target_id"] == new_page["page_id"]).unwrap();
    assert_eq!((created["type"].as_str(), created["via"].as_str(), created["user_name"].as_str()), (Some("create"), Some("Claude"), Some("Ana")));
    let (_, detail) = w.browser(w.ana, "GET", &format!("/api/workspaces/{}/events/{}", w.ws, event["event_id"].as_str().unwrap()), Value::Null).await;
    assert_eq!((detail["created_via"].as_str(), detail["all_day"].as_bool()), (Some("Claude"), Some(true)), "{detail}");
}

#[sqlx::test]
async fn a_page_with_a_formula_a_diagram_a_graph_a_table_and_a_callout_is_kept_whole(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    assert_eq!(w.tool(&t, "page_writing_guide", json!({})).await.unwrap(), crate::ai_pages::SYNTAX_GUIDE);
    w.agree(w.ana, &t, w.ws, 60).await;
    let md = "# Cours\n\nSoit $x^2$.\n\n$$\n\\int_0^1 x\\,dx\n$$\n\n```mermaid\ngraph TD\nA-->B\n```\n\n```looty-graph\ns -> t : 3/5\n```\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n:::warning\nattention\n:::";
    let made = w.json(&t, "create_page", json!({ "workspace_id": w.ws, "title": "Cours", "markdown": md })).await;
    let read = w.json(&t, "read_page", json!({ "page_id": made["page_id"] })).await;
    assert_eq!(read["markdown"], md);
    // Longue page : lue en plusieurs parties, sans rien perdre.
    let long = "é".repeat(30_000);
    let id: Uuid = made["page_id"].as_str().unwrap().parse().unwrap();
    for _ in 0..3 {
        w.tool(&t, "append_to_page", json!({ "page_id": id, "markdown": long })).await.unwrap();
    }
    let (mut whole, mut start) = (String::new(), json!(0));
    while !start.is_null() {
        let part = w.json(&t, "read_page", json!({ "page_id": id, "start": start })).await;
        whole.push_str(part["markdown"].as_str().unwrap());
        start = part["next_start"].clone();
    }
    assert_eq!(whole, w.markdown(id).await);
}

#[sqlx::test]
async fn bad_arguments_are_explained_and_write_nothing(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    let deck = page(&pool, w.ws, w.ana, "Diapos", "", None).await;
    sqlx::query("UPDATE pages SET default_view = 'slides', slides_markdown = '# Une' WHERE id = $1").bind(deck).execute(&pool).await.unwrap();
    assert_eq!(w.json(&t, "read_page", json!({ "page_id": deck })).await["markdown"], "# Une");
    let events = w.count("workspace_events").await;
    for (name, args, says) in [
        ("delete_page", json!({}), "Unknown tool"),
        ("read_page", json!({}), "page_id is required"),
        ("read_page", json!({ "page_id": "x" }), "must be a UUID"),
        ("read_page", json!({ "page_id": 3 }), "must be a string"),
        ("search", json!({ "query": " " }), "query is required"),
        ("append_to_page", json!({ "page_id": deck, "markdown": "x" }), "presentation"),
        ("create_page", json!({ "workspace_id": w.ws, "title": "x", "markdown": "x", "public": true }), "unknown argument public"),
        ("create_page", json!({ "workspace_id": w.ws, "title": "x", "markdown": "x".repeat(100_001) }), "too long"),
        ("create_task", json!({ "column_id": w.todo, "title": "x", "priority": "asap" }), "priority must be one of"),
        ("create_task", json!({ "column_id": w.todo, "title": "x", "due_date": "demain" }), "due_date must be"),
        ("create_event", json!({ "workspace_id": w.ws, "title": "x", "start": "2027-01-02", "end": "2027-01-01" }), "ends after it starts"),
        ("create_event", json!({ "workspace_id": w.ws, "title": "x", "start": "2027-01-02", "end": "2027-01-02T10:00:00Z" }), "both be days"),
        ("list_events", json!({ "workspace_id": w.ws, "from": "2027-01-01", "to": "2029-01-01" }), "366 days"),
    ] {
        let e = w.tool(&t, name, args).await.unwrap_err();
        assert!(e.contains(says), "{name}: {e}");
    }
    assert_eq!((w.count("tasks").await, w.count("pages").await, w.count("workspace_events").await), (0, 1, events));
}

async fn link_issue(pool: &PgPool, board: Uuid, column: Uuid, task: Uuid) {
    sqlx::query("INSERT INTO github_boards (board_id, repo_id, repo, private, open_column_id) VALUES ($1, 1, 'acme/app', false, $2)").bind(board).bind(column).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO github_issues (board_id, repo_id, number, task_id, url, state, content_hash) VALUES ($1, 1, 7, $2, 'https://github.com/acme/app/issues/7', 'open', '')").bind(board).bind(task).execute(pool).await.unwrap();
}

/// Titres dans l'ordre du menu, avec leur profondeur.
fn outline(v: &Value) -> Vec<String> {
    let items = v["items"].as_array().unwrap();
    let depth = |i: &Value| {
        let (mut d, mut at) = (0, i["inside_item_id"].as_str());
        while let Some(p) = at {
            at = items.iter().find(|x| x["item_id"] == p).unwrap()["inside_item_id"].as_str();
            d += 1;
        }
        d
    };
    items.iter().map(|i| format!("{}{}", "-".repeat(depth(i)), i["title"].as_str().unwrap_or("?"))).collect()
}

fn item(v: &Value, title: &str) -> String {
    v["items"].as_array().unwrap().iter().find(|i| i["title"] == title).unwrap_or_else(|| panic!("{title}: {v}"))["item_id"].as_str().unwrap().to_string()
}

async fn online(pool: &PgPool, portal: Uuid) -> (bool, i64) {
    sqlx::query_as("SELECT online, (SELECT count(*) FROM portal_versions v WHERE v.portal_id = page_id) FROM portals WHERE page_id = $1").bind(portal).fetch_one(pool).await.unwrap()
}

#[sqlx::test]
async fn a_client_composes_a_portal_and_nothing_goes_online(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws, w.other], false).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    let made = w.json(&t, "create_portal", json!({ "workspace_id": w.ws, "title": "Promo" })).await;
    let id: Uuid = made["portal_id"].as_str().unwrap().parse().unwrap();
    assert_eq!((made["online"].as_bool(), made["items"].as_array().unwrap().len()), (Some(false), 0));
    w.json(&t, "create_page", json!({ "workspace_id": w.ws, "title": "Accueil", "markdown": "Bienvenue", "parent_page_id": id })).await;
    w.json(&t, "add_portal_section", json!({ "portal_id": id, "title": "Semestre 1" })).await;
    let course = page(&pool, w.ws, w.ana, "Analyse", "Cours", None).await;
    w.json(&t, "link_page_to_portal", json!({ "portal_id": id, "page_id": course, "title": "Maths" })).await;
    let seen = w.json(&t, "read_portal", json!({ "portal_id": id })).await;
    let section = item(&seen, "Semestre 1");
    w.json(&t, "arrange_portal_item", json!({ "portal_id": id, "item_id": item(&seen, "Maths"), "inside_item_id": section })).await;
    let seen = w.json(&t, "read_portal", json!({ "portal_id": id })).await;
    assert_eq!(outline(&seen), ["Accueil", "Semestre 1", "-Maths"]);
    w.json(&t, "arrange_portal_item", json!({ "portal_id": id, "item_id": section, "before_item_id": item(&seen, "Accueil") })).await;
    let seen = w.json(&t, "read_portal", json!({ "portal_id": id })).await;
    assert_eq!(outline(&seen), ["Semestre 1", "-Maths", "Accueil"]);
    w.json(&t, "arrange_portal_item", json!({ "portal_id": id, "item_id": item(&seen, "Maths"), "after_item_id": section, "title": "", "hidden": true })).await;
    let seen = w.json(&t, "read_portal", json!({ "portal_id": id })).await;
    assert_eq!(outline(&seen), ["Semestre 1", "Analyse", "Accueil"]);
    assert_eq!(seen["items"][1]["hidden"], true);
    // Hors de l'accueil en tuiles : dit seulement quand c'est le cas, même en lecture courte.
    assert!(seen["items"][1].get("on_home").is_none());
    w.json(&t, "arrange_portal_item", json!({ "portal_id": id, "item_id": item(&seen, "Analyse"), "on_home": false })).await;
    let short = w.json(&t, "read_portal", json!({ "portal_id": id, "compact": true })).await;
    assert_eq!((&short["items"][1]["on_home"], short["items"][0].get("on_home")), (&json!(false), None), "{short}");
    assert_eq!(online(&pool, id).await, (false, 0));
    // L'adresse secrète n'est jamais donnée au client.
    let code: String = sqlx::query_scalar("SELECT code FROM portals WHERE page_id = $1").bind(id).fetch_one(&pool).await.unwrap();
    assert!(!seen.to_string().contains(&code) && !seen.to_string().contains("/p/"));
    // Places impossibles, documents refusés.
    let (other, foreign) = portal(&w, w.ana, "Autre", None).await;
    let bad = [
        json!({ "portal_id": id, "item_id": section, "inside_item_id": section }),
        json!({ "portal_id": id, "item_id": section, "after_item_id": foreign }),
        json!({ "portal_id": id, "item_id": foreign, "hidden": false }),
        json!({ "portal_id": id, "item_id": section, "before_item_id": item(&seen, "Accueil"), "after_item_id": item(&seen, "Analyse") }),
    ];
    for args in bad {
        assert!(w.tool(&t, "arrange_portal_item", args.clone()).await.is_err(), "{args}");
    }
    assert!(w.tool(&t, "link_page_to_portal", json!({ "portal_id": id, "page_id": course })).await.unwrap_err().contains("already"));
    assert!(w.tool(&t, "link_page_to_portal", json!({ "portal_id": id, "page_id": other })).await.is_err(), "a portal in a portal");
    let elsewhere = page(&pool, w.other, w.ana, "Ailleurs", "x", None).await;
    assert!(w.tool(&t, "link_page_to_portal", json!({ "portal_id": id, "page_id": elsewhere })).await.unwrap_err().contains("same workspace"));
    assert!(w.tool(&t, "append_to_page", json!({ "page_id": id, "markdown": "x" })).await.unwrap_err().contains("is a portal"));
    assert_eq!(outline(&w.json(&t, "read_portal", json!({ "portal_id": id })).await), ["Semestre 1", "Analyse", "Accueil"]);
    // Plusieurs rangements en un appel : une réponse courte par élément touché.
    let (accueil, analyse) = (item(&seen, "Accueil"), item(&seen, "Analyse"));
    let many = w.json(&t, "arrange_portal_item", json!({ "portal_id": id, "item_id": accueil, "before_item_id": section, "moves": [{ "item_id": analyse, "inside_item_id": section, "hidden": false }] })).await;
    assert_eq!((many["items"].as_array().unwrap().len(), many["item_count"].as_i64()), (2, Some(3)), "{many}");
    assert!(many.get("children").is_none() && !many.to_string().contains("Bienvenue"));
    assert_eq!(outline(&w.json(&t, "read_portal", json!({ "portal_id": id })).await), ["Accueil", "Semestre 1", "-Analyse"]);
    // Un rangement refusé : ceux d'avant restent, la réponse dit lequel.
    let e = w.tool(&t, "arrange_portal_item", json!({ "portal_id": id, "item_id": analyse, "after_item_id": section, "moves": [{ "item_id": foreign, "hidden": true }] })).await.unwrap_err();
    assert!(e.contains("moves[0]") && e.contains("the 1 before"), "{e}");
    assert_eq!(outline(&w.json(&t, "read_portal", json!({ "portal_id": id })).await), ["Accueil", "Semestre 1", "Analyse"]);
    for bad in [json!([{ "hidden": true }]), json!([{ "item_id": analyse, "page_id": analyse }]), json!("x")] {
        assert!(w.tool(&t, "arrange_portal_item", json!({ "portal_id": id, "item_id": accueil, "moves": bad })).await.is_err(), "{bad}");
    }
    let gone = w.json(&t, "unlink_portal_item", json!({ "portal_id": id, "item_id": section })).await;
    assert_eq!((gone["removed_item_id"].as_str(), gone["item_count"].as_i64()), (Some(section.as_str()), Some(2)));
}

#[sqlx::test]
async fn a_client_reads_and_composes_a_portal_with_the_persons_rights_only(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ben, "Claude", "mcp", &[w.ws], false).await;
    w.agree(w.ben, &t, w.ws, 60).await;
    let (id, _) = portal(&w, w.ana, "Portail", None).await;
    // Relié par Ana, illisible pour Ben : ni titre ni identifiant.
    let hidden = page(&pool, w.ws, w.ana, "Secret", "x", None).await;
    sqlx::query("INSERT INTO page_permissions (page_id, user_id, role, inherit) VALUES ($1, $2, 'deny', true)").bind(hidden).bind(w.ben).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO portal_nodes (portal_id, kind, target_id, title, position) VALUES ($1, 'page', $2, 'Titre secret', 200000)").bind(id).bind(hidden).execute(&pool).await.unwrap();
    let seen = w.tool(&t, "read_portal", json!({ "portal_id": id })).await.unwrap();
    assert!(seen.contains("not_readable") && !seen.contains("ecret") && !seen.contains(&hidden.to_string()), "{seen}");
    // Lire un document ne suffit pas pour le relier ; le lire sans pouvoir modifier le portail non plus.
    let readonly = page(&pool, w.ws, w.ana, "Lecture", "x", None).await;
    sqlx::query("INSERT INTO page_permissions (page_id, user_id, role, inherit) VALUES ($1, $2, 'read', true)").bind(readonly).bind(w.ben).execute(&pool).await.unwrap();
    let forbidden = "Refused: the person does not have the right to do this in Looty.";
    assert_eq!(w.tool(&t, "link_page_to_portal", json!({ "portal_id": id, "page_id": readonly })).await.unwrap_err(), forbidden);
    sqlx::query("INSERT INTO page_permissions (page_id, user_id, role, inherit) VALUES ($1, $2, 'read', true)").bind(id).bind(w.ben).execute(&pool).await.unwrap();
    for (name, args) in [("add_portal_section", json!({ "portal_id": id, "title": "x" })), ("propose_portal_publication", json!({ "portal_id": id }))] {
        assert_eq!(w.tool(&t, name, args).await.unwrap_err(), forbidden, "{name}");
    }
    assert_eq!(w.count("mcp_publications").await, 0, "no request for what the person cannot do");
    // Portail personnel : hors de portée d'un jeton qui ne lit pas les éléments personnels, y compris par ses éléments.
    let (own, piece) = portal(&w, w.ben, "À moi", Some(w.ben)).await;
    assert_eq!(w.tool(&t, "read_portal", json!({ "portal_id": own })).await.unwrap_err(), NOT_FOUND);
    assert_eq!(w.tool(&t, "arrange_portal_item", json!({ "portal_id": id, "item_id": piece })).await.unwrap_err(), NOT_FOUND);
    let all = token(&pool, w.ben, "Claude 2", "mcp", &[w.ws], true).await;
    assert!(w.tool(&all, "read_portal", json!({ "portal_id": own })).await.is_ok());
    assert!(w.tool(&all, "propose_portal_publication", json!({ "portal_id": own })).await.unwrap_err().contains("personal"));
}

#[sqlx::test]
async fn a_document_from_another_space_stays_within_the_reach_of_the_token(pool: PgPool) {
    let w = world(&pool).await;
    let lab: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('Labo') RETURNING id").fetch_one(&pool).await.unwrap();
    sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'owner')").bind(lab).bind(w.ana.to_string()).execute(&pool).await.unwrap();
    let doc = page(&pool, lab, w.ana, "Rapport secret", "x", None).await;
    let (id, _) = portal(&w, w.ana, "Portail", None).await;
    let (narrow, wide) = (token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await, token(&pool, w.ana, "Claude 2", "mcp", &[w.ws, lab], false).await);
    for t in [&narrow, &wide] {
        w.agree(w.ana, t, w.ws, 60).await;
    }
    w.agree(w.ana, &wide, lab, 60).await;
    // Un accord vaut pour un espace : aucun client ne relie d'un espace à l'autre.
    assert_eq!(w.tool(&narrow, "link_page_to_portal", json!({ "portal_id": id, "page_id": doc })).await.unwrap_err(), NOT_FOUND);
    assert!(w.tool(&wide, "link_page_to_portal", json!({ "portal_id": id, "page_id": doc })).await.unwrap_err().contains("same workspace"));
    let item: Uuid = sqlx::query_scalar("INSERT INTO portal_nodes (portal_id, kind, target_id, title, position, source_workspace) VALUES ($1, 'page', $2, 'Bilan secret', 200000, $3) RETURNING id").bind(id).bind(doc).bind(lab).fetch_one(&pool).await.unwrap();
    // Relié par la personne : décrit seulement au jeton qui a les deux espaces.
    let silent = |said: String| assert!(!said.contains("secret") && !said.contains("Labo") && !said.contains(&doc.to_string()) && !said.contains(&lab.to_string()), "{said}");
    for (name, args) in [
        ("read_portal", json!({ "portal_id": id })),
        ("read_portal", json!({ "portal_id": id, "compact": true })),
        ("read_portal", json!({ "portal_id": id, "item_id": item })),
        ("preview_portal", json!({ "portal_id": id })),
        ("arrange_portal_item", json!({ "portal_id": id, "item_id": item, "on_home": false })),
        ("search", json!({ "query": "secret" })),
    ] {
        silent(w.tool(&narrow, name, args).await.unwrap_or_else(|e| e));
    }
    let seen = w.tool(&wide, "read_portal", json!({ "portal_id": id })).await.unwrap();
    assert!(seen.contains("Bilan secret") && seen.contains(&lab.to_string()), "{seen}");
    assert!(w.tool(&wide, "preview_portal", json!({ "portal_id": id })).await.unwrap().contains("Bilan secret"));
    // Ni l'un ni l'autre n'en montre davantage.
    for t in [&narrow, &wide] {
        assert!(w.tool(t, "arrange_portal_item", json!({ "portal_id": id, "item_id": item, "with_subpages": true })).await.unwrap_err().contains("another workspace"));
    }
}

#[sqlx::test]
async fn a_portal_goes_online_only_by_the_persons_click_and_as_shown(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let (id, _) = portal(&w, w.ana, "Portail", None).await;
    let ask = || w.tool(&t, "propose_portal_publication", json!({ "portal_id": id }));
    let own: Uuid = sqlx::query_scalar("SELECT target_id FROM portal_nodes WHERE portal_id = $1").bind(id).fetch_one(&pool).await.unwrap();
    // Aucun accord d'écriture n'est demandé, et un accord en cours ne publie rien.
    let answer = ask().await.unwrap();
    assert!(answer.contains("Not published yet"), "{answer}");
    assert_eq!(w.count("mcp_agreements").await, 0);
    w.agree(w.ana, &t, w.ws, 60).await;
    let request = link(&ask().await.unwrap(), "publish");
    assert_eq!(request, link(&answer, "publish"), "the same request keeps its link");
    assert_eq!(online(&pool, id).await, (false, 0));
    let path = format!("/api/mcp/publications/{request}");
    let (status, shown) = w.browser(w.ana, "GET", &path, Value::Null).await;
    assert_eq!((status, shown["kind"].as_str(), shown["title"].as_str(), shown["target_id"].as_str()), (200, Some("portal"), Some("Portail"), Some(id.to_string().as_str())));
    let preview = || w.browser(w.ana, "POST", format!("/api/workspaces/{}/portals/{id}/preview", w.ws).leak(), json!({ "exclude": [] }));
    let digest = preview().await.1["digest"].clone();
    // Ni sans empreinte, ni par un autre compte, ni par un jeton.
    assert_eq!(w.browser(w.ana, "POST", &format!("{path}/accept"), json!({})).await.0, 400);
    assert_eq!(w.browser(w.ben, "POST", &format!("{path}/accept"), json!({ "digest": digest })).await.0, 404);
    let api = token(&pool, w.ana, "Script", "api", &[], false).await;
    for raw in [&t, &api] {
        assert_eq!(w.api(raw, "POST", &format!("{path}/accept"), json!({ "digest": digest })).await.0, 403);
    }
    assert_eq!(w.api(&t, "POST", &format!("/api/workspaces/{}/portals/{id}/publish", w.ws), json!({ "digest": digest })).await.0, 401, "an MCP token opens nothing else");
    // Le client change la page après l'aperçu : rien ne sort, la demande reste ouverte.
    w.tool(&t, "append_to_page", json!({ "page_id": own, "markdown": "Ajout glissé" })).await.unwrap();
    let (status, body) = w.browser(w.ana, "POST", &format!("{path}/accept"), json!({ "digest": digest })).await;
    assert_eq!((status, body["error"].as_str()), (409, Some("portal_changed")));
    assert_eq!(online(&pool, id).await, (false, 0));
    assert_eq!(w.browser(w.ana, "GET", &path, Value::Null).await.1["status"], "pending");
    let digest = preview().await.1["digest"].clone();
    let (status, done) = w.browser(w.ana, "POST", &format!("{path}/accept"), json!({ "digest": digest })).await;
    assert_eq!((status, done["status"].as_str()), (200, Some("accepted")), "{done}");
    assert_eq!(online(&pool, id).await, (true, 1));
    assert_eq!(w.browser(w.ana, "POST", &format!("{path}/accept"), json!({ "digest": digest })).await.0, 409, "worth one time only");
    assert!(ask().await.unwrap_err().contains("Nothing to publish"));
    // Refusée : la version en ligne ne bouge pas.
    w.tool(&t, "append_to_page", json!({ "page_id": own, "markdown": "Suite" })).await.unwrap();
    let request = link(&ask().await.unwrap(), "publish");
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/publications/{request}/refuse"), json!({})).await.0, 200);
    let digest = preview().await.1["digest"].clone();
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/publications/{request}/accept"), json!({ "digest": digest })).await.0, 409);
    // Droit de publier perdu entre la demande et la réponse.
    let request = link(&ask().await.unwrap(), "publish");
    sqlx::query("UPDATE workspace_members SET role = 'viewer' WHERE workspace_id = $1 AND user_id = $2").bind(w.ws).bind(w.ana.to_string()).execute(&pool).await.unwrap();
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/publications/{request}/accept"), json!({ "digest": digest })).await.0, 403);
    assert_eq!(online(&pool, id).await, (true, 1));
}

// ---------------------------------------------------------------------------
// Corriger, supprimer, projets (#620)
// ---------------------------------------------------------------------------

#[sqlx::test]
async fn a_passage_is_corrected_and_the_rest_of_the_page_does_not_move(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let p = page(&pool, w.ws, w.ana, "Cours", "# Ondes\n\nLa célérité vaut $c$.\n\n- un\n- deux\n\nFin.", None).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    let edit = |old: &'static str, new: &'static str| w.tool(&t, "edit_page", json!({ "page_id": p, "old_text": old, "new_text": new }));
    edit("vaut $c$", "vaut **$c = \\lambda f$**").await.unwrap();
    edit("- deux", "- deux\n- trois").await.unwrap();
    assert_eq!(w.markdown(p).await, "# Ondes\n\nLa célérité vaut $c = \\lambda f$.\n\n- un\n- deux\n- trois\n\nFin.");
    // Un passage à cheval sur deux blocs, puis un bloc retiré.
    edit("trois\n\nFin.", "quatre\n\n## Suite").await.unwrap();
    edit("# Ondes\n\n", "").await.unwrap();
    assert_eq!(w.markdown(p).await, "La célérité vaut $c = \\lambda f$.\n\n- un\n- deux\n- quatre\n\n## Suite");
    assert!(edit("absent", "x").await.unwrap_err().contains("not in it"));
    assert!(edit("u", "x").await.unwrap_err().contains("several times"));
    // La copie HTML suit, et chaque correction a sa version d'avant.
    let html: String = sqlx::query_scalar("SELECT content FROM pages WHERE id = $1").bind(p).fetch_one(&pool).await.unwrap();
    assert!(html.contains("quatre") && !html.contains("Ondes"), "{html}");
    assert_eq!(w.count("page_revisions").await, 8);
}

#[sqlx::test]
async fn what_markdown_cannot_carry_is_never_lost(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let p = page(&pool, w.ws, w.ana, "Avec image", "", None).await;
    let state = crate::ai_pages::apply_markdown(&crate::ai_pages::tests::state_with_unknown_block(), crate::ai_pages::Op::Append, "Texte libre").unwrap();
    sqlx::query("UPDATE pages_all SET yjs_state = $2 WHERE id = $1").bind(p).bind(&state).execute(&pool).await.unwrap();
    let unknown = w.markdown(p).await.lines().find(|l| l.starts_with("[bloc non textuel")).unwrap().to_string();
    w.agree(w.ana, &t, w.ws, 60).await;
    assert!(w.tool(&t, "rewrite_page", json!({ "page_id": p, "markdown": "Tout" })).await.unwrap_err().contains("more than text"));
    assert!(w.tool(&t, "edit_page", json!({ "page_id": p, "old_text": unknown, "new_text": "" })).await.unwrap_err().contains("cannot carry"));
    w.tool(&t, "edit_page", json!({ "page_id": p, "old_text": "libre", "new_text": "corrigé" })).await.unwrap();
    let md = w.markdown(p).await;
    assert!(md.contains(&unknown) && md.contains("Texte corrigé"), "{md}");
}

#[sqlx::test]
async fn corrections_of_a_public_page_wait_and_are_applied_as_shown(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let p = page(&pool, w.ws, w.ana, "Publique", "Un deux trois", None).await;
    sqlx::query("UPDATE pages SET is_public = true, share_token = gen_random_uuid() WHERE id = $1").bind(p).execute(&pool).await.unwrap();
    w.agree(w.ana, &t, w.ws, 60).await;
    let edit = link(&w.tool(&t, "edit_page", json!({ "page_id": p, "old_text": "deux", "new_text": "**2**" })).await.unwrap(), "publish");
    let rewrite = link(&w.tool(&t, "rewrite_page", json!({ "page_id": p, "markdown": "Neuf" })).await.unwrap(), "publish");
    assert!(w.tool(&t, "rename_page", json!({ "page_id": p, "title": "x" })).await.unwrap_err().contains("public link"));
    assert_eq!(w.markdown(p).await, "Un deux trois");
    let (_, shown) = w.browser(w.ana, "GET", &format!("/api/mcp/publications/{edit}"), Value::Null).await;
    assert_eq!((shown["kind"].as_str(), shown["removed"].as_str(), shown["text"].as_str()), (Some("page_edit"), Some("deux"), Some("**2**")));
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/publications/{edit}/accept"), json!({})).await.0, 200);
    assert_eq!(w.markdown(p).await, "Un **2** trois");
    // Un passage qui n'y est plus : refusé, la proposition attend toujours.
    let late = link(&w.tool(&t, "edit_page", json!({ "page_id": p, "old_text": "trois", "new_text": "3" })).await.unwrap(), "publish");
    assert_eq!(w.browser(w.ana, "POST", &format!("/api/mcp/publications/{rewrite}/accept"), json!({})).await.0, 200);
    assert_eq!(w.markdown(p).await, "Neuf");
    let (status, body) = w.browser(w.ana, "POST", &format!("/api/mcp/publications/{late}/accept"), json!({})).await;
    assert_eq!((status, body["error"].as_str()), (409, Some("mcp_page_changed")));
}

#[sqlx::test]
async fn a_page_goes_to_the_trash_never_further(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    let p = page(&pool, w.ws, w.ana, "Parent", "x", None).await;
    let child = page(&pool, w.ws, w.ana, "Enfant", "y", Some(w.ana)).await;
    sqlx::query("UPDATE pages_all SET parent_id = $2 WHERE id = $1").bind(child).bind(p).execute(&pool).await.unwrap();
    let trash = || w.tool(&t, "trash_page", json!({ "page_id": p }));
    assert!(trash().await.unwrap_err().contains("out of this token's reach"), "a personal page under it");
    sqlx::query("UPDATE pages_all SET private_to = NULL WHERE id = $1").bind(child).execute(&pool).await.unwrap();
    sqlx::query("UPDATE workspaces SET trash_retention_days = 0").execute(&pool).await.unwrap();
    assert!(trash().await.unwrap_err().contains("no trash"));
    sqlx::query("UPDATE workspaces SET trash_retention_days = 30").execute(&pool).await.unwrap();
    trash().await.unwrap();
    let kept: Vec<bool> = sqlx::query_scalar("SELECT deleted_at IS NOT NULL FROM pages_all WHERE id = ANY($1)").bind(vec![p, child]).fetch_all(&pool).await.unwrap();
    assert_eq!(kept, [true, true]);
    assert_eq!(trash().await.unwrap_err(), NOT_FOUND);
}

#[sqlx::test]
async fn a_client_writes_a_notebook_and_every_replaced_file_can_come_back(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    let made = w.json(&t, "create_project", json!({ "workspace_id": w.ws, "kind": "notebook", "title": "TP 1" })).await;
    let id = made["project_id"].clone();
    assert_eq!(made["files"][0]["path"], "notebook.ipynb");
    let write = |cells: Value| w.tool(&t, "write_notebook", json!({ "project_id": id, "cells": cells }));
    write(json!([{ "type": "text", "source": "# TP" }, { "type": "code", "source": "a = 1" }, { "type": "code", "source": "print(a)" }])).await.unwrap();
    // Sorties d'une personne : gardées pour la cellule inchangée, vidées pour la cellule corrigée.
    let raw: String = sqlx::query_scalar("SELECT content FROM project_files WHERE path = 'notebook.ipynb'").fetch_one(&pool).await.unwrap();
    let mut nb: Value = serde_json::from_str(&raw).unwrap();
    for i in [1, 2] {
        nb["cells"][i]["outputs"] = json!([{ "output_type": "stream", "name": "stdout", "text": "1" }]);
    }
    sqlx::query("UPDATE project_files SET content = $1 WHERE path = 'notebook.ipynb'").bind(nb.to_string()).execute(&pool).await.unwrap();
    w.tool(&t, "edit_project_file", json!({ "project_id": id, "path": "notebook.ipynb", "old_text": "a = 1", "new_text": "a = 2" })).await.unwrap();
    let read = w.json(&t, "read_project_file", json!({ "project_id": id, "path": "notebook.ipynb" })).await;
    let cells: Value = serde_json::from_str(read["content"].as_str().unwrap()).unwrap();
    assert_eq!(cells[1], json!({ "type": "code", "source": "a = 2", "has_outputs": false }));
    assert_eq!(cells[2]["has_outputs"], true);
    write(json!([{ "type": "code", "source": "print(a)" }])).await.unwrap();
    let read = w.json(&t, "read_project_file", json!({ "project_id": id, "path": "notebook.ipynb" })).await;
    assert!(read["content"].as_str().unwrap().contains("\"has_outputs\":true"), "{read}");
    // Fichier texte : écrit, retiré, puis restauré par la personne.
    let file = |name: &'static str, extra: Value| { let mut a = json!({ "project_id": id, "path": "data/a.csv" }); a.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone()); w.tool(&t, name, a) };
    file("write_project_file", json!({ "content": "x;1" })).await.unwrap();
    file("remove_project_file", json!({})).await.unwrap();
    assert!(file("read_project_file", json!({})).await.unwrap_err().contains("no such file"));
    let versions = format!("/api/projects/{}/versions", id.as_str().unwrap());
    let (_, list) = w.browser(w.ana, "GET", &versions, Value::Null).await;
    assert_eq!((list[0]["path"].as_str(), list[0]["via"].as_str(), list.as_array().unwrap().len()), (Some("data/a.csv"), Some("Claude"), 4), "{list}");
    assert_eq!(w.browser(w.ana, "POST", &format!("{versions}/{}/restore", list[0]["id"].as_str().unwrap()), json!({})).await.0, 204);
    assert!(file("read_project_file", json!({})).await.unwrap().contains("x;1"));
    // Refus : chemins hors du projet, fichiers envoyés, notebook écrit comme du texte.
    for (path, says) in [("../x.txt", "invalid"), ("photo.png", "not a text file"), ("autre.ipynb", "write_notebook")] {
        let e = w.tool(&t, "write_project_file", json!({ "project_id": id, "path": path, "content": "x" })).await.unwrap_err();
        assert!(e.contains(says), "{path}: {e}");
    }
}

#[sqlx::test]
async fn a_project_read_outside_looty_is_left_alone(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    let (p, id) = project(&w, "site", None).await;
    let calls = [("write_project_file", json!({ "project_id": id, "path": "notes.txt", "content": "x" })), ("edit_project_file", json!({ "project_id": id, "path": "notes.txt", "old_text": "avant", "new_text": "x" })), ("remove_project_file", json!({ "project_id": id, "path": "notes.txt" })), ("write_notebook", json!({ "project_id": id, "cells": [] })), ("compile_latex", json!({ "project_id": id }))];
    for sql in ["UPDATE projects SET published = TRUE", "UPDATE pages_all SET is_public = TRUE, share_token = gen_random_uuid()"] {
        sqlx::query(sql).execute(&pool).await.unwrap();
        for (name, args) in &calls {
            assert!(w.tool(&t, name, args.clone()).await.unwrap_err().contains("visible outside"), "{name}");
        }
        sqlx::query("UPDATE projects SET published = FALSE").execute(&pool).await.unwrap();
    }
    let content: String = sqlx::query_scalar("SELECT content FROM project_files WHERE project_id = $1").bind(id).fetch_one(&pool).await.unwrap();
    assert_eq!(content, "avant");
    // Un lecteur n'écrit pas, et un projet personnel est introuvable sans la case cochée.
    sqlx::query("UPDATE pages_all SET is_public = FALSE, share_token = NULL").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO page_permissions (page_id, user_id, role, inherit) VALUES ($1, $2, 'read', true)").bind(p).bind(w.ben).execute(&pool).await.unwrap();
    let ben = token(&pool, w.ben, "Claude", "mcp", &[w.ws], false).await;
    assert!(w.tool(&ben, "read_project_file", json!({ "project_id": id, "path": "notes.txt" })).await.is_ok());
    assert!(w.tool(&ben, calls[0].0, calls[0].1.clone()).await.unwrap_err().contains("does not have the right"));
    let (_, own) = project(&w, "latex", Some(w.ana)).await;
    for (name, args) in [("read_project_file", json!({ "project_id": own, "path": "notes.txt" })), ("write_project_file", json!({ "project_id": own, "path": "notes.txt", "content": "x" }))] {
        assert_eq!(w.tool(&t, name, args).await.unwrap_err(), NOT_FOUND);
    }
}

/// Page d'avant l'éditeur actuel, avec une formule et un tableau (#621) : lue sans trou, jamais réécrite à moitié.
#[sqlx::test]
async fn an_old_page_is_read_whole_and_not_rewritten_from_a_partial_reading(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    let p = page(&pool, w.ws, w.ana, "Ancienne", "", None).await;
    let html = r#"<p>Soit <span data-type="math-inline" latex="f"></span> un morphisme</p><table><tr><td>a</td></tr></table><img src="/uploads/x.png">"#;
    sqlx::query("UPDATE pages_all SET yjs_state = NULL, content = $2 WHERE id = $1").bind(p).bind(html).execute(&pool).await.unwrap();
    let read = w.json(&t, "read_page", json!({ "page_id": p })).await;
    assert_eq!(read["markdown"], "Soit $f$ un morphisme\n\n| a |\n| --- |\n\n[bloc non textuel : image]");
    assert_eq!(read["not_shown"], json!(["image"]));
    for (name, args) in [("edit_page", json!({ "page_id": p, "old_text": "un morphisme", "new_text": "x" })), ("rewrite_page", json!({ "page_id": p, "markdown": "x" })), ("append_to_page", json!({ "page_id": p, "markdown": "x" }))] {
        assert!(w.tool(&t, name, args).await.unwrap_err().contains("open it once"), "{name}");
    }
    let kept: String = sqlx::query_scalar("SELECT content FROM pages WHERE id = $1").bind(p).fetch_one(&pool).await.unwrap();
    assert_eq!(kept, html);
}

/// Un fichier envoyé, rattaché comme le ferait l'interface.
async fn image(w: &World, ws: Uuid, holder: Option<Uuid>, by: Uuid, bytes: &[u8]) -> String {
    let name = format!("{}.png", Uuid::new_v4());
    tokio::fs::create_dir_all(crate::upload::UPLOAD_DIR).await.unwrap();
    tokio::fs::write(std::path::Path::new(crate::upload::UPLOAD_DIR).join(&name), bytes).await.unwrap();
    sqlx::query("INSERT INTO upload_files (name, uploader_id, workspace_id, page_id) VALUES ($1, $2, $3, $4)").bind(&name).bind(by).bind(ws).bind(holder).execute(&w.pool).await.unwrap();
    name
}

#[sqlx::test]
async fn pages_are_listed_by_branch_with_their_size_and_date(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let under = async |title: &str, md: &str, parent: Option<Uuid>| {
        let p = page(&pool, w.ws, w.ana, title, md, None).await;
        sqlx::query("UPDATE pages_all SET parent_id = $2 WHERE id = $1").bind(p).bind(parent).execute(&pool).await.unwrap();
        p
    };
    let l2 = under("L2", "", None).await;
    let algebra = under("Algèbre", "abc $xy$", Some(l2)).await;
    let ch1 = under("Chapitre 1", "", Some(algebra)).await;
    under("Ailleurs", "x", None).await;
    let ids = |v: &Value| v["pages"].as_array().unwrap().iter().map(|p| p["page_id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(w.json(&t, "list_pages", json!({ "workspace_id": w.ws })).await["total"], 4);
    assert_eq!(w.json(&t, "list_pages", json!({ "workspace_id": w.ws, "depth": 1 })).await["total"], 2);
    let branch = w.json(&t, "list_pages", json!({ "workspace_id": w.ws, "parent_page_id": l2 })).await;
    assert_eq!(ids(&branch).into_iter().collect::<std::collections::HashSet<_>>(), [algebra.to_string(), ch1.to_string()].into());
    let direct = w.json(&t, "list_pages", json!({ "workspace_id": w.ws, "parent_page_id": l2, "depth": 1 })).await;
    assert_eq!((ids(&direct), &direct["pages"][0]["characters"]), (vec![algebra.to_string()], &json!(6)), "a formula counts");
    assert!(direct["pages"][0]["updated_at"].as_str().unwrap().ends_with('Z'));
    // Une page d'un autre espace ne sert pas de filtre, et n'existe pas si le jeton ne l'a pas.
    let far = page(&pool, w.other, w.ana, "Loin", "", None).await;
    assert_eq!(w.tool(&t, "list_pages", json!({ "workspace_id": w.ws, "parent_page_id": far })).await.unwrap_err(), NOT_FOUND);
}

#[sqlx::test]
async fn several_pages_are_read_at_once_each_within_reach(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    sqlx::query("UPDATE workspaces SET latex_preamble = $2 WHERE id = $1").bind(w.ws).bind("\\newcommand{\\ien}{[1,n]}").execute(&pool).await.unwrap();
    let a = page(&pool, w.ws, w.ana, "A", "Pour $i \\in \\ien$", None).await;
    let b = page(&pool, w.ws, w.ana, "B", &"é".repeat(59_990), None).await;
    let c = page(&pool, w.ws, w.ana, "C", "fin", None).await;
    let r = w.json(&t, "read_pages", json!({ "page_ids": [a, b, c] })).await;
    assert_eq!((r["pages"].as_array().unwrap().len(), &r["not_read"]), (2, &json!([c])));
    assert!(r["pages"][1]["next_start"].is_number() && r["latex_macros"].as_str().unwrap().contains("ien"));
    assert!(w.json(&t, "read_page", json!({ "page_id": c })).await.get("latex_macros").is_none());
    // Un seul identifiant hors de portée, et rien n'est lu.
    let secret = page(&pool, w.ws, w.ana, "Perso", "secret", Some(w.ana)).await;
    let far = page(&pool, w.other, w.ana, "Loin", "secret", None).await;
    for bad in [secret, far, Uuid::new_v4()] {
        assert_eq!(w.tool(&t, "read_pages", json!({ "page_ids": [a, bad] })).await.unwrap_err(), NOT_FOUND);
    }
    let both = token(&pool, w.ana, "Deux", "mcp", &[w.ws, w.other], false).await;
    assert!(w.tool(&both, "read_pages", json!({ "page_ids": [a, far] })).await.unwrap_err().contains("same workspace"));
    for bad in [json!([]), json!(a), json!([1]), json!(vec![a; 21])] {
        assert!(w.tool(&t, "read_pages", json!({ "page_ids": bad })).await.is_err());
    }
}

#[sqlx::test]
async fn an_image_is_shown_only_if_the_token_reaches_the_file_itself(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let p = page(&pool, w.ws, w.ana, "Schémas", "", None).await;
    let perso = page(&pool, w.ws, w.ana, "Perso", "", Some(w.ana)).await;
    let ok = image(&w, w.ws, Some(p), w.ana, b"PNG").await;
    let elsewhere = image(&w, w.other, None, w.ana, b"AUTRE").await;
    let hidden = image(&w, w.ws, Some(perso), w.ana, b"PERSO").await;
    let html = format!(r#"<p>x</p><img src="/uploads/{ok}" alt="Un graphe"><img src="/uploads/{elsewhere}"><img src="/uploads/{hidden}"><img src="https://example.org/a.png">"#);
    sqlx::query("UPDATE pages_all SET yjs_state = NULL, content = $2 WHERE id = $1").bind(p).bind(html).execute(&pool).await.unwrap();
    let read = w.json(&t, "read_page", json!({ "page_id": p })).await;
    assert_eq!((read["images"].as_array().unwrap().len(), &read["images"][0]["description"]), (4, &json!("Un graphe")));
    let auth = format!("Bearer {t}");
    let (_, body) = w.rpc(&[("authorization", &auth)], "tools/call", json!({ "name": "read_page_image", "arguments": { "page_id": p, "number": 1 } })).await;
    let content = &body["result"]["content"];
    assert_eq!((&content[1]["type"], &content[1]["mimeType"], &content[1]["data"]), (&json!("image"), &json!("image/png"), &json!("UE5H")));
    assert!(!content[0]["text"].as_str().unwrap().contains("UE5H"), "not twice");
    // Le fichier d'un autre espace, puis celui d'une page personnelle : la personne les lit, pas ce jeton.
    for n in [2, 3] {
        assert_eq!(w.tool(&t, "read_page_image", json!({ "page_id": p, "number": n })).await.unwrap_err(), NOT_FOUND);
    }
    assert!(w.tool(&t, "read_page_image", json!({ "page_id": p, "number": 4 })).await.unwrap_err().contains("outside Looty"));
    for n in [0, 5] {
        assert!(w.tool(&t, "read_page_image", json!({ "page_id": p, "number": n })).await.unwrap_err().contains("4 image"));
    }
}

#[sqlx::test]
async fn several_pages_are_created_with_their_hierarchy_or_none(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let pages = json!([{ "title": "L2" }, { "title": "Algèbre", "markdown": "# Plan\n\n$x$", "under": 1 }, { "title": "Groupes", "under": 2 }, { "title": "À part" }]);
    let args = json!({ "workspace_id": w.ws, "pages": pages });
    // Sans accord, rien.
    assert!(w.tool(&t, "create_pages", args.clone()).await.unwrap_err().contains("/agreement/"));
    w.agree(w.ana, &t, w.ws, 60).await;
    let count = async || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM pages").fetch_one(&pool).await.unwrap();
    // Une erreur dans la liste, et aucune page n'est créée.
    for (bad, why) in [
        (json!([{ "title": "A" }, { "title": "B", "under": 2 }]), "page 2"),
        (json!([{ "title": "A" }, { "title": " " }]), "page 2"),
        (json!([]), "1 to 30"),
        (json!([{ "title": "A", "parent_page_id": Uuid::new_v4() }]), "unknown field"),
        (json!((0..31).map(|_| json!({ "title": "A" })).collect::<Vec<_>>()), "1 to 30"),
    ] {
        let e = w.tool(&t, "create_pages", json!({ "workspace_id": w.ws, "pages": bad })).await.unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    assert_eq!(count().await, 0);
    let r = w.json(&t, "create_pages", args).await;
    let id = |n: usize| r["pages"][n]["page_id"].as_str().unwrap().to_string();
    assert!(r.get("not_created").is_none());
    let parents: Vec<(String, Option<String>)> = sqlx::query_as("SELECT id::text, parent_id::text FROM pages ORDER BY created_at").fetch_all(&pool).await.unwrap();
    assert_eq!(parents, vec![(id(0), None), (id(1), Some(id(0))), (id(2), Some(id(1))), (id(3), None)]);
    assert_eq!(w.json(&t, "read_page", json!({ "page_id": id(1) })).await["markdown"], "# Plan\n\n$x$");
}

#[sqlx::test]
async fn a_training_is_checked_item_by_item_and_shared_with_the_workspace(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    let good = json!({ "type": "single", "prompt": "Ordre de $S_3$ ?", "choices": [{ "id": "a", "text": "6" }, { "id": "b", "text": "3" }], "answer": { "choice": "a" }, "explanation": "$3!$" });
    let make = async |kind: &str, items: Value| w.tool(&t, "create_training", json!({ "workspace_id": w.ws, "title": "Groupes", "kind": kind, "items": items })).await;
    let mut wrong = good.clone();
    wrong["answer"] = json!({ "choice": "z" });
    assert!(make("qcm", json!([good, wrong])).await.unwrap_err().contains("item 2: the answer"));
    assert!(make("flashcards", json!([good])).await.unwrap_err().contains("allowed: flashcard"));
    assert!(make("qcm", json!([])).await.is_err());
    let set = serde_json::from_str::<Value>(&make("qcm", json!([good])).await.unwrap()).unwrap()["training_id"].as_str().unwrap().to_string();
    let private: Option<Uuid> = sqlx::query_scalar("SELECT private_to FROM study_sets WHERE id::text = $1").bind(&set).fetch_one(&pool).await.unwrap();
    assert_eq!(private, None);
    // Un entraînement personnel n'existe pas pour ce jeton.
    let perso: Uuid = sqlx::query_scalar("INSERT INTO study_sets (owner_id, workspace_id, private_to, position, title, kind) VALUES ($1, $2, $1, 1, 'Perso', 'qcm') RETURNING id").bind(w.ana).bind(w.ws).fetch_one(&pool).await.unwrap();
    let list = w.json(&t, "list_trainings", json!({ "workspace_id": w.ws })).await;
    assert_eq!((list["trainings"].as_array().unwrap().len(), &list["trainings"][0]["training_id"]), (1, &json!(set)));

    // Dans un portail : relié, aperçu, puis sorti.
    let portal = w.json(&t, "create_portal", json!({ "workspace_id": w.ws, "title": "L2" })).await["portal_id"].clone();
    assert_eq!(w.tool(&t, "link_training_to_portal", json!({ "portal_id": portal, "training_id": perso })).await.unwrap_err(), NOT_FOUND);
    let home = w.json(&t, "create_page", json!({ "workspace_id": w.ws, "parent_page_id": portal, "title": "Accueil", "markdown": "Bonjour" })).await["page_id"].clone();
    w.json(&t, "link_training_to_portal", json!({ "portal_id": portal, "training_id": set })).await;
    let p = w.json(&t, "read_portal", json!({ "portal_id": portal })).await;
    let item = |p: &Value, kind: &str| p["items"].as_array().unwrap().iter().find(|i| i["kind"] == kind).map(|i| i["item_id"].clone());
    let see = w.json(&t, "preview_portal", json!({ "portal_id": portal })).await;
    assert_eq!((see["items"].as_array().unwrap().len(), &see["items"][0]["status"], &see["changes"]), (2, &json!("new"), &json!(true)));
    // L'accueil doit être dans le portail ; ni le logo ni le CSS ne se règlent d'ici.
    let outside = page(&pool, w.ws, w.ana, "Dehors", "", None).await;
    assert!(w.tool(&t, "set_portal_look", json!({ "portal_id": portal, "home_page_id": outside })).await.unwrap_err().contains("page of the portal"));
    assert!(w.tool(&t, "set_portal_look", json!({ "portal_id": portal, "css": "x" })).await.unwrap_err().contains("unknown argument"));
    let look = w.json(&t, "set_portal_look", json!({ "portal_id": portal, "home_page_id": home, "theme": "sumi", "menu": "top" })).await["look"].clone();
    assert_eq!((&look["home"], &look["theme"], &look["menu"], &look["footer"], &look["tiles"]), (&json!("page"), &json!("sumi"), &json!("top"), &json!(""), &json!("flat")));
    let look = w.json(&t, "set_portal_look", json!({ "portal_id": portal, "home": "tiles", "tiles": "tree" })).await["look"].clone();
    assert_eq!((&look["home"], &look["tiles"]), (&json!("tiles"), &json!("tree")));
    assert!(w.tool(&t, "set_portal_look", json!({ "portal_id": portal, "tiles": "grid" })).await.is_err());
    // Une page écrite pour le portail n'a pas d'autre place : elle ne se détache pas.
    assert!(w.tool(&t, "unlink_portal_item", json!({ "portal_id": portal, "item_id": item(&p, "page").unwrap() })).await.unwrap_err().contains("Hide it"));
    w.json(&t, "unlink_portal_item", json!({ "portal_id": portal, "item_id": item(&p, "study").unwrap() })).await;
    let p = w.json(&t, "read_portal", json!({ "portal_id": portal })).await;
    assert!(item(&p, "study").is_none());
    let kept: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM study_sets WHERE id::text = $1 AND deleted_at IS NULL)").bind(&set).fetch_one(&pool).await.unwrap();
    assert!(kept, "the training itself stays");
}

#[sqlx::test]
async fn faulty_formulas_are_reported_before_and_after_writing(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    sqlx::query("UPDATE workspaces SET latex_preamble = $2 WHERE id = $1").bind(w.ws).bind("\\newcommand{\\ien}{[1,n]}").execute(&pool).await.unwrap();
    let p = page(&pool, w.ws, w.ana, "Page", "$\\def\\al{a} \\al$\n\nFin", None).await;
    let check = async |md: &str, on: Option<Uuid>| w.json(&t, "check_page_text", json!({ "workspace_id": w.ws, "markdown": md, "page_id": on })).await["problems"].as_array().unwrap().len();
    assert_eq!((check("$\\ien$ et $\\al$", None).await, check("$\\ien$ et $\\al$", Some(p)).await), (1, 0), "the page's macros count");
    let far = page(&pool, w.other, w.ana, "Loin", "", None).await;
    assert_eq!(w.tool(&t, "check_page_text", json!({ "workspace_id": w.ws, "markdown": "x", "page_id": far })).await.unwrap_err(), NOT_FOUND);
    w.agree(w.ana, &t, w.ws, 60).await;
    let r = w.json(&t, "append_to_page", json!({ "page_id": p, "markdown": "$\\al$ puis $\\frac{1$" })).await;
    assert_eq!(r["changed"], true, "a warning, not a refusal");
    assert!(r["problems"][0].as_str().unwrap().contains("never closed") && r["problems"].as_array().unwrap().len() == 1, "{r}");
    assert!(w.json(&t, "edit_page", json!({ "page_id": p, "old_text": "Fin", "new_text": "$\\al$" })).await.get("problems").is_none());
    let r = w.json(&t, "create_pages", json!({ "workspace_id": w.ws, "pages": [{ "title": "A" }, { "title": "B", "markdown": "$\\zz$" }] })).await;
    assert!(r["problems"][0].as_str().unwrap().starts_with("page 2, formula"), "{r}");
}

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];

#[sqlx::test]
async fn an_image_goes_where_asked_by_content_or_by_a_one_time_address(pool: PgPool) {
    use base64::Engine;
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let agreement = w.agree(w.ana, &t, w.ws, 60).await;
    let _ = agreement;
    let p = page(&pool, w.ws, w.ana, "Schémas", "Un\n\nDeux", None).await;
    let b64 = base64::engine::general_purpose::STANDARD.encode(PNG);
    w.json(&t, "add_image_to_page", json!({ "page_id": p, "description": "Noyau", "after_text": "Un", "image_base64": b64 })).await;
    let read = w.json(&t, "read_page", json!({ "page_id": p })).await;
    assert_eq!((&read["markdown"], &read["images"][0]), (&json!("Un\n\n[bloc non textuel : image]\n\nDeux"), &json!({ "number": 1, "description": "Noyau", "type": "image/png" })));
    let auth = format!("Bearer {t}");
    let (_, body) = w.rpc(&[("authorization", &auth)], "tools/call", json!({ "name": "read_page_image", "arguments": { "page_id": p } })).await;
    assert_eq!(body["result"]["content"][1]["data"], json!(b64), "sent, then seen");
    // Refus dits avant tout : passage absent, contenu qui n'est pas une image, page publique.
    for (args, why) in [
        (json!({ "page_id": p, "description": "x", "after_text": "Trois", "image_base64": b64 }), "old_text"),
        (json!({ "page_id": p, "description": "x", "image_base64": "PHN2Zz4=" }), "only PNG"),
        (json!({ "page_id": p, "description": " ", "image_base64": b64 }), "description is required"),
    ] {
        let e = w.tool(&t, "add_image_to_page", args).await.unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    // Fichier déposé à part, une seule fois.
    let put = async |url: &str, bytes: &'static [u8]| {
        let path = url.strip_prefix("http://localhost:3000").unwrap().to_string();
        w.send(HttpRequest::builder().method("PUT").uri(path).body(Body::from(bytes)).unwrap()).await.0
    };
    let ask = async || w.json(&t, "add_image_to_page", json!({ "page_id": p, "description": "Fin" })).await["upload_url"].as_str().unwrap().to_string();
    let url = ask().await;
    assert_eq!(put(&url, b"<svg/>").await, 400, "not an image: the address still works");
    assert_eq!((put(&url, PNG).await, put(&url, PNG).await), (201, 404));
    assert_eq!(put("http://localhost:3000/api/mcp/images/devine", PNG).await, 404);
    assert_eq!(w.json(&t, "read_page", json!({ "page_id": p })).await["images"].as_array().unwrap().len(), 2);
    let signed: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM page_revisions WHERE page_id = $1)").bind(p).fetch_one(&pool).await.unwrap();
    assert!(signed);
    // L'accord a pris fin entre la demande et le dépôt, ou la page est devenue publique : rien n'entre.
    let url = ask().await;
    sqlx::query("UPDATE pages_all SET is_public = TRUE, share_token = gen_random_uuid() WHERE id = $1").bind(p).execute(&pool).await.unwrap();
    assert_eq!(put(&url, PNG).await, 409);
    assert!(w.tool(&t, "add_image_to_page", json!({ "page_id": p, "description": "x", "image_base64": b64 })).await.unwrap_err().contains("public link"));
    sqlx::query("UPDATE pages_all SET is_public = FALSE WHERE id = $1").bind(p).execute(&pool).await.unwrap();
    let url = ask().await;
    sqlx::query("UPDATE mcp_agreements SET expires_at = NOW() - interval '1 minute'").execute(&pool).await.unwrap();
    assert_eq!(put(&url, PNG).await, 409);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM upload_files WHERE page_id = $1").bind(p).fetch_one(&pool).await.unwrap();
    assert_eq!(left, 2, "nothing left of the refused ones");
}

#[sqlx::test]
async fn a_drawing_in_svg_is_read_as_its_source(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let p = page(&pool, w.ws, w.ana, "Schéma", "", None).await;
    let png = image(&w, w.ws, Some(p), w.ana, b"<svg><text>Noyau</text></svg>").await;
    let svg = png.replace(".png", ".svg");
    let dir = std::path::Path::new(crate::upload::UPLOAD_DIR);
    tokio::fs::rename(dir.join(&png), dir.join(&svg)).await.unwrap();
    sqlx::query("UPDATE upload_files SET name = $2 WHERE name = $1").bind(&png).bind(&svg).execute(&pool).await.unwrap();
    sqlx::query("UPDATE pages_all SET yjs_state = NULL, content = $2 WHERE id = $1").bind(p).bind(format!(r#"<img src="/uploads/{svg}">"#)).execute(&pool).await.unwrap();
    assert_eq!(w.json(&t, "read_page", json!({ "page_id": p })).await["images"][0]["type"], "image/svg+xml");
    assert_eq!(w.json(&t, "read_page_image", json!({ "page_id": p })).await["svg"], "<svg><text>Noyau</text></svg>");
    // Long : par morceaux, que l'on remet bout à bout.
    let long = format!("<svg>{}</svg>", "<path d=\"M0 0\"/>".repeat(9000));
    tokio::fs::write(dir.join(&svg), &long).await.unwrap();
    let (mut all, mut start) = (String::new(), json!(0));
    for _ in 0..5 {
        let part = w.json(&t, "read_page_image", json!({ "page_id": p, "start": start })).await;
        all.push_str(part["svg"].as_str().unwrap());
        assert_eq!(part["total_chars"], long.chars().count());
        match part.get("next_start") {
            Some(n) => start = n.clone(),
            None => break,
        }
    }
    assert_eq!(all, long);
}

#[sqlx::test]
async fn a_correction_reports_only_the_problems_it_brings(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    let p = page(&pool, w.ws, w.ana, "Cours", "Avant \\foo ici.\n\n$$\nx = 1\n$$\n\n:::tip Lemme\nun\n:::", None).await;
    // Un passage pris dans une formule ou un encadré : la page entière reste correcte.
    for (old, new) in [("x = 1", "x = 2\ny = 3"), ("un", "deux\n\ntrois")] {
        let v = w.json(&t, "edit_page", json!({ "page_id": p, "old_text": old, "new_text": new })).await;
        assert!(v.get("problems").is_none(), "{v}");
    }
    // Un défaut déjà là n'est pas redit ; un nouveau l'est.
    let v = w.json(&t, "edit_page", json!({ "page_id": p, "old_text": "x = 2", "new_text": "\\frac{1}{2" })).await;
    assert_eq!(v["problems"].as_array().map(Vec::len), Some(1), "{v}");
    assert!(v["problems"][0].as_str().unwrap().contains("never closed"));
}

#[sqlx::test]
async fn a_project_image_and_one_branch_of_a_large_portal_are_read(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let (_, project) = project(&w, "notebook", None).await;
    let png = image(&w, w.ws, None, w.ana, b"PNG").await;
    sqlx::query("INSERT INTO project_files (project_id, path, blob_path, mime, size) VALUES ($1, 'images/exo1.png', $2, 'image/png', 3), ($1, 'data.bin', $2, 'application/octet-stream', 3)").bind(project).bind(&png).execute(&pool).await.unwrap();
    let auth = format!("Bearer {t}");
    let (_, body) = w.rpc(&[("authorization", &auth)], "tools/call", json!({ "name": "read_project_file", "arguments": { "project_id": project, "path": "images/exo1.png" } })).await;
    assert_eq!((&body["result"]["content"][1]["mimeType"], &body["result"]["content"][1]["data"]), (&json!("image/png"), &json!("UE5H")), "{body}");
    assert!(w.tool(&t, "read_project_file", json!({ "project_id": project, "path": "data.bin" })).await.unwrap_err().contains("not a text file"));
    // Portail : une branche, ou une ligne courte par élément.
    w.agree(w.ana, &t, w.ws, 60).await;
    let (site, _) = portal(&w, w.ana, "L2", None).await;
    let s1 = w.json(&t, "add_portal_section", json!({ "portal_id": site, "title": "S1" })).await["item"]["item_id"].clone();
    let s2 = w.json(&t, "add_portal_section", json!({ "portal_id": site, "title": "S2", "inside_item_id": s1 })).await["item"]["item_id"].clone();
    w.json(&t, "add_portal_section", json!({ "portal_id": site, "title": "S3", "inside_item_id": s2 })).await;
    w.json(&t, "add_portal_section", json!({ "portal_id": site, "title": "Ailleurs" })).await;
    let branch = w.json(&t, "read_portal", json!({ "portal_id": site, "item_id": s1 })).await;
    let titles: Vec<&str> = branch["items"].as_array().unwrap().iter().map(|i| i["title"].as_str().unwrap()).collect();
    assert_eq!((titles, &branch["item_count"]), (vec!["S1", "S2", "S3"], &json!(5)));
    let short = w.json(&t, "read_portal", json!({ "portal_id": site, "compact": true })).await;
    let accueil = short["items"].as_array().unwrap().iter().find(|i| i["title"] == "Accueil").unwrap();
    assert_eq!(accueil.as_object().unwrap().keys().collect::<Vec<_>>(), ["item_id", "kind", "title"]);
    let (_, foreign) = portal(&w, w.ana, "Autre", None).await;
    assert_eq!(w.tool(&t, "read_portal", json!({ "portal_id": site, "item_id": foreign })).await.unwrap_err(), NOT_FOUND);
}

#[sqlx::test]
async fn pages_are_created_straight_into_a_section_of_a_portal(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    w.agree(w.ana, &t, w.ws, 60).await;
    let (site, _) = portal(&w, w.ana, "L2", None).await;
    let made = w.json(&t, "add_portal_section", json!({ "portal_id": site, "title": "Semestre 1" })).await;
    // Seul l'élément touché revient.
    assert_eq!((&made["item"]["title"], &made["item_count"]), (&json!("Semestre 1"), &json!(2)));
    assert!(made.get("items").is_none());
    let section = made["item"]["item_id"].clone();
    let one = w.json(&t, "create_page", json!({ "workspace_id": w.ws, "title": "Cours", "markdown": "x", "inside_item_id": section })).await;
    let many = w.json(&t, "create_pages", json!({ "workspace_id": w.ws, "inside_item_id": section, "pages": [{ "title": "TD" }, { "title": "TD 1", "under": 1 }, { "title": "Annales" }] })).await;
    let tp = w.json(&t, "create_project", json!({ "workspace_id": w.ws, "kind": "notebook", "title": "TP", "inside_item_id": section })).await;
    assert_eq!(many["item_ids"].as_array().unwrap().len(), 2);
    let items = w.json(&t, "read_portal", json!({ "portal_id": site })).await["items"].clone();
    let tree: Vec<(String, Value)> = items.as_array().unwrap().iter().map(|i| (i["title"].as_str().unwrap().to_string(), i["inside_item_id"].clone())).collect();
    let td = many["item_ids"][0].clone();
    assert_eq!(tree, vec![("Accueil".into(), Value::Null), ("Semestre 1".into(), Value::Null), ("Cours".into(), section.clone()), ("TD".into(), section.clone()), ("TD 1".into(), td), ("Annales".into(), section.clone()), ("TP".into(), section.clone())]);
    let own: bool = sqlx::query_scalar("SELECT parent_id = $2 FROM pages WHERE id::text = $1").bind(one["page_id"].as_str()).bind(site).fetch_one(&pool).await.unwrap();
    assert!(own, "a page of the portal");
    let moved = w.json(&t, "arrange_portal_item", json!({ "portal_id": site, "item_id": tp["item_id"], "after_item_id": one["item_id"] })).await;
    assert_eq!((&moved["item"]["title"], moved.get("items")), (&json!("TP"), None));
    assert!(w.tool(&t, "create_page", json!({ "workspace_id": w.ws, "title": "x", "markdown": "x", "inside_item_id": section, "parent_page_id": site })).await.unwrap_err().contains("either"));
    // L'élément d'un portail hors de portée n'existe pas.
    let (_, hidden) = portal(&w, w.ana, "Perso", Some(w.ana)).await;
    assert_eq!(w.tool(&t, "create_page", json!({ "workspace_id": w.ws, "title": "x", "markdown": "x", "inside_item_id": hidden })).await.unwrap_err(), NOT_FOUND);
}

/// Retour d'usage du 2026-12-28 (#621) : un énoncé de TD qui n'est qu'un PDF, un graphe dessiné, un fichier trop long.
#[sqlx::test]
async fn a_pdf_and_a_drawing_of_a_page_are_read_as_text(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let p = page(&pool, w.ws, w.ana, "TD 3", "", None).await;
    let pdf = image(&w, w.ws, Some(p), w.ana, &crate::extract::fixtures::pdf(&["Exercice 1 sur les graphes", "Exercice 2 sur les arbres"])).await;
    let pdf_name = pdf.replace(".png", ".pdf");
    std::fs::rename(std::path::Path::new(crate::upload::UPLOAD_DIR).join(&pdf), std::path::Path::new(crate::upload::UPLOAD_DIR).join(&pdf_name)).unwrap();
    sqlx::query("UPDATE upload_files SET name = $2 WHERE name = $1").bind(&pdf).bind(&pdf_name).execute(&pool).await.unwrap();
    let hidden = image(&w, w.other, None, w.ana, b"%PDF-").await;
    let scene = r#"{"elements":[{"id":"a","type":"ellipse","x":0,"y":0},{"id":"ta","type":"text","containerId":"a","text":"s","x":0,"y":0},{"id":"b","type":"ellipse","x":9,"y":0},{"id":"tb","type":"text","containerId":"b","text":"t","x":9,"y":0},{"id":"e","type":"arrow","x":0,"y":0,"startBinding":{"elementId":"a"},"endBinding":{"elementId":"b"},"endArrowhead":"arrow"}]}"#;
    let html = format!(r#"<p>Énoncé</p><div data-type="pdf" data-src="/uploads/{pdf_name}" data-name="td3.pdf"></div><div data-type="excalidraw" data-scene='{scene}'></div><div data-type="pdf" data-src="/uploads/{hidden}" data-name="x.pdf"></div><div data-type="pdf" data-src="https://example.org/a.pdf" data-name="loin.pdf"></div><img src="https://example.org/a.png">"#);
    sqlx::query("UPDATE pages_all SET yjs_state = NULL, content = $2 WHERE id = $1").bind(p).bind(html).execute(&pool).await.unwrap();
    let read = w.json(&t, "read_page", json!({ "page_id": p })).await;
    assert_eq!(read["attachments"], json!([
        { "number": 1, "type": "pdf", "name": "td3.pdf" }, { "number": 2, "type": "drawing", "name": "" },
        { "number": 3, "type": "pdf", "name": "x.pdf" }, { "number": 4, "type": "pdf", "name": "loin.pdf", "outside_looty": true },
    ]));
    assert_eq!(read["images"][0]["outside_looty"], true);
    let one = w.json(&t, "read_page_attachment", json!({ "page_id": p })).await;
    assert!(one["text"].as_str().unwrap().contains("--- page 2 ---\nExercice 2 sur les arbres"), "{one}");
    let two = w.json(&t, "read_page_attachment", json!({ "page_id": p, "number": 2 })).await;
    assert!(two["text"].as_str().unwrap().contains("- s → t"), "{two}");
    // Le même dessin en image, pour ce que les mots ne disent pas.
    let auth = format!("Bearer {t}");
    let (_, seen) = w.rpc(&[("authorization", &auth)], "tools/call", json!({ "name": "read_page_attachment", "arguments": { "page_id": p, "number": 2, "as_png": true } })).await;
    assert_eq!(seen["result"]["content"][1]["mimeType"], "image/png", "{seen}");
    assert_eq!(w.tool(&t, "read_page_attachment", json!({ "page_id": p, "number": 3 })).await.unwrap_err(), NOT_FOUND);
    assert!(w.tool(&t, "read_page_attachment", json!({ "page_id": p, "number": 4 })).await.unwrap_err().contains("outside Looty"));
    assert!(w.tool(&t, "read_page_attachment", json!({ "page_id": p, "number": 5 })).await.unwrap_err().contains("4 attachment"));
    // La même page, lue seule ou avec d'autres : le même texte, retours à la ligne compris.
    let matrix = page(&pool, w.ws, w.ana, "Matrice", "$$\n\\begin{pmatrix}\n1 & 0 \\\\\n0 & 1\n\\end{pmatrix}\n$$\n\n**Cas $n=0$.**", None).await;
    let alone = w.json(&t, "read_page", json!({ "page_id": matrix })).await["markdown"].clone();
    assert_eq!(w.json(&t, "read_pages", json!({ "page_ids": [p, matrix] })).await["pages"][1]["markdown"], alone);
    assert_eq!(alone, "$$\n\\begin{pmatrix}\n1 & 0 \\\\\n0 & 1\n\\end{pmatrix}\n$$\n\n**Cas $n=0$.**");
    // Fichier de projet par morceaux de la taille demandée.
    let (_, project) = project(&w, "site", None).await;
    sqlx::query("UPDATE project_files SET content = $2 WHERE project_id = $1").bind(project).bind("é".repeat(2500)).execute(&pool).await.unwrap();
    let part = w.json(&t, "read_project_file", json!({ "project_id": project, "path": "notes.txt", "length": 1000, "start": 2000 })).await;
    assert_eq!((part["content"].as_str().unwrap().chars().count(), &part["total_chars"], part.get("next_start")), (500, &json!(2500), None));
    assert_eq!(w.json(&t, "read_project_file", json!({ "project_id": project, "path": "notes.txt", "length": 1000 })).await["next_start"], 1000);
}

/// Retour d'usage du 2026-12-29 (#621).
#[sqlx::test]
async fn untyped_project_images_and_drawings_linked_from_a_page_are_read(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let auth = format!("Bearer {t}");
    let picture = async |args: Value| {
        let (_, b) = w.rpc(&[("authorization", &auth)], "tools/call", json!({ "name": args["tool"], "arguments": args["args"] })).await;
        (b["result"]["content"][1]["mimeType"].clone(), b["result"]["content"][0]["text"].as_str().unwrap_or("").to_string())
    };
    // Image de projet rangée sans type : reconnue à ses premiers octets.
    let (_, project) = project(&w, "notebook", None).await;
    let png = image(&w, w.ws, None, w.ana, b"\x89PNG\r\n\x1a\n...").await;
    let blob = png.replace(".png", "");
    std::fs::rename(std::path::Path::new(crate::upload::UPLOAD_DIR).join(&png), std::path::Path::new(crate::upload::UPLOAD_DIR).join(&blob)).unwrap();
    sqlx::query("INSERT INTO project_files (project_id, path, blob_path, mime, size) VALUES ($1, 'images/exo1.png', $2, 'application/octet-stream', 11), ($1, 'scan', $2, 'application/octet-stream', 11)").bind(project).bind(&blob).execute(&pool).await.unwrap();
    for path in ["images/exo1.png", "scan"] {
        assert_eq!(picture(json!({ "tool": "read_project_file", "args": { "project_id": project, "path": path } })).await.0, "image/png", "{path}");
    }
    // Dessin SVG lié depuis le texte d'une page : listé, lu en source ou dessiné.
    let p = page(&pool, w.ws, w.ana, "Notes", "", None).await;
    let svg = image(&w, w.ws, Some(p), w.ana, br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><circle cx="10" cy="10" r="8"/></svg>"#).await;
    let svg_name = svg.replace(".png", ".svg");
    std::fs::rename(std::path::Path::new(crate::upload::UPLOAD_DIR).join(&svg), std::path::Path::new(crate::upload::UPLOAD_DIR).join(&svg_name)).unwrap();
    sqlx::query("UPDATE upload_files SET name = $2 WHERE name = $1").bind(&svg).bind(&svg_name).execute(&pool).await.unwrap();
    let html = format!(r#"<p>Voir <a href="/uploads/{svg_name}">le schéma</a>, <a href="http://localhost:3000/uploads/{svg_name}">encore</a> et <a href="/uploads/x.zip">l'archive</a>.</p>"#);
    sqlx::query("UPDATE pages_all SET yjs_state = NULL, content = $2 WHERE id = $1").bind(p).bind(html).execute(&pool).await.unwrap();
    let read = w.json(&t, "read_page", json!({ "page_id": p })).await;
    assert_eq!(read["attachments"], json!([{ "number": 1, "type": "image", "name": "le schéma" }]), "{read}");
    let source = w.json(&t, "read_page_attachment", json!({ "page_id": p })).await;
    assert!(source["svg"].as_str().unwrap().contains("<circle"), "{source}");
    let (mime, text) = picture(json!({ "tool": "read_page_attachment", "args": { "page_id": p, "as_png": true } })).await;
    assert_eq!(mime, "image/png", "{text}");
    assert!(text.contains("white background"));
    // Écrit dans l'éditeur : le lien est une marque du texte.
    let q = page(&pool, w.ws, w.ana, "Notes 2", &format!("Voir [le schéma](/uploads/{svg_name})"), None).await;
    assert_eq!(w.json(&t, "read_page", json!({ "page_id": q })).await["attachments"][0]["type"], "image");
}

/// Pages importées (#621) : adresse sans `/` au début, ou image Markdown restée du texte, dont le fichier n'est pas venu.
#[sqlx::test]
async fn relative_addresses_are_followed_and_a_missing_file_is_said_missing(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let p = page(&pool, w.ws, w.ana, "Polynômes", "", None).await;
    let png = image(&w, w.ws, Some(p), w.ana, b"\x89PNG\r\n\x1a\n...").await;
    let lost = "uploads/a231d505/b7/shapes%20at%2024-10-03%2008.14.51.svg";
    let html = format!(r#"<p>![]({lost})</p><p>![Schéma](uploads/{png}) et ![ailleurs](https://example.org/a.png)</p><img src="uploads/{png}" alt="Photo">"#);
    sqlx::query("UPDATE pages_all SET yjs_state = NULL, content = $2 WHERE id = $1").bind(p).bind(html).execute(&pool).await.unwrap();
    let listed = json!([{ "number": 1, "type": "image", "name": "shapes at 24-10-03 08.14.51.svg", "missing": true }, { "number": 2, "type": "image", "name": "Schéma" }]);
    let read = w.json(&t, "read_page", json!({ "page_id": p })).await;
    assert_eq!((&read["attachments"], &read["images"]), (&listed, &json!([{ "number": 1, "description": "Photo", "type": "image/png" }])));
    assert!(w.tool(&t, "read_page_attachment", json!({ "page_id": p, "as_png": true })).await.unwrap_err().contains("does not have it"));
    let auth = format!("Bearer {t}");
    for (tool, args) in [("read_page_attachment", json!({ "page_id": p, "number": 2 })), ("read_page_image", json!({ "page_id": p }))] {
        let (_, b) = w.rpc(&[("authorization", &auth)], "tools/call", json!({ "name": tool, "arguments": args })).await;
        assert_eq!(b["result"]["content"][1]["mimeType"], "image/png", "{tool}: {b}");
    }
    // La même page ouverte dans l'éditeur : le texte est dans l'état Yjs.
    let q = page(&pool, w.ws, w.ana, "Polynômes 2", "", None).await;
    let state = crate::ai_pages::blocks_to_state(&[crate::ai_pages::Block::Para(vec![crate::ai_pages::Inline::Text(format!("![]({lost}) ![Schéma](uploads/{png})"), vec![])])]);
    sqlx::query("UPDATE pages_all SET yjs_state = $2 WHERE id = $1").bind(q).bind(state).execute(&pool).await.unwrap();
    assert_eq!(w.json(&t, "read_page", json!({ "page_id": q })).await["attachments"], listed);
    // Un chemin qui sort du dossier des envois n'est jamais ouvert.
    sqlx::query("UPDATE pages_all SET yjs_state = NULL, content = '<a href=\"uploads/..%2F..%2Fsecret.png\">x</a>' WHERE id = $1").bind(q).execute(&pool).await.unwrap();
    assert_eq!(w.json(&t, "read_page", json!({ "page_id": q })).await["attachments"][0]["missing"], true);
}

#[sqlx::test]
async fn a_new_request_says_when_the_previous_agreement_ended(pool: PgPool) {
    let w = world(&pool).await;
    let t = token(&pool, w.ana, "Claude", "mcp", &[w.ws], false).await;
    let write = json!({ "workspace_id": w.ws, "title": "x", "markdown": "x" });
    assert!(!w.tool(&t, "create_page", write.clone()).await.unwrap_err().contains("previous agreement"));
    w.agree(w.ana, &t, w.ws, 60).await;
    sqlx::query("UPDATE mcp_agreements SET expires_at = '2026-12-29 03:38:00+00' WHERE status = 'active'").execute(&pool).await.unwrap();
    let e = w.tool(&t, "create_page", write.clone()).await.unwrap_err();
    assert!(e.contains("The previous agreement ended at 2026-12-29 03:38 UTC"), "{e}");
    sqlx::query("UPDATE mcp_agreements SET status = 'stopped', decided_at = '2026-12-29 01:00:00+00', expires_at = NOW() + interval '1 hour' WHERE status = 'active'").execute(&pool).await.unwrap();
    assert!(w.tool(&t, "create_page", write).await.unwrap_err().contains("stopped the previous agreement at 2026-12-29 01:00"));
}
