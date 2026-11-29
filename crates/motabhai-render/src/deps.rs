//! Recording the inputs a render reads.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

/// Something a build output was made from. A change to it means the output
/// may be stale.
///
/// Recording happens where the template layer touches the project: record
/// objects, queries, the template loader, `bag()`, `config` and the link
/// filters. A render therefore records exactly what it read, including
/// lookups that found nothing, so that a page asking for a record or
/// template that does not exist yet is rebuilt once it does.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Dependency {
    /// A file in `assets/`, by its path in that directory, such as
    /// `css/main.css`: its bytes.
    Asset(String),
    /// The URL `asseturl` gives a file in `assets/`, by its path there.
    /// A fingerprinted stylesheet's URL changes with its content; other
    /// assets keep theirs.
    AssetUrl(String),
    /// An attachment file, by content path, such as `/blog/post/hero.jpg`.
    Attachment(String),
    /// A query that ran, by its [`Query::key`](motabhai_core::Query::key).
    /// What it depends on is its result: which records it returned, in
    /// which order. What a page reads from those records is recorded
    /// separately, as [`Record`](Self::Record) dependencies. Recorded
    /// whenever a query runs, including for `prev` and `next`.
    Query(String),
    /// `motabhai.toml`, including the base path every link is made with.
    Config,
    /// A file in `databags/`, by name without `.toml`.
    Databag(String),
    /// Every file under a directory of the project, such as `templates`:
    /// their names and bytes. Tailwind CSS output depends on these, since
    /// it scans them for class names.
    Directory(String),
    /// A record, by [key](motabhai_core::Record::key): its content files
    /// and its attachments. Recorded when a template reads anything from
    /// it, or looks it up.
    Record(String),
    /// What `sitemap.xml` lists: every page it names, in order.
    Sitemap,
    /// The stylesheet a running `tailwindcss --watch` keeps writing, during
    /// `motabhai serve`.
    Tailwind,
    /// A file in `templates/`, by template name, such as `layout.html`.
    Template(String),
    /// A thumbnail a template asked for, by its
    /// [`ThumbnailSpec::key`](crate::ThumbnailSpec::key): where it is served
    /// and its size.
    Thumbnail(String),
}

impl fmt::Display for Dependency {
    /// One line per dependency, as scenarios and build logs show them:
    /// `record /blog`, `template layout.html`, `config`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Asset(path) => write!(f, "asset {path}"),
            Self::AssetUrl(path) => write!(f, "asseturl {path}"),
            Self::Directory(name) => write!(f, "directory {name}"),
            Self::Tailwind => f.write_str("tailwind"),
            Self::Thumbnail(key) => write!(f, "thumbnail {key}"),
            Self::Attachment(path) => write!(f, "attachment {path}"),
            Self::Query(key) => write!(f, "query {key}"),
            Self::Config => f.write_str("config"),
            Self::Databag(name) => write!(f, "databag {name}"),
            Self::Record(path) => write!(f, "record {path}"),
            Self::Sitemap => f.write_str("sitemap"),
            Self::Template(name) => write!(f, "template {name}"),
        }
    }
}

impl Dependency {
    /// The kind of dependency, as the first word of its display form:
    /// `asset`, `asseturl`, `attachment`, `query`, `config`, `databag`,
    /// `directory`, `record`, `sitemap`, `tailwind`, `template` or
    /// `thumbnail`.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Asset(_) => "asset",
            Self::AssetUrl(_) => "asseturl",
            Self::Directory(_) => "directory",
            Self::Tailwind => "tailwind",
            Self::Thumbnail(_) => "thumbnail",
            Self::Attachment(_) => "attachment",
            Self::Query(_) => "query",
            Self::Config => "config",
            Self::Databag(_) => "databag",
            Self::Record(_) => "record",
            Self::Sitemap => "sitemap",
            Self::Template(_) => "template",
        }
    }

    /// What the dependency names: a path, template, databag or query key.
    /// Empty for [`Config`](Self::Config), [`Sitemap`](Self::Sitemap) and
    /// [`Tailwind`](Self::Tailwind).
    #[must_use]
    pub fn key(&self) -> &str {
        match self {
            Self::Asset(key)
            | Self::AssetUrl(key)
            | Self::Directory(key)
            | Self::Thumbnail(key)
            | Self::Attachment(key)
            | Self::Query(key)
            | Self::Databag(key)
            | Self::Record(key)
            | Self::Template(key) => key,
            Self::Config | Self::Tailwind | Self::Sitemap => "",
        }
    }

    /// The dependency with this [`kind`](Self::kind) and
    /// [`key`](Self::key), or `None` for an unknown kind.
    #[must_use]
    pub fn from_parts(kind: &str, key: &str) -> Option<Self> {
        let key = key.to_owned();
        Some(match kind {
            "asset" => Self::Asset(key),
            "asseturl" => Self::AssetUrl(key),
            "directory" => Self::Directory(key),
            "tailwind" => Self::Tailwind,
            "thumbnail" => Self::Thumbnail(key),
            "attachment" => Self::Attachment(key),
            "query" => Self::Query(key),
            "config" => Self::Config,
            "databag" => Self::Databag(key),
            "record" => Self::Record(key),
            "sitemap" => Self::Sitemap,
            "template" => Self::Template(key),
            _ => return None,
        })
    }
}

/// The dependencies of one render, shared by every object it hands out.
#[derive(Debug, Clone, Default)]
pub(crate) struct Recorder(Arc<Mutex<BTreeSet<Dependency>>>);

impl Recorder {
    pub(crate) fn add(&self, dependency: Dependency) {
        self.lock().insert(dependency);
    }

    pub(crate) fn take(&self) -> BTreeSet<Dependency> {
        std::mem::take(&mut *self.lock())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeSet<Dependency>> {
        // A panic while recording leaves a usable set behind.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
