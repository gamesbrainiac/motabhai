//! Building the admin's responses: pages, redirects, refusals, and loading
//! the site for a request.

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use motabhai_core::edit::EditProblem;
use motabhai_core::{Database, Project};

use super::view;
use crate::site::{Site, plain_report};

/// The status of a page that shows refused input again.
pub(super) const REFUSED: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;

pub(super) fn see_other(location: &str) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = StatusCode::SEE_OTHER;
    if let Ok(value) = HeaderValue::from_str(location) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    response
}

fn html(status: StatusCode, body: String) -> Response {
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The admin template `name` rendered with `context`.
pub(super) fn page(status: StatusCode, name: &str, context: &minijinja::Value) -> Response {
    match view::render(name, context) {
        Ok(body) => html(status, body),
        Err(error) => html(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("<pre>{}</pre>", view::escape(&format!("{error:#}"))),
        ),
    }
}

pub(super) fn not_found(message: &str) -> Response {
    page(
        StatusCode::NOT_FOUND,
        "message.html",
        &minijinja::context! { title => "Not found", message => message },
    )
}

/// A page listing problems that no form shows.
pub(super) fn problem_page(problems: &[EditProblem]) -> Response {
    page(
        REFUSED,
        "message.html",
        &minijinja::context! {
            title => "Cannot do that",
            problems => minijinja::Value::from(minijinja::value::Serde(view::problems(problems))),
        },
    )
}

fn broken(error: &motabhai_core::Error) -> Response {
    page(
        StatusCode::INTERNAL_SERVER_ERROR,
        "broken.html",
        &minijinja::context! { report => plain_report(error) },
    )
}

/// The site, loaded afresh, or a page showing why it does not load.
pub(super) fn load(site: &Site) -> Result<Database, Box<Response>> {
    Project::open(site.root())
        .and_then(|project| Database::load(&project))
        .map_err(|error| Box::new(broken(&error)))
}

/// The project, opened afresh, or a page showing why it does not open.
pub(super) fn open(site: &Site) -> Result<Project, Box<Response>> {
    Project::open(site.root()).map_err(|error| Box::new(broken(&error)))
}
