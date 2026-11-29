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
}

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
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProject {
    name: Spanned<String>,
    url: Option<Spanned<String>>,
    language: Option<Spanned<String>>,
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

    Error::from_many(errors)?;
    Ok(Config {
        project: ProjectConfig {
            name,
            url,
            language,
        },
    })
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
