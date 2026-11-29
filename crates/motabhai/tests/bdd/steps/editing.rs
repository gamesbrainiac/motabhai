//! Saving records as the admin UI does, without a server.

use cucumber::gherkin::Step;
use cucumber::{then, when};
use motabhai_core::edit::{self, Changes, EditProblem, Input};
use motabhai_core::{Database, Project};

use super::rows;
use crate::SiteWorld;

/// Each `| field | value |` row adds a value, as typed into a form, to
/// that field's input.
#[when(expr = "the record {string} is saved with:")]
fn saved_with(world: &mut SiteWorld, step: &Step, key: String) {
    let root = world.root();
    let project = Project::open(&root).expect("the project does not open");
    let db = Database::load(&project).expect("the site does not load");
    let mut changes = Changes::default();
    for row in rows(step, true) {
        let values = changes
            .fields
            .entry(row[0].clone())
            .or_insert_with(|| Input::Values(Vec::new()));
        if let Input::Values(values) = values {
            values.push(row.get(1).cloned().unwrap_or_default());
        }
    }
    world.saved = Some(edit::save(&db, &key, &changes));
}

fn saved(world: &SiteWorld) -> &Result<(), Vec<EditProblem>> {
    world.saved.as_ref().expect("nothing was saved")
}

#[then("saving succeeds")]
fn succeeds(world: &mut SiteWorld) {
    if let Err(problems) = saved(world) {
        panic!("saving failed:\n{problems:#?}");
    }
}

#[then(expr = "saving fails with the error {string} on {string}")]
fn fails_on(world: &mut SiteWorld, code: String, field: String) {
    let Err(problems) = saved(world) else {
        panic!("saving succeeded");
    };
    let actual: Vec<(&str, &str)> = problems
        .iter()
        .map(|p| (p.code.as_str(), p.field.as_str()))
        .collect();
    assert_eq!(actual, [(code.as_str(), field.as_str())], "{problems:#?}");
}
