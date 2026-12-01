//! Building the admin's responses: pages, redirects, refusals, and loading
//! the site for a request.

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use motabhai_core::edit::EditProblem;
use motabhai_core::{Database, Project};

use super::view::{self, Section};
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

/// The shell of a page that is about no screen or record, such as "not
/// found", with the tree when the site loads.
fn plain_shell(site: &Site, db: Option<&Database>) -> minijinja::Value {
    if let Some(db) = db {
        return view::shell(site, Some(db), Section::None, None);
    }
    let db = Project::open(site.root()).and_then(|project| Database::load(&project));
    view::shell(site, db.as_ref().ok(), Section::None, None)
}

/// A "not found" page. `db` is the site when the handler has it loaded.
pub(super) fn not_found(site: &Site, db: Option<&Database>, message: &str) -> Response {
    page(
        StatusCode::NOT_FOUND,
        "message.html",
        &minijinja::context! {
            shell => plain_shell(site, db),
            title => "Not found",
            message => message,
        },
    )
}

/// A page listing problems that no form shows.
pub(super) fn problem_page(site: &Site, db: &Database, problems: &[EditProblem]) -> Response {
    page(
        REFUSED,
        "message.html",
        &minijinja::context! {
            shell => plain_shell(site, Some(db)),
            title => "Cannot do that",
            problems => minijinja::Value::from(minijinja::value::Serde(view::problems(problems))),
        },
    )
}

fn broken(site: &Site, error: &motabhai_core::Error) -> Response {
    page(
        StatusCode::INTERNAL_SERVER_ERROR,
        "broken.html",
        &minijinja::context! {
            shell => view::shell(site, None, Section::None, None),
            report => plain_report(error),
        },
    )
}

/// The site, loaded afresh, or a page showing why it does not load.
pub(super) fn load(site: &Site) -> Result<Database, Box<Response>> {
    let db = load_quiet(site)?;
    // Running turned off, or another Jupyter named: the one running goes.
    super::execute::settle(site, &db);
    Ok(db)
}

/// The site, loaded afresh, as [`load`] does, without stopping a Jupyter
/// the site no longer wants (for the endpoints that do that themselves).
pub(super) fn load_quiet(site: &Site) -> Result<Database, Box<Response>> {
    Project::open(site.root())
        .and_then(|project| Database::load(&project))
        .map_err(|error| Box::new(broken(site, &error)))
}

/// The project, opened afresh, or a page showing why it does not open.
pub(super) fn open(site: &Site) -> Result<Project, Box<Response>> {
    Project::open(site.root()).map_err(|error| Box::new(broken(site, &error)))
}

/// An HTML fragment for scripts to put into a page, such as rows of the
/// tree: no shell around it.
pub(super) fn fragment(name: &str, context: &minijinja::Value) -> Response {
    page(StatusCode::OK, name, context)
}
