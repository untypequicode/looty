//! Liaison GitHub (ADR 0026) contre un faux GitHub local : auteur des actions, droits, import, webhooks.

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, Request, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Form, Json, Router,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use time::{Duration, OffsetDateTime};
use tower::ServiceExt;
use tower_sessions::session::{Id, Record};
use tower_sessions::SessionStore;
use uuid::Uuid;

use crate::access::SESSION_USER_KEY;
use crate::github_sync::{issue_event, sync_board};

/// Clé générée pour ces tests, sans l'en-tête PEM que les détecteurs de secrets signalent.
const KEY: &str = include_str!("github_test_key.b64");
const REPO: &str = "acme/site";

/// Un dépôt du faux GitHub.
#[derive(Default)]
struct Hub {
    id: i64,
    name: &'static str,
    issues: BTreeMap<i64, Value>,
    writers: Vec<String>,
    installed: bool,
    down: bool,
    no_issues: bool,
    stale: bool,
    slow: bool,
    patches: Vec<(String, i64, String)>,
    created: Vec<(String, Value)>,
    refreshes: Vec<String>,
    queries: Vec<String>,
    events: HashMap<i64, Value>,
    labels: Vec<String>,
    comments: BTreeMap<i64, Value>,
    /// Issues dont les commentaires ne se lisent pas, et le code renvoyé.
    unreadable: HashMap<i64, u16>,
    comment_reads: Vec<i64>,
    /// Événements que reçoit l'application ; `None` : GitHub n'en dit rien.
    app_events: Option<Value>,
    /// Fil du dépôt : issues dont la parente a changé.
    moves: Vec<Value>,
    /// La liste des issues modifiées est vide.
    quiet: bool,
    /// Actions sur les étiquettes et les personnes : « ana POST labels bug ».
    changes: Vec<String>,
}
type Fake = Arc<Mutex<Hub>>;

impl Hub {
    fn reads(&self, headers: &HeaderMap) -> bool {
        who(headers) == format!("install-{}", self.id)
    }
}

fn who(headers: &HeaderMap) -> String {
    headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or_default().to_string()
}

fn person(headers: &HeaderMap) -> Option<String> {
    who(headers).strip_prefix("t-").map(str::to_string)
}

fn code(s: u16) -> Response {
    (StatusCode::from_u16(s).unwrap(), Json(json!({ "message": "no" }))).into_response()
}

fn login_id(login: &str) -> i64 {
    login.bytes().map(i64::from).sum()
}

async fn fake_repo(State(h): State<Fake>, headers: HeaderMap) -> Response {
    let Some(p) = person(&headers) else { return code(401) };
    let (writes, issues, id, name) = { let h = h.lock().unwrap(); (h.writers.contains(&p), !h.no_issues, h.id, h.name) };
    Json(json!({ "id": id, "full_name": name, "private": true, "has_issues": issues, "permissions": { "pull": true, "push": writes } })).into_response()
}

async fn fake_list(State(h): State<Fake>, headers: HeaderMap, uri: Uri, Query(q): Query<HashMap<String, String>>) -> Response {
    let mut h = h.lock().unwrap();
    if h.down {
        return code(502);
    }
    if !h.reads(&headers) {
        return code(401);
    }
    h.queries.push(uri.query().unwrap_or_default().to_string());
    let page: usize = q["page"].parse().unwrap();
    let mut all: Vec<Value> = h.issues.values().filter(|i| q["state"] == "all" || i["state"] == "open").cloned().collect();
    if h.quiet && q.contains_key("since") {
        all.clear();
    }
    if h.stale {
        all.iter_mut().for_each(|i| i["state"] = json!("open"));
    }
    Json(all.into_iter().skip((page - 1) * 100).take(100).collect::<Vec<_>>()).into_response()
}

async fn fake_issue(State(h): State<Fake>, headers: HeaderMap, Path(n): Path<i64>) -> Response {
    if !h.lock().unwrap().reads(&headers) && person(&headers).is_none() {
        return code(401);
    }
    h.lock().unwrap().issues.get(&n).cloned().map(|i| Json(i).into_response()).unwrap_or_else(|| code(404))
}

