//! Ce qu'un document Typst peut voir : son projet, les paquets de l'instance, les polices embarquées et celles du projet.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use typst::diag::{FileError, FileResult, PackageError};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::package::PackageSpec;
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_kit::datetime::Time;
use typst_kit::files::{FileLoader, FileStore};
use typst_kit::fonts::{self, FontStore};

const MAX_FONT_FILES: usize = 100;

pub(crate) struct ProjectWorld {
    library: LazyHash<Library>,
    fonts: FontStore,
    files: FileStore<Files>,
    main: FileId,
    time: Time,
}

impl ProjectWorld {
    pub fn new(project: &Path, main: &str, packages: &Path) -> Result<Self, String> {
        let main = VirtualPath::new(main).map_err(|e| e.to_string())?;
        let mut store = FontStore::new();
        // Celles du projet d'abord : à nom égal, la première gagne.
        for font in project_fonts(project) {
            let info = font.info().clone();
            store.push((font, info));
        }
        store.extend(fonts::embedded());
        Ok(Self {
            library: LazyHash::new(Library::default()),
            fonts: store,
            files: FileStore::new(Files { project: project.to_path_buf(), packages: packages.to_path_buf(), used: Mutex::default(), missing: Mutex::default() }),
            main: RootedPath::new(VirtualRoot::Project, main).intern(),
            time: Time::system(),
        })
    }

    pub fn used(&self) -> Vec<String> {
        names(&self.files.loader().used)
    }

    pub fn missing(&self) -> Vec<String> {
        names(&self.files.loader().missing)
    }
}

impl World for ProjectWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.book()
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        self.files.source(id)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.file(id)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        self.time.today(offset)
    }
}

struct Files {
    project: PathBuf,
    packages: PathBuf,
    used: Mutex<Vec<PackageSpec>>,
    missing: Mutex<Vec<PackageSpec>>,
}

fn note(list: &Mutex<Vec<PackageSpec>>, spec: &PackageSpec) {
    if let Ok(mut list) = list.lock() {
        if !list.contains(spec) {
            list.push(spec.clone());
        }
    }
}

fn names(list: &Mutex<Vec<PackageSpec>>) -> Vec<String> {
    list.lock().map(|l| l.iter().map(ToString::to_string).collect()).unwrap_or_default()
}

impl Files {
    fn package(&self, spec: &PackageSpec) -> FileResult<PathBuf> {
        let dir = self.packages.join(spec.namespace.as_str()).join(spec.name.as_str()).join(spec.version.to_string());
        if dir.is_dir() {
            note(&self.used, spec);
            return Ok(dir);
        }
        note(&self.missing, spec);
        Err(FileError::Package(PackageError::NotFound(spec.clone())))
    }
}

impl FileLoader for Files {
    fn load(&self, id: FileId) -> FileResult<Bytes> {
        let root = match id.root() {
            VirtualRoot::Project => self.project.clone(),
            VirtualRoot::Package(spec) => self.package(spec)?,
        };
        let path = id.vpath().realize(&root).map_err(FileError::Realize)?;
        let io = |e| FileError::from_io(e, Path::new(id.vpath().get_without_slash()));
        // `VirtualPath` interdit déjà les `..` ; ceci ferme aussi la porte aux liens symboliques.
        let real = path.canonicalize().map_err(io)?;
        if !real.starts_with(root.canonicalize().map_err(io)?) {
            return Err(FileError::AccessDenied);
        }
        if real.is_dir() {
            return Err(FileError::IsDirectory);
        }
        std::fs::read(real).map(Bytes::new).map_err(io)
    }
}

fn project_fonts(project: &Path) -> Vec<Font> {
    let mut files = Vec::new();
    let mut todo = vec![project.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let (path, Ok(kind)) = (entry.path(), entry.file_type()) else { continue };
            let font = path.extension().and_then(|e| e.to_str()).is_some_and(|e| ["ttf", "otf", "ttc", "otc"].contains(&e.to_ascii_lowercase().as_str()));
            if kind.is_dir() {
                todo.push(path);
            } else if kind.is_file() && font {
                files.push(path);
            }
        }
    }
    files.sort();
    files.truncate(MAX_FONT_FILES);
    files.iter().filter_map(|f| std::fs::read(f).ok()).flat_map(|data| Font::iter(Bytes::new(data)).collect::<Vec<_>>()).collect()
}
