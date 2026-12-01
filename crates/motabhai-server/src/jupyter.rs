//! Jupyter Server as a private child process of the dev server (design D1,
//! D2 and D4 of the `notebook-execution` change).
//!
//! The admin's pages never talk to Jupyter: the dev server is its only
//! client, and the browser sees only the admin's four narrow endpoints
//! (`admin/execute.rs`). This module owns everything about the child:
//!
//! - **Finding it.** `[notebook] jupyter` names the program
//!   (`NotebookConfig::program`: a bare name is looked up on the PATH, a
//!   path with a directory in it is relative to the site). It counts as
//!   found when `jupyter server --version` answers 2.x and `jupyter
//!   nbconvert --version` succeeds; its kernels are the names `jupyter
//!   kernelspec list --json` lists. These probes start no server and run
//!   no code. A program found is remembered, with its kernels, for
//!   [`PROBE_TTL`]; one not found is not remembered, so installing Jupyter
//!   or a kernel is noticed without restarting ([`Jupyter::probe`]).
//! - **Starting it,** on the first run only ([`Jupyter::run`]): a free
//!   loopback port is picked by binding `127.0.0.1:0` and letting it go,
//!   and the server is started with the options of [`server_args`], bound
//!   to `127.0.0.1` on that port, its root the site's `content` directory,
//!   no browser, no terminals. Its token is 32 random bytes in hex, written
//!   into its config file (`c.IdentityProvider.token`, the Jupyter Server 2
//!   name of the setting), in a private directory made for it (mode 0700;
//!   the file is created anew with mode 0600): never on its command line,
//!   where other users could read it, and never in its environment, which
//!   its kernels inherit and a cell could print. Its runtime files (which
//!   name the token too, and the kernels' connection files) go to that
//!   directory (`JUPYTER_RUNTIME_DIR`, the one setting Jupyter reads only
//!   from the environment), removed when it stops. The server is ready
//!   when `GET /api/status` answers with the token, within 30 seconds
//!   (`MOTABHAI_JUPYTER_START_SECS` shortens that for scenarios), and must
//!   report version 2 on `GET /api`. Its standard error is kept, the last
//!   lines only, for reports. A server that exited is noticed by the next
//!   run, which starts another.
//! - **Stopping it,** when the dev server shuts down ([`Jupyter::stop`],
//!   from `serve`'s Ctrl-C or SIGTERM handling), when it has had no
//!   kernels for a while, and when the site no longer wants it: running
//!   turned off, or `jupyter` naming another program ([`Jupyter::retire`]).
//!   Its sessions are deleted first (which stops their kernels), then
//!   `POST /api/shutdown`; if that is not answered, SIGTERM, on which
//!   Jupyter also stops its kernels; and after 5 seconds the child's
//!   process group is killed. On Unix the child is started as the leader of
//!   its own process group, so a Ctrl-C in the dev server's terminal does
//!   not reach it and the group can be killed; kernels are not in that
//!   group (Jupyter starts each in a session of its own). On Windows the
//!   child alone is killed (untested, like the rest of running on
//!   Windows). The handle kills the child when it is dropped
//!   (`kill_on_drop`), which covers panics.
//! - **When the dev server is killed** (SIGKILL, a crash) nothing of it
//!   runs, so the child watches for that itself: its standard input is a
//!   pipe only the dev server holds, and its config file starts a thread
//!   that waits for that pipe to close and then sends the server SIGTERM,
//!   so it stops its kernels and exits. Kernels (`ipykernel`) also exit by
//!   themselves when their parent, the server, is gone: they poll for it
//!   (`JPY_PARENT_PID`). As a last resort the server is started with
//!   `shutdown_no_activity_timeout` and kernel culling, both far longer
//!   than the idle times below, so even an orphan exits eventually.
//! - **Sessions.** Each notebook record, in each language, gets one Jupyter
//!   session, made on its first run with `path` set to the record's
//!   notebook file relative to `content/`, so Jupyter starts its kernel in
//!   the record's directory and relative paths reach the post's
//!   attachments; the kernel is the one the notebook's
//!   `metadata.kernelspec.name` names. Cells of one notebook run one at a
//!   time: a run waits for the one before it. Making a session holds only
//!   that notebook's lock, so other notebooks can be interrupted or
//!   restarted while a kernel starts.
//! - **Running** ([`Jupyter::run`]) opens the kernel's channels
//!   (`/api/kernels/<id>/channels`, Jupyter's messaging protocol as JSON
//!   text frames, the default when no subprotocol is asked for), sends one
//!   `execute_request` with `allow_stdin: false`, and turns the `iopub`
//!   messages answering it into [`RunEvent`]s until the kernel is idle and
//!   has replied. With `allow_stdin: false` code calling `input()` gets
//!   `StdinNotImplementedError` from the kernel, an ordinary error output:
//!   input prompts are not supported. Stream text is collected and sent at
//!   most every [`FLUSH_EVERY`]: what was added to a stream output already
//!   sent goes as [`RunEvent::Append`] while the text is plain, and the
//!   whole output otherwise ([`Outputs`]). A stream output keeps at most
//!   [`STREAM_LIMIT`] bytes of text and a run [`RUN_STREAM_LIMIT`] in all;
//!   what is dropped is counted in a last line. A message larger than
//!   [`message_limit`] ends the run with `output_too_large`, interrupting
//!   the cell; the kernel and its state stay. A run whose client went away
//!   runs to its end anyway (its events go nowhere); Interrupt stops it.
//! - **Interrupt and restart** go through Jupyter's kernel API. An
//!   interrupt that comes before the cell's request went out is sent again
//!   once it has. A cell is `interrupted` when the kernel's reply says so
//!   (`KeyboardInterrupt`, or `abort`). A restart ends a running cell's
//!   events at once, and the next run says the kernel was restarted. A
//!   kernel Jupyter reports `dead` or `restarting` during a run (it died)
//!   ends the run with a problem; its session is dropped and the next run
//!   makes a new kernel, saying so.
//! - **Idle kernels are stopped** (D4): a reaper deletes a session after 30
//!   minutes without a run, and stops the server after 5 minutes without
//!   sessions; `MOTABHAI_KERNEL_IDLE_SECS` and `MOTABHAI_JUPYTER_IDLE_SECS`
//!   shorten them for scenarios ([`seconds`]).
//!
//! Nothing here sends the token, the port or the private directory
//! anywhere but to Jupyter: the problems it reports are written here, and
//! the standard error they quote is scrubbed of them ([`Server::scrub`]).
//! A cell's code is another matter: it runs as the user, so it can read
//! the server's files and talk to it like any program of the user's.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, BufReader};
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;

/// How long a probe of the Jupyter program may take.
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// How long one call to Jupyter's REST API may take. Starting a kernel is
/// the slowest.
const CALL_TIMEOUT: Duration = Duration::from_secs(60);

/// How long a server has to stop after being asked before its process
/// group is killed.
const STOP_GRACE: Duration = Duration::from_secs(5);

/// How many lines of the server's standard error are kept.
const STDERR_LINES: usize = 40;

/// How long a Jupyter program found, and its kernels, are remembered.
pub(crate) const PROBE_TTL: Duration = Duration::from_secs(30);

/// How often a run sends the stream text collected since it last did.
pub(crate) const FLUSH_EVERY: Duration = Duration::from_millis(100);

