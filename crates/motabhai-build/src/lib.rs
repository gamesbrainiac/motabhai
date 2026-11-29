//! Builds: every artifact of a project, written to the output directory,
//! redoing only what changed since the last build.
//!
//! An [`Artifact`] is one source and the output files it produces: a page
//! from a record, a copied attachment, a copied file from `assets/`, a
//! stylesheet processed with Lightning CSS (see [`css`](crate) below), the
//! Tailwind CSS stylesheet, or an image thumbnail.
//!
//! A build runs in three stages, because each needs what the one before
//! made:
//!
//! 1. **Stylesheets.** A fingerprinted stylesheet's name holds a hash of its
//!    content, so stylesheets are built first, and the names they get are
//!    what `asseturl` links to.
//! 2. **Pages, attachments and other assets.**
//! 3. **Thumbnails**: whichever ones the pages asked for.
//!
//! In each stage, an artifact is compared with the build state (see
//! [`state_path`]): it is rebuilt if it is new, its outputs moved or are
//! missing, or any input it was built from now hashes differently. Those are
//! made in parallel, in memory, and only if every stage succeeds is anything
//! written. A failed build therefore leaves the previous output and state
//! untouched. Output files that no artifact produces any more are removed,
//! so the output directory always holds exactly what a clean build would.
//!
//! Every [`Built`] artifact keeps the [`Dependency`] set it was made from,
//! whether it was rebuilt this time or not.
//!
//! # Stylesheets
//!
//! Every `.css` file in `assets/` is bundled (its `@import`s inlined),
//! rewritten for the browsers in `css.browsers`, minified unless
//! `css.minify = false`, and named `<name>.<hash>.css` unless
//! `css.fingerprint = false`. Files whose name starts with `_` are partials:
//! they are only built into the stylesheets that import them. With a
//! `[tailwind]` table, its input stylesheet is compiled by Tailwind CSS
//! first (see [`Tailwind`]), then processed the same way.

mod css;
mod hash;
mod state;
pub mod tailwind;
mod thumbs;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use motabhai_core::db::CONTENT_DIR;
use motabhai_core::model::MODELS_DIR;
use motabhai_core::{Database, Error, Project, Result};
pub use motabhai_render::Dependency;
use motabhai_render::{
    ASSETS_DIR, DATABAGS_DIR, Renderer, TEMPLATES_DIR, Thumbnail, ThumbnailSpec,
};
use rayon::prelude::*;

use crate::hash::{Hash, Inputs};
use crate::state::{Fresh, State, Stored};
pub use crate::tailwind::{Tailwind, Watch};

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
    /// A stylesheet in `assets/` processed with Lightning CSS, by its path
    /// there.
    Stylesheet(String),
    /// The Tailwind CSS input stylesheet, by its path in `assets/`.
    Tailwind(String),
    /// A thumbnail of an image attachment.
    Thumbnail(Thumbnail),
}

impl Source {
    /// The key the build state stores this source under.
    fn key(&self) -> String {
        match self {
            Self::Page(path) => format!("page {path}"),
            Self::Attachment(path) => format!("attachment {path}"),
            Self::Asset(path) => format!("asset {path}"),
            Self::Stylesheet(path) => format!("stylesheet {path}"),
            Self::Tailwind(path) => format!("tailwind {path}"),
            Self::Thumbnail(t) => {
                let crop = if t.crop { " crop" } else { "" };
                format!("thumbnail {}x{}{crop} {}", t.width, t.height, t.attachment)
            }
        }
    }

    /// Whether the outputs are named after their content, and so known only
    /// once it is made.
    fn named_by_content(artifact: &Artifact) -> bool {
        artifact.outputs.is_empty()
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Page(path) | Self::Attachment(path) => f.write_str(path),
            Self::Asset(path) | Self::Stylesheet(path) | Self::Tailwind(path) => {
                write!(f, "{ASSETS_DIR}/{path}")
            }
            Self::Thumbnail(thumbnail) => thumbnail.fmt(f),
        }
    }
}

