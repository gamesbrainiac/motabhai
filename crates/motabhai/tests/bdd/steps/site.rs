//! Setting up sites, loading them, and checking the errors they report.

use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use motabhai_core::{Database, Project};

use super::{docstring, rows};
use crate::{Reported, Site, SiteWorld, fixtures};

#[given(expr = "the fixture site {string}")]
fn fixture_site(world: &mut SiteWorld, name: String) {
    let path = fixtures().join(&name);
    assert!(path.is_dir(), "no fixture named {name:?}");
    world.site = Some(Site::Fixture(path));
}

#[given(expr = "a copy of the fixture site {string}")]
fn fixture_copy(world: &mut SiteWorld, name: String) {
    let path = fixtures().join(&name);
    assert!(path.is_dir(), "no fixture named {name:?}");
    world.site = Some(Site::copy_of(&path));
}

/// The documentation site in `docs/`, copied so building it writes nothing
/// into the repository.
#[given("a copy of the documentation site")]
fn docs_copy(world: &mut SiteWorld) {
    let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    world.site = Some(Site::copy_of(&docs.canonicalize().unwrap()));
}

#[given("an empty directory")]
fn empty_directory(world: &mut SiteWorld) {
    world.site = Some(Site::empty());
}

#[given("a new site")]
fn new_site(world: &mut SiteWorld) {
    world.site = Some(Site::temporary());
}

#[given(expr = "the file {string}:")]
fn file_with(world: &mut SiteWorld, step: &Step, path: String) {
    write(world, &path, &docstring(step));
}

#[given(expr = "the empty file {string}")]
fn empty_file(world: &mut SiteWorld, path: String) {
    write(world, &path, "");
}

#[given(expr = "the directory {string}")]
fn directory(world: &mut SiteWorld, path: String) {
    std::fs::create_dir_all(world.root().join(path)).unwrap();
}

#[when(expr = "the file {string} now contains:")]
fn file_changed(world: &mut SiteWorld, step: &Step, path: String) {
    write(world, &path, &docstring(step));
}

/// Sets the file's modification time, for what lists pages by it.
#[given(regex = r#"^the file "([^"]*)" was last changed (\d+) minutes? ago$"#)]
fn file_changed_ago(world: &mut SiteWorld, path: String, minutes: u64) {
    let file = std::fs::File::options()
        .write(true)
        .open(world.root().join(&path))
        .unwrap_or_else(|e| panic!("cannot open {path}: {e}"));
    let at = std::time::SystemTime::now() - std::time::Duration::from_secs(minutes * 60);
    file.set_modified(at).unwrap();
}

#[when(expr = "the file {string} is removed")]
fn file_removed(world: &mut SiteWorld, path: String) {
    std::fs::remove_file(world.root().join(path)).unwrap();
}

#[when(expr = "the directory {string} is removed")]
fn directory_removed(world: &mut SiteWorld, path: String) {
    std::fs::remove_dir_all(world.root().join(path)).unwrap();
}

/// A blog at `/blog` with `count` posts, `post-0001` and up, each showing
/// its neighbours through `prev` and `next`, and an index listing them all.
#[given(expr = "a generated blog with {int} posts")]
fn generated_blog(world: &mut SiteWorld, count: usize) {
    write(
        world,
        "models/blog.toml",
        "[children]\nmodel = \"post\"\n\n[fields.title]\ntype = \"string\"\n",
    );
    write(
        world,
        "models/post.toml",
        "[fields.title]\ntype = \"string\"\n\n[fields.pub_date]\ntype = \"date\"\n\n\
         [fields.body]\ntype = \"markdown\"\nbody = true\n",
    );
    write(
        world,
        "templates/blog.html",
        "<h1>{{ this.title }}</h1>\n{% for post in this.children %}\
         <a href=\"{{ post|url }}\">{{ post.title }}</a>\n{% endfor %}",
    );
    write(
        world,
        "templates/post.html",
        "<h1>{{ this.title }}</h1>\n<time>{{ this.pub_date }}</time>\n{{ this.body }}\n\
         {% if this.prev %}<a href=\"{{ this.prev|url }}\">{{ this.prev.title }}</a>{% endif %}\n\
         {% if this.next %}<a href=\"{{ this.next|url }}\">{{ this.next.title }}</a>{% endif %}\n",
    );
    write(
        world,
        "content/blog/index.md",
        "+++\n_model = \"blog\"\ntitle = \"Blog\"\n+++\n",
    );
    for n in 1..=count {
        write(
            world,
            &format!("content/blog/post-{n:04}/index.md"),
            &format!(
                "+++\ntitle = \"Post {n}\"\npub_date = 2026-01-01\n+++\n\nThe body of post {n}.\n"
            ),
        );
    }
}

pub(super) fn write(world: &mut SiteWorld, path: &str, text: &str) {
    write_bytes(world, path, text.as_bytes());
}

pub(super) fn write_bytes(world: &mut SiteWorld, path: &str, bytes: &[u8]) {
    assert!(
        !matches!(world.site, Some(Site::Fixture(_))),
        "fixtures are read-only; start from `Given a new site`"
    );
    let path = world.root().join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

#[when("the site is loaded")]
fn load(world: &mut SiteWorld) {
    let root = world.root();
    let result = Project::open(&root)
        .and_then(|project| Database::load(&project))
        .map_err(|e| Reported::from_error(e, &root));
    world.loaded = Some(result);
}

/// The same as `When the site is loaded`, for use in a `Background`.
#[given("the site has been loaded")]
fn loaded(world: &mut SiteWorld) {
    load(world);
}

#[then("loading succeeds")]
fn loading_succeeds(world: &mut SiteWorld) {
    world.db();
}

#[then(expr = "loading fails with the error {string} at {string}")]
fn fails_with_one(world: &mut SiteWorld, code: String, location: String) {
    assert_errors(
        world.loaded.as_ref().map(|r| r.as_ref().map(|_| ())),
        vec![Reported { code, location }],
    );
}

#[then("loading fails with these errors:")]
fn fails_with_table(world: &mut SiteWorld, step: &Step) {
    assert_errors(
        world.loaded.as_ref().map(|r| r.as_ref().map(|_| ())),
        expected_errors(step),
    );
}

/// Reads a `| code | location |` table.
pub(super) fn expected_errors(step: &Step) -> Vec<Reported> {
    rows(step, true)
        .into_iter()
        .map(|row| Reported {
            code: row[0].clone(),
            location: row.get(1).cloned().unwrap_or_default(),
        })
        .collect()
}

/// Checks that exactly the expected errors were reported, in any order.
pub(super) fn assert_errors(
    result: Option<Result<(), &Vec<Reported>>>,
    mut expected: Vec<Reported>,
) {
    let Err(actual) = result.expect("nothing was loaded") else {
        panic!("expected errors, but loading succeeded");
    };
    let mut actual = actual.clone();
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected, "reported errors differ from expected");
}
