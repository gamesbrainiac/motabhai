//! Building sites and checking the files they produce.
//!
//! `When the site is built` builds into `public/` in the site, or into a
//! temporary directory for a read-only fixture. "Built file" steps read
//! from that output directory; "file" steps read from the site root.

use std::path::Path;

use cucumber::gherkin::Step;
use cucumber::{then, when};
use motabhai_build::{Build, Options};
use motabhai_core::Project;

use super::site::{assert_errors, expected_errors};
use super::{column, docstring};
use crate::{Reported, Site, SiteWorld};

fn build_into(world: &mut SiteWorld, out: &Path) {
    let root = world.root();
    let mut options = Options::new().with_tailwind(world.tailwind());
    // A read-only fixture keeps its build state beside its output.
    if let Some(tmp) = &world.out_tmp {
        options = options.with_state_file(tmp.path().join("state.sqlite"));
    }
    let result = Project::open(&root)
        .and_then(|project| motabhai_build::build_with(&project, out, &options))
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

/// For errors that point at no file, such as a failed download.
#[then(expr = "building fails with the error {string}")]
fn fails_with_code(world: &mut SiteWorld, code: String) {
    let Some(Err(errors)) = &world.built else {
        panic!("expected the build to fail");
    };
    let codes: Vec<&str> = errors.iter().map(|e| e.code.as_str()).collect();
    assert_eq!(codes, [code.as_str()], "reported errors: {errors:#?}");
}

#[then("building fails with these errors:")]
fn fails_with_table(world: &mut SiteWorld, step: &Step) {
    assert_errors(
        world.built.as_ref().map(|r| r.as_ref().map(|_| ())),
        expected_errors(step),
    );
}

// Fingerprinted names. In a path or text a step expects, `{hash}` stands
// for the 8 hexadecimal digits of a fingerprint, as in
// `css/main.{hash}.css`.

const HASH: &str = "{hash}";

/// The length of the match of `pattern` at the start of `text`, if any.
fn match_at(pattern: &str, text: &str) -> Option<usize> {
    let mut parts = pattern.split(HASH);
    let first = parts.next().unwrap_or_default();
    let mut at = first.len();
    if !text.starts_with(first) {
        return None;
    }
    for part in parts {
        let digits = text.get(at..at + 8)?;
        if !digits
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        {
            return None;
        }
        at += 8;
        if !text[at..].starts_with(part) {
            return None;
        }
        at += part.len();
    }
    Some(at)
}

/// Whether all of `text` matches `pattern`.
pub(super) fn matches(pattern: &str, text: &str) -> bool {
    match_at(pattern, text) == Some(text.len())
}

/// Whether `text` contains a match of `pattern`.
pub(super) fn contains(text: &str, pattern: &str) -> bool {
    (0..=text.len())
        .filter(|i| text.is_char_boundary(*i))
        .any(|i| match_at(pattern, &text[i..]).is_some())
}

/// Checks that `actual` and `expected` (patterns) match one to one, in any
/// order.
fn assert_match_all(actual: &[String], expected: &[String], what: &str) {
    let mut left: Vec<&String> = actual.iter().collect();
    for pattern in expected {
        let found = left.iter().position(|a| matches(pattern, a));
        let Some(index) = found else {
            panic!("{what}: nothing matches {pattern:?} in {actual:?}");
        };
        left.remove(index);
    }
    assert!(
        left.is_empty(),
        "{what}: unexpected {left:?} (expected {expected:?})"
    );
}

/// The built file a path pattern names: the one file in the output
/// directory that matches it.
pub(super) fn built_path(world: &mut SiteWorld, pattern: &str) -> String {
    if !pattern.contains(HASH) {
        return pattern.to_owned();
    }
    let mut errors = Vec::new();
    let found: Vec<String> = motabhai_render::walk(&world.out_dir(), &mut errors)
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| matches(pattern, path))
        .collect();
    match found.as_slice() {
        [one] => one.clone(),
        _ => panic!("expected one built file like {pattern:?}, found {found:?}"),
    }
}

// What a build did.

#[then("these outputs were rebuilt:")]
fn rebuilt(world: &mut SiteWorld, step: &Step) {
    let actual: Vec<String> = build(world)
        .rebuilt()
        .flat_map(|b| b.artifact.outputs.clone())
        .collect();
    assert_match_all(&actual, &column(step), "rebuilt outputs");
}

#[then("nothing was rebuilt")]
fn nothing_rebuilt(world: &mut SiteWorld) {
    let actual: Vec<&String> = build(world)
        .rebuilt()
        .flat_map(|b| &b.artifact.outputs)
        .collect();
    assert!(actual.is_empty(), "rebuilt: {actual:?}");
}

#[then("nothing was removed from the output")]
fn nothing_removed(world: &mut SiteWorld) {
    let removed = &build(world).removed;
    assert!(removed.is_empty(), "removed: {removed:?}");
}

#[then("these files were removed from the output:")]
fn removed(world: &mut SiteWorld, step: &Step) {
    let removed = build(world).removed.clone();
    assert_match_all(&removed, &column(step), "removed outputs");
}

