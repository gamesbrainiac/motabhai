//! Turning link targets into URLs under the site's base path.
//!
//! The `url` filter and Markdown links share these rules:
//!
//! - A URL with a scheme (`https:`, `mailto:`), a protocol-relative URL
//!   (`//cdn...`) and a fragment (`#top`) are left alone.
//! - An absolute path that is a content path, such as `/about`, links to
//!   that record or attachment wherever its slug puts it.
//! - Any other absolute path is a URL path on the site, such as
//!   `/blog/feed.xml`.
//! - A relative path resolves against the URL of the page it appears on.
//!
//! The result always starts with the base path, such as `/repo/` on a
//! GitHub Pages project site.

use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};

use crate::context::Ctx;
use crate::deps::Dependency;

/// Characters encoded in URL paths made from directory and file names: the
/// URL standard's path set, plus `%` so a literal `%` survives.
const PATH: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'`')
    .add(b'{')
    .add(b'}');

/// Percent-encodes a URL path made from names on disk. `/` is kept.
pub(crate) fn encode(url_path: &str) -> String {
    utf8_percent_encode(url_path, PATH).to_string()
}

/// Prefixes a site-relative URL path (starting with `/`) with the base path.
pub(crate) fn under_base(ctx: &Ctx, url_path: &str) -> String {
    let base = ctx.base_path();
    format!("{base}{}", url_path.trim_start_matches('/'))
}

/// Resolves a link target written in a template or in Markdown, relative to
/// the page at `page_url`. See the [module docs](self).
pub(crate) fn resolve(ctx: &Ctx, target: &str, page_url: &str) -> String {
    if target.is_empty()
        || target.starts_with('#')
        || target.starts_with("//")
        || has_scheme(target)
    {
        return target.to_owned();
    }
    let split = target.find(['?', '#']).unwrap_or(target.len());
    let (path, suffix) = target.split_at(split);
    let path = if path.starts_with('/') {
        match content_url(ctx, path) {
            Some(url) => url,
            None => normalize(path),
        }
    } else {
        normalize(&format!("{page_url}{path}"))
    };
    format!("{}{suffix}", under_base(ctx, &path))
}

/// The encoded URL path of the record or attachment at a content path.
fn content_url(ctx: &Ctx, path: &str) -> Option<String> {
    let db = ctx.db();
    let normalized = motabhai_core::query::normalize_path(path);
    if let Some(record) = db.get(&normalized) {
        ctx.record(Dependency::Record(record.path().to_owned()));
        return Some(encode(record.url_path()));
    }
    ctx.record(Dependency::Record(normalized.clone()));
    let (parent, name) = normalized.rsplit_once('/')?;
    let record = db.get(parent)?;
    ctx.record(Dependency::Record(record.path().to_owned()));
    let attachment = record.attachments().iter().find(|a| a.id == name)?;
    Some(encode(&attachment.url_path))
}

/// `scheme:` as in RFC 3986: a letter, then letters, digits, `+`, `-`, `.`.
fn has_scheme(target: &str) -> bool {
    let Some((scheme, _)) = target.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// Removes `.` and `..` segments from an absolute path. A trailing `/`, or a
/// last segment of `.` or `..`, leaves a trailing `/`.
fn normalize(path: &str) -> String {
    let mut segments: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            name => segments.push(name),
        }
    }
    let last = path.rsplit('/').next().unwrap_or_default();
    let mut out = format!("/{}", segments.join("/"));
    if matches!(last, "" | "." | "..") && !out.ends_with('/') {
        out.push('/');
    }
    out
}
