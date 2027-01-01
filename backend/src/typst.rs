//! Projets Typst : compilation, modèles de départ et paquets de l'instance (GLOSSARY : *Paquet Typst de l'instance*, ADR 0036).
//!
//! Sécurité : le contenu d'un projet n'est pas de confiance. Le document est compilé par `looty_typst` dans un processus à
//! part (le serveur se relance avec `typst-compile`), sans les secrets du serveur, sous l'utilisateur sans droits des outils
//! TeX dans l'image Docker, avec une mémoire et une durée limitées. Il n'a pas accès au réseau : un paquet absent est
//! téléchargé par le serveur, sur demande d'une personne qui peut modifier le projet, puis rangé dans `uploads/typst`.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Component, Path as FsPath, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::access::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::latex::{output_path, save_output, write_project, Job};
use crate::latex_packages::UNUSED_DAYS;
use crate::latex_plan::read_regular;
use crate::projects::{all_files, project_for, FileRow, Need, Project};
use crate::state::AppState;

pub(crate) const MAIN: &str = "main.typ";

static SLOTS: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(2, 6))));
/// Une compilation à la fois par projet, dans l'ordre des demandes : la plus récente écrit le PDF en dernier. Deux projets qui
/// partagent un verrou s'attendent, sans autre effet.
static TURNS: LazyLock<Vec<tokio::sync::Mutex<()>>> = LazyLock::new(|| (0..64).map(|_| tokio::sync::Mutex::new(())).collect());
/// Derniers résultats réussis (projet, empreinte, réponse) : plusieurs personnes sur un même document demandent la même
/// compilation à chaque pause de frappe, une seule la fait.
static DONE: Mutex<VecDeque<(Uuid, u64, Value)>> = Mutex::new(VecDeque::new());
const MAX_DONE: usize = 16;
#[cfg(not(test))]
const TIMEOUT: Duration = Duration::from_secs(30);
const QUEUE_TIMEOUT: Duration = Duration::from_secs(60);

const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_ARCHIVE: usize = 50 << 20;
const MAX_UNPACKED: u64 = 200 << 20;
const MAX_ENTRIES: usize = 10_000;

fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError::Internal(format!("typst: {e}"))
}

pub(crate) async fn compile(state: &AppState, user: &AuthUser, p: &Project, overrides: &HashMap<Uuid, String>) -> ApiResult<Value> {
    let main = p.settings["main"].as_str().unwrap_or(MAIN);
    let busy = || ApiError::bad_request("typst_busy");
    let wait = async {
        let turn = TURNS[(p.id.as_u128() % TURNS.len() as u128) as usize].lock().await;
        SLOTS.acquire().await.map(|slot| (turn, slot))
    };
    let _place = tokio::time::timeout(QUEUE_TIMEOUT, wait).await.map_err(|_| busy())?.map_err(|_| busy())?;
    let started = Instant::now();
    let files = all_files(state, p.id).await?;
    let print = fingerprint(&files, main, overrides);
    if let Some(done) = remembered(p.id, print).filter(|_| output_path(p.id).is_file()) {
        return Ok(done);
    }
    let job = Job::new().map_err(internal)?;
    if !write_project(&files, main, &job.src(), overrides).await? {
        return Err(ApiError::bad_request("typst_no_main"));
    }
    job.hand_over().map_err(internal)?;
    let report = run(&job, main).await?;
    let pdf = read_regular(&job.output()).filter(|b| !b.is_empty());
    drop(job);
    let ok = pdf.is_some();
    if let Some(pdf) = pdf {
        save_output(p.id, pdf).await?;
    }
    sqlx::query("UPDATE projects SET last_build_at = CASE WHEN $2 THEN NOW() ELSE last_build_at END, last_build_ok = $2 WHERE id = $1").bind(p.id).bind(ok).execute(&state.pool).await?;
    mark_used(state, &report.used).await?;
    let missing: Vec<Value> = report.missing.iter().map(|m| json!({ "file": m, "package": Spec::parse(m).map(|_| m) })).collect();
    let can_install = missing.iter().any(|m| !m["package"].is_null()) && enabled(state).await && project_for(state, user, p.id, Need::Write).await.is_ok();
    let answer = json!({
        "ok": ok,
        "pdf": ok,
        "engine": "typst",
        "duration_ms": started.elapsed().as_millis() as u64,
        "issues": report.issues,
        "missing": missing,
        "can_install": can_install,
        "positions": report.positions,
        "log": "",
    });
    remember(p.id, print, ok.then_some(&answer));
    Ok(answer)
}

