//! The served site: its build status, and the one place builds run.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError, RwLock};
use std::time::Instant;

use miette::{Diagnostic, GraphicalReportHandler, GraphicalTheme};
use motabhai_core::{CONFIG_FILE, Project};
use tokio::sync::broadcast;

/// How the last build went.
#[derive(Debug, Clone)]
pub(crate) enum Status {
    /// No build has finished yet.
    Pending,
    /// The last build succeeded.
    Built,
    /// The last build failed with this report, as plain text.
    Failed(String),
}

#[derive(Debug)]
pub(crate) struct Site {
    /// The project root, with symlinks resolved, as file events name it.
    root: PathBuf,
    output_dir: PathBuf,
    base_path: RwLock<String>,
    status: RwLock<Status>,
    /// Set by every relevant file event, cleared when a build starts.
    dirty: AtomicBool,
    /// Held while a build runs, so builds never overlap.
    building: Mutex<()>,
    /// Sent to after every build that changed what is served.
    reloads: broadcast::Sender<()>,
}

impl Site {
    pub fn new(project: &Project, output_dir: PathBuf) -> Self {
        let root = project
            .root()
            .canonicalize()
            .unwrap_or_else(|_| project.root().to_path_buf());
        Self {
            root,
            output_dir,
            base_path: RwLock::new(project.config().project.base_path().to_owned()),
            status: RwLock::new(Status::Pending),
            // The first build is still to come.
            dirty: AtomicBool::new(true),
            building: Mutex::new(()),
            reloads: broadcast::channel(16).0,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn output_dir(&self) -> &Path {
        &self.output_dir
    }

    /// The base path pages are served under, such as `/` or `/repo/`.
    pub fn base_path(&self) -> String {
        self.base_path
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn status(&self) -> Status {
        self.status
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.reloads.subscribe()
    }

    /// Whether a change to `path` can change the build.
    pub fn is_input(&self, path: &Path) -> bool {
        let Ok(relative) = path.strip_prefix(&self.root) else {
            return false;
        };
        let Some(first) = relative.components().next() else {
            return false;
        };
        let first = first.as_os_str();
        first == CONFIG_FILE || motabhai_build::INPUT_DIRS.iter().any(|dir| first == *dir)
    }

    pub fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::SeqCst);
    }

    /// Builds if anything changed since the last build, waiting for a build
    /// that is already running. Blocks.
    pub fn rebuild(&self) {
        let _building = self.building.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.dirty.swap(false, Ordering::SeqCst) {
            return;
        }
        let started = Instant::now();
        // The project is opened again so that config changes apply.
        let result = Project::open(&self.root).and_then(|project| {
            project.config().project.base_path().clone_into(
                &mut self
                    .base_path
                    .write()
                    .unwrap_or_else(PoisonError::into_inner),
            );
            motabhai_build::build(&project, &self.output_dir)
        });
        let elapsed = started.elapsed().as_millis();
        let mut status = self.status.write().unwrap_or_else(PoisonError::into_inner);
        let changed = match result {
            Ok(build) => {
                let rebuilt = build.rebuilt().count();
                let unchanged = build.artifacts.len() - rebuilt;
                let mut line =
                    format!("built in {elapsed} ms: {rebuilt} rebuilt, {unchanged} unchanged");
                if !build.removed.is_empty() {
                    let _ = write!(line, ", {} removed", build.removed.len());
                }
                println!("{line}");
                let changed =
                    !matches!(*status, Status::Built) || rebuilt > 0 || !build.removed.is_empty();
                *status = Status::Built;
                changed
            }
            Err(error) => {
                let text = plain_report(&error);
                eprintln!("{:?}", miette::Report::new(error));
                eprintln!("build failed in {elapsed} ms; the previous output is still served");
                *status = Status::Failed(text);
                true
            }
        };
        drop(status);
        if changed {
            // No receivers is fine: no browser is open.
            let _ = self.reloads.send(());
        }
    }
}

/// A report as the terminal shows it, without colour.
fn plain_report(error: &dyn Diagnostic) -> String {
    let mut text = String::new();
    let handler =
        GraphicalReportHandler::new_themed(GraphicalTheme::unicode_nocolor()).with_context_lines(2);
    if handler.render_report(&mut text, error).is_err() {
        text = error.to_string();
    }
    text
}
