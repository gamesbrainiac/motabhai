//! Loading and validating `motabhai.toml`.
//!
//! Parsing happens in two steps. Serde turns the file into `Raw*` structs that
//! keep the byte span of every value ([`toml::Spanned`]). Validation then
//! checks each value, collecting every problem with its span, and produces the
//! public [`Config`], which no longer carries spans.
//!
//! To add a setting: add a spanned field to the matching `Raw*` struct, a plain
//! field to the public struct, and its checks to `validate`. Unknown keys are
//! rejected, so a typo in the config is reported rather than ignored.

use std::path::Path;

use serde::Deserialize;
use toml::Spanned;

use crate::error::{Error, Result, SourceFile};

/// The name of the site config file, which also marks the project root.
pub const CONFIG_FILE: &str = "motabhai.toml";

/// The validated contents of `motabhai.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Config {
    /// The `[project]` table.
    pub project: ProjectConfig,
    /// The `[css]` table: how stylesheets in `assets/` are processed.
    pub css: CssConfig,
    /// The `[tailwind]` table, if the site uses Tailwind CSS.
    pub tailwind: Option<TailwindConfig>,
    /// Every language the content is written in: the primary language
    /// (`project.language`) first, then each table of `[alternatives]` in
    /// file order. A site with no `[alternatives]` has just the primary.
    pub alternatives: Vec<Alternative>,
    /// Whether to build `sitemap.xml`. It is built only for a site with a
    /// `project.url`, since a sitemap lists absolute URLs.
    pub sitemap: bool,
    /// The `[deploy.<name>]` tables, in file order.
    pub deploy: Vec<DeployTarget>,
    /// The `[hooks]` table.
    pub hooks: Hooks,
    /// The `[notebook]` table: defaults for new notebook posts.
    pub notebook: NotebookConfig,
}

/// The `[notebook]` table of `motabhai.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct NotebookConfig {
    /// The kernelspec name of a new notebook, such as `python3`.
    pub kernel: String,
    /// The language of a new notebook's code cells, such as `python`.
    pub language: String,
    /// Whether cells may be run from the admin (`false` unless the site
    /// turns it on).
    pub execute: bool,
    /// The command or path of the Jupyter program, `jupyter` by default.
    pub jupyter: String,
    /// How many seconds one cell may run in an executing build.
    pub timeout: u64,
}

impl NotebookConfig {
    /// The program `jupyter` names, for the project at `root`, as both
    /// `serve` and `build --execute` run it: a bare name (no directory in
    /// it) is left to be looked up on the PATH when it is run; a path with
    /// a directory in it, if relative, is relative to the project root, and
    /// is made absolute so it means the same whatever directory the program
    /// is started in.
    #[must_use]
    pub fn program(&self, root: &Path) -> std::path::PathBuf {
        let path = Path::new(&self.jupyter);
        if path.is_absolute() || path.components().count() < 2 {
            return path.to_path_buf();
        }
        let joined = root.join(path);
        std::path::absolute(&joined).unwrap_or(joined)
    }
}

impl Default for NotebookConfig {
    fn default() -> Self {
        Self {
            kernel: "python3".to_owned(),
            language: "python".to_owned(),
            execute: false,
            jupyter: "jupyter".to_owned(),
            timeout: 600,
        }
    }
}

impl Config {
    /// The primary alternative: the language of `index.md` files.
    ///
    /// # Panics
    ///
    /// Never: a loaded config always has its primary language.
    #[must_use]
    pub fn primary(&self) -> &Alternative {
        &self.alternatives[0]
    }

    /// Looks an alternative up by its language code.
    #[must_use]
    pub fn alternative(&self, code: &str) -> Option<&Alternative> {
        self.alternatives.iter().find(|a| a.code == code)
    }

    /// Whether the site has more than one language.
    #[must_use]
    pub fn is_multilingual(&self) -> bool {
        self.alternatives.len() > 1
    }

    /// Looks a deploy target up by its name.
    #[must_use]
    pub fn deploy_target(&self, name: &str) -> Option<&DeployTarget> {
        self.deploy.iter().find(|t| t.name == name)
    }
}

/// A `[deploy.<name>]` table: somewhere `motabhai deploy` publishes the
/// output.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DeployTarget {
    /// The table's name, which `motabhai deploy <name>` takes.
    pub name: String,
    /// Where the output goes, and how.
    pub kind: DeployKind,
}