async fn fake_create(State(h): State<Fake>, headers: HeaderMap, Json(b): Json<Value>) -> Response {
    if h.lock().unwrap().slow {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    let mut h = h.lock().unwrap();
    let Some(p) = person(&headers) else { return code(401) };
    if p == "revoked" {
        return code(401);
    }
    if h.no_issues {
        return code(410);
    }
    let n = h.issues.keys().max().unwrap_or(&0) + 1;
    let mut i = issue(n, b["title"].as_str().unwrap(), "open");
    i["body"] = b["body"].clone();
    i["labels"] = b["labels"].as_array().unwrap().iter().map(|l| json!({ "name": l, "color": "d73a4a" })).collect();
    h.created.push((p, b));
    h.issues.insert(n, i.clone());
    (StatusCode::CREATED, Json(i)).into_response()
}

async fn fake_patch(State(h): State<Fake>, headers: HeaderMap, Path(n): Path<i64>, Json(b): Json<Value>) -> Response {
    let mut h = h.lock().unwrap();
    if h.down {
        return code(502);
    }
    let Some(p) = person(&headers) else { return code(401) };
    if p == "revoked" {
        return code(401);
    }
    if !h.writers.contains(&p) {
        return code(403);
    }
    if !h.issues.contains_key(&n) {
        return code(410);
    }
    let (field, value) = ["state", "title"].iter().find_map(|f| b[*f].as_str().map(|v| (*f, v.to_string()))).unwrap();
    h.patches.push((p, n, value.clone()));
    let i = h.issues.get_mut(&n).unwrap();
    i[field] = json!(value);
    Json(i.clone()).into_response()
}

async fn fake_labels(State(h): State<Fake>, headers: HeaderMap) -> Response {
    if !h.lock().unwrap().reads(&headers) {
        return code(401);
    }
    Json(h.lock().unwrap().labels.iter().map(|l| json!({ "name": l, "color": "888888" })).collect::<Vec<_>>()).into_response()
}

fn fake_change(h: &Fake, headers: &HeaderMap, n: i64, what: String, field: &str, f: impl Fn(&mut Vec<Value>)) -> Result<Value, Response> {
    let mut h = h.lock().unwrap();
    let p = person(headers).ok_or_else(|| code(401))?;
    if p == "revoked" {
        return Err(code(401));
    }
    if h.down {
        return Err(code(502));
    }
    let writes = h.writers.contains(&p);
    if field == "labels" && !writes {
        return Err(code(403));
    }
    h.changes.push(format!("{p} {what}"));
    let i = h.issues.get_mut(&n).ok_or_else(|| code(404))?;
    if i[field].is_null() {
        i[field] = json!([]);
    }
    // Comme GitHub : sans droit d'écriture, l'assignation est ignorée sans erreur.
    if writes {
        f(i[field].as_array_mut().unwrap());
    }
    Ok(i.clone())
}

async fn fake_label(State(h): State<Fake>, headers: HeaderMap, Path(n): Path<i64>, Json(b): Json<Value>) -> Response {
    let name = b["labels"][0].as_str().unwrap().to_string();
    fake_change(&h, &headers, n, format!("POST labels {name}"), "labels", |l| l.push(json!({ "name": name, "color": "888888" }))).map_or_else(|e| e, |i| Json(i["labels"].clone()).into_response())
}

async fn fake_unlabel(State(h): State<Fake>, headers: HeaderMap, Path((n, name)): Path<(i64, String)>) -> Response {
    let there = h.lock().unwrap().issues.get(&n).is_some_and(|i| i["labels"].as_array().unwrap().iter().any(|l| l["name"] == name.as_str()));
    if !there {
        return code(404);
    }
    fake_change(&h, &headers, n, format!("DELETE labels {name}"), "labels", |l| l.retain(|l| l["name"] != name.as_str())).map_or_else(|e| e, |i| Json(i["labels"].clone()).into_response())
}

async fn fake_assign(State(h): State<Fake>, method: axum::http::Method, headers: HeaderMap, Path(n): Path<i64>, Json(b): Json<Value>) -> Response {
    let login = b["assignees"][0].as_str().unwrap().to_string();
    let add = method == "POST" && login != "stranger";
    fake_change(&h, &headers, n, format!("{method} assignees {login}"), "assignees", |l| {
        l.retain(|a| a["login"] != login.as_str());
        if add {
            l.push(json!({ "id": login_id(&login), "login": login }));
        }
    })
    .map_or_else(|e| e, |i| Json(i).into_response())
}

async fn fake_parent(State(h): State<Fake>, method: axum::http::Method, headers: HeaderMap, Path(n): Path<i64>, Json(b): Json<Value>) -> Response {
    let mut h = h.lock().unwrap();
    let Some(p) = person(&headers) else { return code(401) };
    if !h.writers.contains(&p) {
        return code(403);
    }
    let child = b["sub_issue_id"].as_i64().unwrap() - 1000;
    if n == 99 {
        return code(422);
    }
    h.changes.push(format!("{p} {method} parent {n} of {child}"));
    let i = h.issues.get_mut(&child).unwrap();
    set_parent_url(i, (method == "POST").then_some(n));
    Json(i.clone()).into_response()
}

/// Comme GitHub : sans parente, le champ est absent.
fn set_parent_url(i: &mut Value, parent: Option<i64>) {
    let o = i.as_object_mut().unwrap();
    match parent {
        Some(n) => o.insert("parent_issue_url".into(), json!(format!("https://api.github.com/repos/{REPO}/issues/{n}"))),
        None => o.remove("parent_issue_url"),
    };
}

fn on_issue(c: &Value, n: i64) -> bool {
    c["issue_url"].as_str().unwrap().ends_with(&format!("/issues/{n}"))
}

async fn fake_comments(State(h): State<Fake>, headers: HeaderMap, Path(n): Path<i64>) -> Response {
    let mut h = h.lock().unwrap();
    h.comment_reads.push(n);
    if let Some(s) = h.unreadable.get(&n) {
        return ([("x-ratelimit-remaining", if *s == 429 { "0" } else { "9" })], code(*s)).into_response();
    }
    if !h.reads(&headers) {
        return code(401);
    }
    if !h.issues.contains_key(&n) {
        return code(404);
    }
    Json(h.comments.values().filter(|c| on_issue(c, n)).cloned().collect::<Vec<_>>()).into_response()
}

async fn fake_all_comments(State(h): State<Fake>, Query(q): Query<HashMap<String, String>>) -> Response {
    Json(h.lock().unwrap().comments.values().filter(|c| c["updated_at"].as_str().unwrap() >= q["since"].as_str()).cloned().collect::<Vec<_>>()).into_response()
}

async fn fake_comment(State(h): State<Fake>, Path(id): Path<i64>) -> Response {
    h.lock().unwrap().comments.get(&id).cloned().map(|c| Json(c).into_response()).unwrap_or_else(|| code(404))
}

async fn fake_reply(State(h): State<Fake>, headers: HeaderMap, Path(n): Path<i64>, Json(b): Json<Value>) -> Response {
    let mut h = h.lock().unwrap();
    let Some(p) = person(&headers) else { return code(401) };
    if p == "locked" {
        return code(403);
    }
    if !h.issues.contains_key(&n) {
        return code(404);
    }
    let c = comment(900 + h.comments.len() as i64, n, &p, b["body"].as_str().unwrap(), &now());
    h.comments.insert(c["id"].as_i64().unwrap(), c.clone());
    (StatusCode::CREATED, Json(c)).into_response()
}

fn now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn comment(id: i64, n: i64, login: &str, text: &str, at: &str) -> Value {
    json!({ "id": id, "issue_url": format!("https://api.github.com/repos/{REPO}/issues/{n}"), "html_url": format!("https://github.com/{REPO}/issues/{n}#issuecomment-{id}"),
            "user": { "id": login_id(login), "login": login, "type": if login == "ci" { "Bot" } else { "User" } }, "body": text, "body_html": format!("<p>{text}</p><script>x</script>"),
            "created_at": at, "updated_at": at, "minimized": null })
}

async fn fake_token(State(h): State<Fake>, Form(f): Form<HashMap<String, String>>) -> Json<Value> {
    if f["client_id"] != "cid" || f["client_secret"] != "csecret" {
        return Json(json!({ "error": "incorrect_client_credentials" }));
    }
    if let Some(r) = f.get("refresh_token") {
        let mut h = h.lock().unwrap();
        if h.refreshes.contains(r) {
            return Json(json!({ "error": "bad_refresh_token" }));
        }
        h.refreshes.push(r.clone());
        return Json(json!({ "access_token": "t-ana", "expires_in": 28800, "refresh_token": format!("{r}+") }));
    }
    assert!(f["code_verifier"].len() >= 43);
    Json(json!({ "access_token": format!("t-{}", f["code"]), "expires_in": 28800, "refresh_token": "r1" }))
}

fn repo_routes(h: &Fake) -> Router {
    Router::new()
        .route("/", get(fake_repo))
        .route("/installation", get(|State(h): State<Fake>, headers: HeaderMap| async move { if h.lock().unwrap().installed && who(&headers).split('.').count() == 3 { Json(json!({ "id": 5 })).into_response() } else { code(404) } }))
        .route("/issues", get(fake_list).post(fake_create))
        .route("/issues/{n}", get(fake_issue).patch(fake_patch))
        .route("/issues/{n}/sub_issues", post(fake_parent))
        .route("/issues/{n}/sub_issue", axum::routing::delete(fake_parent))
        .route("/issues/comments", get(fake_all_comments))
        .route("/issues/comments/{id}", get(fake_comment))
        .route("/issues/{n}/comments", get(fake_comments).post(fake_reply))
        .route("/issues/events", get(|State(h): State<Fake>| async move { Json(h.lock().unwrap().moves.clone()) }))
        .route("/labels", get(fake_labels))
        .route("/issues/{n}/labels", post(fake_label))
        .route("/issues/{n}/labels/{name}", axum::routing::delete(fake_unlabel))
        .route("/issues/{n}/assignees", post(fake_assign).delete(fake_assign))
        .route("/issues/{n}/events", get(|State(h): State<Fake>, Path(n): Path<i64>| async move { Json(h.lock().unwrap().events.get(&n).cloned().unwrap_or(json!([]))) }))
        .with_state(h.clone())
}

async fn fake_github() -> (Fake, Fake) {
    let second: Fake = Arc::new(Mutex::new(Hub { id: 78, name: "acme/api", installed: true, writers: vec!["ana".into()], labels: vec!["Bug".into(), "api".into()], ..Default::default() }));
    let h: Fake = Arc::new(Mutex::new(Hub { id: 77, name: REPO, installed: true, writers: vec!["ana".into()], labels: vec!["bug".into(), "help wanted".into()], ..Default::default() }));
    let app = Router::new()
        .route("/user", get(|headers: HeaderMap| async move { person(&headers).map(|p| Json(json!({ "id": login_id(&p), "login": p })).into_response()).unwrap_or_else(|| code(401)) }))
        .route("/user/installations", get(|| async { Json(json!({ "installations": [{ "id": 5 }] })) }))
        .route(
            "/user/installations/5/repositories",
            get(|| async { Json(json!({ "repositories": [{ "full_name": REPO, "private": true, "permissions": { "push": true } }, { "full_name": "acme/fork", "private": false, "has_issues": false, "permissions": { "push": true } }, { "full_name": "acme/read-only", "private": false, "permissions": { "pull": true, "push": false } }] })) }),
        )
        .route(
            "/app/installations/5/access_tokens",
            post(|Json(b): Json<Value>| async move {
                assert_eq!(b["permissions"]["issues"], "read");
                Json(json!({ "token": format!("install-{}", b["repository_ids"][0]), "expires_at": "2099-01-01T00:00:00Z" }))
            }),
        )
        .route("/app-manifests/thecode/conversions", post(|| async { Json(json!({ "id": 1, "name": "Looty x", "html_url": "https://github.com/apps/looty-x", "owner": { "login": "acme" }, "client_id": "cid", "client_secret": "csecret", "pem": format!("-----BEGIN RSA PRIVATE KEY-----\n{KEY}-----END RSA PRIVATE KEY-----\n"), "webhook_secret": "hook" })) }))
        .route("/app", get(|State(h): State<Fake>| async move { let h = h.lock().unwrap(); if h.down { code(502) } else { Json(json!({ "id": 1, "slug": "looty-x", "owner": { "login": "acme", "type": "Organization" }, "events": h.app_events })).into_response() } }))
        .route("/app/installations", get(|headers: HeaderMap| async move { if who(&headers).split('.').count() == 3 { Json(json!([{ "account": { "login": "acme" } }])).into_response() } else { code(401) } }))
        .route("/search/issues", get(|Query(q): Query<HashMap<String, String>>| async move { Json(json!({ "total_count": if q["q"] == "repo:acme/site is:issue is:open label:\"good first\"" { 3 } else { 42 } })) }))
        .route("/login/oauth/access_token", post(fake_token))
        .with_state(h.clone())
        .nest("/repos/acme/site", repo_routes(&h))
        .nest("/repos/acme/api", repo_routes(&second));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    crate::github::TEST_BASE.with(|b| *b.borrow_mut() = Some(base));
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    // Le cache des jetons de dépôt est commun aux tests.
    crate::github::forget_repo_token(77);
    crate::github::forget_repo_token(78);
    (h, second)
}

fn issue(n: i64, title: &str, state: &str) -> Value {
    json!({ "id": 1000 + n, "sub_issues_summary": { "total": 0 }, "number": n, "title": title, "state": state, "body": title, "body_html": format!("<p>{title}</p><script>x</script>"),
            "html_url": format!("https://github.com/{REPO}/issues/{n}"), "labels": [{ "name": "bug" }], "assignees": [], "updated_at": "2026-12-01T00:00:00Z" })
}

struct W {
    state: crate::state::AppState,
    app: Router,
    store: crate::session_store::PgSessionStore,
    pool: PgPool,
    hub: Fake,
    api_hub: Fake,
    ana: Uuid,
    ben: Uuid,
    board: Uuid,
    todo: Uuid,
    doing: Uuid,
    done: Uuid,
}

impl W {
    async fn new(pool: PgPool) -> W {
        let (hub, api_hub) = fake_github().await;
        let store = crate::session_store::PgSessionStore::new(pool.clone());
        store.migrate().await.unwrap();
        let state = crate::state::AppState::new(pool.clone(), "https://looty.example.org".into());
        let mut ids = Vec::new();
        for (n, admin) in [("ana", true), ("ben", false)] {
            ids.push(sqlx::query_scalar::<_, Uuid>("INSERT INTO users (email, name, is_super_admin) VALUES ($1 || '@example.org', $1, $2) RETURNING id").bind(n).bind(admin).fetch_one(&pool).await.unwrap());
        }
        let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('Team') RETURNING id").fetch_one(&pool).await.unwrap();
        for (u, role) in [(ids[0], "owner"), (ids[1], "member")] {
            sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, $3)").bind(ws).bind(u.to_string()).bind(role).execute(&pool).await.unwrap();
        }
        let board: Uuid = sqlx::query_scalar("INSERT INTO boards (workspace_id, name) VALUES ($1, 'B') RETURNING id").bind(ws).fetch_one(&pool).await.unwrap();
        let mut cols = Vec::new();
        for (i, c) in ["Todo", "Doing", "Done"].iter().enumerate() {
            cols.push(sqlx::query_scalar::<_, Uuid>("INSERT INTO board_columns (board_id, name, position) VALUES ($1, $2, $3) RETURNING id").bind(board).bind(c).bind(i as f64 + 1.0).fetch_one(&pool).await.unwrap());
        }
        W { app: crate::app(state.clone()), state, store, pool, hub, api_hub, ana: ids[0], ben: ids[1], board, todo: cols[0], doing: cols[1], done: cols[2] }
    }

    async fn session(&self, user: Uuid) -> String {
        let mut record = Record { id: Id::default(), data: HashMap::from([(SESSION_USER_KEY.to_string(), json!(user))]), expiry_date: OffsetDateTime::now_utc() + Duration::days(1) };
        self.store.create(&mut record).await.unwrap();
        record.id.to_string()
    }

    async fn call(&self, sid: &str, method: &str, path: &str, body: Value) -> (u16, String, Value) {
        let req = Request::builder().method(method).uri(path).header("cookie", format!("looty_session={sid}")).header("content-type", "application/json");
        let res = self.app.clone().oneshot(req.body(Body::from(body.to_string())).unwrap()).await.unwrap();
        let (status, loc) = (res.status().as_u16(), res.headers().get("location").map(|v| v.to_str().unwrap().to_string()).unwrap_or_default());
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
        (status, loc, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    async fn api(&self, user: Uuid, method: &str, path: &str, body: Value) -> (u16, Value) {
        let (s, _, v) = self.call(&self.session(user).await, method, path, body).await;
        (s, v)
    }

    async fn create_app(&self) {
        let sid = self.session(self.ana).await;
        let (s, _, v) = self.call(&sid, "POST", "/api/admin/github/manifest", json!({ "redirect": "/w/x/settings/admin-github" })).await;
        assert_eq!(s, 200);
        let st = v["action"].as_str().unwrap().split("state=").nth(1).unwrap().to_string();
        let (_, loc, _) = self.call(&sid, "GET", &format!("/api/github/app/callback?code=thecode&state={st}"), Value::Null).await;
        assert_eq!(loc, "/w/x/settings/admin-github?github=created");
    }

    async fn connect(&self, user: Uuid, login: &str) -> String {
        let sid = self.session(user).await;
        let (_, _, v) = self.call(&sid, "POST", "/api/user/github/connect", json!({ "redirect": "/w/x?a=1" })).await;
        let url = reqwest::Url::parse(v["url"].as_str().unwrap()).unwrap();
        let st = url.query_pairs().find(|(k, _)| k == "state").unwrap().1.to_string();
        self.call(&sid, "GET", &format!("/api/github/callback?code={login}&state={st}"), Value::Null).await.1
    }

    async fn link(&self, label: Option<&str>) -> (u16, Value) {
        self.api(self.ana, "PUT", &format!("/api/boards/{}/github", self.board), json!({ "repo": REPO, "label": label, "open_column_id": self.todo, "done_column_id": self.done })).await
    }

    async fn linked(pool: PgPool, issues: Vec<Value>) -> W {
        let w = W::new(pool).await;
        w.hub.lock().unwrap().issues = issues.into_iter().map(|i| (i["number"].as_i64().unwrap(), i)).collect();
        w.create_app().await;
        assert_eq!(w.connect(w.ana, "ana").await, "/w/x?a=1&github=connected");
        assert_eq!(w.link(None).await.0, 200);
        sync_board(&w.state, w.board).await.unwrap();
        w
    }

    async fn task(&self, n: i64) -> Uuid {
        sqlx::query_scalar("SELECT task_id FROM github_issues WHERE board_id = $1 AND number = $2").bind(self.board).bind(n).fetch_one(&self.pool).await.unwrap()
    }

    async fn row(&self, task: Uuid) -> (String, bool, Uuid) {
        sqlx::query_as("SELECT title, is_completed, column_id FROM tasks_all WHERE id = $1").bind(task).fetch_one(&self.pool).await.unwrap()
    }

    async fn count(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM tasks_all").fetch_one(&self.pool).await.unwrap()
    }

    fn set(&self, n: i64, f: impl Fn(&mut Value)) {
        f(self.hub.lock().unwrap().issues.get_mut(&n).unwrap());
    }

    /// Commentaire écrit sur GitHub.
    fn say(&self, id: i64, n: i64, login: &str, text: &str, at: &str) {
        self.hub.lock().unwrap().comments.insert(id, comment(id, n, login, text, at));
        self.recount(n);
    }

    fn recount(&self, n: i64) {
        let mut h = self.hub.lock().unwrap();
        let count = h.comments.values().filter(|c| on_issue(c, n)).count();
        h.issues.get_mut(&n).unwrap()["comments"] = json!(count);
    }

    async fn comment_event(&self, action: &str, id: i64, n: i64) {
        let e = json!({ "action": action, "comment": { "id": id }, "issue": { "number": n }, "repository": { "id": 77, "full_name": REPO, "private": true } });
        issue_event(&self.state, &e).await.unwrap();
    }

    async fn comments(&self, t: Uuid) -> Vec<Value> {
        self.api(self.ben, "GET", &format!("/api/boards/tasks/{t}/comments"), Value::Null).await.1.as_array().unwrap().clone()
    }

    /// Notifications de commentaire de Ben : le nom affiché.
    async fn told_ben(&self) -> Vec<Value> {
        self.told(self.ben, "comment").await
    }

    async fn told(&self, user: Uuid, kind: &str) -> Vec<Value> {
        let ws: Uuid = sqlx::query_scalar("SELECT workspace_id FROM boards WHERE id = $1").bind(self.board).fetch_one(&self.pool).await.unwrap();
        let (_, v) = self.api(user, "GET", &format!("/api/notifications?workspace_id={ws}"), Value::Null).await;
        v.as_array().unwrap().iter().filter(|n| n["kind"] == kind).map(|n| n["actor_name"].clone()).collect()
    }

    /// Un commentaire qui mentionne `whom`, tel que GitHub le rend.
    fn say_to(&self, id: i64, login: &str, whom: &str, at: &str) {
        self.say(id, 1, login, &format!("<a class=\"user-mention notranslate\" data-hovercard-type=\"user\" href=\"https://github.com/{whom}\">@{whom}</a> look"), at);
    }

    async fn event(&self, action: &str, n: i64, sender: &str) {
        self.event_about(action, n, sender, sender).await;
    }

    async fn event_about(&self, action: &str, n: i64, sender: &str, about: &str) {
        let e = json!({ "assignee": { "id": login_id(about), "login": about }, "action": action, "issue": { "number": n }, "repository": { "id": 77, "full_name": REPO, "private": true }, "sender": { "id": login_id(sender), "login": sender } });
        issue_event(&self.state, &e).await.unwrap();
    }
}

#[sqlx::test]
async fn open_issues_become_tasks_and_pull_requests_do_not(pool: PgPool) {
    let mut pr = issue(3, "A pull request", "open");
    pr["pull_request"] = json!({ "url": "x" });
    let w = W::linked(pool, vec![issue(1, "First", "open"), issue(2, "Old", "closed"), pr]).await;
    assert_eq!(w.count().await, 1);
    let (_, b) = w.api(w.ben, "GET", &format!("/api/boards/{}", w.board), Value::Null).await;
    let t = &b["columns"][0]["tasks"][0];
    assert_eq!((&t["title"], &t["github"]["number"], &t["github"]["repo"]), (&json!("First"), &json!(1), &json!(REPO)));
    assert_eq!(t["description"], "<p>First</p>", "HTML from GitHub is sanitized");
    assert_eq!(b["github"][0]["imported"], true);
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.count().await, 1);
    assert!(w.hub.lock().unwrap().queries.last().unwrap().contains("since="));
}

#[sqlx::test]
async fn more_than_one_page_of_issues_is_imported(pool: PgPool) {
    let w = W::linked(pool, (1..=230).map(|n| issue(n, "I", "open")).collect()).await;
    assert_eq!(w.count().await, 230);
}

#[sqlx::test]
async fn completing_a_task_closes_the_issue_in_the_name_of_the_person(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    assert_eq!(w.api(w.ana, "PUT", &format!("/api/boards/tasks/{t}/toggle_validation"), Value::Null).await.0, 200);
    assert_eq!(w.row(t).await, ("First".into(), true, w.done));
    let (s, v) = w.api(w.ana, "PUT", &format!("/api/boards/tasks/{t}/move"), json!({ "column_id": w.doing, "position": 1.0 })).await;
    assert_eq!((s, &v["is_completed"], &v["github"]["state_by"]), (200, &json!(false), &json!("ana")));
    assert_eq!(w.api(w.ana, "PUT", &format!("/api/boards/tasks/{t}"), json!({ "is_completed": true })).await.0, 200);
    let want: Vec<_> = ["closed", "open", "closed"].iter().map(|s| ("ana".to_string(), 1, s.to_string())).collect();
    assert_eq!(w.hub.lock().unwrap().patches, want);
    w.api(w.ana, "PUT", &format!("/api/boards/tasks/{t}/move"), json!({ "column_id": w.doing, "position": 1.0 })).await;
    let n = w.hub.lock().unwrap().patches.len();
    w.api(w.ben, "PUT", &format!("/api/boards/tasks/{t}/move"), json!({ "column_id": w.todo, "position": 1.0 })).await;
    assert_eq!(w.hub.lock().unwrap().patches.len(), n);
    assert_eq!(w.row(t).await.2, w.todo);
}

#[sqlx::test]
async fn nobody_acts_under_another_name(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    let paths = [
        (format!("/api/boards/tasks/{t}/toggle_validation"), Value::Null),
        (format!("/api/boards/tasks/{t}/move"), json!({ "column_id": w.done, "position": 1.0 })),
        (format!("/api/boards/tasks/{t}"), json!({ "is_completed": true })),
    ];
    let refused = |want: &'static str| {
        let (w, paths) = (&w, &paths);
        async move {
            for (p, body) in paths {
                let (s, v) = w.api(w.ben, "PUT", p, body.clone()).await;
                assert_eq!((s, v["error"].as_str().unwrap()), (400, want), "{p}");
                assert_eq!(w.row(t).await, ("First".into(), false, w.todo), "{p}");
            }
        }
    };
    refused("github_not_connected").await;
    w.connect(w.ben, "ben").await;
    refused("github_no_permission").await;
    w.connect(w.ben, "revoked").await;
    refused("github_reconnect").await;
    w.connect(w.ben, "ben").await;
    w.hub.lock().unwrap().down = true;
    refused("github_error").await;
    assert!(w.hub.lock().unwrap().patches.is_empty());
    let ch = crate::board::RemoteChanges { completed: Some(true), title: Some("Hacked".into()), ..Default::default() };
    assert!(crate::board::sync_apply_remote(&w.state, t, w.ben, ch).await.is_err());
    assert_eq!(w.row(t).await, ("First".into(), false, w.todo));
}

