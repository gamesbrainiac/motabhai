//! Checking loaded models, records, the record tree and URL resolution.
//!
//! Records are named by key: a content path such as `/blog` for the
//! primary language, or `de:/blog` for another.

use cucumber::gherkin::Step;
use cucumber::then;
use motabhai_core::{Record, Resolved};

use super::{column, rows, same, value};
use crate::SiteWorld;

fn record<'w>(world: &'w SiteWorld, key: &str) -> &'w Record {
    world
        .db()
        .by_key(key)
        .unwrap_or_else(|| panic!("there is no record {key:?}"))
}

// Counts.

#[then(expr = "the site has {int} record(s)")]
fn record_count(world: &mut SiteWorld, n: usize) {
    assert_eq!(world.db().len(), n);
}

#[then(expr = "the site has {int} model(s)")]
fn model_count(world: &mut SiteWorld, n: usize) {
    assert_eq!(world.db().models().len(), n);
}

// Models.

#[then(expr = "the model {string} has the fields:")]
fn model_fields(world: &mut SiteWorld, step: &Step, id: String) {
    let model = world.db().model(&id).expect("no such model");
    let actual: Vec<Vec<String>> = model
        .fields
        .iter()
        .map(|f| {
            vec![
                f.name.clone(),
                f.ty.name().to_owned(),
                f.label.clone(),
                if f.required { "yes" } else { "no" }.to_owned(),
                if f.body { "yes" } else { "no" }.to_owned(),
            ]
        })
        .collect();
    assert_eq!(actual, rows(step, true), "fields of {id:?}");
}

#[then(expr = "the model {string} has the label {string}")]
fn model_label(world: &mut SiteWorld, id: String, label: String) {
    assert_eq!(world.db().model(&id).expect("no such model").label, label);
}

#[then(expr = "the model {string} uses the template {string}")]
fn model_template(world: &mut SiteWorld, id: String, template: String) {
    assert_eq!(
        world.db().model(&id).expect("no such model").template,
        template
    );
}

// Record fields.

#[then(regex = r#"^the record "([^"]*)" has (\S+) = (.+)$"#)]
fn field_equals(world: &mut SiteWorld, path: String, field: String, literal: String) {
    let expected = value(&literal);
    let actual = record(world, &path)
        .get(&field)
        .unwrap_or_else(|| panic!("{path:?} has no {field:?}"));
    assert!(
        same(&actual, &expected),
        "{path:?} has {field} = {actual:?}, expected {expected:?}"
    );
}

#[then(expr = "the record {string} has no field {word}")]
fn field_missing(world: &mut SiteWorld, path: String, field: String) {
    let actual = record(world, &path).get(&field);
    assert!(actual.is_none(), "{path:?} has {field} = {actual:?}");
}

#[then(expr = "the record {string} has the Markdown {word}:")]
fn markdown_field(world: &mut SiteWorld, step: &Step, path: String, field: String) {
    let actual = record(world, &path).get(&field).expect("no such field");
    assert_eq!(
        *actual,
        motabhai_core::Value::Markdown(super::docstring(step).trim().to_owned())
    );
}

#[then(expr = "there is no record {string}")]
fn no_record(world: &mut SiteWorld, path: String) {
    assert!(world.db().by_key(&path).is_none(), "{path:?} exists");
}

// The tree.

#[then(expr = "the parent of {string} is {string}")]
fn parent_is(world: &mut SiteWorld, path: String, parent: String) {
    let db = world.db();
    let actual = db.parent(record(world, &path)).map(Record::path);
    assert_eq!(actual, Some(parent.as_str()));
}

#[then(expr = "the record {string} has no parent")]
fn no_parent(world: &mut SiteWorld, path: String) {
    assert!(world.db().parent(record(world, &path)).is_none());
}

#[then(expr = "the directories under {string} are, in order:")]
fn raw_children(world: &mut SiteWorld, step: &Step, path: String) {
    let db = world.db();
    let actual: Vec<&str> = db
        .child_records(record(world, &path))
        .map(Record::path)
        .collect();
    assert_eq!(actual, column(step));
}

#[then(regex = r#"^the (previous|next) sibling of "([^"]*)" is "([^"]*)"$"#)]
fn sibling_is(world: &mut SiteWorld, which: String, path: String, sibling: String) {
    assert_eq!(sibling_of(world, &which, &path), Some(sibling));
}

#[then(regex = r#"^"([^"]*)" has no (previous|next) sibling$"#)]
fn no_sibling(world: &mut SiteWorld, path: String, which: String) {
    assert_eq!(sibling_of(world, &which, &path), None);
}

fn sibling_of(world: &SiteWorld, which: &str, path: &str) -> Option<String> {
    let (prev, next) = world.db().siblings(record(world, path));
    let sibling = if which == "previous" { prev } else { next };
    sibling.map(|r| r.path().to_owned())
}

// Attachments.

#[then(expr = "the record {string} has the attachments:")]
fn attachments(world: &mut SiteWorld, step: &Step, path: String) {
    let actual: Vec<Vec<String>> = record(world, &path)
        .attachments()
        .iter()
        .map(|a| vec![a.id.clone(), a.path.clone(), a.url_path.clone()])
        .collect();
    assert_eq!(actual, rows(step, true));
}

#[then(expr = "the record {string} has no attachments")]
fn no_attachments(world: &mut SiteWorld, path: String) {
    assert_eq!(record(world, &path).attachments(), []);
}

// URLs.

#[then(expr = "the record {string} is served at {string}")]
fn served_at(world: &mut SiteWorld, path: String, url: String) {
    assert_eq!(record(world, &path).url_path(), url);
}

#[then(expr = "the URL {string} resolves to the record {string}")]
fn resolves_to_record(world: &mut SiteWorld, url: String, key: String) {
    match world.db().resolve_url(&url) {
        Some(Resolved::Record(r)) => assert_eq!(r.key(), key),
        other => panic!("{url:?} resolved to {other:?}"),
    }
}

#[then(expr = "the URL {string} redirects to the record {string}")]
fn redirects_to_record(world: &mut SiteWorld, url: String, key: String) {
    match world.db().resolve_url(&url) {
        Some(Resolved::Redirect(r)) => assert_eq!(r.key(), key),
        other => panic!("{url:?} resolved to {other:?}"),
    }
}

#[then(expr = "the URL {string} resolves to the attachment {string}")]
fn resolves_to_attachment(world: &mut SiteWorld, url: String, path: String) {
    match world.db().resolve_url(&url) {
        Some(Resolved::Attachment(_, a)) => assert_eq!(a.path, path),
        other => panic!("{url:?} resolved to {other:?}"),
    }
}

#[then(expr = "the URL {string} does not resolve")]
fn does_not_resolve(world: &mut SiteWorld, url: String) {
    let resolved = world.db().resolve_url(&url);
    assert!(resolved.is_none(), "{url:?} resolved to {resolved:?}");
}

#[then("every served record's URL resolves back to it")]
fn urls_round_trip(world: &mut SiteWorld) {
    let db = world.db();
    for record in db.records().filter(|r| !r.is_hidden()) {
        match db.resolve_url(record.url_path()) {
            Some(Resolved::Record(r)) => assert_eq!(r.key(), record.key()),
            other => panic!("{:?} resolved to {other:?}", record.url_path()),
        }
    }
}
