//! The content database: every record of a project, loaded into memory as a
//! tree, with lookup by content path and by URL path.
//!
//! Two kinds of path exist and are kept apart on purpose:
//!
//! - The **content path** (`_path`) is where a record lives under `content/`,
//!   such as `/blog/first-post`. It never ends in `/` (except the root, `/`)
//!   and is the key for [`Database::get`] and queries.
//! - The **URL path** is where a record is served, such as
//!   `/blog/first-post/`. Records always end in `/`; attachments never do.
//!   It matches the content path by default, but `_slug` (or the parent
//!   model's `slug_format`) changes the last segment, and each language is
//!   served under its own URL prefix.
//!
//! URL paths here are relative to the site root. The render layer prepends
//! [`ProjectConfig::base_path`](crate::ProjectConfig::base_path) when it
//! writes links.
//!
//! # Alternatives
//!
//! A site with `[alternatives]` in its config has the whole record tree once
//! per language. A record of the primary language comes from `index.md`; in
//! every other language it comes from `index.<lang>.md` if there is one,
//! with each field it leaves out taken from `index.md`, and is otherwise the
//! same as the primary record.
//!
//! A record whose model allows notebooks may be `index.ipynb` instead, with
//! translations as `index.<lang>.ipynb` (see [`Format`]). Its fields fall
//! back the same way; its cells, being the body, are the translation's own. Each language's tree is served under its URL
//! prefix, and its attachments are copied beside its pages.
//!
//! A record is named by its **key**: the content path for the primary
//! language (`/blog`), and `<lang>:<path>` for the others (`de:/blog`).
//! [`Database::by_key`] looks records up by key, and queries take keys.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::error::{Error, Result, SourceFile};
use crate::field::Value;
use crate::model::{Format, MODELS_DIR, Model, Models};
use crate::project::Project;
use crate::query::{Query, normalize_path};
use crate::record::{self, Kind, ParentInfo};

/// The directory holding content, relative to the project root.
pub const CONTENT_DIR: &str = "content";

/// The file that makes a directory a Markdown record. A notebook record
/// has `index.ipynb` instead ([`Format::index_file`]).
pub const INDEX_FILE: &str = "index.md";

/// A loaded record: one directory under `content/`, in one language.
#[derive(Debug, Clone)]
pub struct Record {
    index: usize,
    parent: Option<usize>,
    children: Vec<usize>,
    id: String,
    path: String,
    alt: String,
    key: String,
    url_path: String,
    model: String,
    template: String,
    slug: String,
    hidden: bool,
    discoverable: bool,
    created: Option<jiff::civil::Date>,
    fields: BTreeMap<String, Value>,
    attachments: Vec<Attachment>,
    redirect_from: Vec<String>,
    source: SourceFile,
    alt_source: Option<SourceFile>,
    format: Format,
}

impl Record {
    /// The language of this record (`_alt`), such as `en`.
    #[must_use]
    pub fn alt(&self) -> &str {
        &self.alt
    }

    /// The key naming this record: its content path in the primary
    /// language, `<lang>:<path>` in the others. See the [module
    /// docs](self#alternatives).
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The URL paths that redirect to this record (`_redirect_from`).
    #[must_use]
    pub fn redirect_from(&self) -> &[String] {
        &self.redirect_from
    }

    /// The `index.<lang>.md` (or `index.<lang>.ipynb`) this record's
    /// language reads, if it has one.
    #[must_use]
    pub fn alt_source(&self) -> Option<&SourceFile> {
        self.alt_source.as_ref()
    }

    /// The directory name (`_id`). Empty for the root record.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The content path (`_path`), such as `/blog/first-post`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The URL path, such as `/blog/first-post/`, without the site's base
    /// path.
    #[must_use]
    pub fn url_path(&self) -> &str {
        &self.url_path
    }

    /// The model id (`_model`).
    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }

    /// The template name (`_template`).
    #[must_use]
    pub fn template(&self) -> &str {
        &self.template
    }

    /// The last URL segment(s) (`_slug`). Empty for the root record.
    #[must_use]
    pub fn slug(&self) -> &str {
        &self.slug
    }

    /// Whether the record is hidden (`_hidden`): not built, and left out of
    /// queries unless they ask for hidden records. A record under a hidden
    /// record is always hidden.
    #[must_use]
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Whether the record is discoverable (`_discoverable`): built, but left
    /// out of queries unless they ask for undiscoverable records.
    #[must_use]
    pub fn is_discoverable(&self) -> bool {
        self.discoverable
    }

    /// The day the record was created (`_created`), when its file says:
    /// the admin writes it into every page it creates.
    #[must_use]
    pub fn created(&self) -> Option<jiff::civil::Date> {
        self.created
    }

    /// Whether this is the root record.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.parent.is_none()
    }

    /// Reads a field by name. System fields (`_id`, `_path`, `_alt`,
    /// `_model`, `_template`, `_slug`, `_hidden`, `_discoverable`,
    /// `_created`) are included; `_created` has no value when the file
    /// does not set it.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Cow<'_, Value>> {
        let string = |s: &str| Some(Cow::Owned(Value::String(s.to_owned())));
        match name {
            "_id" => string(&self.id),
            "_path" => string(&self.path),
            "_alt" => string(&self.alt),
            "_model" => string(&self.model),
            "_template" => string(&self.template),
            "_slug" => string(&self.slug),
            "_hidden" => Some(Cow::Owned(Value::Boolean(self.hidden))),
            "_discoverable" => Some(Cow::Owned(Value::Boolean(self.discoverable))),
            "_created" => self.created.map(|date| Cow::Owned(Value::Date(date))),
            _ => self.fields.get(name).map(Cow::Borrowed),
        }
    }

    /// The files stored beside the content file, ordered by name.
    #[must_use]
    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    /// The record's content file in the primary language: its `index.md`
    /// or `index.ipynb`. Its path is where the record lives on disk.
    #[must_use]
    pub fn source(&self) -> &SourceFile {
        &self.source
    }

    /// The format the record is stored in, which is the same in every
    /// language: Markdown (`index.md`) or a notebook (`index.ipynb`).
    #[must_use]
    pub fn format(&self) -> Format {
        self.format
    }

    /// A query over this record's children, in its language.
    #[must_use]
    pub fn children(&self) -> Query {
        Query::children(&self.key)
    }
}

