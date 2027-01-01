//! Paquets LaTeX de l'instance (GLOSSARY : *Paquet LaTeX de l'instance*, ADR 0025).
//!
//! Un projet qui demande un fichier absent du TeX Live de l'image (`File `x.sty' not found`) peut faire ajouter
//! le paquet TeX Live qui le contient. Les paquets vont dans une arborescence TeX propre à l'instance, dans le
//! dossier des fichiers (`uploads/latex/texmf`), installée par `tlmgr --usermode` depuis le dépôt TeX Live de
//! la même année que celui de l'image : ils survivent aux mises à jour de l'image et servent à tous les projets.
//!
//! Sécurité : seuls des noms de paquet TeX Live sont acceptés, depuis le dépôt officiel (ou `LATEX_TLMGR_REPOSITORY`) ;
//! une installation à la fois ; l'administration peut couper la fonction et retirer un paquet.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use uuid::Uuid;

use crate::access::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::projects::{project_for, Need};
use crate::state::AppState;

const SEARCH_TIMEOUT: Duration = Duration::from_secs(90);
const INSTALL_TIMEOUT: Duration = Duration::from_secs(600);
/// Jours sans qu'aucune compilation ne lise un paquet, LaTeX ou Typst, avant que l'administration propose de le retirer.
pub(crate) const UNUSED_DAYS: i32 = 90;

/// Une seule commande `tlmgr` à la fois (elle réécrit la base de l'arborescence).
static TLMGR: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(|| tokio::sync::Mutex::new(()));
/// Fichier → paquet déjà cherché (`None` : dans aucun paquet).
static RESOLVED: LazyLock<Mutex<HashMap<String, Option<String>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Dossier de l'instance pour LaTeX : `uploads/latex` (chemin absolu, lu par TeX depuis un autre dossier).
fn root() -> PathBuf {
    let base = PathBuf::from(crate::upload::UPLOAD_DIR).join("latex");
    std::env::current_dir().map(|d| d.join(&base)).unwrap_or(base)
}

/// Arborescence des paquets ajoutés (`TEXMFHOME` des compilations).
pub(crate) fn texmf_home() -> PathBuf {
    root().join("texmf")
}

/// Cartes de polices régénérées après l'ajout d'un paquet de polices (`TEXMFVAR` des compilations, s'il existe).
pub(crate) fn texmf_var() -> PathBuf {
    root().join("texmf-var")
}

fn find(bin: &str) -> Option<PathBuf> {
    crate::latex::find(bin)
}

/// La fonction est-elle disponible sur ce serveur (tlmgr présent, hors démo) ?
pub(crate) fn available() -> bool {
    !crate::demo_mode::enabled() && find("tlmgr").is_some()
}

pub(crate) async fn enabled(state: &AppState) -> bool {
    if state.demo || !available() {
        return false;
    }
    sqlx::query_scalar::<_, bool>("SELECT latex_install_enabled FROM global_settings WHERE id = 1")
        .fetch_optional(&state.pool)
        .await
        .ok()
        .flatten()
        .unwrap_or(true)
}

