//! Parsing content files: front matter, system fields and model validation.
//!
//! A content file is optional TOML front matter between `+++` lines, then a
//! body:
//!
//! ```text
//! +++
//! _model = "blog-post"
//! title = "First post"
//! +++
//!
//! Markdown body goes here.
//! ```
//!
//! A file that does not start with `+++` is all body. Keys starting with `_`
//! are system fields; every other key must be a field of the record's model.
//!
//! A `flow` field is an array of tables, each a block with `_block` naming
//! its block model:
//!
//! ```text
//! [[content]]
//! _block = "text"
//! text = "Hello"
//!
//! [[content]]
//! _block = "image"
//! image = "hero.jpg"
//! ```
//!
//! An alternative (`index.<lang>.md`) is parsed the same way against the
//! primary record's model, except that it cannot set `_model` and leaves
//! out whatever it does not translate: missing fields fall back to
//! `index.md`.

use std::collections::BTreeMap;
use std::ops::Range;

use toml::Spanned;

use toml::de::{DeTable, DeValue};

use crate::de::{Entries, shift};
use crate::error::{Error, SourceFile};
use crate::field::{Block, Field, FieldType, Value};
use crate::model::{
    BlockModel, DEFAULT_MODEL, FLOWBLOCKS_DIR, MODELS_DIR, Model, Models, SlugFormat, SlugPart,
};

/// A content file split into front matter and body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Document<'a> {
    /// The TOML between the `+++` lines.
    pub front_matter: &'a str,
    /// Where `front_matter` starts in the file.
    pub front_offset: usize,
    /// Everything after the closing `+++` line.
    pub body: &'a str,
    /// Where `body` starts in the file.
    pub body_offset: usize,
}

const DELIMITER: &str = "+++";

/// Splits a content file at its front matter delimiters.
pub(crate) fn split(file: &SourceFile) -> Result<Document<'_>, Error> {
    let text = file.text();
    let start = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let mut lines = lines_with_offsets(text, start);
    let opening = lines.next();
    let Some((open_range, _)) = opening.filter(|(_, line)| is_delimiter(line)) else {
        return Ok(Document {
            front_matter: "",
            front_offset: start,
            body: &text[start..],
            body_offset: start,
        });
    };
    let front_offset = open_range.end;
    for (range, line) in lines {
        if is_delimiter(line) {
            return Ok(Document {
                front_matter: &text[front_offset..range.start],
                front_offset,
                body: &text[range.end..],
                body_offset: range.end,
            });
        }
    }
    Err(file
        .error(
            "motabhai::content::unclosed_front_matter",
            Some(open_range.start..open_range.start + DELIMITER.len()),
            "front matter is never closed",
        )
        .with_label("opened here")
        .with_help("end the front matter with a line containing only `+++`")
        .into())
}

fn is_delimiter(line: &str) -> bool {
    line.trim_end() == DELIMITER
}

/// Yields each line with the byte range it covers, including its line break.
fn lines_with_offsets(text: &str, start: usize) -> impl Iterator<Item = (Range<usize>, &str)> {
    let mut pos = start;
    std::iter::from_fn(move || {
        if pos >= text.len() {
            return None;
        }
        let rest = &text[pos..];
        let len = rest.find('\n').map_or(rest.len(), |i| i + 1);
        let range = pos..pos + len;
        pos += len;
        Some((range.clone(), &text[range]))
    })
}

/// A content file parsed and validated against its model.
#[derive(Debug)]
pub(crate) struct ParsedRecord {
    pub model: String,
    pub template: String,
    /// The `_slug` value and its span in the file.
    pub slug: Option<(String, Range<usize>)>,
    pub hidden: Option<bool>,
    pub discoverable: Option<bool>,
    /// Whether the file set `_template`.
    pub template_set: bool,
    pub fields: BTreeMap<String, Value>,
    /// The URL paths `_redirect_from` lists, normalised.
    pub redirect_from: Vec<String>,
    /// The span used for errors about the file as a whole: its first line.
    pub head_span: Range<usize>,
}

