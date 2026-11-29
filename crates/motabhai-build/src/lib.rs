//! Builds: every artifact of a project, written to the output directory,
//! redoing only what changed since the last build.
//!
//! An [`Artifact`] is one source and the output files it produces: a page
//! from a record, a copied attachment, or a copied file from `assets/`.
//!
//! A build plans every artifact, then compares each with the build state
//! (see [`state_path`]): an artifact is rebuilt if it is new, its outputs
//! moved or are missing, or any input it was built from now hashes
//! differently. Those are rendered in parallel, in memory, and only if all
//! of them succeed is anything written. A failed build therefore leaves the
//! previous output and state untouched. Output files that no artifact
//! produces any more are removed, so the output directory always holds
//! exactly what a clean build would.
//!
//! Every [`Built`] artifact keeps the [`Dependency`] set it was made from,
//! whether it was rebuilt this time or not.

mod hash;
mod state;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use motabhai_core::db::CONTENT_DIR;
use motabhai_core::model::MODELS_DIR;
use motabhai_core::{Database, Error, Project, Result};
pub use motabhai_render::Dependency;
use motabhai_render::{ASSETS_DIR, DATABAGS_DIR, Renderer, TEMPLATES_DIR};
use rayon::prelude::*;

use crate::hash::{Hash, Inputs};
use crate::state::{Fresh, State, Stored};

/// The default output directory, relative to the project root.
pub const OUTPUT_DIR: &str = "public";

/// The directory holding build state, relative to the project root.
pub const STATE_DIR: &str = ".motabhai";

/// The directories a build reads, relative to the project root. With
/// `motabhai.toml`, they are everything a build depends on.
pub const INPUT_DIRS: [&str; 5] = [
    CONTENT_DIR,
    TEMPLATES_DIR,
    ASSETS_DIR,
    MODELS_DIR,
    DATABAGS_DIR,
];

/// The directories a build reads or keeps state in, which the output
/// directory must stay out of.
const SOURCE_DIRS: [&str; 6] = [
    INPUT_DIRS[0],
    INPUT_DIRS[1],
    INPUT_DIRS[2],
    INPUT_DIRS[3],
    INPUT_DIRS[4],
    STATE_DIR,
];

/// Where an artifact comes from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Source {
    /// A record rendered with its template, by content path.
    Page(String),
    /// An attachment copied beside its record's page, by content path.
    Attachment(String),
    /// A file copied from `assets/`, by its path there.
    Asset(String),
}

impl Source {
    /// The key the build state stores this source under.
    fn key(&self) -> String {
        match self {
            Self::Page(path) => format!("page {path}"),
            Self::Attachment(path) => format!("attachment {path}"),
            Self::Asset(path) => format!("asset {path}"),
        }
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Page(path) | Self::Attachment(path) => f.write_str(path),
            Self::Asset(path) => write!(f, "{ASSETS_DIR}/{path}"),
        }
    }
}

/// A source and the files it produces, as `/`-separated paths relative to
/// the output directory. Every artifact has one output for now; image
/// thumbnails (phase 4) will add more.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Artifact {
    /// What the outputs are made from.
    pub source: Source,
    /// The output files.
    pub outputs: Vec<String>,
}

/// An artifact of a build, and everything it was built from.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Built {
    /// The artifact.
    pub artifact: Artifact,
    /// Its inputs.
    pub inputs: BTreeSet<Dependency>,
    /// Whether this build made it. `false` means the output from an earlier
    /// build was up to date and was kept.
    pub rebuilt: bool,
}

/// The result of a build.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Build {
    /// The directory the build wrote to.
    pub output_dir: PathBuf,
    /// Every artifact, pages first, then attachments, then assets.
    pub artifacts: Vec<Built>,
    /// Files removed from the output directory because nothing produces
    /// them any more, as sorted `/`-separated paths relative to it.
    pub removed: Vec<String>,
}

impl Build {
    /// The artifact that produced `output`, a path relative to the output
    /// directory such as `blog/index.html`.
    #[must_use]
    pub fn by_output(&self, output: &str) -> Option<&Built> {
        self.artifacts
            .iter()
            .find(|b| b.artifact.outputs.iter().any(|o| o == output))
    }

    /// The artifacts this build made, as opposed to kept.
    pub fn rebuilt(&self) -> impl Iterator<Item = &Built> {
        self.artifacts.iter().filter(|b| b.rebuilt)
    }