/// The most text, in bytes, one stream output keeps.
pub(crate) const STREAM_LIMIT: usize = 1024 * 1024;

/// The most stream text, in bytes, one run keeps in all.
pub(crate) const RUN_STREAM_LIMIT: usize = 4 * 1024 * 1024;

/// The largest message from a kernel's channels a run reads, in bytes:
/// 32 MiB, or `MOTABHAI_JUPYTER_MESSAGE_LIMIT` (bytes) for scenarios.
pub(crate) fn message_limit() -> usize {
    std::env::var("MOTABHAI_JUPYTER_MESSAGE_LIMIT")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(32 * 1024 * 1024)
}

/// `bytes` for a person: whole MiB when it is a number of them.
fn size(bytes: usize) -> String {
    const MIB: usize = 1024 * 1024;
    if bytes.is_multiple_of(MIB) {
        format!("{} MiB", bytes / MIB)
    } else {
        format!("{bytes} bytes")
    }
}

/// A duration read from the environment variable `var` in whole seconds,
/// or `default` when it is not set to a positive number. Every time this
/// module waits for something long is read through here, so scenarios can
/// shorten it.
pub(crate) fn seconds(var: &str, default: u64) -> Duration {
    let secs = std::env::var(var)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(default);
    Duration::from_secs(secs)
}

/// How long the server may take to answer after it is started.
fn start_timeout() -> Duration {
    seconds("MOTABHAI_JUPYTER_START_SECS", 30)
}

/// How long a notebook's kernel lives without a run.
fn kernel_idle() -> Duration {
    seconds("MOTABHAI_KERNEL_IDLE_SECS", 30 * 60)
}

/// How long the server lives without kernels.
fn server_idle() -> Duration {
    seconds("MOTABHAI_JUPYTER_IDLE_SECS", 5 * 60)
}

// Finding Jupyter.

/// What probing a Jupyter program found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Found {
    /// A Jupyter Server 2 with nbconvert, and the names of its kernels.
    Yes {
        /// The installed kernels' names, sorted.
        kernels: Vec<String>,
    },
    /// No program by that name, or not a Jupyter Server 2 with nbconvert.
    No,
}

/// The standard output of `program args`, if it ran and succeeded within
/// [`PROBE_TIMEOUT`]. Blocks.
fn probe_output(program: &Path, args: &[&str]) -> Option<String> {
    let mut child = std::process::Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut stdout, &mut text);
        text
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() < PROBE_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let text = reader.join().ok()?;
    status
        .filter(std::process::ExitStatus::success)
        .map(|_| text)
}

/// Probes `program`: `server --version`, `nbconvert --version` and
/// `kernelspec list --json`, at the same time. Runs no code. Blocks.
fn probe(program: &Path) -> Found {
    let (server, nbconvert, kernels) = std::thread::scope(|scope| {
        let server = scope.spawn(|| probe_output(program, &["server", "--version"]));
        let nbconvert = scope.spawn(|| probe_output(program, &["nbconvert", "--version"]));
        let kernels = scope.spawn(|| probe_output(program, &["kernelspec", "list", "--json"]));
        (
            server.join().ok().flatten(),
            nbconvert.join().ok().flatten(),
            kernels.join().ok().flatten(),
        )
    });
    let version_2 = server.is_some_and(|v| v.trim().split('.').next() == Some("2"));
    if !version_2 || nbconvert.is_none() {
        return Found::No;
    }
    let mut kernels: Vec<String> = kernels
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| v.get("kernelspecs").and_then(Value::as_object).cloned())
        .map_or_default(|specs| specs.keys().cloned().collect());
    kernels.sort();
    Found::Yes { kernels }
}

// The handle.

/// The Jupyter Server of one dev server, if one runs, and its sessions.
#[derive(Debug, Default)]
pub(crate) struct Jupyter {
    /// The last program found, its kernels and when it was probed, kept for
    /// [`PROBE_TTL`] while the setting names it. A program not found is not
    /// kept. Held while probing, so one probe runs at a time.
    probed: Mutex<Option<(PathBuf, Vec<String>, Instant)>>,
    /// The running server. Held while one starts, so runs wait for it.
    server: tokio::sync::Mutex<Option<Arc<Server>>>,
    /// The program of the running server, readable without waiting for
    /// `server`.
    serving: Mutex<Option<PathBuf>>,
    /// The sessions of the running server, by [`Target::session_key`].
    /// Held only briefly.
    sessions: tokio::sync::Mutex<HashMap<String, Arc<Session>>>,
    /// A lock per [`Target::session_key`], held while that notebook's
    /// session is made, so a notebook gets one kernel and other notebooks
    /// do not wait.
    making: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// The notebooks whose kernel was stopped or lost (idle, dead, the
    /// server gone): the next run's first status says it was restarted.
    replaced: Mutex<HashSet<String>>,
    /// When the server last had no sessions, for stopping an idle server.
    empty_since: Mutex<Option<Instant>>,
}

/// Where and how to run code: what the admin's checks found.
#[derive(Debug, Clone)]
pub(crate) struct Target {
    /// The Jupyter program.
    pub program: PathBuf,
    /// The site's `content` directory, the server's root.
    pub content: PathBuf,
    /// The record and language the kernel belongs to, as `<lang>:<path>`.
    pub session_key: String,
    /// The notebook file relative to `content`, with `/` between parts.
    pub path: String,
    /// The kernel's name.
    pub kernel: String,
}

/// What a run tells the page, in order. `admin/execute.rs` turns these
/// into server-sent events.
#[derive(Debug, Clone)]
pub(crate) enum RunEvent {
    /// The output at `index` of the cell's outputs (from 0) is now `raw`,
    /// an nbformat output object: a new one, or one that grew (stream text
    /// of the same name is merged into the output before it, as nbformat
    /// stores it) or was updated (`update_display_data`).
    Output { index: usize, raw: Value },
    /// `text` was added to the end of the stream output at `index`, which
    /// was sent before, and all of whose text is plain (no carriage
    /// return, no control sequence), so it shows as the stored output will.
    Append { index: usize, text: String },
    /// The outputs so far are cleared (`clear_output`); the next output is
    /// index 0.
    Clear,
    /// The cell's state: `{"state":"running"}` first (with
    /// `"restarted":true` when the kernel is new since the notebook's last
    /// run), then `ok`, `error` or `interrupted` with its
    /// `execution_count`.
    Status(Value),
    /// The run could not go on, and ends: `reason` is a code, `message` is
    /// for a person.
    Problem {
        reason: &'static str,
        message: String,
    },
}

impl Jupyter {
    /// What probing `program` found: what was found last, if that was
    /// `program`, found, less than [`PROBE_TTL`] ago; or else a new probe.
    /// Blocks.
    pub fn probe(&self, program: &Path) -> Found {
        let mut probed = self.probed.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((known, kernels, at)) = probed.as_ref()
            && known == program
            && at.elapsed() < PROBE_TTL
        {
            return Found::Yes {
                kernels: kernels.clone(),
            };
        }
        let found = probe(program);
        *probed = match &found {
            Found::Yes { kernels } => {
                Some((program.to_path_buf(), kernels.clone(), Instant::now()))
            }
            Found::No => None,
        };
        found
    }

