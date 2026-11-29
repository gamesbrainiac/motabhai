//! Rendering one record with a template written in the scenario.
//!
//! `When the record "/x" is rendered with:` writes the doc string to
//! `templates/scenario.html`, loads the site and renders the record with
//! that template, so errors point at `templates/scenario.html:line:col`.

use std::sync::Arc;

use cucumber::gherkin::Step;
use cucumber::{then, when};
use motabhai_core::{Database, Project};
use motabhai_render::Renderer;

use super::docstring;
use super::site::assert_errors;
use crate::{Reported, SiteWorld};

const TEMPLATE: &str = "scenario.html";

#[when(expr = "the record {string} is rendered with:")]
fn rendered_with(world: &mut SiteWorld, step: &Step, path: String) {
    let root = world.root();
    let template = root.join("templates").join(TEMPLATE);
    std::fs::create_dir_all(template.parent().unwrap()).unwrap();
    std::fs::write(&template, docstring(step)).unwrap();
    let result = Project::open(&root).and_then(|project| {
        let db = Arc::new(Database::load(&project)?);
        let renderer = Renderer::new(&project, db.clone())?;
        let record = db
            .by_key(&path)
            .unwrap_or_else(|| panic!("there is no record {path:?}"));
        renderer.render_with(record, TEMPLATE)
    });
    world.rendered = Some(result.map_err(|e| Reported::from_error(e, &root)));
}

fn result(world: &SiteWorld) -> &str {
    match world.rendered.as_ref().expect("nothing was rendered") {
        Ok(rendered) => &rendered.output,
        Err(errors) => panic!("rendering failed:\n{errors:#?}"),
    }
}

#[then(expr = "the result is {string}")]
fn result_is(world: &mut SiteWorld, expected: String) {
    assert_eq!(result(world).trim_end(), expected);
}

#[then("the result is:")]
fn result_is_doc(world: &mut SiteWorld, step: &Step) {
    assert_eq!(result(world).trim_end(), docstring(step).trim_end());
}

#[then(expr = "the result contains {string}")]
fn result_contains(world: &mut SiteWorld, text: String) {
    let actual = result(world);
    assert!(actual.contains(&text), "{text:?} not in:\n{actual}");
}

#[then(expr = "rendering fails with the error {string} at {string}")]
fn fails_with(world: &mut SiteWorld, code: String, location: String) {
    assert_errors(
        world.rendered.as_ref().map(|r| r.as_ref().map(|_| ())),
        vec![Reported { code, location }],
    );
}
