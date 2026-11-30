//! The command palette's search: pages and actions matching what was typed.

use std::sync::Arc;

use axum::Router;
use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::get;

use super::respond::{fragment, load};
use super::view;
use crate::site::Site;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new().route("/admin/search", get(search))
}

#[derive(Debug, serde::Deserialize)]
struct SearchQuery {
    #[serde(default)]
    q: String,
    /// The record being edited, whose own actions are offered.
    page: Option<String>,
}

/// The matches as a fragment of results for the palette to show.
async fn search(State(site): State<Arc<Site>>, Query(query): Query<SearchQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    fragment(
        "search.html",
        &view::search(&site, &db, &query.q, query.page.as_deref()),
    )
}
