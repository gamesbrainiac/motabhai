//! Loading and validating model files (`models/<id>.toml`).
//!
//! A model file looks like this; every table and key is optional.
//!
//! ```toml
//! [model]
//! label = "Blog post"          # defaults to the humanised id
//! template = "blog-post.html"  # defaults to "<id>.html"
//!
//! [children]
//! enabled = true               # whether records of this model may have children
//! model = "blog-post"          # the model of children that omit `_model`
//! allowed_models = ["blog-post"]
//! order_by = ["-pub_date", "title"]
//! hidden = false               # whether children are hidden by default
//!
//! [attachments]
//! enabled = true
//!
//! [fields.title]
//! type = "string"
//! label = "Title"
//! required = true
//!
//! [fields.body]
//! type = "markdown"
//! body = true                  # receives the Markdown after the front matter
//!
//! [fields.content]
//! type = "flow"
//! blocks = ["text", "image"]   # the block models allowed; all if left out
//! ```
//!
//! A model whose records list others can also have:
//!
//! ```toml
//! [children]
//! slug_format = "{pub_date:%Y/%m}/{_id}"  # the URL segments of children
//!
//! [pagination]
//! per_page = 10                # page 2 is served at `<url>page/2/`
//! url_suffix = "page"
//!
//! [tags]
//! field = "tags"               # a `strings` or `checkboxes` field of the children
//! template = "tag.html"        # a page per tag, at `<url>tag/<tag>/`
//! url_suffix = "tag"
//!
//! [feed]
//! filename = "feed.xml"        # an Atom feed of the children
//! title = "My blog"            # defaults to the record's `title`, then the site name
//! limit = 20
//! item_title = "title"
//! item_body = "body"
//! item_date = "pub_date"
//! ```
//!
//! Flow block models live in `flowblocks/<id>.toml`, with a `[block]` table
//! (`label`, and `template`, which defaults to `blocks/<id>.html`) and
//! `[fields.*]` tables as above, except that a block has no body field and
//! no flow fields of its own.
//!
//! Fields keep the order they are declared in. Parsing follows the same
//! two-step pattern as `config.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use toml::Spanned;

use crate::de::{Entries, humanize, is_field_name};
use crate::error::{Error, SourceDiagnostic, SourceFile};
use crate::field::{Field, FieldType};
use crate::query::OrderKey;

/// The directory holding model files, relative to the project root.
pub const MODELS_DIR: &str = "models";

/// The directory holding flow block models, relative to the project root.
pub const FLOWBLOCKS_DIR: &str = "flowblocks";

/// The model used for records that neither set `_model` nor have a parent
/// whose model names a default child model.
pub const DEFAULT_MODEL: &str = "page";

/// System fields that can be used in `order_by` and filters.
pub const SYSTEM_FIELDS: [&str; 9] = [
    "_id",
    "_path",
    "_alt",
    "_model",
    "_template",
    "_slug",
    "_hidden",
    "_discoverable",
    "_created",
];

/// Names templates use for record properties (`this.parent`,
/// `this.children`, ...), which fields therefore cannot use.
pub const RESERVED_FIELDS: [&str; 9] = [
    "parent",
    "children",
    "attachments",
    "url_path",
    "prev",
    "next",
    "alternatives",
    "pagination",
    "tag_pages",
];

/// A file format a record's content can be written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `index.md`: Markdown with front matter.
    Markdown,
    /// `index.ipynb`: a Jupyter notebook.
    Notebook,
}

impl Format {
    /// The name used in `formats` of a model file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Markdown => "markdown",
            Self::Notebook => "notebook",
        }
    }

    /// The extension of a content file in this format: `md` or `ipynb`.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Notebook => "ipynb",
        }
    }

    /// The format whose content files have the extension `extension`.
    #[must_use]
    pub fn from_extension(extension: &str) -> Option<Self> {
        [Self::Markdown, Self::Notebook]
            .into_iter()
            .find(|f| f.extension() == extension)
    }

    /// The file holding a record's content in this format: `index.md` or
    /// `index.ipynb`.
    #[must_use]
    pub fn index_file(self) -> &'static str {
        match self {
            Self::Markdown => "index.md",
            Self::Notebook => "index.ipynb",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        match name {
            "markdown" => Some(Self::Markdown),
            "notebook" => Some(Self::Notebook),
            _ => None,
        }
    }
}

/// A validated model.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Model {
    /// The file stem, such as `blog-post`.
    pub id: String,
    /// The display name.
    pub label: String,
    /// The template used for records of this model unless they set
    /// `_template`.
    pub template: String,
    /// The declared fields, in file order.
    pub fields: Vec<Field>,
    /// The formats records of this model may be written in; `[Markdown]`
    /// unless the model lists others.
    pub formats: Vec<Format>,
    /// How children of records with this model behave.
    pub children: ChildConfig,
    /// Whether records with this model may have attachments.
    pub attachments: AttachmentConfig,
    /// How the children are split into pages, if they are.
    pub pagination: Option<PaginationConfig>,
    /// The tag pages built from the children's tags, if any.
    pub tags: Option<TagsConfig>,
    /// The Atom feed of the children, if any.
    pub feed: Option<FeedConfig>,
    /// The model file.
    pub source: PathBuf,
}

