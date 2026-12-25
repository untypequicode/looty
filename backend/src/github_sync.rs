//! Tableaux reliés à un dépôt GitHub : lien, import et synchronisation des issues (ADR 0026).

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use uuid::Uuid;

use crate::access::{require_ws_admin, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::github::{self, GhError};
use crate::state::AppState;

const PER_PAGE: usize = 100;
const MAX_PAGES: usize = 50;
const MAX_LABEL_PAGES: usize = 5;
const MAX_EVENT_PAGES: usize = 5;
const SYNC_WAIT: Duration = Duration::from_secs(20);
const MAX_COMMENTED_ISSUES: i64 = 1000;
const MAX_FAILED_ISSUES: usize = 20;
const MAX_ASSIGNEES: i64 = 10;
const MAX_TITLE: usize = 255;
const MAX_BODY: usize = 65_536;
const LOCK_WAIT: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 15 });

#[derive(Serialize, sqlx::FromRow, Clone)]
pub struct IssueRef {
    #[serde(skip)]
    pub task_id: Uuid,
    pub number: i64,
    pub url: String,
    pub repo: String,
    pub state_by: Option<String>,
    /// Issue parente sur GitHub, « propriétaire/dépôt#numéro », même absente du tableau.
    pub parent: Option<String>,
}

const ISSUE_REF: &str = "SELECT i.task_id, i.number, i.url, b.repo, i.state_by, i.parent FROM github_issues i JOIN github_boards b ON b.board_id = i.board_id AND b.repo_id = i.repo_id";

pub(crate) async fn issue_of(pool: &PgPool, task_id: Uuid) -> ApiResult<Option<IssueRef>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!("{ISSUE_REF} WHERE i.task_id = $1"))).bind(task_id).fetch_optional(pool).await?)
}

pub(crate) async fn issues_of_board(pool: &PgPool, board_id: Uuid) -> ApiResult<Vec<IssueRef>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!("{ISSUE_REF} WHERE i.board_id = $1 AND i.task_id IS NOT NULL"))).bind(board_id).fetch_all(pool).await?)
}

/// La tâche ou l'une de ses sous-tâches suit une issue.
pub(crate) async fn has_issue_below(pool: &PgPool, task_id: Uuid) -> ApiResult<bool> {
    Ok(sqlx::query_scalar(
        "WITH RECURSIVE sub AS (SELECT id FROM tasks WHERE id = $1 UNION SELECT t.id FROM tasks t JOIN sub ON t.parent_id = sub.id)
         SELECT EXISTS(SELECT 1 FROM github_issues g JOIN sub ON sub.id = g.task_id)",
    )
    .bind(task_id)
    .fetch_one(pool)
    .await?)
}

#[derive(Serialize, sqlx::FromRow, Clone)]
pub struct BoardLink {
    pub repo_id: i64,
    pub repo: String,
    pub private: bool,
    pub label: Option<String>,
    pub open_column_id: Option<Uuid>,
    pub imported: bool,
    pub last_sync_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    /// Étiquettes du dépôt : les autres labels du tableau ne sont pas envoyés.
    pub labels: Vec<String>,
}

pub(crate) async fn board_links(pool: &PgPool, board_id: Uuid) -> ApiResult<Vec<BoardLink>> {
    Ok(sqlx::query_as("SELECT repo_id, repo, private, label, open_column_id, synced_until IS NOT NULL AS imported, last_sync_at, last_error, COALESCE(labels, '{}') AS labels FROM github_boards WHERE board_id = $1 ORDER BY created_at, repo")
        .bind(board_id)
        .fetch_all(pool)
        .await?)
}

/// Ferme ou rouvre l'issue de la tâche, au nom de `user`. À appeler **avant** de changer la tâche : si GitHub
/// refuse, la tâche ne bouge pas. Sans effet pour une tâche sans issue.
pub(crate) async fn push_state(state: &AppState, user: Uuid, task_id: Uuid, done: bool) -> ApiResult<()> {
    let want = if done { "closed" } else { "open" };
    let Some(v) = edit_issue(state, user, task_id, json!({ "state": want, "state_reason": if done { "completed" } else { "reopened" } })).await? else { return Ok(()) };
    if v["state"] != want {
        return Err(GhError::Forbidden.into());
    }
    let login = github::login_of(&state.pool, user).await?.map(|a| a.0);
    sqlx::query("UPDATE github_issues SET state = $2, state_by = $3 WHERE task_id = $1").bind(task_id).bind(want).bind(login).execute(&state.pool).await?;
    Ok(())
}

/// Renomme l'issue de la tâche, au nom de `user`, puis la tâche. Si GitHub refuse, la tâche garde son titre.
pub(crate) async fn push_title(state: &AppState, user: Uuid, task_id: Uuid, title: &str) -> ApiResult<()> {
    let pool = &state.pool;
    let Some((board, repo)) = sqlx::query_as::<_, (Uuid, i64)>("SELECT board_id, repo_id FROM github_issues WHERE task_id = $1").bind(task_id).fetch_optional(pool).await? else { return Ok(()) };
    // Sinon, une lecture commencée avant l'envoi remettrait l'ancien titre.
    let lock = lock_of(board, repo);
    let _one = tokio::time::timeout(LOCK_WAIT, lock.lock()).await.map_err(|_| ApiError::bad_request("github_importing"))?;
    let (old, seen): (String, String) = sqlx::query_as("SELECT t.title, i.content_hash FROM tasks t JOIN github_issues i ON i.task_id = t.id WHERE t.id = $1").bind(task_id).fetch_optional(pool).await?.ok_or(ApiError::NotFound)?;
    let Some(mut issue) = edit_issue(state, user, task_id, json!({ "title": title })).await? else { return Ok(()) };
    let (now, hash) = title_and_hash(&issue, 0);
    if now != title {
        return Err(GhError::Forbidden.into());
    }
    sqlx::query("UPDATE tasks SET title = $2, updated_at = NOW() WHERE id = $1").bind(task_id).bind(title).execute(pool).await?;
    // Une description changée entre-temps sur GitHub reste à reprendre.
    issue["title"] = json!(old);
    if title_and_hash(&issue, 0).1 == seen {
        sqlx::query("UPDATE github_issues SET content_hash = $2 WHERE task_id = $1").bind(task_id).bind(hash).execute(pool).await?;
    }
    Ok(())
}

/// L'issue modifiée, ou `None` si la tâche n'en suit pas ou plus.
async fn edit_issue(state: &AppState, user: Uuid, task_id: Uuid, body: Value) -> ApiResult<Option<Value>> {
    let Some(issue) = issue_of(&state.pool, task_id).await? else { return Ok(None) };
    let token = github::user_token(&state.pool, user).await?;
    let req = github::http().patch(format!("{}/repos/{}/issues/{}", github::api_base(), issue.repo, issue.number)).bearer_auth(&token).json(&body);
    match github::send(req).await {
        // « Introuvable » : issue supprimée, ou personne sans accès au dépôt.
        Err(GhError::NotFound) => if detach_if_gone(state, task_id).await? { Ok(None) } else { Err(GhError::Forbidden.into()) },
        r => Ok(Some(as_user(state, user, &token, r).await?.0)),
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Change {
    Label(Uuid),
    Assignee(Uuid),
    Parent,
}

/// Reporte sur l'issue, au nom de `user`, une étiquette, une personne ou la tâche parente qui vient de changer sur la tâche. À appeler
/// **après** le changement : il reste dans Looty même si GitHub refuse, et la raison est rendue.
pub(crate) async fn push_change(state: &AppState, user: Uuid, task: Uuid, change: Change) -> Option<String> {
    let state = state.clone();
    let done = tokio::spawn(async move { change_issue(&state, user, task, change).await }).await;
    match done {
        Ok(Ok(())) => None,
        Ok(Err(ApiError::BadRequest(m))) => Some(m),
        e => {
            tracing::error!("github: push of a change: {e:?}");
            Some("github_error".into())
        }
    }
}

async fn change_issue(state: &AppState, user: Uuid, task: Uuid, change: Change) -> ApiResult<()> {
    let pool = &state.pool;
    let Some((board, repo)) = sqlx::query_as::<_, (Uuid, i64)>("SELECT board_id, repo_id FROM github_issues WHERE task_id = $1").bind(task).fetch_optional(pool).await? else { return Ok(()) };
    let label = match change {
        Change::Label(id) => {
            let name: Option<String> = sqlx::query_scalar("SELECT x FROM github_boards g CROSS JOIN unnest(g.labels) x JOIN labels l ON lower(l.name) = lower(x) WHERE g.board_id = $1 AND l.id = $2 AND g.repo_id = $3 LIMIT 1").bind(board).bind(id).bind(repo).fetch_optional(pool).await?;
            if name.is_none() {
                return Ok(());
            }
            name
        }
        Change::Assignee(_) | Change::Parent => None,
    };
    // Sinon, une lecture commencée avant l'envoi annulerait le changement dans Looty.
    let lock = lock_of(board, repo);
    let _one = tokio::time::timeout(LOCK_WAIT, lock.lock()).await.map_err(|_| ApiError::bad_request("github_importing"))?;
    let Some(link) = load_link(pool, board, repo).await? else { return Ok(()) };
    let Some((number, labels, assignees, parent)) = sqlx::query_as::<_, (i64, Vec<String>, Option<Vec<i64>>, Option<String>)>("SELECT number, labels, assignees, parent FROM github_issues WHERE task_id = $1").bind(task).fetch_optional(pool).await? else { return Ok(()) };
    let refused = |e: ApiError, gone: bool| if gone { Ok(()) } else { Err(e) };
    match change {
        Change::Label(id) => {
            let name = label.unwrap_or_default();
            // L'état du moment, pas celui de la demande : deux clics rapides peuvent arriver dans le désordre.
            let want: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM task_labels WHERE task_id = $1 AND label_id = $2)").bind(task).bind(id).fetch_one(pool).await?;
            if labels.iter().any(|l| l.eq_ignore_ascii_case(&name)) == want {
                return Ok(());
            }
            let token = github::user_token(pool, user).await?;
            match put_label(&link, number, &token, &name, want).await {
                Ok(()) => {}
                Err(GhError::NotFound) => return refused(GhError::Forbidden.into(), detach_if_gone(state, task).await?),
                r => as_user(state, user, &token, r).await?,
            }
            sqlx::query("UPDATE github_issues SET labels = ARRAY(SELECT x FROM unnest(labels) x WHERE lower(x) <> lower($2)) || CASE WHEN $3 THEN ARRAY[$2] ELSE '{}'::text[] END WHERE task_id = $1").bind(task).bind(&name).bind(want).execute(pool).await?;
        }
        Change::Assignee(who) => {
            let want: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM task_assignees WHERE task_id = $1 AND user_id = $2)").bind(task).bind(who.to_string()).fetch_one(pool).await?;
            let Some((id, login)) = sqlx::query_as::<_, (i64, String)>("SELECT github_id, login FROM github_accounts WHERE user_id = $1").bind(who).fetch_optional(pool).await? else {
                return if want { Err(ApiError::bad_request("github_no_account")) } else { Ok(()) };
            };
            if assignees.is_some_and(|a| a.contains(&id) == want) {
                return Ok(());
            }
            let token = github::user_token(pool, user).await?;
            match put_assignee(&link, number, &token, id, &login, want).await {
                Ok(true) => {}
                Ok(false) => return Err(ApiError::bad_request("github_not_assigned")),
                Err(GhError::NotFound) => return refused(GhError::Forbidden.into(), detach_if_gone(state, task).await?),
                Err(e) => return as_user(state, user, &token, Err(e)).await,
            }
            sqlx::query("UPDATE github_issues SET assignees = CASE WHEN $3 THEN array_append(array_remove(assignees, $2), $2) ELSE array_remove(assignees, $2) END WHERE task_id = $1 AND assignees IS NOT NULL").bind(task).bind(id).bind(want).execute(pool).await?;
        }
        Change::Parent => {
            let above: Option<Uuid> = sqlx::query_scalar("SELECT parent_id FROM tasks WHERE id = $1").bind(task).fetch_one(pool).await?;
            let want = match above {
                Some(p) => issue_of(pool, p).await?.map(|i| format!("{}#{}", i.repo, i.number)),
                None => None,
            };
            // Une issue parente absente du tableau ne s'est jamais vue dans Looty : on n'y touche pas.
            let hidden = match &parent {
                Some(p) => task_of(pool, board, p).await?.is_none(),
                None => true,
            };
            if same_issue(want.as_deref(), parent.as_deref()) || (want.is_none() && hidden) {
                return Ok(());
            }
            let token = github::user_token(pool, user).await?;
            match put_parent(&link.repo, number, &token, want.as_deref()).await {
                Ok(()) => {}
                Err(GhError::NotFound) => return refused(GhError::Forbidden.into(), detach_if_gone(state, task).await?),
                Err(GhError::Other(422)) => return Err(ApiError::bad_request("github_parent_refused")),
                Err(e) => return as_user(state, user, &token, Err(e)).await,
            }
            save_parent(pool, task, want.as_deref()).await?;
        }
    }
    Ok(())
}

