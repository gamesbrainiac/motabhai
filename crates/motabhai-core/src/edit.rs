//! Writing records back to content files: what the admin UI saves.
//!
//! Input arrives as a form sends it: text, one or more values per field.
//! [`save`] turns that text into TOML for each field the record's model
//! declares and writes the content file with [`toml_edit`], so everything a
//! save does not change survives as it was written:
//!
//! - A value that means the same as the file's (`16` for `0x10`, `'Home'`
//!   for `"Home"`) is left alone, with its quoting and comments.
//! - A changed value keeps the comments and spacing around it.
//! - An emptied field is removed, so its default (or, in a translation, the
//!   primary language) applies again.
//! - A field the file leaves out stays out while its input equals what the
//!   record already shows, such as an unticked boolean that defaults to
//!   `false`.
//! - A new field is placed after the fields that come before it in the
//!   model.
//! - Flow blocks keep their own formatting when they are reordered: each
//!   block of the input names the block of the file it started from.
//!
//! Nothing is written unless the new file is valid: every problem is
//! returned as an [`EditProblem`] instead. [`prepare`] is the first half of
//! a save on its own: the text it would write, checked the same way, for
//! showing a draft (see [`Database::load_with`]) without writing it.
//!
//! A notebook record (`index.ipynb`) is saved the same way, with its fields
//! in `metadata.motabhai` instead of front matter and its cells, not a body
//! field, as the rest of the input ([`Changes::cells`]). The field rules
//! above apply to `metadata.motabhai` as they do to front matter (they are
//! the same code); the cells are rebuilt from the cells of the file, so a
//! cell keeps its id, outputs and metadata, and only what was edited
//! changes. The notebook is written as Jupyter writes it, and only when it
//! differs from the file.
//!
//! The other functions create, move and delete records and their
//! attachments, checking first that the result is still a valid site.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};

use crate::db::{Database, Record, alternative_of, is_index_file};
use crate::error::{Error, SourceFile};
use crate::field::{Field, FieldType, Value};
use crate::model::{DEFAULT_MODEL, Format, Model, Models};
use crate::notebook::{self, CellKind, CellPlan, Notebook};
use crate::record::{self, Kind, ParentInfo, check_slug};

/// The system fields a form may set, in the order they are written.
pub const EDITABLE_SYSTEM_FIELDS: [&str; 5] = [
    "_slug",
    "_template",
    "_hidden",
    "_discoverable",
    "_redirect_from",
];

/// What a form sends: inputs by field name. Fields that are not listed are
/// left as they are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// Each field's input, by name. System fields are named with their `_`.
    /// For a notebook record, an input for the body field is ignored: its
    /// body is [`cells`](Self::cells).
    pub fields: BTreeMap<String, Input>,
    /// For a notebook record, its cells in their new order; cells of the
    /// file that no input names are removed. `None` leaves the cells as
    /// they are. Ignored for a Markdown record.
    pub cells: Option<Vec<CellInput>>,
    /// For a notebook record, the [`cells_revision`] of the notebook the
    /// cells were read from (the form's `_cells.rev`). Cells posted with a
    /// revision that is not the notebook's now are refused: their `from`
    /// indexes name cells of a file that has changed since. `None`, as
    /// from a form without it, takes the indexes as they are.
    pub cells_rev: Option<String>,
}

/// One cell of a notebook record's input.
///
/// Build it with `..CellInput::default()` for the fields you do not set:
/// more may be added.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CellInput {
    /// The cell's kind: `markdown`, `code` or `raw`. A kind other than the
    /// file's cell's switches it: code that becomes Markdown or raw loses
    /// its outputs and execution count, and Markdown or raw that becomes
    /// code starts with none. The source is kept either way.
    pub kind: String,
    /// The cell's source, as typed. Only a source that differs from the
    /// file's cell's text is written, so an unedited cell keeps its form.
    pub source: String,
    /// Which cell of the file, counting from 0, this one started as (the
    /// form's `_source`). A new cell has none.
    pub from: Option<usize>,
    /// The outputs a run of this code cell produced, as nbformat output
    /// objects (the form's `_cells.<n>.outputs`, JSON). When present they
    /// replace the cell's outputs and execution count and clear its
    /// out-of-date record, whatever the source; only a code cell may have
    /// them, they must be well formed (see [`notebook::check_outputs`]),
    /// and the notebook's posted outputs may total at most
    /// [`notebook::MAX_OUTPUTS_BYTES`]. Text is written as lists of lines.
    pub outputs: Option<Vec<serde_json::Value>>,
    /// The execution count of that run (`_cells.<n>.execution_count`);
    /// used only together with `outputs`, and `None` writes `null`.
    pub execution_count: Option<u64>,
    /// Why the form's `_cells.<n>.outputs` could not be read (it was not
    /// JSON, or not a list), which refuses the save.
    pub outputs_error: Option<String>,
    /// The source that produced `outputs` (`_cells.<n>.ran_source`), when
    /// the page says it. A cell whose saved source differs from it was
    /// edited after its run: its outputs are written and marked out of
    /// date. Without it the outputs are taken to be the result of the
    /// source as posted. Used only together with `outputs`.
    pub ran_source: Option<String>,
    /// The page's own name for the cell (`_cells.<n>.token`), which every
    /// re-render carries so that a run in progress finds its cell after the
    /// cells moved. Never saved.
    pub token: String,
}

impl Changes {
    /// The text of a field's first value, if it has one.
    #[must_use]
    pub fn text(&self, name: &str) -> Option<&str> {
        match self.fields.get(name) {
            Some(Input::Values(values)) => values.first().map(String::as_str),
            _ => None,
        }
    }
}

/// The input for one field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// Text values, as typed. Most fields take one; `checkboxes` takes one
    /// per ticked choice, `strings` one per line (of one or more values),
    /// and a `boolean` is true if any value is `true`.
    Values(Vec<String>),
    /// The blocks of a `flow` field, in their new order.
    Blocks(Vec<BlockInput>),
}

/// One block of a `flow` field's input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockInput {
    /// The block model's id.
    pub kind: String,
    /// Which block of the file, counting from 0, this one started as. A new
    /// block has none.
    pub source: Option<usize>,
    /// The block's field values, as for [`Input::Values`].
    pub fields: BTreeMap<String, Vec<String>>,
}

/// Why an edit was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditProblem {
    /// The input the problem is about: a field name, `<flow>.<n>.<field>`
    /// for a block's field, or empty for the edit as a whole.
    pub field: String,
    /// The error code, as reported when loading the site.
    pub code: String,
    /// What is wrong, for people.
    pub message: String,
}

impl EditProblem {
    fn new(field: impl Into<String>, code: &str, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            code: code.to_owned(),
            message: message.into(),
        }
    }

    /// The problems an error stands for, one for each error in it: what
    /// loading or rendering said about a draft, in the form a refused edit
    /// is reported in. They are about no one field.
    #[must_use]
    pub fn from_error(error: &Error) -> Vec<Self> {
        from_error(error)
    }

    fn io(path: &Path, error: &std::io::Error) -> Self {
        Self::new(
            "",
            "motabhai::io",
            format!("could not write {}: {error}", path.display()),
        )
    }
}

/// The problems that stopped an edit. Nothing was written.
pub type Rejected = Vec<EditProblem>;

/// The record named by `key`, or a problem saying there is none.
fn find<'db>(db: &'db Database, key: &str) -> Result<&'db Record, Rejected> {
    db.by_key(key).ok_or_else(|| {
        vec![EditProblem::new(
            "",
            "motabhai::admin::not_found",
            format!("there is no record {key:?}"),
        )]
    })
}

fn model_of<'db>(db: &'db Database, record: &Record) -> Result<&'db Model, Rejected> {
    db.model(record.model()).ok_or_else(|| {
        vec![EditProblem::new(
            "",
            "motabhai::content::unknown_model",
            format!("there is no model {:?}", record.model()),
        )]
    })
}

