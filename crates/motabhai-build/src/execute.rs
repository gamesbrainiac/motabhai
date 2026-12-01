//! Executing builds: `motabhai build --execute` runs every notebook post
//! through Jupyter's `nbconvert` before the site is rendered.
//!
//! [`run`] finds the notebook files the build would publish (every
//! notebook record that is not hidden, in every language; a translation
//! without a notebook of its own publishes the primary one), checks that
//! the tools they need are there, then executes each one with
//!
//! ```text
//! <jupyter> nbconvert --to notebook --execute --stdout
//!     --ExecutePreprocessor.timeout=<timeout>
//!     --ExecutePreprocessor.kernel_name=<kernel> <file name>
//! ```
//!
//! in the notebook's own directory, `<jupyter>` and `<timeout>` coming from
//! the `[notebook]` table and `<kernel>` from the notebook's
//! `metadata.kernelspec.name` (or `[notebook] kernel`). `--stdout` makes
//! `nbconvert` print the executed notebook instead of writing any file, so
//! nothing under `content/` is written. At most [`PARALLEL`] notebooks run
//! at once, each in its own process.
//!
//! A site without notebook records to execute never calls Jupyter, not even
//! to check that it is there.
//!
//! # What is checked first
//!
//! Before anything runs: that the program runs at all
//! (`motabhai::notebook::jupyter_not_found`), that `nbconvert --version`
//! succeeds (`motabhai::notebook::nbconvert_not_found`), and that every
//! kernel a notebook needs is listed by `kernelspec list --json`
//! (`motabhai::notebook::kernel_not_installed`). Every problem is reported
//! together, each naming the notebook files that need what is missing.
//!
//! # Failures
//!
//! Every notebook is executed, and every failure reported, before the build
//! gives up. `nbconvert` stops a notebook at its first failing cell (cells
//! tagged `raises-exception` may fail: `nbconvert` keeps their error as an
//! output and goes on) and prints the error to its standard error, which is
//! read to name the cell:
//!
//! - `CellExecutionError` (`motabhai::notebook::execution_failed`): the
//!   message quotes the failing cell's source between two lines of dashes,
//!   then the traceback, whose last line is the error's name and message.
//!   The cell is the code cell with that source; when several have it, the
//!   kernel's execution count (`In[n]` in an `IPython` traceback: the n-th
//!   code cell that has any source, since empty ones are not sent) picks
//!   between them.
//! - `CellTimeoutError` (`motabhai::notebook::timeout`): `nbconvert`
//!   interrupts the cell, shuts the kernel down and quotes the cell's
//!   source (only when it is short) as a preview.
//! - Anything else: `execution_failed` with the end of the standard error.
//!
//! Cells are numbered from 1 among all the notebook's cells, as the admin
//! numbers them.
//!
//! # What is published
//!
//! The source notebook with each code cell's outputs and execution count
//! replaced by the executed one's, so that the text differs from the file
//! only where the outputs do: incremental builds compare record texts, and
//! `nbconvert` also adds cell ids and timings that change on every run.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use motabhai_core::notebook::{CellKind, Notebook};
use motabhai_core::{Database, Error, Format, Project, Result, SourceFile};

/// The most notebooks executed at once.
pub const PARALLEL: usize = 4;

/// The tag that lets a cell fail without failing the build.
const RAISES_EXCEPTION: &str = "raises-exception";

/// How many lines of `nbconvert`'s standard error an unexplained failure
/// shows.
const TAIL_LINES: usize = 20;

/// One notebook file to execute.
struct Job {
    /// The file as loaded.
    file: SourceFile,
    /// Its path from the project root, with `/`.
    name: String,
    /// The kernel to run it with.
    kernel: String,
}

