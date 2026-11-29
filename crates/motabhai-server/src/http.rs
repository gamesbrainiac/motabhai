//! HTTP: the output directory under the base path, and the reload events.

use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use percent_encoding::percent_decode_str;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

use crate::EVENTS_PATH;
use crate::site::{Site, Status};

pub(crate) fn router(site: Arc<Site>) -> Router {
    let mut router = Router::new().route(EVENTS_PATH, get(events));
    if site.admin() {
        router = router.merge(crate::admin::router(site.clone()));
    }
    router.fallback(page).with_state(site)
}

/// Server-sent events: `reload` after each build that changed something.
async fn events(State(site): State<Arc<Site>>) -> impl IntoResponse {
    // A receiver that lagged behind missed a reload, so it reloads too.
    let stream = BroadcastStream::new(site.subscribe())
        .map(|_| Ok::<_, Infallible>(Event::default().event("reload").data("reload")));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// A file from the output directory, built first if the site is dirty.
async fn page(State(site): State<Arc<Site>>, uri: Uri) -> Response {
    let building = site.clone();
    // A panicking build is already reported; serve what there is.
    let _ = tokio::task::spawn_blocking(move || building.rebuild()).await;

    let base = site.base_path();
    let path = uri.path();
    let Some(rest) = path.strip_prefix(base.as_str()) else {
        // `/repo` and `/` both lead to `/repo/`.
        if format!("{path}/") == base || path == "/" {
            return redirect(&base);
        }
        return not_found(&site, path);
    };
    let Some(file) = output_file(&site, rest) else {
        return not_found(&site, path);
    };
    if file.is_dir() {
        return redirect(&format!("{path}/"));
    }
    match tokio::fs::read(&file).await {
        Ok(bytes) => serve_file(&site, &file, bytes, &format!("/{rest}")),
        Err(_) => not_found(&site, path),
    }
}

/// The file in the output directory for a URL path below the base path, or
/// `None` if the path tries to leave the output directory.
fn output_file(site: &Site, rest: &str) -> Option<PathBuf> {
    let decoded = percent_decode_str(rest).decode_utf8().ok()?;
    let mut file = site.output_dir().to_path_buf();
    for segment in decoded.split('/').filter(|s| !s.is_empty()) {
        if segment == "." || segment == ".." || segment.contains(['\\', '\0']) {
            return None;
        }
        file.push(segment);
    }
    if decoded.is_empty() || decoded.ends_with('/') {
        file.push("index.html");
    }
    Some(file)
}

/// A file from the output directory. `url` is its URL path below the base
/// path, for the edit button.
fn serve_file(site: &Site, file: &std::path::Path, bytes: Vec<u8>, url: &str) -> Response {
    let extension = file
        .extension()
        .and_then(|e| e.to_str())
        .map_or_default(str::to_ascii_lowercase);
    let content_type = content_type(&extension);
    let body = if content_type.starts_with("text/html") {
        Body::from(inject(site, &String::from_utf8_lossy(&bytes), Some(url)))
    } else {
        Body::from(bytes)
    };
    respond(StatusCode::OK, content_type, body)
}

/// The site's own `404.html` if it built one, as a host such as GitHub
/// Pages would show it, else a plain page saying nothing is there.
fn not_found(site: &Site, path: &str) -> Response {
    let own = std::fs::read_to_string(site.output_dir().join("404.html"));
    let page = own.unwrap_or_else(|_| {
        format!(
            "<!doctype html>\n<meta charset=\"utf-8\">\n<title>Not found</title>\n\
             <h1>Not found</h1>\n<p>Nothing is built at <code>{}</code>.</p>\n",
            escape(path)
        )
    });
    respond(
        StatusCode::NOT_FOUND,
        "text/html; charset=utf-8",
        Body::from(inject(site, &page, None)),
    )
}

fn redirect(location: &str) -> Response {
    let mut response = respond(StatusCode::TEMPORARY_REDIRECT, "text/plain", Body::empty());
    if let Ok(value) = HeaderValue::from_str(location) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    response
}

fn respond(status: StatusCode, content_type: &'static str, body: Body) -> Response {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    // Every response may be rebuilt a moment later.
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The live reload script, the edit button of a page at `url` when the
/// admin is on, and the error overlay if the last build failed, placed
/// before `</body>` or at the end of the page.
fn inject(site: &Site, html: &str, url: Option<&str>) -> String {
    let mut snippet = format!(
        "<script>new EventSource(\"{EVENTS_PATH}\")\
         .addEventListener(\"reload\", () => location.reload());</script>"
    );
    if let Some(url) = url.filter(|_| site.admin()) {
        snippet.push_str(&edit_button(url));
    }
    if let Status::Failed(report) = site.status() {
        snippet.push_str(&overlay(&report));
    }
    let at = html
        .to_ascii_lowercase()
        .rfind("</body>")
        .unwrap_or(html.len());
    format!("{}{snippet}{}", &html[..at], &html[at..])
}

/// A button leading to the admin form of the page at `url`. It is left out
/// of the admin's own preview.
fn edit_button(url: &str) -> String {
    let href = format!(
        "{}jump?url={}",
        crate::admin::ADMIN_PATH,
        crate::admin::query_value(url)
    );
    format!(
        "<a id=\"motabhai-edit\" href=\"{}\" style=\"position:fixed;right:1rem;bottom:1rem;\
         z-index:2147483646;padding:.5rem .9rem;border-radius:999px;background:#18181b;\
         color:#fafafa;font:600 14px/1 system-ui,sans-serif;text-decoration:none;\
         box-shadow:0 2px 8px rgba(0,0,0,.3)\">Edit</a><script>if(window.top!==window)\
         document.getElementById(\"motabhai-edit\").remove();</script>",
        escape(&href)
    )
}

fn overlay(report: &str) -> String {
    format!(
        "<div id=\"motabhai-error\" style=\"position:fixed;inset:0;z-index:2147483647;\
         overflow:auto;margin:0;padding:2rem;background:rgba(24,24,27,.96);color:#f4f4f5;\
         font:14px/1.5 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace\">\
         <p style=\"margin:0 0 1rem;font-weight:bold;color:#fca5a5\">The build failed. \
         The page below is from the last build that worked.</p>\
         <pre style=\"margin:0;white-space:pre-wrap\">{}</pre></div>",
        escape(report)
    )
}

fn escape(text: &str) -> String {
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

fn content_type(extension: &str) -> &'static str {
    match extension {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "xml" => "application/xml",
        "txt" => "text/plain; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "pdf" => "application/pdf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "wasm" => "application/wasm",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    }
}
