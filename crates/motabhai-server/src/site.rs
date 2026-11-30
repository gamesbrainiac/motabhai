//! The served site: its build status, and the one place builds run.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Instant;

use miette::{Diagnostic, GraphicalReportHandler, GraphicalTheme};
use motabhai_build::{Options, Tailwind, Watch};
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
    /// The stylesheet `tailwindcss --watch` writes, relative to `root`.
    tailwind_output: PathBuf,
    /// The running `tailwindcss --watch`, for a site that uses Tailwind.
    tailwind: Mutex<Option<Watch>>,
    base_path: RwLock<String>,
    status: RwLock<Status>,
    /// Where the last build that worked put each file of `assets/`, which
    /// the admin's live preview links to. `None` until a build has worked.
    asset_urls: RwLock<Option<Arc<HashMap<String, String>>>>,
    /// Set by every relevant file event, cleared when a build starts.
    dirty: AtomicBool,
    /// Held while a build runs, so builds never overlap.
    building: Mutex<()>,
    /// Sent to after every build that changed what is served.
    reloads: broadcast::Sender<()>,
    /// Whether the admin UI is served.
    admin: bool,
}

impl Site {
    pub fn new(project: &Project, output_dir: PathBuf, admin: bool) -> Self {
        let root = project
            .root()
            .canonicalize()
            .unwrap_or_else(|_| project.root().to_path_buf());
        let tailwind_output = motabhai_build::tailwind_watch_path(project, &output_dir)
            .strip_prefix(project.root())
            .map_or_else(|_| PathBuf::new(), Path::to_path_buf);
        Self {
            root,
            output_dir,
            tailwind_output,
            tailwind: Mutex::new(None),
            base_path: RwLock::new(project.config().project.base_path().to_owned()),
            status: RwLock::new(Status::Pending),
            asset_urls: RwLock::new(None),
            // The first build is still to come.
            dirty: AtomicBool::new(true),
            building: Mutex::new(()),
            reloads: broadcast::channel(16).0,
            admin,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether the admin UI is served.
    pub fn admin(&self) -> bool {
        self.admin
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

    /// Where the last build that worked put each file of `assets/`, by its
    /// path there, or `None` if no build has worked yet.
    pub fn asset_urls(&self) -> Option<Arc<HashMap<String, String>>> {
        self.asset_urls
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.reloads.subscribe()
    }

    /// Whether a change to `path` can change the build: anything under the
    /// input directories, `motabhai.toml`, and the stylesheet Tailwind
    /// writes.
    pub fn is_input(&self, path: &Path) -> bool {
        let Ok(relative) = path.strip_prefix(&self.root) else {
            return false;
        };
        if relative == self.tailwind_output {
            return true;
        }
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
            let mut options = Options::new();
            if let Some(watched) = self.watch_tailwind(&project)? {
                options = options.with_tailwind_watch(watched);
            }
            motabhai_build::build_with(&project, &self.output_dir, &options)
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
                *self
                    .asset_urls
                    .write()
                    .unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(build.asset_urls()));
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

impl Site {
    /// Keeps `tailwindcss --watch` running while the site uses Tailwind,
    /// restarting it if its config changed or it stopped. Returns the file
    /// it writes.
    fn watch_tailwind(&self, project: &Project) -> motabhai_core::Result<Option<PathBuf>> {
        let mut watch = self.tailwind.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(config) = &project.config().tailwind else {
            *watch = None;
            return Ok(None);
        };
        if let Some(running) = watch.as_mut()
            && running.serves(config)
        {
            return Ok(Some(running.output().to_path_buf()));
        }
        // Stop the old one before the new one takes over its output.
        *watch = None;
        let output = self.root.join(&self.tailwind_output);
        let started = Watch::start(&Tailwind::from_env(), project, config, &output)?;
        *watch = Some(started);
        Ok(Some(output))
    }
}

/// A report as the terminal shows it, without colour.
pub(crate) fn plain_report(error: &dyn Diagnostic) -> String {
    let mut text = String::new();
    let handler =
        GraphicalReportHandler::new_themed(GraphicalTheme::unicode_nocolor()).with_context_lines(2);
    if handler.render_report(&mut text, error).is_err() {
        text = error.to_string();
    }
    text
}