/// Whether `record` is in the primary language.
fn is_primary(db: &Database, record: &Record) -> bool {
    record.alt() == db.config().primary().code
}

/// The directory of a record.
#[must_use]
pub fn record_dir(record: &Record) -> PathBuf {
    record
        .source()
        .path()
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf)
}

/// The file a record's own fields are written to: `index.md` (or
/// `index.ipynb`), or `index.<lang>.md` (or `index.<lang>.ipynb`) in
/// another language, which may not exist yet.
#[must_use]
pub fn record_file(db: &Database, record: &Record) -> PathBuf {
    if is_primary(db, record) {
        record.source().path().to_path_buf()
    } else {
        record_dir(record).join(format!(
            "index.{}.{}",
            record.alt(),
            record.format().extension()
        ))
    }
}

/// The notebook a notebook record's own fields and cells are written to,
/// and the text of its file. A translation without a file yet starts as a
/// copy of the primary language's notebook without its fields, and has no
/// text.
fn own_notebook(db: &Database, record: &Record) -> Result<(Notebook, Option<String>), Rejected> {
    let parse = |text: &str| {
        Notebook::parse(text).map_err(|e| vec![EditProblem::new("", e.code(), e.to_string())])
    };
    if is_primary(db, record) {
        let text = record.source().text();
        return Ok((parse(text)?, Some(text.to_owned())));
    }
    if let Some(source) = record.alt_source() {
        return Ok((parse(source.text())?, Some(source.text().to_owned())));
    }
    let mut notebook = parse(record.source().text())?;
    notebook.set_motabhai_metadata(serde_json::Map::new());
    Ok((notebook, None))
}

/// The text of the file a record's own fields come from: empty for a
/// translation that has no file yet.
fn own_text(db: &Database, record: &Record) -> String {
    if is_primary(db, record) {
        record.source().text().to_owned()
    } else {
        record.alt_source().map_or_default(|s| s.text().to_owned())
    }
}

/// The revision of the notebook a notebook record's cells are read from:
/// the [`fingerprint`](crate::notebook::fingerprint) of the text of its own
/// file, or, for a translation without one, of the primary language's
/// notebook it starts from. `None` for a record that is not a notebook.
///
/// An edit page carries the revision it was rendered from (as
/// [`Changes::cells_rev`]), and a save of cells made from another revision
/// is refused, since the cells' `from` indexes would name the wrong cells.
#[must_use]
pub fn cells_revision(db: &Database, record: &Record) -> Option<String> {
    if record.format() != Format::Notebook {
        return None;
    }
    let text = if is_primary(db, record) {
        record.source().text()
    } else {
        record
            .alt_source()
            .map_or_else(|| record.source().text(), SourceFile::text)
    };
    Some(crate::notebook::fingerprint(text.as_bytes()))
}

/// The code of the problem refusing cells made from another revision of
/// the notebook (see [`cells_revision`]).
pub const NOTEBOOK_CHANGED: &str = "motabhai::admin::notebook_changed";

/// The problem refusing cells made from another revision of the notebook,
/// on `_cells`.
#[must_use]
pub fn notebook_changed() -> EditProblem {
    EditProblem::new(
        "_cells",
        NOTEBOOK_CHANGED,
        "the notebook changed on disk after this page was opened, so these cells \
         no longer match its cells: copy any text you want to keep, then reload \
         the page to edit the notebook as it is now",
    )
}

// The starting values of a form.

/// The values a form for `key` starts with: what the record's own file
/// sets, as text. Defaults and, in a translation, the primary language's
/// values are not included.
///
/// For a notebook record, the fields are those `metadata.motabhai` sets,
/// and [`Changes::cells`] lists every cell of the notebook in order, each
/// with its kind, its source and its index in the file as `from`, with
/// [`Changes::cells_rev`] the notebook's [`cells_revision`]. The
/// outputs and states of those cells (out of date, never run) are read from
/// the record's body, a [`Value::Notebook`], by the same index.
pub fn draft(db: &Database, key: &str) -> Result<Changes, Rejected> {
    let record = find(db, key)?;
    let model = model_of(db, record)?;
    if record.format() == Format::Notebook {
        return draft_notebook(db, record, model);
    }
    let text = own_text(db, record);
    let file = SourceFile::new(record_file(db, record), text);
    let doc = record::split(&file).map_err(|e| from_error(&e))?;
    let table: toml::Table = toml::from_str(doc.front_matter).map_err(|e| {
        vec![EditProblem::new(
            "",
            "motabhai::content::invalid_toml",
            e.to_string(),
        )]
    })?;
    let mut changes = Changes::default();
    for name in EDITABLE_SYSTEM_FIELDS {
        if let Some(raw) = table.get(name) {
            changes
                .fields
                .insert(name.to_owned(), Input::Values(form_text(raw)));
        }
    }
    for field in &model.fields {
        if field.body {
            let body = doc.body.trim();
            if !body.is_empty() {
                changes
                    .fields
                    .insert(field.name.clone(), Input::Values(vec![body.to_owned()]));
            }
            continue;
        }
        let Some(raw) = table.get(&field.name) else {
            continue;
        };
        let input = if field.ty == FieldType::Flow {
            Input::Blocks(draft_blocks(raw))
        } else {
            Input::Values(form_text(raw))
        };
        changes.fields.insert(field.name.clone(), input);
    }
    Ok(changes)
}

fn draft_notebook(db: &Database, record: &Record, model: &Model) -> Result<Changes, Rejected> {
    let (notebook, _) = own_notebook(db, record)?;
    let metadata = notebook.motabhai_metadata();
    let raw = |name: &str| {
        metadata
            .and_then(|m| m.get(name))
            .and_then(record::json_to_toml)
    };
    let mut changes = Changes::default();
    for name in EDITABLE_SYSTEM_FIELDS {
        if let Some(raw) = raw(name) {
            changes
                .fields
                .insert(name.to_owned(), Input::Values(form_text(&raw)));
        }
    }
    for field in model.fields.iter().filter(|f| !f.body) {
        let Some(raw) = raw(&field.name) else {
            continue;
        };
        let input = if field.ty == FieldType::Flow {
            Input::Blocks(draft_blocks(&raw))
        } else {
            Input::Values(form_text(&raw))
        };
        changes.fields.insert(field.name.clone(), input);
    }
    changes.cells_rev = cells_revision(db, record);
    changes.cells = Some(
        notebook
            .cells()
            .enumerate()
            .map(|(index, cell)| CellInput {
                kind: cell.kind().as_str().to_owned(),
                source: cell.source(),
                from: Some(index),
                ..CellInput::default()
            })
            .collect(),
    );
    Ok(changes)
}

fn draft_blocks(raw: &toml::Value) -> Vec<BlockInput> {
    let Some(items) = raw.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| {
            let table = item.as_table()?;
            let kind = table.get("_block")?.as_str()?.to_owned();
            let fields = table
                .iter()
                .filter(|(k, _)| *k != "_block")
                .map(|(k, v)| (k.clone(), form_text(v)))
                .collect();
            Some(BlockInput {
                kind,
                source: Some(i),
                fields,
            })
        })
        .collect()
}

/// A TOML value as the text a form shows for it.
fn form_text(raw: &toml::Value) -> Vec<String> {
    match raw {
        toml::Value::String(s) => vec![s.clone()],
        toml::Value::Integer(i) => vec![i.to_string()],
        toml::Value::Float(f) => vec![f.to_string()],
        toml::Value::Boolean(b) => vec![b.to_string()],
        toml::Value::Datetime(dt) => vec![dt.to_string()],
        toml::Value::Array(items) => items
            .iter()
            .flat_map(|item| match item {
                toml::Value::String(s) => vec![s.clone()],
                toml::Value::Array(_) | toml::Value::Table(_) => Vec::new(),
                other => form_text(other),
            })
            .collect(),
        toml::Value::Table(_) => Vec::new(),
    }
}

