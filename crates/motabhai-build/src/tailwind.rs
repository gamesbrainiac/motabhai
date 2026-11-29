//! Tailwind CSS, through its standalone executable.
//!
//! A site opts in with a `[tailwind]` table in `motabhai.toml` that pins a
//! version and names the input stylesheet in `assets/`. The executable is
//! found, in order:
//!
//! 1. on `PATH`, as `tailwindcss`, if `tailwindcss --help` reports the
//!    pinned version;
//! 2. in the per-user cache, where an earlier download put it;
//! 3. by downloading the pinned release from GitHub (or the mirror in
//!    `MOTABHAI_TAILWIND_MIRROR`) into the cache, after checking it against
//!    the release's published `sha256sums.txt`.
//!
//! The cache is `MOTABHAI_CACHE_DIR` if that is set, else the platform's
//! cache directory (`~/Library/Caches/motabhai`, `$XDG_CACHE_HOME/motabhai`
//! or `~/.cache/motabhai`, `%LOCALAPPDATA%\motabhai`).
//!
//! Tailwind compiles a small generated stylesheet in `.motabhai/tailwind/`
//! that imports the input and adds `templates/` and `content/` as sources,
//! so class names typed into content still produce CSS. It runs with that
//! directory as its working directory, so its automatic source detection
//! finds nothing else, in particular not the build output.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use motabhai_core::{Error, Project, Result, TailwindConfig};
use sha2::{Digest, Sha256};

use crate::STATE_DIR;

/// Where releases are downloaded from: `<mirror>/v<version>/<file>`.
pub const DEFAULT_MIRROR: &str = "https://github.com/tailwindlabs/tailwindcss/releases/download";

/// The environment variable that overrides [`DEFAULT_MIRROR`].
pub const MIRROR_VAR: &str = "MOTABHAI_TAILWIND_MIRROR";

/// The environment variable that overrides the cache directory.
pub const CACHE_VAR: &str = "MOTABHAI_CACHE_DIR";

/// How long `serve` waits for `tailwindcss --watch` to write its first
/// output.
const STARTUP: Duration = Duration::from_secs(60);

/// Where to look for the Tailwind CSS executable, and where to get it.
#[derive(Debug, Clone)]
pub struct Tailwind {
    path: Option<OsString>,
    cache_dir: Option<PathBuf>,
    mirror: String,
}

impl Tailwind {
    /// Searches `path` (a `PATH`-style list), caches in `cache_dir`, and
    /// downloads from `mirror`.
    #[must_use]
    pub fn new(
        path: Option<OsString>,
        cache_dir: Option<PathBuf>,
        mirror: impl Into<String>,
    ) -> Self {
        Self {
            path,
            cache_dir,
            mirror: mirror.into(),
        }
    }

