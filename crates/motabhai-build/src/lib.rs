//! Builds: every artifact of a project, written to the output directory,
//! redoing only what changed since the last build.
//!
//! An [`Artifact`] is one source and the output files it produces: a page
//! from a record (or one of its further pages, with `[pagination]`), a tag
//! page, an Atom feed, the 404 page, `sitemap.xml`, a redirect, a copied
//! attachment, a copied file from `assets/`, a stylesheet processed with
//! Lightning CSS (see [`css`](crate) below), the Tailwind CSS stylesheet,
//! or an image thumbnail. Each language of a multilingual site has its own
//! pages, attachments and feeds.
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
//! # Image files of notebook posts
//!
//! A render can make files besides its text: the images of every notebook
//! body it prints (see [`Rendered::files`](motabhai_render::Rendered::files)),
//! each in the directory of the page of the record it belongs to and named
//! after its content. They are further outputs of the artifact whose render
//! printed them, after its page, so they are pruned when no render prints
//! them any more, and a page kept as up to date keeps them, or is rebuilt if
//! one of them is gone.
//!
//! The ownership rule: **every render that prints an image claims it**,
//! whether it is the post's own page, a list or tag page (or a further page
//! of one) printing the post's body, a feed, or the 404 page. A file may
//! therefore be the output of several artifacts; it is written once, and
//! only when it is missing or differs. Since its name is made from its
//! bytes, every claim is to the same file, and no other kind of output may
//! share its path. So an `<img>` never points at a missing file, even when
//! the post's own page is not built (a hidden post a template lists
//! anyway) or is kept from an earlier build.
//!
//! # Notebooks are not run, unless asked
//!
//! A build never starts a kernel or any other process for a notebook: it
//! publishes the outputs stored in it. [`Build::unfinished`] lists the
//! notebook posts with code cells whose outputs are out of date or that were
//! never run, on every build, whether their pages were rebuilt or not.
//!
//! An executing build ([`Options::execute`], `motabhai build --execute`)
//! first runs every notebook it would publish (see [`execute`]) and builds
//! from the executed notebooks instead of the files, which it leaves as
//! they are. They are loaded as the records' texts, so the build state
//! compares the executed texts: a page whose outputs came out the same is
//! kept, and a later build without executing rebuilds from the files. It
//! lists none of the notebooks it ran as unfinished. If any notebook fails,
//! nothing is built or written.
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
pub mod execute;
mod hash;
pub mod hooks;
mod media;
mod state;
pub mod tailwind;
mod thumbs;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use motabhai_core::db::CONTENT_DIR;
use motabhai_core::model::{FLOWBLOCKS_DIR, MODELS_DIR};
use motabhai_core::{Database, Error, Project, Record, Result, THEMES_DIR};
pub use motabhai_render::Dependency;
use motabhai_render::{
    ASSETS_DIR, DATABAGS_DIR, NOT_FOUND_TEMPLATE, Renderer, TEMPLATES_DIR, Thumbnail, ThumbnailSpec,
};
use rayon::prelude::*;

use crate::hash::{Hash, Inputs};
pub use crate::media::{Preview, attachment_users, preview};
use crate::state::{Fresh, State, Stored};
pub use crate::tailwind::{Tailwind, Watch};

/// The default output directory, relative to the project root.
pub const OUTPUT_DIR: &str = "public";

/// The directory holding build state, relative to the project root.
pub const STATE_DIR: &str = ".motabhai";

/// The directories a build reads, relative to the project root. With
/// `motabhai.toml`, they are everything a build depends on.
pub const INPUT_DIRS: [&str; 7] = [
    CONTENT_DIR,
    TEMPLATES_DIR,
    ASSETS_DIR,
    MODELS_DIR,
    FLOWBLOCKS_DIR,
    DATABAGS_DIR,
    THEMES_DIR,
];

