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
//! posted. The cell buttons send `_action`: `cell-add:<n>:<kind>` (a
//! new cell after cell `n`, or first for `-1`), `cell-remove:<n>`,
//! `cell-up:<n>`, `cell-down:<n>` and `cell-kind:<n>:<kind>`.

use std::collections::BTreeMap;

use motabhai_core::edit::{BlockInput, CellInput, Changes, EDITABLE_SYSTEM_FIELDS, Input};
use motabhai_core::{FieldType, Model};

/// A submitted form.
#[derive(Debug)]
pub(crate) struct Submitted {
    pub changes: Changes,
    /// A block button that was pressed, rather than save.
    pub action: Option<String>,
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
            match sub {
                "kind" => value.clone_into(&mut cell.kind),
                "source" => value.clone_into(&mut cell.source),
                "_source" => cell.from = value.parse().ok(),
                _ => {}
            }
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
        ("kind", Some(kind)) if KINDS.contains(&kind) => kind.clone_into(&mut cells[i].kind),
        _ => {}
    }
}