    /// How many artifacts came from pages, attachments and assets.
    #[must_use]
    pub fn counts(&self) -> (usize, usize, usize) {
        let count = |f: fn(&Source) -> bool| {
            self.artifacts
                .iter()
                .filter(|b| f(&b.artifact.source))
                .count()
        };
        (
            count(|s| matches!(s, Source::Page(_))),
            count(|s| matches!(s, Source::Attachment(_))),
            count(|s| matches!(s, Source::Asset(_))),
        )
    }
}

/// Where the build state for `output_dir` is kept: a file in `.motabhai/`
/// in the project, named after the output directory's absolute path, so
/// that each output directory has its own.
#[must_use]
pub fn state_path(project: &Project, output_dir: &Path) -> PathBuf {
    let out = resolve(output_dir);
    let hash = blake3::hash(out.to_string_lossy().as_bytes()).to_hex();
    project
        .root()
        .join(STATE_DIR)
        .join(format!("build-{}.sqlite", &hash[..16]))
}

/// Loads `project` and brings `output_dir` up to date, keeping the build
/// state in the default place ([`state_path`]).
pub fn build(project: &Project, output_dir: &Path) -> Result<Build> {
    build_with_state(project, output_dir, &state_path(project, output_dir))
}

/// Loads `project` and brings `output_dir` up to date, with the build state
/// in the file `state_file`.
pub fn build_with_state(project: &Project, output_dir: &Path, state_file: &Path) -> Result<Build> {
    check_output_dir(project, output_dir)?;
    let db = Arc::new(Database::load(project)?);
    let renderer = Renderer::new(project, db)?;
    let db = renderer.database();
    let artifacts = artifacts(project, db)?;

    let mut state = State::open(state_file)?;
    let fingerprint = hash::fingerprint(project.root());
    let stored = if state.fingerprint()? == Some(fingerprint) {
        state.load()?
    } else {
        HashMap::new()
    };
    let inputs = Inputs::new(project.root(), &renderer);

    // `Some(inputs)` for each artifact that is up to date.
    let kept: Vec<Option<BTreeSet<Dependency>>> = artifacts
        .par_iter()
        .map(|a| up_to_date(a, stored.get(&a.source.key()), &inputs, output_dir))
        .collect();

    let results: Vec<Option<Result<Produced>>> = artifacts
        .par_iter()
        .zip(&kept)
        .map(|(artifact, kept)| {
            kept.is_none()
                .then(|| produce(&renderer, db, project, artifact))
        })
        .collect();
    let mut produced = Vec::with_capacity(results.len());
    let mut errors = Vec::new();
    for result in results {
        match result {
            None => produced.push(None),
            Some(Ok(ok)) => produced.push(Some(ok)),
            Some(Err(e)) => errors.extend(e.into_list()),
        }
    }
    Error::from_many(dedupe(errors))?;

    let planned: HashSet<&str> = artifacts
        .iter()
        .flat_map(|a| a.outputs.iter().map(String::as_str))
        .collect();
    let removed = prune(output_dir, &planned)?;
    std::fs::create_dir_all(output_dir).map_err(|e| Error::io(output_dir, e))?;

    let written: Vec<Option<Result<Hashed>>> = artifacts
        .par_iter()
        .zip(&produced)
        .map(|(artifact, produced)| {
            let (content, deps) = produced.as_ref()?;
            Some(write(output_dir, artifact, content, deps, &inputs))
        })
        .collect();
    let mut fresh = Vec::new();
    let mut errors = Vec::new();
    for (artifact, written) in artifacts.iter().zip(written) {
        match written {
            None => {}
            Some(Ok(inputs)) => fresh.push(Fresh {
                source: artifact.source.key(),
                outputs: &artifact.outputs,
                inputs,
            }),
            Some(Err(e)) => errors.push(e),
        }
    }
    Error::from_many(errors)?;

    let sources: Vec<String> = artifacts.iter().map(|a| a.source.key()).collect();
    state.save(&fingerprint, &sources, &fresh)?;
    drop(fresh);

    Ok(Build {
        output_dir: output_dir.to_path_buf(),
        artifacts: artifacts
            .into_iter()
            .zip(kept.into_iter().zip(produced))
            .map(|(artifact, (kept, produced))| match (kept, produced) {
                (Some(inputs), _) => Built {
                    artifact,
                    inputs,
                    rebuilt: false,
                },
                (None, produced) => Built {
                    artifact,
                    inputs: produced.map_or_default(|(_, inputs)| inputs),
                    rebuilt: true,
                },
            })
            .collect(),
        removed,
    })
}

