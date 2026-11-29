//! The tree of every record.

use minijinja::value::Serde;
use minijinja::{Value as Context, context};
use motabhai_core::{Database, Record};
use serde::Serialize;

use super::{LanguageLink, edit_url, label, languages, new_url, site_name};
use crate::site::Site;

#[derive(Debug, Serialize)]
struct TreeNode {
    label: String,
    path: String,
    url: String,
    /// The page creating a child, when the record may have children.
    new_url: Option<String>,
    model: String,
    hidden: bool,
    languages: Vec<LanguageLink>,
    children: Vec<TreeNode>,
}

fn node(db: &Database, record: &Record) -> TreeNode {
    TreeNode {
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
        children: db.child_records(record).map(|c| node(db, c)).collect(),
    }
}

pub(crate) fn tree(site: &Site, db: &Database) -> Context {
    context! {
        site_name => site_name(db),
        view_url => site.base_path(),
        root => Context::from(Serde(node(db, db.root()))),
    }
}
