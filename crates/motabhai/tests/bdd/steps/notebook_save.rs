//! Saving, creating and moving notebook records as the admin UI does,
//! without a server, and checks on the notebook files that result.
//!
//! Vocabulary (the header of `features/notebook_saving.feature` is the full
//! contract):
//!
//! - `Given the next save also changes the fields:` (table `field`, `value`)
//!   remembers field inputs, typed as in a form, for the next save below.
//! - `When the record "<key>" is saved with the cells:` (table `from`,
//!   `kind`, `source`) posts the record as its edit page does: every field
//!   with its current value (as [`edit::draft`] gives it) unless changed
//!   above, and one cell per row. An empty `kind` keeps the file's cell's
//!   kind, the source `(unchanged)` keeps its text, and `\n` is a line break.
//! - `When the record "<key>" is saved without editing the cells` posts
//!   every cell as the file has it.
//! - `Given|When the edit page of the record "<key>" is opened` remembers
//!   the revision of the notebook the page shows; the saves above then post
//!   their cells with it, as a page opened then would, rather than with the
//!   notebook's revision at the time of the save.
//! - `Given the next save runs cell <n> with the execution count <c> and the
//!   outputs:` (a doc string: a JSON list), `... runs cell <n> with the
//!   outputs:` (no count) and `... runs cell <n> with <k> MB of output
//!   text` post, for the next `saved with the cells:` and with cell `<n>`
//!   of its table (counting from 0, the cell's position in the form), the
//!   outputs and execution count of a run, as the edit page's hidden inputs
//!   carry them. The last builds a stream output of <k> MB in the step.
//! - `Then the lines of the file "<path>" that differ from its remembered
//!   text are all within cell <n>` is the same as the check for a source,
//!   for the whole cell (`{` to `}`).
//! - `When a record is created under "<parent>" with the fields:`,
//!   `... in the format "<format>" with the fields:` and `... in the format
//!   "<format>" from the uploaded file "<path>" with the fields:` (table
//!   `field`, `value`) create a record with the parent's default child
//!   model, its ID made from the title, as the New page form does. The
//!   uploaded file is read from the site.
//! - `When the record "<key>" is moved under "<parent>" as "<id>"` and
//!   `When the record "<key>" is deleted`.
//!
//! These set `world.saved`, so `Then saving succeeds` and `Then saving fails
//! with the error "<code>" on "<field>"` apply, and so does
//! `Then the refusal mentions "<text>"` (some problem's message has it).
//!
//! - `Then the notebook "<path>" has the cells:` (table `kind`, `source`).
//! - `Then the notebook "<path>" has "<pointer>" equal to '<json>'`, where
//!   `(absent)` means there is no such key.
//! - `Then the notebook "<path>" gives every cell an id of its own`.
//! - `Then the lines of the file "<path>" that differ from its remembered
//!   text are all within the source of cell <n>` and `Then no line of the
//!   file "<path>" differs from its remembered text` compare with the text
//!   kept by `the state of the file "<path>" is remembered`.

use std::collections::HashSet;
use std::ops::RangeInclusive;

use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use motabhai_core::edit::{self, CellInput, Changes, Creation, Input, Upload};
use motabhai_core::{Database, Format, Project};
use serde_json::Value;

use super::notebooks::remembered_text;
use super::rows;
use crate::SiteWorld;

/// Where the field inputs of the next save are kept, as JSON.
const NEXT_FIELDS: &str = "next save: fields";

fn load(world: &mut SiteWorld) -> Database {
    let root = world.root();
    let project = Project::open(&root).expect("the project does not open");
    Database::load(&project).expect("the site does not load")
}

/// A table cell's text with `\n` as a line break (Gherkin already turns
/// `\n` in a table cell into one; this also covers a literal backslash-n).
fn text(cell: &str) -> String {
    cell.replace("\\n", "\n")
}

/// The rows of a `| field | value |` table as form inputs.
fn field_inputs(step: &Step) -> Vec<(String, String)> {
    rows(step, true)
        .into_iter()
        .map(|row| (row[0].clone(), row.get(1).cloned().unwrap_or_default()))
        .collect()
}

/// Adds `inputs` to `changes`, replacing what it had for those fields.
fn put_fields(changes: &mut Changes, inputs: &[(String, String)]) {
    let mut seen = HashSet::new();
    for (field, value) in inputs {
        if seen.insert(field.clone()) {
            changes
                .fields
                .insert(field.clone(), Input::Values(Vec::new()));
        }
        if let Some(Input::Values(values)) = changes.fields.get_mut(field) {
            values.push(value.clone());
        }
    }
}

