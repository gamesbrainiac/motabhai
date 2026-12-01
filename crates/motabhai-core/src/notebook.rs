//! Jupyter notebooks (`.ipynb`, version 4) as a lossless document.
//!
//! A [`Notebook`] keeps the parsed JSON tree as it was read and offers typed
//! views over it ([`Notebook::cells`], [`Cell`], [`Output`]) and mutations
//! that edit the tree in place, so keys motabhai does not know survive a
//! save untouched. [`Notebook`]'s `Display` (and so `to_string()`) writes the
//! notebook as Jupyter does: one-space indentation, non-ASCII characters
//! unescaped, keys in the order they were read, and a final newline. A file
//! Jupyter wrote is therefore written back byte for byte, and an edit
//! changes only the lines it touches.
//!
//! Sources set through this module are stored as lists of lines, split the
//! way Jupyter splits them; values that were not touched keep their form.
//!
//! Out-of-date outputs are recorded on a code cell as
//! `metadata.motabhai.stale_at`, the cell's `execution_count` when its
//! source was changed, and `metadata.motabhai.stale_outputs`, a
//! [`fingerprint`] of its outputs then. The cell is out of date while both
//! still hold: the count is the same and the outputs are the ones that were
//! there. Running it in any tool changes one or the other ("Restart & Run
//! All" can give the same count, but not the same outputs, unless the code
//! prints exactly what it printed before), which clears the state. A record
//! without the fingerprint is compared by the count alone.

use std::collections::HashSet;
use std::fmt;
use std::hash::{BuildHasher, Hasher};
use std::io;

use serde::Serialize;
use serde_json::ser::{Formatter, PrettyFormatter};
use serde_json::{Map, Value};

use crate::error::{SourceDiagnostic, SourceFile};

/// The key under a notebook's or a cell's `metadata` that motabhai owns.
const MOTABHAI_KEY: &str = "motabhai";

/// The key under a cell's `metadata.motabhai` recording out-of-date outputs.
const STALE_KEY: &str = "stale_at";

/// The key under a cell's `metadata.motabhai` holding the fingerprint of
/// the outputs that were out of date.
const STALE_OUTPUTS_KEY: &str = "stale_outputs";

/// A short, stable fingerprint of `bytes`: 16 hex digits of FNV-1a (64
/// bits). It is the same on every machine and in every release, which
/// `std`'s hashers do not promise, and it needs no dependency. It detects
/// change; it does not defend against anyone choosing colliding input.
#[must_use]
pub fn fingerprint(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// The [`fingerprint`] of a code cell's outputs: of their compact JSON.
fn outputs_fingerprint(cell: &Map<String, Value>) -> String {
    let outputs = cell.get("outputs").unwrap_or(&Value::Null);
    fingerprint(outputs.to_string().as_bytes())
}

/// The first notebook minor version whose cells have ids.
const FIRST_MINOR_WITH_IDS: u64 = 5;

/// Why a text is not a notebook motabhai can read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum NotebookError {
    /// The text is not JSON.
    #[error("the notebook is not valid JSON: {message}")]
    Syntax {
        /// What the JSON parser reported, without its position.
        message: String,
        /// The 1-based line of the problem.
        line: usize,
        /// The 1-based column of the problem, in bytes, as `serde_json`
        /// reports it (0 at the very end of the text).
        column: usize,
    },

    /// The JSON does not have the shape of a version 4 notebook.
    #[error("the notebook is not valid: {message}")]
    Shape {
        /// What is wrong, such as "cell 2 has no `cell_type`".
        message: String,
    },

    /// The notebook's `nbformat` is not 4.
    #[error("the notebook is format version {found}, but only version 4 notebooks can be read")]
    Version {
        /// The `nbformat` value, as JSON.
        found: String,
    },
}

impl NotebookError {
    /// The diagnostic code: `motabhai::content::invalid_notebook` or
    /// `motabhai::content::unsupported_notebook_version`.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Syntax { .. } | Self::Shape { .. } => "motabhai::content::invalid_notebook",
            Self::Version { .. } => "motabhai::content::unsupported_notebook_version",
        }
    }

    /// The 1-based line and column of a JSON syntax error.
    #[must_use]
    pub fn line_column(&self) -> Option<(usize, usize)> {
        match self {
            Self::Syntax { line, column, .. } => Some((*line, *column)),
            _ => None,
        }
    }

    /// Turns the error into a diagnostic pointing into `file`, the file the
    /// notebook was parsed from. A syntax error points at its position; the
    /// others concern the file as a whole.
    #[must_use]
    pub fn diagnostic(&self, file: &SourceFile) -> SourceDiagnostic {
        let span = self
            .line_column()
            .map(|(line, column)| span_at(file.text(), line, column));
        let diagnostic = file.error(self.code(), span, self.to_string());
        match self {
            Self::Syntax { .. } => diagnostic.with_label("here"),
            Self::Shape { .. } => diagnostic.with_help(
                "a notebook is a Jupyter version 4 file; open it in Jupyter to repair it",
            ),
            Self::Version { .. } => diagnostic.with_help(
                "open the notebook in Jupyter and save it, which upgrades it to version 4",
            ),
        }
    }

    fn shape(message: impl Into<String>) -> Self {
        Self::Shape {
            message: message.into(),
        }
    }
}

