//! Building sites and checking the files they produce.
//!
//! `When the site is built` builds into `public/` in the site, or into a
//! temporary directory for a read-only fixture. "Built file" steps read
//! from that output directory; "file" steps read from the site root.

use std::path::Path;

use cucumber::gherkin::Step;
use cucumber::{then, when};
use motabhai_build::Build;
use motabhai_core::Project;

use super::site::{assert_errors, expected_errors};
use super::{column, docstring};
use crate::{Reported, Site, SiteWorld};

fn build_into(world: &mut SiteWorld, out: &Path) {
    let root = world.root();
    // A read-only fixture keeps its build state beside its output.
    let state = world
        .out_tmp
        .as_ref()
        .map(|tmp| tmp.path().join("state.sqlite"));
    let result = Project::open(&root)
        .and_then(|project| match &state {
            Some(state) => motabhai_build::build_with_state(&project, out, state),
            None => motabhai_build::build(&project, out),
        })
        .map_err(|e| Reported::from_error(e, &root));
    world.out_dir = Some(out.to_path_buf());
    world.built = Some(result);
}

#[when("the site is built")]
fn built(world: &mut SiteWorld) {
    let out = if matches!(world.site, Some(Site::Fixture(_))) {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("public");
        world.out_tmp = Some(tmp);
        out
    } else {
        world.out_dir()
    };
    build_into(world, &out);
}

/// The same as `When the site is built`, for scenarios that build twice.
#[when("the site is built again")]
fn built_again(world: &mut SiteWorld) {
    built(world);
}

#[when(expr = "the site is built into {string}")]
fn built_into(world: &mut SiteWorld, dir: String) {
    let out = world.root().join(dir);
    build_into(world, &out);
}

fn build(world: &SiteWorld) -> &Build {
    match world
        .built
        .as_ref()
        .expect("no `When the site is built` step ran")
    {
        Ok(build) => build,
        Err(errors) => panic!("the build failed:\n{errors:#?}"),
    }
}

#[then("building succeeds")]
fn succeeds(world: &mut SiteWorld) {
    build(world);
}

#[then(expr = "building fails with the error {string} at {string}")]
fn fails_with_one(world: &mut SiteWorld, code: String, location: String) {
    assert_errors(
        world.built.as_ref().map(|r| r.as_ref().map(|_| ())),
        vec![Reported { code, location }],
    );
}

#[then("building fails with these errors:")]
fn fails_with_table(world: &mut SiteWorld, step: &Step) {
    assert_errors(
        world.built.as_ref().map(|r| r.as_ref().map(|_| ())),
        expected_errors(step),
    );
}

// What a build did.

fn sorted(mut items: Vec<String>) -> Vec<String> {
    items.sort();
    items
}

#[then("these outputs were rebuilt:")]
fn rebuilt(world: &mut SiteWorld, step: &Step) {
    let actual: Vec<String> = build(world)
        .rebuilt()
        .flat_map(|b| b.artifact.outputs.clone())
        .collect();
    assert_eq!(sorted(actual), sorted(column(step)), "rebuilt outputs");
}

#[then("nothing was rebuilt")]
fn nothing_rebuilt(world: &mut SiteWorld) {
    let actual: Vec<&String> = build(world)
        .rebuilt()
        .flat_map(|b| &b.artifact.outputs)
        .collect();
    assert!(actual.is_empty(), "rebuilt: {actual:?}");
}

#[then("these files were removed from the output:")]
fn removed(world: &mut SiteWorld, step: &Step) {
    assert_eq!(
        build(world).removed,
        sorted(column(step)),
        "removed outputs"
    );
}

/// Builds the site again from nothing, into a temporary directory with its
/// own state, and compares every file with the output under test.
#[then("the output is the same as a clean build")]
fn same_as_clean(world: &mut SiteWorld) {
    let root = world.root();
    let tmp = tempfile::tempdir().unwrap();
    let clean = tmp.path().join("public");
    let project = Project::open(&root).unwrap();
    motabhai_build::build_with_state(&project, &clean, &tmp.path().join("state.sqlite"))
        .unwrap_or_else(|e| panic!("the clean build failed: {e:?}"));
    let files = |dir: &Path| {
        let mut errors = Vec::new();
        let files: Vec<String> = motabhai_render::walk(dir, &mut errors)
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
        files
    };
    let out = world.out_dir();
    let expected = files(&clean);
    assert_eq!(files(&out), expected, "files differ from a clean build");
    for file in expected {
        let a = std::fs::read(out.join(&file)).unwrap();
        let b = std::fs::read(clean.join(&file)).unwrap();
        assert!(
            a == b,
            "{file} differs from a clean build\n--- clean\n{}\n--- incremental\n{}",
            String::from_utf8_lossy(&b),
            String::from_utf8_lossy(&a)
        );
    }
}

