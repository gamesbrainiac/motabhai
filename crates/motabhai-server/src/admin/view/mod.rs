//! What the admin templates show, and rendering them.
//!
//! The templates are every file in `templates/`, embedded by `build.rs`.
//! Each area builds its pages' contexts in its own module: `dashboard`
//! (the dashboard, the build status and the deploy page), `shell` (the
//! sidebar, its page tree and the top bar, around every page), `tree` (the
//! Pages screen), `pages` (edit, new, choose, move, delete), `fields` (the
//! inputs of a form) and `themes`. Every page's context has the shell's
//! under `shell`.

mod cells;
mod dashboard;
mod databags;
mod fields;
mod media;
mod pages;
mod search;
mod shell;
mod themes;
mod tree;

use std::sync::LazyLock;

use minijinja::{AutoEscape, Environment, Value as Context};
use motabhai_core::edit::EditProblem;
use motabhai_core::{Database, Record, Value, record_key};
use serde::Serialize;

pub(crate) use cells::notebook_of;
pub(crate) use dashboard::{build_status, dashboard, deploy, deploy_progress, destination};
pub(crate) use databags::{databag_delete, databag_edit, databags};
pub(super) use media::of_record;
pub(crate) use media::{Params as MediaParams, media};
pub(crate) use pages::{choose, deleting, edit, moving, new};
pub(crate) use search::search;
pub(crate) use shell::{Section, children, filter, shell};
pub(crate) use themes::themes;
pub(crate) use tree::tree;

use super::{ADMIN_PATH, edit_url, query_value};

static TEMPLATES: LazyLock<Environment<'static>> = LazyLock::new(|| {
    let mut env = Environment::new();
    for (name, source) in super::assets::TEMPLATES {
        env.add_template(name, source)
            .unwrap_or_else(|e| panic!("admin template {name}: {e:#}"));
    }
    env.add_filter("q", |text: &str| query_value(text));
    env.add_global("static", super::assets::base());
    // Escapes what HTML needs, leaving `/` in URLs readable.
    env.set_formatter(|out, state, value| {
        if *state.auto_escape() == AutoEscape::Html
            && !value.is_safe()
            && let Some(text) = value.as_str()
        {
            return out.write_str(&escape(text)).map_err(minijinja::Error::from);
        }
        minijinja::escape_formatter(out, state, value)
    });
    env
});

pub(crate) fn render(name: &str, context: &Context) -> Result<String, minijinja::Error> {
    TEMPLATES.get_template(name)?.render(context)
}

pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

#[derive(Debug, Serialize)]
pub(crate) struct ProblemView {
    field: String,
    code: String,
    message: String,
}

pub(crate) fn problems(problems: &[EditProblem]) -> Vec<ProblemView> {
    problems
        .iter()
        .map(|p| ProblemView {
            field: p.field.clone(),
            code: p.code.clone(),
            message: p.message.clone(),
        })
        .collect()
}

/// A record as links and lists show it: its title, or its ID.
pub(super) fn label(record: &Record) -> String {
    match record.get("title").as_deref().and_then(Value::as_str) {
        Some(title) if !title.trim().is_empty() => title.to_owned(),
        _ if record.is_root() => "Home".to_owned(),
        _ => record.id().to_owned(),
    }
}

/// A value as text in a form.
pub(super) fn text(value: &Value) -> String {
    match value {
        Value::String(s) | Value::Markdown(s) | Value::Html(s) => s.clone(),
        Value::Integer(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Boolean(b) => b.to_string(),
        Value::Date(d) => d.to_string(),
        Value::DateTime(dt) => dt.to_string(),
        Value::List(items) => items.join("\n"),
        _ => String::new(),
    }
}

#[derive(Debug, Serialize)]
pub(super) struct LanguageLink {
    code: String,
    name: String,
    url: String,
    exists: bool,
    current: bool,
    /// The language's name, and whether the record is translated into it.
    title: String,
}

pub(super) fn languages(db: &Database, record: &Record) -> Vec<LanguageLink> {
    let config = db.config();
    if !config.is_multilingual() {
        return Vec::new();
    }
    let primary = &config.primary().code;
    config
        .alternatives
        .iter()
        .map(|alt| {
            let key = record_key(record.path(), &alt.code, primary);
            let exists = alt.primary || db.by_key(&key).is_some_and(|r| r.alt_source().is_some());
            LanguageLink {
                code: alt.code.clone(),
                name: alt.name.clone(),
                url: edit_url(&key),
                exists,
                current: alt.code == record.alt(),
                title: if exists {
                    alt.name.clone()
                } else {
                    format!("{} (not translated)", alt.name)
                },
            }
        })
        .collect()
}

/// The admin page creating a record under `parent`.
pub(super) fn new_url(parent: &str) -> String {
    format!("{ADMIN_PATH}new?parent={}", query_value(parent))
}

#[derive(Debug, Serialize)]
pub(super) struct Crumb {
    pub(super) label: String,
    pub(super) url: String,
}

pub(super) fn breadcrumbs(db: &Database, record: &Record) -> Vec<Crumb> {
    let mut crumbs = Vec::new();
    let mut current = db.parent(record);
    while let Some(r) = current {
        crumbs.push(Crumb {
            label: label(r),
            url: edit_url(r.key()),
        });
        current = db.parent(r);
    }
    crumbs.reverse();
    crumbs
}

/// The day `record` was created, and whether it is only its file's: its
/// `_created`, or else the day its content file was made on this machine
/// (its modification time where the file system keeps no creation time),
/// in this machine's time zone.
pub(super) fn created_day(record: &Record) -> Option<(motabhai_core::jiff::civil::Date, bool)> {
    use motabhai_core::jiff::{Timestamp, tz::TimeZone};
    if let Some(date) = record.created() {
        return Some((date, false));
    }
    let meta = std::fs::metadata(record.source().path()).ok()?;
    let time = meta.created().or_else(|_| meta.modified()).ok()?;
    let stamp = Timestamp::try_from(time).ok()?;
    Some((stamp.to_zoned_datetime(TimeZone::system()).date(), true))
}

/// The children of `record` as the admin lists them: the newest first, by
/// the day [`created_day`] gives, those of one day (and those without a
/// day, last) in `_id` order.
pub(super) fn children_newest_first<'db>(db: &'db Database, record: &Record) -> Vec<&'db Record> {
    let mut list: Vec<(Option<motabhai_core::jiff::civil::Date>, &Record)> = db
        .child_records(record)
        .map(|child| (created_day(child).map(|(day, _)| day), child))
        .collect();
    // Stable, so children of one day stay in `_id` order.
    list.sort_by(|(a, _), (b, _)| b.cmp(a));
    list.into_iter().map(|(_, child)| child).collect()
}