/// The inputs of `artifact` if what the last build stored for it is still
/// current: the same outputs, all of them still on disk, and every input
/// hashing as it did then.
fn up_to_date(
    artifact: &Artifact,
    stored: Option<&Stored>,
    inputs: &Inputs,
    output_dir: &Path,
) -> Option<BTreeSet<Dependency>> {
    let stored = stored?;
    let list = stored.inputs.as_ref()?;
    let current = stored.outputs == artifact.outputs
        && artifact
            .outputs
            .iter()
            .all(|o| output_dir.join(o).is_file())
        && list.iter().all(|(d, hash)| inputs.hash(d) == *hash);
    current.then(|| list.iter().map(|(d, _)| d.clone()).collect())
}

/// What [`clean`] removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Cleaned {
    /// Whether there was an output directory to remove.
    pub output: bool,
    /// Whether there was build state for it to remove.
    pub state: bool,
}

/// Removes the output directory and its build state.
pub fn clean(project: &Project, output_dir: &Path) -> Result<Cleaned> {
    check_output_dir(project, output_dir)?;
    let state_file = state_path(project, output_dir);
    let state = state_file.exists();
    if state {
        std::fs::remove_file(&state_file).map_err(|e| Error::io(&state_file, e))?;
        // Leave `.motabhai/` if other output directories still use it.
        if let Some(dir) = state_file.parent() {
            let _ = std::fs::remove_dir(dir);
        }
    }
    let output = output_dir.exists();
    if output {
        std::fs::remove_dir_all(output_dir).map_err(|e| Error::io(output_dir, e))?;
    }
    Ok(Cleaned { output, state })
}

/// Refuses an output directory that emptying would destroy sources in: the
/// project root, any directory above it, or a source directory such as
/// `content/`.
pub fn check_output_dir(project: &Project, output_dir: &Path) -> Result<()> {
    let root = resolve(project.root());
    let out = resolve(output_dir);
    let unsafe_output = |reason: String| Error::UnsafeOutput {
        dir: output_dir.to_path_buf(),
        reason,
    };
    if root.starts_with(&out) {
        return Err(unsafe_output("it contains the project".into()));
    }
    for dir in SOURCE_DIRS {
        if out.starts_with(root.join(dir)) {
            return Err(unsafe_output(format!("it is inside `{dir}/`")));
        }
    }
    Ok(())
}

/// An absolute path with `.` and `..` removed and symlinks in its existing
/// part resolved, so two spellings of one directory compare equal.
fn resolve(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut normal = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other),
        }
    }
    let mut existing = normal.as_path();
    let mut rest = Vec::new();
    while !existing.exists() {
        let (Some(parent), Some(name)) = (existing.parent(), existing.file_name()) else {
            return normal;
        };
        rest.push(name.to_owned());
        existing = parent;
    }
    let mut resolved = existing
        .canonicalize()
        .unwrap_or_else(|_| existing.to_path_buf());
    resolved.extend(rest.iter().rev());
    resolved
}

/// Every artifact of the project. Hidden records and their attachments are
/// left out; undiscoverable ones are built.
fn artifacts(project: &Project, db: &Database) -> Result<Vec<Artifact>> {
    let mut artifacts = Vec::new();
    let served = || db.records().filter(|r| !r.is_hidden());
    for record in served() {
        artifacts.push(Artifact {
            source: Source::Page(record.path().to_owned()),
            outputs: vec![format!("{}index.html", &record.url_path()[1..])],
        });
    }
    for record in served() {
        for attachment in record.attachments() {
            artifacts.push(Artifact {
                source: Source::Attachment(attachment.path.clone()),
                outputs: vec![attachment.url_path[1..].to_owned()],
            });
        }
    }
    let mut errors = Vec::new();
    for (path, _) in motabhai_render::walk(&project.root().join(ASSETS_DIR), &mut errors) {
        artifacts.push(Artifact {
            source: Source::Asset(path.clone()),
            outputs: vec![path],
        });
    }

    let mut claimed: HashMap<&str, &Source> = HashMap::new();
    for artifact in &artifacts {
        for output in &artifact.outputs {
            if let Some(first) = claimed.insert(output, &artifact.source) {
                errors.push(Error::OutputConflict {
                    output: output.clone(),
                    first: first.to_string(),
                    second: artifact.source.to_string(),
                });
            }
        }
    }
    Error::from_many(errors)?;
    Ok(artifacts)
}

