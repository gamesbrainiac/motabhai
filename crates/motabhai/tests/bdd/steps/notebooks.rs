//! Jupyter notebooks as content, and checks that a file was left alone.
//!
//! Vocabulary:
//!
//! - `Given the notebook "<path>" with the cells:` writes a valid nbformat
//!   4.5 notebook in Jupyter's style. The table's columns are `kind`
//!   (`markdown`, `code` or `raw`), `source` (`\n` is a line break) and,
//!   optionally, `output` (the text of a `stdout` stream output; empty means
//!   no outputs).
//! - `Given the notebook "<path>" with the metadata:` takes a doc string of
//!   JSON that becomes `metadata.motabhai`. It creates a notebook with one
//!   Markdown cell if the file does not exist, and otherwise sets the key on
//!   the notebook that is there, so it can follow the step above.
//! - `Given the fixture notebook "<name>" as "<path>"` copies a notebook from
//!   `tests/fixtures/notebooks/` into the site.
//! - `Then the model "<id>" allows the formats "markdown, notebook"`.
//! - `Then the built file "<path>" contains this text <n> times:` counts
//!   occurrences of a doc string.
//! - `Given|When cell <n> of the notebook "<path>" is run again with the
//!   execution count <count>, printing "<text>"` does to the file what
//!   Jupyter does when it runs that cell (counting from 0): its outputs
//!   become one `stdout` stream output of the text, as the `output` column
//!   above writes it, and its execution count is set, with everything else
//!   (its metadata too) kept. The file is written in Jupyter's style.
//! - `Given|When the state of the file "<path>" is remembered` and
//!   `Then the file "<path>" is unchanged` compare the file's bytes and
//!   modification time with what was remembered. The file's text is kept
//!   too, for the line comparisons of `notebook_save.rs`.

use std::fmt::Write as _;
use std::path::Path;

use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::site::write_bytes;
use super::{docstring, rows};
use crate::SiteWorld;

/// Writes `value` as Python's `json.dumps(value, indent=1, sort_keys=True,
/// ensure_ascii=False)` does, as Jupyter saves notebooks.
fn jupyter_json(value: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, value, 0);
    out.push('\n');
    out
}

fn write_value(out: &mut String, value: &Value, depth: usize) {
    let pad = |out: &mut String, depth: usize| out.push_str(&" ".repeat(depth));
    match value {
        Value::Array(items) if !items.is_empty() => {
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                pad(out, depth + 1);
                write_value(out, item, depth + 1);
            }
            out.push('\n');
            pad(out, depth);
            out.push(']');
        }
        Value::Object(map) if !map.is_empty() => {
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_by_key(|(k, _)| k.as_str());
            out.push_str("{\n");
            for (i, (key, item)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                pad(out, depth + 1);
                let _ = write!(out, "{}: ", Value::from(key.as_str()));
                write_value(out, item, depth + 1);
            }
            out.push('\n');
            pad(out, depth);
            out.push('}');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// A source as Jupyter stores it: a list of lines, each but the last ending
/// in a line break.
fn lines(text: &str) -> Value {
    Value::Array(text.split_inclusive('\n').map(Value::from).collect())
}

fn cell(index: usize, kind: &str, source: &str, output: &str, executed: &mut u32) -> Value {
    let mut cell = Map::new();
    cell.insert("cell_type".into(), kind.into());
    cell.insert("id".into(), format!("cell-{index}").into());
    cell.insert("metadata".into(), json!({}));
    cell.insert("source".into(), lines(source));
    match kind {
        "code" => {
            let outputs = if output.is_empty() {
                Value::Array(Vec::new())
            } else {
                *executed += 1;
                json!([{ "name": "stdout", "output_type": "stream", "text": lines(output) }])
            };
            cell.insert(
                "execution_count".into(),
                if output.is_empty() {
                    Value::Null
                } else {
                    (*executed).into()
                },
            );
            cell.insert("outputs".into(), outputs);
        }
        "markdown" | "raw" => {
            assert!(output.is_empty(), "only code cells have outputs");
        }
        other => panic!("the cell kind {other:?} is not markdown, code or raw"),
    }
    Value::Object(cell)
}

fn notebook(cells: Vec<Value>) -> Value {
    json!({
        "cells": cells,
        "metadata": {
            "kernelspec": {
                "display_name": "Python 3 (ipykernel)",
                "language": "python",
                "name": "python3"
            },
            "language_info": {
                "codemirror_mode": { "name": "ipython", "version": 3 },
                "file_extension": ".py",
                "mimetype": "text/x-python",
                "name": "python",
                "nbconvert_exporter": "python",
                "pygments_lexer": "ipython3",
                "version": "3.12.0"
            }
        },
        "nbformat": 4,
        "nbformat_minor": 5
    })
}

#[given(expr = "the notebook {string} with the cells:")]
#[when(expr = "the notebook {string} with the cells:")]
fn notebook_with_cells(world: &mut SiteWorld, step: &Step, path: String) {
    let table = rows(step, false);
    let header = &table[0];
    let column = |name: &str| header.iter().position(|h| h == name);
    let kind = column("kind").expect("the table needs a kind column");
    let source = column("source").expect("the table needs a source column");
    let output = column("output");
    let mut executed = 0;
    let cells = table[1..]
        .iter()
        .enumerate()
        .map(|(i, row)| {
            cell(
                i,
                &row[kind],
                &row[source],
                output.map_or("", |o| row[o].as_str()),
                &mut executed,
            )
        })
        .collect();
    write_bytes(world, &path, jupyter_json(&notebook(cells)).as_bytes());
}

#[given(
    expr = "cell {int} of the notebook {string} is run again with the execution count {int}, printing {string}"
)]
#[when(
    expr = "cell {int} of the notebook {string} is run again with the execution count {int}, printing {string}"
)]
fn run_again(world: &mut SiteWorld, index: usize, path: String, count: u64, printed: String) {
    let file = world.root().join(&path);
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    let mut nb: Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path} is not JSON: {e}"));
    let cell = nb
        .get_mut("cells")
        .and_then(|cells| cells.get_mut(index))
        .and_then(Value::as_object_mut)
        .unwrap_or_else(|| panic!("{path} has no cell {index}"));
    cell.insert("execution_count".into(), count.into());
    cell.insert(
        "outputs".into(),
        json!([{ "name": "stdout", "output_type": "stream", "text": lines(&printed) }]),
    );
    write_bytes(world, &path, jupyter_json(&nb).as_bytes());
}