#[given("the next save also changes the fields:")]
#[when("the next save also changes the fields:")]
fn next_fields(world: &mut SiteWorld, step: &Step) {
    let inputs = field_inputs(step);
    let json = serde_json::to_string(&inputs).expect("inputs are JSON");
    world.remembered.insert(NEXT_FIELDS.to_owned(), json);
}

/// Where the outputs of the next save are kept, as JSON: a list of
/// `[cell, count or null, outputs]`.
const NEXT_OUTPUTS: &str = "next save: outputs";

fn remember_outputs(world: &mut SiteWorld, cell: usize, count: Option<u64>, outputs: Value) {
    let mut list: Vec<Value> = world
        .remembered
        .get(NEXT_OUTPUTS)
        .map_or_default(|json| serde_json::from_str(json).expect("remembered JSON"));
    list.push(serde_json::json!([cell, count, outputs]));
    world
        .remembered
        .insert(NEXT_OUTPUTS.to_owned(), Value::Array(list).to_string());
}

fn json_list(step: &Step) -> Value {
    let text = step
        .docstring
        .as_ref()
        .expect("the step needs a doc string of outputs");
    serde_json::from_str(text).unwrap_or_else(|e| panic!("the outputs are not JSON: {e}\n{text}"))
}

#[given(expr = "the next save runs cell {int} with the execution count {int} and the outputs:")]
fn next_outputs_counted(world: &mut SiteWorld, step: &Step, cell: usize, count: u64) {
    remember_outputs(world, cell, Some(count), json_list(step));
}

#[given(expr = "the next save runs cell {int} with the outputs:")]
fn next_outputs(world: &mut SiteWorld, step: &Step, cell: usize) {
    remember_outputs(world, cell, None, json_list(step));
}

/// Where the source the next save's outputs were made from is kept, as
/// JSON: a list of `[cell, source]`.
const NEXT_RAN: &str = "next save: ran source";

#[given(expr = "the next save's outputs of cell {int} were made from {string}")]
fn next_ran_source(world: &mut SiteWorld, cell: usize, source: String) {
    let mut list: Vec<Value> = world
        .remembered
        .get(NEXT_RAN)
        .map_or_default(|json| serde_json::from_str(json).expect("remembered JSON"));
    list.push(serde_json::json!([cell, text(&source)]));
    world
        .remembered
        .insert(NEXT_RAN.to_owned(), Value::Array(list).to_string());
}

#[given(expr = "the next save runs cell {int} with {int} MB of output text")]
fn next_outputs_big(world: &mut SiteWorld, cell: usize, megabytes: usize) {
    let text = "x".repeat(megabytes * 1024 * 1024);
    let outputs = serde_json::json!([{"output_type": "stream", "name": "stdout", "text": text}]);
    remember_outputs(world, cell, Some(1), outputs);
}

/// Where the cells revision of the edit page of a record, opened earlier,
/// is kept.
fn opened_key(key: &str) -> String {
    format!("opened edit page: {key}")
}

#[given(expr = "the edit page of the record {string} is opened")]
#[when(expr = "the edit page of the record {string} is opened")]
fn page_opened(world: &mut SiteWorld, key: String) {
    let db = load(world);
    let draft =
        edit::draft(&db, &key).unwrap_or_else(|p| panic!("no edit page for {key:?}: {p:#?}"));
    let rev = draft
        .cells_rev
        .unwrap_or_else(|| panic!("{key:?} is not a notebook record"));
    world.remembered.insert(opened_key(&key), rev);
}

/// What the edit page of `key` posts: its draft with the remembered field
/// changes, which are then forgotten. When the page was opened earlier
/// (`the edit page of the record "<key>" is opened`), the cells carry the
/// revision of the notebook it was opened on.
fn posted(world: &mut SiteWorld, db: &Database, key: &str) -> Changes {
    let mut changes =
        edit::draft(db, key).unwrap_or_else(|p| panic!("no edit page for {key:?}: {p:#?}"));
    if let Some(rev) = world.remembered.get(&opened_key(key)) {
        changes.cells_rev = Some(rev.clone());
    }
    if let Some(json) = world.remembered.remove(NEXT_FIELDS) {
        let inputs: Vec<(String, String)> = serde_json::from_str(&json).expect("remembered JSON");
        put_fields(&mut changes, &inputs);
    }
    changes
}

