mod ai;
mod ai_files;
mod ai_moodle;
mod ai_provider;
mod ai_tools;
mod admin;
mod announcements;
mod archive;
mod auth;
mod local_auth;
mod setup;
mod doctor;
mod board;
mod board_export;
mod board_hooks;
mod caldav;
mod calendar;
mod classes;
mod ical;
mod ics_feed;
mod integrations;
mod dav;
mod db;
mod delivery;
mod dependencies;
mod extensions;
mod external_storage;
mod google_drive;
mod diagram_styles;
mod demo;
mod demo_mode;
mod flag;
mod github;
mod github_sync;
mod mail;
mod mail_intake;
mod mail_task;
mod mailbox;
mod mailclient;
mod mcp;
mod moodle;
mod moodle_content;
mod moodle_grades;
mod moodle_cache;
mod project_live;
mod project_versions;
mod projects;
mod public_project;
mod jupyter;
mod tunnel;
mod tunnel_latex;
mod latex;
mod latex_plan;
mod latex_packages;
mod typst;
mod drive;
mod extract;
mod trash;
mod templates;
mod openapi;
mod token_guard;
mod slides_api;
mod webhooks;
mod file_access;
mod storage;
mod task_links;
mod text;
mod theme;
mod status;
mod account;
mod events;
mod activity;
mod graph;
mod group_links;
mod groups;
mod keywords;
mod releases;
mod notifications;
mod push;
mod recurrence;
mod reminders;
mod page;
mod personal;
mod prefs;
mod comments;
mod revisions;
mod roles;
mod share;
mod planning;
mod polls;
mod portals;
mod study;
mod analytics;
mod backup;
mod calls;
mod session_store;
mod updates;
mod upload;
mod user_settings;
mod workspace;
mod ws;

// Parties du serveur dans leur propre crate (backend/crates), sous leur nom de module.
use looty_ai_pages as ai_pages;
use looty_core::{access, bg, crypto, error, hub, net_guard, paths, settings, state};
use looty_tunnel_relay as tunnel_relay;

use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderValue},
    routing::{get, post},
    Json, Router,
};
use std::net::SocketAddr;
use time::Duration;
use tower_http::compression::{predicate::{DefaultPredicate, NotForContentType, Predicate}, CompressionLayer, CompressionLevel};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_sessions::{Expiry, SessionManagerLayer};

#[cfg(not(target_env = "msvc"))]
use mimalloc::MiMalloc;

#[cfg(not(target_env = "msvc"))]
#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

async fn health_handler() -> Json<serde_json::Value> {
    // `desktop_sso` / `android_sso` : les applications peuvent se connecter via le navigateur système.
    Json(serde_json::json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION"), "desktop_sso": true, "android_sso": true }))
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `backend typst-compile …` : compilation d'un projet Typst dans un processus à part (typst.rs). Avant le journal, qui
    // écrirait sur la sortie standard où passe le résultat.
    if args.first().map(String::as_str) == Some(looty_typst::COMMAND) {
        std::process::exit(looty_typst::cli(&args[1..]));
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into()),
        )
        .init();

    // `backend seed-demo [fr] [en]` : génère l'espace « Looty Démo » (GLOSSARY : Démo) et s'arrête.
    // `backend doctor [--json]` (alias `looty doctor`) : diagnostic de l'installation (issue 164).
    if args.first().map(String::as_str) == Some("doctor") {
        std::process::exit(doctor::cli(&args[1..]).await);
    }
    if args.first().map(String::as_str) == Some("seed-demo") {
        let pool = db::init_db().await.expect("Failed to initialize database");
        std::process::exit(demo::run(state::AppState::new(pool, base_url()), &args[1..]).await);
    }

    if std::env::var("LOOTY_DEV_LOGIN").as_deref() == Ok("true") {
        tracing::warn!("LOOTY_DEV_LOGIN is enabled: passwordless login at /api/auth/dev-login. NEVER enable this in production.");
    }
    let pool = db::init_db().await.expect("Failed to initialize database");
    archive::start_archive_cron(pool.clone());
    let demo = demo_mode::enabled();
    if !demo {
        backup::start_scheduler(pool.clone());
    }
    if demo {
        tracing::warn!("LOOTY_DEMO is enabled: public demo instance, one throwaway copy per visitor, OIDC and local accounts disabled. NEVER enable this on a real instance.");
    } else {
        seed_default_provider(&pool).await;
    }

    let session_store = session_store::PgSessionStore::new(pool.clone());
    session_store.migrate().await.expect("Failed to migrate session store");
    session_store.start_cleanup();

    // Avant les tâches de fond ci-dessous, qui émettent des événements.
    state::on_event(webhooks::from_realtime);
    let state = state::AppState::new(pool.clone(), base_url());
    local_auth::announce_setup_code(&state).await;
    if demo {
        // Aucune tâche de fond qui sorte vers l'extérieur ; seul le ménage des copies tourne.
        demo_mode::start_purge_loop(state.clone());
        trash::start_purge_loop(state.clone());
        drive::start_purge_loop(state.clone());
    } else {
        caldav::start_sync_loop(state.clone(), state.caldav_notify.clone());
        delivery::start_worker(state.clone());
        calendar::start_sync_loop(state.clone());
        mailbox::start_poll_loop(state.clone());
        mail_intake::start_poll_loop(state.clone());
        moodle::start_poll_loop(state.clone());
        trash::start_purge_loop(state.clone());
        drive::start_purge_loop(state.clone());
        jupyter::start_reaper();
        account::start_deletion_loop(state.clone());
        webhooks::start_worker(state.clone());
        slides_api::start_worker(state.clone());
        updates::start_worker(state.clone());
        github_sync::start_worker(state.clone());
    }
    portals::store::start_sweep_loop(state.pool.clone());
    {
        let pool = state.pool.clone();
        tokio::spawn(async move { file_access::report_unattributed(&pool).await; });
    }
    let app = app(state);

    tokio::fs::create_dir_all(upload::UPLOAD_DIR).await.ok();

    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("Listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind failed");
    axum::serve(listener, app).await.expect("server error");
}

