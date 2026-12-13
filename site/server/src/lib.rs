//! Serveur du site de Looty : pages statiques (Astro), fichiers publiés (`/releases`, `/apt`),
//! métadonnées de mise à jour (`/latest.json`), liens de téléchargement stables (`/download/<plateforme>`)
//! et dépôt des fichiers par l'intégration continue (`PUT /_upload/…`, protégé par un jeton).
//!
//! Volontairement petit : un seul fil d'exécution, pas de base de données, tout est dans `DATA_DIR`.

use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::{get, put},
    Json, Router,
};
use futures_util::TryStreamExt;
use serde_json::{json, Value};
use std::path::{Component, PathBuf};
use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tower_http::{
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

/// Plateformes publiées (dossier `releases/<plateforme>/`), dans l'ordre de `latest.json`.
pub const PLATFORMS: [&str; 3] = ["android", "linux", "windows"];
/// Taille maximale d'un fichier déposé.
const MAX_UPLOAD: u64 = 1 << 30;

#[derive(Clone)]
pub struct Config {
    /// Pages du site (sortie d'Astro).
    pub web: PathBuf,
    /// Fichiers publiés : `releases/…` et `apt/…`.
    pub data: PathBuf,
    /// Jeton des dépôts de fichiers ; absent = dépôts désactivés.
    pub token: Option<String>,
    /// Adresse publique du site (https://…), pour les liens absolus ; sinon déduite de la requête.
    pub site_url: Option<String>,
    /// Thème et accent proposés aux visiteurs qui n'ont encore rien choisi (SITE_DEFAULT_THEME, SITE_DEFAULT_ACCENT).
    pub appearance: Appearance,
    /// Suivi d'audience Umami, facultatif (UMAMI_SCRIPT_URL, UMAMI_WEBSITE_ID…) ; absent = aucun suivi.
    pub analytics: Option<Analytics>,
}

/// Thèmes et accents connus (mêmes identifiants que l'application : frontend/app/utils/appearance.ts).
pub const THEMES: [&str; 10] = ["nocturne", "sumi", "grille", "metro", "cocon", "riso", "surligneur", "departs", "tampon", "graphite"];
pub const ACCENTS: [&str; 7] = ["theme", "indigo", "orange", "bleu", "vert", "jaune", "noir"];

/// Apparence par défaut du site, lue au démarrage ; appliquée sans reconstruire les pages (voir `/site-theme.js`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub theme: String,
    pub accent: String,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance { theme: "nocturne".into(), accent: "indigo".into() }
    }
}

impl Appearance {
    /// Valeurs brutes de l'environnement : une valeur inconnue est signalée dans le journal et remplacée par la valeur
    /// intégrée, jamais une erreur.
    pub fn from_values(theme: Option<&str>, accent: Option<&str>) -> Self {
        let d = Appearance::default();
        let pick = |name: &str, value: Option<&str>, known: &[&str], fallback: &str| match value.map(|v| v.trim().to_lowercase()) {
            None => fallback.to_string(),
            Some(v) if known.contains(&v.as_str()) => v,
            Some(v) => {
                tracing::warn!("{name}={v:?} inconnu : repli sur {fallback:?}");
                fallback.to_string()
            }
        };
        Appearance { theme: pick("SITE_DEFAULT_THEME", theme, &THEMES, &d.theme), accent: pick("SITE_DEFAULT_ACCENT", accent, &ACCENTS, &d.accent) }
    }

    /// Petit script lu avant le premier affichage (balise <script src> dans l'en-tête des pages).
    pub fn script(&self) -> String {
        format!("window.LOOTY_SITE={{theme:{:?},accent:{:?}}};\n", self.theme, self.accent)
    }
}

/// Suivi d'audience Umami : adresse du script, identifiant du site, collecte et domaines facultatifs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Analytics {
    pub script_url: String,
    pub website_id: String,
    pub host_url: Option<String>,
    pub domains: Option<String>,
}

