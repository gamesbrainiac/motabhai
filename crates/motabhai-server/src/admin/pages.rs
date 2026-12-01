//! Pages and records: editing, creating, moving and deleting records, and the edit button's jump from a page of the site to its form.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use axum::extract::{DefaultBodyLimit, FromRequest, Multipart, Query, Request, State};
use axum::handler::Handler;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::Response;
use axum::routing::get;
use motabhai_core::Format;
use motabhai_core::Resolved;
use motabhai_core::edit::{self, EditProblem};

use super::attachments::UPLOAD_LIMIT;
use super::respond::{REFUSED, load, not_found, page, problem_page, see_other};
use super::{ADMIN_PATH, KeyQuery, edit_url, form, view};
use crate::site::Site;

/// The largest edit form, in bytes: room for the 20 MB of outputs a
/// notebook may be saved with, which a form carries as percent-encoded
/// JSON in hidden inputs.
pub(super) const FORM_LIMIT: usize = 64 * 1024 * 1024;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/admin", get(|| async { see_other(ADMIN_PATH) }))
        .route(
            "/admin/edit",
            get(edit_page).post(edit_post.layer(DefaultBodyLimit::max(FORM_LIMIT))),
        )
        .route(
            "/admin/new",
            get(new_page).post(new_post.layer(DefaultBodyLimit::max(UPLOAD_LIMIT))),
        )
        .route("/admin/slug", get(slug))
        .route("/admin/move", get(move_page).post(move_post))
        .route("/admin/delete", get(delete_page).post(delete_post))
        .route("/admin/jump", get(jump))
}

// Editing.

async fn edit_page(State(site): State<Arc<Site>>, Query(query): Query<KeyQuery>) -> Response {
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
    let draft = match edit::draft(&db, &query.key) {
        Ok(draft) => draft,
        Err(problems) => return problem_page(&site, &db, &problems),
    };
    let context = view::edit(
        &site,
        &db,
        &query.key,
        &draft,
        &[],
        query.saved.is_some(),
        false,
    );
    page(StatusCode::OK, "edit.html", &context)
}

async fn edit_post(
    State(site): State<Arc<Site>>,
    Query(query): Query<KeyQuery>,
    axum::Form(pairs): axum::Form<Vec<(String, String)>>,
) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let Some(record) = db.by_key(&query.key) else {
        return not_found(
            &site,
            Some(&db),
            &format!("There is no record {:?}.", query.key),
        );
    };
    let Some(model) = db.model(record.model()) else {
        return not_found(
            &site,
            Some(&db),
            &format!("There is no model {:?}.", record.model()),
        );
    };
    let submitted = form::decode(model, &pairs);
    if let Some(problem) = &submitted.oversized {
        let problems = std::slice::from_ref(problem);
        let context = view::edit(
            &site,
            &db,
            &query.key,
            &submitted.changes,
            problems,
            false,
            true,
        );
        return page(REFUSED, "edit.html", &context);
    }
    if let Some(action) = &submitted.action {
        let mut changes = submitted.changes;
        form::apply_action(action, &pairs, &mut changes);
        let context = view::edit(&site, &db, &query.key, &changes, &[], false, false);
        return page(StatusCode::OK, "edit.html", &context);
    }
    match edit::save(&db, &query.key, &submitted.changes) {
        Ok(()) => {
            site.mark_dirty();
            see_other(&format!("{}&saved", edit_url(&query.key)))
        }
        Err(problems) => {
            let context = view::edit(
                &site,
                &db,
                &query.key,
                &submitted.changes,
                &problems,
                false,
                true,
            );
            page(REFUSED, "edit.html", &context)
        }
    }
}

// Creating.

#[derive(Debug, serde::Deserialize)]
struct NewQuery {
    /// Left out, the page asks where the new record goes.
    parent: Option<String>,
    model: Option<String>,
    /// The format the form is shown for.
    #[serde(rename = "_format")]
    format: Option<String>,
}

async fn new_page(State(site): State<Arc<Site>>, Query(query): Query<NewQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let Some(parent) = query.parent.as_deref() else {
        return page(StatusCode::OK, "choose.html", &view::choose(&site, &db));
    };
    match view::new(
        &site,
        &db,
        parent,
        query.model.as_deref(),
        "",
        &edit::Changes::default(),
        &[],
        query.format.as_deref().and_then(|name| {
            [Format::Markdown, Format::Notebook]
                .into_iter()
                .find(|f| f.name() == name)
        }),
    ) {
        Some(context) => page(StatusCode::OK, "new.html", &context),
        None => not_found(&site, Some(&db), &format!("There is no record {parent:?}.")),
    }
}

