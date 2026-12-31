//! Looty pour le bureau (Linux et Windows) : fenêtre, barre système, service de fond et proxy local.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod latex;
mod latex_plan;
mod offline;
mod present;
mod proxy;
#[cfg(windows)]
mod selfupdate;
mod service;
mod shortcuts;
mod tray;

use std::sync::{Arc, Mutex};
use tauri::{
    tray::{TrayIcon, TrayIconBuilder},
    webview::DownloadEvent,
    AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_opener::OpenerExt;
use url::Url;

use service::{french, Service, TrayState};

fn tr(fr: &'static str, en: &'static str) -> &'static str {
    if french() { fr } else { en }
}

/// État partagé de l'interface native.
struct Native {
    tray: Mutex<Option<TrayIcon>>,
    last_state: Mutex<TrayState>,
    service: Mutex<Option<Arc<Service>>>,
}

/// Affiche et met au premier plan la fenêtre principale.
pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn navigate_local(app: &AppHandle, path: &str) {
    let proxy = app.state::<proxy::Shared>();
    if let (Some(w), Ok(url)) = (app.get_webview_window("main"), Url::parse(&format!("{}{}", proxy.local_origin(), path))) {
        let _ = w.navigate(url);
    }
}

/// Ouvre une page de Looty dans la fenêtre principale.
pub fn open_path(app: &AppHandle, path: &str) {
    show_main(app);
    navigate_local(app, path);
}

/// Règles de navigation de la fenêtre :
/// - l'application locale : autorisée ;
/// - le serveur Looty lui-même (retour SSO, lien copié depuis le site) : ramené en local ;
/// - pendant une connexion SSO : toutes les pages de la chaîne (fournisseur, fournisseur
///   externe comme GitHub…) restent dans la fenêtre — elles partagent ainsi leurs cookies,
///   sinon le fournisseur refuse le retour (« User Agent does not correspond ») ;
/// - tout autre site : ouvert dans le navigateur par défaut.
fn on_navigation(app: &AppHandle, url: &Url) -> bool {
    let allowed = decide_navigation(app, url);
    // Sans la requête : elle peut contenir le secret d'amorçage ou un code de connexion.
    tracing::debug!("navigation {}{} -> {}", url.origin().ascii_serialization(), url.path(), if allowed { "allow" } else { "redirect/external" });
    allowed
}

fn decide_navigation(app: &AppHandle, url: &Url) -> bool {
    let proxy = app.state::<proxy::Shared>();
    if matches!(url.scheme(), "about" | "blob" | "data") {
        return true;
    }
    if url.origin().ascii_serialization() == proxy.local_origin() {
        // De retour dans Looty : la connexion est terminée (ou abandonnée).
        if !url.path().starts_with("/api/auth/") && !url.path().starts_with("/__looty/sso") {
            proxy.end_sign_in();
        }
        return true;
    }
    if let Some(server) = proxy.server() {
        if url.origin() == server.origin() {
            let mut path = url.path().to_string();
            if let Some(q) = url.query() {
                path = format!("{path}?{q}");
            }
            if let Some(f) = url.fragment() {
                path = format!("{path}#{f}");
            }
            let app = app.clone();
            tauri::async_runtime::spawn(async move { navigate_local(&app, &path) });
            return false;
        }
    }
    if proxy.signing_in() && matches!(url.scheme(), "http" | "https") {
        return true;
    }
    if matches!(url.scheme(), "http" | "https" | "mailto") {
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
    false
}

/// Action demandée en ligne de commande (premier lancement ou instance déjà ouverte).
enum Action {
    Show,
    QuickAdd,
    /// `--new-task [titre]` : ajout rapide, titre déjà rempli.
    NewTask(Option<String>),
    /// Entrée du menu de la barre système (`--inbox`, `--my-tasks`).
    Menu(&'static str),
    Open(String),
}

/// Lien `looty://w/<espace>/doc/<page>` ou `--open /w/…` → chemin interne.
/// N'importe quel site peut déclencher un lien looty:// : seules les pages de Looty
/// sont acceptées (jamais l'API, la déconnexion ou les pages internes de l'application).
fn safe_path(raw: &str) -> Option<String> {
    let path = match raw.strip_prefix("looty://") {
        Some(rest) => format!("/{}", rest.trim_start_matches('/')),
        None => raw.to_string(),
    };
    let route = path.split(['?', '#']).next().unwrap_or("");
    let ok = path.starts_with("/w/")
        && !route.contains("..")
        && !route.contains("//")
        && route.chars().all(|c| c.is_ascii_alphanumeric() || "/-_.".contains(c))
        && path.len() < 2048;
    ok.then_some(path)
}

fn action_from(args: &[String]) -> Action {
    let mut it = args.iter().skip(1).peekable();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--quick-add" => return Action::QuickAdd,
            "--new-task" => return Action::NewTask(it.next_if(|t| !t.starts_with("--")).map(|t| t.chars().take(255).collect())),
            "--inbox" => return Action::Menu("inbox"),
            "--my-tasks" => return Action::Menu("my-tasks"),
            "--open" => {
                if let Some(p) = it.next().and_then(|p| safe_path(p)) {
                    return Action::Open(p);
                }
            }
            s if s.starts_with("looty://") => {
                if let Some(p) = safe_path(s) {
                    return Action::Open(p);
                }
                tracing::warn!("ignored looty:// link (only Looty pages can be opened)");
            }
            _ => {}
        }
    }
    Action::Show
}

