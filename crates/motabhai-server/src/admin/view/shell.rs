//! The shell around every admin page: the sidebar with the navigation and
//! the page tree, and the top bar. Also the tree's own fragments, which the
//! sidebar fetches as branches open and as the filter is typed.
//!
//! The sidebar's tree holds only open branches: the root's children, and
//! the ancestors of the page being edited. Every other branch is a toggle
//! whose children are fetched from `/admin/tree/children` when it opens,
//! at most [`PAGE`] at a time, so a blog of a thousand posts does not put a
//! thousand rows on every page.

use std::collections::HashSet;
use std::fmt::Write as _;

use minijinja::value::Serde;
use minijinja::{Value as Context, context};
use motabhai_core::{Database, Record, Value};
use serde::Serialize;

use super::{ADMIN_PATH, LanguageLink, edit_url, label, languages, new_url, query_value};
use crate::site::Site;

/// How many children of one branch are shown before a "Show more" button.
const PAGE: usize = 100;

/// How many pages the filter shows at most.
const MATCHES: usize = 200;

/// The screen of the navigation a page belongs to, marked as current.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Dashboard,
    Pages,
    New,
    Themes,
    Media,
    Databags,
    /// None: pages such as "not found".
    None,
}

impl Section {
    fn name(self) -> &'static str {
        match self {
            Self::Dashboard => "dashboard",
            Self::Pages => "pages",
            Self::New => "new",
            Self::Themes => "themes",
            Self::Media => "media",
            Self::Databags => "databags",
            Self::None => "",
        }
    }
}

/// What the shell of one page shows. `db` is `None` when the site does not
/// load, and the sidebar then has no tree. `current` is the content path
/// of the page the screen is about, whose ancestors the tree opens.
pub(crate) fn shell(
    site: &Site,
    db: Option<&Database>,
    section: Section,
    current: Option<&str>,
) -> Context {
    let tree = db.map(|db| Context::from(Serde(sidebar(db, current))));
    let name = db.map_or_else(
        || {
            motabhai_core::Project::open(site.root())
                .map_or_else(|_| String::new(), |p| p.config().project.name.clone())
        },
        |db| db.config().project.name.clone(),
    );
    context! {
        site_name => name,
        site_id => site_id(site),
        view_url => site.base_path(),
        section => section.name(),
        tree => tree,
        build => Context::from(Serde(super::build_status(&site.status()))),
    }
}

/// A short name for the site, which the tree's remembered state is kept
/// under in the browser: every site served on one port shares an origin.
fn site_id(site: &Site) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in site.root().to_string_lossy().bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
}

/// One row of the tree, with its children when its branch is open.
#[derive(Debug, Serialize)]
#[allow(clippy::struct_excessive_bools)] // Each one is a mark the template shows.
pub(crate) struct Node {
    key: String,
    label: String,
    url: String,
    /// The page creating a child, when the record may have children.
    new_url: Option<String>,
    hidden: bool,
    /// Whether the page is a notebook.
    notebook: bool,
    languages: Vec<LanguageLink>,
    /// The ID, which a drag keeps when it moves the page.
    id: String,
    /// The page's URL on the site, which a move changes.
    site_url: String,
    /// Whether the row can be dragged: every page but the root.
    movable: bool,
    /// Whether a page can be dropped on the row, as far as its model says.
    droppable: bool,
    /// Whether the record has children, so the row can open.
    branch: bool,
    open: bool,
    current: bool,
    /// Whether the filter matched this row, rather than one under it.
    matched: bool,
    /// Where the branch's children are fetched from.
    children_url: String,
    children: Vec<Node>,
    more: Option<More>,
}

/// The button loading the rest of a long branch.
#[derive(Debug, Serialize)]
pub(crate) struct More {
    url: String,
    count: usize,
}

fn children_url(record: &Record, from: usize) -> String {
    let mut url = format!(
        "{ADMIN_PATH}tree/children?key={}",
        query_value(record.path())
    );
    if from > 0 {
        let _ = write!(url, "&from={from}");
    }
    url
}

fn row(db: &Database, record: &Record) -> Node {
    Node {
        key: record.path().to_owned(),
        label: label(record),
        url: edit_url(record.key()),
        new_url: db
            .model(record.model())
            .is_none_or(|m| m.children.enabled)
            .then(|| new_url(record.path())),
        hidden: record.is_hidden(),
        notebook: record.format() == motabhai_core::Format::Notebook,
        languages: languages(db, record),
        id: record.id().to_owned(),
        site_url: record.url_path().to_owned(),
        movable: !record.is_root(),
        droppable: db.model(record.model()).is_none_or(|m| m.children.enabled),
        branch: db.child_records(record).next().is_some(),
        open: false,
        current: false,
        matched: false,
        children_url: children_url(record, 0),
        children: Vec::new(),
        more: None,
    }
}

