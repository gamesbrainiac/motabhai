//! The Pages screen: every record as one table, indented by depth, the
//! children of each page newest first.

use minijinja::value::Serde;
use minijinja::{Value as Context, context};
use motabhai_core::{Database, Record};
use serde::Serialize;

use super::shell::{Section, shell};
use super::{
    LanguageLink, children_newest_first, created_day, edit_url, label, languages, new_url,
};
use crate::site::Site;

#[derive(Debug, Serialize)]
#[allow(clippy::struct_excessive_bools)] // Each one is a mark the template shows.
struct TreeRow {
    label: String,
    id: String,
    site_url: String,
    /// Every page that goes with this one: itself and all under it.
    pages: usize,
    attachments: usize,
    movable: bool,
    droppable: bool,
    path: String,
    url: String,
    /// The page creating a child, when the record may have children.
    new_url: Option<String>,
    model: String,
    hidden: bool,
    /// The day the page was created, as `2026-11-29`: its `_created`, or
    /// else the day its content file was made on this machine.
    created: Option<String>,
    /// The day is the file's, not one the page records.
    created_from_file: bool,
    notebook: bool,
    languages: Vec<LanguageLink>,
    depth: usize,
}

/// Adds the rows of `record` and what is under it, and returns how many
/// pages and attachments that is, itself included.
fn rows(db: &Database, record: &Record, depth: usize, out: &mut Vec<TreeRow>) -> (usize, usize) {
    let at = out.len();
    let created = created_day(record);
    out.push(TreeRow {
        label: label(record),
        id: record.id().to_owned(),
        site_url: record.url_path().to_owned(),
        pages: 1,
        attachments: record.attachments().len(),
        movable: !record.is_root(),
        droppable: db.model(record.model()).is_none_or(|m| m.children.enabled),
        path: record.path().to_owned(),
        url: edit_url(record.key()),
        new_url: db
            .model(record.model())
            .is_none_or(|m| m.children.enabled)
            .then(|| new_url(record.path())),
        model: record.model().to_owned(),
        hidden: record.is_hidden(),
        created: created.map(|(day, _)| day.to_string()),
        created_from_file: created.is_some_and(|(_, from_file)| from_file),
        notebook: record.format() == motabhai_core::Format::Notebook,
        languages: languages(db, record),
        depth,
    });
    let (mut pages, mut attachments) = (1, record.attachments().len());
    for child in children_newest_first(db, record) {
        let (p, a) = rows(db, child, depth + 1, out);
        pages += p;
        attachments += a;
    }
    out[at].pages = pages;
    out[at].attachments = attachments;
    (pages, attachments)
}

pub(crate) fn tree(site: &Site, db: &Database) -> Context {
    let mut list = Vec::new();
    rows(db, db.root(), 0, &mut list);
    let count = list.len();
    context! {
        shell => shell(site, Some(db), Section::Pages, None),
        rows => Context::from(Serde(list)),
        count => count,
        multilingual => db.config().is_multilingual(),
    }
}