#[given(expr = "the record {string} is saved with the cells:")]
#[when(expr = "the record {string} is saved with the cells:")]
fn saved_with_cells(world: &mut SiteWorld, step: &Step, key: String) {
    let db = load(world);
    let mut changes = posted(world, &db, &key);
    let file = changes.cells.take().unwrap_or_default();
    let table = rows(step, false);
    let header = &table[0];
    let column = |name: &str| {
        header
            .iter()
            .position(|h| h == name)
            .unwrap_or_else(|| panic!("the table needs a {name} column"))
    };
    let (from, kind, source) = (column("from"), column("kind"), column("source"));
    let cells = table[1..]
        .iter()
        .map(|row| {
            let from: Option<usize> = match row[from].trim() {
                "" => None,
                n => Some(n.parse().expect("`from` is a cell index")),
            };
            let original = from.map(|i| {
                file.get(i)
                    .unwrap_or_else(|| panic!("the file has no cell {i}"))
            });
            let kind = match (row[kind].trim(), original) {
                ("", Some(cell)) => cell.kind.clone(),
                ("", None) => panic!("a new cell needs a kind"),
                (kind, _) => kind.to_owned(),
            };
            let source = match (row[source].as_str(), original) {
                ("(unchanged)", Some(cell)) => cell.source.clone(),
                ("(unchanged)", None) => panic!("a new cell has no source to keep"),
                (source, _) => text(source),
            };
            CellInput {
                kind,
                source,
                from,
                ..CellInput::default()
            }
        })
        .collect();
    let mut cells: Vec<CellInput> = cells;
    if let Some(json) = world.remembered.remove(NEXT_OUTPUTS) {
        let list: Vec<(usize, Option<u64>, Vec<Value>)> =
            serde_json::from_str(&json).expect("remembered JSON");
        for (cell, count, outputs) in list {
            let target = cells
                .get_mut(cell)
                .unwrap_or_else(|| panic!("the table has no cell {cell}"));
            target.outputs = Some(outputs);
            target.execution_count = count;
        }
    }
    if let Some(json) = world.remembered.remove(NEXT_RAN) {
        let list: Vec<(usize, String)> = serde_json::from_str(&json).expect("remembered JSON");
        for (cell, source) in list {
            cells
                .get_mut(cell)
                .unwrap_or_else(|| panic!("the table has no cell {cell}"))
                .ran_source = Some(source);
        }
    }
    changes.cells = Some(cells);
    world.saved = Some(edit::save(&db, &key, &changes));
}

#[given(expr = "the record {string} is saved without editing the cells")]
#[when(expr = "the record {string} is saved without editing the cells")]
fn saved_without_editing(world: &mut SiteWorld, key: String) {
    let db = load(world);
    let changes = posted(world, &db, &key);
    assert!(changes.cells.is_some(), "{key:?} is not a notebook record");
    world.saved = Some(edit::save(&db, &key, &changes));
}

// Creating, moving and deleting.

fn create(world: &mut SiteWorld, step: &Step, parent: &str, creation: &Creation) {
    let db = load(world);
    let parent_record = db
        .by_key(parent)
        .unwrap_or_else(|| panic!("there is no record {parent:?}"));
    let (_, model) = edit::child_models(&db, parent_record);
    let model = model.expect("the parent has no model for children");
    let mut changes = Changes::default();
    put_fields(&mut changes, &field_inputs(step));
    let created = edit::create(&db, parent, "", model, &changes, creation);
    world.saved = Some(created.map(|_| ()));
}

fn format(name: &str) -> Format {
    match name {
        "markdown" => Format::Markdown,
        "notebook" => Format::Notebook,
        other => panic!("{other:?} is not a format"),
    }
}

#[when(expr = "a record is created under {string} with the fields:")]
fn created(world: &mut SiteWorld, step: &Step, parent: String) {
    create(world, step, &parent, &Creation::default());
}

#[when(expr = "a record is created under {string} in the format {string} with the fields:")]
fn created_as(world: &mut SiteWorld, step: &Step, parent: String, name: String) {
    let creation = Creation {
        format: Some(format(&name)),
        upload: None,
        created: None,
    };
    create(world, step, &parent, &creation);
}