/// A source and the files it produces, as `/`-separated paths relative to
/// the output directory.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Artifact {
    /// What the outputs are made from.
    pub source: Source,
    /// The output files. Every artifact has one for now.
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
    /// Every artifact: pages, then attachments, then assets (stylesheets
    /// among them), then thumbnails.
    pub artifacts: Vec<Built>,
    /// Files removed from the output directory because nothing produces
    /// them any more, as sorted `/`-separated paths relative to it.
    pub removed: Vec<String>,
}

/// How many artifacts of each kind a build has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Counts {
    /// Pages.
    pub pages: usize,
    /// Copied attachments.
    pub attachments: usize,
    /// Files from `assets/`, stylesheets included.
    pub assets: usize,
    /// Thumbnails.
    pub thumbnails: usize,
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

    /// How many artifacts there are of each kind.
    #[must_use]
    pub fn counts(&self) -> Counts {
        let mut counts = Counts::default();
        for built in &self.artifacts {
            match &built.artifact.source {
                Source::Page(_) => counts.pages += 1,
                Source::Attachment(_) => counts.attachments += 1,
                Source::Asset(_) | Source::Stylesheet(_) | Source::Tailwind(_) => {
                    counts.assets += 1;
                }
                Source::Thumbnail(_) => counts.thumbnails += 1,
            }
        }
        counts
    }
}

/// How to build, beyond the project and the output directory.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Options {
    /// The build state file; [`state_path`] if `None`.
    pub state_file: Option<PathBuf>,
    /// Where to find Tailwind CSS, for sites that use it.
    pub tailwind: Tailwind,
    /// A file a running [`Watch`] keeps writing. When set, the Tailwind
    /// stylesheet is read from it rather than by running Tailwind.
    pub tailwind_watch: Option<PathBuf>,
}

impl Options {
    /// The defaults: state in [`state_path`], and Tailwind found as
    /// [`Tailwind::from_env`] describes.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state_file: None,
            tailwind: Tailwind::from_env(),
            tailwind_watch: None,
        }
    }

    /// Keeps the build state in `file`.
    #[must_use]
    pub fn with_state_file(mut self, file: impl Into<PathBuf>) -> Self {
        self.state_file = Some(file.into());
        self
    }

    /// Finds Tailwind CSS with `tailwind`.
    #[must_use]
    pub fn with_tailwind(mut self, tailwind: Tailwind) -> Self {
        self.tailwind = tailwind;
        self
    }

    /// Reads the Tailwind stylesheet from `file`, which a [`Watch`] writes.
    #[must_use]
    pub fn with_tailwind_watch(mut self, file: impl Into<PathBuf>) -> Self {
        self.tailwind_watch = Some(file.into());
        self
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::new()
    }
}

/// Where the build state for `output_dir` is kept: a file in `.motabhai/`
/// in the project, named after the output directory's absolute path, so
/// that each output directory has its own.
#[must_use]
pub fn state_path(project: &Project, output_dir: &Path) -> PathBuf {
    project
        .root()
        .join(STATE_DIR)
        .join(format!("{}.sqlite", state_name(output_dir)))
}

/// Where `motabhai serve` has Tailwind CSS write its stylesheet for
/// `output_dir`.
#[must_use]
pub fn tailwind_watch_path(project: &Project, output_dir: &Path) -> PathBuf {
    tailwind::work_dir(project).join(format!("{}.css", state_name(output_dir)))
}

/// `build-<16 hex>`, after the output directory's absolute path.
fn state_name(output_dir: &Path) -> String {
    let out = resolve(output_dir);
    let hash = blake3::hash(out.to_string_lossy().as_bytes()).to_hex();
    format!("build-{}", &hash[..16])
}

/// Loads `project` and brings `output_dir` up to date, with the default
/// [`Options`].
pub fn build(project: &Project, output_dir: &Path) -> Result<Build> {
    build_with(project, output_dir, &Options::new())
}

/// Loads `project` and brings `output_dir` up to date, with the build state
/// in the file `state_file`.
pub fn build_with_state(project: &Project, output_dir: &Path, state_file: &Path) -> Result<Build> {
    build_with(
        project,
        output_dir,
        &Options::new().with_state_file(state_file),
    )
}

/// An artifact after a stage: kept from the last build, or made now.
enum Outcome {
    Kept(BTreeSet<Dependency>),
    Made(Produced),
}