/// Which kind of content file is being parsed.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Kind<'a> {
    /// An `index.md`.
    Primary,
    /// An `index.<lang>.md`, of a record using this model.
    Alternative(&'a str),
}

/// What a record needs to know about its parent to be validated.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ParentInfo<'a> {
    /// The parent's model, if it resolved. `None` for the root record, and
    /// for children of a record whose model is unknown.
    pub model: Option<&'a Model>,
    /// Whether this is the root record.
    pub is_root: bool,
}

/// Values of the settable system fields, read from front matter.
#[derive(Debug, Default)]
struct SystemFields {
    model: Option<(String, Range<usize>)>,
    template: Option<String>,
    slug: Option<(String, Range<usize>)>,
    hidden: Option<bool>,
    discoverable: Option<bool>,
    redirect_from: Vec<String>,
}

/// Parses a content file. Every problem is pushed to `errors`; the result is
/// `None` only if the file is too broken to say anything about.
pub(crate) fn parse(
    file: &SourceFile,
    models: &Models,
    parent: ParentInfo<'_>,
    kind: Kind<'_>,
    errors: &mut Vec<Error>,
) -> Option<ParsedRecord> {
    let doc = match split(file) {
        Ok(doc) => doc,
        Err(e) => {
            errors.push(e);
            return None;
        }
    };
    let head_span = head_span(file.text());
    let entries: Entries<toml::Value> = match toml::from_str(doc.front_matter) {
        Ok(entries) => entries,
        Err(e) => {
            errors.push(file.toml_error(&e, doc.front_offset).into());
            return None;
        }
    };
    let offset = doc.front_offset;

    let mut system = SystemFields::default();
    let mut user = Vec::new();
    for (key, value) in entries.0 {
        if key.get_ref().starts_with('_') {
            read_system_field(file, &key, value, offset, &mut system, errors);
        } else {
            user.push((key, value));
        }
    }

    if parent.is_root
        && let Some((_, span)) = &system.slug
    {
        errors.push(
            file.error(
                "motabhai::content::slug_on_root",
                Some(span.clone()),
                "the root record cannot have a `_slug`",
            )
            .with_help("the root record is always served at `/`")
            .into(),
        );
    }

    let model_id = match kind {
        Kind::Primary => {
            let model_span = system
                .model
                .as_ref()
                .map_or(head_span.clone(), |(_, span)| span.clone());
            let id = resolve_model(file, models, parent, system.model.as_ref(), errors)?;
            check_allowed(file, parent, &id, model_span, errors);
            id
        }
        Kind::Alternative(model) => {
            if let Some((_, span)) = &system.model {
                errors.push(
                    file.error(
                        "motabhai::content::alternative_model",
                        Some(span.clone()),
                        "an alternative cannot set `_model`",
                    )
                    .with_help("every language of a record uses the model `index.md` sets")
                    .into(),
                );
            }
            model.to_owned()
        }
    };

    let mut record = ParsedRecord {
        template_set: system.template.is_some(),
        template: system.template.unwrap_or_default(),
        model: model_id,
        slug: system.slug,
        hidden: system.hidden,
        discoverable: system.discoverable,
        fields: BTreeMap::new(),
        redirect_from: system.redirect_from,
        head_span,
    };
    // A model that exists but failed to load was already reported; skip
    // validating against it rather than guessing.
    if let Some(model) = models.get(&record.model) {
        if record.template.is_empty() {
            record.template.clone_from(&model.template);
        }
        let ctx = FieldCtx {
            file,
            models,
            doc: &doc,
            spanned: DeTable::parse(doc.front_matter).ok(),
            complete: matches!(kind, Kind::Primary),
        };
        record.fields = validate_fields(&ctx, model, user, errors);
    }
    Some(record)
}

/// What field validation reads besides the fields themselves.
struct FieldCtx<'a> {
    file: &'a SourceFile,
    models: &'a Models,
    doc: &'a Document<'a>,
    /// The front matter with the span of every value, for errors inside
    /// flow blocks.
    spanned: Option<toml::Spanned<DeTable<'a>>>,
    /// Whether required fields and defaults apply: true for `index.md`,
    /// false for an alternative, which falls back to it.
    complete: bool,
}