async fn put_label(link: &Link, number: i64, token: &str, name: &str, want: bool) -> Result<(), GhError> {
    let base = format!("{}/repos/{}/issues/{number}/labels", github::api_base(), link.repo);
    let sent = if want {
        github::send(github::http().post(base).bearer_auth(token).json(&json!({ "labels": [name] }))).await
    } else {
        // Ces noms disparaîtraient de l'adresse, qui désignerait alors toutes les étiquettes de l'issue.
        if matches!(name, "." | "..") {
            return Err(GhError::Forbidden);
        }
        let mut url = reqwest::Url::parse(&base).map_err(|_| GhError::Other(0))?;
        url.path_segments_mut().map_err(|()| GhError::Other(0))?.push(name);
        github::send(github::http().delete(url).bearer_auth(token)).await
    };
    let now = match sent {
        Ok((v, _)) => json!({ "labels": v }),
        // « Introuvable » se dit aussi d'une étiquette déjà retirée.
        Err(GhError::NotFound) if !want => github::get_json(&format!("/repos/{}/issues/{number}", link.repo), token).await?,
        Err(e) => return Err(e),
    };
    if has_label(&now, Some(name)) == want { Ok(()) } else { Err(GhError::Forbidden) }
}

/// GitHub ignore sans le dire une personne qui ne peut pas être assignée : `false` dans ce cas.
async fn put_assignee(link: &Link, number: i64, token: &str, id: i64, login: &str, want: bool) -> Result<bool, GhError> {
    let url = format!("{}/repos/{}/issues/{number}/assignees", github::api_base(), link.repo);
    let req = if want { github::http().post(url) } else { github::http().delete(url) };
    match github::send(req.bearer_auth(token).json(&json!({ "assignees": [login] }))).await {
        Ok((v, _)) => Ok(assignee_ids(&v).is_some_and(|a| a.contains(&id) == want)),
        Err(GhError::Other(422)) => Ok(false),
        Err(e) => Err(e),
    }
}

/// Issue parente, « propriétaire/dépôt#numéro » ; `None` si la réponse n'en dit rien. Sans parente, GitHub omet le champ.
fn parent_of(issue: &Value) -> Option<Option<String>> {
    match issue["parent_issue_url"].as_str() {
        Some(url) => {
            let (repo, number) = url.split_once("/repos/")?.1.split_once("/issues/")?;
            Some(Some(format!("{repo}#{number}")))
        }
        None => issue.get("sub_issues_summary").map(|_| None),
    }
}

fn same_issue(a: Option<&str>, b: Option<&str>) -> bool {
    a.map(str::to_lowercase) == b.map(str::to_lowercase)
}

async fn task_of(pool: &PgPool, board: Uuid, issue: &str) -> ApiResult<Option<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT t.id FROM github_issues i JOIN github_boards b ON b.board_id = i.board_id AND b.repo_id = i.repo_id JOIN tasks t ON t.id = i.task_id
         WHERE i.board_id = $1 AND lower(b.repo || '#' || i.number) = lower($2)",
    )
    .bind(board)
    .bind(issue)
    .fetch_optional(pool)
    .await?)
}

async fn save_parent(pool: &PgPool, task: Uuid, parent: Option<&str>) -> ApiResult<()> {
    sqlx::query("UPDATE github_issues SET parent = $2 WHERE task_id = $1").bind(task).bind(parent).execute(pool).await?;
    Ok(())
}

async fn put_parent(repo: &str, number: i64, token: &str, want: Option<&str>) -> Result<(), GhError> {
    let issue = github::get_json(&format!("/repos/{repo}/issues/{number}"), token).await?;
    // GitHub attend l'identifiant de la sous-issue, pas son numéro.
    let id = issue["id"].as_i64().ok_or(GhError::Other(200))?;
    let now = parent_of(&issue).flatten();
    if same_issue(now.as_deref(), want) {
        return Ok(());
    }
    let url = |parent: &str, path: &str| {
        let (repo, number) = parent.split_once('#').unwrap_or_default();
        format!("{}/repos/{repo}/issues/{number}/{path}", github::api_base())
    };
    let req = match (want, now) {
        (Some(p), _) => github::http().post(url(p, "sub_issues")).json(&json!({ "sub_issue_id": id, "replace_parent": true })),
        (None, Some(p)) => github::http().delete(url(&p, "sub_issue")).json(&json!({ "sub_issue_id": id })),
        (None, None) => return Ok(()),
    };
    match github::send(req.bearer_auth(token)).await {
        // L'issue elle-même vient d'être lue : c'est la parente qui manque ou se refuse.
        Err(GhError::NotFound) => Err(GhError::Forbidden),
        r => r.map(|_| ()),
    }
}

fn assignee_ids(issue: &Value) -> Option<Vec<i64>> {
    Some(issue["assignees"].as_array()?.iter().filter_map(|a| a["id"].as_i64()).collect())
}

#[derive(Serialize)]
pub struct Created {
    #[serde(flatten)]
    task: crate::board::TaskWithEnrichment,
    /// Personnes de la tâche que GitHub n'a pas assignées.
    github_unassigned: Vec<Uuid>,
    /// GitHub n'a pas repris toute la hiérarchie de la tâche.
    github_unparented: bool,
}

#[derive(Deserialize)]
pub struct Target {
    /// Facultatif quand le tableau ne suit qu'un dépôt.
    repo_id: Option<i64>,
}

pub async fn create_issue(State(state): State<AppState>, user: AuthUser, Path(task): Path<Uuid>, Query(to): Query<Target>) -> ApiResult<Json<Created>> {
    // À part : un onglet fermé entre-temps laisserait une issue sans lien, importée ensuite en double.
    tokio::spawn(issue_from_task(state, user, task, to.repo_id)).await.unwrap_or_else(|e| {
        tracing::error!("github: create issue: {e}");
        Err(ApiError::bad_request("github_error"))
    })
}