#[given(expr = "the notebook {string} with the metadata:")]
#[when(expr = "the notebook {string} with the metadata:")]
fn notebook_with_metadata(world: &mut SiteWorld, step: &Step, path: String) {
    let fields: Value = serde_json::from_str(&docstring(step))
        .unwrap_or_else(|e| panic!("the metadata is not JSON: {e}"));
    let file = world.root().join(&path);
    let mut nb = match std::fs::read_to_string(&file) {
        Ok(text) => serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("{path} is not a notebook to add metadata to: {e}")),
        Err(_) => notebook(vec![cell(0, "markdown", "Hello", "", &mut 0)]),
    };
    nb["metadata"]["motabhai"] = fields;
    write_bytes(world, &path, jupyter_json(&nb).as_bytes());
}

#[given(expr = "the fixture notebook {string} as {string}")]
fn fixture_notebook(world: &mut SiteWorld, name: String, path: String) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/notebooks")
        .join(&name);
    let bytes = std::fs::read(&source)
        .unwrap_or_else(|e| panic!("no fixture notebook {name:?} ({}): {e}", source.display()));
    write_bytes(world, &path, &bytes);
}

#[then(expr = "the model {string} allows the formats {string}")]
fn model_formats(world: &mut SiteWorld, id: String, formats: String) {
    let model = world.db().model(&id).expect("no such model");
    let actual: Vec<&str> = model.formats.iter().map(|f| f.name()).collect();
    let wanted: Vec<&str> = formats.split(',').map(str::trim).collect();
    assert_eq!(actual, wanted, "the formats of the model {id:?}");
}

#[then(expr = "the built file {string} contains this text {int} time(s):")]
fn built_file_contains_times(world: &mut SiteWorld, step: &Step, path: String, times: usize) {
    let path = super::build::built_path(world, &path);
    let file = world.out_dir().join(&path);
    let actual = std::fs::read_to_string(&file)
        .unwrap_or_else(|e| panic!("cannot read the built file {path:?}: {e}"));
    let text = docstring(step);
    assert_eq!(
        actual.matches(text.trim()).count(),
        times,
        "{text:?} should be in {path} {times} time(s):\n{actual}"
    );
}

/// What a file looked like: its modification time and a hash of its bytes.
fn state_of(world: &mut SiteWorld, path: &str) -> String {
    let file = world.root().join(path);
    let bytes =
        std::fs::read(&file).unwrap_or_else(|e| panic!("cannot read the file {path:?}: {e}"));
    let modified = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .unwrap_or_else(|e| panic!("no modification time for {path:?}: {e}"));
    let nanos = modified
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut hash = String::new();
    for byte in Sha256::digest(&bytes) {
        let _ = write!(hash, "{byte:02x}");
    }
    format!("{nanos} {hash}")
}

fn state_key(path: &str) -> String {
    format!("file state: {path}")
}

#[given(expr = "the state of the file {string} is remembered")]
#[when(expr = "the state of the file {string} is remembered")]
fn remember_state(world: &mut SiteWorld, path: String) {
    let state = state_of(world, &path);
    world.remembered.insert(state_key(&path), state);
    let bytes = std::fs::read(world.root().join(&path))
        .unwrap_or_else(|e| panic!("cannot read the file {path:?}: {e}"));
    let text = String::from_utf8_lossy(&bytes).into_owned();
    world.remembered.insert(text_key(&path), text);
}

fn text_key(path: &str) -> String {
    format!("file text: {path}")
}

/// The text the file `path` had when its state was last remembered.
pub(super) fn remembered_text(world: &SiteWorld, path: &str) -> String {
    world
        .remembered
        .get(&text_key(path))
        .unwrap_or_else(|| panic!("the state of {path:?} was never remembered"))
        .clone()
}

#[then(expr = "the file {string} is unchanged")]
fn file_unchanged(world: &mut SiteWorld, path: String) {
    let before = world
        .remembered
        .get(&state_key(&path))
        .unwrap_or_else(|| panic!("the state of {path:?} was never remembered"))
        .clone();
    let now = state_of(world, &path);
    assert_eq!(
        now, before,
        "{path} changed (modification time in nanoseconds, then content hash)"
    );
}