    /// The program of the running server, if one runs.
    pub fn serving(&self) -> Option<PathBuf> {
        self.serving
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_serving(&self, program: Option<&Path>) {
        *self.serving.lock().unwrap_or_else(PoisonError::into_inner) =
            program.map(Path::to_path_buf);
    }

    /// Stops the running server and its kernels unless it runs `wanted`:
    /// `None` when the site no longer lets cells run. Answers whether one
    /// was stopped. Starts nothing.
    pub async fn retire(&self, wanted: Option<&Path>) -> bool {
        let server = {
            let mut current = self.server.lock().await;
            match current.as_ref() {
                Some(server) if Some(server.program.as_path()) != wanted => current.take(),
                _ => None,
            }
        };
        let Some(server) = server else {
            return false;
        };
        self.set_serving(None);
        self.shut(&server).await;
        true
    }

    /// Whether [`Jupyter::retire`] with `wanted` would stop something: a
    /// quick look, without waiting.
    pub fn unwanted(&self, wanted: Option<&Path>) -> bool {
        self.serving()
            .is_some_and(|program| Some(program.as_path()) != wanted)
    }

    /// Runs `code` in the kernel of `target`, starting the server and the
    /// kernel as needed, and sends what happens to `events` until the cell
    /// is done. Events that cannot be sent (the page went away) are
    /// dropped; the run goes on.
    pub async fn run(
        self: Arc<Self>,
        target: Target,
        code: String,
        events: mpsc::Sender<RunEvent>,
    ) {
        let send = |event: RunEvent| {
            let events = events.clone();
            async move {
                let _ = events.send(event).await;
            }
        };
        let server = match self.started(&target).await {
            Ok(server) => server,
            Err(problem) => return send(problem).await,
        };
        // A session can be closed (idle, its kernel lost) while this run
        // waits for the one before it: then a new one is made.
        for _ in 0..3 {
            let session = match self.session(&server, &target).await {
                Ok(session) => session,
                Err(problem) => return send(problem).await,
            };
            let lock = session.run.lock().await;
            if session.closed.load(Ordering::SeqCst) {
                continue;
            }
            session.begin();
            session.touch();
            let outcome = session.execute(&code, &events).await;
            session.touch();
            session.end();
            drop(lock);
            match outcome {
                Outcome::Done => {}
                Outcome::TooLarge => {
                    send(RunEvent::Problem {
                        reason: "output_too_large",
                        message: format!(
                            "An output of the cell is larger than {}, more than the admin can \
                             show, so the cell was interrupted. The kernel keeps what the cells \
                             defined.",
                            size(message_limit())
                        ),
                    })
                    .await;
                }
                Outcome::KernelLost(problem) => {
                    self.drop_session(&session).await;
                    send(problem).await;
                }
                Outcome::ServerLost => {
                    let tail = server.tail();
                    self.forget(&server).await;
                    send(RunEvent::Problem {
                        reason: "jupyter_exited",
                        message: format!("Jupyter stopped while the cell ran.{tail}"),
                    })
                    .await;
                }
            }
            return;
        }
        send(RunEvent::Problem {
            reason: "kernel_failed",
            message: "The notebook's kernel kept stopping before the cell could run.".to_owned(),
        })
        .await;
    }

    /// Interrupts the cell running in the kernel of `session_key`, if one
    /// runs. Starts nothing.
    pub async fn interrupt(&self, session_key: &str) {
        let Some(session) = self.sessions.lock().await.get(session_key).cloned() else {
            return;
        };
        {
            let mut state = session.state.lock().unwrap_or_else(PoisonError::into_inner);
            if !state.running {
                // Nothing runs.
                return;
            }
            // If the cell's request has not gone out yet, the run sends
            // this again once it has.
            state.interrupted = true;
        }
        session.send_interrupt().await;
    }

    /// Restarts the kernel of `session_key`, if it has one, ending the
    /// events of a cell running in it. Starts nothing.
    pub async fn restart(&self, session_key: &str) {
        let Some(session) = self.sessions.lock().await.get(session_key).cloned() else {
            return;
        };
        session.restarted.store(true, Ordering::SeqCst);
        session.cancel.send_modify(|n| *n += 1);
        let path = format!("/api/kernels/{}/restart", session.kernel);
        let restarted = session.server.call(Method::POST, &path, None).await;
        if !restarted.is_ok_and(|(status, _)| status.is_success()) {
            // The kernel is gone: the next run makes another.
            self.drop_session(&session).await;
        }
    }

    /// Stops the server and its kernels, if one runs. For the dev server's
    /// shutdown.
    pub async fn stop(&self) {
        let server = self.server.lock().await.take();
        self.set_serving(None);
        if let Some(server) = server {
            self.shut(&server).await;
        }
        self.sessions.lock().await.clear();
    }

    /// Stops `server`, no longer the running one: its sessions are closed
    /// (ending their runs) and deleted through its API, which stops their
    /// kernels, before the server itself is stopped.
    async fn shut(&self, server: &Arc<Server>) {
        let sessions = self.forget_sessions(server).await;
        if server.running() {
            let deletes = sessions.iter().map(|session| {
                let path = format!("/api/sessions/{}", session.id);
                async move {
                    let _ = tokio::time::timeout(
                        Duration::from_secs(3),
                        server.call(Method::DELETE, &path, None),
                    )
                    .await;
                }
            });
            futures_util::future::join_all(deletes).await;
        }
        server.stop().await;
    }

    /// The running server, started if none runs (or the last one exited).
    async fn started(self: &Arc<Self>, target: &Target) -> Result<Arc<Server>, RunEvent> {
        let mut current = self.server.lock().await;
        if let Some(server) = current.as_ref() {
            if server.running() && server.program == target.program {
                return Ok(server.clone());
            }
            // It exited, or the setting names another program now.
            let gone = server.clone();
            *current = None;
            self.set_serving(None);
            self.shut(&gone).await;
        }
        let server = Arc::new(Server::start(&target.program, &target.content).await?);
        *current = Some(server.clone());
        self.set_serving(Some(&server.program));
        *self
            .empty_since
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        tokio::spawn(reap(Arc::downgrade(self), server.clone()));
        Ok(server)
    }

    /// The session of `target` on `server`, made if it has none.
    async fn session(
        &self,
        server: &Arc<Server>,
        target: &Target,
    ) -> Result<Arc<Session>, RunEvent> {
        let making = self
            .making
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(target.session_key.clone())
            .or_default()
            .clone();
        let _making = making.lock().await;
        let other_kernel = {
            let mut sessions = self.sessions.lock().await;
            match sessions.get(&target.session_key) {
                Some(session)
                    if !session.closed.load(Ordering::SeqCst)
                        && Arc::ptr_eq(&session.server, server) =>
                {
                    if session.kernel_name == target.kernel {
                        return Ok(session.clone());
                    }
                    // The notebook names another kernel now: this one goes.
                    // A run in it ends, as with a restart.
                    session.closed.store(true, Ordering::SeqCst);
                    session.cancel.send_modify(|n| *n += 1);
                    sessions.remove(&target.session_key)
                }
                _ => None,
            }
        };
        if let Some(session) = other_kernel {
            let path = format!("/api/sessions/{}", session.id);
            let _ = server.call(Method::DELETE, &path, None).await;
        }
        let (id, kernel) = create_session(server, target).await?;
        let restarted = self
            .replaced
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&target.session_key);
        let session = Arc::new(Session {
            key: target.session_key.clone(),
            id,
            kernel,
            kernel_name: target.kernel.clone(),
            server: server.clone(),
            run: tokio::sync::Mutex::new(()),
            state: Mutex::new(RunState::default()),
            last_used: Mutex::new(Instant::now()),
            closed: AtomicBool::new(false),
            restarted: AtomicBool::new(restarted),
            cancel: watch::channel(0).0,
        });
        self.sessions
            .lock()
            .await
            .insert(target.session_key.clone(), session.clone());
        *self
            .empty_since
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        Ok(session)
    }

