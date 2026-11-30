//! The media library: every attachment of the site on one screen, and the
//! thumbnails it shows.

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use super::respond::{load, not_found, open, page};
use super::view::{self, MediaParams};
use crate::site::Site;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/admin/media", get(library))
        .route("/admin/media/thumb", get(thumb))
}

#[derive(Debug, Default, serde::Deserialize)]
struct LibraryQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    sort: String,
    #[serde(default)]
    view: String,
}

async fn library(State(site): State<Arc<Site>>, Query(query): Query<LibraryQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let project = match open(&site) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    // A build state that cannot be read only means "not known".
    let users = motabhai_build::attachment_users(&project, site.output_dir())
        .ok()
        .flatten();
    let params = MediaParams {
        q: query.q,
        kind: query.kind,
        sort: query.sort,
        view: query.view,
    };
    page(
        StatusCode::OK,
        "media.html",
        &view::media(&site, &db, users.as_ref(), &params),
    )
}

#[derive(Debug, serde::Deserialize)]
struct ThumbQuery {
    key: String,
}

/// A small image of an attachment: made on demand for a raster image, the
/// file itself for an SVG, and "not found" for anything else.
async fn thumb(State(site): State<Arc<Site>>, Query(query): Query<ThumbQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let Some((_, attachment)) = db.attachment(&query.key) else {
        return not_found(
            &site,
            Some(&db),
            &format!("There is no attachment {:?}.", query.key),
        );
    };
    let file = attachment.file.clone();
    if file
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
    {
        let Ok(bytes) = std::fs::read(&file) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        return image_response("image/svg+xml", bytes);
    }
    let project = match open(&site) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    let made = tokio::task::spawn_blocking(move || motabhai_build::preview(&project, &file)).await;
    match made {
        Ok(Ok(Some(preview))) => image_response(preview.content_type, preview.bytes),
        Ok(Ok(None)) => not_found(
            &site,
            Some(&db),
            &format!("{:?} is not an image with a thumbnail.", query.key),
        ),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn image_response(content_type: &'static str, bytes: Vec<u8>) -> Response {
    let mut response = Response::new(Body::from(bytes));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    // An SVG opened on its own must not run scripts in the admin's origin.
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("sandbox; default-src 'none'; style-src 'unsafe-inline'"),
    );
    response
}