/// The key of the record at content path `path` in language `alt`, where
/// `primary` is the primary language.
#[must_use]
pub fn record_key(path: &str, alt: &str, primary: &str) -> String {
    let path = normalize_path(path);
    if alt == primary {
        path
    } else {
        format!("{alt}:{path}")
    }
}

/// Splits a record key into its language (`None` for the primary) and its
/// normalised content path.
#[must_use]
pub fn split_key(key: &str) -> (Option<&str>, String) {
    if !key.starts_with('/')
        && let Some((alt, path)) = key.split_once(':')
        && !alt.contains('/')
    {
        return (Some(alt), normalize_path(path));
    }
    (None, normalize_path(key))
}

/// The key of an attachment: its record's key, `/`, and its file name, as
/// in `/blog/post/hero.png` or `de:/blog/post/hero.png`.
#[must_use]
pub fn attachment_key(record_key: &str, name: &str) -> String {
    if record_key.ends_with('/') {
        format!("{record_key}{name}")
    } else {
        format!("{record_key}/{name}")
    }
}

/// Splits an attachment key into its record's key and its file name.
#[must_use]
pub fn split_attachment_key(key: &str) -> Option<(String, &str)> {
    let (parent, name) = key.rsplit_once('/')?;
    let parent = if parent.is_empty() || parent.ends_with(':') {
        format!("{parent}/")
    } else {
        parent.to_owned()
    };
    Some((parent, name))
}

/// A file that belongs to a record.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Attachment {
    /// The file name, such as `hero.jpg`.
    pub id: String,
    /// The content path, such as `/blog/first-post/hero.jpg`.
    pub path: String,
    /// The URL path, such as `/blog/first-post/hero.jpg`.
    pub url_path: String,
    /// The file on disk.
    pub file: PathBuf,
}

/// What a URL path resolves to.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum Resolved<'db> {
    /// A record page.
    Record(&'db Record),
    /// An attachment, with the record it belongs to.
    Attachment(&'db Record, &'db Attachment),
    /// A page that redirects to this record (`_redirect_from`).
    Redirect(&'db Record),
}

#[derive(Debug, Clone, Copy)]
enum Target {
    Record(usize),
    Attachment(usize, usize),
    Redirect(usize),
}

/// The loaded content of a project. See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Database {
    config: Config,
    models: Models,
    records: Vec<Record>,
    by_key: HashMap<String, usize>,
    by_url: HashMap<String, Target>,
}

impl Database {
    /// Loads every model and content file of `project`, validating all of
    /// them and reporting every problem found.
    pub fn load(project: &Project) -> Result<Self> {
        Self::load_inner(project, Vec::new())
    }

    /// Loads `project` as [`load`](Self::load) does, but with the content
    /// file `path` (a record's `index.md` or `index.<lang>.md`, as
    /// [`record_file`](crate::edit::record_file) names it) holding `text`
    /// instead of what is on disk. Everything that reads the record sees
    /// the draft: its own page, its children's URLs, and the translations
    /// that fall back to it. A translation's file need not exist yet.
    /// Nothing is written.
    pub fn load_with(project: &Project, path: &Path, text: &str) -> Result<Self> {
        Self::load_inner(project, vec![(path, text)])
    }

    /// Loads `project` as [`load_with`](Self::load_with) does, with each of
    /// several content files holding the text given for it instead of what
    /// is on disk. `motabhai build --execute` loads the notebooks it ran
    /// this way. Nothing is written.
    pub fn load_with_files(project: &Project, files: &[(PathBuf, String)]) -> Result<Self> {
        Self::load_inner(
            project,
            files
                .iter()
                .map(|(path, text)| (path.as_path(), text.as_str()))
                .collect(),
        )
    }

    fn load_inner(project: &Project, drafts: Vec<(&Path, &str)>) -> Result<Self> {
        let config = project.config();
        let (models, mut errors) = Models::load_project(project.root());
        check_feeds(&models, config, &mut errors);
        let mut loader = Loader {
            models: &models,
            config,
            records: Vec::new(),
            primary: Vec::new(),
            slug_spans: Vec::new(),
            errors,
            drafts,
        };
        loader.load_dir(&project.root().join(CONTENT_DIR), None, String::new());
        loader.load_alternatives();
        let by_url = loader.index_urls();
        let Loader {
            records, errors, ..
        } = loader;
        Error::from_many(errors)?;
        let by_key = records.iter().map(|r| (r.key.clone(), r.index)).collect();
        Ok(Self {
            config: config.clone(),
            models,
            records,
            by_key,
            by_url,
        })
    }

    /// The site config.
    #[must_use]
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Every model of the project.
    #[must_use]
    pub fn models(&self) -> &Models {
        &self.models
    }

    /// Looks a model up by id.
    #[must_use]
    pub fn model(&self, id: &str) -> Option<&Model> {
        self.models.get(id)
    }

    /// The root record of the primary language, at content path `/`.
    ///
    /// # Panics
    ///
    /// Never: loading fails if there is no root record.
    #[must_use]
    pub fn root(&self) -> &Record {
        &self.records[0]
    }

