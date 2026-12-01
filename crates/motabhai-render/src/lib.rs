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
//!   (`this._id`, `this._alt`, ...), `parent`, `children` (a query),
//!   `attachments`, `url_path`, `prev`, `next` and `alternatives` (the
//!   record in each language, for a language switcher) are attributes.
//!   Queries chain with `filter(field__op=value)`, `order_by("-field")`,
//!   `limit(n)`, `offset(n)`, `include_hidden()` and
//!   `include_undiscoverable()`, and run on iteration, `first()`, `count()`
//!   or `all()`.
//! - With `[pagination]` on the model, `this.pagination`: `page`, `pages`,
//!   `per_page`, `total`, `items`, `prev` and `next`. With `[tags]`,
//!   `this.tag_pages` and `this.tag_page("rust")`; a tag page also has the
//!   global `tag` (`name`, `url_path`, `items`).
//! - A `flow` field prints as its blocks, each rendered with its block
//!   model's template, in which `this` is the block and `record` the
//!   record. `field.blocks` lists them; each has `_block` and its fields.
//! - `site`: `site.root`, `site.get("/path")` and `site.query("/path")`,
//!   in the language of the page, and `site.get("/path", "de")`.
//! - `config`: `name`, `url`, `language`, `base_path` and `alternatives`
//!   from `motabhai.toml`.
//! - `bag("name")`: the parsed `databags/name.toml`, and `bag("name.key")`
//!   or `bag("name", "key")` for a value in it.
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

mod content;
mod context;
mod deps;
mod feed;
mod filters;
pub mod images;
mod links;
mod markdown;
pub mod notebook;
mod notebook_sanitize;
mod objects;
mod values;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use minijinja::value::Value as TemplateValue;
use minijinja::{Environment, ErrorKind, UndefinedBehavior};
use motabhai_core::{Database, Error, Project, Record, Result, SourceFile};

use crate::context::{Ctx, Shared};
pub use crate::deps::Dependency;
pub use crate::filters::{ASSETS_DIR, escape_html};
pub use crate::images::{ImageInfo, Thumbnail, ThumbnailSpec, read_info};
use crate::objects::{ConfigObject, RecordObject, SiteObject};

/// The directory holding templates, relative to the project root.
pub const TEMPLATES_DIR: &str = "templates";

/// The directory holding databags, relative to the project root.
pub const DATABAGS_DIR: &str = "databags";

/// The template of the page shown for a missing URL, built to `404.html`
/// if it exists.
pub const NOT_FOUND_TEMPLATE: &str = "404.html";