#[sqlx::test]
async fn text_belongs_to_github_and_the_rest_to_looty(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    let url = format!("/api/boards/tasks/{t}");
    let put = |b: Value| w.api(w.ana, "PUT", &url, b);
    for b in [json!({ "description": "x" }), json!({ "repeat": "daily" }), json!({ "is_per_person": true })] {
        assert_eq!(put(b.clone()).await.1["error"], "github_read_only", "{b}");
    }
    let (s, v) = put(json!({ "title": "First", "description": "<p>First</p>", "priority": 2, "due_date": "2027-01-01T00:00:00Z" })).await;
    assert_eq!((s, &v["priority"]), (200, &json!(2)));
    assert_eq!(w.api(w.ana, "PUT", &format!("/api/personal/task/{t}"), json!({ "personal": true })).await.0, 400);
    w.set(1, |i| (i["title"], i["body"], i["body_html"]) = (json!("Renamed"), json!("new"), json!("<p>new</p>")));
    w.event("edited", 1, "ana").await;
    let (title, desc, prio): (String, String, i32) = sqlx::query_as("SELECT title, description, priority FROM tasks WHERE id = $1").bind(t).fetch_one(&w.pool).await.unwrap();
    assert_eq!((title.as_str(), desc.as_str(), prio), ("Renamed", "<p>new</p>", 2));
    assert!(w.hub.lock().unwrap().patches.is_empty());
}

#[sqlx::test]
async fn changes_on_github_are_attributed_too(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open"), issue(2, "Second", "open")]).await;
    let (t, t2) = (w.task(1).await, w.task(2).await);
    w.set(1, |i| i["state"] = json!("closed"));
    w.event("closed", 1, "ana").await;
    assert_eq!(w.row(t).await, ("First".into(), true, w.done));
    let by: Vec<Uuid> = sqlx::query_scalar("SELECT user_id FROM task_activities WHERE task_id = $1 AND activity_type = 'toggle_validation'").bind(t).fetch_all(&w.pool).await.unwrap();
    assert_eq!(by, [w.ana]);
    w.event("closed", 1, "ana").await;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM task_activities WHERE task_id = $1").bind(t).fetch_one(&w.pool).await.unwrap();
    assert_eq!(n, 1);
    w.set(1, |i| i["state"] = json!("open"));
    w.hub.lock().unwrap().events.insert(1, json!([{ "event": "reopened", "actor": { "id": 1, "login": "older" } }, { "event": "reopened", "actor": { "id": 2, "login": "zoe" } }, { "event": "labeled", "actor": { "id": 3, "login": "bot" } }]));
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.row(t).await, ("First".into(), false, w.todo));
    let by: String = sqlx::query_scalar("SELECT state_by FROM github_issues WHERE task_id = $1").bind(t).fetch_one(&w.pool).await.unwrap();
    assert_eq!(by, "zoe");
    w.set(2, |i| (i["state"], i["closed_by"]) = (json!("closed"), json!({ "id": 9, "login": "carl" })));
    w.event("edited", 2, "ana").await;
    let by: String = sqlx::query_scalar("SELECT state_by FROM github_issues WHERE task_id = $1").bind(t2).fetch_one(&w.pool).await.unwrap();
    assert_eq!(by, "carl");
}

#[sqlx::test]
async fn deleted_items_are_not_imported_again(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open"), issue(2, "Second", "open")]).await;
    let (t1, t2) = (w.task(1).await, w.task(2).await);
    assert_eq!(w.api(w.ben, "DELETE", &format!("/api/boards/tasks/{t1}"), Value::Null).await.0, 204);
    w.set(1, |i| (i["state"], i["title"], i["body"]) = (json!("closed"), json!("New title"), json!("b")));
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.row(t1).await, ("New title".into(), true, w.todo));
    sqlx::query("DELETE FROM tasks_all WHERE id = $1").bind(t1).execute(&w.pool).await.unwrap();
    w.set(1, |i| i["state"] = json!("open"));
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.count().await, 1);
    w.hub.lock().unwrap().issues.remove(&2);
    w.event("deleted", 2, "ana").await;
    assert_eq!(w.api(w.ben, "PUT", &format!("/api/boards/tasks/{t2}"), json!({ "title": "Mine", "is_completed": true })).await.0, 200);
    assert_eq!(w.api(w.ana, "DELETE", &format!("/api/boards/{}/github/77", w.board), Value::Null).await.0, 204);
    assert_eq!(w.count().await, 1);
    assert!(w.hub.lock().unwrap().patches.is_empty());
}

#[sqlx::test]
async fn only_a_workspace_admin_who_can_write_to_the_repository_links_it(pool: PgPool) {
    let w = W::new(pool).await;
    assert_eq!(w.link(None).await.1["error"], "github_not_connected");
    w.create_app().await;
    w.connect(w.ana, "ana").await;
    let url = format!("/api/boards/{}/github", w.board);
    assert_eq!(w.api(w.ben, "GET", &url, Value::Null).await.0, 403);
    assert_eq!(w.api(w.ben, "GET", "/api/user/github/repos", Value::Null).await.1["error"], "github_not_connected");
    assert_eq!(w.api(w.ana, "GET", "/api/user/github/repos", Value::Null).await.1, json!([{ "repo": "acme/fork", "private": false, "issues": false }, { "repo": REPO, "private": true, "issues": true }]));
    w.hub.lock().unwrap().writers.clear();
    assert_eq!(w.link(None).await.1["error"], "github_no_permission");
    w.hub.lock().unwrap().writers.push("ana".into());
    w.hub.lock().unwrap().installed = false;
    assert_eq!(w.link(None).await.1["error"], "github_not_installed");
    w.hub.lock().unwrap().installed = true;
    w.hub.lock().unwrap().no_issues = true;
    assert_eq!(w.link(None).await.1["error"], "github_issues_disabled");
    w.hub.lock().unwrap().no_issues = false;
    let bad = |b: Value| w.api(w.ana, "PUT", &url, b);
    assert_eq!(bad(json!({ "repo": "acme/../user", "open_column_id": w.todo, "done_column_id": w.done })).await.0, 400);
    assert_eq!(bad(json!({ "repo": REPO, "open_column_id": w.done, "done_column_id": w.done })).await.1["error"], "invalid_column");
    w.hub.lock().unwrap().issues = BTreeMap::from([(1, issue(1, "Bug", "open")), (2, { let mut i = issue(2, "Other", "open"); i["labels"] = json!([]); i })]);
    assert_eq!(w.link(Some("BUG")).await.0, 200);
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.count().await, 1);
    assert_eq!(w.link(None).await.0, 409);
    let auto: Value = sqlx::query_scalar("SELECT automations FROM boards WHERE id = $1").bind(w.board).fetch_one(&w.pool).await.unwrap();
    assert_eq!(auto["on_complete_move_to"], w.done.to_string());
}