/// What the New page form posted, in either encoding.
struct NewPost {
    pairs: Vec<(String, String)>,
    /// The notebook file chosen, when the form was multipart.
    upload: Option<edit::Upload>,
    /// Problems with reading the request itself.
    problems: Vec<EditProblem>,
}

/// Reads the form: urlencoded (the Markdown case) or multipart (the
/// notebook case, which may carry a file).
async fn read_new_post(site: &Arc<Site>, request: Request) -> NewPost {
    let multipart = request
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("multipart/form-data"));
    let mut post = NewPost {
        pairs: Vec::new(),
        upload: None,
        problems: Vec::new(),
    };
    let refused = |field: &str, message: String| EditProblem {
        field: field.to_owned(),
        code: "motabhai::admin::upload".to_owned(),
        message,
    };
    if !multipart {
        match axum::Form::<Vec<(String, String)>>::from_request(request, site).await {
            Ok(axum::Form(pairs)) => post.pairs = pairs,
            Err(error) => post.problems.push(refused("_notebook", error.body_text())),
        }
        return post;
    }
    let mut parts = match Multipart::from_request(request, site).await {
        Ok(parts) => parts,
        Err(error) => {
            post.problems.push(refused("_notebook", error.body_text()));
            return post;
        }
    };
    loop {
        let field = match parts.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(error) => {
                post.problems.push(refused("_notebook", error.body_text()));
                break;
            }
        };
        let name = field.name().unwrap_or_default().to_owned();
        let file = field.file_name().map(str::to_owned);
        let bytes = match field.bytes().await {
            Ok(bytes) => bytes,
            Err(error) => {
                post.problems.push(refused("_notebook", error.body_text()));
                break;
            }
        };
        match file {
            Some(file) if name == "_notebook" => {
                if !file.is_empty() {
                    post.upload = Some(edit::Upload {
                        name: file,
                        bytes: bytes.to_vec(),
                    });
                }
            }
            Some(_) => {}
            None => post
                .pairs
                .push((name, String::from_utf8_lossy(&bytes).into_owned())),
        }
    }
    post
}

async fn new_post(
    State(site): State<Arc<Site>>,
    Query(query): Query<NewQuery>,
    request: Request,
) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let Some(parent_key) = query.parent.as_deref() else {
        return not_found(&site, Some(&db), "A new record needs a parent.");
    };
    let Some(parent) = db.by_key(parent_key) else {
        return not_found(
            &site,
            Some(&db),
            &format!("There is no record {parent_key:?}."),
        );
    };
    let (_, default) = edit::child_models(&db, parent);
    let Some(model_id) = query.model.as_deref().or(default) else {
        return problem_page(&site, &db, &[]);
    };
    let Some(model) = db.model(model_id) else {
        return not_found(
            &site,
            Some(&db),
            &format!("There is no model {model_id:?}."),
        );
    };
    let NewPost {
        pairs,
        upload,
        mut problems,
    } = read_new_post(&site, request).await;
    let submitted = form::decode(model, &pairs);
    let id = form::first(&pairs, "_id").unwrap_or_default();
    let named = form::first(&pairs, "_format").filter(|f| !f.is_empty());
    let format = named.and_then(|name| {
        [Format::Markdown, Format::Notebook]
            .into_iter()
            .find(|f| f.name() == name)
    });
    if let (Some(name), None) = (named, format) {
        problems.push(EditProblem {
            field: "_format".to_owned(),
            code: "motabhai::admin::format_unknown".to_owned(),
            message: format!("{name:?} is not a format."),
        });
    }
    let again =
        |status: StatusCode, changes: &edit::Changes, problems: &[EditProblem]| match view::new(
            &site,
            &db,
            parent_key,
            Some(model_id),
            id,
            changes,
            problems,
            format,
        ) {
            Some(context) => page(status, "new.html", &context),
            None => not_found(&site, Some(&db), "That record is gone."),
        };
    if let Some(problem) = &submitted.oversized {
        return again(REFUSED, &submitted.changes, std::slice::from_ref(problem));
    }
    if let Some(action) = &submitted.action {
        let mut changes = submitted.changes;
        // Choosing a format only shows the form for it.
        if action != "format" {
            form::apply_action(action, &pairs, &mut changes);
        }
        return again(StatusCode::OK, &changes, &[]);
    }
    if !problems.is_empty() {
        return again(REFUSED, &submitted.changes, &problems);
    }
    let creation = edit::Creation {
        format,
        upload,
        created: Some(today()),
    };
    match edit::create(&db, parent_key, id, model_id, &submitted.changes, &creation) {
        Ok(key) => {
            site.mark_dirty();
            see_other(&edit_url(&key))
        }
        Err(problems) => again(REFUSED, &submitted.changes, &problems),
    }
}