/// Tout ce dont le PDF dépend, sauf les paquets (voir [`forget`]). La date compte : un document peut afficher celle du jour.
fn fingerprint(files: &[FileRow], main: &str, overrides: &HashMap<Uuid, String>) -> u64 {
    let mut h = DefaultHasher::new();
    (main, Utc::now().date_naive()).hash(&mut h);
    for f in files {
        let text = overrides.get(&f.id).or(f.content.as_ref()).filter(|_| f.blob_path.is_none());
        (&f.path, f.is_dir, &f.blob_path, text.map_or("", String::as_str)).hash(&mut h);
    }
    h.finish()
}

fn remembered(project: Uuid, print: u64) -> Option<Value> {
    DONE.lock().ok()?.iter().find(|(p, h, _)| (*p, *h) == (project, print)).map(|(_, _, v)| v.clone())
}

/// Un échec efface le résultat précédent : revenir au texte d'avant recompile, et le projet n'est plus marqué en erreur.
fn remember(project: Uuid, print: u64, answer: Option<&Value>) {
    let Ok(mut done) = DONE.lock() else { return };
    done.retain(|(p, _, _)| *p != project);
    while done.len() >= MAX_DONE {
        done.pop_front();
    }
    done.extend(answer.map(|a| (project, print, a.clone())));
}

/// Après le retrait d'un paquet : un document qui l'importe doit le dire à la prochaine compilation.
fn forget() {
    if let Ok(mut done) = DONE.lock() {
        done.clear();
    }
}

#[cfg(not(test))]
async fn run(job: &Job, main: &str) -> ApiResult<looty_typst::Report> {
    let mut cmd = job.isolated(&std::env::current_exe().map_err(internal)?);
    // Deux compilations à la fois au plus : chacune ne prend pas tous les cœurs du serveur.
    cmd.env("RAYON_NUM_THREADS", "2").arg(looty_typst::COMMAND).arg(job.src()).arg(main).arg(packages_dir()).arg(job.output());
    let child = cmd.spawn().map_err(internal)?;
    let out = tokio::time::timeout(TIMEOUT, child.wait_with_output()).await.map_err(|_| ApiError::bad_request("typst_timeout"))?.map_err(internal)?;
    if !out.status.success() {
        tracing::warn!("typst-compile: {} {}", out.status, String::from_utf8_lossy(&out.stderr).chars().take(2000).collect::<String>());
        return Err(ApiError::bad_request("typst_crashed"));
    }
    serde_json::from_slice(&out.stdout).map_err(internal)
}

/// L'exécutable des tests n'est pas le serveur : même compilation, dans le processus.
#[cfg(test)]
async fn run(job: &Job, main: &str) -> ApiResult<looty_typst::Report> {
    let (src, main, out) = (job.src(), main.to_string(), job.output());
    let work = std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
        let (pdf, report) = looty_typst::compile(&src, &main, &packages_dir());
        pdf.map(|b| std::fs::write(out, b)).transpose().map(|_| report)
    });
    tokio::task::spawn_blocking(move || work.unwrap().join().unwrap()).await.map_err(internal)?.map_err(internal)
}

/// `<espace de noms>/<nom>/<version>`. `preview` est rempli par [`install`] ; un administrateur peut déposer les siens dans
/// `local`. Chemin absolu : lu par un processus lancé depuis un autre dossier.
pub(crate) fn packages_dir() -> PathBuf {
    let base = PathBuf::from(crate::upload::UPLOAD_DIR).join("typst").join("packages");
    std::env::current_dir().map(|d| d.join(&base)).unwrap_or(base)
}

/// Dépôt des paquets : `TYPST_PACKAGE_REPOSITORY` (un miroir interne par exemple), sinon Typst Universe.
pub(crate) fn repository() -> String {
    std::env::var("TYPST_PACKAGE_REPOSITORY")
        .ok()
        .map(|r| r.trim().trim_end_matches('/').to_string())
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| "https://packages.typst.org".to_string())
}