/// The byte range of the character at a `serde_json` line and column.
fn span_at(text: &str, line: usize, column: usize) -> std::ops::Range<usize> {
    let line_start = text
        .split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum::<usize>();
    let mut at = (line_start + column.saturating_sub(1)).min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let len = text[at..].chars().next().map_or(0, char::len_utf8);
    at..at + len
}

/// The kind of a cell: its `cell_type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CellKind {
    /// A Markdown cell.
    Markdown,
    /// A code cell, which may have outputs.
    Code,
    /// A raw cell, passed through by Jupyter without rendering.
    Raw,
}

impl CellKind {
    /// The `cell_type` string: `markdown`, `code` or `raw`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Markdown => "markdown",
            Self::Code => "code",
            Self::Raw => "raw",
        }
    }

    /// The kind with the `cell_type` string `name`, if it is one.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "markdown" => Some(Self::Markdown),
            "code" => Some(Self::Code),
            "raw" => Some(Self::Raw),
            _ => None,
        }
    }
}

impl fmt::Display for CellKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One entry of the plan given to [`Notebook::rebuild_cells`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellPlan {
    /// The cell at this index in the notebook before the rebuild, unchanged.
    Existing(usize),
    /// A new, empty cell of this kind.
    New(CellKind),
}

/// A Jupyter notebook, version 4, kept as the JSON it was read from.
///
/// The cells are validated when the notebook is parsed and kept valid by
/// the mutations, so the views never fail.
#[derive(Debug, Clone, PartialEq)]
pub struct Notebook {
    root: Map<String, Value>,
}

impl Notebook {
    /// Parses a notebook, checking that it is JSON, that its `nbformat` is 4
    /// and that each cell has a known `cell_type` and a `source` that is a
    /// string or a list of strings.
    pub fn parse(text: &str) -> Result<Self, NotebookError> {
        let value: Value = serde_json::from_str(text).map_err(|error| {
            let full = error.to_string();
            let message = full
                .rsplit_once(" at line ")
                .map_or(full.as_str(), |(message, _)| message)
                .to_owned();
            NotebookError::Syntax {
                message,
                line: error.line(),
                column: error.column(),
            }
        })?;
        let Value::Object(root) = value else {
            return Err(NotebookError::shape("the file is not a JSON object"));
        };
        match root.get("nbformat") {
            None => return Err(NotebookError::shape("it has no `nbformat`")),
            Some(found) if found.as_u64() != Some(4) => {
                return Err(NotebookError::Version {
                    found: found.to_string(),
                });
            }
            Some(_) => {}
        }
        if let Some(minor) = root.get("nbformat_minor")
            && minor.as_u64().is_none()
        {
            return Err(NotebookError::shape(
                "its `nbformat_minor` is not a whole number",
            ));
        }
        if let Some(metadata) = root.get("metadata")
            && !metadata.is_object()
        {
            return Err(NotebookError::shape("its `metadata` is not an object"));
        }
        let Some(cells) = root.get("cells") else {
            return Err(NotebookError::shape("it has no `cells`"));
        };
        let Some(cells) = cells.as_array() else {
            return Err(NotebookError::shape("its `cells` is not a list"));
        };
        for (index, cell) in cells.iter().enumerate() {
            check_cell(index + 1, cell)?;
        }
        Ok(Self { root })
    }

    /// A new notebook for the kernel `kernel` running `language`: version
    /// 4.5, with one empty Markdown cell.
    #[must_use]
    pub fn blank(kernel: &str, language: &str) -> Self {
        let mut kernelspec = Map::new();
        kernelspec.insert("display_name".to_owned(), kernel.into());
        kernelspec.insert("language".to_owned(), language.into());
        kernelspec.insert("name".to_owned(), kernel.into());
        let mut language_info = Map::new();
        language_info.insert("name".to_owned(), language.into());
        let mut metadata = Map::new();
        metadata.insert("kernelspec".to_owned(), Value::Object(kernelspec));
        metadata.insert("language_info".to_owned(), Value::Object(language_info));
        let mut root = Map::new();
        root.insert("cells".to_owned(), Value::Array(Vec::new()));
        root.insert("metadata".to_owned(), Value::Object(metadata));
        root.insert("nbformat".to_owned(), 4.into());
        root.insert("nbformat_minor".to_owned(), 5.into());
        let mut notebook = Self { root };
        notebook.insert_cell(0, CellKind::Markdown);
        notebook
    }

    /// The whole notebook as JSON.
    #[must_use]
    pub fn json(&self) -> &Map<String, Value> {
        &self.root
    }

    /// The notebook's `nbformat_minor`, 0 when it has none.
    #[must_use]
    pub fn nbformat_minor(&self) -> u64 {
        self.root
            .get("nbformat_minor")
            .and_then(Value::as_u64)
            .unwrap_or(0)
    }

    /// The notebook-level `metadata`, if it has any.
    #[must_use]
    pub fn metadata(&self) -> Option<&Map<String, Value>> {
        self.root.get("metadata").and_then(Value::as_object)
    }

    /// The programming language of the code cells: `language_info.name`,
    /// else `kernelspec.language` from the metadata.
    #[must_use]
    pub fn language(&self) -> Option<&str> {
        let metadata = self.metadata()?;
        let from = |table: &str, key: &str| {
            metadata
                .get(table)
                .and_then(|table| table.get(key))
                .and_then(Value::as_str)
        };
        from("language_info", "name").or_else(|| from("kernelspec", "language"))
    }

    /// The object at `metadata.motabhai`, where a notebook record's fields
    /// live. `None` when the key is missing or is not an object; look at
    /// [`Notebook::metadata`] to tell those apart.
    #[must_use]
    pub fn motabhai_metadata(&self) -> Option<&Map<String, Value>> {
        self.metadata()?.get(MOTABHAI_KEY)?.as_object()
    }

    /// Replaces the object at `metadata.motabhai`. An empty object removes
    /// the key.
    pub fn set_motabhai_metadata(&mut self, fields: Map<String, Value>) {
        if fields.is_empty() {
            if let Some(Value::Object(metadata)) = self.root.get_mut("metadata") {
                metadata.shift_remove(MOTABHAI_KEY);
            }
            return;
        }
        if !matches!(self.root.get("metadata"), Some(Value::Object(_))) {
            insert_key(&mut self.root, "metadata", Value::Object(Map::new()));
        }
        if let Some(Value::Object(metadata)) = self.root.get_mut("metadata") {
            insert_key(metadata, MOTABHAI_KEY, Value::Object(fields));
        }
    }

    /// The number of cells.
    #[must_use]
    pub fn cell_count(&self) -> usize {
        self.cell_values().len()
    }

    /// The cells, in order.
    pub fn cells(&self) -> impl ExactSizeIterator<Item = Cell<'_>> {
        self.cell_values().iter().map(Cell::new)
    }

    /// The cell at `index`, if there is one.
    #[must_use]
    pub fn cell(&self, index: usize) -> Option<Cell<'_>> {
        self.cell_values().get(index).map(Cell::new)
    }

    /// Sets the source of the cell at `index`, stored as a list of lines.
    ///
    /// # Panics
    ///
    /// If there is no cell at `index`.
    pub fn set_source(&mut self, index: usize, source: &str) {
        let cell = self.cell_mut(index);
        insert_key(cell, "source", split_source(source));
    }

    /// Replaces the outputs and execution count of the code cell at
    /// `index` with `outputs` (as [`check_outputs`] accepts them) and
    /// `count`, written as Jupyter writes them (stream text and text
    /// values as lists of lines, keys sorted), and removes the cell's
    /// out-of-date record. Does nothing for other kinds of cell.
    ///
    /// # Panics
    ///
    /// If there is no cell at `index`.
    pub fn set_outputs(&mut self, index: usize, outputs: Vec<Value>, count: Option<u64>) {
        let cell = self.cell_mut(index);
        if cell_kind(cell) != CellKind::Code {
            return;
        }
        let count = count.map_or(Value::Null, Value::from);
        let outputs = outputs
            .into_iter()
            .map(|output| stored_output(output, &count))
            .collect();
        insert_key(cell, "execution_count", count);
        insert_key(cell, "outputs", Value::Array(outputs));
        remove_stale(cell);
    }

    /// Inserts a new, empty cell of `kind` at `index`, giving it a unique id
    /// when the notebook's version has cell ids.
    ///
    /// # Panics
    ///
    /// If `index` is greater than the number of cells.
    pub fn insert_cell(&mut self, index: usize, kind: CellKind) {
        let id = self.uses_ids().then(|| self.fresh_id(&HashSet::new()));
        let cell = new_cell(kind, id);
        self.cell_values_mut().insert(index, cell);
    }

    /// Removes the cell at `index`.
    ///
    /// # Panics
    ///
    /// If there is no cell at `index`.
    pub fn remove_cell(&mut self, index: usize) {
        self.cell_values_mut().remove(index);
    }

    /// Moves the cell at `from` so that it ends up at index `to`.
    ///
    /// # Panics
    ///
    /// If either index is out of range.
    pub fn move_cell(&mut self, from: usize, to: usize) {
        let cells = self.cell_values_mut();
        let cell = cells.remove(from);
        cells.insert(to, cell);
    }

    /// Changes the kind of the cell at `index`, keeping its source, id and
    /// metadata. A cell that stops being code loses its outputs, execution
    /// count and out-of-date record; a cell that becomes code gets no
    /// outputs and no execution count, and loses its attachments, which
    /// only Markdown and raw cells may have.
    ///
    /// # Panics
    ///
    /// If there is no cell at `index`.
    pub fn set_kind(&mut self, index: usize, kind: CellKind) {
        let cell = self.cell_mut(index);
        let was = cell_kind(cell);
        insert_key(cell, "cell_type", kind.as_str().into());
        if was == kind {
            return;
        }
        if kind == CellKind::Code {
            cell.shift_remove("attachments");
            insert_key(cell, "execution_count", Value::Null);
            insert_key(cell, "outputs", Value::Array(Vec::new()));
        } else if was == CellKind::Code {
            cell.shift_remove("execution_count");
            cell.shift_remove("outputs");
            remove_stale(cell);
        }
    }

    /// The cell at `index` as JSON, to keep or copy as it is.
    ///
    /// # Panics
    ///
    /// If there is no cell at `index`.
    #[must_use]
    pub fn cell_json(&self, index: usize) -> &Value {
        &self.cell_values()[index]
    }

    /// Replaces the cells with those `plan` lists: existing cells by their
    /// index before the rebuild, and new empty cells by kind. New cells, and
    /// second copies of an existing cell, get ids that no other cell has
    /// when the notebook's version has cell ids.
    ///
    /// # Panics
    ///
    /// If an [`CellPlan::Existing`] index is out of range.
    pub fn rebuild_cells(&mut self, plan: impl IntoIterator<Item = CellPlan>) {
        let old = std::mem::take(self.cell_values_mut());
        let uses_ids = self.uses_ids();
        let mut taken: HashSet<String> = old
            .iter()
            .filter_map(|cell| cell.get("id")?.as_str().map(str::to_owned))
            .collect();
        let mut used = vec![false; old.len()];
        let mut cells = Vec::new();
        for entry in plan {
            let cell = match entry {
                CellPlan::Existing(index) => {
                    let mut cell = old[index].clone();
                    if std::mem::replace(&mut used[index], true)
                        && uses_ids
                        && let Value::Object(map) = &mut cell
                    {
                        let id = self.fresh_id(&taken);
                        taken.insert(id.clone());
                        insert_key(map, "id", id.into());
                    }
                    cell
                }
                CellPlan::New(kind) => {
                    let id = uses_ids.then(|| {
                        let id = self.fresh_id(&taken);
                        taken.insert(id.clone());
                        id
                    });
                    new_cell(kind, id)
                }
            };
            cells.push(cell);
        }
        *self.cell_values_mut() = cells;
    }

    /// Records the outputs of the code cell at `index` as out of date by
    /// setting `metadata.motabhai.stale_at` to its execution count and
    /// `metadata.motabhai.stale_outputs` to the fingerprint of its outputs.
    /// Does nothing for other kinds of cell.
    ///
    /// # Panics
    ///
    /// If there is no cell at `index`.
    pub fn mark_stale(&mut self, index: usize) {
        let cell = self.cell_mut(index);
        if cell_kind(cell) != CellKind::Code {
            return;
        }
        let count = cell.get("execution_count").cloned().unwrap_or(Value::Null);
        let outputs = outputs_fingerprint(cell);
        if !matches!(cell.get("metadata"), Some(Value::Object(_))) {
            insert_key(cell, "metadata", Value::Object(Map::new()));
        }
        let Some(Value::Object(metadata)) = cell.get_mut("metadata") else {
            unreachable!("the cell's metadata was just made an object");
        };
        if !matches!(metadata.get(MOTABHAI_KEY), Some(Value::Object(_))) {
            insert_key(metadata, MOTABHAI_KEY, Value::Object(Map::new()));
        }
        if let Some(Value::Object(own)) = metadata.get_mut(MOTABHAI_KEY) {
            insert_key(own, STALE_KEY, count);
            insert_key(own, STALE_OUTPUTS_KEY, outputs.into());
        }
    }

    /// Whether the outputs of the cell at `index` are out of date: it is a
    /// code cell whose `stale_at` record equals its execution count and
    /// whose `stale_outputs` record, when it has one, is the fingerprint of
    /// its outputs.
    ///
    /// # Panics
    ///
    /// If there is no cell at `index`.
    #[must_use]
    pub fn is_stale(&self, index: usize) -> bool {
        let Value::Object(cell) = &self.cell_values()[index] else {
            return false;
        };
        cell_is_stale(cell)
    }

    /// Whether the cell at `index` is code that has never been run: it has
    /// source (other than whitespace) and no outputs.
    ///
    /// # Panics
    ///
    /// If there is no cell at `index`.
    #[must_use]
    pub fn is_not_run(&self, index: usize) -> bool {
        let cell = Cell::new(&self.cell_values()[index]);
        cell.kind() == CellKind::Code
            && !cell.source().trim().is_empty()
            && cell.outputs_json().is_empty()
    }

    /// Removes out-of-date records (`stale_at`, `stale_outputs`) that no
    /// longer apply because the cell has been run since (or is not code),
    /// and a cell's `metadata.motabhai` left empty by that.
    pub fn clear_leftover_stale(&mut self) {
        for cell in self.cell_values_mut() {
            if let Value::Object(cell) = cell
                && !cell_is_stale(cell)
            {
                remove_stale(cell);
            }
        }
    }

    /// The number of code cells whose outputs are out of date or that have
    /// never been run.
    #[must_use]
    pub fn unfinished_cells(&self) -> usize {
        (0..self.cell_count())
            .filter(|&index| self.is_stale(index) || self.is_not_run(index))
            .count()
    }

    fn cell_values(&self) -> &Vec<Value> {
        match self.root.get("cells") {
            Some(Value::Array(cells)) => cells,
            _ => unreachable!("a parsed notebook has a list of cells"),
        }
    }

    fn cell_values_mut(&mut self) -> &mut Vec<Value> {
        match self.root.get_mut("cells") {
            Some(Value::Array(cells)) => cells,
            _ => unreachable!("a parsed notebook has a list of cells"),
        }
    }

    fn cell_mut(&mut self, index: usize) -> &mut Map<String, Value> {
        match &mut self.cell_values_mut()[index] {
            Value::Object(cell) => cell,
            _ => unreachable!("a parsed notebook's cells are objects"),
        }
    }

    fn uses_ids(&self) -> bool {
        self.nbformat_minor() >= FIRST_MINOR_WITH_IDS
    }

    /// A random cell id, as Jupyter makes them (8 lowercase hex digits),
    /// that no cell has and that is not in `taken`.
    fn fresh_id(&self, taken: &HashSet<String>) -> String {
        let existing: HashSet<&str> = self.cells().filter_map(|cell| cell.id()).collect();
        let random = std::collections::hash_map::RandomState::new();
        let mut counter: u64 = 0;
        loop {
            let mut hasher = random.build_hasher();
            hasher.write_u64(counter);
            counter += 1;
            let id = format!("{:016x}", hasher.finish())[..8].to_owned();
            if !existing.contains(id.as_str()) && !taken.contains(&id) {
                return id;
            }
        }
    }
}

