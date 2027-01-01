//! Versions et notes de version (web, application de bureau, Android), tirées de
//! `releases.json` (embarqué à la compilation). Sert la fenêtre « Nouveautés » après une
//! mise à jour et l'annonce d'une nouvelle version des applications.

use axum::{extract::State, http::StatusCode, routing::{get, put}, Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

use crate::access::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

#[derive(Deserialize, Serialize, Clone)]
pub struct Text {
    pub en: String,
    pub fr: String,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Notes {
    pub en: Vec<String>,
    pub fr: Vec<String>,
}

/// Auteur de changements livrés dans une version (pseudo GitHub) et ses pull requests.
#[derive(Deserialize, Serialize, Clone)]
pub struct Contributor {
    pub login: String,
    pub prs: Vec<u32>,
}

/// Personne dont l'idée ou le signalement a mené à un changement, et ses issues.
#[derive(Deserialize, Serialize, Clone)]
pub struct Thanks {
    pub login: String,
    pub issues: Vec<u32>,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Release {
    pub platform: String,
    pub version: String,
    pub date: NaiveDate,
    pub title: Text,
    pub notes: Notes,
    /// Remplis par scripts/contributors.mjs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contributors: Vec<Contributor>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thanks: Vec<Thanks>,
}

#[derive(Deserialize)]
struct File {
    repository: String,
    /// Site qui distribue les applications et leurs mises à jour (https://…) ; vide : pas de site.
    #[serde(default)]
    site: String,
    releases: Vec<Release>,
}

fn file() -> &'static File {
    static F: OnceLock<File> = OnceLock::new();
    F.get_or_init(|| {
        let mut f: File = serde_json::from_str(include_str!("../releases.json")).expect("releases.json invalide");
        f.releases.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| semver(&b.version).cmp(&semver(&a.version))));
        f
    })
}

/// Adresse du site de téléchargement : `LOOTY_SITE_URL` (serveur d'un autre projet / fork), sinon celle de `releases.json`.
pub fn site() -> Option<String> {
    let s = std::env::var("LOOTY_SITE_URL").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| file().site.clone());
    let s = s.trim().trim_end_matches('/').to_string();
    (s.starts_with("https://") || s.starts_with("http://")).then_some(s)
}