    /// Searches `PATH`, and uses the cache and mirror described in the
    /// [module docs](self).
    #[must_use]
    pub fn from_env() -> Self {
        let mirror = std::env::var(MIRROR_VAR)
            .ok()
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| DEFAULT_MIRROR.to_owned());
        Self::new(std::env::var_os("PATH"), default_cache_dir(), mirror)
    }

    /// The executable for `version`, downloading it if need be.
    pub fn executable(&self, version: &str) -> Result<PathBuf> {
        if let Some(found) = self.on_path(version) {
            return Ok(found);
        }
        let asset = asset_name().ok_or_else(|| Error::TailwindUnavailable {
            version: version.to_owned(),
            reason: format!(
                "Tailwind CSS publishes no standalone executable for {} on {}",
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
        })?;
        let cache = self
            .cache_dir
            .as_ref()
            .ok_or_else(|| Error::TailwindUnavailable {
                version: version.to_owned(),
                reason: format!("there is no cache directory to download it into; set {CACHE_VAR}"),
            })?;
        let cached = cache.join("tailwind").join(version).join(&asset);
        if cached.is_file() {
            return Ok(cached);
        }
        self.download(version, &asset, &cached)?;
        Ok(cached)
    }

    /// A `tailwindcss` on the search path that reports `version`.
    fn on_path(&self, version: &str) -> Option<PathBuf> {
        let name = if cfg!(windows) {
            "tailwindcss.exe"
        } else {
            "tailwindcss"
        };
        let path = self.path.as_ref()?;
        std::env::split_paths(path)
            .map(|dir| dir.join(name))
            .filter(|candidate| candidate.is_file())
            .find(|candidate| reported_version(candidate).as_deref() == Some(version))
    }

    fn download(&self, version: &str, asset: &str, to: &Path) -> Result<()> {
        let unavailable = |reason: String| Error::TailwindUnavailable {
            version: version.to_owned(),
            reason,
        };
        let base = format!("{}/v{version}", self.mirror.trim_end_matches('/'));
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(15)))
            .build()
            .into();
        let get = |url: &str| {
            agent
                .get(url)
                .call()
                .map_err(|e| unavailable(format!("downloading {url} failed: {e}")))
        };

        let sums_url = format!("{base}/sha256sums.txt");
        let sums = get(&sums_url)?
            .body_mut()
            .read_to_string()
            .map_err(|e| unavailable(format!("downloading {sums_url} failed: {e}")))?;
        let expected = sums
            .lines()
            .filter_map(|line| line.split_once(char::is_whitespace))
            .find(|(_, name)| name.trim().trim_start_matches("./") == asset)
            .map(|(hash, _)| hash.trim().to_ascii_lowercase())
            .ok_or_else(|| unavailable(format!("{sums_url} lists no checksum for {asset}")))?;

        let dir = to.parent().unwrap_or(to);
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        let partial = dir.join(format!(".{asset}.{}.download", std::process::id()));
        let url = format!("{base}/{asset}");
        eprintln!("downloading Tailwind CSS {version} from {url}");
        let result = (|| {
            let mut reader = get(&url)?.into_body().into_reader();
            let mut file = std::fs::File::create(&partial).map_err(|e| Error::io(&partial, e))?;
            let mut hasher = Sha256::new();
            let mut buffer = vec![0; 64 * 1024];
            loop {
                let n = reader
                    .read(&mut buffer)
                    .map_err(|e| unavailable(format!("downloading {url} failed: {e}")))?;
                if n == 0 {
                    break;
                }
                hasher.update(&buffer[..n]);
                file.write_all(&buffer[..n])
                    .map_err(|e| Error::io(&partial, e))?;
            }
            file.flush().map_err(|e| Error::io(&partial, e))?;
            let actual = hex(&hasher.finalize());
            if actual != expected {
                return Err(Error::TailwindChecksum {
                    version: version.to_owned(),
                    asset: asset.to_owned(),
                });
            }
            make_executable(&partial)?;
            std::fs::rename(&partial, to).map_err(|e| Error::io(to, e))
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&partial);
        }
        result
    }

    /// Runs Tailwind once and returns the CSS it prints.
    pub(crate) fn run(&self, project: &Project, config: &TailwindConfig) -> Result<String> {
        let exe = self.executable(&config.version)?;
        let (dir, input) = prepare(project, config)?;
        let output = Command::new(&exe)
            .arg("--input")
            .arg(&input)
            .arg("--output")
            .arg("-")
            .arg("--cwd")
            .arg(&dir)
            .current_dir(&dir)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| Error::io(&exe, e))?;
        if !output.status.success() {
            return Err(Error::TailwindFailed {
                status: output.status.to_string(),
                output: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            });
        }
        String::from_utf8(output.stdout).map_err(|_| Error::TailwindFailed {
            status: output.status.to_string(),
            output: "it printed something that is not UTF-8 text".to_owned(),
        })
    }
}

/// Lower-case hexadecimal.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// The standalone release file for this platform, such as
/// `tailwindcss-macos-arm64`, if Tailwind CSS publishes one.
#[must_use]
pub fn asset_name() -> Option<String> {
    let musl = cfg!(target_env = "musl")
        || ["/lib/ld-musl-x86_64.so.1", "/lib/ld-musl-aarch64.so.1"]
            .iter()
            .any(|p| Path::new(p).exists());
    let suffix = if musl { "-musl" } else { "" };
    let name = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "macos-arm64".to_owned(),
        ("macos", "x86_64") => "macos-x64".to_owned(),
        ("linux", "x86_64") => format!("linux-x64{suffix}"),
        ("linux", "aarch64") => format!("linux-arm64{suffix}"),
        ("windows", "x86_64") => "windows-x64.exe".to_owned(),
        _ => return None,
    };
    Some(format!("tailwindcss-{name}"))
}

/// The per-user cache directory, if the platform has one.
fn default_cache_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(CACHE_VAR).filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    let var = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library").join("Caches"))
    } else {
        var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|home| home.join(".cache")))
    };
    base.map(|dir| dir.join("motabhai"))
}