/// Nom de fichier TeX plausible (pas de dossier : un fichier du projet n'est jamais dans TeX Live).
fn plausible_file(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name.contains('.')
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

/// Nom de paquet TeX Live (`fontawesome5`, `babel-german`, `pgf-blur`…).
pub(crate) fn valid_package(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && name.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

fn quoted(s: &str, open: char, close: char) -> Option<&str> {
    let start = s.find(open)? + open.len_utf8();
    let len = s[start..].find(close)?;
    Some(&s[start..start + len])
}

/// Fichiers qu'une compilation n'a pas trouvés, d'après son journal : `.sty`, `.cls`, langues babel, polices,
/// bibliothèques TikZ, styles de bibliographie. Huit au plus, sans doublon.
pub(crate) fn missing_files(log: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // `logo-eps-converted-to.pdf` : produit par la compilation depuis une image du projet, jamais dans TeX Live.
    let mut push = |name: String| {
        if plausible_file(&name) && !name.contains("-converted-to.") && !out.contains(&name) && out.len() < 8 {
            out.push(name);
        }
    };
    for l in log.lines() {
        // ! LaTeX Error: File `fontawesome5.sty' not found.
        if let Some(i) = l.find("File `") {
            if l[i..].contains("' not found") {
                if let Some(name) = quoted(&l[i..], '`', '\'') {
                    push(name.to_string());
                }
            }
        }
        // ! I can't find file `foo'.
        if let Some(i) = l.find("I can't find file `") {
            if let Some(name) = quoted(&l[i..], '`', '\'') {
                let name = name.trim_start_matches("./");
                push(if name.contains('.') { name.to_string() } else { format!("{name}.tex") });
            }
        }
        // ! Font \x=ecrm1000 at 10.0pt not loadable: Metric (TFM) file not found.
        if l.contains("Metric (TFM) file not found") {
            if let Some(name) = l.split_once('=').and_then(|(_, r)| r.split([' ', ':']).next()) {
                push(format!("{name}.tfm"));
            }
        }
        // ! Package tikz Error: I did not find the tikz library 'foo'. I looked for files named tikzlibraryfoo.code.tex …
        if let Some(i) = l.find("I did not find the tikz library '") {
            if let Some(name) = quoted(&l[i..], '\'', '\'') {
                push(format!("tikzlibrary{name}.code.tex"));
            }
        }
        // ! Package biblatex Error: Style 'ieee' not found.
        if l.contains("biblatex Error: Style '") && l.contains("' not found") {
            if let Some(name) = quoted(&l[l.find("Style '").unwrap_or(0)..], '\'', '\'') {
                push(format!("{name}.bbx"));
            }
        }
        // I couldn't open style file plainnat.bst
        if let Some(r) = l.split_once("I couldn't open style file ").map(|(_, r)| r) {
            if let Some(name) = r.split_whitespace().next() {
                push(name.to_string());
            }
        }
    }
    // (babel) … the language definition file ngerman.ldf
    // (babel) was not found.   (message réparti sur plusieurs lignes)
    let flat = log.replace("(babel)", " ");
    let mut rest = flat.as_str();
    while let Some(i) = rest.find("definition file ") {
        rest = &rest[i + "definition file ".len()..];
        if let Some(name) = rest.split_whitespace().next() {
            if name.ends_with(".ldf") {
                push(name.to_string());
            }
        }
    }
    out
}

/// Paquet d'une sortie de `tlmgr search --global --file /<file>` :
/// ```text
/// fontawesome5:
///     texmf-dist/tex/latex/fontawesome5/fontawesome5.sty
/// ```
/// Le paquet dont un chemin finit exactement par `/<file>` ; à égalité, celui qui porte le nom du fichier.
pub(crate) fn parse_search(out: &str, file: &str) -> Option<String> {
    let suffix = format!("/{file}");
    let stem = file.split('.').next().unwrap_or(file);
    let mut current: Option<&str> = None;
    let mut found: Vec<&str> = Vec::new();
    for l in out.lines() {
        if !l.starts_with(char::is_whitespace) {
            current = l.trim().strip_suffix(':').filter(|p| valid_package(p));
            continue;
        }
        if let Some(p) = current {
            if l.trim().ends_with(&suffix) && !found.contains(&p) {
                found.push(p);
            }
        }
    }
    found.iter().find(|p| **p == stem).or_else(|| found.first()).map(|p| p.to_string())
}

/// Dépôt TeX Live : `LATEX_TLMGR_REPOSITORY`, sinon le dépôt figé de l'année du TeX Live installé
/// (Debian livre une année passée, que le dépôt courant refuse).
fn repository(version_out: &str) -> String {
    if let Ok(r) = std::env::var("LATEX_TLMGR_REPOSITORY") {
        if !r.trim().is_empty() {
            return r.trim().to_string();
        }
    }
    let year = version_out
        .lines()
        .find_map(|l| l.split_once("TeX Live (https://tug.org/texlive) version ").map(|(_, y)| y.trim().to_string()))
        .and_then(|y| y.get(..4).and_then(|y| y.parse::<i32>().ok()));
    let now = chrono::Datelike::year(&Utc::now());
    match year {
        Some(y) if y < now => format!("https://ftp.math.utah.edu/pub/tex/historic/systems/texlive/{y}/tlnet-final"),
        _ => "https://mirror.ctan.org/systems/texlive/tlnet".to_string(),
    }
}

/// `tlmgr --usermode …` sur l'arborescence de l'instance.
async fn tlmgr(args: &[&str], timeout: Duration) -> ApiResult<(bool, String)> {
    let bin = find("tlmgr").ok_or_else(|| ApiError::bad_request("latex_install_unavailable"))?;
    let root = root();
    let mut cmd = tokio::process::Command::new(bin);
    cmd.arg("--usermode")
        .args(args)
        .env("HOME", &root)
        .env("TEXMFHOME", texmf_home())
        .env("TEXMFVAR", texmf_var())
        .env("TEXMFCONFIG", root.join("texmf-config"))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let child = cmd.spawn().map_err(|e| ApiError::Internal(format!("tlmgr: {e}")))?;
    match tokio::time::timeout(timeout, child.wait_with_output()).await {
        Ok(Ok(o)) => Ok((o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))),
        Ok(Err(e)) => Err(ApiError::Internal(format!("tlmgr: {e}"))),
        Err(_) => Err(ApiError::bad_request("latex_install_timeout")),
    }
}

/// Arborescence créée et reliée au dépôt (à chaque appel : une mise à jour de l'image peut changer d'année).
async fn ensure_tree() -> ApiResult<()> {
    tokio::fs::create_dir_all(texmf_home()).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    if !texmf_home().join("tlpkg").join("texlive.tlpdb").exists() {
        let (ok, out) = tlmgr(&["init-usertree"], SEARCH_TIMEOUT).await?;
        if !ok {
            tracing::warn!("tlmgr init-usertree: {out}");
            return Err(ApiError::bad_request("latex_install_failed"));
        }
    }
    let bin = find("tlmgr").ok_or_else(|| ApiError::bad_request("latex_install_unavailable"))?;
    let version = tokio::process::Command::new(bin).arg("--version").output().await.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let repo = repository(&version);
    let (ok, out) = tlmgr(&["option", "repository", &repo], SEARCH_TIMEOUT).await?;
    if !ok {
        tracing::warn!("tlmgr option repository: {out}");
        return Err(ApiError::bad_request("latex_install_failed"));
    }
    Ok(())
}

/// Paquet TeX Live qui contient ce fichier (mémorisé ; `None` si aucun ou si le dépôt ne répond pas).
async fn resolve(file: &str) -> Option<String> {
    if let Some(hit) = RESOLVED.lock().ok().and_then(|m| m.get(file).cloned()) {
        return hit;
    }
    let _guard = TLMGR.lock().await;
    ensure_tree().await.ok()?;
    let pattern = format!("/{file}");
    let (ok, out) = tlmgr(&["search", "--global", "--file", &pattern], SEARCH_TIMEOUT).await.ok()?;
    if !ok {
        tracing::warn!("tlmgr search {file}: {out}");
        return None;
    }
    let pkg = parse_search(&out, file);
    if let Ok(mut m) = RESOLVED.lock() {
        m.insert(file.to_string(), pkg.clone());
    }
    pkg
}

#[derive(Serialize)]
pub struct Missing {
    file: String,
    /// Paquet TeX Live qui le contient (absent : introuvable dans TeX Live, ou recherche impossible).
    package: Option<String>,
}

/// Fichiers manquants d'un journal, avec leur paquet quand la recherche est possible sur ce serveur.
pub(crate) async fn missing(state: &AppState, log: &str) -> Vec<Missing> {
    let files = missing_files(log);
    if files.is_empty() {
        return Vec::new();
    }
    let search = !state.demo && available();
    let mut out = Vec::new();
    for file in files {
        let package = if search { resolve(&file).await } else { None };
        out.push(Missing { file, package });
    }
    out
}

#[derive(Deserialize)]
pub struct InstallReq {
    package: String,
}

/// `POST /api/projects/{id}/latex/packages` : installe un paquet pour l'instance (personne qui peut modifier le projet).
pub async fn install(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>, Json(req): Json<InstallReq>) -> ApiResult<Json<Value>> {
    let (p, _) = project_for(&state, &user, id, Need::Write).await?;
    if p.kind != "latex" {
        return Err(ApiError::bad_request("invalid_value"));
    }
    if !available() {
        return Err(ApiError::bad_request("latex_install_unavailable"));
    }
    if !enabled(&state).await {
        return Err(ApiError::bad_request("latex_install_disabled"));
    }
    let name = req.package.trim();
    if !valid_package(name) {
        return Err(ApiError::bad_request("invalid_value"));
    }
    if crate::tunnel_latex::route(&state, id).await?.is_some() {
        // Projet compilé sur un PC : son TeX Live est celui du PC, l'instance n'y touche pas.
        return Err(ApiError::bad_request("latex_install_tunnel"));
    }
    {
        let _guard = TLMGR.lock().await;
        ensure_tree().await?;
        let (ok, out) = tlmgr(&["install", name], INSTALL_TIMEOUT).await?;
        if !ok {
            tracing::warn!("tlmgr install {name}: {out}");
            if out.contains("package") && (out.contains("not present in repository") || out.contains("cannot be found")) {
                return Err(ApiError::bad_request("latex_package_unknown"));
            }
            return Err(ApiError::bad_request("latex_install_failed"));
        }
    }
    sqlx::query(
        "INSERT INTO latex_packages (name, installed_by, project_id) VALUES ($1, $2, $3)
         ON CONFLICT (name) DO UPDATE SET installed_at = NOW(), installed_by = $2, project_id = $3",
    )
    .bind(name)
    .bind(user.id)
    .bind(id)
    .execute(&state.pool)
    .await?;
    // Un fichier introuvable hier peut l'être aujourd'hui : la recherche repart de zéro.
    if let Ok(mut m) = RESOLVED.lock() {
        m.retain(|_, v| v.is_some());
    }
    Ok(Json(json!({ "package": name })))
}

struct TreePackage {
    name: String,
    /// Chemins depuis la racine de l'arborescence.
    files: Vec<String>,
    size: u64,
}

fn tree_db() -> PathBuf {
    texmf_home().join("tlpkg").join("texlive.tlpdb")
}

/// ```text
/// name moderncv
/// runfiles size=106
///  tex/latex/moderncv/moderncv.cls
/// ```
/// Les tailles sont en blocs de 4 Kio.
fn parse_tree(db: &str) -> Vec<TreePackage> {
    let mut out: Vec<TreePackage> = Vec::new();
    for l in db.lines() {
        if let Some(name) = l.strip_prefix("name ") {
            out.push(TreePackage { name: name.trim().into(), files: Vec::new(), size: 0 });
            continue;
        }
        let Some(p) = out.last_mut() else { continue };
        if let Some(file) = l.strip_prefix(' ') {
            p.files.extend(file.split_whitespace().next().map(String::from));
        } else if let Some((_, rest)) = l.split_once("files ") {
            p.size += rest.split_whitespace().find_map(|w| w.strip_prefix("size=")?.parse::<u64>().ok()).unwrap_or(0) * 4096;
        }
    }
    out
}

/// Paquets de l'instance lus par une compilation : fichiers ouverts par le moteur (`.fls`, chemins complets) et style de
/// bibliographie de BibTeX (`.blg`, nom seul).
fn used(tree: &[TreePackage], home: &str, fls: &str, blg: &str) -> Vec<String> {
    let home = format!("{}/", home.trim_end_matches('/'));
    let read: HashSet<&str> = fls.lines().filter_map(|l| l.strip_prefix("INPUT ")?.strip_prefix(&home)).collect();
    let styles: Vec<String> = blg.lines().filter_map(|l| l.strip_prefix("The style file: ")).map(|s| format!("/{}", s.trim())).collect();
    let hit = |f: &String| read.contains(f.as_str()) || styles.iter().any(|s| f.ends_with(s));
    tree.iter().filter(|p| p.files.iter().any(hit)).map(|p| p.name.clone()).collect()
}

pub(crate) async fn mark_used(state: &AppState, fls: &str, blg: &str) -> ApiResult<()> {
    let Ok(db) = tokio::fs::read_to_string(tree_db()).await else { return Ok(()) };
    let names = used(&parse_tree(&db), &texmf_home().to_string_lossy(), fls, blg);
    if !names.is_empty() {
        sqlx::query("UPDATE latex_packages SET last_used_at = NOW() WHERE name = ANY($1) AND last_used_at < NOW() - INTERVAL '1 day'").bind(names).execute(&state.pool).await?;
    }
    Ok(())
}

#[derive(Serialize, sqlx::FromRow)]
pub struct InstalledPackage {
    name: String,
    installed_at: DateTime<Utc>,
    installed_by: Option<Uuid>,
    installed_by_name: Option<String>,
    project_id: Option<Uuid>,
    project_name: Option<String>,
    last_used_at: DateTime<Utc>,
    unused: bool,
    #[sqlx(skip)]
    size: u64,
}

/// `GET /api/admin/latex-packages` : paquets ajoutés à l'instance.
pub async fn admin_list(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Value>> {
    crate::admin::require_super_admin(&user)?;
    let mut rows: Vec<InstalledPackage> = sqlx::query_as(
        "SELECT l.name, l.installed_at, l.installed_by, u.name AS installed_by_name, l.project_id, p.name AS project_name,
                l.last_used_at, l.last_used_at < NOW() - make_interval(days => $1) AS unused
         FROM latex_packages l LEFT JOIN users u ON u.id = l.installed_by LEFT JOIN projects p ON p.id = l.project_id
         ORDER BY l.installed_at DESC",
    )
    .bind(UNUSED_DAYS)
    .fetch_all(&state.pool)
    .await?;
    let tree = parse_tree(&tokio::fs::read_to_string(tree_db()).await.unwrap_or_default());
    for row in &mut rows {
        row.size = tree.iter().find(|p| p.name == row.name).map_or(0, |p| p.size);
    }
    Ok(Json(json!({ "available": available(), "packages": rows, "unused_days": UNUSED_DAYS })))
}

/// `DELETE /api/admin/latex-packages/{name}` : retire un paquet de l'instance.
pub async fn admin_remove(State(state): State<AppState>, user: AuthUser, Path(name): Path<String>) -> ApiResult<StatusCode> {
    crate::admin::require_super_admin(&user)?;
    if !valid_package(&name) {
        return Err(ApiError::bad_request("invalid_value"));
    }
    remove(&state, &[name]).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn admin_clean(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Value>> {
    crate::admin::require_super_admin(&user)?;
    let unused: Vec<String> = sqlx::query_scalar("SELECT name FROM latex_packages WHERE last_used_at < NOW() - make_interval(days => $1)").bind(UNUSED_DAYS).fetch_all(&state.pool).await?;
    remove(&state, &unused).await?;
    Ok(Json(json!({ "removed": unused.len() })))
}

/// Un seul appel de tlmgr, quel que soit le nombre de paquets. L'arborescence dit ensuite lesquels sont vraiment partis : tlmgr
/// signale une erreur dès que l'un d'eux était déjà absent.
async fn remove(state: &AppState, names: &[String]) -> ApiResult<()> {
    let mut left: Vec<String> = Vec::new();
    if !names.is_empty() && available() && tree_db().exists() {
        let _guard = TLMGR.lock().await;
        // Sans `--no-depends`, tlmgr retire aussi les paquets dont celui-ci dépend, même ajoutés et utilisés par ailleurs.
        let args: Vec<&str> = ["remove", "--no-depends"].into_iter().chain(names.iter().map(String::as_str).filter(|n| valid_package(n))).collect();
        let (_, out) = tlmgr(&args, INSTALL_TIMEOUT).await?;
        let db = tokio::fs::read_to_string(tree_db()).await.map_err(|e| ApiError::Internal(format!("tlmgr: {e}")))?;
        left = parse_tree(&db).into_iter().map(|p| p.name).filter(|n| names.contains(n)).collect();
        if !left.is_empty() {
            tracing::warn!("tlmgr remove {}: {out}", left.join(" "));
        }
    }
    sqlx::query("DELETE FROM latex_packages WHERE name = ANY($1) AND name <> ALL($2)").bind(names).bind(&left).execute(&state.pool).await?;
    if let Ok(mut m) = RESOLVED.lock() {
        m.clear();
    }
    if left.is_empty() { Ok(()) } else { Err(ApiError::bad_request("latex_remove_failed")) }
}

/// Dépôt TeX Live utilisé pour ce serveur (`looty doctor`).
pub(crate) async fn repository_url() -> Option<String> {
    let bin = find("tlmgr")?;
    let version = tokio::process::Command::new(bin).arg("--version").output().await.ok()?;
    Some(repository(&String::from_utf8_lossy(&version.stdout)))
}

/// Dossier de l'instance pour LaTeX, accessible en écriture (`looty doctor`).
pub(crate) fn writable() -> Result<PathBuf, PathBuf> {
    let probe = root().join(".doctor-probe");
    match std::fs::create_dir_all(root()).and_then(|_| std::fs::write(&probe, b"ok")) {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            Ok(root())
        }
        Err(_) => Err(root()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_files_are_read_from_the_log() {
        let log = "./main.tex:3: LaTeX Error: File `fontawesome5.sty' not found.\n\
            ! LaTeX Error: File `moderncv.cls' not found.\n\
            ! I can't find file `chapitres/intro'.\n\
            ! Font \\T1/foo/m/n/10=foorm10 at 10.0pt not loadable: Metric (TFM) file not found.\n\
            ! Package tikz Error: I did not find the tikz library 'shadows.blur'. I looked for files named tikzlibraryshadows.blur.code.tex and pgflibraryshadows.blur.code.tex.\n\
            ! Package babel Error: Unknown option 'ngerman'. Either you misspelled it\n(babel)                or the language definition file ngerman.ldf\n(babel)                was not found.\n\
            ! Package pdftex.def Error: File `logo-eps-converted-to.pdf' not found: using draft setting.\n\
            I couldn't open style file plainnat.bst\n\
            ! Package biblatex Error: Style 'ieee' not found.\n\
            ! LaTeX Error: File `fontawesome5.sty' not found.\n";
        assert_eq!(
            missing_files(log),
            vec!["fontawesome5.sty", "moderncv.cls", "foorm10.tfm", "tikzlibraryshadows.blur.code.tex", "plainnat.bst", "ieee.bbx", "ngerman.ldf"]
        );
    }

    #[test]
    fn a_clean_log_has_no_missing_file() {
        assert!(missing_files("This is pdfTeX\nOutput written on main.pdf (1 page).\n").is_empty());
    }

    #[test]
    fn the_package_is_the_one_holding_that_exact_file() {
        let out = "tlmgr: package repository https://x (not verified: gpg unavailable)\n\
            fontawesome:\n\ttexmf-dist/tex/latex/fontawesome/fontawesome.sty\n\
            fontawesome5:\n\ttexmf-dist/tex/latex/fontawesome5/fontawesome5.sty\n\ttexmf-dist/tex/latex/fontawesome5/fontawesome5-utex-helper.sty\n";
        assert_eq!(parse_search(out, "fontawesome5.sty").as_deref(), Some("fontawesome5"));
        assert_eq!(parse_search(out, "nothing.sty"), None);
        let two = "babel-german:\n\ttexmf-dist/tex/generic/babel-german/ngerman.ldf\nother:\n\ttexmf-dist/doc/x/ngerman.ldf\n";
        assert_eq!(parse_search(two, "ngerman.ldf").as_deref(), Some("babel-german"));
    }

    #[test]
    fn a_compilation_uses_the_packages_whose_files_it_read() {
        let db = "name 00texlive.installation\ndepend setting_usertree:1\n\nname moderncv\ncategory Package\ndepend url\nrunfiles size=106\n tex/latex/moderncv/moderncv.cls\n tex/latex/moderncv/tweaklist.sty\n\n\
            name natbib\nrunfiles size=20\n bibtex/bst/natbib/plainnat.bst\n tex/latex/natbib/natbib.sty\n\nname url\nrunfiles size=3\n tex/latex/url/url.sty\n";
        let tree = parse_tree(db);
        assert_eq!(tree.iter().map(|p| p.size).collect::<Vec<_>>(), vec![0, 106 * 4096, 20 * 4096, 3 * 4096]);
        let fls = "PWD /tmp/x/src\nINPUT main.tex\nINPUT /app/uploads/latex/texmf/tex/latex/moderncv/moderncv.cls\nINPUT /usr/share/texlive/texmf-dist/tex/latex/url/url.sty\nOUTPUT main.pdf\n";
        assert_eq!(used(&tree, "/app/uploads/latex/texmf", fls, ""), vec!["moderncv"]);
        assert_eq!(used(&tree, "/app/uploads/latex/texmf", "", "The top-level auxiliary file: main.aux\nThe style file: plainnat.bst\n"), vec!["natbib"]);
    }

    #[sqlx::test]
    async fn only_packages_unused_for_long_are_cleaned(pool: sqlx::PgPool) {
        let id: Uuid = sqlx::query_scalar("INSERT INTO users (email, name) VALUES ('a@x.io', 'a') RETURNING id").fetch_one(&pool).await.unwrap();
        sqlx::query("INSERT INTO latex_packages (name, last_used_at) VALUES ('recent', NOW() - INTERVAL '89 days'), ('ancien', NOW() - INTERVAL '91 days')").execute(&pool).await.unwrap();
        let state = AppState::new(pool.clone(), "http://localhost".into());
        assert!(admin_clean(State(state.clone()), AuthUser { id, is_super_admin: false }).await.is_err());
        assert_eq!(admin_clean(State(state), AuthUser { id, is_super_admin: true }).await.unwrap().0["removed"], json!(1));
        assert_eq!(sqlx::query_scalar::<_, String>("SELECT name FROM latex_packages").fetch_all(&pool).await.unwrap(), vec!["recent"]);
    }

    #[test]
    fn package_names_are_checked() {
        assert!(valid_package("fontawesome5"));
        assert!(valid_package("babel-german"));
        assert!(!valid_package("../x"));
        assert!(!valid_package("-x"));
        assert!(!valid_package("a b"));
    }

    #[test]
    fn the_repository_is_the_frozen_one_of_a_past_year() {
        std::env::remove_var("LATEX_TLMGR_REPOSITORY");
        let r = repository("tlmgr revision 74241\nTeX Live (https://tug.org/texlive) version 2020\n");
        assert_eq!(r, "https://ftp.math.utah.edu/pub/tex/historic/systems/texlive/2020/tlnet-final");
        assert_eq!(repository("TeX Live (https://tug.org/texlive) version 2999\n"), "https://mirror.ctan.org/systems/texlive/tlnet");
    }
}