/// The `type` of a deploy target, with its settings.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DeployKind {
    /// `type = "github-pages"`: the output becomes a commit on a branch of a
    /// git repository, which GitHub Pages serves.
    GitHubPages {
        /// A remote of the project's git repository, or a repository URL or
        /// path. Defaults to `origin`.
        remote: String,
        /// The branch to commit to. Defaults to `gh-pages`.
        branch: String,
        /// The custom domain to write to a `CNAME` file, if any.
        cname: Option<String>,
    },
    /// `type = "rsync"`: the output is copied with `rsync`.
    Rsync {
        /// The destination, such as `me@example.com:/var/www/site` or a local
        /// directory.
        target: String,
        /// Whether files the output no longer has are removed from the
        /// destination. Defaults to `true`.
        delete: bool,
        /// Further arguments for `rsync`.
        args: Vec<String>,
    },
    /// `type = "s3"`: the output is uploaded to an S3 bucket, or a bucket of
    /// a service with the same API.
    S3 {
        /// The bucket's name.
        bucket: String,
        /// The bucket's region. Defaults to `us-east-1`.
        region: String,
        /// The service's URL, without a trailing `/`, for storage other than
        /// Amazon S3. The bucket is then addressed by path.
        endpoint: Option<String>,
        /// The start of every key, empty or ending in `/`.
        prefix: String,
        /// Whether objects under the prefix that the output no longer has
        /// are deleted. Defaults to `true`.
        delete: bool,
    },
}

impl DeployKind {
    /// The `type` that selects this kind in `motabhai.toml`.
    #[must_use]
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::GitHubPages { .. } => "github-pages",
            Self::Rsync { .. } => "rsync",
            Self::S3 { .. } => "s3",
        }
    }
}

/// The default `remote` of a GitHub Pages target.
pub const DEFAULT_REMOTE: &str = "origin";

/// The default `branch` of a GitHub Pages target.
pub const DEFAULT_PAGES_BRANCH: &str = "gh-pages";

/// The default `region` of an S3 target.
pub const DEFAULT_S3_REGION: &str = "us-east-1";

/// The `[hooks]` table: shell commands run around `motabhai build` and
/// `motabhai deploy`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Hooks {
    /// Run in order before the site is built.
    pub before_build: Vec<String>,
    /// Run in order after the site is built.
    pub after_build: Vec<String>,
}

/// One language of the site, from `[alternatives.<code>]`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Alternative {
    /// The language tag, such as `de` or `pt-BR`.
    pub code: String,
    /// The name to show for the language, such as `Deutsch`. Defaults to
    /// the code.
    pub name: String,
    /// The URL path every page in this language is served under, starting
    /// and ending with `/`. Defaults to `/` for the primary language and
    /// `/<code>/` for the others.
    pub url_prefix: String,
    /// Whether this is the primary language.
    pub primary: bool,
}

/// The `[css]` table of `motabhai.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CssConfig {
    /// [Browserslist](https://browsersl.ist) queries naming the browsers to
    /// support. Stylesheets get vendor prefixes, and newer syntax such as
    /// nesting is rewritten, for exactly these browsers.
    pub browsers: Vec<String>,
    /// Whether stylesheets are minified.
    pub minify: bool,
    /// Whether built stylesheets get a hash of their content in their name,
    /// such as `css/main.3f2a9c1b.css`, so browsers can cache them forever.
    pub fingerprint: bool,
}

impl Default for CssConfig {
    fn default() -> Self {
        Self {
            browsers: vec![DEFAULT_BROWSERS.to_owned()],
            minify: true,
            fingerprint: true,
        }
    }
}

/// The default for `css.browsers`: Browserslist's own default set.
pub const DEFAULT_BROWSERS: &str = "defaults";

/// The `[tailwind]` table of `motabhai.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TailwindConfig {
    /// The pinned Tailwind CSS version, such as `4.3.5`.
    pub version: String,
    /// The stylesheet Tailwind compiles, as a path in `assets/`.
    pub input: String,
}

/// The default for `tailwind.input`.
pub const DEFAULT_TAILWIND_INPUT: &str = "css/main.css";

/// The `[project]` table of `motabhai.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProjectConfig {
    /// The human-readable site name.
    pub name: String,
    /// The absolute URL the site is published at, always ending in `/`.
    pub url: Option<String>,
    /// The primary language of the content, such as `en` or `pt-BR`.
    pub language: String,
    /// The theme in use: a directory of [`THEMES_DIR`], whose templates
    /// and assets the site's own are laid over.
    pub theme: Option<String>,
}

/// The directory holding installed themes, relative to the project root.
/// Each theme is a directory with `templates/` and `assets/`.
pub const THEMES_DIR: &str = "themes";