/// The version `tailwindcss --help` reports, such as `4.3.5` from its
/// first line, `≈ tailwindcss v4.3.5`.
fn reported_version(exe: &Path) -> Option<String> {
    let output = Command::new(exe)
        .arg("--help")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let start = text.find("tailwindcss v")? + "tailwindcss v".len();
    let version: String = text[start..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        .collect();
    (!version.is_empty()).then_some(version)
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| Error::io(path, e))
}

/// Nothing to do: Windows runs any `.exe`. The same signature as on Unix.
#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)]
fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

/// The directory Tailwind runs in, holding its generated input.
pub(crate) fn work_dir(project: &Project) -> PathBuf {
    project.root().join(STATE_DIR).join("tailwind")
}

/// Writes the generated input and returns (its directory, its path).
fn prepare(project: &Project, config: &TailwindConfig) -> Result<(PathBuf, PathBuf)> {
    let dir = work_dir(project);
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let input = dir.join("input.css");
    // Paths are relative to `.motabhai/tailwind/`, with `/` on every
    // platform, as CSS expects.
    // The input is the theme's when the site has none of its own, and
    // the theme's templates are scanned for class names too.
    let assets = motabhai_render::ASSETS_DIR;
    let templates = motabhai_render::TEMPLATES_DIR;
    let theme = project.theme_path();
    let own_input = project.root().join(assets).join(&config.input).is_file();
    let input_dir = match &theme {
        Some(theme)
            if !own_input
                && project
                    .root()
                    .join(theme)
                    .join(assets)
                    .join(&config.input)
                    .is_file() =>
        {
            format!("{theme}/{assets}")
        }
        _ => assets.to_owned(),
    };
    let theme_source = theme
        .as_ref()
        .map_or_default(|theme| format!("@source \"../../{theme}/{templates}\";\n"));
    let text = format!(
        "/* Generated by motabhai for Tailwind CSS; changes are overwritten. */\n\
         @import \"../../{input_dir}/{}\";\n\
         @source \"../../{templates}\";\n\
         @source \"../../{}\";\n\
         {theme_source}",
        config.input,
        motabhai_core::db::CONTENT_DIR,
    );
    if std::fs::read_to_string(&input).ok().as_deref() != Some(text.as_str()) {
        std::fs::write(&input, text).map_err(|e| Error::io(&input, e))?;
    }
    Ok((dir, input))
}

/// A running `tailwindcss --watch`, for `motabhai serve`. It rewrites
/// [`output`](Self::output) whenever a template, content file or
/// stylesheet changes. It is stopped when dropped, and also stops by
/// itself when this process ends, since its standard input closes.
#[derive(Debug)]
pub struct Watch {
    child: Child,
    output: PathBuf,
    config: TailwindConfig,
}

impl Watch {
    /// Starts Tailwind in watch mode writing to `output`, and waits for its
    /// first output.
    pub fn start(
        tailwind: &Tailwind,
        project: &Project,
        config: &TailwindConfig,
        output: &Path,
    ) -> Result<Self> {
        let exe = tailwind.executable(&config.version)?;
        let (dir, input) = prepare(project, config)?;
        match std::fs::remove_file(output) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(output, e)),
        }
        let child = Command::new(&exe)
            .arg("--input")
            .arg(&input)
            .arg("--output")
            .arg(output)
            .arg("--watch")
            .arg("--cwd")
            .arg(&dir)
            .current_dir(&dir)
            // Tailwind stops watching when its standard input closes.
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| Error::io(&exe, e))?;
        let mut watch = Self {
            child,
            output: output.to_path_buf(),
            config: config.clone(),
        };
        let started = Instant::now();
        loop {
            if std::fs::metadata(output).is_ok_and(|m| m.len() > 0) {
                return Ok(watch);
            }
            if let Ok(Some(status)) = watch.child.try_wait() {
                return Err(Error::TailwindFailed {
                    status: status.to_string(),
                    output: "it stopped before writing any CSS; its own messages are above"
                        .to_owned(),
                });
            }
            if started.elapsed() > STARTUP {
                return Err(Error::TailwindFailed {
                    status: "still running".to_owned(),
                    output: format!("it wrote no CSS within {} seconds", STARTUP.as_secs()),
                });
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The file Tailwind keeps writing.
    #[must_use]
    pub fn output(&self) -> &Path {
        &self.output
    }

    /// Whether this watch was started for `config` and is still running.
    pub fn serves(&mut self, config: &TailwindConfig) -> bool {
        self.config == *config && matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
