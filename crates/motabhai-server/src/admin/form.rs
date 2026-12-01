//! Reading the edit form: field inputs, flow blocks and the block buttons.
//!
//! A field's inputs are named after it (`title`). A flow field sends a
//! marker named after it, so a field with every block removed still counts,
//! and each block's inputs as `<field>.<n>.<name>`, with `<field>.<n>._block`
//! naming its block model and `<field>.<n>._source` the block of the file it
//! started from. The block buttons send `_action`: `add:<field>` (with the
//! kind in `_add.<field>`), `remove:<field>:<n>`, `up:<field>:<n>` or
//! `down:<field>:<n>`. `restore` is sent by the draft banner's script: it
//! changes no block, so the form is shown again as posted, unsaved.
//!
//! A notebook record's cells follow the same protocol under `_cells`: the
//! marker `_cells` (so a notebook with every cell removed still counts),
//! and for cell `n` the inputs `_cells.<n>.kind`, `_cells.<n>.source` and
//! `_cells.<n>._source` (the cell of the file it started as; none for a
//! new cell), with `_cells.rev`, the revision of the notebook file the
//! cells were read from (`edit::cells_revision`), which actions keep as
//! posted. A code cell also carries `_cells.<n>.outputs` (JSON, a list of
//! nbformat outputs; empty for none) and `_cells.<n>.execution_count`: the
//! results of running it, kept until saved, with `_cells.<n>.ran_source`,
//! the source that produced them, and `_cells.<n>.token`, the page's name
//! for the cell (see `js/run.js`). The cell buttons send `_action`: `cell-add:<n>:<kind>` (a
//! new cell after cell `n`, or first for `-1`), `cell-remove:<n>`,
//! `cell-up:<n>`, `cell-down:<n>` and `cell-kind:<n>:<kind>`.
//!
//! Posted outputs are bounded before any is read, on every route that
//! decodes a form (save, cell actions, preview, new records): all the
//! `_cells.<n>.outputs` of a form together may hold at most
//! [`notebook::MAX_OUTPUTS_BYTES`] of text and [`MAX_POSTED_VALUES`] JSON
//! values, and a cell at most [`MAX_CELL_OUTPUTS`] outputs. Beyond that
//! none is read, and the form is refused with
//! `motabhai::admin::invalid_outputs` ([`Submitted::oversized`]).

use std::collections::BTreeMap;

use motabhai_core::edit::{
    BlockInput, CellInput, Changes, EDITABLE_SYSTEM_FIELDS, EditProblem, Input,
};
use motabhai_core::{FieldType, Model, notebook};

/// The most JSON values (counted as the brackets, braces and commas
/// outside strings) all the posted outputs of a form may hold together.
pub(crate) const MAX_POSTED_VALUES: usize = 1_000_000;

/// The most outputs one posted cell may have.
pub(crate) const MAX_CELL_OUTPUTS: usize = 10_000;

/// A submitted form.
#[derive(Debug)]
pub(crate) struct Submitted {
    pub changes: Changes,
    /// A block button that was pressed, rather than save.
    pub action: Option<String>,
    /// The posted outputs are beyond the bounds, so none were read: the
    /// form is refused with this problem, whatever it asked for.
    pub oversized: Option<EditProblem>,
}

/// The cell whose outputs take the form's posted outputs past the bounds,
/// and why, if they go past them. Reads nothing but the texts' lengths
/// and brackets.
fn oversized(pairs: &[(String, String)]) -> Option<(usize, String)> {
    let mut bytes = 0usize;
    let mut values = 0usize;
    for (name, value) in pairs {
        let Some(index) = name
            .strip_prefix("_cells.")
            .and_then(|rest| rest.strip_suffix(".outputs"))
            .and_then(|index| index.parse::<usize>().ok())
        else {
            continue;
        };
        bytes += value.len();
        if bytes > notebook::MAX_OUTPUTS_BYTES {
            return Some((
                index,
                format!(
                    "the outputs of this form are larger than {} MB, more than a notebook may \
                     hold; clear some outputs and run fewer cells",
                    notebook::MAX_OUTPUTS_BYTES / (1024 * 1024)
                ),
            ));
        }
        values += structure(value);
        if values > MAX_POSTED_VALUES {
            return Some((
                index,
                format!(
                    "the outputs of this form hold more than {MAX_POSTED_VALUES} JSON values; \
                     clear some outputs and run fewer cells"
                ),
            ));
        }
    }
    None
}

