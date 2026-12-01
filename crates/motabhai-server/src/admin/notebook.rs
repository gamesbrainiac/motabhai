//! The images of notebook outputs and the preview of a Markdown cell, for
//! the edit page.
//!
//! `POST /admin/notebook/markdown` with the form fields `key` (a record),
//! `source` (the text of a Markdown cell, saved or not) and optionally
//! `from` (the index of the file's cell it started as) answers that text
//! as the site would publish the cell, as an HTML fragment, sanitised as
//! outputs are, so that nothing in it can run in the admin. Link and image
//! addresses are left as written, for the page to resolve; the cell's
//! `attachment:` images are `data:` addresses. A key that names no record
//! is 404. Nothing is written.
//!
//! `GET /admin/notebook/output?key=<record>&name=nb-<hash>.png` answers the
//! image file `name` of the notebook of the record `key`, as the build
//! would write it beside the page, so the edit page shows output images of
//! hidden and unbuilt records too. The files are worked out from the
//! notebook on disk; the name is only ever compared with theirs, never made
//! into a path. Anything else (a name that is not an image file's, an image
//! the notebook does not have, a record that is not a notebook, a key that
//! names no record) is 404. Names are content hashes, so an answer never
//! changes and is cached for long.
//!
//! An edit page asks for every image of its notebook at once, so the files
//! of the last few notebooks are kept ([`OutputCache`]), with the size and
//! modification time of the files they were read from. A request whose
//! record's files are as they were, and whose name is among the kept files,
//! is answered from there without loading the site; anything else loads
//! the site as every admin request does, one such load at a time, so the
//! images of one page wait for the first load instead of each loading the
//! site again. The work runs on a blocking thread.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use axum::Router;
use axum::body::Body;
use axum::extract::{Form, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use base64::Engine as _;
use motabhai_core::edit;
use motabhai_render::notebook::{Context, files, is_file_name, render_markdown, sanitize};

use super::respond::load;
use super::view;
use crate::site::Site;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/admin/notebook/output", get(output))
        .route("/admin/notebook/markdown", post(markdown))
}

/// How many notebooks' files are kept.
const KEPT: usize = 8;

/// A file's size and modification time, or `None` when it does not exist.
type Stamp = Option<(Option<SystemTime>, u64)>;

fn stamp(path: &PathBuf) -> Stamp {
    std::fs::metadata(path)
        .ok()
        .map(|meta| (meta.modified().ok(), meta.len()))
}

/// The image files of the notebooks whose images were asked for last.
#[derive(Debug, Default)]
pub(crate) struct OutputCache {
    /// Most recently used first.
    entries: Mutex<VecDeque<Entry>>,
    /// Held while the site is loaded to fill the cache.
    loading: Mutex<()>,
}

#[derive(Debug)]
struct Entry {
    key: String,
    /// The files the record's notebook is read from (its own and the
    /// primary language's), with their stamps when it was read.
    sources: Vec<(PathBuf, Stamp)>,
    files: Arc<Vec<(String, Vec<u8>)>>,
}

impl OutputCache {
    /// The kept bytes of the image `name` of the record `key`, if its files
    /// are unchanged and it has that image.
    fn find(&self, key: &str, name: &str) -> Option<Vec<u8>> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let at = entries.iter().position(|entry| entry.key == key)?;
        let entry = entries.remove(at)?;
        let fresh = entry.sources.iter().all(|(path, was)| stamp(path) == *was);
        if !fresh {
            return None;
        }
        let bytes = entry
            .files
            .iter()
            .find(|(file, _)| file == name)
            .map(|(_, bytes)| bytes.clone());
        entries.push_front(entry);
        bytes
    }

    fn keep(&self, entry: Entry) {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|kept| kept.key != entry.key);
        entries.push_front(entry);
        entries.truncate(KEPT);
    }
}

#[derive(Debug, serde::Deserialize)]
struct OutputQuery {
    #[serde(default)]
    key: String,
    #[serde(default)]
    name: String,
}

