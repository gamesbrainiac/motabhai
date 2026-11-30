//! Listing, reading, writing, creating and deleting the databags of a
//! project: the `databags/*.toml` files that templates read with `bag()`.
//!
//! The admin's databag editor uses this module. Names are checked as plain
//! file names before they touch the file system, and text that is not valid
//! TOML is refused with the position of the error, so a saved databag never
//! breaks the site's build.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// The directory holding databags, relative to the project root.
pub const DATABAGS_DIR: &str = "databags";

/// The error code of a refused databag.
pub const INVALID_DATABAG: &str = "motabhai::admin::invalid_databag";

/// A databag in the list: its name and the top-level keys of its table. A
/// file that does not parse has none and says so in `error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Databag {
    pub name: String,
    pub keys: Vec<String>,
    pub error: Option<String>,
}

/// Why a databag was refused. `line` and `column` (both counted from 1) are
/// where the TOML error is, and `source_line` the text of that line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub code: &'static str,
    pub message: String,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub source_line: Option<String>,
}

impl Problem {
    fn new(message: impl Into<String>) -> Self {
        Self {
            code: INVALID_DATABAG,
            message: message.into(),
            line: None,
            column: None,
            source_line: None,
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.line, self.column) {
            (Some(line), Some(column)) => {
                write!(f, "line {line}, column {column}: {}", self.message)
            }
            _ => f.write_str(&self.message),
        }
    }
}

/// Whether `name` can name a databag: letters, digits, `-` and `_`. A `.`
/// is out because `bag("a.b")` looks up the key `b` of the databag `a`.
#[must_use]
pub fn is_databag_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

fn path_of(root: &Path, name: &str) -> PathBuf {
    root.join(DATABAGS_DIR).join(format!("{name}.toml"))
}

fn check_name(name: &str) -> std::result::Result<(), Problem> {
    if is_databag_name(name) {
        Ok(())
    } else {
        Err(Problem::new(format!(
            "{name:?} is not a databag name: use letters, digits, - and _."
        )))
    }
}

/// The names of the databags of the project at `root`, in order, with their
/// top-level keys.
#[must_use]
pub fn list(root: &Path) -> Vec<Databag> {
    let Ok(entries) = std::fs::read_dir(root.join(DATABAGS_DIR)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(std::result::Result::ok)
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| {
            let file = entry.file_name().to_string_lossy().into_owned();
            file.strip_suffix(".toml")
                .filter(|stem| is_databag_name(stem))
                .map(str::to_owned)
        })
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let parsed = read(root, &name)
                .ok()
                .flatten()
                .map(|text| text.parse::<toml::Table>());
            match parsed {
                Some(Ok(table)) => Databag {
                    name,
                    keys: table.keys().cloned().collect(),
                    error: None,
                },
                Some(Err(error)) => Databag {
                    name,
                    keys: Vec::new(),
                    error: Some(error.message().trim().to_owned()),
                },
                None => Databag {
                    name,
                    keys: Vec::new(),
                    error: Some("The file cannot be read.".to_owned()),
                },
            }
        })
        .collect()
}

/// The text of the databag `name`, or `None` when there is none (or the name
/// is not a databag name).
///
/// # Errors
/// When the file exists and cannot be read.
pub fn read(root: &Path, name: &str) -> Result<Option<String>> {
    if !is_databag_name(name) {
        return Ok(None);
    }
    let path = path_of(root, name);
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io(&path, e)),
    }
}

/// Line endings made `\n` and a final newline added, unless the text is
/// empty. This is the only change made to what was typed.
#[must_use]
pub fn normalise(text: &str) -> String {
    let mut text = text.replace("\r\n", "\n").replace('\r', "\n");
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// Checks that `text` is a TOML table.
fn validate(text: &str) -> std::result::Result<(), Problem> {
    let Err(error) = text.parse::<toml::Table>() else {
        return Ok(());
    };
    let mut problem = Problem::new(error.message().trim().to_owned());
    if let Some(span) = error.span() {
        let start = span.start.min(text.len());
        let before = &text[..start];
        let line = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |at| at + 1);
        problem.line = Some(line);
        problem.column = Some(text[line_start..start].chars().count() + 1);
        problem.source_line = text[line_start..]
            .lines()
            .next()
            .map(str::to_owned)
            .or_else(|| Some(String::new()));
    }
    Err(problem)
}