/// How many brackets, braces and commas `json` has outside its strings:
/// at least its number of values, less one.
fn structure(json: &str) -> usize {
    let mut count = 0;
    let mut in_string = false;
    let mut escaped = false;
    for byte in json.bytes() {
        if in_string {
            match byte {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => in_string = false,
                _ => {}
            }
        } else {
            match byte {
                b'"' => in_string = true,
                b'[' | b'{' | b',' => count += 1,
                _ => {}
            }
        }
    }
    count
}

/// The first value sent under `name`.
pub(crate) fn first<'a>(pairs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

pub(crate) fn decode(model: &Model, pairs: &[(String, String)]) -> Submitted {
    let mut changes = Changes::default();
    let mut blocks: BTreeMap<&str, BTreeMap<usize, BlockInput>> = BTreeMap::new();
    let mut cells: Option<BTreeMap<usize, CellInput>> = None;
    let too_large = oversized(pairs);
    let is_flow = |name: &str| {
        model
            .field(name)
            .is_some_and(|f| f.ty == FieldType::Flow && !f.body)
    };
    for (name, value) in pairs {
        if name == CELLS {
            cells.get_or_insert_default();
            continue;
        }
        if name == CELLS_REV {
            changes.cells_rev = Some(value.clone());
            continue;
        }
        if let Some(rest) = name.strip_prefix(CELLS).and_then(|r| r.strip_prefix('.')) {
            let Some((index, sub)) = rest.split_once('.') else {
                continue;
            };
            let Ok(index) = index.parse::<usize>() else {
                continue;
            };
            let cell = cells.get_or_insert_default().entry(index).or_default();
            if sub == "outputs"
                && let Some((at, why)) = &too_large
            {
                // None is read: the form is refused.
                if *at == index {
                    cell.outputs_error = Some(why.clone());
                }
                continue;
            }
            set_cell_input(cell, sub, value);
            continue;
        }
        if let Some((field, rest)) = name.split_once('.') {
            let Some((index, sub)) = rest.split_once('.') else {
                continue;
            };
            let (Ok(index), true) = (index.parse::<usize>(), is_flow(field)) else {
                continue;
            };
            let block = blocks
                .entry(model.field(field).map_or("", |f| f.name.as_str()))
                .or_default()
                .entry(index)
                .or_insert_with(|| BlockInput {
                    kind: String::new(),
                    source: None,
                    fields: BTreeMap::new(),
                });
            match sub {
                "_block" => value.clone_into(&mut block.kind),
                "_source" => block.source = value.parse().ok(),
                _ => block
                    .fields
                    .entry(sub.to_owned())
                    .or_default()
                    .push(value.clone()),
            }
            continue;
        }
        if is_flow(name) {
            blocks
                .entry(model.field(name).map_or("", |f| f.name.as_str()))
                .or_default();
            continue;
        }
        let known = model.field(name).is_some() || EDITABLE_SYSTEM_FIELDS.contains(&name.as_str());
        if !known {
            continue;
        }
        if let Input::Values(values) = changes
            .fields
            .entry(name.clone())
            .or_insert_with(|| Input::Values(Vec::new()))
        {
            values.push(value.clone());
        }
    }
    for (field, list) in blocks {
        changes.fields.insert(
            field.to_owned(),
            Input::Blocks(list.into_values().collect()),
        );
    }
    changes.cells = cells.map(|list| list.into_values().collect());
    Submitted {
        changes,
        action: first(pairs, "_action")
            .filter(|a| *a != "save")
            .map(str::to_owned),
        oversized: too_large.map(|(index, message)| EditProblem {
            field: format!("{CELLS}.{index}.outputs"),
            code: "motabhai::admin::invalid_outputs".to_owned(),
            message,
        }),
    }
}

/// Sets the cell's input `sub` (`kind`, `source`, `_source`, `outputs`,
/// `execution_count`, `ran_source` or `token`) to `value`; any other is
/// ignored.
fn set_cell_input(cell: &mut CellInput, sub: &str, value: &str) {
    match sub {
        "kind" => value.clone_into(&mut cell.kind),
        "source" => value.clone_into(&mut cell.source),
        "_source" => cell.from = value.parse().ok(),
        "outputs" => read_outputs(value, cell),
        // Empty: not known (a run of empty code never happens).
        "ran_source" => cell.ran_source = Some(value.to_owned()).filter(|v| !v.is_empty()),
        "token" => value.clone_into(&mut cell.token),
        "execution_count" => match value.trim() {
            "" => {}
            n => match n.parse() {
                Ok(n) => cell.execution_count = Some(n),
                Err(_) => {
                    cell.outputs_error = Some("the execution count is not a number".to_owned());
                }
            },
        },
        _ => {}
    }
}