#[when(
    expr = "a record is created under {string} in the format {string} from the uploaded file {string} with the fields:"
)]
fn created_from(world: &mut SiteWorld, step: &Step, parent: String, name: String, path: String) {
    let file = world.root().join(&path);
    let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("cannot read {path:?}: {e}"));
    let upload_name = file
        .file_name()
        .map_or_default(|n| n.to_string_lossy().into_owned());
    let creation = Creation {
        format: Some(format(&name)),
        upload: Some(Upload {
            name: upload_name,
            bytes,
        }),
        created: None,
    };
    create(world, step, &parent, &creation);
}

#[when(expr = "the record {string} is moved under {string} as {string}")]
fn moved(world: &mut SiteWorld, key: String, parent: String, id: String) {
    let db = load(world);
    world.saved = Some(edit::move_record(&db, &key, &parent, &id).map(|_| ()));
}

#[when(expr = "the record {string} is deleted")]
fn deleted(world: &mut SiteWorld, key: String) {
    let db = load(world);
    world.saved = Some(edit::delete(&db, &key));
}

// Checks.

#[then(expr = "the refusal mentions {string}")]
fn refusal_mentions(world: &mut SiteWorld, text: String) {
    let Some(Err(problems)) = &world.saved else {
        panic!("nothing was refused");
    };
    assert!(
        problems.iter().any(|p| p.message.contains(&text)),
        "no problem mentions {text:?}: {problems:#?}"
    );
}

fn read_notebook(world: &mut SiteWorld, path: &str) -> Value {
    let file = world.root().join(path);
    let text =
        std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("cannot read {path:?}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path} is not JSON: {e}\n{text}"))
}

/// A string, or a list of strings joined, as a notebook stores text.
fn joined(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Array(lines) => lines
            .iter()
            .map(|l| l.as_str().expect("a line is a string"))
            .collect(),
        other => panic!("{other} is not text"),
    }
}

#[then(expr = "the notebook {string} has the cells:")]
fn has_cells(world: &mut SiteWorld, step: &Step, path: String) {
    let notebook = read_notebook(world, &path);
    assert_eq!(notebook["nbformat"], 4, "the nbformat of {path}");
    let cells = notebook["cells"]
        .as_array()
        .unwrap_or_else(|| panic!("{path} has no list of cells"));
    let actual: Vec<(String, String)> = cells
        .iter()
        .map(|cell| {
            let kind = cell["cell_type"].as_str().expect("a cell_type").to_owned();
            (kind, joined(&cell["source"]))
        })
        .collect();
    let wanted: Vec<(String, String)> = rows(step, true)
        .into_iter()
        .map(|row| (row[0].clone(), text(&row[1])))
        .collect();
    assert_eq!(actual, wanted, "the cells of {path} (kind, source)");
}

#[given(expr = "the notebook {string} has {string} equal to {string}")]
#[then(expr = "the notebook {string} has {string} equal to {string}")]
fn has_value(world: &mut SiteWorld, path: String, pointer: String, json: String) {
    let notebook = read_notebook(world, &path);
    let actual = notebook.pointer(&pointer);
    if json == "(absent)" {
        assert!(
            actual.is_none(),
            "{path} has {pointer:?}: {}",
            actual.map_or_default(Value::to_string)
        );
        return;
    }
    let wanted: Value =
        serde_json::from_str(&json).unwrap_or_else(|e| panic!("{json:?} is not JSON: {e}"));
    assert_eq!(actual, Some(&wanted), "{pointer:?} in {path}");
}

#[then(expr = "the notebook {string} gives every cell an id of its own")]
fn unique_ids(world: &mut SiteWorld, path: String) {
    let notebook = read_notebook(world, &path);
    let mut seen = HashSet::new();
    for (i, cell) in notebook["cells"]
        .as_array()
        .expect("cells")
        .iter()
        .enumerate()
    {
        let id = cell["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .unwrap_or_else(|| panic!("cell {i} of {path} has no id: {cell}"));
        assert!(
            seen.insert(id.to_owned()),
            "cell {i} of {path} repeats the id {id:?}"
        );
    }
}

/// The lines, counting from 0, of the `source` of each cell of a notebook
/// written in Jupyter's style: from its `"source":` line to the line that
/// closes it.
fn source_lines(lines: &[&str]) -> Vec<RangeInclusive<usize>> {
    let mut ranges = Vec::new();
    let mut in_cells = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line == " \"cells\": [" {
            in_cells = true;
        } else if in_cells && (line == " ]," || line == " ]") {
            break;
        } else if in_cells && line.starts_with("   \"source\": ") {
            let start = i;
            if line.ends_with('[') {
                while lines.get(i).is_some_and(|l| !l.starts_with("   ]")) {
                    i += 1;
                }
            }
            ranges.push(start..=i);
        }
        i += 1;
    }
    ranges
}

