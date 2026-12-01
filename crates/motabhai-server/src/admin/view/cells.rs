//! The cells of a notebook record's edit form: each cell's inputs, and the
//! stored outputs of the cell of the file it started as.
//!
//! The form's cells (`Changes::cells`) say what is shown: kind, source and
//! order as posted, so an action or a refused save shows the unsaved text.
//! Outputs are never form inputs: they come from the notebook on disk, by
//! the cell's `_source`, and only while the cell is code in the form and
//! was code in the file. They are rendered by the same sanitising renderer
//! as the site, with images pointing at the admin's output endpoint, so
//! hidden and unbuilt records show them too.
//!
//! The form carries `_cells.rev`, the revision of the notebook its cells
//! were read from, as posted (or the notebook's now for a page opened
//! afresh). When that is not the notebook's revision now, the cells' file
//! indexes name cells of an older file: no outputs or states are shown
//! for them, and the problem saying so is shown above the cells, as a save
//! of them would be refused with it.

use motabhai_core::edit::{self, CellInput, Changes, EditProblem};
use motabhai_core::notebook::{CellKind, Notebook};
use motabhai_core::{Database, Format, Model, Record, Value};
use motabhai_render::notebook::{Context, render_outputs};
use serde::Serialize;

use super::{ADMIN_PATH, query_value};

/// The cells of a notebook record's form.
#[derive(Debug, Default, Serialize)]
pub(crate) struct CellsView {
    pub(super) list: Vec<CellView>,
    /// The `_cells.rev` the form carries.
    pub(super) rev: String,
    /// Problems about the cells as a whole (on `_cells`).
    pub(super) problems: Vec<String>,
}

/// One cell of the form.
#[derive(Debug, Serialize)]
pub(super) struct CellView {
    /// Its position in the form, from 0.
    index: usize,
    /// Its position as people count, from 1.
    number: usize,
    /// `markdown`, `code` or `raw`, or whatever was posted.
    kind: String,
    /// "Markdown", "Code" or "Raw"; "" for a kind that is none of them.
    label: &'static str,
    source: String,
    /// The cell of the file it started as.
    from: Option<usize>,
    /// The notebook's language, for a code cell.
    language: Option<String>,
    /// The URL that relative images in a Markdown cell resolve against.
    image_base: Option<String>,
    /// The sanitised HTML of the stored outputs, when there are any to show.
    output: Option<String>,
    /// The shown outputs are from before the code last changed: the file
    /// says so.
    stale: bool,
    /// The source of the file's cell whose outputs are shown, which the
    /// page compares the cell's text with to mark the outputs out of date
    /// as soon as they differ (`cells.js`).
    original: Option<String>,
    /// The cell's text differs from `original`, so the outputs are shown
    /// marked out of date even before anything is typed (after a cell
    /// action or Restore re-rendered the form from unsaved text).
    changed: bool,
    /// Code with source and no outputs to show.
    not_run: bool,
    problems: Vec<String>,
}

/// The URL the admin serves the output image `name` of the notebook of the
/// record `key` at.
pub(super) fn output_url(key: &str, name: &str) -> String {
    format!(
        "{ADMIN_PATH}notebook/output?key={}&name={}",
        query_value(key),
        query_value(name)
    )
}

/// The notebook a record's body holds, if it is a notebook record.
pub(crate) fn notebook_of(record: &Record, body: &str) -> Option<std::sync::Arc<Notebook>> {
    match record.get(body).as_deref() {
        Some(Value::Notebook(notebook)) => Some(notebook.clone()),
        _ => None,
    }
}

