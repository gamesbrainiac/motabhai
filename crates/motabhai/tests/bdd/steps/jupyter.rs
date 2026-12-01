//! Jupyter for scenarios: the real one, and a stand-in.
//!
//! Scenarios that need a real Jupyter are tagged `@jupyter` (see `main.rs`
//! and `features/README.md`): Jupyter is found by [`found`], and without it
//! they are skipped, or fail when `MOTABHAI_REQUIRE_JUPYTER=1`. Scenarios
//! about Jupyter going wrong, or about nothing being started, use the
//! stand-in in `tests/fixtures/fake-jupyter/`, need no tag and no Python.
//!
//! Both are selected through the site's `[notebook]` table in
//! `motabhai.toml`, which these steps merge into (other keys are kept).
//!
//! Vocabulary:
//!
//! - `Given the site uses the test Jupyter` sets `[notebook] jupyter` to the
//!   program [`found`] finds and `execute = true`. It fails the scenario,
//!   saying so, when none is found (which is how `MOTABHAI_REQUIRE_JUPYTER=1`
//!   makes `@jupyter` scenarios fail).
//! - `Given the notebook "<path>" has the kernel "<name>"` (also `When the
//!   notebook "<path>" is given the kernel "<name>"`, for a page already
//!   open) sets the notebook's `metadata.kernelspec.name` (and its display
//!   name), keeping everything else.
//! - `Given running cells is turned on in the site` sets `execute = true`.
//! - `Given the site's Jupyter is a stand-in that <mode>` writes a wrapper
//!   script into the site, `.jupyter-standin/jupyter`, that runs the
//!   fixture in that mode with its logs in `.jupyter-standin/` (so
//!   scenarios running in parallel share nothing), and sets
//!   `[notebook] jupyter` to the wrapper. It does not turn running on. The
//!   modes, in the words a scenario uses:
//!   - `answers the probes and refuses anything else`: version and kernel
//!     probes are answered like a healthy Jupyter 2.x with a `python3`
//!     kernel; anything else is logged and exits with status 1
//!   - `has only the python3 kernel`: the same
//!   - `exits with an error when started`: `jupyter server` prints
//!     "Jupyter could not load: boom" to stderr and exits with status 1
//!   - `never answers when started`: `jupyter server` sleeps
//!   - `has no nbconvert`: any `nbconvert` call fails
//! - `Then no Jupyter server or kernel was started` checks that the stand-in
//!   was never called with anything but a probe (`--version`, `kernelspec
//!   list`): no server, no `nbconvert`, nothing that could run code.
//! - `Then Jupyter was not invoked at all` checks that the stand-in was
//!   not called even for a probe.
//! - `Then no Jupyter process of the site remains` checks, waiting up to
//!   20 seconds for them to go, that no process the stand-in started as a
//!   server is alive, that no Jupyter server or kernel noted during the
//!   scenario (below) is, and that no process whose command line names
//!   this site's temporary directory is (a real Jupyter server gets the
//!   site's `content` directory as its root).
//!
//! Running cells over HTTP (`@jupyter`, except where a stand-in fails):
//!
//! - `When the cell "<code>" is run in "<key>"` (`\n` is a line break) and
//!   `When this cell is run in "<key>":` with the code as a doc string post
//!   it to `/admin/notebook/run` as the page would and read the event
//!   stream to its end, checking it is one (status 200,
//!   `text/event-stream`). `When this cell is started in "<key>":` does
//!   the same in the background, for a cell that runs a while. "The run"
//!   below is the last one made.
//! - `Then|When the run's output soon shows "<text>"` waits for it;
//!   `Then the run's output shows "<text>"` checks it. The output is the
//!   outputs the events leave (merged and cleared as they say) as text:
//!   streams, `text/plain` data, and errors' name, value and traceback.
//! - `Then the run has <n> output(s)`, `Then the run has not ended`,
//!   `Then the run's last output is an image` (a PNG in `raw`, an image
//!   file in `html`).
//! - `Then the run ends with the status "<state>"` waits for the end and
//!   checks the first status is `running` and the last event is the status
//!   `<state>`, with an execution count unless interrupted.
//! - `Then the run reports the problem "<reason>" saying "<text>"`: the
//!   run ended with that `problem` event.
//! - `Then the run says the kernel was restarted` (or `does not say`):
//!   the first status has `"restarted":true`.
//! - `When the file "<path>" is created`: an empty file, for a cell waiting
//!   on it.
//!
//! What a browser could not see: the token and the port are learned only
//! from the Jupyter server whose command line names this site: its
//! `--ServerApp.port=`, and the token from the private config file its
//! `--config=` names (`c.IdentityProvider.token`, readable by the same
//! user), after every run and before every check below. Never from an
//! HTTP response.
//!
//! - `Then no response so far contained the Jupyter token or port`: no run's
//!   response, nor the last response, nor the edit page and status of the
//!   records run, has the token or the port (as a number on its own). It
//!   fails when no Jupyter of the site was found, so it cannot pass idly.
//! - `When the process id of the kernel of "<key>" is noted` runs a cell
//!   printing `os.getpid()` and notes it; `Then the noted kernel soon
//!   stops` waits for it to exit.
//! - `When the dev server is stopped` sends it SIGTERM, as Ctrl-C would,
//!   and waits for it to exit successfully; `When the dev server is
//!   killed` kills it outright (as every scenario's end does).
//! - `Given kernels are stopped after <n> seconds without a run`, `Given
//!   Jupyter is stopped after <n> seconds without kernels` and `Given
//!   Jupyter is given <n> seconds to start` set `MOTABHAI_KERNEL_IDLE_SECS`,
//!   `MOTABHAI_JUPYTER_IDLE_SECS` and `MOTABHAI_JUPYTER_START_SECS` for the
//!   dev server; they come before it is started.
//! - `Then Jupyter was started <n> times`: the stand-in was started as a
//!   server that often.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::SiteWorld;

