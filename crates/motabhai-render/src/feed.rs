//! Atom feeds of a record's children, for models with `[feed]`.
//!
//! The feed lists the children its `children` query returns, in that
//! order, leaving out those without a date in `item_date`, up to `limit`
//! entries. Every link in it is absolute, which is why a feed needs the
//! site's `project.url`. Nothing in it depends on the time of the build, so
//! the same content always makes the same feed.

use std::cmp::Ordering;
use std::fmt::Write as _;
use std::sync::Arc;

use minijinja::{Error as TemplateError, ErrorKind};
use motabhai_core::model::FeedConfig;
use motabhai_core::{Filter, Record, Value};

use crate::Rendered;
use crate::context::Ctx;
use crate::deps::Dependency;
use crate::filters::escape_html as escape;
use crate::{links, markdown};

/// Renders the feed of `record`.
pub(crate) fn render(ctx: &Arc<Ctx>, record: &Record) -> Result<Rendered, TemplateError> {
    let db = ctx.db();
    let Some(feed) = db.model(record.model()).and_then(|m| m.feed.as_ref()) else {
        return Err(TemplateError::new(
            ErrorKind::InvalidOperation,
            "this record's model has no `[feed]`",
        ));
    };
    ctx.record(Dependency::Config);
    let config = db.config();
    let site_url = config.project.url.as_deref().unwrap_or("/");
    // The site URL with its base path: links come out of `links` with the
    // base path already on them, so only the origin is added.
    let origin = &site_url[..site_url.len() - config.project.base_path().len()];
    let absolute = |url: &str| -> String {
        if url.starts_with('/') && !url.starts_with("//") {
            format!("{origin}{url}")
        } else {
            url.to_owned()
        }
    };
    let page = |url_path: &str| absolute(&links::under_base(ctx, &links::encode(url_path)));

    let query = record
        .children()
        .filter(Filter::truthy(feed.item_date.clone()))
        .limit(feed.limit);
    ctx.record(Dependency::Query(query.key()));
    let entries = query.all(db);

    let title = feed
        .title
        .clone()
        .or_else(|| match record.get("title").as_deref() {
            Some(Value::String(title)) => Some(title.clone()),
            _ => None,
        })
        .unwrap_or_else(|| config.project.name.clone());
    let feed_url = db.feed_url_path(record).unwrap_or_default();
    let updated = entries
        .iter()
        .filter_map(|entry| entry.get(&feed.item_date).map(std::borrow::Cow::into_owned))
        .max_by(|a, b| a.compare(b).unwrap_or(Ordering::Equal));

    let mut xml = String::new();
    let _ = writeln!(xml, r#"<?xml version="1.0" encoding="utf-8"?>"#);
    let _ = writeln!(
        xml,
        r#"<feed xmlns="http://www.w3.org/2005/Atom" xml:lang="{}">"#,
        escape(record.alt())
    );
    let _ = writeln!(xml, "<title>{}</title>", escape(&title));
    let _ = writeln!(xml, "<id>{}</id>", escape(&page(record.url_path())));
    let _ = writeln!(
        xml,
        r#"<link rel="alternate" href="{}"/>"#,
        escape(&page(record.url_path()))
    );
    let _ = writeln!(
        xml,
        r#"<link rel="self" href="{}"/>"#,
        escape(&page(&feed_url))
    );
    let _ = writeln!(
        xml,
        "<updated>{}</updated>",
        updated.as_ref().map_or_else(|| EPOCH.to_owned(), timestamp)
    );
    let _ = writeln!(
        xml,
        "<author><name>{}</name></author>",
        escape(&config.project.name)
    );
    for entry in entries {
        ctx.record(Dependency::Record(entry.key().to_owned()));
        write_entry(&mut xml, ctx, feed, entry, &absolute);
    }
    let _ = writeln!(xml, "</feed>");
    Ok(Rendered {
        output: xml,
        inputs: ctx.deps.take(),
        files: ctx.files.take(),
    })
}

/// Writes one `<entry>` of a feed.
fn write_entry(
    xml: &mut String,
    ctx: &Ctx,
    feed: &FeedConfig,
    entry: &Record,
    absolute: &dyn Fn(&str) -> String,
) {
    let url = absolute(&links::under_base(ctx, &links::encode(entry.url_path())));
    let title = entry
        .get(&feed.item_title)
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    let date = entry
        .get(&feed.item_date)
        .map_or_else(|| EPOCH.to_owned(), |d| timestamp(&d));
    let _ = writeln!(xml, "<entry>");
    let _ = writeln!(xml, "<title>{}</title>", escape(&title));
    let _ = writeln!(xml, "<id>{}</id>", escape(&url));
    let _ = writeln!(xml, r#"<link rel="alternate" href="{}"/>"#, escape(&url));
    let _ = writeln!(xml, "<updated>{date}</updated>");
    let html = match entry.get(&feed.item_body).as_deref() {
        Some(Value::Markdown(source)) => Some(markdown::to_html(source, &|target| {
            absolute(&links::resolve(ctx, target, entry.url_path()))
        })),
        Some(Value::Notebook(notebook)) => Some(crate::notebook::page_html(
            ctx,
            entry,
            notebook,
            Some(absolute),
        )),
        Some(Value::Html(html)) => Some(html.clone()),
        Some(Value::String(text)) => Some(escape(text)),
        _ => None,
    };
    if let Some(html) = html {
        let _ = writeln!(
            xml,
            r#"<content type="html">{}</content>"#,
            escape(html.trim_end())
        );
    }
    let _ = writeln!(xml, "</entry>");
}

/// The date of a feed with no entries.
const EPOCH: &str = "1970-01-01T00:00:00Z";

/// An RFC 3339 timestamp: a date is its midnight, and a date-time without
/// an offset is taken to be UTC.
fn timestamp(value: &Value) -> String {
    match value {
        Value::Date(date) => format!("{date}T00:00:00Z"),
        Value::DateTime(dt) if dt.offset.is_none() => format!("{}Z", dt.datetime),
        Value::DateTime(dt) => dt.to_string(),
        _ => EPOCH.to_owned(),
    }
}
