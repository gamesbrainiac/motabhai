//! Config, models, field types, content database, query API, and writing
//! records back to their files.
//!
//! Load a project with [`Project::discover`] or [`Project::open`], then its
//! content with [`Database::load`]. Records are looked up with
//! [`Database::get`] and [`Database::resolve_url`], and listed with
//! [`Query`]. The [`edit`] module changes records on disk, as the admin UI
//! does.

pub mod config;
pub mod databags;
pub mod db;
mod de;
pub mod edit;
pub mod error;
pub mod field;
pub mod media;
pub mod model;
pub mod notebook;
pub mod project;
pub mod query;
mod record;

/// The date crate behind [`Value::Date`] and [`Value::DateTime`], re-exported
/// so other crates use the same version.
pub use jiff;

pub use config::{
    Alternative, CONFIG_FILE, Config, CssConfig, DeployKind, DeployTarget, Hooks, NotebookConfig,
    ProjectConfig, THEMES_DIR, TailwindConfig, installed_themes, is_theme_name, set_theme,
};
pub use db::{
    Attachment, Database, Record, Resolved, attachment_key, record_key, split_attachment_key,
    split_key,
};
pub use error::{Error, Result, SourceDiagnostic, SourceFile};
pub use field::{Block, Field, FieldType, Value};
pub use model::{BlockModel, Format, Model, Models};
pub use project::Project;
pub use query::{Filter, OrderKey, Query};
pub use record::slugify;
