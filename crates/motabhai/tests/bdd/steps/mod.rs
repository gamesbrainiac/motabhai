//! Step definitions, grouped by what they act on.

mod admin_notebooks;
pub mod browser;
mod browser_drafts;
mod browser_editor;
mod browser_layout;
mod browser_notebook;
mod browser_slash;
mod build;
mod build_execute;
mod cli;
pub mod deploy;
mod editing;
mod images;
pub mod jupyter;
mod notebook_render;
mod notebook_save;
mod notebooks;
mod project;
mod queries;
mod records;
mod render;
pub mod serve;
mod site;
pub mod tailwind;

use cucumber::gherkin::Step;
use motabhai_core::Value;
use motabhai_core::jiff::civil;

/// The doc string attached to a step, without the leading newline some
/// Gherkin parsers keep.
fn docstring(step: &Step) -> String {
    let text = step
        .docstring
        .as_deref()
        .expect("this step needs a doc string");
    text.strip_prefix('\n').unwrap_or(text).to_owned()
}

/// The rows of a step's data table, skipping the header row when `header` is
/// set.
fn rows(step: &Step, header: bool) -> Vec<Vec<String>> {
    let table = step.table.as_ref().expect("this step needs a data table");
    table
        .rows
        .iter()
        .skip(usize::from(header))
        .cloned()
        .collect()
}

/// The first column of a step's data table, with no header row.
fn column(step: &Step) -> Vec<String> {
    rows(step, false)
        .into_iter()
        .map(|r| r[0].clone())
        .collect()
}

/// Parses a value written as a TOML literal, as in front matter: `"text"`,
/// `42`, `1.5`, `true`, `2026-11-29`, `["a", "b"]`.
fn value(literal: &str) -> Value {
    let doc: toml::Table = toml::from_str(&format!("v = {literal}"))
        .unwrap_or_else(|e| panic!("{literal:?} is not a TOML literal: {e}"));
    match &doc["v"] {
        toml::Value::String(s) => Value::from(s.as_str()),
        toml::Value::Integer(i) => Value::from(*i),
        toml::Value::Float(f) => Value::from(*f),
        toml::Value::Boolean(b) => Value::from(*b),
        toml::Value::Datetime(dt) => {
            let d = dt.date.expect("only dates are supported in steps");
            let date = civil::Date::new(
                i16::try_from(d.year).unwrap(),
                i8::try_from(d.month).unwrap(),
                i8::try_from(d.day).unwrap(),
            )
            .unwrap();
            match dt.time {
                None => Value::Date(date),
                Some(t) => Value::DateTime(motabhai_core::field::DateTime::new(
                    date.at(
                        i8::try_from(t.hour).unwrap(),
                        i8::try_from(t.minute).unwrap(),
                        i8::try_from(t.second.unwrap_or(0)).unwrap(),
                        0,
                    ),
                    None,
                )),
            }
        }
        toml::Value::Array(items) => Value::List(
            items
                .iter()
                .map(|i| i.as_str().expect("lists must hold strings").to_owned())
                .collect(),
        ),
        toml::Value::Table(_) => panic!("tables are not field values"),
    }
}

/// Whether two values are equal under the engine's own comparison, so the
/// string-like variants compare equal to a plain string.
fn same(actual: &Value, expected: &Value) -> bool {
    actual
        .compare(expected)
        .is_some_and(std::cmp::Ordering::is_eq)
}
