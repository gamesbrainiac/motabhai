//! The Pages screen: every record as one table, indented by depth.

use minijinja::value::Serde;
use minijinja::{Value as Context, context};
use motabhai_core::{Database, Record};
use serde::Serialize;

use super::shell::{Section, shell};
use super::{LanguageLink, edit_url, label, languages, new_url};
use crate::site::Site;

#[derive(Debug, Serialize)]
struct TreeRow {
    label: String,
    path: String,
    url: String,
    /// The page creating a child, when the record may have children.
    new_url: Option<String>,
    model: String,
    hidden: bool,
    languages: Vec<LanguageLink>,
    depth: usize,
}

fn rows(db: &Database, record: &Record, depth: usize, out: &mut Vec<TreeRow>) {
    out.push(TreeRow {
        label: label(record),
        path: record.path().to_owned(),
        url: edit_url(record.key()),
        new_url: db
            .model(record.model())
            .is_none_or(|m| m.children.enabled)
            .then(|| new_url(record.path())),
        model: record.model().to_owned(),
        hidden: record.is_hidden(),
        languages: languages(db, record),
        depth,
    });
    for child in db.child_records(record) {
        rows(db, child, depth + 1, out);
    }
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
