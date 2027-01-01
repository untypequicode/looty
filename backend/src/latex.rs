//! Compilation LaTeX sur le serveur.
//!
//! Les fichiers du projet sont écrits dans un dossier temporaire puis compilés :
//! le moteur choisi (pdflatex, xelatex, lualatex) lancé autant de fois que nécessaire, avec
//! bibtex/biber et makeindex (latex_plan.rs, qui dit aussi pourquoi `latexmk` n'est pas utilisé).
//!
//! Sécurité : le contenu d'un projet n'est pas de confiance. Jamais de shell-escape ; lecture et écriture
//! limitées au dossier du projet (`openin_any=p`, `openout_any=p`) ; aucun secret du serveur dans
//! l'environnement ; dans l'image Docker, un utilisateur sans droits (`LATEX_UID`) ; une minute au plus par
//! passe, trois en tout ; deux compilations simultanées au plus. Moteurs cherchés dans `LATEX_BIN_DIR` puis
//! dans le PATH.

use axum::{
    body::Body,
    extract::{Path, State},
    http::header,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path as FsPath, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::access::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::latex_plan::{file_arg, keep_env, read_regular, read_text, Plan};
use crate::projects::{all_files, file_bytes, project_for, Need};
use crate::state::AppState;

static SLOTS: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(2));
const PASS_TIMEOUT: Duration = Duration::from_secs(60);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(180);

/// Dossier jetable d'une compilation, supprimé à la fin (même si la requête est abandonnée).
pub(crate) struct Job(PathBuf);

impl Job {
    pub(crate) fn new() -> std::io::Result<Job> {
        let job = Job(std::env::temp_dir().join(format!("looty-tex-{}", Uuid::new_v4())));
        std::fs::create_dir_all(job.src())?;
        std::fs::create_dir_all(job.texmf_var())?;
        Ok(job)
    }

    /// Copie du projet.
    pub(crate) fn src(&self) -> PathBuf {
        self.0.join("src")
    }

    /// Dossier personnel des outils. Séparé du projet : TeX Live y lit des réglages (fmtutil.cnf, mktex.cnf) qui
    /// peuvent lancer des commandes, un projet ne doit pas pouvoir les fournir.
    fn home(&self) -> PathBuf {
        self.0.join("home")
    }

    fn texmf_var(&self) -> PathBuf {
        self.home().join(".texmf-var")
    }

    pub(crate) fn output(&self) -> PathBuf {
        self.0.join("output.pdf")
    }

    fn command(&self, program: &FsPath) -> tokio::process::Command {
        let mut cmd = self.isolated(program);
        cmd.env("openin_any", "p")
            .env("openout_any", "p")
            .env("shell_escape", "f")
            // Paquets LaTeX de l'instance (latex_packages.rs) : lus en plus du TeX Live de l'image.
            .env("TEXMFHOME", crate::latex_packages::texmf_home())
            .env("TEXMFVAR", self.texmf_var())
            .env("TEXMFCONFIG", self.home().join(".texmf-config"))
            .env("max_print_line", "1000");
        cmd
    }

    /// Commande dans le dossier du projet, sans les secrets du serveur ni ses droits.
    pub(crate) fn isolated(&self, program: &FsPath) -> tokio::process::Command {
        let mut cmd = tokio::process::Command::new(program);
        cmd.current_dir(self.src())
            .env_clear()
            .envs(std::env::vars_os().filter(|(k, _)| k.to_str().is_some_and(keep_env)))
            .env("HOME", self.home())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        #[cfg(unix)]
        if let Some(uid) = unprivileged_uid() {
            cmd.uid(uid).gid(uid);
        }
        cmd
    }