    /// Closes `session` and deletes it in Jupyter, which stops its kernel.
    /// The notebook's next run makes a new one and says so.
    async fn drop_session(&self, session: &Arc<Session>) {
        session.closed.store(true, Ordering::SeqCst);
        {
            let mut sessions = self.sessions.lock().await;
            if sessions
                .get(&session.key)
                .is_some_and(|known| Arc::ptr_eq(known, session))
            {
                sessions.remove(&session.key);
                if sessions.is_empty() {
                    *self
                        .empty_since
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
                }
            }
        }
        self.replaced
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(session.key.clone());
        let path = format!("/api/sessions/{}", session.id);
        let _ = session.server.call(Method::DELETE, &path, None).await;
    }

    /// Forgets `server`, which stopped: its sessions are gone, and it is
    /// no longer the running server.
    async fn forget(&self, server: &Arc<Server>) {
        {
            let mut current = self.server.lock().await;
            if current.as_ref().is_some_and(|s| Arc::ptr_eq(s, server)) {
                *current = None;
                self.set_serving(None);
            }
        }
        self.forget_sessions(server).await;
        server.stop().await;
    }

    /// Closes every session of `server`, ending their runs and marking
    /// their notebooks as restarted for their next run. Answers them.
    async fn forget_sessions(&self, server: &Arc<Server>) -> Vec<Arc<Session>> {
        let mut sessions = self.sessions.lock().await;
        let mut replaced = self.replaced.lock().unwrap_or_else(PoisonError::into_inner);
        let mut gone = Vec::new();
        sessions.retain(|key, session| {
            if Arc::ptr_eq(&session.server, server) {
                session.closed.store(true, Ordering::SeqCst);
                session.cancel.send_modify(|n| *n += 1);
                replaced.insert(key.clone());
                gone.push(session.clone());
                false
            } else {
                true
            }
        });
        gone
    }

    /// One round of the reaper for `server`: deletes the sessions idle for
    /// longer than [`kernel_idle`], and stops the server when it has had
    /// none for longer than [`server_idle`]. Returns whether `server` is
    /// still the one running, so the reaper goes on.
    async fn reap_once(&self, server: &Arc<Server>) -> bool {
        {
            let current = self.server.lock().await;
            if !current.as_ref().is_some_and(|s| Arc::ptr_eq(s, server)) {
                return false;
            }
        }
        if !server.running() {
            self.forget(server).await;
            return false;
        }
        let idle = kernel_idle();
        let sessions: Vec<Arc<Session>> = self.sessions.lock().await.values().cloned().collect();
        for session in sessions {
            // A session with a run going on or waiting is not idle.
            let Ok(_running) = session.run.try_lock() else {
                continue;
            };
            if session.idle_for() >= idle {
                self.drop_session(&session).await;
            }
        }
        let empty_since = *self
            .empty_since
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if empty_since.is_some_and(|since| since.elapsed() >= server_idle()) {
            let mut current = self.server.lock().await;
            // A run may have made a session meanwhile.
            if self.sessions.lock().await.is_empty()
                && current.as_ref().is_some_and(|s| Arc::ptr_eq(s, server))
            {
                *current = None;
                self.set_serving(None);
                drop(current);
                server.stop().await;
                return false;
            }
        }
        true
    }
}

/// Asks `server` for a new session for `target`, which starts its kernel:
/// its session id and kernel id.
async fn create_session(server: &Server, target: &Target) -> Result<(String, String), RunEvent> {
    let name = target.path.rsplit('/').next().unwrap_or_default();
    let body = json!({
        "path": target.path,
        "name": name,
        "type": "notebook",
        "kernel": {"name": target.kernel},
    });
    let answer = server.call(Method::POST, "/api/sessions", Some(body)).await;
    let model = match answer {
        Ok((status, model)) if status.is_success() => model,
        Ok((_, error)) => {
            let said = error
                .get("message")
                .and_then(Value::as_str)
                .map_or_default(|m| format!(" Jupyter said: {}", server.scrub(m)));
            return Err(RunEvent::Problem {
                reason: "kernel_failed",
                message: format!(
                    "The kernel \"{}\" could not be started.{said}",
                    target.kernel
                ),
            });
        }
        Err(()) => {
            return Err(RunEvent::Problem {
                reason: "kernel_failed",
                message: format!(
                    "The kernel \"{}\" could not be started: Jupyter did not answer.{}",
                    target.kernel,
                    server.tail()
                ),
            });
        }
    };
    let (Some(id), Some(kernel)) = (
        model.get("id").and_then(Value::as_str),
        model.pointer("/kernel/id").and_then(Value::as_str),
    ) else {
        return Err(RunEvent::Problem {
            reason: "kernel_failed",
            message: "Jupyter answered the new session with something unexpected.".to_owned(),
        });
    };
    Ok((id.to_owned(), kernel.to_owned()))
}

/// Reaps idle kernels of `server` until it stops or the handle is gone.
async fn reap(jupyter: Weak<Jupyter>, server: Arc<Server>) {
    let tick = (kernel_idle().min(server_idle()) / 4)
        .clamp(Duration::from_millis(250), Duration::from_secs(60));
    loop {
        tokio::time::sleep(tick).await;
        let Some(jupyter) = jupyter.upgrade() else {
            return;
        };
        if !jupyter.reap_once(&server).await {
            return;
        }
    }
}

// The server.

/// A running Jupyter Server child.
#[derive(Debug)]
struct Server {
    /// The program it was started from.
    program: PathBuf,
    port: u16,
    token: String,
    /// Killed when dropped.
    child: Mutex<tokio::process::Child>,
    /// The child's process id, which is its process group's on Unix.
    #[cfg_attr(not(unix), allow(dead_code))]
    pid: Option<u32>,
    /// Its standard input: when this closes, the child stops (see the
    /// module documentation).
    stdin: Mutex<Option<tokio::process::ChildStdin>>,
    /// The last lines of its standard error.
    stderr: Arc<Mutex<VecDeque<String>>>,
    /// Its standard error closed: everything it wrote is in `stderr`.
    stderr_closed: Arc<AtomicBool>,
    /// The private directory of its config and runtime files.
    dir: PathBuf,
}