// Saving.

/// A save that has been worked out and checked, but not written: what
/// [`save`] would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    /// The content file the save writes: the record's `index.md` or
    /// `index.ipynb`, or its `index.<lang>.md` or `index.<lang>.ipynb`,
    /// which may not exist yet.
    pub path: PathBuf,
    /// The whole text of that file after the save.
    pub text: String,
    /// Whether that differs from what the file holds now. A save that
    /// changes nothing writes nothing.
    pub changed: bool,
}

/// Works out what saving `changes` to the record `key` would write, with
/// every check a save makes, and writes nothing.
///
/// For a notebook record, `text` is the whole notebook as it would be
/// written. It is unchanged when the notebook after the changes is the
/// same JSON as the file's, whatever the file's style. Out-of-date records
/// that no longer apply are removed only along with another change. Cells
/// whose [`Changes::cells_rev`] is not the notebook's revision now are
/// refused with [`notebook_changed`].
pub fn prepare(db: &Database, key: &str, changes: &Changes) -> Result<Pending, Rejected> {
    let record = find(db, key)?;
    let model = model_of(db, record)?;
    let primary = is_primary(db, record);
    let path = record_file(db, record);
    let shown = |name: &str| record.get(name).map(std::borrow::Cow::into_owned);
    let (new, differs) = match record.format() {
        Format::Markdown => {
            let old = own_text(db, record);
            let new = apply(&old, model, db.models(), changes, primary, &shown)?;
            let differs = new != old;
            (new, differs)
        }
        Format::Notebook => {
            if changes.cells.is_some()
                && let Some(posted) = &changes.cells_rev
                && Some(posted) != cells_revision(db, record).as_ref()
            {
                return Err(vec![notebook_changed()]);
            }
            let (mut notebook, file) = own_notebook(db, record)?;
            let before = notebook.clone();
            apply_notebook(&mut notebook, model, db.models(), changes, primary, &shown)?;
            // A leftover out-of-date record is tidied only by a save that
            // writes anyway: on its own it is no reason to write.
            if notebook != before {
                notebook.clear_leftover_stale();
            }
            match file {
                Some(file) if notebook == before => (file, false),
                _ => (notebook.to_string(), notebook != before),
            }
        }
    };
    if !differs {
        return Ok(Pending {
            path,
            text: new,
            changed: false,
        });
    }
    let parent_model = db.parent(record).and_then(|p| db.model(p.model()));
    let kind = if primary {
        Kind::Primary
    } else {
        Kind::Alternative(record.model())
    };
    validate(
        &path,
        &new,
        db.models(),
        parent_model,
        record.is_root(),
        record.id(),
        kind,
    )?;
    Ok(Pending {
        path,
        text: new,
        changed: true,
    })
}

/// Writes `changes` to the record `key`'s file, if the result is valid.
pub fn save(db: &Database, key: &str, changes: &Changes) -> Result<(), Rejected> {
    let pending = prepare(db, key, changes)?;
    if !pending.changed {
        return Ok(());
    }
    std::fs::write(&pending.path, pending.text)
        .map_err(|e| vec![EditProblem::io(&pending.path, &e)])
}

/// Parses `text` as the content file at `path` would be, turning every
/// error into a problem.
fn validate(
    path: &Path,
    text: &str,
    models: &Models,
    parent: Option<&Model>,
    is_root: bool,
    id: &str,
    kind: Kind<'_>,
) -> Result<(), Rejected> {
    let file = SourceFile::new(path, text.to_owned());
    let mut errors = Vec::new();
    let info = ParentInfo {
        model: parent,
        is_root,
    };
    let parsed = record::parse(&file, models, info, kind, &mut errors);
    // The parent's `slug_format` must still make a slug.
    if let Some(parsed) = parsed
        && parsed.slug.is_none()
        && let Some(format) = parent.and_then(|m| m.children.slug_format.as_ref())
    {
        let get = |name: &str| match name {
            "_id" => Some(Value::String(id.to_owned())),
            _ => parsed.fields.get(name).cloned(),
        };
        if let Err(problem) = format.apply(&get) {
            return Err(vec![EditProblem::new(
                "",
                "motabhai::content::invalid_slug_format",
                format!(
                    "cannot make this record's slug from {:?}: {problem}",
                    format.text
                ),
            )]);
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.iter().flat_map(from_error).collect())
    }
}

fn from_error(error: &Error) -> Rejected {
    match error {
        Error::Multiple { errors } => errors.iter().flat_map(from_error).collect(),
        Error::Source(d) => vec![EditProblem::new("", d.code_str(), d.to_string())],
        other => {
            let code = miette::Diagnostic::code(other).map_or_default(|c| c.to_string());
            vec![EditProblem::new("", &code, other.to_string())]
        }
    }
}

