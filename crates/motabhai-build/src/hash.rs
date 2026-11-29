//! Content hashes of build inputs.
//!
//! Each [`Dependency`] hashes what a render can observe through it:
//!
//! - a record: its content files (`index.md`, and its language's
//!   `index.<lang>.md`), where it is served, its model and template,
//!   whether it is hidden or discoverable, where it redirects from, and its
//!   attachments' names and URLs;
//! - a query: the content paths it returns, in order;
//! - a template or databag: its source;
//! - the config: the loaded `motabhai.toml`;
//! - an asset or attachment: the file's bytes;
//! - an asset URL: where the asset is built to;
//! - a directory: every file's name and bytes;
//! - a thumbnail: where it is served and its size;
//! - Tailwind's watched output: its bytes;
//! - the sitemap: the text of `sitemap.xml`.
//!
//! Anything missing hashes to a fixed "missing" value, so a page that looked
//! for something that did not exist is rebuilt once it does.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

use motabhai_core::model::{FLOWBLOCKS_DIR, MODELS_DIR};
use motabhai_core::{Database, Query, Record};
use motabhai_render::{ASSETS_DIR, Dependency, Renderer, ThumbnailSpec};

/// A BLAKE3 hash.
pub(crate) type Hash = [u8; 32];

/// Hashes inputs against one loaded project, remembering each.
pub(crate) struct Inputs<'a> {
    root: &'a Path,
    tailwind_watch: Option<&'a Path>,
    db: &'a Database,
    renderer: &'a Renderer,
    memo: Mutex<HashMap<Dependency, Hash>>,
    /// The text of `sitemap.xml`, once the build has planned it.
    pub sitemap: OnceLock<String>,
}

impl<'a> Inputs<'a> {
    pub fn new(root: &'a Path, renderer: &'a Renderer, tailwind_watch: Option<&'a Path>) -> Self {
        Self {
            root,
            tailwind_watch,
            db: renderer.database(),
            renderer,
            memo: Mutex::new(HashMap::new()),
            sitemap: OnceLock::new(),
        }
    }

    /// The current hash of `dependency`.
    pub fn hash(&self, dependency: &Dependency) -> Hash {
        let memo = || self.memo.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(hash) = memo().get(dependency) {
            return *hash;
        }
        // Computed outside the lock, so threads hash in parallel; a value
        // computed twice is the same both times.
        let hash = self.compute(dependency);
        memo().insert(dependency.clone(), hash);
        hash
    }

    fn compute(&self, dependency: &Dependency) -> Hash {
        let mut h = Hasher::new(dependency.kind());
        match dependency {
            Dependency::Sitemap => h.optional(self.sitemap.get().map(String::as_str)),
            Dependency::Record(key) => match self.db.by_key(key) {
                Some(record) => hash_record(&mut h, record),
                None => h.missing(),
            },
            Dependency::Query(key) => match Query::from_key(key) {
                Some(query) => {
                    for record in query.all(self.db) {
                        h.text(record.path());
                    }
                }
                None => h.missing(),
            },
            Dependency::Template(name) => h.optional(self.renderer.template_source(name)),
            Dependency::Databag(name) => h.optional(self.renderer.databag_source(name)),
            Dependency::Config => h.text(&format!("{:?}", self.db.config())),
            Dependency::Asset(path) => h.file(&self.root.join(ASSETS_DIR).join(path)),
            Dependency::AssetUrl(path) => h.optional(self.renderer.asset_output(path).as_deref()),
            Dependency::Directory(name) => {
                let mut errors = Vec::new();
                for (relative, path) in motabhai_render::walk(&self.root.join(name), &mut errors) {
                    h.text(&relative);
                    h.file(&path);
                }
                if !errors.is_empty() {
                    h.missing();
                }
            }
            Dependency::Tailwind => match self.tailwind_watch {
                Some(file) => h.file(file),
                None => h.missing(),
            },
            Dependency::Thumbnail(key) => {
                match ThumbnailSpec::from_key(key).and_then(|s| self.renderer.thumbnail(&s)) {
                    Some(thumbnail) => {
                        h.text(&thumbnail.url_path);
                        h.text(&format!("{}x{}", thumbnail.width, thumbnail.height));
                    }
                    None => h.missing(),
                }
            }
            Dependency::Attachment(path) => {
                let (parent, name) = path.rsplit_once('/').unwrap_or(("/", path));
                let attachment = self
                    .db
                    .get(parent)
                    .and_then(|r| r.attachments().iter().find(|a| a.id == name));
                match attachment {
                    Some(attachment) => h.file(&attachment.file),
                    None => h.missing(),
                }
            }
            _ => h.missing(),
        }
        h.finish()
    }
}

fn hash_record(h: &mut Hasher, record: &Record) {
    h.text(record.key());
    h.text(record.url_path());
    h.text(record.model());
    h.text(record.template());
    h.flag(record.is_hidden());
    h.flag(record.is_discoverable());
    h.text(record.source().text());
    h.optional(record.alt_source().map(motabhai_core::SourceFile::text));
    for url in record.redirect_from() {
        h.text(url);
    }
    for attachment in record.attachments() {
        h.text(&attachment.id);
        h.text(&attachment.url_path);
    }
}

/// The hash of a copied file, as written.
pub(crate) fn file_hash(kind: &str, path: &Path) -> Hash {
    let mut h = Hasher::new(kind);
    h.file(path);
    h.finish()
}

/// What every stored hash was made under: this version of motabhai and the
/// project's models and flow block models. Models are not dependencies,
/// because they can change any record's fields, so a change to them
/// rebuilds everything.
pub(crate) fn fingerprint(root: &Path) -> Hash {
    let mut h = Hasher::new("fingerprint");
    h.text(env!("CARGO_PKG_VERSION"));
    let mut errors = Vec::new();
    for dir in [MODELS_DIR, FLOWBLOCKS_DIR] {
        h.text(dir);
        for (name, path) in motabhai_render::walk(&root.join(dir), &mut errors) {
            h.text(&name);
            h.file(&path);
        }
    }
    if !errors.is_empty() {
        h.missing();
    }
    h.finish()
}

/// Length-prefixed fields, so that no two inputs hash the same by
/// accident of concatenation.
struct Hasher(blake3::Hasher);

impl Hasher {
    fn new(kind: &str) -> Self {
        let mut h = Self(blake3::Hasher::new());
        h.text(kind);
        h
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.0.update(&(bytes.len() as u64).to_le_bytes());
        self.0.update(bytes);
    }

    fn text(&mut self, text: &str) {
        self.0.update(b"s");
        self.bytes(text.as_bytes());
    }

    fn flag(&mut self, flag: bool) {
        self.0.update(if flag { b"t" } else { b"f" });
    }

    fn missing(&mut self) {
        self.0.update(b"-");
    }

    fn optional(&mut self, text: Option<&str>) {
        match text {
            Some(text) => self.text(text),
            None => self.missing(),
        }
    }

    fn file(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) => {
                self.0.update(b"f");
                self.bytes(&bytes);
            }
            Err(_) => self.missing(),
        }
    }

    fn finish(&self) -> Hash {
        *self.0.finalize().as_bytes()
    }
}
