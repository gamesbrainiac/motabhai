//! Behaviour tests.
//!
//! Scenarios live in Gherkin `.feature` files under `features/` at the
//! workspace root; this harness holds the step definitions. Run them with
//! `cargo test --test bdd`, or pick scenarios by name with
//! `cargo test --test bdd -- --name "hidden"`.
//!
//! Every new behaviour gets a scenario here first. See `features/README.md`
//! for the conventions.

// Cucumber passes captured step arguments by value.
#![allow(clippy::needless_pass_by_value)]

mod steps;

use std::path::{Path, PathBuf};
use std::process::Output;

use cucumber::World as _;
use motabhai_build::Build;
use motabhai_core::{Database, Error, Project, Query};

/// The state one scenario builds up and checks.
#[derive(Debug, cucumber::World)]
#[world(init = Self::new)]
pub struct SiteWorld {
    /// The site under test, once a `Given` step has chosen or created one.
    site: Option<Site>,
    /// The outcome of the last `When the site is loaded` step.
    loaded: Option<Result<Database, Vec<Reported>>>,
    /// The outcome of the last `When the project is opened` step.
    opened: Option<Result<Project, Vec<Reported>>>,
    /// The query being built by `When` steps, run by `Then` steps.
    query: Option<Query>,
    /// The output of the last CLI run.
    output: Option<Output>,
    /// The outcome of the last `When the site is built` step.
    built: Option<Result<Build, Vec<Reported>>>,
    /// Where built files are looked for: `public/` in the site unless a
    /// step chose another directory.
    out_dir: Option<PathBuf>,
    /// A temporary output directory, for building read-only fixtures.
    out_tmp: Option<tempfile::TempDir>,
    /// The outcome of the last `When the record ... is rendered with` step.
    rendered: Option<Result<motabhai_render::Rendered, Vec<Reported>>>,
    /// A running `motabhai serve`, stopped when the scenario ends.
    server: Option<steps::serve::Server>,
    /// The last response from the server.
    response: Option<steps::serve::Response>,
    /// Everything the server's reload event stream has sent.
    reloads: Option<steps::serve::Shared>,
    /// How many reload events earlier steps have accounted for.
    reloads_seen: usize,
    /// Everything the admin's build status stream has sent.
    statuses: Option<steps::serve::Shared>,
    /// How much of `statuses` earlier steps have matched, in bytes.
    statuses_seen: usize,
    /// The outcome of the last `When the record ... is saved with` step.
    saved: Option<Result<(), Vec<motabhai_core::edit::EditProblem>>>,
    /// Where this scenario's Tailwind CSS stand-in, cache and download
    /// mirror are.
    tools: Option<steps::tailwind::Tools>,
    /// A stand-in S3 server, for deploys.
    s3: Option<steps::deploy::S3>,
    /// A headless Chromium, for `@browser` scenarios.
    browser: Option<steps::browser::Browser>,
}

impl SiteWorld {
    fn new() -> Self {
        Self {
            site: None,
            loaded: None,
            opened: None,
            query: None,
            output: None,
            built: None,
            out_dir: None,
            out_tmp: None,
            rendered: None,
            server: None,
            response: None,
            reloads: None,
            reloads_seen: 0,
            statuses: None,
            statuses_seen: 0,
            saved: None,
            tools: None,
            s3: None,
            browser: None,
        }
    }

    /// The directory built files are read from.
    fn out_dir(&mut self) -> PathBuf {
        match &self.out_dir {
            Some(dir) => dir.clone(),
            None => self.root().join(motabhai_build::OUTPUT_DIR),
        }
    }

    /// The site root, creating an empty temporary site if none was chosen.
    fn root(&mut self) -> PathBuf {
        self.site
            .get_or_insert_with(Site::temporary)
            .root()
            .to_path_buf()
    }

    /// The loaded database, failing the step if loading failed.
    fn db(&self) -> &Database {
        match self
            .loaded
            .as_ref()
            .expect("no `When the site is loaded` step ran")
        {
            Ok(db) => db,
            Err(errors) => panic!("the site failed to load:\n{errors:#?}"),
        }
    }

    fn query(&self) -> &Query {
        self.query.as_ref().expect("no query was started")
    }
}

/// A site on disk: a checked-in fixture or a throwaway directory.
#[derive(Debug)]
enum Site {
    Fixture(PathBuf),
    Temporary(tempfile::TempDir),
}