/// Origine (`https://hôte[:port]`) d'une adresse http(s) valide, sinon `None`.
/// https exigé, sauf pour localhost / 127.0.0.1. Ni identifiants, ni caractères hors d'un usage courant.
fn url_origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let (authority, path) = match rest.find('/') {
        Some(i) => rest.split_at(i),
        None => (rest, ""),
    };
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if !is_hostname(host) || port.is_some_and(|p| p.is_empty() || p.len() > 5 || !p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    if !path.chars().all(|c| c.is_ascii_alphanumeric() || "/._~%+=?&-".contains(c)) {
        return None;
    }
    if scheme == "http" && host != "localhost" && host != "127.0.0.1" {
        return None;
    }
    Some(format!("{scheme}://{authority}"))
}

fn is_hostname(h: &str) -> bool {
    !h.is_empty() && h.len() <= 253 && h.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
}

impl Analytics {
    /// Valeurs brutes de l'environnement : actif seulement si l'adresse du script et l'identifiant sont donnés et valides ;
    /// une valeur invalide est signalée dans le journal et désactive le suivi, jamais une erreur.
    pub fn from_values(script_url: Option<&str>, website_id: Option<&str>, host_url: Option<&str>, domains: Option<&str>, site_url: Option<&str>) -> Option<Analytics> {
        fn clean(v: Option<&str>) -> Option<&str> {
            v.map(str::trim).filter(|v| !v.is_empty())
        }
        let (script_url, website_id) = match (clean(script_url), clean(website_id)) {
            (Some(u), Some(i)) => (u, i),
            (None, None) => return None,
            _ => {
                tracing::warn!("UMAMI_SCRIPT_URL et UMAMI_WEBSITE_ID vont ensemble : suivi d'audience désactivé");
                return None;
            }
        };
        if url_origin(script_url).is_none() {
            tracing::warn!("UMAMI_SCRIPT_URL invalide (https://… attendu) : suivi d'audience désactivé");
            return None;
        }
        if website_id.len() > 64 || !website_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            tracing::warn!("UMAMI_WEBSITE_ID invalide : suivi d'audience désactivé");
            return None;
        }
        let host_url = clean(host_url);
        if host_url.is_some_and(|h| url_origin(h).is_none()) {
            tracing::warn!("UMAMI_HOST_URL invalide (https://… attendu) : suivi d'audience désactivé");
            return None;
        }
        // Sans UMAMI_DOMAINS : l'hôte de SITE_URL, pour ne pas compter les visites d'un autre domaine (aperçus, copies).
        let domains = match clean(domains) {
            Some(d) => {
                let list: Vec<&str> = d.split(',').map(str::trim).filter(|x| !x.is_empty()).collect();
                if list.is_empty() || !list.iter().all(|x| is_hostname(x)) {
                    tracing::warn!("UMAMI_DOMAINS invalide (noms de domaine séparés par des virgules) : suivi d'audience désactivé");
                    return None;
                }
                Some(list.join(","))
            }
            None => clean(site_url).and_then(url_origin).and_then(|o| {
                let host = o.split_once("://")?.1;
                Some(host.split(':').next()?.to_string())
            }),
        };
        Some(Analytics { script_url: script_url.into(), website_id: website_id.into(), host_url: host_url.map(Into::into), domains })
    }

    /// Origine du script (autorisée dans `script-src`).
    pub fn script_origin(&self) -> String {
        url_origin(&self.script_url).unwrap_or_default()
    }

    /// Origine où partent les mesures (autorisée dans `connect-src`).
    pub fn collect_origin(&self) -> String {
        self.host_url.as_deref().and_then(url_origin).unwrap_or_else(|| self.script_origin())
    }

    /// Chargeur du script Umami : une instruction, valeurs encodées en JSON (jamais collées telles quelles).
    pub fn loader(&self) -> String {
        let j = |v: &str| serde_json::to_string(v).unwrap_or_else(|_| "\"\"".into());
        let mut attrs = vec![format!("[\"src\",{}]", j(&self.script_url)), format!("[\"data-website-id\",{}]", j(&self.website_id))];
        if let Some(h) = &self.host_url {
            attrs.push(format!("[\"data-host-url\",{}]", j(h)));
        }
        if let Some(d) = &self.domains {
            attrs.push(format!("[\"data-domains\",{}]", j(d)));
        }
        attrs.push("[\"data-do-not-track\",\"true\"]".into());
        format!("(function(s){{[{}].forEach(function(a){{s.setAttribute(a[0],a[1])}});s.defer=true;document.head.appendChild(s)}})(document.createElement(\"script\"));\n", attrs.join(","))
    }
}

