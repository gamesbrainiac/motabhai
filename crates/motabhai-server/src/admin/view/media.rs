//! The media library: every attachment of the site, and how one attachment
//! is described wherever it is listed (here and on the edit page).

use std::collections::BTreeMap;
use std::path::Path;

use minijinja::value::Serde;
use minijinja::{Value as Context, context};
use motabhai_core::{Attachment, Database, Record, attachment_key};
use serde::Serialize;

use super::shell::{Section, shell};
use super::{ADMIN_PATH, edit_url, label, query_value};
use crate::site::Site;

/// What the library shows and how it is ordered, from the query string.
#[derive(Debug, Default, Clone)]
pub(crate) struct Params {
    pub q: String,
    pub kind: String,
    pub sort: String,
    pub view: String,
}

/// One page that reads an attachment.
#[derive(Debug, Serialize)]
struct PageLink {
    label: String,
    url: String,
}

/// One attachment, as the templates show it.
#[derive(Debug, Serialize)]
pub(crate) struct Item {
    name: String,
    /// The attachment's key, which the thumbnail endpoint takes.
    key: String,
    /// Where the site serves it.
    url: String,
    /// The thumbnail's URL, for an image.
    thumb: Option<String>,
    /// `image`, `document` or `other`.
    kind: &'static str,
    /// The file's type as a word, such as `PNG` or `PDF`.
    type_label: String,
    size: u64,
    size_text: String,
    /// `800 × 600` for an image motabhai can read.
    dimensions: Option<String>,
    page_label: String,
    page_path: String,
    page_url: String,
    /// What to paste into the owning page's body.
    markdown: String,
    remove: String,
    /// Who reads it, when a build is known.
    used_by: Vec<PageLink>,
    /// `used`, `unused` (no built page reads it) or `unknown` (not built).
    usage: &'static str,
    confirm: String,
}

const DOCUMENTS: [&str; 15] = [
    "pdf", "doc", "docx", "odt", "rtf", "txt", "md", "csv", "xls", "xlsx", "ods", "ppt", "pptx",
    "odp", "epub",
];

/// `image`, `document` or `other`, from the file's extension.
fn kind_of(name: &str) -> (&'static str, String) {
    let extension = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let kind = if motabhai_core::media::content_type(&extension).starts_with("image/") {
        "image"
    } else if DOCUMENTS.contains(&extension.as_str()) {
        "document"
    } else {
        "other"
    };
    (kind, extension.to_uppercase())
}

fn size_text(bytes: u64) -> String {
    #[allow(clippy::cast_precision_loss)] // A rounded size for people.
    let size = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} kB", size / 1024.0)
    } else {
        format!("{:.1} MB", size / (1024.0 * 1024.0))
    }
}

fn thumb_url(key: &str) -> String {
    format!("{ADMIN_PATH}media/thumb?key={}", query_value(key))
}

/// Describes `attachment` of `record`. `users` is who reads attachments
/// when a build is known (`None` when none has run).
pub(crate) fn describe(
    site: &Site,
    db: &Database,
    record: &Record,
    attachment: &Attachment,
    users: Option<&BTreeMap<String, Vec<String>>>,
) -> Item {
    let base = site.base_path();
    let key = attachment_key(record.key(), &attachment.id);
    let (kind, type_label) = kind_of(&attachment.id);
    let bytes = std::fs::metadata(&attachment.file).map_or(0, |m| m.len());
    let info = (kind == "image")
        .then(|| motabhai_render::read_info(&attachment.file))
        .flatten();
    let thumb = (info.is_some() || type_label == "SVG").then(|| thumb_url(&key));
    let used_by: Vec<PageLink> = users
        .and_then(|u| u.get(&attachment.path))
        .into_iter()
        .flatten()
        .filter_map(|k| db.by_key(k))
        .map(|r| PageLink {
            label: label(r),
            url: edit_url(r.key()),
        })
        .collect();
    let usage = match users {
        None => "unknown",
        Some(_) if used_by.is_empty() => "unused",
        Some(_) => "used",
    };
    let mut confirm = format!("Delete {}?", attachment.id);
    if !used_by.is_empty() {
        let names: Vec<&str> = used_by.iter().map(|p| p.label.as_str()).collect();
        confirm = format!("{confirm} It is used by {}.", names.join(", "));
    }
    let markdown = if kind == "image" {
        format!("![{}]({})", attachment.id, attachment.id)
    } else {
        format!("[{}]({})", attachment.id, attachment.id)
    };
    Item {
        name: attachment.id.clone(),
        key,
        url: format!("{}{}", base.trim_end_matches('/'), attachment.url_path),
        thumb,
        kind,
        type_label,
        size: bytes,
        size_text: size_text(bytes),
        dimensions: info.map(|i| format!("{} × {}", i.width, i.height)),
        page_label: label(record),
        page_path: record.path().to_owned(),
        page_url: edit_url(record.key()),
        markdown,
        remove: format!(
            "{ADMIN_PATH}attachments/delete?key={}&back=media",
            query_value(record.key())
        ),
        used_by,
        usage,
        confirm,
    }
}

/// The attachments of one record, described for the edit page.
pub(crate) fn of_record(site: &Site, db: &Database, record: &Record) -> Vec<Item> {
    record
        .attachments()
        .iter()
        .map(|a| describe(site, db, record, a, None))
        .collect()
}

/// A page a file can be uploaded to.
#[derive(Debug, Serialize)]
struct Target {
    label: String,
    path: String,
    action: String,
}

pub(crate) fn media(
    site: &Site,
    db: &Database,
    users: Option<&BTreeMap<String, Vec<String>>>,
    params: &Params,
) -> Context {
    let primary = &db.config().primary().code;
    let mut all = Vec::new();
    let mut targets = Vec::new();
    for record in db.records().filter(|r| r.alt() == primary) {
        for attachment in record.attachments() {
            all.push(describe(site, db, record, attachment, users));
        }
        if db
            .model(record.model())
            .is_some_and(|m| m.attachments.enabled)
        {
            targets.push(Target {
                label: label(record),
                path: record.path().to_owned(),
                action: format!(
                    "{ADMIN_PATH}attachments?key={}&back=media",
                    query_value(record.key())
                ),
            });
        }
    }
    let total = all.len();
    let needle = params.q.trim().to_lowercase();
    let mut items: Vec<Item> = all
        .into_iter()
        .filter(|i| needle.is_empty() || i.name.to_lowercase().contains(&needle))
        .filter(|i| {
            !matches!(params.kind.as_str(), "image" | "document" | "other") || i.kind == params.kind
        })
        .collect();
    let sort = match params.sort.as_str() {
        "size" | "page" => params.sort.as_str(),
        _ => "name",
    };
    items.sort_by(|a, b| {
        let by_name = a.name.to_lowercase().cmp(&b.name.to_lowercase());
        match sort {
            "size" => b.size.cmp(&a.size).then(by_name),
            "page" => a
                .page_label
                .to_lowercase()
                .cmp(&b.page_label.to_lowercase())
                .then(a.page_path.cmp(&b.page_path))
                .then(by_name),
            _ => by_name.then(a.page_path.cmp(&b.page_path)),
        }
    });
    let kind = match params.kind.as_str() {
        k @ ("image" | "document" | "other") => k,
        _ => "",
    };
    context! {
        shell => shell(site, Some(db), Section::Media, None),
        items => Context::from(Serde(items)),
        total => total,
        q => params.q.trim(),
        kind => kind,
        sort => sort,
        list => params.view == "list",
        targets => Context::from(Serde(targets)),
        built => users.is_some(),
    }
}