/// The new text of a content file after `changes`. `complete` is false for
/// a translation, whose required fields may be left out. `shown` gives the
/// value the record shows for a field now, defaults and fallbacks included.
fn apply(
    text: &str,
    model: &Model,
    models: &Models,
    changes: &Changes,
    complete: bool,
    shown: &dyn Fn(&str) -> Option<Value>,
) -> Result<String, Rejected> {
    let file = SourceFile::new("", text.to_owned());
    let doc = record::split(&file).map_err(|e| from_error(&e))?;
    let mut front: DocumentMut = doc
        .front_matter
        .parse()
        .map_err(|e: toml_edit::TomlError| {
            vec![EditProblem::new(
                "",
                "motabhai::content::invalid_toml",
                e.to_string(),
            )]
        })?;
    let before: Vec<String> = front.iter().map(|(k, _)| k.to_owned()).collect();
    let mut problems = Vec::new();
    let mut flow_changed = false;

    for name in EDITABLE_SYSTEM_FIELDS {
        if let Some(Input::Values(values)) = changes.fields.get(name) {
            apply_system(front.as_table_mut(), name, values, &mut problems);
        }
    }
    let mut body = None;
    for field in &model.fields {
        let Some(input) = changes.fields.get(&field.name) else {
            continue;
        };
        match (field.body, field.ty, input) {
            (true, _, Input::Values(values)) => {
                let new = values.first().map_or_default(|v| clean_text(v));
                if complete && field.required && new.is_empty() {
                    problems.push(missing(&field.name, &field.name));
                }
                body = Some(new);
            }
            (false, FieldType::Flow, Input::Blocks(blocks)) => {
                flow_changed |=
                    apply_flow(front.as_table_mut(), field, blocks, models, &mut problems);
            }
            (false, FieldType::Flow, Input::Values(_)) | (_, _, Input::Blocks(_)) => {}
            (false, _, Input::Values(values)) => {
                let current = shown(&field.name);
                let set = apply_value(
                    front.as_table_mut(),
                    field,
                    values,
                    current.as_ref(),
                    &field.name,
                    &mut problems,
                );
                if complete && field.required && !set {
                    problems.push(missing(&field.name, &field.name));
                }
            }
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }

    let order: Vec<&str> = model
        .fields
        .iter()
        .map(|f| f.name.as_str())
        .collect::<Vec<_>>();
    sort_new_keys(front.as_table_mut(), &before, &order);
    if flow_changed {
        renumber_tables(front.as_table_mut());
    }

    Ok(assemble(text, &doc, &front.to_string(), body))
}

/// The content file `text`, split as `doc`, with the front matter `front`
/// and, if given, the new body.
fn assemble(
    text: &str,
    doc: &record::Document<'_>,
    front_text: &str,
    body: Option<String>,
) -> String {
    let had_front = doc.body_offset != doc.front_offset;
    let front_same = front_text == doc.front_matter;
    let body_same = body
        .as_ref()
        .is_none_or(|new| new.as_str() == doc.body.trim());
    if front_same && body_same {
        return text.to_owned();
    }
    let needs_front = had_front || !front_text.trim().is_empty();
    let mut out = String::new();
    if needs_front {
        if had_front {
            out.push_str(&text[..doc.front_offset]);
        } else {
            out.push_str(&text[..doc.front_offset]);
            out.push_str("+++\n");
        }
        out.push_str(front_text);
        if !front_text.is_empty() && !front_text.ends_with('\n') {
            out.push('\n');
        }
        if had_front {
            out.push_str(&text[doc.front_offset + doc.front_matter.len()..doc.body_offset]);
        } else {
            out.push_str("+++\n");
        }
    }
    match body {
        Some(new) if !body_same => {
            if !new.is_empty() {
                if needs_front {
                    out.push('\n');
                }
                out.push_str(&new);
                out.push('\n');
            }
        }
        _ => out.push_str(doc.body),
    }
    out
}

/// Applies `changes` to a notebook record's notebook: its cells, then its
/// fields in `metadata.motabhai`. Arguments are as for [`apply`].
fn apply_notebook(
    notebook: &mut Notebook,
    model: &Model,
    models: &Models,
    changes: &Changes,
    complete: bool,
    shown: &dyn Fn(&str) -> Option<Value>,
) -> Result<(), Rejected> {
    let mut problems = Vec::new();
    if let Some(cells) = &changes.cells {
        apply_cells(notebook, cells, &mut problems);
    }
    if let Err(found) = apply_metadata(notebook, model, models, changes, complete, shown) {
        problems.extend(found);
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(())
}

/// Rebuilds the cells of `notebook` from `inputs`: each input's cell of the
/// file, or a new one, with its kind switched and its source set where they
/// differ. Code with outputs whose source changes is marked out of date.
fn apply_cells(notebook: &mut Notebook, inputs: &[CellInput], problems: &mut Vec<EditProblem>) {
    let original = notebook.clone();
    let mut plan = Vec::new();
    let mut kinds = Vec::new();
    check_posted_outputs(inputs, problems);
    for (index, input) in inputs.iter().enumerate() {
        let Some(kind) = CellKind::from_name(input.kind.trim()) else {
            problems.push(EditProblem::new(
                format!("_cells.{index}.kind"),
                "motabhai::admin::invalid_cell",
                format!(
                    "{:?} is not a kind of cell: use markdown, code or raw",
                    input.kind
                ),
            ));
            continue;
        };
        kinds.push(kind);
        match input.from {
            None => plan.push(CellPlan::New(kind)),
            Some(from) if from < original.cell_count() => plan.push(CellPlan::Existing(from)),
            Some(from) => problems.push(EditProblem::new(
                format!("_cells.{index}._source"),
                "motabhai::admin::invalid_cell",
                format!(
                    "the notebook has no cell {from} (it has {}); it may have changed since the page was opened",
                    original.cell_count()
                ),
            )),
        }
    }
    if !problems.is_empty() {
        return;
    }
    notebook.rebuild_cells(plan);
    for (index, (input, kind)) in inputs.iter().zip(kinds).enumerate() {
        let before = input.from.and_then(|from| original.cell(from));
        let was = before.map_or(kind, |cell| cell.kind());
        if kind != was {
            notebook.set_kind(index, kind);
        }
        // A browser sends every line break as `\r\n` (or `\n`), so the
        // file's are compared the same way, lone `\r` included.
        let source = input.source.replace("\r\n", "\n");
        let old = before.map_or_default(|cell| cell.source());
        if !same_lines(&source, &old) {
            notebook.set_source(index, &source);
            let had_outputs = before.is_some_and(|cell| cell.outputs().len() > 0);
            if kind == CellKind::Code && was == CellKind::Code && had_outputs {
                notebook.mark_stale(index);
            }
        }
        // Outputs posted with the cell are the result of running it, so
        // the cell is not out of date, unless the page says they were made
        // from other source than the one saved: it was edited after its run.
        if let Some(outputs) = &input.outputs {
            notebook.set_outputs(index, outputs.clone(), input.execution_count);
            if input
                .ran_source
                .as_deref()
                .is_some_and(|ran| !same_lines(&source, ran))
            {
                notebook.mark_stale(index);
            }
        }
    }
}

/// Checks the outputs the cells were posted with: readable, for a code
/// cell, well formed and within [`notebook::MAX_OUTPUTS_BYTES`] in all.
fn check_posted_outputs(inputs: &[CellInput], problems: &mut Vec<EditProblem>) {
    let invalid = |index: usize, message: String| {
        EditProblem::new(
            format!("_cells.{index}.outputs"),
            "motabhai::admin::invalid_outputs",
            message,
        )
    };
    let mut total = 0usize;
    for (index, input) in inputs.iter().enumerate() {
        if let Some(why) = &input.outputs_error {
            problems.push(invalid(index, why.clone()));
            continue;
        }
        let Some(outputs) = &input.outputs else {
            continue;
        };
        if input.kind.trim() != "code" {
            problems.push(invalid(
                index,
                "only a code cell has outputs; this cell is not code".to_owned(),
            ));
            continue;
        }
        if let Err(why) = notebook::check_outputs(outputs) {
            problems.push(invalid(index, format!("the outputs are not valid: {why}")));
            continue;
        }
        total += outputs.iter().map(|o| o.to_string().len()).sum::<usize>();
        if total > notebook::MAX_OUTPUTS_BYTES {
            problems.push(invalid(
                index,
                format!(
                    "the outputs of this notebook are larger than {} MB; clear some outputs and run fewer cells before saving",
                    notebook::MAX_OUTPUTS_BYTES / (1024 * 1024)
                ),
            ));
            break;
        }
    }
}

/// Whether two sources are the same text once every line break (`\r\n`,
/// `\r` or `\n`) is `\n`.
fn same_lines(a: &str, b: &str) -> bool {
    let normal = |text: &str| text.replace("\r\n", "\n").replace('\r', "\n");
    normal(a) == normal(b)
}

/// Applies the field inputs of `changes` to `metadata.motabhai`, with the
/// rules of front matter: the metadata is read as front matter would hold
/// it, changed by [`apply`], and written back. Keys keep their order and,
/// when their value means the same, their JSON; new keys go after them, and
/// keys of no field are left alone.
fn apply_metadata(
    notebook: &mut Notebook,
    model: &Model,
    models: &Models,
    changes: &Changes,
    complete: bool,
    shown: &dyn Fn(&str) -> Option<Value>,
) -> Result<(), Rejected> {
    let old = notebook.motabhai_metadata().cloned().unwrap_or_default();
    let as_toml = |key: &str, value: &serde_json::Value| {
        let raw = record::json_to_toml(value)?;
        Some(match model.field(key) {
            Some(field) => record::json_dates(field, &raw).into_owned(),
            None => raw,
        })
    };
    let table: toml::Table = old
        .iter()
        .filter_map(|(key, value)| Some((key.clone(), as_toml(key, value)?)))
        .collect();
    let invalid = |message: String| {
        vec![EditProblem::new(
            "",
            "motabhai::content::invalid_notebook",
            message,
        )]
    };
    let front = toml::to_string(&table)
        .map_err(|e| invalid(format!("cannot read `metadata.motabhai`: {e}")))?;
    let mut fields = changes.clone();
    fields.cells = None;
    for field in model.fields.iter().filter(|f| f.body) {
        fields.fields.remove(&field.name);
    }
    let text = apply(
        &format!("+++\n{front}+++\n"),
        model,
        models,
        &fields,
        complete,
        shown,
    )?;
    let file = SourceFile::new("", text);
    let doc = record::split(&file).map_err(|e| from_error(&e))?;
    let new: toml::Table = toml::from_str(doc.front_matter)
        .map_err(|e| invalid(format!("cannot write `metadata.motabhai`: {e}")))?;

    let mut out = serde_json::Map::new();
    for (key, value) in &old {
        let value = match (as_toml(key, value), new.get(key)) {
            // A value front matter cannot hold, such as `null`.
            (None, None) => value.clone(),
            (Some(before), Some(after)) if before == *after => value.clone(),
            (_, Some(after)) => toml_to_json(after),
            (Some(_), None) => continue,
        };
        out.insert(key.clone(), value);
    }
    for (key, value) in &new {
        if !old.contains_key(key) {
            out.insert(key.clone(), toml_to_json(value));
        }
    }
    if out != old {
        notebook.set_motabhai_metadata(out);
    }
    Ok(())
}

/// A front matter value as the JSON `metadata.motabhai` holds: dates and
/// date-times as strings.
fn toml_to_json(value: &toml::Value) -> serde_json::Value {
    use serde_json::Value as Json;
    match value {
        toml::Value::String(s) => Json::String(s.clone()),
        toml::Value::Integer(i) => Json::from(*i),
        toml::Value::Float(f) => serde_json::Number::from_f64(*f).map_or(Json::Null, Json::Number),
        toml::Value::Boolean(b) => Json::Bool(*b),
        toml::Value::Datetime(dt) => Json::String(dt.to_string()),
        toml::Value::Array(items) => Json::Array(items.iter().map(toml_to_json).collect()),
        toml::Value::Table(table) => Json::Object(
            table
                .iter()
                .map(|(k, v)| (k.clone(), toml_to_json(v)))
                .collect(),
        ),
    }
}

fn missing(field: &str, name: &str) -> EditProblem {
    EditProblem::new(
        field,
        "motabhai::content::missing_field",
        format!("required field `{name}` is missing"),
    )
}

/// Text as a browser sends it, with `\n` line breaks and without trailing
/// whitespace or leading blank lines.
fn clean_text(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.trim_end();
    let first_line = text
        .char_indices()
        .take_while(|(_, c)| c.is_whitespace())
        .filter(|(_, c)| *c == '\n')
        .last()
        .map_or(0, |(i, _)| i + 1);
    text[first_line..].to_owned()
}

fn apply_system(table: &mut Table, name: &str, values: &[String], problems: &mut Vec<EditProblem>) {
    let text = values.first().map_or_default(|v| clean_text(v));
    let text = text.trim();
    let new: Option<toml_edit::Value> = match name {
        "_hidden" | "_discoverable" => match text {
            "" => None,
            "true" => Some(true.into()),
            "false" => Some(false.into()),
            _ => {
                problems.push(EditProblem::new(
                    name,
                    "motabhai::field::wrong_type",
                    format!("`{name}` must be `true` or `false`"),
                ));
                return;
            }
        },
        "_redirect_from" => {
            let urls: Vec<String> = values
                .iter()
                .flat_map(|v| {
                    v.lines()
                        .map(str::trim)
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                })
                .filter(|v| !v.is_empty())
                .collect();
            (!urls.is_empty()).then(|| toml_edit::Value::Array(urls.into_iter().collect()))
        }
        "_slug" => {
            if !text.is_empty()
                && let Err(problem) = check_slug(text)
            {
                problems.push(EditProblem::new(
                    name,
                    "motabhai::content::invalid_slug",
                    format!("{text:?} is not a valid slug: {problem}"),
                ));
                return;
            }
            (!text.is_empty()).then(|| text.into())
        }
        _ => (!text.is_empty()).then(|| text.into()),
    };
    set_item(table, name, new, |old, new| plain(old) == plain(new));
}

/// Sets or removes `name`, keeping the old value (and its formatting) when
/// `same` says the new one means the same, and the old value's comments and
/// spacing otherwise.
fn set_item(
    table: &mut Table,
    name: &str,
    new: Option<toml_edit::Value>,
    same: impl Fn(&toml_edit::Value, &toml_edit::Value) -> bool,
) {
    match (table.get_mut(name), new) {
        (Some(item), Some(mut new)) => {
            if let Some(old) = item.as_value_mut() {
                if same(old, &new) {
                    return;
                }
                *new.decor_mut() = old.decor().clone();
                *old = new;
            } else {
                *item = Item::Value(new);
            }
        }
        (Some(_), None) => {
            table.remove(name);
        }
        (None, Some(new)) => {
            table.insert(name, Item::Value(new));
        }
        (None, None) => {}
    }
}

/// A `toml_edit` value as a plain TOML value, for comparing what two values
/// mean.
fn plain(value: &toml_edit::Value) -> Option<toml::Value> {
    let mut bare = value.clone();
    bare.decor_mut().clear();
    let mut table: toml::Table = toml::from_str(&format!("v = {bare}")).ok()?;
    table.remove("v")
}

/// Applies a form value to a non-flow field. Returns whether the field is
/// set afterwards.
fn apply_value(
    table: &mut Table,
    field: &Field,
    values: &[String],
    current: Option<&Value>,
    label: &str,
    problems: &mut Vec<EditProblem>,
) -> bool {
    let new = match to_toml(field, values) {
        Ok(new) => new,
        Err((code, message)) => {
            problems.push(EditProblem::new(label, code, message));
            return table.contains_key(&field.name);
        }
    };
    let parsed = match new.as_ref().map(|v| parse(field, v)) {
        None => None,
        Some(Ok(value)) => Some(value),
        Some(Err(problem)) => {
            problems.push(problem.relabel(label));
            return table.contains_key(&field.name);
        }
    };
    // An absent boolean is false.
    let unset = (field.ty == FieldType::Boolean).then_some(Value::Boolean(false));
    if !table.contains_key(&field.name)
        && let (Some(parsed), Some(current)) = (&parsed, current.or(unset.as_ref()))
        && parsed == current
    {
        return true;
    }
    let set = new.is_some();
    set_item(table, &field.name, new, |old, new| {
        let old = plain(old).and_then(|raw| field.parse_value(&raw).ok());
        let new = plain(new).and_then(|raw| field.parse_value(&raw).ok());
        old.is_some() && old == new
    });
    set
}

impl EditProblem {
    fn relabel(mut self, label: &str) -> Self {
        label.clone_into(&mut self.field);
        self
    }
}

fn parse(field: &Field, value: &toml_edit::Value) -> Result<Value, EditProblem> {
    let raw = plain(value).ok_or_else(|| {
        EditProblem::new(
            &field.name,
            "motabhai::field::wrong_type",
            format!("`{}` has a value that is not valid TOML", field.name),
        )
    })?;
    field
        .parse_value(&raw)
        .map_err(|p| EditProblem::new(&field.name, p.code, format!("{}: {}", p.message, p.label)))
}

/// A form value as the TOML value written for `field`; `None` when it is
/// empty. Errors are a code and a message.
fn to_toml(
    field: &Field,
    values: &[String],
) -> Result<Option<toml_edit::Value>, (&'static str, String)> {
    let first = values.first().map_or_default(|v| clean_text(v));
    let wrong = |expected: &str| {
        (
            "motabhai::field::wrong_type",
            format!("`{}` must be {expected}", field.name),
        )
    };
    let value: toml_edit::Value = match field.ty {
        FieldType::String | FieldType::Url | FieldType::Select => {
            let text = first.trim();
            if text.is_empty() {
                return Ok(None);
            }
            text.into()
        }
        FieldType::Text | FieldType::Markdown | FieldType::Html => {
            if first.is_empty() {
                return Ok(None);
            }
            first.into()
        }
        FieldType::Integer => {
            let text = first.trim();
            if text.is_empty() {
                return Ok(None);
            }
            text.parse::<i64>()
                .map_err(|_| wrong("a whole number"))?
                .into()
        }
        FieldType::Float => {
            let text = first.trim();
            if text.is_empty() {
                return Ok(None);
            }
            let f = text
                .parse::<f64>()
                .ok()
                .filter(|f| f.is_finite())
                .ok_or_else(|| wrong("a number"))?;
            f.into()
        }
        FieldType::Boolean => values.iter().any(|v| v.trim() == "true").into(),
        FieldType::Date | FieldType::DateTime => {
            let text = first.trim();
            if text.is_empty() {
                return Ok(None);
            }
            let expected = if field.ty == FieldType::Date {
                "a date such as 2026-11-29"
            } else {
                "a date-time such as 2026-11-29T09:30:00"
            };
            text.parse::<toml_edit::Datetime>()
                .map_err(|_| wrong(expected))?
                .into()
        }
        FieldType::Checkboxes => {
            let items: Vec<&str> = values
                .iter()
                .map(|v| v.trim())
                .filter(|v| !v.is_empty())
                .collect();
            if items.is_empty() {
                return Ok(None);
            }
            toml_edit::Value::Array(items.into_iter().collect())
        }
        FieldType::Strings => {
            let items: Vec<String> = values
                .iter()
                .flat_map(|v| {
                    clean_text(v)
                        .lines()
                        .map(str::trim)
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                })
                .filter(|v| !v.is_empty())
                .collect();
            if items.is_empty() {
                return Ok(None);
            }
            toml_edit::Value::Array(items.into_iter().collect())
        }
        FieldType::Flow => return Ok(None),
    };
    Ok(Some(value))
}

/// Applies the blocks of a flow field. Returns whether the field changed.
fn apply_flow(
    root: &mut Table,
    field: &Field,
    blocks: &[BlockInput],
    models: &Models,
    problems: &mut Vec<EditProblem>,
) -> bool {
    let name = field.name.as_str();
    let (originals, inline): (Vec<Table>, bool) = match root.get(name) {
        Some(Item::ArrayOfTables(tables)) => (tables.iter().cloned().collect(), false),
        Some(Item::Value(toml_edit::Value::Array(items))) => (
            items
                .iter()
                .map(|v| {
                    v.as_inline_table()
                        .map_or_default(|t| t.clone().into_table())
                })
                .collect(),
            true,
        ),
        _ => (Vec::new(), false),
    };
    let mut tables = Vec::new();
    let mut unchanged = blocks.len() == originals.len();
    for (i, block) in blocks.iter().enumerate() {
        let prefix = format!("{name}.{i}");
        let Some(model) = models.block(&block.kind) else {
            problems.push(EditProblem::new(
                format!("{prefix}._block"),
                "motabhai::content::unknown_block",
                format!("there is no flow block model {:?}", block.kind),
            ));
            continue;
        };
        if !field.blocks.is_empty() && !field.blocks.contains(&block.kind) {
            problems.push(EditProblem::new(
                format!("{prefix}._block"),
                "motabhai::content::block_not_allowed",
                format!("`{name}` does not allow `{}` blocks", block.kind),
            ));
            continue;
        }
        let original = block
            .source
            .and_then(|s| originals.get(s))
            .filter(|t| t.get("_block").and_then(Item::as_str) == Some(block.kind.as_str()));
        let mut table = original.cloned().unwrap_or_else(|| {
            let mut table = Table::new();
            table.insert("_block", toml_edit::value(block.kind.as_str()));
            table
        });
        let before: Vec<String> = table.iter().map(|(k, _)| k.to_owned()).collect();
        for f in &model.fields {
            let label = format!("{prefix}.{}", f.name);
            let set = match block.fields.get(&f.name) {
                Some(values) => {
                    apply_value(&mut table, f, values, f.default.as_ref(), &label, problems)
                }
                None => table.contains_key(&f.name),
            };
            if f.required && !set && f.default.is_none() {
                problems.push(missing(&label, &f.name));
            }
        }
        let mut order = vec!["_block"];
        order.extend(model.fields.iter().map(|f| f.name.as_str()));
        sort_new_keys(&mut table, &before, &order);
        let same_place = block.source == Some(i);
        unchanged &= same_place && original.is_some_and(|o| o.to_string() == table.to_string());
        tables.push(table);
    }
    if unchanged {
        return false;
    }
    if tables.is_empty() {
        root.remove(name);
    } else if inline {
        let items: toml_edit::Array = tables
            .into_iter()
            .map(|t| toml_edit::Value::InlineTable(t.into_inline_table()))
            .collect();
        set_item(root, name, Some(toml_edit::Value::Array(items)), |_, _| {
            false
        });
    } else {
        let mut array = ArrayOfTables::new();
        for table in tables {
            array.push(table);
        }
        root.insert(name, Item::ArrayOfTables(array));
    }
    true
}

/// Moves keys that `before` did not have to after the keys that come
/// before them in `order`, keeping the existing keys where they are.
fn sort_new_keys(table: &mut Table, before: &[String], order: &[&str]) {
    let rank_in_order = |key: &str| -> isize {
        if key.starts_with('_') && !order.contains(&key) {
            return -1;
        }
        order
            .iter()
            .position(|k| *k == key)
            .and_then(|p| isize::try_from(p).ok())
            .unwrap_or(isize::MAX)
    };
    let existing: Vec<(isize, usize)> = before
        .iter()
        .enumerate()
        .map(|(i, k)| (rank_in_order(k), i))
        .collect();
    let rank = |key: &str| -> (usize, isize) {
        if let Some(i) = before.iter().position(|k| k == key) {
            return (2 * i + 1, 0);
        }
        let own = rank_in_order(key);
        let after = existing
            .iter()
            .filter(|(r, _)| *r < own)
            .map(|(_, i)| 2 * i + 2)
            .max()
            .unwrap_or(0);
        (after, own)
    };
    if table.iter().all(|(k, _)| before.iter().any(|b| b == k)) {
        return;
    }
    table.sort_values_by(|a, _, b, _| rank(a.get()).cmp(&rank(b.get())));
}

/// Gives the tables of the front matter positions in the order they are
/// listed, so reordered blocks are written in their new order.
fn renumber_tables(root: &mut Table) {
    let mut position = 1;
    for (_, item) in root.iter_mut() {
        match item {
            Item::Table(table) => {
                table.set_position(Some(position));
                position += 1;
            }
            Item::ArrayOfTables(tables) => {
                for table in tables.iter_mut() {
                    table.set_position(Some(position));
                    position += 1;
                }
            }
            _ => {}
        }
    }
}

// Creating, moving and deleting records.

/// The models a new child of `parent` may use, and the one it uses unless
/// it says otherwise.
#[must_use]
pub fn child_models<'db>(
    db: &'db Database,
    parent: &Record,
) -> (Vec<&'db Model>, Option<&'db str>) {
    let parent_model = db.model(parent.model());
    let inferred = parent_model
        .and_then(|m| m.children.model.as_deref())
        .unwrap_or(DEFAULT_MODEL);
    let allowed = parent_model.and_then(|m| m.children.allowed_models.as_ref());
    let models: Vec<&Model> = db
        .models()
        .iter()
        .filter(|m| allowed.is_none_or(|a| a.contains(&m.id)))
        .collect();
    let default = db
        .model(inferred)
        .filter(|m| models.iter().any(|x| x.id == m.id))
        .map(|m| m.id.as_str())
        .or_else(|| models.first().map(|m| m.id.as_str()));
    (models, default)
}

/// A record that may have children, as a place to create a record.
#[derive(Debug, Clone, Copy)]
pub struct CreationTarget<'db> {
    pub parent: &'db Record,
    /// The model a new child uses unless it says otherwise.
    pub model: Option<&'db Model>,
    /// Whether the parent's model names that model as its children's.
    pub named: bool,
}