impl fmt::Display for Notebook {
    /// Writes the notebook as Jupyter does, with a final newline.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut bytes = Vec::new();
        let mut serializer =
            serde_json::Serializer::with_formatter(&mut bytes, JupyterFormatter::new());
        self.root
            .serialize(&mut serializer)
            .map_err(|_| fmt::Error)?;
        let text = String::from_utf8(bytes).map_err(|_| fmt::Error)?;
        f.write_str(&text)?;
        f.write_str("\n")
    }
}

/// A view of one cell of a [`Notebook`].
#[derive(Debug, Clone, Copy)]
pub struct Cell<'a> {
    cell: &'a Map<String, Value>,
}

impl<'a> Cell<'a> {
    fn new(value: &'a Value) -> Self {
        match value {
            Value::Object(cell) => Self { cell },
            _ => unreachable!("a parsed notebook's cells are objects"),
        }
    }

    /// The cell as JSON.
    #[must_use]
    pub fn json(&self) -> &'a Map<String, Value> {
        self.cell
    }

    /// The cell's kind.
    #[must_use]
    pub fn kind(&self) -> CellKind {
        cell_kind(self.cell)
    }

    /// The cell's source as one text, joining the list form.
    #[must_use]
    pub fn source(&self) -> String {
        self.cell.get("source").map_or_default(join_text)
    }

    /// The cell's id (notebook version 4.5 and later).
    #[must_use]
    pub fn id(&self) -> Option<&'a str> {
        self.cell.get("id").and_then(Value::as_str)
    }

    /// The cell's `metadata`, if it has any.
    #[must_use]
    pub fn metadata(&self) -> Option<&'a Map<String, Value>> {
        self.cell.get("metadata").and_then(Value::as_object)
    }

    /// The cell's tags, from `metadata.tags`.
    #[must_use]
    pub fn tags(&self) -> Vec<&'a str> {
        self.metadata()
            .and_then(|metadata| metadata.get("tags"))
            .and_then(Value::as_array)
            .map_or_default(|tags| tags.iter().filter_map(Value::as_str).collect())
    }

    /// Whether the cell has the tag `tag`.
    #[must_use]
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags().contains(&tag)
    }

    /// The cell's attachments: file names mapped to objects of MIME types
    /// and base64 data.
    #[must_use]
    pub fn attachments(&self) -> Option<&'a Map<String, Value>> {
        self.cell.get("attachments").and_then(Value::as_object)
    }

    /// The execution count of a code cell that has been run.
    #[must_use]
    pub fn execution_count(&self) -> Option<u64> {
        self.cell.get("execution_count").and_then(Value::as_u64)
    }

    /// The stored outputs of a code cell, in order; none for other kinds.
    pub fn outputs(&self) -> impl ExactSizeIterator<Item = Output<'a>> + use<'a> {
        self.outputs_json().iter().map(|output| Output { output })
    }

    /// The stored outputs as JSON.
    #[must_use]
    pub fn outputs_json(&self) -> &'a [Value] {
        self.cell
            .get("outputs")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }
}

