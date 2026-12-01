//! A record's attachments: uploading and deleting files.

use std::sync::Arc;

use axum::Router;
use axum::extract::{DefaultBodyLimit, Multipart, Query, State};
use axum::response::Response;
use axum::routing::post;
use motabhai_core::edit::{self, EditProblem};

use super::respond::{REFUSED, load, not_found, page, see_other};
use super::{ADMIN_PATH, KeyQuery, edit_url, form, view};
use crate::site::Site;

/// The largest attachment upload, in bytes.
pub(super) const UPLOAD_LIMIT: usize = 256 * 1024 * 1024;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route(
            "/admin/attachments",
            post(upload).layer(DefaultBodyLimit::max(UPLOAD_LIMIT)),
        )
        .route("/admin/attachments/delete", post(remove_attachment))
}

async fn upload(
    State(site): State<Arc<Site>>,
    Query(query): Query<KeyQuery>,
    mut multipart: Multipart,
) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    if db.by_key(&query.key).is_none() {
        return not_found(
            &site,
            Some(&db),
            &format!("There is no record {:?}.", query.key),
        );
    }
    let mut problems = Vec::new();
    let mut stored = 0;
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(error) => {
                problems.push(EditProblem {
                    field: "file".to_owned(),
                    code: "motabhai::admin::upload".to_owned(),
                    message: error.body_text(),
                });
                break;
            }
        };
        let Some(name) = field.file_name().map(str::to_owned) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let bytes = match field.bytes().await {
            Ok(bytes) => bytes,
            Err(error) => {
                problems.push(EditProblem {
                    field: "file".to_owned(),
                    code: "motabhai::admin::upload".to_owned(),
                    message: error.body_text(),
                });
                break;
            }
        };
        match edit::add_attachment(&db, &query.key, &name, &bytes) {
            Ok(_) => stored += 1,
            Err(more) => problems.extend(more),
        }
    }
    if stored > 0 {
        site.mark_dirty();
    }
    if problems.is_empty() {
        return see_other(&back(&query));
    }
    let draft = edit::draft(&db, &query.key).unwrap_or_default();
    let context = view::edit(&site, &db, &query.key, &draft, &problems, false, false);
    page(REFUSED, "edit.html", &context)
}

async fn remove_attachment(
    State(site): State<Arc<Site>>,
    Query(query): Query<KeyQuery>,
    axum::Form(pairs): axum::Form<Vec<(String, String)>>,
) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let name = form::first(&pairs, "name").unwrap_or_default();
    match edit::remove_attachment(&db, &query.key, name) {
        Ok(()) => {
            site.mark_dirty();
            see_other(&back(&query))
        }
        Err(problems) => {
            if db.by_key(&query.key).is_none() {
                return not_found(
                    &site,
                    Some(&db),
                    &format!("There is no record {:?}.", query.key),
                );
            }
            let draft = edit::draft(&db, &query.key).unwrap_or_default();
            let context = view::edit(&site, &db, &query.key, &draft, &problems, false, false);
            page(REFUSED, "edit.html", &context)
        }
    }
}

/// Where a finished upload or deletion goes: the library it came from, or
/// the record's attachments.
fn back(query: &KeyQuery) -> String {
    if query.back.as_deref() == Some("media") {
        return format!("{ADMIN_PATH}media");
    }
    format!("{}#attachments", edit_url(&query.key))
}
