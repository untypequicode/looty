use axum::{
    extract::{Multipart, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

use crate::access::{
    is_member, require_member, task_ctx, AuthUser,
};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

// ---------------------------------------------------------------------------
// Modèles
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, sqlx::FromRow, Clone)]
pub struct Board {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub name: String,
    pub automations: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Tableau personnel : seule cette personne le voit, ses tâches comprises (GLOSSARY).
    #[sqlx(default)]
    pub private_to: Option<Uuid>,
}

#[derive(Serialize, Deserialize, sqlx::FromRow, Clone)]
pub struct BoardColumn {
    pub id: Uuid,
    pub board_id: Uuid,
    pub name: String,
    pub position: f64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub const TASK_COLUMNS: &str = "id, column_id, parent_id, title, description, position, previous_column_id, \
    is_per_person, is_completed, require_all_validations, start_date, due_date, priority, created_at, updated_at, event_id, event_start, repeat, private_to, reminders";

#[derive(Serialize, Deserialize, sqlx::FromRow, Clone)]
pub struct Task {
    pub id: Uuid,
    pub column_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub title: String,
    pub description: Option<String>,
    pub position: f64,
    pub previous_column_id: Option<Uuid>,
    pub is_per_person: bool,
    pub is_completed: bool,
    pub require_all_validations: bool,
    pub start_date: Option<DateTime<Utc>>,
    pub due_date: Option<DateTime<Utc>>,
    pub priority: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Événement lié (ex. la séance où la tâche est à rendre) et occurrence précise.
    #[sqlx(default)]
    pub event_id: Option<Uuid>,
    #[sqlx(default)]
    pub event_start: Option<DateTime<Utc>>,
    /// Répétition (`daily`, `weekly`, `biweekly`, `monthly`, `yearly`) : une fois terminée,
    /// la tâche crée sa prochaine occurrence.
    #[sqlx(default)]
    pub repeat: Option<String>,
    /// Élément personnel : seule cette personne voit la tâche (GLOSSARY).
    #[sqlx(default)]
    pub private_to: Option<Uuid>,
    /// Rappels avant l'échéance : absent = rappel par défaut de chaque personne assignée,
    /// `[]` = aucun, sinon `{"before": minutes}` ou `{"at": date}` (voir reminders.rs).
    #[sqlx(default)]
    pub reminders: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize, sqlx::FromRow, Clone)]
pub struct Label {
    pub id: Uuid,
    pub board_id: Uuid,
    pub name: String,
    pub color: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize, sqlx::FromRow, Clone)]
pub struct TaskAttachment {
    pub id: Uuid,
    pub task_id: Uuid,
    pub uploaded_by: Uuid,
    pub filename: String,
    pub file_path: String,
    pub mime_type: Option<String>,
    pub size_bytes: Option<i64>,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize, sqlx::FromRow, Clone)]
pub struct TaskActivity {
    pub id: Uuid,
    pub task_id: Uuid,
    pub user_id: Uuid,
    pub activity_type: String,
    pub old_value: Option<serde_json::Value>,
    pub new_value: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    /// Client MCP qui a agi pour la personne (« Ethan, via Claude »).
    pub via: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct TaskWithEnrichment {
    #[serde(flatten)]
    pub task: Task,
    pub labels: Vec<Label>,
    pub assignees: Vec<String>,
    /// Personnes qui ont résolu leur part : fait ou « je ne ferai pas » (voir `wont_do`).
    pub validations: Vec<String>,
    /// Sous-ensemble de `validations` : « je ne ferai pas » (assigné, mais ne valide pas).
    pub wont_do: Vec<String>,
    /// Groupes reliés (GLOSSARY) : la tâche suit leurs membres.
    pub groups: Vec<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github: Option<crate::github_sync::IssueRef>,
}

#[derive(Serialize)]
pub struct ColumnWithTasks {
    #[serde(flatten)]
    pub column: BoardColumn,
    pub tasks: Vec<TaskWithEnrichment>,
}

#[derive(Serialize)]
pub struct BoardFull {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub name: String,
    pub automations: serde_json::Value,
    pub columns: Vec<ColumnWithTasks>,
    pub labels: Vec<Label>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub github: Vec<crate::github_sync::BoardLink>,
}

#[derive(Deserialize, Default)]
struct Automations {
    on_complete_move_to: Option<String>,
    #[serde(default)]
    apply_to_subtasks: bool,
    #[serde(default)]
    auto_validate_on_move: bool,
}

impl Automations {
    fn from_json(v: &serde_json::Value) -> Self {
        serde_json::from_value(v.clone()).unwrap_or_default()
    }
    fn done_column(&self) -> Option<Uuid> {
        self.on_complete_move_to.as_deref().and_then(|s| Uuid::parse_str(s).ok())
    }
}

pub(crate) fn double_option<'de, D, T>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

// ---------------------------------------------------------------------------
// Routes
// ---------------------------------------------------------------------------

pub fn workspace_routes() -> Router<AppState> {
    Router::new().route("/", get(list_boards).post(create_board))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/{board_id}", get(get_board).put(update_board).delete(delete_board))
        .route("/{board_id}/export.csv", get(crate::board_export::export_csv))
        .route("/{board_id}/columns", post(create_column))
        .route("/{board_id}/labels", post(create_label))
        .route("/labels/{label_id}", put(update_label).delete(delete_label))
        .route("/columns/{column_id}", put(update_column).delete(delete_column))
        .route("/columns/{column_id}/move", put(move_column))
        .route("/columns/{column_id}/tasks", post(create_task))
        .route("/tasks/{task_id}", get(get_task).put(update_task).delete(delete_task))
        .route("/tasks/{task_id}/move", put(move_task))
        .route("/tasks/{task_id}/github-issue", post(crate::github_sync::create_issue))
        .route("/tasks/{task_id}/labels/{label_id}", post(add_task_label).delete(remove_task_label))
        .route("/tasks/{task_id}/assignees/{user_id}", post(add_task_assignee).delete(remove_task_assignee))
        .route("/tasks/{task_id}/groups/{group_id}", post(crate::group_links::add_task_group).delete(crate::group_links::remove_task_group))
        .route("/tasks/{task_id}/subtasks", post(create_subtask))
        .route("/tasks/{task_id}/parent", put(set_task_parent))
        .route("/tasks/{task_id}/toggle_validation", put(toggle_task_validation))
        .route("/tasks/{task_id}/toggle_wont_do", put(toggle_task_wont_do))
        .route("/tasks/{task_id}/attachments", get(get_task_attachments).post(upload_attachment))
        .route("/tasks/{task_id}/attachments/{attachment_id}", delete(delete_attachment))
        .route("/tasks/{task_id}/activities", get(get_task_activities))
        .route("/tasks/{task_id}/activities/{activity_id}/restore", post(restore_task_activity))
        .route("/tasks/{task_id}/comments", get(get_task_comments).post(add_task_comment))
        .route("/tasks/{task_id}/comments/{comment_id}", put(edit_task_comment).delete(delete_task_comment))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn check_name(name: &str, max: usize) -> ApiResult<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > max {
        return Err(ApiError::bad_request("invalid_name"));
    }
    Ok(n.to_string())
}

fn check_color(color: &str) -> ApiResult<String> {
    let c = color.trim();
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit());
    if !ok {
        return Err(ApiError::bad_request("invalid_color"));
    }
    Ok(c.to_lowercase())
}

fn check_priority(p: i32) -> ApiResult<i32> {
    if !(0..=4).contains(&p) {
        return Err(ApiError::bad_request("invalid_priority"));
    }
    Ok(p)
}

async fn fetch_task(pool: &PgPool, task_id: Uuid) -> ApiResult<Task> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {TASK_COLUMNS} FROM tasks WHERE id = $1")))
        .bind(task_id)
        .fetch_optional(pool)
        .await?
        .ok_or(ApiError::NotFound)?)
}

/// Tâche + labels + assignés + validations, prête à être envoyée au client.
pub async fn load_task_enriched(pool: &PgPool, task_id: Uuid) -> ApiResult<TaskWithEnrichment> {
    let task = fetch_task(pool, task_id).await?;
    let labels: Vec<Label> = sqlx::query_as(
        "SELECT l.id, l.board_id, l.name, l.color, l.created_at FROM labels l
         JOIN task_labels tl ON tl.label_id = l.id WHERE tl.task_id = $1 ORDER BY l.name",
    )
    .bind(task_id)
    .fetch_all(pool)
    .await?;
    let assignees: Vec<String> = sqlx::query_scalar("SELECT user_id FROM task_assignees WHERE task_id = $1")
        .bind(task_id)
        .fetch_all(pool)
        .await?;
    let validations: Vec<String> = sqlx::query_scalar("SELECT user_id FROM task_validations WHERE task_id = $1")
        .bind(task_id)
        .fetch_all(pool)
        .await?;
    let wont_do: Vec<String> = sqlx::query_scalar("SELECT user_id FROM task_validations WHERE task_id = $1 AND wont_do")
        .bind(task_id)
        .fetch_all(pool)
        .await?;
    let groups: Vec<Uuid> = sqlx::query_scalar("SELECT group_id FROM task_groups WHERE task_id = $1").bind(task_id).fetch_all(pool).await?;
    let github = crate::github_sync::issue_of(pool, task_id).await?;
    Ok(TaskWithEnrichment { task, labels, assignees, validations, wont_do, groups, github })
}

pub(crate) async fn emit_task(state: &AppState, workspace_id: Uuid, kind: &str, task_id: Uuid) {
    if let Ok(t) = load_task_enriched(&state.pool, task_id).await {
        state.emit(workspace_id, serde_json::json!({ "type": kind, "task": t })).await;
    }
}

pub(crate) async fn log_activity(
    pool: &PgPool,
    task_id: Uuid,
    user_id: Uuid,
    activity_type: &str,
    old_value: Option<serde_json::Value>,
    new_value: Option<serde_json::Value>,
) {
    let res = sqlx::query(
        "INSERT INTO task_activities (task_id, user_id, activity_type, old_value, new_value, via) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(task_id)
    .bind(user_id)
    .bind(activity_type)
    .bind(old_value)
    .bind(new_value)
    .bind(crate::activity::via())
    .execute(pool)
    .await;
    if let Err(e) = res {
        tracing::warn!("log_activity failed: {}", e);
    }
}

/// Prévient les personnes assignées (sauf l'auteur) qu'une tâche vient d'être terminée.
async fn notify_completed(state: &AppState, task_id: Uuid, actor: Option<Uuid>, login: Option<&str>) {
    let pool = &state.pool;
    let Ok(ctx) = task_ctx(pool, task_id).await else { return };
    let title: String = sqlx::query_scalar("SELECT title FROM tasks WHERE id = $1").bind(task_id).fetch_one(pool).await.unwrap_or_default();
    let assignees: Vec<String> = sqlx::query_scalar("SELECT user_id FROM task_assignees WHERE task_id = $1").bind(task_id).fetch_all(pool).await.unwrap_or_default();
    for a in assignees.iter().filter_map(|a| Uuid::parse_str(a).ok()) {
        crate::notifications::notify(pool, &state.hub, ctx.workspace_id, a, actor, "completed", &format!("task:{task_id}"),
            signed_by(serde_json::json!({ "title": title, "board_id": ctx.board_id }), actor, login)).await;
    }
}

/// Nom à afficher quand l'action vient de GitHub et que son auteur n'est pas membre de l'espace.
fn signed_by(mut data: serde_json::Value, actor: Option<Uuid>, login: Option<&str>) -> serde_json::Value {
    if actor.is_none() {
        data["actor"] = login.unwrap_or("GitHub").into();
    }
    data
}

/// Une tâche vient d'être terminée : prévenir, puis créer l'occurrence suivante si elle se répète.
async fn task_completed(state: &AppState, task_id: Uuid, actor: Uuid) {
    let mut done = task_id;
    // Sous-tâche : sa parente attendait peut-être ce dernier « fait » (voir `complete_waiting_parent`), et ainsi de suite.
    for _ in 0..20 {
        notify_completed(state, done, Some(actor), None).await;
        if let Some(Err(e)) = crate::bg::guard("next occurrence", spawn_next_occurrence(state, done, actor)).await {
            tracing::warn!("next occurrence of {done}: {e:?}");
        }
        match complete_waiting_parent(state, done, actor).await {
            Ok(Some(parent)) => done = parent,
            Ok(None) => break,
            Err(e) => {
                tracing::warn!("parent of {done}: {e:?}");
                break;
            }
        }
    }
}

/// Tâche parente normale que quelqu'un a déjà validée pour soi : elle se termine pour tout le monde dès que sa dernière
/// sous-tâche ouverte est terminée. Sans validation personnelle, elle attend qu'on la termine, comme toujours.
async fn complete_waiting_parent(state: &AppState, task_id: Uuid, actor: Uuid) -> ApiResult<Option<Uuid>> {
    let pool = &state.pool;
    // Parente reliée à une issue : elle attend une fermeture explicite, au nom de quelqu'un.
    let parent: Option<Uuid> = sqlx::query_scalar(
        "UPDATE tasks p SET is_completed = true, updated_at = NOW() FROM tasks s
         WHERE s.id = $1 AND p.id = s.parent_id AND NOT p.is_completed AND NOT p.is_per_person
           AND EXISTS(SELECT 1 FROM task_validations v WHERE v.task_id = p.id AND NOT v.wont_do)
           AND NOT EXISTS(SELECT 1 FROM tasks o WHERE o.parent_id = p.id AND NOT o.is_completed AND NOT EXISTS(SELECT 1 FROM github_issues g WHERE g.task_id = o.id))
           AND NOT EXISTS(SELECT 1 FROM github_issues g WHERE g.task_id = p.id)
         RETURNING p.id",
    )
    .bind(task_id)
    .fetch_optional(pool)
    .await?;
    let Some(parent) = parent else { return Ok(None) };
    log_activity(pool, parent, actor, "toggle_validation",
        Some(serde_json::json!({ "is_completed": false })), Some(serde_json::json!({ "is_completed": true }))).await;
    let ctx = task_ctx(pool, parent).await?;
    apply_completion_automation(pool, ctx.board_id, &fetch_task(pool, parent).await?).await?;
    emit_task(state, ctx.workspace_id, "TASK_UPDATED", parent).await;
    Ok(Some(parent))
}

/// Ce que devient une tâche normale quand une personne la coche ou la décoche.
#[derive(Debug, PartialEq)]
enum SharedToggle {
    /// Terminée ou rouverte pour tout le monde.
    Everyone(bool),
    /// Seule la validation de cette personne a changé : d'autres ont encore des sous-tâches « par personne » à valider.
    Mine,
}

/// Tâche normale (un seul état pour l'équipe). Avec des sous-tâches « par personne » encore attendues chez d'autres, qui a
/// fini les siennes valide la parente pour soi ; une sous-tâche normale ouverte, ou la sienne, bloque toujours.
async fn toggle_shared(pool: &PgPool, task: &Task, me: &str, done: bool) -> ApiResult<SharedToggle> {
    if !done {
        let mine = sqlx::query("DELETE FROM task_validations WHERE task_id = $1 AND ($2::text IS NULL OR user_id = $2)")
            .bind(task.id).bind((!task.is_completed).then_some(me)).execute(pool).await?.rows_affected();
        return Ok(if !task.is_completed && mine > 0 { SharedToggle::Mine } else { SharedToggle::Everyone(false) });
    }
    // Une sous-issue ouverte n'empêche pas de fermer sa parente, comme sur GitHub.
    // `left` : à faire par moi ou par l'équipe ; `mine` : validées par moi, encore attendues chez d'autres.
    let (open, left, mine): (i64, i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE NOT validated AND (NOT per_person OR expected)), count(*) FILTER (WHERE validated)
         FROM (SELECT s.is_per_person AS per_person,
                      EXISTS(SELECT 1 FROM task_validations v WHERE v.task_id = s.id AND v.user_id = $2) AS validated,
                      EXISTS(SELECT 1 FROM task_assignees a WHERE a.task_id = s.id AND a.user_id = $2)
                        OR NOT EXISTS(SELECT 1 FROM task_assignees a WHERE a.task_id = s.id) AS expected
               FROM tasks s WHERE s.parent_id = $1 AND NOT s.is_completed
                 AND NOT EXISTS(SELECT 1 FROM github_issues g WHERE g.task_id = s.id)) x",
    )
    .bind(task.id)
    .bind(me)
    .fetch_one(pool)
    .await?;
    if open == 0 {
        return Ok(SharedToggle::Everyone(true));
    }
    if left > 0 || mine == 0 {
        return Err(ApiError::Conflict("open_subtasks".into()));
    }
    set_person_state(pool, task.id, me, false).await?;
    Ok(SharedToggle::Mine)
}