/// Every record of the primary language that may have children, in the
/// order of the records.
#[must_use]
pub fn creation_targets(db: &Database) -> Vec<CreationTarget<'_>> {
    let primary = &db.config().primary().code;
    db.records()
        .filter(|r| r.alt() == primary)
        .filter_map(|parent| {
            let parent_model = db.model(parent.model());
            if parent_model.is_some_and(|m| !m.children.enabled) {
                return None;
            }
            let (_, default) = child_models(db, parent);
            let named = parent_model.and_then(|m| m.children.model.as_deref());
            Some(CreationTarget {
                parent,
                model: default.and_then(|id| db.model(id)),
                named: named.is_some() && named == default,
            })
        })
        .collect()
}

/// The model a record at `parent` uses when its file does not set
/// `_model`.
fn inferred_model<'db>(db: &'db Database, parent: &Record) -> &'db str {
    db.model(parent.model())
        .and_then(|m| m.children.model.as_deref())
        .unwrap_or(DEFAULT_MODEL)
}

fn check_id(id: &str) -> Result<(), EditProblem> {
    let problem = if id.is_empty() {
        Some("give the record an ID, or a title to make one from".to_owned())
    } else if id.contains('/') {
        Some(format!("{id:?} cannot contain `/`"))
    } else if id.starts_with('.') {
        Some(format!("{id:?} cannot start with `.`"))
    } else {
        check_slug(id)
            .err()
            .map(|p| format!("{id:?} is not a valid ID: {p}"))
    };
    match problem {
        Some(message) => Err(EditProblem::new(
            "_id",
            "motabhai::admin::invalid_id",
            message,
        )),
        None => Ok(()),
    }
}