/// The names of the themes installed under `root`, in order.
#[must_use]
pub fn installed_themes(root: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root.join(THEMES_DIR)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(std::result::Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| is_theme_name(name))
        .collect();
    names.sort();
    names
}

/// Whether `name` can name a theme: one path segment of letters, digits,
/// `-`, `_` and `.`, not starting with a `.`.
#[must_use]
pub fn is_theme_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Sets `project.theme` in the `motabhai.toml` of `root` to `name`, leaving
/// the rest of the file, its comments and its formatting as they are.
pub fn set_theme(root: &Path, name: &str) -> Result<()> {
    let path = root.join(CONFIG_FILE);
    let file = SourceFile::read(&path)?;
    let mut doc: toml_edit::DocumentMut =
        file.text().parse().map_err(|e: toml_edit::TomlError| {
            Error::from(file.error("motabhai::toml", e.span(), e.message().to_owned()))
        })?;
    if let Some(project) = doc
        .get_mut("project")
        .and_then(toml_edit::Item::as_table_like_mut)
    {
        match project
            .get_mut("theme")
            .and_then(toml_edit::Item::as_value_mut)
        {
            // Keep the comment after the old value.
            Some(value) => {
                let decor = value.decor().clone();
                *value = toml_edit::Value::from(name);
                *value.decor_mut() = decor;
            }
            None => {
                project.insert("theme", toml_edit::value(name));
            }
        }
    }
    let new = doc.to_string();
    if new != file.text() {
        std::fs::write(&path, new).map_err(|e| Error::io(&path, e))?;
    }
    Ok(())
}

impl ProjectConfig {
    /// The URL path the site is served under, always starting and ending in
    /// `/`. It is `/` unless `url` has a path, as on a GitHub Pages project
    /// site such as `https://user.github.io/repo/`, where it is `/repo/`.
    #[must_use]
    pub fn base_path(&self) -> &str {
        let Some(url) = &self.url else { return "/" };
        let after_scheme = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);
        after_scheme.find('/').map_or("/", |i| &after_scheme[i..])
    }
}

/// The default for `project.language`.
pub const DEFAULT_LANGUAGE: &str = "en";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    project: RawProject,
    css: Option<RawCss>,
    tailwind: Option<RawTailwind>,
    #[serde(default)]
    alternatives: crate::de::Entries<RawAlternative>,
    sitemap: Option<RawSitemap>,
    #[serde(default)]
    deploy: crate::de::Entries<RawDeploy>,
    hooks: Option<RawHooks>,
    notebook: Option<RawNotebook>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNotebook {
    kernel: Option<Spanned<String>>,
    language: Option<Spanned<String>>,
    execute: Option<Spanned<bool>>,
    jupyter: Option<Spanned<String>>,
    timeout: Option<Spanned<i64>>,
}