/// The children of `record` from the `from`th, at most [`PAGE`] of them,
/// and the button for the rest. `keep` is a child shown even when it falls
/// outside that page (the page being edited), after the button.
fn page_of(
    db: &Database,
    record: &Record,
    from: usize,
    keep: Option<&str>,
    open: &dyn Fn(&Record) -> Option<Node>,
) -> (Vec<Node>, Option<More>) {
    let all = super::children_newest_first(db, record);
    let end = (from + PAGE).min(all.len());
    let mut rows: Vec<Node> = all
        .get(from..end)
        .unwrap_or_default()
        .iter()
        .map(|c| open(c).unwrap_or_else(|| row(db, c)))
        .collect();
    let more = (end < all.len()).then(|| More {
        url: children_url(record, end),
        count: all.len() - end,
    });
    if let Some(keep) = keep
        && let Some(extra) = all.iter().skip(end).find(|c| c.path() == keep)
    {
        rows.push(open(extra).unwrap_or_else(|| row(db, extra)));
    }
    (rows, more)
}

/// The tree as the sidebar starts: the root open, and the ancestors of
/// `current`, with `current` marked.
fn sidebar(db: &Database, current: Option<&str>) -> Node {
    let mut ancestors = HashSet::new();
    if let Some(record) = current.and_then(|path| db.get(path)) {
        let mut up = db.parent(record);
        while let Some(r) = up {
            ancestors.insert(r.path().to_owned());
            up = db.parent(r);
        }
    }
    opened(db, db.root(), &ancestors, current, true).unwrap_or_else(|| row(db, db.root()))
}

/// `record`'s row, open with its children when it is the root or an
/// ancestor of `current`; `None` when it is neither, for a closed row.
fn opened(
    db: &Database,
    record: &Record,
    ancestors: &HashSet<String>,
    current: Option<&str>,
    is_root: bool,
) -> Option<Node> {
    let is_current = current == Some(record.path());
    if !is_root && !ancestors.contains(record.path()) {
        return is_current.then(|| {
            let mut node = row(db, record);
            node.current = true;
            node
        });
    }
    let mut node = row(db, record);
    node.current = is_current;
    if node.branch {
        let keep = current.filter(|path| {
            db.get(path)
                .and_then(|r| db.parent(r))
                .is_some_and(|p| p.path() == record.path())
        });
        let (children, more) = page_of(db, record, 0, keep, &|c| {
            opened(db, c, ancestors, current, false)
        });
        node.open = true;
        node.children = children;
        node.more = more;
    }
    Some(node)
}

/// The rows of `record`'s children from the `from`th, closed, for a branch
/// that opens or a "Show more" button.
pub(crate) fn children(db: &Database, record: &Record, from: usize) -> Context {
    let (children, more) = page_of(db, record, from, None, &|_| None);
    context! {
        children => Context::from(Serde(children)),
        more => Context::from(Serde(more)),
    }
}

/// The tree narrowed to the pages matching `query` (their title in any
/// language, ID or path, ignoring case), with their ancestors open. An
/// empty query gives the tree as the sidebar starts.
pub(crate) fn filter(db: &Database, query: &str) -> Context {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return context! { root => Context::from(Serde(sidebar(db, None))), query => "" };
    }
    let primary = &db.config().primary().code;
    let title_matches = |record: &Record| {
        db.alternatives_of(record).any(|r| {
            r.get("title")
                .as_deref()
                .and_then(Value::as_str)
                .is_some_and(|t| t.to_lowercase().contains(&query))
        })
    };
    let mut matched = HashSet::new();
    let mut keep = HashSet::new();
    let mut total = 0;
    for record in db.records().filter(|r| r.alt() == primary) {
        let hit = label(record).to_lowercase().contains(&query)
            || record.id().to_lowercase().contains(&query)
            || record.path().to_lowercase().contains(&query)
            || title_matches(record);
        if !hit {
            continue;
        }
        total += 1;
        if matched.len() == MATCHES {
            continue;
        }
        matched.insert(record.path().to_owned());
        let mut up = Some(record);
        while let Some(r) = up {
            keep.insert(r.path().to_owned());
            up = db.parent(r);
        }
    }
    if matched.is_empty() {
        return context! { root => (), query => query };
    }
    context! {
        root => Context::from(Serde(narrowed(db, db.root(), &matched, &keep))),
        query => query,
        shown => matched.len(),
        total => total,
    }
}

fn narrowed(
    db: &Database,
    record: &Record,
    matched: &HashSet<String>,
    keep: &HashSet<String>,
) -> Node {
    let mut node = row(db, record);
    node.matched = matched.contains(record.path());
    node.children = super::children_newest_first(db, record)
        .into_iter()
        .filter(|c| keep.contains(c.path()))
        .map(|c| narrowed(db, c, matched, keep))
        .collect();
    node.open = !node.children.is_empty();
    node
}