/// The `[pagination]` table of a model.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PaginationConfig {
    /// How many children each page lists.
    pub per_page: usize,
    /// The URL segment before the page number: page 2 of `/blog/` is
    /// `/blog/<url_suffix>/2/`.
    pub url_suffix: String,
}

/// The `[tags]` table of a model.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TagsConfig {
    /// The children's field holding their tags.
    pub field: String,
    /// The template of each tag page.
    pub template: String,
    /// The URL segment before the tag: `/blog/<url_suffix>/rust/`.
    pub url_suffix: String,
}

/// The `[feed]` table of a model.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FeedConfig {
    /// The feed's file name, beside the record's page.
    pub filename: String,
    /// The feed title. `None` uses the record's `title` field, or failing
    /// that the site name.
    pub title: Option<String>,
    /// The most entries the feed holds.
    pub limit: usize,
    /// The children's field holding each entry's title.
    pub item_title: String,
    /// The children's field holding each entry's content.
    pub item_body: String,
    /// The children's `date` or `datetime` field giving each entry's date.
    /// Children without one are left out of the feed.
    pub item_date: String,
    /// Where the `[feed]` table is in the model file, for errors about it.
    pub(crate) span: std::ops::Range<usize>,
}

/// A flow block model: `flowblocks/<id>.toml`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct BlockModel {
    /// The file stem, such as `image`.
    pub id: String,
    /// The display name.
    pub label: String,
    /// The template a block of this kind renders with.
    pub template: String,
    /// The declared fields, in file order.
    pub fields: Vec<Field>,
    /// The block model file.
    pub source: PathBuf,
}

impl BlockModel {
    /// Looks a field up by name.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }
}

/// A `slug_format` from a model's `[children]` table, such as
/// `{pub_date:%Y/%m}/{_id}`: text, and fields of the child in braces,
/// optionally with a `strftime` format for dates.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SlugFormat {
    /// The format as written.
    pub text: String,
    pub(crate) parts: Vec<SlugPart>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SlugPart {
    Text(String),
    Field {
        name: String,
        format: Option<String>,
    },
}

impl SlugFormat {
    fn parse(text: &str) -> Result<Self, &'static str> {
        let mut parts = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            if open > 0 {
                parts.push(SlugPart::Text(rest[..open].to_owned()));
            }
            let close = rest[open..]
                .find('}')
                .ok_or("a `{` is never closed by `}`")?
                + open;
            let inner = &rest[open + 1..close];
            let (name, format) = match inner.split_once(':') {
                Some((name, format)) => (name, Some(format.to_owned())),
                None => (inner, None),
            };
            if !(is_field_name(name) || SYSTEM_FIELDS.contains(&name)) {
                return Err("put a field name, such as `{title}` or `{_id}`, between braces");
            }
            parts.push(SlugPart::Field {
                name: name.to_owned(),
                format,
            });
            rest = &rest[close + 1..];
        }
        if rest.contains('}') {
            return Err("a `}` has no `{` before it");
        }
        if !rest.is_empty() {
            parts.push(SlugPart::Text(rest.to_owned()));
        }
        if !parts.iter().any(|p| matches!(p, SlugPart::Field { .. })) {
            return Err("a slug format needs at least one field, such as `{_id}`");
        }
        Ok(Self {
            text: text.to_owned(),
            parts,
        })
    }
}

impl Model {
    /// Looks a field up by name.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// The field that receives the content file's body, if any.
    #[must_use]
    pub fn body_field(&self) -> Option<&Field> {
        self.fields.iter().find(|f| f.body)
    }
}

/// The `[children]` table of a model.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChildConfig {
    /// Whether records of this model may have children at all.
    pub enabled: bool,
    /// The model of children that do not set `_model`.
    pub model: Option<String>,
    /// If set, the only models children may use.
    pub allowed_models: Option<Vec<String>>,
    /// The default order of `children` queries.
    pub order_by: Vec<OrderKey>,
    /// Whether children are hidden unless they set `_hidden = false`.
    pub hidden: bool,
    /// How children that do not set `_slug` get their URL segment(s).
    /// `None` uses their `_id`.
    pub slug_format: Option<SlugFormat>,
}

impl Default for ChildConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            model: None,
            allowed_models: None,
            order_by: Vec::new(),
            hidden: false,
            slug_format: None,
        }
    }
}

/// The `[attachments]` table of a model.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AttachmentConfig {
    /// Whether records of this model may have attachments.
    pub enabled: bool,
}

impl Default for AttachmentConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// All models of a project.
#[derive(Debug, Clone, Default)]
pub struct Models {
    by_id: BTreeMap<String, Model>,
    /// Models whose file exists but failed to load. Content using them is not
    /// validated, so a broken model does not cause a cascade of errors.
    broken: BTreeSet<String>,
    blocks: BTreeMap<String, BlockModel>,
    broken_blocks: BTreeSet<String>,
}

impl Models {
    /// Loads every `*.toml` file in `dir`, collecting all errors. A missing
    /// directory means no models. No flow block models are loaded.
    #[must_use]
    pub fn load(dir: &Path) -> (Self, Vec<Error>) {
        let mut models = Self::default();
        let mut errors = Vec::new();
        models.load_models(dir, &mut errors);
        (models, errors)
    }