fn exists(field: &str, path: &Path) -> EditProblem {
    EditProblem::new(
        field,
        "motabhai::admin::exists",
        format!("{} already exists", path.display()),
    )
}

fn primary_only<'db>(db: &'db Database, key: &str, what: &str) -> Result<&'db Record, Rejected> {
    let record = find(db, key)?;
    if is_primary(db, record) {
        Ok(record)
    } else {
        Err(vec![EditProblem::new(
            "",
            "motabhai::admin::translation",
            format!("{what} the record in the primary language instead"),
        )])
    }
}

/// Joins a content path and a child ID.
fn child_path(parent: &str, id: &str) -> String {
    if parent == "/" {
        format!("/{id}")
    } else {
        format!("{parent}/{id}")
    }
}

/// How a new record starts, beyond its fields: what [`create`] takes from
/// the "New page" form's Format control and upload.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Creation {
    /// The format to write the record in. `None` is the format of an
    /// [`upload`](Self::upload) (a notebook) if there is one, else the first
    /// of the model's `formats`. A format the model does not allow is
    /// refused.
    pub format: Option<Format>,
    /// A notebook to start from, for the notebook format.
    pub upload: Option<Upload>,
    /// The day to record as the page's `_created`: today, for a page made
    /// now. `None` records none. An uploaded notebook that already has a
    /// `_created` keeps its own.
    pub created: Option<jiff::civil::Date>,
}