    /// Fichiers prêts : cartes de polices de l'instance, puis dossier donné à l'utilisateur sans droits.
    #[cfg(unix)]
    pub(crate) fn hand_over(&self) -> std::io::Result<()> {
        use std::os::unix::fs::{lchown, symlink};
        let maps = crate::latex_packages::texmf_var().join("fonts").join("map");
        if maps.is_dir() {
            std::fs::create_dir_all(self.texmf_var().join("fonts"))?;
            symlink(maps, self.texmf_var().join("fonts").join("map"))?;
        }
        let Some(uid) = unprivileged_uid() else { return Ok(()) };
        close_files()?;
        let mut todo = vec![self.0.clone()];
        while let Some(path) = todo.pop() {
            lchown(&path, Some(uid), Some(uid))?;
            if std::fs::symlink_metadata(&path)?.is_dir() {
                for e in std::fs::read_dir(&path)? {
                    todo.push(e?.path());
                }
            }
        }
        Ok(())
    }

    #[cfg(not(unix))]
    pub(crate) fn hand_over(&self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Un document LuaLaTeX peut lire tout ce que son utilisateur peut lire (`openin_any` ne vaut pas pour `io.open`) : les
/// fichiers envoyés et les sauvegardes sont fermés aux autres utilisateurs. Le dossier des fichiers garde le droit de
/// traverser, sans lister (noms aléatoires), car les paquets LaTeX et Typst de l'instance sont dedans.
#[cfg(unix)]
fn close_files() -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let others = |dir: &FsPath, rights: u32| -> std::io::Result<()> {
        let Ok(mode) = std::fs::metadata(dir).map(|m| m.permissions().mode() & 0o7777) else { return Ok(()) };
        let wanted = mode & !0o007 | rights;
        if wanted == mode { Ok(()) } else { std::fs::set_permissions(dir, std::fs::Permissions::from_mode(wanted)) }
    };
    let uploads = FsPath::new(crate::upload::UPLOAD_DIR);
    if let Ok(entries) = std::fs::read_dir(uploads) {
        for e in entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
            others(&e.path(), if e.file_name() == "latex" || e.file_name() == "typst" { 0o005 } else { 0 })?;
        }
    }
    others(uploads, 0o001)?;
    others(&crate::backup::backup_dir(), 0)
}

/// Utilisateur des outils TeX (`LATEX_UID`, défini par l'image Docker), quand le serveur tourne en root.
#[cfg(unix)]
fn unprivileged_uid() -> Option<u32> {
    if unsafe { libc::geteuid() } != 0 {
        return None;
    }
    std::env::var("LATEX_UID").ok()?.trim().parse().ok().filter(|uid| *uid != 0)
}

pub(crate) fn output_path(project: Uuid) -> PathBuf {
    PathBuf::from(crate::upload::UPLOAD_DIR).join("projects").join(project.to_string()).join("output.pdf")
}

/// Exécutable trouvé (LATEX_BIN_DIR, puis PATH).
pub(crate) fn find(bin: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var("LATEX_BIN_DIR").ok().map(|d| vec![PathBuf::from(d)]).unwrap_or_default();
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    dirs.into_iter().map(|d| d.join(bin)).find(|p| p.is_file())
}

#[derive(Serialize, Clone)]
pub struct Issue {
    file: Option<String>,
    line: Option<u32>,
    message: String,
    level: &'static str,
}

impl Issue {
    pub(crate) fn is_error(&self) -> bool {
        self.level == "error"
    }
}