impl Outcome {
    fn inputs(&self) -> &BTreeSet<Dependency> {
        match self {
            Self::Kept(inputs) => inputs,
            Self::Made(produced) => &produced.inputs,
        }
    }
}

/// Everything one stage needs to decide what to rebuild.
struct Stage<'a> {
    stored: &'a HashMap<String, Stored>,
    inputs: &'a Inputs<'a>,
    output_dir: &'a Path,
}

impl Stage<'_> {
    /// Keeps or makes each artifact, filling in the outputs of those named
    /// by their content.
    fn run(
        &self,
        artifacts: &mut [Artifact],
        produce: impl Fn(&Artifact) -> Result<Produced> + Sync,
    ) -> Result<Vec<Outcome>> {
        let results: Vec<Result<(Outcome, Vec<String>)>> = artifacts
            .par_iter()
            .map(|artifact| {
                if let Some((inputs, outputs)) = self.up_to_date(artifact) {
                    return Ok((Outcome::Kept(inputs), outputs));
                }
                let produced = produce(artifact)?;
                let outputs = match &produced.output {
                    Some(name) => vec![name.clone()],
                    None => artifact.outputs.clone(),
                };
                Ok((Outcome::Made(produced), outputs))
            })
            .collect();
        let mut outcomes = Vec::with_capacity(results.len());
        let mut errors = Vec::new();
        for (artifact, result) in artifacts.iter_mut().zip(results) {
            match result {
                Ok((outcome, outputs)) => {
                    artifact.outputs = outputs;
                    outcomes.push(outcome);
                }
                Err(e) => errors.extend(e.into_list()),
            }
        }
        Error::from_many(dedupe(errors))?;
        Ok(outcomes)
    }

    /// The inputs and outputs of `artifact` if what the last build stored
    /// for it is still current: the same outputs (or any, for one named by
    /// its content), all of them still on disk, and every input hashing as
    /// it did then.
    fn up_to_date(&self, artifact: &Artifact) -> Option<(BTreeSet<Dependency>, Vec<String>)> {
        let stored = self.stored.get(&artifact.source.key())?;
        let list = stored.inputs.as_ref()?;
        let outputs_match = if Source::named_by_content(artifact) {
            !stored.outputs.is_empty()
        } else {
            stored.outputs == artifact.outputs
        };
        let current = outputs_match
            && stored
                .outputs
                .iter()
                .all(|o| self.output_dir.join(o).is_file())
            && list.iter().all(|(d, hash)| self.inputs.hash(d) == *hash);
        current.then(|| {
            (
                list.iter().map(|(d, _)| d.clone()).collect(),
                stored.outputs.clone(),
            )
        })
    }
}

/// Loads `project` and brings `output_dir` up to date.
pub fn build_with(project: &Project, output_dir: &Path, options: &Options) -> Result<Build> {
    check_output_dir(project, output_dir)?;
    let db = Arc::new(Database::load(project)?);
    let renderer = Renderer::new(project, db)?;
    let db = renderer.database();

    let state_file = options
        .state_file
        .clone()
        .unwrap_or_else(|| state_path(project, output_dir));
    let mut state_db = State::open(&state_file)?;
    let fingerprint = hash::fingerprint(project.root());
    let stored = if state_db.fingerprint()? == Some(fingerprint) {
        state_db.load()?
    } else {
        HashMap::new()
    };
    let inputs = Inputs::new(project.root(), &renderer, options.tailwind_watch.as_deref());
    let stage = Stage {
        stored: &stored,
        inputs: &inputs,
        output_dir,
    };

    // Stage 1: stylesheets, which decide what `asseturl` links to.
    let (styles, style_outcomes, plain) = build_styles(project, options, &renderer, &stage)?;

    // Stage 2: pages, attachments and the other assets.
    let mut artifacts = artifacts(db, plain);
    let mut outcomes = stage.run(&mut artifacts, |artifact| {
        produce(&renderer, db, project, artifact)
    })?;

    // Stage 3: the thumbnails those pages asked for.
    let mut thumbnails = thumbnails(&renderer, &outcomes);
    let thumbnail_outcomes = stage.run(&mut thumbnails, |artifact| {
        produce_thumbnail(&renderer, db, artifact)
    })?;

    // Pages, attachments, assets (stylesheets after the plain ones), then
    // thumbnails.
    artifacts.extend(styles);
    outcomes.extend(style_outcomes);
    artifacts.extend(thumbnails);
    outcomes.extend(thumbnail_outcomes);
    check_conflicts(&artifacts)?;

    let removed = write_all(output_dir, &artifacts, &outcomes, &inputs, |fresh| {
        let sources: Vec<String> = artifacts.iter().map(|a| a.source.key()).collect();
        state_db.save(&fingerprint, &sources, fresh)
    })?;

    Ok(Build {
        output_dir: output_dir.to_path_buf(),
        artifacts: artifacts
            .into_iter()
            .zip(outcomes)
            .map(|(artifact, outcome)| match outcome {
                Outcome::Kept(inputs) => Built {
                    artifact,
                    inputs,
                    rebuilt: false,
                },
                Outcome::Made(produced) => Built {
                    artifact,
                    inputs: produced.inputs,
                    rebuilt: true,
                },
            })
            .collect(),
        removed,
    })
}

