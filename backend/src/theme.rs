//! Apparence : thème (jeu de couleurs, polices, densité) et couleur d'accent.
//!
//! Tous les thèmes sont disponibles sur chaque instance. Le thème affiché se résout, du plus
//! proche au plus général :
//! 1. le choix de la personne dans l'espace (`workspace_members.prefs` : clés `theme`, `accent`) ;
//! 2. le choix de la personne pour tous ses espaces (`users.look`, `users.accent` ; `users.theme` est
//!    le mode clair ou sombre) ;
//! 3. le choix de l'administrateur de l'espace (`workspaces.theme`, `workspaces.accent`) ;
//! 4. les valeurs par défaut de l'instance (`LOOTY_DEFAULT_THEME`, `LOOTY_DEFAULT_ACCENT`,
//!    `LOOTY_DEFAULT_THEME_MODE`) ;
//! 5. à défaut, le thème intégré (`nocturne`, accent `indigo`, mode `system`).
//!
//! Le serveur stocke et valide des identifiants, et rend le résultat avec chaque espace (`appearance`) :
//! l'application Android l'applique tel quel. Le site résout aussi de son côté, pour montrer un choix sans attendre.
//! Les deux suivent les mêmes cas (`frontend/tests/fixtures/appearance-cases.json`).

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

use crate::access::{require_ws_admin, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Identifiants des thèmes, dans l'ordre où l'interface les propose.
pub const THEMES: &[&str] = &["nocturne", "sumi", "grille", "metro", "cocon", "riso", "surligneur", "departs", "tampon", "graphite"];
/// Couleurs d'accent : `theme` garde la couleur propre au thème, `indigo` est celle de l'icône.
pub const ACCENTS: &[&str] = &["theme", "indigo", "orange", "bleu", "vert", "jaune", "noir"];
/// Mode clair ou sombre proposé avant que la personne ne choisisse.
pub const MODES: &[&str] = &["system", "light", "dark"];

const DEFAULT_THEME: &str = "nocturne";
const DEFAULT_ACCENT: &str = "indigo";
const DEFAULT_MODE: &str = "system";

/// Valeur d'une variable d'environnement si elle fait partie de `allowed` ; sinon `fallback`.
/// Une valeur inconnue n'empêche jamais le démarrage : elle est signalée dans les journaux.
fn pick(var: &str, raw: Option<String>, allowed: &[&str], fallback: &'static str) -> String {
    match raw.map(|v| v.trim().to_ascii_lowercase()).filter(|v| !v.is_empty()) {
        Some(v) if allowed.contains(&v.as_str()) => v,
        Some(v) => {
            tracing::warn!("{var}={v} is not a known value ({}); using {fallback}", allowed.join(", "));
            fallback.to_string()
        }
        None => fallback.to_string(),
    }
}

/// Apparence par défaut de l'instance, lue dans l'environnement.
pub struct Defaults {
    pub theme: String,
    pub accent: String,
    pub mode: String,
}

impl Defaults {
    fn from_env(var: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            theme: pick("LOOTY_DEFAULT_THEME", var("LOOTY_DEFAULT_THEME"), THEMES, DEFAULT_THEME),
            accent: pick("LOOTY_DEFAULT_ACCENT", var("LOOTY_DEFAULT_ACCENT"), ACCENTS, DEFAULT_ACCENT),
            mode: pick("LOOTY_DEFAULT_THEME_MODE", var("LOOTY_DEFAULT_THEME_MODE"), MODES, DEFAULT_MODE),
        }
    }
}

/// Lues une seule fois : les avertissements n'apparaissent qu'au démarrage.
pub fn defaults() -> &'static Defaults {
    static D: std::sync::OnceLock<Defaults> = std::sync::OnceLock::new();
    D.get_or_init(|| Defaults::from_env(|k| std::env::var(k).ok()))
}

/// Bloc `appearance` des réglages publics (`GET /api/settings`).
pub fn public_json() -> serde_json::Value {
    let d = defaults();
    serde_json::json!({ "theme": d.theme, "accent": d.accent, "mode": d.mode, "themes": THEMES, "accents": ACCENTS })
}

#[derive(Deserialize)]
pub struct AppearancePayload {
    /// `null` : revenir au thème par défaut de l'instance.
    #[serde(default)]
    theme: Option<String>,
    /// `null` : revenir à la couleur par défaut de l'instance.
    #[serde(default)]
    accent: Option<String>,
}

/// Thème et couleur affichés, une fois tous les niveaux pris en compte.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Appearance {
    pub theme: String,
    pub accent: String,
}

/// Premier choix connu, du niveau le plus proche au plus général ; une valeur inconnue est ignorée.
fn first_known(levels: &[Option<&str>], allowed: &[&str], fallback: &str) -> String {
    levels.iter().flatten().find(|v| allowed.contains(*v)).unwrap_or(&fallback).to_string()
}

#[derive(sqlx::FromRow)]
struct Levels {
    id: Uuid,
    my_theme: Option<String>,
    my_accent: Option<String>,
    look: Option<String>,
    accent: Option<String>,
    ws_theme: Option<String>,
    ws_accent: Option<String>,
}