/// « 1.2.3 » → (1, 2, 3) pour comparer les versions.
pub fn semver(v: &str) -> (u32, u32, u32) {
    let mut it = v.trim().trim_start_matches('v').split(['.', '-']).map(|p| p.parse::<u32>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// Adresse du dépôt des versions (`releases.json`).
pub fn repository() -> String {
    file().repository.clone()
}

/// Page de publication d'une version.
pub fn release_url(platform: &str, version: &str) -> String {
    format!("{}/releases/tag/{platform}-v{version}", file().repository)
}

fn latest(platform: &str) -> Option<&'static Release> {
    file().releases.iter().filter(|r| r.platform == platform).max_by_key(|r| semver(&r.version))
}

/// Licences et mentions des composants tiers, dans le programme lui-même : elles l'accompagnent partout où il est distribué.
const THIRD_PARTY_NOTICES: &str = include_str!("../THIRD_PARTY_NOTICES.txt");

pub fn routes() -> Router<AppState> {
    Router::new().route("/", get(list)).route("/third-party-notices", get(|| async { THIRD_PARTY_NOTICES }))
}

pub fn user_routes() -> Router<AppState> {
    Router::new().route("/seen", put(mark_seen))
}

async fn list(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    user: Option<AuthUser>,
) -> ApiResult<axum::response::Response> {
    use axum::response::IntoResponse;
    let f = file();
    let server = env!("CARGO_PKG_VERSION");
    let site = site();
    // Avec un site : page de téléchargement du site (le dépôt peut être privé) ; sinon page de publication GitHub.
    let download = |platform: &str| {
        latest(platform).map(|r| {
            let url = match (&site, platform) {
                (Some(s), "android") => format!("{s}/download/android"),
                (Some(s), "desktop") => format!("{s}/#download"),
                _ => format!("{}/releases/tag/{platform}-v{}", f.repository, r.version),
            };
            serde_json::json!({ "version": r.version, "date": r.date, "url": url })
        })
    };
    // « Nouveautés » : à chaque nouvelle version web, sauf pour un compte créé après celle-ci.
    let (last_seen, show) = match user {
        Some(u) => {
            let row: Option<(Option<String>, DateTime<Utc>)> =
                sqlx::query_as("SELECT last_seen_release, created_at FROM users WHERE id = $1").bind(u.id).fetch_optional(&state.pool).await?;
            match row {
                Some((seen, created)) => {
                    let current = latest("web");
                    let released = current.map(|r| r.date.and_hms_opt(23, 59, 59).unwrap().and_utc());
                    let show = seen.as_deref() != Some(server)
                        && seen.as_deref().is_none_or(|s| semver(s) < semver(server))
                        && (seen.is_some() || released.is_some_and(|d| created < d));
                    (seen, show)
                }
                None => (None, false),
            }
        }
        None => (None, false),
    };
    let body = serde_json::json!({
        "server_version": server,
        "repository": f.repository,
        "site": site,
        "latest": { "web": download("web"), "desktop": download("desktop"), "android": download("android") },
        "releases": f.releases,
        "last_seen": last_seen,
        "show_whats_new": show,
    });
    // ETag faible : le journal est statique, seuls `last_seen` et `show_whats_new` dependent du compte.
    let etag = {
        use sha2::{Digest, Sha256};
        let h = Sha256::digest(body.to_string().as_bytes());
        format!("W/\"{}\"", hex::encode(&h[..12]))
    };
    if headers.get(axum::http::header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(etag.as_str()) {
        return Ok((StatusCode::NOT_MODIFIED, [(axum::http::header::ETAG, etag)]).into_response());
    }
    Ok(([(axum::http::header::ETAG, etag)], Json(body)).into_response())
}

#[derive(Deserialize)]
struct SeenReq {
    version: String,
}

async fn mark_seen(State(state): State<AppState>, user: AuthUser, Json(p): Json<SeenReq>) -> ApiResult<StatusCode> {
    if !file().releases.iter().any(|r| r.platform == "web" && r.version == p.version) {
        return Err(ApiError::bad_request("invalid_value"));
    }
    sqlx::query("UPDATE users SET last_seen_release = $2 WHERE id = $1").bind(user.id).bind(&p.version).execute(&state.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Après une mise à jour de Typst : node scripts/third-party-notices.mjs
    #[test]
    fn third_party_notices_are_those_of_this_typst() {
        for name in ["typst", "typst-assets"] {
            let lock = include_str!("../Cargo.lock").replace('\r', "");
            let version = lock.split_once(&format!("name = \"{name}\"\nversion = \"")).and_then(|(_, r)| r.split('"').next()).unwrap();
            assert!(THIRD_PARTY_NOTICES.contains(&format!("\n{name} {version} | ")), "{name} {version}");
        }
    }

    #[test]
    fn notes_match_the_server_version() {
        // Publier une version : mettre à jour Cargo.toml ET releases.json.
        assert_eq!(latest("web").map(|r| r.version.as_str()), Some(env!("CARGO_PKG_VERSION")), "releases.json et Cargo.toml doivent annoncer la même version web");
        for r in &file().releases {
            assert!(["web", "desktop", "android"].contains(&r.platform.as_str()), "plateforme inconnue : {}", r.platform);
            assert!(!r.notes.en.is_empty() && r.notes.en.len() == r.notes.fr.len(), "notes {} {} : FR et EN doivent avoir autant d'entrées", r.platform, r.version);
            assert!(!r.title.en.is_empty() && !r.title.fr.is_empty());
            // Le pseudo forme une adresse github.com/<pseudo>.
            for (login, n) in r.contributors.iter().map(|c| (&c.login, c.prs.len())).chain(r.thanks.iter().map(|c| (&c.login, c.issues.len()))) {
                assert!(n > 0 && !login.is_empty() && login.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "contributeur de {} {} : {login}", r.platform, r.version);
            }
        }
        assert!(semver("0.10.0") > semver("0.9.3") && semver("v1.0.0") == (1, 0, 0));
    }

    #[test]
    fn desktop_and_android_versions_match_their_builds() {
        let tauri: serde_json::Value = serde_json::from_str(include_str!("../../desktop/src-tauri/tauri.conf.json")).unwrap();
        assert_eq!(latest("desktop").map(|r| r.version.as_str()), tauri["version"].as_str(), "releases.json et tauri.conf.json");
        let gradle = include_str!("../../android/app/build.gradle.kts");
        let name = gradle.lines().find_map(|l| l.trim().strip_prefix("versionName = \"")).and_then(|l| l.strip_suffix('"'));
        assert_eq!(latest("android").map(|r| r.version.as_str()), name, "releases.json et build.gradle.kts");
    }
}