#[sqlx::test]
async fn sign_in_flows_belong_to_the_browser_that_started_them(pool: PgPool) {
    let w = W::new(pool).await;
    assert_eq!(w.api(w.ben, "POST", "/api/admin/github/manifest", json!({})).await.0, 403);
    w.create_app().await;
    let (ana, other) = (w.session(w.ana).await, w.session(w.ana).await);
    let (_, _, v) = w.call(&ana, "POST", "/api/user/github/connect", json!({ "redirect": "https://evil.example" })).await;
    assert!(v["url"].as_str().unwrap().contains("code_challenge_method=S256"));
    let st = v["url"].as_str().unwrap().split("state=").nth(1).unwrap().split('&').next().unwrap().to_string();
    let cb = format!("/api/github/callback?code=ana&state={st}");
    for (sid, path) in [(&other, cb.clone()), (&ana, "/api/github/callback?code=ana&state=x".into())] {
        assert_eq!(w.call(sid, "GET", &path, Value::Null).await.1, "/?github_error=github_flow_expired");
    }
    assert_eq!(w.call(&ana, "GET", &cb, Value::Null).await.1, "/?github_error=github_flow_expired");
    w.connect(w.ana, "ana").await;
    assert_eq!(w.connect(w.ben, "ana").await, "/w/x?a=1&github_error=github_account_taken");
    let row: String = sqlx::query_scalar("SELECT a::text || c::text FROM github_app a, github_accounts c").fetch_one(&w.pool).await.unwrap();
    assert!(!row.contains("csecret") && !row.contains("t-ana") && !row.contains("PRIVATE KEY"));
    let (_, v) = w.api(w.ana, "GET", "/api/admin/github", Value::Null).await;
    assert_eq!(v["app"].as_object().unwrap().keys().collect::<Vec<_>>(), ["html_url", "last_webhook_at", "name", "owner", "webhook"]);
}

#[sqlx::test]
async fn an_expired_token_is_renewed_once_even_with_simultaneous_requests(pool: PgPool) {
    let w = W::new(pool).await;
    w.create_app().await;
    w.connect(w.ana, "ana").await;
    sqlx::query("UPDATE github_accounts SET expires_at = NOW()").execute(&w.pool).await.unwrap();
    let (a, b) = tokio::join!(crate::github::user_token(&w.pool, w.ana), crate::github::user_token(&w.pool, w.ana));
    assert_eq!((a.unwrap(), b.unwrap()), ("t-ana".to_string(), "t-ana".to_string()));
    assert_eq!(w.hub.lock().unwrap().refreshes, ["r1"]);
    sqlx::query("UPDATE github_accounts SET expires_at = NOW(), refresh_enc = $1").bind(crate::crypto::encrypt("r1")).execute(&w.pool).await.unwrap();
    assert!(crate::github::user_token(&w.pool, w.ana).await.is_err());
    assert_eq!(w.api(w.ana, "GET", "/api/user/github", Value::Null).await.1["account"]["broken"], true);
}

#[sqlx::test]
async fn an_unsigned_webhook_is_refused(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let body = json!({ "action": "closed", "issue": { "number": 1 }, "repository": { "id": 77, "full_name": REPO }, "sender": { "id": 1, "login": "x" } }).to_string();
    let send = |sig: String| {
        let req = Request::builder().method("POST").uri("/api/github/webhook").header("x-github-event", "issues").header("x-hub-signature-256", sig).body(Body::from(body.clone())).unwrap();
        w.app.clone().oneshot(req)
    };
    assert_eq!(send("sha256=00".into()).await.unwrap().status(), 401);
    let seen = "SELECT last_webhook_at IS NOT NULL FROM github_app";
    assert!(!sqlx::query_scalar::<_, bool>(seen).fetch_one(&w.pool).await.unwrap());
    w.set(1, |i| i["state"] = json!("closed"));
    let sig = format!("sha256={}", hex::encode(crate::webhooks::hmac_sha256(b"hook", body.as_bytes())));
    assert_eq!(send(sig).await.unwrap().status(), 204);
    assert!(sqlx::query_scalar::<_, bool>(seen).fetch_one(&w.pool).await.unwrap());
    let t = w.task(1).await;
    for _ in 0..100 {
        if w.row(t).await.1 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the webhook did not complete the task");
}

#[sqlx::test]
async fn a_deleted_issue_never_blocks_its_task(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    w.hub.lock().unwrap().issues.clear();
    let (s, v) = w.api(w.ana, "PUT", &format!("/api/boards/tasks/{t}/toggle_validation"), Value::Null).await;
    assert_eq!((s, &v["is_completed"], v.get("github")), (200, &json!(true), None));
}

#[sqlx::test]
async fn an_outdated_list_does_not_reopen_a_task(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    w.api(w.ana, "PUT", &format!("/api/boards/tasks/{t}/toggle_validation"), Value::Null).await;
    w.hub.lock().unwrap().stale = true;
    sync_board(&w.state, w.board).await.unwrap();
    assert!(w.row(t).await.1);
}

#[sqlx::test]
async fn a_github_account_is_only_named_inside_its_own_workspaces(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    w.connect(w.ben, "ben").await;
    sqlx::query("DELETE FROM workspace_members WHERE user_id = $1").bind(w.ben.to_string()).execute(&w.pool).await.unwrap();
    w.set(1, |i| i["state"] = json!("closed"));
    w.event("closed", 1, "ben").await;
    assert!(w.row(t).await.1);
    let named: i64 = sqlx::query_scalar("SELECT count(*) FROM task_activities WHERE task_id = $1 AND user_id = $2").bind(t).bind(w.ben).fetch_one(&w.pool).await.unwrap();
    assert_eq!(named, 0);
}

#[sqlx::test]
async fn a_token_renewed_meanwhile_does_not_disconnect_the_person(pool: PgPool) {
    let w = W::linked(pool, vec![]).await;
    let broken = || sqlx::query_scalar::<_, bool>("SELECT broken FROM github_accounts WHERE user_id = $1").bind(w.ana).fetch_one(&w.pool);
    crate::github::mark_broken(&w.pool, w.ana, "t-older").await;
    assert!(!broken().await.unwrap());
    crate::github::mark_broken(&w.pool, w.ana, "t-ana").await;
    assert!(broken().await.unwrap());
}

#[sqlx::test]
async fn images_and_checklists_survive_the_import(pool: PgPool) {
    let id = "25addea2-357a-42c0-a1c8-fba0163382cc";
    let mut i = issue(1, "First", "open");
    i["body_html"] = json!(format!(
        "<p><img src=\"https://private-user-images.githubusercontent.com/18/604-{id}.png?jwt=ey.a-b\" alt=\"Screen\"></p><ul><li><input type=\"checkbox\" disabled=\"\" checked=\"\"> Done</li><li><input type=\"checkbox\" disabled=\"\" aria-label=\"Incomplete task\"> Next</li></ul>"
    ));
    let w = W::linked(pool, vec![i]).await;
    let html: String = sqlx::query_scalar("SELECT description FROM tasks WHERE id = $1").bind(w.task(1).await).fetch_one(&w.pool).await.unwrap();
    assert!(html.contains(&format!("src=\"https://github.com/user-attachments/assets/{id}\"")) && !html.contains("jwt"), "{html}");
    assert!(html.contains("☑ Done") && html.contains("☐ Next"), "{html}");
}

#[sqlx::test]
async fn a_board_is_created_from_a_repository_in_one_step(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let ws: Uuid = sqlx::query_scalar("SELECT workspace_id FROM boards WHERE id = $1").bind(w.board).fetch_one(&w.pool).await.unwrap();
    let url = format!("/api/workspaces/{ws}/github-boards");
    assert_eq!(w.api(w.ben, "POST", &url, json!({ "repo": REPO })).await.0, 403);
    w.hub.lock().unwrap().writers.clear();
    assert_eq!(w.api(w.ana, "POST", &url, json!({ "repo": REPO })).await.0, 400);
    let boards: i64 = sqlx::query_scalar("SELECT count(*) FROM boards").fetch_one(&w.pool).await.unwrap();
    assert_eq!(boards, 1, "nothing is left behind by a refusal");
    w.hub.lock().unwrap().writers.push("ana".into());
    let (s, b) = w.api(w.ana, "POST", &url, json!({ "repo": REPO })).await;
    assert_eq!((s, &b["name"]), (200, &json!("site")));
    let id: Uuid = b["id"].as_str().unwrap().parse().unwrap();
    sync_board(&w.state, id).await.unwrap();
    let (_, full) = w.api(w.ana, "GET", &format!("/api/boards/{id}"), Value::Null).await;
    let cols = full["columns"].as_array().unwrap();
    assert_eq!((cols.len(), &cols[0]["tasks"][0]["title"]), (5, &json!("First")));
    assert_eq!(full["automations"]["on_complete_move_to"], cols[4]["id"]);
    assert_eq!(w.api(w.ana, "GET", "/api/user/github/count?repo=acme/site", Value::Null).await.1["count"], 42);
    assert_eq!(w.api(w.ana, "GET", "/api/user/github/count?repo=acme/site&label=good%20first%22", Value::Null).await.1["count"], 3);
}

#[sqlx::test]
async fn labels_follow_github_without_touching_those_of_looty(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    let mine: Uuid = sqlx::query_scalar("INSERT INTO labels (board_id, name, color) VALUES ($1, 'Mine', '#000000') RETURNING id").bind(w.board).fetch_one(&w.pool).await.unwrap();
    sqlx::query("INSERT INTO task_labels (task_id, label_id) VALUES ($1, $2)").bind(t).bind(mine).execute(&w.pool).await.unwrap();
    let labels = || sqlx::query_as::<_, (String, String)>("SELECT l.name, l.color FROM task_labels t JOIN labels l ON l.id = t.label_id WHERE t.task_id = $1 ORDER BY lower(l.name)").bind(t).fetch_all(&w.pool);
    assert_eq!(labels().await.unwrap(), [("bug".into(), "#888888".into()), ("Mine".into(), "#000000".to_string())]);
    w.set(1, |i| i["labels"] = json!([{ "name": "docs", "color": "0075ca" }]));
    w.event("labeled", 1, "ana").await;
    assert_eq!(labels().await.unwrap(), [("docs".into(), "#0075ca".into()), ("Mine".into(), "#000000".to_string())]);
    w.set(1, |i| i["labels"] = json!([{ "name": "Docs", "color": "0075ca" }]));
    w.event("labeled", 1, "ana").await;
    assert_eq!(labels().await.unwrap().len(), 2, "a change of case keeps the label");
}

#[sqlx::test]
async fn the_administrator_sees_what_is_left_to_do(pool: PgPool) {
    let w = W::linked(pool, vec![]).await;
    assert_eq!(w.api(w.ben, "GET", "/api/admin/github/installations", Value::Null).await.0, 403);
    assert_eq!(w.api(w.ana, "GET", "/api/admin/github/installations", Value::Null).await.1["accounts"], json!(["acme"]));
    assert_eq!(crate::github::diagnose(&w.pool).await.unwrap().0, "github_no_message");
    w.hub.lock().unwrap().down = true;
    assert_eq!(crate::github::diagnose(&w.pool).await.unwrap().0, "github_unreachable");
    let sid = w.session(w.ana).await;
    for (query, want) in [
        ("setup_action=install&state=%2Fw%2Fx%3Fgh%3Dboard", "/w/x?gh=board&github=installed"),
        ("setup_action=request&state=/w/x", "/w/x?github=requested"),
        ("state=https://evil.example", "/?github=installed"),
    ] {
        assert_eq!(w.call(&sid, "GET", &format!("/api/github/installed?{query}"), Value::Null).await.1, want);
    }
}

#[sqlx::test]
async fn an_issue_is_created_from_a_task_in_the_name_of_the_person(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let (_, t) = w.api(w.ana, "POST", &format!("/api/boards/columns/{}/tasks", w.doing), json!({ "title": "Menu", "description": "<p>Stays <strong>open</strong></p><img src=\"/uploads/a.png\">" })).await;
    let id: Uuid = t["id"].as_str().unwrap().parse().unwrap();
    for sql in ["INSERT INTO labels (board_id, name, color) VALUES ($2, 'Mine', '#000000') RETURNING $1::uuid", "INSERT INTO task_labels (task_id, label_id) SELECT $1, id FROM labels WHERE board_id = $2 AND name <> 'help wanted'"] {
        sqlx::query(sql).bind(id).bind(w.board).execute(&w.pool).await.unwrap();
    }
    let url = format!("/api/boards/tasks/{id}/github-issue");
    assert_eq!(w.api(w.ben, "POST", &url, Value::Null).await.1["error"], "github_not_connected");
    assert!(w.hub.lock().unwrap().created.is_empty());

    let (s, v) = w.api(w.ana, "POST", &url, Value::Null).await;
    assert_eq!((s, &v["github"]["number"], v["labels"].as_array().unwrap().len()), (200, &json!(2), 2));
    assert_eq!(w.hub.lock().unwrap().created, vec![("ana".to_string(), json!({ "title": "Menu", "body": "Stays **open**", "labels": ["bug"] }))]);
    assert_eq!(w.api(w.ana, "POST", &url, Value::Null).await.0, 409);
    assert_eq!(w.hub.lock().unwrap().created.len(), 1);

    w.event("opened", 2, "ana").await;
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.count().await, 2, "the new issue is not imported a second time");
    let (_, got) = w.api(w.ana, "GET", &format!("/api/boards/tasks/{id}"), Value::Null).await;
    assert_eq!((&got["task"]["description"], &got["task"]["column_id"]), (&t["description"], &json!(w.doing)));
    w.set(2, |i| (i["body"], i["body_html"]) = (json!("New"), json!("<p>New</p>")));
    w.event("edited", 2, "ana").await;
    let html: String = sqlx::query_scalar("SELECT description FROM tasks WHERE id = $1").bind(id).fetch_one(&w.pool).await.unwrap();
    assert_eq!(html, "<p>New</p><img src=\"/uploads/a.png\">", "an image only Looty has is kept");
    assert_eq!(w.api(w.ana, "PUT", &format!("/api/boards/tasks/{id}/toggle_validation"), Value::Null).await.0, 200);
    assert_eq!(w.hub.lock().unwrap().patches, vec![("ana".to_string(), 2, "closed".to_string())]);
}

