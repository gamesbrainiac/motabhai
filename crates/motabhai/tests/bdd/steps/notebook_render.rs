//! Steps for how a notebook post is published (`notebook_rendering.feature`).
//! The notebook-writing steps of `notebooks.rs` and the build, rebuild and
//! command-line steps are reused; this file adds only what they lack.
//!
//! Vocabulary:
//!
//! - `Given|When the notebook "<path>":` takes a doc string of JSON for the
//!   notebook's `cells` array and writes a valid nbformat 4.5 notebook around
//!   it (Python kernel metadata). Each cell is written as nbformat has it
//!   (`cell_type`, `source` as a string or a list of lines, `metadata`,
//!   `outputs`, `execution_count`, `attachments`), and the step fills in what
//!   is left out: the `id`, an empty `metadata`, and for code cells empty
//!   `outputs` and a null `execution_count`. Running it again rewrites the
//!   file, which is how a scenario edits a notebook between builds. Fields
//!   for `metadata.motabhai` still go through `with the metadata:`.
//! - `Then the built directory "<path>" holds <n> file(s) named "<pattern>"`
//!   counts the files directly in an output directory whose names match the
//!   pattern, where `*` matches any run of characters (`nb-*.png`).
//! - `Then the built file "<path>" shows an image whose file exists` checks
//!   that the page has an `<img>` with a local `src` and that every such
//!   `src` names a file in the output (relative to the page, or from the
//!   output's root when it starts with `/`).
//! - `Then the built file "<path>" does not contain "<text>"`.
//! - `Then the built file "<path>" contains no escape characters` checks for
//!   the terminal escape (U+001B) that colour codes start with.
//! - `Then the error output does not say "<text>"`, after a command.
//! - `When the files named "<pattern>" in the built directory "<path>" are
//!   removed` deletes them from the output, as someone tidying it by hand
//!   might; at least one must match.
//! - `Given|When the names of the files in the built directory "<path>" are
//!   remembered` and `Then the built directory "<path>" has the same file
//!   names` compare a directory's file names (not their content) across
//!   builds.
//!
//! Warnings are checked with `When I run "build" in the site` and
//! `Then the error output says "<text>"`; a file that must not exist with
//! `Then there is no file "<path>"`.

use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use serde_json::{Value, json};

use super::docstring;
use super::site::write_bytes;
use crate::SiteWorld;

/// A source as Jupyter stores it: a list of lines.
fn lines(text: &str) -> Value {
    Value::Array(text.split_inclusive('\n').map(Value::from).collect())
}

/// Fills in what a cell written by hand leaves out.
fn complete(index: usize, cell: &mut Value) {
    let object = cell
        .as_object_mut()
        .unwrap_or_else(|| panic!("cell {index} is not a JSON object"));
    let kind = object
        .get("cell_type")
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("cell {index} has no cell_type"))
        .to_owned();
    object
        .entry("id")
        .or_insert_with(|| format!("cell-{index}").into());
    object.entry("metadata").or_insert_with(|| json!({}));
    if let Some(Value::String(source)) = object.get("source") {
        let source = lines(source);
        object.insert("source".into(), source);
    }
    object.entry("source").or_insert_with(|| json!([]));
    if kind == "code" {
        object.entry("outputs").or_insert_with(|| json!([]));
        object.entry("execution_count").or_insert(Value::Null);
    }
}

#[given(expr = "the notebook {string}:")]
#[when(expr = "the notebook {string}:")]
fn notebook_from_cells(world: &mut SiteWorld, step: &Step, path: String) {
    let mut cells: Value = serde_json::from_str(&docstring(step))
        .unwrap_or_else(|e| panic!("the cells are not JSON: {e}"));
    let list = cells
        .as_array_mut()
        .expect("the doc string must be a JSON array of cells");
    for (index, cell) in list.iter_mut().enumerate() {
        complete(index, cell);
    }
    let notebook = json!({
        "cells": cells,
        "metadata": {
            "kernelspec": {
                "display_name": "Python 3 (ipykernel)",
                "language": "python",
                "name": "python3"
            },
            "language_info": { "name": "python", "version": "3.12.0" }
        },
        "nbformat": 4,
        "nbformat_minor": 5
    });
    let mut text = serde_json::to_string_pretty(&notebook).unwrap();
    text.push('\n');
    write_bytes(world, &path, text.as_bytes());
}

fn read_built(world: &mut SiteWorld, path: &str) -> String {
    let file = world.out_dir().join(path);
    std::fs::read_to_string(&file)
        .unwrap_or_else(|e| panic!("cannot read the built file {path:?}: {e}"))
}

