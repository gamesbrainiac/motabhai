//! Running the real `motabhai` binary.

use std::path::Path;
use std::process::Command;

use cucumber::gherkin::Step;
use cucumber::{then, when};

use super::site::expected_errors;
use crate::{SiteWorld, fixtures};

fn run(world: &mut SiteWorld, dir: &Path, args: &str) {
    let env = world.tools().env();
    let mut command = Command::new(env!("CARGO_BIN_EXE_motabhai"));
    for var in super::tailwind::CLEARED_VARS {
        command.env_remove(var);
    }
    let output = command
        .envs(env)
        .args(args.split_whitespace())
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env("COLUMNS", "200")
        .output()
        .expect("failed to run motabhai");
    world.output = Some(output);
}

#[when(expr = "I run {string} in the fixture directory {string}")]
fn run_in_fixture(world: &mut SiteWorld, args: String, dir: String) {
    let dir = fixtures().join(dir);
    run(world, &dir, &args);
}

#[when(expr = "I run {string} in the site")]
fn run_in_site(world: &mut SiteWorld, args: String) {
    let dir = world.root();
    run(world, &dir, &args);
}

#[when(expr = "I run {string} in the site directory {string}")]
fn run_in_site_dir(world: &mut SiteWorld, args: String, dir: String) {
    let dir = world.root().join(dir);
    run(world, &dir, &args);
}

/// From a directory outside the site, naming it with `--project <root>`.
#[when(expr = "I run {string} outside the site, naming it with --project")]
fn run_naming_project(world: &mut SiteWorld, args: String) {
    let root = world.root();
    let dir = tempfile::tempdir().unwrap();
    let args = format!("{args} --project {}", root.display());
    run(world, dir.path(), &args);
}

#[when(expr = "I run {string} outside any project")]
fn run_outside(world: &mut SiteWorld, args: String) {
    let dir = tempfile::tempdir().unwrap();
    run(world, dir.path(), &args);
}

fn stdout(world: &SiteWorld) -> String {
    let output = world.output.as_ref().expect("no command was run");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Standard error with `/` as the path separator on every platform.
fn stderr(world: &SiteWorld) -> String {
    let output = world.output.as_ref().expect("no command was run");
    String::from_utf8_lossy(&output.stderr).replace('\\', "/")
}

#[then("the command succeeds")]
fn succeeds(world: &mut SiteWorld) {
    let status = world.output.as_ref().expect("no command was run").status;
    assert!(status.success(), "the command failed:\n{}", stderr(world));
}

#[then("the command fails")]
fn fails(world: &mut SiteWorld) {
    let status = world.output.as_ref().expect("no command was run").status;
    assert!(
        !status.success(),
        "the command succeeded:\n{}",
        stdout(world)
    );
}

#[then(expr = "the output says {string}")]
fn stdout_contains(world: &mut SiteWorld, text: String) {
    let out = stdout(world);
    assert!(out.contains(&text), "{text:?} not in:\n{out}");
}

#[then(expr = "the error output says {string}")]
fn stderr_contains(world: &mut SiteWorld, text: String) {
    let err = stderr(world);
    assert!(err.contains(&text), "{text:?} not in:\n{err}");
}

/// Each row's code and location (`path:line:col`) must both appear, and the
/// summary must count exactly the listed errors.
#[then("the error output reports these errors:")]
fn reports(world: &mut SiteWorld, step: &Step) {
    let err = stderr(world);
    let expected = expected_errors(step);
    if expected.len() > 1 {
        let summary = format!("found {} errors", expected.len());
        assert!(err.contains(&summary), "{summary:?} not in:\n{err}");
    }
    for e in &expected {
        assert_eq!(
            err.matches(&e.code).count(),
            expected.iter().filter(|x| x.code == e.code).count(),
            "wrong number of {} in:\n{err}",
            e.code
        );
        assert!(err.contains(&e.location), "{:?} not in:\n{err}", e.location);
    }
}
