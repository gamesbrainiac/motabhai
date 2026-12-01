//! A stand-in for Tailwind CSS, and the places motabhai finds it.
//!
//! Scenarios never run the real Tailwind or touch the network. Each one
//! gets its own tools directory with a `bin/` that is the only `PATH`
//! motabhai searches (besides the system directories the stand-in needs),
//! its own cache, and a download mirror that refuses connections unless a
//! step starts a download server.
//!
//! The stand-in is a shell script. Like Tailwind, it reports its version
//! with `--help`, reads the `@import` and `@source` lines of its input, and
//! prints the imported stylesheet with `@import "tailwindcss";` replaced by
//! one rule per class name found in `class="..."` attributes under the
//! sources: `.flex { --fake-tailwind: 1; }`. With `--watch` it rewrites its
//! output whenever that changes, until its parent process ends. A
//! stylesheet containing `@fail` makes it fail. Every run is logged, so
//! scenarios can count them.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use cucumber::{given, then};
use motabhai_build::Tailwind;
use sha2::{Digest, Sha256};

use crate::SiteWorld;

/// Variables of the test's own environment that `motabhai` processes do not
/// inherit: git's, which would point it at another repository or identity,
/// and credentials.
pub const CLEARED_VARS: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_AUTHOR_NAME",
    "GIT_AUTHOR_EMAIL",
    "GIT_COMMITTER_NAME",
    "GIT_COMMITTER_EMAIL",
    "EMAIL",
    "AWS_ACCESS_KEY_ID",
    "AWS_SECRET_ACCESS_KEY",
    "AWS_SESSION_TOKEN",
    "AWS_PROFILE",
];

/// A mirror nothing listens on, so a download fails at once.
const OFFLINE: &str = "http://127.0.0.1:9";

/// One scenario's tools directory.
#[derive(Debug)]
pub struct Tools {
    dir: tempfile::TempDir,
    mirror: String,
    /// Whether `PATH` leaves out the system directories, so programs such
    /// as `rsync` are not found.
    pub bare_path: bool,
    /// The S3 access key and secret a `motabhai` process gets, if any.
    pub aws: Option<(String, String)>,
    /// Further variables a `motabhai` process gets, such as the shortened
    /// Jupyter timings of `jupyter.rs`.
    pub extra: Vec<(&'static str, std::ffi::OsString)>,
}

impl Tools {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("could not create a temporary directory");
        std::fs::create_dir_all(dir.path().join("bin")).unwrap();
        std::fs::write(dir.path().join("gitconfig"), "").unwrap();
        Self {
            dir,
            mirror: OFFLINE.to_owned(),
            bare_path: false,
            aws: None,
            extra: Vec::new(),
        }
    }

    /// An empty git config, standing in for the user's own, so that git
    /// behaves the same for everyone and has no identity configured.
    pub fn git_config(&self) -> PathBuf {
        self.dir.path().join("gitconfig")
    }

    fn bin(&self) -> PathBuf {
        self.dir.path().join("bin")
    }

    pub fn cache(&self) -> PathBuf {
        self.dir.path().join("cache")
    }

    fn log(&self) -> PathBuf {
        self.dir.path().join("tailwind.log")
    }

    /// `bin/`, then the directories the stand-in's commands live in.
    pub fn path(&self) -> std::ffi::OsString {
        if self.bare_path {
            return self.bin().into();
        }
        std::env::join_paths([self.bin(), "/usr/bin".into(), "/bin".into()]).unwrap()
    }

    /// The environment a `motabhai` process gets, on top of this one with
    /// [`CLEARED_VARS`] removed.
    pub fn env(&self) -> Vec<(&'static str, std::ffi::OsString)> {
        let mut env = vec![
            ("PATH", self.path()),
            (motabhai_build::tailwind::CACHE_VAR, self.cache().into()),
            (
                motabhai_build::tailwind::MIRROR_VAR,
                self.mirror.clone().into(),
            ),
            ("GIT_CONFIG_GLOBAL", self.git_config().into()),
            ("GIT_CONFIG_NOSYSTEM", "1".into()),
        ];
        if let Some((key, secret)) = &self.aws {
            env.push(("AWS_ACCESS_KEY_ID", key.into()));
            env.push(("AWS_SECRET_ACCESS_KEY", secret.into()));
        }
        env.extend(self.extra.iter().cloned());
        env
    }
}

impl SiteWorld {
    pub(crate) fn tools(&mut self) -> &mut Tools {
        self.tools.get_or_insert_with(Tools::new)
    }

    /// Where builds in this scenario look for Tailwind.
    pub(crate) fn tailwind(&mut self) -> Tailwind {
        let tools = self.tools();
        Tailwind::new(
            Some(tools.path()),
            Some(tools.cache()),
            tools.mirror.clone(),
        )
    }
}

