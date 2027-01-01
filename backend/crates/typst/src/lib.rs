//! Compilation d'un projet Typst en PDF (ADR 0036).
//!
//! Le serveur ne compile pas dans son propre processus : il se relance lui-même (`backend typst-compile`), voir
//! [`cli`]. Un document hostile ou trop gros ne peut donc ni bloquer ni faire tomber l'instance, et le processus est tué
//! à l'expiration du délai.
//!
//! Le document ne lit que son projet et les paquets déjà présents sur l'instance. Aucun accès au réseau : un paquet
//! absent est seulement signalé ([`Report::missing`]).

mod positions;
mod world;

use serde::{Deserialize, Serialize};
use std::path::Path;
use typst::diag::{Severity, SourceDiagnostic};
use typst::syntax::VirtualRoot;
use typst::{World, WorldExt};
use typst_layout::PagedDocument;

pub use positions::Position;
use world::ProjectWorld;

pub const COMMAND: &str = "typst-compile";

const MAX_ISSUES: usize = 200;
/// La mise en page de Typst est récursive : la pile par défaut d'un thread ne suffit pas aux documents imbriqués.
const STACK: usize = 64 << 20;
#[cfg(unix)]
const MAX_MEMORY: u64 = 4 << 30;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Issue {
    pub file: Option<String>,
    pub line: Option<u32>,
    pub message: String,
    pub level: String,
}

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct Report {
    pub issues: Vec<Issue>,
    /// Paquets de l'instance lus par le document, ceux dont ils dépendent compris.
    pub used: Vec<String>,
    /// Paquets demandés par le document et absents de l'instance (`@preview/cetz:0.4.2`).
    pub missing: Vec<String>,
    pub positions: Vec<Position>,
}

pub fn compile(project: &Path, main: &str, packages: &Path) -> (Option<Vec<u8>>, Report) {
    let world = match ProjectWorld::new(project, main, packages) {
        Ok(w) => w,
        Err(message) => return (None, Report { issues: vec![Issue { file: None, line: None, message, level: "error".into() }], ..Report::default() }),
    };
    let compiled = typst::compile::<PagedDocument>(&world);
    let mut issues: Vec<Issue> = Vec::new();
    let mut positions = Vec::new();
    let mut pdf = None;
    let result = compiled.output.and_then(|document| {
        positions = positions::of(&world, &document);
        typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default())
    });
    match result {
        Ok(bytes) => pdf = Some(bytes),
        Err(errors) => issues.extend(errors.iter().map(|d| issue(&world, d))),
    }
    issues.extend(compiled.warnings.iter().map(|d| issue(&world, d)));
    issues.truncate(MAX_ISSUES);
    (pdf, Report { issues, used: world.used(), missing: world.missing(), positions })
}

fn issue(world: &ProjectWorld, d: &SourceDiagnostic) -> Issue {
    // Une erreur dans un paquet est montrée là où le projet l'appelle.
    let spans = std::iter::once(d.span).chain(d.trace.iter().map(|t| t.span.into()));
    let place = spans.filter_map(|span| {
        let id = span.id().filter(|id| matches!(id.root(), VirtualRoot::Project))?;
        let line = world.source(id).ok().zip(world.range(span)).and_then(|(s, r)| s.lines().byte_to_line(r.start));
        Some((id.vpath().get_without_slash().to_string(), line.map(|l| l as u32 + 1)))
    });
    let (file, line) = place.into_iter().next().map_or((None, None), |(f, l)| (Some(f), l));
    let mut message = d.message.to_string();
    for hint in &d.hints {
        message.push_str(" — ");
        message.push_str(&hint.v);
    }
    let level = if d.severity == Severity::Error { "error" } else { "warning" };
    Issue { file, line, message, level: level.into() }
}