async fn issue_from_task(state: AppState, user: AuthUser, task: Uuid, repo: Option<i64>) -> ApiResult<Json<Created>> {
    let pool = &state.pool;
    let ctx = crate::access::task_ctx_for(pool, &user, task).await?;
    crate::access::require_perm(pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    let repo = match (repo, board_links(pool, ctx.board_id).await?.as_slice()) {
        (_, []) => return Err(ApiError::bad_request("github_not_linked")),
        (Some(r), _) => r,
        (None, [only]) => only.repo_id,
        (None, _) => return Err(ApiError::bad_request("github_choose_repo")),
    };
    // Tenu jusqu'à l'enregistrement du lien : sinon, le message de GitHub importerait l'issue une seconde fois.
    let lock = lock_of(ctx.board_id, repo);
    let _one = tokio::time::timeout(LOCK_WAIT, lock.lock()).await.map_err(|_| ApiError::bad_request("github_importing"))?;
    let link = load_link(pool, ctx.board_id, repo).await?.ok_or_else(|| ApiError::bad_request("github_not_linked"))?;
    if link.synced_until.is_none() {
        return Err(ApiError::bad_request("github_importing"));
    }
    if issue_of(pool, task).await?.is_some() {
        return Err(ApiError::Conflict("github_has_issue".into()));
    }
    let (title, description, ordinary): (String, Option<String>, bool) =
        sqlx::query_as("SELECT title, description, private_to IS NULL AND repeat IS NULL AND NOT is_per_person AND NOT is_completed FROM tasks WHERE id = $1")
            .bind(task)
            .fetch_one(pool)
            .await?;
    if !ordinary {
        return Err(ApiError::bad_request("github_task_kind"));
    }
    let body = crate::ai_pages::html_to_markdown(description.as_deref().unwrap_or_default());
    if body.chars().count() > MAX_BODY {
        return Err(ApiError::bad_request("github_too_long"));
    }
    // Seulement les étiquettes du dépôt : GitHub y créerait les autres.
    let mut labels: Vec<String> = sqlx::query_scalar(
        "SELECT x FROM github_boards g CROSS JOIN unnest(g.labels) x
         WHERE g.board_id = $1 AND g.repo_id = $3 AND lower(x) IN (SELECT lower(l.name) FROM task_labels t JOIN labels l ON l.id = t.label_id WHERE t.task_id = $2)",
    )
    .bind(ctx.board_id)
    .bind(task)
    .bind(repo)
    .fetch_all(pool)
    .await?;
    labels.extend(link.label.clone().filter(|w| !labels.iter().any(|l| l.eq_ignore_ascii_case(w))));

    let token = github::user_token(pool, user.id).await?;
    let req = github::http().post(format!("{}/repos/{}/issues", github::api_base(), link.repo)).bearer_auth(&token).json(&json!({ "title": title, "body": body, "labels": labels }));
    let (issue, _) = match github::send(req).await {
        Err(GhError::NotFound) => return Err(GhError::Forbidden.into()),
        r => as_user(&state, user.id, &token, r).await?,
    };
    let (Some(number), Some(url)) = (issue["number"].as_i64(), issue["html_url"].as_str()) else { return Err(GhError::Other(201).into()) };
    let (_, hash) = title_and_hash(&issue, number);
    sqlx::query("INSERT INTO github_issues (board_id, number, task_id, url, state, content_hash, repo_id) VALUES ($1, $2, $3, $4, 'open', $5, $6)")
        .bind(ctx.board_id)
        .bind(number)
        .bind(task)
        .bind(url)
        .bind(hash)
        .bind(repo)
        .execute(pool)
        .await?;
    sync_labels(&state, &link, task, &issue, &[], false).await?;

    // Une par une, une fois l'issue créée : une seule personne refusée ferait échouer la création.
    let people: Vec<(Uuid, Option<i64>, Option<String>)> = sqlx::query_as(
        "SELECT u.id, g.github_id, g.login FROM task_assignees a JOIN users u ON u.id::text = a.user_id LEFT JOIN github_accounts g ON g.user_id = u.id
         WHERE a.task_id = $1 AND NOT a.via_group ORDER BY g.github_id IS NULL, u.name LIMIT $2",
    )
    .bind(task)
    .bind(MAX_ASSIGNEES)
    .fetch_all(pool)
    .await?;
    let (mut assigned, mut github_unassigned) = (Vec::new(), Vec::new());
    for (who, id, login) in people {
        match (id, login) {
            (Some(id), Some(login)) if matches!(put_assignee(&link, number, &token, id, &login, true).await, Ok(true)) => assigned.push(id),
            _ => github_unassigned.push(who),
        }
    }
    sqlx::query("UPDATE github_issues SET assignees = $2 WHERE task_id = $1").bind(task).bind(&assigned).execute(pool).await?;
    let github_unparented = !place_issue(pool, task, &token).await?;
    crate::board::log_activity(pool, task, user.id, "create_issue", None, Some(json!({ "number": number }))).await;
    crate::board::emit_task(&state, ctx.workspace_id, "TASK_UPDATED", task).await;
    Ok(Json(Created { task: crate::board::load_task_enriched(pool, task).await?, github_unassigned, github_unparented }))
}

/// Range une nouvelle issue sous celle de la tâche parente, et sous elle les issues de ses sous-tâches.
async fn place_issue(pool: &PgPool, task: Uuid, token: &str) -> ApiResult<bool> {
    let pairs: Vec<(Uuid, String, i64, String)> = sqlx::query_as(
        "SELECT t.id, cb.repo, c.number, pb.repo || '#' || p.number FROM tasks t
         JOIN github_issues c ON c.task_id = t.id JOIN github_boards cb ON cb.board_id = c.board_id AND cb.repo_id = c.repo_id
         JOIN github_issues p ON p.task_id = t.parent_id JOIN github_boards pb ON pb.board_id = p.board_id AND pb.repo_id = p.repo_id
         WHERE c.parent IS NULL AND (t.id = $1 OR t.parent_id = $1) ORDER BY t.id = $1 DESC, t.position",
    )
    .bind(task)
    .fetch_all(pool)
    .await?;
    let mut all = true;
    for (id, repo, number, parent) in pairs {
        match put_parent(&repo, number, token, Some(&parent)).await {
            Ok(()) => save_parent(pool, id, Some(&parent)).await?,
            Err(_) => all = false,
        }
    }
    Ok(all)
}

async fn detach_if_gone(state: &AppState, task_id: Uuid) -> ApiResult<bool> {
    let Some((board, repo, number)) = sqlx::query_as::<_, (Uuid, i64, i64)>("SELECT board_id, repo_id, number FROM github_issues WHERE task_id = $1").bind(task_id).fetch_optional(&state.pool).await? else { return Ok(true) };
    let Some(link) = load_link(&state.pool, board, repo).await? else { return Ok(true) };
    let Ok(token) = github::repo_token(&state.pool, link.repo_id, &link.repo).await else { return Ok(false) };
    if !matches!(github::get_json(&format!("/repos/{}/issues/{number}", link.repo), &token).await, Err(GhError::NotFound)) {
        return Ok(false);
    }
    detach(state, &link, number).await?;
    Ok(true)
}

pub fn board_routes() -> Router<AppState> {
    Router::new().route("/", get(status).put(link)).route("/{repo_id}", axum::routing::delete(unlink)).route("/sync", post(sync_now))
}

pub fn user_routes() -> Router<AppState> {
    Router::new().route("/repos", get(repos)).route("/count", get(count))
}

async fn require_board_admin(state: &AppState, user: &AuthUser, board: Uuid) -> ApiResult<Uuid> {
    let ws = crate::access::board_workspace_for(&state.pool, user, board).await?;
    require_ws_admin(&state.pool, user, ws).await?;
    Ok(ws)
}

pub(crate) async fn announce(state: &AppState, ws: Uuid, board: Uuid) {
    state.emit(ws, json!({ "type": "BOARD_GITHUB_UPDATED", "board_id": board })).await;
}

async fn status(State(state): State<AppState>, user: AuthUser, Path(board): Path<Uuid>) -> ApiResult<Json<Value>> {
    require_board_admin(&state, &user, board).await?;
    let app = github::app(&state.pool).await?;
    let account = github::login_of(&state.pool, user.id).await?;
    Ok(Json(json!({
        "available": app.is_some(),
        "install_url": app.map(|a| a.install_url()),
        "account": account.map(|(login, broken)| json!({ "login": login, "broken": broken })),
        "links": board_links(&state.pool, board).await?,
    })))
}

fn can_write(repo: &Value) -> bool {
    ["push", "maintain", "admin"].iter().any(|p| repo["permissions"][p] == true)
}

async fn repos(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    let token = github::user_token(&state.pool, user.id).await?;
    let installs = as_user(&state, user.id, &token, github::get_json("/user/installations?per_page=100", &token).await).await?;
    let mut out = Vec::new();
    for i in installs["installations"].as_array().into_iter().flatten() {
        let Some(id) = i["id"].as_i64() else { continue };
        for page in 1..=10 {
            let v = as_user(&state, user.id, &token, github::get_json(&format!("/user/installations/{id}/repositories?per_page=100&page={page}"), &token).await).await?;
            let list = v["repositories"].as_array().cloned().unwrap_or_default();
            out.extend(list.iter().filter(|r| can_write(r)).map(|r| json!({ "repo": r["full_name"], "private": r["private"], "issues": r["has_issues"] != false })));
            if list.len() < 100 {
                break;
            }
        }
    }
    out.sort_by_key(|r| r["repo"].as_str().unwrap_or_default().to_lowercase());
    Ok(Json(out))
}

#[derive(Deserialize)]
struct CountReq {
    repo: String,
    label: Option<String>,
}

/// Par la recherche, qui sait écarter les pull requests.
async fn count(State(state): State<AppState>, user: AuthUser, Query(p): Query<CountReq>) -> ApiResult<Json<Value>> {
    if !valid_repo(&p.repo) {
        return Err(ApiError::bad_request("github_not_found"));
    }
    let token = github::user_token(&state.pool, user.id).await?;
    let label = p.label.unwrap_or_default().replace(['"', '\\'], "");
    let q = format!("repo:{} is:issue is:open{}", p.repo, if label.trim().is_empty() { String::new() } else { format!(" label:\"{}\"", label.trim()) });
    let req = github::http().get(format!("{}/search/issues", github::api_base())).query(&[("q", q.as_str()), ("per_page", "1")]).bearer_auth(&token);
    let (v, _) = as_user(&state, user.id, &token, github::send(req).await).await?;
    Ok(Json(json!({ "count": v["total_count"] })))
}

async fn as_user<T>(state: &AppState, user: Uuid, token: &str, r: Result<T, GhError>) -> ApiResult<T> {
    match r {
        Err(GhError::Unauthorized) => {
            github::mark_broken(&state.pool, user, token).await;
            Err(ApiError::bad_request("github_reconnect"))
        }
        r => Ok(r?),
    }
}

fn valid_repo(repo: &str) -> bool {
    let ok = |s: &str| !s.is_empty() && s.len() <= 100 && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    matches!(repo.split('/').collect::<Vec<_>>().as_slice(), [owner, name] if ok(owner) && ok(name))
}

#[derive(Deserialize)]
struct LinkReq {
    repo: String,
    label: Option<String>,
    open_column_id: Uuid,
    /// Commune à tous les dépôts du tableau ; absente : celle qu'il a déjà.
    done_column_id: Option<Uuid>,
}

struct Repo {
    id: i64,
    name: String,
    private: bool,
    label: Option<String>,
}

async fn check_repo(state: &AppState, user: Uuid, repo: &str, label: Option<&str>) -> ApiResult<Repo> {
    if !valid_repo(repo) {
        return Err(ApiError::bad_request("github_not_found"));
    }
    let label = label.map(str::trim).filter(|l| !l.is_empty()).map(str::to_string);
    if label.as_ref().is_some_and(|l| l.chars().count() > 100) {
        return Err(ApiError::bad_request("invalid_name"));
    }
    // L'application est commune à l'instance : c'est l'accès de la personne qui compte, pas celui de l'application,
    // sinon un espace pourrait lire les dépôts privés d'un autre.
    let token = github::user_token(&state.pool, user).await?;
    let v = as_user(state, user, &token, github::get_json(&format!("/repos/{repo}"), &token).await).await?;
    if !can_write(&v) {
        return Err(GhError::Forbidden.into());
    }
    if v["has_issues"] == false {
        return Err(ApiError::bad_request("github_issues_disabled"));
    }
    let (Some(id), Some(name)) = (v["id"].as_i64(), v["full_name"].as_str()) else { return Err(GhError::Other(200).into()) };
    github::new_repo_token(&state.pool, id, name).await?;
    Ok(Repo { id, name: name.into(), private: v["private"] != false, label })
}

async fn attach(conn: &mut PgConnection, board: Uuid, user: Uuid, repo: &Repo, open: Uuid, done: Uuid) -> ApiResult<Value> {
    let n = sqlx::query(
        "INSERT INTO github_boards (board_id, repo_id, repo, private, label, open_column_id, linked_by) VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
    )
    .bind(board)
    .bind(repo.id)
    .bind(&repo.name)
    .bind(repo.private)
    .bind(&repo.label)
    .bind(open)
    .bind(user)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::Conflict("github_already_linked".into()));
    }
    let auto = json!({ "on_complete_move_to": done.to_string(), "auto_validate_on_move": true });
    Ok(sqlx::query_scalar("UPDATE boards SET automations = automations || $2, updated_at = NOW() WHERE id = $1 RETURNING automations").bind(board).bind(auto).fetch_one(conn).await?)
}