/// The stand-in for Tailwind `version`, logging to `log`.
fn fake(version: &str, log: &Path) -> String {
    format!(
        r#"#!/bin/sh
# A stand-in for the Tailwind CSS standalone executable; see
# crates/motabhai/tests/bdd/steps/tailwind.rs.
case "$1" in --help) echo "≈ tailwindcss v{version}"; exit 0;; esac
input= output=- watch=
while [ $# -gt 0 ]; do
  case "$1" in
    -i|--input) input=$2; shift;;
    -o|--output) output=$2; shift;;
    -w|--watch) watch=1;;
    --cwd) shift;;
  esac
  shift
done
echo "run $*" >> '{log}'
dir=$(dirname "$input")
generate() {{
  css=$(sed -n 's/^@import "\(.*\)";$/\1/p' "$input")
  if grep -q '@fail' "$dir/$css"; then
    echo "Error: the stylesheet asked to fail" >&2
    return 1
  fi
  grep -v '^@import "tailwindcss";' "$dir/$css"
  for source in $(sed -n 's/^@source "\(.*\)";$/\1/p' "$input"); do
    grep -rhoE 'class="[^"]*"' "$dir/$source" 2>/dev/null
  done | sed 's/^class="//; s/"$//' | tr ' ' '\n' | grep -E '^[a-z0-9-]+$' | sort -u |
  while read -r class; do
    echo ".$class {{ --fake-tailwind: 1; }}"
  done
}}
if [ -z "$watch" ]; then
  if [ "$output" = - ]; then generate; else generate > "$output"; fi
  exit
fi
last=
while kill -0 $PPID 2>/dev/null; do
  if css=$(generate) && [ "$css" != "$last" ]; then
    printf '%s\n' "$css" > "$output.tmp" && mv "$output.tmp" "$output"
    last=$css
  fi
  sleep 0.1
done
"#,
        log = log.display()
    )
}

fn install(file: &Path, script: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn cached(tools: &Tools, version: &str) -> PathBuf {
    let asset = motabhai_build::tailwind::asset_name().expect("a platform Tailwind supports");
    tools.cache().join("tailwind").join(version).join(asset)
}

#[given(expr = "Tailwind CSS {word} is on the PATH")]
fn on_path(world: &mut SiteWorld, version: String) {
    let tools = world.tools();
    let script = fake(&version, &tools.log());
    install(&tools.bin().join("tailwindcss"), &script);
}

#[given(expr = "Tailwind CSS {word} is in the cache")]
fn in_cache(world: &mut SiteWorld, version: String) {
    let tools = world.tools();
    let script = fake(&version, &tools.log());
    install(&cached(tools, &version), &script);
}

/// Serves `/v<version>/<asset>` and `/v<version>/sha256sums.txt` over HTTP
/// on a free port, until the test process ends.
fn serve_release(world: &mut SiteWorld, version: &str, wrong_checksum: bool) {
    let tools = world.tools();
    let asset = motabhai_build::tailwind::asset_name().expect("a platform Tailwind supports");
    let binary = fake(version, &tools.log()).into_bytes();
    let digest = Sha256::digest(if wrong_checksum {
        b"other".as_slice()
    } else {
        &binary
    })
    .iter()
    .fold(String::new(), |mut hex, b| {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
        hex
    });
    let sums = format!("{digest}  ./{asset}\n0000  ./tailwindcss-other-platform\n");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    tools.mirror = format!("http://{}", listener.local_addr().unwrap());
    let prefix = format!("/v{version}/");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            if reader.read_line(&mut request).is_err() {
                continue;
            }
            let mut header = String::new();
            while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                header.clear();
            }
            let path = request.split(' ').nth(1).unwrap_or_default();
            let body: Option<&[u8]> = match path.strip_prefix(&prefix) {
                Some("sha256sums.txt") => Some(sums.as_bytes()),
                Some(name) if name == asset => Some(&binary),
                _ => None,
            };
            let (status, body) = match body {
                Some(body) => ("200 OK", body),
                None => ("404 Not Found", b"not found".as_slice()),
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(body);
        }
    });
}

#[given(expr = "Tailwind CSS {word} can be downloaded")]
fn downloadable(world: &mut SiteWorld, version: String) {
    serve_release(world, &version, false);
}

#[given(expr = "Tailwind CSS {word} can be downloaded with the wrong checksum")]
fn downloadable_wrong(world: &mut SiteWorld, version: String) {
    serve_release(world, &version, true);
}

#[then(expr = "Tailwind CSS {word} is in the cache")]
fn is_cached(world: &mut SiteWorld, version: String) {
    let file = cached(world.tools(), &version);
    assert!(file.is_file(), "{} is not in the cache", file.display());
}

#[then("the cache is empty")]
fn cache_empty(world: &mut SiteWorld) {
    // Dot-files too: a partial download is one.
    fn files(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if entry.path().is_dir() {
                files(&entry.path(), found);
            } else {
                found.push(entry.path());
            }
        }
    }
    let mut found = Vec::new();
    files(&world.tools().cache(), &mut found);
    assert!(found.is_empty(), "the cache holds {found:?}");
}

#[then(expr = "Tailwind CSS ran {int} time(s)")]
fn ran(world: &mut SiteWorld, times: usize) {
    let log = std::fs::read_to_string(world.tools().log()).unwrap_or_default();
    assert_eq!(log.lines().count(), times, "Tailwind runs:\n{log}");
}