fn run_action(app: &AppHandle, action: Action) {
    match action {
        Action::Show => show_main(app),
        Action::QuickAdd => open_quick_add(app, None),
        Action::NewTask(title) => open_quick_add(app, title.as_deref()),
        Action::Menu(id) => on_tray_menu(app, id),
        Action::Open(path) => open_path(app, &path),
    }
}

fn notifications_on(app: &AppHandle) -> bool {
    app.state::<proxy::Shared>().config.read().map(|c| c.notifications).unwrap_or(true)
}

/// Notifications de l'application (menu de la barre système ou réglages de la page).
fn set_notifications(app: &AppHandle, on: bool) {
    {
        let proxy = app.state::<proxy::Shared>();
        let mut cfg = proxy.config.write().unwrap();
        cfg.notifications = on;
        let _ = cfg.save();
    }
    if let Some(s) = service(app) {
        *s.notifications_enabled.lock().unwrap() = on;
    }
    refresh_tray(app);
}

fn refresh_tray(app: &AppHandle) {
    let native = app.state::<Native>();
    let state = native.last_state.lock().unwrap().clone();
    let tray_icon = native.tray.lock().unwrap().clone();
    if let Some(t) = tray_icon {
        tray::apply(app, &t, &state, tray::autostart_enabled(), notifications_on(app));
    }
}

fn service(app: &AppHandle) -> Option<Arc<Service>> {
    app.state::<Native>().service.lock().unwrap().clone()
}

fn on_tray_menu(app: &AppHandle, id: &str) {
    match id {
        "open" => show_main(app),
        "inbox" | "my-tasks" => {
            let suffix = if id == "inbox" { "inbox" } else { "my-tasks" };
            let ws = app.state::<Native>().last_state.lock().unwrap().workspace.clone();
            match ws {
                Some(w) => open_path(app, &format!("/w/{w}/{suffix}")),
                None => open_path(app, "/"),
            }
        }
        "new-task" => open_quick_add(app, None),
        "server" => open_path(app, "/__looty/setup"),
        "notifications" => set_notifications(app, !notifications_on(app)),
        "ask-download" => {
            if let Ok(mut cfg) = app.state::<proxy::Shared>().config.write() {
                cfg.ask_download_location = !cfg.ask_download_location;
                let _ = cfg.save();
            }
            refresh_tray(app);
        }
        "autostart" => {
            if let Err(e) = tray::set_autostart(!tray::autostart_enabled()) {
                tracing::warn!("autostart: {e}");
            }
            refresh_tray(app);
        }
        "quit" => app.exit(0),
        other => {
            if let Some(path) = other.strip_prefix("open-task|") {
                open_path(app, path);
            } else if let Some(task) = other.strip_prefix("done-task|") {
                mark_task_done(app, task.to_string());
            }
        }
    }
}

