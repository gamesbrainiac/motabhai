//! The admin's own files (scripts, styles, vendored libraries), embedded in
//! the binary by `build.rs` from `static/`.
//!
//! Pages link to them under [`base`], `/admin/static/@<version>/`, where
//! the version is a hash of every embedded file. Those answers may be
//! cached for good, because a different binary with different files links
//! to a different URL. Relative imports between ES modules stay under the
//! same prefix. The same files are also served without the prefix,
//! revalidated on every use, and a prefix naming another version still
//! serves today's files, so a page left open across an upgrade keeps
//! working.

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::Path;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use crate::site::Site;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/admin_files.rs"));
}

pub(super) use embedded::TEMPLATES;
use embedded::{STATIC, STATIC_VERSION};

/// The URL prefix of the admin's static files, without a trailing slash.
pub(super) fn base() -> String {
    format!("/admin/static/@{STATIC_VERSION}")
}

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new().route("/admin/static/{*path}", get(asset))
}

async fn asset(Path(path): Path<String>) -> Response {
    let (versioned, path) = match path.strip_prefix('@').and_then(|p| p.split_once('/')) {
        Some((version, rest)) => (version == STATIC_VERSION, rest),
        None => (false, path.as_str()),
    };
    let Some((_, body)) = STATIC.iter().find(|(name, _)| *name == path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let extension = path.rsplit_once('.').map_or("", |(_, ext)| ext);
    let mut response = Response::new(Body::from(*body));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(motabhai_core::media::content_type(extension)),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(if versioned {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        }),
    );
    response
}
