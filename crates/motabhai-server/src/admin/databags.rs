//! The databags screens: listing, editing, creating and deleting the TOML
//! files in `databags/`.

use std::sync::Arc;

use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use motabhai_core::databags::{self, Problem, WriteError};

use super::respond::{REFUSED, not_found, open, page, see_other};
use super::view;
use crate::site::Site;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/admin/databags", get(list_page).post(create))
        .route("/admin/databags/edit", get(edit_page).post(save))
        .route("/admin/databags/delete", get(delete_page).post(delete))
}

/// The site's records for the sidebar, when they load: databags are how a
/// site that does not build is repaired, so the screens work without them.
fn loaded(project: &motabhai_core::Project) -> Option<motabhai_core::Database> {
    motabhai_core::Database::load(project).ok()
}

#[derive(Debug, serde::Deserialize)]
struct ListQuery {
    deleted: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct NameQuery {
    name: String,
    saved: Option<String>,
    created: Option<String>,
}

fn problem_of(error: WriteError) -> Result<Problem, Box<Response>> {
    match error {
        WriteError::Refused(problem) => Ok(problem),
        WriteError::Io(error) => Err(Box::new(page(
            StatusCode::INTERNAL_SERVER_ERROR,
            "message.html",
            &minijinja::context! { title => "Cannot write", message => error.to_string() },
        ))),
    }
}

async fn list_page(State(site): State<Arc<Site>>, Query(query): Query<ListQuery>) -> Response {
    let project = match open(&site) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    let toast = query
        .deleted
        .map(|name| format!("Deleted the databag {name}."));
    page(
        StatusCode::OK,
        "databags.html",
        &view::databags(&site, &project, loaded(&project).as_ref(), toast, None, ""),
    )
}

async fn create(
    State(site): State<Arc<Site>>,
    axum::Form(pairs): axum::Form<Vec<(String, String)>>,
) -> Response {
    let project = match open(&site) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    let name = pairs
        .iter()
        .find(|(key, _)| key == "name")
        .map_or("", |(_, value)| value.trim());
    let name = name.strip_suffix(".toml").unwrap_or(name);
    match databags::create(project.root(), name) {
        Ok(()) => {
            site.mark_dirty();
            see_other(&format!(
                "/admin/databags/edit?name={}&created",
                super::query_value(name)
            ))
        }
        Err(error) => match problem_of(error) {
            Ok(problem) => page(
                REFUSED,
                "databags.html",
                &view::databags(
                    &site,
                    &project,
                    loaded(&project).as_ref(),
                    None,
                    Some(&problem),
                    name,
                ),
            ),
            Err(response) => *response,
        },
    }
}

fn missing(site: &Site, project: &motabhai_core::Project, name: &str) -> Response {
    let db = loaded(project);
    not_found(site, db.as_ref(), &format!("There is no databag {name:?}."))
}

async fn edit_page(State(site): State<Arc<Site>>, Query(query): Query<NameQuery>) -> Response {
    let project = match open(&site) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    match databags::read(project.root(), &query.name) {
        Ok(Some(text)) => {
            let toast = if query.created.is_some() {
                Some(format!("Created the databag {}.", query.name))
            } else if query.saved.is_some() {
                Some("Saved.".to_owned())
            } else {
                None
            };
            page(
                StatusCode::OK,
                "databag_edit.html",
                &view::databag_edit(
                    &site,
                    &project,
                    loaded(&project).as_ref(),
                    &query.name,
                    &text,
                    toast,
                    None,
                ),
            )
        }
        Ok(None) => missing(&site, &project, &query.name),
        Err(error) => page(
            StatusCode::INTERNAL_SERVER_ERROR,
            "message.html",
            &minijinja::context! { title => "Cannot read", message => error.to_string() },
        ),
    }
}

async fn save(
    State(site): State<Arc<Site>>,
    Query(query): Query<NameQuery>,
    axum::Form(pairs): axum::Form<Vec<(String, String)>>,
) -> Response {
    let project = match open(&site) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    let text = pairs
        .iter()
        .find(|(key, _)| key == "text")
        .map_or("", |(_, value)| value.as_str());
    match databags::write(project.root(), &query.name, text) {
        Ok(()) => {
            site.mark_dirty();
            see_other(&format!(
                "/admin/databags/edit?name={}&saved",
                super::query_value(&query.name)
            ))
        }
        Err(error) => match problem_of(error) {
            Ok(problem) => {
                if !matches!(databags::read(project.root(), &query.name), Ok(Some(_))) {
                    return missing(&site, &project, &query.name);
                }
                page(
                    REFUSED,
                    "databag_edit.html",
                    &view::databag_edit(
                        &site,
                        &project,
                        loaded(&project).as_ref(),
                        &query.name,
                        &databags::normalise(text),
                        None,
                        Some(&problem),
                    ),
                )
            }
            Err(response) => *response,
        },
    }
}

fn theme_of(project: &motabhai_core::Project) -> Option<String> {
    project.config().project.theme.clone()
}

async fn delete_page(State(site): State<Arc<Site>>, Query(query): Query<NameQuery>) -> Response {
    let project = match open(&site) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    if !matches!(databags::read(project.root(), &query.name), Ok(Some(_))) {
        return missing(&site, &project, &query.name);
    }
    let users = databags::users(project.root(), theme_of(&project).as_deref(), &query.name);
    page(
        StatusCode::OK,
        "databag_delete.html",
        &view::databag_delete(&site, loaded(&project).as_ref(), &query.name, &users, None),
    )
}

async fn delete(State(site): State<Arc<Site>>, Query(query): Query<NameQuery>) -> Response {
    let project = match open(&site) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    match databags::delete(project.root(), &query.name) {
        Ok(()) => {
            site.mark_dirty();
            see_other(&format!(
                "/admin/databags?deleted={}",
                super::query_value(&query.name)
            ))
        }
        Err(error) => match problem_of(error) {
            Ok(problem) => {
                if !matches!(databags::read(project.root(), &query.name), Ok(Some(_))) {
                    return missing(&site, &project, &query.name);
                }
                page(
                    REFUSED,
                    "databag_delete.html",
                    &view::databag_delete(
                        &site,
                        loaded(&project).as_ref(),
                        &query.name,
                        &[],
                        Some(&problem),
                    ),
                )
            }
            Err(response) => *response,
        },
    }
}
