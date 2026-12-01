//! The user-facing error type.
//!
//! Every error that can reach the user is a [`miette::Diagnostic`]. Errors that
//! point into a file carry a [`SourceDiagnostic`], so the CLI can render the
//! file name, line, column and a snippet with the offending span underlined.
//!
//! Every module builds on two conventions established here:
//!
//! - Anything that comes from a project file is reported through
//!   [`SourceFile::error`], never as a bare string.
//! - Validation collects every problem it finds and returns them together with
//!   [`Error::from_many`], rather than stopping at the first.

use std::fmt;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use miette::{Diagnostic, LabeledSpan, NamedSource, SourceCode};

/// Shorthand for results whose error is [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Every error the engine reports to the user.
#[derive(Debug, thiserror::Error, Diagnostic)]
#[non_exhaustive]
pub enum Error {
    /// No `motabhai.toml` was found while walking up from a directory.
    #[error("no motabhai project found in {} or any parent directory", .start.display())]
    #[diagnostic(
        code(motabhai::project::not_found),
        help("create a `motabhai.toml` at the root of the site, or pass `--project <PATH>`")
    )]
    ProjectNotFound {
        /// The directory the search started from.
        start: PathBuf,
    },

    /// An explicitly given project directory has no `motabhai.toml`.
    #[error("{} is not a motabhai project", .dir.display())]
    #[diagnostic(
        code(motabhai::project::no_config),
        help("a project directory must contain a `motabhai.toml`")
    )]
    NoConfig {
        /// The directory that was expected to hold `motabhai.toml`.
        dir: PathBuf,
    },

    /// A file could not be read or written.
    #[error("could not access {}", .path.display())]
    #[diagnostic(code(motabhai::io))]
    Io {
        /// The file or directory involved.
        path: PathBuf,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },

    /// A directory under `content/` has neither `index.md` nor
    /// `index.ipynb`, so it is not a record.
    #[error("{} has no index.md or index.ipynb", display_path(.dir))]
    #[diagnostic(
        code(motabhai::content::missing_index),
        help(
            "every directory under `content/` is a record and needs an `index.md` (even an empty one) or, for a model allowing notebooks, an `index.ipynb`"
        )
    )]
    MissingIndex {
        /// The directory without a content file.
        dir: PathBuf,
    },

    /// A record directory holds its content, or one translation of it,
    /// both as Markdown and as a notebook.
    #[error("{} has both {first} and {second}", display_path(.dir))]
    #[diagnostic(
        code(motabhai::content::two_content_files),
        help(
            "a record's content is either Markdown or a notebook; remove or rename one of the files"
        )
    )]
    TwoContentFiles {
        /// The record directory.
        dir: PathBuf,
        /// The Markdown file's name, such as `index.md`.
        first: String,
        /// The notebook's name, such as `index.ipynb`.
        second: String,
    },

    /// The build output directory is one that emptying would destroy
    /// sources in: the project root, a directory above it, or a source
    /// directory.
    #[error("refusing to use {} as the output directory: {reason}", display_path(.dir))]
    #[diagnostic(
        code(motabhai::build::unsafe_output),
        help(
            "the output directory is emptied on every build; choose a separate directory such as `public`"
        )
    )]
    UnsafeOutput {
        /// The output directory as given.
        dir: PathBuf,
        /// Why it is unsafe.
        reason: String,
    },

    /// Two sources would write the same output file.
    #[error("`{first}` and `{second}` would both be built to `{output}`")]
    #[diagnostic(
        code(motabhai::build::output_conflict),
        help("change a `_slug`, or rename the asset or attachment")
    )]
    OutputConflict {
        /// The output path, relative to the output directory.
        output: String,
        /// The source that claimed the output first.
        first: String,
        /// The source that claimed it again.
        second: String,
    },

    /// The stylesheet `[tailwind]` names as its input does not exist.
    #[error("the Tailwind CSS input `assets/{input}` does not exist")]
    #[diagnostic(
        code(motabhai::tailwind::missing_input),
        help(
            "create it with `@import \"tailwindcss\";`, or set `tailwind.input` in `motabhai.toml`"
        )
    )]
    TailwindInput {
        /// The input, as a path in `assets/`.
        input: String,
    },

    /// The pinned Tailwind CSS executable is not on `PATH`, not cached, and
    /// could not be downloaded.
    #[error("Tailwind CSS {version} is not available: {reason}")]
    #[diagnostic(
        code(motabhai::tailwind::unavailable),
        help(
            "connect to the internet once so motabhai can download it, or put the `tailwindcss` {version} standalone executable on your PATH"
        )
    )]
    TailwindUnavailable {
        /// The pinned version.
        version: String,
        /// What went wrong.
        reason: String,
    },

    /// A downloaded Tailwind CSS executable does not match its published
    /// checksum.
    #[error(
        "the downloaded Tailwind CSS {version} ({asset}) does not match its published SHA-256 checksum"
    )]
    #[diagnostic(
        code(motabhai::tailwind::checksum),
        help("the download was not kept; try again, and check the mirror if this keeps happening")
    )]
    TailwindChecksum {
        /// The pinned version.
        version: String,
        /// The release file that was downloaded.
        asset: String,
    },

    /// Tailwind CSS ran and reported an error.
    #[error("Tailwind CSS failed ({status}):\n{output}")]
    #[diagnostic(code(motabhai::tailwind::failed))]
    TailwindFailed {
        /// How the process ended.
        status: String,
        /// What it printed.
        output: String,
    },

    /// `motabhai new` was pointed at a directory that already has files.
    #[error("{} already exists and is not empty", display_path(.dir))]
    #[diagnostic(
        code(motabhai::new::not_empty),
        help("choose a new directory name, or an empty directory")
    )]
    NotEmpty {
        /// The directory that was to be created.
        dir: PathBuf,
    },

    /// `motabhai deploy` was not told which target to use, and the site
    /// does not have exactly one.
    #[error("{}", if .names.is_empty() { "the site has no deploy targets".to_owned() } else { format!("name the target to deploy to: {}", .names.join(", ")) })]
    #[diagnostic(
        code(motabhai::deploy::no_target),
        help("{}", if .names.is_empty() { "add a `[deploy.<name>]` table to `motabhai.toml`" } else { "run `motabhai deploy <name>`" })
    )]
    NoDeployTarget {
        /// Every target the site has.
        names: Vec<String>,
    },

    /// `motabhai deploy` was given a target the site does not have.
    #[error("the site has no deploy target {name:?}")]
    #[diagnostic(code(motabhai::deploy::unknown_target))]
    UnknownDeployTarget {
        /// The name given.
        name: String,
        /// The targets there are, as help.
        #[help]
        help: String,
    },

    /// A program a deploy needs is not installed.
    #[error("`{tool}` is needed to deploy to {target}, but it is not on the PATH")]
    #[diagnostic(
        code(motabhai::deploy::missing_tool),
        help("install `{tool}` and try again")
    )]
    MissingTool {
        /// The program, such as `git` or `rsync`.
        tool: String,
        /// The deploy target's name.
        target: String,
    },

    /// A deploy target needs credentials that the environment does not set.
    #[error("deploying to {target} needs the environment variable {variable}")]
    #[diagnostic(
        code(motabhai::deploy::credentials),
        help(
            "set AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY (and AWS_SESSION_TOKEN for temporary credentials)"
        )
    )]
    DeployCredentials {
        /// The deploy target's name.
        target: String,
        /// The variable that is missing.
        variable: String,
    },

    /// Deploying failed part way: a command or a request did not succeed.
    #[error("deploying to {target} failed: {reason}")]
    #[diagnostic(code(motabhai::deploy::failed))]
    DeployFailed {
        /// The deploy target's name.
        target: String,
        /// What went wrong, with what the command or server said.
        reason: String,
    },

    /// A `[hooks]` command did not succeed.
    #[error("the hook `{command}` failed ({status})")]
    #[diagnostic(
        code(motabhai::hook::failed),
        help("hooks run in the project root through the shell; its output is above")
    )]
    HookFailed {
        /// The command as written in `motabhai.toml`.
        command: String,
        /// How it ended.
        status: String,
    },

    /// A problem located inside a project file.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Source(Box<SourceDiagnostic>),

    /// Several independent errors, reported together.
    #[error("found {} errors", .errors.len())]
    #[diagnostic(code(motabhai::multiple))]
    Multiple {
        /// The individual errors, in the order they were found.
        #[related]
        errors: Vec<Error>,
    },
}