impl Site {
    /// A new site with a minimal valid `motabhai.toml`, which a scenario may
    /// overwrite.
    fn temporary() -> Self {
        let dir = tempfile::tempdir().expect("could not create a temporary directory");
        std::fs::write(
            dir.path().join("motabhai.toml"),
            "[project]\nname = \"Test Site\"\n",
        )
        .unwrap();
        Self::Temporary(dir)
    }

    /// A new empty directory with no config, for `motabhai new`.
    fn empty() -> Self {
        Self::Temporary(tempfile::tempdir().expect("could not create a temporary directory"))
    }

    /// A writable copy of a fixture.
    fn copy_of(fixture: &Path) -> Self {
        let dir = tempfile::tempdir().expect("could not create a temporary directory");
        copy_dir(fixture, dir.path());
        Self::Temporary(dir)
    }

    fn root(&self) -> &Path {
        match self {
            Self::Fixture(path) => path,
            Self::Temporary(dir) => dir.path(),
        }
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The checked-in fixtures directory.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .canonicalize()
        .expect("tests/fixtures should exist")
}

/// An error as a scenario talks about it: its code, and where it points as
/// `path:line:column` relative to the site root (or just a path, or nothing).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reported {
    code: String,
    location: String,
}

impl Reported {
    fn from_error(error: Error, root: &Path) -> Vec<Self> {
        let relative = |path: &Path| {
            path.strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/")
        };
        error
            .into_list()
            .into_iter()
            .map(|e| {
                if let Some(d) = e.as_source() {
                    let file = relative(d.file().path());
                    let location = match d.line_col() {
                        Some((line, col)) => format!("{file}:{line}:{col}"),
                        None => file,
                    };
                    return Self {
                        code: d.code_str().to_owned(),
                        location,
                    };
                }
                let code = miette::Diagnostic::code(&e).map_or_default(|c| c.to_string());
                let location = match &e {
                    Error::MissingIndex { dir }
                    | Error::NoConfig { dir }
                    | Error::NotEmpty { dir }
                    | Error::UnsafeOutput { dir, .. } => {
                        let path = relative(dir);
                        if path.is_empty() {
                            ".".to_owned()
                        } else {
                            path
                        }
                    }
                    Error::OutputConflict { output, .. } => output.clone(),
                    Error::TailwindInput { input } => format!("assets/{input}"),
                    _ => String::new(),
                };
                Self { code, location }
            })
            .collect()
    }
}

/// Whether a scenario, its rule or its feature is tagged `@browser`.
fn needs_browser(
    feature: &cucumber::gherkin::Feature,
    rule: Option<&cucumber::gherkin::Rule>,
    scenario: &cucumber::gherkin::Scenario,
) -> bool {
    let browser = |tags: &[String]| tags.iter().any(|t| t == "browser");
    browser(&feature.tags) || rule.is_some_and(|r| browser(&r.tags)) || browser(&scenario.tags)
}

fn main() {
    use cucumber::tag::Ext as _;

    let features = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../features");
    // Without a Chromium, `@browser` scenarios are left out, unless they
    // are required, when their first step fails saying why.
    let browsers = steps::browser::chromium().is_some() || steps::browser::required();
    if !browsers {
        println!(
            "skipping @browser scenarios: no Chromium found \
             (set MOTABHAI_CHROMIUM, or MOTABHAI_REQUIRE_BROWSER=1 to fail instead)"
        );
    }
    // cucumber applies `--name` or `--tags` instead of a custom filter, not
    // as well as it, so take them out and apply all three here.
    let mut cli = cucumber::cli::Opts::<_, _, _, cucumber::cli::Empty>::parsed();
    let name = cli.re_filter.take();
    let tags = cli.tags_filter.take();
    let serial_browsers = steps::browser::serial();
    futures::executor::block_on(
        SiteWorld::cucumber()
            // Each `@browser` scenario in flight keeps a Chromium open.
            // Where that is too many they run one at a time instead.
            .which_scenario(move |feature, rule, scenario| {
                if serial_browsers && needs_browser(feature, rule, scenario) {
                    cucumber::ScenarioType::Serial
                } else {
                    cucumber::ScenarioType::Concurrent
                }
            })
            .with_cli(cli)
            .fail_on_skipped()
            .filter_run_and_exit(features, move |feature, rule, scenario| {
                let named = name.as_ref().is_none_or(|re| re.is_match(&scenario.name));
                let tagged = tags.as_ref().is_none_or(|tags| {
                    tags.eval(
                        feature
                            .tags
                            .iter()
                            .chain(rule.iter().flat_map(|r| &r.tags))
                            .chain(scenario.tags.iter()),
                    )
                });
                named && tagged && (browsers || !needs_browser(feature, rule, scenario))
            }),
    );
}