/// The lines removed from `old` and added in `new`, as `diff` finds them:
/// indexes of the lines not in a longest common subsequence.
fn differing(old: &[&str], new: &[&str]) -> (Vec<usize>, Vec<usize>) {
    let (n, m) = (old.len(), new.len());
    let mut lcs = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if old[i] == new[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut removed, mut added) = (Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && old[i] == new[j] {
            i += 1;
            j += 1;
        } else if j < m && (i == n || lcs[i][j + 1] >= lcs[i + 1][j]) {
            added.push(j);
            j += 1;
        } else {
            removed.push(i);
            i += 1;
        }
    }
    (removed, added)
}

/// The lines, counting from 0, of each cell of a notebook written in
/// Jupyter's style: from its `{` to the line that closes it.
fn cell_lines(lines: &[&str]) -> Vec<RangeInclusive<usize>> {
    let mut ranges = Vec::new();
    let mut in_cells = false;
    let mut start = None;
    for (i, line) in lines.iter().enumerate() {
        if *line == " \"cells\": [" {
            in_cells = true;
        } else if in_cells && start.is_none() && (*line == " ]," || *line == " ]") {
            break;
        } else if in_cells && start.is_none() && *line == "  {" {
            start = Some(i);
        } else if in_cells && (*line == "  }," || *line == "  }") {
            ranges.extend(start.take().map(|s| s..=i));
        }
    }
    ranges
}

fn current_text(world: &mut SiteWorld, path: &str) -> String {
    std::fs::read_to_string(world.root().join(path))
        .unwrap_or_else(|e| panic!("cannot read {path:?}: {e}"))
}

#[then(
    expr = "the lines of the file {string} that differ from its remembered text are all within the source of cell {int}"
)]
fn differ_within_cell(world: &mut SiteWorld, path: String, cell: usize) {
    let before = remembered_text(world, &path);
    let after = current_text(world, &path);
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    let (removed, added) = differing(&old, &new);
    assert!(
        !removed.is_empty() || !added.is_empty(),
        "no line of {path} differs from its remembered text"
    );
    let old_range = source_lines(&old)
        .get(cell)
        .cloned()
        .unwrap_or_else(|| panic!("the remembered {path} has no cell {cell}"));
    let new_range = source_lines(&new)
        .get(cell)
        .cloned()
        .unwrap_or_else(|| panic!("{path} has no cell {cell}"));
    for i in removed {
        assert!(
            old_range.contains(&i),
            "the removed line {} of {path} is outside the source of cell {cell}: {:?}",
            i + 1,
            old[i]
        );
    }
    for i in added {
        assert!(
            new_range.contains(&i),
            "the added line {} of {path} is outside the source of cell {cell}: {:?}",
            i + 1,
            new[i]
        );
    }
}

#[then(
    expr = "the lines of the file {string} that differ from its remembered text are all within cell {int}"
)]
fn differ_within_whole_cell(world: &mut SiteWorld, path: String, cell: usize) {
    let before = remembered_text(world, &path);
    let after = current_text(world, &path);
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    let (removed, added) = differing(&old, &new);
    assert!(
        !removed.is_empty() || !added.is_empty(),
        "no line of {path} differs from its remembered text"
    );
    let old_range = cell_lines(&old)
        .get(cell)
        .cloned()
        .unwrap_or_else(|| panic!("the remembered {path} has no cell {cell}"));
    let new_range = cell_lines(&new)
        .get(cell)
        .cloned()
        .unwrap_or_else(|| panic!("{path} has no cell {cell}"));
    for i in removed {
        assert!(
            old_range.contains(&i),
            "the removed line {} of {path} is outside cell {cell}: {:?}",
            i + 1,
            old[i]
        );
    }
    for i in added {
        assert!(
            new_range.contains(&i),
            "the added line {} of {path} is outside cell {cell}: {:?}",
            i + 1,
            new[i]
        );
    }
}

#[then(expr = "no line of the file {string} differs from its remembered text")]
fn no_line_differs(world: &mut SiteWorld, path: String) {
    let before = remembered_text(world, &path);
    let after = current_text(world, &path);
    assert!(
        before == after,
        "{path} differs from its remembered text:\n--- remembered\n{before}\n--- now\n{after}"
    );
}