/// `backend typst-compile <projet> <fichier principal> <paquets> <pdf>` : écrit le PDF et le rapport JSON sur la sortie
/// standard. Renvoie le code de sortie.
pub fn cli(args: &[String]) -> i32 {
    let [project, main, packages, out] = args else {
        eprintln!("usage: backend {COMMAND} <project dir> <main file> <packages dir> <output.pdf>");
        return 2;
    };
    limit_memory();
    give_way();
    let (project, main, packages) = (project.clone(), main.clone(), packages.clone());
    let worker = std::thread::Builder::new().stack_size(STACK).spawn(move || compile(Path::new(&project), &main, Path::new(&packages)));
    let Ok(Ok((pdf, report))) = worker.map(|w| w.join()) else { return 1 };
    if let Some(pdf) = pdf {
        if let Err(e) = std::fs::write(out, pdf) {
            eprintln!("{out}: {e}");
            return 1;
        }
    }
    match serde_json::to_writer(std::io::stdout().lock(), &report) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

#[cfg(unix)]
fn limit_memory() {
    let limit = libc::rlimit { rlim_cur: MAX_MEMORY as libc::rlim_t, rlim_max: MAX_MEMORY as libc::rlim_t };
    unsafe { libc::setrlimit(libc::RLIMIT_AS, &limit) };
}

#[cfg(not(unix))]
fn limit_memory() {}

/// Une compilation passe après le serveur : moins prioritaire pour le processeur, et première arrêtée par Linux si la mémoire
/// de la machine vient à manquer.
#[cfg(unix)]
fn give_way() {
    unsafe { libc::nice(10) };
    let _ = std::fs::write("/proc/self/oom_score_adj", "1000");
}

#[cfg(not(unix))]
fn give_way() {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str, files: &[(&str, &str)]) -> Dir {
            let dir = Dir(std::env::temp_dir().join(format!("looty-typst-{name}-{}", std::process::id())));
            let _ = std::fs::remove_dir_all(&dir.0);
            for (path, text) in files {
                let path = dir.0.join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
            dir
        }

        fn compile(&self) -> (Option<Vec<u8>>, Report) {
            compile(&self.0.join("src"), "main.typ", &self.0.join("packages"))
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_document_of_several_files_becomes_a_pdf_with_positions() {
        let d = Dir::new("ok", &[
            ("src/main.typ", "= Titre\n\n$ integral_0^1 x dif x $\n\n#include \"chapitres/un.typ\"\n"),
            ("src/chapitres/un.typ", "#pagebreak()\nPremier chapitre.\n"),
        ]);
        let (pdf, report) = d.compile();
        assert!(pdf.unwrap().starts_with(b"%PDF"));
        assert_eq!(report.issues, vec![]);
        assert!(report.positions.iter().any(|p| (p.file.as_str(), p.line, p.page) == ("main.typ", 1, 1)));
        assert!(report.positions.iter().any(|p| (p.file.as_str(), p.line, p.page) == ("chapitres/un.typ", 2, 2)));
    }

    #[test]
    fn an_error_points_to_its_file_and_line() {
        let d = Dir::new("error", &[("src/main.typ", "#include \"a.typ\"\n"), ("src/a.typ", "Texte\n\n#inconnu()\n")]);
        let (pdf, report) = d.compile();
        assert!(pdf.is_none());
        let e = &report.issues[0];
        assert_eq!((e.file.as_deref(), e.line, e.level.as_str()), (Some("a.typ"), Some(3), "error"));
        assert!(e.message.contains("inconnu"), "{}", e.message);
    }

    #[test]
    fn a_missing_package_is_reported_and_an_installed_one_is_used() {
        let d = Dir::new("packages", &[
            ("src/main.typ", "#import \"@preview/present:1.0.0\": hello\n#hello()\n"),
            ("packages/preview/present/1.0.0/typst.toml", "[package]\nname = \"present\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n"),
            ("packages/preview/present/1.0.0/lib.typ", "#let hello() = [Bonjour]\n"),
        ]);
        let (pdf, report) = d.compile();
        assert!(pdf.is_some(), "{:?}", report.issues);
        assert!(report.missing.is_empty());
        assert_eq!(report.used, vec!["@preview/present:1.0.0"]);

        std::fs::write(d.0.join("src/main.typ"), "#import \"@preview/absent:0.2.0\": x\n").unwrap();
        let (pdf, report) = d.compile();
        assert!(pdf.is_none());
        assert_eq!(report.missing, vec!["@preview/absent:0.2.0"]);
        assert!(report.used.is_empty());
    }

    #[test]
    fn a_document_cannot_read_outside_its_project() {
        let d = Dir::new("escape", &[("secret.txt", "chut"), ("src/main.typ", "#read(\"../secret.txt\")\n")]);
        let (pdf, report) = d.compile();
        assert!(pdf.is_none());
        assert_eq!(report.issues[0].level, "error");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_does_not_lead_outside_the_project() {
        let d = Dir::new("link", &[("secret.txt", "chut"), ("src/main.typ", "#read(\"lien.txt\")\n")]);
        std::os::unix::fs::symlink(d.0.join("secret.txt"), d.0.join("src/lien.txt")).unwrap();
        assert!(d.compile().0.is_none());
    }

    #[test]
    fn a_missing_main_file_is_an_error() {
        let d = Dir::new("nomain", &[("src/other.typ", "x")]);
        let (pdf, report) = d.compile();
        assert!(pdf.is_none() && !report.issues.is_empty());
    }
}
