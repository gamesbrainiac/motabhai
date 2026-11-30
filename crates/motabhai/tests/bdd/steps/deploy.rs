//! Deploy targets: git repositories, rsync and a stand-in S3 server.
//!
//! Git steps run the real `git` on repositories inside the site directory,
//! with an empty git config standing in for the user's. The S3 server is a
//! small in-memory stand-in for the parts of the S3 API that deploys use:
//! listing a bucket (two keys a page, so continuation is exercised),
//! putting and deleting objects. It checks that each request is signed
//! with the expected access key, region and payload hash, but cannot check
//! the signature itself; the unit tests in `motabhai-deploy` compare that
//! with AWS's published example.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use md5::Md5;
use sha2::{Digest, Sha256};

use super::{column, docstring, rows};
use crate::SiteWorld;

/// The access key the stand-in S3 server accepts.
const ACCESS_KEY: &str = "AKIDMOTABHAITEST";

// Git.

/// Runs git with the scenario's empty config, panicking if it fails.
fn git(world: &mut SiteWorld, dir: &Path, args: &[&str]) -> String {
    let config = world.tools().git_config();
    let mut command = Command::new("git");
    for var in super::tailwind::CLEARED_VARS {
        command.env_remove(var);
    }
    let output = command
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", config)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Someone")
        .env("GIT_AUTHOR_EMAIL", "someone@example.com")
        .env("GIT_COMMITTER_NAME", "Someone")
        .env("GIT_COMMITTER_EMAIL", "someone@example.com")
        .output()
        .expect("git should be installed");
    assert!(
        output.status.success(),
        "git {} failed:\n{}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[given(expr = "an empty git repository {string}")]
fn empty_repository(world: &mut SiteWorld, name: String) {
    let root = world.root();
    git(world, &root, &["init", "--quiet", "--bare", &name]);
}

fn make_repository(world: &mut SiteWorld, dir: &str, remote: &str, url: &str) {
    let root = world.root();
    let dir = root.join(dir);
    let url = root.join(url).to_string_lossy().into_owned();
    git(world, &dir, &["init", "--quiet"]);
    git(world, &dir, &["remote", "add", remote, &url]);
}

#[given(expr = "the site is a git repository whose remote {string} is {string}")]
fn site_repository(world: &mut SiteWorld, remote: String, url: String) {
    make_repository(world, ".", &remote, &url);
}

#[when(expr = "the site directory {string} is a git repository whose remote {string} is {string}")]
fn dir_repository(world: &mut SiteWorld, dir: String, remote: String, url: String) {
    make_repository(world, &dir, &remote, &url);
}

/// Makes the site a repository on the branch `main` with every file in
/// one commit.
#[given(expr = "the site is a git repository with everything committed as {string}")]
fn site_committed(world: &mut SiteWorld, message: String) {
    let root = world.root();
    git(world, &root, &["init", "--quiet", "--initial-branch=main"]);
    git(world, &root, &["add", "--all"]);
    git(world, &root, &["commit", "--quiet", "-m", &message]);
}

#[when(expr = "someone else pushes the file {string} to the branch {string} of {string}")]
fn push_elsewhere(world: &mut SiteWorld, file: String, branch: String, repository: String) {
    let clone = tempfile::tempdir().unwrap();
    let url = world.root().join(repository).to_string_lossy().into_owned();
    let dir = clone.path().to_path_buf();
    git(
        world,
        &dir,
        &["clone", "--quiet", "--branch", &branch, &url, "."],
    );
    std::fs::write(dir.join(&file), "Someone else's file.\n").unwrap();
    git(world, &dir, &["add", &file]);
    git(world, &dir, &["commit", "--quiet", "-m", "Add a file"]);
    git(world, &dir, &["push", "--quiet", "origin", &branch]);
}

#[then(expr = "the branch {string} of {string} has the files:")]
fn branch_files(world: &mut SiteWorld, step: &Step, branch: String, repository: String) {
    let dir = world.root().join(repository);
    let listed = git(world, &dir, &["ls-tree", "-r", "--name-only", &branch]);
    let actual: Vec<&str> = listed.lines().collect();
    assert_eq!(actual, column(step), "files on {branch}");
}

#[then(expr = "the file {string} on the branch {string} of {string} contains {string}")]
fn branch_file_contains(
    world: &mut SiteWorld,
    file: String,
    branch: String,
    repository: String,
    text: String,
) {
    let dir = world.root().join(repository);
    let actual = git(world, &dir, &["show", &format!("{branch}:{file}")]);
    assert!(actual.contains(&text), "{text:?} not in {file}:\n{actual}");
}

#[then(regex = r#"^the branch "([^"]*)" of "([^"]*)" has (\d+) commits?$"#)]
fn branch_commits(world: &mut SiteWorld, branch: String, repository: String, count: usize) {
    let dir = world.root().join(repository);
    let actual = git(world, &dir, &["rev-list", "--count", &branch]);
    assert_eq!(actual.trim(), count.to_string(), "commits on {branch}");
}

#[then(expr = "there is no branch {string} in {string}")]
fn no_branch(world: &mut SiteWorld, branch: String, repository: String) {
    let dir = world.root().join(repository);
    let listed = git(world, &dir, &["branch", "--list", &branch]);
    assert!(listed.trim().is_empty(), "{branch} exists");
}

// rsync.

#[given("rsync is not on the PATH")]
fn no_rsync(world: &mut SiteWorld) {
    world.tools().bare_path = true;
}

/// Leaves the server only the scenario's own tools, without git.
#[given("git is not on the PATH")]
fn no_git(world: &mut SiteWorld) {
    world.tools().bare_path = true;
}

// S3.

/// A running stand-in S3 server.
#[derive(Debug)]
pub struct S3 {
    endpoint: String,
    state: Arc<Mutex<Buckets>>,
}

type Buckets = BTreeMap<String, BTreeMap<String, Object>>;

#[derive(Debug, Clone)]
struct Object {
    body: Vec<u8>,
    content_type: String,
    etag: String,
}

impl Object {
    fn new(body: Vec<u8>, content_type: String) -> Self {
        let etag = hex(&Md5::digest(&body));
        Self {
            body,
            content_type,
            etag,
        }
    }
}

impl SiteWorld {
    fn s3(&self) -> &S3 {
        self.s3.as_ref().expect("no local S3 server was started")
    }
}

#[given(expr = "a local S3 server with the bucket {string}")]
fn s3_server(world: &mut SiteWorld, bucket: String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let state = Arc::new(Mutex::new(BTreeMap::from([(bucket, BTreeMap::new())])));
    let shared = Arc::clone(&state);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let state = Arc::clone(&shared);
            std::thread::spawn(move || serve(stream, &state));
        }
    });
    world.s3 = Some(S3 { endpoint, state });
}