/// The ID input of the new record form, suggesting an ID made from the
/// title typed so far.
async fn slug(Query(query): Query<HashMap<String, String>>) -> Response {
    let title = query.get("title").map_or("", String::as_str);
    let id = query.get("_id").map_or("", String::as_str);
    let context = minijinja::context! {
        suggestion => motabhai_core::slugify(title),
        id => id,
    };
    page(StatusCode::OK, "slug.html", &context)
}

// Moving.

async fn move_page(State(site): State<Arc<Site>>, Query(query): Query<KeyQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    match view::moving(&site, &db, &query.key, None, None, &[]) {
        Some(context) => page(StatusCode::OK, "move.html", &context),
        None => not_found(
            &site,
            Some(&db),
            &format!("There is no record {:?}.", query.key),
        ),
    }
}

async fn move_post(
    State(site): State<Arc<Site>>,
    Query(query): Query<KeyQuery>,
    axum::Form(pairs): axum::Form<Vec<(String, String)>>,
) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let parent = form::first(&pairs, "parent").unwrap_or_default();
    let id = form::first(&pairs, "_id").unwrap_or_default();
    match edit::move_record(&db, &query.key, parent, id) {
        Ok(key) => {
            site.mark_dirty();
            see_other(&edit_url(&key))
        }
        Err(problems) => {
            match view::moving(&site, &db, &query.key, Some(parent), Some(id), &problems) {
                Some(context) => page(REFUSED, "move.html", &context),
                None => not_found(
                    &site,
                    Some(&db),
                    &format!("There is no record {:?}.", query.key),
                ),
            }
        }
    }
}

// Deleting.

async fn delete_page(State(site): State<Arc<Site>>, Query(query): Query<KeyQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    match view::deleting(&site, &db, &query.key, &[]) {
        Some(context) => page(StatusCode::OK, "delete.html", &context),
        None => not_found(
            &site,
            Some(&db),
            &format!("There is no record {:?}.", query.key),
        ),
    }
}

async fn delete_post(State(site): State<Arc<Site>>, Query(query): Query<KeyQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let Some(record) = db.by_key(&query.key) else {
        return not_found(
            &site,
            Some(&db),
            &format!("There is no record {:?}.", query.key),
        );
    };
    // After deleting a translation, its record still exists in the
    // primary language; after deleting a record, show its parent.
    let next = if record.alt() == db.config().primary().code {
        db.parent(record)
            .map_or_else(|| ADMIN_PATH.to_owned(), |p| edit_url(p.key()))
    } else {
        edit_url(record.path())
    };
    match edit::delete(&db, &query.key) {
        Ok(()) => {
            site.mark_dirty();
            see_other(&next)
        }
        Err(problems) => match view::deleting(&site, &db, &query.key, &problems) {
            Some(context) => page(REFUSED, "delete.html", &context),
            None => not_found(
                &site,
                Some(&db),
                &format!("There is no record {:?}.", query.key),
            ),
        },
    }
}

// The edit button.

#[derive(Debug, serde::Deserialize)]
struct JumpQuery {
    url: String,
}

/// Goes from a page of the site to the form of the record it shows: the
/// record served at that URL, or else at the nearest URL above it, as for a
/// tag page or a further page of a list.
async fn jump(State(site): State<Arc<Site>>, Query(query): Query<JumpQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let mut url = query.url.clone();
    loop {
        match db.resolve_url(&url) {
            Some(Resolved::Record(r) | Resolved::Redirect(r) | Resolved::Attachment(r, _)) => {
                return see_other(&edit_url(r.key()));
            }
            Some(_) => return see_other(ADMIN_PATH),
            None => {}
        }
        let trimmed = url.trim_end_matches('/');
        let Some((parent, _)) = trimmed.rsplit_once('/') else {
            return see_other(ADMIN_PATH);
        };
        url = format!("{parent}/");
    }
}

/// Today's date here, which a new page records as its `_created`.
/// `MOTABHAI_TODAY` (a date such as `2026-11-29`) replaces it, so that
/// what a test creates does not depend on the day it runs.
fn today() -> motabhai_core::jiff::civil::Date {
    std::env::var("MOTABHAI_TODAY")
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or_else(|| motabhai_core::jiff::ZonedDateTime::now().date())
}