#[when(expr = "the built file {string} is removed")]
fn remove_built(world: &mut SiteWorld, path: String) {
    std::fs::remove_file(world.out_dir().join(path)).unwrap();
}

#[when("the build state is damaged")]
fn damage_state(world: &mut SiteWorld) {
    let dir = world.root().join(motabhai_build::STATE_DIR);
    let entries = std::fs::read_dir(&dir).expect("there is no build state");
    for entry in entries {
        std::fs::write(entry.unwrap().path(), "not a database").unwrap();
    }
}

// Built files.

fn read_built(world: &mut SiteWorld, path: &str) -> String {
    let file = world.out_dir().join(path);
    std::fs::read_to_string(&file)
        .unwrap_or_else(|e| panic!("cannot read the built file {path:?}: {e}"))
}

#[then(expr = "the built file {string} is:")]
fn built_file_is(world: &mut SiteWorld, step: &Step, path: String) {
    let actual = read_built(world, &path);
    assert_eq!(actual.trim_end(), docstring(step).trim_end(), "{path}");
}

#[then(expr = "the built file {string} contains {string}")]
fn built_file_contains(world: &mut SiteWorld, path: String, text: String) {
    let actual = read_built(world, &path);
    assert!(actual.contains(&text), "{text:?} not in {path}:\n{actual}");
}

#[then(expr = "the built file {string} is a copy of {string}")]
fn built_file_copies(world: &mut SiteWorld, path: String, source: String) {
    let built = std::fs::read(world.out_dir().join(&path)).unwrap();
    let original = std::fs::read(world.root().join(&source)).unwrap();
    assert!(built == original, "{path} differs from {source}");
}

#[then(expr = "there is no built file {string}")]
fn no_built_file(world: &mut SiteWorld, path: String) {
    let file = world.out_dir().join(&path);
    assert!(!file.exists(), "{path} was built");
}

#[then("the built files are:")]
fn built_files(world: &mut SiteWorld, step: &Step) {
    let mut errors = Vec::new();
    let actual: Vec<String> = motabhai_render::walk(&world.out_dir(), &mut errors)
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(actual, column(step));
}

/// Compares a built file with `features/snapshots/<name>`. A missing
/// snapshot is written and the step fails, so it gets reviewed; set
/// `UPDATE_SNAPSHOTS=1` to rewrite snapshots that changed on purpose.
#[then(expr = "the built file {string} matches the snapshot {string}")]
fn matches_snapshot(world: &mut SiteWorld, path: String, name: String) {
    let actual = read_built(world, &path);
    let snapshot = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../features/snapshots")
        .join(&name);
    let update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    match std::fs::read_to_string(&snapshot) {
        Ok(expected) if !update => assert!(
            expected == actual,
            "{path} differs from the snapshot {name}; rerun with UPDATE_SNAPSHOTS=1 if the change is intended\n--- expected\n{expected}\n--- actual\n{actual}"
        ),
        _ => {
            std::fs::create_dir_all(snapshot.parent().unwrap()).unwrap();
            std::fs::write(&snapshot, &actual).unwrap();
            assert!(
                update,
                "wrote the new snapshot {name}; review it and run again"
            );
        }
    }
}

#[then(expr = "the inputs of {string} are:")]
fn inputs_are(world: &mut SiteWorld, step: &Step, output: String) {
    let built = build(world)
        .by_output(&output)
        .unwrap_or_else(|| panic!("nothing was built to {output:?}"));
    let actual: Vec<String> = built.inputs.iter().map(ToString::to_string).collect();
    assert_eq!(actual, column(step), "inputs of {output}");
}

// Files in the site.

#[then(expr = "the file {string} exists")]
fn file_exists(world: &mut SiteWorld, path: String) {
    assert!(world.root().join(&path).exists(), "{path} does not exist");
}

#[then(expr = "there is no file {string}")]
fn no_file(world: &mut SiteWorld, path: String) {
    assert!(!world.root().join(&path).exists(), "{path} exists");
}

#[then(expr = "the file {string} contains {string}")]
fn file_contains(world: &mut SiteWorld, path: String, text: String) {
    let actual = std::fs::read_to_string(world.root().join(&path))
        .unwrap_or_else(|e| panic!("cannot read {path:?}: {e}"));
    assert!(actual.contains(&text), "{text:?} not in {path}:\n{actual}");
}
