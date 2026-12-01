//! State shared by every render, and the state of one render.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use minijinja::{Error as TemplateError, ErrorKind};
use motabhai_core::{Database, SourceFile};

use crate::deps::{Dependency, Recorder};
use crate::images::{self, ImageInfo};

/// What every render reads: the database, templates and databags, all
/// loaded once per build.
#[derive(Debug)]
pub(crate) struct Shared {
    pub db: Arc<Database>,
    pub root: PathBuf,
    /// The directory of the theme in use.
    pub theme: Option<PathBuf>,
    /// Template sources by name, such as `partials/nav.html`.
    pub templates: HashMap<String, SourceFile>,
    /// Parsed databags by name, with their source.
    pub databags: HashMap<String, (SourceFile, minijinja::Value)>,
    /// Where each built file of `assets/` is written, by its path there,
    /// once the build knows. Until then `asseturl` links to the path itself.
    pub assets: OnceLock<HashMap<String, String>>,
    /// Image files read so far, by path.
    pub images: Mutex<HashMap<PathBuf, Option<Arc<ImageInfo>>>>,
}

impl Shared {
    /// The file behind the asset `path`: the site's own if it has one,
    /// else the theme's if it has one, else where the site's would be.
    pub fn asset_file(&self, path: &str) -> PathBuf {
        let own = self.root.join(crate::ASSETS_DIR).join(path);
        if own.is_file() {
            return own;
        }
        self.theme
            .as_ref()
            .map(|theme| theme.join(crate::ASSETS_DIR).join(path))
            .filter(|file| file.is_file())
            .unwrap_or(own)
    }

    /// The image at `path`, read once per build.
    pub fn image(&self, path: &Path) -> Option<Arc<ImageInfo>> {
        let lock = || self.images.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(info) = lock().get(path) {
            return info.clone();
        }
        let info = images::read_info(path).map(Arc::new);
        lock().insert(path.to_path_buf(), info.clone());
        info
    }
}

/// One render: what it has read so far, and the page it renders.
#[derive(Debug)]
pub(crate) struct Ctx {
    pub shared: Arc<Shared>,
    pub deps: Recorder,
    /// The files the render made, by output path (see
    /// [`Rendered::files`](crate::Rendered::files)).
    pub files: Files,
    /// The URL path of the page being rendered, which relative links in
    /// templates resolve against.
    pub page_url: String,
    /// The language of the page being rendered, which content paths in
    /// templates and links resolve in.
    pub alt: String,
    /// How deep block templates are nested, to stop a block that renders
    /// its own record's flow field from recursing forever.
    pub depth: std::sync::atomic::AtomicUsize,
    /// The error code for the error being raised, set by motabhai's own
    /// filters, functions and objects. MiniJinja errors carry only a kind, so
    /// the code travels beside them.
    code: Mutex<Option<&'static str>>,
}

impl Ctx {
    pub fn new(shared: Arc<Shared>, page_url: String, alt: String) -> Self {
        Self {
            shared,
            deps: Recorder::default(),
            files: Files::default(),
            page_url,
            alt,
            depth: std::sync::atomic::AtomicUsize::new(0),
            code: Mutex::new(None),
        }
    }

    pub fn db(&self) -> &Database {
        &self.shared.db
    }

    /// The key of the record at content path `path` in this page's
    /// language.
    pub fn key_for(&self, path: &str) -> String {
        motabhai_core::record_key(path, &self.alt, &self.db().config().primary().code)
    }

    pub fn record(&self, dependency: Dependency) {
        self.deps.add(dependency);
    }

    /// The site's base path. Reading it makes the page depend on the config.
    pub fn base_path(&self) -> &str {
        self.record(Dependency::Config);
        self.db().config().project.base_path()
    }

    /// Makes an error with a motabhai error code.
    pub fn fail(&self, code: &'static str, message: impl Into<String>) -> TemplateError {
        *self.code.lock().unwrap_or_else(PoisonError::into_inner) = Some(code);
        TemplateError::new(ErrorKind::InvalidOperation, message.into())
    }

    /// The code set by the last [`fail`](Self::fail), if any.
    pub fn take_code(&self) -> Option<&'static str> {
        self.code
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

/// The files one render made, shared by every object it hands out.
#[derive(Debug, Clone, Default)]
pub(crate) struct Files(Arc<Mutex<BTreeMap<String, Vec<u8>>>>);

impl Files {
    /// Adds the file at `path` in the output directory, unless it is known.
    pub fn add(&self, path: String, bytes: Vec<u8>) {
        self.lock().entry(path).or_insert(bytes);
    }

    pub fn take(&self) -> BTreeMap<String, Vec<u8>> {
        std::mem::take(&mut *self.lock())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Vec<u8>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