/// The cells of the edit form of `record` (the record `key`), when it is
/// a notebook record: those of `changes`, or else the file's.
#[allow(clippy::too_many_arguments)]
pub(super) fn of_record(
    db: &Database,
    record: &Record,
    model: &Model,
    key: &str,
    changes: &Changes,
    image_base: Option<&str>,
    used: &mut Vec<String>,
    problems: &[EditProblem],
) -> Option<CellsView> {
    if record.format() != Format::Notebook {
        return None;
    }
    let body = model.body_field().map_or("body", |f| f.name.as_str());
    let current = edit::cells_revision(db, record).unwrap_or_default();
    let (inputs, rev) = match &changes.cells {
        Some(cells) => (cells.clone(), changes.cells_rev.clone()),
        None => edit::draft(db, key)
            .ok()
            .map_or_default(|d| (d.cells.unwrap_or_default(), d.cells_rev)),
    };
    // A form without a revision takes the cells' indexes as they are.
    let rev = rev.unwrap_or_else(|| current.clone());
    let same_file = rev == current;
    let file = notebook_of(record, body).filter(|_| same_file);
    used.push("_cells".to_owned());
    let mut own: Vec<String> = problems
        .iter()
        .filter(|p| p.field == "_cells")
        .map(|p| format!("{} ({})", p.message, p.code))
        .collect();
    if !same_file && !problems.iter().any(|p| p.code == edit::NOTEBOOK_CHANGED) {
        let p = edit::notebook_changed();
        own.push(format!("{} ({})", p.message, p.code));
    }
    Some(CellsView {
        list: cell_views(
            key,
            file.as_deref(),
            same_file,
            &inputs,
            image_base,
            used,
            problems,
        ),
        rev,
        problems: own,
    })
}

/// Text with every line break (`\r\n`, `\r`) as `\n`, as a browser's
/// textarea holds it.
fn browser_lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The views of `inputs`, the form's cells, for the record `key` whose
/// notebook on disk is `notebook` (none when the cells were read from
/// another revision of it, which `same_file` says). Every cell problem's
/// field is added to `used`.
fn cell_views(
    key: &str,
    notebook: Option<&Notebook>,
    same_file: bool,
    inputs: &[CellInput],
    image_base: Option<&str>,
    used: &mut Vec<String>,
    problems: &[EditProblem],
) -> Vec<CellView> {
    let images = |name: &str| output_url(key, name);
    let context = Context::new().with_images(&images);
    let language = notebook.and_then(Notebook::language).map(str::to_owned);
    inputs
        .iter()
        .enumerate()
        .map(|(index, input)| {
            let prefix = format!("_cells.{index}");
            let mut own = Vec::new();
            for name in [format!("{prefix}.kind"), format!("{prefix}._source")] {
                own.extend(
                    problems
                        .iter()
                        .filter(|p| p.field == name)
                        .map(|p| format!("{} ({})", p.message, p.code)),
                );
                used.push(name);
            }
            let is_code = input.kind == "code";
            // The file's cell this one started as, while both are code.
            let original = input
                .from
                .and_then(|from| Some((from, notebook?.cell(from)?)))
                .filter(|(_, cell)| is_code && cell.kind() == CellKind::Code);
            let shown = original.filter(|(_, cell)| !cell.outputs_json().is_empty());
            let output = shown.map(|(_, cell)| render_outputs(&cell, &context).html);
            let stale = shown.is_some_and(|(from, _)| notebook.is_some_and(|n| n.is_stale(from)));
            let file_source = shown.map(|(_, cell)| browser_lines(&cell.source()));
            let changed = file_source
                .as_deref()
                .is_some_and(|o| o != browser_lines(&input.source));
            CellView {
                index,
                number: index + 1,
                label: match input.kind.as_str() {
                    "markdown" => "Markdown",
                    "code" => "Code",
                    "raw" => "Raw",
                    _ => "",
                },
                kind: input.kind.clone(),
                source: input.source.clone(),
                from: input.from,
                language: language.clone().filter(|_| is_code),
                image_base: image_base
                    .filter(|_| input.kind == "markdown")
                    .map(str::to_owned),
                not_run: same_file
                    && is_code
                    && output.is_none()
                    && !input.source.trim().is_empty(),
                output,
                stale,
                original: file_source,
                changed,
                problems: own,
            }
        })
        .collect()
}
