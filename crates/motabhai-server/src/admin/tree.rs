//! The page tree: the Pages screen, and the fragments the sidebar's tree
//! fetches when a branch opens or the filter is typed.

use std::sync::Arc;

use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;

use super::respond::{fragment, load, not_found, page};
use super::view;
use crate::site::Site;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/admin/", get(pages))
        .route("/admin/tree/children", get(children))
        .route("/admin/tree/filter", get(filter))
}

async fn pages(State(site): State<Arc<Site>>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    page(StatusCode::OK, "tree.html", &view::tree(&site, &db))
}

#[derive(Debug, serde::Deserialize)]
struct ChildrenQuery {
    key: String,
    /// The first child to show, for a "Show more" button.
    #[serde(default)]
    from: usize,
}

/// The rows of one branch's children.
async fn children(State(site): State<Arc<Site>>, Query(query): Query<ChildrenQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    // A translation's branch is its primary record's.
    let (_, path) = motabhai_core::split_key(&query.key);
    let Some(record) = db.get(&path) else {
        return not_found(
            &site,
            Some(&db),
            &format!("There is no record {:?}.", query.key),
        );
    };
    fragment(
        "tree_children.html",
        &view::children(&db, record, query.from),
    )
}

#[derive(Debug, serde::Deserialize)]
struct FilterQuery {
    #[serde(default)]
    q: String,
}

/// The tree narrowed to the pages matching what was typed.
async fn filter(State(site): State<Arc<Site>>, Query(query): Query<FilterQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    fragment("tree_filter.html", &view::filter(&db, &query.q))
}
