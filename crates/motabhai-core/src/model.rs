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
//! ```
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

/// The model used for records that neither set `_model` nor have a parent
/// whose model names a default child model.
pub const DEFAULT_MODEL: &str = "page";

/// System fields that can be used in `order_by` and filters.
pub const SYSTEM_FIELDS: [&str; 7] = [
    "_id",
    "_path",
    "_model",
    "_template",
    "_slug",
    "_hidden",
    "_discoverable",
];

/// Names templates use for record properties (`this.parent`,
/// `this.children`, ...), which fields therefore cannot use.
pub const RESERVED_FIELDS: [&str; 6] = [
    "parent",
    "children",
    "attachments",
    "url_path",
    "prev",
    "next",
];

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
    /// How children of records with this model behave.
    pub children: ChildConfig,
    /// Whether records with this model may have attachments.
    pub attachments: AttachmentConfig,
    /// The model file.
    pub source: PathBuf,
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
}

impl Default for ChildConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            model: None,
            allowed_models: None,
            order_by: Vec::new(),
            hidden: false,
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
    models: BTreeMap<String, Model>,
    /// Models whose file exists but failed to load. Content using them is not
    /// validated, so a broken model does not cause a cascade of errors.
    broken: BTreeSet<String>,
}

impl Models {
    /// Loads every `*.toml` file in `dir`, collecting all errors. A missing
    /// directory means no models.
    #[must_use]
    pub fn load(dir: &Path) -> (Self, Vec<Error>) {
        let mut models = Self::default();
        let mut errors = Vec::new();
        let files = match model_files(dir) {
            Ok(files) => files,
            Err(e) => return (models, vec![e]),
        };
        let ids: BTreeSet<String> = files.iter().map(|(id, _)| id.clone()).collect();
        for (id, path) in files {
            let result = SourceFile::read(&path).and_then(|file| parse(&file, &id, &ids));
            match result {
                Ok(model) => {
                    models.models.insert(id, model);
                }
                Err(e) => {
                    errors.push(e);
                    models.broken.insert(id);
                }
            }
        }
        (models, errors)
    }

    /// Looks a model up by id.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Model> {
        self.models.get(id)
    }

    /// Whether a model file with this id exists but failed to load.
    #[must_use]
    pub fn is_broken(&self, id: &str) -> bool {
        self.broken.contains(id)
    }

    /// Every loaded model, ordered by id.
    pub fn iter(&self) -> impl Iterator<Item = &Model> {
        self.models.values()
    }

    /// The number of loaded models.
    #[must_use]
    pub fn len(&self) -> usize {
        self.models.len()
    }

    /// Whether no models loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.models.is_empty()
    }

    /// Ids of every loaded model, for "did you mean" help text.
    pub(crate) fn id_list(&self) -> String {
        let ids: Vec<String> = self.models.keys().map(|id| format!("`{id}`")).collect();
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
    #[serde(default)]
    fields: Entries<RawField>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawModelTable {
    label: Option<String>,
    template: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawChildren {
    enabled: Option<bool>,
    model: Option<Spanned<String>>,
    allowed_models: Option<Vec<Spanned<String>>>,
    order_by: Option<Vec<Spanned<String>>>,
    hidden: Option<bool>,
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
}

/// Parses one model file. `ids` holds every model id in the project, so
/// references to other models can be checked.
pub(crate) fn parse(file: &SourceFile, id: &str, ids: &BTreeSet<String>) -> Result<Model, Error> {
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

    let fields = validate_fields(file, raw.fields, &mut errors);
    let children = raw
        .children
        .map_or_default(|c| validate_children(file, c, ids, &mut errors));

    Error::from_many(errors)?;
    Ok(Model {
        id: id.to_owned(),
        label: table.label.unwrap_or_else(|| humanize(id)),
        template,
        fields,
        children,
        attachments: AttachmentConfig {
            enabled: raw.attachments.and_then(|a| a.enabled).unwrap_or(true),
        },
        source: file.path().to_path_buf(),
    })
}

fn validate_fields(
    file: &SourceFile,
    raw: Entries<RawField>,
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
        if RESERVED_FIELDS.contains(&name.as_str()) {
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
        if let Some(field) = validate_field(file, name, raw, errors) {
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
    if let Some(b) = raw.body.as_ref().filter(|_| body && !ty.can_be_body()) {
        push(
            file.error(
                "motabhai::model::invalid_body_type",
                Some(b.span()),
                format!("a `{ty}` field cannot be the body"),
            )
            .with_help("the body field must have type `markdown`, `text` or `html`"),
        );
    }

    let choices = match validate_choices(file, ty, raw.choices, &raw.ty) {
        Ok(choices) => choices,
        Err(error) => {
            push(*error);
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
        parse(&SourceFile::new("models/m.toml", text), "m", &ids())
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
        let err = parse(&SourceFile::new("models/Bad.toml", ""), "Bad", &ids()).unwrap_err();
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