/// Erreurs et avertissements du journal (`-file-line-error`).
pub(crate) fn parse_log(log: &str) -> Vec<Issue> {
    let mut out: Vec<Issue> = Vec::new();
    let lines: Vec<&str> = log.lines().collect();
    for (i, l) in lines.iter().enumerate() {
        // ./chapitres/intro.tex:12: Undefined control sequence.
        if let Some((file, rest)) = l.split_once(".tex:").map(|(f, r)| (format!("{f}.tex"), r)) {
            if let Some((num, msg)) = rest.split_once(": ") {
                if let Ok(n) = num.parse::<u32>() {
                    let mut message = msg.trim().to_string();
                    // Contexte « l.12 \foo » sur les lignes suivantes.
                    if let Some(ctx) = lines.iter().skip(i + 1).take(4).find(|x| x.starts_with("l.")) {
                        message = format!("{message} — {}", ctx.trim());
                    }
                    out.push(Issue { file: Some(file.trim_start_matches("./").to_string()), line: Some(n), message, level: "error" });
                    continue;
                }
            }
        }
        if let Some(msg) = l.strip_prefix("! ") {
            if !out.iter().any(|e| e.message.starts_with(msg.trim())) {
                out.push(Issue { file: None, line: None, message: msg.trim().to_string(), level: "error" });
            }
            continue;
        }
        if l.contains("LaTeX Warning:") || l.contains("Package") && l.contains("Warning:") {
            let mut msg = l.trim().to_string();
            let mut j = i + 1;
            while j < lines.len() && j < i + 3 && !lines[j].trim().is_empty() && lines[j].starts_with(' ') {
                msg.push(' ');
                msg.push_str(lines[j].trim());
                j += 1;
            }
            let line = msg.rsplit_once("input line ").and_then(|(_, r)| r.trim_end_matches('.').split(|c: char| !c.is_ascii_digit()).next()?.parse().ok());
            out.push(Issue { file: None, line, message: msg, level: "warning" });
        }
    }
    out.truncate(200);
    out
}

async fn run(job: &Job, program: &FsPath, args: &[String], left: Duration) -> ApiResult<(bool, String)> {
    let child = job.command(program).args(args).spawn().map_err(|e| ApiError::Internal(format!("latex spawn: {e}")))?;
    match tokio::time::timeout(PASS_TIMEOUT.min(left), child.wait_with_output()).await {
        Ok(Ok(o)) => Ok((o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))),
        Ok(Err(e)) => Err(ApiError::Internal(format!("latex: {e}"))),
        Err(_) => Err(ApiError::bad_request("latex_timeout")),
    }
}

#[derive(Deserialize, Default)]
pub struct CompileReq {
    /// Contenu actuel des fichiers ouverts (id → texte), plus récent que la base.
    #[serde(default)]
    overrides: HashMap<Uuid, String>,
}

