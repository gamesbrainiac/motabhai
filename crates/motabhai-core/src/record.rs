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

use std::collections::BTreeMap;
use std::ops::Range;

use toml::Spanned;

use crate::de::{Entries, shift};
use crate::error::{Error, SourceFile};
use crate::field::{FieldType, Value};
use crate::model::{DEFAULT_MODEL, MODELS_DIR, Model, Models};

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
    pub fields: BTreeMap<String, Value>,
    /// The span used for errors about the file as a whole: its first line.
    pub head_span: Range<usize>,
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
}

/// Parses a content file. Every problem is pushed to `errors`; the result is
/// `None` only if the file is too broken to say anything about.
pub(crate) fn parse(
    file: &SourceFile,
    models: &Models,
    parent: ParentInfo<'_>,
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

    let model_span = system
        .model
        .as_ref()
        .map_or(head_span.clone(), |(_, span)| span.clone());
    let model_id = resolve_model(file, models, parent, system.model.as_ref(), errors)?;
    check_allowed(file, parent, &model_id, model_span, errors);

    let mut record = ParsedRecord {
        template: system.template.unwrap_or_default(),
        model: model_id,
        slug: system.slug,
        hidden: system.hidden,
        discoverable: system.discoverable,
        fields: BTreeMap::new(),
        head_span,
    };
    // A model that exists but failed to load was already reported; skip
    // validating against it rather than guessing.
    if let Some(model) = models.get(&record.model) {
        if record.template.is_empty() {
            record.template.clone_from(&model.template);
        }
        record.fields = validate_fields(file, model, user, &doc, errors);
    }
    Some(record)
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
        ("_model" | "_template" | "_slug", _) => errors.push(wrong_type("a string")),
        ("_hidden" | "_discoverable", _) => errors.push(wrong_type("`true` or `false`")),
        ("_id" | "_path", _) => errors.push(
            file.error(
                "motabhai::content::read_only_system_field",
                Some(shift(key.span(), offset)),
                format!("`{name}` cannot be set"),
            )
            .with_help(if name == "_id" {
                "a record's `_id` is its directory name; rename the directory instead"
            } else {
                "a record's `_path` comes from its location under `content/`"
            })
            .into(),
        ),
        _ => errors.push(
            file.error(
                "motabhai::content::unknown_system_field",
                Some(shift(key.span(), offset)),
                format!("unknown system field `{name}`"),
            )
            .with_help("the system fields are `_model`, `_template`, `_slug`, `_hidden` and `_discoverable`; other fields must not start with `_`")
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
    file: &SourceFile,
    model: &Model,
    entries: Vec<(Spanned<String>, Spanned<toml::Value>)>,
    doc: &Document<'_>,
    errors: &mut Vec<Error>,
) -> BTreeMap<String, Value> {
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
        if values.contains_key(&field.name) || given.contains(&field.name.as_str()) {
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

/// Checks a `_slug`: `/`-separated segments with no whitespace, `?`, `#`,
/// `\`, or `.`/`..` segments.
fn check_slug(slug: &str) -> Result<(), &'static str> {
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
