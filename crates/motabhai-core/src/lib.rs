//! Config, models, field types, content database and query API.
//!
//! Load a project with [`Project::discover`] or [`Project::open`], then its
//! content with [`Database::load`]. Records are looked up with
//! [`Database::get`] and [`Database::resolve_url`], and listed with
//! [`Query`].

pub mod config;
pub mod db;
mod de;
pub mod error;
pub mod field;
pub mod model;
pub mod project;
pub mod query;
mod record;

/// The date crate behind [`Value::Date`] and [`Value::DateTime`], re-exported
/// so other crates use the same version.
pub use jiff;

pub use config::{CONFIG_FILE, Config, CssConfig, ProjectConfig, TailwindConfig};
pub use db::{Attachment, Database, Record, Resolved};
pub use error::{Error, Result, SourceDiagnostic, SourceFile};
pub use field::{Field, FieldType, Value};
pub use model::{Model, Models};
pub use project::Project;
pub use query::{Filter, OrderKey, Query};
