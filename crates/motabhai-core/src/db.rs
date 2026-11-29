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
//!   It matches the content path by default, but `_slug` changes the last
//!   segment, and phase 5 alternatives add language prefixes.
//!
//! URL paths here are relative to the site root. The render layer prepends
//! [`ProjectConfig::base_path`](crate::ProjectConfig::base_path) when it
//! writes links.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::error::{Error, Result, SourceFile};
use crate::field::Value;
use crate::model::{MODELS_DIR, Model, Models};
use crate::project::Project;
use crate::query::{Query, normalize_path};
use crate::record::{self, ParentInfo};

/// The directory holding content, relative to the project root.
pub const CONTENT_DIR: &str = "content";

/// The file that makes a directory a record.
pub const INDEX_FILE: &str = "index.md";

/// A loaded record: one directory under `content/`.
#[derive(Debug, Clone)]
pub struct Record {
    index: usize,
    parent: Option<usize>,
    children: Vec<usize>,
    id: String,
    path: String,
    url_path: String,
    model: String,
    template: String,
    slug: String,
    hidden: bool,
    discoverable: bool,
    fields: BTreeMap<String, Value>,
    attachments: Vec<Attachment>,
    source: SourceFile,
}

impl Record {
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

    /// Whether this is the root record.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.parent.is_none()
    }

    /// The model fields that have a value, including defaults.
    #[must_use]
    pub fn fields(&self) -> &BTreeMap<String, Value> {
        &self.fields
    }

    /// Reads a field by name. System fields (`_id`, `_path`, `_model`,
    /// `_template`, `_slug`, `_hidden`, `_discoverable`) are included.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Cow<'_, Value>> {
        let string = |s: &str| Some(Cow::Owned(Value::String(s.to_owned())));
        match name {
            "_id" => string(&self.id),
            "_path" => string(&self.path),
            "_model" => string(&self.model),
            "_template" => string(&self.template),
            "_slug" => string(&self.slug),
            "_hidden" => Some(Cow::Owned(Value::Boolean(self.hidden))),
            "_discoverable" => Some(Cow::Owned(Value::Boolean(self.discoverable))),
            _ => self.fields.get(name).map(Cow::Borrowed),
        }
    }

    /// The files stored beside `index.md`, ordered by name.
    #[must_use]
    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    /// The record's content file, for error reporting.
    #[must_use]
    pub fn source(&self) -> &SourceFile {
        &self.source
    }

    /// A query over this record's children.
    #[must_use]
    pub fn children(&self) -> Query {
        Query::children(&self.path)
    }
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
}

#[derive(Debug, Clone, Copy)]
enum Target {
    Record(usize),
    Attachment(usize, usize),
}

/// The loaded content of a project. See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Database {
    config: Config,
    models: Models,
    records: Vec<Record>,
    by_path: HashMap<String, usize>,
    by_url: HashMap<String, Target>,
}

