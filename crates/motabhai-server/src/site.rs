//! The served site: its build status, and the one place builds run.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Instant, SystemTime};

use miette::{Diagnostic, GraphicalReportHandler, GraphicalTheme};
use motabhai_build::{Options, Tailwind, Watch};
use motabhai_core::{CONFIG_FILE, Project};
use tokio::sync::{broadcast, watch};

use crate::deploy::Deploys;

/// How the last build went.
#[derive(Debug, Clone)]
pub(crate) enum Outcome {
    /// No build has finished yet.
    Pending,
    /// The last build succeeded.
    Built {
        rebuilt: usize,
        unchanged: usize,
        removed: usize,
    },
    /// The last build failed with this report, as plain text.
    Failed(String),
}

/// The build status: how the last build went, and whether one runs now.
#[derive(Debug, Clone)]
pub(crate) struct Status {
    pub outcome: Outcome,
    /// Whether a build is running.
    pub building: bool,
    /// When the last build ended.
    pub finished: Option<SystemTime>,
    /// How long the last build took, in milliseconds.
    pub millis: u128,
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
    /// The build status, sent to every listener when it changes.
    status: watch::Sender<Status>,
    /// Where the last build that worked put each file of `assets/`, which
    /// the admin's live preview links to. `None` until a build has worked.
    asset_urls: RwLock<Option<Arc<HashMap<String, String>>>>,
    /// Set by every relevant file event, cleared when a build starts.
    dirty: AtomicBool,
    /// Held while a build or a deploy runs, so they never overlap.
    building: Mutex<()>,
    /// The deploy started from the admin that runs now, or the last one.
    deploys: Deploys,
    /// Sent to after every build that changed what is served.
    reloads: broadcast::Sender<()>,
    /// Whether the admin UI is served.
    admin: bool,
    /// The output images of the notebooks the admin showed last.
    notebook_outputs: crate::admin::OutputCache,
    /// The private Jupyter Server that runs notebook cells, once a run
    /// started it. Stopped by [`Site::shutdown`].
    jupyter: Arc<crate::jupyter::Jupyter>,
    /// The run key: 32 random bytes in hex, made when the server starts and
    /// never logged. The edit page of a notebook carries it while running
    /// is on, and requests that run, interrupt or restart must send it
    /// back (`admin/execute.rs`). `None` when no randomness was to be had:
    /// then nothing runs.
    run_key: Option<String>,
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
            status: watch::channel(Status {
                outcome: Outcome::Pending,
                building: false,
                finished: None,
                millis: 0,
            })
            .0,
            asset_urls: RwLock::new(None),
            // The first build is still to come.
            dirty: AtomicBool::new(true),
            building: Mutex::new(()),
            deploys: Deploys::default(),
            reloads: broadcast::channel(16).0,
            admin,
            notebook_outputs: crate::admin::OutputCache::default(),
            jupyter: Arc::default(),
            run_key: crate::jupyter::random_hex(32).ok(),
        }
    }

    /// The run key (see the field), for the edit page.
    pub fn run_key(&self) -> Option<&str> {
        self.run_key.as_deref()
    }

    /// Whether `sent` is the run key, compared in constant time.
    pub fn is_run_key(&self, sent: Option<&[u8]>) -> bool {
        let (Some(key), Some(sent)) = (self.run_key.as_deref(), sent) else {
            return false;
        };
        let key = key.as_bytes();
        if key.len() != sent.len() {
            return false;
        }
        key.iter()
            .zip(sent)
            .fold(0_u8, |diff, (a, b)| diff | (a ^ b))
            == 0
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether the admin UI is served.
    pub fn admin(&self) -> bool {
        self.admin
    }

    /// The output images of the notebooks the admin showed last.
    pub fn notebook_outputs(&self) -> &crate::admin::OutputCache {
        &self.notebook_outputs
    }

    /// The Jupyter Server that runs notebook cells.
    pub fn jupyter(&self) -> &Arc<crate::jupyter::Jupyter> {
        &self.jupyter
    }

    /// Stops what the site started that outlives a request: the Jupyter
    /// Server and its kernels. For the dev server's shutdown.
    pub async fn shutdown(&self) {
        self.jupyter.stop().await;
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
        self.status.borrow().clone()
    }

    /// The build status now and after every change.
    pub fn watch_status(&self) -> watch::Receiver<Status> {
        self.status.subscribe()
    }

    pub fn deploys(&self) -> &Deploys {
        &self.deploys
    }

    /// Runs `work` while no build runs, and with builds waiting for it.
    /// Blocks.
    pub fn exclusive<T>(&self, work: impl FnOnce() -> T) -> T {
        let _building = self.building.lock().unwrap_or_else(PoisonError::into_inner);
        work()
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
        self.status.send_modify(|status| status.building = true);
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
        let millis = started.elapsed().as_millis();
        let (outcome, changed) = match result {
            Ok(build) => {
                let rebuilt = build.rebuilt().count();
                let unchanged = build.artifacts.len() - rebuilt;
                let removed = build.removed.len();
                let mut line =
                    format!("built in {millis} ms: {rebuilt} rebuilt, {unchanged} unchanged");
                if removed > 0 {
                    let _ = write!(line, ", {removed} removed");
                }
                println!("{line}");
                for unfinished in &build.unfinished {
                    eprintln!("warning: {unfinished}");
                }
                let changed = !matches!(self.status.borrow().outcome, Outcome::Built { .. })
                    || rebuilt > 0
                    || removed > 0;
                *self
                    .asset_urls
                    .write()
                    .unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(build.asset_urls()));
                let outcome = Outcome::Built {
                    rebuilt,
                    unchanged,
                    removed,
                };
                (outcome, changed)
            }
            Err(error) => {
                let text = plain_report(&error);
                eprintln!("{:?}", miette::Report::new(error));
                eprintln!("build failed in {millis} ms; the previous output is still served");
                (Outcome::Failed(text), true)
            }
        };
        self.status.send_replace(Status {
            outcome,
            building: false,
            finished: Some(SystemTime::now()),
            millis,
        });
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