    /// Looks a record of the primary language up by content path. Leading
    /// and trailing slashes are optional, so `blog/first-post/` finds
    /// `/blog/first-post`. Hidden records are found too.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&Record> {
        self.by_key
            .get(&normalize_path(path))
            .map(|&i| &self.records[i])
    }

    /// Looks a record up by content path and language.
    #[must_use]
    pub fn get_alt(&self, path: &str, alt: &str) -> Option<&Record> {
        let key = record_key(path, alt, &self.config.primary().code);
        self.by_key.get(&key).map(|&i| &self.records[i])
    }

    /// Looks a record up by its [key](Record::key).
    #[must_use]
    pub fn by_key(&self, key: &str) -> Option<&Record> {
        match split_key(key) {
            (None, path) => self.get(&path),
            (Some(alt), path) => self.get_alt(&path, alt),
        }
    }

    /// The attachment with this [key](attachment_key), and its record.
    #[must_use]
    pub fn attachment(&self, key: &str) -> Option<(&Record, &Attachment)> {
        let (record, name) = split_attachment_key(key)?;
        let record = self.by_key(&record)?;
        let attachment = record.attachments().iter().find(|a| a.id == name)?;
        Some((record, attachment))
    }

    /// The same record in every language, in the order of the config.
    pub fn alternatives_of<'a>(&'a self, record: &'a Record) -> impl Iterator<Item = &'a Record> {
        self.config
            .alternatives
            .iter()
            .filter_map(|alt| self.get_alt(&record.path, &alt.code))
    }

    /// Every record in every language: the primary language first, parents
    /// before children, siblings by `_id`.
    pub fn records(&self) -> impl ExactSizeIterator<Item = &Record> {
        self.records.iter()
    }

    /// How many pages `record` lists its children on: 1, or more for a
    /// model with `[pagination]`.
    #[must_use]
    pub fn page_count(&self, record: &Record) -> usize {
        let Some(pagination) = self
            .model(&record.model)
            .and_then(|m| m.pagination.as_ref())
        else {
            return 1;
        };
        record
            .children()
            .count(self)
            .div_ceil(pagination.per_page)
            .max(1)
    }

    /// The URL path of page `page` (from 1) of `record`.
    #[must_use]
    pub fn page_url_path(&self, record: &Record, page: usize) -> String {
        match self
            .model(&record.model)
            .and_then(|m| m.pagination.as_ref())
        {
            Some(pagination) if page > 1 => {
                format!("{}{}/{page}/", record.url_path, pagination.url_suffix)
            }
            _ => record.url_path.clone(),
        }
    }

    /// The tags of `record`'s children, for a model with `[tags]`: every
    /// distinct value of the tag field among the children its `children`
    /// query lists, sorted alphabetically, ignoring case.
    #[must_use]
    pub fn tags(&self, record: &Record) -> Vec<String> {
        let Some(tags) = self.model(&record.model).and_then(|m| m.tags.as_ref()) else {
            return Vec::new();
        };
        let mut all: Vec<String> = record
            .children()
            .all(self)
            .into_iter()
            .filter_map(|child| match child.get(&tags.field).as_deref() {
                Some(Value::List(items)) => Some(items.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        all.sort_by_cached_key(|tag| (tag.to_lowercase(), tag.clone()));
        all.dedup();
        all
    }

    /// The URL path of the page for `tag` among `record`'s children, if its
    /// model has `[tags]`.
    #[must_use]
    pub fn tag_url_path(&self, record: &Record, tag: &str) -> Option<String> {
        let tags = self.model(&record.model)?.tags.as_ref()?;
        let slug = crate::record::slugify(tag);
        let slug = if slug.is_empty() { tag } else { &slug };
        Some(format!("{}{}/{slug}/", record.url_path, tags.url_suffix))
    }

    /// The URL path of `record`'s Atom feed, if its model has `[feed]`.
    #[must_use]
    pub fn feed_url_path(&self, record: &Record) -> Option<String> {
        let feed = self.model(&record.model)?.feed.as_ref()?;
        Some(format!("{}{}", record.url_path, feed.filename))
    }

    /// The number of records, counting each language of a record.
    #[must_use]
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Always false: a loaded database has at least the root record.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The parent of `record`, or `None` for the root.
    #[must_use]
    pub fn parent(&self, record: &Record) -> Option<&Record> {
        record.parent.map(|i| &self.records[i])
    }

    /// All direct children of `record` ordered by `_id`, including hidden and
    /// undiscoverable ones. Templates should use [`Record::children`], which
    /// applies the model's ordering and visibility rules.
    pub fn child_records(&self, record: &Record) -> impl Iterator<Item = &Record> {
        record.children.iter().map(|&i| &self.records[i])
    }

    /// The records before and after `record` in its parent's default
    /// `children` query. Both are `None` for the root, and for a record that
    /// query leaves out (a hidden or undiscoverable one).
    #[must_use]
    pub fn siblings(&self, record: &Record) -> (Option<&Record>, Option<&Record>) {
        let Some(parent) = self.parent(record) else {
            return (None, None);
        };
        let list = parent.children().all(self);
        let Some(pos) = list.iter().position(|r| r.index == record.index) else {
            return (None, None);
        };
        let prev = pos.checked_sub(1).map(|i| list[i]);
        (prev, list.get(pos + 1).copied())
    }

    /// Finds the record or attachment served at `url_path`, such as
    /// `/blog/first-post/`, `/blog/first-post`,
    /// `/blog/first-post/index.html` or `/blog/first-post/hero.jpg`, or the
    /// record a `_redirect_from` URL redirects to. Hidden records and their
    /// attachments are not served, so they do not resolve.
    #[must_use]
    pub fn resolve_url(&self, url_path: &str) -> Option<Resolved<'_>> {
        let path = url_path.split(['?', '#']).next().unwrap_or_default();
        let path = path.strip_suffix("index.html").unwrap_or(path);
        match self.by_url.get(&url_key(path))? {
            Target::Record(i) => Some(Resolved::Record(&self.records[*i])),
            Target::Attachment(i, a) => {
                let record = &self.records[*i];
                Some(Resolved::Attachment(record, &record.attachments[*a]))
            }
            Target::Redirect(i) => Some(Resolved::Redirect(&self.records[*i])),
        }
    }
}

/// An Atom feed needs absolute URLs, so a model with `[feed]` needs the
/// site's `project.url`.
fn check_feeds(models: &Models, config: &Config, errors: &mut Vec<Error>) {
    if config.project.url.is_some() {
        return;
    }
    for model in models.iter() {
        let Some(feed) = &model.feed else { continue };
        match SourceFile::read(&model.source) {
            Ok(file) => errors.push(
                file.error(
                    "motabhai::model::feed_without_url",
                    Some(feed.span.clone()),
                    "an Atom feed needs the site's URL",
                )
                .with_help("set `project.url` in `motabhai.toml`; feeds link to every entry with an absolute URL")
                .into(),
            ),
            Err(e) => errors.push(e),
        }
    }
}

/// The lookup key for a URL path: with a leading `/` and no trailing one, so
/// `/a/` and `/a` collide, as they would in the output directory.
fn url_key(path: &str) -> String {
    normalize_path(path)
}

struct Loader<'m> {
    models: &'m Models,
    config: &'m Config,
    records: Vec<Record>,
    /// What the primary records said themselves, before inheritance, which
    /// their alternatives start from. One per primary record.
    primary: Vec<Own>,
    /// The `_slug` span of each record, for duplicate URL errors.
    slug_spans: Vec<std::ops::Range<usize>>,
    errors: Vec<Error>,
    /// Content files to read as this text rather than from disk.
    drafts: Vec<(&'m Path, &'m str)>,
}