/// Whether `@jupyter` scenarios must run, failing when no Jupyter is found
/// rather than being skipped: `MOTABHAI_REQUIRE_JUPYTER=1`.
pub fn required() -> bool {
    std::env::var("MOTABHAI_REQUIRE_JUPYTER").is_ok_and(|v| v == "1")
}

/// The Jupyter to test with: `MOTABHAI_JUPYTER` when set (a path to the
/// `jupyter` program), or else `jupyter` on the PATH, provided it works:
/// `jupyter server --version` says 2.x, `jupyter nbconvert --version`
/// succeeds and `jupyter kernelspec list --json` has `python3`.
pub fn found() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let program = std::env::var_os("MOTABHAI_JUPYTER")
                .filter(|p| !p.is_empty())
                .map_or_else(|| PathBuf::from("jupyter"), PathBuf::from);
            works(&program).then_some(program)
        })
        .clone()
}

fn works(program: &Path) -> bool {
    let run = |args: &[&str]| {
        Command::new(program)
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let server = run(&["server", "--version"]).is_some_and(|v| v.trim().starts_with("2."));
    let nbconvert = run(&["nbconvert", "--version"]).is_some();
    let python = run(&["kernelspec", "list", "--json"])
        .and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok())
        .is_some_and(|v| v["kernelspecs"]["python3"].is_object());
    server && nbconvert && python
}

/// Sets `[notebook] <key>` in the site's `motabhai.toml`, keeping the rest.
pub(super) fn set_notebook(world: &mut SiteWorld, key: &str, value: toml::Value) {
    let file = world.root().join("motabhai.toml");
    let text = std::fs::read_to_string(&file).expect("the site has no motabhai.toml");
    let mut table: toml::Table = toml::from_str(&text).expect("motabhai.toml is not TOML");
    table
        .entry("notebook")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()))
        .as_table_mut()
        .expect("`notebook` is not a table")
        .insert(key.to_owned(), value);
    std::fs::write(&file, toml::to_string(&table).unwrap()).unwrap();
}

#[given("the site uses the test Jupyter")]
fn uses_test_jupyter(world: &mut SiteWorld) {
    let program = found().unwrap_or_else(|| {
        panic!(
            "no usable Jupyter was found: set MOTABHAI_JUPYTER to the jupyter program, \
             or put one on the PATH (see features/README.md)"
        )
    });
    set_notebook(
        world,
        "jupyter",
        toml::Value::String(program.to_string_lossy().into_owned()),
    );
    set_notebook(world, "execute", toml::Value::Boolean(true));
}

#[given("running cells is turned on in the site")]
fn turned_on(world: &mut SiteWorld) {
    set_notebook(world, "execute", toml::Value::Boolean(true));
}

#[given(expr = "the notebook {string} has the kernel {string}")]
#[when(expr = "the notebook {string} is given the kernel {string}")]
fn has_kernel(world: &mut SiteWorld, path: String, kernel: String) {
    let file = world.root().join(&path);
    let text = std::fs::read_to_string(&file)
        .unwrap_or_else(|e| panic!("no notebook {path} to give a kernel: {e}"));
    let mut notebook: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path} is not a notebook: {e}"));
    notebook["metadata"]["kernelspec"] = serde_json::json!({
        "name": kernel,
        "display_name": kernel,
    });
    std::fs::write(
        &file,
        serde_json::to_string_pretty(&notebook).unwrap() + "\n",
    )
    .unwrap();
}

/// The directory of the stand-in's wrapper and logs, in the site.
fn standin_dir(world: &mut SiteWorld) -> PathBuf {
    world.root().join(".jupyter-standin")
}

/// `text` as one word of a POSIX shell script.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

#[given(regex = r"^the site's Jupyter is a stand-in that (.+)$")]
fn standin(world: &mut SiteWorld, description: String) {
    let mode = match description.as_str() {
        "answers the probes and refuses anything else" => "marker",
        "has only the python3 kernel" => "no-kernel",
        "exits with an error when started" => "fails",
        "never answers when started" => "hangs",
        "has no nbconvert" => "no-nbconvert",
        other => panic!("there is no Jupyter stand-in that {other}"),
    };
    let dir = standin_dir(world);
    std::fs::create_dir_all(&dir).unwrap();
    let script = crate::fixtures().join("fake-jupyter").join("jupyter");
    let wrapper = dir.join("jupyter");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nMOTABHAI_FAKE_JUPYTER_MODE={mode} MOTABHAI_FAKE_JUPYTER_DIR={} \\\n  exec /bin/sh {} \"$@\"\n",
            quoted(&dir.to_string_lossy()),
            quoted(&script.to_string_lossy()),
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    set_notebook(
        world,
        "jupyter",
        toml::Value::String(wrapper.to_string_lossy().into_owned()),
    );
}