/// Termine une tâche (même règle que l'interface : validation par personne comprise).
pub fn mark_task_done(app: &AppHandle, task: String) {
    if let Some(svc) = service(app) {
        tauri::async_runtime::spawn(async move {
            svc.put_json(&format!("/api/boards/tasks/{task}/toggle_validation"), serde_json::json!({})).await;
            svc.refresh_soon();
        });
    }
}

/// Petite fenêtre d'ajout rapide de tâche.
fn open_quick_add(app: &AppHandle, title: Option<&str>) {
    if let Some(w) = app.get_webview_window("quick-add") {
        if let Some(t) = title {
            let _ = w.eval(format!("document.getElementById('title').value = {}", serde_json::Value::String(t.into())));
        }
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let proxy = app.state::<proxy::Shared>();
    let Ok(mut url) = Url::parse(&format!("{}/__looty/quick-add", proxy.local_origin())) else { return };
    if let Some(t) = title {
        url.query_pairs_mut().append_pair("title", t);
    }
    let nav = app.clone();
    let _ = WebviewWindowBuilder::new(app, "quick-add", WebviewUrl::External(url))
        .title(tr("Nouvelle tâche — Looty", "New task — Looty"))
        .inner_size(460.0, 210.0)
        .resizable(false)
        .always_on_top(true)
        .center()
        .on_navigation(move |u| u.origin().ascii_serialization() == nav.state::<proxy::Shared>().local_origin())
        .build();
}

/// Fenêtre du site Moodle officiel (cookies gardés : la session CAS reste ouverte).
/// En connexion (`login`), la redirection finale de Moodle vers `moodlemobile://token=…`
/// est interceptée : la clé part vers la fenêtre principale, qui connecte le compte.
fn open_moodle_window(app: &AppHandle, url: &str, login: bool) {
    let Ok(target) = Url::parse(url) else { return };
    if let Some(w) = app.get_webview_window("moodle") {
        let _ = w.navigate(target);
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let nav = app.clone();
    let built = WebviewWindowBuilder::new(app, "moodle", WebviewUrl::External(target))
        .title(if login { tr("Connexion à Moodle — Looty", "Moodle sign-in — Looty") } else { "Moodle — Looty" })
        .inner_size(1180.0, 820.0)
        .min_inner_size(380.0, 480.0)
        .on_navigation(move |u| moodle_navigation(&nav, u))
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .build();
    if let Ok(w) = built {
        enable_spellcheck(&w);
    }
}

/// Moniteurs du système et plan de répartition (présentateur sur l'écran de la fenêtre principale).
fn present_plan(app: &AppHandle) -> Option<(Vec<tauri::Monitor>, present::Plan)> {
    let monitors = app.available_monitors().ok()?;
    let mons: Vec<present::Mon> = monitors.iter().map(|m| present::Mon { x: m.position().x, y: m.position().y, w: m.size().width, h: m.size().height }).collect();
    let current = app.get_webview_window("main").and_then(|w| {
        let (p, s) = (w.outer_position().ok()?, w.outer_size().ok()?);
        present::monitor_at(&mons, p.x + (s.width / 2) as i32, p.y + (s.height / 2) as i32)
    });
    let primary = app.primary_monitor().ok().flatten().and_then(|pm| mons.iter().position(|m| m.x == pm.position().x && m.y == pm.position().y));
    let plan = present::plan(&mons, current, primary)?;
    Some((monitors, plan))
}

/// Ouvre le public (plein écran sur un second écran) et la vue présentateur. Renvoie `true` si le public
/// est sur un second écran ; sinon seule la vue présentateur s'ouvre (en fenêtre) et la page affiche le
/// diaporama sur place.
fn open_present_windows(app: &AppHandle, audience: &str, presenter: &str) -> bool {
    close_present_windows(app);
    let origin = app.state::<proxy::Shared>().local_origin();
    let plan = present_plan(app);
    let build = |label: &str, path: &str, title: &str| {
        let url = Url::parse(&format!("{origin}{path}")).ok()?;
        let nav = app.clone();
        WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
            .title(title)
            .inner_size(1200.0, 800.0)
            .min_inner_size(380.0, 300.0)
            .on_navigation(move |u| u.origin().ascii_serialization() == nav.state::<proxy::Shared>().local_origin())
            .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
            .build()
            .ok()
    };
    let Some(pw) = build("present-presenter", presenter, tr("Vue présentateur — Looty", "Presenter view — Looty")) else { return false };
    let mut dual = false;
    if let Some((monitors, p)) = &plan {
        let _ = pw.set_position(tauri::PhysicalPosition::new(monitors[p.presenter].position().x + 40, monitors[p.presenter].position().y + 40));
        if let Some(i) = p.audience {
            if let Some(aw) = build("present-audience", audience, "Looty") {
                let _ = aw.set_position(*monitors[i].position());
                let _ = aw.set_fullscreen(true);
                dual = true;
            }
        }
    }
    let _ = pw.set_focus();
    dual
}

fn close_present_windows(app: &AppHandle) {
    for label in ["present-audience", "present-presenter"] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.close();
        }
    }
}