#[given(expr = "the bucket {string} has the object {string}")]
fn put_object(world: &mut SiteWorld, bucket: String, key: String) {
    let mut state = world.s3().state.lock().unwrap();
    state.get_mut(&bucket).expect("no such bucket").insert(
        key,
        Object::new(b"Old.\n".to_vec(), "text/html; charset=utf-8".to_owned()),
    );
}

#[given("the S3 credentials are set")]
fn credentials(world: &mut SiteWorld) {
    world.tools().aws = Some((ACCESS_KEY.to_owned(), "secret".to_owned()));
}

#[given("the S3 credentials are not set")]
fn no_credentials(world: &mut SiteWorld) {
    world.tools().aws = None;
}

#[given("the S3 credentials are wrong")]
fn wrong_credentials(world: &mut SiteWorld) {
    world.tools().aws = Some(("AKIDSOMEONEELSE".to_owned(), "secret".to_owned()));
}

fn add_target(world: &mut SiteWorld, name: &str, bucket: &str, extra: &str) {
    let endpoint = world.s3().endpoint.clone();
    let config = world.root().join("motabhai.toml");
    let mut text = std::fs::read_to_string(&config).unwrap();
    let _ = write!(
        text,
        "\n[deploy.{name}]\ntype = \"s3\"\nbucket = \"{bucket}\"\nendpoint = \"{endpoint}\"\n{extra}\n"
    );
    std::fs::write(config, text).unwrap();
}

#[given(expr = "the deploy target {string} uses the bucket {string} on the local S3 server")]
fn s3_target(world: &mut SiteWorld, name: String, bucket: String) {
    add_target(world, &name, &bucket, "");
}

#[given(expr = "the deploy target {string} uses the bucket {string} on the local S3 server with:")]
fn s3_target_with(world: &mut SiteWorld, step: &Step, name: String, bucket: String) {
    add_target(world, &name, &bucket, &docstring(step));
}

#[then(expr = "the bucket {string} has the objects:")]
fn bucket_objects(world: &mut SiteWorld, step: &Step, bucket: String) {
    let state = world.s3().state.lock().unwrap();
    let actual: Vec<Vec<String>> = state[&bucket]
        .iter()
        .map(|(key, object)| vec![key.clone(), object.content_type.clone()])
        .collect();
    assert_eq!(actual, rows(step, true), "objects in {bucket}");
}

#[then(expr = "the bucket {string} has the object {string}")]
fn has_object(world: &mut SiteWorld, bucket: String, key: String) {
    let state = world.s3().state.lock().unwrap();
    assert!(state[&bucket].contains_key(&key), "no {key} in {bucket}");
}