/// En-tête CSP : fixe, complété par l'origine d'Umami quand le suivi est actif.
fn csp_value(analytics: Option<&Analytics>) -> HeaderValue {
    const BASE: &str = "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; base-uri 'none'; form-action 'none'";
    let fixed = HeaderValue::from_static(BASE);
    let Some(a) = analytics else { return fixed };
    let csp = BASE.replace("'wasm-unsafe-eval';", &format!("'wasm-unsafe-eval' {};", a.script_origin())) + &format!("; connect-src 'self' {}", a.collect_origin());
    HeaderValue::from_str(&csp).unwrap_or(fixed)
}

type Shared = Arc<Config>;

pub fn app(cfg: Config) -> Router {
    let cfg: Shared = Arc::new(cfg);
    let nosniff = SetResponseHeaderLayer::if_not_present(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    let referrer = SetResponseHeaderLayer::if_not_present(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    let frame = SetResponseHeaderLayer::if_not_present(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    let csp = SetResponseHeaderLayer::if_not_present(header::CONTENT_SECURITY_POLICY, csp_value(cfg.analytics.as_ref()));
    let short_cache = SetResponseHeaderLayer::if_not_present(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=300"));
    let files_cache = SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=3600"));
    let page = ServeDir::new(&cfg.web).precompressed_br().precompressed_gzip().not_found_service(ServeFile::new(cfg.web.join("404.html")));
    Router::new()
        .route("/latest.json", get(latest))
        .route("/download/{platform}", get(download))
        .route("/_upload/{*path}", put(upload).delete(remove))
        .route("/_ls/{*dir}", get(list))
        .route("/site-theme.js", get(site_theme))
        .route("/healthz", get(|| async { "ok" }))
        .nest_service("/releases", ServeDir::new(cfg.data.join("releases")).precompressed_gzip().layer_files_cache(files_cache.clone()))
        .nest_service("/apt", ServeDir::new(cfg.data.join("apt")).layer_files_cache(files_cache))
        // Dépôt F-Droid de Looty (index et APK) : cache court, l'index change à chaque version.
        .nest_service("/fdroid", ServeDir::new(cfg.data.join("fdroid")))
        // Fichiers dont le nom change avec le contenu (CSS, polices) : cache d’un an ; captures d’écran : un jour.
        .nest_service("/_astro", ServeDir::new(cfg.web.join("_astro")).precompressed_br().precompressed_gzip().layer_files_cache(SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable"))))
        .nest_service("/shots", ServeDir::new(cfg.web.join("shots")).layer_files_cache(SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=86400"))))
        .fallback_service(page)
        .layer(short_cache)
        .layer(nosniff)
        .layer(referrer)
        .layer(frame)
        .layer(csp)
        .layer(axum::middleware::from_fn(permanent_slash_redirect))
        .with_state(cfg)
}

/// Une page demandée sans « / » final (/features) est redirigée vers /features/ : redirection permanente (308) et non
/// temporaire (307, celle de ServeDir), pour que les moteurs de recherche ne gardent que l'adresse canonique. Les liens
/// stables /download/… restent temporaires.
async fn permanent_slash_redirect(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let path = req.uri().path().to_string();
    let mut res = next.run(req).await;
    if res.status() == StatusCode::TEMPORARY_REDIRECT && res.headers().get(header::LOCATION).and_then(|l| l.to_str().ok()).is_some_and(|l| l.split('?').next() == Some(&format!("{path}/"))) {
        *res.status_mut() = StatusCode::PERMANENT_REDIRECT;
    }
    res
}

/// Petit confort : applique un en-tête de cache à un service de fichiers.
trait LayerFilesCache: Sized {
    fn layer_files_cache(self, l: SetResponseHeaderLayer<HeaderValue>) -> tower_http::set_header::SetResponseHeader<Self, HeaderValue>;
}
impl<S> LayerFilesCache for S {
    fn layer_files_cache(self, l: SetResponseHeaderLayer<HeaderValue>) -> tower_http::set_header::SetResponseHeader<Self, HeaderValue> {
        use tower::Layer as _;
        l.layer(self)
    }
}

// ---------------------------------------------------------------------------------------------
// Chemins et jeton
// ---------------------------------------------------------------------------------------------

/// Chemin relatif sûr dans `DATA_DIR` : sous `releases/`, `apt/` ou `fdroid/` (dépôt F-Droid), composants simples uniquement (« = » admis : fdroid nomme les images <nom>_<sha256 base64 URL>.png, avec le remplissage « = »).
pub fn safe_rel(path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.len() > 240 || path.contains("//") || path.ends_with('/') {
        return None;
    }
    let p = PathBuf::from(path);
    let mut depth = 0;
    for (i, c) in p.components().enumerate() {
        match c {
            Component::Normal(n) => {
                let n = n.to_str()?;
                if n.starts_with('.') || n.is_empty() || !n.chars().all(|ch| ch.is_ascii_alphanumeric() || "._+~=-".contains(ch)) {
                    return None;
                }
                if i == 0 && !["releases", "apt", "fdroid"].contains(&n) {
                    return None;
                }
                depth += 1;
            }
            _ => return None,
        }
    }
    (2..=8).contains(&depth).then_some(p)
}

fn authorized(cfg: &Config, headers: &HeaderMap) -> Result<(), StatusCode> {
    let Some(token) = cfg.token.as_deref().filter(|t| !t.is_empty()) else { return Err(StatusCode::NOT_FOUND) };
    let given = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or("");
    // Comparaison en temps constant.
    let (a, b) = (token.as_bytes(), given.as_bytes());
    let mut diff = (a.len() ^ b.len()) as u8 | (a.len() != b.len()) as u8;
    for i in 0..a.len().min(b.len()) {
        diff |= a[i] ^ b[i];
    }
    if diff == 0 { Ok(()) } else { Err(StatusCode::UNAUTHORIZED) }
}

// ---------------------------------------------------------------------------------------------
// Dépôt de fichiers (intégration continue)
// ---------------------------------------------------------------------------------------------

async fn upload(State(cfg): State<Shared>, Path(path): Path<String>, headers: HeaderMap, body: Body) -> Result<StatusCode, StatusCode> {
    authorized(&cfg, &headers)?;
    let rel = safe_rel(&path).ok_or(StatusCode::BAD_REQUEST)?;
    if headers.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).is_some_and(|n| n > MAX_UPLOAD) {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let dest = cfg.data.join(&rel);
    let dir = dest.parent().ok_or(StatusCode::BAD_REQUEST)?;
    tokio::fs::create_dir_all(dir).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // Écriture dans un fichier temporaire puis renommage : un téléchargement ne voit jamais un fichier à moitié écrit.
    let tmp = dir.join(format!(".{}.part", dest.file_name().and_then(|n| n.to_str()).unwrap_or("f")));
    let mut file = tokio::fs::File::create(&tmp).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut stream = body.into_data_stream().map_err(|_| std::io::Error::other("lecture"));
    let mut total: u64 = 0;
    while let Some(chunk) = stream.try_next().await.map_err(|_| StatusCode::BAD_REQUEST)? {
        total += chunk.len() as u64;
        if total > MAX_UPLOAD {
            drop(file);
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        file.write_all(&chunk).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    file.flush().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    drop(file);
    tokio::fs::rename(&tmp, &dest).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    tracing::info!("déposé {} ({} octets)", rel.display(), total);
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(State(cfg): State<Shared>, Path(path): Path<String>, headers: HeaderMap) -> Result<StatusCode, StatusCode> {
    authorized(&cfg, &headers)?;
    let rel = safe_rel(&path).ok_or(StatusCode::BAD_REQUEST)?;
    match tokio::fs::remove_file(cfg.data.join(&rel)).await {
        Ok(()) => {
            tracing::info!("supprimé {}", rel.display());
            Ok(StatusCode::NO_CONTENT)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(StatusCode::NO_CONTENT),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

/// Noms des fichiers d'un dossier (pour que l'intégration continue retire les anciens paquets).
async fn list(State(cfg): State<Shared>, Path(dir): Path<String>, headers: HeaderMap) -> Result<Json<Vec<String>>, StatusCode> {
    authorized(&cfg, &headers)?;
    // « releases/android » : deux composants au moins, comme pour un fichier.
    let rel = safe_rel(&format!("{}/x", dir.trim_end_matches('/'))).ok_or(StatusCode::BAD_REQUEST)?;
    let dir = cfg.data.join(rel.parent().ok_or(StatusCode::BAD_REQUEST)?);
    let mut out = Vec::new();
    if let Ok(mut rd) = tokio::fs::read_dir(&dir).await {
        while let Ok(Some(e)) = rd.next_entry().await {
            if e.file_type().await.map(|t| t.is_file()).unwrap_or(false) {
                if let Some(n) = e.file_name().to_str().filter(|n| !n.starts_with('.')) {
                    out.push(n.to_string());
                }
            }
        }
    }
    out.sort();
    Ok(Json(out))
}

// ---------------------------------------------------------------------------------------------
// Dernières versions
// ---------------------------------------------------------------------------------------------

/// Apparence par défaut du site : script minuscule, sans mise en cache longue (le réglage peut changer au redémarrage).
async fn site_theme(State(cfg): State<Shared>) -> Response {
    let mut script = cfg.appearance.script();
    if let Some(a) = &cfg.analytics {
        script.push_str(&a.loader());
    }
    ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, "public, max-age=300")], script).into_response()
}

/// Adresse publique : `SITE_URL`, sinon déduite de l'hôte de la requête (derrière un proxy : X-Forwarded-*).
fn base_url(cfg: &Config, headers: &HeaderMap) -> String {
    if let Some(u) = &cfg.site_url {
        return u.trim_end_matches('/').to_string();
    }
    let h = |n: &str| headers.get(n).and_then(|v| v.to_str().ok()).map(|v| v.split(',').next().unwrap_or("").trim().to_string());
    let proto = h("x-forwarded-proto").filter(|p| p == "http" || p == "https").unwrap_or_else(|| "http".into());
    let host = h("x-forwarded-host").or_else(|| h("host")).filter(|x| x.chars().all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c))).unwrap_or_else(|| "localhost".into());
    format!("{proto}://{host}")
}

/// Fiche d'une plateforme (`releases/<plateforme>/latest.json`, déposée par l'intégration continue) + adresse du fichier.
async fn platform(cfg: &Config, name: &str, base: &str) -> Option<Value> {
    let raw = tokio::fs::read_to_string(cfg.data.join("releases").join(name).join("latest.json")).await.ok()?;
    let mut v: Value = serde_json::from_str(&raw).ok()?;
    let file = v.get("file")?.as_str()?.to_string();
    // Nom de fichier simple seulement (jamais de chemin) : la fiche ne peut pas désigner autre chose qu'un fichier du dossier.
    if file.contains('/') || file.starts_with('.') || safe_rel(&format!("releases/{name}/{file}")).is_none() {
        return None;
    }
    v["url"] = Value::String(format!("{base}/releases/{name}/{file}"));
    Some(v)
}

async fn latest(State(cfg): State<Shared>, headers: HeaderMap) -> Response {
    let base = base_url(&cfg, &headers);
    let mut out = serde_json::Map::new();
    for p in PLATFORMS {
        if let Some(v) = platform(&cfg, p, &base).await {
            out.insert(p.to_string(), v);
        }
    }
    out.insert("site".into(), json!(base));
    ([(header::CACHE_CONTROL, "no-cache")], Json(Value::Object(out))).into_response()
}

async fn download(State(cfg): State<Shared>, Path(p): Path<String>, headers: HeaderMap) -> Response {
    let name = match p.as_str() {
        "deb" | "debian" | "ubuntu" => "linux",
        other => other,
    };
    if !PLATFORMS.contains(&name) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match platform(&cfg, name, &base_url(&cfg, &headers)).await.and_then(|v| v["url"].as_str().map(str::to_string)) {
        Some(url) => ([(header::CACHE_CONTROL, "no-cache")], Redirect::temporary(&url)).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests;