/// A rendered or copied artifact, before it is written, and its inputs.
type Produced = (Content, BTreeSet<Dependency>);

/// The inputs of a written artifact, each with the hash it was built from.
type Hashed<'a> = Vec<(&'a Dependency, Hash)>;

/// What to write for an artifact.
enum Content {
    Text(String),
    Copy(PathBuf),
}

fn produce(
    renderer: &Renderer,
    db: &Database,
    project: &Project,
    artifact: &Artifact,
) -> Result<Produced> {
    match &artifact.source {
        Source::Page(path) => {
            let record = db.get(path).expect("artifacts come from the database");
            let page = renderer.render(record)?;
            Ok((Content::Text(page.output), page.inputs))
        }
        Source::Attachment(path) => {
            let (parent, name) = path.rsplit_once('/').unwrap_or(("/", path));
            let record = db.get(parent).expect("artifacts come from the database");
            let file = record
                .attachments()
                .iter()
                .find(|a| a.id == name)
                .map(|a| a.file.clone())
                .expect("artifacts come from the database");
            let inputs = BTreeSet::from([Dependency::Attachment(path.clone())]);
            Ok((Content::Copy(file), inputs))
        }
        Source::Asset(path) => {
            let file = project.root().join(ASSETS_DIR).join(path);
            let inputs = BTreeSet::from([Dependency::Asset(path.clone())]);
            Ok((Content::Copy(file), inputs))
        }
    }
}

/// Writes an artifact's output, returning the hash of each input as it was
/// built from. A copied file is hashed as written, so the stored hash is
/// never newer than the output.
fn write<'a>(
    output_dir: &Path,
    artifact: &Artifact,
    content: &Content,
    deps: &'a BTreeSet<Dependency>,
    inputs: &Inputs,
) -> Result<Hashed<'a>> {
    let path = output_dir.join(&artifact.outputs[0]);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    match content {
        Content::Text(text) => {
            std::fs::write(&path, text).map_err(|e| Error::io(&path, e))?;
            Ok(deps.iter().map(|d| (d, inputs.hash(d))).collect())
        }
        Content::Copy(from) => {
            std::fs::copy(from, &path).map_err(|e| Error::io(from, e))?;
            Ok(deps
                .iter()
                .map(|d| (d, hash::file_hash(d.kind(), &path)))
                .collect())
        }
    }
}

/// Removes every file under `dir` that is not `planned`, then every
/// directory left empty. Returns the removed files, sorted.
fn prune(dir: &Path, planned: &HashSet<&str>) -> Result<Vec<String>> {
    let mut removed = Vec::new();
    prune_dir(dir, "", planned, &mut removed)?;
    removed.sort();
    Ok(removed)
}

/// Prunes one directory, returning whether it is now empty.
fn prune_dir(
    dir: &Path,
    prefix: &str,
    planned: &HashSet<&str>,
    removed: &mut Vec<String>,
) -> Result<bool> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(true),
        Err(e) => return Err(Error::io(dir, e)),
    };
    let mut empty = true;
    for entry in entries {
        let entry = entry.map_err(|e| Error::io(dir, e))?;
        let path = entry.path();
        let relative = format!("{prefix}{}", entry.file_name().to_string_lossy());
        // Not followed through symlinks: a link is removed like a file.
        let is_dir = entry.file_type().map_err(|e| Error::io(&path, e))?.is_dir();
        if is_dir {
            if prune_dir(&path, &format!("{relative}/"), planned, removed)? {
                std::fs::remove_dir(&path).map_err(|e| Error::io(&path, e))?;
            } else {
                empty = false;
            }
        } else if planned.contains(relative.as_str()) {
            empty = false;
        } else {
            std::fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
            removed.push(relative);
        }
    }
    Ok(empty)
}

/// Drops repeats of the same error, such as one broken layout reported by
/// every page that uses it. The first of each is kept, in order.
fn dedupe(errors: Vec<Error>) -> Vec<Error> {
    let mut seen = std::collections::HashSet::new();
    errors
        .into_iter()
        .filter(|e| {
            let key = match e.as_source() {
                Some(d) => format!(
                    "{} {} {:?}",
                    d.code_str(),
                    d.file().path().display(),
                    d.span()
                ),
                None => format!("{e:?}"),
            };
            seen.insert(key)
        })
        .collect()
}