/// The lines the stand-in logged in `file`.
fn logged(world: &mut SiteWorld, file: &str) -> Vec<String> {
    std::fs::read_to_string(standin_dir(world).join(file))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[then("no Jupyter server or kernel was started")]
fn nothing_started(world: &mut SiteWorld) {
    assert!(
        world.root().join(".jupyter-standin/jupyter").is_file(),
        "the scenario has no Jupyter stand-in, so nothing is checked"
    );
    let started = logged(world, "started");
    assert!(
        started.is_empty(),
        "Jupyter was called with more than a probe:\n{}",
        started.join("\n")
    );
}

#[then("Jupyter was not invoked at all")]
fn not_invoked(world: &mut SiteWorld) {
    assert!(
        world.root().join(".jupyter-standin/jupyter").is_file(),
        "the scenario has no Jupyter stand-in, so nothing is checked"
    );
    let calls = logged(world, "invocations");
    assert!(
        calls.is_empty(),
        "Jupyter was called:\n{}",
        calls.join("\n")
    );
}

fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// The processes of this site's Jupyter still running: those the stand-in
/// started, those noted (servers and kernels seen during the scenario),
/// and any whose command line names the site's directory.
fn remaining(world: &mut SiteWorld) -> Vec<String> {
    let noted: Vec<String> = with_notes(world, |notes| {
        notes.pids.iter().map(u32::to_string).collect()
    });
    let mut remaining: Vec<String> = logged(world, "pids")
        .into_iter()
        .chain(noted)
        .filter(|pid| alive(pid))
        .collect();
    let root = world.root();
    if let Some(name) = root.file_name().and_then(|n| n.to_str()) {
        remaining.extend(
            processes()
                .into_iter()
                .filter(|(pid, command)| command.contains(name) && *pid != std::process::id())
                .map(|(pid, _)| pid.to_string()),
        );
    }
    remaining.sort();
    remaining.dedup();
    remaining
}

/// Waits a little for them to go, as stopping takes a moment.
#[then("no Jupyter process of the site remains")]
fn nothing_remains(world: &mut SiteWorld) {
    let start = Instant::now();
    loop {
        let remaining = remaining(world);
        if remaining.is_empty() {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "these processes are still running: {remaining:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

// Running cells over HTTP, and what a run leaves behind.

/// How long a run, or a wait on one, may take: a first run starts Jupyter
/// and a kernel.
const RUN_PATIENCE: Duration = Duration::from_secs(90);

/// One run: a POST to the run endpoint and the events it answered.
#[derive(Debug, Default)]
struct Run {
    /// The response status and `Content-Type`, once its head arrived.
    status: u16,
    content_type: String,
    /// The events so far: their name and their data as JSON (`null` when
    /// it is not JSON).
    events: Vec<(String, serde_json::Value)>,
    /// Everything the response's body said, as text, for the token check.
    body: String,
    /// The response ended.
    done: bool,
}

type SharedRun = Arc<Mutex<Run>>;

/// What a scenario noted about its Jupyter: its runs, the processes it
/// saw, and the token and port it learned from the process table.
#[derive(Debug, Default)]
struct Noted {
    runs: Vec<SharedRun>,
    /// The keys runs were made for.
    keys: Vec<String>,
    /// Jupyter server and kernel processes seen.
    pids: BTreeSet<u32>,
    /// The kernel process noted by `the process id of the kernel of`.
    kernel: Option<u32>,
    tokens: BTreeSet<String>,
    ports: BTreeSet<u16>,
}

/// The notes of every scenario, by site root (scenarios run at once).
fn notes() -> &'static Mutex<HashMap<PathBuf, Noted>> {
    static NOTES: OnceLock<Mutex<HashMap<PathBuf, Noted>>> = OnceLock::new();
    NOTES.get_or_init(Mutex::default)
}

fn with_notes<T>(world: &mut SiteWorld, f: impl FnOnce(&mut Noted) -> T) -> T {
    let root = world.root();
    let mut all = notes().lock().unwrap_or_else(PoisonError::into_inner);
    f(all.entry(root).or_default())
}

/// `\n` in a step's text as a line break, as the notebook steps write it.
fn lines(text: &str) -> String {
    text.replace("\\n", "\n")
}

/// Posts `code` to the run endpoint for `key`, with the run key
/// `run_key` when there is one, and reads the event stream into `run`
/// until it ends. Blocks.
fn read_run(address: &str, key: &str, run_key: Option<&str>, code: &str, run: &SharedRun) {
    let body = format!("code={}&cell=c1", super::serve::form_encode(code));
    let mut stream = TcpStream::connect(address).expect("cannot connect to the server");
    stream.set_read_timeout(Some(RUN_PATIENCE)).unwrap();
    let run_key = run_key.map_or_default(|k| format!("{RUN_KEY_HEADER}: {k}\r\n"));
    let head = format!(
        "POST /admin/notebook/run?key={key} HTTP/1.1\r\nHost: {address}\r\n\
         Origin: http://{address}\r\n{run_key}Content-Type: application/x-www-form-urlencoded\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body.as_bytes()).unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let status: u16 = line
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut chunked = false;
    let mut content_type = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("transfer-encoding:") && lower.contains("chunked") {
            chunked = true;
        }
        if let Some(value) = lower.strip_prefix("content-type:") {
            value.trim().clone_into(&mut content_type);
        }
    }
    {
        let mut run = run.lock().unwrap_or_else(PoisonError::into_inner);
        run.status = status;
        run.content_type = content_type;
    }
    // The body, de-chunked, fed to the event parser as it arrives.
    let mut pending = String::new();
    let mut feed = |text: &str| {
        pending.push_str(text);
        let mut run = run.lock().unwrap_or_else(PoisonError::into_inner);
        run.body.push_str(text);
        while let Some(end) = pending.find("\n\n") {
            let block: String = pending.drain(..end + 2).collect();
            let mut name = String::from("message");
            let mut data = String::new();
            for l in block.lines() {
                if let Some(v) = l.strip_prefix("event:") {
                    v.trim().clone_into(&mut name);
                } else if let Some(v) = l.strip_prefix("data:") {
                    data.push_str(v.strip_prefix(' ').unwrap_or(v));
                }
            }
            if !data.is_empty() || name != "message" {
                let json = serde_json::from_str(&data).unwrap_or(serde_json::Value::Null);
                run.events.push((name, json));
            }
        }
    };
    if chunked {
        loop {
            line.clear();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            let size = usize::from_str_radix(line.trim().split(';').next().unwrap_or("0"), 16)
                .unwrap_or(0);
            if size == 0 {
                break;
            }
            let mut chunk = vec![0; size + 2];
            if reader.read_exact(&mut chunk).is_err() {
                break;
            }
            feed(&String::from_utf8_lossy(&chunk[..size]));
        }
    } else {
        let mut rest = String::new();
        let _ = reader.read_to_string(&mut rest);
        feed(&rest);
    }
    run.lock().unwrap_or_else(PoisonError::into_inner).done = true;
}

/// The run key the edit page of `key` carries, if it carries one: read
/// from the page, as the browser does. It is remembered as the last run
/// key, for the posting steps that send it.
fn page_run_key(world: &mut SiteWorld, key: &str) -> Option<String> {
    let address = super::serve::server(world).address().to_owned();
    let page = super::serve::get(&address, &format!("/admin/edit?key={key}")).body;
    let found = run_key_in(&page);
    if let Some(found) = &found {
        world
            .remembered
            .insert(RUN_KEY_ATTRIBUTE.to_owned(), found.clone());
    }
    found
}

/// The value of the run bar's `data-run-key` in `html`, if it has one.
fn run_key_in(html: &str) -> Option<String> {
    let start = html.find(&format!("{RUN_KEY_ATTRIBUTE}=\""))? + RUN_KEY_ATTRIBUTE.len() + 2;
    let end = html[start..].find('"')?;
    Some(html[start..start + end].to_owned())
}

/// The attribute of the run bar that holds the run key.
const RUN_KEY_ATTRIBUTE: &str = "data-run-key";

/// The request header the run key goes in.
const RUN_KEY_HEADER: &str = "X-Motabhai-Run";

/// Starts a run of `code` in the record `key`, in the background, as the
/// page does: with the run key its edit page carries.
fn start_run(world: &mut SiteWorld, key: &str, code: &str) -> SharedRun {
    let run_key = page_run_key(world, key);
    let address = super::serve::server(world).address().to_owned();
    let run = SharedRun::default();
    let reading = run.clone();
    let key = key.to_owned();
    let code = code.to_owned();
    with_notes(world, |notes| {
        notes.runs.push(run.clone());
        notes.keys.push(key.clone());
    });
    std::thread::spawn(move || read_run(&address, &key, run_key.as_deref(), &code, &reading));
    run
}

/// Waits until `check` holds for the last run, failing with `what`.
fn wait_run(world: &mut SiteWorld, what: &str, check: impl Fn(&Run) -> bool) {
    let run = last_run(world);
    let start = Instant::now();
    loop {
        {
            let run = run.lock().unwrap_or_else(PoisonError::into_inner);
            if check(&run) {
                break;
            }
            assert!(
                !run.done && start.elapsed() < RUN_PATIENCE,
                "the run {} without {what}; its events:\n{:#?}",
                if run.done { "ended" } else { "timed out" },
                run.events
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    note_processes(world);
}

fn last_run(world: &mut SiteWorld) -> SharedRun {
    with_notes(world, |notes| notes.runs.last().cloned()).expect("no cell was run")
}

/// Runs `code` in `key` to its end, checking it answered an event stream.
fn run_to_end(world: &mut SiteWorld, key: &str, code: &str) {
    start_run(world, key, code);
    wait_run(world, "ending", |run| run.done);
    let run = last_run(world);
    let run = run.lock().unwrap_or_else(PoisonError::into_inner);
    assert!(
        run.status == 200 && run.content_type.starts_with("text/event-stream"),
        "the run was answered {} {}:\n{}",
        run.status,
        run.content_type,
        run.body
    );
}

#[when(expr = "the cell {string} is run in {string}")]
fn cell_run(world: &mut SiteWorld, code: String, key: String) {
    run_to_end(world, &key, &lines(&code));
}

#[when(expr = "this cell is run in {string}:")]
fn this_cell_run(world: &mut SiteWorld, step: &Step, key: String) {
    run_to_end(world, &key, &super::docstring(step));
}

#[when(expr = "this cell is started in {string}:")]
fn this_cell_started(world: &mut SiteWorld, step: &Step, key: String) {
    start_run(world, &key, &super::docstring(step));
}

#[when(expr = "the file {string} is created")]
fn file_created(world: &mut SiteWorld, path: String) {
    std::fs::write(world.root().join(path), "").unwrap();
}

/// The outputs a run's events leave, in order, as nbformat outputs.
fn outputs(run: &Run) -> Vec<serde_json::Value> {
    let mut list: Vec<serde_json::Value> = Vec::new();
    for (name, data) in &run.events {
        match name.as_str() {
            "clear" => list.clear(),
            "output" => {
                let index =
                    usize::try_from(data["index"].as_u64().expect("an output without an index"))
                        .unwrap();
                if let Some(text) = data["append"].as_str() {
                    let output = list
                        .get_mut(index)
                        .unwrap_or_else(|| panic!("text appended to no output: {data}"));
                    assert_eq!(
                        output["output_type"], "stream",
                        "text appended to an output that is no stream: {data}"
                    );
                    let whole = multiline(&output["text"]) + text;
                    output["text"] = serde_json::Value::String(whole);
                    continue;
                }
                let raw = data["raw"].clone();
                assert!(index <= list.len(), "output {index} skips one: {data}");
                if index == list.len() {
                    list.push(raw);
                } else {
                    list[index] = raw;
                }
            }
            _ => {}
        }
    }
    list
}

/// A text of nbformat `value` that is a string or a list of strings.
fn multiline(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(parts) => parts.iter().filter_map(|p| p.as_str()).collect(),
        _ => String::new(),
    }
}

/// The text of a run's outputs: streams, plain text data, and errors.
fn output_text(run: &Run) -> String {
    outputs(run).iter().fold(String::new(), |mut text, o| {
        let _ = writeln!(
            text,
            "{}{}{} {} {}",
            multiline(&o["text"]),
            multiline(&o["data"]["text/plain"]),
            o["ename"].as_str().unwrap_or_default(),
            o["evalue"].as_str().unwrap_or_default(),
            multiline(&o["traceback"])
        );
        text
    })
}

#[then(expr = "the run's output soon shows {string}")]
#[when(expr = "the run's output soon shows {string}")]
fn output_soon(world: &mut SiteWorld, text: String) {
    let text = lines(&text);
    wait_run(world, &format!("an output showing {text:?}"), |run| {
        output_text(run).contains(&text)
    });
}

#[then(expr = "the run's output shows {string}")]
fn output_shows(world: &mut SiteWorld, text: String) {
    let text = lines(&text);
    let run = last_run(world);
    let run = run.lock().unwrap_or_else(PoisonError::into_inner);
    let shown = output_text(&run);
    assert!(
        shown.contains(&text),
        "the run's output does not show {text:?}:\n{shown}\nevents: {:#?}",
        run.events
    );
}

#[then(expr = "the run has {int} output(s)")]
fn output_count(world: &mut SiteWorld, count: usize) {
    let run = last_run(world);
    let run = run.lock().unwrap_or_else(PoisonError::into_inner);
    let list = outputs(&run);
    assert_eq!(list.len(), count, "the run's outputs: {list:#?}");
}

/// The `state` of the run's status events, in order.
fn states(run: &Run) -> Vec<String> {
    run.events
        .iter()
        .filter(|(name, _)| name == "status")
        .map(|(_, data)| data["state"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[then("the run has not ended")]
fn not_ended(world: &mut SiteWorld) {
    let run = last_run(world);
    let run = run.lock().unwrap_or_else(PoisonError::into_inner);
    assert!(
        !run.done && states(&run) == ["running"],
        "the run ended: {:#?}",
        run.events
    );
}

#[then(expr = "the run ends with the status {string}")]
fn ends_with(world: &mut SiteWorld, state: String) {
    wait_run(world, "ending", |run| run.done);
    let run = last_run(world);
    let run = run.lock().unwrap_or_else(PoisonError::into_inner);
    let states = states(&run);
    assert_eq!(
        states.first().map(String::as_str),
        Some("running"),
        "the run's first status is not `running`: {:#?}",
        run.events
    );
    assert_eq!(
        states.last(),
        Some(&state),
        "the run's events: {:#?}",
        run.events
    );
    let last = run.events.last().map(|(name, _)| name.as_str());
    assert_eq!(
        last,
        Some("status"),
        "the run's last event is not its status"
    );
    if state != "interrupted" {
        let end = &run.events.last().unwrap().1;
        assert!(
            end["execution_count"].is_u64(),
            "the final status has no execution count: {end}"
        );
    }
}

#[then(expr = "the run reports the problem {string} saying {string}")]
fn reports_problem(world: &mut SiteWorld, reason: String, text: String) {
    wait_run(world, "ending", |run| run.done);
    let run = last_run(world);
    let run = run.lock().unwrap_or_else(PoisonError::into_inner);
    let problem = run
        .events
        .iter()
        .find(|(name, _)| name == "problem")
        .map_or_else(
            || panic!("the run reported no problem: {:#?}", run.events),
            |(_, data)| data.clone(),
        );
    assert_eq!(problem["reason"], reason, "the problem: {problem}");
    let message = problem["message"].as_str().unwrap_or_default();
    assert!(
        message.contains(&text),
        "the problem does not say {text:?}: {problem}"
    );
    assert_eq!(
        run.events.last().map(|(name, _)| name.as_str()),
        Some("problem"),
        "the run went on after the problem: {:#?}",
        run.events
    );
}

fn restarted(world: &mut SiteWorld) -> bool {
    let run = last_run(world);
    let run = run.lock().unwrap_or_else(PoisonError::into_inner);
    let first = run
        .events
        .iter()
        .find(|(name, _)| name == "status")
        .unwrap_or_else(|| panic!("the run has no status: {:#?}", run.events));
    first.1["restarted"] == serde_json::Value::Bool(true)
}

#[then("the run says the kernel was restarted")]
fn says_restarted(world: &mut SiteWorld) {
    assert!(
        restarted(world),
        "the run's first status does not say restarted"
    );
}

#[then("the run does not say the kernel was restarted")]
fn not_restarted(world: &mut SiteWorld) {
    assert!(!restarted(world), "the run's first status says restarted");
}

#[then("the run's last output is an image")]
fn image_output(world: &mut SiteWorld) {
    let run = last_run(world);
    let run = run.lock().unwrap_or_else(PoisonError::into_inner);
    let (_, data) = run
        .events
        .iter()
        .rev()
        .find(|(name, _)| name == "output")
        .unwrap_or_else(|| panic!("the run has no output: {:#?}", run.events));
    assert!(
        data["raw"]["data"]["image/png"].is_string(),
        "the output has no PNG: {data}"
    );
    let html = data["html"].as_str().unwrap_or_default();
    assert!(
        html.contains("<img") && html.contains("src=\"nb-"),
        "the output's HTML shows no image file: {html}"
    );
}

// What the process table says: the only place the steps learn the token
// and the port from, as a browser could not.

/// Every process as (pid, command line).
fn processes() -> Vec<(u32, String)> {
    #[cfg(target_os = "linux")]
    {
        let mut found = Vec::new();
        for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
                continue;
            };
            if let Ok(raw) = std::fs::read(entry.path().join("cmdline")) {
                let line = String::from_utf8_lossy(&raw).replace('\0', " ");
                found.push((pid, line.trim().to_owned()));
            }
        }
        found
    }
    #[cfg(not(target_os = "linux"))]
    {
        let out = Command::new("ps")
            .args(["-axww", "-o", "pid=,command="])
            .output()
            .map_or_default(|o| String::from_utf8_lossy(&o.stdout).into_owned());
        out.lines()
            .filter_map(|l| {
                let l = l.trim_start();
                let (pid, command) = l.split_once(' ')?;
                Some((pid.parse().ok()?, command.trim().to_owned()))
            })
            .collect()
    }
}

/// The token in the config file a Jupyter server's command line names
/// with `--config=`: the string of its `c.IdentityProvider.token = "..."`.
fn token_of(command: &str) -> Option<String> {
    let config = command
        .split_whitespace()
        .find_map(|word| word.strip_prefix("--config="))?;
    let text = std::fs::read_to_string(config).ok()?;
    let line = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("c.IdentityProvider.token = "))?;
    serde_json::from_str(line.trim()).ok()
}

/// Notes this site's Jupyter servers (their command line names the site's
/// `content` directory), with their ports and tokens.
fn note_processes(world: &mut SiteWorld) {
    let root = world.root();
    let Some(name) = root.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
        return;
    };
    let servers: Vec<(u32, String)> = processes()
        .into_iter()
        .filter(|(_, command)| command.contains(&name) && command.contains("--ServerApp.port="))
        .collect();
    let found: Vec<(u32, Option<u16>, Option<String>)> = servers
        .into_iter()
        .map(|(pid, command)| {
            let port = command
                .split_whitespace()
                .find_map(|w| w.strip_prefix("--ServerApp.port="))
                .and_then(|p| p.parse().ok());
            let token = token_of(&command);
            (pid, port, token)
        })
        .collect();
    with_notes(world, |notes| {
        for (pid, port, token) in found {
            notes.pids.insert(pid);
            notes.ports.extend(port);
            notes.tokens.extend(token);
        }
    });
}

#[when(expr = "the process id of the kernel of {string} is noted")]
fn note_kernel(world: &mut SiteWorld, key: String) {
    run_to_end(world, &key, "import os\nprint('pid', os.getpid())");
    let run = last_run(world);
    let text = output_text(&run.lock().unwrap_or_else(PoisonError::into_inner));
    let pid: u32 = text
        .split_whitespace()
        .skip_while(|w| *w != "pid")
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("the kernel did not say its process id: {text}"));
    with_notes(world, |notes| {
        notes.pids.insert(pid);
        notes.kernel = Some(pid);
    });
}

#[then("the noted kernel soon stops")]
fn kernel_stops(world: &mut SiteWorld) {
    let pid = with_notes(world, |notes| notes.kernel).expect("no kernel was noted");
    let start = Instant::now();
    while alive(&pid.to_string()) {
        assert!(
            start.elapsed() < RUN_PATIENCE,
            "the kernel {pid} is still running"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Whether `text` has `number` standing alone, not inside a longer word.
fn has_number(text: &str, number: &str) -> bool {
    text.match_indices(number).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + number.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

#[then("no response so far contained the Jupyter token or port")]
fn no_secrets(world: &mut SiteWorld) {
    note_processes(world);
    let (tokens, ports, runs, keys) = with_notes(world, |notes| {
        (
            notes.tokens.clone(),
            notes.ports.clone(),
            notes.runs.clone(),
            notes.keys.clone(),
        )
    });
    assert!(
        !tokens.is_empty() && !ports.is_empty(),
        "no running Jupyter of the site was found in the process table, so nothing is checked"
    );
    let mut bodies: Vec<(String, String)> = runs
        .iter()
        .map(|run| {
            let run = run.lock().unwrap_or_else(PoisonError::into_inner);
            ("a run".to_owned(), run.body.clone())
        })
        .collect();
    if let Some(response) = &world.response {
        bodies.push(("the last response".to_owned(), response.body.clone()));
    }
    let address = super::serve::server(world).address().to_owned();
    for key in keys {
        for path in [
            format!("/admin/edit?key={key}"),
            format!("/admin/notebook/status?key={key}"),
        ] {
            bodies.push((path.clone(), super::serve::get(&address, &path).body));
        }
    }
    for (what, body) in bodies {
        for token in &tokens {
            assert!(
                !body.contains(token.as_str()),
                "{what} contains the Jupyter token"
            );
        }
        for port in &ports {
            assert!(
                !has_number(&body, &port.to_string()),
                "{what} contains the Jupyter port {port}:\n{body}"
            );
        }
    }
}

#[when("the dev server is stopped")]
fn server_stopped(world: &mut SiteWorld) {
    note_processes(world);
    let server = world.server.as_mut().expect("no server was started");
    let status = server.terminate();
    assert!(status.success(), "the server exited with {status}");
    world.server = None;
}

#[when("the dev server is killed")]
fn server_killed(world: &mut SiteWorld) {
    note_processes(world);
    // Dropping it kills it outright.
    world.server = None;
}

#[given(expr = "kernels are stopped after {int} second(s) without a run")]
fn kernel_idle(world: &mut SiteWorld, secs: u64) {
    world
        .tools()
        .extra
        .push(("MOTABHAI_KERNEL_IDLE_SECS", secs.to_string().into()));
}

#[given(expr = "Jupyter is stopped after {int} second(s) without kernels")]
fn jupyter_idle(world: &mut SiteWorld, secs: u64) {
    world
        .tools()
        .extra
        .push(("MOTABHAI_JUPYTER_IDLE_SECS", secs.to_string().into()));
}

#[given(expr = "Jupyter is given {int} second(s) to start")]
fn start_secs(world: &mut SiteWorld, secs: u64) {
    world
        .tools()
        .extra
        .push(("MOTABHAI_JUPYTER_START_SECS", secs.to_string().into()));
}

#[then(expr = "Jupyter was started {int} time(s)")]
fn started_times(world: &mut SiteWorld, count: usize) {
    let started = logged(world, "pids");
    assert_eq!(
        started.len(),
        count,
        "the stand-in was started as a server {} times",
        started.len()
    );
}

// The run key, and requests that send it.

#[when("I remember the run key of the response")]
fn remember_run_key(world: &mut SiteWorld) {
    let body = &super::serve::response(world).body;
    let key = run_key_in(body)
        .unwrap_or_else(|| panic!("the response has no {RUN_KEY_ATTRIBUTE}:\n{body}"));
    world.remembered.insert(RUN_KEY_ATTRIBUTE.to_owned(), key);
}

#[then("the response carries a run key")]
fn carries_run_key(world: &mut SiteWorld) {
    let body = &super::serve::response(world).body;
    let key = run_key_in(body).unwrap_or_else(|| panic!("the response has no run key:\n{body}"));
    assert!(
        key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()),
        "the run key is not 32 bytes in hex: {key:?}"
    );
}

#[then("the response carries no run key")]
fn carries_no_run_key(world: &mut SiteWorld) {
    let body = &super::serve::response(world).body;
    assert!(
        !body.contains(RUN_KEY_ATTRIBUTE),
        "the response carries a run key:\n{body}"
    );
}

/// Posts to `path` as the admin's page does (`Origin` this server), with
/// `run_key` in the run key header when there is one, and `headers` added
/// (or replacing `Host` and `Origin`), `{port}` in them being the server's
/// port; a header given an empty value is not sent at all (so an empty
/// `Origin` sends none). The body is `pairs`, or a cell's code when there
/// are none.
fn post_keyed(
    world: &mut SiteWorld,
    path: &str,
    run_key: Option<String>,
    headers: &[(String, String)],
    pairs: Option<Vec<(String, String)>>,
) {
    let address = super::serve::server(world).address().to_owned();
    let port = address.rsplit(':').next().unwrap_or_default().to_owned();
    let mut sent: Vec<(&str, String)> = vec![(
        "Content-Type",
        "application/x-www-form-urlencoded".to_owned(),
    )];
    if !headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("origin"))
    {
        sent.push(("Origin", format!("http://{address}")));
    }
    for (name, value) in headers {
        if !value.is_empty() {
            sent.push((name.as_str(), value.replace("{port}", &port)));
        }
    }
    if let Some(key) = run_key {
        sent.push((RUN_KEY_HEADER, key));
    }
    let pairs = pairs.unwrap_or_else(|| {
        vec![
            ("code".to_owned(), "print('hi')".to_owned()),
            ("cell".to_owned(), "c1".to_owned()),
        ]
    });
    let body = pairs
        .iter()
        .map(|(k, v)| {
            format!(
                "{}={}",
                super::serve::form_encode(k),
                super::serve::form_encode(v)
            )
        })
        .collect::<Vec<_>>()
        .join("&");
    world.response = Some(super::serve::send(
        &address,
        "POST",
        path,
        &sent,
        body.as_bytes(),
    ));
}

fn remembered_run_key(world: &SiteWorld) -> String {
    world
        .remembered
        .get(RUN_KEY_ATTRIBUTE)
        .cloned()
        .expect("no run key was remembered: request a notebook's edit page and remember it")
}

/// The rows of a two-column table, without its header row.
fn pairs(step: &Step) -> Vec<(String, String)> {
    super::rows(step, true)
        .into_iter()
        .map(|row| (row[0].clone(), row.get(1).cloned().unwrap_or_default()))
        .collect()
}

#[when(expr = "I post to {string} with the run key")]
fn post_with_key(world: &mut SiteWorld, path: String) {
    let key = remembered_run_key(world);
    post_keyed(world, &path, Some(key), &[], None);
}

#[when(expr = "I post to {string} with the run key and:")]
fn post_with_key_and(world: &mut SiteWorld, step: &Step, path: String) {
    let key = remembered_run_key(world);
    post_keyed(world, &path, Some(key), &[], Some(pairs(step)));
}

#[when(expr = "I post to {string} without a run key")]
fn post_without_key(world: &mut SiteWorld, path: String) {
    post_keyed(world, &path, None, &[], None);
}

/// A key of the right shape that is not the server's.
#[when(expr = "I post to {string} with a wrong run key")]
fn post_with_wrong_key(world: &mut SiteWorld, path: String) {
    let wrong = world.remembered.get(RUN_KEY_ATTRIBUTE).map_or_else(
        || "0".repeat(64),
        |key| {
            key.chars()
                .map(|c| if c == '0' { '1' } else { '0' })
                .collect()
        },
    );
    post_keyed(world, &path, Some(wrong), &[], None);
}

/// With the run key and the headers of the table (`| header | value |`).
#[when(expr = "I post to {string} with the run key and the headers:")]
fn post_with_key_and_headers(world: &mut SiteWorld, step: &Step, path: String) {
    let key = remembered_run_key(world);
    let headers = pairs(step);
    post_keyed(world, &path, Some(key), &headers, None);
}

/// A CORS preflight, as a browser sends one before a cross-site request
/// with the run key header.
#[when(expr = "a page of the origin {string} asks to send the run key to {string}")]
fn preflight(world: &mut SiteWorld, origin: String, path: String) {
    let address = super::serve::server(world).address().to_owned();
    let headers = [
        ("Origin", origin),
        ("Access-Control-Request-Method", "POST".to_owned()),
        (
            "Access-Control-Request-Headers",
            RUN_KEY_HEADER.to_ascii_lowercase(),
        ),
    ];
    world.response = Some(super::serve::send(
        &address,
        "OPTIONS",
        &path,
        &headers,
        &[],
    ));
}

#[then(expr = "the response has no header {string}")]
fn no_header(world: &mut SiteWorld, name: String) {
    let response = super::serve::response(world);
    let name = name.to_ascii_lowercase();
    assert!(
        !response.headers.iter().any(|(k, _)| *k == name),
        "the response has the header {name}: {:?}",
        response.headers
    );
}

// Settings changed while the server runs, and big outputs.

#[when("running cells is turned off in the site")]
fn turned_off(world: &mut SiteWorld) {
    set_notebook(world, "execute", toml::Value::Boolean(false));
}

#[given(expr = "a kernel message may be at most {int} bytes")]
fn message_limit(world: &mut SiteWorld, bytes: u64) {
    world
        .tools()
        .extra
        .push(("MOTABHAI_JUPYTER_MESSAGE_LIMIT", bytes.to_string().into()));
}

/// Copies the stand-in's wrapper (see `the site's Jupyter is a stand-in
/// that`) to `path` in the site, as installing Jupyter there would.
#[given(expr = "the stand-in Jupyter is copied to {string}")]
#[when(expr = "the stand-in Jupyter is copied to {string}")]
fn standin_copied(world: &mut SiteWorld, path: String) {
    let from = standin_dir(world).join("jupyter");
    assert!(from.is_file(), "the scenario has no Jupyter stand-in");
    let to = world.root().join(&path);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(&from, &to).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[then("Jupyter was asked to execute a notebook")]
fn asked_to_execute(world: &mut SiteWorld) {
    let started = logged(world, "started");
    assert!(
        started
            .iter()
            .any(|line| line.starts_with("nbconvert ") && line.contains("--execute")),
        "the stand-in was not asked to execute a notebook: {started:?}"
    );
}

/// The text of the run's stream outputs.
fn stream_text(run: &Run) -> String {
    outputs(run)
        .iter()
        .filter(|o| o["output_type"] == "stream")
        .map(|o| multiline(&o["text"]))
        .collect()
}

#[then(expr = "the run's printed text is {int} lines, the last {string}")]
fn printed_lines(world: &mut SiteWorld, count: usize, last: String) {
    let run = last_run(world);
    let run = run.lock().unwrap_or_else(PoisonError::into_inner);
    let text = stream_text(&run);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.len(),
        count,
        "the printed text has {} lines",
        lines.len()
    );
    assert_eq!(lines.last().copied(), Some(last.as_str()));
}

#[then(expr = "the run's response is less than {int} times as long as its printed text")]
fn response_bounded(world: &mut SiteWorld, times: usize) {
    let run = last_run(world);
    let run = run.lock().unwrap_or_else(PoisonError::into_inner);
    let text = stream_text(&run).len();
    assert!(
        run.body.len() < times * text,
        "the response has {} bytes for {text} bytes of text",
        run.body.len()
    );
}

#[then(expr = "the run's printed text is at most {int} bytes")]
fn printed_at_most(world: &mut SiteWorld, bytes: usize) {
    let run = last_run(world);
    let run = run.lock().unwrap_or_else(PoisonError::into_inner);
    let text = stream_text(&run).len();
    assert!(text <= bytes, "the run printed {text} bytes");
}