async fn link(State(state): State<AppState>, user: AuthUser, Path(board): Path<Uuid>, Json(p): Json<LinkReq>) -> ApiResult<Json<Vec<BoardLink>>> {
    let ws = require_board_admin(&state, &user, board).await?;
    let pool = &state.pool;
    let done = match p.done_column_id {
        Some(d) => Some(d),
        None => crate::board::done_column(pool, board).await?,
    };
    let done = done.ok_or_else(|| ApiError::bad_request("invalid_column"))?;
    let (name, private_to, columns): (String, Option<Uuid>, i64) =
        sqlx::query_as("SELECT b.name, b.private_to, (SELECT count(*) FROM board_columns c WHERE c.board_id = b.id AND c.id IN ($2, $3)) FROM boards b WHERE b.id = $1")
            .bind(board)
            .bind(p.open_column_id)
            .bind(done)
            .fetch_one(pool)
            .await?;
    if private_to.is_some() {
        return Err(ApiError::bad_request("personal_item"));
    }
    if columns != 2 {
        return Err(ApiError::bad_request("invalid_column"));
    }
    let repo = check_repo(&state, user.id, &p.repo, p.label.as_deref()).await?;
    let mut tx = pool.begin().await?;
    let automations = attach(&mut tx, board, user.id, &repo, p.open_column_id, done).await?;
    tx.commit().await?;
    state.emit(ws, json!({ "type": "BOARD_UPDATED", "board": { "id": board, "name": name, "automations": automations } })).await;
    announce(&state, ws, board).await;
    spawn_sync(state.clone(), board, repo.id);
    Ok(Json(board_links(pool, board).await?))
}

#[derive(Deserialize)]
pub struct CreateReq {
    repo: String,
    label: Option<String>,
}

pub async fn create_board(State(state): State<AppState>, user: AuthUser, Path(ws): Path<Uuid>, Json(p): Json<CreateReq>) -> ApiResult<Json<crate::board::Board>> {
    require_ws_admin(&state.pool, &user, ws).await?;
    let repo = check_repo(&state, user.id, &p.repo, p.label.as_deref()).await?;
    let name: String = repo.name.split('/').next_back().unwrap_or_default().chars().take(120).collect();
    let tpl = crate::templates::github_board(crate::templates::is_french(&state.pool, user.id).await);
    let mut tx = state.pool.begin().await?;
    let mut board: crate::board::Board =
        sqlx::query_as("INSERT INTO boards (workspace_id, name, created_by) VALUES ($1, $2, $3) RETURNING id, workspace_id, name, automations, created_at, updated_at, private_to")
            .bind(ws)
            .bind(name)
            .bind(user.id)
            .fetch_one(&mut *tx)
            .await?;
    let done = crate::templates::apply_board(&mut tx, board.id, &tpl).await?.ok_or(ApiError::NotFound)?;
    let open: Uuid = sqlx::query_scalar("SELECT id FROM board_columns WHERE board_id = $1 ORDER BY position LIMIT 1").bind(board.id).fetch_one(&mut *tx).await?;
    board.automations = attach(&mut tx, board.id, user.id, &repo, open, done).await?;
    tx.commit().await?;
    state.emit(ws, json!({ "type": "BOARD_CREATED", "board": &board })).await;
    spawn_sync(state.clone(), board.id, repo.id);
    Ok(Json(board))
}

async fn unlink(State(state): State<AppState>, user: AuthUser, Path((board, repo)): Path<(Uuid, i64)>) -> ApiResult<StatusCode> {
    let ws = require_board_admin(&state, &user, board).await?;
    sqlx::query("DELETE FROM github_boards WHERE board_id = $1 AND repo_id = $2").bind(board).bind(repo).execute(&state.pool).await?;
    announce(&state, ws, board).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn sync_now(State(state): State<AppState>, user: AuthUser, Path(board): Path<Uuid>) -> ApiResult<Json<Vec<BoardLink>>> {
    let ws = crate::access::board_workspace_for(&state.pool, &user, board).await?;
    crate::access::require_perm(&state.pool, &user, ws, |p| p.boards >= crate::access::level::EDIT).await?;
    // Au-delà, la lecture continue seule : un proxy couperait la demande.
    let st = state.clone();
    let reading = tokio::spawn(async move { sync_board(&st, board).await });
    if let Ok(Ok(done)) = tokio::time::timeout(SYNC_WAIT, reading).await {
        done?;
    }
    Ok(Json(board_links(&state.pool, board).await?))
}

#[derive(sqlx::FromRow)]
struct Link {
    board_id: Uuid,
    workspace_id: Uuid,
    repo_id: i64,
    repo: String,
    label: Option<String>,
    open_column_id: Option<Uuid>,
    synced_until: Option<DateTime<Utc>>,
    comments_until: Option<DateTime<Utc>>,
}

const LINK: &str = "SELECT g.board_id, b.workspace_id, g.repo_id, g.repo, g.label, g.open_column_id, g.synced_until, g.comments_until FROM github_boards g JOIN boards b ON b.id = g.board_id";

async fn load_link(pool: &PgPool, board: Uuid, repo: i64) -> ApiResult<Option<Link>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!("{LINK} WHERE g.board_id = $1 AND g.repo_id = $2"))).bind(board).bind(repo).fetch_optional(pool).await?)
}

/// Un passage à la fois par tableau et par dépôt, pour ne jamais créer deux fois la même tâche.
pub(crate) fn lock_of(board: Uuid, repo: i64) -> Arc<tokio::sync::Mutex<()>> {
    static L: OnceLock<DashMap<(Uuid, i64), Arc<tokio::sync::Mutex<()>>>> = OnceLock::new();
    L.get_or_init(DashMap::new).entry((board, repo)).or_default().clone()
}

struct Actor {
    id: i64,
    login: String,
}

fn actor_from(v: &Value) -> Option<Actor> {
    Some(Actor { id: v["id"].as_i64()?, login: v["login"].as_str()?.to_string() })
}

fn has_label(issue: &Value, label: Option<&str>) -> bool {
    let Some(want) = label else { return true };
    issue["labels"].as_array().into_iter().flatten().any(|l| l["name"].as_str().or(l.as_str()).is_some_and(|n| n.eq_ignore_ascii_case(want)))
}

fn spawn_sync(state: AppState, board: Uuid, repo: i64) {
    if cfg!(test) {
        return;
    }
    tokio::spawn(async move {
        // Deux passages : le second rattrape ce qui a changé pendant l'import.
        for _ in 0..2 {
            crate::bg::guard_result("github", sync_repo(&state, board, repo)).await;
        }
    });
}

/// Images : GitHub signe leur adresse pour cinq minutes, on remet la durable. Cases à cocher : le nettoyage les
/// retirerait avec leur état.
fn stable_html(html: &str) -> String {
    const SIGNED: &str = "https://private-user-images.githubusercontent.com/";
    let mut parts = html.split(SIGNED);
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let (url, rest) = part.split_at(part.find(['"', '\'', '<', ' ']).unwrap_or(part.len()));
        let file = url.split('?').next().unwrap_or_default();
        let stem = file.rsplit_once('.').map_or(file, |f| f.0);
        match stem.len().checked_sub(36).and_then(|i| stem.get(i..)).and_then(|u| Uuid::parse_str(u).ok()) {
            Some(id) => out.push_str(&format!("https://github.com/user-attachments/assets/{id}")),
            None => out.push_str(&format!("{SIGNED}{url}")),
        }
        out.push_str(rest);
    }
    let mut parts = out.split("<input ");
    let mut text = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let (tag, rest) = part.split_once('>').unwrap_or((part, ""));
        if tag.contains("checkbox") {
            text.push(if tag.contains("checked") { '☑' } else { '☐' });
        }
        text.push_str(rest);
    }
    text
}

/// Remet à la fin les images internes de l'ancienne description : GitHub ne les a pas, et un fichier que plus rien
/// ne cite devient illisible.
fn keep_images(new: Option<&str>, old: Option<&str>) -> Option<String> {
    let mut out = new.unwrap_or_default().to_string();
    for tag in old.unwrap_or_default().split("<img ").skip(1) {
        let src = tag.split('>').next().and_then(|t| t.split("src=\"").nth(1)).and_then(|s| s.split('"').next());
        if let Some(src) = src.filter(|s| s.starts_with("/uploads/") && !out.contains(*s)) {
            out.push_str(&format!("<img src=\"{src}\">"));
        }
    }
    Some(out).filter(|o| !o.is_empty())
}

/// Tous les dépôts du tableau ; l'erreur de l'un n'empêche pas les autres.
pub(crate) async fn sync_board(state: &AppState, board: Uuid) -> ApiResult<()> {
    let mut result = Ok(());
    for l in board_links(&state.pool, board).await? {
        result = result.and(sync_repo(state, board, l.repo_id).await);
    }
    result
}

async fn sync_repo(state: &AppState, board: Uuid, repo: i64) -> ApiResult<()> {
    let lock = lock_of(board, repo);
    let one = lock.lock().await;
    let Some(link) = load_link(&state.pool, board, repo).await? else { return Ok(()) };
    let r = pull(state, &link).await;
    let error = match &r {
        Ok(()) => None,
        Err(ApiError::BadRequest(m)) => Some(m.clone()),
        Err(e) => {
            tracing::error!("github: sync of {board} with {}: {e:?}", link.repo);
            Some("github_error".to_string())
        }
    };
    if error.as_deref() == Some("github_unauthorized") {
        github::forget_repo_token(link.repo_id);
    }
    let before: Option<Option<String>> =
        sqlx::query_scalar("WITH old AS (SELECT last_error FROM github_boards WHERE board_id = $1 AND repo_id = $3) UPDATE github_boards SET last_sync_at = NOW(), last_error = $2 WHERE board_id = $1 AND repo_id = $3 RETURNING (SELECT last_error FROM old)")
            .bind(board)
            .bind(&error)
            .bind(repo)
            .fetch_optional(&state.pool)
            .await?;
    if link.synced_until.is_none() || before.flatten() != error {
        announce(state, link.workspace_id, board).await;
    }
    // Issue par issue, sans garder le verrou : des centaines de lectures bloqueraient les actions sur les tâches.
    drop(one);
    if r.is_ok() && link.synced_until.is_some() {
        if let Err(e) = read_waiting_comments(state, &link).await {
            tracing::warn!("github: comments of {}: {e:?}", link.repo);
        }
    }
    r
}