async fn output(State(site): State<Arc<Site>>, Query(query): Query<OutputQuery>) -> Response {
    if !is_file_name(&query.name) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let found = tokio::task::spawn_blocking(move || image(&site, &query.key, &query.name)).await;
    let (name, bytes) = match found {
        Ok(Ok(Some(found))) => found,
        Ok(Ok(None)) => return StatusCode::NOT_FOUND.into_response(),
        Ok(Err(response)) => return *response,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let content_type = image_type(&name);
    let mut response = Response::new(Body::from(bytes));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=31536000, immutable"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

/// The image `name` of the notebook of the record `key`: its name and
/// bytes, `None` when there is no such image, or the page saying why the
/// site does not load. Blocks.
fn image(site: &Site, key: &str, name: &str) -> Result<Option<(String, Vec<u8>)>, Box<Response>> {
    let cache = site.notebook_outputs();
    let found = |bytes: Vec<u8>| Some((name.to_owned(), bytes));
    if let Some(bytes) = cache.find(key, name) {
        return Ok(found(bytes));
    }
    let _loading = cache.loading.lock().unwrap_or_else(PoisonError::into_inner);
    // Another request may have loaded it while this one waited.
    if let Some(bytes) = cache.find(key, name) {
        return Ok(found(bytes));
    }
    let db = load(site)?;
    let Some(record) = db.by_key(key) else {
        return Ok(None);
    };
    let Some(body) = db.model(record.model()).and_then(|m| m.body_field()) else {
        return Ok(None);
    };
    let Some(notebook) = view::notebook_of(record, &body.name) else {
        return Ok(None);
    };
    let mut sources = vec![record.source().path().to_path_buf()];
    let own = edit::record_file(&db, record);
    if !sources.contains(&own) {
        sources.push(own);
    }
    let sources = sources
        .into_iter()
        .map(|path| {
            let at = stamp(&path);
            (path, at)
        })
        .collect();
    let files = Arc::new(files(&notebook));
    let bytes = files
        .iter()
        .find(|(file, _)| file == name)
        .map(|(_, bytes)| bytes.clone());
    cache.keep(Entry {
        key: key.to_owned(),
        sources,
        files,
    });
    Ok(bytes.and_then(found))
}

/// The media type of an image file of a notebook, by its extension.
fn image_type(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, ext)| ext) {
        Some("png") => "image/png",
        Some("jpg") => "image/jpeg",
        Some("gif") => "image/gif",
        _ => "image/webp",
    }
}

#[derive(Debug, serde::Deserialize)]
struct MarkdownForm {
    #[serde(default)]
    key: String,
    #[serde(default)]
    source: String,
    /// The file's cell the text started as, whose attachments it may show.
    #[serde(default)]
    from: Option<usize>,
}

async fn markdown(State(site): State<Arc<Site>>, Form(form): Form<MarkdownForm>) -> Response {
    let drawn = tokio::task::spawn_blocking(move || preview(&site, &form)).await;
    let html = match drawn {
        Ok(Ok(Some(html))) => html,
        Ok(Ok(None)) => return StatusCode::NOT_FOUND.into_response(),
        Ok(Err(response)) => return *response,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let mut response = Response::new(Body::from(html));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The sanitised HTML of the Markdown cell text of `form`, `None` when its
/// key names no record, or the page saying why the site does not load.
/// Blocks.
fn preview(site: &Site, form: &MarkdownForm) -> Result<Option<String>, Box<Response>> {
    let db = load(site)?;
    let Some(record) = db.by_key(&form.key) else {
        return Ok(None);
    };
    let notebook = db
        .model(record.model())
        .and_then(|m| m.body_field())
        .and_then(|body| view::notebook_of(record, &body.name));
    let cell = form.from.and_then(|from| notebook.as_deref()?.cell(from));
    let attachments = cell
        .as_ref()
        .and_then(motabhai_core::notebook::Cell::attachments);
    // The attachments' images are in no file the admin serves, so each is
    // a `data:` address made from its own bytes.
    let first = render_markdown(&form.source, attachments, &Context::new());
    let images = |name: &str| {
        let Some((_, bytes)) = first.files.iter().find(|(known, _)| known == name) else {
            return name.to_owned();
        };
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        format!("data:{};base64,{data}", image_type(name))
    };
    let context = Context::new().with_images(&images);
    let html = if first.files.is_empty() {
        first.html
    } else {
        render_markdown(&form.source, attachments, &context).html
    };
    Ok(Some(sanitize(&html)))
}