async fn enabled(state: &AppState) -> bool {
    if state.demo {
        return false;
    }
    sqlx::query_scalar::<_, bool>("SELECT typst_install_enabled FROM global_settings WHERE id = 1").fetch_optional(&state.pool).await.ok().flatten().unwrap_or(true)
}

#[derive(Debug, Clone, PartialEq)]
struct Spec {
    name: String,
    version: String,
}

impl Spec {
    fn parse(s: &str) -> Option<Spec> {
        let (name, version) = s.strip_prefix("@preview/")?.split_once(':')?;
        Spec::new(name, version)
    }

    /// Nom et version finissent dans un chemin et une adresse : rien d'autre que la forme exacte de Typst Universe.
    fn new(name: &str, version: &str) -> Option<Spec> {
        let name_ok = name.len() <= 80 && name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
        let parts: Vec<&str> = version.split('.').collect();
        let version_ok = parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit()));
        (name_ok && version_ok).then(|| Spec { name: name.into(), version: version.into() })
    }

    fn dir(&self) -> PathBuf {
        packages_dir().join("preview").join(&self.name).join(&self.version)
    }
}

async fn download(spec: &Spec) -> ApiResult<Vec<u8>> {
    let failed = |e: String| {
        tracing::warn!("typst package {}:{}: {e}", spec.name, spec.version);
        ApiError::bad_request("typst_install_failed")
    };
    let http = reqwest::Client::builder().timeout(DOWNLOAD_TIMEOUT).build().map_err(internal)?;
    let url = format!("{}/preview/{}-{}.tar.gz", repository(), spec.name, spec.version);
    let r = http.get(url).send().await.map_err(|e| failed(e.to_string()))?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(ApiError::bad_request("typst_package_unknown"));
    }
    if !r.status().is_success() {
        return Err(failed(format!("HTTP {}", r.status())));
    }
    let mut out = Vec::new();
    let mut body = r.bytes_stream();
    while let Some(chunk) = body.next().await {
        out.extend_from_slice(&chunk.map_err(|e| failed(e.to_string()))?);
        if out.len() > MAX_ARCHIVE {
            return Err(ApiError::bad_request("typst_package_too_large"));
        }
    }
    Ok(out)
}

/// Décompresse un paquet : fichiers et dossiers ordinaires seulement, jamais hors de `target`.
fn unpack(archive: &[u8], target: &FsPath) -> std::io::Result<()> {
    let bad = |m: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, m.to_string());
    let mut left = MAX_UNPACKED;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for (n, entry) in tar.entries()?.enumerate() {
        let mut entry = entry?;
        if n >= MAX_ENTRIES {
            return Err(bad("too many files"));
        }
        let path = entry.path()?.into_owned();
        if !path.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
            return Err(bad("path outside the package"));
        }
        let path = target.join(path);
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            std::fs::create_dir_all(&path)?;
        } else if kind.is_file() {
            left = left.checked_sub(entry.size()).ok_or_else(|| bad("package too large"))?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::io::copy(&mut entry, &mut std::fs::File::create(&path)?)?;
        }
    }
    if !target.join("typst.toml").is_file() {
        return Err(bad("no typst.toml"));
    }
    Ok(())
}

/// Range un paquet à sa place d'un seul coup : une compilation en cours ne le voit jamais à moitié écrit.
fn store(archive: &[u8], target: &FsPath) -> std::io::Result<()> {
    let parent = target.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".tmp-{}", Uuid::new_v4()));
    let done = unpack(archive, &tmp).and_then(|_| std::fs::rename(&tmp, target));
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
        // Installé entre-temps par une autre personne.
        if target.is_dir() {
            return Ok(());
        }
    }
    done
}

#[derive(Deserialize)]
pub struct InstallReq {
    package: String,
}

pub async fn install(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>, Json(req): Json<InstallReq>) -> ApiResult<Json<Value>> {
    let (p, _) = project_for(&state, &user, id, Need::Write).await?;
    let spec = Spec::parse(req.package.trim()).filter(|_| p.kind == "typst").ok_or_else(|| ApiError::bad_request("invalid_value"))?;
    if !enabled(&state).await {
        return Err(ApiError::bad_request("typst_install_disabled"));
    }
    if !spec.dir().is_dir() {
        let archive = download(&spec).await?;
        let target = spec.dir();
        tokio::task::spawn_blocking(move || store(&archive, &target)).await.map_err(internal)?.map_err(|e| {
            tracing::warn!("typst package {}:{}: {e}", spec.name, spec.version);
            ApiError::bad_request("typst_install_failed")
        })?;
    }
    sqlx::query("INSERT INTO typst_packages (name, version, installed_by, project_id) VALUES ($1, $2, $3, $4) ON CONFLICT (name, version) DO NOTHING")
        .bind(&spec.name)
        .bind(&spec.version)
        .bind(user.id)
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "package": req.package.trim() })))
}