/// What a primary record set itself, which its alternatives fall back to.
struct Own {
    /// `_slug`, if the record set it.
    slug: Option<String>,
    /// Whether it is hidden on its own account (`_hidden`, or its parent
    /// model's `children.hidden`), before inheriting a hidden parent.
    hidden: bool,
    /// Its `index.<lang>.md` files.
    alternatives: Vec<(String, PathBuf)>,
}

impl Loader<'_> {
    /// The content file `path`: the draft's text if it is the drafted
    /// file, else what is on disk.
    fn read(&self, path: &Path) -> Result<SourceFile> {
        match self.drafts.iter().find(|(drafted, _)| *drafted == path) {
            Some((_, text)) => Ok(SourceFile::new(path, (*text).to_owned())),
            None => SourceFile::read(path),
        }
    }

    /// A record directory's listing and content file (`index.md` or
    /// `index.ipynb`), or `None` after reporting why there are none.
    fn read_dir(&mut self, dir: &Path) -> Option<(Listing, SourceFile)> {
        let [markdown, notebook] =
            [Format::Markdown, Format::Notebook].map(|f| dir.join(f.index_file()));
        let index = match (markdown.is_file(), notebook.is_file()) {
            (true, false) => markdown,
            (false, true) => notebook,
            (true, true) => {
                self.errors.push(Error::TwoContentFiles {
                    dir: dir.to_path_buf(),
                    first: Format::Markdown.index_file().to_owned(),
                    second: Format::Notebook.index_file().to_owned(),
                });
                return None;
            }
            (false, false) => {
                self.errors.push(Error::MissingIndex {
                    dir: dir.to_path_buf(),
                });
                return None;
            }
        };
        let read = list_dir(dir).and_then(|mut listing| {
            self.list_draft(dir, &mut listing);
            Ok((listing, self.read(&index)?))
        });
        let (listing, file) = read.map_err(|e| self.errors.push(e)).ok()?;
        for pair in listing.alternatives.windows(2) {
            let [(lang, first), (other, second)] = pair else {
                continue;
            };
            if lang == other {
                let name = |p: &Path| {
                    p.file_name()
                        .map_or_default(|n| n.to_string_lossy().into_owned())
                };
                self.errors.push(Error::TwoContentFiles {
                    dir: dir.to_path_buf(),
                    first: name(first),
                    second: name(second),
                });
            }
        }
        Some((listing, file))
    }

    /// Adds each drafted file in `dir` to its listing if it is a
    /// translation that has no file yet.
    fn list_draft(&self, dir: &Path, listing: &mut Listing) {
        for &(drafted, _) in &self.drafts {
            if drafted.parent() != Some(dir) {
                continue;
            }
            let name = drafted.file_name().map(|n| n.to_string_lossy());
            let Some(lang) = name.as_deref().and_then(alternative_of).map(|(l, _)| l) else {
                continue;
            };
            if !listing
                .alternatives
                .iter()
                .any(|(l, path)| l == lang && path == drafted)
            {
                listing
                    .alternatives
                    .push((lang.to_owned(), drafted.to_path_buf()));
                listing.alternatives.sort();
            }
        }
    }

    fn load_dir(&mut self, dir: &Path, parent: Option<usize>, id: String) {
        let Some((listing, file)) = self.read_dir(dir) else {
            return;
        };
        let parent_record = parent.map(|i| &self.records[i]);
        let parent_model = parent_record.and_then(|p| self.models.get(&p.model));
        let info = ParentInfo {
            model: parent_model,
            is_root: parent.is_none(),
        };
        // A file too broken to parse is reported, and its subtree skipped
        // rather than validated against guessed defaults.
        let Some(parsed) = record::parse(&file, self.models, info, Kind::Primary, &mut self.errors)
        else {
            return;
        };

        let own_slug = parsed.slug.as_ref().map(|(slug, _)| slug.clone());
        let (slug, slug_span) = if let Some((slug, span)) = parsed.slug {
            (slug, span)
        } else {
            let format = parent_model.and_then(|m| m.children.slug_format.as_ref());
            let slug = format.and_then(|format| {
                apply_slug_format(
                    &mut self.errors,
                    format,
                    &file,
                    &parsed.head_span,
                    &id,
                    &parsed.fields,
                )
            });
            (slug.unwrap_or_else(|| id.clone()), parsed.head_span.clone())
        };
        let (path, url_path) = match parent_record {
            None => ("/".to_owned(), self.config.primary().url_prefix.clone()),
            Some(p) => (join_path(&p.path, &id), format!("{}{slug}/", p.url_path)),
        };
        let own_hidden = parsed
            .hidden
            .unwrap_or_else(|| parent_model.is_some_and(|m| m.children.hidden));
        let hidden = parent_record.is_some_and(|p| p.hidden) || own_hidden;

        let attachments: Vec<Attachment> = listing
            .files
            .into_iter()
            .map(|(name, file)| Attachment {
                path: join_path(&path, &name),
                url_path: format!("{url_path}{name}"),
                id: name,
                file,
            })
            .collect();
        if let Some(model) = self.models.get(&parsed.model) {
            check_attachments(
                &mut self.errors,
                &file,
                &parsed.head_span,
                model,
                &attachments,
            );
        }

        let index = self.records.len();
        self.records.push(Record {
            index,
            parent,
            children: Vec::new(),
            id,
            key: path.clone(),
            path,
            alt: self.config.primary().code.clone(),
            url_path,
            model: parsed.model,
            template: parsed.template,
            slug,
            hidden,
            discoverable: parsed.discoverable.unwrap_or(true),
            created: parsed.created,
            fields: parsed.fields,
            attachments,
            redirect_from: parsed.redirect_from,
            source: file,
            alt_source: None,
            format: parsed.format,
        });
        self.primary.push(Own {
            slug: own_slug,
            hidden: own_hidden,
            alternatives: listing.alternatives,
        });
        self.slug_spans.push(slug_span);
        if let Some(p) = parent {
            self.records[p].children.push(index);
        }
        for (name, subdir) in listing.dirs {
            self.load_dir(&subdir, Some(index), name);
        }
    }
}