/// Every key any type of deploy target takes; `validate_deploy` checks that
/// each one set belongs to the target's type.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDeploy {
    #[serde(rename = "type")]
    kind: Spanned<String>,
    remote: Option<Spanned<String>>,
    branch: Option<Spanned<String>>,
    cname: Option<Spanned<String>>,
    target: Option<Spanned<String>>,
    delete: Option<Spanned<bool>>,
    args: Option<Spanned<Vec<String>>>,
    bucket: Option<Spanned<String>>,
    region: Option<Spanned<String>>,
    endpoint: Option<Spanned<String>>,
    prefix: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHooks {
    #[serde(default)]
    before_build: Vec<String>,
    #[serde(default)]
    after_build: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAlternative {
    name: Option<String>,
    url_prefix: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSitemap {
    enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCss {
    browsers: Option<Spanned<Vec<Spanned<String>>>>,
    minify: Option<bool>,
    fingerprint: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTailwind {
    version: Spanned<String>,
    input: Option<Spanned<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProject {
    name: Spanned<String>,
    url: Option<Spanned<String>>,
    language: Option<Spanned<String>>,
    theme: Option<Spanned<String>>,
}

impl Config {
    /// Reads and validates the config file at `path`.
    pub fn load(path: &Path) -> Result<Self> {
        Self::parse(&SourceFile::read(path)?)
    }

    /// Parses and validates config text that is already in memory.
    pub fn parse(file: &SourceFile) -> Result<Self> {
        let raw: RawConfig =
            toml::from_str(file.text()).map_err(|e| Error::from(file.toml_error(&e, 0)))?;
        validate(file, raw)
    }
}

fn validate(file: &SourceFile, raw: RawConfig) -> Result<Config> {
    let mut errors = Vec::new();
    let project = raw.project;

    let name = project.name.get_ref().trim().to_owned();
    if name.is_empty() {
        errors.push(
            file.error(
                "motabhai::config::empty_name",
                Some(project.name.span()),
                "`project.name` must not be empty",
            )
            .with_label("empty name")
            .into(),
        );
    }

    let url = project.url.and_then(|url| match check_url(url.get_ref()) {
        Ok(normalized) => Some(normalized),
        Err(problem) => {
            errors.push(
                file.error(
                    "motabhai::config::invalid_url",
                    Some(url.span()),
                    "`project.url` is not a valid site URL",
                )
                .with_label(problem)
                .with_help("use an absolute URL such as `https://example.com/` or `https://user.github.io/repo/`")
                .into(),
            );
            None
        }
    });

    let language = match project.language {
        None => DEFAULT_LANGUAGE.to_owned(),
        Some(language) if is_language_tag(language.get_ref()) => language.into_inner(),
        Some(language) => {
            errors.push(
                file.error(
                    "motabhai::config::invalid_language",
                    Some(language.span()),
                    format!(
                        "`project.language` is not a language tag: {:?}",
                        language.get_ref()
                    ),
                )
                .with_label("expected a tag like `en` or `pt-BR`")
                .into(),
            );
            String::new()
        }
    };

    let theme = project
        .theme
        .and_then(|theme| validate_theme(file, theme, &mut errors));

    let css = raw.css.map_or_else(CssConfig::default, |css| {
        validate_css(file, css, &mut errors)
    });
    let tailwind = raw
        .tailwind
        .map(|tailwind| validate_tailwind(file, tailwind, &mut errors));
    let alternatives = validate_alternatives(file, &language, raw.alternatives, &mut errors);
    let deploy = raw
        .deploy
        .0
        .into_iter()
        .filter_map(|(name, table)| validate_deploy(file, name, table.into_inner(), &mut errors))
        .collect();
    let hooks = raw.hooks.map_or_else(Hooks::default, |h| Hooks {
        before_build: h.before_build,
        after_build: h.after_build,
    });

    let notebook = raw.notebook.map_or_else(NotebookConfig::default, |n| {
        validate_notebook(file, n, &mut errors)
    });

    Error::from_many(errors)?;
    Ok(Config {
        project: ProjectConfig {
            name,
            url,
            language,
            theme,
        },
        css,
        tailwind,
        alternatives,
        sitemap: raw.sitemap.and_then(|s| s.enabled).unwrap_or(true),
        deploy,
        hooks,
        notebook,
    })
}

fn validate_notebook(
    file: &SourceFile,
    raw: RawNotebook,
    errors: &mut Vec<Error>,
) -> NotebookConfig {
    let defaults = NotebookConfig::default();
    let mut check = |value: Option<Spanned<String>>, default: String, key: &str| match value {
        None => default,
        Some(v) if v.get_ref().trim().is_empty() => {
            errors.push(
                file.error(
                    "motabhai::config::invalid_notebook",
                    Some(v.span()),
                    format!("`notebook.{key}` must not be empty"),
                )
                .with_label("empty value")
                .into(),
            );
            default
        }
        Some(v) => v.into_inner(),
    };
    let kernel = check(raw.kernel, defaults.kernel, "kernel");
    let language = check(raw.language, defaults.language, "language");
    let jupyter = check(raw.jupyter, defaults.jupyter, "jupyter");
    let timeout = match raw.timeout {
        None => defaults.timeout,
        Some(v) => {
            if let Some(seconds) = u64::try_from(*v.get_ref()).ok().filter(|t| *t > 0) {
                seconds
            } else {
                errors.push(
                    file.error(
                        "motabhai::config::invalid_notebook",
                        Some(v.span()),
                        "`notebook.timeout` must be a positive number of seconds",
                    )
                    .with_label("expected 1 or more")
                    .into(),
                );
                defaults.timeout
            }
        }
    };
    NotebookConfig {
        kernel,
        language,
        execute: raw.execute.map_or(defaults.execute, Spanned::into_inner),
        jupyter,
        timeout,
    }
}

/// Checks that `project.theme` names a theme installed beside the config.
fn validate_theme(
    file: &SourceFile,
    theme: Spanned<String>,
    errors: &mut Vec<Error>,
) -> Option<String> {
    let name = theme.get_ref();
    if !is_theme_name(name) {
        errors.push(
            file.error(
                "motabhai::config::invalid_theme",
                Some(theme.span()),
                format!("`project.theme` is not the name of a theme: {name:?}"),
            )
            .with_label("expected the name of a directory in `themes/`")
            .into(),
        );
        return None;
    }
    let root = file.path().parent().unwrap_or(Path::new(""));
    if !root.join(THEMES_DIR).join(name).is_dir() {
        let installed = installed_themes(root);
        let help = if installed.is_empty() {
            format!("a theme is a directory such as `{THEMES_DIR}/{name}/`, and this site has none")
        } else {
            format!("the installed themes are: {}", installed.join(", "))
        };
        errors.push(
            file.error(
                "motabhai::config::unknown_theme",
                Some(theme.span()),
                format!("there is no theme `{THEMES_DIR}/{name}/`"),
            )
            .with_label("not installed")
            .with_help(help)
            .into(),
        );
        return None;
    }
    Some(theme.into_inner())
}

/// Checks one `[deploy.<name>]` table against the keys its type takes.
fn validate_deploy(
    file: &SourceFile,
    name: Spanned<String>,
    raw: RawDeploy,
    errors: &mut Vec<Error>,
) -> Option<DeployTarget> {
    let kind = raw.kind.get_ref().as_str();
    let allowed: &[&str] = match kind {
        "github-pages" => &["remote", "branch", "cname"],
        "rsync" => &["target", "delete", "args"],
        "s3" => &["bucket", "region", "endpoint", "prefix", "delete"],
        _ => {
            errors.push(
                file.error(
                    "motabhai::config::invalid_deploy_type",
                    Some(raw.kind.span()),
                    format!("`deploy.{}` has an unknown type {kind:?}", name.get_ref()),
                )
                .with_help("use `github-pages`, `rsync` or `s3`")
                .into(),
            );
            return None;
        }
    };
    let before = errors.len();
    check_deploy_keys(file, kind, allowed, &raw, errors);
    let mut value =
        |key: &str,
         raw: Option<Spanned<String>>,
         check: fn(&str) -> std::result::Result<String, &'static str>| {
            let raw = raw?;
            match check(raw.get_ref()) {
                Ok(value) => Some(value),
                Err(problem) => {
                    errors.push(
                        file.error(
                            "motabhai::config::invalid_deploy_value",
                            Some(raw.span()),
                            format!("`deploy.{}.{key}` is not valid: {problem}", name.get_ref()),
                        )
                        .into(),
                    );
                    None
                }
            }
        };
    let delete = raw.delete.is_none_or(Spanned::into_inner);
    let kind = match kind {
        "github-pages" => DeployKind::GitHubPages {
            remote: value("remote", raw.remote, not_blank)
                .unwrap_or_else(|| DEFAULT_REMOTE.to_owned()),
            branch: value("branch", raw.branch, check_branch)
                .unwrap_or_else(|| DEFAULT_PAGES_BRANCH.to_owned()),
            cname: value("cname", raw.cname, check_domain),
        },
        "rsync" => DeployKind::Rsync {
            target: value("target", raw.target.clone(), not_blank).unwrap_or_default(),
            delete,
            args: raw.args.map_or_else(Vec::new, Spanned::into_inner),
        },
        _ => DeployKind::S3 {
            bucket: value("bucket", raw.bucket.clone(), not_blank).unwrap_or_default(),
            region: value("region", raw.region, not_blank)
                .unwrap_or_else(|| DEFAULT_S3_REGION.to_owned()),
            endpoint: value("endpoint", raw.endpoint, check_endpoint),
            prefix: raw.prefix.map_or_else(String::new, |p| {
                let p = p.get_ref().trim_matches('/');
                if p.is_empty() {
                    String::new()
                } else {
                    format!("{p}/")
                }
            }),
            delete,
        },
    };
    let required = match &kind {
        DeployKind::Rsync { .. } if raw.target.is_none() => Some("target"),
        DeployKind::S3 { .. } if raw.bucket.is_none() => Some("bucket"),
        _ => None,
    };
    if let Some(key) = required {
        errors.push(
            file.error(
                "motabhai::config::missing_deploy_key",
                Some(name.span()),
                format!("`deploy.{}` has no `{key}`", name.get_ref()),
            )
            .with_help(format!("a `{}` target needs `{key}`", kind.type_name()))
            .into(),
        );
    }
    (errors.len() == before).then(|| DeployTarget {
        name: name.into_inner(),
        kind,
    })
}

/// Reports every key set in a deploy table that its type does not take.
fn check_deploy_keys(
    file: &SourceFile,
    kind: &str,
    allowed: &[&str],
    raw: &RawDeploy,
    errors: &mut Vec<Error>,
) {
    let set = [
        ("remote", raw.remote.as_ref().map(Spanned::span)),
        ("branch", raw.branch.as_ref().map(Spanned::span)),
        ("cname", raw.cname.as_ref().map(Spanned::span)),
        ("target", raw.target.as_ref().map(Spanned::span)),
        ("delete", raw.delete.as_ref().map(Spanned::span)),
        ("args", raw.args.as_ref().map(Spanned::span)),
        ("bucket", raw.bucket.as_ref().map(Spanned::span)),
        ("region", raw.region.as_ref().map(Spanned::span)),
        ("endpoint", raw.endpoint.as_ref().map(Spanned::span)),
        ("prefix", raw.prefix.as_ref().map(Spanned::span)),
    ];
    for (key, span) in set {
        if let Some(span) = span
            && !allowed.contains(&key)
        {
            errors.push(
                file.error(
                    "motabhai::config::invalid_deploy_key",
                    Some(span),
                    format!("a `{kind}` deploy target has no `{key}`"),
                )
                .with_help(format!(
                    "a `{kind}` target takes `{}`",
                    allowed.join("`, `")
                ))
                .into(),
            );
        }
    }
}

/// A value that is not empty or only whitespace, trimmed.
fn not_blank(value: &str) -> std::result::Result<String, &'static str> {
    let value = value.trim();
    if value.is_empty() {
        Err("it must not be empty")
    } else {
        Ok(value.to_owned())
    }
}

/// A plausible git branch name.
fn check_branch(branch: &str) -> std::result::Result<String, &'static str> {
    let branch = not_blank(branch)?;
    if branch.starts_with('-')
        || branch.contains(|c: char| c.is_whitespace() || c.is_control() || "~^:?*[\\".contains(c))
        || branch.contains("..")
    {
        return Err("it is not a git branch name");
    }
    Ok(branch)
}

/// A domain name for `CNAME`, such as `www.example.com`.
fn check_domain(domain: &str) -> std::result::Result<String, &'static str> {
    let domain = not_blank(domain)?;
    if !domain
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    {
        return Err("it must be a domain name such as `www.example.com`, without `https://`");
    }
    Ok(domain)
}

/// An `http://` or `https://` URL with no query, returned without a
/// trailing `/`.
fn check_endpoint(url: &str) -> std::result::Result<String, &'static str> {
    let url = check_url(url.trim())?;
    Ok(url.trim_end_matches('/').to_owned())
}