/// Stage 1: plans the assets, makes the stylesheets that are out of date,
/// and tells the renderer where every asset is built to. Returns the
/// stylesheets, their outcomes, and the paths of the assets to copy.
fn build_styles(
    project: &Project,
    options: &Options,
    renderer: &Renderer,
    stage: &Stage,
) -> Result<(Vec<Artifact>, Vec<Outcome>, Vec<String>)> {
    let assets_dir = project.root().join(ASSETS_DIR);
    let mut walk_errors = Vec::new();
    let asset_files = motabhai_render::walk(&assets_dir, &mut walk_errors);
    Error::from_many(walk_errors)?;
    let (mut styles, plain) = plan_assets(project, &asset_files)?;
    let sources = css::Sources::read(&assets_dir, &asset_files)?;
    let outcomes = stage.run(&mut styles, |artifact| {
        produce_style(project, options, &sources, artifact)
    })?;
    let mut asset_urls: HashMap<String, String> = plain
        .iter()
        .map(|path| (path.clone(), path.clone()))
        .collect();
    for artifact in &styles {
        if let (Source::Stylesheet(path) | Source::Tailwind(path), Some(output)) =
            (&artifact.source, artifact.outputs.first())
        {
            asset_urls.insert(path.clone(), output.clone());
        }
    }
    renderer.set_asset_urls(asset_urls);
    Ok((styles, outcomes, plain))
}

/// The thumbnails the pages of `outcomes` asked for, one artifact for each
/// distinct file.
fn thumbnails(renderer: &Renderer, outcomes: &[Outcome]) -> Vec<Artifact> {
    let wanted: BTreeSet<Thumbnail> = outcomes
        .iter()
        .flat_map(|outcome| outcome.inputs().iter())
        .filter_map(|dependency| match dependency {
            Dependency::Thumbnail(key) => ThumbnailSpec::from_key(key),
            _ => None,
        })
        .filter_map(|spec| renderer.thumbnail(&spec))
        .collect();
    wanted
        .into_iter()
        .map(|thumbnail| Artifact {
            outputs: vec![thumbnail.url_path[1..].to_owned()],
            source: Source::Thumbnail(thumbnail),
        })
        .collect()
}

