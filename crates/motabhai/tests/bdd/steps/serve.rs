//! Running `motabhai serve` and talking to it over HTTP.
//!
//! The server runs as a child process on a free port and is killed when the
//! scenario ends. Requests are plain HTTP/1.1 over a socket, so the steps
//! see exactly what a browser would.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use cucumber::{then, when};

use crate::SiteWorld;

/// How long a step waits for the server to do something.
const PATIENCE: Duration = Duration::from_secs(30);

/// A running `motabhai serve`.
#[derive(Debug)]
pub struct Server {
    child: Child,
    /// `127.0.0.1:<port>`.
    address: String,
    stdout: Shared,
    stderr: Shared,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Text a background thread keeps appending to.
pub type Shared = Arc<Mutex<String>>;

fn read(shared: &Shared) -> String {
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn collect(stream: impl Read + Send + 'static) -> Shared {
    let shared = Shared::default();
    let writer = shared.clone();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
            writer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push_str(&line);
            line.clear();
        }
    });
    shared
}

/// Waits until `check` holds, failing the step with `what` after a while.
fn wait_for(what: &str, mut check: impl FnMut() -> bool) {
    let start = Instant::now();
    while !check() {
        assert!(start.elapsed() < PATIENCE, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn server(world: &SiteWorld) -> &Server {
    world.server.as_ref().expect("no server was started")
}

fn start(world: &mut SiteWorld, args: &str) {
    let root = world.root();
    let env = world.tools().env();
    let mut child = Command::new(env!("CARGO_BIN_EXE_motabhai"))
        .envs(env)
        .args(["serve", "--port", "0"])
        .args(args.split_whitespace())
        .current_dir(&root)
        .env("NO_COLOR", "1")
        .env("COLUMNS", "200")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run motabhai serve");
    let stdout = collect(child.stdout.take().unwrap());
    let stderr = collect(child.stderr.take().unwrap());
    let mut server = Server {
        child,
        address: String::new(),
        stdout,
        stderr,
    };
    let prefix = "serving at http://";
    wait_for("the server to start", || {
        if let Ok(Some(status)) = server.child.try_wait() {
            panic!("the server exited with {status}:\n{}", read(&server.stderr));
        }
        read(&server.stdout).contains(prefix)
    });
    let out = read(&server.stdout);
    let rest = &out[out.find(prefix).unwrap() + prefix.len()..];
    rest[..rest.find('/').unwrap()].clone_into(&mut server.address);
    world.server = Some(server);
}

#[when("the server is started in the site")]
fn started(world: &mut SiteWorld) {
    start(world, "");
}

#[when(expr = "the server is started in the site with {string}")]
fn started_with(world: &mut SiteWorld, args: String) {
    start(world, &args);
}

/// One HTTP response.
#[derive(Debug)]
pub struct Response {
    status: u16,
    /// Header names in lower case.
    headers: Vec<(String, String)>,
    body: String,
}

#[when(expr = "I request {string}")]
fn request(world: &mut SiteWorld, path: String) {
    let address = server(world).address.clone();
    world.response = Some(get(&address, &path));
}

/// Polls the page at `page` until the stylesheet it links to contains
/// `text`: Tailwind in watch mode writes it a moment after a change.
#[then(expr = "the stylesheet linked from {string} soon contains {string}")]
fn stylesheet_contains(world: &mut SiteWorld, page: String, text: String) {
    let address = server(world).address.clone();
    let mut last = String::new();
    let start = Instant::now();
    loop {
        let html = get(&address, &page).body;
        let marker = "rel=\"stylesheet\" href=\"";
        if let Some(at) = html.find(marker) {
            let rest = &html[at + marker.len()..];
            let href = &rest[..rest.find('"').unwrap_or(rest.len())];
            last = get(&address, href).body;
            if last.contains(&text) {
                return;
            }
        }
        assert!(
            start.elapsed() < PATIENCE,
            "timed out waiting for {text:?} in the stylesheet of {page}:\n{html}\n{last}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn get(address: &str, path: &str) -> Response {
    let mut stream = TcpStream::connect(address).expect("cannot connect to the server");
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).expect("no response");
    let raw = String::from_utf8_lossy(&raw);
    let (head, body) = raw.split_once("\r\n\r\n").expect("a malformed response");
    let mut lines = head.split("\r\n");
    let status = lines.next().unwrap().split(' ').nth(1).unwrap();
    Response {
        status: status.parse().unwrap(),
        headers: lines
            .filter_map(|l| l.split_once(':'))
            .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned()))
            .collect(),
        body: body.to_owned(),
    }
}

fn response(world: &SiteWorld) -> &Response {
    world.response.as_ref().expect("no request was made")
}

#[then(expr = "the response status is {int}")]
fn status_is(world: &mut SiteWorld, status: u16) {
    let response = response(world);
    assert_eq!(response.status, status, "{}", response.body);
}

#[then(expr = "the response header {string} is {string}")]
fn header_is(world: &mut SiteWorld, name: String, value: String) {
    let response = response(world);
    let actual = response
        .headers
        .iter()
        .find(|(k, _)| *k == name.to_ascii_lowercase())
        .map(|(_, v)| v.as_str());
    assert_eq!(actual, Some(value.as_str()), "{:?}", response.headers);
}

#[then(expr = "the response is a copy of {string}")]
fn body_copies(world: &mut SiteWorld, path: String) {
    let original = std::fs::read_to_string(world.root().join(&path)).unwrap();
    assert_eq!(
        response(world).body,
        original,
        "the response differs from {path}"
    );
}

#[then(expr = "the response contains {string}")]
fn body_contains(world: &mut SiteWorld, text: String) {
    let body = &response(world).body;
    assert!(body.contains(&text), "{text:?} not in:\n{body}");
}

#[then(expr = "the response does not contain {string}")]
fn body_lacks(world: &mut SiteWorld, text: String) {
    let body = &response(world).body;
    assert!(!body.contains(&text), "{text:?} in:\n{body}");
}

#[then(expr = "the server output says {string}")]
fn server_says(world: &mut SiteWorld, text: String) {
    let out = server(world).stdout.clone();
    wait_for(&format!("{text:?} in the server output"), || {
        read(&out).contains(&text)
    });
}

#[then(expr = "the server error output says {string}")]
fn server_error_says(world: &mut SiteWorld, text: String) {
    let err = server(world).stderr.clone();
    wait_for(&format!("{text:?} in the server error output"), || {
        read(&err).contains(&text)
    });
}

// Reload events.

const RELOAD: &str = "event: reload";

/// Opens the event stream a page's script listens to, and waits until it is
/// connected.
#[when("I listen for reload events")]
fn listen(world: &mut SiteWorld) {
    let address = server(world).address.clone();
    let mut stream = TcpStream::connect(&address).expect("cannot connect to the server");
    write!(
        stream,
        "GET /__motabhai/events HTTP/1.1\r\nHost: {address}\r\nAccept: text/event-stream\r\n\r\n"
    )
    .unwrap();
    let events = collect(stream);
    wait_for("the event stream to open", || {
        read(&events).contains("text/event-stream")
    });
    world.reloads = Some(events);
    world.reloads_seen = 0;
}

fn reloads(world: &SiteWorld) -> usize {
    let events = world.reloads.as_ref().expect("no step listens for reloads");
    read(events).matches(RELOAD).count()
}

#[then("a reload event arrives")]
fn reload_arrives(world: &mut SiteWorld) {
    let seen = world.reloads_seen;
    wait_for("a reload event", || reloads(world) > seen);
    world.reloads_seen = reloads(world);
}

#[then(expr = "no reload event arrives within {int} second(s)")]
fn no_reload(world: &mut SiteWorld, seconds: u64) {
    std::thread::sleep(Duration::from_secs(seconds));
    assert_eq!(reloads(world), world.reloads_seen, "a reload event arrived");
}
