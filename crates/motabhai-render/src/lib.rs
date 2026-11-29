//! Rendering records to HTML with MiniJinja templates.
//!
//! A [`Renderer`] loads `templates/` and `databags/` once, then renders any
//! record of the [`Database`]. Each render returns its output together with
//! every input it read ([`Dependency`]), which is what incremental builds
//! compare against.
//!
//! # What templates see
//!
//! - `this`: the record being rendered. Its fields, system fields
//!   (`this._id`, ...), `parent`, `children` (a query), `attachments`,
//!   `url_path`, `prev` and `next` are attributes. Queries chain with
//!   `filter(field__op=value)`, `order_by("-field")`, `limit(n)`,
//!   `offset(n)`, `include_hidden()` and `include_undiscoverable()`, and
//!   run on iteration, `first()`, `count()` or `all()`.
//! - `site`: `site.root`, `site.get("/path")` and `site.query("/path")`.
//! - `config`: `name`, `url`, `language` and `base_path` from
//!   `motabhai.toml`.
//! - `bag("name")`: the parsed `databags/name.toml`.
//! - Attachments: `id`, `path`, `url_path`, `record`, and for images
//!   `width`, `height`, `format`, `exif` and `thumbnail(width, height,
//!   mode)` (see [`images`]).
//! - Filters: `url`, `asseturl`, `markdown` and `dateformat(format)`.
//!   `asseturl` links to where a file of `assets/` is built, which for a
//!   fingerprinted stylesheet is a name with a hash in it (see
//!   [`Renderer::set_asset_urls`]).
//!
//! Templates ending in `.html`, `.htm` or `.xml` are HTML-escaped. Using an
//! undefined name or field is an error (strict undefined), while a declared
//! field with no value is `none` and prints as nothing.
//!
//! # Why one environment per render
//!
//! Each render builds a fresh MiniJinja [`Environment`] over the shared,
//! already-read template sources. That costs a template compile per page,
//! but means the loader sees every `extends`, `include` and `import` of that
//! page, so template dependencies are exact, and the filters and objects of
//! that page can record into its own dependency set.

mod context;
mod deps;
mod filters;
pub mod images;
mod links;
mod markdown;
mod objects;
mod values;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use minijinja::value::Value as TemplateValue;
use minijinja::{Environment, ErrorKind, UndefinedBehavior};
use motabhai_core::{Database, Error, Project, Record, Result, SourceFile};

use crate::context::{Ctx, Shared};
pub use crate::deps::Dependency;
pub use crate::filters::ASSETS_DIR;
pub use crate::images::{ImageInfo, Thumbnail, ThumbnailSpec};
use crate::objects::{ConfigObject, RecordObject, SiteObject};

/// The directory holding templates, relative to the project root.
pub const TEMPLATES_DIR: &str = "templates";

/// The directory holding databags, relative to the project root.
pub const DATABAGS_DIR: &str = "databags";

/// The output of one render.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Rendered {
    /// The rendered text.
    pub output: String,
    /// Everything the render read.
    pub inputs: BTreeSet<Dependency>,
}

/// Renders records with the project's templates. Cheap to share between
/// threads: it is `Send + Sync`, and renders do not lock each other.
#[derive(Debug, Clone)]
pub struct Renderer {
    shared: Arc<Shared>,
}

impl Renderer {
    /// Reads every template and databag of `project`. Databags are parsed
    /// now, so a broken one is reported even if no page uses it; templates
    /// are compiled when a page uses them.
    pub fn new(project: &Project, db: Arc<Database>) -> Result<Self> {
        let root = project.root().to_path_buf();
        let mut errors = Vec::new();
        let templates = load_templates(&root.join(TEMPLATES_DIR), &mut errors);
        let databags = load_databags(&root.join(DATABAGS_DIR), &mut errors);
        Error::from_many(errors)?;
        Ok(Self {
            shared: Arc::new(Shared {
                db,
                root,
                templates,
                databags,
                assets: OnceLock::new(),
                images: Mutex::new(HashMap::new()),
            }),
        })
    }