fn read_system_field(
    file: &SourceFile,
    key: &Spanned<String>,
    value: Spanned<toml::Value>,
    offset: usize,
    system: &mut SystemFields,
    errors: &mut Vec<Error>,
) {
    let name = key.get_ref().as_str();
    let value_span = shift(value.span(), offset);
    let wrong_type = |expected: &str| -> Error {
        file.error(
            "motabhai::field::wrong_type",
            Some(value_span.clone()),
            format!("`{name}` must be {expected}"),
        )
        .with_label(format!("expected {expected}"))
        .into()
    };
    match (name, value.into_inner()) {
        ("_model", toml::Value::String(s)) => {
            system.model = Some((s, value_span));
        }
        ("_template", toml::Value::String(s)) => system.template = Some(s),
        ("_slug", toml::Value::String(s)) => {
            if let Err(problem) = check_slug(&s) {
                errors.push(
                    file.error(
                        "motabhai::content::invalid_slug",
                        Some(value_span.clone()),
                        format!("{s:?} is not a valid slug"),
                    )
                    .with_label(problem)
                    .into(),
                );
            }
            system.slug = Some((s, value_span));
        }
        ("_hidden", toml::Value::Boolean(b)) => system.hidden = Some(b),
        ("_discoverable", toml::Value::Boolean(b)) => system.discoverable = Some(b),
        ("_redirect_from", toml::Value::Array(items)) => {
            for item in items {
                match item.as_str().map(check_redirect) {
                    Some(Ok(url)) => system.redirect_from.push(url),
                    Some(Err(problem)) => errors.push(
                        file.error(
                            "motabhai::content::invalid_redirect",
                            Some(value_span.clone()),
                            format!("{item} is not a URL path to redirect from"),
                        )
                        .with_label(problem)
                        .with_help("list URL paths on this site, such as `\"/old-name/\"`")
                        .into(),
                    ),
                    None => errors.push(wrong_type("an array of strings")),
                }
            }
        }
        ("_model" | "_template" | "_slug", _) => errors.push(wrong_type("a string")),
        ("_hidden" | "_discoverable", _) => errors.push(wrong_type("`true` or `false`")),
        ("_redirect_from", _) => errors.push(wrong_type("an array of strings")),
        ("_id" | "_path" | "_alt", _) => errors.push(
            file.error(
                "motabhai::content::read_only_system_field",
                Some(shift(key.span(), offset)),
                format!("`{name}` cannot be set"),
            )
            .with_help(match name {
                "_id" => "a record's `_id` is its directory name; rename the directory instead",
                "_alt" => "a record's `_alt` is the language of its file: `index.<lang>.md`",
                _ => "a record's `_path` comes from its location under `content/`",
            })
            .into(),
        ),
        _ => errors.push(
            file.error(
                "motabhai::content::unknown_system_field",
                Some(shift(key.span(), offset)),
                format!("unknown system field `{name}`"),
            )
            .with_help("the system fields are `_model`, `_template`, `_slug`, `_hidden`, `_discoverable` and `_redirect_from`; other fields must not start with `_`")
            .into(),
        ),
    }
}

/// Decides the record's model: `_model` if set, otherwise the parent model's
/// `children.model`, otherwise `page`.
fn resolve_model(
    file: &SourceFile,
    models: &Models,
    parent: ParentInfo<'_>,
    explicit: Option<&(String, Range<usize>)>,
    errors: &mut Vec<Error>,
) -> Option<String> {
    if let Some((id, span)) = explicit {
        if models.get(id).is_none() && !models.is_broken(id) {
            errors.push(
                file.error(
                    "motabhai::content::unknown_model",
                    Some(span.clone()),
                    format!("there is no model {id:?}"),
                )
                .with_help(format!(
                    "add `{MODELS_DIR}/{id}.toml`, or use one of: {}",
                    models.id_list()
                ))
                .into(),
            );
        }
        return Some(id.clone());
    }
    let inherited = parent.model.and_then(|m| m.children.model.clone());
    let id = inherited.unwrap_or_else(|| DEFAULT_MODEL.to_owned());
    if models.get(&id).is_none() && !models.is_broken(&id) {
        errors.push(
            file.error(
                "motabhai::content::no_model",
                Some(head_span(file.text())),
                "this record does not say which model it uses",
            )
            .with_help(format!(
                "set `_model` in the front matter, or add `{MODELS_DIR}/{DEFAULT_MODEL}.toml` as the default"
            ))
            .into(),
        );
        return None;
    }
    Some(id)
}

