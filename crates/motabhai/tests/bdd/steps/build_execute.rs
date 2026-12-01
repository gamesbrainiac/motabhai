//! Steps for `motabhai build --execute` (`features/cli/build.feature`).
//!
//! Only what the existing vocabulary lacks (see also `jupyter.rs`,
//! `notebooks.rs`, `notebook_render.rs`, `build.rs` and `cli.rs`):
//!
//! - `Given a site for notebook posts` writes models `page`, `blog` and
//!   `blog-post` (formats Markdown and notebook, a `title` field and a body),
//!   templates that print the title and the body, and the home and blog
//!   index pages, so a scenario only adds `content/blog/<post>/index.ipynb`.
//!   It does not write `motabhai.toml`'s `[notebook]` table.
//! - `Given the site's notebook timeout is <n> second(s)` sets
//!   `[notebook] timeout`, keeping the rest of `motabhai.toml`.
//! - `Given running cells in the admin is turned off in the site` sets
//!   `[notebook] execute = false` (after `the site uses the test Jupyter`,
//!   which turns it on).
//! - `Given the site's Jupyter command is "<command>"` sets
//!   `[notebook] jupyter`, for a command that does not exist.
//! - `Given|When the state of every file under "<dir>" is remembered` and
//!   `Then every file under "<dir>" is unchanged` compare each file's bytes
//!   and modification time, and that no file appeared or went.

use std::fmt::Write as _;
use std::path::Path;

use cucumber::{given, then, when};
use sha2::{Digest, Sha256};

use super::jupyter::set_notebook;
use super::site::write_bytes;
use crate::SiteWorld;

const FILES: &[(&str, &str)] = &[
    ("models/page.toml", "[fields.title]\ntype = \"string\"\n"),
    ("models/blog.toml", "[children]\nmodel = \"blog-post\"\n"),
    (
        "models/blog-post.toml",
        "[model]\nformats = [\"markdown\", \"notebook\"]\n\n[fields.title]\ntype = \"string\"\n\n\
         [fields.body]\ntype = \"markdown\"\nbody = true\n",
    ),
    ("templates/page.html", "{{ this.title }}"),
    ("templates/blog.html", "Blog"),
    (
        "templates/blog-post.html",
        "<h1>{{ this.title }}</h1><main>{{ this.body }}</main>",
    ),
    ("content/index.md", ""),
    ("content/blog/index.md", "+++\n_model = \"blog\"\n+++\n"),
];

#[given("a site for notebook posts")]
fn site_for_notebook_posts(world: &mut SiteWorld) {
    world.site = Some(crate::Site::temporary());
    for (path, text) in FILES {
        write_bytes(world, path, text.as_bytes());
    }
}

#[given(expr = "the site's notebook timeout is {int} second(s)")]
fn timeout(world: &mut SiteWorld, seconds: i64) {
    set_notebook(world, "timeout", toml::Value::Integer(seconds));
}

#[given("running cells in the admin is turned off in the site")]
fn turned_off(world: &mut SiteWorld) {
    set_notebook(world, "execute", toml::Value::Boolean(false));
}

#[given(expr = "the site's Jupyter command is {string}")]
#[when(expr = "the site's Jupyter command is {string}")]
fn jupyter_command(world: &mut SiteWorld, command: String) {
    set_notebook(world, "jupyter", toml::Value::String(command));
}

/// Every file under `dir` with its modification time and a hash of its
/// bytes, one per line, in path order.
fn snapshot(root: &Path, dir: &str) -> String {
    fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&root.join(dir), &mut files);
    let mut text = String::new();
    for file in files {
        let bytes = std::fs::read(&file).unwrap();
        let nanos = std::fs::metadata(&file)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        let mut hash = String::new();
        for byte in Sha256::digest(&bytes) {
            let _ = write!(hash, "{byte:02x}");
        }
        let name = file.strip_prefix(root).unwrap().to_string_lossy();
        let _ = writeln!(text, "{name} {nanos} {hash}");
    }
    text
}

fn key(dir: &str) -> String {
    format!("tree state: {dir}")
}

#[given(expr = "the state of every file under {string} is remembered")]
#[when(expr = "the state of every file under {string} is remembered")]
fn remember(world: &mut SiteWorld, dir: String) {
    let state = snapshot(&world.root(), &dir);
    assert!(!state.is_empty(), "there are no files under {dir:?}");
    world.remembered.insert(key(&dir), state);
}

#[then(expr = "every file under {string} is unchanged")]
fn unchanged(world: &mut SiteWorld, dir: String) {
    let before = world
        .remembered
        .get(&key(&dir))
        .unwrap_or_else(|| panic!("the files under {dir:?} were never remembered"))
        .clone();
    let now = snapshot(&world.root(), &dir);
    assert_eq!(
        now, before,
        "the files under {dir} changed (name, modification time in nanoseconds, content hash)"
    );
}