/// Note la dernière utilisation, à un jour près : une compilation suit chaque pause de frappe.
async fn mark_used(state: &AppState, packages: &[String]) -> ApiResult<()> {
    let (names, versions): (Vec<String>, Vec<String>) = packages.iter().filter_map(|p| Spec::parse(p)).map(|s| (s.name, s.version)).unzip();
    if names.is_empty() {
        return Ok(());
    }
    sqlx::query("UPDATE typst_packages SET last_used_at = NOW() WHERE (name, version) IN (SELECT * FROM UNNEST($1::text[], $2::text[])) AND last_used_at < NOW() - INTERVAL '1 day'")
        .bind(names)
        .bind(versions)
        .execute(&state.pool)
        .await?;
    Ok(())
}

#[derive(Serialize, sqlx::FromRow)]
pub struct InstalledPackage {
    name: String,
    version: String,
    installed_at: DateTime<Utc>,
    installed_by_name: Option<String>,
    project_name: Option<String>,
    last_used_at: DateTime<Utc>,
    unused: bool,
    #[sqlx(skip)]
    size: u64,
}

pub async fn admin_list(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Value>> {
    crate::admin::require_super_admin(&user)?;
    let mut rows: Vec<InstalledPackage> = sqlx::query_as(
        "SELECT t.name, t.version, t.installed_at, u.name AS installed_by_name, p.name AS project_name,
                t.last_used_at, t.last_used_at < NOW() - make_interval(days => $1) AS unused
         FROM typst_packages t LEFT JOIN users u ON u.id = t.installed_by LEFT JOIN projects p ON p.id = t.project_id
         ORDER BY t.installed_at DESC",
    )
    .bind(UNUSED_DAYS)
    .fetch_all(&state.pool)
    .await?;
    let rows = tokio::task::spawn_blocking(move || {
        for p in &mut rows {
            let dir = packages_dir().join("preview").join(&p.name).join(&p.version);
            p.size = crate::backup::walkdir(&dir).unwrap_or_default().iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
        }
        rows
    })
    .await
    .map_err(internal)?;
    Ok(Json(json!({ "packages": rows, "unused_days": UNUSED_DAYS })))
}

pub async fn admin_remove(State(state): State<AppState>, user: AuthUser, Path((name, version)): Path<(String, String)>) -> ApiResult<StatusCode> {
    crate::admin::require_super_admin(&user)?;
    let spec = Spec::new(&name, &version).ok_or_else(|| ApiError::bad_request("invalid_value"))?;
    remove(&state, &spec).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Les paquets posés à la main dans le dossier ne sont pas concernés.
pub async fn admin_clean(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Value>> {
    crate::admin::require_super_admin(&user)?;
    let unused: Vec<(String, String)> = sqlx::query_as("SELECT name, version FROM typst_packages WHERE last_used_at < NOW() - make_interval(days => $1)").bind(UNUSED_DAYS).fetch_all(&state.pool).await?;
    for (name, version) in &unused {
        // Un nom de la base redevient un chemin : même contrôle qu'à l'ajout.
        if let Some(spec) = Spec::new(name, version) {
            remove(&state, &spec).await?;
        }
    }
    Ok(Json(json!({ "removed": unused.len() })))
}

async fn remove(state: &AppState, spec: &Spec) -> ApiResult<()> {
    match tokio::fs::remove_dir_all(spec.dir()).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(internal(e)),
        _ => {}
    }
    forget();
    sqlx::query("DELETE FROM typst_packages WHERE name = $1 AND version = $2").bind(&spec.name).bind(&spec.version).execute(&state.pool).await?;
    Ok(())
}

/// Modèles de départ. Sans paquet externe : ils compilent aussi sur une instance sans accès à Internet.
pub(crate) fn template(template: &str, name: &str) -> Vec<(&'static str, String)> {
    let text: String = name.chars().filter(|c| !matches!(c, '\\' | '"')).collect();
    let bib = "@book{knuth1984,\n  author    = {Donald E. Knuth},\n  title     = {The TeXbook},\n  publisher = {Addison-Wesley},\n  year      = {1984}\n}\n";
    let head = format!("#let titre = \"{text}\"\n#set document(title: titre)\n#set text(lang: \"fr\", size: 11pt)\n");
    match template {
        "blank" => vec![(MAIN, String::new())],
        "slides" => vec![(
            MAIN,
            format!("{head}#set page(paper: \"presentation-16-9\", margin: 2cm, numbering: \"1\")\n#set text(size: 22pt)\n#show heading.where(level: 1): it => pagebreak(weak: true) + it\n\n#align(center + horizon)[\n  #text(size: 40pt, weight: \"bold\", titre)\n\n  #datetime.today().display(\"[day]/[month]/[year]\")\n]\n\n= Introduction\n\n- Premier point\n- Second point\n\n= Une formule\n\n$ integral_0^1 x^2 dif x = 1/3 $\n"),
        )],
        "letter" => vec![(
            MAIN,
            "#set page(paper: \"a4\", margin: 2.5cm)\n#set text(lang: \"fr\", size: 11pt)\n#set par(justify: true)\n\nPrénom Nom \\\nAdresse\n\n#align(right)[\n  Destinataire \\\n  Adresse\n]\n\n#v(1cm)\nMadame, Monsieur,\n\nTexte de la lettre.\n\nCordialement,\n\n#v(1cm)\n#align(right)[Prénom Nom]\n".into(),
        )],
        "report" => vec![
            (
                MAIN,
                format!("{head}#set page(paper: \"a4\", margin: 2.5cm, numbering: \"1\")\n#set par(justify: true)\n#set heading(numbering: \"1.1\")\n\n#align(center + horizon)[\n  #text(size: 24pt, weight: \"bold\", titre)\n\n  #datetime.today().display(\"[day]/[month]/[year]\")\n]\n#pagebreak()\n\n#outline()\n#pagebreak()\n\n#include \"chapitres/introduction.typ\"\n\n#bibliography(\"references.bib\")\n"),
            ),
            ("chapitres/introduction.typ", "= Introduction\n\nUn premier chapitre, avec une référence @knuth1984.\n".into()),
            ("references.bib", bib.into()),
        ],
        _ => vec![
            (
                MAIN,
                format!("{head}#set page(paper: \"a4\", margin: 2.5cm, numbering: \"1\")\n#set par(justify: true)\n#set heading(numbering: \"1.1\")\n\n#align(center)[\n  #text(size: 18pt, weight: \"bold\", titre)\n\n  #datetime.today().display(\"[day]/[month]/[year]\")\n]\n\n= Introduction\n\nVotre texte ici. Une formule : $e^(i pi) + 1 = 0$, et une référence @knuth1984.\n\n#bibliography(\"references.bib\")\n"),
            ),
            ("references.bib", bib.into()),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(files: &[(&str, &str)]) -> Vec<u8> {
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        for (path, text) in files {
            let mut h = tar::Header::new_gnu();
            // Nom écrit tel quel : `append_data` refuserait lui-même un `..`.
            h.as_gnu_mut().unwrap().name[..path.len()].copy_from_slice(path.as_bytes());
            h.set_size(text.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append(&h, text.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn only_universe_packages_are_accepted() {
        assert_eq!(Spec::parse("@preview/cetz:0.4.2"), Some(Spec { name: "cetz".into(), version: "0.4.2".into() }));
        for bad in ["cetz:0.4.2", "@local/cetz:0.4.2", "@preview/cetz", "@preview/cetz:0.4", "@preview/../x:1.0.0", "@preview/a/b:1.0.0", "@preview/x:1.0.0/..", "@preview/:1.0.0", "@preview/x:1..0"] {
            assert_eq!(Spec::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_package_is_stored_whole_or_not_at_all() {
        let root = std::env::temp_dir().join(format!("looty-typst-store-{}", Uuid::new_v4()));
        let ok = root.join("ok").join("1.0.0");
        store(&archive(&[("typst.toml", "[package]"), ("src/lib.typ", "#let x = 1")]), &ok).unwrap();
        assert_eq!(std::fs::read_to_string(ok.join("src/lib.typ")).unwrap(), "#let x = 1");
        for (name, files) in [("escape", vec![("typst.toml", "x"), ("../evil", "x")]), ("bare", vec![("lib.typ", "x")])] {
            let target = root.join(name).join("1.0.0");
            assert!(store(&archive(&files), &target).is_err());
            assert_eq!(std::fs::read_dir(root.join(name)).unwrap().count(), 0, "{name}");
        }
        assert!(store(b"not an archive", &root.join("junk").join("1.0.0")).is_err());
        assert!(!root.join("evil").exists() && !root.join("escape/evil").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[sqlx::test]
    async fn a_missing_package_is_added_by_someone_who_can_edit(pool: sqlx::PgPool) {
        let user = |name: &'static str| {
            let pool = pool.clone();
            async move {
                let id: Uuid = sqlx::query_scalar("INSERT INTO users (email, name) VALUES ($1, $1) RETURNING id").bind(name).fetch_one(&pool).await.unwrap();
                AuthUser { id, is_super_admin: false }
            }
        };
        let (ana, eve) = (user("ana@x.io").await, user("eve@x.io").await);
        let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('Cours') RETURNING id").fetch_one(&pool).await.unwrap();
        sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'owner')").bind(ws).bind(ana.id.to_string()).execute(&pool).await.unwrap();
        let state = AppState::new(pool.clone(), "http://localhost".into());
        let p = crate::projects::insert_project(&state, ws, ana.id, "typst", "Rapport", Some("blank")).await.unwrap();
        // Nom unique : le dossier des paquets est commun à tous les tests.
        let name = format!("p{}", Uuid::new_v4().simple());
        let spec = format!("@preview/{name}:1.0.0");
        sqlx::query("UPDATE project_files SET content = $2 WHERE project_id = $1").bind(p.id).bind(format!("#import \"{spec}\": hello\nTexte\n\n#hello()\n")).execute(&pool).await.unwrap();

        let body = archive(&[("typst.toml", &format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n")), ("lib.typ", "#let hello() = [Bonjour]\n")]);
        let repo = axum::Router::new().route(&format!("/preview/{name}-1.0.0.tar.gz"), axum::routing::get(move || async move { body }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        std::env::set_var("TYPST_PACKAGE_REPOSITORY", format!("http://{}/", listener.local_addr().unwrap()));
        tokio::spawn(async move { axum::serve(listener, repo).await.unwrap() });

        let compile = || crate::latex::compile(State(state.clone()), ana, Path(p.id), None);
        let install = |who: &AuthUser, package: &str| super::install(State(state.clone()), *who, Path(p.id), Json(InstallReq { package: package.into() }));
        let before = compile().await.unwrap().0;
        assert_eq!((&before["ok"], &before["can_install"], &before["missing"][0]["package"]), (&json!(false), &json!(true), &json!(spec)), "{before}");
        assert!(install(&eve, &spec).await.is_err(), "not a member");
        assert!(install(&ana, "@preview/absent:1.0.0").await.is_err());
        assert!(install(&ana, "@local/x:1.0.0").await.is_err());

        sqlx::query("UPDATE global_settings SET typst_install_enabled = FALSE").execute(&pool).await.unwrap();
        assert!(install(&ana, &spec).await.is_err(), "turned off by the administration");
        assert_eq!(compile().await.unwrap().0["can_install"], json!(false));
        sqlx::query("UPDATE global_settings SET typst_install_enabled = TRUE").execute(&pool).await.unwrap();

        let _ = install(&ana, &spec).await.unwrap();
        let after = compile().await.unwrap().0;
        assert_eq!((&after["ok"], &after["missing"]), (&json!(true), &json!([])), "{after}");
        assert!(after["positions"].as_array().is_some_and(|p| !p.is_empty()));

        let admin = AuthUser { id: ana.id, is_super_admin: true };
        let listed = || async { admin_list(State(state.clone()), admin).await.unwrap().0["packages"][0].clone() };
        let first = listed().await;
        assert_eq!((&first["name"], &first["unused"]), (&json!(name), &json!(false)));
        assert!(first["size"].as_u64().unwrap() > 0);

        let age = || sqlx::query("UPDATE typst_packages SET last_used_at = NOW() - INTERVAL '91 days'").execute(&pool);
        age().await.unwrap();
        assert_eq!(listed().await["unused"], json!(true));
        forget();
        let _ = compile().await.unwrap();
        assert_eq!(listed().await["unused"], json!(false), "a compilation that reads the package counts as a use");
        assert!(admin_clean(State(state.clone()), ana).await.is_err(), "administration only");
        assert_eq!(admin_clean(State(state.clone()), admin).await.unwrap().0["removed"], json!(0));
        age().await.unwrap();
        assert_eq!(admin_clean(State(state.clone()), admin).await.unwrap().0["removed"], json!(1));
        assert_eq!(compile().await.unwrap().0["can_install"], json!(true), "removed, and offered again");
        let _ = install(&ana, &spec).await.unwrap();

        assert!(admin_remove(State(state.clone()), ana, Path((name.clone(), "1.0.0".into()))).await.is_err());
        admin_remove(State(state.clone()), admin, Path((name.clone(), "1.0.0".into()))).await.unwrap();
        let removed = compile().await.unwrap().0;
        assert_eq!(removed["ok"], json!(false));
        assert!(crate::latex::output_path(p.id).is_file());
        let _ = std::fs::remove_dir_all(crate::latex::output_path(p.id).parent().unwrap());
        let _ = std::fs::remove_dir(packages_dir().join("preview").join(&name));
    }

    #[sqlx::test]
    async fn the_same_text_is_compiled_once_for_everyone(pool: sqlx::PgPool) {
        let id: Uuid = sqlx::query_scalar("INSERT INTO users (email, name) VALUES ('a@x.io', 'a') RETURNING id").fetch_one(&pool).await.unwrap();
        let ana = AuthUser { id, is_super_admin: false };
        let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('Cours') RETURNING id").fetch_one(&pool).await.unwrap();
        sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'owner')").bind(ws).bind(id.to_string()).execute(&pool).await.unwrap();
        let state = AppState::new(pool.clone(), "http://localhost".into());
        let p = crate::projects::insert_project(&state, ws, id, "typst", "Rapport", Some("blank")).await.unwrap();
        let file: Uuid = sqlx::query_scalar("SELECT id FROM project_files WHERE project_id = $1").bind(p.id).fetch_one(&pool).await.unwrap();
        let with = |text: &str| {
            let (state, p, overrides) = (state.clone(), &p, HashMap::from([(file, text.to_string())]));
            async move { compile(&state, &ana, p, &overrides).await.unwrap() }
        };
        let output = || std::fs::metadata(output_path(p.id)).unwrap().modified().unwrap();
        let last_ok = || async { sqlx::query_scalar::<_, Option<bool>>("SELECT last_build_ok FROM projects WHERE id = $1").bind(p.id).fetch_one(&pool).await.unwrap() };

        let first = with("= Un").await;
        let made = output();
        let same = futures::future::join_all((0..5).map(|_| with("= Un"))).await;
        assert!(same.iter().all(|r| *r == first) && output() == made);
        sqlx::query("UPDATE project_files SET content = '= Un' WHERE id = $1").bind(file).execute(&pool).await.unwrap();
        assert_eq!(compile(&state, &ana, &p, &HashMap::new()).await.unwrap(), first, "saved text and sent text are the same document");

        assert_eq!(with("#inconnu").await["ok"], json!(false));
        assert_eq!(last_ok().await, Some(false));
        assert_eq!(with("= Un").await["ok"], json!(true));
        assert_eq!(last_ok().await, Some(true), "back to the previous text: no longer in error");
        std::fs::remove_dir_all(output_path(p.id).parent().unwrap()).unwrap();
        assert_eq!(with("= Un").await["ok"], json!(true));
        assert!(output_path(p.id).is_file(), "a PDF that is gone is made again");
        let _ = std::fs::remove_dir_all(output_path(p.id).parent().unwrap());
    }

    #[tokio::test]
    async fn every_template_compiles_without_a_package() {
        for t in ["blank", "article", "report", "slides", "letter"] {
            let job = Job::new().unwrap();
            for (path, text) in template(t, "Éléments \"cités\" #1 \\ $x$") {
                let path = job.src().join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
            let report = run(&job, MAIN).await.unwrap();
            assert!(report.issues.is_empty(), "{t}: {:?}", report.issues);
            assert!(job.output().is_file(), "{t}");
        }
    }
}