/// Executes every notebook file `db` would publish, returning each file
/// with the text to build it from in place of what is on disk (for
/// [`Database::load_with_files`]). Returns nothing, and runs nothing, when
/// there are no notebook records to build.
///
/// # Errors
///
/// The problems described in the [module docs](self), all of them.
pub fn run(project: &Project, db: &Database) -> Result<Vec<(PathBuf, String)>> {
    let jobs = jobs(project, db);
    if jobs.is_empty() {
        return Ok(Vec::new());
    }
    let config = &db.config().notebook;
    let program = config.jupyter.as_str();
    let path = config.program(project.root());
    Error::from_many(preflight(program, &path, &jobs))?;

    let results: Vec<Mutex<Option<Result<String>>>> =
        jobs.iter().map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..PARALLEL.min(jobs.len()) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(i) else {
                        break;
                    };
                    let result = execute(program, &path, config.timeout, job);
                    if let Ok(mut slot) = results[i].lock() {
                        *slot = Some(result);
                    }
                }
            });
        }
    });

    let mut executed = Vec::with_capacity(jobs.len());
    let mut errors = Vec::new();
    for (job, result) in jobs.iter().zip(results) {
        match result.into_inner().ok().flatten() {
            Some(Ok(text)) => executed.push((job.file.path().to_path_buf(), text)),
            Some(Err(e)) => errors.push(e),
            None => errors.push(problem(
                job,
                "motabhai::notebook::execution_failed",
                format!("{}: the notebook was not executed", job.name),
            )),
        }
    }
    Error::from_many(errors)?;
    Ok(executed)
}

/// The notebook files to execute, once each, in the order of the records.
fn jobs(project: &Project, db: &Database) -> Vec<Job> {
    let default_kernel = &db.config().notebook.kernel;
    let mut jobs: Vec<Job> = Vec::new();
    for record in db.records().filter(|r| !r.is_hidden()) {
        if record.format() != Format::Notebook {
            continue;
        }
        let file = record.alt_source().unwrap_or_else(|| record.source());
        if jobs.iter().any(|j| j.file.path() == file.path()) {
            continue;
        }
        let kernel = Notebook::parse(file.text())
            .ok()
            .and_then(|nb| kernel_of(&nb).map(str::to_owned))
            .unwrap_or_else(|| default_kernel.clone());
        jobs.push(Job {
            file: file.clone(),
            name: relative(project.root(), file.path()),
            kernel,
        });
    }
    jobs
}

/// The notebook's `metadata.kernelspec.name`, if it has one.
fn kernel_of(notebook: &Notebook) -> Option<&str> {
    notebook
        .metadata()?
        .get("kernelspec")?
        .get("name")?
        .as_str()
        .filter(|name| !name.is_empty())
}