/// Reports attachments of a record whose model allows none.
fn check_attachments(
    errors: &mut Vec<Error>,
    file: &SourceFile,
    span: &std::ops::Range<usize>,
    model: &Model,
    attachments: &[Attachment],
) {
    if model.attachments.enabled || attachments.is_empty() {
        return;
    }
    let names: Vec<&str> = attachments.iter().map(|a| a.id.as_str()).collect();
    errors.push(
        file.error(
            "motabhai::content::attachments_not_allowed",
            Some(span.clone()),
            format!(
                "records using the `{}` model cannot have attachments, but this one has {}",
                model.id,
                names.join(", ")
            ),
        )
        .with_help(format!(
            "remove the files, or set `attachments.enabled = true` in `{MODELS_DIR}/{}.toml`",
            model.id
        ))
        .into(),
    );
}

/// The slug a parent's `slug_format` gives a record, reporting why if it
/// cannot.
fn apply_slug_format(
    errors: &mut Vec<Error>,
    format: &crate::model::SlugFormat,
    file: &SourceFile,
    span: &std::ops::Range<usize>,
    id: &str,
    fields: &BTreeMap<String, Value>,
) -> Option<String> {
    let get = |name: &str| match name {
        "_id" => Some(Value::String(id.to_owned())),
        _ => fields.get(name).cloned(),
    };
    match format.apply(&get) {
        Ok(slug) => Some(slug),
        Err(problem) => {
            errors.push(
                file.error(
                    "motabhai::content::invalid_slug_format",
                    Some(span.clone()),
                    format!("cannot make this record's slug from {:?}", format.text),
                )
                .with_label(problem)
                .with_help("set the field, or give the record its own `_slug`")
                .into(),
            );
            None
        }
    }
}