/// Removes stale output, writes every artifact that was made, and hands
/// what was written to `save`. Returns the removed files.
fn write_all(
    output_dir: &Path,
    artifacts: &[Artifact],
    outcomes: &[Outcome],
    inputs: &Inputs,
    save: impl FnOnce(&[Fresh]) -> Result<()>,
) -> Result<Vec<String>> {
    let planned: HashSet<&str> = artifacts
        .iter()
        .flat_map(|a| a.outputs.iter().map(String::as_str))
        .collect();
    let removed = prune(output_dir, &planned)?;
    std::fs::create_dir_all(output_dir).map_err(|e| Error::io(output_dir, e))?;

    let written: Vec<Option<Result<Hashed>>> = artifacts
        .par_iter()
        .zip(outcomes)
        .map(|(artifact, outcome)| match outcome {
            Outcome::Kept(_) => None,
            Outcome::Made(produced) => Some(write(output_dir, artifact, produced, inputs)),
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

    save(&fresh)?;
    Ok(removed)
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
    }
    let watched = tailwind_watch_path(project, output_dir);
    if watched.exists() {
        std::fs::remove_file(&watched).map_err(|e| Error::io(&watched, e))?;
    }
    let output = output_dir.exists();
    if output {
        std::fs::remove_dir_all(output_dir).map_err(|e| Error::io(output_dir, e))?;
    }
    if state {
        // Leave `.motabhai/` if other output directories still use it; the
        // Tailwind directory goes if nothing else is in it but its input.
        let work = tailwind::work_dir(project);
        let only_input = std::fs::read_dir(&work).is_ok_and(|entries| {
            entries
                .filter_map(std::result::Result::ok)
                .all(|e| e.file_name() == "input.css")
        });
        if only_input {
            let _ = std::fs::remove_dir_all(&work);
        }
        if let Some(dir) = state_file.parent() {
            let _ = std::fs::remove_dir(dir);
        }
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

/// Sorts the files of `assets/` into stylesheets (and the Tailwind input),
/// which are processed, and the rest, which are copied. Partials are
/// neither.
fn plan_assets(
    project: &Project,
    files: &[(String, PathBuf)],
) -> Result<(Vec<Artifact>, Vec<String>)> {
    let config = project.config();
    let tailwind = config.tailwind.as_ref().map(|t| t.input.as_str());
    let fingerprint = config.css.fingerprint;
    let mut styles = Vec::new();
    let mut plain = Vec::new();
    for (path, _) in files {
        let output = if fingerprint {
            Vec::new()
        } else {
            vec![path.clone()]
        };
        if tailwind == Some(path.as_str()) {
            styles.push(Artifact {
                source: Source::Tailwind(path.clone()),
                outputs: output,
            });
        } else if css::is_stylesheet(path) {
            if !css::is_partial(path) {
                styles.push(Artifact {
                    source: Source::Stylesheet(path.clone()),
                    outputs: output,
                });
            }
        } else {
            plain.push(path.clone());
        }
    }
    if let Some(input) = tailwind
        && !files.iter().any(|(path, _)| path == input)
    {
        return Err(Error::TailwindInput {
            input: input.to_owned(),
        });
    }
    Ok((styles, plain))
}

/// The pages, attachments and copied assets of the project. Hidden records
/// and their attachments are left out; undiscoverable ones are built.
fn artifacts(db: &Database, assets: Vec<String>) -> Vec<Artifact> {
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
    for path in assets {
        artifacts.push(Artifact {
            source: Source::Asset(path.clone()),
            outputs: vec![path],
        });
    }
    artifacts
}

/// Fails if two artifacts would write the same file.
fn check_conflicts(artifacts: &[Artifact]) -> Result<()> {
    let mut errors = Vec::new();
    let mut claimed: HashMap<&str, &Source> = HashMap::new();
    for artifact in artifacts {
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
    Error::from_many(errors)
}

/// A made artifact, before it is written: its content, its inputs, and its
/// output's name if it is named by its content.
struct Produced {
    content: Content,
    inputs: BTreeSet<Dependency>,
    output: Option<String>,
}

impl Produced {
    fn new(content: Content, inputs: BTreeSet<Dependency>) -> Self {
        Self {
            content,
            inputs,
            output: None,
        }
    }
}

/// The inputs of a written artifact, each with the hash it was built from.
type Hashed<'a> = Vec<(&'a Dependency, Hash)>;

/// What to write for an artifact.
enum Content {
    Text(String),
    Bytes(Vec<u8>),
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
            Ok(Produced::new(Content::Text(page.output), page.inputs))
        }
        Source::Attachment(path) => {
            let file = attachment_file(db, path).expect("artifacts come from the database");
            let inputs = BTreeSet::from([Dependency::Attachment(path.clone())]);
            Ok(Produced::new(Content::Copy(file), inputs))
        }
        Source::Asset(path) => {
            let file = project.root().join(ASSETS_DIR).join(path);
            let inputs = BTreeSet::from([Dependency::Asset(path.clone())]);
            Ok(Produced::new(Content::Copy(file), inputs))
        }
        Source::Stylesheet(_) | Source::Tailwind(_) | Source::Thumbnail(_) => {
            unreachable!("made in their own stage")
        }
    }
}

/// The file of the attachment at the content path `path`.
fn attachment_file(db: &Database, path: &str) -> Option<PathBuf> {
    let (parent, name) = path.rsplit_once('/').unwrap_or(("/", path));
    let parent = if parent.is_empty() { "/" } else { parent };
    db.get(parent)?
        .attachments()
        .iter()
        .find(|a| a.id == name)
        .map(|a| a.file.clone())
}

/// Makes a stylesheet, or the Tailwind stylesheet.
fn produce_style(
    project: &Project,
    options: &Options,
    sources: &css::Sources,
    artifact: &Artifact,
) -> Result<Produced> {
    let config = project.config();
    let (path, css, inputs) = match &artifact.source {
        Source::Stylesheet(path) => {
            let (css, read) = sources.bundle(path, &config.css)?;
            let mut inputs: BTreeSet<Dependency> =
                read.into_iter().map(Dependency::Asset).collect();
            inputs.insert(Dependency::Config);
            (path, css, inputs)
        }
        Source::Tailwind(path) => {
            let tailwind = config.tailwind.as_ref().expect("planned from the config");
            let text = match &options.tailwind_watch {
                Some(file) => std::fs::read_to_string(file).map_err(|e| Error::io(file, e))?,
                None => options.tailwind.run(project, tailwind)?,
            };
            let name = PathBuf::from(format!("{ASSETS_DIR}/{path} (compiled by Tailwind CSS)"));
            let css = css::process(&text, &name, &config.css)?;
            // Tailwind reads the input, whatever it imports, and every
            // template and content file it scans for class names.
            let mut inputs: BTreeSet<Dependency> = sources
                .paths()
                .map(|p| Dependency::Asset(p.to_owned()))
                .collect();
            inputs.insert(Dependency::Config);
            inputs.insert(Dependency::Directory(TEMPLATES_DIR.to_owned()));
            inputs.insert(Dependency::Directory(CONTENT_DIR.to_owned()));
            if options.tailwind_watch.is_some() {
                inputs.insert(Dependency::Tailwind);
            }
            (path, css, inputs)
        }
        _ => unreachable!("only stylesheets are made here"),
    };
    let output = Source::named_by_content(artifact).then(|| fingerprinted(path, css.as_bytes()));
    Ok(Produced {
        content: Content::Text(css),
        inputs,
        output,
    })
}

/// `css/main.css` with a hash of `content` in its name:
/// `css/main.3f2a9c1b.css`.
fn fingerprinted(path: &str, content: &[u8]) -> String {
    let hash = blake3::hash(content).to_hex();
    let hash = &hash[..8];
    let (dir, name) = match path.rsplit_once('/') {
        Some((dir, name)) => (format!("{dir}/"), name),
        None => (String::new(), path),
    };
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{dir}{stem}.{hash}.{ext}"),
        _ => format!("{dir}{name}.{hash}"),
    }
}