/// The options of `jupyter server`, all in one place. Each is a Jupyter
/// Server 2.x option (`jupyter server --help-all`).
fn server_args(port: u16, content: &Path, config: &Path) -> Vec<String> {
    // Backstops for an orphan only: far longer than the reaper's times.
    let no_activity = server_idle().as_secs() + 600;
    let cull = kernel_idle().as_secs() + 3600;
    vec![
        "server".to_owned(),
        "--no-browser".to_owned(),
        "--ServerApp.ip=127.0.0.1".to_owned(),
        format!("--ServerApp.port={port}"),
        "--ServerApp.port_retries=0".to_owned(),
        format!("--ServerApp.root_dir={}", content.display()),
        "--ServerApp.allow_origin=".to_owned(),
        "--ServerApp.allow_remote_access=False".to_owned(),
        "--ServerApp.disable_check_xsrf=False".to_owned(),
        "--ServerApp.terminals_enabled=False".to_owned(),
        // Jupyter refuses to start as root unless told to. Whoever runs the
        // dev server as root (a container, usually) and turned running on has
        // already made that choice; for any other user the option does nothing.
        "--ServerApp.allow_root=True".to_owned(),
        format!("--ServerApp.shutdown_no_activity_timeout={no_activity}"),
        format!("--MappingKernelManager.cull_idle_timeout={cull}"),
        "--MappingKernelManager.cull_interval=300".to_owned(),
        format!("--config={}", config.display()),
    ]
}

/// The config file the server is started with: Python that Jupyter runs
/// as it starts, which sets its token, stops the server when its standard
/// input closes (the dev server is gone) and removes `dir` when the server
/// exits.
fn server_config(dir: &Path, token: &str) -> String {
    let dir = Value::String(dir.to_string_lossy().into_owned());
    let token = Value::String(token.to_owned());
    format!(
        "# Written by motabhai for the Jupyter Server it starts: its token, stop\n\
         # when motabhai is gone (standard input closes) and remove this\n\
         # directory on exit.\n\
         c = get_config()  # noqa: F821\n\
         c.IdentityProvider.token = {token}\n\
         import atexit, os, shutil, signal, sys, threading\n\
         def _motabhai_watch():\n\
         \x20   try:\n\
         \x20       while sys.stdin.buffer.read(1024):\n\
         \x20           pass\n\
         \x20   except Exception:\n\
         \x20       pass\n\
         \x20   os.kill(os.getpid(), signal.SIGTERM)\n\
         threading.Thread(target=_motabhai_watch, name='motabhai-watch', daemon=True).start()\n\
         atexit.register(shutil.rmtree, {dir}, True)\n"
    )
}

/// `n` random bytes in hex.
pub(crate) fn random_hex(n: usize) -> Result<String, getrandom::Error> {
    let mut bytes = vec![0_u8; n];
    getrandom::fill(&mut bytes)?;
    Ok(bytes.iter().fold(String::new(), |mut out, b| {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
        out
    }))
}

/// A new private directory for one server's files.
fn private_dir() -> std::io::Result<PathBuf> {
    let name = random_hex(8).map_err(std::io::Error::other)?;
    let dir = std::env::temp_dir().join(format!("motabhai-jupyter-{name}"));
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&dir)?;
    Ok(dir)
}

/// Writes `text` to the new file `path`, which only the user can read.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}

/// A start failure, as the run reports it.
fn start_problem(message: String) -> RunEvent {
    RunEvent::Problem {
        reason: "jupyter_failed",
        message,
    }
}