impl Loader<'_> {
    /// Makes each record of the primary tree again for every other
    /// language, reading `index.<lang>.md` where there is one, and reports
    /// alternative files for languages the config does not have.
    fn load_alternatives(&mut self) {
        let config = self.config;
        let primary = config.primary().code.clone();
        for own in &self.primary {
            for (lang, file) in &own.alternatives {
                if config.alternative(lang).is_some_and(|a| !a.primary) {
                    continue;
                }
                let text = self.read(file);
                match text {
                    Ok(source) => {
                        let help = if *lang == primary {
                            format!(
                                "`{lang}` is the primary language, whose content is `index.md` or `index.ipynb`"
                            )
                        } else {
                            format!(
                                "add `[alternatives.{lang}]` to `motabhai.toml`, or rename the file"
                            )
                        };
                        self.errors.push(
                            source
                                .error(
                                    "motabhai::content::unknown_alternative",
                                    Some(record::head_span(source.text())),
                                    format!("the site has no alternative language `{lang}`"),
                                )
                                .with_help(help)
                                .into(),
                        );
                    }
                    Err(e) => self.errors.push(e),
                }
            }
        }
        let count = self.records.len();
        for alternative in config.alternatives.iter().filter(|a| !a.primary) {
            let base = self.records.len();
            for i in 0..count {
                self.load_alternative(i, base, alternative);
            }
        }
    }

    /// Reads and parses the `index.<lang>.md` of primary record `i` for
    /// `alternative`, if it has one.
    fn read_alternative(
        &mut self,
        i: usize,
        alternative: &crate::config::Alternative,
    ) -> Option<(SourceFile, Option<record::ParsedRecord>)> {
        let primary = &self.records[i];
        let (_, path) = self.primary[i]
            .alternatives
            .iter()
            .find(|(lang, _)| *lang == alternative.code)?;
        let source = match self.read(path) {
            Ok(source) => source,
            Err(e) => {
                self.errors.push(e);
                return None;
            }
        };
        let format = record::format_of(path);
        if format != primary.format {
            let primary_name = primary
                .source
                .path()
                .file_name()
                .map_or_default(|n| n.to_string_lossy().into_owned());
            let span = match format {
                Format::Markdown => Some(record::head_span(source.text())),
                Format::Notebook => None,
            };
            self.errors.push(
                source
                    .error(
                        "motabhai::content::translation_format_mismatch",
                        span,
                        format!(
                            "this translation is {}, but the record is {} (`{primary_name}`)",
                            describe(format),
                            describe(primary.format)
                        ),
                    )
                    .with_help(format!(
                        "a translation is in the format of its record: name it `index.{}.{}`",
                        alternative.code,
                        primary.format.extension()
                    ))
                    .into(),
            );
            return None;
        }
        let info = ParentInfo {
            model: primary
                .parent
                .and_then(|p| self.models.get(&self.records[p].model)),
            is_root: primary.parent.is_none(),
        };
        let model = primary.model.clone();
        let parsed = record::parse(
            &source,
            self.models,
            info,
            Kind::Alternative(&model),
            &mut self.errors,
        );
        Some((source, parsed))
    }

    /// Makes the record `i` of the primary tree in `alternative`, whose
    /// records start at index `base`.
    fn load_alternative(
        &mut self,
        i: usize,
        base: usize,
        alternative: &crate::config::Alternative,
    ) {
        let read = self.read_alternative(i, alternative);
        let primary = &self.records[i];
        let own = &self.primary[i];
        let parent = primary.parent.map(|p| base + p);
        let mut fields = primary.fields.clone();
        let mut template = primary.template.clone();
        let mut hidden = own.hidden;
        let mut discoverable = primary.discoverable;
        let mut created = primary.created;
        let mut slug = own.slug.clone();
        let mut redirect_from = Vec::new();
        let mut slug_span = self.slug_spans[i].clone();
        let (source, parsed) = read.map_or((None, None), |(s, p)| (Some(s), p));
        if let Some(parsed) = parsed {
            fields.extend(parsed.fields);
            if parsed.template_set {
                template = parsed.template;
            }
            hidden = parsed.hidden.unwrap_or(hidden);
            discoverable = parsed.discoverable.unwrap_or(discoverable);
            created = parsed.created.or(created);
            slug_span = parsed.head_span;
            if let Some((own_slug, span)) = parsed.slug {
                slug = Some(own_slug);
                slug_span = span;
            }
            redirect_from = parsed.redirect_from;
        }
        // Without its own file, a record has the primary's fields, and so
        // the slug its parent's format gave the primary record.
        let format = primary
            .parent
            .and_then(|p| self.models.get(&self.records[p].model))
            .and_then(|m| m.children.slug_format.as_ref());
        let slug = match (slug, format, &source) {
            (Some(slug), _, _) => slug,
            (None, Some(format), Some(source)) => {
                let id = primary.id.clone();
                apply_slug_format(&mut self.errors, format, source, &slug_span, &id, &fields)
                    .unwrap_or(id)
            }
            _ => primary.slug.clone(),
        };
        let primary = &self.records[i];
        let url_path = match parent {
            None => alternative.url_prefix.clone(),
            Some(p) => format!("{}{slug}/", self.records[p].url_path),
        };
        let hidden = parent.is_some_and(|p| self.records[p].hidden) || hidden;
        let attachments = primary
            .attachments
            .iter()
            .map(|a| Attachment {
                id: a.id.clone(),
                path: a.path.clone(),
                url_path: format!("{url_path}{}", a.id),
                file: a.file.clone(),
            })
            .collect();
        let index = self.records.len();
        let record = Record {
            index,
            parent,
            children: Vec::new(),
            id: primary.id.clone(),
            path: primary.path.clone(),
            alt: alternative.code.clone(),
            key: format!("{}:{}", alternative.code, primary.path),
            url_path,
            model: primary.model.clone(),
            template,
            slug,
            hidden,
            discoverable,
            created,
            fields,
            attachments,
            redirect_from,
            source: primary.source.clone(),
            alt_source: source,
            format: primary.format,
        };
        self.records.push(record);
        self.slug_spans.push(slug_span);
        if let Some(p) = parent {
            self.records[p].children.push(index);
        }
    }

    /// Maps every served URL to its record or attachment, reporting any URL
    /// claimed twice.
    fn index_urls(&mut self) -> HashMap<String, Target> {
        let mut by_url: HashMap<String, Target> = HashMap::new();
        for (i, record) in self.records.iter().enumerate() {
            if record.hidden {
                continue;
            }
            let targets = std::iter::once((record.url_path.as_str(), Target::Record(i)))
                .chain(
                    record
                        .attachments
                        .iter()
                        .enumerate()
                        .map(|(a, att)| (att.url_path.as_str(), Target::Attachment(i, a))),
                )
                .chain(
                    record
                        .redirect_from
                        .iter()
                        .map(|url| (url.as_str(), Target::Redirect(i))),
                );
            for (url, target) in targets {
                if let Some(existing) = by_url.get(&url_key(url)) {
                    let other = match *existing {
                        Target::Record(j) => self.records[j].key.clone(),
                        Target::Attachment(j, a) => {
                            attachment_key(&self.records[j].key, &self.records[j].attachments[a].id)
                        }
                        Target::Redirect(j) => {
                            format!("a redirect to `{}`", self.records[j].key)
                        }
                    };
                    let file = record.alt_source.as_ref().unwrap_or(&record.source);
                    self.errors.push(
                        file.error(
                            "motabhai::content::duplicate_url",
                            Some(self.slug_spans[i].clone()),
                            format!("the URL `{url}` is already used by `{other}`"),
                        )
                        .with_help(
                            "change `_slug` or rename the directory so each page has its own URL",
                        )
                        .into(),
                    );
                } else {
                    by_url.insert(url_key(url), target);
                }
            }
        }
        by_url
    }
}

fn join_path(parent: &str, name: &str) -> String {
    if parent == "/" {
        format!("/{name}")
    } else {
        format!("{parent}/{name}")
    }
}

/// A record directory: its attachments, alternatives (by language) and
/// subdirectories, each sorted by name.
struct Listing {
    files: Vec<(String, PathBuf)>,
    alternatives: Vec<(String, PathBuf)>,
    dirs: Vec<(String, PathBuf)>,
}