/// The site's own templates and assets, as paths from the project root
/// such as `templates/layout.html`, in order. With a theme in use, each
/// replaces the theme's file of the same path.
#[must_use]
pub fn own_files(project: &Project) -> Vec<String> {
    let mut own = Vec::new();
    for dir in [ASSETS_DIR, TEMPLATES_DIR] {
        // A directory that cannot be read has nothing to list; a build
        // reports it.
        let files = motabhai_render::walk(&project.root().join(dir), &mut Vec::new());
        own.extend(files.into_iter().map(|(path, _)| format!("{dir}/{path}")));
    }
    own
}

/// The directories a build reads or keeps state in, which the output
/// directory must stay out of.
const SOURCE_DIRS: [&str; 8] = [
    INPUT_DIRS[0],
    INPUT_DIRS[1],
    INPUT_DIRS[2],
    INPUT_DIRS[3],
    INPUT_DIRS[4],
    INPUT_DIRS[5],
    INPUT_DIRS[6],
    STATE_DIR,
];

/// Where an artifact comes from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Source {
    /// A record rendered with its template, by
    /// [key](motabhai_core::Record::key).
    Page(String),
    /// A further page (2 or more) of a record with `[pagination]`, by key
    /// and page number.
    PaginatedPage(String, usize),
    /// The page for a tag among a record's children, by the record's key
    /// and the tag.
    TagPage(String, String),
    /// A record's Atom feed, by key.
    Feed(String),
    /// A page redirecting to a record, by the record's key and the URL path
    /// it redirects from.
    Redirect(String, String),
    /// `templates/404.html`, rendered for the root record.
    NotFound,
    /// `sitemap.xml`.
    Sitemap,
    /// An attachment copied beside its record's page, by
    /// [key](motabhai_core::attachment_key).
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
            Self::PaginatedPage(key, page) => format!("page {key} {page}"),
            Self::TagPage(key, tag) => format!("tag {key} {tag}"),
            Self::Feed(key) => format!("feed {key}"),
            Self::Redirect(key, from) => format!("redirect {from} {key}"),
            Self::NotFound => "not found".to_owned(),
            Self::Sitemap => "sitemap".to_owned(),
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

    /// Whether this is rendered by a template, so that its outputs after the
    /// first are the image files the render made.
    fn makes_files(&self) -> bool {
        matches!(
            self,
            Self::Page(_)
                | Self::PaginatedPage(..)
                | Self::TagPage(..)
                | Self::Feed(_)
                | Self::NotFound
        )
    }
}

impl Artifact {
    /// The image files the render made, which other artifacts may share.
    fn files(&self) -> &[String] {
        match self.outputs.split_first() {
            Some((_, files)) if self.source.makes_files() => files,
            _ => &[],
        }
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Page(path) | Self::Attachment(path) => f.write_str(path),
            Self::PaginatedPage(key, page) => write!(f, "{key} (page {page})"),
            Self::TagPage(key, tag) => write!(f, "{key} (tag {tag:?})"),
            Self::Feed(key) => write!(f, "{key} (feed)"),
            Self::Redirect(key, from) => write!(f, "{from} (redirect to {key})"),
            Self::NotFound => write!(f, "{TEMPLATES_DIR}/{NOT_FOUND_TEMPLATE}"),
            Self::Sitemap => f.write_str("sitemap.xml"),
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
    /// The output files. The first is the one the source is built to; a
    /// rendered page (of a record, a further page, a tag page, a feed or the
    /// 404 page) is followed by the image files its render made, which other
    /// artifacts may share (see [the module docs](crate#image-files-of-notebook-posts)).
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
    /// Every artifact: pages, then attachments, then assets (stylesheets
    /// among them), then thumbnails.
    pub artifacts: Vec<Built>,
    /// Files removed from the output directory because nothing produces
    /// them any more, as sorted `/`-separated paths relative to it.
    pub removed: Vec<String>,
    /// The built notebook posts that have unfinished code cells, by file.
    pub unfinished: Vec<Unfinished>,
}

/// How many artifacts of each kind a build has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Counts {
    /// Pages: of records, further pages of them, tag pages, the 404 page,
    /// feeds and the sitemap.
    pub pages: usize,
    /// Redirect pages.
    pub redirects: usize,
    /// Copied attachments.
    pub attachments: usize,
    /// Files from `assets/`, stylesheets included.
    pub assets: usize,
    /// Thumbnails.
    pub thumbnails: usize,
}