async fn pull(state: &AppState, link: &Link) -> ApiResult<()> {
    let token = github::repo_token(&state.pool, link.repo_id, &link.repo).await?;
    let started = Utc::now();
    let first = link.synced_until.is_none();
    read_repo_labels(state, link, &token, first).await?;
    let query = match link.synced_until {
        None => "state=open&sort=created&direction=asc".to_string(),
        Some(t) => format!("state=all&sort=updated&direction=asc&since={}", t.format("%Y-%m-%dT%H:%M:%SZ")),
    };
    let mut until = started - chrono::Duration::minutes(1);
    for page in 1..=MAX_PAGES {
        let v = github::get_json(&format!("/repos/{}/issues?{query}&per_page={PER_PAGE}&page={page}", link.repo), &token).await?;
        let list = v.as_array().cloned().unwrap_or_default();
        for issue in &list {
            apply_issue(state, link, &token, issue, None, first).await?;
        }
        if list.len() < PER_PAGE {
            break;
        }
        if page == MAX_PAGES && !first {
            until = list.last().and_then(|i| i["updated_at"].as_str()).and_then(|s| s.parse().ok()).unwrap_or(until);
        }
    }
    if let Some(since) = link.synced_until {
        read_moved_issues(state, link, &token, since).await?;
    }
    sqlx::query("UPDATE github_boards SET synced_until = $2 WHERE board_id = $1 AND repo_id = $3").bind(link.board_id).bind(until).bind(link.repo_id).execute(&state.pool).await?;
    if !first {
        read_new_comments(state, link, &token, started - chrono::Duration::minutes(1)).await?;
    }
    Ok(())
}

/// Commentaires écrits ou modifiés dans tout le dépôt depuis le dernier passage.
async fn read_new_comments(state: &AppState, link: &Link, token: &str, mut until: DateTime<Utc>) -> ApiResult<()> {
    if let Some(since) = link.comments_until {
        for page in 1..=MAX_PAGES {
            let v = github::get_json(&format!("/repos/{}/issues/comments?sort=updated&direction=asc&since={}&per_page={PER_PAGE}&page={page}", link.repo, since.format("%Y-%m-%dT%H:%M:%SZ")), token).await?;
            let list = v.as_array().cloned().unwrap_or_default();
            for c in &list {
                let number = c["issue_url"].as_str().and_then(|u| u.rsplit('/').next()).and_then(|n| n.parse().ok());
                let Some(task) = followed(&state.pool, link, number).await? else { continue };
                receive_comment(state, link, task, c, time_of(c, "created_at").is_some_and(|t| t >= since)).await?;
            }
            if list.len() < PER_PAGE {
                break;
            }
            if page == MAX_PAGES {
                until = list.last().and_then(|c| time_of(c, "updated_at")).unwrap_or(until);
            }
        }
    }
    sqlx::query("UPDATE github_boards SET comments_until = $3 WHERE board_id = $1 AND repo_id = $2").bind(link.board_id).bind(link.repo_id).bind(until).execute(&state.pool).await?;
    Ok(())
}

fn time_of(v: &Value, field: &str) -> Option<DateTime<Utc>> {
    v[field].as_str()?.parse().ok()
}

async fn followed(pool: &PgPool, link: &Link, number: Option<i64>) -> ApiResult<Option<Uuid>> {
    Ok(sqlx::query_scalar("SELECT task_id FROM github_issues WHERE board_id = $1 AND repo_id = $2 AND number = $3 AND task_id IS NOT NULL").bind(link.board_id).bind(link.repo_id).bind(number).fetch_optional(pool).await?)
}

/// Issues dont les commentaires n'ont jamais été lus, ou dont l'un a été supprimé sur GitHub.
async fn read_waiting_comments(state: &AppState, link: &Link) -> ApiResult<()> {
    let waiting: Vec<i64> = sqlx::query_scalar(
        "SELECT number FROM github_issues i WHERE board_id = $1 AND repo_id = $2 AND task_id IS NOT NULL
           AND (NOT comments_read OR comments < (SELECT count(*) FROM task_comments c WHERE c.task_id = i.task_id AND c.github_id IS NOT NULL))
         ORDER BY state = 'open' DESC, number DESC LIMIT $3",
    )
    .bind(link.board_id)
    .bind(link.repo_id)
    .bind(MAX_COMMENTED_ISSUES)
    .fetch_all(&state.pool)
    .await?;
    let mut failed = 0;
    for number in waiting {
        let lock = lock_of(link.board_id, link.repo_id);
        let _one = lock.lock().await;
        let token = github::repo_token(&state.pool, link.repo_id, &link.repo).await?;
        // Une issue en erreur ne retient pas les suivantes ; un refus général, si.
        match read_comments(state, link, &token, number).await {
            Ok(()) => {}
            Err(ApiError::BadRequest(m)) if matches!(m.as_str(), "github_unreachable" | "github_unauthorized" | "github_rate_limited") => return Err(ApiError::BadRequest(m)),
            Err(e) => {
                tracing::warn!("github: comments of {}#{number}: {e:?}", link.repo);
                failed += 1;
                if failed == MAX_FAILED_ISSUES {
                    return Err(e);
                }
            }
        }
    }
    Ok(())
}

/// Tous les commentaires d'une issue, sans prévenir personne : ils peuvent dater de plusieurs années.
async fn read_comments(state: &AppState, link: &Link, token: &str, number: i64) -> ApiResult<()> {
    let pool = &state.pool;
    let Some(task) = followed(pool, link, Some(number)).await? else { return Ok(()) };
    let mut seen = Vec::new();
    let mut complete = false;
    for page in 1..=MAX_PAGES {
        let v = match github::get_json(&format!("/repos/{}/issues/{number}/comments?per_page={PER_PAGE}&page={page}", link.repo), token).await {
            // Issue supprimée : la tâche garde ses commentaires.
            Err(GhError::NotFound) => {
                sqlx::query("UPDATE github_issues SET comments_read = TRUE, comments = (SELECT count(*) FROM task_comments WHERE task_id = $1 AND github_id IS NOT NULL) WHERE task_id = $1").bind(task).execute(pool).await?;
                return Ok(());
            }
            r => r?,
        };
        let list = v.as_array().cloned().unwrap_or_default();
        for c in &list {
            receive_comment(state, link, task, c, false).await?;
        }
        seen.extend(list.iter().filter_map(|c| c["id"].as_i64()));
        if list.len() < PER_PAGE {
            complete = true;
            break;
        }
    }
    if complete {
        let gone: Vec<i64> = sqlx::query_scalar("SELECT github_id FROM task_comments WHERE task_id = $1 AND github_id <> ALL($2)").bind(task).bind(&seen).fetch_all(pool).await?;
        for id in gone {
            remove_comment(state, link, task, id).await?;
        }
    }
    sqlx::query("UPDATE github_issues SET comments_read = TRUE, comments = $2 WHERE task_id = $1").bind(task).bind(seen.len() as i64).execute(pool).await?;
    Ok(())
}

async fn receive_comment(state: &AppState, link: &Link, task: Uuid, c: &Value, tell: bool) -> ApiResult<()> {
    let Some(id) = c["id"].as_i64() else { return Ok(()) };
    // Masqué sur GitHub (spam, hors sujet…).
    if !c["minimized"].is_null() {
        return remove_comment(state, link, task, id).await;
    }
    let author = match c["user"]["id"].as_i64() {
        Some(id) => member_of(&state.pool, link.workspace_id, id).await?,
        None => None,
    };
    let Some((comment, fresh)) = save_comment(&state.pool, task, c, author, None, None).await? else { return Ok(()) };
    let kind = if fresh { "COMMENT_CREATED" } else { "COMMENT_UPDATED" };
    // Avant le premier relevé, un message par commentaire ancien inonderait les webhooks sortants.
    if link.comments_until.is_some() || tell {
        state.emit(link.workspace_id, json!({ "type": kind, "comment": &comment })).await;
    }
    if fresh && tell && c["user"]["type"] != "Bot" {
        let logins = crate::ai_pages::mentioned_logins(c["body_html"].as_str().unwrap_or_default());
        let mentioned: Vec<Uuid> = sqlx::query_scalar("SELECT user_id FROM github_accounts WHERE lower(login) = ANY($1)").bind(logins).fetch_all(&state.pool).await?;
        crate::board::tell_comment(state, link.workspace_id, link.board_id, &comment, author, &mentioned).await?;
    }
    Ok(())
}