/// Apparence de ces espaces pour cette personne.
pub async fn resolved(pool: &PgPool, user: Uuid, workspaces: &[Uuid]) -> ApiResult<HashMap<Uuid, Appearance>> {
    let rows: Vec<Levels> = sqlx::query_as(
        "SELECT w.id, m.prefs->>'theme' AS my_theme, m.prefs->>'accent' AS my_accent, u.look, u.accent, w.theme AS ws_theme, w.accent AS ws_accent
         FROM workspaces w JOIN users u ON u.id = $1
         LEFT JOIN workspace_members m ON m.workspace_id = w.id AND m.user_id = u.id::text
         WHERE w.id = ANY($2)",
    )
    .bind(user)
    .bind(workspaces)
    .fetch_all(pool)
    .await?;
    let d = defaults();
    Ok(rows
        .into_iter()
        .map(|l| {
            let theme = first_known(&[l.my_theme.as_deref(), l.look.as_deref(), l.ws_theme.as_deref(), Some(&d.theme)], THEMES, DEFAULT_THEME);
            let accent = first_known(&[l.my_accent.as_deref(), l.accent.as_deref(), l.ws_accent.as_deref(), Some(&d.accent)], ACCENTS, DEFAULT_ACCENT);
            (l.id, Appearance { theme, accent })
        })
        .collect())
}

pub fn check(value: Option<String>, allowed: &[&str]) -> ApiResult<Option<String>> {
    match value {
        Some(v) if allowed.contains(&v.as_str()) => Ok(Some(v)),
        Some(_) => Err(ApiError::bad_request("invalid_value")),
        None => Ok(None),
    }
}

/// Thème et couleur de l'espace (administrateurs). Les deux champs sont toujours remplacés.
pub async fn put_workspace_appearance(
    State(state): State<AppState>,
    user: AuthUser,
    Path(workspace_id): Path<Uuid>,
    Json(p): Json<AppearancePayload>,
) -> ApiResult<StatusCode> {
    require_ws_admin(&state.pool, &user, workspace_id).await?;
    let theme = check(p.theme, THEMES)?;
    let accent = check(p.accent, ACCENTS)?;
    sqlx::query("UPDATE workspaces SET theme = $1, accent = $2 WHERE id = $3")
        .bind(&theme)
        .bind(&accent)
        .bind(workspace_id)
        .execute(&state.pool)
        .await?;
    state.emit(workspace_id, serde_json::json!({ "type": "WORKSPACE_UPDATED" })).await;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn without_variables_the_built_in_look_is_used() {
        let d = Defaults::from_env(env(&[]));
        assert_eq!((d.theme.as_str(), d.accent.as_str(), d.mode.as_str()), ("nocturne", "indigo", "system"));
    }

    #[test]
    fn known_values_are_taken_whatever_their_case() {
        let d = Defaults::from_env(env(&[("LOOTY_DEFAULT_THEME", " Sumi "), ("LOOTY_DEFAULT_ACCENT", "theme"), ("LOOTY_DEFAULT_THEME_MODE", "DARK")]));
        assert_eq!((d.theme.as_str(), d.accent.as_str(), d.mode.as_str()), ("sumi", "theme", "dark"));
    }

    #[test]
    fn an_unknown_value_falls_back_instead_of_failing() {
        let d = Defaults::from_env(env(&[("LOOTY_DEFAULT_THEME", "linear"), ("LOOTY_DEFAULT_ACCENT", "#ff0000"), ("LOOTY_DEFAULT_THEME_MODE", "")]));
        assert_eq!((d.theme.as_str(), d.accent.as_str(), d.mode.as_str()), ("nocturne", "indigo", "system"));
    }

    /// Mêmes cas que le site (frontend/tests/appearance.test.ts) et l'application Android.
    #[test]
    fn levels_resolve_as_on_the_site() {
        let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!("../../frontend/tests/fixtures/appearance-cases.json")).unwrap();
        for c in cases {
            let pick = |key: &str, allowed, fallback| {
                let levels: Vec<Option<&str>> = c["levels"].as_array().unwrap().iter().map(|l| l[key].as_str()).collect();
                first_known(&levels, allowed, fallback)
            };
            assert_eq!(pick("theme", THEMES, DEFAULT_THEME), c["theme"], "{}", c["why"]);
            assert_eq!(pick("accent", ACCENTS, DEFAULT_ACCENT), c["accent"], "{}", c["why"]);
        }
    }

    #[sqlx::test]
    async fn the_account_look_applies_to_every_workspace_until_one_differs(pool: PgPool) {
        let user: Uuid = sqlx::query_scalar("INSERT INTO users (email, name, look, accent) VALUES ('a@example.org', 'a', 'sumi', 'vert') RETURNING id").fetch_one(&pool).await.unwrap();
        let mut ws = vec![];
        for prefs in ["{}", r#"{"theme": "riso"}"#] {
            let id: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name, theme) VALUES ('W', 'metro') RETURNING id").fetch_one(&pool).await.unwrap();
            sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role, prefs) VALUES ($1, $2, 'owner', $3::jsonb)").bind(id).bind(user.to_string()).bind(prefs).execute(&pool).await.unwrap();
            ws.push(id);
        }
        let look = |theme: &str| Appearance { theme: theme.into(), accent: "vert".into() };
        let r = resolved(&pool, user, &ws).await.unwrap();
        assert_eq!((r[&ws[0]].clone(), r[&ws[1]].clone()), (look("sumi"), look("riso")));
    }

    #[test]
    fn workspace_values_must_be_known_identifiers() {
        assert_eq!(check(Some("grille".into()), THEMES).unwrap().as_deref(), Some("grille"));
        assert!(check(Some("Grille".into()), THEMES).is_err());
        assert_eq!(check(None, ACCENTS).unwrap(), None);
    }
}
