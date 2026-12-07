use looty_site::{app, Appearance, Config};
use std::path::PathBuf;

/// Variables : PORT (8080), WEB_DIR (./web), DATA_DIR (./data), UPLOAD_TOKEN (dépôts désactivés si absent), SITE_URL,
/// SITE_DEFAULT_THEME (nocturne), SITE_DEFAULT_ACCENT (indigo).
#[tokio::main(flavor = "current_thread")]
async fn main() {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "looty_site=info".into())).init();
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let cfg = Config {
        web: PathBuf::from(env("WEB_DIR").unwrap_or_else(|| "web".into())),
        data: PathBuf::from(env("DATA_DIR").unwrap_or_else(|| "data".into())),
        token: env("UPLOAD_TOKEN"),
        site_url: env("SITE_URL"),
        appearance: Appearance::from_values(env("SITE_DEFAULT_THEME").as_deref(), env("SITE_DEFAULT_ACCENT").as_deref()),
    };
    if cfg.token.is_none() {
        tracing::warn!("UPLOAD_TOKEN absent : les dépôts de fichiers sont désactivés");
    }
    let addr = format!("0.0.0.0:{}", env("PORT").unwrap_or_else(|| "8080".into()));
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("port");
    tracing::info!("site sur {addr}, thème par défaut {} / {}", cfg.appearance.theme, cfg.appearance.accent);
    axum::serve(listener, app(cfg)).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await.expect("serveur");
}
