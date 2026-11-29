//! State shared by every render, and the state of one render.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use minijinja::{Error as TemplateError, ErrorKind};
use motabhai_core::{Database, SourceFile};

use crate::deps::{Dependency, Recorder};

/// What every render reads: the database, templates and databags, all
/// loaded once per build.
#[derive(Debug)]
pub(crate) struct Shared {
    pub db: Arc<Database>,
    pub root: PathBuf,
    /// Template sources by name, such as `partials/nav.html`.
    pub templates: HashMap<String, SourceFile>,
    /// Parsed databags by name, with their source.
    pub databags: HashMap<String, (SourceFile, minijinja::Value)>,
}

/// One render: what it has read so far, and the page it renders.
#[derive(Debug)]
pub(crate) struct Ctx {
    pub shared: Arc<Shared>,
    pub deps: Recorder,
    /// The URL path of the page being rendered, which relative links in
    /// templates resolve against.
    pub page_url: String,
    /// The error code for the error being raised, set by motabhai's own
    /// filters, functions and objects. MiniJinja errors carry only a kind, so
    /// the code travels beside them.
    code: Mutex<Option<&'static str>>,
}

impl Ctx {
    pub fn new(shared: Arc<Shared>, page_url: String) -> Self {
        Self {
            shared,
            deps: Recorder::default(),
            page_url,
            code: Mutex::new(None),
        }
    }

    pub fn db(&self) -> &Database {
        &self.shared.db
    }

    pub fn record(&self, dependency: Dependency) {
        self.deps.add(dependency);
    }

    /// The site's base path. Reading it makes the page depend on the config.
    pub fn base_path(&self) -> &str {
        self.record(Dependency::Config);
        self.db().config().project.base_path()
    }

    /// Makes an error with a motabhai error code.
    pub fn fail(&self, code: &'static str, message: impl Into<String>) -> TemplateError {
        *self.code.lock().unwrap_or_else(PoisonError::into_inner) = Some(code);
        TemplateError::new(ErrorKind::InvalidOperation, message.into())
    }

    /// The code set by the last [`fail`](Self::fail), if any.
    pub fn take_code(&self) -> Option<&'static str> {
        self.code
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}