/// Whether `name` matches `pattern`, where `*` matches any run of characters.
fn wildcard(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let (first, rest) = (parts[0], &parts[1..]);
    let Some(mut left) = name.strip_prefix(first) else {
        return false;
    };
    let Some((last, middle)) = rest.split_last() else {
        return left.is_empty();
    };
    for part in middle {
        match left.find(part) {
            Some(at) => left = &left[at + part.len()..],
            None => return false,
        }
    }
    left.ends_with(last)
}

/// The names of the files directly in a built directory, sorted.
fn file_names(world: &mut SiteWorld, dir: &str) -> Vec<String> {
    let path = world.out_dir().join(dir);
    let entries = std::fs::read_dir(&path)
        .unwrap_or_else(|e| panic!("cannot read the built directory {dir:?}: {e}"));
    let mut names: Vec<String> = entries
        .map(|e| e.unwrap())
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[then(expr = "the built directory {string} holds {int} file(s) named {string}")]
fn directory_holds(world: &mut SiteWorld, dir: String, count: usize, pattern: String) {
    let names = file_names(world, &dir);
    let found: Vec<&String> = names.iter().filter(|n| wildcard(&pattern, n)).collect();
    assert_eq!(
        found.len(),
        count,
        "{dir} should hold {count} file(s) named {pattern:?}; it holds {names:?}"
    );
}

/// The `src` of every `<img>` in `html`.
fn image_sources(html: &str) -> Vec<String> {
    let mut sources = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find("<img") {
        rest = &rest[at + 4..];
        let tag = &rest[..rest.find('>').unwrap_or(rest.len())];
        if let Some(start) = tag.find("src=") {
            let value = &tag[start + 4..];
            if let Some(quote) = value.chars().next().filter(|c| matches!(c, '"' | '\'')) {
                let value = &value[1..];
                if let Some(end) = value.find(quote) {
                    sources.push(value[..end].to_owned());
                }
            }
        }
    }
    sources
}

#[then(expr = "the built file {string} shows an image whose file exists")]
fn shows_existing_image(world: &mut SiteWorld, page: String) {
    let html = read_built(world, &page);
    let out = world.out_dir();
    let dir = std::path::Path::new(&page).parent().unwrap_or("".as_ref());
    let local: Vec<String> = image_sources(&html)
        .into_iter()
        .filter(|s| !s.contains("://") && !s.starts_with("data:") && !s.starts_with("//"))
        .collect();
    assert!(
        !local.is_empty(),
        "{page} has no <img> with a local src:\n{html}"
    );
    for src in local {
        let src = src.split(['?', '#']).next().unwrap();
        let file = match src.strip_prefix('/') {
            Some(rooted) => out.join(rooted),
            None => out.join(dir).join(src),
        };
        assert!(
            file.is_file(),
            "{page} shows {src:?}, but {} is not a file",
            file.display()
        );
    }
}

#[then(expr = "the built file {string} does not contain {string}")]
fn built_file_lacks(world: &mut SiteWorld, path: String, text: String) {
    let actual = read_built(world, &path);
    assert!(!actual.contains(&text), "{text:?} is in {path}:\n{actual}");
}

#[then(expr = "the built file {string} contains no escape characters")]
fn built_file_has_no_escapes(world: &mut SiteWorld, path: String) {
    let actual = read_built(world, &path);
    assert!(
        !actual.contains('\u{1b}'),
        "{path} has a terminal escape character:\n{actual:?}"
    );
}

fn names_key(dir: &str) -> String {
    format!("file names: {dir}")
}

#[given(expr = "the names of the files in the built directory {string} are remembered")]
#[when(expr = "the names of the files in the built directory {string} are remembered")]
fn remember_names(world: &mut SiteWorld, dir: String) {
    let names = file_names(world, &dir).join("\n");
    world.remembered.insert(names_key(&dir), names);
}

#[then(expr = "the built directory {string} has the same file names")]
fn same_names(world: &mut SiteWorld, dir: String) {
    let before = world
        .remembered
        .get(&names_key(&dir))
        .unwrap_or_else(|| panic!("the file names of {dir:?} were never remembered"))
        .clone();
    let now = file_names(world, &dir).join("\n");
    assert_eq!(now, before, "the file names in {dir} changed");
}

#[then(expr = "the error output does not say {string}")]
fn stderr_lacks(world: &mut SiteWorld, text: String) {
    let output = world.output.as_ref().expect("no command was run");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(!err.contains(&text), "{text:?} is in:\n{err}");
}

#[when(expr = "the files named {string} in the built directory {string} are removed")]
fn remove_named(world: &mut SiteWorld, pattern: String, dir: String) {
    let names: Vec<String> = file_names(world, &dir)
        .into_iter()
        .filter(|n| wildcard(&pattern, n))
        .collect();
    assert!(!names.is_empty(), "no file in {dir} is named {pattern:?}");
    let path = world.out_dir().join(&dir);
    for name in names {
        std::fs::remove_file(path.join(name)).unwrap();
    }
}