fn base_url() -> String {
    std::env::var("BASE_URL").unwrap_or_else(|_| "http://localhost:3000".to_string())
}

/// Toutes les routes HTTP (API, fichiers, CalDAV) avec la session et les en-têtes de sécurité.
/// La commande `seed-demo` l'appelle aussi, sans ouvrir de port, pour passer par l'API.
fn app(state: state::AppState) -> Router {
    // Déjà fait au démarrage du serveur ; `seed-demo` et les tests passent seulement ici.
    state::on_event(webhooks::from_realtime);
    let domain_state = state.clone();
    let (slide_pool, slide_secure) = (state.pool.clone(), state.base_url.starts_with("https://"));
    let session_layer = SessionManagerLayer::new(session_store::PgSessionStore::new(state.pool.clone()))
        .with_name("looty_session")
        .with_secure(state.base_url.starts_with("https://"))
        .with_http_only(true)
        .with_same_site(tower_sessions::cookie::SameSite::Lax)
        .with_expiry(Expiry::OnInactivity(Duration::days(session_store::INACTIVITY_DAYS)));

    let api = Router::new()
        .route("/health", get(health_handler))
        .route("/settings", get(admin::get_public_settings))
        .route("/ws", get(ws::ws_handler))
        .route("/ics/{file}", get(ics_feed::feed))
        .route("/upload", post(upload::upload_file))
        .route("/uploads/{name}/link", get(upload::upload_link))
        .route("/public/pages/{token}", get(page::get_public_page))
        .route("/public/pages/{token}/notebook", get(public_project::notebook))
        .route("/public/pages/{token}/files/{*path}", get(public_project::image))
        .route("/public/pages/{token}/output.pdf", get(public_project::pdf))
        .nest("/auth", auth::routes().nest("/demo", demo_mode::routes()).nest("/local", local_auth::routes()))
        .nest("/admin", admin::routes())
        .nest("/user", user_settings::routes().merge(prefs::user_routes()).merge(account::user_routes()))
        .nest("/workspaces/{workspace_id}/export", account::workspace_routes())
        .nest("/workspaces/{workspace_id}/webhooks", webhooks::routes())
        .nest("/workspaces/{workspace_id}/templates", templates::routes())
        .route("/openapi.json", get(openapi::spec))
        .merge(roles::user_routes())
        .nest("/mcp", mcp::routes())
        .nest("/user/releases", releases::user_routes())
        .nest("/user/github", github::user_routes().merge(github_sync::user_routes()))
        .nest("/admin/github", github::admin_routes())
        .nest("/admin/google-drive", google_drive::admin_routes())
        .nest("/github", github::routes())
        .nest("/hooks", integrations::routes())
        .nest("/boards/{board_id}/github", github_sync::board_routes())
        .route("/workspaces/{workspace_id}/github-boards", axum::routing::post(github_sync::create_board))
        .nest("/releases", releases::routes())
        .nest("/user/caldav", caldav::routes())
        .nest("/user/external-storage", external_storage::routes())
        .nest("/user/notifications", delivery::routes())
        .nest("/user/push", push::routes())
        .nest("/admin/share", share::admin_routes())
        .nest("/admin/portals", portals::admin_routes())
        .route("/portal-host", get(portals::domain::lookup))
        .nest("/portals", portals::site::routes(state.clone()))
        .nest("/workspaces/{workspace_id}/portals", portals::workspace_routes())
        .nest("/share", share::routes())
        .nest("/admin/mail", mail::admin_routes())
        .nest("/admin/mail-intake", mail_intake::admin_routes())
        .nest("/admin/storage", storage::routes())
        .nest("/admin/insights", analytics::admin_routes())
        .nest("/admin/backups", backup::routes())
        .nest("/admin/status", status::routes())
        .nest("/admin/updates", updates::routes())
        .nest("/admin/local", local_auth::admin_routes())
        .nest("/setup", setup::routes())
        .nest("/admin/doctor", doctor::routes())
        .route("/metrics", get(status::metrics))
        .route("/boards/tasks/{task_id}/caldav", get(caldav::task_links))
        .nest("/notifications", notifications::routes())
        .nest("/invites", workspace::invite_routes())
        .nest("/calls", calls::routes())
        .nest("/tunnels", tunnel::routes())
        .nest("/pages", page::access_routes().merge(revisions::routes()))
        .nest("/ai", ai::routes())
        .nest("/comments", comments::routes())
        .nest("/workspaces", workspace::routes())
        .nest("/workspaces/{workspace_id}/boards", board::workspace_routes())
        .nest("/workspaces/{workspace_id}/pages", page::routes())
        .nest("/workspaces/{workspace_id}/canvases", page::canvas_routes())
        .nest("/workspaces/{workspace_id}/calendars", calendar::workspace_routes())
        .nest("/calendars", calendar::routes())
        .nest("/mail", mailbox::routes().merge(mailclient::routes()).merge(mail_task::routes()))
        .nest("/mail/intake", mail_intake::routes())
        .nest("/boards/{board_id}/mail", mail_intake::board_routes())
        .nest("/boards/{board_id}/extensions", extensions::routes())
        .nest("/boards/{board_id}/hooks", board_hooks::board_routes())
        .nest("/workspaces/{workspace_id}/trash", trash::workspace_routes())
        .nest("/workspaces/{workspace_id}/events", events::workspace_routes())
        .nest("/workspaces/{workspace_id}/activity", activity::workspace_routes())
        .nest("/workspaces/{workspace_id}/prefs", prefs::workspace_routes())
        .nest("/workspaces/{workspace_id}/comments", comments::workspace_routes())
        .nest("/workspaces/{workspace_id}/access", roles::workspace_routes())
        .nest("/workspaces/{workspace_id}/groups", groups::workspace_routes())
        .nest("/workspaces/{workspace_id}/keywords", keywords::workspace_routes())
        .nest("/keywords", keywords::routes())
        .nest("/personal", personal::routes())
        .nest("/study", study::routes())
        .nest("/workspaces/{workspace_id}/announcements", announcements::workspace_routes())
        .nest("/workspaces/{workspace_id}/planning", planning::workspace_routes())
        .nest("/workspaces/{workspace_id}", classes::workspace_routes())
        .nest("/workspaces/{workspace_id}/moodle", moodle::workspace_routes())
        .nest("/workspaces/{workspace_id}/projects", projects::workspace_routes())
        .nest("/workspaces/{workspace_id}/drive", drive::workspace_routes())
        .nest("/projects", projects::routes().merge(jupyter::routes()).merge(tunnel_latex::routes()))
        .nest("/drive/public", drive::public_routes())
        .nest("/workspaces/{workspace_id}/admin", analytics::workspace_routes())
        .nest("/workspaces/{workspace_id}", graph::workspace_routes())
        .nest("/trash", trash::routes())
        .nest("/boards", board::routes().merge(task_links::routes()));

    // Compression des seules reponses /api (JSON, texte) : ni /uploads, ni DAV. Exclus : flux SSE, images,
    // archives et binaires deja compresses, et tout ce qui n'est pas un 200 (upgrade WebSocket 101, 206...).
    let compression = CompressionLayer::new()
        .quality(CompressionLevel::Fastest)
        .compress_when(
            DefaultPredicate::new()
                .and(NotForContentType::const_new("application/zip"))
                .and(NotForContentType::const_new("application/gzip"))
                .and(NotForContentType::const_new("application/x-gzip"))
                .and(NotForContentType::const_new("application/octet-stream"))
                .and(NotForContentType::const_new("application/pdf"))
                .and(NotForContentType::const_new("video/"))
                .and(NotForContentType::const_new("audio/"))
                .and(|status: axum::http::StatusCode, _: axum::http::Version, _: &axum::http::HeaderMap, _: &axum::http::Extensions| {
                    status == axum::http::StatusCode::OK
                }),
        );

    let router = Router::new()
        .route("/uploads/{name}", get(upload::serve_upload))
        .merge(projects::public_routes())
        .route("/metrics", get(status::metrics))
        .nest("/api", api.layer(compression))
        .merge(dav::routes())
        .layer(axum::middleware::from_fn_with_state(state.clone(), token_guard::guard))
        .layer(axum::middleware::from_fn_with_state(state.clone(), demo_mode::guard))
        .with_state(state)
        .layer(DefaultBodyLimit::max(upload::MAX_FILE))
        .layer(axum::middleware::from_fn_with_state(
            session_store::Slide { store: session_store::PgSessionStore::new(slide_pool), secure: slide_secure },
            session_store::slide,
        ))
        .layer(session_layer)
        // Avant la session et les routes : sur le domaine d'un portail, rien d'autre que lui ne répond.
        .layer(axum::middleware::from_fn_with_state(domain_state, portals::domain::guard))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ));
    if !slide_secure {
        return router;
    }
    // Reçu par le navigateur sur /api, valable pour tout le domaine : même effet derrière Caddy, Traefik ou un autre proxy.
    router.layer(SetResponseHeaderLayer::if_not_present(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=15552000"),
    ))
}