impl Server {
    /// Starts `program` as a Jupyter Server serving `content`, and waits
    /// until it answers.
    async fn start(program: &Path, content: &Path) -> Result<Self, RunEvent> {
        let token = random_hex(32).map_err(|e| {
            start_problem(format!(
                "Jupyter could not start: no randomness for its token ({e})."
            ))
        })?;
        let port = std::net::TcpListener::bind(("127.0.0.1", 0))
            .and_then(|listener| listener.local_addr())
            .map(|address| address.port())
            .map_err(|e| start_problem(format!("Jupyter could not start: no free port ({e}).")))?;
        let dir = private_dir().map_err(|e| {
            start_problem(format!(
                "Jupyter could not start: no private directory ({e})."
            ))
        })?;
        let config = dir.join("motabhai_config.py");
        if let Err(e) = write_private(&config, &server_config(&dir, &token)) {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(start_problem(format!("Jupyter could not start: {e}.")));
        }
        let mut command = tokio::process::Command::new(program);
        command
            .args(server_args(port, content, &config))
            .current_dir(content)
            .env("JUPYTER_RUNTIME_DIR", dir.join("runtime"))
            .env_remove("JUPYTER_TOKEN")
            .env_remove("JUPYTER_TOKEN_FILE")
            .env_remove("JUPYTER_PORT")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(unix)]
        command.process_group(0);
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(start_problem(format!("Jupyter could not start: {e}.")));
            }
        };
        let stderr = Arc::new(Mutex::new(VecDeque::new()));
        let stderr_closed = Arc::new(AtomicBool::new(false));
        if let Some(pipe) = child.stderr.take() {
            let kept = stderr.clone();
            let closed = stderr_closed.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(pipe).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                    if kept.len() == STDERR_LINES {
                        kept.pop_front();
                    }
                    kept.push_back(line);
                }
                closed.store(true, Ordering::SeqCst);
            });
        }
        let server = Self {
            program: program.to_path_buf(),
            port,
            token,
            pid: child.id(),
            stdin: Mutex::new(child.stdin.take()),
            child: Mutex::new(child),
            stderr,
            stderr_closed,
            dir,
        };
        match server.wait_ready().await {
            Ok(()) => Ok(server),
            Err(message) => {
                server.stop().await;
                Err(start_problem(message))
            }
        }
    }

    /// Waits for the server to answer `GET /api/status` and checks it is
    /// version 2, or says why it is not usable.
    async fn wait_ready(&self) -> Result<(), String> {
        let timeout = start_timeout();
        let started = Instant::now();
        loop {
            if !self.running() {
                // Let the last of its standard error arrive.
                let exited = Instant::now();
                while !self.stderr_closed.load(Ordering::SeqCst)
                    && exited.elapsed() < Duration::from_secs(1)
                {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                return Err(format!("Jupyter could not start.{}", self.tail()));
            }
            if let Ok((status, _)) = self.call(Method::GET, "/api/status", None).await
                && status.is_success()
            {
                break;
            }
            if started.elapsed() >= timeout {
                return Err(format!(
                    "Jupyter could not start: it did not answer within {} seconds.{}",
                    timeout.as_secs(),
                    self.tail()
                ));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let version = self
            .call(Method::GET, "/api", None)
            .await
            .ok()
            .and_then(|(_, v)| v.get("version").and_then(Value::as_str).map(str::to_owned))
            .unwrap_or_default();
        if version.split('.').next() == Some("2") {
            Ok(())
        } else {
            Err(format!(
                "Jupyter could not start: it needs Jupyter Server 2, and this is {}.",
                if version.is_empty() {
                    "unknown"
                } else {
                    &version
                }
            ))
        }
    }

    /// Whether the child has not exited.
    fn running(&self) -> bool {
        matches!(
            self.child
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .try_wait(),
            Ok(None)
        )
    }

    /// `text` without the token, the port or the private directory.
    fn scrub(&self, text: &str) -> String {
        let mut text = text.replace(&self.token, "[token]");
        let dirs = [self.dir.canonicalize().ok(), Some(self.dir.clone())];
        for dir in dirs.into_iter().flatten() {
            let dir = dir.to_string_lossy();
            if !dir.is_empty() {
                text = text.replace(dir.as_ref(), "[private directory]");
            }
        }
        let port = self.port.to_string();
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(at) = rest.find(&port) {
            let before = rest[..at].chars().next_back();
            let after = rest[at + port.len()..].chars().next();
            out.push_str(&rest[..at]);
            if before.is_some_and(|c| c.is_ascii_digit())
                || after.is_some_and(|c| c.is_ascii_digit())
            {
                out.push_str(&port);
            } else {
                out.push_str("[port]");
            }
            rest = &rest[at + port.len()..];
        }
        out.push_str(rest);
        out
    }

    /// The last lines of the server's standard error, scrubbed, as a
    /// sentence to append to a report; empty if it wrote nothing.
    fn tail(&self) -> String {
        let lines = self.stderr.lock().unwrap_or_else(PoisonError::into_inner);
        let text: Vec<&str> = lines.iter().map(String::as_str).collect();
        let text = text.join("\n");
        if text.trim().is_empty() {
            String::new()
        } else {
            format!(" Its last output:\n{}", self.scrub(text.trim_end()))
        }
    }

    /// Calls Jupyter's REST API: `method path` with `body` as JSON. Answers
    /// the status and the JSON answered (`null` when it is not JSON), or
    /// `Err` when Jupyter did not answer. The error says nothing, so it can
    /// carry no address.
    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<(StatusCode, Value), ()> {
        let call = async {
            let stream = tokio::net::TcpStream::connect(("127.0.0.1", self.port))
                .await
                .map_err(drop)?;
            let (mut sender, connection) =
                hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(stream))
                    .await
                    .map_err(drop)?;
            tokio::spawn(async move {
                let _ = connection.await;
            });
            let request = Request::builder()
                .method(method)
                .uri(path)
                .header(header::HOST, format!("127.0.0.1:{}", self.port))
                .header(header::AUTHORIZATION, format!("token {}", self.token))
                .header(header::CONTENT_TYPE, "application/json")
                .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
                .map_err(drop)?;
            let response = sender.send_request(request).await.map_err(drop)?;
            let status = response.status();
            let bytes = axum::body::to_bytes(Body::new(response.into_body()), 16 * 1024 * 1024)
                .await
                .map_err(drop)?;
            Ok((
                status,
                serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            ))
        };
        tokio::time::timeout(CALL_TIMEOUT, call)
            .await
            .map_err(drop)?
    }

    /// Stops the server: asks it to shut down, then signals it, then kills
    /// its process group. Removes its private directory.
    async fn stop(&self) {
        if self.running() {
            let asked = tokio::time::timeout(
                Duration::from_secs(2),
                self.call(Method::POST, "/api/shutdown", None),
            )
            .await;
            if !matches!(asked, Ok(Ok((status, _))) if status.is_success()) {
                self.signal_group(false);
            }
            let started = Instant::now();
            while self.running() && started.elapsed() < STOP_GRACE {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            if self.running() {
                self.signal_group(true);
                let _ = self
                    .child
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .start_kill();
                let started = Instant::now();
                while self.running() && started.elapsed() < Duration::from_secs(2) {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
        }
        self.stdin
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let _ = std::fs::remove_dir_all(&self.dir);
    }

    /// Sends the child's process group SIGTERM, or SIGKILL when `kill`.
    /// Through `sh`'s `kill`, as this crate has no unsafe code to call
    /// `killpg` with.
    #[cfg(unix)]
    fn signal_group(&self, kill: bool) {
        let Some(pid) = self.pid else {
            return;
        };
        let signal = if kill { "KILL" } else { "TERM" };
        let _ = std::process::Command::new("/bin/sh")
            .args([
                "-c",
                "kill -s \"$1\" -- \"-$2\"",
                "sh",
                signal,
                &pid.to_string(),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    /// Windows has no process groups to signal: the child is killed.
    #[cfg(not(unix))]
    fn signal_group(&self, kill: bool) {
        if kill {
            let _ = self
                .child
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .start_kill();
        }
    }
}

// Sessions and running.

/// One notebook's Jupyter session and kernel.
#[derive(Debug)]
struct Session {
    /// [`Target::session_key`].
    key: String,
    /// Jupyter's session id.
    id: String,
    /// Jupyter's kernel id.
    kernel: String,
    /// The kernel's name, as the notebook named it.
    kernel_name: String,
    server: Arc<Server>,
    /// Held while a cell runs, so cells run one at a time.
    run: tokio::sync::Mutex<()>,
    /// Whether a cell runs, and whether Interrupt was asked for during it.
    state: Mutex<RunState>,
    /// When a run last started or ended.
    last_used: Mutex<Instant>,
    /// Deleted or lost: runs waiting for it make a new session.
    closed: AtomicBool,
    /// The next run's first status says the kernel was restarted.
    restarted: AtomicBool,
    /// Counts restarts and losses, which end a running cell's events.
    cancel: watch::Sender<u64>,
}

/// Whether a session's cell runs: set when its run takes the run lock,
/// before its request goes out, so an Interrupt from then on is not lost.
#[derive(Debug, Default)]
struct RunState {
    running: bool,
    /// Interrupt was asked for during the current run.
    interrupted: bool,
}

/// How a run ended, for [`Jupyter::run`] to act on.
enum Outcome {
    /// The cell finished, was interrupted, or a restart ended it.
    Done,
    /// A message was larger than [`message_limit`]: the cell was
    /// interrupted, the kernel is fine.
    TooLarge,
    /// The kernel died or its channel broke: this problem was not sent yet.
    KernelLost(RunEvent),
    /// The server exited.
    ServerLost,
}

impl Session {
    fn touch(&self) {
        *self
            .last_used
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Instant::now();
    }

    fn idle_for(&self) -> Duration {
        self.last_used
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .elapsed()
    }

    /// A run took the run lock.
    fn begin(&self) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = RunState {
            running: true,
            interrupted: false,
        };
    }

    /// The run is over.
    fn end(&self) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = RunState::default();
    }

    /// Whether Interrupt was asked for during the current run.
    fn interrupt_asked(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .interrupted
    }

    /// Asks Jupyter to interrupt the kernel.
    async fn send_interrupt(&self) {
        let path = format!("/api/kernels/{}/interrupt", self.kernel);
        let _ = self.server.call(Method::POST, &path, None).await;
    }

    /// Runs `code` in the kernel, sending its events. The caller holds the
    /// run lock.
    async fn execute(&self, code: &str, events: &mpsc::Sender<RunEvent>) -> Outcome {
        let send = |event: RunEvent| async move {
            let _ = events.send(event).await;
        };
        let send_all = |list: Vec<RunEvent>| async move {
            for event in list {
                let _ = events.send(event).await;
            }
        };
        let mut cancel = self.cancel.subscribe();
        cancel.borrow_and_update();
        let channel_id = random_hex(16).unwrap_or_default();
        let Some(mut ws) = self.connect(&channel_id).await else {
            return self.lost();
        };
        let msg_id = random_hex(16).unwrap_or_default();
        let mut status = json!({"state": "running"});
        if self.restarted.swap(false, Ordering::SeqCst) {
            status["restarted"] = Value::Bool(true);
        }
        send(RunEvent::Status(status)).await;
        let request = execute_request(code, &msg_id, &channel_id);
        if ws.send(Message::text(request.to_string())).await.is_err() {
            return self.lost();
        }
        // An Interrupt that came before the request went out reached a
        // kernel with nothing to interrupt: it is sent again now.
        if self.interrupt_asked() {
            self.send_interrupt().await;
        }
        let mut outputs = Outputs::default();
        let mut flush_at: Option<tokio::time::Instant> = None;
        let mut idle = false;
        let mut reply: Option<Value> = None;
        loop {
            let message = tokio::select! {
                biased;
                _ = cancel.changed() => {
                    let _ = ws.close(None).await;
                    send_all(outputs.finish()).await;
                    let status = json!({"state": "interrupted", "reason": "restarted"});
                    send(RunEvent::Status(status)).await;
                    return Outcome::Done;
                }
                () = tokio::time::sleep_until(flush_at.unwrap_or_else(tokio::time::Instant::now)),
                    if flush_at.is_some() => {
                    flush_at = None;
                    send_all(outputs.flush()).await;
                    continue;
                }
                message = ws.next() => message,
            };
            let message = match message {
                Some(Ok(Message::Text(text))) => text,
                Some(Err(tokio_tungstenite::tungstenite::Error::Capacity(_))) => {
                    // The channel cannot go on, but the kernel is fine: the
                    // cell, whose output cannot be shown, is stopped.
                    self.send_interrupt().await;
                    send_all(outputs.finish()).await;
                    return Outcome::TooLarge;
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => {
                    // A restart closes the channel too: it ends the run above.
                    if cancel.has_changed().unwrap_or(false) {
                        continue;
                    }
                    send_all(outputs.finish()).await;
                    return self.lost();
                }
                Some(Ok(_)) => continue,
            };
            let Some(message) = Received::parse(message.as_str(), &msg_id) else {
                continue;
            };
            match (message.channel.as_str(), message.kind.as_str()) {
                ("iopub", "status") => {
                    let state = message.content["execution_state"].as_str();
                    // A restart asked for ends the run through `cancel`.
                    if matches!(state, Some("dead" | "restarting" | "autorestarting"))
                        && !cancel.has_changed().unwrap_or(false)
                    {
                        let _ = ws.close(None).await;
                        send_all(outputs.finish()).await;
                        return Outcome::KernelLost(died("The kernel stopped while the cell ran."));
                    }
                    idle |= message.ours && state == Some("idle");
                }
                ("iopub", kind) if message.ours => {
                    send_all(outputs.take(kind, &message.content)).await;
                    if outputs.dirty() && flush_at.is_none() {
                        flush_at = Some(tokio::time::Instant::now() + FLUSH_EVERY);
                    }
                }
                ("shell", "execute_reply") if message.ours => reply = Some(message.content),
                _ => {}
            }
            if idle && let Some(reply) = &reply {
                let _ = ws.close(None).await;
                send_all(outputs.finish()).await;
                send(RunEvent::Status(final_status(reply))).await;
                return Outcome::Done;
            }
        }
    }

    /// The kernel's channels, connected, reading messages of at most
    /// [`message_limit`] bytes.
    async fn connect(
        &self,
        channel_id: &str,
    ) -> Option<tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>> {
        let port = self.server.port;
        let url = format!(
            "ws://127.0.0.1:{port}/api/kernels/{}/channels?session_id={channel_id}",
            self.kernel
        );
        let mut request = url.into_client_request().ok()?;
        request.headers_mut().insert(
            header::AUTHORIZATION,
            format!("token {}", self.server.token).parse().ok()?,
        );
        let limit = message_limit();
        let config = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
            .max_message_size(Some(limit))
            .max_frame_size(Some(limit));
        let connect = async {
            let stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .ok()?;
            tokio_tungstenite::client_async_with_config(request, stream, Some(config))
                .await
                .ok()
                .map(|(ws, _)| ws)
        };
        tokio::time::timeout(CALL_TIMEOUT, connect)
            .await
            .ok()
            .flatten()
    }

    /// The channel broke or could not be opened: the server exited, or the
    /// kernel is gone.
    fn lost(&self) -> Outcome {
        if self.server.running() {
            Outcome::KernelLost(died("The connection to the kernel was lost."))
        } else {
            Outcome::ServerLost
        }
    }
}

/// The last status of a run the kernel answered with `reply`: interrupted
/// only when the kernel says so (a `KeyboardInterrupt`, or `abort`), so a
/// cell that finished as Interrupt was asked for is reported as it ended.
fn final_status(reply: &Value) -> Value {
    let state = match reply["status"].as_str() {
        Some("ok") => "ok",
        Some("abort" | "aborted") => "interrupted",
        _ if reply["ename"] == "KeyboardInterrupt" => "interrupted",
        _ => "error",
    };
    let mut status = json!({"state": state});
    if reply["execution_count"].is_u64() {
        status["execution_count"] = reply["execution_count"].clone();
    }
    status
}

/// The problem of a kernel that is gone, saying `what` happened.
fn died(what: &str) -> RunEvent {
    RunEvent::Problem {
        reason: "kernel_died",
        message: format!("{what} The next run starts a new kernel."),
    }
}

/// An `execute_request` of `code` with the id `msg_id`, on the channels
/// opened as the session `channel_id`. Input prompts are refused.
fn execute_request(code: &str, msg_id: &str, channel_id: &str) -> Value {
    json!({
        "header": {
            "msg_id": msg_id,
            "username": "motabhai",
            "session": channel_id,
            "date": motabhai_core::jiff::Timestamp::now().to_string(),
            "msg_type": "execute_request",
            "version": "5.3",
        },
        "parent_header": {},
        "metadata": {},
        "content": {
            "code": code,
            "silent": false,
            "store_history": true,
            "user_expressions": {},
            "allow_stdin": false,
            "stop_on_error": true,
        },
        "buffers": [],
        "channel": "shell",
    })
}

/// A message from the kernel's channels.
struct Received {
    /// `shell`, `iopub`, ...
    channel: String,
    /// Its `msg_type`.
    kind: String,
    /// It answers the run's request.
    ours: bool,
    content: Value,
}

impl Received {
    /// The JSON message `text`, `None` if it is not one. `msg_id` is the
    /// run's request.
    fn parse(text: &str, msg_id: &str) -> Option<Self> {
        let mut message: Value = serde_json::from_str(text).ok()?;
        let kind = message
            .get("msg_type")
            .or_else(|| message.pointer("/header/msg_type"))
            .and_then(Value::as_str)?
            .to_owned();
        Some(Self {
            channel: message["channel"].as_str().unwrap_or_default().to_owned(),
            ours: message
                .pointer("/parent_header/msg_id")
                .and_then(Value::as_str)
                == Some(msg_id),
            content: message["content"].take(),
            kind,
        })
    }
}

/// The outputs of the running cell, as nbformat keeps them, and what of
/// them the page was sent.
///
/// Stream text is merged into the last output when it is a stream of the
/// same name, as nbformat stores it, and is not sent at once: the run
/// sends what was collected at most every [`FLUSH_EVERY`] ([`Outputs::flush`]),
/// and before anything else it sends. Text added to a stream output the
/// page has goes as [`RunEvent::Append`] while all its text is plain, so
/// the page shows exactly what the stored output will; otherwise (a
/// carriage return, a control sequence) the whole output is sent again,
/// to be shown as the stored-output renderer shows it. A stream output
/// keeps at most [`STREAM_LIMIT`] bytes and the run [`RUN_STREAM_LIMIT`]
/// (counted again from nothing after a `clear_output`); the bytes dropped
/// are counted in a last line, `… output truncated (N more bytes)`, added
/// when the stream ends.
#[derive(Debug, Default)]
struct Outputs {
    list: Vec<Value>,
    /// The display id of each output, for `update_display_data`.
    display_ids: Vec<Option<String>>,
    /// A `clear_output` with `wait` is waiting for the next output.
    clear_pending: bool,
    /// The stream output being collected: the last output, while it is a
    /// stream.
    tail: Option<Tail>,
    /// The stream text kept, in bytes.
    kept: usize,
}

/// The stream output [`Outputs`] collects text into.
#[derive(Debug)]
struct Tail {
    index: usize,
    /// How many bytes of its text the page was sent; `None` before it was
    /// sent at all.
    sent: Option<usize>,
    /// All its text is plain: no carriage return or other control
    /// character but line breaks and tabs.
    plain: bool,
    /// Text that came after it was full, in bytes.
    dropped: u64,
    /// It has text the page was not sent.
    dirty: bool,
}

/// Whether `text` shows as it is: no control characters but `\n` and `\t`.
fn is_plain(text: &str) -> bool {
    text.chars()
        .all(|c| c == '\n' || c == '\t' || !c.is_control())
}

/// A text of nbformat `value`: a string, or a list of strings.
fn joined(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts.iter().filter_map(Value::as_str).collect(),
        _ => String::new(),
    }
}

impl Outputs {
    /// The events for an `iopub` message of the type `kind` answering the
    /// run, keeping the outputs as nbformat stores them.
    fn take(&mut self, kind: &str, content: &Value) -> Vec<RunEvent> {
        let mut events = Vec::new();
        let get = |key: &str| content.get(key).cloned().unwrap_or(Value::Null);
        let raw = match kind {
            "stream" => {
                if self.clear_pending {
                    self.clear_pending = false;
                    self.clear(&mut events);
                }
                let text = joined(&get("text"));
                self.stream(&get("name"), &text, &mut events);
                return events;
            }
            "display_data" => json!({
                "output_type": "display_data",
                "data": get("data"),
                "metadata": get("metadata"),
            }),
            "execute_result" => json!({
                "output_type": "execute_result",
                "execution_count": get("execution_count"),
                "data": get("data"),
                "metadata": get("metadata"),
            }),
            "error" => json!({
                "output_type": "error",
                "ename": get("ename"),
                "evalue": get("evalue"),
                "traceback": get("traceback"),
            }),
            "clear_output" => {
                if content.get("wait").and_then(Value::as_bool) == Some(true) {
                    self.clear_pending = true;
                } else {
                    self.clear(&mut events);
                }
                return events;
            }
            "update_display_data" => {
                self.flush_into(&mut events);
                let id = content
                    .pointer("/transient/display_id")
                    .and_then(Value::as_str);
                for (index, known) in self.display_ids.iter().enumerate() {
                    if id.is_some() && known.as_deref() == id {
                        let output = &mut self.list[index];
                        output["data"] = get("data");
                        output["metadata"] = get("metadata");
                        events.push(RunEvent::Output {
                            index,
                            raw: output.clone(),
                        });
                    }
                }
                return events;
            }
            _ => return events,
        };
        if self.clear_pending {
            self.clear_pending = false;
            self.clear(&mut events);
        }
        self.close_tail(&mut events);
        let display_id = content
            .pointer("/transient/display_id")
            .and_then(Value::as_str)
            .map(str::to_owned);
        self.list.push(raw.clone());
        self.display_ids.push(display_id);
        events.push(RunEvent::Output {
            index: self.list.len() - 1,
            raw,
        });
        events
    }

    /// Collects stream `text` of the stream `name`.
    fn stream(&mut self, name: &Value, text: &str, events: &mut Vec<RunEvent>) {
        let joins = self
            .tail
            .as_ref()
            .is_some_and(|tail| self.list[tail.index].get("name") == Some(name));
        if !joins {
            if self.kept >= RUN_STREAM_LIMIT
                && let Some(tail) = self.tail.as_mut()
            {
                // The run keeps no more: counted on the stream before.
                tail.dropped += text.len() as u64;
                return;
            }
            self.close_tail(events);
            self.list.push(json!({
                "output_type": "stream",
                "name": name,
                "text": "",
            }));
            self.display_ids.push(None);
            self.tail = Some(Tail {
                index: self.list.len() - 1,
                sent: None,
                plain: true,
                dropped: 0,
                dirty: true,
            });
        }
        let Self {
            list, tail, kept, ..
        } = self;
        let Some(tail) = tail.as_mut() else {
            return;
        };
        let Value::String(stored) = &mut list[tail.index]["text"] else {
            return;
        };
        let room = STREAM_LIMIT
            .saturating_sub(stored.len())
            .min(RUN_STREAM_LIMIT.saturating_sub(*kept));
        let mut cut = text.len().min(room);
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        let (keep, drop) = text.split_at(cut);
        if !keep.is_empty() {
            stored.push_str(keep);
            *kept += keep.len();
            tail.plain &= is_plain(keep);
            tail.dirty = true;
        }
        tail.dropped += drop.len() as u64;
    }

    /// Whether stream text waits to be sent.
    fn dirty(&self) -> bool {
        self.tail.as_ref().is_some_and(|tail| tail.dirty)
    }

    /// The event sending the stream text collected since the last one.
    fn flush(&mut self) -> Vec<RunEvent> {
        let mut events = Vec::new();
        self.flush_into(&mut events);
        events
    }

    fn flush_into(&mut self, events: &mut Vec<RunEvent>) {
        let Some(tail) = self.tail.as_mut().filter(|tail| tail.dirty) else {
            return;
        };
        tail.dirty = false;
        let output = &self.list[tail.index];
        let text = output["text"].as_str().unwrap_or_default();
        match tail.sent {
            Some(sent) if sent > 0 && sent <= text.len() && tail.plain => {
                events.push(RunEvent::Append {
                    index: tail.index,
                    text: text[sent..].to_owned(),
                });
            }
            _ => events.push(RunEvent::Output {
                index: tail.index,
                raw: output.clone(),
            }),
        }
        tail.sent = Some(text.len());
    }

    /// Ends the stream being collected, if there is one: the count of what
    /// it dropped as its last line, and the rest of its text sent.
    fn close_tail(&mut self, events: &mut Vec<RunEvent>) {
        if let Some(tail) = self.tail.as_mut()
            && tail.dropped > 0
            && let Value::String(text) = &mut self.list[tail.index]["text"]
        {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            let _ = writeln!(text, "… output truncated ({} more bytes)", tail.dropped);
            tail.dropped = 0;
            tail.dirty = true;
        }
        self.flush_into(events);
        self.tail = None;
    }

    /// The events that end the outputs: the stream being collected, sent.
    fn finish(&mut self) -> Vec<RunEvent> {
        let mut events = Vec::new();
        self.close_tail(&mut events);
        events
    }

    fn clear(&mut self, events: &mut Vec<RunEvent>) {
        self.list.clear();
        self.display_ids.clear();
        self.tail = None;
        self.kept = 0;
        events.push(RunEvent::Clear);
    }
}
