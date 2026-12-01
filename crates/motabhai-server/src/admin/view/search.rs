//! What the command palette's search answers: the pages and actions that
//! match what was typed, grouped and ranked.
//!
//! Actions are registered in [`actions`], one list that later screens
//! append to. An action is a link, or a command the palette's script runs
//! itself (see `js/palette.js`).

use minijinja::value::Serde;
use minijinja::{Value as Context, context};
use motabhai_core::{Database, Record, Value, edit};
use serde::Serialize;

use super::{ADMIN_PATH, edit_url, label, new_url, query_value};
use crate::site::Site;

/// How many pages one search lists at most.
const PAGES: usize = 20;

/// One line of the results.
#[derive(Debug, Serialize)]
struct Item {
    title: String,
    /// What follows the title, quietly: a page's path and model, the
    /// parent of a new page.
    meta: Option<String>,
    /// Where it goes, for a link.
    url: Option<String>,
    /// What the palette's script does, for a button.
    command: Option<&'static str>,
    hidden: bool,
    notebook: bool,
    /// The language of a translation.
    language: Option<String>,
    /// The path of a page, shown as code.
    path: Option<String>,
}

impl Item {
    fn link(title: impl Into<String>, url: String) -> Self {
        Self {
            title: title.into(),
            meta: None,
            url: Some(url),
            command: None,
            hidden: false,
            notebook: false,
            language: None,
            path: None,
        }
    }

    fn command(title: &str, command: &'static str) -> Self {
        Self {
            command: Some(command),
            url: None,
            ..Self::link(title, String::new())
        }
    }

    fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }
}

#[derive(Debug, Serialize)]
struct Group {
    name: &'static str,
    heading: &'static str,
    items: Vec<Item>,
}

/// How well `text` matches the lower-case `query`: 0 is the same, 1 starts
/// with it, 2 has a word that does, 3 contains it. `None` is no match.
fn rank(text: &str, query: &str) -> Option<u8> {
    let text = text.to_lowercase();
    if text == query {
        Some(0)
    } else if text.starts_with(query) {
        Some(1)
    } else if text
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.starts_with(query))
    {
        Some(2)
    } else if text.contains(query) {
        Some(3)
    } else {
        None
    }
}

/// The actions every page of the admin offers: a link or a command each.
///
/// **Later screens add theirs here** (Media, Databags, Dashboard, Deploy),
/// each as one more `Item`, in the order they should be listed.
fn actions(site: &Site, db: &Database) -> Vec<Item> {
    let mut list = vec![Item::link("New page", format!("{ADMIN_PATH}new"))];
    for target in edit::creation_targets(db).iter().filter(|t| t.named) {
        if let Some(model) = target.model {
            list.push(
                Item::link(
                    format!("New {}", model.label),
                    new_url(target.parent.path()),
                )
                .meta(format!("in {}", label(target.parent))),
            );
        }
    }
    list.push(Item::link("Dashboard", ADMIN_PATH.to_owned()));
    list.push(Item::link("Pages", format!("{ADMIN_PATH}pages")));
    list.push(Item::link("Deploy", format!("{ADMIN_PATH}#deploy")));
    list.push(Item::link("Media", format!("{ADMIN_PATH}media")));
    list.push(Item::link("Databags", format!("{ADMIN_PATH}databags")));
    list.push(Item::link("Themes", format!("{ADMIN_PATH}themes")));
    list.push(Item::link("View site", site.base_path()));
    list.push(Item::command("Switch theme", "toggle-theme"));
    list.push(Item::command("Keyboard shortcuts", "shortcuts"));
    list
}

/// The actions of the page being edited, `key` being the record's key.
fn page_actions(site: &Site, db: &Database, key: &str) -> Vec<Item> {
    let Some(record) = db.by_key(key) else {
        return Vec::new();
    };
    let primary = record.alt() == db.config().primary().code;
    let mut list = Vec::new();
    if !record.is_hidden() {
        let base = site.base_path();
        list.push(Item::link(
            "View page",
            format!("{}{}", base.trim_end_matches('/'), record.url_path()),
        ));
    }
    if primary && db.model(record.model()).is_none_or(|m| m.children.enabled) {
        list.push(Item::link("Add child", new_url(record.path())));
    }
    if primary && !record.is_root() {
        list.push(Item::link(
            "Move or rename",
            format!("{ADMIN_PATH}move?key={}", query_value(record.path())),
        ));
    }
    if (primary && !record.is_root()) || (!primary && record.alt_source().is_some()) {
        list.push(Item::link(
            if primary {
                "Delete"
            } else {
                "Delete translation"
            },
            format!("{ADMIN_PATH}delete?key={}", query_value(record.key())),
        ));
    }
    list
}

