//! Running `motabhai serve` and talking to it over HTTP.
//!
//! The server runs as a child process on a free port and is killed when the
//! scenario ends. Requests are plain HTTP/1.1 over a socket, so the steps
//! see exactly what a browser would.

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use cucumber::gherkin::Step;
use cucumber::{then, when};

use super::rows;

use crate::SiteWorld;

/// How long a step waits for the server to do something.
const PATIENCE: Duration = Duration::from_secs(30);

/// A running `motabhai serve`.
#[derive(Debug)]
pub struct Server {
    child: Child,
    /// `127.0.0.1:<port>`.
    pub(super) address: String,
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

impl Server {
    /// Where the server listens, as `127.0.0.1:<port>`.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Stops the server as Ctrl-C in a terminal would, rather than killing
    /// it as dropping it does, and waits for it to exit: SIGTERM, which
    /// `motabhai serve` handles by stopping what it started. On Windows,
    /// where the scenarios are not run, it is killed. Fails the step if it
    /// does not exit in time.
    pub fn terminate(&mut self) -> std::process::ExitStatus {
        #[cfg(unix)]
        {
            let pid = self.child.id().to_string();
            let sent = Command::new("kill").args(["-s", "TERM", &pid]).status();
            assert!(
                sent.is_ok_and(|s| s.success()),
                "could not send SIGTERM to the server"
            );
        }
        #[cfg(not(unix))]
        let _ = self.child.kill();
        let start = Instant::now();
        loop {
            if let Ok(Some(status)) = self.child.try_wait() {
                return status;
            }
            assert!(
                start.elapsed() < PATIENCE,
                "the server did not stop within {PATIENCE:?} of SIGTERM:\n{}",
                read(&self.stderr)
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

pub(super) fn server(world: &SiteWorld) -> &Server {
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
        // The day a page created in a scenario records as its `_created`.
        .env("MOTABHAI_TODAY", "2026-11-30")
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
    pub(super) headers: Vec<(String, String)>,
    pub(super) body: String,
}

#[when(expr = "I request {string}")]
fn request(world: &mut SiteWorld, path: String) {
    let address = server(world).address.clone();
    world.response = Some(get(&address, &path));
}

/// Requests `path` until the response contains `text`, for what the server
/// does in the background, such as a build or a deploy. The last response
/// is kept for the steps after.
#[then(expr = "requesting {string} soon gives {string}")]
fn soon_gives(world: &mut SiteWorld, path: String, text: String) {
    let address = server(world).address.clone();
    let start = Instant::now();
    loop {
        let response = get(&address, &path);
        let found = response.body.contains(&text);
        if found || start.elapsed() >= PATIENCE {
            assert!(
                found,
                "timed out waiting for {text:?} in {path}:\n{}",
                response.body
            );
            world.response = Some(response);
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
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

/// Checks that the last response links to the same stylesheet as the
/// served page at `page`: the one the last build made, whatever its name.
#[then(expr = "the response links to the stylesheet that {string} links to")]
fn same_stylesheet(world: &mut SiteWorld, page: String) {
    let address = server(world).address.clone();
    let html = get(&address, &page).body;
    let marker = "rel=\"stylesheet\" href=\"";
    let at = html
        .find(marker)
        .unwrap_or_else(|| panic!("{page} links to no stylesheet:\n{html}"));
    let rest = &html[at + marker.len()..];
    let link = &html[at..at + marker.len() + rest.find('"').unwrap_or(rest.len())];
    let body = &response(world).body;
    assert!(
        body.contains(link),
        "the response does not have {link:?}:\n{body}"
    );
}

/// Requests the URL that the page at `page` links to (in `href` or `src`)
/// whose path ends with `/<file>`, as a browser loading the page would.
#[when(expr = "I follow the link to {string} on {string}")]
fn follow(world: &mut SiteWorld, file: String, page: String) {
    let address = server(world).address.clone();
    let html = get(&address, &page).body;
    let url = html
        .split(['"', '\''])
        .find(|part| part.starts_with('/') && part.ends_with(&format!("/{file}")))
        .unwrap_or_else(|| panic!("{page} links to no {file}:\n{html}"))
        .to_owned();
    world.response = Some(get(&address, &url));
}

pub(super) fn get(address: &str, path: &str) -> Response {
    send(address, "GET", path, &[], &[])
}

/// Sends one request. `headers` may replace `Host`.
pub(super) fn send(
    address: &str,
    method: &str,
    path: &str,
    headers: &[(&str, String)],
    body: &[u8],
) -> Response {
    let mut stream = TcpStream::connect(address).expect("cannot connect to the server");
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    let mut head = format!("{method} {path} HTTP/1.1\r\n");
    if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
        let _ = write!(head, "Host: {address}\r\n");
    }
    for (name, value) in headers {
        let _ = write!(head, "{name}: {value}\r\n");
    }
    if !body.is_empty() || method == "POST" {
        let _ = write!(head, "Content-Length: {}\r\n", body.len());
    }
    head.push_str("Connection: close\r\n\r\n");
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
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

// Forms.

/// Percent-encodes a form value, as a browser does.
pub(super) fn form_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                out.push(char::from(byte));
            }
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

/// Posts a form with `| name | value |` rows, in order, as a browser
/// would from the admin's own pages.
fn post_form(world: &mut SiteWorld, path: &str, origin: Option<String>, step: Option<&Step>) {
    let address = server(world).address.clone();
    let pairs: Vec<String> = step
        .map_or_default(|step| rows(step, true))
        .into_iter()
        .map(|row| {
            let value = row.get(1).cloned().unwrap_or_default();
            format!("{}={}", form_encode(&row[0]), form_encode(&value))
        })
        .collect();
    let origin = origin.unwrap_or_else(|| format!("http://{address}"));
    let headers = [
        (
            "Content-Type",
            "application/x-www-form-urlencoded".to_owned(),
        ),
        ("Origin", origin),
    ];
    world.response = Some(send(
        &address,
        "POST",
        path,
        &headers,
        pairs.join("&").as_bytes(),
    ));
}

#[when(expr = "I post to {string} with:")]
fn post_with(world: &mut SiteWorld, step: &Step, path: String) {
    post_form(world, &path, None, Some(step));
}

#[when(expr = "I post to {string}")]
fn post_empty(world: &mut SiteWorld, path: String) {
    post_form(world, &path, None, None);
}

#[when(expr = "I post to {string} from the origin {string} with:")]
fn post_from(world: &mut SiteWorld, step: &Step, path: String, origin: String) {
    post_form(world, &path, Some(origin), Some(step));
}

/// Requests `path` with `If-None-Match` set to the last response's `ETag`,
/// as a browser revalidating its cached copy does.
#[when(expr = "I request {string} again with its ETag")]
fn request_with_etag(world: &mut SiteWorld, path: String) {
    let etag = response(world)
        .headers
        .iter()
        .find(|(k, _)| k == "etag")
        .map(|(_, v)| v.clone())
        .expect("the last response has no ETag");
    let address = server(world).address.clone();
    world.response = Some(send(
        &address,
        "GET",
        &path,
        &[("If-None-Match", etag)],
        &[],
    ));
}

#[when(expr = "I request {string} with the host {string}")]
fn request_with_host(world: &mut SiteWorld, path: String, host: String) {
    let address = server(world).address.clone();
    world.response = Some(send(&address, "GET", &path, &[("Host", host)], &[]));
}

/// Uploads one file as the admin's attachment form does.
#[when(expr = "I upload a file named {string} containing {string} to {string}")]
fn upload(world: &mut SiteWorld, name: String, text: String, path: String) {
    let address = server(world).address.clone();
    let boundary = "motabhai-scenario-boundary";
    let body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: application/octet-stream\r\n\r\n{text}\r\n--{boundary}--\r\n"
    );
    let headers = [
        (
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        ),
        ("Origin", format!("http://{address}")),
    ];
    world.response = Some(send(&address, "POST", &path, &headers, body.as_bytes()));
}

pub(super) fn response(world: &SiteWorld) -> &Response {
    world.response.as_ref().expect("no request was made")
}

/// The value of the HTML attribute `name` at its first occurrence in the
/// last response: the text between `<name>="` and the next `"`.
fn attribute(world: &SiteWorld, name: &str) -> Option<String> {
    let body = &response(world).body;
    let start = body.find(&format!("{name}=\""))? + name.len() + 2;
    let end = body[start..].find('"')?;
    Some(body[start..start + end].to_owned())
}

#[when(expr = "I remember the {string} of the response")]
fn remember_attribute(world: &mut SiteWorld, name: String) {
    let value = attribute(world, &name).unwrap_or_else(|| {
        panic!(
            "the response has no {name}=\"...\":\n{}",
            response(world).body
        )
    });
    world.remembered.insert(name, value);
}

#[then(expr = "the {string} of the response is the same as remembered")]
fn attribute_is_remembered(world: &mut SiteWorld, name: String) {
    let remembered = world.remembered.get(&name).cloned();
    assert!(remembered.is_some(), "nothing was remembered for {name}");
    assert_eq!(attribute(world, &name), remembered, "{name} differs");
}

#[then(expr = "the {string} of the response is different from the one remembered")]
fn attribute_differs(world: &mut SiteWorld, name: String) {
    let remembered = world.remembered.get(&name).cloned();
    assert!(remembered.is_some(), "nothing was remembered for {name}");
    let now = attribute(world, &name);
    assert!(now.is_some(), "the response has no {name}");
    assert_ne!(now, remembered, "{name} is the same");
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

#[then(expr = "the response lists {string} before {string}")]
fn body_orders(world: &mut SiteWorld, first: String, second: String) {
    let body = &response(world).body;
    let at = |text: &str| {
        body.find(text)
            .unwrap_or_else(|| panic!("{text:?} not in:\n{body}"))
    };
    assert!(
        at(&first) < at(&second),
        "{first:?} does not come before {second:?} in:\n{body}"
    );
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

// Build status events.

/// Opens the admin's build status stream, and waits until it is connected.
#[when("I listen for build status events")]
fn listen_status(world: &mut SiteWorld) {
    let address = server(world).address.clone();
    let mut stream = TcpStream::connect(&address).expect("cannot connect to the server");
    write!(
        stream,
        "GET /admin/events HTTP/1.1\r\nHost: {address}\r\nAccept: text/event-stream\r\n\r\n"
    )
    .unwrap();
    let events = collect(stream);
    wait_for("the status stream to open", || {
        read(&events).contains("text/event-stream")
    });
    world.statuses = Some(events);
    world.statuses_seen = 0;
}

fn statuses(world: &SiteWorld) -> String {
    read(
        world
            .statuses
            .as_ref()
            .expect("no step listens for build status events"),
    )
}

/// Waits for `text` in the events after those earlier steps matched.
#[then(expr = "a build status event soon says {string}")]
fn status_says(world: &mut SiteWorld, text: String) {
    let seen = world.statuses_seen;
    wait_for(&format!("a build status event saying {text:?}"), || {
        statuses(world)[seen..].contains(&text)
    });
    let all = statuses(world);
    world.statuses_seen = seen + all[seen..].find(&text).unwrap() + text.len();
}

#[then(expr = "the build status events say {string}")]
fn statuses_say(world: &mut SiteWorld, text: String) {
    let all = statuses(world);
    assert!(all.contains(&text), "{text:?} not in:\n{all}");
}