    /// The database being rendered.
    #[must_use]
    pub fn database(&self) -> &Arc<Database> {
        &self.shared.db
    }

    /// The source of the template `name`, if there is one.
    #[must_use]
    pub fn template_source(&self, name: &str) -> Option<&str> {
        self.shared.templates.get(name).map(SourceFile::text)
    }

    /// The source of the databag `name`, if there is one.
    #[must_use]
    pub fn databag_source(&self, name: &str) -> Option<&str> {
        self.shared.databags.get(name).map(|(file, _)| file.text())
    }

    /// Sets where each file of `assets/` is built to, by its path there,
    /// such as `css/main.css` → `css/main.3f2a9c1b.css`. A file left out is
    /// not built, so `asseturl` refuses it. Only the first call counts.
    pub fn set_asset_urls(&self, outputs: HashMap<String, String>) {
        let _ = self.shared.assets.set(outputs);
    }

    /// Where the file `path` of `assets/` is built to, relative to the
    /// output directory, or `None` if it is not built. Before
    /// [`set_asset_urls`](Self::set_asset_urls), every existing file is
    /// built to its own path.
    #[must_use]
    pub fn asset_output(&self, path: &str) -> Option<String> {
        filters::asset_output(&self.shared, path)
    }

    /// The image attachment at `path`, a content path, if it is one.
    #[must_use]
    pub fn image(&self, path: &str) -> Option<Arc<ImageInfo>> {
        let (parent, name) = path.rsplit_once('/')?;
        let parent = if parent.is_empty() { "/" } else { parent };
        let record = self.shared.db.get(parent)?;
        let attachment = record.attachments().iter().find(|a| a.id == name)?;
        self.shared.image(&attachment.file)
    }

    /// The thumbnail `spec` makes, if its attachment is an image and the
    /// spec is valid.
    #[must_use]
    pub fn thumbnail(&self, spec: &ThumbnailSpec) -> Option<Thumbnail> {
        let info = self.image(&spec.attachment)?;
        let (parent, name) = spec.attachment.rsplit_once('/')?;
        let parent = if parent.is_empty() { "/" } else { parent };
        let record = self.shared.db.get(parent)?;
        let attachment = record.attachments().iter().find(|a| a.id == name)?;
        spec.resolve(&info, &attachment.url_path)
    }

    /// Renders `record` with its template (`_template`, else its model's).
    pub fn render(&self, record: &Record) -> Result<Rendered> {
        self.render_with(record, record.template())
    }

    /// Renders `record` with the template `name`.
    pub fn render_with(&self, record: &Record, name: &str) -> Result<Rendered> {
        let ctx = Arc::new(Ctx::new(self.shared.clone(), record.url_path().to_owned()));
        // A page depends on its record even if the template reads nothing
        // from it: the record decides the template and the URL.
        ctx.record(Dependency::Record(record.path().to_owned()));
        let env = self.environment(&ctx, record);
        let result = env
            .get_template(name)
            .and_then(|template| template.render(()));
        match result {
            Ok(output) => Ok(Rendered {
                output,
                inputs: ctx.deps.take(),
            }),
            Err(error) => Err(self.convert_error(&error, ctx.take_code(), record)),
        }
    }