/// An uploaded file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    /// The file's name, as the browser sent it; problems name it.
    pub name: String,
    /// The file's bytes.
    pub bytes: Vec<u8>,
}

/// Creates the record `id` under `parent` with `model` and the fields in
/// `changes`, in the format `creation` gives. An empty `id` is made from
/// the `title` field. Returns the new record's key.
///
/// A Markdown record is an `index.md` with the fields in its front matter.
/// A notebook record is an `index.ipynb` with the fields in
/// `metadata.motabhai`: a blank notebook for the site's `[notebook]` kernel
/// with one empty Markdown cell, or the uploaded notebook with its cells,
/// outputs and metadata kept and the fields that `changes` gives a value
/// replacing those of the same name in its `metadata.motabhai`. An upload
/// that is not a version 4 notebook is refused, as a problem on `_upload`
/// naming the file; a format the model does not allow is refused as a
/// problem on `_format`. Nothing is written when an edit is refused.
pub fn create(
    db: &Database,
    parent: &str,
    id: &str,
    model: &str,
    changes: &Changes,
    creation: &Creation,
) -> Result<String, Rejected> {
    let parent = primary_only(db, parent, "add children to")?;
    let Some(model_def) = db.model(model) else {
        return Err(vec![EditProblem::new(
            "_model",
            "motabhai::content::unknown_model",
            format!("there is no model {model:?}"),
        )]);
    };
    let format = creation
        .format
        .or(creation.upload.as_ref().map(|_| Format::Notebook))
        .or(model_def.formats.first().copied())
        .unwrap_or(Format::Markdown);
    check_format(model_def, format, creation)?;
    let id = match id.trim() {
        "" => crate::slugify(changes.text("title").unwrap_or_default()),
        id => id.to_owned(),
    };
    check_id(&id).map_err(|p| vec![p])?;
    let dir = record_dir(parent).join(&id);
    if dir.exists() {
        return Err(vec![exists("_id", &dir)]);
    }
    let explicit = model != inferred_model(db, parent);
    let defaults = |name: &str| model_def.field(name).and_then(|f| f.default.clone());
    let new = match format {
        Format::Markdown => {
            let model_line = if explicit {
                format!("_model = {}\n", toml_edit::Value::from(model))
            } else {
                String::new()
            };
            let created_line = creation
                .created
                .map_or_default(|date| format!("_created = {date}\n"));
            let start = format!("+++\n{model_line}{created_line}+++\n");
            apply(&start, model_def, db.models(), changes, true, &defaults)?
        }
        Format::Notebook => {
            new_notebook(db, model_def, explicit, changes, creation, &defaults)?.to_string()
        }
    };
    let path = dir.join(format.index_file());
    let parent_model = db.model(parent.model());
    validate(
        &path,
        &new,
        db.models(),
        parent_model,
        false,
        &id,
        Kind::Primary,
    )?;
    std::fs::create_dir_all(&dir).map_err(|e| vec![EditProblem::io(&dir, &e)])?;
    std::fs::write(&path, new).map_err(|e| vec![EditProblem::io(&path, &e)])?;
    Ok(child_path(parent.path(), &id))
}

/// Refuses a format the model does not allow, and an upload for a format
/// other than notebooks.
fn check_format(model: &Model, format: Format, creation: &Creation) -> Result<(), Rejected> {
    if !model.formats.contains(&format) {
        let allowed: Vec<&str> = model.formats.iter().map(|f| f.name()).collect();
        return Err(vec![EditProblem::new(
            "_format",
            "motabhai::content::format_not_allowed",
            format!(
                "the `{}` model does not allow {} records: its formats are {}",
                model.id,
                format.name(),
                allowed.join(", ")
            ),
        )]);
    }
    if let Some(upload) = &creation.upload
        && format != Format::Notebook
    {
        return Err(vec![EditProblem::new(
            "_upload",
            "motabhai::admin::upload_not_notebook",
            format!(
                "{:?} can only start a record in the notebook format",
                upload.name
            ),
        )]);
    }
    Ok(())
}

/// The notebook of a new notebook record: blank or uploaded, with `_model`
/// when `explicit` and the fields of `changes` in `metadata.motabhai`.
fn new_notebook(
    db: &Database,
    model: &Model,
    explicit: bool,
    changes: &Changes,
    creation: &Creation,
    defaults: &dyn Fn(&str) -> Option<Value>,
) -> Result<Notebook, Rejected> {
    let mut notebook = match &creation.upload {
        None => {
            let config = &db.config().notebook;
            Notebook::blank(&config.kernel, &config.language)
        }
        Some(upload) => {
            let refused = |code: &str, problem: String| {
                vec![EditProblem::new(
                    "_upload",
                    code,
                    format!(
                        "{} is not a notebook motabhai can use: {problem}",
                        upload.name
                    ),
                )]
            };
            let text = std::str::from_utf8(&upload.bytes).map_err(|_| {
                refused(
                    "motabhai::content::invalid_notebook",
                    "it is not UTF-8 text".to_owned(),
                )
            })?;
            Notebook::parse(text).map_err(|e| refused(e.code(), e.to_string()))?
        }
    };
    let mut fields = notebook.motabhai_metadata().cloned().unwrap_or_default();
    fields.shift_remove("_model");
    if explicit {
        fields.shift_insert(0, "_model".to_owned(), model.id.as_str().into());
    }
    if let Some(date) = creation.created
        && !fields.contains_key("_created")
    {
        fields.shift_insert(
            usize::from(explicit),
            "_created".to_owned(),
            date.to_string().into(),
        );
    }
    notebook.set_motabhai_metadata(fields);
    // An upload keeps the values of fields the form leaves empty.
    let mut changes = changes.clone();
    changes.cells = None;
    if creation.upload.is_some() {
        changes.fields.retain(|_, input| match input {
            Input::Values(values) => values.iter().any(|v| !v.trim().is_empty()),
            Input::Blocks(_) => true,
        });
    }
    apply_metadata(&mut notebook, model, db.models(), &changes, true, defaults)?;
    Ok(notebook)
}