#[then(expr = "the object {string} in the bucket {string} contains {string}")]
fn object_contains(world: &mut SiteWorld, key: String, bucket: String, text: String) {
    let state = world.s3().state.lock().unwrap();
    let object = state[&bucket]
        .get(&key)
        .unwrap_or_else(|| panic!("no {key} in {bucket}: {:?}", state[&bucket].keys()));
    let body = String::from_utf8_lossy(&object.body);
    assert!(body.contains(&text), "{text:?} not in {key}:\n{body}");
}

/// Answers the requests of one connection until the client closes it.
fn serve(stream: TcpStream, state: &Mutex<Buckets>) {
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let mut parts = line.split_whitespace();
        let method = parts.next().unwrap_or_default().to_owned();
        let target = parts.next().unwrap_or_default().to_owned();
        let mut headers = BTreeMap::new();
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).unwrap();
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
            }
        }
        let length = headers
            .get("content-length")
            .map_or(0, |l| l.parse().unwrap());
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let (status, response) = answer(&method, &target, &headers, body, state);
        let reason = if status < 300 { "OK" } else { "Error" };
        write!(
            writer,
            "HTTP/1.1 {status} {reason}\r\ncontent-type: application/xml\r\ncontent-length: {}\r\n\r\n{response}",
            response.len()
        )
        .unwrap();
        writer.flush().unwrap();
    }
}

fn error(status: u16, code: &str) -> (u16, String) {
    (
        status,
        format!(
            "<?xml version=\"1.0\"?><Error><Code>{code}</Code><Message>The stand-in refused this.</Message></Error>"
        ),
    )
}

fn answer(
    method: &str,
    target: &str,
    headers: &BTreeMap<String, String>,
    body: Vec<u8>,
    state: &Mutex<Buckets>,
) -> (u16, String) {
    let authorization = headers.get("authorization").map_or("", String::as_str);
    let Some(credential) = authorization.strip_prefix("AWS4-HMAC-SHA256 Credential=") else {
        return error(403, "AccessDenied");
    };
    let (key, scope) = credential.split_once('/').unwrap_or_default();
    if key != ACCESS_KEY {
        return error(403, "InvalidAccessKeyId");
    }
    if !scope.contains("/us-east-1/s3/aws4_request,")
        || !authorization.contains("SignedHeaders=host;x-amz-content-sha256;x-amz-date,")
        || !headers.contains_key("x-amz-date")
    {
        return error(403, "SignatureDoesNotMatch");
    }
    if headers.get("x-amz-content-sha256") != Some(&hex(&Sha256::digest(&body))) {
        return error(400, "XAmzContentSHA256Mismatch");
    }

    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let path = path.strip_prefix('/').unwrap_or(path);
    let (bucket, key) = path.split_once('/').unwrap_or((path, ""));
    let key = decode(key);
    let mut state = state.lock().unwrap();
    let Some(objects) = state.get_mut(bucket) else {
        return error(404, "NoSuchBucket");
    };
    match method {
        "GET" if key.is_empty() => {
            let query: BTreeMap<String, String> = query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .map(|(k, v)| (decode(k), decode(v)))
                .collect();
            if query.get("list-type").map(String::as_str) != Some("2") {
                return error(400, "InvalidRequest");
            }
            let prefix = query.get("prefix").cloned().unwrap_or_default();
            let after = query.get("continuation-token").cloned().unwrap_or_default();
            let keys: Vec<&String> = objects
                .keys()
                .filter(|k| k.starts_with(&prefix) && **k > after)
                .collect();
            let page = &keys[..keys.len().min(2)];
            let mut xml = String::from("<?xml version=\"1.0\"?><ListBucketResult>");
            for key in page {
                let _ = write!(
                    xml,
                    "<Contents><Key>{}</Key><ETag>&quot;{}&quot;</ETag></Contents>",
                    escape(key),
                    objects[*key].etag
                );
            }
            let truncated = keys.len() > page.len();
            let _ = write!(xml, "<IsTruncated>{truncated}</IsTruncated>");
            if truncated {
                let _ = write!(
                    xml,
                    "<NextContinuationToken>{}</NextContinuationToken>",
                    escape(page.last().unwrap())
                );
            }
            xml.push_str("</ListBucketResult>");
            (200, xml)
        }
        "PUT" if !key.is_empty() => {
            let content_type = headers.get("content-type").cloned().unwrap_or_default();
            objects.insert(key, Object::new(body, content_type));
            (200, String::new())
        }
        "DELETE" if !key.is_empty() => {
            objects.remove(&key);
            (204, String::new())
        }
        _ => error(405, "MethodNotAllowed"),
    }
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&text[i + 1..i + 3], 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}