/// A view of one stored output of a code cell.
#[derive(Debug, Clone, Copy)]
pub struct Output<'a> {
    output: &'a Value,
}

impl<'a> Output<'a> {
    /// The output as JSON.
    #[must_use]
    pub fn json(&self) -> &'a Value {
        self.output
    }

    /// The `output_type`: `stream`, `display_data`, `execute_result` or
    /// `error`.
    #[must_use]
    pub fn output_type(&self) -> Option<&'a str> {
        self.output.get("output_type").and_then(Value::as_str)
    }

    /// The stream of a `stream` output: `stdout` or `stderr`.
    #[must_use]
    pub fn name(&self) -> Option<&'a str> {
        self.output.get("name").and_then(Value::as_str)
    }

    /// The text of a `stream` output, joining the list form.
    #[must_use]
    pub fn text(&self) -> Option<String> {
        self.output.get("text").map(join_text)
    }

    /// The MIME bundle of a `display_data` or `execute_result` output.
    #[must_use]
    pub fn data(&self) -> Option<&'a Map<String, Value>> {
        self.output.get("data").and_then(Value::as_object)
    }

    /// The value for `mime` in the MIME bundle, as stored.
    #[must_use]
    pub fn data_value(&self, mime: &str) -> Option<&'a Value> {
        self.data()?.get(mime)
    }

    /// The value for `mime` in the MIME bundle as text, joining the list
    /// form. `None` when it is missing or is not text (such as JSON data).
    #[must_use]
    pub fn data_text(&self, mime: &str) -> Option<String> {
        match self.data_value(mime)? {
            Value::String(text) => Some(text.clone()),
            Value::Array(lines) if lines.iter().all(Value::is_string) => {
                Some(lines.iter().filter_map(Value::as_str).collect())
            }
            _ => None,
        }
    }

    /// The output's `metadata`, if it has any.
    #[must_use]
    pub fn metadata(&self) -> Option<&'a Map<String, Value>> {
        self.output.get("metadata").and_then(Value::as_object)
    }

    /// The execution count of an `execute_result` output.
    #[must_use]
    pub fn execution_count(&self) -> Option<u64> {
        self.output.get("execution_count").and_then(Value::as_u64)
    }

    /// The exception name of an `error` output.
    #[must_use]
    pub fn ename(&self) -> Option<&'a str> {
        self.output.get("ename").and_then(Value::as_str)
    }

    /// The exception value of an `error` output.
    #[must_use]
    pub fn evalue(&self) -> Option<&'a str> {
        self.output.get("evalue").and_then(Value::as_str)
    }

    /// The traceback lines of an `error` output (they may hold ANSI
    /// escapes).
    #[must_use]
    pub fn traceback(&self) -> Vec<&'a str> {
        self.output
            .get("traceback")
            .and_then(Value::as_array)
            .map_or_default(|lines| lines.iter().filter_map(Value::as_str).collect())
    }
}