/// Le commentaire et s'il est nouveau, ou `None` s'il était déjà là, sans changement.
async fn save_comment(pool: &PgPool, task: Uuid, c: &Value, author: Option<Uuid>, id: Option<Uuid>, fallback: Option<&str>) -> ApiResult<Option<(crate::board::TaskComment, bool)>> {
    let html = c["body_html"].as_str().or(fallback).unwrap_or_default();
    let (Some(github_id), Some(url), Some(created)) = (c["id"].as_i64(), c["html_url"].as_str(), time_of(c, "created_at")) else { return Err(GhError::Other(200).into()) };
    let saved: Option<(Uuid, bool)> = sqlx::query_as(
        "INSERT INTO task_comments (id, task_id, user_id, content, created_at, updated_at, github_id, github_login, github_url)
         VALUES (COALESCE($1, gen_random_uuid()), $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (task_id, github_id) WHERE github_id IS NOT NULL DO UPDATE SET content = EXCLUDED.content, updated_at = EXCLUDED.updated_at
         WHERE task_comments.updated_at < EXCLUDED.updated_at RETURNING id, xmax = 0",
    )
    .bind(id)
    .bind(task)
    .bind(author.unwrap_or_default().to_string())
    .bind(crate::board::sanitize_rich_text(&stable_html(html)).trim())
    .bind(created)
    .bind(time_of(c, "updated_at").unwrap_or(created))
    .bind(github_id)
    .bind(c["user"]["login"].as_str().unwrap_or("ghost"))
    .bind(url)
    .fetch_optional(pool)
    .await?;
    let Some((id, fresh)) = saved else { return Ok(None) };
    Ok(Some((crate::board::load_comment(pool, id).await?.ok_or(ApiError::NotFound)?, fresh)))
}

async fn remove_comment(state: &AppState, link: &Link, task: Uuid, github_id: i64) -> ApiResult<()> {
    let id: Option<Uuid> = sqlx::query_scalar("DELETE FROM task_comments WHERE task_id = $1 AND github_id = $2 RETURNING id").bind(task).bind(github_id).fetch_optional(&state.pool).await?;
    if let Some(id) = id {
        state.emit(link.workspace_id, json!({ "type": "COMMENT_DELETED", "comment_id": id, "task_id": task })).await;
    }
    Ok(())
}

/// Publie un commentaire sur l'issue de la tâche, au nom de `user`, et le garde dans l'activité.
pub(crate) async fn reply(state: &AppState, user: Uuid, task: Uuid, content: &str, id: Option<Uuid>) -> ApiResult<crate::board::TaskComment> {
    // À part : un onglet fermé entre-temps laisserait croire que rien n'est parti.
    let (state, content) = (state.clone(), content.to_string());
    tokio::spawn(async move { send_reply(&state, user, task, &content, id).await }).await.unwrap_or_else(|e| {
        tracing::error!("github: reply: {e}");
        Err(ApiError::bad_request("github_error"))
    })
}

async fn send_reply(state: &AppState, user: Uuid, task: Uuid, content: &str, id: Option<Uuid>) -> ApiResult<crate::board::TaskComment> {
    let pool = &state.pool;
    if content.contains("/uploads/") {
        return Err(ApiError::bad_request("github_comment_files"));
    }
    let logins: HashMap<Uuid, String> = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT g.user_id, g.login FROM github_accounts g JOIN workspace_members m ON m.user_id = g.user_id::text
         WHERE g.user_id = ANY($1) AND m.workspace_id = (SELECT b.workspace_id FROM github_issues i JOIN boards b ON b.id = i.board_id WHERE i.task_id = $2)",
    )
    .bind(crate::board::extract_mentions(content))
    .bind(task)
    .fetch_all(pool)
    .await?
    .into_iter()
    .collect();
    let body = crate::ai_pages::markdown_for_github(content, &logins);
    if body.trim().is_empty() {
        return Err(ApiError::bad_request("empty_comment"));
    }
    if body.chars().count() > MAX_BODY {
        return Err(ApiError::bad_request("github_too_long"));
    }
    let (board, repo): (Uuid, i64) = sqlx::query_as("SELECT board_id, repo_id FROM github_issues WHERE task_id = $1").bind(task).fetch_optional(pool).await?.ok_or_else(|| ApiError::bad_request("github_no_issue"))?;
    // Sinon, le message de GitHub enregistrerait la réponse avant nous, et préviendrait deux fois.
    let lock = lock_of(board, repo);
    let _one = tokio::time::timeout(LOCK_WAIT, lock.lock()).await.map_err(|_| ApiError::bad_request("github_importing"))?;
    let issue = issue_of(pool, task).await?.ok_or_else(|| ApiError::bad_request("github_no_issue"))?;
    let token = github::user_token(pool, user).await?;
    let req = github::http().post(format!("{}/repos/{}/issues/{}/comments", github::api_base(), issue.repo, issue.number)).bearer_auth(&token).json(&json!({ "body": body }));
    let c = match github::send(req).await {
        Err(GhError::NotFound) => return Err(if detach_if_gone(state, task).await? { ApiError::bad_request("github_no_issue") } else { GhError::Forbidden.into() }),
        r => as_user(state, user, &token, r).await?.0,
    };
    save_comment(pool, task, &c, Some(user), id, Some(content)).await?.map(|s| s.0).ok_or(ApiError::NotFound)
}

/// Changer la parente d'une issue ne change pas sa date de modification : seul le fil du dépôt le dit.
async fn read_moved_issues(state: &AppState, link: &Link, token: &str, since: DateTime<Utc>) -> ApiResult<()> {
    let mut moved = BTreeSet::new();
    for page in 1..=MAX_EVENT_PAGES {
        let v = github::get_json(&format!("/repos/{}/issues/events?per_page={PER_PAGE}&page={page}", link.repo), token).await?;
        let list = v.as_array().cloned().unwrap_or_default();
        let recent = |e: &&Value| e["created_at"].as_str().and_then(|s| s.parse::<DateTime<Utc>>().ok()).is_none_or(|t| t >= since);
        let fresh: Vec<&Value> = list.iter().filter(recent).collect();
        moved.extend(fresh.iter().filter(|e| matches!(e["event"].as_str(), Some("parent_issue_added" | "parent_issue_removed"))).filter_map(|e| e["issue"]["number"].as_i64()));
        if fresh.len() < PER_PAGE {
            break;
        }
    }
    for number in moved {
        read_issue(state, link, token, number).await?;
    }
    Ok(())
}

/// Étiquettes du dépôt, même jamais utilisées : proposées dans le tableau. Celles que quelqu'un supprime du tableau n'y
/// reviennent pas.
async fn read_repo_labels(state: &AppState, link: &Link, token: &str, first: bool) -> ApiResult<()> {
    let known: Option<Vec<String>> = sqlx::query_scalar("SELECT labels FROM github_boards WHERE board_id = $1 AND repo_id = $2").bind(link.board_id).bind(link.repo_id).fetch_one(&state.pool).await?;
    let mut now = Vec::new();
    let mut complete = false;
    for page in 1..=MAX_LABEL_PAGES {
        let v = github::get_json(&format!("/repos/{}/labels?per_page={PER_PAGE}&page={page}", link.repo), token).await?;
        let list = v.as_array().cloned().unwrap_or_default();
        now.extend(list.iter().filter_map(label_of));
        if list.len() < PER_PAGE {
            complete = true;
            break;
        }
    }
    let upgraded = known.is_none() && !first;
    if upgraded {
        read_first_assignees(state, link, token).await?;
    }
    let quiet = known.is_none();
    let known = known.unwrap_or_default();
    for (name, color) in now.iter().filter(|l| !known.iter().any(|k| k.eq_ignore_ascii_case(&l.0))) {
        board_label(state, link, name, color, quiet).await?;
    }
    if complete && !first {
        let gone: Vec<String> = known.iter().filter(|k| !now.iter().any(|l| l.0.eq_ignore_ascii_case(k))).map(|k| k.to_lowercase()).collect();
        read_relabelled_issues(state, link, token, &gone).await?;
    }
    let names: Vec<&String> = now.iter().map(|l| &l.0).collect();
    sqlx::query("UPDATE github_boards SET labels = $2 WHERE board_id = $1 AND repo_id = $3").bind(link.board_id).bind(names).bind(link.repo_id).execute(&state.pool).await?;
    if upgraded {
        announce(state, link.workspace_id, link.board_id).await;
    }
    Ok(())
}

/// Renommer ou supprimer une étiquette du dépôt ne change pas la date de ses issues.
async fn read_relabelled_issues(state: &AppState, link: &Link, token: &str, gone: &[String]) -> ApiResult<()> {
    if gone.is_empty() {
        return Ok(());
    }
    let issues: Vec<i64> = sqlx::query_scalar("SELECT number FROM github_issues WHERE board_id = $1 AND repo_id = $2 AND task_id IS NOT NULL AND EXISTS (SELECT 1 FROM unnest(labels) x WHERE lower(x) = ANY($3)) ORDER BY number")
        .bind(link.board_id)
        .bind(link.repo_id)
        .bind(gone)
        .fetch_all(&state.pool)
        .await?;
    for number in issues {
        read_issue(state, link, token, number).await?;
    }
    Ok(())
}

