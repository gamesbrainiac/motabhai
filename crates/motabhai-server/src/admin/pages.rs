//! Pages and records: editing, creating, moving and deleting records, and the edit button's jump from a page of the site to its form.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use motabhai_core::Resolved;
use motabhai_core::edit;

use super::respond::{REFUSED, load, not_found, page, problem_page, see_other};
use super::{ADMIN_PATH, KeyQuery, edit_url, form, view};
use crate::site::Site;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/admin", get(|| async { see_other(ADMIN_PATH) }))
        .route("/admin/edit", get(edit_page).post(edit_post))
        .route("/admin/new", get(new_page).post(new_post))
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
    ) {
        Some(context) => page(StatusCode::OK, "new.html", &context),
        None => not_found(&site, Some(&db), &format!("There is no record {parent:?}.")),
    }
}

async fn new_post(
    State(site): State<Arc<Site>>,
    Query(query): Query<NewQuery>,
    axum::Form(pairs): axum::Form<Vec<(String, String)>>,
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
    let submitted = form::decode(model, &pairs);
    let id = form::first(&pairs, "_id").unwrap_or_default();
    if let Some(action) = &submitted.action {
        let mut changes = submitted.changes;
        form::apply_action(action, &pairs, &mut changes);
        return match view::new(&site, &db, parent_key, Some(model_id), id, &changes, &[]) {
            Some(context) => page(StatusCode::OK, "new.html", &context),
            None => not_found(&site, Some(&db), "That record is gone."),
        };
    }
    match edit::create(&db, parent_key, id, model_id, &submitted.changes) {
        Ok(key) => {
            site.mark_dirty();
            see_other(&edit_url(&key))
        }
        Err(problems) => {
            match view::new(
                &site,
                &db,
                parent_key,
                Some(model_id),
                id,
                &submitted.changes,
                &problems,
            ) {
                Some(context) => page(REFUSED, "new.html", &context),
                None => not_found(&site, Some(&db), "That record is gone."),
            }
        }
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