/// Checks one cell's shape; `number` is 1-based, for messages.
fn check_cell(number: usize, cell: &Value) -> Result<(), NotebookError> {
    let Some(cell) = cell.as_object() else {
        return Err(NotebookError::shape(format!(
            "cell {number} is not an object"
        )));
    };
    match cell.get("cell_type") {
        None => {
            return Err(NotebookError::shape(format!(
                "cell {number} has no `cell_type`"
            )));
        }
        Some(Value::String(name)) if CellKind::from_name(name).is_some() => {}
        Some(other) => {
            return Err(NotebookError::shape(format!(
                "cell {number} has the `cell_type` {other}, not \"markdown\", \"code\" or \"raw\""
            )));
        }
    }
    match cell.get("source") {
        None => {
            return Err(NotebookError::shape(format!(
                "cell {number} has no `source`"
            )));
        }
        Some(Value::String(_)) => {}
        Some(Value::Array(lines)) if lines.iter().all(Value::is_string) => {}
        Some(_) => {
            return Err(NotebookError::shape(format!(
                "the `source` of cell {number} is not a string or a list of strings"
            )));
        }
    }
    if let Some(metadata) = cell.get("metadata")
        && !metadata.is_object()
    {
        return Err(NotebookError::shape(format!(
            "the `metadata` of cell {number} is not an object"
        )));
    }
    if let Some(outputs) = cell.get("outputs")
        && !outputs
            .as_array()
            .is_some_and(|outputs| outputs.iter().all(Value::is_object))
    {
        return Err(NotebookError::shape(format!(
            "the `outputs` of cell {number} is not a list of objects"
        )));
    }
    Ok(())
}