/// Une part de sous-tâche n'est plus faite : la validation personnelle de la parente ne tient plus.
async fn clear_parent_validation(state: &AppState, ws: Uuid, task: &Task, me: Option<&str>) -> ApiResult<()> {
    let Some(parent) = task.parent_id else { return Ok(()) };
    let n = sqlx::query(
        "DELETE FROM task_validations v USING tasks p
         WHERE p.id = $1 AND v.task_id = p.id AND NOT p.is_per_person AND NOT p.is_completed AND ($2::text IS NULL OR v.user_id = $2)",
    )
    .bind(parent).bind(me).execute(&state.pool).await?.rows_affected();
    if n > 0 {
        emit_task(state, ws, "TASK_UPDATED", parent).await;
    }
    Ok(())
}

/// Crée la prochaine occurrence d'une tâche récurrente terminée : même tableau (dans sa
/// colonne d'avant « terminé »), mêmes contenu, priorité, étiquettes, personnes et
/// répétition, dates décalées. Une seule par tâche (`repeat_next_id`).
async fn spawn_next_occurrence(state: &AppState, task_id: Uuid, actor: Uuid) -> ApiResult<()> {
    let pool = &state.pool;
    let task = fetch_task(pool, task_id).await?;
    let Some(repeat) = task.repeat.as_deref().filter(|r| crate::recurrence::is_valid(r)) else { return Ok(()) };
    let Some(reference) = task.due_date.or(task.start_date) else { return Ok(()) };
    let ctx = task_ctx(pool, task_id).await?;
    let tz: Option<chrono_tz::Tz> = sqlx::query_scalar::<_, Option<String>>("SELECT timezone FROM users WHERE id = $1")
        .bind(actor)
        .fetch_optional(pool)
        .await?
        .flatten()
        .and_then(|z| z.parse().ok());
    let Some(n) = crate::recurrence::periods_after(reference, repeat, tz, Utc::now()) else { return Ok(()) };
    let shift = |d: Option<DateTime<Utc>>| d.and_then(|d| crate::recurrence::shift(d, repeat, n, tz));

    // Colonne : celle d'avant « terminé », sinon la première qui ne l'est pas.
    let done = board_automations(pool, ctx.board_id).await?.done_column();
    let column: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM board_columns WHERE board_id = $1 AND ($2::uuid IS NULL OR id <> $2)
         ORDER BY COALESCE(id = $3, false) DESC, (id = $4) DESC, position LIMIT 1",
    )
    .bind(ctx.board_id)
    .bind(done)
    .bind(task.previous_column_id)
    .bind(task.column_id)
    .fetch_optional(pool)
    .await?;
    let column = column.unwrap_or(task.column_id);
    let position = next_task_position(pool, column).await?;

    let mut tx = pool.begin().await?;
    let next_id: Uuid = sqlx::query_scalar(
        "INSERT INTO tasks (column_id, parent_id, title, description, position, start_date, due_date, priority, is_per_person, require_all_validations, repeat)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) RETURNING id",
    )
    .bind(column)
    .bind(task.parent_id)
    .bind(&task.title)
    .bind(&task.description)
    .bind(position)
    .bind(shift(task.start_date))
    .bind(shift(task.due_date))
    .bind(task.priority)
    .bind(task.is_per_person)
    .bind(task.require_all_validations)
    .bind(repeat)
    .fetch_one(&mut *tx)
    .await?;
    // Déjà créée (tâche rouverte puis terminée à nouveau, ou deux validations simultanées) : on s'arrête là.
    let claimed = sqlx::query("UPDATE tasks SET repeat_next_id = $2 WHERE id = $1 AND repeat_next_id IS NULL")
        .bind(task_id)
        .bind(next_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if claimed == 0 {
        tx.rollback().await?;
        return Ok(());
    }
    sqlx::query("INSERT INTO task_labels (task_id, label_id) SELECT $2, label_id FROM task_labels WHERE task_id = $1 ON CONFLICT DO NOTHING")
        .bind(task_id)
        .bind(next_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE tasks SET keywords = o.keywords, private_to = o.private_to FROM tasks o WHERE o.id = $1 AND tasks.id = $2")
        .bind(task_id)
        .bind(next_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO task_groups (task_id, group_id) SELECT $2, group_id FROM task_groups WHERE task_id = $1 ON CONFLICT DO NOTHING")
        .bind(task_id)
        .bind(next_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO task_assignees (task_id, user_id, via_group) SELECT $2, user_id, via_group FROM task_assignees WHERE task_id = $1 ON CONFLICT DO NOTHING")
        .bind(task_id)
        .bind(next_id)
        .execute(&mut *tx)
        .await?;
    let next_reminders = crate::reminders::shifted(task.reminders.as_ref(), task.due_date, shift(task.due_date));
    sqlx::query("UPDATE tasks SET reminders = $2 WHERE id = $1").bind(next_id).bind(&next_reminders).execute(&mut *tx).await?;
    tx.commit().await?;

    log_activity(pool, next_id, actor, "create", None, Some(serde_json::json!({ "title": task.title, "repeat_of": task_id }))).await;
    emit_task(state, ctx.workspace_id, "TASK_CREATED", next_id).await;
    Ok(())
}

pub(crate) async fn next_task_position(pool: &PgPool, column_id: Uuid) -> ApiResult<f64> {
    Ok(sqlx::query_scalar("SELECT COALESCE(MAX(position), 0) + 65536 FROM tasks WHERE column_id = $1")
        .bind(column_id)
        .fetch_one(pool)
        .await?)
}

pub(crate) async fn done_column(pool: &PgPool, board_id: Uuid) -> ApiResult<Option<Uuid>> {
    Ok(board_automations(pool, board_id).await?.done_column())
}

async fn board_automations(pool: &PgPool, board_id: Uuid) -> ApiResult<Automations> {
    let v: serde_json::Value = sqlx::query_scalar("SELECT automations FROM boards WHERE id = $1")
        .bind(board_id)
        .fetch_one(pool)
        .await?;
    Ok(Automations::from_json(&v))
}

/// Applique les automatisations de complétion après un changement d'état :
/// - complétée -> déplacée vers la colonne « terminé » (en mémorisant la colonne d'origine) ;
/// - ré-ouverte -> renvoyée dans sa colonne d'origine.
async fn apply_completion_automation(pool: &PgPool, board_id: Uuid, task: &Task) -> ApiResult<()> {
    let auto = board_automations(pool, board_id).await?;
    let Some(done) = auto.done_column() else { return Ok(()) };
    // Une issue garde sa propre carte, même sous une autre.
    if task.parent_id.is_some() && !auto.apply_to_subtasks && crate::github_sync::issue_of(pool, task.id).await?.is_none() {
        return Ok(());
    }
    // La colonne cible doit appartenir au même tableau.
    let valid: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM board_columns WHERE id = $1 AND board_id = $2)")
        .bind(done)
        .bind(board_id)
        .fetch_one(pool)
        .await?;
    if !valid {
        return Ok(());
    }
    if task.is_completed && task.column_id != done {
        let pos = next_task_position(pool, done).await?;
        sqlx::query("UPDATE tasks SET previous_column_id = column_id, column_id = $1, position = $2, updated_at = NOW() WHERE id = $3")
            .bind(done)
            .bind(pos)
            .bind(task.id)
            .execute(pool)
            .await?;
    } else if !task.is_completed && task.column_id == done {
        if let Some(prev) = task.previous_column_id {
            let pos = next_task_position(pool, prev).await?;
            sqlx::query(
                "UPDATE tasks SET column_id = $1, position = $2, previous_column_id = NULL, updated_at = NOW()
                 WHERE id = $3 AND EXISTS(SELECT 1 FROM board_columns WHERE id = $1 AND board_id = $4)",
            )
            .bind(prev)
            .bind(pos)
            .bind(task.id)
            .bind(board_id)
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}

/// Sans contrôle d'accès : l'état a été décidé sur GitHub.
pub(crate) async fn set_completed_externally(state: &AppState, board_id: Uuid, task_id: Uuid, done: bool, actor: Option<Uuid>, login: Option<&str>, reopen_in: Option<Uuid>) -> ApiResult<()> {
    let pool = &state.pool;
    sqlx::query("UPDATE tasks SET is_completed = $2, updated_at = NOW() WHERE id = $1").bind(task_id).bind(done).execute(pool).await?;
    if !done {
        sqlx::query("DELETE FROM task_validations WHERE task_id = $1").bind(task_id).execute(pool).await?;
    }
    if let Some(a) = actor {
        log_activity(pool, task_id, a, "toggle_validation", Some(serde_json::json!({ "is_completed": !done })), Some(serde_json::json!({ "is_completed": done }))).await;
    }
    apply_completion_automation(pool, board_id, &fetch_task(pool, task_id).await?).await?;
    if done {
        match actor {
            Some(a) => task_completed(state, task_id, a).await,
            None => notify_completed(state, task_id, None, login).await,
        }
        return Ok(());
    }
    // Rouverte alors qu'on ne sait plus d'où elle venait : elle ne reste pas dans « terminé ».
    let done_column = board_automations(pool, board_id).await?.done_column();
    if done_column == Some(fetch_task(pool, task_id).await?.column_id) {
        let column: Option<Uuid> = sqlx::query_scalar("SELECT id FROM board_columns WHERE board_id = $1 AND id IS DISTINCT FROM $2 ORDER BY (id = $3) IS TRUE DESC, position LIMIT 1")
            .bind(board_id)
            .bind(done_column)
            .bind(reopen_in)
            .fetch_optional(pool)
            .await?;
        if let Some(c) = column {
            sqlx::query("UPDATE tasks SET column_id = $2, position = $3, previous_column_id = NULL WHERE id = $1").bind(task_id).bind(c).bind(next_task_position(pool, c).await?).execute(pool).await?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Tableaux
// ---------------------------------------------------------------------------

async fn list_boards(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
) -> ApiResult<Json<Vec<Board>>> {
    let Some((_, perms)) = crate::access::member_perms(&pool, user.id, workspace_id).await? else {
        // Invité : aucun tableau.
        return if crate::access::is_guest(&pool, user.id, workspace_id).await? { Ok(Json(Vec::new())) } else { Err(ApiError::NotFound) };
    };
    if perms.boards == crate::access::level::NONE {
        return Ok(Json(Vec::new()));
    }
    Ok(Json(
        sqlx::query_as(
            "SELECT id, workspace_id, name, automations, created_at, updated_at, private_to FROM boards
             WHERE workspace_id = $1 AND (private_to IS NULL OR private_to = $2) ORDER BY created_at ASC",
        )
        .bind(workspace_id)
        .bind(user.id)
        .fetch_all(&pool)
        .await?,
    ))
}

#[derive(Deserialize)]
pub struct CreateBoardReq {
    pub name: String,
    /// Crée les colonnes par défaut (À faire / En cours / Terminé).
    pub with_default_columns: Option<bool>,
    /// Tableau personnel (visible de son auteur seulement).
    #[serde(default)]
    pub personal: bool,
    /// Modèle (GLOSSARY) : identifiant d'un modèle de l'espace, ou nom d'un modèle fourni.
    pub template_id: Option<String>,
}

async fn create_board(
    State(state): State<AppState>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
    Json(req): Json<CreateBoardReq>,
) -> ApiResult<Json<Board>> {
    crate::access::require_perm(&state.pool, &user, workspace_id, |p| p.boards >= crate::access::level::MANAGE).await?;
    let name = check_name(&req.name, 120)?;
    let mut tx = state.pool.begin().await?;
    let mut board: Board = sqlx::query_as(
        "INSERT INTO boards (workspace_id, name, created_by, private_to) VALUES ($1, $2, $3, $4)
         RETURNING id, workspace_id, name, automations, created_at, updated_at, private_to",
    )
    .bind(workspace_id)
    .bind(name)
    .bind(user.id)
    .bind(req.personal.then_some(user.id))
    .fetch_one(&mut *tx)
    .await?;
    let template = match req.template_id.as_deref() {
        Some(id) => match crate::templates::resolve(&state, user.id, workspace_id, id, "board").await? {
            crate::templates::Chosen::Board(b) => Some(b),
            _ => None,
        },
        None => None,
    };
    if let Some(tpl) = &template {
        if let Some(done) = crate::templates::apply_board(&mut tx, board.id, tpl).await? {
            board.automations = serde_json::json!({ "on_complete_move_to": done.to_string(), "apply_to_subtasks": false, "auto_validate_on_move": true });
            sqlx::query("UPDATE boards SET automations = $1 WHERE id = $2").bind(&board.automations).bind(board.id).execute(&mut *tx).await?;
        }
    } else if req.with_default_columns.unwrap_or(true) {
        let mut done_id = None;
        for (i, col) in ["Backlog", "À faire", "En cours", "Terminé"].iter().enumerate() {
            let id: Uuid = sqlx::query_scalar(
                "INSERT INTO board_columns (board_id, name, position) VALUES ($1, $2, $3) RETURNING id",
            )
            .bind(board.id)
            .bind(col)
            .bind((i as f64 + 1.0) * 65536.0)
            .fetch_one(&mut *tx)
            .await?;
            if i == 3 {
                done_id = Some(id);
            }
        }
        if let Some(done) = done_id {
            board.automations = serde_json::json!({
                "on_complete_move_to": done.to_string(),
                "apply_to_subtasks": false,
                "auto_validate_on_move": true
            });
            sqlx::query("UPDATE boards SET automations = $1 WHERE id = $2")
                .bind(&board.automations)
                .bind(board.id)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    state.emit(workspace_id, serde_json::json!({ "type": "BOARD_CREATED", "board": &board })).await;
    Ok(Json(board))
}

pub(crate) async fn get_board(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(board_id): Path<Uuid>,
) -> ApiResult<Json<BoardFull>> {
    let board: Board = sqlx::query_as(
        "SELECT id, workspace_id, name, automations, created_at, updated_at, private_to FROM boards WHERE id = $1",
    )
    .bind(board_id)
    .fetch_optional(&pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    crate::access::require_perm(&pool, &user, board.workspace_id, |p| p.boards >= crate::access::level::READ).await?;
    if board.private_to.is_some_and(|o| o != user.id) {
        return Err(ApiError::NotFound);
    }

    let columns: Vec<BoardColumn> = sqlx::query_as(
        "SELECT id, board_id, name, position, created_at, updated_at FROM board_columns
         WHERE board_id = $1 ORDER BY position ASC",
    )
    .bind(board_id)
    .fetch_all(&pool)
    .await?;
    let labels: Vec<Label> =
        sqlx::query_as("SELECT id, board_id, name, color, created_at FROM labels WHERE board_id = $1 ORDER BY name")
            .bind(board_id)
            .fetch_all(&pool)
            .await?;
    let tasks: Vec<Task> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM tasks t WHERE t.column_id IN (SELECT id FROM board_columns WHERE board_id = $1)
           AND (t.private_to IS NULL OR t.private_to = $2)
         ORDER BY t.position ASC",
        TASK_COLUMNS.split(", ").map(|c| format!("t.{c}")).collect::<Vec<_>>().join(", ")
    )))
    .bind(board_id)
    .bind(user.id)
    .fetch_all(&pool)
    .await?;

    let task_labels: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT tl.task_id, tl.label_id FROM task_labels tl JOIN labels l ON l.id = tl.label_id WHERE l.board_id = $1",
    )
    .bind(board_id)
    .fetch_all(&pool)
    .await?;
    let assignees: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT ta.task_id, ta.user_id FROM task_assignees ta JOIN tasks t ON ta.task_id = t.id
         JOIN board_columns c ON t.column_id = c.id WHERE c.board_id = $1",
    )
    .bind(board_id)
    .fetch_all(&pool)
    .await?;
    let validations: Vec<(Uuid, String, bool)> = sqlx::query_as(
        "SELECT v.task_id, v.user_id, v.wont_do FROM task_validations v JOIN tasks t ON v.task_id = t.id
         JOIN board_columns c ON t.column_id = c.id WHERE c.board_id = $1",
    )
    .bind(board_id)
    .fetch_all(&pool)
    .await?;

    let label_by_id: HashMap<Uuid, &Label> = labels.iter().map(|l| (l.id, l)).collect();
    let mut labels_of: HashMap<Uuid, Vec<Label>> = HashMap::new();
    for (t, l) in task_labels {
        if let Some(lbl) = label_by_id.get(&l) {
            labels_of.entry(t).or_default().push((*lbl).clone());
        }
    }
    let mut assignees_of: HashMap<Uuid, Vec<String>> = HashMap::new();
    for (t, u) in assignees {
        assignees_of.entry(t).or_default().push(u);
    }
    let task_groups: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT tg.task_id, tg.group_id FROM task_groups tg JOIN tasks t ON tg.task_id = t.id
         JOIN board_columns c ON t.column_id = c.id WHERE c.board_id = $1",
    )
    .bind(board_id)
    .fetch_all(&pool)
    .await?;
    let mut groups_of: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    for (t, g) in task_groups {
        groups_of.entry(t).or_default().push(g);
    }
    let mut validations_of: HashMap<Uuid, Vec<String>> = HashMap::new();
    let mut wont_do_of: HashMap<Uuid, Vec<String>> = HashMap::new();
    for (t, u, w) in validations {
        if w {
            wont_do_of.entry(t).or_default().push(u.clone());
        }
        validations_of.entry(t).or_default().push(u);
    }

    let github = crate::github_sync::board_links(&pool, board_id).await?;
    let mut issues: HashMap<Uuid, crate::github_sync::IssueRef> = match github.is_empty() {
        true => HashMap::new(),
        false => crate::github_sync::issues_of_board(&pool, board_id).await?.into_iter().map(|i| (i.task_id, i)).collect(),
    };
    let mut tasks_of: HashMap<Uuid, Vec<TaskWithEnrichment>> = HashMap::new();
    for task in tasks {
        let id = task.id;
        tasks_of.entry(task.column_id).or_default().push(TaskWithEnrichment {
            task,
            labels: labels_of.remove(&id).unwrap_or_default(),
            assignees: assignees_of.remove(&id).unwrap_or_default(),
            validations: validations_of.remove(&id).unwrap_or_default(),
            wont_do: wont_do_of.remove(&id).unwrap_or_default(),
            groups: groups_of.remove(&id).unwrap_or_default(),
            github: issues.remove(&id),
        });
    }
    let columns = columns
        .into_iter()
        .map(|c| {
            let tasks = tasks_of.remove(&c.id).unwrap_or_default();
            ColumnWithTasks { column: c, tasks }
        })
        .collect();

    Ok(Json(BoardFull {
        id: board.id,
        workspace_id: board.workspace_id,
        name: board.name,
        automations: board.automations,
        columns,
        labels,
        github,
    }))
}

#[derive(Deserialize)]
pub struct UpdateBoardReq {
    pub name: Option<String>,
    pub automations: Option<serde_json::Value>,
}

async fn update_board(
    State(state): State<AppState>,
    user: AuthUser,
    Path(board_id): Path<Uuid>,
    Json(req): Json<UpdateBoardReq>,
) -> ApiResult<Json<Board>> {
    let ws = crate::access::board_workspace_for(&state.pool, &user, board_id).await?;
    crate::access::require_perm(&state.pool, &user, ws, |p| p.boards >= crate::access::level::MANAGE).await?;
    let name = req.name.as_deref().map(|n| check_name(n, 120)).transpose()?;
    if let Some(a) = &req.automations {
        if !a.is_object() {
            return Err(ApiError::bad_request("invalid_automations"));
        }
    }
    let board: Board = sqlx::query_as(
        "UPDATE boards SET name = COALESCE($1, name), automations = COALESCE($2, automations), updated_at = NOW()
         WHERE id = $3 RETURNING id, workspace_id, name, automations, created_at, updated_at",
    )
    .bind(name)
    .bind(req.automations)
    .bind(board_id)
    .fetch_one(&state.pool)
    .await?;
    state.emit(ws, serde_json::json!({ "type": "BOARD_UPDATED", "board": &board })).await;
    Ok(Json(board))
}

async fn delete_board(
    State(state): State<AppState>,
    user: AuthUser,
    Path(board_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let ws = crate::access::board_workspace_for(&state.pool, &user, board_id).await?;
    // Supprimer un tableau entier est réservé aux admins du workspace.
    crate::access::require_ws_admin(&state.pool, &user, ws).await?;
    sqlx::query("DELETE FROM boards WHERE id = $1").bind(board_id).execute(&state.pool).await?;
    state.emit(ws, serde_json::json!({ "type": "BOARD_DELETED", "board_id": board_id })).await;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Colonnes
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct ColumnNameReq {
    pub name: String,
}

async fn create_column(
    State(state): State<AppState>,
    user: AuthUser,
    Path(board_id): Path<Uuid>,
    Json(req): Json<ColumnNameReq>,
) -> ApiResult<Json<BoardColumn>> {
    let ws = crate::access::board_workspace_for(&state.pool, &user, board_id).await?;
    crate::access::require_perm(&state.pool, &user, ws, |p| p.boards >= crate::access::level::MANAGE).await?;
    let name = check_name(&req.name, 80)?;
    let col: BoardColumn = sqlx::query_as(
        "INSERT INTO board_columns (board_id, name, position)
         VALUES ($1, $2, (SELECT COALESCE(MAX(position), 0) + 65536 FROM board_columns WHERE board_id = $1))
         RETURNING id, board_id, name, position, created_at, updated_at",
    )
    .bind(board_id)
    .bind(name)
    .fetch_one(&state.pool)
    .await?;
    state.emit(ws, serde_json::json!({ "type": "COLUMN_CREATED", "column": &col })).await;
    Ok(Json(col))
}

async fn update_column(
    State(state): State<AppState>,
    user: AuthUser,
    Path(column_id): Path<Uuid>,
    Json(req): Json<ColumnNameReq>,
) -> ApiResult<Json<BoardColumn>> {
    let ctx = crate::access::column_ctx_for(&state.pool, &user, column_id).await?;
    crate::access::require_perm(&state.pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::MANAGE).await?;
    let name = check_name(&req.name, 80)?;
    let col: BoardColumn = sqlx::query_as(
        "UPDATE board_columns SET name = $1, updated_at = NOW() WHERE id = $2
         RETURNING id, board_id, name, position, created_at, updated_at",
    )
    .bind(name)
    .bind(column_id)
    .fetch_one(&state.pool)
    .await?;
    state.emit(ctx.workspace_id, serde_json::json!({ "type": "COLUMN_UPDATED", "column": &col })).await;
    Ok(Json(col))
}

async fn delete_column(
    State(state): State<AppState>,
    user: AuthUser,
    Path(column_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let ctx = crate::access::column_ctx_for(&state.pool, &user, column_id).await?;
    crate::access::require_perm(&state.pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::MANAGE).await?;
    sqlx::query("DELETE FROM board_columns WHERE id = $1").bind(column_id).execute(&state.pool).await?;
    state
        .emit(
            ctx.workspace_id,
            serde_json::json!({ "type": "COLUMN_DELETED", "column_id": column_id, "board_id": ctx.board_id }),
        )
        .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct MoveColumnReq {
    pub position: f64,
}

async fn move_column(
    State(state): State<AppState>,
    user: AuthUser,
    Path(column_id): Path<Uuid>,
    Json(req): Json<MoveColumnReq>,
) -> ApiResult<Json<BoardColumn>> {
    let ctx = crate::access::column_ctx_for(&state.pool, &user, column_id).await?;
    crate::access::require_perm(&state.pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::MANAGE).await?;
    if !req.position.is_finite() {
        return Err(ApiError::bad_request("invalid_position"));
    }
    let col: BoardColumn = sqlx::query_as(
        "UPDATE board_columns SET position = $1, updated_at = NOW() WHERE id = $2
         RETURNING id, board_id, name, position, created_at, updated_at",
    )
    .bind(req.position)
    .bind(column_id)
    .fetch_one(&state.pool)
    .await?;
    state.emit(ctx.workspace_id, serde_json::json!({ "type": "COLUMN_MOVED", "column": &col })).await;
    Ok(Json(col))
}

// ---------------------------------------------------------------------------
// Labels
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct LabelReq {
    pub name: String,
    pub color: String,
}

async fn create_label(
    State(state): State<AppState>,
    user: AuthUser,
    Path(board_id): Path<Uuid>,
    Json(req): Json<LabelReq>,
) -> ApiResult<Json<Label>> {
    let ws = crate::access::board_workspace_for(&state.pool, &user, board_id).await?;
    crate::access::require_perm(&state.pool, &user, ws, |p| p.boards >= crate::access::level::MANAGE).await?;
    let label: Label = sqlx::query_as(
        "INSERT INTO labels (board_id, name, color) VALUES ($1, $2, $3) RETURNING id, board_id, name, color, created_at",
    )
    .bind(board_id)
    .bind(check_name(&req.name, 50)?)
    .bind(check_color(&req.color)?)
    .fetch_one(&state.pool)
    .await?;
    state.emit(ws, serde_json::json!({ "type": "LABEL_CREATED", "label": &label })).await;
    Ok(Json(label))
}

async fn update_label(
    State(state): State<AppState>,
    user: AuthUser,
    Path(label_id): Path<Uuid>,
    Json(req): Json<LabelReq>,
) -> ApiResult<Json<Label>> {
    let (ws, _) = crate::access::label_ctx_for(&state.pool, &user, label_id).await?;
    crate::access::require_perm(&state.pool, &user, ws, |p| p.boards >= crate::access::level::MANAGE).await?;
    let label: Label = sqlx::query_as(
        "UPDATE labels SET name = $1, color = $2 WHERE id = $3 RETURNING id, board_id, name, color, created_at",
    )
    .bind(check_name(&req.name, 50)?)
    .bind(check_color(&req.color)?)
    .bind(label_id)
    .fetch_one(&state.pool)
    .await?;
    state.emit(ws, serde_json::json!({ "type": "LABEL_UPDATED", "label": &label })).await;
    Ok(Json(label))
}

async fn delete_label(
    State(state): State<AppState>,
    user: AuthUser,
    Path(label_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let (ws, board_id) = crate::access::label_ctx_for(&state.pool, &user, label_id).await?;
    crate::access::require_perm(&state.pool, &user, ws, |p| p.boards >= crate::access::level::MANAGE).await?;
    sqlx::query("DELETE FROM labels WHERE id = $1").bind(label_id).execute(&state.pool).await?;
    state
        .emit(ws, serde_json::json!({ "type": "LABEL_DELETED", "label_id": label_id, "board_id": board_id }))
        .await;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Tâches
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct CreateTaskReq {
    /// Identifiant choisi par le client (application hors ligne) : création idempotente.
    pub id: Option<Uuid>,
    pub title: String,
    pub description: Option<String>,
    pub start_date: Option<DateTime<Utc>>,
    pub due_date: Option<DateTime<Utc>>,
    pub labels: Option<Vec<Uuid>>,
    pub assignees: Option<Vec<String>>,
    /// Groupes à relier : leurs membres sont assignés et la tâche suit le groupe.
    pub groups: Option<Vec<Uuid>>,
    /// Tâche personnelle (visible de son auteur seulement) ; d'office dans un tableau personnel.
    #[serde(default)]
    pub personal: bool,
    pub priority: Option<i32>,
    pub is_per_person: Option<bool>,
    pub require_all_validations: Option<bool>,
    /// Insère la tâche en haut de la colonne plutôt qu'en bas.
    pub at_top: Option<bool>,
    pub event_id: Option<Uuid>,
    pub event_start: Option<DateTime<Utc>>,
    /// Répétition (`daily`, `weekly`…), validée comme à la modification.
    pub repeat: Option<String>,
    /// Rappels (voir `reminders.rs`), absent = rappel par défaut.
    pub reminders: Option<serde_json::Value>,
}

async fn get_task(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(task_id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    let ctx = crate::access::task_ctx_for(&pool, &user, task_id).await?;
    crate::access::require_perm(&pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::READ).await?;
    let t = load_task_enriched(&pool, task_id).await?;
    Ok(Json(serde_json::json!({ "task": t, "board_id": ctx.board_id, "workspace_id": ctx.workspace_id })))
}

pub(crate) async fn create_task(
    State(state): State<AppState>,
    user: AuthUser,
    Path(column_id): Path<Uuid>,
    Json(req): Json<CreateTaskReq>,
) -> ApiResult<Json<TaskWithEnrichment>> {
    let pool = &state.pool;
    let ctx = crate::access::column_ctx_for(pool, &user, column_id).await?;
    crate::access::require_perm(pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    // Rejeu d'une création faite hors ligne : la tâche existe déjà ?
    if let Some(id) = req.id {
        if let Ok(existing) = task_ctx(pool, id).await {
            return if existing.workspace_id == ctx.workspace_id { Ok(Json(load_task_enriched(pool, id).await?)) } else { Err(ApiError::Conflict("id_taken".into())) };
        }
    }
    let title = check_name(&req.title, 255)?;
    let priority = check_priority(req.priority.unwrap_or(0))?;
    if let Some(r) = &req.repeat {
        if !crate::recurrence::is_valid(r) {
            return Err(ApiError::bad_request("invalid_repeat"));
        }
    }

    let reminders = req.reminders.as_ref().filter(|v| !v.is_null()).map(crate::reminders::validate).transpose()?;

    let position: f64 = if req.at_top.unwrap_or(false) {
        sqlx::query_scalar("SELECT COALESCE(MIN(position), 131072) / 2 FROM tasks WHERE column_id = $1")
            .bind(column_id)
            .fetch_one(pool)
            .await?
    } else {
        next_task_position(pool, column_id).await?
    };

    let mut tx = pool.begin().await?;
    let task_id: Uuid = sqlx::query_scalar(
        "INSERT INTO tasks (id, column_id, title, description, position, start_date, due_date, priority, is_per_person, require_all_validations, event_id, event_start, repeat, reminders)
         VALUES (COALESCE($10, gen_random_uuid()), $1, $2, $3, $4, $5, $6, $7, COALESCE($8, false), COALESCE($9, true),
                 (SELECT id FROM workspace_events WHERE id = $11 AND workspace_id = $13), CASE WHEN $11 IS NULL THEN NULL ELSE $12 END, $14, $15) RETURNING id",
    )
    .bind(column_id)
    .bind(&title)
    .bind(&req.description)
    .bind(position)
    .bind(req.start_date)
    .bind(req.due_date)
    .bind(priority)
    .bind(req.is_per_person)
    .bind(req.require_all_validations)
    .bind(req.id)
    .bind(req.event_id)
    .bind(req.event_start)
    .bind(ctx.workspace_id)
    .bind(&req.repeat)
    .bind(&reminders)
    .fetch_one(&mut *tx)
    .await?;

    for label_id in req.labels.iter().flatten() {
        // Seuls les labels du même tableau sont acceptés.
        sqlx::query(
            "INSERT INTO task_labels (task_id, label_id)
             SELECT $1, id FROM labels WHERE id = $2 AND board_id = $3 ON CONFLICT DO NOTHING",
        )
        .bind(task_id)
        .bind(label_id)
        .bind(ctx.board_id)
        .execute(&mut *tx)
        .await?;
    }
    // Tâche personnelle (demandée, ou dans un tableau personnel) : seul son propriétaire y est assigné.
    let board_owner: Option<Uuid> = sqlx::query_scalar("SELECT private_to FROM boards WHERE id = $1").bind(ctx.board_id).fetch_one(&mut *tx).await?;
    let owner = board_owner.or(req.personal.then_some(user.id));
    sqlx::query("UPDATE tasks SET private_to = $2 WHERE id = $1").bind(task_id).bind(owner).execute(&mut *tx).await?;
    let mut assigned = Vec::new();
    for uid in req.assignees.iter().flatten().filter(|u| owner.is_none_or(|o| o.to_string() == **u)) {
        let n = sqlx::query(
            "INSERT INTO task_assignees (task_id, user_id)
             SELECT $1, $2 WHERE EXISTS(SELECT 1 FROM workspace_members WHERE workspace_id = $3 AND user_id = $2)
             ON CONFLICT DO NOTHING",
        )
        .bind(task_id)
        .bind(uid)
        .bind(ctx.workspace_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if n > 0 {
            assigned.push(uid.clone());
        }
    }
    tx.commit().await?;

    log_activity(pool, task_id, user.id, "create", None, Some(serde_json::json!({ "title": title }))).await;
    for uid in assigned {
        if let Ok(target) = Uuid::parse_str(&uid) {
            crate::notifications::notify(
                pool,
                &state.hub,
                ctx.workspace_id,
                target,
                Some(user.id),
                "assigned",
                &format!("task:{task_id}"),
                serde_json::json!({ "title": title, "board_id": ctx.board_id }),
            )
            .await;
        }
    }

    if let Some(groups) = req.groups.as_ref().filter(|_| owner.is_none()) {
        crate::group_links::link_new_task(&state, ctx.workspace_id, task_id, groups, user.id).await?;
    }
    let t = load_task_enriched(pool, task_id).await?;
    state.emit(ctx.workspace_id, serde_json::json!({ "type": "TASK_CREATED", "task": &t })).await;
    Ok(Json(t))
}

#[derive(Deserialize)]
pub struct UpdateTaskReq {
    pub title: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub start_date: Option<Option<DateTime<Utc>>>,
    #[serde(default, deserialize_with = "double_option")]
    pub due_date: Option<Option<DateTime<Utc>>>,
    pub is_per_person: Option<bool>,
    pub priority: Option<i32>,
    pub require_all_validations: Option<bool>,
    /// Uniquement pour les tâches sans validation par personne.
    pub is_completed: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    pub event_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "double_option")]
    pub event_start: Option<Option<DateTime<Utc>>>,
    #[serde(default, deserialize_with = "double_option")]
    pub repeat: Option<Option<String>>,
    /// `null` : retour au rappel par défaut ; `[]` : aucun rappel.
    #[serde(default, deserialize_with = "double_option")]
    pub reminders: Option<Option<serde_json::Value>>,
}

pub(crate) async fn update_task(
    State(state): State<AppState>,
    user: AuthUser,
    Path(task_id): Path<Uuid>,
    Json(req): Json<UpdateTaskReq>,
) -> ApiResult<Json<TaskWithEnrichment>> {
    let pool = &state.pool;
    let ctx = crate::access::task_ctx_for(pool, &user, task_id).await?;
    crate::access::require_perm(pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    let old = fetch_task(pool, task_id).await?;

    let title = req.title.as_deref().map(|t| check_name(t, 255)).transpose()?;
    let priority = req.priority.map(check_priority).transpose()?;
    if req.is_completed.is_some() && old.is_per_person && req.is_per_person != Some(false) {
        return Err(ApiError::bad_request("use_toggle_validation"));
    }
    if let Some(Some(r)) = &req.repeat {
        if !crate::recurrence::is_valid(r) {
            return Err(ApiError::bad_request("invalid_repeat"));
        }
    }

    let reminders = req.reminders.clone().flatten().as_ref().map(crate::reminders::validate).transpose()?;

    if crate::github_sync::issue_of(pool, task_id).await?.is_some() {
        let filled = |d: &Option<String>| d.clone().filter(|s| !s.is_empty());
        let text = req.description.as_ref().is_some_and(|d| filled(d) != filled(&old.description));
        if text || req.is_per_person == Some(true) || matches!(req.repeat, Some(Some(_))) {
            return Err(ApiError::bad_request("github_read_only"));
        }
        if let Some(done) = req.is_completed.filter(|d| *d != old.is_completed) {
            crate::github_sync::push_state(&state, user.id, task_id, done).await?;
        }
        if let Some(title) = title.as_ref().filter(|t| **t != old.title) {
            crate::github_sync::push_title(&state, user.id, task_id, title).await?;
        }
    }

    let task: Task = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE tasks SET
            title = COALESCE($1, title),
            description = CASE WHEN $2 THEN $3 ELSE description END,
            start_date = CASE WHEN $4 THEN $5 ELSE start_date END,
            due_date = CASE WHEN $6 THEN $7 ELSE due_date END,
            is_per_person = COALESCE($8, is_per_person),
            priority = COALESCE($9, priority),
            require_all_validations = COALESCE($10, require_all_validations),
            is_completed = COALESCE($11, is_completed),
            event_id = CASE WHEN $13 THEN (SELECT id FROM workspace_events WHERE id = $14 AND workspace_id = $17) ELSE event_id END,
            event_start = CASE WHEN $15 THEN $16 WHEN $13 AND $14 IS NULL THEN NULL ELSE event_start END,
            repeat = CASE WHEN $18 THEN $19 ELSE repeat END,
            reminders = CASE WHEN $20 THEN $21 ELSE reminders END,
            updated_at = NOW()
         WHERE id = $12 RETURNING {TASK_COLUMNS}"
    )))
    .bind(title)
    .bind(req.description.is_some())
    .bind(req.description.clone().flatten())
    .bind(req.start_date.is_some())
    .bind(req.start_date.flatten())
    .bind(req.due_date.is_some())
    .bind(req.due_date.flatten())
    .bind(req.is_per_person)
    .bind(priority)
    .bind(req.require_all_validations)
    .bind(req.is_completed)
    .bind(task_id)
    .bind(req.event_id.is_some())
    .bind(req.event_id.flatten())
    .bind(req.event_start.is_some())
    .bind(req.event_start.flatten())
    .bind(ctx.workspace_id)
    .bind(req.repeat.is_some())
    .bind(req.repeat.clone().flatten())
    .bind(req.reminders.is_some())
    .bind(&reminders)
    .fetch_one(pool)
    .await?;

    // Plus « par personne » : les validations individuelles n'ont plus de sens, l'état commun reste.
    // Rouverte pour l'équipe : les « validée pour moi » d'une parente tombent aussi.
    if !task.is_per_person && (old.is_per_person || (old.is_completed && !task.is_completed)) {
        sqlx::query("DELETE FROM task_validations WHERE task_id = $1").bind(task_id).execute(pool).await?;
    }
    if old.repeat != task.repeat {
        log_activity(pool, task_id, user.id, "update_repeat",
            Some(serde_json::json!({ "repeat": old.repeat })), Some(serde_json::json!({ "repeat": task.repeat }))).await;
    }
    if old.title != task.title {
        log_activity(pool, task_id, user.id, "update_title",
            Some(serde_json::json!({ "title": old.title })), Some(serde_json::json!({ "title": task.title }))).await;
    }
    if old.description != task.description {
        log_activity(pool, task_id, user.id, "update_description",
            Some(serde_json::json!({ "description": old.description })),
            Some(serde_json::json!({ "description": task.description }))).await;
    }
    if old.priority != task.priority {
        log_activity(pool, task_id, user.id, "update_priority",
            Some(serde_json::json!({ "priority": old.priority })), Some(serde_json::json!({ "priority": task.priority }))).await;
    }
    if old.due_date != task.due_date {
        log_activity(pool, task_id, user.id, "update_due_date",
            Some(serde_json::json!({ "due_date": old.due_date })), Some(serde_json::json!({ "due_date": task.due_date }))).await;
    }
    if old.is_completed != task.is_completed {
        log_activity(pool, task_id, user.id, "toggle_validation",
            Some(serde_json::json!({ "is_completed": old.is_completed })),
            Some(serde_json::json!({ "is_completed": task.is_completed }))).await;
        apply_completion_automation(pool, ctx.board_id, &task).await?;
        if task.is_completed {
            task_completed(&state, task_id, user.id).await;
        }
    }

    let t = load_task_enriched(pool, task_id).await?;
    state.emit(ctx.workspace_id, serde_json::json!({ "type": "TASK_UPDATED", "task": &t })).await;
    Ok(Json(t))
}

async fn delete_task(
    State(state): State<AppState>,
    user: AuthUser,
    Path(task_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let ctx = crate::access::task_ctx_for(&state.pool, &user, task_id).await?;
    crate::access::require_perm(&state.pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    crate::trash::trash_task(&state, task_id, Some(user.id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Supprime une tâche (corbeille de l'espace) sans contrôle d'accès : l'appelant l'a fait.
pub async fn remove_task(state: &AppState, task_id: Uuid) -> ApiResult<()> {
    crate::trash::trash_task(state, task_id, None).await
}

#[derive(Deserialize)]
pub struct MoveTaskReq {
    pub column_id: Uuid,
    pub position: f64,
}

pub(crate) async fn move_task(
    State(state): State<AppState>,
    user: AuthUser,
    Path(task_id): Path<Uuid>,
    Json(req): Json<MoveTaskReq>,
) -> ApiResult<Json<TaskWithEnrichment>> {
    let pool = &state.pool;
    let ctx = crate::access::task_ctx_for(pool, &user, task_id).await?;
    crate::access::require_perm(pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    let dest = crate::access::column_ctx_for(pool, &user, req.column_id).await?;
    if dest.workspace_id != ctx.workspace_id {
        return Err(ApiError::bad_request("invalid_column"));
    }
    if !req.position.is_finite() {
        return Err(ApiError::bad_request("invalid_position"));
    }
    let old = fetch_task(pool, task_id).await?;
    if dest.board_id != ctx.board_id && crate::github_sync::has_issue_below(pool, task_id).await? {
        return Err(ApiError::bad_request("github_linked"));
    }
    if crate::github_sync::issue_of(pool, task_id).await?.is_some() {
        let auto = board_automations(pool, dest.board_id).await?;
        let done = auto.done_column().filter(|_| auto.auto_validate_on_move && old.column_id != req.column_id);
        if done == Some(req.column_id) && !old.is_completed {
            crate::github_sync::push_state(&state, user.id, task_id, true).await?;
        } else if done == Some(old.column_id) && old.is_completed {
            crate::github_sync::push_state(&state, user.id, task_id, false).await?;
        }
    }

    // Les sous-tâches suivent leur parente, sauf les issues, qui ont leur propre carte.
    sqlx::query(
        "WITH RECURSIVE sub AS (SELECT id FROM tasks WHERE id = $3 UNION ALL SELECT t.id FROM tasks t JOIN sub ON t.parent_id = sub.id
                                WHERE NOT EXISTS (SELECT 1 FROM github_issues g WHERE g.task_id = t.id))
         UPDATE tasks SET column_id = $1, position = CASE WHEN id = $3 THEN $2 ELSE position END, updated_at = NOW()
         WHERE id IN (SELECT id FROM sub)",
    )
    .bind(req.column_id)
    .bind(req.position)
    .bind(task_id)
    .execute(pool)
    .await?;
    // Vers un tableau personnel : la tâche et ses sous-tâches le deviennent aussi.
    sqlx::query(
        "WITH RECURSIVE sub AS (SELECT id FROM tasks WHERE id = $1 UNION ALL SELECT t.id FROM tasks t JOIN sub ON t.parent_id = sub.id)
         UPDATE tasks SET private_to = b.private_to FROM boards b WHERE b.id = $2 AND b.private_to IS NOT NULL AND tasks.id IN (SELECT id FROM sub)",
    )
    .bind(task_id)
    .bind(dest.board_id)
    .execute(pool)
    .await?;

    // Vers un autre tableau : les étiquettes suivent (même nom dans le tableau d'arrivée,
    // créée au besoin) et la colonne d'origine mémorisée n'a plus de sens.
    let other_board = dest.board_id != ctx.board_id;
    let mut moved_subtasks: Vec<Uuid> = Vec::new();
    if other_board {
        let mut tx = pool.begin().await?;
        let subtree = "WITH RECURSIVE sub AS (SELECT id FROM tasks WHERE id = $1 UNION ALL SELECT t.id FROM tasks t JOIN sub ON t.parent_id = sub.id)";
        let new_labels: Vec<Label> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "{subtree} INSERT INTO labels (board_id, name, color)
             SELECT DISTINCT ON (lower(ol.name)) $2, ol.name, ol.color FROM task_labels tl JOIN labels ol ON ol.id = tl.label_id
             WHERE tl.task_id IN (SELECT id FROM sub) AND ol.board_id <> $2
               AND NOT EXISTS (SELECT 1 FROM labels nl WHERE nl.board_id = $2 AND lower(nl.name) = lower(ol.name))
             RETURNING id, board_id, name, color, created_at"
        )))
        .bind(task_id)
        .bind(dest.board_id)
        .fetch_all(&mut *tx)
        .await?;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "{subtree} INSERT INTO task_labels (task_id, label_id)
             SELECT tl.task_id, nl.id FROM task_labels tl JOIN labels ol ON ol.id = tl.label_id
             JOIN labels nl ON nl.board_id = $2 AND lower(nl.name) = lower(ol.name)
             WHERE tl.task_id IN (SELECT id FROM sub) AND ol.board_id <> $2
             ON CONFLICT DO NOTHING"
        )))
        .bind(task_id)
        .bind(dest.board_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "{subtree} DELETE FROM task_labels tl USING labels l
             WHERE l.id = tl.label_id AND l.board_id <> $2 AND tl.task_id IN (SELECT id FROM sub)"
        )))
        .bind(task_id)
        .bind(dest.board_id)
        .execute(&mut *tx)
        .await?;
        moved_subtasks = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "{subtree} UPDATE tasks SET previous_column_id = NULL, parent_id = CASE WHEN id = $1 THEN NULL ELSE parent_id END
             WHERE id IN (SELECT id FROM sub) RETURNING id"
        )))
        .bind(task_id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        moved_subtasks.retain(|id| *id != task_id);
        for label in &new_labels {
            state.emit(ctx.workspace_id, serde_json::json!({ "type": "LABEL_CREATED", "label": label })).await;
        }
    }

    if old.column_id != req.column_id {
        log_activity(pool, task_id, user.id, "move_column",
            Some(serde_json::json!({ "column_id": old.column_id })), Some(serde_json::json!({ "column_id": req.column_id }))).await;

        // Validation automatique à l'entrée / la sortie de la colonne « terminé ».
        let auto = board_automations(pool, dest.board_id).await?;
        if auto.auto_validate_on_move {
            if let Some(done) = auto.done_column() {
                if req.column_id == done && !old.is_completed {
                    sqlx::query("UPDATE tasks SET is_completed = true, previous_column_id = $2 WHERE id = $1")
                        .bind(task_id)
                        .bind(old.column_id)
                        .execute(pool)
                        .await?;
                    task_completed(&state, task_id, user.id).await;
                } else if old.column_id == done && req.column_id != done && old.is_completed {
                    sqlx::query("UPDATE tasks SET is_completed = false, previous_column_id = NULL WHERE id = $1")
                        .bind(task_id)
                        .execute(pool)
                        .await?;
                    sqlx::query("DELETE FROM task_validations WHERE task_id = $1").bind(task_id).execute(pool).await?;
                }
            }
        }
    }

    let t = load_task_enriched(pool, task_id).await?;
    state.emit(ctx.workspace_id, serde_json::json!({ "type": "TASK_MOVED", "task": &t, "from_column_id": old.column_id })).await;
    for sub in moved_subtasks {
        emit_task(&state, ctx.workspace_id, "TASK_MOVED", sub).await;
    }
    Ok(Json(t))
}

/// 204, ou la raison pour laquelle GitHub n'a pas suivi : le changement, lui, est fait.
async fn followed_by_github(state: &AppState, user: &AuthUser, task: Uuid, change: crate::github_sync::Change) -> Response {
    match crate::github_sync::push_change(state, user.id, task, change).await {
        None => StatusCode::NO_CONTENT.into_response(),
        Some(code) => Json(serde_json::json!({ "github_error": code })).into_response(),
    }
}

/// Historique et notification d'une nouvelle personne assignée.
pub(crate) async fn assigned(state: &AppState, ws: Uuid, board_id: Uuid, task_id: Uuid, who: Uuid, actor: Option<Uuid>, login: Option<&str>) -> ApiResult<()> {
    if let Some(a) = actor {
        log_activity(&state.pool, task_id, a, "add_assignee", None, Some(serde_json::json!({ "user_id": who }))).await;
    }
    let title: String = sqlx::query_scalar("SELECT title FROM tasks WHERE id = $1").bind(task_id).fetch_one(&state.pool).await?;
    crate::notifications::notify(&state.pool, &state.hub, ws, who, actor, "assigned", &format!("task:{task_id}"), signed_by(serde_json::json!({ "title": title, "board_id": board_id }), actor, login)).await;
    Ok(())
}

async fn add_task_label(
    State(state): State<AppState>,
    user: AuthUser,
    Path((task_id, label_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Response> {
    let ctx = crate::access::task_ctx_for(&state.pool, &user, task_id).await?;
    crate::access::require_perm(&state.pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    let (_, label_board) = crate::access::label_ctx_for(&state.pool, &user, label_id).await?;
    if label_board != ctx.board_id {
        return Err(ApiError::bad_request("label_not_in_board"));
    }
    sqlx::query("INSERT INTO task_labels (task_id, label_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(task_id)
        .bind(label_id)
        .execute(&state.pool)
        .await?;
    log_activity(&state.pool, task_id, user.id, "add_label", None, Some(serde_json::json!({ "label_id": label_id }))).await;
    emit_task(&state, ctx.workspace_id, "TASK_UPDATED", task_id).await;
    Ok(followed_by_github(&state, &user, task_id, crate::github_sync::Change::Label(label_id)).await)
}

async fn remove_task_label(
    State(state): State<AppState>,
    user: AuthUser,
    Path((task_id, label_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Response> {
    let ctx = crate::access::task_ctx_for(&state.pool, &user, task_id).await?;
    crate::access::require_perm(&state.pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    sqlx::query("DELETE FROM task_labels WHERE task_id = $1 AND label_id = $2")
        .bind(task_id)
        .bind(label_id)
        .execute(&state.pool)
        .await?;
    log_activity(&state.pool, task_id, user.id, "remove_label", Some(serde_json::json!({ "label_id": label_id })), None).await;
    emit_task(&state, ctx.workspace_id, "TASK_UPDATED", task_id).await;
    Ok(followed_by_github(&state, &user, task_id, crate::github_sync::Change::Label(label_id)).await)
}

async fn add_task_assignee(
    State(state): State<AppState>,
    user: AuthUser,
    Path((task_id, target_user_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Response> {
    let ctx = crate::access::task_ctx_for(&state.pool, &user, task_id).await?;
    crate::access::require_perm(&state.pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    let target = target_user_id.to_string();
    if !is_member(&state.pool, ctx.workspace_id, &target).await? {
        return Err(ApiError::bad_request("not_a_member"));
    }
    // Tâche personnelle : personne d'autre que son propriétaire.
    let owner: Option<Uuid> = sqlx::query_scalar("SELECT private_to FROM tasks WHERE id = $1").bind(task_id).fetch_one(&state.pool).await?;
    if owner.is_some_and(|o| o != target_user_id) {
        return Err(ApiError::bad_request("personal_item"));
    }
    // Assignation individuelle : elle tient même si la personne quitte un groupe relié.
    sqlx::query("UPDATE task_assignees SET via_group = FALSE WHERE task_id = $1 AND user_id = $2").bind(task_id).bind(&target).execute(&state.pool).await?;
    let n = sqlx::query("INSERT INTO task_assignees (task_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(task_id)
        .bind(&target)
        .execute(&state.pool)
        .await?
        .rows_affected();
    if n > 0 {
        assigned(&state, ctx.workspace_id, ctx.board_id, task_id, target_user_id, Some(user.id), None).await?;
    }
    emit_task(&state, ctx.workspace_id, "TASK_UPDATED", task_id).await;
    Ok(followed_by_github(&state, &user, task_id, crate::github_sync::Change::Assignee(target_user_id)).await)
}

async fn remove_task_assignee(
    State(state): State<AppState>,
    user: AuthUser,
    Path((task_id, target_user_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Response> {
    let ctx = crate::access::task_ctx_for(&state.pool, &user, task_id).await?;
    crate::access::require_perm(&state.pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    let target = target_user_id.to_string();
    sqlx::query("DELETE FROM task_assignees WHERE task_id = $1 AND user_id = $2")
        .bind(task_id)
        .bind(&target)
        .execute(&state.pool)
        .await?;
    log_activity(&state.pool, task_id, user.id, "remove_assignee", Some(serde_json::json!({ "user_id": target })), None).await;
    emit_task(&state, ctx.workspace_id, "TASK_UPDATED", task_id).await;
    Ok(followed_by_github(&state, &user, task_id, crate::github_sync::Change::Assignee(target_user_id)).await)
}

#[derive(Deserialize)]
pub struct CreateSubtaskReq {
    pub title: String,
}

async fn create_subtask(
    State(state): State<AppState>,
    user: AuthUser,
    Path(parent_id): Path<Uuid>,
    Json(req): Json<CreateSubtaskReq>,
) -> ApiResult<Json<TaskWithEnrichment>> {
    let pool = &state.pool;
    let ctx = crate::access::task_ctx_for(pool, &user, parent_id).await?;
    crate::access::require_perm(pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    let title = check_name(&req.title, 255)?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO tasks (column_id, parent_id, title, position, priority, private_to)
         VALUES ($1, $2, $3, (SELECT COALESCE(MAX(position), 0) + 65536 FROM tasks WHERE parent_id = $2), 0,
                 (SELECT private_to FROM tasks WHERE id = $2))
         RETURNING id",
    )
    .bind(ctx.column_id)
    .bind(parent_id)
    .bind(title)
    .fetch_one(pool)
    .await?;
    let t = load_task_enriched(pool, id).await?;
    state.emit(ctx.workspace_id, serde_json::json!({ "type": "TASK_CREATED", "task": &t })).await;
    // Du travail en plus : plus personne n'a fini sa part de la parente.
    clear_parent_validation(&state, ctx.workspace_id, &t.task, None).await?;
    Ok(Json(t))
}

#[derive(Deserialize)]
pub struct ParentReq {
    pub parent_id: Option<Uuid>,
}

async fn set_task_parent(State(state): State<AppState>, user: AuthUser, Path(task_id): Path<Uuid>, Json(req): Json<ParentReq>) -> ApiResult<Response> {
    let pool = &state.pool;
    let ctx = crate::access::task_ctx_for(pool, &user, task_id).await?;
    crate::access::require_perm(pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    if let Some(p) = req.parent_id {
        crate::access::task_ctx_for(pool, &user, p).await?;
    }
    set_parent(&state, ctx.workspace_id, ctx.board_id, task_id, req.parent_id, Some(user.id)).await?;
    emit_task(&state, ctx.workspace_id, "TASK_UPDATED", task_id).await;
    Ok(followed_by_github(&state, &user, task_id, crate::github_sync::Change::Parent).await)
}

/// Rattache la tâche à une autre du même tableau, ou la détache. Sans contrôle d'accès : l'appelant l'a fait.
pub(crate) async fn set_parent(state: &AppState, ws: Uuid, board: Uuid, task: Uuid, parent: Option<Uuid>, actor: Option<Uuid>) -> ApiResult<()> {
    let mut tx = state.pool.begin().await?;
    // Deux rattachements croisés formeraient une boucle.
    sqlx::query("SELECT 1 FROM boards WHERE id = $1 FOR UPDATE").bind(board).execute(&mut *tx).await?;
    if let Some(p) = parent {
        let (loops, there, shown): (bool, bool, bool) = sqlx::query_as(
            "WITH RECURSIVE sub AS (SELECT id FROM tasks_all WHERE id = $1 UNION SELECT t.id FROM tasks_all t JOIN sub ON t.parent_id = sub.id)
             SELECT EXISTS(SELECT 1 FROM sub WHERE id = $2),
                    EXISTS(SELECT 1 FROM tasks p JOIN board_columns c ON c.id = p.column_id WHERE p.id = $2 AND c.board_id = $3),
                    EXISTS(SELECT 1 FROM tasks p JOIN tasks_all t ON t.id = $1 WHERE p.id = $2 AND (p.private_to IS NULL OR p.private_to = t.private_to))",
        )
        .bind(task)
        .bind(p)
        .bind(board)
        .fetch_one(&mut *tx)
        .await?;
        if loops || !there {
            return Err(ApiError::bad_request("invalid_parent"));
        }
        if !shown {
            return Err(ApiError::bad_request("personal_parent"));
        }
    }
    let old: Option<Option<String>> = sqlx::query_scalar(
        "WITH old AS (SELECT parent_id FROM tasks_all WHERE id = $1)
         UPDATE tasks_all SET parent_id = $2, updated_at = NOW() WHERE id = $1 AND parent_id IS DISTINCT FROM $2
         RETURNING (SELECT p.title FROM tasks_all p JOIN old ON p.id = old.parent_id)",
    )
    .bind(task)
    .bind(parent)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some(old) = old else { return Ok(()) };
    let title: Option<String> = sqlx::query_scalar("SELECT title FROM tasks WHERE id = $1").bind(parent).fetch_optional(&state.pool).await?;
    if let Some(a) = actor {
        log_activity(&state.pool, task, a, "set_parent", Some(serde_json::json!({ "title": old })), Some(serde_json::json!({ "title": title }))).await;
    }
    let done: bool = sqlx::query_scalar("SELECT is_completed FROM tasks_all WHERE id = $1").bind(task).fetch_one(&state.pool).await?;
    if parent.is_some() && !done {
        clear_parent_validation(state, ws, &fetch_task(&state.pool, task).await?, None).await?;
    }
    Ok(())
}

async fn toggle_task_validation(
    State(state): State<AppState>,
    user: AuthUser,
    Path(task_id): Path<Uuid>,
) -> ApiResult<Json<TaskWithEnrichment>> {
    let pool = &state.pool;
    let ctx = crate::access::task_ctx_for(pool, &user, task_id).await?;
    crate::access::require_perm(pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::VALIDATE).await?;
    let mut task = fetch_task(pool, task_id).await?;
    let was_completed = task.is_completed;

    let me = user.id.to_string();
    if task.is_per_person {
        // Déjà « fait » : on retire ; « je ne ferai pas » ou rien : on passe à « fait ».
        let removed = sqlx::query("DELETE FROM task_validations WHERE task_id = $1 AND user_id = $2 AND NOT wont_do")
            .bind(task_id)
            .bind(&me)
            .execute(pool)
            .await?
            .rows_affected();
        if removed == 0 {
            set_person_state(pool, task_id, &me, false).await?;
        } else {
            clear_parent_validation(&state, ctx.workspace_id, &task, Some(&me)).await?;
        }
        task.is_completed = per_person_completed(pool, &task).await?;
    } else {
        // Déjà validée pour moi : on retire ma validation ; sinon on termine (ou on valide pour moi).
        let mine: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM task_validations WHERE task_id = $1 AND user_id = $2)")
            .bind(task_id).bind(&me).fetch_one(pool).await?;
        if let SharedToggle::Everyone(done) = toggle_shared(pool, &task, &me, !task.is_completed && !mine).await? {
            task.is_completed = done;
        }
    }
    if task.is_completed != was_completed {
        crate::github_sync::push_state(&state, user.id, task_id, task.is_completed).await?;
    }
    sqlx::query("UPDATE tasks SET is_completed = $1, updated_at = NOW() WHERE id = $2")
        .bind(task.is_completed)
        .bind(task_id)
        .execute(pool)
        .await?;

    if task.is_completed != was_completed {
        log_activity(pool, task_id, user.id, "toggle_validation",
            Some(serde_json::json!({ "is_completed": was_completed })),
            Some(serde_json::json!({ "is_completed": task.is_completed }))).await;
        apply_completion_automation(pool, ctx.board_id, &task).await?;
        if task.is_completed {
            task_completed(&state, task_id, user.id).await;
        }
    }

    let t = load_task_enriched(pool, task_id).await?;
    state.emit(ctx.workspace_id, serde_json::json!({ "type": "TASK_UPDATED", "task": &t })).await;
    Ok(Json(t))
}

/// Pose mon état sur une tâche par personne : fait (`wont_do = false`) ou « je ne ferai pas ».
async fn set_person_state(pool: &PgPool, task_id: Uuid, user_id: &str, wont_do: bool) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO task_validations (task_id, user_id, wont_do) VALUES ($1, $2, $3)
         ON CONFLICT (task_id, user_id) DO UPDATE SET wont_do = EXCLUDED.wont_do")
        .bind(task_id).bind(user_id).bind(wont_do).execute(pool).await?;
    Ok(())
}

/// Une tâche par personne est terminée quand chaque assigné a fait ou refusé (« je ne ferai pas »)
/// et qu'au moins une personne a fait ; sans « tout le monde », une seule validation suffit.
/// Si tout le monde refuse, elle n'est pas terminée.
async fn per_person_completed(pool: &PgPool, task: &Task) -> ApiResult<bool> {
    // Membres qui ne participent pas aux validations collectives : leur validation n'est
    // pas attendue (la tâche reste ouverte pour eux seuls, voir doneFor côté client).
    let assignees: Vec<String> = sqlx::query_scalar(
        "SELECT a.user_id FROM task_assignees a
         JOIN tasks t ON t.id = a.task_id JOIN board_columns c ON c.id = t.column_id JOIN boards b ON b.id = c.board_id
         LEFT JOIN workspace_members m ON m.workspace_id = b.workspace_id AND m.user_id = a.user_id
         WHERE a.task_id = $1 AND COALESCE(m.group_tasks, TRUE)")
        .bind(task.id).fetch_all(pool).await?;
    let states: Vec<(String, bool)> = sqlx::query_as("SELECT user_id, wont_do FROM task_validations WHERE task_id = $1")
        .bind(task.id).fetch_all(pool).await?;
    Ok(per_person_done(task.require_all_validations, &assignees, &states))
}

/// `states` : (personne, « je ne ferai pas »). Voir `per_person_completed`.
fn per_person_done(require_all: bool, assignees: &[String], states: &[(String, bool)]) -> bool {
    let any_done = states.iter().any(|(_, w)| !w);
    if require_all && !assignees.is_empty() {
        any_done && assignees.iter().all(|a| states.iter().any(|(u, _)| u == a))
    } else {
        any_done
    }
}

#[cfg(test)]
mod shared_parent_tests {
    use super::*;

    struct Db { pool: PgPool, a: Uuid, b: Uuid, parent: Uuid }

    impl Db {
        /// Parente normale et une sous-tâche « par personne » assignée à A et B.
        async fn new(pool: PgPool) -> (Db, Uuid) {
            let mut ids = Vec::new();
            for n in ["a", "b"] {
                ids.push(sqlx::query_scalar::<_, Uuid>("INSERT INTO users (email, name) VALUES ($1 || '@x.io', $1) RETURNING id").bind(n).fetch_one(&pool).await.unwrap());
            }
            let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('W') RETURNING id").fetch_one(&pool).await.unwrap();
            let board: Uuid = sqlx::query_scalar("INSERT INTO boards (workspace_id, name) VALUES ($1, 'B') RETURNING id").bind(ws).fetch_one(&pool).await.unwrap();
            let col: Uuid = sqlx::query_scalar("INSERT INTO board_columns (board_id, name, position) VALUES ($1, 'C', 1) RETURNING id").bind(board).fetch_one(&pool).await.unwrap();
            let parent: Uuid = sqlx::query_scalar("INSERT INTO tasks (column_id, title, position) VALUES ($1, 'P', 1) RETURNING id").bind(col).fetch_one(&pool).await.unwrap();
            let db = Db { pool, a: ids[0], b: ids[1], parent };
            let sub = db.sub(col, true).await;
            for u in &ids {
                sqlx::query("INSERT INTO task_assignees (task_id, user_id) VALUES ($1, $2)").bind(sub).bind(u.to_string()).execute(&db.pool).await.unwrap();
            }
            (db, sub)
        }
        async fn sub(&self, col: Uuid, per_person: bool) -> Uuid {
            sqlx::query_scalar("INSERT INTO tasks (column_id, parent_id, title, position, is_per_person) VALUES ($1, $2, 'S', 1, $3) RETURNING id")
                .bind(col).bind(self.parent).bind(per_person).fetch_one(&self.pool).await.unwrap()
        }
        async fn toggle(&self, who: Uuid, done: bool) -> ApiResult<SharedToggle> {
            let t = fetch_task(&self.pool, self.parent).await?;
            toggle_shared(&self.pool, &t, &who.to_string(), done).await
        }
        async fn mine(&self) -> i64 {
            sqlx::query_scalar("SELECT count(*) FROM task_validations WHERE task_id = $1").bind(self.parent).fetch_one(&self.pool).await.unwrap()
        }
    }

    #[sqlx::test]
    async fn parent_is_validated_for_me_once_my_parts_are_done(pool: PgPool) {
        let (db, sub) = Db::new(pool).await;
        // Ma part n'est pas faite : refusé.
        assert!(matches!(db.toggle(db.a, true).await, Err(ApiError::Conflict(_))));
        set_person_state(&db.pool, sub, &db.a.to_string(), false).await.unwrap();
        assert_eq!(db.toggle(db.a, true).await.unwrap(), SharedToggle::Mine);
        assert_eq!(db.mine().await, 1);
        // B n'a rien fait : toujours refusé pour B.
        assert!(matches!(db.toggle(db.b, true).await, Err(ApiError::Conflict(_))));
        // Je peux retirer ma validation sans toucher à l'état commun.
        assert_eq!(db.toggle(db.a, false).await.unwrap(), SharedToggle::Mine);
        assert_eq!(db.mine().await, 0);
        // Toutes les sous-tâches terminées : la parente se termine pour tout le monde.
        sqlx::query("UPDATE tasks SET is_completed = true WHERE id = $1").bind(sub).execute(&db.pool).await.unwrap();
        assert_eq!(db.toggle(db.b, true).await.unwrap(), SharedToggle::Everyone(true));
    }

    #[sqlx::test]
    async fn an_open_shared_subtask_still_blocks_the_parent(pool: PgPool) {
        let (db, sub) = Db::new(pool).await;
        set_person_state(&db.pool, sub, &db.a.to_string(), false).await.unwrap();
        let col = fetch_task(&db.pool, sub).await.unwrap().column_id;
        db.sub(col, false).await;
        assert!(matches!(db.toggle(db.a, true).await, Err(ApiError::Conflict(_))));
        assert_eq!(db.mine().await, 0);
    }
}

#[cfg(test)]
mod wont_do_tests {
    use super::per_person_done;

    fn s(v: &[(&str, bool)]) -> Vec<(String, bool)> { v.iter().map(|(u, w)| (u.to_string(), *w)).collect() }
    fn a(v: &[&str]) -> Vec<String> { v.iter().map(|u| u.to_string()).collect() }

    #[test]
    fn everyone_resolved_with_one_done_completes() {
        assert!(per_person_done(true, &a(&["a", "b"]), &s(&[("a", false), ("b", true)])));
    }

    #[test]
    fn all_wont_do_is_not_done() {
        assert!(!per_person_done(true, &a(&["a", "b"]), &s(&[("a", true), ("b", true)])));
        assert!(!per_person_done(false, &a(&["a"]), &s(&[("a", true)])));
    }

    #[test]
    fn pending_assignee_keeps_it_open() {
        assert!(!per_person_done(true, &a(&["a", "b"]), &s(&[("a", false)])));
        assert!(per_person_done(false, &a(&["a", "b"]), &s(&[("a", false)])));
    }
}

async fn toggle_task_wont_do(
    State(state): State<AppState>,
    user: AuthUser,
    Path(task_id): Path<Uuid>,
) -> ApiResult<Json<TaskWithEnrichment>> {
    let pool = &state.pool;
    let ctx = crate::access::task_ctx_for(pool, &user, task_id).await?;
    crate::access::require_perm(pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::VALIDATE).await?;
    let mut task = fetch_task(pool, task_id).await?;
    if !task.is_per_person {
        return Err(ApiError::bad_request("wont_do_requires_per_person"));
    }
    let was_completed = task.is_completed;
    let me = user.id.to_string();
    let removed = sqlx::query("DELETE FROM task_validations WHERE task_id = $1 AND user_id = $2 AND wont_do")
        .bind(task_id).bind(&me).execute(pool).await?.rows_affected();
    if removed == 0 {
        set_person_state(pool, task_id, &me, true).await?;
    }
    task.is_completed = per_person_completed(pool, &task).await?;
    if task.is_completed != was_completed {
        sqlx::query("UPDATE tasks SET is_completed = $1, updated_at = NOW() WHERE id = $2")
            .bind(task.is_completed).bind(task_id).execute(pool).await?;
        log_activity(pool, task_id, user.id, "toggle_validation",
            Some(serde_json::json!({ "is_completed": was_completed })),
            Some(serde_json::json!({ "is_completed": task.is_completed }))).await;
        apply_completion_automation(pool, ctx.board_id, &task).await?;
        if task.is_completed {
            task_completed(&state, task_id, user.id).await;
        }
    }
    let t = load_task_enriched(pool, task_id).await?;
    state.emit(ctx.workspace_id, serde_json::json!({ "type": "TASK_UPDATED", "task": &t })).await;
    Ok(Json(t))
}

// ---------------------------------------------------------------------------
// Pièces jointes & activité
// ---------------------------------------------------------------------------

async fn get_task_attachments(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(task_id): Path<Uuid>,
) -> ApiResult<Json<Vec<TaskAttachment>>> {
    let ctx = crate::access::task_ctx_for(&pool, &user, task_id).await?;
    crate::access::require_perm(&pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::READ).await?;
    Ok(Json(
        sqlx::query_as(
            "SELECT id, task_id, uploaded_by, filename, file_path, mime_type, size_bytes, created_at
             FROM task_attachments WHERE task_id = $1 ORDER BY created_at DESC",
        )
        .bind(task_id)
        .fetch_all(&pool)
        .await?,
    ))
}

async fn upload_attachment(
    State(state): State<AppState>,
    user: AuthUser,
    Path(task_id): Path<Uuid>,
    mut multipart: Multipart,
) -> ApiResult<Json<TaskAttachment>> {
    let pool = &state.pool;
    let ctx = crate::access::task_ctx_for(pool, &user, task_id).await?;
    crate::access::require_perm(pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;

    while let Some(field) = multipart.next_field().await.map_err(|e| ApiError::BadRequest(e.to_string()))? {
        if field.name() != Some("file") {
            continue;
        }
        let saved = crate::upload::save_field(field).await?;
        crate::file_access::register(pool, saved.name(), user.id, "task", crate::file_access::Binding { workspace_id: Some(ctx.workspace_id), page_id: None, task_id: Some(task_id) }).await?;
        let att: TaskAttachment = sqlx::query_as(
            "INSERT INTO task_attachments (task_id, uploaded_by, filename, file_path, mime_type, size_bytes)
             VALUES ($1, $2, $3, $4, $5, $6)
             RETURNING id, task_id, uploaded_by, filename, file_path, mime_type, size_bytes, created_at",
        )
        .bind(task_id)
        .bind(user.id)
        .bind(&saved.original_name)
        .bind(&saved.path)
        .bind(&saved.mime)
        .bind(saved.size as i64)
        .fetch_one(pool)
        .await?;
        log_activity(pool, task_id, user.id, "upload_attachment", None, Some(serde_json::json!({ "filename": att.filename }))).await;
        state
            .emit(ctx.workspace_id, serde_json::json!({ "type": "TASK_ATTACHMENTS_UPDATED", "task_id": task_id }))
            .await;
        return Ok(Json(att));
    }
    Err(ApiError::bad_request("no_file"))
}

async fn delete_attachment(
    State(state): State<AppState>,
    user: AuthUser,
    Path((task_id, attachment_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let ctx = crate::access::task_ctx_for(&state.pool, &user, task_id).await?;
    crate::access::require_perm(&state.pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    let path: String = sqlx::query_scalar("DELETE FROM task_attachments WHERE id = $1 AND task_id = $2 RETURNING file_path")
        .bind(attachment_id)
        .bind(task_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(ApiError::NotFound)?;
    crate::upload::remove_upload(&path).await;
    state
        .emit(ctx.workspace_id, serde_json::json!({ "type": "TASK_ATTACHMENTS_UPDATED", "task_id": task_id }))
        .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_task_activities(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(task_id): Path<Uuid>,
) -> ApiResult<Json<Vec<TaskActivity>>> {
    let ctx = crate::access::task_ctx_for(&pool, &user, task_id).await?;
    crate::access::require_perm(&pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::READ).await?;
    Ok(Json(
        sqlx::query_as(
            "SELECT id, task_id, user_id, activity_type, old_value, new_value, created_at, via
             FROM task_activities WHERE task_id = $1 ORDER BY created_at DESC LIMIT 200",
        )
        .bind(task_id)
        .fetch_all(&pool)
        .await?,
    ))
}

async fn restore_task_activity(
    State(state): State<AppState>,
    user: AuthUser,
    Path((task_id, activity_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<TaskWithEnrichment>> {
    let pool = &state.pool;
    let ctx = crate::access::task_ctx_for(pool, &user, task_id).await?;
    crate::access::require_perm(pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::EDIT).await?;
    let activity: TaskActivity = sqlx::query_as(
        "SELECT id, task_id, user_id, activity_type, old_value, new_value, created_at, via
         FROM task_activities WHERE id = $1 AND task_id = $2",
    )
    .bind(activity_id)
    .bind(task_id)
    .fetch_optional(pool)
    .await?
    .ok_or(ApiError::NotFound)?;

    let old = activity.old_value.unwrap_or_default();
    if crate::github_sync::issue_of(pool, task_id).await?.is_some() {
        match old["title"].as_str().filter(|_| activity.activity_type == "update_title") {
            Some(title) => crate::github_sync::push_title(&state, user.id, task_id, title).await?,
            None => return Err(ApiError::bad_request("github_read_only")),
        }
    }
    let current = fetch_task(pool, task_id).await?;
    match activity.activity_type.as_str() {
        "update_title" => {
            if let Some(title) = old.get("title").and_then(|t| t.as_str()) {
                sqlx::query("UPDATE tasks SET title = $1, updated_at = NOW() WHERE id = $2")
                    .bind(title)
                    .bind(task_id)
                    .execute(pool)
                    .await?;
                log_activity(pool, task_id, user.id, "update_title",
                    Some(serde_json::json!({ "title": current.title })), Some(serde_json::json!({ "title": title }))).await;
            }
        }
        "update_description" => {
            let desc = old.get("description").and_then(|d| d.as_str());
            sqlx::query("UPDATE tasks SET description = $1, updated_at = NOW() WHERE id = $2")
                .bind(desc)
                .bind(task_id)
                .execute(pool)
                .await?;
            log_activity(pool, task_id, user.id, "update_description",
                Some(serde_json::json!({ "description": current.description })),
                Some(serde_json::json!({ "description": desc }))).await;
        }
        _ => return Err(ApiError::bad_request("not_restorable")),
    }
    let t = load_task_enriched(pool, task_id).await?;
    state.emit(ctx.workspace_id, serde_json::json!({ "type": "TASK_UPDATED", "task": &t })).await;
    Ok(Json(t))
}

// ---------------------------------------------------------------------------
// Commentaires
// ---------------------------------------------------------------------------

#[derive(Serialize, sqlx::FromRow)]
pub struct TaskComment {
    pub id: Uuid,
    pub task_id: Uuid,
    pub user_id: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Commentaire de l'issue : auteur et adresse sur GitHub.
    pub github_login: Option<String>,
    pub github_url: Option<String>,
}

pub(crate) async fn load_comment(pool: &PgPool, id: Uuid) -> ApiResult<Option<TaskComment>> {
    Ok(sqlx::query_as("SELECT id, task_id, user_id, content, created_at, updated_at, github_login, github_url FROM task_comments WHERE id = $1").bind(id).fetch_optional(pool).await?)
}

#[derive(Deserialize)]
pub struct CommentBody {
    /// Identifiant choisi par le client (application hors ligne) : création idempotente.
    pub id: Option<Uuid>,
    pub content: String,
    /// Répondre sur l'issue GitHub ; sinon, le commentaire reste dans Looty.
    #[serde(default)]
    pub github: bool,
}

/// Nettoie le HTML produit par l'éditeur (liste blanche stricte).
pub fn sanitize_rich_text(html: &str) -> String {
    ammonia::Builder::default()
        .add_tags(&["mark", "s", "u"])
        .add_generic_attributes(&["data-type", "data-id", "data-label", "data-page-id", "class"])
        .add_tag_attributes("span", &["latex"])
        .add_tag_attributes("div", &["latex"])
        .url_schemes(["http", "https", "mailto"].into_iter().collect())
        .link_rel(Some("noopener noreferrer nofollow"))
        .clean(html)
        .to_string()
}

fn comment_content(raw: &str) -> ApiResult<String> {
    if raw.len() > 100_000 {
        return Err(ApiError::bad_request("comment_too_long"));
    }
    let clean = sanitize_rich_text(raw);
    let text_len = clean.replace("<p></p>", "").trim().len();
    if text_len == 0 {
        return Err(ApiError::bad_request("empty_comment"));
    }
    Ok(clean)
}

/// Extrait les identifiants des mentions (`<span data-type="mention" data-id="...">`).
pub fn extract_mentions(html: &str) -> Vec<Uuid> {
    let mut out = Vec::new();
    for part in html.split("data-id=\"").skip(1) {
        if let Some(end) = part.find('"') {
            if let Ok(id) = Uuid::parse_str(&part[..end]) {
                if !out.contains(&id) {
                    out.push(id);
                }
            }
        }
    }
    out
}

async fn get_task_comments(
    State(pool): State<PgPool>,
    user: AuthUser,
    Path(task_id): Path<Uuid>,
) -> ApiResult<Json<Vec<TaskComment>>> {
    let ctx = crate::access::task_ctx_for(&pool, &user, task_id).await?;
    crate::access::require_perm(&pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::READ).await?;
    Ok(Json(
        sqlx::query_as(
            "SELECT id, task_id, user_id, content, created_at, updated_at, github_login, github_url FROM task_comments
             WHERE task_id = $1 ORDER BY created_at ASC",
        )
        .bind(task_id)
        .fetch_all(&pool)
        .await?,
    ))
}

async fn add_task_comment(
    State(state): State<AppState>,
    user: AuthUser,
    Path(task_id): Path<Uuid>,
    Json(payload): Json<CommentBody>,
) -> ApiResult<Json<TaskComment>> {
    let pool = &state.pool;
    let ctx = crate::access::task_ctx_for(pool, &user, task_id).await?;
    // Les lecteurs peuvent commenter (comme dans Linear), mais doivent être membres.
    crate::access::require_perm(pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::COMMENT).await?;
    let content = comment_content(&payload.content)?;
    // Rejeu d'un commentaire écrit hors ligne : déjà enregistré ?
    if let Some(id) = payload.id {
        if let Some(c) = load_comment(pool, id).await? {
            return if c.task_id == task_id && c.user_id == user.id.to_string() { Ok(Json(c)) } else { Err(ApiError::Conflict("id_taken".into())) };
        }
    }
    let comment: TaskComment = if payload.github {
        crate::github_sync::reply(&state, user.id, task_id, &content, payload.id).await?
    } else {
        sqlx::query_as(
            "INSERT INTO task_comments (id, task_id, user_id, content) VALUES (COALESCE($4, gen_random_uuid()), $1, $2, $3)
             RETURNING id, task_id, user_id, content, created_at, updated_at, github_login, github_url",
        )
        .bind(task_id)
        .bind(user.id.to_string())
        .bind(&content)
        .bind(payload.id)
        .fetch_one(pool)
        .await?
    };
    tell_comment(&state, ctx.workspace_id, ctx.board_id, &comment, Some(user.id), &extract_mentions(&content)).await?;
    state
        .emit(ctx.workspace_id, serde_json::json!({ "type": "COMMENT_CREATED", "comment": &comment }))
        .await;
    Ok(Json(comment))
}

/// Prévient les personnes mentionnées et les assignés de la tâche.
pub(crate) async fn tell_comment(state: &AppState, ws: Uuid, board_id: Uuid, comment: &TaskComment, actor: Option<Uuid>, mentions: &[Uuid]) -> ApiResult<()> {
    let (pool, task_id) = (&state.pool, comment.task_id);
    let Some((title, owner)) = sqlx::query_as::<_, (String, Option<Uuid>)>("SELECT title, private_to FROM tasks WHERE id = $1").bind(task_id).fetch_optional(pool).await? else { return Ok(()) };
    let target = format!("task:{task_id}");
    let data = signed_by(serde_json::json!({ "title": title, "board_id": board_id, "comment_id": comment.id }), actor, comment.github_login.as_deref());
    // Membres et groupes mentionnés (chaque membre du groupe, une seule fois).
    let mentioned = crate::groups::mentioned_people(pool, ws, mentions).await?;
    // Tâche personnelle : personne d'autre que son propriétaire n'est prévenu.
    let mentioned: Vec<Uuid> = mentioned.into_iter().filter(|m| owner.is_none_or(|o| o == *m)).collect();
    for m in &mentioned {
        crate::notifications::notify(pool, &state.hub, ws, *m, actor, "mention", &target, data.clone()).await;
    }
    let assignees: Vec<String> = sqlx::query_scalar("SELECT user_id FROM task_assignees WHERE task_id = $1")
        .bind(task_id)
        .fetch_all(pool)
        .await?;
    for a in assignees.iter().filter_map(|a| Uuid::parse_str(a).ok()) {
        if !mentioned.contains(&a) {
            crate::notifications::notify(pool, &state.hub, ws, a, actor, "comment", &target, data.clone()).await;
        }
    }
    Ok(())
}

/// Un commentaire de l'issue se modifie sur GitHub, tant que la tâche la suit.
async fn refuse_github_comment(pool: &PgPool, id: Uuid) -> ApiResult<()> {
    let there: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM task_comments c JOIN github_issues i ON i.task_id = c.task_id WHERE c.id = $1 AND c.github_id IS NOT NULL)").bind(id).fetch_one(pool).await?;
    if there { Err(ApiError::bad_request("github_comment_there")) } else { Ok(()) }
}

async fn edit_task_comment(
    State(state): State<AppState>,
    user: AuthUser,
    Path((task_id, comment_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<CommentBody>,
) -> ApiResult<Json<TaskComment>> {
    let ctx = crate::access::task_ctx_for(&state.pool, &user, task_id).await?;
    crate::access::require_perm(&state.pool, &user, ctx.workspace_id, |p| p.boards >= crate::access::level::COMMENT).await?;
    refuse_github_comment(&state.pool, comment_id).await?;
    let content = comment_content(&payload.content)?;
    // Seul l'auteur peut modifier son commentaire.
    let comment: TaskComment = sqlx::query_as(
        "UPDATE task_comments SET content = $1, updated_at = NOW() WHERE id = $2 AND task_id = $3 AND user_id = $4
         RETURNING id, task_id, user_id, content, created_at, updated_at, github_login, github_url",
    )
    .bind(content)
    .bind(comment_id)
    .bind(task_id)
    .bind(user.id.to_string())
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    state
        .emit(ctx.workspace_id, serde_json::json!({ "type": "COMMENT_UPDATED", "comment": &comment }))
        .await;
    Ok(Json(comment))
}

async fn delete_task_comment(
    State(state): State<AppState>,
    user: AuthUser,
    Path((task_id, comment_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let ctx = crate::access::task_ctx_for(&state.pool, &user, task_id).await?;
    let role = require_member(&state.pool, &user, ctx.workspace_id).await?;
    refuse_github_comment(&state.pool, comment_id).await?;
    // L'auteur ou un admin du workspace.
    let n = sqlx::query("DELETE FROM task_comments WHERE id = $1 AND task_id = $2 AND (user_id = $3 OR $4)")
        .bind(comment_id)
        .bind(task_id)
        .bind(user.id.to_string())
        .bind(role.is_admin())
        .execute(&state.pool)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    state
        .emit(
            ctx.workspace_id,
            serde_json::json!({ "type": "COMMENT_DELETED", "comment_id": comment_id, "task_id": task_id }),
        )
        .await;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Synchronisation CalDAV : modifications venant d'un calendrier externe
// ---------------------------------------------------------------------------

/// Changements détectés côté calendrier (seuls les champs `Some` sont appliqués).
#[derive(Default, Debug)]
pub struct RemoteChanges {
    pub title: Option<String>,
    pub description: Option<Option<String>>,
    pub due: Option<Option<DateTime<Utc>>>,
    pub start: Option<Option<DateTime<Utc>>>,
    pub priority: Option<i32>,
    pub completed: Option<bool>,
}

impl RemoteChanges {
    pub fn is_empty(&self) -> bool {
        self.title.is_none() && self.description.is_none() && self.due.is_none() && self.start.is_none()
            && self.priority.is_none() && self.completed.is_none()
    }
}

/// Droit de modifier les tâches (rôle de l'espace, permissions fines comprises) pour les
/// modifications venues d'un calendrier, sans requête HTTP authentifiée.
async fn require_board_editor(pool: &PgPool, user_id: Uuid, workspace_id: Uuid) -> ApiResult<()> {
    match crate::access::member_perms(pool, user_id, workspace_id).await? {
        Some((_, p)) if p.boards >= crate::access::level::EDIT => Ok(()),
        _ => Err(ApiError::Forbidden),
    }
}

/// Crée une tâche dans la première colonne d'un tableau depuis un client CalDAV
/// (droits vérifiés ici), puis applique l'état « terminé » éventuel.
pub async fn dav_create_task(state: &AppState, user_id: Uuid, board_id: Uuid, f: &crate::ical::TodoFields) -> ApiResult<Uuid> {
    let pool = &state.pool;
    let (workspace_id, owner): (Uuid, Option<Uuid>) =
        sqlx::query_as("SELECT workspace_id, private_to FROM boards WHERE id = $1").bind(board_id).fetch_optional(pool).await?.ok_or(ApiError::NotFound)?;
    if owner.is_some_and(|o| o != user_id) {
        return Err(ApiError::NotFound);
    }
    require_board_editor(pool, user_id, workspace_id).await?;
    let column_id: Uuid = sqlx::query_scalar("SELECT id FROM board_columns WHERE board_id = $1 ORDER BY position ASC LIMIT 1")
        .bind(board_id).fetch_optional(pool).await?.ok_or_else(|| ApiError::bad_request("board_has_no_column"))?;
    let title = check_name(if f.summary.trim().is_empty() { "Untitled" } else { f.summary.trim() }, 255)?;
    let description = crate::ical::text_to_html(&f.description);
    let task_id: Uuid = sqlx::query_scalar(
        "INSERT INTO tasks (column_id, title, description, position, start_date, due_date, priority) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(column_id)
    .bind(&title)
    .bind(if description.is_empty() { None } else { Some(description) })
    .bind(next_task_position(pool, column_id).await?)
    .bind(f.start)
    .bind(f.due)
    .bind(check_priority(f.priority).unwrap_or(0))
    .fetch_one(pool)
    .await?;
    log_activity(pool, task_id, user_id, "create", None, Some(serde_json::json!({ "title": title }))).await;
    let t = load_task_enriched(pool, task_id).await?;
    state.emit(workspace_id, serde_json::json!({ "type": "TASK_CREATED", "task": &t })).await;
    if f.completed {
        sync_apply_remote(state, task_id, user_id, RemoteChanges { completed: Some(true), ..Default::default() }).await?;
    }
    Ok(task_id)
}

/// Retire `user_id` des personnes assignées (suppression depuis le calendrier « Assignées »).
pub async fn dav_unassign(state: &AppState, task_id: Uuid, user_id: Uuid) -> ApiResult<()> {
    let pool = &state.pool;
    let ctx = task_ctx(pool, task_id).await?;
    crate::access::workspace_role(pool, user_id, ctx.workspace_id).await?.ok_or(ApiError::Forbidden)?;
    sqlx::query("DELETE FROM task_assignees WHERE task_id = $1 AND user_id = $2").bind(task_id).bind(user_id.to_string()).execute(pool).await?;
    let st = state.clone();
    tokio::spawn(async move { crate::github_sync::push_change(&st, user_id, task_id, crate::github_sync::Change::Assignee(user_id)).await });
    sqlx::query("UPDATE tasks SET updated_at = NOW() WHERE id = $1").bind(task_id).execute(pool).await?;
    let t = load_task_enriched(pool, task_id).await?;
    state.emit(ctx.workspace_id, serde_json::json!({ "type": "TASK_UPDATED", "task": &t })).await;
    Ok(())
}

/// Applique des modifications faites dans le calendrier de `user_id`, avec les mêmes
/// règles que l'interface : droits, historique, validation par personne, automatisations.
pub async fn sync_apply_remote(state: &AppState, task_id: Uuid, user_id: Uuid, mut ch: RemoteChanges) -> ApiResult<()> {
    let pool = &state.pool;
    if crate::github_sync::issue_of(pool, task_id).await?.is_some() {
        (ch.title, ch.description) = (None, None);
    }
    if ch.is_empty() {
        return Ok(());
    }
    let ctx = task_ctx(pool, task_id).await?;
    require_board_editor(pool, user_id, ctx.workspace_id).await?;
    let old = fetch_task(pool, task_id).await?;
    let title = ch.title.as_deref().map(|t| check_name(t, 255)).transpose().ok().flatten();
    let priority = ch.priority.and_then(|p| check_priority(p).ok());

    sqlx::query(
        "UPDATE tasks SET
            title = COALESCE($1, title),
            description = CASE WHEN $2 THEN $3 ELSE description END,
            due_date = CASE WHEN $4 THEN $5 ELSE due_date END,
            start_date = CASE WHEN $6 THEN $7 ELSE start_date END,
            priority = COALESCE($8, priority),
            updated_at = NOW()
         WHERE id = $9",
    )
    .bind(&title)
    .bind(ch.description.is_some())
    .bind(ch.description.clone().flatten())
    .bind(ch.due.is_some())
    .bind(ch.due.flatten())
    .bind(ch.start.is_some())
    .bind(ch.start.flatten())
    .bind(priority)
    .bind(task_id)
    .execute(pool)
    .await?;

    if let Some(t) = &title {
        if *t != old.title {
            log_activity(pool, task_id, user_id, "update_title", Some(serde_json::json!({ "title": old.title })), Some(serde_json::json!({ "title": t }))).await;
        }
    }
    if ch.description.is_some() {
        log_activity(pool, task_id, user_id, "update_description", Some(serde_json::json!({ "description": old.description })), Some(serde_json::json!({ "description": ch.description.clone().flatten() }))).await;
    }
    if let Some(d) = ch.due {
        if d != old.due_date {
            log_activity(pool, task_id, user_id, "update_due_date", Some(serde_json::json!({ "due_date": old.due_date })), Some(serde_json::json!({ "due_date": d }))).await;
        }
    }
    if let Some(p) = priority {
        if p != old.priority {
            log_activity(pool, task_id, user_id, "update_priority", Some(serde_json::json!({ "priority": old.priority })), Some(serde_json::json!({ "priority": p }))).await;
        }
    }

    if let Some(done) = ch.completed {
        let mut task = fetch_task(pool, task_id).await?;
        let was = task.is_completed;
        if task.is_per_person {
            let me = user_id.to_string();
            if done {
                set_person_state(pool, task_id, &me, false).await?;
            } else {
                sqlx::query("DELETE FROM task_validations WHERE task_id = $1 AND user_id = $2 AND NOT wont_do")
                    .bind(task_id).bind(&me).execute(pool).await?;
            }
            task.is_completed = per_person_completed(pool, &task).await?;
        } else if done != was {
            // Refusé (sous-tâches ouvertes) : comme avant, l'agenda externe a le dernier mot sur l'état commun.
            task.is_completed = match toggle_shared(pool, &task, &user_id.to_string(), done).await {
                Ok(SharedToggle::Everyone(d)) => d,
                Ok(SharedToggle::Mine) => was,
                Err(ApiError::Conflict(_)) => done,
                Err(e) => return Err(e),
            };
        } else if !done {
            toggle_shared(pool, &task, &user_id.to_string(), false).await?;
        }
        if task.is_completed != was {
            crate::github_sync::push_state(state, user_id, task_id, task.is_completed).await?;
            sqlx::query("UPDATE tasks SET is_completed = $1, updated_at = NOW() WHERE id = $2").bind(task.is_completed).bind(task_id).execute(pool).await?;
            log_activity(pool, task_id, user_id, "toggle_validation", Some(serde_json::json!({ "is_completed": was })), Some(serde_json::json!({ "is_completed": task.is_completed }))).await;
            apply_completion_automation(pool, ctx.board_id, &task).await?;
            if task.is_completed {
                task_completed(state, task_id, user_id).await;
            }
        }
    }

    let t = load_task_enriched(pool, task_id).await?;
    state.emit(ctx.workspace_id, serde_json::json!({ "type": "TASK_UPDATED", "task": &t })).await;
    Ok(())
}
