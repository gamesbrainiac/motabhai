//! Stylesheets, through Lightning CSS: `@import` bundling, lowering of
//! newer syntax such as nesting, vendor prefixes and minifying, all for the
//! browsers `[css]` in `motabhai.toml` names.
//!
//! Every `.css` file in `assets/` is a stylesheet, built to its own path,
//! except those whose name starts with `_`. Those are partials: they are
//! only built into the stylesheets that `@import` them. An `@import` of a
//! relative path is inlined; one of a URL (`https://...`) is kept as it is.
//! Imports cannot reach outside `assets/`.

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use lightningcss::bundler::{Bundler, ResolveResult, SourceProvider};
use lightningcss::error::ErrorLocation;
use lightningcss::printer::PrinterOptions;
use lightningcss::stylesheet::{MinifyOptions, ParserOptions, StyleSheet};
use lightningcss::targets::{Browsers, Targets};
use motabhai_core::{CssConfig, Error, Result, SourceFile};

/// Whether `path`, a path in `assets/`, is a partial: a stylesheet that is
/// only imported, never built alone.
pub(crate) fn is_partial(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.starts_with('_')
}

/// Whether `path`, a path in `assets/`, is a stylesheet.
#[allow(clippy::case_sensitive_file_extension_comparisons)]
pub(crate) fn is_stylesheet(path: &str) -> bool {
    path.ends_with(".css")
}

/// Every stylesheet in `assets/`, read once per build and shared by every
/// bundle made from them.
pub(crate) struct Sources {
    dir: PathBuf,
    files: HashMap<PathBuf, (String, SourceFile)>,
}

/// The stylesheets of the site and of its theme. A stylesheet both have is
/// the site's; each one's imports are looked up beside it, in its own
/// `assets/`.
pub(crate) struct Layers {
    site: Sources,
    theme: Option<Sources>,
}

impl Layers {
    /// Reads the stylesheets of `project`.
    pub fn read(project: &motabhai_core::Project) -> Result<Self> {
        let read = |dir: &Path| {
            let mut errors = Vec::new();
            let files = motabhai_render::walk(dir, &mut errors);
            Error::from_many(errors)?;
            Sources::read(dir, &files)
        };
        Ok(Self {
            site: read(&project.root().join(motabhai_render::ASSETS_DIR))?,
            theme: project
                .theme_dir()
                .map(|theme| read(&theme.join(motabhai_render::ASSETS_DIR)))
                .transpose()?,
        })
    }

    /// The path among the assets of every stylesheet.
    pub fn paths(&self) -> BTreeSet<&str> {
        self.site
            .paths()
            .chain(self.theme.iter().flat_map(Sources::paths))
            .collect()
    }

    /// Bundles the stylesheet `entry` with everything it imports. Returns
    /// the CSS and the path of every stylesheet read.
    pub fn bundle(&self, entry: &str, config: &CssConfig) -> Result<(String, BTreeSet<String>)> {
        match &self.theme {
            Some(theme) if !self.site.paths().any(|path| path == entry) => {
                theme.bundle(entry, config)
            }
            _ => self.site.bundle(entry, config),
        }
    }
}

impl Sources {
    /// Reads the stylesheets among `assets`, the (path in `assets/`, file)
    /// list of everything in `dir`.
    pub fn read(dir: &Path, assets: &[(String, PathBuf)]) -> Result<Self> {
        let mut files = HashMap::new();
        let mut errors = Vec::new();
        for (path, file) in assets {
            if !is_stylesheet(path) {
                continue;
            }
            match SourceFile::read(file) {
                Ok(source) => {
                    files.insert(normalize(file), (path.clone(), source));
                }
                Err(e) => errors.push(e),
            }
        }
        Error::from_many(errors)?;
        Ok(Self {
            dir: normalize(dir),
            files,
        })
    }

    /// The path in `assets/` of every stylesheet.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.values().map(|(path, _)| path.as_str())
    }

    /// Bundles the stylesheet `entry`, a path in `assets/`, with everything
    /// it imports. Returns the CSS and the path of every stylesheet read.
    pub fn bundle(&self, entry: &str, config: &CssConfig) -> Result<(String, BTreeSet<String>)> {
        let provider = Provider {
            sources: self,
            read: Mutex::new(BTreeSet::new()),
        };
        let entry_file = self.dir.join(entry);
        let mut bundler = Bundler::new(&provider, None, ParserOptions::default());
        let result = bundler.bundle(&entry_file);
        let read = std::mem::take(&mut *provider.lock());
        let mut sheet = result.map_err(|e| {
            let code = match &e.kind {
                lightningcss::bundler::BundleErrorKind::ParserError(_) => "motabhai::css::syntax",
                _ => "motabhai::css::import",
            };
            self.error(code, e.loc.as_ref(), &entry_file, e.kind.to_string())
        })?;
        let css = finish(&mut sheet, config).map_err(|(loc, message)| {
            self.error("motabhai::css::invalid", loc.as_ref(), &entry_file, message)
        })?;
        Ok((css, read))
    }

    /// An error at `loc`, in the file it names, or else in `fallback`.
    fn error(
        &self,
        code: &'static str,
        loc: Option<&ErrorLocation>,
        fallback: &Path,
        message: String,
    ) -> Error {
        let file = loc
            .map(|l| normalize(Path::new(&l.filename)))
            .and_then(|path| self.files.get(&path))
            .or_else(|| self.files.get(&normalize(fallback)))
            .map(|(_, source)| source.clone());
        match file {
            Some(file) => {
                let span = loc.map(|l| span_at(file.text(), l.line, l.column));
                file.error(code, span, message).into()
            }
            None => Error::io(fallback, std::io::Error::other(message)),
        }
    }
}