fn check_allowed(
    file: &SourceFile,
    parent: ParentInfo<'_>,
    model: &str,
    span: Range<usize>,
    errors: &mut Vec<Error>,
) {
    let Some(parent_model) = parent.model else {
        return;
    };
    if !parent_model.children.enabled {
        errors.push(
            file.error(
                "motabhai::content::children_not_allowed",
                Some(span),
                format!(
                    "records using the `{}` model cannot have children",
                    parent_model.id
                ),
            )
            .with_help(format!(
                "set `children.enabled = true` in `{MODELS_DIR}/{}.toml`, or move this record",
                parent_model.id
            ))
            .into(),
        );
        return;
    }
    if let Some(allowed) = &parent_model.children.allowed_models
        && !allowed.iter().any(|a| a == model)
    {
        let list: Vec<String> = allowed.iter().map(|a| format!("`{a}`")).collect();
        errors.push(
            file.error(
                "motabhai::content::model_not_allowed",
                Some(span),
                format!(
                    "the `{}` model does not allow children using `{model}`",
                    parent_model.id
                ),
            )
            .with_help(format!("allowed models: {}", list.join(", ")))
            .into(),
        );
    }
}

fn validate_fields(
    ctx: &FieldCtx<'_>,
    model: &Model,
    entries: Vec<(Spanned<String>, Spanned<toml::Value>)>,
    errors: &mut Vec<Error>,
) -> BTreeMap<String, Value> {
    let FieldCtx { file, doc, .. } = *ctx;
    let offset = doc.front_offset;
    let mut values = BTreeMap::new();
    // Fields given in front matter, valid or not, so an invalid value is not
    // also reported as missing.
    let mut given = Vec::new();
    for (key, value) in entries {
        let key_span = shift(key.span(), offset);
        let Some(field) = model.field(key.get_ref()) else {
            let names: Vec<String> = model
                .fields
                .iter()
                .filter(|f| !f.body)
                .map(|f| format!("`{}`", f.name))
                .collect();
            errors.push(
                file.error(
                    "motabhai::content::unknown_field",
                    Some(key_span),
                    format!("the `{}` model has no field `{}`", model.id, key.get_ref()),
                )
                .with_help(if names.is_empty() {
                    format!("the `{}` model has no front matter fields", model.id)
                } else {
                    format!("its fields are {}", names.join(", "))
                })
                .into(),
            );
            continue;
        };
        given.push(field.name.as_str());
        if field.body {
            errors.push(
                file.error(
                    "motabhai::content::body_in_front_matter",
                    Some(key_span),
                    format!(
                        "`{}` is the body field and cannot be set in front matter",
                        field.name
                    ),
                )
                .with_help("write it as the text after the closing `+++`")
                .into(),
            );
            continue;
        }
        if field.ty == FieldType::Flow {
            let blocks = validate_flow(ctx, field, &value, errors);
            values.insert(field.name.clone(), Value::Flow(blocks));
            continue;
        }
        match field.parse_value(value.get_ref()) {
            Ok(v) => {
                values.insert(field.name.clone(), v);
            }
            Err(problem) => errors.push(
                file.error(
                    problem.code,
                    Some(shift(value.span(), offset)),
                    problem.message,
                )
                .with_label(problem.label)
                .into(),
            ),
        }
    }

    read_body(file, model, doc, &mut values, errors);

    for field in &model.fields {
        if !ctx.complete || values.contains_key(&field.name) || given.contains(&field.name.as_str())
        {
            continue;
        }
        if field.required {
            errors.push(
                file.error(
                    "motabhai::content::missing_field",
                    Some(head_span(file.text())),
                    format!("required field `{}` is missing", field.name),
                )
                .with_help(if field.body {
                    "write the body after the closing `+++`".to_owned()
                } else {
                    format!("add `{} = ...` to the front matter", field.name)
                })
                .into(),
            );
        } else if let Some(default) = &field.default {
            values.insert(field.name.clone(), default.clone());
        }
    }
    values
}