/// The output of one render.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Rendered {
    /// The rendered text.
    pub output: String,
    /// Everything the render read.
    pub inputs: BTreeSet<Dependency>,
    /// The files the output refers to that the render made, by their path
    /// in the output directory (as `/`-separated names on disk, such as
    /// `blog/post/nb-3f2a9c1b0d4e5f67.png`): the images of every notebook
    /// body it printed (see [`notebook`]), each in the directory of the
    /// page of the record it belongs to. The same path always has the same
    /// bytes, since a name is made from its content, so files several
    /// renders made (a post and a list of posts printing its body, or a
    /// feed) are the same file.
    pub files: BTreeMap<String, Vec<u8>>,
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
        // The theme's templates, with the site's own laid over them.
        let theme = project.theme_dir();
        let mut templates = theme
            .as_ref()
            .map_or_default(|theme| load_templates(&theme.join(TEMPLATES_DIR), &mut errors));
        templates.extend(load_templates(&root.join(TEMPLATES_DIR), &mut errors));
        let databags = load_databags(&root.join(DATABAGS_DIR), &mut errors);
        Error::from_many(errors)?;
        Ok(Self {
            shared: Arc::new(Shared {
                db,
                root,
                theme,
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

    /// The file behind the asset `path`, such as `css/main.css`: the
    /// site's own in `assets/` if it has one, else the theme's.
    #[must_use]
    pub fn asset_file(&self, path: &str) -> PathBuf {
        self.shared.asset_file(path)
    }

    /// The image attachment with this key (see
    /// [`attachment_key`](motabhai_core::attachment_key)), if it is one.
    #[must_use]
    pub fn image(&self, key: &str) -> Option<Arc<ImageInfo>> {
        let (_, attachment) = self.shared.db.attachment(key)?;
        self.shared.image(&attachment.file)
    }

    /// The thumbnail `spec` makes, if its attachment is an image and the
    /// spec is valid.
    #[must_use]
    pub fn thumbnail(&self, spec: &ThumbnailSpec) -> Option<Thumbnail> {
        let (_, attachment) = self.shared.db.attachment(&spec.attachment)?;
        let info = self.shared.image(&attachment.file)?;
        spec.resolve(&info, &attachment.url_path)
    }

    /// Renders `record` with its template (`_template`, else its model's).
    pub fn render(&self, record: &Record) -> Result<Rendered> {
        self.render_with(record, record.template())
    }

    /// Renders `record` with the template `name`.
    pub fn render_with(&self, record: &Record, name: &str) -> Result<Rendered> {
        self.render_view(record, name, 1, record.url_path(), None)
    }

    /// Renders page `page` (from 1) of a record whose model has
    /// `[pagination]`, with its template.
    pub fn render_page(&self, record: &Record, page: usize) -> Result<Rendered> {
        let url = self.shared.db.page_url_path(record, page);
        self.render_view(record, record.template(), page, &url, None)
    }

    /// Renders the page for `tag` among the children of `record`, whose
    /// model has `[tags]`, with the tags' template.
    ///
    /// # Panics
    ///
    /// If the record's model has no `[tags]`.
    pub fn render_tag(&self, record: &Record, tag: &str) -> Result<Rendered> {
        let db = &self.shared.db;
        let tags = db
            .model(record.model())
            .and_then(|m| m.tags.as_ref())
            .expect("tag pages are of records with `[tags]`");
        let url = db.tag_url_path(record, tag).unwrap_or_default();
        self.render_view(record, &tags.template, 1, &url, Some(tag))
    }

    /// Renders the Atom feed of a record whose model has `[feed]`.
    pub fn render_feed(&self, record: &Record) -> Result<Rendered> {
        let ctx = self.context(record, record.url_path());
        feed::render(&ctx, record)
            .map_err(|error| self.convert_error(&error, ctx.take_code(), record))
    }

    /// Renders `templates/404.html` with the root record as `this`, for the
    /// page a host shows when nothing is at a URL.
    pub fn render_not_found(&self) -> Result<Rendered> {
        let root = self.shared.db.root();
        self.render_view(root, NOT_FOUND_TEMPLATE, 1, root.url_path(), None)
    }

    fn context(&self, record: &Record, url: &str) -> Arc<Ctx> {
        let ctx = Arc::new(Ctx::new(
            self.shared.clone(),
            url.to_owned(),
            record.alt().to_owned(),
        ));
        // A page depends on its record even if the template reads nothing
        // from it: the record decides the template and the URL.
        ctx.record(Dependency::Record(record.key().to_owned()));
        ctx
    }

    fn render_view(
        &self,
        record: &Record,
        name: &str,
        page: usize,
        url: &str,
        tag: Option<&str>,
    ) -> Result<Rendered> {
        let ctx = self.context(record, url);
        let mut env = environment(&ctx);
        env.add_global("this", RecordObject::page_value(&ctx, record, page));
        if let Some(tag) = tag
            && let Some(value) = content::TagObject::value(&ctx, record, tag)
        {
            env.add_global("tag", value);
        }
        let result = env
            .get_template(name)
            .and_then(|template| template.render(()));
        match result {
            Ok(output) => Ok(Rendered {
                output,
                inputs: ctx.deps.take(),
                files: ctx.files.take(),
            }),
            Err(error) => Err(self.convert_error(&error, ctx.take_code(), record)),
        }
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
            let file = record.alt_source().unwrap_or(record.source());
            let first_line = 0..file.text().find('\n').unwrap_or(file.text().len());
            let message = match (code, error.name()) {
                ("motabhai::template::not_found", Some(name)) => {
                    format!("the template `{name}` does not exist")
                }
                ("motabhai::template::not_found", None) => {
                    format!("the template `{}` does not exist", record.template())
                }
                _ => message,
            };
            file.error(code, Some(first_line), message)
        };
        match help {
            Some(help) => diagnostic.with_help(help).into(),
            None => diagnostic.into(),
        }
    }
}

/// The URL of the page at `url_path` (relative to the site root), as a link
/// on the site: under the base path, and percent-encoded.
#[must_use]
pub fn site_url(config: &motabhai_core::Config, url_path: &str) -> String {
    format!(
        "{}{}",
        config.project.base_path(),
        links::encode(url_path.trim_start_matches('/'))
    )
}

/// The absolute URL of the page at `url_path`, if the site has a
/// `project.url`.
#[must_use]
pub fn absolute_url(config: &motabhai_core::Config, url_path: &str) -> Option<String> {
    let url = config.project.url.as_deref()?;
    Some(format!(
        "{url}{}",
        links::encode(url_path.trim_start_matches('/'))
    ))
}

/// A template environment for one render, without `this`: the loader,
/// filters, functions and the `site` and `config` globals.
pub(crate) fn environment(ctx: &Arc<Ctx>) -> Environment<'static> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    // Debug mode keeps the source spans that error locations come from.
    env.set_debug(true);
    let shared = ctx.shared.clone();
    let deps = ctx.deps.clone();
    env.set_loader(move |name| {
        deps.add(Dependency::Template(name.to_owned()));
        Ok(shared.templates.get(name).map(|f| f.text().to_owned()))
    });
    filters::register(&mut env, ctx);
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

/// Every asset of `project` as (path among the assets, file), in path
/// order: the files of the theme's `assets/`, with the site's own laid
/// over them.
pub fn asset_files(project: &Project, errors: &mut Vec<Error>) -> Vec<(String, PathBuf)> {
    let mut files: std::collections::BTreeMap<String, PathBuf> = project
        .theme_dir()
        .map_or_default(|theme| walk(&theme.join(ASSETS_DIR), errors))
        .into_iter()
        .collect();
    files.extend(walk(&project.root().join(ASSETS_DIR), errors));
    files.into_iter().collect()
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