#[sqlx::test]
async fn an_issue_is_only_created_when_the_task_can_follow_it(pool: PgPool) {
    let w = W::linked(pool, vec![]).await;
    let new = |body: Value| {
        let w = &w;
        async move {
            let (_, t) = w.api(w.ana, "POST", &format!("/api/boards/columns/{}/tasks", w.todo), body).await;
            w.api(w.ana, "POST", &format!("/api/boards/tasks/{}/github-issue", t["id"].as_str().unwrap()), Value::Null).await
        }
    };
    for body in [json!({ "title": "x", "personal": true }), json!({ "title": "x", "is_per_person": true }), json!({ "title": "x", "due_date": "2026-12-01T00:00:00Z", "repeat": "weekly" })] {
        assert_eq!(new(body).await.1["error"], "github_task_kind");
    }
    assert_eq!(new(json!({ "title": "x", "description": format!("<p>{}</p>", "a".repeat(70_000)) })).await.1["error"], "github_too_long");
    assert!(w.hub.lock().unwrap().created.is_empty());

    sqlx::query("UPDATE github_boards SET label = 'looty'").execute(&w.pool).await.unwrap();
    assert_eq!(new(json!({ "title": "x" })).await.1["labels"][0]["name"], "looty");
    assert_eq!(w.hub.lock().unwrap().created[0].1["labels"], json!(["looty"]));
    w.hub.lock().unwrap().no_issues = true;
    assert_eq!(new(json!({ "title": "x" })).await.1["error"], "github_no_permission");
    sqlx::query("UPDATE github_boards SET synced_until = NULL").execute(&w.pool).await.unwrap();
    assert_eq!(new(json!({ "title": "x" })).await.1["error"], "github_importing");
    sqlx::query("DELETE FROM github_boards").execute(&w.pool).await.unwrap();
    assert_eq!(new(json!({ "title": "x" })).await.1["error"], "github_not_linked");
}

#[sqlx::test]
async fn a_closed_tab_or_a_long_import_leaves_no_issue_without_its_task(pool: PgPool) {
    let w = W::linked(pool, vec![]).await;
    let (_, t) = w.api(w.ana, "POST", &format!("/api/boards/columns/{}/tasks", w.todo), json!({ "title": "x" })).await;
    let url = format!("/api/boards/tasks/{}/github-issue", t["id"].as_str().unwrap());
    let lock = crate::github_sync::lock_of(w.board, 77);
    let importing = lock.lock().await;
    assert_eq!(w.api(w.ana, "POST", &url, Value::Null).await.1["error"], "github_importing");
    drop(importing);
    assert!(w.hub.lock().unwrap().created.is_empty());

    w.hub.lock().unwrap().slow = true;
    assert!(tokio::time::timeout(std::time::Duration::from_millis(250), w.api(w.ana, "POST", &url, Value::Null)).await.is_err());
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!((w.hub.lock().unwrap().created.len(), w.count().await), (1, 1));
    assert_eq!(w.task(1).await.to_string(), t["id"].as_str().unwrap());
}

impl W {
    async fn people(&self, task: Uuid) -> Vec<String> {
        sqlx::query_scalar("SELECT u.name FROM task_assignees a JOIN users u ON u.id::text = a.user_id WHERE a.task_id = $1 ORDER BY 1").bind(task).fetch_all(&self.pool).await.unwrap()
    }

    async fn labels(&self, task: Uuid) -> Vec<String> {
        sqlx::query_scalar("SELECT l.name FROM task_labels t JOIN labels l ON l.id = t.label_id WHERE t.task_id = $1 ORDER BY lower(l.name)").bind(task).fetch_all(&self.pool).await.unwrap()
    }

    async fn label(&self, name: &str) -> Uuid {
        sqlx::query_scalar("SELECT id FROM labels WHERE board_id = $1 AND name = $2").bind(self.board).bind(name).fetch_one(&self.pool).await.unwrap()
    }

    async fn change(&self, user: Uuid, method: &str, task: Uuid, what: &str) -> Value {
        let (s, v) = self.api(user, method, &format!("/api/boards/tasks/{task}/{what}"), Value::Null).await;
        assert!(s == 204 || s == 200, "{s} {v}");
        v["github_error"].clone()
    }

    fn changes(&self) -> Vec<String> {
        std::mem::take(&mut self.hub.lock().unwrap().changes)
    }
}

#[sqlx::test]
async fn labels_of_the_repository_follow_in_both_directions(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    let help = w.label("help wanted").await;
    let bug = w.label("bug").await;
    assert_eq!(w.change(w.ana, "POST", t, &format!("labels/{help}")).await, Value::Null);
    assert_eq!(w.change(w.ana, "DELETE", t, &format!("labels/{bug}")).await, Value::Null);
    assert_eq!(w.changes(), ["ana POST labels help wanted", "ana DELETE labels bug"]);
    w.event("labeled", 1, "ana").await;
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.labels(t).await, ["help wanted"], "the echo changes nothing");
    assert_eq!(w.api(w.ben, "GET", &format!("/api/boards/{}", w.board), Value::Null).await.1["github"][0]["labels"], json!(["bug", "help wanted"]));

    let mine: Uuid = sqlx::query_scalar("INSERT INTO labels (board_id, name, color) VALUES ($1, 'Mine', '#000000') RETURNING id").bind(w.board).fetch_one(&w.pool).await.unwrap();
    for m in ["POST", "DELETE", "POST"] {
        assert_eq!(w.change(w.ben, m, t, &format!("labels/{mine}")).await, Value::Null);
    }
    assert!(w.changes().is_empty(), "a label of Looty is never sent");

    assert_eq!(w.change(w.ben, "POST", t, &format!("labels/{bug}")).await, "github_not_connected");
    w.connect(w.ben, "ben").await;
    assert_eq!(w.change(w.ben, "DELETE", t, &format!("labels/{help}")).await, "github_no_permission");
    assert_eq!(w.labels(t).await, ["bug", "Mine"], "the change stays in Looty");
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.labels(t).await, ["bug", "Mine"]);

    w.set(1, |i| i["labels"] = json!([]));
    sqlx::query("INSERT INTO task_labels (task_id, label_id) VALUES ($1, $2) ON CONFLICT DO NOTHING").bind(t).bind(help).execute(&w.pool).await.unwrap();
    assert_eq!(w.change(w.ana, "DELETE", t, &format!("labels/{help}")).await, Value::Null, "already removed on GitHub");
}

#[sqlx::test]
async fn a_label_deleted_from_the_board_does_not_come_back_by_itself(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    sqlx::query("DELETE FROM labels WHERE name = 'help wanted'").execute(&w.pool).await.unwrap();
    w.hub.lock().unwrap().labels.push("new".into());
    sync_board(&w.state, w.board).await.unwrap();
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM labels WHERE board_id = $1 ORDER BY 1").bind(w.board).fetch_all(&w.pool).await.unwrap();
    assert_eq!(names, ["bug", "new"]);
}

#[sqlx::test]
async fn people_follow_in_both_directions(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    let (ana, ben) = (format!("assignees/{}", w.ana), format!("assignees/{}", w.ben));
    assert_eq!(w.change(w.ana, "POST", t, &ben).await, "github_no_account");
    assert_eq!(w.change(w.ana, "DELETE", t, &ben).await, Value::Null);
    assert!(w.changes().is_empty());
    w.connect(w.ben, "ben").await;
    assert_eq!(w.change(w.ana, "POST", t, &ben).await, Value::Null);
    assert_eq!(w.change(w.ana, "POST", t, &ana).await, Value::Null);
    assert_eq!(w.change(w.ana, "DELETE", t, &ana).await, Value::Null);
    assert_eq!(w.changes(), ["ana POST assignees ben", "ana POST assignees ana", "ana DELETE assignees ana"]);
    w.event("assigned", 1, "ana").await;
    assert_eq!(w.people(t).await, ["ben"], "the echo changes nothing");

    assert_eq!(w.change(w.ben, "POST", t, &ana).await, "github_not_assigned", "GitHub ignores it without an error");
    assert_eq!(w.people(t).await, ["ana", "ben"]);

    w.set(1, |i| i["assignees"] = json!([{ "id": 1, "login": "someone" }]));
    w.event_about("unassigned", 1, "ana", "ben").await;
    assert_eq!(w.people(t).await, ["ana"]);
    let told = || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM notifications WHERE user_id = $1 AND kind = 'assigned' AND actor_id = $2").bind(w.ben).bind(w.ana).fetch_one(&w.pool);
    let before = told().await.unwrap();
    w.set(1, |i| i["assignees"] = json!([{ "id": login_id("ben"), "login": "ben" }]));
    w.event_about("assigned", 1, "ana", "ben").await;
    assert_eq!((w.people(t).await, told().await.unwrap()), (vec!["ana".to_string(), "ben".into()], before + 1));
}

#[sqlx::test]
async fn people_of_a_group_stay_in_looty(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    w.connect(w.ben, "ben").await;
    sqlx::query("INSERT INTO task_assignees (task_id, user_id, via_group) VALUES ($1, $2, TRUE)").bind(t).bind(w.ben.to_string()).execute(&w.pool).await.unwrap();
    w.set(1, |i| i["assignees"] = json!([{ "id": login_id("ben"), "login": "ben" }]));
    w.event("assigned", 1, "ben").await;
    w.set(1, |i| i["assignees"] = json!([]));
    w.event("unassigned", 1, "ben").await;
    assert_eq!(w.people(t).await, ["ben"]);
}

#[sqlx::test]
async fn a_board_linked_earlier_only_follows_later_assignments(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open"), issue(2, "Second", "open")]).await;
    w.connect(w.ben, "ben").await;
    let on = |logins: &[&str]| logins.iter().map(|l| json!({ "id": login_id(l), "login": l })).collect::<Value>();
    w.set(1, |i| i["assignees"] = on(&["ana"]));
    w.set(2, |i| i["assignees"] = on(&["ana"]));
    sqlx::query("UPDATE github_issues SET assignees = NULL").execute(&w.pool).await.unwrap();
    sqlx::query("UPDATE github_boards SET labels = NULL").execute(&w.pool).await.unwrap();
    let (one, two) = (w.task(1).await, w.task(2).await);
    w.set(1, |i| i["assignees"] = on(&["ana", "ben"]));
    w.event("assigned", 1, "ben").await;
    assert_eq!(w.people(one).await, ["ben"], "a message says who has just been assigned");
    sync_board(&w.state, w.board).await.unwrap();
    assert!(w.people(two).await.is_empty());
    w.set(2, |i| i["assignees"] = on(&["ben"]));
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!((w.people(one).await, w.people(two).await), (vec!["ben".to_string()], vec!["ben".to_string()]));
}