/// Builds the site again from nothing, into a temporary directory with its
/// own state, and compares every file with the output under test.
#[then("the output is the same as a clean build")]
fn same_as_clean(world: &mut SiteWorld) {
    let root = world.root();
    let tmp = tempfile::tempdir().unwrap();
    let clean = tmp.path().join("public");
    let project = Project::open(&root).unwrap();
    let options = Options::new()
        .with_tailwind(world.tailwind())
        .with_state_file(tmp.path().join("state.sqlite"));
    motabhai_build::build_with(&project, &clean, &options)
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
    let path = built_path(world, path);
    let file = world.out_dir().join(&path);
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
    assert!(
        contains(&actual, &text),
        "{text:?} not in {path}:\n{actual}"
    );
}

#[then(expr = "the built file {string} is a copy of {string}")]
fn built_file_copies(world: &mut SiteWorld, path: String, source: String) {
    let path = built_path(world, &path);
    let built = std::fs::read(world.out_dir().join(&path)).unwrap();
    let original = std::fs::read(world.root().join(&source)).unwrap();
    assert!(built == original, "{path} differs from {source}");
}

#[then(expr = "there is no built file {string}")]
fn no_built_file(world: &mut SiteWorld, path: String) {
    let mut errors = Vec::new();
    let found: Vec<String> = motabhai_render::walk(&world.out_dir(), &mut errors)
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| matches(&path, p))
        .collect();
    assert!(found.is_empty(), "{path} was built: {found:?}");
    if !path.contains(HASH) {
        assert!(!world.out_dir().join(&path).exists(), "{path} exists");
    }
}

#[then("the built files are:")]
fn built_files(world: &mut SiteWorld, step: &Step) {
    let mut errors = Vec::new();
    let actual: Vec<String> = motabhai_render::walk(&world.out_dir(), &mut errors)
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let expected = column(step);
    assert_eq!(actual.len(), expected.len(), "built files: {actual:?}");
    for (actual, pattern) in actual.iter().zip(&expected) {
        assert!(
            matches(pattern, actual),
            "built files: {actual:?} does not match {pattern:?}"
        );
    }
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
    let output = built_path(world, &output);
    let built = build(world)
        .by_output(&output)
        .unwrap_or_else(|| panic!("nothing was built to {output:?}"));
    let actual: Vec<String> = built.inputs.iter().map(ToString::to_string).collect();
    assert_eq!(actual, column(step), "inputs of {output}");
}

// Files in the site.

/// `{hash}` may stand for a fingerprint in the file's name.
#[then(expr = "the file {string} exists")]
fn file_exists(world: &mut SiteWorld, path: String) {
    let file = world.root().join(&path);
    if !path.contains(HASH) {
        assert!(file.exists(), "{path} does not exist");
        return;
    }
    let (dir, name) = path.rsplit_once('/').unwrap_or((".", &path));
    let found = std::fs::read_dir(world.root().join(dir))
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| matches(name, &e.file_name().to_string_lossy()));
    assert!(found, "nothing like {path} exists");
}

#[then(expr = "there is no file {string}")]
fn no_file(world: &mut SiteWorld, path: String) {
    assert!(!world.root().join(&path).exists(), "{path} exists");
}

#[then(expr = "the directory {string} holds {int} file(s)")]
fn directory_holds(world: &mut SiteWorld, path: String, count: usize) {
    let found = std::fs::read_dir(world.root().join(&path))
        .map_or(0, |entries| entries.filter_map(Result::ok).count());
    assert_eq!(found, count, "files in {path}");
}

#[then(expr = "the file {string} contains {string}")]
fn file_contains(world: &mut SiteWorld, path: String, text: String) {
    let actual = std::fs::read_to_string(world.root().join(&path))
        .unwrap_or_else(|e| panic!("cannot read {path:?}: {e}"));
    assert!(actual.contains(&text), "{text:?} not in {path}:\n{actual}");
}

#[then(expr = "the file {string} does not contain {string}")]
fn file_lacks(world: &mut SiteWorld, path: String, text: String) {
    let actual = std::fs::read_to_string(world.root().join(&path))
        .unwrap_or_else(|e| panic!("cannot read {path:?}: {e}"));
    assert!(!actual.contains(&text), "{text:?} is in {path}:\n{actual}");
}

#[then(expr = "the file {string} contains this motabhai's version")]
fn file_contains_version(world: &mut SiteWorld, path: String) {
    file_contains(world, path, env!("CARGO_PKG_VERSION").to_owned());
}

#[then(expr = "the file {string} is:")]
fn file_is(world: &mut SiteWorld, step: &Step, path: String) {
    let actual = std::fs::read_to_string(world.root().join(&path))
        .unwrap_or_else(|e| panic!("cannot read {path:?}: {e}"));
    let expected = super::docstring(step);
    assert_eq!(
        actual.trim_end_matches('\n'),
        expected.trim_end_matches('\n'),
        "{path} differs"
    );
}