/// The kind of a validated cell.
fn cell_kind(cell: &Map<String, Value>) -> CellKind {
    cell.get("cell_type")
        .and_then(Value::as_str)
        .and_then(CellKind::from_name)
        .unwrap_or_else(|| unreachable!("a parsed notebook's cells have a known kind"))
}

fn cell_is_stale(cell: &Map<String, Value>) -> bool {
    if cell_kind(cell) != CellKind::Code {
        return false;
    }
    let stale_at = cell
        .get("metadata")
        .and_then(|metadata| metadata.get(MOTABHAI_KEY))
        .and_then(|own| own.get(STALE_KEY));
    let count = cell.get("execution_count").unwrap_or(&Value::Null);
    if stale_at != Some(count) {
        return false;
    }
    let recorded = cell
        .get("metadata")
        .and_then(|metadata| metadata.get(MOTABHAI_KEY))
        .and_then(|own| own.get(STALE_OUTPUTS_KEY));
    match recorded {
        // Written by nothing released, but readable: the count decides.
        None => true,
        Some(Value::String(recorded)) => *recorded == outputs_fingerprint(cell),
        Some(_) => false,
    }
}

/// Removes a cell's `metadata.motabhai.stale_at` and `stale_outputs`, and
/// `metadata.motabhai` if that leaves it empty.
fn remove_stale(cell: &mut Map<String, Value>) {
    let Some(Value::Object(metadata)) = cell.get_mut("metadata") else {
        return;
    };
    let Some(Value::Object(own)) = metadata.get_mut(MOTABHAI_KEY) else {
        return;
    };
    let removed = own.shift_remove(STALE_KEY).is_some();
    let removed = own.shift_remove(STALE_OUTPUTS_KEY).is_some() || removed;
    if removed && own.is_empty() {
        metadata.shift_remove(MOTABHAI_KEY);
    }
}