/// The primary language first, then the others in file order.
fn validate_alternatives(
    file: &SourceFile,
    primary: &str,
    raw: crate::de::Entries<RawAlternative>,
    errors: &mut Vec<Error>,
) -> Vec<Alternative> {
    let mut all = vec![Alternative {
        code: primary.to_owned(),
        name: primary.to_owned(),
        url_prefix: "/".to_owned(),
        primary: true,
    }];
    // Where each alternative's prefix was set, or its name if by default.
    let mut spans = vec![None];
    for (code, table) in raw.0 {
        let code_span = code.span();
        let code = code.into_inner();
        let table = table.into_inner();
        if !is_language_tag(&code) {
            errors.push(
                file.error(
                    "motabhai::config::invalid_language",
                    Some(code_span),
                    format!("`alternatives.{code}` is not named after a language tag"),
                )
                .with_label("expected a tag like `de` or `pt-BR`")
                .into(),
            );
            continue;
        }
        let is_primary = code == primary;
        let (url_prefix, span) = match table.url_prefix {
            None if is_primary => ("/".to_owned(), code_span),
            None => (format!("/{code}/"), code_span),
            Some(prefix) => {
                if let Err(problem) = check_url_prefix(prefix.get_ref()) {
                    errors.push(
                        file.error(
                            "motabhai::config::invalid_url_prefix",
                            Some(prefix.span()),
                            format!("{:?} is not a URL prefix", prefix.get_ref()),
                        )
                        .with_label(problem)
                        .with_help(
                            "a URL prefix starts and ends with `/`, as in `/de/`, or is just `/`",
                        )
                        .into(),
                    );
                }
                let span = prefix.span();
                (prefix.into_inner(), span)
            }
        };
        let alternative = Alternative {
            name: table.name.unwrap_or_else(|| code.clone()),
            code,
            url_prefix,
            primary: is_primary,
        };
        if is_primary {
            all[0] = alternative;
            spans[0] = Some(span);
        } else {
            all.push(alternative);
            spans.push(Some(span));
        }
    }
    for (i, alternative) in all.iter().enumerate() {
        let Some(first) = all[..i]
            .iter()
            .position(|a| a.url_prefix == alternative.url_prefix)
        else {
            continue;
        };
        let span = spans[i].clone().or_else(|| spans[first].clone());
        errors.push(
            file.error(
                "motabhai::config::duplicate_url_prefix",
                span,
                format!(
                    "`{}` and `{}` would both be served under {:?}",
                    all[first].code, alternative.code, alternative.url_prefix
                ),
            )
            .with_help("give each language its own `url_prefix`")
            .into(),
        );
    }
    all
}

