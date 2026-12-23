//! Nouvelles versions de Looty : réglage de l'administration (demandé tant que personne n'a choisi) et annonce aux
//! super-administrateurs (notification, push, e-mail), une fois par version. Rien ne sort vers GitHub sans accord ;
//! `LOOTY_UPDATE_CHECK`, si elle est définie, l'emporte sur le réglage. Looty ne se met jamais à jour tout seul.

use axum::{extract::State, routing::get, Json, Router};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::Notify;
use uuid::Uuid;

use crate::access::AuthUser;
use crate::admin::require_super_admin;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use crate::status::Latest;

pub fn routes() -> Router<AppState> {
    Router::new().route("/", get(read).put(choose))
}

fn parse_env(v: Option<&str>) -> Option<bool> {
    match v?.trim().to_ascii_lowercase().as_str() {
        "" => None,
        "1" | "true" | "yes" => Some(true),
        _ => Some(false),
    }
}

/// `LOOTY_UPDATE_CHECK`, si elle est définie.
fn from_env() -> Option<bool> {
    parse_env(std::env::var("LOOTY_UPDATE_CHECK").ok().as_deref())
}

async fn chosen(pool: &PgPool) -> ApiResult<Option<bool>> {
    Ok(sqlx::query_scalar("SELECT update_check FROM global_settings WHERE id = 1").fetch_optional(pool).await?.flatten())
}

pub async fn enabled(pool: &PgPool) -> bool {
    match from_env() {
        Some(v) => v,
        None => chosen(pool).await.ok().flatten().unwrap_or(false),
    }
}

#[derive(Serialize)]
struct Choice {
    enabled: bool,
    /// Fixé par la variable d'environnement : le réglage de l'interface est verrouillé.
    locked: bool,
    /// Personne n'a encore choisi : l'interface pose la question aux super-administrateurs.
    ask: bool,
    /// L'instance peut envoyer des e-mails.
    email_available: bool,
}

async fn choice(state: &AppState) -> ApiResult<Choice> {
    let (env, set) = (from_env(), chosen(&state.pool).await?);
    // Démo et instance de développement : on ne demande rien (comme l'assistant de premier lancement).
    let quiet = state.demo || std::env::var("LOOTY_DEV_LOGIN").as_deref() == Ok("true");
    Ok(Choice {
        enabled: env.or(set).unwrap_or(false),
        locked: env.is_some(),
        ask: env.is_none() && set.is_none() && !quiet,
        email_available: crate::mail::config(&state.pool).await.is_some(),
    })
}

async fn read(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Choice>> {
    require_super_admin(&user)?;
    Ok(Json(choice(&state).await?))
}

#[derive(Deserialize)]
struct ChooseReq {
    enabled: bool,
}

async fn choose(State(state): State<AppState>, user: AuthUser, Json(p): Json<ChooseReq>) -> ApiResult<Json<Choice>> {
    require_super_admin(&user)?;
    if from_env().is_some() {
        return Err(ApiError::Conflict("update_check_locked".into()));
    }
    sqlx::query("INSERT INTO global_settings (id, update_check) VALUES (1, $1) ON CONFLICT (id) DO UPDATE SET update_check = $1")
        .bind(p.enabled)
        .execute(&state.pool)
        .await?;
    if p.enabled {
        wake().notify_one();
    }
    Ok(Json(choice(&state).await?))
}

// ---------------------------------------------------------------------------
// Annonce
// ---------------------------------------------------------------------------

fn wake() -> &'static Arc<Notify> {
    static W: OnceLock<Arc<Notify>> = OnceLock::new();
    W.get_or_init(|| Arc::new(Notify::new()))
}

pub fn start_worker(state: AppState) {
    tokio::spawn(async move {
        let mut wait = Duration::from_secs(60);
        loop {
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = wake().notified() => {}
            }
            wait = Duration::from_secs(6 * 3600);
            if !enabled(&state.pool).await {
                continue;
            }
            let pass = async {
                match crate::status::latest_release().await {
                    Some(l) => announce(&state, &l, env!("CARGO_PKG_VERSION")).await,
                    None => Err(ApiError::Internal("GitHub did not answer".into())),
                }
            };
            if let Some(Err(e)) = crate::bg::guard_result("update check", pass).await {
                tracing::warn!("update check: {e:?}");
            }
        }
    });
}

/// Titre et points d'une version, tirés de sa page de publication (anglais, puis français dans un bloc replié).
fn notes(body: &str) -> serde_json::Value {
    let section = |text: &str| {
        let mut title = String::new();
        let mut items = Vec::new();
        for line in text.lines().map(str::trim) {
            if let Some(t) = line.strip_prefix("## ") {
                if !title.is_empty() {
                    break;
                }
                title = t.trim().to_string();
            } else if line.starts_with('#') && !title.is_empty() {
                break;
            } else if let (Some(i), false) = (line.strip_prefix("- "), title.is_empty()) {
                items.push(i.trim().chars().take(600).collect::<String>());
            }
        }
        serde_json::json!({ "title": title, "items": items })
    };
    let (en, fr) = body.split_once("<summary>Français</summary>").unwrap_or((body, ""));
    serde_json::json!({ "en": section(en), "fr": section(fr) })
}