    fn environment(&self, ctx: &Arc<Ctx>, record: &Record) -> Environment<'static> {
        let mut env = Environment::new();
        env.set_undefined_behavior(UndefinedBehavior::Strict);
        // Debug mode keeps the source spans that error locations come from.
        env.set_debug(true);
        let shared = self.shared.clone();
        let deps = ctx.deps.clone();
        env.set_loader(move |name| {
            deps.add(Dependency::Template(name.to_owned()));
            Ok(shared.templates.get(name).map(|f| f.text().to_owned()))
        });
        filters::register(&mut env, ctx);
        env.add_global("this", RecordObject::value(ctx, record));
        env.add_global(
            "site",
            TemplateValue::from_object(SiteObject { ctx: ctx.clone() }),
        );
        env.add_global(
            "config",
            TemplateValue::from_object(ConfigObject { ctx: ctx.clone() }),
        );
        env
    }

    /// Turns a MiniJinja error into one pointing into the template it came
    /// from, or at the record when there is no template to point into.
    fn convert_error(
        &self,
        error: &minijinja::Error,
        code: Option<&'static str>,
        record: &Record,
    ) -> Error {
        let code = code.unwrap_or(match error.kind() {
            ErrorKind::SyntaxError => "motabhai::template::syntax",
            ErrorKind::UndefinedError => "motabhai::template::undefined",
            ErrorKind::TemplateNotFound => "motabhai::template::not_found",
            _ => "motabhai::template::render",
        });
        let message = match error.detail() {
            Some(detail) => format!("{}: {detail}", error.kind()),
            None => error.kind().to_string(),
        };
        let help = match code {
            "motabhai::template::undefined" => Some(
                "check the spelling, declare the field in the model, or test it with `is defined`",
            ),
            "motabhai::template::not_found" => {
                Some("templates are looked up by their path inside `templates/`")
            }
            _ => None,
        };
        let located = error
            .name()
            .and_then(|name| self.shared.templates.get(name))
            .map(|file| {
                let span = error
                    .range()
                    .or_else(|| error.line().map(|line| line_span(file.text(), line)));
                (file, span)
            });
        let diagnostic = if let Some((file, span)) = located {
            file.error(code, span, message)
        } else {
            // No template to point into, such as when the record's own
            // template is missing: point at the record instead.
            let file = record.source();
            let first_line = 0..file.text().find('\n').unwrap_or(file.text().len());
            let message = if code == "motabhai::template::not_found" {
                format!("the template `{}` does not exist", record.template())
            } else {
                message
            };
            file.error(code, Some(first_line), message)
        };
        match help {
            Some(help) => diagnostic.with_help(help).into(),
            None => diagnostic.into(),
        }
    }
}

/// The byte range of a 1-based line.
fn line_span(text: &str, line: usize) -> std::ops::Range<usize> {
    let start: usize = text
        .split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum();
    let len = text[start..].find('\n').unwrap_or(text.len() - start);
    start..start + len
}

/// Every file under `templates/`, by its `/`-separated path there.
fn load_templates(dir: &Path, errors: &mut Vec<Error>) -> HashMap<String, SourceFile> {
    let mut templates = HashMap::new();
    for (name, path) in walk(dir, errors) {
        match SourceFile::read(&path) {
            Ok(file) => {
                templates.insert(name, file);
            }
            Err(e) => errors.push(e),
        }
    }
    templates
}

/// Every `databags/*.toml`, read and parsed, by file stem.
fn load_databags(
    dir: &Path,
    errors: &mut Vec<Error>,
) -> HashMap<String, (SourceFile, TemplateValue)> {
    let mut databags = HashMap::new();
    for (name, path) in walk(dir, errors) {
        let Some(stem) = name.strip_suffix(".toml").filter(|s| !s.contains('/')) else {
            continue;
        };
        let file = match SourceFile::read(&path) {
            Ok(file) => file,
            Err(e) => {
                errors.push(e);
                continue;
            }
        };
        match toml::from_str::<toml::Table>(file.text()) {
            Ok(table) => {
                let value = values::from_table(&table);
                databags.insert(stem.to_owned(), (file, value));
            }
            Err(e) => errors.push(file.toml_error(&e, 0).into()),
        }
    }
    databags
}

/// Lists the files under `dir` recursively as (`/`-separated relative path,
/// path), skipping names that start with `.`. A missing `dir` has no files.
pub fn walk(dir: &Path, errors: &mut Vec<Error>) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    let mut pending = vec![(String::new(), dir.to_path_buf())];
    while let Some((prefix, dir)) = pending.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                errors.push(Error::io(&dir, e));
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    errors.push(Error::io(&dir, e));
                    continue;
                }
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let relative = format!("{prefix}{name}");
            if path.is_dir() {
                pending.push((format!("{relative}/"), path));
            } else {
                files.push((relative, path));
            }
        }
    }
    files.sort();
    files
}