    /// Loads the flow block models in `flowblocks/`, then the models in
    /// `models/`, of the project at `root`.
    #[must_use]
    pub fn load_project(root: &Path) -> (Self, Vec<Error>) {
        let mut models = Self::default();
        let mut errors = Vec::new();
        models.load_blocks(&root.join(FLOWBLOCKS_DIR), &mut errors);
        models.load_models(&root.join(MODELS_DIR), &mut errors);
        (models, errors)
    }

    fn load_blocks(&mut self, dir: &Path, errors: &mut Vec<Error>) {
        let files = match model_files(dir) {
            Ok(files) => files,
            Err(e) => return errors.push(e),
        };
        for (id, path) in files {
            match SourceFile::read(&path).and_then(|file| parse_block(&file, &id)) {
                Ok(block) => {
                    self.blocks.insert(id, block);
                }
                Err(e) => {
                    errors.push(e);
                    self.broken_blocks.insert(id);
                }
            }
        }
    }

    fn load_models(&mut self, dir: &Path, errors: &mut Vec<Error>) {
        let files = match model_files(dir) {
            Ok(files) => files,
            Err(e) => return errors.push(e),
        };
        let ids: BTreeSet<String> = files.iter().map(|(id, _)| id.clone()).collect();
        let block_ids: BTreeSet<String> = self
            .blocks
            .keys()
            .chain(&self.broken_blocks)
            .cloned()
            .collect();
        let models = self;
        for (id, path) in files {
            let result =
                SourceFile::read(&path).and_then(|file| parse(&file, &id, &ids, &block_ids));
            match result {
                Ok(model) => {
                    models.by_id.insert(id, model);
                }
                Err(e) => {
                    errors.push(e);
                    models.broken.insert(id);
                }
            }
        }
    }

    /// Looks a flow block model up by id.
    #[must_use]
    pub fn block(&self, id: &str) -> Option<&BlockModel> {
        self.blocks.get(id)
    }

    /// Whether a flow block model with this id exists but failed to load.
    #[must_use]
    pub fn is_broken_block(&self, id: &str) -> bool {
        self.broken_blocks.contains(id)
    }

    /// The number of loaded flow block models.
    #[must_use]
    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    /// Every loaded flow block model, by id.
    pub fn blocks(&self) -> impl Iterator<Item = &BlockModel> {
        self.blocks.values()
    }

    /// Every loaded model, by id.
    pub fn iter(&self) -> impl Iterator<Item = &Model> {
        self.by_id.values()
    }

    /// Ids of every flow block model, for help text.
    pub(crate) fn block_list(&self) -> String {
        let ids: Vec<String> = self.blocks.keys().map(|id| format!("`{id}`")).collect();
        if ids.is_empty() {
            "none".to_owned()
        } else {
            ids.join(", ")
        }
    }

    /// Looks a model up by id.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Model> {
        self.by_id.get(id)
    }

    /// Whether a model file with this id exists but failed to load.
    #[must_use]
    pub fn is_broken(&self, id: &str) -> bool {
        self.broken.contains(id)
    }

    /// The number of loaded models.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// Whether no models loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// Ids of every loaded model, for "did you mean" help text.
    pub(crate) fn id_list(&self) -> String {
        let ids: Vec<String> = self.by_id.keys().map(|id| format!("`{id}`")).collect();
        if ids.is_empty() {
            "none".to_owned()
        } else {
            ids.join(", ")
        }
    }
}