fn moodle_navigation(app: &AppHandle, url: &Url) -> bool {
    match url.scheme() {
        "http" | "https" | "about" | "blob" | "data" => true,
        // Clé de l'application mobile : jamais affichée, transmise à Looty.
        "moodlemobile" | "web+looty" => {
            tracing::info!("moodle sign-in finished");
            let link = serde_json::to_string(url.as_str()).unwrap_or_default();
            let app = app.clone();
            let _ = app.clone().run_on_main_thread(move || {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.eval(format!("window.dispatchEvent(new CustomEvent('looty:moodle-token', {{ detail: {link} }}))"));
                }
                if let Some(w) = app.get_webview_window("moodle") {
                    let _ = w.close();
                }
                show_main(&app);
            });
            false
        }
        "mailto" => {
            let _ = app.opener().open_url(url.as_str(), None::<&str>);
            false
        }
        _ => false,
    }
}

/// Correcteur orthographique de WebKitGTK (désactivé par défaut) : langue du système,
/// plus le français et l'anglais (dictionnaires hunspell installés via enchant).
#[cfg(target_os = "linux")]
fn enable_spellcheck(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|wv| {
        use webkit2gtk::{WebContextExt, WebViewExt};
        let Some(ctx) = wv.inner().context() else { return };
        let mut langs: Vec<String> = Vec::new();
        for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(v) = std::env::var(var) {
                for part in v.split(':') {
                    let code = part.split(['.', '@']).next().unwrap_or("").to_string();
                    if code.len() >= 2 && code != "C" && code != "POSIX" && !langs.contains(&code) {
                        langs.push(code);
                    }
                }
            }
        }
        for l in ["fr_FR", "en_US"] {
            if !langs.iter().any(|x| x == l) {
                langs.push(l.into());
            }
        }
        let refs: Vec<&str> = langs.iter().map(String::as_str).collect();
        ctx.set_spell_checking_enabled(true);
        ctx.set_spell_checking_languages(&refs);
    });
}

/// Appels : getUserMedia (micro, caméra) sur WebKitGTK. Le moteur refuse tout sans réponse de l'application ;
/// on accepte le micro et la caméra uniquement pour la page du proxy local (l'interface de Looty), jamais pour
/// un autre site. Le partage d'écran (getDisplayMedia) n'est pas pris en charge : refusé.
#[cfg(target_os = "linux")]
fn enable_media(window: &tauri::WebviewWindow, origin: String) {
    let _ = window.with_webview(move |wv| {
        use webkit2gtk::{PermissionRequestExt, SettingsExt, UserMediaPermissionRequest, UserMediaPermissionRequestExt, WebViewExt};
        use gtk::prelude::Cast;
        let view = wv.inner();
        if let Some(settings) = WebViewExt::settings(&view) {
            settings.set_enable_media_stream(true);
            settings.set_enable_webrtc(true);
        }
        view.connect_permission_request(move |view, request| {
            let Some(media) = request.downcast_ref::<UserMediaPermissionRequest>() else { return false };
            let here = view.uri().and_then(|u| Url::parse(u.as_str()).ok()).map(|u| u.origin().ascii_serialization());
            let allowed = here.as_deref() == Some(origin.as_str()) && (media.is_for_audio_device() || media.is_for_video_device());
            if allowed { request.allow() } else { request.deny() }
            true
        });
    });
}