/// Checks a `url_prefix`: `/`, or `/`-separated segments between slashes.
fn check_url_prefix(prefix: &str) -> std::result::Result<(), &'static str> {
    if !prefix.starts_with('/') || !prefix.ends_with('/') {
        return Err("it must start and end with `/`");
    }
    if prefix.contains(|c: char| c.is_whitespace() || matches!(c, '?' | '#' | '\\')) {
        return Err("it must not contain whitespace, `?`, `#` or `\\`");
    }
    if prefix.len() > 1
        && prefix[1..prefix.len() - 1]
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return Err("it must not contain empty, `.` or `..` segments");
    }
    Ok(())
}

fn validate_css(file: &SourceFile, raw: RawCss, errors: &mut Vec<Error>) -> CssConfig {
    let defaults = CssConfig::default();
    let browsers = match raw.browsers {
        None => defaults.browsers,
        Some(list) if list.get_ref().is_empty() => {
            errors.push(
                file.error(
                    "motabhai::config::invalid_browsers",
                    Some(list.span()),
                    "`css.browsers` must name at least one query",
                )
                .with_help("use `[\"defaults\"]` for Browserslist's default browsers")
                .into(),
            );
            Vec::new()
        }
        Some(list) => {
            let list = list.into_inner();
            for query in &list {
                if let Err(e) =
                    browserslist::resolve([query.get_ref()], &browserslist::Opts::default())
                {
                    errors.push(
                        file.error(
                            "motabhai::config::invalid_browsers",
                            Some(query.span()),
                            format!("`{}` is not a Browserslist query: {e}", query.get_ref()),
                        )
                        .with_help("see https://browsersl.ist for the query syntax")
                        .into(),
                    );
                }
            }
            list.into_iter().map(Spanned::into_inner).collect()
        }
    };
    CssConfig {
        browsers,
        minify: raw.minify.unwrap_or(defaults.minify),
        fingerprint: raw.fingerprint.unwrap_or(defaults.fingerprint),
    }
}