/// Where a key of a block and its value are in the file.
type KeySpans<'a> = dyn Fn(&str) -> Option<(Range<usize>, Range<usize>)> + 'a;

/// Reads the blocks of a flow field: an array of tables, each naming its
/// block model in `_block`.
fn validate_flow(
    ctx: &FieldCtx<'_>,
    field: &Field,
    value: &Spanned<toml::Value>,
    errors: &mut Vec<Error>,
) -> Vec<Block> {
    let file = ctx.file;
    let offset = ctx.doc.front_offset;
    let Some(items) = value.get_ref().as_array() else {
        errors.push(
            file.error(
                "motabhai::field::wrong_type",
                Some(shift(value.span(), offset)),
                format!(
                    "`{}` must be an array of blocks, such as `[[{}]]` tables",
                    field.name, field.name
                ),
            )
            .with_label("expected blocks")
            .into(),
        );
        return Vec::new();
    };
    // The spans of each block and its keys, from the spanned parse.
    let spanned_items = ctx
        .spanned
        .as_ref()
        .and_then(|t| t.get_ref().get(field.name.as_str()))
        .and_then(|v| match v.get_ref() {
            DeValue::Array(items) => Some(items),
            _ => None,
        });
    let mut blocks = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let spanned = spanned_items.and_then(|items| items.get(i));
        let item_span = spanned.map_or(shift(value.span(), offset), |s| shift(s.span(), offset));
        let key_spans = |key: &str| -> Option<(Range<usize>, Range<usize>)> {
            let DeValue::Table(table) = spanned?.get_ref() else {
                return None;
            };
            table
                .iter()
                .find(|(k, _)| k.get_ref() == key)
                .map(|(k, v)| (shift(k.span(), offset), shift(v.span(), offset)))
        };
        let Some(table) = item.as_table() else {
            errors.push(
                file.error(
                    "motabhai::field::wrong_type",
                    Some(item_span),
                    format!("each block of `{}` must be a table", field.name),
                )
                .with_label("expected a table with `_block`")
                .into(),
            );
            continue;
        };
        let Some(model) = block_model(ctx, field, table, &item_span, &key_spans, errors) else {
            continue;
        };
        let fields = validate_block(ctx, model, table, &item_span, &key_spans, errors);
        blocks.push(Block {
            kind: model.id.clone(),
            fields,
        });
    }
    blocks
}

/// The block model a block names in `_block`, if it names one that loaded
/// and the field allows.
fn block_model<'m>(
    ctx: &FieldCtx<'m>,
    field: &Field,
    table: &toml::Table,
    item_span: &Range<usize>,
    key_spans: &KeySpans<'_>,
    errors: &mut Vec<Error>,
) -> Option<&'m BlockModel> {
    let file = ctx.file;
    let Some(kind) = table.get("_block") else {
        errors.push(
            file.error(
                "motabhai::content::missing_block_type",
                Some(item_span.clone()),
                format!(
                    "a block of `{}` does not say which block model it uses",
                    field.name
                ),
            )
            .with_help(format!(
                "add `_block = \"...\"` naming one of: {}",
                ctx.models.block_list()
            ))
            .into(),
        );
        return None;
    };
    let kind_span = key_spans("_block").map_or(item_span.clone(), |(_, v)| v);
    let Some(kind) = kind.as_str() else {
        errors.push(
            file.error(
                "motabhai::field::wrong_type",
                Some(kind_span),
                "`_block` must be a string",
            )
            .with_label("expected a block model id")
            .into(),
        );
        return None;
    };
    if !field.blocks.is_empty() && !field.blocks.iter().any(|b| b == kind) {
        let list: Vec<String> = field.blocks.iter().map(|b| format!("`{b}`")).collect();
        errors.push(
            file.error(
                "motabhai::content::block_not_allowed",
                Some(kind_span.clone()),
                format!("`{}` does not allow `{kind}` blocks", field.name),
            )
            .with_help(format!("allowed blocks: {}", list.join(", ")))
            .into(),
        );
    }
    let model = ctx.models.block(kind);
    if model.is_none() && !ctx.models.is_broken_block(kind) {
        errors.push(
            file.error(
                "motabhai::content::unknown_block",
                Some(kind_span),
                format!("there is no flow block model {kind:?}"),
            )
            .with_help(format!(
                "add `{FLOWBLOCKS_DIR}/{kind}.toml`, or use one of: {}",
                ctx.models.block_list()
            ))
            .into(),
        );
    }
    model
}