/// The most bytes of outputs (as compact JSON) that one notebook may be
/// given by a save.
pub const MAX_OUTPUTS_BYTES: usize = 20 * 1024 * 1024;

/// Checks that `outputs` can be a code cell's outputs: each is an object
/// whose `output_type` is `stream`, `display_data`, `execute_result` or
/// `error`, with what that type needs (`text` for a stream, `data` for the
/// two that show something, `ename` and `evalue` for an error).
///
/// # Errors
///
/// A description of the first thing wrong, naming the output (from 1).
pub fn check_outputs(outputs: &[Value]) -> Result<(), String> {
    for (i, output) in outputs.iter().enumerate() {
        let n = i + 1;
        let Value::Object(map) = output else {
            return Err(format!("output {n} is not an object"));
        };
        let Some(kind) = map.get("output_type").and_then(Value::as_str) else {
            return Err(format!("output {n} has no output_type"));
        };
        let is_text = |v: Option<&Value>| match v {
            Some(Value::String(_)) => true,
            Some(Value::Array(lines)) => lines.iter().all(Value::is_string),
            _ => false,
        };
        match kind {
            "stream" if !is_text(map.get("text")) => {
                return Err(format!("output {n} is a stream without text"));
            }
            "display_data" | "execute_result"
                if !matches!(map.get("data"), Some(Value::Object(_))) =>
            {
                return Err(format!("output {n} is {kind} without data"));
            }
            "error" if !(is_text(map.get("ename")) && is_text(map.get("evalue"))) => {
                return Err(format!("output {n} is an error without ename and evalue"));
            }
            "stream" | "display_data" | "execute_result" | "error" => {}
            other => {
                return Err(format!(
                    "output {n} has the output_type {other:?}: use stream, display_data, execute_result or error"
                ));
            }
        }
    }
    Ok(())
}

/// An output as a notebook stores it: stream text and the text values of
/// `data` as lists of lines (`text/*`, `application/javascript` and
/// `image/svg+xml`, as nbformat splits them), the metadata and execution
/// count the types that have them need, and every object's keys sorted.
fn stored_output(output: Value, count: &Value) -> Value {
    let Value::Object(mut map) = output else {
        return output;
    };
    let output_type = map
        .get("output_type")
        .and_then(Value::as_str)
        .map(str::to_owned);
    match output_type.as_deref() {
        Some("stream") => {
            if let Some(Value::String(text)) = map.get("text") {
                let lines = split_source(text);
                map.insert("text".to_owned(), lines);
            }
        }
        Some(kind @ ("display_data" | "execute_result")) => {
            if let Some(Value::Object(data)) = map.get_mut("data") {
                for (mime, value) in data.iter_mut() {
                    let text = mime.starts_with("text/")
                        || mime == "application/javascript"
                        || mime == "image/svg+xml";
                    if text && let Value::String(s) = value {
                        *value = split_source(s);
                    }
                }
            }
            if !matches!(map.get("metadata"), Some(Value::Object(_))) {
                map.insert("metadata".to_owned(), Value::Object(Map::new()));
            }
            if kind == "execute_result" && !map.contains_key("execution_count") {
                map.insert("execution_count".to_owned(), count.clone());
            }
        }
        _ => {}
    }
    sorted(Value::Object(map))
}

/// `value` with the keys of every object in it sorted, as Jupyter writes.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> =
                map.into_iter().map(|(k, v)| (k, sorted(v))).collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
}

/// A new, empty cell with its keys in Jupyter's (sorted) order.
fn new_cell(kind: CellKind, id: Option<String>) -> Value {
    let mut cell = Map::new();
    cell.insert("cell_type".to_owned(), kind.as_str().into());
    if kind == CellKind::Code {
        cell.insert("execution_count".to_owned(), Value::Null);
    }
    if let Some(id) = id {
        cell.insert("id".to_owned(), id.into());
    }
    cell.insert("metadata".to_owned(), Value::Object(Map::new()));
    if kind == CellKind::Code {
        cell.insert("outputs".to_owned(), Value::Array(Vec::new()));
    }
    cell.insert("source".to_owned(), Value::Array(Vec::new()));
    Value::Object(cell)
}

/// Sets `key` in `map`: in place when it is there, otherwise before the
/// first key that sorts after it, which keeps a sorted map sorted (Jupyter
/// writes keys sorted).
fn insert_key(map: &mut Map<String, Value>, key: &str, value: Value) {
    if let Some(slot) = map.get_mut(key) {
        *slot = value;
        return;
    }
    let at = map
        .keys()
        .position(|existing| existing.as_str() > key)
        .unwrap_or(map.len());
    map.shift_insert(at, key.to_owned(), value);
}