/// Processes CSS that does not come from `assets/`, such as Tailwind's
/// output, with the same options as stylesheets. Errors point into `text`
/// as if it were the file `name`.
pub(crate) fn process(text: &str, name: &Path, config: &CssConfig) -> Result<String> {
    let file = SourceFile::new(name, text);
    let filename = name.to_string_lossy().into_owned();
    let options = ParserOptions {
        filename,
        ..ParserOptions::default()
    };
    let error = |code, loc: Option<&ErrorLocation>, message: String| -> Error {
        let span = loc.map(|l| span_at(text, l.line, l.column));
        file.error(code, span, message).into()
    };
    let mut sheet = StyleSheet::parse(text, options)
        .map_err(|e| error("motabhai::css::syntax", e.loc.as_ref(), e.kind.to_string()))?;
    finish(&mut sheet, config)
        .map_err(|(loc, message)| error("motabhai::css::invalid", loc.as_ref(), message))
}

/// Minifies and prints a parsed stylesheet for the configured browsers.
fn finish(
    sheet: &mut StyleSheet<'_>,
    config: &CssConfig,
) -> std::result::Result<String, (Option<ErrorLocation>, String)> {
    // The config was checked when it was loaded, so the queries parse.
    let browsers = Browsers::from_browserslist(&config.browsers).unwrap_or_default();
    let targets = Targets::from(browsers);
    sheet
        .minify(MinifyOptions {
            targets,
            ..MinifyOptions::default()
        })
        .map_err(|e| (e.loc, e.kind.to_string()))?;
    let printed = sheet
        .to_css(PrinterOptions {
            minify: config.minify,
            targets,
            ..PrinterOptions::default()
        })
        .map_err(|e| (e.loc, e.kind.to_string()))?;
    let mut css = printed.code;
    if !css.ends_with('\n') {
        css.push('\n');
    }
    Ok(css)
}

/// The byte range of the character at a 0-based line and 1-based column.
fn span_at(text: &str, line: u32, column: u32) -> std::ops::Range<usize> {
    let start: usize = text
        .split_inclusive('\n')
        .take(line as usize)
        .map(str::len)
        .sum();
    let rest = &text[start.min(text.len())..];
    let offset = rest
        .char_indices()
        .nth(column.saturating_sub(1) as usize)
        .map_or(rest.len(), |(i, _)| i);
    let at = start + offset;
    let end = text[at..].chars().next().map_or(at, |c| at + c.len_utf8());
    at..end
}

/// `.` and `..` removed, without touching the file system.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Hands the bundler stylesheets from [`Sources`], and notes which it read.
struct Provider<'a> {
    sources: &'a Sources,
    read: Mutex<BTreeSet<String>>,
}

impl Provider<'_> {
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeSet<String>> {
        self.read.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Why an import could not be read.
#[derive(Debug)]
enum ImportError {
    Missing(String),
    Outside(String),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(path) => write!(f, "there is no stylesheet `assets/{path}` to import"),
            Self::Outside(spec) => write!(
                f,
                "`{spec}` is outside `assets/`; stylesheets can only import other files in `assets/`"
            ),
        }
    }
}

impl std::error::Error for ImportError {}

impl SourceProvider for Provider<'_> {
    type Error = ImportError;

    fn read<'a>(&'a self, file: &Path) -> std::result::Result<&'a str, Self::Error> {
        let path = normalize(file);
        if let Some((asset, source)) = self.sources.files.get(&path) {
            self.lock().insert(asset.clone());
            return Ok(source.text());
        }
        let relative = path.strip_prefix(&self.sources.dir).map_or_else(
            |_| path.to_string_lossy().into_owned(),
            |p| p.to_string_lossy().replace('\\', "/"),
        );
        // A stylesheet added later must rebuild this one.
        self.lock().insert(relative.clone());
        Err(ImportError::Missing(relative))
    }

    fn resolve(
        &self,
        specifier: &str,
        originating_file: &Path,
    ) -> std::result::Result<ResolveResult, Self::Error> {
        let has_scheme = specifier.split_once(':').is_some_and(|(scheme, _)| {
            scheme.len() > 1
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        });
        if has_scheme || specifier.starts_with("//") {
            return Ok(ResolveResult::External(specifier.to_owned()));
        }
        let base = if specifier.starts_with('/') {
            self.sources.dir.clone()
        } else {
            originating_file
                .parent()
                .map_or_else(|| self.sources.dir.clone(), Path::to_path_buf)
        };
        let path = normalize(&base.join(specifier.trim_start_matches('/')));
        if !path.starts_with(&self.sources.dir) {
            return Err(ImportError::Outside(specifier.to_owned()));
        }
        Ok(ResolveResult::File(path))
    }
}
