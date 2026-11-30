//! Deploys started from the admin.
//!
//! A deploy runs `motabhai deploy <target> --output <dir>` with the server's
//! own executable, in the project root, so its hooks, checks and build are
//! exactly the command line's. Its output is kept as it arrives, for the
//! admin to show and stream.
//!
//! - **One at a time:** starting a deploy while one runs is refused.
//! - **Builds wait:** the deploy builds into the directory the dev server
//!   serves, so it holds the site's build lock while it runs; dev-server
//!   rebuilds (and page requests, which wait for them) wait for it. The
//!   site is marked dirty and rebuilt afterwards.
//! - **No secrets:** the child inherits the server's environment, which is
//!   how credentials reach it. Nothing here reads them, and the output
//!   shown is only what the command prints.

use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use tokio::sync::watch;

use crate::site::Site;

/// The deploys of one server: the one running, or the last one.
#[derive(Debug, Default)]
pub(crate) struct Deploys {
    current: Mutex<Option<Arc<Run>>>,
}

/// One deploy, running or finished.
#[derive(Debug)]
pub(crate) struct Run {
    /// The target's name.
    pub target: String,
    /// Where the target publishes to, as the admin shows it.
    pub destination: String,
    pub started: SystemTime,
    progress: watch::Sender<Progress>,
}

/// What a deploy has printed so far, and how it ended.
#[derive(Debug, Clone, Default)]
pub(crate) struct Progress {
    /// Standard output and error, as they arrived, with line endings
    /// normalised to `\n`.
    pub output: String,
    /// `None` while it runs, then whether it succeeded.
    pub succeeded: Option<bool>,
}

impl Progress {
    /// `running`, `succeeded` or `failed`.
    pub fn state(&self) -> &'static str {
        match self.succeeded {
            None => "running",
            Some(true) => "succeeded",
            Some(false) => "failed",
        }
    }
}

impl Run {
    pub fn progress(&self) -> Progress {
        self.progress.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<Progress> {
        self.progress.subscribe()
    }

    fn append(&self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        self.progress.send_modify(|p| p.output.push_str(&text));
    }

    fn finish(&self, succeeded: bool) {
        self.progress.send_modify(|p| p.succeeded = Some(succeeded));
    }
}

impl Deploys {
    /// The deploy running now, or the last one since the server started.
    pub fn last(&self) -> Option<Arc<Run>> {
        self.current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Starts deploying to `target`, which publishes to `destination`, in
    /// the background. Refuses with the deploy that is running, if any.
    pub fn start(
        &self,
        site: &Arc<Site>,
        target: &str,
        destination: String,
    ) -> Result<Arc<Run>, Arc<Run>> {
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(running) = current.as_ref()
            && running.progress.borrow().succeeded.is_none()
        {
            return Err(running.clone());
        }
        let run = Arc::new(Run {
            target: target.to_owned(),
            destination,
            started: SystemTime::now(),
            progress: watch::channel(Progress::default()).0,
        });
        *current = Some(run.clone());
        drop(current);
        let site = site.clone();
        let running = run.clone();
        std::thread::spawn(move || {
            let succeeded = site.exclusive(|| execute(&site, &running));
            running.finish(succeeded);
            site.mark_dirty();
            site.rebuild();
        });
        Ok(run)
    }
}

/// Runs `motabhai deploy`, collecting its output. Returns whether it
/// succeeded.
fn execute(site: &Site, run: &Run) -> bool {
    let program = match std::env::current_exe() {
        Ok(program) => program,
        Err(error) => {
            run.append(&format!("cannot find the motabhai executable: {error}\n"));
            return false;
        }
    };
    run.append(&format!("$ motabhai deploy {}\n", run.target));
    let child = Command::new(program)
        .arg("deploy")
        .arg(&run.target)
        .arg("--output")
        .arg(site.output_dir())
        .current_dir(site.root())
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            run.append(&format!("cannot run motabhai deploy: {error}\n"));
            return false;
        }
    };
    let succeeded = std::thread::scope(|scope| {
        if let Some(stdout) = child.stdout.take() {
            scope.spawn(|| collect(stdout, run));
        }
        if let Some(stderr) = child.stderr.take() {
            scope.spawn(|| collect(stderr, run));
        }
        child.wait()
    });
    match succeeded {
        Ok(status) => status.success(),
        Err(error) => {
            run.append(&format!("cannot wait for motabhai deploy: {error}\n"));
            false
        }
    }
}

/// Appends what `stream` prints to `run`'s output, line by line.
fn collect(stream: impl Read, run: &Run) {
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        run.append(&String::from_utf8_lossy(&line));
        line.clear();
    }
}