/// A string, or a list of strings joined, as Jupyter stores multi-line text.
fn join_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect(),
        _ => String::new(),
    }
}

/// Splits text into lines keeping their ends, as Python's
/// `str.splitlines(True)` does, which is how Jupyter stores a source.
fn split_source(text: &str) -> Value {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let is_break = matches!(
            c,
            '\n' | '\r'
                | '\u{0b}'
                | '\u{0c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if !is_break {
            continue;
        }
        let mut end = at + c.len_utf8();
        if c == '\r'
            && let Some(&(next, '\n')) = chars.peek()
        {
            chars.next();
            end = next + 1;
        }
        lines.push(Value::String(text[start..end].to_owned()));
        start = end;
    }
    if start < text.len() {
        lines.push(Value::String(text[start..].to_owned()));
    }
    Value::Array(lines)
}

/// Python's `json.dumps(indent=1, ensure_ascii=False)` style: `serde_json`'s
/// pretty printer with a one-space indent (its string escapes already match
/// Python's), and floats written as Python's `repr` writes them.
struct JupyterFormatter {
    pretty: PrettyFormatter<'static>,
}

impl JupyterFormatter {
    fn new() -> Self {
        Self {
            pretty: PrettyFormatter::with_indent(b" "),
        }
    }
}

impl Formatter for JupyterFormatter {
    fn write_f64<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        writer.write_all(python_float(value).as_bytes())
    }

    fn begin_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.begin_array(writer)
    }

    fn end_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.end_array(writer)
    }

    fn begin_array_value<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.pretty.begin_array_value(writer, first)
    }

    fn end_array_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.end_array_value(writer)
    }

    fn begin_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.begin_object(writer)
    }

    fn end_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.end_object(writer)
    }

    fn begin_object_key<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.pretty.begin_object_key(writer, first)
    }

    fn begin_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.begin_object_value(writer)
    }

    fn end_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.end_object_value(writer)
    }
}

/// A float as Python's `repr` writes it: the shortest digits that read back
/// as the same value, in positional notation with at least one decimal
/// unless the decimal exponent is below -4 or above 15, then as `1.5e-05`
/// or `1e+16`.
fn python_float(value: f64) -> String {
    let (digits, exponent) = shortest_digits(value.abs());
    let sign = if value.is_sign_negative() { "-" } else { "" };
    // The position of the decimal point relative to the digits.
    let point = exponent + 1;
    let count = i64::try_from(digits.len()).unwrap_or(i64::MAX);
    if !(-4 < point && point <= 16) {
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        return format!(
            "{sign}{first}{rest}e{exponent_sign}{:02}",
            exponent.unsigned_abs()
        );
    }
    if point <= 0 {
        let zeros = "0".repeat(usize::try_from(-point).unwrap_or(0));
        format!("{sign}0.{zeros}{digits}")
    } else if point < count {
        let (whole, fraction) = digits.split_at(usize::try_from(point).unwrap_or(0));
        format!("{sign}{whole}.{fraction}")
    } else {
        let zeros = "0".repeat(usize::try_from(point - count).unwrap_or(0));
        format!("{sign}{digits}{zeros}.0")
    }
}

/// The shortest significant digits that read back as `value` (positive or
/// zero), and the decimal exponent of the first one, as Python finds them.
///
/// Rust's `{:e}` finds the same digits except when two candidates are
/// exactly as close to the value: Rust then takes the larger, Python the one
/// ending in an even digit.
fn shortest_digits(value: f64) -> (String, i64) {
    let (digits, exponent) = split_exp(&format!("{value:e}"));
    let count = digits.len();
    // A tie means the value is exactly the digits followed by a 5.
    let (longer, longer_exponent) = split_exp(&format!("{value:.count$e}"));
    if longer_exponent != exponent || !longer.ends_with('5') {
        return (digits, exponent);
    }
    // An f64's decimal expansion has at most 767 significant digits.
    let (exact, _) = split_exp(&format!("{value:.800e}"));
    let exact = exact.trim_end_matches('0');
    if exact != longer {
        return (digits, exponent);
    }
    let lower = &longer[..count];
    let even = if lower.ends_with(['0', '2', '4', '6', '8']) {
        lower.to_owned()
    } else {
        let mut bytes = lower.as_bytes().to_vec();
        let Some(last) = bytes.last_mut() else {
            return (digits, exponent);
        };
        if *last == b'9' {
            // Rounding up would carry into a shorter form; leave it to Rust.
            return (digits, exponent);
        }
        *last += 1;
        String::from_utf8(bytes).unwrap_or_default()
    };
    let (first, rest) = even.split_at(1);
    let reads_back = format!("{first}.{rest}e{exponent}").parse::<f64>() == Ok(value);
    if reads_back {
        (even, exponent)
    } else {
        (digits, exponent)
    }
}

/// Splits Rust's `d.ddde<exp>` form into its digits and exponent.
fn split_exp(text: &str) -> (String, i64) {
    let (mantissa, exponent) = text.split_once('e').unwrap_or((text, "0"));
    let digits = mantissa.chars().filter(char::is_ascii_digit).collect();
    (digits, exponent.parse().unwrap_or(0))
}