/// Lists `(id, path)` for each model file, sorted by id.
fn model_files(dir: &Path) -> Result<Vec<(String, PathBuf)>, Error> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let entries = std::fs::read_dir(dir).map_err(|e| Error::io(dir, e))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| Error::io(dir, e))?;
        // Names starting with `.` are skipped, as everywhere else: macOS's
        // `._name` files and editors' leftovers are not models.
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "toml") && path.is_file() {
            let id = path
                .file_stem()
                .map_or_default(|s| s.to_string_lossy().into_owned());
            files.push((id, path));
        }
    }
    files.sort();
    Ok(files)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawModel {
    model: Option<RawModelTable>,
    children: Option<RawChildren>,
    attachments: Option<RawAttachments>,
    pagination: Option<RawPagination>,
    tags: Option<RawTags>,
    feed: Option<Spanned<RawFeed>>,
    #[serde(default)]
    fields: Entries<RawField>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPagination {
    per_page: Option<Spanned<i64>>,
    url_suffix: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTags {
    field: Option<Spanned<String>>,
    template: Option<Spanned<String>>,
    url_suffix: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFeed {
    filename: Option<Spanned<String>>,
    title: Option<String>,
    limit: Option<Spanned<i64>>,
    item_title: Option<Spanned<String>>,
    item_body: Option<Spanned<String>>,
    item_date: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBlockFile {
    block: Option<RawBlockTable>,
    #[serde(default)]
    fields: Entries<RawField>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBlockTable {
    label: Option<String>,
    template: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawModelTable {
    label: Option<String>,
    template: Option<Spanned<String>>,
    formats: Option<Spanned<toml::Value>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawChildren {
    enabled: Option<bool>,
    model: Option<Spanned<String>>,
    allowed_models: Option<Vec<Spanned<String>>>,
    order_by: Option<Vec<Spanned<String>>>,
    hidden: Option<bool>,
    slug_format: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAttachments {
    enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawField {
    #[serde(rename = "type")]
    ty: Spanned<String>,
    label: Option<String>,
    description: Option<String>,
    required: Option<Spanned<bool>>,
    default: Option<Spanned<toml::Value>>,
    body: Option<Spanned<bool>>,
    choices: Option<Spanned<Vec<String>>>,
    blocks: Option<Spanned<Vec<Spanned<String>>>>,
}

/// Parses one model file. `ids` holds every model id in the project, and
/// `block_ids` every flow block model id, so references to them can be
/// checked.
pub(crate) fn parse(
    file: &SourceFile,
    id: &str,
    ids: &BTreeSet<String>,
    block_ids: &BTreeSet<String>,
) -> Result<Model, Error> {
    let mut errors = Vec::new();
    if !is_model_id(id) {
        errors.push(
            file.error(
                "motabhai::model::invalid_id",
                None,
                format!(
                    "model file name {id:?} is not a valid model id ({})",
                    file.path().display()
                ),
            )
            .with_help("use lowercase letters, digits, `-` and `_`, as in `blog-post.toml`")
            .into(),
        );
    }
    let raw: RawModel =
        toml::from_str(file.text()).map_err(|e| Error::from(file.toml_error(&e, 0)))?;

    let table = raw.model.unwrap_or(RawModelTable {
        label: None,
        template: None,
        formats: None,
    });
    let template = match table.template {
        Some(t) if t.get_ref().trim().is_empty() => {
            errors.push(
                file.error(
                    "motabhai::model::empty_template",
                    Some(t.span()),
                    "`model.template` must not be empty",
                )
                .into(),
            );
            String::new()
        }
        Some(t) => t.into_inner(),
        None => format!("{id}.html"),
    };

    let formats_span = table.formats.as_ref().map(Spanned::span);
    let formats = table.formats.map_or_else(
        || vec![Format::Markdown],
        |f| validate_formats(file, &f, &mut errors),
    );
    let flow_types: Vec<_> = raw
        .fields
        .0
        .iter()
        .filter(|(_, f)| f.get_ref().ty.get_ref() == "flow")
        .map(|(_, f)| f.get_ref().ty.span())
        .collect();
    let fields = validate_fields(file, raw.fields, Owner::Model(block_ids), &mut errors);
    if formats.contains(&Format::Notebook) {
        for span in flow_types {
            errors.push(
                file.error(
                    "motabhai::model::notebook_with_flow",
                    Some(span),
                    "a model that allows notebooks cannot have a flow field",
                )
                .with_help("notebooks have no flow; remove the field or drop \"notebook\" from `model.formats`")
                .into(),
            );
        }
        if !fields.iter().any(|f| f.body && f.ty == FieldType::Markdown) {
            errors.push(
                file.error(
                    "motabhai::model::notebook_needs_body",
                    formats_span,
                    "a model that allows notebooks needs a `markdown` field with `body = true`",
                )
                .with_help("a notebook's cells are stored in the body field")
                .into(),
            );
        }
    }
    let children = raw
        .children
        .map_or_default(|c| validate_children(file, c, ids, &mut errors));
    let pagination = raw
        .pagination
        .map(|p| validate_pagination(file, p, &mut errors));
    let tags = raw.tags.map(|t| validate_tags(file, t, &mut errors));
    let feed = raw.feed.map(|f| validate_feed(file, f, &mut errors));

    Error::from_many(errors)?;
    Ok(Model {
        id: id.to_owned(),
        label: table.label.unwrap_or_else(|| humanize(id)),
        template,
        fields,
        formats,
        children,
        attachments: AttachmentConfig {
            enabled: raw.attachments.and_then(|a| a.enabled).unwrap_or(true),
        },
        pagination,
        tags,
        feed,
        source: file.path().to_path_buf(),
    })
}

fn validate_formats(
    file: &SourceFile,
    raw: &Spanned<toml::Value>,
    errors: &mut Vec<Error>,
) -> Vec<Format> {
    let span = raw.span();
    let mut bad = |message: String| {
        errors.push(
            file.error(
                "motabhai::model::invalid_formats",
                Some(span.clone()),
                message,
            )
            .with_help("use a non-empty list such as `[\"markdown\", \"notebook\"]`")
            .into(),
        );
        vec![Format::Markdown]
    };
    let toml::Value::Array(items) = raw.get_ref() else {
        return bad("`model.formats` must be a list".to_owned());
    };
    if items.is_empty() {
        return bad("`model.formats` must name at least one format".to_owned());
    }
    let mut formats = Vec::new();
    for item in items {
        let Some(format) = item.as_str().and_then(Format::parse) else {
            return bad(format!(
                "`model.formats` has {item}, which is not \"markdown\" or \"notebook\""
            ));
        };
        if formats.contains(&format) {
            return bad(format!("`model.formats` lists \"{}\" twice", format.name()));
        }
        formats.push(format);
    }
    formats
}

/// Parses one flow block model file.
fn parse_block(file: &SourceFile, id: &str) -> Result<BlockModel, Error> {
    let mut errors = Vec::new();
    if !is_model_id(id) {
        errors.push(
            file.error(
                "motabhai::flowblock::invalid_id",
                None,
                format!(
                    "flow block file name {id:?} is not a valid block id ({})",
                    file.path().display()
                ),
            )
            .with_help("use lowercase letters, digits, `-` and `_`, as in `image.toml`")
            .into(),
        );
    }
    let raw: RawBlockFile =
        toml::from_str(file.text()).map_err(|e| Error::from(file.toml_error(&e, 0)))?;
    let table = raw.block.unwrap_or(RawBlockTable {
        label: None,
        template: None,
    });
    let template = match table.template {
        Some(t) if t.get_ref().trim().is_empty() => {
            errors.push(
                file.error(
                    "motabhai::model::empty_template",
                    Some(t.span()),
                    "`block.template` must not be empty",
                )
                .into(),
            );
            String::new()
        }
        Some(t) => t.into_inner(),
        None => format!("blocks/{id}.html"),
    };
    let fields = validate_fields(file, raw.fields, Owner::Block, &mut errors);
    Error::from_many(errors)?;
    Ok(BlockModel {
        id: id.to_owned(),
        label: table.label.unwrap_or_else(|| humanize(id)),
        template,
        fields,
        source: file.path().to_path_buf(),
    })
}

/// What a list of fields belongs to.
#[derive(Clone, Copy)]
enum Owner<'a> {
    /// A model, which may use these flow block models.
    Model(&'a BTreeSet<String>),
    /// A flow block model.
    Block,
}

/// Checks a URL segment set in a model, such as `url_suffix`.
fn check_segment(
    file: &SourceFile,
    value: Option<Spanned<String>>,
    default: &str,
    key: &str,
    errors: &mut Vec<Error>,
) -> String {
    let Some(value) = value else {
        return default.to_owned();
    };
    let text = value.get_ref();
    let bad = text.is_empty()
        || text == "."
        || text == ".."
        || text.contains(|c: char| c.is_whitespace() || matches!(c, '/' | '\\' | '?' | '#'));
    if bad {
        errors.push(
            file.error(
                "motabhai::model::invalid_url_segment",
                Some(value.span()),
                format!("`{key}` must be one URL segment, not {text:?}"),
            )
            .with_help("use a word such as `page`, with no `/`, whitespace, `?` or `#`")
            .into(),
        );
    }
    value.into_inner()
}

/// Checks a field name set in a model table, such as `tags.field`.
fn check_field_name(
    file: &SourceFile,
    value: Option<Spanned<String>>,
    default: &str,
    key: &str,
    errors: &mut Vec<Error>,
) -> String {
    let Some(value) = value else {
        return default.to_owned();
    };
    if !is_field_name(value.get_ref()) {
        errors.push(
            file.error(
                "motabhai::model::invalid_field_name",
                Some(value.span()),
                format!("`{key}` must name a field, not {:?}", value.get_ref()),
            )
            .into(),
        );
    }
    value.into_inner()
}

/// Checks a count set in a model table, which must be 1 or more.
fn check_count(
    file: &SourceFile,
    value: Option<Spanned<i64>>,
    default: usize,
    key: &str,
    errors: &mut Vec<Error>,
) -> usize {
    let Some(value) = value else {
        return default;
    };
    match usize::try_from(*value.get_ref()) {
        Ok(n) if n > 0 => n,
        _ => {
            errors.push(
                file.error(
                    "motabhai::model::invalid_count",
                    Some(value.span()),
                    format!("`{key}` must be 1 or more"),
                )
                .into(),
            );
            default
        }
    }
}

fn validate_pagination(
    file: &SourceFile,
    raw: RawPagination,
    errors: &mut Vec<Error>,
) -> PaginationConfig {
    PaginationConfig {
        per_page: check_count(file, raw.per_page, 10, "pagination.per_page", errors),
        url_suffix: check_segment(
            file,
            raw.url_suffix,
            "page",
            "pagination.url_suffix",
            errors,
        ),
    }
}

fn validate_tags(file: &SourceFile, raw: RawTags, errors: &mut Vec<Error>) -> TagsConfig {
    let template = match raw.template {
        Some(t) if t.get_ref().trim().is_empty() => {
            errors.push(
                file.error(
                    "motabhai::model::empty_template",
                    Some(t.span()),
                    "`tags.template` must not be empty",
                )
                .into(),
            );
            String::new()
        }
        Some(t) => t.into_inner(),
        None => "tag.html".to_owned(),
    };
    TagsConfig {
        field: check_field_name(file, raw.field, "tags", "tags.field", errors),
        template,
        url_suffix: check_segment(file, raw.url_suffix, "tag", "tags.url_suffix", errors),
    }
}

fn validate_feed(file: &SourceFile, raw: Spanned<RawFeed>, errors: &mut Vec<Error>) -> FeedConfig {
    let span = raw.span();
    let raw = raw.into_inner();
    FeedConfig {
        filename: check_segment(file, raw.filename, "feed.xml", "feed.filename", errors),
        title: raw.title,
        limit: check_count(file, raw.limit, 20, "feed.limit", errors),
        item_title: check_field_name(file, raw.item_title, "title", "feed.item_title", errors),
        item_body: check_field_name(file, raw.item_body, "body", "feed.item_body", errors),
        item_date: check_field_name(file, raw.item_date, "pub_date", "feed.item_date", errors),
        span,
    }
}

fn validate_fields(
    file: &SourceFile,
    raw: Entries<RawField>,
    owner: Owner<'_>,
    errors: &mut Vec<Error>,
) -> Vec<Field> {
    let mut fields = Vec::new();
    let mut body_span: Option<std::ops::Range<usize>> = None;
    for (name, raw) in raw.0 {
        let name_span = name.span();
        let name = name.into_inner();
        let raw = raw.into_inner();
        if !is_field_name(&name) {
            errors.push(
                file.error(
                    "motabhai::model::invalid_field_name",
                    Some(name_span.clone()),
                    format!("{name:?} is not a valid field name"),
                )
                .with_help("field names use lowercase letters, digits and `_`, and must start with a letter; names starting with `_` are reserved for system fields")
                .into(),
            );
        }
        if matches!(owner, Owner::Model(_)) && RESERVED_FIELDS.contains(&name.as_str()) {
            errors.push(
                file.error(
                    "motabhai::model::reserved_field_name",
                    Some(name_span.clone()),
                    format!("`{name}` is reserved and cannot be a field name"),
                )
                .with_label("reserved")
                .with_help(format!(
                    "templates read `this.{name}` as a record property; rename the field"
                ))
                .into(),
            );
        }
        if let Some(field) = validate_field(file, name, raw, owner, errors) {
            if field.body {
                if let Some(first) = &body_span {
                    errors.push(
                        file.error(
                            "motabhai::model::multiple_body_fields",
                            Some(name_span),
                            "a model can have only one body field",
                        )
                        .with_label("second body field")
                        .with_help(format!(
                            "the body field is already `{}`",
                            &file.text()[first.clone()]
                        ))
                        .into(),
                    );
                } else {
                    body_span = Some(name_span);
                }
            }
            fields.push(field);
        }
    }
    fields
}

fn validate_field(
    file: &SourceFile,
    name: String,
    raw: RawField,
    owner: Owner<'_>,
    errors: &mut Vec<Error>,
) -> Option<Field> {
    let Some(ty) = FieldType::from_name(raw.ty.get_ref()) else {
        let names: Vec<&str> = FieldType::ALL.iter().map(|(n, _)| *n).collect();
        errors.push(
            file.error(
                "motabhai::model::unknown_field_type",
                Some(raw.ty.span()),
                format!("unknown field type {:?}", raw.ty.get_ref()),
            )
            .with_help(format!("the field types are {}", names.join(", ")))
            .into(),
        );
        return None;
    };
    let mut ok = true;
    let mut push = |error: SourceDiagnostic| {
        errors.push(error.into());
        ok = false;
    };

    let body = raw.body.as_ref().is_some_and(|b| *b.get_ref());
    for error in check_body(file, ty, &raw, owner) {
        push(error);
    }

    let choices = match validate_choices(file, ty, raw.choices, &raw.ty) {
        Ok(choices) => choices,
        Err(error) => {
            push(*error);
            Vec::new()
        }
    };

    let blocks = match validate_blocks(file, ty, raw.blocks, owner) {
        Ok(blocks) => blocks,
        Err(errors) => {
            for error in errors {
                push(error);
            }
            Vec::new()
        }
    };

    let required = raw.required.as_ref().is_some_and(|r| *r.get_ref());
    let mut field = Field {
        label: raw.label.unwrap_or_else(|| humanize(&name)),
        name,
        description: raw.description,
        ty,
        required,
        default: None,
        body,
        choices,
        blocks,
    };

    if let Some(default) = raw.default {
        if required {
            push(
                file.error(
                    "motabhai::model::required_with_default",
                    Some(default.span()),
                    "a required field cannot have a default",
                )
                .with_help("remove `default`, or set `required = false`"),
            );
        } else if body {
            push(file.error(
                "motabhai::model::body_with_default",
                Some(default.span()),
                "the body field cannot have a default",
            ));
        } else {
            match field.parse_value(default.get_ref()) {
                Ok(value) => field.default = Some(value),
                Err(problem) => push(
                    file.error(
                        "motabhai::model::invalid_default",
                        Some(default.span()),
                        format!("invalid default: {}", problem.message),
                    )
                    .with_label(problem.label),
                ),
            }
        }
    }
    ok.then_some(field)
}

/// Checks where a field may be the body, and that a block's fields are
/// neither flows nor the body.
fn check_body(
    file: &SourceFile,
    ty: FieldType,
    raw: &RawField,
    owner: Owner<'_>,
) -> Vec<SourceDiagnostic> {
    let mut errors = Vec::new();
    let in_block = matches!(owner, Owner::Block);
    if ty == FieldType::Flow && in_block {
        errors.push(
            file.error(
                "motabhai::flowblock::nested_flow",
                Some(raw.ty.span()),
                "a flow block cannot have a flow field",
            )
            .with_help(
                "flow blocks hold plain fields; put the blocks in the record's flow field instead",
            ),
        );
    }
    let Some(body) = raw.body.as_ref().filter(|b| *b.get_ref()) else {
        return errors;
    };
    if in_block {
        errors.push(
            file.error(
                "motabhai::flowblock::body_field",
                Some(body.span()),
                "a flow block has no body field",
            )
            .with_help("remove `body = true`; a block's fields are all set in its table"),
        );
    } else if !ty.can_be_body() {
        errors.push(
            file.error(
                "motabhai::model::invalid_body_type",
                Some(body.span()),
                format!("a `{ty}` field cannot be the body"),
            )
            .with_help("the body field must have type `markdown`, `text` or `html`"),
        );
    }
    errors
}

/// Checks a field's `blocks` against its type and the block models.
fn validate_blocks(
    file: &SourceFile,
    ty: FieldType,
    blocks: Option<Spanned<Vec<Spanned<String>>>>,
    owner: Owner<'_>,
) -> Result<Vec<String>, Vec<SourceDiagnostic>> {
    let Some(list) = blocks else {
        return Ok(Vec::new());
    };
    if ty != FieldType::Flow {
        return Err(vec![
            file.error(
                "motabhai::model::unexpected_blocks",
                Some(list.span()),
                format!("a `{ty}` field does not take `blocks`"),
            )
            .with_help("only `flow` fields have blocks"),
        ]);
    }
    let Owner::Model(block_ids) = owner else {
        // A flow field in a block is reported on its own.
        return Ok(Vec::new());
    };
    let list = list.into_inner();
    let errors: Vec<SourceDiagnostic> = list
        .iter()
        .filter(|block| !block_ids.contains(block.get_ref()))
        .map(|block| {
            file.error(
                "motabhai::model::unknown_block",
                Some(block.span()),
                format!("there is no flow block model {:?}", block.get_ref()),
            )
            .with_help(format!(
                "flow block models are files in `{FLOWBLOCKS_DIR}/`, such as `{FLOWBLOCKS_DIR}/{}.toml`",
                block.get_ref()
            ))
        })
        .collect();
    if errors.is_empty() {
        Ok(list.into_iter().map(Spanned::into_inner).collect())
    } else {
        Err(errors)
    }
}

/// Checks a field's `choices` against its type.
fn validate_choices(
    file: &SourceFile,
    ty: FieldType,
    choices: Option<Spanned<Vec<String>>>,
    ty_span: &Spanned<String>,
) -> Result<Vec<String>, Box<SourceDiagnostic>> {
    let error = match choices {
        Some(c) if !ty.has_choices() => file
            .error(
                "motabhai::model::unexpected_choices",
                Some(c.span()),
                format!("a `{ty}` field does not take `choices`"),
            )
            .with_help("only `select` and `checkboxes` fields have choices"),
        Some(c) if c.get_ref().is_empty() => file.error(
            "motabhai::model::missing_choices",
            Some(c.span()),
            "`choices` must not be empty",
        ),
        Some(c) => return Ok(c.into_inner()),
        None if ty.has_choices() => file
            .error(
                "motabhai::model::missing_choices",
                Some(ty_span.span()),
                format!("a `{ty}` field needs a `choices` list"),
            )
            .with_help("add `choices = [\"a\", \"b\"]` to the field"),
        None => return Ok(Vec::new()),
    };
    Err(Box::new(error))
}

fn validate_children(
    file: &SourceFile,
    raw: RawChildren,
    ids: &BTreeSet<String>,
    errors: &mut Vec<Error>,
) -> ChildConfig {
    let mut check_model = |model: &Spanned<String>| {
        if !ids.contains(model.get_ref()) {
            errors.push(
                file.error(
                    "motabhai::model::unknown_model",
                    Some(model.span()),
                    format!("there is no model {:?}", model.get_ref()),
                )
                .with_help(format!(
                    "models are files in `{MODELS_DIR}/`; this project has {}",
                    ids.iter()
                        .map(|id| format!("`{id}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
                .into(),
            );
        }
    };
    if let Some(m) = &raw.model {
        check_model(m);
    }
    for m in raw.allowed_models.iter().flatten() {
        check_model(m);
    }
    if let (Some(model), Some(allowed)) = (&raw.model, &raw.allowed_models)
        && !allowed.iter().any(|a| a.get_ref() == model.get_ref())
    {
        errors.push(
            file.error(
                "motabhai::model::default_not_allowed",
                Some(model.span()),
                format!(
                    "the default child model {:?} is not in `allowed_models`",
                    model.get_ref()
                ),
            )
            .into(),
        );
    }

    let slug_format =
        raw.slug_format
            .and_then(|format| match SlugFormat::parse(format.get_ref()) {
                Ok(parsed) => Some(parsed),
                Err(problem) => {
                    errors.push(
                        file.error(
                            "motabhai::model::invalid_slug_format",
                            Some(format.span()),
                            format!("{:?} is not a slug format", format.get_ref()),
                        )
                        .with_label(problem)
                        .with_help(
                            "write text and fields in braces, such as `{pub_date:%Y/%m}/{_id}`",
                        )
                        .into(),
                    );
                    None
                }
            });

    let mut order_by = Vec::new();
    for key in raw.order_by.unwrap_or_default() {
        let parsed = OrderKey::parse(key.get_ref());
        if is_field_name(&parsed.field) || SYSTEM_FIELDS.contains(&parsed.field.as_str()) {
            order_by.push(parsed);
        } else {
            errors.push(
                file.error(
                    "motabhai::model::invalid_order_by",
                    Some(key.span()),
                    format!("{:?} is not a field to order by", key.get_ref()),
                )
                .with_help("use a field name such as `title`, a system field such as `_id`, or `-` before either for descending order")
                .into(),
            );
        }
    }

    ChildConfig {
        enabled: raw.enabled.unwrap_or(true),
        model: raw.model.map(Spanned::into_inner),
        allowed_models: raw
            .allowed_models
            .map(|v| v.into_iter().map(Spanned::into_inner).collect()),
        order_by,
        hidden: raw.hidden.unwrap_or(false),
        slug_format,
    }
}

/// Model ids are file stems of lowercase letters, digits, `-` and `_`.
fn is_model_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::Value;

    fn ids() -> BTreeSet<String> {
        ["page", "blog", "blog-post"].map(String::from).into()
    }

    fn parse_model(text: &str) -> Result<Model, Error> {
        parse(
            &SourceFile::new("models/m.toml", text),
            "m",
            &ids(),
            &BTreeSet::new(),
        )
    }

    fn errors(text: &str) -> Vec<(&'static str, usize, usize)> {
        parse_model(text)
            .unwrap_err()
            .into_list()
            .iter()
            .map(|e| {
                let d = e.as_source().expect("error should point into the file");
                let (line, col) = d.line_col().unwrap_or((0, 0));
                (d.code_str(), line, col)
            })
            .collect()
    }

    #[test]
    fn empty_model_gets_defaults() {
        let model = parse_model("").unwrap();
        assert_eq!(model.label, "M");
        assert_eq!(model.template, "m.html");
        assert_eq!(model.fields, []);
        assert_eq!(model.children, ChildConfig::default());
        assert!(model.attachments.enabled);
    }

    #[test]
    fn full_model_parses_in_field_order() {
        let model = parse_model(
            r#"
[model]
label = "Blog post"
template = "post.html"

[children]
enabled = false
model = "page"
allowed_models = ["page", "blog"]
order_by = ["-pub_date", "_id"]
hidden = true

[attachments]
enabled = false

[fields.title]
type = "string"
required = true

[fields.pub_date]
type = "date"
label = "Published"

[fields.category]
type = "select"
choices = ["tech", "life"]
default = "tech"

[fields.body]
type = "markdown"
body = true
"#,
        )
        .unwrap();
        assert_eq!(model.label, "Blog post");
        assert_eq!(model.template, "post.html");
        let names: Vec<&str> = model.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["title", "pub_date", "category", "body"]);
        assert!(model.fields[0].required);
        assert_eq!(model.fields[0].label, "Title");
        assert_eq!(model.fields[1].label, "Published");
        assert_eq!(model.fields[2].default, Some(Value::from("tech")));
        assert_eq!(model.body_field().unwrap().name, "body");
        assert!(!model.children.enabled);
        assert_eq!(model.children.model.as_deref(), Some("page"));
        assert_eq!(
            model.children.order_by,
            [OrderKey::desc("pub_date"), OrderKey::asc("_id")]
        );
        assert!(model.children.hidden);
        assert!(!model.attachments.enabled);
    }

    #[test]
    fn every_field_rule_is_reported() {
        let found = errors(
            r#"[fields.Title]
type = "string"

[fields.a]
type = "strng"

[fields.b]
type = "integer"
body = true

[fields.c]
type = "string"
choices = ["x"]

[fields.d]
type = "select"

[fields.e]
type = "integer"
required = true
default = 1

[fields.f]
type = "integer"
default = "one"

[fields.g]
type = "markdown"
body = true

[fields.h]
type = "text"
body = true
"#,
        );
        assert_eq!(
            found,
            vec![
                ("motabhai::model::invalid_field_name", 1, 9),
                ("motabhai::model::unknown_field_type", 5, 8),
                ("motabhai::model::invalid_body_type", 9, 8),
                ("motabhai::model::unexpected_choices", 13, 11),
                ("motabhai::model::missing_choices", 16, 8),
                ("motabhai::model::required_with_default", 21, 11),
                ("motabhai::model::invalid_default", 25, 11),
                ("motabhai::model::multiple_body_fields", 31, 9),
            ]
        );
    }

    #[test]
    fn children_rules_are_reported() {
        let found = errors(
            r#"[children]
model = "post"
allowed_models = ["page", "nope"]
order_by = ["-Title"]
"#,
        );
        assert_eq!(
            found,
            vec![
                ("motabhai::model::unknown_model", 2, 9),
                ("motabhai::model::unknown_model", 3, 27),
                ("motabhai::model::default_not_allowed", 2, 9),
                ("motabhai::model::invalid_order_by", 4, 13),
            ]
        );
    }

    #[test]
    fn unknown_keys_and_bad_ids_are_rejected() {
        assert_eq!(
            errors("[fields.a]\ntype = \"string\"\nrequird = true\n"),
            vec![("motabhai::toml", 3, 1)]
        );
        let err = parse(
            &SourceFile::new("models/Bad.toml", ""),
            "Bad",
            &ids(),
            &BTreeSet::new(),
        )
        .unwrap_err();
        assert_eq!(
            err.as_source().unwrap().code_str(),
            "motabhai::model::invalid_id"
        );
    }

    #[test]
    fn load_collects_errors_and_marks_broken_models() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("good.toml"), "").unwrap();
        std::fs::write(dir.path().join("bad.toml"), "[fields.x]\ntype = 1\n").unwrap();
        std::fs::write(dir.path().join("notes.txt"), "ignored").unwrap();
        let (models, errors) = Models::load(dir.path());
        assert_eq!(errors.len(), 1);
        assert!(models.get("good").is_some());
        assert!(models.is_broken("bad"));
        assert_eq!(models.len(), 1);

        let (models, errors) = Models::load(&dir.path().join("missing"));
        assert!(models.is_empty() && errors.is_empty());
    }
}