#[sqlx::test]
async fn people_and_labels_go_with_a_new_issue(pool: PgPool) {
    let w = W::linked(pool, vec![]).await;
    let help = w.label("help wanted").await;
    let (_, t) = w.api(w.ana, "POST", &format!("/api/boards/columns/{}/tasks", w.todo), json!({ "title": "x", "labels": [help], "assignees": [w.ana, w.ben] })).await;
    let url = format!("/api/boards/tasks/{}/github-issue", t["id"].as_str().unwrap());
    let (s, v) = w.api(w.ana, "POST", &url, Value::Null).await;
    assert_eq!((s, &v["github"]["number"], &v["github_unassigned"]), (200, &json!(1), &json!([w.ben])));
    assert_eq!(w.hub.lock().unwrap().created[0].1["labels"], json!(["help wanted"]));
    assert_eq!(w.changes(), ["ana POST assignees ana"]);
    w.event("opened", 1, "ana").await;
    assert_eq!(w.people(w.task(1).await).await, ["ana", "ben"]);
}

impl W {
    async fn with_api(&self, issues: Vec<Value>) {
        self.api_hub.lock().unwrap().issues = issues.into_iter().map(|i| (i["number"].as_i64().unwrap(), i)).collect();
        let (s, v) = self.api(self.ana, "PUT", &format!("/api/boards/{}/github", self.board), json!({ "repo": "acme/api", "open_column_id": self.doing })).await;
        assert_eq!((s, v.as_array().map(Vec::len)), (200, Some(2)), "{v}");
        sync_board(&self.state, self.board).await.unwrap();
    }

    async fn task_in(&self, repo: i64, n: i64) -> Uuid {
        sqlx::query_scalar("SELECT task_id FROM github_issues WHERE board_id = $1 AND repo_id = $2 AND number = $3").bind(self.board).bind(repo).bind(n).fetch_one(&self.pool).await.unwrap()
    }
}

#[sqlx::test]
async fn two_repositories_share_a_board_without_mixing_their_issues(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "Site", "open")]).await;
    w.with_api(vec![issue(1, "Api", "open")]).await;
    let (site, api) = (w.task_in(77, 1).await, w.task_in(78, 1).await);
    assert_eq!((w.row(site).await, w.row(api).await), (("Site".into(), false, w.todo), ("Api".into(), false, w.doing)));
    let (_, b) = w.api(w.ben, "GET", &format!("/api/boards/{}", w.board), Value::Null).await;
    assert_eq!((&b["github"][0]["repo"], &b["github"][1]["repo"]), (&json!(REPO), &json!("acme/api")));
    assert_eq!((&b["columns"][0]["tasks"][0]["github"]["repo"], &b["columns"][1]["tasks"][0]["github"]["repo"]), (&json!(REPO), &json!("acme/api")));
    let labels: Vec<String> = sqlx::query_scalar("SELECT lower(name) FROM labels WHERE board_id = $1 ORDER BY 1").bind(w.board).fetch_all(&w.pool).await.unwrap();
    assert_eq!(labels, ["api", "bug", "help wanted"], "a label found in both is offered once");

    assert_eq!(w.api(w.ana, "PUT", &format!("/api/boards/tasks/{api}/toggle_validation"), Value::Null).await.0, 200);
    assert_eq!(w.api_hub.lock().unwrap().patches.len(), 1);
    assert!(w.hub.lock().unwrap().patches.is_empty() && !w.row(site).await.1);
    assert_eq!(w.row(api).await.2, w.done);

    let of_site = w.label("help wanted").await;
    assert_eq!(w.change(w.ana, "POST", api, &format!("labels/{of_site}")).await, Value::Null);
    assert!(w.api_hub.lock().unwrap().changes.is_empty(), "a label of another repository is not created in this one");

    let e = json!({ "action": "edited", "issue": { "number": 1 }, "repository": { "id": 78, "full_name": "acme/api", "private": true }, "sender": { "id": 1, "login": "x" } });
    w.api_hub.lock().unwrap().issues.get_mut(&1).unwrap()["title"] = json!("Api 2");
    issue_event(&w.state, &e).await.unwrap();
    assert_eq!((w.row(site).await.0, w.row(api).await.0), ("Site".into(), "Api 2".into()));

    assert_eq!(w.api(w.ana, "PUT", &format!("/api/boards/{}/github", w.board), json!({ "repo": "acme/api", "open_column_id": w.todo })).await.1["error"], "github_already_linked");
    assert_eq!(w.api(w.ana, "DELETE", &format!("/api/boards/{}/github/78", w.board), Value::Null).await.0, 204);
    let left: Vec<Uuid> = sqlx::query_scalar("SELECT task_id FROM github_issues").fetch_all(&w.pool).await.unwrap();
    assert_eq!((left, w.count().await), (vec![site], 2), "the other repository keeps its link");
}

#[sqlx::test]
async fn a_sub_issue_can_live_in_another_repository_of_the_board(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "Site", "open")]).await;
    w.with_api(vec![under(issue(1, "Api", "open"), 1)]).await;
    let (site, api) = (w.task_in(77, 1).await, w.task_in(78, 1).await);
    assert_eq!((w.parent(api).await, w.parent(site).await), (Some(site), None));
    assert_eq!(w.put_under(w.ana, api, None).await, (204, Value::Null));
    assert_eq!(w.parent(api).await, None);
}

#[sqlx::test]
async fn the_repository_of_a_new_issue_is_chosen(pool: PgPool) {
    let w = W::linked(pool, vec![]).await;
    w.with_api(vec![]).await;
    let bug = w.label("bug").await;
    let (_, t) = w.api(w.ana, "POST", &format!("/api/boards/columns/{}/tasks", w.todo), json!({ "title": "x", "labels": [bug] })).await;
    let url = format!("/api/boards/tasks/{}/github-issue", t["id"].as_str().unwrap());
    assert_eq!(w.api(w.ana, "POST", &url, Value::Null).await.1["error"], "github_choose_repo");
    assert_eq!(w.api(w.ana, "POST", &format!("{url}?repo_id=5"), Value::Null).await.1["error"], "github_not_linked");
    let (s, v) = w.api(w.ana, "POST", &format!("{url}?repo_id=78"), Value::Null).await;
    assert_eq!((s, &v["github"]["repo"]), (200, &json!("acme/api")));
    assert_eq!(w.api_hub.lock().unwrap().created[0].1["labels"], json!(["Bug"]), "spelled as in this repository");
    assert!(w.hub.lock().unwrap().created.is_empty());
}

#[sqlx::test]
async fn a_repository_in_error_does_not_stop_the_others(pool: PgPool) {
    let w = W::linked(pool, vec![]).await;
    w.with_api(vec![]).await;
    w.hub.lock().unwrap().down = true;
    w.api_hub.lock().unwrap().issues.insert(4, issue(4, "New", "open"));
    assert!(sync_board(&w.state, w.board).await.is_err());
    assert_eq!(w.row(w.task_in(78, 4).await).await.0, "New");
    let errors: Vec<Option<String>> = sqlx::query_scalar("SELECT last_error FROM github_boards ORDER BY repo_id").fetch_all(&w.pool).await.unwrap();
    assert_eq!(errors, [Some("github_error".to_string()), None]);
}

#[sqlx::test]
async fn renaming_a_task_renames_the_issue(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    let url = format!("/api/boards/tasks/{t}");
    assert_eq!(w.api(w.ben, "PUT", &url, json!({ "title": "Mine" })).await.1["error"], "github_not_connected");
    assert_eq!(w.row(t).await.0, "First");
    assert_eq!(w.connect(w.ben, "ben").await, "/w/x?a=1&github=connected");
    assert_eq!(w.api(w.ben, "PUT", &url, json!({ "title": "Mine" })).await.1["error"], "github_no_permission");
    assert_eq!(w.row(t).await.0, "First");

    // Description changée entre-temps sur GitHub : le nouveau titre ne la fait pas oublier.
    w.set(1, |i| (i["body"], i["body_html"]) = (json!("new"), json!("<p>new</p>")));
    let (s, v) = w.api(w.ana, "PUT", &url, json!({ "title": "Better" })).await;
    assert_eq!((s, &v["title"]), (200, &json!("Better")));
    assert_eq!(w.hub.lock().unwrap().patches, vec![("ana".to_string(), 1, "Better".to_string())]);
    w.event("edited", 1, "ana").await;
    let (title, desc): (String, String) = sqlx::query_as("SELECT title, description FROM tasks WHERE id = $1").bind(t).fetch_one(&w.pool).await.unwrap();
    assert_eq!((title.as_str(), desc.as_str()), ("Better", "<p>new</p>"));

    let a: Uuid = sqlx::query_scalar("SELECT id FROM task_activities WHERE task_id = $1 AND activity_type = 'update_title'").bind(t).fetch_one(&w.pool).await.unwrap();
    assert_eq!(w.api(w.ana, "POST", &format!("{url}/activities/{a}/restore"), Value::Null).await.1["title"], "First");
    assert_eq!(w.hub.lock().unwrap().issues[&1]["title"], "First");
    assert_eq!(w.api(w.ana, "PUT", &url, json!({ "description": "x" })).await.1["error"], "github_read_only");
}

impl W {
    async fn parent(&self, task: Uuid) -> Option<Uuid> {
        sqlx::query_scalar("SELECT parent_id FROM tasks_all WHERE id = $1").bind(task).fetch_one(&self.pool).await.unwrap()
    }

    async fn put_under(&self, user: Uuid, task: Uuid, parent: Option<Uuid>) -> (u16, Value) {
        self.api(user, "PUT", &format!("/api/boards/tasks/{task}/parent"), json!({ "parent_id": parent })).await
    }

    async fn local(&self, title: &str) -> Uuid {
        let (s, v) = self.api(self.ana, "POST", &format!("/api/boards/columns/{}/tasks", self.todo), json!({ "title": title })).await;
        assert_eq!(s, 200);
        v["id"].as_str().unwrap().parse().unwrap()
    }

    async fn sub_event(&self, action: &str, child: i64) {
        let repo = json!({ "id": 77, "full_name": REPO, "private": true });
        let e = json!({ "action": action, "sub_issue": { "number": child }, "sub_issue_repo": repo, "parent_issue": { "number": 1 }, "repository": repo, "sender": { "id": login_id("ana"), "login": "ana" } });
        issue_event(&self.state, &e).await.unwrap();
    }
}

fn under(mut i: Value, parent: i64) -> Value {
    set_parent_url(&mut i, Some(parent));
    i
}

#[sqlx::test]
async fn sub_issues_become_subtasks_whatever_the_order(pool: PgPool) {
    let w = W::linked(pool, vec![under(issue(1, "Child", "open"), 2), issue(2, "Parent", "open"), under(issue(3, "Grandchild", "open"), 1), under(issue(4, "Elsewhere", "open"), 50)]).await;
    let (child, parent, grand, other) = (w.task(1).await, w.task(2).await, w.task(3).await, w.task(4).await);
    assert_eq!((w.parent(child).await, w.parent(grand).await, w.parent(other).await), (Some(parent), Some(child), None));
    let (_, b) = w.api(w.ana, "GET", &format!("/api/boards/{}", w.board), Value::Null).await;
    let t = b["columns"][0]["tasks"].as_array().unwrap().iter().find(|t| t["title"] == "Elsewhere").unwrap();
    assert_eq!(t["github"]["parent"], "acme/site#50");

    // Hiérarchie retournée sur GitHub, lue dans le mauvais ordre : la boucle passagère se défait.
    w.set(2, |i| set_parent_url(i, Some(1)));
    w.sub_event("parent_issue_added", 2).await;
    w.set(1, |i| set_parent_url(i, None));
    w.sub_event("parent_issue_removed", 1).await;
    assert_eq!((w.parent(child).await, w.parent(parent).await, w.parent(grand).await), (None, Some(child), Some(child)));
    let who: Vec<String> = sqlx::query_scalar("SELECT user_id::text FROM task_activities WHERE activity_type = 'set_parent'").fetch_all(&w.pool).await.unwrap();
    assert!(!who.is_empty() && who.iter().all(|u| *u == w.ana.to_string()));
}

#[sqlx::test]
async fn a_moved_sub_issue_is_found_without_a_webhook(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "Child", "open"), issue(2, "Parent", "open")]).await;
    let (child, parent) = (w.task(1).await, w.task(2).await);
    // Comme GitHub : la liste des issues modifiées ne contient pas celle dont seule la parente a changé.
    w.hub.lock().unwrap().quiet = true;
    w.set(1, |i| set_parent_url(i, Some(2)));
    let moved = |at: String| vec![json!({ "event": "closed", "created_at": at, "issue": { "number": 2 } }), json!({ "event": "parent_issue_added", "created_at": at, "issue": { "number": 1 } })];
    for (at, want) in [("2020-01-01T00:00:00Z".to_string(), None), (chrono::Utc::now().to_rfc3339(), Some(parent))] {
        w.hub.lock().unwrap().moves = moved(at);
        sync_board(&w.state, w.board).await.unwrap();
        assert_eq!(w.parent(child).await, want);
    }
}