/// Crée le fournisseur OIDC par défaut à partir des variables d'environnement si aucun n'existe.
async fn seed_default_provider(pool: &sqlx::PgPool) {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM oauth_providers").fetch_one(pool).await.unwrap_or(0);
    if count > 0 {
        return;
    }
    let issuer = std::env::var("OIDC_ISSUER").unwrap_or_default();
    let client_id = std::env::var("OIDC_CLIENT_ID").unwrap_or_default();
    let secret = std::env::var("OIDC_CLIENT_SECRET").unwrap_or_default();
    if issuer.is_empty() || client_id.is_empty() || secret.is_empty() {
        return;
    }
    let provider_id = match parse_provider_id(&std::env::var("OIDC_PROVIDER_ID").unwrap_or_default()) {
        Ok(id) => id,
        Err(value) => {
            tracing::error!(
                "OIDC_PROVIDER_ID={value:?} n'est pas un UUID valide : fournisseur OIDC par défaut non créé"
            );
            return;
        }
    };
    let res = sqlx::query(
        "INSERT INTO oauth_providers (id, name, issuer_url, client_id, client_secret) \
         VALUES (COALESCE($1, gen_random_uuid()), 'SSO', $2, $3, $4)",
    )
    .bind(provider_id)
    .bind(issuer)
    .bind(client_id)
    .bind(secret)
    .execute(pool)
    .await;
    match res {
        Ok(_) => tracing::info!("Seeded default OAuth provider from environment variables"),
        Err(e) => tracing::error!("Échec de la création du fournisseur OIDC par défaut : {e}"),
    }
}