pub async fn compile(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>, body: Option<Json<CompileReq>>) -> ApiResult<Json<Value>> {
    let (p, perms) = project_for(&state, &user, id, Need::Read).await?;
    // Le PDF produit est celui que tout le monde voit, lien public compris : une personne en lecture ne choisit pas son texte.
    let overrides = body.map(|b| b.0.overrides).filter(|_| perms.docs >= crate::access::level::EDIT).unwrap_or_default();
    match p.kind.as_str() {
        "latex" => {}
        "typst" => return Ok(Json(crate::typst::compile(&state, &user, &p, &overrides).await?)),
        _ => return Err(ApiError::bad_request("invalid_value")),
    }
    let main = p.settings["main"].as_str().unwrap_or("main.tex").to_string();
    let engine = match p.settings["engine"].as_str() {
        Some(e @ ("xelatex" | "lualatex")) => e,
        _ => "pdflatex",
    };
    // Projet rattaché au TeX Live d'un PC : compilation par le tunnel, sans repli silencieux sur le serveur.
    if let Some(route) = crate::tunnel_latex::route(&state, id).await? {
        return Ok(Json(crate::tunnel_latex::compile(&state, &route, user.id, id, &main, engine, &overrides).await?));
    }
    let engine_bin = find(engine).ok_or_else(|| ApiError::bad_request("latex_unavailable"))?;
    let _slot = tokio::time::timeout(Duration::from_secs(120), SLOTS.acquire()).await.map_err(|_| ApiError::bad_request("latex_busy"))?.map_err(|_| ApiError::bad_request("latex_busy"))?;
    let started = Instant::now();

    // Dossier de travail : copie du projet.
    let job = Job::new().map_err(|e| ApiError::Internal(e.to_string()))?;
    let dir = job.src();
    let result = async {
        let files = all_files(&state, id).await?;
        if !write_project(&files, &main, &dir, &overrides).await? {
            return Err(ApiError::bad_request("latex_no_main"));
        }
        // Images EPS : pdfLaTeX les convertit par le shell escape, coupé ici. Looty les convertit avant (epstopdf, Ghostscript
        // en mode sûr) sous le nom que cherche le paquet epstopdf (`logo-eps-converted-to.pdf`), sauf si le projet l'a déjà.
        job.hand_over().map_err(|e| ApiError::Internal(format!("latex: {e}")))?;
        convert_eps(&job, &files).await;
        // Compilation depuis la racine du projet (chemins relatifs à la racine, comme Overleaf).
        let mut plan = Plan::new(&dir, &main);
        let (mut ok, mut log) = (true, String::new());
        while let Some(step) = plan.next(ok) {
            let bin = match step.tool.program() {
                None => Some(engine_bin.clone()),
                Some(tool) => find(tool),
            };
            let Some(bin) = bin else { continue };
            let left = TOTAL_TIMEOUT.saturating_sub(started.elapsed());
            let engine_step = step.tool.program().is_none();
            // `-recorder` : liste des fichiers lus (`.fls`), pour savoir quels paquets de l'instance servent encore.
            let args: Vec<String> = engine_step.then(|| "-recorder".to_string()).into_iter().chain(step.args).collect();
            let (success, out) = run(&job, &bin, &args, left).await?;
            if engine_step {
                ok = success;
                log = out;
            }
        }
        // Le journal complet du dernier passage fait foi.
        let base = plan.base();
        let full_log = read_text(&dir.join(format!("{base}.log"))).unwrap_or(log);
        let read = |ext: &str| read_text(&dir.join(format!("{base}.{ext}"))).unwrap_or_default();
        crate::latex_packages::mark_used(&state, &read("fls"), &read("blg")).await?;
        let pdf = read_regular(&dir.join(format!("{base}.pdf"))).filter(|p| !p.is_empty());
        let produced = pdf.is_some();
        let issues = parse_log(&full_log);
        let ok = produced && !issues.iter().any(|i| i.level == "error");
        if let Some(pdf) = pdf {
            save_output(id, pdf).await?;
        }
        Ok::<_, ApiError>((ok, produced, full_log, issues))
    }
    .await;
    drop(job);
    let (ok, produced, log, issues) = result?;
    sqlx::query("UPDATE projects SET last_build_at = NOW(), last_build_ok = $2 WHERE id = $1").bind(id).bind(ok).execute(&state.pool).await?;
    let missing = if ok { Vec::new() } else { crate::latex_packages::missing(&state, &log).await };
    // Bouton « Installer et recompiler » : fonction active et personne qui peut modifier le projet.
    let can_install = !missing.is_empty() && crate::latex_packages::enabled(&state).await && project_for(&state, &user, id, Need::Write).await.is_ok();
    // Journal limité aux 200 derniers Ko.
    let log = if log.len() > 200_000 {
        let mut cut = log.len() - 200_000;
        while !log.is_char_boundary(cut) {
            cut += 1;
        }
        log[cut..].to_string()
    } else {
        log
    };
    Ok(Json(json!({
        "ok": ok,
        "pdf": produced,
        "engine": engine,
        "duration_ms": started.elapsed().as_millis() as u64,
        "issues": issues,
        "missing": missing,
        "can_install": can_install,
        "log": log,
    })))
}

/// Écrit les fichiers du projet dans `dir`, le texte des fichiers ouverts (`overrides`) remplaçant celui de la base.
/// `false` : le projet n'a pas de fichier `main`.
pub(crate) async fn write_project(files: &[crate::projects::FileRow], main: &str, dir: &FsPath, overrides: &HashMap<Uuid, String>) -> ApiResult<bool> {
    if !files.iter().any(|f| f.path == main && !f.is_dir) {
        return Ok(false);
    }
    for f in files {
        let target = dir.join(&f.path);
        if f.is_dir {
            tokio::fs::create_dir_all(&target).await.map_err(|e| ApiError::Internal(e.to_string()))?;
            continue;
        }
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|e| ApiError::Internal(e.to_string()))?;
        }
        let bytes = match overrides.get(&f.id) {
            Some(text) if f.blob_path.is_none() => text.clone().into_bytes(),
            _ => file_bytes(f).await.unwrap_or_default(),
        };
        tokio::fs::write(&target, bytes).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    Ok(true)
}

