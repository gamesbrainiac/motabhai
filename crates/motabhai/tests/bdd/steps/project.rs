//! Opening and discovering projects, and reading their config.

use std::path::Path;

use cucumber::gherkin::Step;
use cucumber::{then, when};
use motabhai_core::{Project, ProjectConfig};

use super::site::{assert_errors, expected_errors};
use crate::{Reported, SiteWorld};

#[when("the project is opened")]
fn open(world: &mut SiteWorld) {
    let root = world.root();
    world.opened = Some(Project::open(&root).map_err(|e| Reported::from_error(e, &root)));
}

#[when(expr = "the project is opened from its file {string}")]
fn open_file(world: &mut SiteWorld, file: String) {
    let root = world.root();
    world.opened =
        Some(Project::open(&root.join(file)).map_err(|e| Reported::from_error(e, &root)));
}

#[when(expr = "the project is opened from {string}")]
fn open_subdir(world: &mut SiteWorld, dir: String) {
    let root = world.root();
    world.opened = Some(Project::open(&root.join(dir)).map_err(|e| Reported::from_error(e, &root)));
}

#[when(expr = "the project is discovered from {string}")]
fn discover(world: &mut SiteWorld, dir: String) {
    let root = world.root();
    let start = root.join(dir);
    std::fs::create_dir_all(&start).unwrap();
    world.opened = Some(Project::discover(&start).map_err(|e| Reported::from_error(e, &root)));
}

#[when("a project is discovered from the filesystem root")]
fn discover_from_root(world: &mut SiteWorld) {
    let root = Path::new("/");
    world.opened = Some(Project::discover(root).map_err(|e| Reported::from_error(e, root)));
}

fn project(world: &SiteWorld) -> &Project {
    match world.opened.as_ref().expect("no project was opened") {
        Ok(project) => project,
        Err(errors) => panic!("the project failed to open:\n{errors:#?}"),
    }
}

fn config(world: &SiteWorld) -> &ProjectConfig {
    &project(world).config().project
}

#[then("the project root is the site root")]
fn root_is_site(world: &mut SiteWorld) {
    let expected = world.root().canonicalize().unwrap();
    assert_eq!(project(world).root().canonicalize().unwrap(), expected);
}

#[then(expr = "the site name is {string}")]
fn name_is(world: &mut SiteWorld, name: String) {
    assert_eq!(config(world).name, name);
}

#[then(expr = "the site URL is {string}")]
fn url_is(world: &mut SiteWorld, url: String) {
    assert_eq!(config(world).url.as_deref(), Some(url.as_str()));
}

#[then("the site has no URL")]
fn no_url(world: &mut SiteWorld) {
    assert_eq!(config(world).url, None);
}

#[then(expr = "the base path is {string}")]
fn base_path_is(world: &mut SiteWorld, path: String) {
    assert_eq!(config(world).base_path(), path);
}

#[then(expr = "the language is {string}")]
fn language_is(world: &mut SiteWorld, language: String) {
    assert_eq!(config(world).language, language);
}

#[then(expr = "the notebook kernel is {string} and its language is {string}")]
fn notebook_defaults(world: &mut SiteWorld, kernel: String, language: String) {
    let notebook = &project(world).config().notebook;
    assert_eq!(
        (notebook.kernel.as_str(), notebook.language.as_str()),
        (kernel.as_str(), language.as_str())
    );
}

#[then(
    expr = "running notebook cells is {word}, the Jupyter program is {string} and the timeout is {int} seconds"
)]
fn notebook_execution(world: &mut SiteWorld, state: String, jupyter: String, timeout: u64) {
    let notebook = &project(world).config().notebook;
    assert_eq!(
        (
            notebook.execute,
            notebook.jupyter.as_str(),
            notebook.timeout
        ),
        (state == "on", jupyter.as_str(), timeout)
    );
}

/// A `| code | name | url_prefix |` table, primary language first.
#[then("the languages are:")]
fn languages(world: &mut SiteWorld, step: &Step) {
    let actual: Vec<Vec<String>> = project(world)
        .config()
        .alternatives
        .iter()
        .map(|a| vec![a.code.clone(), a.name.clone(), a.url_prefix.clone()])
        .collect();
    assert_eq!(actual, super::rows(step, true));
}

#[then("opening fails with these errors:")]
fn open_fails(world: &mut SiteWorld, step: &Step) {
    assert_errors(
        world.opened.as_ref().map(|r| r.as_ref().map(|_| ())),
        expected_errors(step),
    );
}

#[then(expr = "opening fails with the error {string}")]
fn open_fails_with(world: &mut SiteWorld, code: String) {
    let Some(Err(errors)) = &world.opened else {
        panic!("expected opening to fail");
    };
    let codes: Vec<&str> = errors.iter().map(|e| e.code.as_str()).collect();
    assert_eq!(codes, [code.as_str()]);
}

#[then("the deploy targets are:")]
fn deploy_targets(world: &mut SiteWorld, step: &Step) {
    let actual: Vec<Vec<String>> = project(world)
        .config()
        .deploy
        .iter()
        .map(|t| vec![t.name.clone(), t.kind.type_name().to_owned()])
        .collect();
    assert_eq!(actual, super::rows(step, true));
}