/// Prévient chaque super-administrateur, une seule fois par version.
async fn announce(state: &AppState, latest: &Latest, current: &str) -> ApiResult<()> {
    let pool = &state.pool;
    if crate::releases::semver(&latest.version) <= crate::releases::semver(current) {
        return Ok(());
    }
    // Notée avant l'envoi : deux passages rapprochés n'écrivent pas deux fois.
    let first = sqlx::query("UPDATE global_settings SET update_notified = $1 WHERE id = 1 AND update_notified IS DISTINCT FROM $1")
        .bind(&latest.version)
        .execute(pool)
        .await?
        .rows_affected();
    if first == 0 {
        return Ok(());
    }
    // Une notification vit dans un espace : le premier espace partagé de la personne, sinon son espace perso.
    let admins: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT DISTINCT ON (u.id) u.id, w.id FROM users u
         JOIN workspace_members m ON m.user_id = u.id::text
         JOIN workspaces w ON w.id = m.workspace_id
         WHERE u.is_super_admin AND NOT u.is_suspended
         ORDER BY u.id, (w.personal_of IS NOT NULL), w.created_at",
    )
    .fetch_all(pool)
    .await?;
    let notes = notes(&latest.body);
    for (user, ws) in admins {
        crate::notifications::notify(pool, &state.hub, ws, user, None, "app_update", &format!("update:{}", latest.version),
            serde_json::json!({ "title": format!("Looty {}", latest.version), "version": latest.version, "notes": notes })).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = "## New calls\n\n- A **full** view\n- A small window\n\n### Docker images\n\n- `ghcr.io/x`\n\n<details><summary>Français</summary>\n\n## Nouveaux appels\n\n- Une vue complète\n\n</details>";

    #[test]
    fn notes_keep_both_languages_and_drop_the_install_part() {
        let n = notes(BODY);
        assert_eq!(n["en"]["title"], "New calls");
        assert_eq!(n["en"]["items"], serde_json::json!(["A **full** view", "A small window"]));
        assert_eq!(n["fr"], serde_json::json!({ "title": "Nouveaux appels", "items": ["Une vue complète"] }));
        assert_eq!(notes("")["en"]["title"], "");
    }

    #[test]
    fn the_variable_wins_only_when_it_is_set() {
        assert_eq!(parse_env(None), None);
        assert_eq!(parse_env(Some(" ")), None);
        assert_eq!(parse_env(Some("True")), Some(true));
        assert_eq!(parse_env(Some("false")), Some(false));
    }

    async fn person(pool: &PgPool, name: &str, admin: bool, ws: Uuid) -> Uuid {
        let id: Uuid = sqlx::query_scalar("INSERT INTO users (email, name, is_super_admin) VALUES ($1 || '@x.io', $1, $2) RETURNING id").bind(name).bind(admin).fetch_one(pool).await.unwrap();
        sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'member')").bind(ws).bind(id.to_string()).execute(pool).await.unwrap();
        id
    }

    #[sqlx::test]
    async fn super_admins_hear_once_about_each_version(pool: PgPool) {
        sqlx::query("INSERT INTO global_settings (id, app_name) VALUES (1, 'Looty') ON CONFLICT (id) DO NOTHING").execute(&pool).await.unwrap();
        let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('W') RETURNING id").fetch_one(&pool).await.unwrap();
        let admin = person(&pool, "ana", true, ws).await;
        person(&pool, "bob", false, ws).await;
        let state = AppState::new(pool.clone(), "http://localhost".into());
        let v = |n: &str| Latest { version: n.into(), body: BODY.into() };
        let count = || async { sqlx::query_as::<_, (Uuid, String)>("SELECT user_id, target FROM notifications WHERE kind = 'app_update' ORDER BY created_at").fetch_all(&pool).await.unwrap() };

        announce(&state, &v("1.2.0"), "1.2.0").await.unwrap();
        assert!(count().await.is_empty(), "same version: nothing to say");
        announce(&state, &v("1.3.0"), "1.2.0").await.unwrap();
        announce(&state, &v("1.3.0"), "1.2.0").await.unwrap();
        assert_eq!(count().await, vec![(admin, "update:1.3.0".to_string())]);
        announce(&state, &v("1.4.0"), "1.2.0").await.unwrap();
        assert_eq!(count().await.len(), 2);
    }

    #[sqlx::test]
    async fn nothing_is_checked_before_someone_agrees(pool: PgPool) {
        sqlx::query("INSERT INTO global_settings (id, app_name) VALUES (1, 'Looty') ON CONFLICT (id) DO NOTHING").execute(&pool).await.unwrap();
        assert_eq!(chosen(&pool).await.unwrap(), None);
        assert!(!enabled(&pool).await);
        sqlx::query("UPDATE global_settings SET update_check = TRUE WHERE id = 1").execute(&pool).await.unwrap();
        assert!(enabled(&pool).await);
    }
}