/// Lists a record directory. `index.md` or `index.ipynb` is the record
/// itself, `index.<lang>.md` and `index.<lang>.ipynb` files are its
/// alternatives, and names starting with `.` are ignored.
fn list_dir(dir: &Path) -> Result<Listing> {
    let mut listing = Listing {
        files: Vec::new(),
        alternatives: Vec::new(),
        dirs: Vec::new(),
    };
    let entries = std::fs::read_dir(dir).map_err(|e| Error::io(dir, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| Error::io(dir, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || is_index_file(&name) {
            continue;
        }
        let path = entry.path();
        if let Some((lang, _)) = alternative_of(&name).filter(|_| path.is_file()) {
            listing.alternatives.push((lang.to_owned(), path));
        } else if path.is_dir() {
            listing.dirs.push((name, path));
        } else {
            listing.files.push((name, path));
        }
    }
    listing.files.sort();
    listing.alternatives.sort();
    listing.dirs.sort();
    Ok(listing)
}

/// Whether `name` is the content file of a record in some format:
/// `index.md` or `index.ipynb`.
pub(crate) fn is_index_file(name: &str) -> bool {
    [Format::Markdown, Format::Notebook]
        .iter()
        .any(|f| f.index_file() == name)
}

/// The language and format of an alternative's file name,
/// `index.<lang>.md` or `index.<lang>.ipynb`.
pub(crate) fn alternative_of(name: &str) -> Option<(&str, Format)> {
    let (rest, extension) = name.strip_prefix("index.")?.rsplit_once('.')?;
    let format = Format::from_extension(extension)?;
    Some((rest, format)).filter(|(lang, _)| !lang.is_empty() && !lang.contains('.'))
}

/// A format as a translation error names it.
fn describe(format: Format) -> &'static str {
    match format {
        Format::Markdown => "Markdown",
        Format::Notebook => "a notebook",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::{Filter, OrderKey};
    use jiff::civil::date;

    fn fixture() -> Database {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/site");
        Database::load(&Project::open(&root).unwrap()).unwrap()
    }

    fn paths(records: &[&Record]) -> Vec<String> {
        records.iter().map(|r| r.path().to_owned()).collect()
    }

    #[test]
    fn database_is_send_and_sync() {
        fn check<T: Send + Sync>() {}
        check::<Database>();
    }

    #[test]
    fn loads_the_fixture_tree() {
        let db = fixture();
        assert_eq!(db.models().len(), 3);
        let root = db.root();
        assert!(root.is_root());
        assert_eq!(root.path(), "/");
        assert_eq!(root.id(), "");
        assert_eq!(root.model(), "page");
        assert_eq!(root.template(), "page.html");
        assert_eq!(
            paths(&db.child_records(root).collect::<Vec<_>>()),
            ["/about", "/blog"]
        );

        let post = db.get("/blog/first-post").unwrap();
        assert_eq!(post.model(), "blog-post");
        assert_eq!(
            post.get("title").as_deref(),
            Some(&Value::from("First post"))
        );
        assert_eq!(
            post.get("pub_date").as_deref(),
            Some(&Value::Date(date(2026, 11, 29)))
        );
        assert_eq!(
            post.get("tags").as_deref(),
            Some(&Value::List(vec!["rust".into(), "cms".into()]))
        );
        assert_eq!(
            post.get("body").as_deref(),
            Some(&Value::Markdown("Markdown body goes here.".into()))
        );
        // A default from the model.
        assert_eq!(
            post.get("featured").as_deref(),
            Some(&Value::Boolean(false))
        );
        assert_eq!(db.parent(post).unwrap().path(), "/blog");
        assert_eq!(post.attachments().len(), 1);
        assert_eq!(post.attachments()[0].id, "hero.png");
        assert_eq!(post.attachments()[0].path, "/blog/first-post/hero.png");

        // The model comes from the parent's `children.model`.
        assert_eq!(db.get("/blog/second-post").unwrap().model(), "blog-post");
    }

    #[test]
    fn system_fields() {
        let db = fixture();
        let post = db.get("blog/first-post/").unwrap();
        assert_eq!(post.get("_id").as_deref(), Some(&Value::from("first-post")));
        assert_eq!(
            post.get("_path").as_deref(),
            Some(&Value::from("/blog/first-post"))
        );
        assert_eq!(
            post.get("_model").as_deref(),
            Some(&Value::from("blog-post"))
        );
        assert_eq!(post.get("_hidden").as_deref(), Some(&Value::Boolean(false)));
        assert!(db.get("/blog/draft").unwrap().is_hidden());
        assert!(!db.get("/blog/unlisted").unwrap().is_discoverable());
        let about = db.get("/about").unwrap();
        assert_eq!(about.slug(), "about-us");
        assert_eq!(about.template(), "about.html");
    }

    #[test]
    fn urls_resolve_in_both_directions() {
        let db = fixture();
        assert_eq!(db.root().url_path(), "/");
        assert_eq!(db.get("/blog").unwrap().url_path(), "/blog/");
        assert_eq!(db.get("/about").unwrap().url_path(), "/about-us/");

        let resolve = |url: &str| match db.resolve_url(url) {
            Some(Resolved::Record(r) | Resolved::Redirect(r)) => Some(r.path().to_owned()),
            Some(Resolved::Attachment(_, a)) => Some(a.path.clone()),
            None => None,
        };
        assert_eq!(resolve("/").as_deref(), Some("/"));
        assert_eq!(resolve("/index.html").as_deref(), Some("/"));
        assert_eq!(resolve("/about-us/").as_deref(), Some("/about"));
        assert_eq!(resolve("/about-us").as_deref(), Some("/about"));
        assert_eq!(resolve("/about/"), None, "the slug replaces the id");
        assert_eq!(
            resolve("/blog/first-post/index.html?x=1").as_deref(),
            Some("/blog/first-post")
        );
        assert_eq!(
            resolve("/blog/first-post/hero.png").as_deref(),
            Some("/blog/first-post/hero.png")
        );
        assert_eq!(
            resolve("/blog/draft/"),
            None,
            "hidden records are not served"
        );
        assert_eq!(
            resolve("/blog/unlisted/").as_deref(),
            Some("/blog/unlisted"),
            "undiscoverable records are still served"
        );
        // Every served record's URL resolves back to it.
        for record in db.records().filter(|r| !r.is_hidden()) {
            assert!(
                matches!(db.resolve_url(record.url_path()), Some(Resolved::Record(r)) if r.path() == record.path())
            );
        }
    }

    #[test]
    fn children_use_the_model_order_and_hide_records() {
        let db = fixture();
        // `blog` orders children by `-pub_date`; draft and unlisted are left out.
        let blog = db.get("/blog").unwrap();
        assert_eq!(
            paths(&blog.children().all(&db)),
            ["/blog/second-post", "/blog/first-post"]
        );
        assert_eq!(
            paths(&blog.children().include_hidden(true).all(&db)),
            ["/blog/draft", "/blog/second-post", "/blog/first-post"]
        );
        assert_eq!(
            paths(
                &blog
                    .children()
                    .include_hidden(true)
                    .include_undiscoverable(true)
                    .all(&db)
            ),
            [
                "/blog/unlisted",
                "/blog/draft",
                "/blog/second-post",
                "/blog/first-post"
            ]
        );
        // Without a model order, children come in `_id` order.
        assert_eq!(paths(&db.root().children().all(&db)), ["/about", "/blog"]);
    }

    #[test]
    fn queries_filter_order_and_slice() {
        let db = fixture();
        let posts = Query::children("/blog");
        assert_eq!(
            paths(&posts.clone().order_by([OrderKey::asc("title")]).all(&db)),
            ["/blog/first-post", "/blog/second-post"]
        );
        assert_eq!(
            paths(
                &posts
                    .clone()
                    .filter(Filter::contains("tags", "cms"))
                    .all(&db)
            ),
            ["/blog/first-post"]
        );
        assert_eq!(
            paths(&posts.clone().filter(Filter::truthy("featured")).all(&db)),
            ["/blog/second-post"]
        );
        assert_eq!(
            paths(
                &posts
                    .clone()
                    .filter(Filter::lt("pub_date", date(2026, 12, 1)))
                    .all(&db)
            ),
            ["/blog/first-post"]
        );
        assert_eq!(
            paths(
                &posts
                    .clone()
                    .filter(Filter::Not(Box::new(Filter::eq("_id", "first-post"))))
                    .all(&db)
            ),
            ["/blog/second-post"]
        );
        assert_eq!(
            paths(
                &posts
                    .clone()
                    .filter(Filter::Or(vec![
                        Filter::eq("category", "life"),
                        Filter::eq("title", "First post"),
                    ]))
                    .all(&db)
            ),
            ["/blog/second-post", "/blog/first-post"]
        );
        assert_eq!(posts.count(&db), 2);
        assert_eq!(posts.clone().limit(1).count(&db), 1);
        assert_eq!(
            posts.clone().offset(1).first(&db).unwrap().path(),
            "/blog/first-post"
        );
        assert_eq!(posts.clone().offset(5).first(&db).map(Record::path), None);
        assert!(Query::children("/nope").all(&db).is_empty());
        // A missing field never equals anything but is always "not equal".
        assert_eq!(posts.clone().filter(Filter::eq("nope", 1)).count(&db), 0);
        assert_eq!(posts.clone().filter(Filter::ne("nope", 1)).count(&db), 2);
    }

    #[test]
    fn siblings_follow_the_default_order() {
        let db = fixture();
        let (prev, next) = db.siblings(db.get("/blog/first-post").unwrap());
        assert_eq!(prev.map(Record::path), Some("/blog/second-post"));
        assert_eq!(next.map(Record::path), None);
        let (prev, next) = db.siblings(db.get("/blog/draft").unwrap());
        assert!(prev.is_none() && next.is_none());
        assert!(matches!(db.siblings(db.root()), (None, None)));
    }

    #[test]
    fn alternatives_are_recognised() {
        assert_eq!(
            alternative_of("index.de.md"),
            Some(("de", Format::Markdown))
        );
        assert_eq!(alternative_of("index.md"), None);
        assert_eq!(alternative_of("index.tar.gz.md"), None);
        assert_eq!(alternative_of("notes.md"), None);
    }

    /// Writes a small project to a temporary directory.
    fn temp_site(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("motabhai.toml"),
            "[project]\nname = \"T\"\n",
        )
        .unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }

    fn load_errors(files: &[(&str, &str)]) -> Vec<String> {
        let dir = temp_site(files);
        let err = Database::load(&Project::open(dir.path()).unwrap()).unwrap_err();
        err.into_list()
            .iter()
            .map(|e| match e.as_source() {
                Some(d) => d.code_str().to_owned(),
                None => miette::Diagnostic::code(e).unwrap().to_string(),
            })
            .collect()
    }

    #[test]
    fn records_without_a_model_are_reported() {
        assert_eq!(
            load_errors(&[("content/index.md", "+++\n+++\n")]),
            ["motabhai::content::no_model"]
        );
        assert_eq!(load_errors(&[]), ["motabhai::content::missing_index"]);
    }

    #[test]
    fn broken_models_do_not_cascade() {
        // `page` fails to load, so the root record is not validated against it,
        // and only the model error is reported.
        assert_eq!(
            load_errors(&[
                ("models/page.toml", "[fields.x]\ntype = \"nope\"\n"),
                ("content/index.md", "+++\nanything = 1\n+++\nBody\n"),
            ]),
            ["motabhai::model::unknown_field_type"]
        );
    }

    #[test]
    fn hidden_is_inherited() {
        let dir = temp_site(&[
            ("models/page.toml", "[children]\nhidden = true\n"),
            ("models/open.toml", ""),
            ("content/index.md", ""),
            ("content/a/index.md", "+++\n_model = \"open\"\n+++\n"),
            (
                "content/a/b/index.md",
                "+++\n_hidden = false\n_model = \"open\"\n+++\n",
            ),
            ("content/c/index.md", "+++\n_hidden = false\n+++\n"),
        ]);
        let db = Database::load(&Project::open(dir.path()).unwrap()).unwrap();
        assert!(!db.root().is_hidden());
        assert!(db.get("/a").unwrap().is_hidden(), "children.hidden default");
        assert!(db.get("/a/b").unwrap().is_hidden(), "a hidden parent wins");
        assert!(!db.get("/c").unwrap().is_hidden(), "explicit `_hidden`");
    }

    #[test]
    fn body_without_front_matter_and_empty_files_load() {
        let dir = temp_site(&[
            (
                "models/page.toml",
                "[fields.body]\ntype = \"markdown\"\nbody = true\n",
            ),
            ("content/index.md", "# Hello\n"),
            ("content/empty/index.md", ""),
        ]);
        let db = Database::load(&Project::open(dir.path()).unwrap()).unwrap();
        assert_eq!(
            db.root().get("body").as_deref(),
            Some(&Value::Markdown("# Hello".into()))
        );
        assert!(db.get("/empty").unwrap().get("body").is_none());
    }
}