/// Dernier PDF du projet : celui de l'aperçu, du lien public et des portails. Remplacé d'un coup : une personne qui le lit
/// pendant une compilation ne reçoit jamais un fichier à moitié écrit.
pub(crate) async fn save_output(id: Uuid, pdf: Vec<u8>) -> ApiResult<()> {
    let out = output_path(id);
    if let Some(parent) = out.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    let tmp = out.with_extension(format!("{}.tmp", Uuid::new_v4()));
    let done = async {
        tokio::fs::write(&tmp, pdf).await?;
        tokio::fs::rename(&tmp, &out).await
    }
    .await;
    if done.is_err() {
        let _ = tokio::fs::remove_file(&tmp).await;
    }
    done.map_err(|e| ApiError::Internal(e.to_string()))
}

/// PDF des images `.eps` du projet (50 au plus, 30 s chacune), à côté de l'original.
async fn convert_eps(job: &Job, files: &[crate::projects::FileRow]) {
    let Some(epstopdf) = find("epstopdf") else { return };
    let eps = files.iter().filter(|f| !f.is_dir && f.path.to_ascii_lowercase().ends_with(".eps")).take(50);
    for f in eps {
        let stem = &f.path[..f.path.len() - 4];
        let out = format!("{stem}-eps-converted-to.pdf");
        if files.iter().any(|g| g.path == out) {
            continue;
        }
        let mut cmd = job.command(&epstopdf);
        cmd.arg("--safer").arg(format!("--outfile={out}")).arg(file_arg(&f.path)).stdout(std::process::Stdio::null());
        let Ok(child) = cmd.spawn() else { return };
        match tokio::time::timeout(Duration::from_secs(30), child.wait_with_output()).await {
            Ok(Ok(o)) if !o.status.success() => tracing::info!("epstopdf {}: {}", f.path, String::from_utf8_lossy(&o.stderr)),
            Err(_) => tracing::info!("epstopdf {}: timeout", f.path),
            _ => {}
        }
    }
}

pub async fn output_pdf(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>) -> ApiResult<Response> {
    let (p, _) = project_for(&state, &user, id, Need::Read).await?;
    let file = tokio::fs::File::open(output_path(id)).await.map_err(|_| ApiError::NotFound)?;
    let len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    let body = Body::from_stream(tokio_util::io::ReaderStream::new(file));
    let name: String = p.name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (header::CONTENT_DISPOSITION, format!("inline; filename=\"{name}.pdf\"")),
            (header::CONTENT_LENGTH, len.to_string()),
            (header::CACHE_CONTROL, "no-store".into()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
            (header::X_FRAME_OPTIONS, "SAMEORIGIN".into()),
        ],
        body,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_copies_of_the_plan_are_the_same() {
        let plan = include_str!("latex_plan.rs");
        assert!(plan == include_str!("../../bridge/src/latex_plan.rs") && plan == include_str!("../../desktop/src-tauri/src/latex_plan.rs"));
    }

    #[test]
    fn log_issues() {
        let log = "(./main.tex\n./main.tex:7: Undefined control sequence.\nl.7 \\foo\n         bar\n\nLaTeX Warning: Citation `x' on page 1 undefined on input line 9.\n\n! Emergency stop.\n";
        let i = parse_log(log);
        assert_eq!(i[0].file.as_deref(), Some("main.tex"));
        assert_eq!(i[0].line, Some(7));
        assert!(i[0].message.contains("l.7"));
        assert!(i.iter().any(|x| x.level == "warning" && x.line == Some(9)));
        assert!(i.iter().any(|x| x.message == "Emergency stop."));
    }
}