/// Windows : WebView2 demande lui-même (invite système) ; rien à faire.
#[cfg(not(target_os = "linux"))]
fn enable_media(_window: &tauri::WebviewWindow, _origin: String) {}

/// Windows : WebView2 a son propre correcteur orthographique.
#[cfg(not(target_os = "linux"))]
fn enable_spellcheck(_window: &tauri::WebviewWindow) {}

/// Sans les schémas GSettings de GTK, la fenêtre de fichiers ferait planter le processus :
/// dans ce cas, enregistrement direct dans Téléchargements.
#[cfg(target_os = "linux")]
fn file_chooser_available() -> bool {
    let ok = gtk::gio::SettingsSchemaSource::default().and_then(|s| s.lookup("org.gtk.Settings.FileChooser", true)).is_some();
    if !ok {
        tracing::warn!("GTK file chooser schema missing: saving to the Downloads folder");
    }
    ok
}

/// Windows : la fenêtre « Enregistrer sous » du système est toujours disponible.
#[cfg(windows)]
fn file_chooser_available() -> bool {
    true
}

#[cfg(not(any(target_os = "linux", windows)))]
fn file_chooser_available() -> bool {
    false
}

/// Fenêtre « Enregistrer sous » native (portail XDG si disponible). Appelée sur le fil
/// principal GTK (signal de WebKit) : `run()` tourne une boucle imbriquée.
#[cfg(target_os = "linux")]
fn ask_save_path(app: &AppHandle, dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    use gtk::prelude::*;
    let parent = app.get_webview_window("main").and_then(|w| w.gtk_window().ok());
    let dialog = gtk::FileChooserNative::new(Some(tr("Enregistrer le fichier", "Save file")), parent.as_ref(), gtk::FileChooserAction::Save, Some(tr("Enregistrer", "Save")), Some(tr("Annuler", "Cancel")));
    dialog.set_do_overwrite_confirmation(true);
    let _ = dialog.set_current_folder(dir);
    dialog.set_current_name(name);
    let res = dialog.run();
    let path = if res == gtk::ResponseType::Accept { dialog.filename() } else { None };
    dialog.destroy();
    path
}

/// Windows : fenêtre « Enregistrer sous » du système (confirmation d'écrasement comprise).
#[cfg(windows)]
fn ask_save_path(app: &AppHandle, dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title(tr("Enregistrer le fichier", "Save file")).set_directory(dir).set_file_name(name);
    if let Some(w) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&w);
    }
    dialog.save_file()
}

#[cfg(not(any(target_os = "linux", windows)))]
fn ask_save_path(_app: &AppHandle, _dir: &std::path::Path, _name: &str) -> Option<std::path::PathBuf> {
    None
}