#[sqlx::test]
async fn changing_the_parent_changes_it_on_github(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "Child", "open"), issue(2, "Parent", "open"), issue(99, "Full", "open"), under(issue(5, "Hidden parent", "open"), 50)]).await;
    let (child, parent, full, hidden) = (w.task(1).await, w.task(2).await, w.task(99).await, w.task(5).await);
    let mine = w.local("Mine").await;
    let changes = || std::mem::take(&mut w.hub.lock().unwrap().changes);

    assert_eq!(w.put_under(w.ana, child, Some(parent)).await.0, 204);
    assert_eq!((w.parent(child).await, changes()), (Some(parent), vec!["ana POST parent 2 of 1".to_string()]));
    assert_eq!(w.put_under(w.ana, parent, Some(child)).await.1["error"], "invalid_parent");
    assert_eq!(w.put_under(w.ana, child, Some(child)).await.1["error"], "invalid_parent");
    w.sub_event("parent_issue_added", 1).await;
    assert_eq!(w.parent(child).await, Some(parent));

    // Refusé par GitHub, ou sans compte : le changement reste dans Looty, et une lecture ne l'annule pas.
    assert_eq!(w.put_under(w.ana, child, Some(full)).await, (200, json!({ "github_error": "github_parent_refused" })));
    assert_eq!(w.put_under(w.ben, child, None).await, (200, json!({ "github_error": "github_not_connected" })));
    w.event("edited", 1, "ana").await;
    assert_eq!((w.parent(child).await, changes()), (None, vec![]));

    // Sous une tâche sans issue : retirée de sa parente sur GitHub, si elle se voyait dans Looty.
    assert_eq!(w.put_under(w.ana, child, Some(mine)).await.0, 204);
    assert_eq!(changes(), vec!["ana DELETE parent 2 of 1"]);
    assert_eq!(w.put_under(w.ana, hidden, Some(mine)).await.0, 204);
    assert!(changes().is_empty());
    w.event("edited", 1, "ana").await;
    assert_eq!(w.parent(child).await, Some(mine));

    let other: Uuid = sqlx::query_scalar("WITH b AS (INSERT INTO boards (workspace_id, name) SELECT workspace_id, 'Other' FROM boards WHERE id = $1 RETURNING id) INSERT INTO board_columns (board_id, name, position) SELECT id, 'C', 1 FROM b RETURNING id").bind(w.board).fetch_one(&w.pool).await.unwrap();
    assert_eq!(w.api(w.ana, "PUT", &format!("/api/boards/tasks/{mine}/move"), json!({ "column_id": other, "position": 1.0 })).await.1["error"], "github_linked");
}

#[sqlx::test]
async fn a_new_issue_takes_its_place_in_the_hierarchy(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "Top", "open"), issue(2, "Leaf", "open")]).await;
    let (top, leaf) = (w.task(1).await, w.task(2).await);
    let (s, v) = w.api(w.ana, "POST", &format!("/api/boards/tasks/{top}/subtasks"), json!({ "title": "Middle" })).await;
    assert_eq!(s, 200);
    let middle: Uuid = v["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(w.put_under(w.ana, leaf, Some(middle)).await.0, 204);
    let (s, v) = w.api(w.ana, "POST", &format!("/api/boards/tasks/{middle}/github-issue"), Value::Null).await;
    assert_eq!((s, &v["github_unparented"], &v["github"]["parent"]), (200, &json!(false), &json!("acme/site#1")));
    assert_eq!(w.hub.lock().unwrap().changes, vec!["ana POST parent 1 of 3", "ana POST parent 3 of 2"]);
}

#[sqlx::test]
async fn an_issue_keeps_its_own_card_under_another(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "Parent", "open"), under(issue(2, "Child", "open"), 1)]).await;
    let (parent, child) = (w.task(1).await, w.task(2).await);
    for done in [true, false] {
        assert_eq!(w.api(w.ana, "PUT", &format!("/api/boards/tasks/{parent}/toggle_validation"), Value::Null).await.0, 200, "an open sub-issue does not hold its parent");
        assert_eq!((w.row(parent).await.1, w.row(child).await.1), (done, false));
    }
    let (_, v) = w.api(w.ana, "POST", &format!("/api/boards/tasks/{parent}/subtasks"), json!({ "title": "Local" })).await;
    assert_eq!(w.api(w.ana, "PUT", &format!("/api/boards/tasks/{parent}/toggle_validation"), Value::Null).await.1["error"], "open_subtasks");
    let local: Uuid = v["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(w.api(w.ana, "PUT", &format!("/api/boards/tasks/{parent}/move"), json!({ "column_id": w.doing, "position": 1.0 })).await.0, 200);
    assert_eq!((w.row(child).await.2, w.row(local).await.2), (w.todo, w.doing));
    assert_eq!(w.api(w.ana, "PUT", &format!("/api/boards/tasks/{child}/toggle_validation"), Value::Null).await.0, 200);
    assert_eq!((w.row(child).await.1, w.row(child).await.2, w.row(parent).await.1), (true, w.done, false));

    assert_eq!(w.api(w.ana, "DELETE", &format!("/api/boards/tasks/{parent}"), Value::Null).await.0, 204);
    let live: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM tasks").fetch_all(&w.pool).await.unwrap();
    assert_eq!((live, w.parent(child).await), (vec![child], None));
    assert_eq!(w.api(w.ana, "POST", &format!("/api/trash/tasks/{parent}/restore"), Value::Null).await.0, 204);
    assert_eq!(w.parent(child).await, Some(parent));
}

#[sqlx::test]
async fn comments_of_an_issue_are_read_once_and_quietly(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open"), issue(2, "Second", "open")]).await;
    let (t, t2) = (w.task(1).await, w.task(2).await);
    sqlx::query("INSERT INTO task_assignees (task_id, user_id) VALUES ($1, $2)").bind(t).bind(w.ben.to_string()).execute(&w.pool).await.unwrap();
    w.say(1, 1, "ana", "old", "2020-01-01T00:00:00Z");
    w.say(2, 1, "zoe", "older friend", "2020-01-02T00:00:00Z");
    // Une pull request n'est pas suivie : ses commentaires non plus.
    w.hub.lock().unwrap().comments.insert(3, comment(3, 50, "zoe", "review", "2020-01-02T00:00:00Z"));
    sync_board(&w.state, w.board).await.unwrap();
    let c = w.comments(t).await;
    assert_eq!(c.len(), 2);
    assert_eq!((&c[0]["user_id"], &c[0]["content"], &c[0]["created_at"]), (&json!(w.ana), &json!("<p>old</p>"), &json!("2020-01-01T00:00:00Z")));
    assert_eq!((&c[1]["user_id"], &c[1]["github_login"]), (&json!(Uuid::nil()), &json!("zoe")));
    assert_eq!(c[1]["github_url"], format!("https://github.com/{REPO}/issues/1#issuecomment-2"));
    assert!(w.comments(t2).await.is_empty() && w.told_ben().await.is_empty());
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.comments(t).await, c);
}

#[sqlx::test]
async fn new_comments_arrive_with_their_author(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    sqlx::query("INSERT INTO task_assignees (task_id, user_id) VALUES ($1, $2)").bind(t).bind(w.ben.to_string()).execute(&w.pool).await.unwrap();
    w.say(1, 1, "zoe", "hello", &now());
    w.comment_event("created", 1, 1).await;
    w.comment_event("created", 1, 1).await;
    w.say(2, 1, "ana", "me too", &now());
    w.comment_event("created", 2, 1).await;
    w.say(3, 1, "ci", "build ok", &now());
    w.comment_event("created", 3, 1).await;
    assert_eq!(w.comments(t).await.len(), 3);
    let mut told = w.told_ben().await;
    told.sort_by_key(|v| v.to_string());
    assert_eq!(told, [json!("ana"), json!("zoe")], "once each, and bots stay quiet");
    {
        let mut h = w.hub.lock().unwrap();
        let c = h.comments.get_mut(&1).unwrap();
        (c["body_html"], c["updated_at"]) = (json!("<p>hello again</p>"), json!("2099-01-01T00:00:00Z"));
    }
    w.comment_event("edited", 1, 1).await;
    assert_eq!(w.comments(t).await[0]["content"], "<p>hello again</p>");
    w.hub.lock().unwrap().comments.get_mut(&2).unwrap()["minimized"] = json!({ "reason": "spam" });
    w.comment_event("edited", 2, 1).await;
    w.hub.lock().unwrap().comments.remove(&1);
    w.comment_event("deleted", 1, 1).await;
    let left = w.comments(t).await;
    assert_eq!((left.len(), &left[0]["github_login"]), (1, &json!("ci")));
    assert_eq!(w.task(1).await, t, "a deleted comment does not detach the issue");
    assert_eq!(w.told_ben().await.len(), 2);
}

#[sqlx::test]
async fn comments_are_followed_without_a_webhook(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    sqlx::query("INSERT INTO task_assignees (task_id, user_id) VALUES ($1, $2)").bind(t).bind(w.ben.to_string()).execute(&w.pool).await.unwrap();
    sync_board(&w.state, w.board).await.unwrap();
    w.say(1, 1, "zoe", "hello", &now());
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!((w.comments(t).await.len(), w.told_ben().await), (1, vec![json!("zoe")]));
    w.hub.lock().unwrap().comments.clear();
    w.recount(1);
    sync_board(&w.state, w.board).await.unwrap();
    assert!(w.comments(t).await.is_empty());
}

#[sqlx::test]
async fn an_issue_labelled_later_brings_its_comments(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    w.hub.lock().unwrap().issues.insert(2, issue(2, "Second", "open"));
    w.say(1, 2, "zoe", "before", "2020-01-01T00:00:00Z");
    w.event("labeled", 2, "ana").await;
    assert_eq!(w.comments(w.task(2).await).await.len(), 1);
}

#[sqlx::test]
async fn a_comment_stays_in_looty_unless_it_is_a_reply(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    let url = format!("/api/boards/tasks/{t}/comments");
    let sent = || w.hub.lock().unwrap().comments.len();
    assert_eq!(w.api(w.ana, "POST", &url, json!({ "content": "<p>internal</p>" })).await.0, 200);
    assert_eq!(sent(), 0);
    let hello = json!({ "content": "<p>Hi <strong>you</strong> <span data-type=\"mention\" data-id=\"1\">@Ben</span></p>", "github": true, "id": "7b0f3b3e-52a4-4a0b-8a55-0d1b8f8f0a01" });
    assert_eq!(w.api(w.ben, "POST", &url, hello.clone()).await.1["error"], "github_not_connected");
    let (s, c) = w.api(w.ana, "POST", &url, hello.clone()).await;
    assert_eq!((s, &c["user_id"], &c["github_login"], &c["content"]), (200, &json!(w.ana), &json!("ana"), &json!("<p>Hi **you** Ben</p>")));
    assert_eq!(w.api(w.ana, "POST", &url, hello).await.1["id"], c["id"], "a replay is not sent twice");
    w.comment_event("created", 900, 1).await;
    assert_eq!((sent(), w.comments(t).await.len()), (1, 2));

    let one = format!("{url}/{}", c["id"].as_str().unwrap());
    assert_eq!(w.api(w.ana, "PUT", &one, json!({ "content": "<p>x</p>" })).await.1["error"], "github_comment_there");
    assert_eq!(w.api(w.ana, "DELETE", &one, Value::Null).await.1["error"], "github_comment_there");
    let error = |b: Value| { let (w, url) = (&w, &url); async move { w.api(w.ana, "POST", url, b).await.1["error"].clone() } };
    assert_eq!(error(json!({ "content": "<p>a</p><img src=\"/uploads/a.png\">", "github": true })).await, "github_comment_files");
    assert_eq!(error(json!({ "content": format!("<p>{}</p>", "a".repeat(70_000)), "github": true })).await, "github_too_long");
    let (_, plain) = w.api(w.ana, "POST", &format!("/api/boards/columns/{}/tasks", w.doing), json!({ "title": "Plain" })).await;
    assert_eq!(w.api(w.ana, "POST", &format!("/api/boards/tasks/{}/comments", plain["id"].as_str().unwrap()), json!({ "content": "<p>a</p>", "github": true })).await.1["error"], "github_no_issue");
    w.connect(w.ben, "locked").await;
    assert_eq!(w.api(w.ben, "POST", &url, json!({ "content": "<p>a</p>", "github": true })).await.1["error"], "github_no_permission");
    assert_eq!((sent(), w.comments(t).await.len()), (1, 2));

    // Tableau délié : la tâche redevient ordinaire, ses commentaires aussi.
    assert_eq!(w.api(w.ana, "DELETE", &format!("/api/boards/{}/github/77", w.board), Value::Null).await.0, 204);
    assert_eq!(w.api(w.ana, "DELETE", &one, Value::Null).await.0, 204);
}