/// Lit `OIDC_PROVIDER_ID` : vide → identifiant aléatoire ; sinon un UUID, qui fixe l'URL de redirection
/// (`<BASE_URL>/api/auth/callback/<id>`) avant le premier démarrage. Rend la valeur fautive en erreur.
fn parse_provider_id(value: &str) -> Result<Option<uuid::Uuid>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    uuid::Uuid::parse_str(value).map(Some).map_err(|_| value.to_string())
}

#[cfg(test)]
mod access_tests;
#[cfg(test)]
mod page_access_tests;
#[cfg(test)]
mod share_tests;
#[cfg(test)]
mod file_access_tests;

#[cfg(test)]
mod slides_collab_tests;
#[cfg(test)]
mod slides_api_tests;
#[cfg(test)]
mod github_tests;

#[cfg(test)]
mod tests {
    use super::parse_provider_id;

    #[test]
    fn provider_id_empty_means_random() {
        assert_eq!(parse_provider_id(""), Ok(None));
        assert_eq!(parse_provider_id("  "), Ok(None));
    }

    #[test]
    fn provider_id_accepts_uuid() {
        let id = parse_provider_id(" 0b6c1f0e-8a4e-4c1e-9d55-3f5a2b7c9e10 ").unwrap().unwrap();
        assert_eq!(id.to_string(), "0b6c1f0e-8a4e-4c1e-9d55-3f5a2b7c9e10");
    }

    #[test]
    fn provider_id_rejects_garbage() {
        assert_eq!(parse_provider_id("looty"), Err("looty".to_string()));
    }
}