impl Error {
    /// Wraps an I/O error together with the path it concerns.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    /// Combines collected errors: `Ok(())` if there are none, the error itself
    /// if there is exactly one, and [`Error::Multiple`] otherwise.
    pub fn from_many(mut errors: Vec<Error>) -> Result<()> {
        match errors.len() {
            0 => Ok(()),
            1 => Err(errors.remove(0)),
            _ => Err(Self::Multiple { errors }),
        }
    }

    /// Flattens nested [`Error::Multiple`] values into a list of single errors.
    #[must_use]
    pub fn into_list(self) -> Vec<Error> {
        match self {
            Self::Multiple { errors } => errors.into_iter().flat_map(Error::into_list).collect(),
            other => vec![other],
        }
    }

    /// Returns the source diagnostic if this error points into a file.
    #[must_use]
    pub fn as_source(&self) -> Option<&SourceDiagnostic> {
        match self {
            Self::Source(diagnostic) => Some(diagnostic),
            _ => None,
        }
    }
}

impl From<SourceDiagnostic> for Error {
    fn from(diagnostic: SourceDiagnostic) -> Self {
        Self::Source(Box::new(diagnostic))
    }
}

/// The text of a project file, kept so errors can show snippets from it.
///
/// Cloning is cheap: the text is shared.
#[derive(Debug, Clone)]
pub struct SourceFile {
    path: PathBuf,
    text: Arc<str>,
    named: NamedSource<Arc<str>>,
}