/// Moves the record `key`, with its children, translations and
/// attachments, to be the child `id` of `parent`. Returns its new key.
pub fn move_record(db: &Database, key: &str, parent: &str, id: &str) -> Result<String, Rejected> {
    let record = primary_only(db, key, "move")?;
    let invalid = |message: &str| {
        vec![EditProblem::new(
            "parent",
            "motabhai::admin::invalid_move",
            message,
        )]
    };
    if record.is_root() {
        return Err(invalid("the root record cannot move"));
    }
    let target = primary_only(db, parent, "move records under")?;
    let inside = format!("{}/", record.path());
    if target.path() == record.path() || target.path().starts_with(&inside) {
        return Err(invalid("a record cannot move under itself"));
    }
    let id = id.trim();
    check_id(id).map_err(|p| vec![p])?;
    let new_key = child_path(target.path(), id);
    if new_key == record.path() {
        return Ok(new_key);
    }
    let target_model = db.model(target.model());
    if let Some(m) = target_model
        && !m.children.enabled
    {
        return Err(invalid(&format!(
            "records using the `{}` model cannot have children",
            m.id
        )));
    }
    if let Some(allowed) = target_model.and_then(|m| m.children.allowed_models.as_ref())
        && !allowed.iter().any(|a| a == record.model())
    {
        return Err(invalid(&format!(
            "the `{}` model does not allow children using `{}`",
            target.model(),
            record.model()
        )));
    }
    let from = record_dir(record);
    let to = record_dir(target).join(id);
    if to.exists() {
        return Err(vec![exists("_id", &to)]);
    }
    // A record that relied on its old parent for its model keeps it.
    if record.format() == Format::Notebook {
        keep_notebook_model(db, record, target)?;
        std::fs::rename(&from, &to).map_err(|e| vec![EditProblem::io(&from, &e)])?;
        return Ok(new_key);
    }
    let text = record.source().text();
    let explicit = toml::from_str::<toml::Table>(
        record::split(record.source()).map_or("", |d| d.front_matter),
    )
    .is_ok_and(|t| t.contains_key("_model"));
    if !explicit && inferred_model(db, target) != record.model() {
        let mut doc: DocumentMut = record::split(record.source())
            .map_err(|e| from_error(&e))?
            .front_matter
            .parse()
            .map_err(|e: toml_edit::TomlError| {
                vec![EditProblem::new(
                    "",
                    "motabhai::content::invalid_toml",
                    e.to_string(),
                )]
            })?;
        let before: Vec<String> = doc.iter().map(|(k, _)| k.to_owned()).collect();
        doc.insert("_model", toml_edit::value(record.model()));
        sort_new_keys(doc.as_table_mut(), &before, &[]);
        let new = replace_front(text, &doc.to_string()).map_err(|e| from_error(&e))?;
        let path = record.source().path();
        std::fs::write(path, new).map_err(|e| vec![EditProblem::io(path, &e)])?;
    }
    std::fs::rename(&from, &to).map_err(|e| vec![EditProblem::io(&from, &e)])?;
    Ok(new_key)
}

/// Writes `_model` into a notebook record's `metadata.motabhai` if it
/// relied on its parent for its model and `target` would give it another.
fn keep_notebook_model(db: &Database, record: &Record, target: &Record) -> Result<(), Rejected> {
    let path = record.source().path();
    let mut notebook = Notebook::parse(record.source().text())
        .map_err(|e| vec![EditProblem::new("", e.code(), e.to_string())])?;
    let mut fields = notebook.motabhai_metadata().cloned().unwrap_or_default();
    if fields.contains_key("_model") || inferred_model(db, target) == record.model() {
        return Ok(());
    }
    fields.insert("_model".to_owned(), record.model().into());
    notebook.set_motabhai_metadata(fields);
    std::fs::write(path, notebook.to_string()).map_err(|e| vec![EditProblem::io(path, &e)])
}

/// `text` with its front matter replaced by `front`.
fn replace_front(text: &str, front: &str) -> Result<String, Error> {
    let file = SourceFile::new("", text.to_owned());
    let doc = record::split(&file)?;
    if doc.body_offset == doc.front_offset {
        return Ok(format!(
            "{}+++\n{front}+++\n{}",
            &text[..doc.front_offset],
            doc.body
        ));
    }
    let end = doc.front_offset + doc.front_matter.len();
    Ok(format!(
        "{}{front}{}",
        &text[..doc.front_offset],
        &text[end..]
    ))
}

/// Deletes the record `key`: in the primary language, its directory with
/// its children and attachments; in another, only its translation file.
pub fn delete(db: &Database, key: &str) -> Result<(), Rejected> {
    let record = find(db, key)?;
    if !is_primary(db, record) {
        let path = record_file(db, record);
        if !path.is_file() {
            return Err(vec![EditProblem::new(
                "",
                "motabhai::admin::not_found",
                format!("{key:?} has no translation to delete"),
            )]);
        }
        return std::fs::remove_file(&path).map_err(|e| vec![EditProblem::io(&path, &e)]);
    }
    if record.is_root() {
        return Err(vec![EditProblem::new(
            "",
            "motabhai::admin::root",
            "the root record cannot be deleted",
        )]);
    }
    let dir = record_dir(record);
    std::fs::remove_dir_all(&dir).map_err(|e| vec![EditProblem::io(&dir, &e)])
}

// Attachments.

/// Stores `bytes` as the attachment `name` of the record `key`, replacing
/// an attachment of that name. Only the last component of `name` is used.
/// Returns the attachment's file name.
pub fn add_attachment(
    db: &Database,
    key: &str,
    name: &str,
    bytes: &[u8],
) -> Result<String, Rejected> {
    let record = find(db, key)?;
    let primary = db.get(record.path()).unwrap_or(record);
    let model = model_of(db, primary)?;
    let invalid = |message: String| {
        vec![EditProblem::new(
            "file",
            "motabhai::admin::invalid_attachment",
            message,
        )]
    };
    if !model.attachments.enabled {
        return Err(vec![EditProblem::new(
            "file",
            "motabhai::content::attachments_not_allowed",
            format!(
                "records using the `{}` model cannot have attachments",
                model.id
            ),
        )]);
    }
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    if name.is_empty() || name.starts_with('.') || name.contains('\0') {
        return Err(invalid(format!("{name:?} is not a name for an attachment")));
    }
    if is_index_file(name) || alternative_of(name).is_some() {
        return Err(invalid(format!("{name:?} is the name of a content file")));
    }
    let path = record_dir(primary).join(name);
    if path.is_dir() {
        return Err(vec![exists("file", &path)]);
    }
    std::fs::write(&path, bytes).map_err(|e| vec![EditProblem::io(&path, &e)])?;
    Ok(name.to_owned())
}

/// Deletes the attachment `name` of the record `key`.
pub fn remove_attachment(db: &Database, key: &str, name: &str) -> Result<(), Rejected> {
    let record = find(db, key)?;
    let Some(attachment) = record.attachments().iter().find(|a| a.id == name) else {
        return Err(vec![EditProblem::new(
            "name",
            "motabhai::admin::not_found",
            format!("{key:?} has no attachment {name:?}"),
        )]);
    };
    std::fs::remove_file(&attachment.file).map_err(|e| vec![EditProblem::io(&attachment.file, &e)])
}