/// A notebook post with code cells whose stored outputs are out of date or
/// that were never run, which a build publishes as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Unfinished {
    /// The notebook file, relative to the project root with `/` between
    /// names, such as `content/blog/post/index.ipynb`.
    pub file: String,
    /// The [key](motabhai_core::Record::key) of the record it is the content
    /// of; the first one, if it is shared by several languages.
    pub record: String,
    /// How many code cells are unfinished
    /// ([`Notebook::unfinished_cells`](motabhai_core::notebook::Notebook::unfinished_cells)).
    pub cells: usize,
}

impl fmt::Display for Unfinished {
    /// `content/blog/post/index.ipynb: 2 cells have outputs that are out of
    /// date or were never made; …`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (cells, have) = if self.cells == 1 {
            ("cell", "has")
        } else {
            ("cells", "have")
        };
        write!(
            f,
            "{}: {} {cells} {have} outputs that are out of date or were never made; \
             the build publishes what the notebook stores and runs no code",
            self.file, self.cells
        )
    }
}

impl Build {
    /// The artifact that produced `output`, a path relative to the output
    /// directory such as `blog/index.html`: the first one, for an image
    /// file several renders printed.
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

    /// Where each file of `assets/` was built to, by its path there, such
    /// as `css/main.css` → `css/main.3f2a9c1b.css`: what `asseturl` linked
    /// to in this build, in the form
    /// [`Renderer::set_asset_urls`](motabhai_render::Renderer::set_asset_urls)
    /// takes, for rendering a page outside a build as this build would.
    #[must_use]
    pub fn asset_urls(&self) -> HashMap<String, String> {
        self.artifacts
            .iter()
            .filter_map(|built| match &built.artifact.source {
                Source::Asset(path) | Source::Stylesheet(path) | Source::Tailwind(path) => {
                    Some((path.clone(), built.artifact.outputs.first()?.clone()))
                }
                _ => None,
            })
            .collect()
    }

