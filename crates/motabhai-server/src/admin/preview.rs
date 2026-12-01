//! The live preview: the page a record would have if its form were saved
//! now, rendered without writing anything.
//!
//! `POST /admin/preview?key=` takes the form body a save takes. The draft
//! goes the way a save and the build after it would: the form becomes the
//! text of the content file ([`edit::prepare`]), the site is loaded with
//! that text in place of the file ([`Database::load_with`]), and the
//! record's page is rendered from it with the asset URLs of the last build
//! that worked, so stylesheets are the fingerprinted ones in the output
//! directory. The answer is that page with a `<base href>` of its real URL
//! (the browser shows it in a frame that has no URL of its own), and none
//! of what the dev server adds to served pages: no reload script, no edit
//! button.
//!
//! Anything that stops this is answered as JSON, `{"problems": [{"field",
//! "code", "message"}]}`: 422 when the input is why (a save would refuse
//! it, the site would not load or render with it, or it hides the record),
//! 404 when the record has no page to preview, 503 when no build has
//! worked yet, and 500 when the site on disk does not load.
//!
//! The site is loaded afresh for every preview (twice: as saved, to work
//! out the draft, and with the draft), as for every other admin request, so
//! there is nothing cached to go stale. One preview of a post among a
//! thousand takes about 110 ms in a release build, nearly all of it those
//! two loads (see the phase 3 notes in `PLAN-admin.md`).

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::handler::Handler as _;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::routing::post;
use motabhai_core::edit::{self, EditProblem};
use motabhai_core::{Database, Project};
use motabhai_render::Renderer;

use super::respond::REFUSED;
use super::{KeyQuery, form};
use crate::site::Site;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new().route(
        "/admin/preview",
        post(preview.layer(DefaultBodyLimit::max(super::pages::FORM_LIMIT))),
    )
}

/// The admin endpoint previewing drafts of the record `key`.
pub(crate) fn preview_url(key: &str) -> String {
    format!(
        "{}preview?key={}",
        super::ADMIN_PATH,
        super::query_value(key)
    )
}

async fn preview(
    State(site): State<Arc<Site>>,
    Query(query): Query<KeyQuery>,
    axum::Form(pairs): axum::Form<Vec<(String, String)>>,
) -> Response {
    // Loading and rendering a site is work for a blocking thread.
    let drawn = tokio::task::spawn_blocking(move || draw(&site, &query.key, &pairs)).await;
    match drawn {
        Ok(Ok(html)) => respond(StatusCode::OK, "text/html; charset=utf-8", html),
        Ok(Err((status, problems))) => refuse(status, &problems),
        Err(_) => refuse(
            StatusCode::INTERNAL_SERVER_ERROR,
            &[problem("motabhai::admin::preview", "the preview failed")],
        ),
    }
}

type Refusal = (StatusCode, Vec<EditProblem>);

fn problem(code: &str, message: &str) -> EditProblem {
    EditProblem {
        field: String::new(),
        code: code.to_owned(),
        message: message.to_owned(),
    }
}

fn no_preview(status: StatusCode) -> Refusal {
    (
        status,
        vec![problem(
            "motabhai::admin::no_preview",
            "hidden records are not built, so there is no preview",
        )],
    )
}

/// The page of the record `key` with the form `pairs` applied.
fn draw(site: &Site, key: &str, pairs: &[(String, String)]) -> Result<String, Refusal> {
    // As for a page of the site: a change the server has seen is built
    // first, so the asset URLs are those of the files being served.
    site.rebuild();
    let broken = |error: motabhai_core::Error| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            EditProblem::from_error(&error),
        )
    };
    let refused = |error: motabhai_core::Error| (REFUSED, EditProblem::from_error(&error));

    let project = Project::open(site.root()).map_err(broken)?;
    let saved = Database::load(&project).map_err(broken)?;
    let missing = || {
        (
            StatusCode::NOT_FOUND,
            vec![problem(
                "motabhai::admin::not_found",
                &format!("there is no record {key:?}"),
            )],
        )
    };
    let record = saved.by_key(key).ok_or_else(missing)?;
    if record.is_hidden() {
        return Err(no_preview(StatusCode::NOT_FOUND));
    }
    let model = saved.model(record.model()).ok_or_else(missing)?;
    let changes = form::decode(model, pairs).changes;
    let pending = edit::prepare(&saved, key, &changes).map_err(|problems| (REFUSED, problems))?;
    let db = if pending.changed {
        Database::load_with(&project, &pending.path, &pending.text).map_err(refused)?
    } else {
        saved
    };

    let record = db.by_key(key).ok_or_else(missing)?;
    if record.is_hidden() {
        return Err(no_preview(REFUSED));
    }
    let Some(asset_urls) = site.asset_urls() else {
        return Err((
            StatusCode::SERVICE_UNAVAILABLE,
            vec![problem(
                "motabhai::admin::not_built",
                "the site has not been built yet, so there is nothing to preview with",
            )],
        ));
    };
    let base = motabhai_render::site_url(db.config(), record.url_path());
    let db = Arc::new(db);
    let renderer = Renderer::new(&project, db.clone()).map_err(broken)?;
    renderer.set_asset_urls((*asset_urls).clone());
    let record = db.by_key(key).ok_or_else(missing)?;
    let page = renderer.render(record).map_err(refused)?;
    Ok(with_base(&page.output, &base))
}

/// `html` with a `<base>` of `href` as early as a document may have one:
/// first in its `<head>`, or else after `<html>` or the doctype, or else at
/// the very start, where the parser makes the head around it.
fn with_base(html: &str, href: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let after_tag = |name: &str| {
        let mut from = 0;
        while let Some(found) = lower[from..].find(name) {
            let start = from + found;
            let end = start + name.len();
            // `<head>` or `<head lang="en">`, but not `<header>`.
            let whole = lower[end..]
                .chars()
                .next()
                .is_some_and(|c| c == '>' || c.is_ascii_whitespace());
            if whole && let Some(close) = lower[end..].find('>') {
                return Some(end + close + 1);
            }
            from = end;
        }
        None
    };
    let at = after_tag("<head")
        .or_else(|| after_tag("<html"))
        .or_else(|| after_tag("<!doctype"))
        .unwrap_or(0);
    format!(
        "{}<base href=\"{}\">{}",
        &html[..at],
        super::view::escape(href),
        &html[at..]
    )
}

fn respond(status: StatusCode, content_type: &'static str, body: String) -> Response {
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn refuse(status: StatusCode, problems: &[EditProblem]) -> Response {
    let problems: Vec<serde_json::Value> = problems
        .iter()
        .map(|p| serde_json::json!({ "field": p.field, "code": p.code, "message": p.message }))
        .collect();
    let body = serde_json::json!({ "problems": problems }).to_string();
    respond(status, "application/json", body)
}