fn produce_thumbnail(renderer: &Renderer, db: &Database, artifact: &Artifact) -> Result<Produced> {
    let Source::Thumbnail(thumbnail) = &artifact.source else {
        unreachable!("only thumbnails are made here");
    };
    let path = &thumbnail.attachment;
    let file = attachment_file(db, path).expect("thumbnails are of attachments");
    let info = renderer.image(path).expect("thumbnails are of images");
    let bytes = thumbs::make(&file, &info, thumbnail)?;
    let inputs = BTreeSet::from([Dependency::Attachment(path.clone())]);
    Ok(Produced::new(Content::Bytes(bytes), inputs))
}

/// Writes an artifact's output, returning the hash of each input as it was
/// built from. A copied file is hashed as written, so the stored hash is
/// never newer than the output.
fn write<'a>(
    output_dir: &Path,
    artifact: &Artifact,
    produced: &'a Produced,
    inputs: &Inputs,
) -> Result<Hashed<'a>> {
    let path = output_dir.join(&artifact.outputs[0]);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    let deps = &produced.inputs;
    match &produced.content {
        Content::Text(text) => {
            std::fs::write(&path, text).map_err(|e| Error::io(&path, e))?;
            Ok(deps.iter().map(|d| (d, inputs.hash(d))).collect())
        }
        Content::Bytes(bytes) => {
            std::fs::write(&path, bytes).map_err(|e| Error::io(&path, e))?;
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