#[sqlx::test]
async fn an_older_app_is_told_which_events_to_tick(pool: PgPool) {
    let w = W::linked(pool, vec![]).await;
    sqlx::query("UPDATE github_app SET last_webhook_at = NOW()").execute(&w.pool).await.unwrap();
    assert_eq!(crate::github::diagnose(&w.pool).await.unwrap().0, "");
    w.hub.lock().unwrap().app_events = Some(json!(["issues", "sub_issues"]));
    assert_eq!(crate::github::diagnose(&w.pool).await.unwrap().0, "github_missing_events");
    let (_, v) = w.api(w.ana, "GET", "/api/admin/github/installations", Value::Null).await;
    assert_eq!(v["missing_events"], json!(["issue_comment"]));
    assert!(v["events_url"].as_str().unwrap().ends_with("/organizations/acme/settings/apps/looty-x/permissions"));
}

async fn assign_ben(w: &W, t: Uuid) {
    sqlx::query("INSERT INTO task_assignees (task_id, user_id) VALUES ($1, $2)").bind(t).bind(w.ben.to_string()).execute(&w.pool).await.unwrap();
}

#[sqlx::test]
async fn an_outsider_is_named_in_notifications(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    assign_ben(&w, w.task(1).await).await;
    w.set(1, |i| i["state"] = json!("closed"));
    w.event("closed", 1, "zoe").await;
    w.set(1, |i| i["assignees"] = json!([]));
    w.event_about("unassigned", 1, "zoe", "ben").await;
    w.connect(w.ben, "ben").await;
    w.set(1, |i| i["assignees"] = json!([{ "id": login_id("ben"), "login": "ben" }]));
    sqlx::query("DELETE FROM task_assignees").execute(&w.pool).await.unwrap();
    w.event_about("assigned", 1, "zoe", "ben").await;
    let ws: Uuid = sqlx::query_scalar("SELECT workspace_id FROM boards WHERE id = $1").bind(w.board).fetch_one(&w.pool).await.unwrap();
    let (_, v) = w.api(w.ben, "GET", &format!("/api/notifications?workspace_id={ws}"), Value::Null).await;
    let told: Vec<_> = v.as_array().unwrap().iter().map(|n| (n["kind"].as_str().unwrap(), n["actor_name"].as_str())).collect();
    assert_eq!(told, [("assigned", Some("zoe")), ("completed", Some("zoe"))]);
}

#[sqlx::test]
async fn a_label_renamed_on_github_follows(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    w.hub.lock().unwrap().labels = vec!["defect".into(), "help wanted".into()];
    w.set(1, |i| i["labels"] = json!([{ "name": "defect" }]));
    w.hub.lock().unwrap().quiet = true;
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.labels(t).await, ["defect"]);
}

#[sqlx::test]
async fn one_failing_board_does_not_stop_the_other(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let b2: Uuid = sqlx::query_scalar("INSERT INTO boards (workspace_id, name) SELECT workspace_id, 'B2' FROM boards WHERE id = $1 RETURNING id").bind(w.board).fetch_one(&w.pool).await.unwrap();
    let mut c = Vec::new();
    for i in 1..3 {
        c.push(sqlx::query_scalar::<_, Uuid>("INSERT INTO board_columns (board_id, name, position) VALUES ($1, 'C', $2) RETURNING id").bind(b2).bind(i as f64).fetch_one(&w.pool).await.unwrap());
    }
    assert_eq!(w.api(w.ana, "PUT", &format!("/api/boards/{b2}/github"), json!({ "repo": REPO, "open_column_id": c[0], "done_column_id": c[1] })).await.0, 200);
    sync_board(&w.state, b2).await.unwrap();
    sqlx::query("DELETE FROM board_columns WHERE board_id = $1").bind(w.board).execute(&w.pool).await.unwrap();
    w.hub.lock().unwrap().issues.insert(2, issue(2, "Second", "open"));
    let e = json!({ "action": "opened", "issue": { "number": 2 }, "repository": { "id": 77, "full_name": REPO, "private": true }, "sender": { "id": 1, "login": "zoe" } });
    assert!(issue_event(&w.state, &e).await.is_err());
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM github_issues WHERE board_id = $1 AND number = 2").bind(b2).fetch_one(&w.pool).await.unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test]
async fn comments_stay_when_the_issue_is_deleted(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    w.say(1, 1, "zoe", "hello", &now());
    w.comment_event("created", 1, 1).await;
    w.hub.lock().unwrap().issues.remove(&1);
    let _ = sync_board(&w.state, w.board).await;
    assert_eq!(w.comments(t).await.len(), 1);
}

#[sqlx::test]
async fn a_sub_issue_is_detached_after_the_repository_was_renamed(pool: PgPool) {
    let mut child = issue(2, "Child", "open");
    set_parent_url(&mut child, Some(1));
    let w = W::linked(pool, vec![issue(1, "Parent", "open"), child]).await;
    let c = w.task(2).await;
    // Le lien date de l'ancien nom du dépôt.
    sqlx::query("UPDATE github_boards SET repo = 'acme/old'").execute(&w.pool).await.unwrap();
    sqlx::query("UPDATE github_issues SET parent = 'acme/old#1' WHERE number = 2").execute(&w.pool).await.unwrap();
    w.event("edited", 1, "ana").await;
    let (s, v) = w.api(w.ana, "PUT", &format!("/api/boards/tasks/{c}/parent"), json!({ "parent_id": null })).await;
    assert!(w.hub.lock().unwrap().changes.iter().any(|x| x.contains("DELETE parent 1")), "{s} {v}");
}

#[sqlx::test]
async fn a_mention_on_github_reaches_the_member(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    w.say_to(1, "zoe", "ben", &now());
    w.comment_event("created", 1, 1).await;
    assert!(w.told(w.ben, "mention").await.is_empty(), "an account nobody connected is unknown");

    w.connect(w.ben, "ben").await;
    w.say_to(2, "zoe", "Ben", &now());
    w.comment_event("created", 2, 1).await;
    w.comment_event("created", 2, 1).await;
    assert_eq!((w.told(w.ben, "mention").await, w.told_ben().await.len()), (vec![json!("zoe")], 0), "not assigned, told once, whatever the case");
    assert!(w.told(w.ana, "mention").await.is_empty());

    assign_ben(&w, t).await;
    w.say_to(3, "ana", "ben", &now());
    w.comment_event("created", 3, 1).await;
    assert_eq!((w.told(w.ben, "mention").await.len(), w.told_ben().await.len()), (2, 0), "assigned and mentioned: one notification");

    w.say_to(4, "ben", "ben", &now());
    w.comment_event("created", 4, 1).await;
    w.say_to(5, "ci", "ben", &now());
    w.comment_event("created", 5, 1).await;
    w.comment_event("edited", 3, 1).await;
    assert_eq!((w.told(w.ben, "mention").await.len(), w.told_ben().await.len()), (2, 0), "neither oneself, nor a bot, nor an edit");

    sqlx::query("DELETE FROM workspace_members WHERE user_id = $1").bind(w.ben.to_string()).execute(&w.pool).await.unwrap();
    w.say_to(6, "zoe", "ben", &now());
    w.comment_event("created", 6, 1).await;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM notifications WHERE user_id = $1 AND kind = 'mention'").bind(w.ben).fetch_one(&w.pool).await.unwrap();
    assert_eq!(n, 2, "someone who left the workspace is not told");
}

#[sqlx::test]
async fn mentions_without_a_webhook_are_told_but_old_ones_are_not(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    w.connect(w.ben, "ben").await;
    w.say_to(1, "zoe", "ben", "2020-01-01T00:00:00Z");
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.comments(w.task(1).await).await.len(), 1);
    assert!(w.told(w.ben, "mention").await.is_empty());
    w.say_to(2, "zoe", "ben", &now());
    sync_board(&w.state, w.board).await.unwrap();
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!(w.told(w.ben, "mention").await, [json!("zoe")]);
}

#[sqlx::test]
async fn a_reply_mentions_people_by_their_github_login(pool: PgPool) {
    let w = W::linked(pool, vec![issue(1, "First", "open")]).await;
    let t = w.task(1).await;
    let ws: Uuid = sqlx::query_scalar("SELECT workspace_id FROM boards WHERE id = $1").bind(w.board).fetch_one(&w.pool).await.unwrap();
    let group: Uuid = sqlx::query_scalar("INSERT INTO member_groups (workspace_id, name) VALUES ($1, 'Devs') RETURNING id").bind(ws).fetch_one(&w.pool).await.unwrap();
    let gus: Uuid = sqlx::query_scalar("INSERT INTO users (email, name) VALUES ('gus@example.org', 'gus') RETURNING id").fetch_one(&w.pool).await.unwrap();
    let at = |id: Uuid, name: &str| format!("<span class=\"mention\" data-type=\"mention\" data-id=\"{id}\">@{name}</span>");
    let url = format!("/api/boards/tasks/{t}/comments");
    let last = || w.hub.lock().unwrap().comments.values().last().unwrap()["body"].as_str().unwrap().to_string();

    assert_eq!(w.api(w.ana, "POST", &url, json!({ "content": format!("<p>{} hi</p>", at(w.ben, "Ben")), "github": true })).await.0, 200);
    assert_eq!(last(), "Ben hi", "not connected: a stranger could have that login");

    w.connect(w.ben, "ben-gh").await;
    // Connecté, mais étranger à l'espace.
    sqlx::query("INSERT INTO github_accounts (user_id, github_id, login, token_enc) VALUES ($1, 4242, 'gus-gh', 'x')").bind(gus).execute(&w.pool).await.unwrap();
    let html = format!("<p>{} {} {} hi</p>", at(w.ben, "Ben"), at(gus, "Gus"), at(group, "Devs"));
    assert_eq!(w.api(w.ana, "POST", &url, json!({ "content": html, "github": true })).await.0, 200);
    assert_eq!(last(), "@ben-gh Gus Devs hi");
    let id = *w.hub.lock().unwrap().comments.keys().last().unwrap();
    w.comment_event("created", id, 1).await;
    assert_eq!(w.told(w.ben, "mention").await, [json!("ana"), json!("ana")], "once per reply, its echo is silent");

    let before = w.hub.lock().unwrap().comments.len();
    assert_eq!(w.api(w.ana, "POST", &url, json!({ "content": format!("<p>{} internal</p>", at(w.ben, "Ben")) })).await.0, 200);
    assert_eq!(w.hub.lock().unwrap().comments.len(), before);
}

#[sqlx::test]
async fn an_unreadable_issue_does_not_hold_back_the_others(pool: PgPool) {
    let w = W::linked(pool, (1..=30).map(|n| issue(n, "I", "open")).collect()).await;
    for n in 1..=30 {
        w.say(n, n, "zoe", "old", "2020-01-01T00:00:00Z");
    }
    let read = || async { sqlx::query_scalar::<_, i64>("SELECT count(*) FROM task_comments").fetch_one(&w.pool).await.unwrap() };
    let asked = || std::mem::take(&mut w.hub.lock().unwrap().comment_reads);
    let fail = |numbers: std::ops::RangeInclusive<i64>, s: u16| w.hub.lock().unwrap().unreadable = numbers.map(|n| (n, s)).collect();

    // Les plus récentes sont lues d'abord.
    fail(1..=30, 429);
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!((asked(), read().await), (vec![30], 0), "GitHub asks to wait: nothing more is sent");
    fail(1..=30, 502);
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!((asked().len(), read().await), (20, 0), "GitHub is down: it is not asked a thousand times");
    fail(30..=30, 502);
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!((asked().len(), read().await), (30, 29));
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!((asked(), read().await), (vec![30], 29), "only the failed one is tried again");
    fail(1..=0, 0);
    sync_board(&w.state, w.board).await.unwrap();
    sync_board(&w.state, w.board).await.unwrap();
    assert_eq!((asked(), read().await), (vec![30], 30));
}