impl Database {
    /// Loads every model and content file of `project`, validating all of
    /// them and reporting every problem found.
    pub fn load(project: &Project) -> Result<Self> {
        let (models, errors) = Models::load(&project.root().join(MODELS_DIR));
        let mut loader = Loader {
            models: &models,
            records: Vec::new(),
            slug_spans: Vec::new(),
            errors,
        };
        loader.load_dir(&project.root().join(CONTENT_DIR), None, String::new());
        let by_url = loader.index_urls();
        let Loader {
            records, errors, ..
        } = loader;
        Error::from_many(errors)?;
        let by_path = records.iter().map(|r| (r.path.clone(), r.index)).collect();
        Ok(Self {
            config: project.config().clone(),
            models,
            records,
            by_path,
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

    /// The root record, at content path `/`.
    ///
    /// # Panics
    ///
    /// Never: loading fails if there is no root record.
    #[must_use]
    pub fn root(&self) -> &Record {
        &self.records[0]
    }

    /// Looks a record up by content path. Leading and trailing slashes are
    /// optional, so `blog/first-post/` finds `/blog/first-post`. Hidden
    /// records are found too.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&Record> {
        self.by_path
            .get(&normalize_path(path))
            .map(|&i| &self.records[i])
    }

    /// Every record, parents before children, siblings by `_id`.
    pub fn records(&self) -> impl ExactSizeIterator<Item = &Record> {
        self.records.iter()
    }

    /// The number of records.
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
    /// `/blog/first-post/index.html` or `/blog/first-post/hero.jpg`. Hidden
    /// records and their attachments are not served, so they do not resolve.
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
    records: Vec<Record>,
    /// The `_slug` span of each record, for duplicate URL errors.
    slug_spans: Vec<std::ops::Range<usize>>,
    errors: Vec<Error>,
}

impl Loader<'_> {
    fn load_dir(&mut self, dir: &Path, parent: Option<usize>, id: String) {
        let index = dir.join(INDEX_FILE);
        if !index.is_file() {
            self.errors.push(Error::MissingIndex {
                dir: dir.to_path_buf(),
            });
            return;
        }
        let (files, subdirs) = match list_dir(dir) {
            Ok(listing) => listing,
            Err(e) => {
                self.errors.push(e);
                return;
            }
        };
        let file = match SourceFile::read(&index) {
            Ok(file) => file,
            Err(e) => {
                self.errors.push(e);
                return;
            }
        };
        let parent_record = parent.map(|i| &self.records[i]);
        let parent_model = parent_record.and_then(|p| self.models.get(&p.model));
        let info = ParentInfo {
            model: parent_model,
            is_root: parent.is_none(),
        };
        // A file too broken to parse is reported, and its subtree skipped
        // rather than validated against guessed defaults.
        let Some(parsed) = record::parse(&file, self.models, info, &mut self.errors) else {
            return;
        };

        let (slug, slug_span) = match parsed.slug {
            Some((slug, span)) => (slug, span),
            None => (id.clone(), parsed.head_span.clone()),
        };
        let (path, url_path) = match parent_record {
            None => ("/".to_owned(), "/".to_owned()),
            Some(p) => (join_path(&p.path, &id), format!("{}{slug}/", p.url_path)),
        };
        let hidden = parent_record.is_some_and(|p| p.hidden)
            || parsed
                .hidden
                .unwrap_or_else(|| parent_model.is_some_and(|m| m.children.hidden));

        let attachments: Vec<Attachment> = files
            .into_iter()
            .map(|(name, file)| Attachment {
                path: join_path(&path, &name),
                url_path: format!("{url_path}{name}"),
                id: name,
                file,
            })
            .collect();
        let own_model = self.models.get(&parsed.model);
        if let Some(model) = own_model.filter(|m| !m.attachments.enabled && !attachments.is_empty())
        {
            let names: Vec<&str> = attachments.iter().map(|a| a.id.as_str()).collect();
            self.errors.push(
                file.error(
                    "motabhai::content::attachments_not_allowed",
                    Some(parsed.head_span.clone()),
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

        let index = self.records.len();
        self.records.push(Record {
            index,
            parent,
            children: Vec::new(),
            id,
            path,
            url_path,
            model: parsed.model,
            template: parsed.template,
            slug,
            hidden,
            discoverable: parsed.discoverable.unwrap_or(true),
            fields: parsed.fields,
            attachments,
            source: file,
        });
        self.slug_spans.push(slug_span);
        if let Some(p) = parent {
            self.records[p].children.push(index);
        }
        for (name, subdir) in subdirs {
            self.load_dir(&subdir, Some(index), name);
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
            let targets = std::iter::once((record.url_path.as_str(), Target::Record(i))).chain(
                record
                    .attachments
                    .iter()
                    .enumerate()
                    .map(|(a, att)| (att.url_path.as_str(), Target::Attachment(i, a))),
            );
            for (url, target) in targets {
                if let Some(existing) = by_url.get(&url_key(url)) {
                    let other = match *existing {
                        Target::Record(j) => self.records[j].path.clone(),
                        Target::Attachment(j, a) => self.records[j].attachments[a].path.clone(),
                    };
                    self.errors.push(
                        record
                            .source
                            .error(
                                "motabhai::content::duplicate_url",
                                Some(self.slug_spans[i].clone()),
                                format!("the URL `{url}` is already used by `{other}`"),
                            )
                            .with_help("change `_slug` or rename the directory so each page has its own URL")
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

/// A directory's attachments and subdirectories, each sorted by name.
type Listing = (Vec<(String, PathBuf)>, Vec<(String, PathBuf)>);

/// Lists a record directory. `index.md` is the record itself;
/// `index.<lang>.md` files are alternatives (phase 5) and skipped for now;
/// names starting with `.` are ignored.
fn list_dir(dir: &Path) -> Result<Listing> {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(|e| Error::io(dir, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| Error::io(dir, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == INDEX_FILE || is_alternative(&name) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            dirs.push((name, path));
        } else {
            files.push((name, path));
        }
    }
    files.sort();
    dirs.sort();
    Ok((files, dirs))
}

fn is_alternative(name: &str) -> bool {
    name.strip_prefix("index.")
        .and_then(|rest| rest.strip_suffix(".md"))
        .is_some_and(|lang| !lang.is_empty() && !lang.contains('.'))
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
            Some(Resolved::Record(r)) => Some(r.path().to_owned()),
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
        assert!(is_alternative("index.de.md"));
        assert!(!is_alternative("index.md"));
        assert!(!is_alternative("index.tar.gz.md"));
        assert!(!is_alternative("notes.md"));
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