/// Téléchargements (exports, pièces jointes) : « Enregistrer sous » ou dossier
/// Téléchargements avec un nom unique.
fn on_download(app: &AppHandle, event: DownloadEvent<'_>) -> bool {
    match event {
        DownloadEvent::Requested { url, destination } => {
            let dir = dirs::download_dir().unwrap_or_else(|| dirs::home_dir().unwrap_or_default());
            let suggested = destination
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .filter(|n| !n.is_empty())
                .or_else(|| url.path_segments().and_then(|mut s| s.next_back().map(str::to_string)).filter(|n| !n.is_empty()))
                .unwrap_or_else(|| "download".into());
            let (stem, ext) = match suggested.rsplit_once('.') {
                Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
                _ => (suggested.clone(), String::new()),
            };
            let ask = app.state::<proxy::Shared>().config.read().map(|c| c.ask_download_location).unwrap_or(true);
            if ask && file_chooser_available() {
                // Annuler la fenêtre annule le téléchargement.
                return match ask_save_path(app, &dir, &suggested) {
                    Some(p) => {
                        *destination = p;
                        true
                    }
                    None => false,
                };
            }
            let mut target = dir.join(&suggested);
            let mut i = 1;
            while target.exists() {
                target = dir.join(format!("{stem} ({i}){ext}"));
                i += 1;
            }
            let _ = std::fs::create_dir_all(&dir);
            *destination = target;
            true
        }
        DownloadEvent::Finished { path, success, .. } => {
            if let Some(path) = path {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let body = if success { format!("{} {name}", tr("Enregistré :", "Saved:")) } else { format!("{} {name}", tr("Échec du téléchargement :", "Download failed:")) };
                let folder = path.parent().map(|p| p.to_path_buf());
                let app = app.clone();
                let actions: Vec<(&str, &str)> = if success && folder.is_some() { vec![("default", tr("Ouvrir le dossier", "Open folder"))] } else { vec![] };
                tray::toast("Looty", &body, &actions, move |a| {
                    if a == "default" {
                        if let Some(f) = &folder {
                            let _ = app.opener().open_path(f.to_string_lossy(), None::<&str>);
                        }
                    }
                });
            }
            true
        }
        _ => true,
    }
}

/// Journal : stderr + fichier quotidien (3 jours) dans ~/.local/state/looty/ (sinon dossier de données).
fn init_logging() -> Option<tracing_appender::non_blocking::WorkerGuard> {
    use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter, Layer};
    let filter = || EnvFilter::try_from_default_env().unwrap_or_else(|_| "looty=info,looty_desktop=info,warn".into());
    let file = dirs::state_dir().or_else(dirs::data_dir).map(|d| d.join("looty")).and_then(|d| {
        std::fs::create_dir_all(&d).ok()?;
        let appender = tracing_appender::rolling::Builder::new().rotation(tracing_appender::rolling::Rotation::DAILY).filename_prefix("looty.log").max_log_files(3).build(&d).ok()?;
        Some(tracing_appender::non_blocking(appender))
    });
    let stderr = fmt::layer().with_writer(std::io::stderr).with_filter(filter());
    match file {
        Some((writer, guard)) => {
            let file_layer = fmt::layer().with_ansi(false).with_writer(writer).with_filter(filter());
            tracing_subscriber::registry().with(stderr).with(file_layer).init();
            Some(guard)
        }
        None => {
            tracing_subscriber::registry().with(stderr).init();
            None
        }
    }
}