async fn read_issue(state: &AppState, link: &Link, token: &str, number: i64) -> ApiResult<()> {
    match github::get_json(&format!("/repos/{}/issues/{number}", link.repo), token).await {
        Ok(issue) => apply_issue(state, link, token, &issue, None, false).await,
        Err(GhError::NotFound) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Tableau relié avant que les personnes soient suivies : note l'état de GitHub sans toucher aux tâches.
async fn read_first_assignees(state: &AppState, link: &Link, token: &str) -> ApiResult<()> {
    for page in 1..=MAX_PAGES {
        let v = github::get_json(&format!("/repos/{}/issues?state=open&per_page={PER_PAGE}&page={page}", link.repo), token).await?;
        let list = v.as_array().cloned().unwrap_or_default();
        for issue in &list {
            sqlx::query("UPDATE github_issues SET assignees = $3 WHERE board_id = $1 AND number = $2 AND repo_id = $4 AND assignees IS NULL")
                .bind(link.board_id)
                .bind(issue["number"].as_i64())
                .bind(assignee_ids(issue))
                .bind(link.repo_id)
                .execute(&state.pool)
                .await?;
        }
        if list.len() < PER_PAGE {
            break;
        }
    }
    Ok(())
}

async fn last_state_actor(repo: &str, token: &str, issue: &Value, closed: bool) -> Option<Actor> {
    if closed {
        if let Some(a) = actor_from(&issue["closed_by"]) {
            return Some(a);
        }
    }
    let url = format!("/repos/{repo}/issues/{}/events?per_page=100", issue["number"].as_i64()?);
    let (mut events, headers) = github::send(github::http().get(format!("{}{url}", github::api_base())).bearer_auth(token)).await.ok()?;
    if let Some(n) = headers.get("link").and_then(|l| l.to_str().ok()).and_then(last_page) {
        events = github::get_json(&format!("{url}&page={n}"), token).await.ok()?;
    }
    let kind = if closed { "closed" } else { "reopened" };
    events.as_array()?.iter().rev().find(|e| e["event"] == kind).and_then(|e| actor_from(&e["actor"]))
}

fn last_page(link: &str) -> Option<u32> {
    let url = link.split(',').find(|p| p.contains("rel=\"last\""))?.split(['<', '>']).nth(1)?;
    reqwest::Url::parse(url).ok()?.query_pairs().find(|(k, _)| k == "page")?.1.parse().ok()
}

fn title_and_hash(issue: &Value, number: i64) -> (String, String) {
    let title: String = issue["title"].as_str().unwrap_or_default().trim().chars().take(MAX_TITLE).collect();
    let title = if title.is_empty() { format!("#{number}") } else { title };
    // Sur le texte d'origine : le HTML de GitHub contient des liens d'images signés, différents à chaque lecture.
    let hash = crate::access::hash_token(&format!("{title}\n{}", issue["body"].as_str().unwrap_or_default()));
    (title, hash)
}

async fn apply_issue(state: &AppState, link: &Link, token: &str, issue: &Value, event: Option<&Value>, first: bool) -> ApiResult<()> {
    // L'API des issues renvoie aussi les pull requests.
    if issue.get("pull_request").is_some_and(|p| !p.is_null()) {
        return Ok(());
    }
    let pool = &state.pool;
    let (Some(number), Some(url)) = (issue["number"].as_i64(), issue["html_url"].as_str()) else { return Ok(()) };
    let closed = issue["state"] == "closed";
    let (title, hash) = title_and_hash(issue, number);
    let html = crate::board::sanitize_rich_text(&stable_html(issue["body_html"].as_str().unwrap_or_default()));
    let description = Some(html.trim()).filter(|h| !h.is_empty());

    let comments = issue["comments"].as_i64().unwrap_or(0);
    sqlx::query("UPDATE github_issues SET comments = $4, comments_read = comments_read OR $4 = 0 WHERE board_id = $1 AND number = $2 AND repo_id = $3").bind(link.board_id).bind(number).bind(link.repo_id).bind(comments).execute(pool).await?;
    let known: Option<(Option<Uuid>, String, Vec<String>, Option<Vec<i64>>, Option<String>)> =
        sqlx::query_as("SELECT task_id, content_hash, labels, assignees, parent FROM github_issues WHERE board_id = $1 AND number = $2 AND repo_id = $3").bind(link.board_id).bind(number).bind(link.repo_id).fetch_optional(pool).await?;
    let (task_id, old_hash, old_labels, old_people, old_parent) = match known {
        Some((Some(t), h, l, a, p)) => (t, h, l, a, p),
        Some((None, ..)) => return Ok(()),
        None if closed || !has_label(issue, link.label.as_deref()) => return Ok(()),
        None => {
            let task = create_task(state, link, number, url, &title, description, &hash).await?;
            if !first && comments > 0 {
                read_comments(state, link, token, number).await?;
            }
            sync_labels(state, link, task, issue, &[], first).await?;
            sync_assignees(state, link, task, issue, Some(Vec::new()), event, first).await?;
            sync_parent(state, link, task, issue, None, event).await?;
            adopt_sub_issues(state, task).await?;
            // Premier import : un seul message à la fin, pas un par issue (ni autant de webhooks sortants).
            if !first {
                crate::board::emit_task(state, link.workspace_id, "TASK_CREATED", task).await;
            }
            return Ok(());
        }
    };

    let (trashed, done, old_title, old_description): (bool, bool, String, Option<String>) =
        sqlx::query_as("SELECT deleted_at IS NOT NULL, is_completed, title, description FROM tasks_all WHERE id = $1").bind(task_id).fetch_one(pool).await?;
    let mut changed = sync_labels(state, link, task_id, issue, &old_labels, first).await?;
    changed |= sync_assignees(state, link, task_id, issue, old_people, event, first || trashed).await?;
    if !trashed && sync_parent(state, link, task_id, issue, old_parent.as_deref(), event).await? {
        changed = true;
        adopt_sub_issues(state, task_id).await?;
    }
    if hash != old_hash {
        let description = keep_images(description, old_description.as_deref());
        let description = description.as_deref();
        sqlx::query("UPDATE tasks_all SET title = $2, description = $3, updated_at = NOW() WHERE id = $1").bind(task_id).bind(&title).bind(description).execute(pool).await?;
        sqlx::query("UPDATE github_issues SET content_hash = $2, url = $3 WHERE task_id = $1").bind(task_id).bind(&hash).bind(url).execute(pool).await?;
        changed |= old_title != title || old_description.as_deref() != description;
    }
    // Une liste a pu être lue avant qu'une personne termine la tâche dans Looty : on vérifie l'état du moment.
    // L'auteur du message n'est celui de l'état que si le message parle de l'état.
    let actor = event.filter(|e| matches!(e["action"].as_str(), Some("closed" | "reopened"))).and_then(|e| actor_from(&e["sender"]));
    let differs = done != closed && (actor.is_some() || (github::get_json(&format!("/repos/{}/issues/{number}", link.repo), token).await?["state"] == "closed") == closed);
    if differs {
        let actor = match actor {
            Some(a) => Some(a),
            None => last_state_actor(&link.repo, token, issue, closed).await,
        };
        let member: Option<Uuid> = match &actor {
            Some(a) => member_of(pool, link.workspace_id, a.id).await?,
            None => None,
        };
        sqlx::query("UPDATE github_issues SET state = $2, state_by = $3 WHERE task_id = $1")
            .bind(task_id)
            .bind(if closed { "closed" } else { "open" })
            .bind(actor.as_ref().map(|a| &a.login))
            .execute(pool)
            .await?;
        if trashed {
            sqlx::query("UPDATE tasks_all SET is_completed = $2 WHERE id = $1").bind(task_id).bind(closed).execute(pool).await?;
        } else {
            crate::board::set_completed_externally(state, link.board_id, task_id, closed, member, actor.as_ref().map(|a| a.login.as_str()), link.open_column_id).await?;
        }
        changed = true;
    }
    if changed && !trashed {
        crate::board::emit_task(state, link.workspace_id, "TASK_UPDATED", task_id).await;
    }
    Ok(())
}

/// Dans cet espace seulement : ailleurs, on ne révèle pas à qui est ce compte GitHub.
async fn member_of(pool: &PgPool, workspace: Uuid, github_id: i64) -> ApiResult<Option<Uuid>> {
    Ok(sqlx::query_scalar("SELECT g.user_id FROM github_accounts g JOIN workspace_members m ON m.user_id = g.user_id::text WHERE g.github_id = $1 AND m.workspace_id = $2").bind(github_id).bind(workspace).fetch_optional(pool).await?)
}

/// Personnes assignées ou retirées sur GitHub depuis la dernière lecture. Les comptes inconnus de l'espace sont ignorés.
async fn sync_assignees(state: &AppState, link: &Link, task: Uuid, issue: &Value, old: Option<Vec<i64>>, event: Option<&Value>, quiet: bool) -> ApiResult<bool> {
    let pool = &state.pool;
    let Some(now) = assignee_ids(issue) else { return Ok(false) };
    if old.as_ref() == Some(&now) {
        return Ok(false);
    }
    let about = event.filter(|e| matches!(e["action"].as_str(), Some("assigned" | "unassigned")));
    // Jamais lu : seul ce dont parle le message vient de changer.
    let old = old.unwrap_or_else(|| {
        let who = about.and_then(|e| e["assignee"]["id"].as_i64());
        let mut before: Vec<i64> = now.iter().copied().filter(|n| Some(*n) != who).collect();
        before.extend(who.filter(|w| !now.contains(w)));
        before
    });
    let sender = about.and_then(|e| actor_from(&e["sender"]));
    let actor = match &sender {
        Some(a) => member_of(pool, link.workspace_id, a.id).await?,
        None => None,
    };
    let mut changed = false;
    for id in now.iter().filter(|i| !old.contains(i)) {
        let Some(who) = member_of(pool, link.workspace_id, *id).await? else { continue };
        let n = sqlx::query("INSERT INTO task_assignees (task_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING").bind(task).bind(who.to_string()).execute(pool).await?.rows_affected();
        changed |= n > 0;
        if n > 0 && !quiet {
            crate::board::assigned(state, link.workspace_id, link.board_id, task, who, actor, sender.as_ref().map(|a| a.login.as_str())).await?;
        }
    }
    for id in old.iter().filter(|i| !now.contains(i)) {
        let Some(who) = member_of(pool, link.workspace_id, *id).await? else { continue };
        let n = sqlx::query("DELETE FROM task_assignees WHERE task_id = $1 AND user_id = $2 AND NOT via_group").bind(task).bind(who.to_string()).execute(pool).await?.rows_affected();
        changed |= n > 0;
        if let Some(a) = actor.filter(|_| n > 0) {
            crate::board::log_activity(pool, task, a, "remove_assignee", Some(json!({ "user_id": who })), None).await;
        }
    }
    sqlx::query("UPDATE github_issues SET assignees = $2 WHERE task_id = $1").bind(task).bind(&now).execute(pool).await?;
    Ok(changed)
}

/// Reprend la parente choisie sur GitHub. Une parente absente du tableau est seulement retenue, et une parente donnée
/// dans Looty à une issue qui n'en a pas sur GitHub reste.
async fn sync_parent(state: &AppState, link: &Link, task: Uuid, issue: &Value, old: Option<&str>, event: Option<&Value>) -> ApiResult<bool> {
    let pool = &state.pool;
    let Some(now) = parent_of(issue) else { return Ok(false) };
    if same_issue(now.as_deref(), old) {
        return Ok(false);
    }
    let on_board = |i: Option<String>| async move {
        match i {
            Some(i) => task_of(pool, link.board_id, &i).await,
            None => Ok(None),
        }
    };
    let (was, target) = (on_board(old.map(str::to_string)).await?, on_board(now.clone()).await?);
    let current: Option<Uuid> = sqlx::query_scalar("SELECT parent_id FROM tasks_all WHERE id = $1").bind(task).fetch_one(pool).await?;
    save_parent(pool, task, now.as_deref()).await?;
    let next = target.or(current.filter(|_| current != was));
    if next != current {
        let about = event.filter(|e| !e["sub_issue"].is_null()).and_then(|e| actor_from(&e["sender"]));
        let actor = match about {
            Some(a) => member_of(pool, link.workspace_id, a.id).await?,
            None => None,
        };
        place(state, link, task, next, actor).await?;
    }
    Ok(true)
}

async fn place(state: &AppState, link: &Link, task: Uuid, parent: Option<Uuid>, actor: Option<Uuid>) -> ApiResult<()> {
    match crate::board::set_parent(state, link.workspace_id, link.board_id, task, parent, actor).await {
        // Boucle passagère, tant que l'autre issue n'a pas été relue : elle reprendra alors celle-ci.
        Err(ApiError::BadRequest(m)) => {
            tracing::debug!("github: parent of {task}: {m}");
            Ok(())
        }
        r => r,
    }
}

/// Sous-issues lues avant leur parente, ou détachées quand sa tâche était à la corbeille.
pub(crate) async fn adopt_sub_issues(state: &AppState, task: Uuid) -> ApiResult<()> {
    let pool = &state.pool;
    let waiting: Vec<(Uuid, i64, Uuid)> = sqlx::query_as(
        "SELECT p.board_id, p.repo_id, t.id FROM github_issues p JOIN github_boards b ON b.board_id = p.board_id AND b.repo_id = p.repo_id
         JOIN github_issues c ON c.board_id = p.board_id AND lower(c.parent) = lower(b.repo || '#' || p.number)
         JOIN tasks t ON t.id = c.task_id WHERE p.task_id = $1 AND t.parent_id IS NULL",
    )
    .bind(task)
    .fetch_all(pool)
    .await?;
    for (board, repo, child) in waiting {
        let Some(link) = load_link(pool, board, repo).await? else { continue };
        place(state, &link, child, Some(task), None).await?;
        crate::board::emit_task(state, link.workspace_id, "TASK_UPDATED", child).await;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn create_task(state: &AppState, link: &Link, number: i64, url: &str, title: &str, description: Option<&str>, hash: &str) -> ApiResult<Uuid> {
    let pool = &state.pool;
    let column: Option<Uuid> = sqlx::query_scalar("SELECT id FROM board_columns WHERE board_id = $1 ORDER BY (id = $2) IS TRUE DESC, position LIMIT 1")
        .bind(link.board_id)
        .bind(link.open_column_id)
        .fetch_optional(pool)
        .await?;
    let column = column.ok_or_else(|| ApiError::bad_request("board_has_no_column"))?;
    let position = crate::board::next_task_position(pool, column).await?;
    let mut tx = pool.begin().await?;
    let task: Uuid = sqlx::query_scalar("INSERT INTO tasks (column_id, title, description, position) VALUES ($1, $2, $3, $4) RETURNING id")
        .bind(column)
        .bind(title)
        .bind(description)
        .bind(position)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO github_issues (board_id, number, task_id, url, state, content_hash, repo_id) VALUES ($1, $2, $3, $4, 'open', $5, $6)")
        .bind(link.board_id)
        .bind(number)
        .bind(task)
        .bind(url)
        .bind(hash)
        .bind(link.repo_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(task)
}

/// Reporte sur la tâche les étiquettes ajoutées ou retirées sur GitHub ; celles posées dans Looty restent.
async fn sync_labels(state: &AppState, link: &Link, task: Uuid, issue: &Value, old: &[String], first: bool) -> ApiResult<bool> {
    let pool = &state.pool;
    let now: Vec<(String, String)> = issue["labels"].as_array().into_iter().flatten().filter_map(label_of).collect();
    let names: Vec<String> = now.iter().map(|l| l.0.clone()).collect();
    if names == old {
        return Ok(false);
    }
    for (name, color) in now.iter().filter(|l| !old.contains(&l.0)) {
        let id = board_label(state, link, name, color, first).await?;
        sqlx::query("UPDATE github_boards SET labels = array_append(labels, $2) WHERE board_id = $1 AND repo_id = $3 AND labels IS NOT NULL AND NOT EXISTS (SELECT 1 FROM unnest(labels) x WHERE lower(x) = lower($2))").bind(link.board_id).bind(name).bind(link.repo_id).execute(pool).await?;
        sqlx::query("INSERT INTO task_labels (task_id, label_id) VALUES ($1, $2) ON CONFLICT DO NOTHING").bind(task).bind(id).execute(pool).await?;
    }
    let gone: Vec<String> = old.iter().map(|o| o.to_lowercase()).filter(|o| !names.iter().any(|n| n.to_lowercase() == *o)).collect();
    sqlx::query("DELETE FROM task_labels tl USING labels l WHERE tl.task_id = $1 AND l.id = tl.label_id AND l.board_id = $2 AND lower(l.name) = ANY($3)").bind(task).bind(link.board_id).bind(&gone).execute(pool).await?;
    sqlx::query("UPDATE github_issues SET labels = $2 WHERE task_id = $1").bind(task).bind(&names).execute(pool).await?;
    Ok(true)
}

fn label_of(l: &Value) -> Option<(String, String)> {
    let name: String = l["name"].as_str()?.trim().chars().take(50).collect();
    let color = l["color"].as_str().filter(|c| c.len() == 6 && c.chars().all(|c| c.is_ascii_hexdigit())).unwrap_or("888888");
    Some((name, color.to_string())).filter(|l| !l.0.is_empty())
}

async fn board_label(state: &AppState, link: &Link, name: &str, color: &str, quiet: bool) -> ApiResult<Uuid> {
    let pool = &state.pool;
    // Deux dépôts lus en même temps créeraient deux fois une étiquette de même nom.
    let lock = lock_of(link.board_id, 0);
    let _one = lock.lock().await;
    let found: Option<Uuid> = sqlx::query_scalar("SELECT id FROM labels WHERE board_id = $1 AND lower(name) = lower($2) ORDER BY created_at LIMIT 1").bind(link.board_id).bind(name).fetch_optional(pool).await?;
    if let Some(id) = found {
        return Ok(id);
    }
    let label: crate::board::Label = sqlx::query_as("INSERT INTO labels (board_id, name, color) VALUES ($1, $2, '#' || $3) RETURNING id, board_id, name, color, created_at")
        .bind(link.board_id)
        .bind(name)
        .bind(color)
        .fetch_one(pool)
        .await?;
    if !quiet {
        state.emit(link.workspace_id, json!({ "type": "LABEL_CREATED", "label": &label })).await;
    }
    Ok(label.id)
}

pub(crate) fn on_issue_event(state: AppState, event: Value) {
    tokio::spawn(async move {
        // Laisse finir l'action de Looty dont ce message est peut-être l'écho : il n'y a alors plus rien à changer.
        tokio::time::sleep(Duration::from_secs(if cfg!(test) { 0 } else { 2 })).await;
        crate::bg::guard_result("github", issue_event(&state, &event)).await;
    });
}

pub(crate) async fn issue_event(state: &AppState, event: &Value) -> ApiResult<()> {
    // Une sous-issue peut venir d'un autre dépôt que celui qui envoie le message.
    let (from, about) = if event["sub_issue"].is_null() { (&event["repository"], &event["issue"]) } else { (&event["sub_issue_repo"], &event["sub_issue"]) };
    let from = if from.is_null() { &event["repository"] } else { from };
    let (Some(repo_id), Some(repo), Some(number)) = (from["id"].as_i64(), from["full_name"].as_str(), about["number"].as_i64()) else {
        return Ok(());
    };
    // Dépôt renommé : ses issues parentes sont retenues sous son ancien nom.
    sqlx::query(
        "UPDATE github_issues i SET parent = $2 || '#' || split_part(i.parent, '#', 2) FROM github_boards b
         WHERE b.repo_id = $1 AND b.repo <> $2 AND i.board_id = b.board_id AND lower(split_part(i.parent, '#', 1)) = lower(b.repo)",
    )
    .bind(repo_id)
    .bind(repo)
    .execute(&state.pool)
    .await?;
    sqlx::query("UPDATE github_boards SET repo = $2, private = COALESCE($3, private) WHERE repo_id = $1 AND (repo <> $2 OR private <> COALESCE($3, private))")
        .bind(repo_id)
        .bind(repo)
        .bind(from["private"].as_bool())
        .execute(&state.pool)
        .await?;
    let links: Vec<Link> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{LINK} WHERE g.repo_id = $1 AND g.synced_until IS NOT NULL"))).bind(repo_id).fetch_all(&state.pool).await?;
    // Un tableau en erreur n'empêche pas les autres de suivre.
    let mut result = Ok(());
    for link in links {
        result = result.and(event_on_board(state, &link, number, event).await);
    }
    result
}

async fn event_on_board(state: &AppState, link: &Link, number: i64, event: &Value) -> ApiResult<()> {
    let lock = lock_of(link.board_id, link.repo_id);
    let _one = lock.lock().await;
    if let Some(id) = event["comment"]["id"].as_i64() {
        return comment_event(state, link, number, id, event).await;
    }
    if matches!(event["action"].as_str(), Some("deleted" | "transferred")) {
        return detach(state, link, number).await;
    }
    let token = github::repo_token(&state.pool, link.repo_id, &link.repo).await?;
    match github::get_json(&format!("/repos/{}/issues/{number}", link.repo), &token).await {
        Ok(issue) => apply_issue(state, link, &token, &issue, Some(event), false).await,
        Err(GhError::NotFound) => detach(state, link, number).await,
        Err(e) => Err(e.into()),
    }
}

async fn comment_event(state: &AppState, link: &Link, number: i64, id: i64, event: &Value) -> ApiResult<()> {
    let Some(task) = followed(&state.pool, link, Some(number)).await? else { return Ok(()) };
    if event["action"] == "deleted" {
        return remove_comment(state, link, task, id).await;
    }
    let token = github::repo_token(&state.pool, link.repo_id, &link.repo).await?;
    match github::get_json(&format!("/repos/{}/issues/comments/{id}", link.repo), &token).await {
        Ok(c) => receive_comment(state, link, task, &c, event["action"] == "created").await,
        Err(GhError::NotFound) => remove_comment(state, link, task, id).await,
        Err(e) => Err(e.into()),
    }
}

async fn detach(state: &AppState, link: &Link, number: i64) -> ApiResult<()> {
    let task: Option<Uuid> = sqlx::query_scalar(
        "UPDATE github_issues i SET task_id = NULL FROM github_issues old
         WHERE i.board_id = $1 AND i.number = $2 AND i.repo_id = $3 AND old.board_id = i.board_id AND old.repo_id = i.repo_id AND old.number = i.number AND old.task_id IS NOT NULL RETURNING old.task_id",
    )
    .bind(link.board_id)
    .bind(number)
    .bind(link.repo_id)
    .fetch_optional(&state.pool)
    .await?;
    if let Some(t) = task {
        crate::board::emit_task(state, link.workspace_id, "TASK_UPDATED", t).await;
    }
    Ok(())
}

pub fn start_worker(state: AppState) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            crate::bg::tick("github");
            let Ok(Some(app)) = github::app(&state.pool).await else { continue };
            let minutes = if app.last_webhook_at.is_some_and(|t| t > Utc::now() - chrono::Duration::days(7)) { 60 } else { 5 };
            let due: Vec<(Uuid, i64)> = sqlx::query_as("SELECT board_id, repo_id FROM github_boards WHERE last_sync_at IS NULL OR last_sync_at < NOW() - make_interval(mins => $1) ORDER BY last_sync_at NULLS FIRST LIMIT 50")
                .bind(minutes)
                .fetch_all(&state.pool)
                .await
                .unwrap_or_default();
            for (board, repo) in due {
                crate::bg::guard_result("github", sync_repo(&state, board, repo)).await;
            }
        }
    });
}