fn validate_tailwind(
    file: &SourceFile,
    raw: RawTailwind,
    errors: &mut Vec<Error>,
) -> TailwindConfig {
    let version = raw.version.get_ref().trim();
    if let Err(problem) = check_tailwind_version(version) {
        errors.push(
            file.error(
                "motabhai::config::invalid_tailwind_version",
                Some(raw.version.span()),
                format!("`tailwind.version` is not a Tailwind CSS version: {version:?}"),
            )
            .with_label(problem)
            .with_help("pin an exact release such as `4.3.5`")
            .into(),
        );
    }
    let input = match raw.input {
        None => DEFAULT_TAILWIND_INPUT.to_owned(),
        Some(input) => {
            let path = input.get_ref().trim_start_matches('/');
            // Stylesheets are `.css` files, exactly as the build sorts them.
            #[allow(clippy::case_sensitive_file_extension_comparisons)]
            let bad = !path.ends_with(".css")
                || path.contains('\\')
                || path.split('/').any(|s| matches!(s, "" | "." | ".."));
            if bad {
                errors.push(
                    file.error(
                        "motabhai::config::invalid_tailwind_input",
                        Some(input.span()),
                        format!(
                            "`tailwind.input` is not a stylesheet in `assets/`: {:?}",
                            input.get_ref()
                        ),
                    )
                    .with_help("give a `.css` file's path inside `assets/`, such as `css/main.css`")
                    .into(),
                );
            }
            path.to_owned()
        }
    };
    TailwindConfig {
        version: version.to_owned(),
        input,
    }
}

/// Checks for an exact version, `4.3.5` or a pre-release such as
/// `4.0.0-beta.3`, of Tailwind CSS 4 or later.
fn check_tailwind_version(version: &str) -> std::result::Result<(), &'static str> {
    let (release, pre) = version.split_once('-').unwrap_or((version, ""));
    let parts: Vec<&str> = release.split('.').collect();
    let numeric = |p: &&str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    if parts.len() != 3 || !parts.iter().all(numeric) {
        return Err("expected an exact version such as `4.3.5`");
    }
    if version.contains('-')
        && (pre.is_empty() || !pre.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'))
    {
        return Err("the pre-release part is not valid");
    }
    if parts[0].parse::<u32>().unwrap_or(0) < 4 {
        return Err("motabhai needs Tailwind CSS 4 or later");
    }
    Ok(())
}