fn main() {
    let _log_guard = init_logging();
    // Pilote NVIDIA propriétaire : le rendu DMA-BUF de WebKitGTK donne une fenêtre vide.
    #[cfg(target_os = "linux")]
    if std::path::Path::new("/proc/driver/nvidia").exists() && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    // Barres de défilement flottantes de GTK : WebKitGTK les peint après toute la page, donc par-dessus
    // les menus et panneaux ouverts (#514). Des barres classiques, fines (base.css), restent dessous.
    #[cfg(target_os = "linux")]
    if std::env::var_os("GTK_OVERLAY_SCROLLING").is_none() {
        std::env::set_var("GTK_OVERLAY_SCROLLING", "0");
    }
    // Lancement à l'ouverture de session (--hidden) ou ajout rapide : sans la fenêtre.
    let args: Vec<String> = std::env::args().collect();
    let first_action = action_from(&args);
    let start_hidden = args.iter().any(|a| a == "--hidden") || matches!(first_action, Action::QuickAdd | Action::NewTask(_));
    // Clé de chiffrement de la session (trousseau système), avant de lire la session.
    // Lecture en parallèle : on n'attend le résultat que dans load_jar (dans setup).
    std::thread::spawn(|| {
        if config::init_session_key() {
            tracing::info!("session encrypted with a key from the system keyring");
        }
    });

    let builder = tauri::Builder::default()
        // Une seule instance : relancer l'application ramène la fenêtre existante.
        // Les arguments (lien looty://, --quick-add…) sont transmis à l'instance ouverte.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| run_action(app, action_from(&argv))))
        .plugin(tauri_plugin_opener::init());
    // Mises à jour automatiques : Windows seulement (Linux passe par apt).
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    builder
        .setup(move |app| {
            let cfg = config::Config::load();
            let notifications = cfg.notifications;
            let shortcuts_on = cfg.global_shortcuts;
            let jar = config::load_jar();
            config::migrate_plain_session(&jar);
            let proxy = tauri::async_runtime::block_on(proxy::start(cfg, jar))?;
            if let Action::Open(path) = &first_action {
                *proxy.initial_path.lock().unwrap() = Some(path.clone());
            }
            let boot: Url = proxy.boot_url().parse()?;
            let handle = app.handle().clone();
            app.manage(Native { tray: Mutex::new(None), last_state: Mutex::new(TrayState::default()), service: Mutex::new(None) });
            if shortcuts_on {
                shortcuts::start(handle.clone());
            }

            let (open_handle, done_handle, qa_handle, moodle_handle) = (handle.clone(), handle.clone(), handle.clone(), handle.clone());
            let notif_set_handle = handle.clone();
            let _ = proxy.hooks.set(proxy::Hooks {
                open_url: Box::new(move |url| {
                    // Tests automatisés (débogage uniquement) : navigateur imposé.
                    if cfg!(debug_assertions) {
                        if let Ok(cmd) = std::env::var("LOOTY_OPEN_WITH") {
                            let _ = std::process::Command::new(cmd).arg(url).spawn();
                            return;
                        }
                    }
                    let _ = open_handle.opener().open_url(url, None::<&str>);
                }),
                // Connexion terminée dans le navigateur : la fenêtre revient au premier plan.
                signed_in: Box::new(move || {
                    let h = done_handle.clone();
                    let _ = done_handle.run_on_main_thread(move || {
                        show_main(&h);
                        if let Some(s) = service(&h) {
                            s.refresh_soon();
                        }
                    });
                }),
                // Modifications hors ligne synchronisées : notification (refus compris).
                synced: Box::new({
                    let h = handle.clone();
                    move |sent, refused| {
                        if sent == 0 && refused == 0 {
                            return;
                        }
                        let body = match (sent, refused, french()) {
                            (s, 0, true) => format!("{s} modification(s) faite(s) hors ligne synchronisée(s)."),
                            (s, 0, false) => format!("{s} offline change(s) synced."),
                            (0, r, true) => format!("{r} modification(s) hors ligne refusée(s) par le serveur."),
                            (0, r, false) => format!("{r} offline change(s) refused by the server."),
                            (s, r, true) => format!("{s} modification(s) synchronisée(s), {r} refusée(s) par le serveur."),
                            (s, r, false) => format!("{s} change(s) synced, {r} refused by the server."),
                        };
                        tray::notify(&h, service::OsNotification { title: "Looty".into(), body, path: "/".into(), done_task: None });
                    }
                }),
                open_moodle: Box::new(move |url, login| {
                    let h = moodle_handle.clone();
                    let _ = moodle_handle.run_on_main_thread(move || open_moodle_window(&h, &url, login));
                }),
                open_present: Box::new({
                    let h = handle.clone();
                    move |audience, presenter| {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let h2 = h.clone();
                        let _ = h.run_on_main_thread(move || {
                            let _ = tx.send(open_present_windows(&h2, &audience, &presenter));
                        });
                        rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap_or(false)
                    }
                }),
                close_present: Box::new({
                    let h = handle.clone();
                    move || {
                        let h2 = h.clone();
                        let _ = h.run_on_main_thread(move || close_present_windows(&h2));
                    }
                }),
                notifications_set: Box::new(move |on| {
                    let h = notif_set_handle.clone();
                    let _ = notif_set_handle.run_on_main_thread(move || set_notifications(&h, on));
                }),
                quick_add_closed: Box::new(move |created| {
                    let h = qa_handle.clone();
                    let _ = qa_handle.run_on_main_thread(move || {
                        if let Some(w) = h.get_webview_window("quick-add") {
                            let _ = w.close();
                        }
                        if let Some(title) = created {
                            if let Some(s) = service(&h) {
                                s.refresh_soon();
                            }
                            if let Some(w) = h.get_webview_window("main") {
                                let _ = w.eval("window.dispatchEvent(new CustomEvent('looty:refresh'))");
                            }
                            let body = format!("{} {title}", tr("Tâche créée :", "Task created:"));
                            tray::notify(&h, service::OsNotification { title: "Looty".into(), body, path: "/".into(), done_task: None });
                        }
                    });
                }),
            });
            let proxy_state = proxy.clone();
            app.manage(proxy);

            let nav_handle = handle.clone();
            let popup_handle = handle.clone();
            let dl_handle = handle.clone();
            let wipe_origin = proxy_state.local_origin();
            let main_window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(boot))
                .title("Looty")
                .inner_size(1280.0, 820.0)
                .min_inner_size(380.0, 480.0)
                .visible(!start_hidden)
                .on_navigation(move |url| on_navigation(&nav_handle, url))
                // Liens « nouvel onglet » : même règles, jamais de seconde fenêtre.
                .on_new_window(move |url, _features| {
                    if on_navigation(&popup_handle, &url) {
                        let app = popup_handle.clone();
                        let path = format!("{}{}", url.path(), url.query().map(|q| format!("?{q}")).unwrap_or_default());
                        tauri::async_runtime::spawn(async move { navigate_local(&app, &path) });
                    }
                    tauri::webview::NewWindowResponse::Deny
                })
                .on_download(move |_webview, event| on_download(&dl_handle, event))
                // Après une déconnexion ou un changement de serveur : copies locales des documents supprimées.
                .on_page_load(move |w, load| {
                    let local = load.url().origin().ascii_serialization() == wipe_origin;
                    if local && load.event() == tauri::webview::PageLoadEvent::Finished && config::document_wipe_pending() {
                        let _ = w.eval(config::WIPE_DOCUMENTS_JS);
                    }
                })
                .build()?;
            enable_spellcheck(&main_window);
            enable_media(&main_window, proxy_state.local_origin());

            // Barre système
            let menu_handle = handle.clone();
            match TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().cloned().expect("icon"))
                .tooltip("Looty")
                .menu(&tray::build_menu(&handle, &TrayState::default(), tray::autostart_enabled(), notifications)?)
                .on_menu_event(move |_app, ev| on_tray_menu(&menu_handle, ev.id().as_ref()))
                .build(app)
            {
                Ok(t) => *app.state::<Native>().tray.lock().unwrap() = Some(t),
                Err(e) => tracing::warn!("tray icon unavailable: {e}"),
            }

            // Service de fond (temps réel, notifications, état de la barre système)
            let (tray_handle, notif_handle, focus_handle) = (handle.clone(), handle.clone(), handle.clone());
            let svc = Service::start(
                proxy_state,
                service::Ui {
                    tray: Box::new(move |state| {
                        let h = tray_handle.clone();
                        let _ = tray_handle.run_on_main_thread(move || {
                            *h.state::<Native>().last_state.lock().unwrap() = state;
                            refresh_tray(&h);
                        });
                    }),
                    notify: Box::new(move |n| tray::notify(&notif_handle, n)),
                    window_focused: Box::new(move || {
                        focus_handle.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false))
                    }),
                },
                notifications,
            );
            *app.state::<Native>().service.lock().unwrap() = Some(svc);
            #[cfg(windows)]
            selfupdate::start(handle.clone());
            match &first_action {
                Action::QuickAdd => open_quick_add(&handle, None),
                Action::NewTask(title) => open_quick_add(&handle, title.as_deref()),
                _ => {}
            }
            // Tests automatisés (débogage uniquement) : connexion Moodle lancée au démarrage.
            if cfg!(debug_assertions) {
                if let Ok(u) = std::env::var("LOOTY_TEST_MOODLE_LOGIN") {
                    let h = handle.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_secs(12));
                        let h2 = h.clone();
                        let _ = h.run_on_main_thread(move || open_moodle_window(&h2, &u, true));
                    });
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() != "main" {
                    return;
                }
                let close_to_tray = window.state::<proxy::Shared>().config.read().map(|c| c.close_to_tray).unwrap_or(true);
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Looty");
}