/// Why a write failed.
#[derive(Debug)]
pub enum WriteError {
    /// The name or the text was refused.
    Refused(Problem),
    /// The file system failed.
    Io(Error),
}

impl From<Problem> for WriteError {
    fn from(problem: Problem) -> Self {
        Self::Refused(problem)
    }
}

/// Writes the databag `name` (which must exist) with `text`.
///
/// # Errors
/// [`WriteError::Refused`] for a name that is not plain, a databag that does
/// not exist, or text that is not valid TOML; [`WriteError::Io`] when the
/// file cannot be written.
pub fn write(root: &Path, name: &str, text: &str) -> std::result::Result<(), WriteError> {
    check_name(name)?;
    let path = path_of(root, name);
    if !path.is_file() {
        return Err(Problem::new(format!("There is no databag {name:?}.")).into());
    }
    let text = normalise(text);
    validate(&text)?;
    std::fs::write(&path, text).map_err(|e| WriteError::Io(Error::io(&path, e)))
}

/// Creates the databag `name`, empty.
///
/// # Errors
/// [`WriteError::Refused`] for a name that is not plain or is taken;
/// [`WriteError::Io`] when the file cannot be written.
pub fn create(root: &Path, name: &str) -> std::result::Result<(), WriteError> {
    check_name(name)?;
    let path = path_of(root, name);
    if path.exists() {
        return Err(Problem::new(format!("There is already a databag {name:?}.")).into());
    }
    let dir = root.join(DATABAGS_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| WriteError::Io(Error::io(&dir, e)))?;
    std::fs::write(&path, "").map_err(|e| WriteError::Io(Error::io(&path, e)))
}

/// Deletes the databag `name`.
///
/// # Errors
/// [`WriteError::Refused`] for a name that is not plain or has no databag;
/// [`WriteError::Io`] when the file cannot be removed.
pub fn delete(root: &Path, name: &str) -> std::result::Result<(), WriteError> {
    check_name(name)?;
    let path = path_of(root, name);
    if !path.is_file() {
        return Err(Problem::new(format!("There is no databag {name:?}.")).into());
    }
    std::fs::remove_file(&path).map_err(|e| WriteError::Io(Error::io(&path, e)))
}

/// The templates that call `bag("<name>")` or `bag("<name>.…")`, as paths
/// relative to the project (`templates/menu.html`), found by a text search of
/// `templates/` and of the templates of the theme in use.
#[must_use]
pub fn users(root: &Path, theme: Option<&str>, name: &str) -> Vec<String> {
    let mut dirs = vec![(root.join("templates"), "templates".to_owned())];
    if let Some(theme) = theme {
        dirs.push((
            root.join("themes").join(theme).join("templates"),
            format!("themes/{theme}/templates"),
        ));
    }
    let mut found = Vec::new();
    for (dir, shown) in dirs {
        let mut files = walk(&dir);
        files.sort();
        for (relative, path) in files {
            if let Ok(text) = std::fs::read_to_string(&path)
                && calls_bag(&text, name)
            {
                found.push(format!("{shown}/{relative}"));
            }
        }
    }
    found
}

/// Whether `text` has `bag(` followed by a quoted `name` that ends there or
/// at a `.`.
fn calls_bag(text: &str, name: &str) -> bool {
    let mut rest = text;
    while let Some(at) = rest.find("bag(") {
        rest = &rest[at + 4..];
        let argument = rest.trim_start();
        let Some(quote) = argument.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            continue;
        };
        let argument = &argument[1..];
        if let Some(after) = argument.strip_prefix(name)
            && after.starts_with([quote, '.'])
        {
            return true;
        }
    }
    false
}

/// Every file under `dir`, as (`/`-separated relative path, path).
fn walk(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    let mut pending = vec![(String::new(), dir.to_path_buf())];
    while let Some((prefix, dir)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(std::result::Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            let relative = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            if path.is_dir() {
                pending.push((relative, path));
            } else {
                files.push((relative, path));
            }
        }
    }
    files
}