/// Reads a cell's `outputs` input: JSON text holding a list, or nothing
/// when it is empty. Anything else is kept as the reason the save is
/// refused, rather than dropped.
fn read_outputs(text: &str, cell: &mut CellInput) {
    if text.trim().is_empty() {
        return;
    }
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(serde_json::Value::Array(list)) if list.len() > MAX_CELL_OUTPUTS => {
            cell.outputs_error = Some(format!("the cell has more than {MAX_CELL_OUTPUTS} outputs"));
        }
        Ok(serde_json::Value::Array(list)) => cell.outputs = Some(list),
        Ok(_) => cell.outputs_error = Some("the outputs are not a list".to_owned()),
        Err(e) => cell.outputs_error = Some(format!("the outputs are not valid JSON: {e}")),
    }
}

/// The name of the cells' marker, and the start of their inputs' names.
const CELLS: &str = "_cells";

/// The input carrying the revision of the notebook the cells were read
/// from (`Changes::cells_rev`).
const CELLS_REV: &str = "_cells.rev";

/// Applies a block or cell button to the form's blocks or cells.
pub(crate) fn apply_action(action: &str, pairs: &[(String, String)], changes: &mut Changes) {
    // `restore` is named so that it reads as intended: the posted values are
    // all there is to show, and the handler re-renders them without saving.
    if action == "restore" {
        return;
    }
    if let Some(op) = action.strip_prefix("cell-") {
        apply_cell_action(op, changes);
        return;
    }
    let mut parts = action.splitn(3, ':');
    let (Some(op), Some(field)) = (parts.next(), parts.next()) else {
        return;
    };
    let index = parts.next().and_then(|i| i.parse::<usize>().ok());
    let entry = changes
        .fields
        .entry(field.to_owned())
        .or_insert_with(|| Input::Blocks(Vec::new()));
    let Input::Blocks(blocks) = entry else {
        return;
    };
    match (op, index) {
        ("add", _) => {
            let kind = first(pairs, &format!("_add.{field}")).unwrap_or_default();
            if !kind.is_empty() {
                blocks.push(BlockInput {
                    kind: kind.to_owned(),
                    source: None,
                    fields: BTreeMap::new(),
                });
            }
        }
        ("remove", Some(i)) if i < blocks.len() => {
            blocks.remove(i);
        }
        ("up", Some(i)) if i > 0 && i < blocks.len() => blocks.swap(i - 1, i),
        ("down", Some(i)) if i + 1 < blocks.len() => blocks.swap(i, i + 1),
        _ => {}
    }
}

/// Applies a cell button (`action` without its `cell-`) to the form's
/// cells. An index out of range, an unknown kind or anything malformed
/// changes nothing.
fn apply_cell_action(action: &str, changes: &mut Changes) {
    const KINDS: [&str; 3] = ["markdown", "code", "raw"];
    let mut parts = action.split(':');
    let (Some(op), Some(index)) = (parts.next(), parts.next()) else {
        return;
    };
    let kind = parts.next();
    if parts.next().is_some() {
        return;
    }
    // A form without the marker has no cells to act on.
    let Some(cells) = changes.cells.as_mut() else {
        return;
    };
    let len = cells.len();
    if op == "add" {
        // After cell `index`, or first for -1.
        let at = match index {
            "-1" => 0,
            i => match i.parse::<usize>() {
                Ok(i) if i < len => i + 1,
                _ => return,
            },
        };
        if let Some(kind) = kind.filter(|k| KINDS.contains(k)) {
            cells.insert(
                at,
                CellInput {
                    kind: kind.to_owned(),
                    ..CellInput::default()
                },
            );
        }
        return;
    }
    let Ok(i) = index.parse::<usize>() else {
        return;
    };
    if i >= len {
        return;
    }
    match (op, kind) {
        ("remove", None) => {
            cells.remove(i);
        }
        ("up", None) if i > 0 => cells.swap(i - 1, i),
        ("down", None) if i + 1 < len => cells.swap(i, i + 1),
        ("kind", Some(kind)) if KINDS.contains(&kind) => {
            // Only code has outputs: a cell that stops being code drops them.
            if kind != "code" {
                cells[i].outputs = None;
                cells[i].execution_count = None;
                cells[i].outputs_error = None;
                cells[i].ran_source = None;
            }
            kind.clone_into(&mut cells[i].kind);
        }
        _ => {}
    }
}