/// Keeps the items whose title matches, best first; all of them, in order,
/// for an empty query.
fn matching(items: Vec<Item>, query: &str) -> Vec<Item> {
    if query.is_empty() {
        return items;
    }
    let mut ranked: Vec<(u8, usize, Item)> = items
        .into_iter()
        .enumerate()
        .filter_map(|(at, item)| Some((rank(&item.title, query)?, at, item)))
        .collect();
    ranked.sort_by_key(|(rank, at, _)| (*rank, *at));
    ranked.into_iter().map(|(_, _, item)| item).collect()
}

/// How well a record matches: by its title, then its ID, then its path.
/// A translation has only its own title to go by.
fn page_rank(record: &Record, primary: bool, title: &str, query: &str) -> Option<u8> {
    let by_title = rank(title, query);
    if !primary {
        return by_title;
    }
    let by_path = if record.path().to_lowercase() == query {
        Some(0)
    } else {
        record.path().to_lowercase().contains(query).then_some(4)
    };
    [by_title, rank(record.id(), query), by_path]
        .into_iter()
        .flatten()
        .min()
}

/// The pages matching `query`, best first, at most [`PAGES`], and how many
/// matched in all.
fn pages(db: &Database, query: &str) -> (Vec<Item>, usize) {
    let primary_code = &db.config().primary().code;
    let mut found: Vec<(u8, String, String, Item)> = Vec::new();
    for record in db.records() {
        let primary = record.alt() == primary_code;
        if !primary && record.alt_source().is_none() {
            continue;
        }
        let title = record
            .get("title")
            .as_deref()
            .and_then(Value::as_str)
            .map_or_default(str::to_owned);
        // A translation that only repeats the primary's title is the same hit.
        if !primary
            && db
                .get(record.path())
                .and_then(|p| {
                    p.get("title")
                        .as_deref()
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .is_some_and(|t| t == title)
        {
            continue;
        }
        let Some(score) = page_rank(record, primary, &title, query) else {
            continue;
        };
        let name = label(record);
        let model = db
            .model(record.model())
            .map_or_else(|| record.model().to_owned(), |m| m.label.clone());
        let mut item = Item::link(name.clone(), edit_url(record.key())).meta(model);
        item.path = Some(record.path().to_owned());
        item.hidden = record.is_hidden();
        item.notebook = record.format() == motabhai_core::Format::Notebook;
        item.language = (!primary).then(|| record.alt().to_owned());
        found.push((score, name.to_lowercase(), record.key().to_owned(), item));
    }
    found.sort_by(|a, b| (a.0, &a.1, &a.2).cmp(&(b.0, &b.1, &b.2)));
    let total = found.len();
    let items = found.into_iter().take(PAGES).map(|f| f.3).collect();
    (items, total)
}

/// The results for `query`; `page` is the key of the record being edited,
/// when the request comes from its form.
pub(crate) fn search(site: &Site, db: &Database, query: &str, page: Option<&str>) -> Context {
    let query = query.trim().to_lowercase();
    let mut groups = Vec::new();
    let mut total = 0;
    let own = matching(
        page.map_or_else(Vec::new, |key| page_actions(site, db, key)),
        &query,
    );
    if !own.is_empty() {
        groups.push(Group {
            name: "page",
            heading: "On this page",
            items: own,
        });
    }
    let mut shown = 0;
    if !query.is_empty() {
        let (items, all) = pages(db, &query);
        shown = items.len();
        total = all;
        if !items.is_empty() {
            groups.push(Group {
                name: "pages",
                heading: "Pages",
                items,
            });
        }
    }
    let others = matching(actions(site, db), &query);
    if !others.is_empty() {
        groups.push(Group {
            name: "actions",
            heading: "Actions",
            items: others,
        });
    }
    context! {
        groups => Context::from(Serde(groups)),
        query => query,
        shown => shown,
        total => total,
    }
}
