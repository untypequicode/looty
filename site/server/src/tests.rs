use super::*;
use axum::http::Request;
use http_body_util::BodyExt;
use tower::ServiceExt;

fn cfg(dir: &std::path::Path) -> Config {
    std::fs::create_dir_all(dir.join("web")).unwrap();
    std::fs::write(dir.join("web/index.html"), "<h1>Looty</h1>").unwrap();
    std::fs::write(dir.join("web/404.html"), "<h1>404</h1>").unwrap();
    Config { web: dir.join("web"), data: dir.join("data"), token: Some("secret".into()), site_url: None, appearance: Appearance::default(), analytics: None }
}

fn tmp() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("looty-site-{}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

async fn call(app: &Router, req: Request<Body>) -> (StatusCode, HeaderMap, String) {
    let r = app.clone().oneshot(req).await.unwrap();
    let (s, h) = (r.status(), r.headers().clone());
    (s, h, String::from_utf8_lossy(&r.into_body().collect().await.unwrap().to_bytes()).into_owned())
}

fn put(path: &str, token: Option<&str>, body: &str) -> Request<Body> {
    let mut b = Request::builder().method("PUT").uri(path);
    if let Some(t) = token {
        b = b.header("authorization", format!("Bearer {t}"));
    }
    b.body(Body::from(body.to_string())).unwrap()
}

#[test]
fn safe_paths() {
    assert!(safe_rel("releases/android/looty-0.12.0.apk").is_some());
    assert!(safe_rel("apt/dists/stable/main/binary-amd64/Packages.gz").is_some());
    // Dépôt F-Droid : images localisées, nom suffixé du SHA-256 en base64 URL (avec « = »).
    for ok in [
        "fdroid/repo/icon.png",
        "fdroid/repo/io.github.untypequicode.looty/en-US/featureGraphic.png",
        "fdroid/repo/io.github.untypequicode.looty/en-US/featureGraphic_Qm-2_x8aB0kE9rWq5Zr1nT3yVd7cHsLw4uJf6gXo=.png",
        "fdroid/repo/io.github.untypequicode.looty/fr-FR/phoneScreenshots/1.png",
        "fdroid/repo/icons-640/io.github.untypequicode.looty.37.png",
    ] {
        assert!(safe_rel(ok).is_some(), "{ok} devrait être accepté");
    }
    for bad in ["", "releases", "other/x/y", "releases/../etc/passwd", "/releases/a/b", "releases/a/.hidden", "releases/a/b c", "releases/a/b;rm", "releases//a/b", "releases/a/b/c/d/e/f/g/h", "apt/x\\y", "fdroid/repo/a/..=/x", "fdroid/repo/a/=/../x", "fdroid/repo/a/b=c d"] {
        assert!(safe_rel(bad).is_none(), "{bad} devrait être refusé");
    }
}

#[tokio::test]
async fn upload_needs_the_token() {
    let d = tmp();
    let app = app(cfg(&d));
    assert_eq!(call(&app, put("/_upload/releases/android/a.apk", None, "x")).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(&app, put("/_upload/releases/android/a.apk", Some("wrong"), "x")).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(&app, put("/_upload/releases/android/a.apk", Some("secret"), "hello")).await.0, StatusCode::NO_CONTENT);
    assert_eq!(std::fs::read_to_string(d.join("data/releases/android/a.apk")).unwrap(), "hello");
    // chemin hors des dossiers publiés
    assert_eq!(call(&app, put("/_upload/web/index.html", Some("secret"), "x")).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(call(&app, put("/_upload/releases/android/..%2Fx", Some("secret"), "x")).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn uploads_disabled_without_a_token() {
    let d = tmp();
    let mut c = cfg(&d);
    c.token = None;
    let app = app(c);
    assert_eq!(call(&app, put("/_upload/releases/android/a.apk", Some("x"), "x")).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn latest_json_and_download_links() {
    let d = tmp();
    let app = app(cfg(&d));
    // rien publié : objet sans plateforme, téléchargement introuvable
    let (s, _, body) = call(&app, Request::get("/latest.json").header("host", "looty.test").body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["site"], "http://looty.test");
    assert_eq!(call(&app, Request::get("/download/android").body(Body::empty()).unwrap()).await.0, StatusCode::NOT_FOUND);
    // publication d'un APK et de sa fiche
    call(&app, put("/_upload/releases/android/looty-0.12.0.apk", Some("secret"), "APKDATA")).await;
    let meta = r#"{"version":"0.12.0","date":"2026-10-13","file":"looty-0.12.0.apk","sha256":"abc","size":7,"title":{"en":"T","fr":"T"},"notes":{"en":["n"],"fr":["n"]}}"#;
    assert_eq!(call(&app, put("/_upload/releases/android/latest.json", Some("secret"), meta)).await.0, StatusCode::NO_CONTENT);
    let req = Request::get("/latest.json").header("host", "looty.test").header("x-forwarded-proto", "https").body(Body::empty()).unwrap();
    let (_, h, body) = call(&app, req).await;
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["android"]["version"], "0.12.0");
    assert_eq!(v["android"]["url"], "https://looty.test/releases/android/looty-0.12.0.apk");
    assert_eq!(h[header::CACHE_CONTROL], "no-cache");
    // lien stable → redirection vers le dernier fichier ; le fichier est servi
    let (s, h, _) = call(&app, Request::get("/download/android").header("host", "looty.test").body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(h[header::LOCATION], "http://looty.test/releases/android/looty-0.12.0.apk");
    let (s, _, body) = call(&app, Request::get("/releases/android/looty-0.12.0.apk").body(Body::empty()).unwrap()).await;
    assert_eq!((s, body.as_str()), (StatusCode::OK, "APKDATA"));
    // une fiche qui désigne un chemin est ignorée
    let evil = r#"{"version":"9","file":"../../etc/passwd"}"#;
    call(&app, put("/_upload/releases/windows/latest.json", Some("secret"), evil)).await;
    let (_, _, body) = call(&app, Request::get("/latest.json").body(Body::empty()).unwrap()).await;
    assert!(serde_json::from_str::<Value>(&body).unwrap().get("windows").is_none());
}

#[tokio::test]
async fn pages_headers_and_listing() {
    let d = tmp();
    let app = app(cfg(&d));
    let (s, h, body) = call(&app, Request::get("/").body(Body::empty()).unwrap()).await;
    assert_eq!((s, body.as_str()), (StatusCode::OK, "<h1>Looty</h1>"));
    assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert!(h.contains_key(header::CONTENT_SECURITY_POLICY));
    assert_eq!(call(&app, Request::get("/nope").body(Body::empty()).unwrap()).await.0, StatusCode::NOT_FOUND);
    // Dossier sans « / » final : redirection permanente vers l'adresse canonique.
    std::fs::create_dir_all(d.join("web/features")).unwrap();
    std::fs::write(d.join("web/features/index.html"), "f").unwrap();
    let (s, h, _) = call(&app, Request::get("/features").body(Body::empty()).unwrap()).await;
    assert_eq!((s, h[header::LOCATION].to_str().unwrap()), (StatusCode::PERMANENT_REDIRECT, "/features/"));
    call(&app, put("/_upload/releases/android/b.apk", Some("secret"), "1")).await;
    call(&app, put("/_upload/releases/android/a.apk", Some("secret"), "1")).await;
    let ls = |tok: &str| Request::get("/_ls/releases/android").header("authorization", format!("Bearer {tok}")).body(Body::empty()).unwrap();
    let (s, _, body) = call(&app, ls("secret")).await;
    assert_eq!((s, body.as_str()), (StatusCode::OK, r#"["a.apk","b.apk"]"#));
    assert_eq!(call(&app, ls("nope")).await.0, StatusCode::UNAUTHORIZED);
    let del = Request::builder().method("DELETE").uri("/_upload/releases/android/a.apk").header("authorization", "Bearer secret").body(Body::empty()).unwrap();
    assert_eq!(call(&app, del).await.0, StatusCode::NO_CONTENT);
    assert!(!d.join("data/releases/android/a.apk").exists());
}

#[tokio::test]
async fn fdroid_repository_upload_and_serving() {
    let d = tmp();
    let app = app(cfg(&d));
    assert_eq!(call(&app, put("/_upload/fdroid/repo/index-v1.json", Some("secret"), "{}")).await.0, StatusCode::NO_CONTENT);
    assert_eq!(call(&app, put("/_upload/fdroid/repo/icons-640/io.github.untypequicode.looty.35.png", Some("secret"), "png")).await.0, StatusCode::NO_CONTENT);
    assert_eq!(call(&app, put("/_upload/fdroid/fingerprint.txt", Some("secret"), "ABCD")).await.0, StatusCode::NO_CONTENT);
    assert_eq!(call(&app, put("/_upload/fdroid/repo/index-v1.json", None, "{}")).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(&app, put("/_upload/fdroid/repo/..%2Fx", Some("secret"), "x")).await.0, StatusCode::BAD_REQUEST);
    let (s, _, body) = call(&app, Request::builder().uri("/fdroid/repo/index-v1.json").body(Body::empty()).unwrap()).await;
    assert_eq!((s, body.as_str()), (StatusCode::OK, "{}"));
    let (s, _, body) = call(&app, Request::builder().uri("/fdroid/fingerprint.txt").body(Body::empty()).unwrap()).await;
    assert_eq!((s, body.as_str()), (StatusCode::OK, "ABCD"));
    // _ls : l'intégration continue retire les anciens fichiers du dossier.
    let ls = Request::builder().uri("/_ls/fdroid/repo").header("authorization", "Bearer secret").body(Body::empty()).unwrap();
    assert_eq!(call(&app, ls).await.2, "[\"index-v1.json\"]");
}

#[test]
fn appearance_defaults_and_fallbacks() {
    assert_eq!(Appearance::from_values(None, None), Appearance { theme: "nocturne".into(), accent: "indigo".into() });
    assert_eq!(Appearance::from_values(Some("Sumi"), Some(" ORANGE ")), Appearance { theme: "sumi".into(), accent: "orange".into() });
    assert_eq!(Appearance::from_values(Some("theme-inconnu"), Some("rose")), Appearance::default());
    // Chaque thème et chaque accent connus sont acceptés tels quels.
    for th in THEMES {
        assert_eq!(Appearance::from_values(Some(th), Some("theme")).theme, th);
    }
    for ac in ACCENTS {
        assert_eq!(Appearance::from_values(None, Some(ac)).accent, ac);
    }
}

#[tokio::test]
async fn site_theme_script_carries_the_defaults() {
    let d = tmp();
    let mut c = cfg(&d);
    c.appearance = Appearance::from_values(Some("tampon"), Some("noir"));
    let app = app(c);
    let (s, h, body) = call(&app, Request::builder().uri("/site-theme.js").body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK);
    assert!(h[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/javascript"));
    assert_eq!(body.trim(), r#"window.LOOTY_SITE={theme:"tampon",accent:"noir"};"#);
    // Sans réglage : les valeurs intégrées.
    let app = app_default(&d);
    let (_, _, body) = call(&app, Request::builder().uri("/site-theme.js").body(Body::empty()).unwrap()).await;
    assert!(body.contains(r#"theme:"nocturne",accent:"indigo""#));
}

fn app_default(d: &std::path::Path) -> Router {
    app(cfg(d))
}

fn umami() -> Option<Analytics> {
    Analytics::from_values(Some("https://stats.example.org/script.js"), Some("1b2c3d4e-0000-4000-8000-abcdef012345"), None, None, Some("https://looty.example.org"))
}

#[test]
fn analytics_validation() {
    let a = umami().unwrap();
    assert_eq!(a.domains.as_deref(), Some("looty.example.org"));
    assert_eq!(a.script_origin(), "https://stats.example.org");
    assert_eq!(a.collect_origin(), "https://stats.example.org");
    // Absent ou incomplet : aucun suivi.
    assert!(Analytics::from_values(None, None, None, None, None).is_none());
    assert!(Analytics::from_values(Some("https://s.example.org/script.js"), None, None, None, None).is_none());
    assert!(Analytics::from_values(None, Some("abc"), None, None, None).is_none());
    // Valeurs invalides ou dangereuses : refusées.
    let id = Some("abc-123");
    let url = Some("https://s.example.org/script.js");
    assert!(Analytics::from_values(Some("http://s.example.org/script.js"), id, None, None, None).is_none());
    assert!(Analytics::from_values(Some("http://localhost:3000/script.js"), id, None, None, None).is_some());
    assert!(Analytics::from_values(Some("ftp://s.example.org/x.js"), id, None, None, None).is_none());
    assert!(Analytics::from_values(Some("https://s.example.org/\"></script><script>x"), id, None, None, None).is_none());
    assert!(Analytics::from_values(Some("https://user@s.example.org/x.js"), id, None, None, None).is_none());
    assert!(Analytics::from_values(Some("pas une adresse"), id, None, None, None).is_none());
    assert!(Analytics::from_values(url, Some("a\"</script>"), None, None, None).is_none());
    assert!(Analytics::from_values(url, id, Some("https://c.example.org'; x"), None, None).is_none());
    assert!(Analytics::from_values(url, id, None, Some("a.org,\"b"), None).is_none());
    let b = Analytics::from_values(url, id, Some("https://c.example.org"), Some("a.org, b.org"), Some("https://x.org")).unwrap();
    assert_eq!((b.domains.as_deref(), b.collect_origin().as_str()), (Some("a.org,b.org"), "https://c.example.org"));
}

#[tokio::test]
async fn site_theme_script_with_analytics() {
    let d = tmp();
    let mut c = cfg(&d);
    c.analytics = umami();
    let app = app(c);
    let (_, _, body) = call(&app, Request::builder().uri("/site-theme.js").body(Body::empty()).unwrap()).await;
    assert!(body.starts_with("window.LOOTY_SITE={theme:\"nocturne\",accent:\"indigo\"};\n"));
    assert!(body.contains(r#"["src","https://stats.example.org/script.js"]"#));
    assert!(body.contains(r#"["data-website-id","1b2c3d4e-0000-4000-8000-abcdef012345"]"#));
    assert!(body.contains(r#"["data-domains","looty.example.org"]"#));
    assert!(body.contains(r#"["data-do-not-track","true"]"#));
    // Sans suivi : exactement le script d'apparence.
    let (_, _, body) = call(&app_default(&d), Request::builder().uri("/site-theme.js").body(Body::empty()).unwrap()).await;
    assert_eq!(body, "window.LOOTY_SITE={theme:\"nocturne\",accent:\"indigo\"};\n");
}

#[tokio::test]
async fn csp_mentions_umami_only_when_enabled() {
    let d = tmp();
    let req = || Request::builder().uri("/healthz").body(Body::empty()).unwrap();
    let (_, h, _) = call(&app_default(&d), req()).await;
    let base = h[header::CONTENT_SECURITY_POLICY].to_str().unwrap().to_string();
    assert!(!base.contains("stats.example.org") && !base.contains("connect-src"));
    let mut c = cfg(&d);
    c.analytics = umami();
    let (_, h, _) = call(&app(c), req()).await;
    let csp = h[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(csp.contains("'wasm-unsafe-eval' https://stats.example.org;"));
    assert!(csp.ends_with("connect-src 'self' https://stats.example.org"));
}