/// `path` from `root`, with `/` between its parts.
fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// The names of `jobs`' files, as a list for a message.
fn names<'a>(jobs: impl IntoIterator<Item = &'a Job>) -> String {
    jobs.into_iter()
        .map(|j| j.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// A problem with `job`'s notebook, reported against its file.
fn problem(job: &Job, code: &'static str, message: String) -> Error {
    job.file.error(code, None, message).into()
}

/// Runs `program` with `args`, its standard input closed.
fn probe(program: &Path, args: &[&str]) -> std::io::Result<Output> {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
}

/// Checks that Jupyter, `nbconvert` and every kernel `jobs` need are there.
/// `program` is the setting, for messages; `path` what it names
/// (`NotebookConfig::program`).
fn preflight(program: &str, path: &Path, jobs: &[Job]) -> Vec<Error> {
    let first = &jobs[0];
    let needed = names(jobs);
    let mut problems = Vec::new();
    match probe(path, &["nbconvert", "--version"]) {
        Err(e) => {
            let diagnostic = first
                .file
                .error(
                    "motabhai::notebook::jupyter_not_found",
                    None,
                    format!(
                        "Jupyter was not found: the command `{program}` could not be run\n\
                         ({e})\nneeded by {needed}"
                    ),
                )
                .with_help(
                    "`[notebook] jupyter` in motabhai.toml names the Jupyter program: install \
                     Jupyter with nbconvert, or set it to the path of a `jupyter` program",
                );
            return vec![diagnostic.into()];
        }
        Ok(output) if !output.status.success() => {
            let diagnostic = first
                .file
                .error(
                    "motabhai::notebook::nbconvert_not_found",
                    None,
                    format!(
                        "nbconvert was not found: `{program} nbconvert --version` failed\n\
                         {}\nneeded by {needed}",
                        last_line(&output)
                    ),
                )
                .with_help(
                    "`[notebook] jupyter` in motabhai.toml names the Jupyter program: install \
                     nbconvert for it (`pip install nbconvert`), or name one that has it",
                );
            problems.push(diagnostic.into());
        }
        Ok(_) => {}
    }
    problems.extend(missing_kernels(program, path, jobs));
    problems
}

/// Checks that every kernel `jobs` need is installed.
fn missing_kernels(program: &str, path: &Path, jobs: &[Job]) -> Vec<Error> {
    let kernels = match probe(path, &["kernelspec", "list", "--json"]) {
        Ok(output) if output.status.success() => {
            serde_json::from_slice::<serde_json::Value>(&output.stdout)
                .ok()
                .and_then(|v| {
                    v.get("kernelspecs")?
                        .as_object()
                        .map(|m| m.keys().cloned().collect::<Vec<_>>())
                })
        }
        _ => None,
    };
    let Some(kernels) = kernels else {
        let diagnostic = jobs[0].file.error(
            "motabhai::notebook::kernel_not_installed",
            None,
            format!(
                "the kernels could not be listed: `{program} kernelspec list --json` failed\n\
                 needed by {}",
                names(jobs)
            ),
        );
        return vec![diagnostic.into()];
    };
    let mut problems = Vec::new();
    let mut missing: Vec<&str> = Vec::new();
    for job in jobs {
        if !kernels.contains(&job.kernel) && !missing.contains(&job.kernel.as_str()) {
            missing.push(&job.kernel);
        }
    }
    for kernel in missing {
        let users: Vec<&Job> = jobs.iter().filter(|j| j.kernel == kernel).collect();
        let installed = if kernels.is_empty() {
            "none".to_owned()
        } else {
            kernels.join(", ")
        };
        problems.push(
            users[0]
                .file
                .error(
                    "motabhai::notebook::kernel_not_installed",
                    None,
                    format!(
                        "the kernel `{kernel}` is not installed\nneeded by {}",
                        names(users.iter().copied())
                    ),
                )
                .with_help(format!(
                    "the installed kernels are: {installed}; install `{kernel}` for this \
                     Jupyter, or change the notebook's kernel"
                ))
                .into(),
        );
    }
    problems
}

/// The last non-empty line of a command's standard error, or of its
/// standard output, or how it exited.
fn last_line(output: &Output) -> String {
    [&output.stderr, &output.stdout]
        .into_iter()
        .find_map(|bytes| {
            String::from_utf8_lossy(bytes)
                .lines()
                .rev()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| output.status.to_string())
}

/// The command that runs `program` so that it stops when this process
/// does, however it ends: on Unix, through `sh`, which runs it with its
/// standard input closed and stops it with SIGTERM when its own standard
/// input, a pipe only this process holds, closes. A SIGTERM or SIGKILL
/// sent to `motabhai` alone (not to its process group, as Ctrl-C does)
/// closes that pipe, so `nbconvert` stops, and its kernel, which watches
/// its parent, exits after it. [`run_watched`] holds the pipe.
fn watched(program: &Path) -> Command {
    #[cfg(unix)]
    {
        const SCRIPT: &str = "exec 3<&0 </dev/null\n\
                              \"$@\" 3<&- &\n\
                              child=$!\n\
                              { cat <&3; kill -TERM \"$child\"; } >/dev/null 2>&1 &\n\
                              watcher=$!\n\
                              exec 3<&-\n\
                              wait \"$child\"\n\
                              status=$?\n\
                              kill \"$watcher\" 2>/dev/null\n\
                              exit \"$status\"\n";
        let mut command = Command::new("/bin/sh");
        command.args(["-c", SCRIPT, "sh"]).arg(program);
        command
    }
    #[cfg(not(unix))]
    {
        Command::new(program)
    }
}

/// Runs a command made by [`watched`] to its end, collecting its output,
/// and holding its standard input open until then.
fn run_watched(mut command: Command) -> std::io::Result<Output> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdin = child.stdin.take();
    let read = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    };
    let stdout = read(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    );
    let stderr = read(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    );
    let status = child.wait()?;
    drop(stdin);
    Ok(Output {
        status,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// Executes one notebook, returning the text to publish.
fn execute(program: &str, jupyter: &Path, timeout: u64, job: &Job) -> Result<String> {
    let path = job.file.path();
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path.file_name().unwrap_or(path.as_os_str());
    let mut command = watched(jupyter);
    command
        .args([
            "nbconvert",
            "--to",
            "notebook",
            "--execute",
            "--stdout",
            &format!("--ExecutePreprocessor.timeout={timeout}"),
            &format!("--ExecutePreprocessor.kernel_name={}", job.kernel),
        ])
        .arg(file_name)
        .current_dir(dir);
    let output = run_watched(command);
    let failed = |message: String| {
        problem(
            job,
            "motabhai::notebook::execution_failed",
            format!("{}:\n{message}", job.name),
        )
    };
    let output = output.map_err(|e| failed(format!("`{program} nbconvert` did not start: {e}")))?;
    let source = Notebook::parse(job.file.text()).map_err(|e| failed(e.to_string()))?;
    if !output.status.success() {
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
        return Err(match failure(&stderr, &source) {
            Failure::Cell {
                cell,
                error: (name, message),
            } => {
                let what = if message.is_empty() {
                    name
                } else {
                    format!("{name}: {message}")
                };
                job.file
                    .error(
                        "motabhai::notebook::execution_failed",
                        None,
                        format!("{}: {} raised an error\n{what}", job.name, cell_name(cell)),
                    )
                    .with_help(format!(
                        "fix the cell, or tag it `{RAISES_EXCEPTION}` to publish the error as \
                         its output"
                    ))
                    .into()
            }
            Failure::Timeout { cell } => job
                .file
                .error(
                    "motabhai::notebook::timeout",
                    None,
                    format!(
                        "{}: {} timed out\nit did not finish within {}",
                        job.name,
                        cell_name(cell),
                        seconds(timeout)
                    ),
                )
                .with_help(
                    "each cell may run for `[notebook] timeout` seconds in an executing build; \
                     raise it in motabhai.toml if the cell needs longer",
                )
                .into(),
            Failure::Other => {
                let tail = tail(&stderr);
                failed(format!(
                    "`{program} nbconvert` failed ({}):\n{tail}",
                    output.status
                ))
            }
        });
    }
    let executed = String::from_utf8_lossy(&output.stdout);
    let executed = Notebook::parse(&executed).map_err(|e| {
        failed(format!(
            "`{program} nbconvert` did not print a notebook: {e}"
        ))
    })?;
    Ok(merge(source, &executed).to_string())
}

/// "cell 2", or "a cell" when which one is not known.
fn cell_name(cell: Option<usize>) -> String {
    cell.map_or_else(|| "a cell".to_owned(), |i| format!("cell {}", i + 1))
}

/// "1 second", "30 seconds".
fn seconds(n: u64) -> String {
    if n == 1 {
        "1 second".to_owned()
    } else {
        format!("{n} seconds")
    }
}

/// `source` with the outputs and execution counts of `executed`'s code
/// cells, or `executed` itself if their cells do not line up.
fn merge(mut source: Notebook, executed: &Notebook) -> Notebook {
    let lined_up = source.cell_count() == executed.cell_count()
        && source
            .cells()
            .zip(executed.cells())
            .all(|(a, b)| a.kind() == b.kind());
    if !lined_up {
        return executed.clone();
    }
    for (index, cell) in executed.cells().enumerate() {
        if cell.kind() == CellKind::Code {
            source.set_outputs(index, cell.outputs_json().to_vec(), cell.execution_count());
        }
    }
    source
}

/// What `nbconvert`'s standard error says went wrong.
enum Failure {
    /// A cell raised an error: which cell (an index into all cells), and
    /// the error's name and message.
    Cell {
        cell: Option<usize>,
        error: (String, String),
    },
    /// A cell ran longer than the timeout.
    Timeout { cell: Option<usize> },
    /// Something else.
    Other,
}

/// Reads `stderr` (without colours) for a failing or timed-out cell of
/// `notebook`.
fn failure(stderr: &str, notebook: &Notebook) -> Failure {
    const TIMEOUT: &str = "CellTimeoutError";
    const PREVIEW: &str = "Here is a preview of the cell contents:";
    const ERROR: &str = "CellExecutionError: An error occurred while executing the following cell:";
    if let Some(at) = stderr.find(TIMEOUT) {
        let rest = &stderr[at..];
        let cell = rest
            .find(PREVIEW)
            .and_then(|p| quoted_cell(after_line(&rest[p..]), notebook, None))
            .map(|(cell, _)| cell);
        return Failure::Timeout { cell };
    }
    if let Some(at) = stderr.find(ERROR) {
        let rest = after_line(&stderr[at..]);
        let count = execution_count(rest);
        let (cell, traceback) = match quoted_cell(rest, notebook, count) {
            Some((cell, traceback)) => (Some(cell), traceback),
            None => (count.and_then(|n| nth_run_cell(notebook, n)), rest),
        };
        if let Some(error) = error_line(traceback) {
            return Failure::Cell { cell, error };
        }
    }
    Failure::Other
}

/// `text` after its first line.
fn after_line(text: &str) -> &str {
    text.split_once('\n').map_or("", |(_, rest)| rest)
}

/// Whether `line` is a line of dashes, as `nbclient` puts around a cell's
/// source.
fn is_rule(line: &str) -> bool {
    let line = line.trim_end();
    line.len() >= 3 && line.bytes().all(|b| b == b'-')
}

/// The code cell whose source `text` quotes between two lines of dashes,
/// and the text after the closing line. Since a source may itself hold a
/// line of dashes, each later line of dashes is tried as the closing one.
/// When several code cells have the quoted source, the one the execution
/// count `count` names wins, else the first.
fn quoted_cell<'t>(
    text: &'t str,
    notebook: &Notebook,
    count: Option<u64>,
) -> Option<(usize, &'t str)> {
    let mut lines = text.split_inclusive('\n');
    let opening = lines.next()?;
    if !is_rule(opening) {
        return None;
    }
    let start = opening.len();
    let mut end = start;
    for line in lines {
        if is_rule(line) {
            let quoted = text[start..end].trim();
            let after = &text[end + line.len()..];
            let matching: Vec<usize> = notebook
                .cells()
                .enumerate()
                .filter(|(_, c)| c.kind() == CellKind::Code && !quoted.is_empty())
                .filter(|(_, c)| c.source().trim() == quoted)
                .map(|(i, _)| i)
                .collect();
            if let Some(&first) = matching.first() {
                let by_count = count
                    .and_then(|n| nth_run_cell(notebook, n))
                    .filter(|i| matching.contains(i));
                return Some((by_count.unwrap_or(first), after));
            }
        }
        end += line.len();
    }
    None
}

/// The `n` in the first `In[n]` of an `IPython` traceback.
fn execution_count(text: &str) -> Option<u64> {
    let at = text.find("In[")?;
    let rest = &text[at + 3..];
    let digits = &rest[..rest.find(']')?];
    digits.trim().parse().ok()
}

/// The index of the code cell a fresh kernel gives the execution count
/// `n`: the n-th code cell with any source, since empty ones are not sent
/// to the kernel.
fn nth_run_cell(notebook: &Notebook, n: u64) -> Option<usize> {
    let n = usize::try_from(n).ok()?.checked_sub(1)?;
    notebook
        .cells()
        .enumerate()
        .filter(|(_, c)| c.kind() == CellKind::Code && !c.source().trim().is_empty())
        .nth(n)
        .map(|(i, _)| i)
}

/// The error's name and message from the end of a traceback: the last line
/// shaped `Name: message` (the message running to the end), or a last line
/// that is a bare name.
fn error_line(traceback: &str) -> Option<(String, String)> {
    let lines: Vec<&str> = traceback
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .collect();
    let is_name = |s: &str| {
        let mut chars = s.chars();
        chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
            && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '.')
    };
    for (i, line) in lines.iter().enumerate().rev() {
        if let Some((name, message)) = line.split_once(": ")
            && is_name(name)
        {
            let mut message = message.trim().to_owned();
            for more in &lines[i + 1..] {
                message.push('\n');
                message.push_str(more.trim());
            }
            return Some((name.to_owned(), message));
        }
    }
    let last = lines.last()?.trim();
    is_name(last).then(|| (last.to_owned(), String::new()))
}

/// The last [`TAIL_LINES`] non-empty lines of `text`.
fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n")
}

/// `text` without terminal colour codes (`ESC [ ... letter`).
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}