    /// How many artifacts there are of each kind.
    #[must_use]
    pub fn counts(&self) -> Counts {
        let mut counts = Counts::default();
        for built in &self.artifacts {
            match &built.artifact.source {
                Source::Page(_)
                | Source::PaginatedPage(..)
                | Source::TagPage(..)
                | Source::Feed(_)
                | Source::NotFound
                | Source::Sitemap => counts.pages += 1,
                Source::Redirect(..) => counts.redirects += 1,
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
    /// Whether to run every notebook post through Jupyter first and
    /// publish the fresh outputs (see [`execute`]).
    pub execute: bool,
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
            execute: false,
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

    /// Runs every notebook post through Jupyter before building when
    /// `execute` is true.
    #[must_use]
    pub fn with_execute(mut self, execute: bool) -> Self {
        self.execute = execute;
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
                let mut outputs = match &produced.output {
                    Some(name) => vec![name.clone()],
                    None => artifact.outputs.clone(),
                };
                outputs.extend(produced.files.keys().cloned());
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
    /// its content; and any image files after a rendered page), all of them
    /// still on disk, and every input hashing as it did then.
    fn up_to_date(&self, artifact: &Artifact) -> Option<(BTreeSet<Dependency>, Vec<String>)> {
        let stored = self.stored.get(&artifact.source.key())?;
        let list = stored.inputs.as_ref()?;
        let outputs_match = if Source::named_by_content(artifact) {
            !stored.outputs.is_empty()
        } else if artifact.source.makes_files() {
            stored.outputs.starts_with(&artifact.outputs)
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
    let mut db = Database::load(project)?;
    let mut executed = HashSet::new();
    if options.execute {
        let files = execute::run(project, &db)?;
        if !files.is_empty() {
            db = Database::load_with_files(project, &files)?;
            executed = files.into_iter().map(|(path, _)| path).collect();
        }
    }
    let db = Arc::new(db);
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
    let mut artifacts = artifacts(db, &renderer, plain);
    if artifacts.iter().any(|a| a.source == Source::Sitemap) {
        let _ = inputs.sitemap.set(sitemap(db));
    }
    let mut outcomes = stage.run(&mut artifacts, |artifact| {
        produce(&renderer, db, &inputs, artifact)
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
    let unfinished = unfinished(project, db, &executed);

    Ok(Build {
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
        unfinished,
    })
}

/// The served notebook posts with unfinished code cells, one entry for each
/// notebook file, in the order of the records. Hidden records are not built,
/// so they are left out, and neither are the `executed` files.
fn unfinished(project: &Project, db: &Database, executed: &HashSet<PathBuf>) -> Vec<Unfinished> {
    let mut found: Vec<Unfinished> = Vec::new();
    for record in db.records().filter(|r| !r.is_hidden()) {
        if record.format() != motabhai_core::Format::Notebook {
            continue;
        }
        let Some(field) = db.model(record.model()).and_then(|m| m.body_field()) else {
            continue;
        };
        let body = record.get(&field.name);
        let Some(motabhai_core::Value::Notebook(notebook)) = body.as_deref() else {
            continue;
        };
        let cells = notebook.unfinished_cells();
        if cells == 0 {
            continue;
        }
        // A language without its own notebook shows the primary one.
        let source = record.alt_source().unwrap_or_else(|| record.source());
        let path = source.path();
        if executed.contains(path) {
            continue;
        }
        let file = path
            .strip_prefix(project.root())
            .unwrap_or(path)
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        if found.iter().any(|u| u.file == file) {
            continue;
        }
        found.push(Unfinished {
            file,
            record: record.key().to_owned(),
            cells,
        });
    }
    found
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
    let mut walk_errors = Vec::new();
    let asset_files = motabhai_render::asset_files(project, &mut walk_errors);
    Error::from_many(walk_errors)?;
    let (mut styles, plain) = plan_assets(project, &asset_files)?;
    let sources = css::Layers::read(project)?;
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

    // Image files, once each, however many renders made them.
    let mut files: BTreeMap<&str, &[u8]> = BTreeMap::new();
    for outcome in outcomes {
        if let Outcome::Made(produced) = outcome {
            for (path, bytes) in &produced.files {
                files.entry(path).or_insert(bytes);
            }
        }
    }
    let file_errors: Vec<Error> = files
        .into_par_iter()
        .filter_map(|(path, bytes)| write_file(&output_dir.join(path), bytes).err())
        .collect();
    Error::from_many(file_errors)?;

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
fn artifacts(db: &Database, renderer: &Renderer, assets: Vec<String>) -> Vec<Artifact> {
    let mut artifacts = Vec::new();
    let served = || db.records().filter(|r| !r.is_hidden());
    let page = |source: Source, url_path: &str| Artifact {
        source,
        outputs: vec![output_of(url_path)],
    };
    for record in served() {
        let key = record.key().to_owned();
        artifacts.push(page(Source::Page(key.clone()), record.url_path()));
        for n in 2..=db.page_count(record) {
            let url = db.page_url_path(record, n);
            artifacts.push(page(Source::PaginatedPage(key.clone(), n), &url));
        }
        for tag in db.tags(record) {
            if let Some(url) = db.tag_url_path(record, &tag) {
                artifacts.push(page(Source::TagPage(key.clone(), tag), &url));
            }
        }
        if let Some(url) = db.feed_url_path(record) {
            artifacts.push(page(Source::Feed(key.clone()), &url));
        }
        for from in record.redirect_from() {
            artifacts.push(page(Source::Redirect(key.clone(), from.clone()), from));
        }
    }
    if renderer.template_source(NOT_FOUND_TEMPLATE).is_some() {
        artifacts.push(page(Source::NotFound, "/404.html"));
    }
    if db.config().sitemap && db.config().project.url.is_some() {
        artifacts.push(page(Source::Sitemap, "/sitemap.xml"));
    }
    for record in served() {
        for attachment in record.attachments() {
            artifacts.push(Artifact {
                source: Source::Attachment(motabhai_core::attachment_key(
                    record.key(),
                    &attachment.id,
                )),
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

/// The output file a URL path is served from: `index.html` in a
/// directory for a path ending in `/`, else the file itself.
fn output_of(url_path: &str) -> String {
    let relative = &url_path[1..];
    if relative.is_empty() || relative.ends_with('/') {
        format!("{relative}index.html")
    } else {
        relative.to_owned()
    }
}

/// `sitemap.xml`: every served, discoverable page and tag page, with its
/// other languages as alternates on a multilingual site.
fn sitemap(db: &Database) -> String {
    use std::fmt::Write as _;
    let config = db.config();
    let absolute = |url_path: &str| {
        motabhai_render::escape_html(
            &motabhai_render::absolute_url(config, url_path).unwrap_or_default(),
        )
    };
    let listed = |r: &&Record| !r.is_hidden() && r.is_discoverable();
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\"",
    );
    if config.is_multilingual() {
        xml.push_str(" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\"");
    }
    xml.push_str(">\n");
    for record in db.records().filter(listed) {
        let _ = write!(xml, "<url><loc>{}</loc>", absolute(record.url_path()));
        if config.is_multilingual() {
            for alt in db.alternatives_of(record).filter(listed) {
                let _ = write!(
                    xml,
                    "<xhtml:link rel=\"alternate\" hreflang=\"{}\" href=\"{}\"/>",
                    motabhai_render::escape_html(alt.alt()),
                    absolute(alt.url_path())
                );
            }
        }
        xml.push_str("</url>\n");
        for tag in db.tags(record) {
            if let Some(url) = db.tag_url_path(record, &tag) {
                let _ = writeln!(xml, "<url><loc>{}</loc></url>", absolute(&url));
            }
        }
    }
    xml.push_str("</urlset>\n");
    xml
}

/// A page that sends the browser on to `target`, a link on the site.
fn redirect_page(target: &str) -> String {
    let target = motabhai_render::escape_html(target);
    format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<title>Redirecting…</title>\n<link rel=\"canonical\" href=\"{target}\">\n<meta http-equiv=\"refresh\" content=\"0; url={target}\">\n</head>\n<body>\n<p>This page has moved to <a href=\"{target}\">{target}</a>.</p>\n</body>\n</html>\n"
    )
}

/// Fails if two artifacts would write the same file, unless both claim it
/// as an image file a render made: named after its content, that is the
/// same file for both (see [the module docs](crate#image-files-of-notebook-posts)).
fn check_conflicts(artifacts: &[Artifact]) -> Result<()> {
    let mut errors = Vec::new();
    // Each output's first claim, and whether it was an image file.
    let mut claimed: HashMap<&str, (&Source, bool)> = HashMap::new();
    for artifact in artifacts {
        let files = artifact.files();
        for output in &artifact.outputs {
            let shared = files.contains(output);
            match claimed.get(output.as_str()) {
                None => {
                    claimed.insert(output, (&artifact.source, shared));
                }
                Some((_, true)) if shared => {}
                Some((first, _)) => errors.push(Error::OutputConflict {
                    output: output.clone(),
                    first: first.to_string(),
                    second: artifact.source.to_string(),
                }),
            }
        }
    }
    Error::from_many(errors)
}

/// A made artifact, before it is written: its content, its inputs, its
/// output's name if it is named by its content, and the image files a
/// render made, by output path.
struct Produced {
    content: Content,
    inputs: BTreeSet<Dependency>,
    output: Option<String>,
    files: BTreeMap<String, Vec<u8>>,
}

impl Produced {
    fn new(content: Content, inputs: BTreeSet<Dependency>) -> Self {
        Self {
            content,
            inputs,
            output: None,
            files: BTreeMap::new(),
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
    inputs: &Inputs,
    artifact: &Artifact,
) -> Result<Produced> {
    let record = |key: &str| db.by_key(key).expect("artifacts come from the database");
    let text = |page: motabhai_render::Rendered| {
        Ok(Produced {
            files: page.files,
            ..Produced::new(Content::Text(page.output), page.inputs)
        })
    };
    match &artifact.source {
        Source::Page(key) => text(renderer.render(record(key))?),
        Source::PaginatedPage(key, page) => text(renderer.render_page(record(key), *page)?),
        Source::TagPage(key, tag) => text(renderer.render_tag(record(key), tag)?),
        Source::Feed(key) => text(renderer.render_feed(record(key))?),
        Source::NotFound => text(renderer.render_not_found()?),
        Source::Redirect(key, _) => {
            let target = motabhai_render::site_url(db.config(), record(key).url_path());
            let inputs = BTreeSet::from([Dependency::Record(key.clone()), Dependency::Config]);
            Ok(Produced::new(Content::Text(redirect_page(&target)), inputs))
        }
        Source::Sitemap => {
            let text = inputs.sitemap.get().cloned().unwrap_or_default();
            let inputs = BTreeSet::from([Dependency::Sitemap]);
            Ok(Produced::new(Content::Text(text), inputs))
        }
        Source::Attachment(key) => {
            let (_, attachment) = db
                .attachment(key)
                .expect("artifacts come from the database");
            let inputs = BTreeSet::from([Dependency::Attachment(attachment.path.clone())]);
            Ok(Produced::new(
                Content::Copy(attachment.file.clone()),
                inputs,
            ))
        }
        Source::Asset(path) => {
            let file = renderer.asset_file(path);
            let inputs = BTreeSet::from([Dependency::Asset(path.clone())]);
            Ok(Produced::new(Content::Copy(file), inputs))
        }
        Source::Stylesheet(_) | Source::Tailwind(_) | Source::Thumbnail(_) => {
            unreachable!("made in their own stage")
        }
    }
}

/// Makes a stylesheet, or the Tailwind stylesheet.
fn produce_style(
    project: &Project,
    options: &Options,
    sources: &css::Layers,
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
                .into_iter()
                .map(|p| Dependency::Asset(p.to_owned()))
                .collect();
            inputs.insert(Dependency::Config);
            inputs.insert(Dependency::Directory(TEMPLATES_DIR.to_owned()));
            if let Some(theme) = project.theme_path() {
                inputs.insert(Dependency::Directory(format!("{theme}/{TEMPLATES_DIR}")));
            }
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
        output,
        ..Produced::new(Content::Text(css), inputs)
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
    let key = &thumbnail.attachment;
    let (_, attachment) = db.attachment(key).expect("thumbnails are of attachments");
    let info = renderer.image(key).expect("thumbnails are of images");
    let bytes = thumbs::make(&attachment.file, &info, thumbnail)?;
    let inputs = BTreeSet::from([Dependency::Attachment(attachment.path.clone())]);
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

/// Writes an image file a render made, unless it is already there with the
/// same bytes.
fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if std::fs::read(path).is_ok_and(|on_disk| on_disk == bytes) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    std::fs::write(path, bytes).map_err(|e| Error::io(path, e))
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