/// Checks one block's fields against its block model.
fn validate_block(
    ctx: &FieldCtx<'_>,
    model: &BlockModel,
    table: &toml::Table,
    item_span: &Range<usize>,
    key_spans: &KeySpans<'_>,
    errors: &mut Vec<Error>,
) -> BTreeMap<String, Value> {
    let file = ctx.file;
    let mut values = BTreeMap::new();
    for (key, raw) in table {
        if key == "_block" {
            continue;
        }
        let (key_span, value_span) =
            key_spans(key).unwrap_or((item_span.clone(), item_span.clone()));
        if key.starts_with('_') {
            errors.push(
                file.error(
                    "motabhai::content::unknown_system_field",
                    Some(key_span),
                    format!("blocks have no system field `{key}`"),
                )
                .with_help("a block's only system field is `_block`")
                .into(),
            );
            continue;
        }
        let Some(field) = model.field(key) else {
            let names: Vec<String> = model
                .fields
                .iter()
                .map(|f| format!("`{}`", f.name))
                .collect();
            errors.push(
                file.error(
                    "motabhai::content::unknown_field",
                    Some(key_span),
                    format!("the `{}` block has no field `{key}`", model.id),
                )
                .with_help(if names.is_empty() {
                    format!("the `{}` block has no fields", model.id)
                } else {
                    format!("its fields are {}", names.join(", "))
                })
                .into(),
            );
            continue;
        };
        match field.parse_value(raw) {
            Ok(v) => {
                values.insert(field.name.clone(), v);
            }
            Err(problem) => errors.push(
                file.error(problem.code, Some(value_span), problem.message)
                    .with_label(problem.label)
                    .into(),
            ),
        }
    }
    for field in &model.fields {
        if table.contains_key(&field.name) {
            continue;
        }
        if field.required {
            errors.push(
                file.error(
                    "motabhai::content::missing_field",
                    Some(item_span.clone()),
                    format!(
                        "this `{}` block is missing its required field `{}`",
                        model.id, field.name
                    ),
                )
                .with_help(format!("add `{} = ...` to the block", field.name))
                .into(),
            );
        } else if let Some(default) = &field.default {
            values.insert(field.name.clone(), default.clone());
        }
    }
    values
}

/// Stores the text after the front matter in the model's body field, or
/// reports it if the model has none.
fn read_body(
    file: &SourceFile,
    model: &Model,
    doc: &Document<'_>,
    values: &mut BTreeMap<String, Value>,
    errors: &mut Vec<Error>,
) {
    let body = doc.body.trim();
    if body.is_empty() {
        return;
    }
    if let Some(field) = model.body_field() {
        let value = match field.ty {
            FieldType::Markdown => Value::Markdown(body.to_owned()),
            FieldType::Html => Value::Html(body.to_owned()),
            _ => Value::String(body.to_owned()),
        };
        values.insert(field.name.clone(), value);
        return;
    }
    let start = doc.body_offset + (doc.body.len() - doc.body.trim_start().len());
    errors.push(
        file.error(
            "motabhai::content::unexpected_body",
            Some(start..start + body.len()),
            format!("the `{}` model has no body field", model.id),
        )
        .with_label("this text would be lost")
        .with_help(format!(
            "add a field with `body = true` to `{MODELS_DIR}/{}.toml`, or remove the text",
            model.id
        ))
        .into(),
    );
}