/// Checks a site URL and returns it with a trailing slash.
fn check_url(url: &str) -> std::result::Result<String, &'static str> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or("it must start with `https://` or `http://`")?;
    let host = rest.split('/').next().unwrap_or_default();
    if host.is_empty() {
        return Err("it has no host");
    }
    if host.contains(char::is_whitespace) || rest.contains(char::is_whitespace) {
        return Err("it contains whitespace");
    }
    if rest.contains(['?', '#']) {
        return Err("it must not have a query or fragment");
    }
    let mut normalized = url.to_owned();
    if !normalized.ends_with('/') {
        normalized.push('/');
    }
    Ok(normalized)
}

/// A loose BCP 47 check: a 2–3 letter language, then `-`-separated subtags of
/// 1–8 letters or digits.
fn is_language_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let primary = parts.next().unwrap_or_default();
    (2..=3).contains(&primary.len())
        && primary.chars().all(|c| c.is_ascii_lowercase())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Config> {
        Config::parse(&SourceFile::new("motabhai.toml", text))
    }

    /// Returns `(code, line, column)` for every error.
    fn errors(text: &str) -> Vec<(&'static str, usize, usize)> {
        parse(text)
            .unwrap_err()
            .into_list()
            .iter()
            .map(|e| {
                let d = e.as_source().expect("error should point into the file");
                let (line, col) = d.line_col().expect("error should have a span");
                (d.code_str(), line, col)
            })
            .collect()
    }

    #[test]
    fn minimal_config_gets_defaults() {
        let config = parse("[project]\nname = \"Site\"\n").unwrap();
        assert_eq!(config.project.name, "Site");
        assert_eq!(config.project.url, None);
        assert_eq!(config.project.language, "en");
        assert_eq!(config.project.base_path(), "/");
    }

    #[test]
    fn url_is_normalized_and_gives_base_path() {
        let config =
            parse("[project]\nname = \"S\"\nurl = \"https://user.github.io/repo\"\n").unwrap();
        assert_eq!(
            config.project.url.as_deref(),
            Some("https://user.github.io/repo/")
        );
        assert_eq!(config.project.base_path(), "/repo/");

        let config = parse("[project]\nname = \"S\"\nurl = \"https://example.com\"\n").unwrap();
        assert_eq!(config.project.base_path(), "/");
    }

    #[test]
    fn syntax_error_has_location() {
        assert_eq!(
            errors("[project]\nname = \"S\nurl = 1\n"),
            vec![("motabhai::toml", 2, 10)]
        );
    }

    #[test]
    fn wrong_type_points_at_value() {
        assert_eq!(
            errors("[project]\nname = 42\n"),
            vec![("motabhai::toml", 2, 8)]
        );
    }

    #[test]
    fn unknown_key_is_rejected() {
        let found = errors("[project]\nname = \"S\"\ntitel = \"x\"\n");
        assert_eq!(found, vec![("motabhai::toml", 3, 1)]);
    }

    #[test]
    fn missing_project_table_is_reported() {
        let err = parse("").unwrap_err();
        assert!(err.to_string().contains("project"), "{err}");
    }

    #[test]
    fn all_validation_errors_are_collected() {
        let found =
            errors("[project]\nname = \"  \"\nurl = \"example.com\"\nlanguage = \"English\"\n");
        assert_eq!(
            found,
            vec![
                ("motabhai::config::empty_name", 2, 8),
                ("motabhai::config::invalid_url", 3, 7),
                ("motabhai::config::invalid_language", 4, 12),
            ]
        );
    }

    #[test]
    fn url_checks() {
        assert!(check_url("https://example.com/blog").is_ok());
        assert!(check_url("ftp://example.com").is_err());
        assert!(check_url("https:///path").is_err());
        assert!(check_url("https://example.com/?a=1").is_err());
        assert!(check_url("https://exa mple.com").is_err());
    }

    #[test]
    fn language_tags() {
        for ok in ["en", "de", "pt-BR", "zh-Hant-TW", "yue"] {
            assert!(is_language_tag(ok), "{ok}");
        }
        for bad in ["", "e", "EN", "english", "en-", "en_US"] {
            assert!(!is_language_tag(bad), "{bad}");
        }
    }
}