impl SourceFile {
    /// Reads a file from disk.
    pub fn read(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|e| Error::io(path, e))?;
        Ok(Self::new(path, text))
    }

    /// Wraps text that is already in memory.
    pub fn new(path: impl AsRef<Path>, text: impl Into<Arc<str>>) -> Self {
        let path = path.as_ref().to_path_buf();
        let text: Arc<str> = text.into();
        Self {
            named: NamedSource::new(display_path(&path), Arc::clone(&text)),
            path,
            text,
        }
    }

    /// The path the file was read from.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The file's contents.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Starts an error that points at `span`, a byte range into [`Self::text`].
    ///
    /// Pass `None` when the problem concerns the file as a whole.
    pub fn error(
        &self,
        code: &'static str,
        span: Option<Range<usize>>,
        message: impl Into<String>,
    ) -> SourceDiagnostic {
        SourceDiagnostic {
            code,
            message: message.into(),
            label: None,
            help: None,
            span,
            file: self.clone(),
        }
    }

    /// Converts a TOML parse or deserialisation error into a diagnostic,
    /// adjusting its span by `offset` bytes.
    ///
    /// The offset exists for TOML embedded in a larger file, such as the front
    /// matter of a content file: pass the byte position where the TOML starts.
    #[must_use]
    pub fn toml_error(&self, error: &toml::de::Error, offset: usize) -> SourceDiagnostic {
        let span = error
            .span()
            .map(|range| range.start + offset..range.end + offset);
        self.error("motabhai::toml", span, error.message().trim().to_owned())
    }
}

/// An error located in a project file.
#[derive(Debug)]
pub struct SourceDiagnostic {
    code: &'static str,
    message: String,
    label: Option<String>,
    help: Option<String>,
    span: Option<Range<usize>>,
    file: SourceFile,
}

impl SourceDiagnostic {
    /// Sets the text shown next to the underlined span.
    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets a hint on how to fix the problem.
    #[must_use]
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Drops the span, for a problem in a file whose positions are not
    /// tracked (a notebook's metadata), so it is reported against the file
    /// as a whole. The label, which described the span, goes with it.
    #[must_use]
    pub(crate) fn without_span(mut self) -> Self {
        self.span = None;
        self.label = None;
        self
    }

    /// The machine-readable error code, such as `motabhai::config::invalid_url`.
    #[must_use]
    pub fn code_str(&self) -> &'static str {
        self.code
    }

    /// The byte range the error points at, if any.
    #[must_use]
    pub fn span(&self) -> Option<Range<usize>> {
        self.span.clone()
    }

    /// The file the error points into.
    #[must_use]
    pub fn file(&self) -> &SourceFile {
        &self.file
    }

    /// The 1-based line and column of the start of the span.
    #[must_use]
    pub fn line_col(&self) -> Option<(usize, usize)> {
        let start = self.span.as_ref()?.start.min(self.file.text.len());
        let before = &self.file.text[..start];
        let line = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        let column = before[line_start..].chars().count() + 1;
        Some((line, column))
    }
}

impl fmt::Display for SourceDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SourceDiagnostic {}

impl Diagnostic for SourceDiagnostic {
    fn code<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        Some(Box::new(self.code))
    }

    fn help<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        self.help
            .as_ref()
            .map(|help| Box::new(help) as Box<dyn fmt::Display>)
    }

    fn source_code(&self) -> Option<&dyn SourceCode> {
        Some(&self.file.named)
    }

    fn labels(&self) -> Option<Box<dyn Iterator<Item = LabeledSpan> + '_>> {
        let span = self.span.clone()?;
        let len = span.end.saturating_sub(span.start);
        let label = LabeledSpan::new(
            Some(self.label.clone().unwrap_or_else(|| "here".to_owned())),
            span.start,
            len,
        );
        Some(Box::new(std::iter::once(label)))
    }
}

/// Renders a path relative to the current directory when it lies inside it,
/// so error messages stay short.
fn display_path(path: &Path) -> String {
    let relative = std::env::current_dir()
        .ok()
        .and_then(|cwd| path.strip_prefix(cwd).ok().map(Path::to_path_buf));
    relative.as_deref().unwrap_or(path).display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_col_is_one_based_and_counts_chars() {
        let file = SourceFile::new("x.toml", "a = 1\nbé = \"x\"\n");
        let at = file.text().find('=').unwrap();
        assert_eq!(
            file.error("t", Some(at..at + 1), "m").line_col(),
            Some((1, 3))
        );
        let at = file.text().rfind('=').unwrap();
        assert_eq!(
            file.error("t", Some(at..at + 1), "m").line_col(),
            Some((2, 4))
        );
    }

    #[test]
    fn from_many_unwraps_a_single_error() {
        assert!(Error::from_many(vec![]).is_ok());
        let one = Error::from_many(vec![Error::NoConfig { dir: "a".into() }]).unwrap_err();
        assert!(matches!(one, Error::NoConfig { .. }));
        let two = Error::from_many(vec![
            Error::NoConfig { dir: "a".into() },
            Error::NoConfig { dir: "b".into() },
        ])
        .unwrap_err();
        assert_eq!(two.into_list().len(), 2);
    }
}