/// The first line of a file, used for errors that concern the whole file so
/// they still show a location and snippet.
pub(crate) fn head_span(text: &str) -> Range<usize> {
    0..text.find(['\r', '\n']).unwrap_or(text.len())
}

/// Checks and normalises a `_redirect_from` entry: an absolute URL path
/// on the site. A path not naming a file (one whose last segment has no
/// `.`) gets a trailing `/`.
fn check_redirect(url: &str) -> Result<String, &'static str> {
    if !url.starts_with('/') || url.starts_with("//") {
        return Err("it must start with a single `/`");
    }
    if url.contains(|c: char| c.is_whitespace() || matches!(c, '?' | '#' | '\\')) {
        return Err("it must not contain whitespace, `?`, `#` or `\\`");
    }
    let segments: Vec<&str> = url.split('/').filter(|s| !s.is_empty()).collect();
    if segments.iter().any(|s| *s == "." || *s == "..") {
        return Err("it must not contain `.` or `..` segments");
    }
    if segments.is_empty() {
        return Err("the site root cannot redirect");
    }
    let joined = format!("/{}", segments.join("/"));
    let is_file = std::path::Path::new(url)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"));
    Ok(if is_file {
        joined
    } else {
        format!("{joined}/")
    })
}

/// Lowercases text and turns it into one URL segment: letters and digits
/// are kept, runs of spaces and punctuation become `-`, and anything else is
/// dropped. `"Hello, World!"` becomes `hello-world`.
#[must_use]
pub fn slugify(text: &str) -> String {
    let mut slug = String::new();
    let mut dash = false;
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            if dash && !slug.is_empty() {
                slug.push('-');
            }
            dash = false;
            slug.push(c);
        } else if c.is_whitespace() || matches!(c, '-' | '_' | '.' | ',' | ':' | ';' | '/' | '+') {
            dash = true;
        }
    }
    slug
}

impl SlugFormat {
    /// The slug this format gives a record, reading its fields with `get`.
    /// Text fields are slugified; dates use the format after `:`, or ISO
    /// 8601; `_id` is used as it is.
    pub(crate) fn apply(&self, get: &dyn Fn(&str) -> Option<Value>) -> Result<String, String> {
        let mut slug = String::new();
        for part in &self.parts {
            match part {
                SlugPart::Text(text) => slug.push_str(text),
                SlugPart::Field { name, format } => {
                    let value = get(name).filter(Value::is_truthy).ok_or_else(|| {
                        format!("the slug format needs `{name}`, which this record does not set")
                    })?;
                    slug.push_str(&format_part(name, &value, format.as_deref())?);
                }
            }
        }
        check_slug(&slug)
            .map_err(|problem| format!("it gives the slug {slug:?}, but {problem}"))?;
        Ok(slug)
    }
}

fn format_part(name: &str, value: &Value, format: Option<&str>) -> Result<String, String> {
    use jiff::fmt::strtime::BrokenDownTime;
    let time = match value {
        Value::Date(date) => Some(BrokenDownTime::from(*date)),
        Value::DateTime(dt) => Some(BrokenDownTime::from(dt.datetime)),
        _ => None,
    };
    match (time, format) {
        (Some(time), Some(format)) => time
            .to_string(format)
            .map_err(|e| format!("cannot format `{name}` with {format:?}: {e}")),
        (Some(_), None) => Ok(match value {
            Value::DateTime(dt) => dt.datetime.date().to_string(),
            other => format!("{}", DisplayValue(other)),
        }),
        (None, Some(_)) => Err(format!(
            "`{name}` is not a date, so it takes no format after `:`"
        )),
        (None, None) => Ok(match value {
            Value::String(s) if name.starts_with('_') => s.clone(),
            other => slugify(&DisplayValue(other).to_string()),
        }),
    }
}

/// Field values as plain text, for slugs.
struct DisplayValue<'a>(&'a Value);

impl std::fmt::Display for DisplayValue<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Value::String(s) | Value::Markdown(s) | Value::Html(s) => f.write_str(s),
            Value::Integer(i) => write!(f, "{i}"),
            Value::Float(x) => write!(f, "{x}"),
            Value::Boolean(b) => write!(f, "{b}"),
            Value::Date(d) => write!(f, "{d}"),
            Value::DateTime(dt) => write!(f, "{dt}"),
            Value::List(items) => f.write_str(&items.join(" ")),
            Value::Flow(_) => Ok(()),
        }
    }
}

/// Checks a `_slug`: `/`-separated segments with no whitespace, `?`, `#`,
/// `\`, or `.`/`..` segments.
pub(crate) fn check_slug(slug: &str) -> Result<(), &'static str> {
    if slug.is_empty() || slug.starts_with('/') || slug.ends_with('/') {
        return Err("a slug must be non-empty and not start or end with `/`");
    }
    if slug.contains(|c: char| c.is_whitespace() || matches!(c, '?' | '#' | '\\')) {
        return Err("a slug must not contain whitespace, `?`, `#` or `\\`");
    }
    if slug
        .split('/')
        .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return Err("a slug must not contain empty, `.` or `..` segments");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> Result<(String, usize, String, usize), &'static str> {
        let file = SourceFile::new("index.md", text);
        split(&file)
            .map(|d| {
                (
                    d.front_matter.to_owned(),
                    d.front_offset,
                    d.body.to_owned(),
                    d.body_offset,
                )
            })
            .map_err(|e| e.as_source().unwrap().code_str())
    }

    #[test]
    fn splits_front_matter_and_body() {
        let text = "+++\ntitle = \"x\"\n+++\n\nBody\n";
        assert_eq!(
            doc(text),
            Ok(("title = \"x\"\n".into(), 4, "\nBody\n".into(), 20))
        );
        // CRLF line endings and trailing spaces on the delimiter.
        assert_eq!(
            doc("+++ \r\na = 1\r\n+++\r\nB"),
            Ok(("a = 1\r\n".into(), 6, "B".into(), 18))
        );
        // No front matter: all body.
        assert_eq!(
            doc("Just text"),
            Ok((String::new(), 0, "Just text".into(), 0))
        );
        // Front matter at end of file with no body.
        assert_eq!(
            doc("+++\na = 1\n+++"),
            Ok(("a = 1\n".into(), 4, String::new(), 13))
        );
        assert_eq!(
            doc("+++\na = 1\n"),
            Err("motabhai::content::unclosed_front_matter")
        );
    }

    #[test]
    fn front_matter_errors_point_into_the_whole_file() {
        // This is the offset test the phase 0 handover asked for: a TOML error
        // on line 3 of the file is line 2 of the front matter.
        let file = SourceFile::new("index.md", "+++\ntitle = \"x\"\ntitle = \"y\"\n+++\n");
        let mut errors = Vec::new();
        let parsed = parse(
            &file,
            &Models::default(),
            ParentInfo {
                model: None,
                is_root: true,
            },
            Kind::Primary,
            &mut errors,
        );
        assert!(parsed.is_none());
        let d = errors[0].as_source().unwrap();
        assert_eq!(d.code_str(), "motabhai::toml");
        assert_eq!(d.line_col(), Some((3, 1)));
    }

    #[test]
    fn slugs() {
        for ok in ["about", "2026/first-post", "a.b"] {
            assert!(check_slug(ok).is_ok(), "{ok}");
        }
        for bad in ["", "/a", "a/", "a b", "a//b", "../x", "a?b"] {
            assert!(check_slug(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn head_span_covers_the_first_line() {
        assert_eq!(head_span("+++\nx"), 0..3);
        assert_eq!(head_span("+++\r\nx"), 0..3);
        assert_eq!(head_span(""), 0..0);
    }
}
