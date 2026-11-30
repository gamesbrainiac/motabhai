//! The page tree: the Pages screen, and the fragments the sidebar's tree
//! fetches when a branch opens or the filter is typed, and the bulk actions
//! on several pages at once.

use std::sync::Arc;

use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};

use super::form;
use super::respond::{REFUSED, fragment, load, not_found, page};
use super::view;
use crate::site::Site;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/admin/pages", get(pages))
        .route("/admin/tree/children", get(children))
        .route("/admin/tree/filter", get(filter))
        .route("/admin/bulk", post(bulk))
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

/// One page a bulk action did not do, and why.
#[derive(Debug, serde::Serialize)]
struct Refusal {
    key: String,
    message: String,
}

/// What a bulk action did, page by page.
#[derive(Debug, Default, serde::Serialize)]
struct Outcome {
    action: String,
    /// The pages the action was done to.
    done: Vec<String>,
    /// Pages left alone because a page above them was deleted too.
    skipped: Vec<String>,
    refused: Vec<Refusal>,
}

fn changes_of(hidden: &str) -> motabhai_core::edit::Changes {
    let mut changes = motabhai_core::edit::Changes::default();
    changes.fields.insert(
        "_hidden".to_owned(),
        motabhai_core::edit::Input::Values(vec![hidden.to_owned()]),
    );
    changes
}

/// Deletes, hides or unhides the pages named by `key` (repeated), each on
/// its own: the answer is JSON listing what was done and each refusal.
/// Hiding and unhiding write only `_hidden`.
async fn bulk(
    State(site): State<Arc<Site>>,
    axum::Form(pairs): axum::Form<Vec<(String, String)>>,
) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let action = form::first(&pairs, "action").unwrap_or_default();
    let mut keys: Vec<&str> = pairs
        .iter()
        .filter(|(name, key)| name == "key" && !key.trim().is_empty())
        .map(|(_, key)| key.as_str())
        .collect();
    keys.sort_unstable();
    keys.dedup();
    if !matches!(action, "delete" | "hide" | "unhide") || keys.is_empty() {
        return page(
            REFUSED,
            "message.html",
            &minijinja::context! {
                shell => view::shell(&site, Some(&db), view::Section::Pages, None),
                title => "Cannot do that",
                message => "A bulk action needs an action (delete, hide or unhide) and at least one page.",
            },
        );
    }
    let mut outcome = Outcome {
        action: action.to_owned(),
        ..Outcome::default()
    };
    let primary = &db.config().primary().code;
    // The home page is refused below, so it does not make the rest "inside" it.
    let chosen: Vec<&str> = keys.iter().copied().filter(|key| *key != "/").collect();
    for key in keys {
        let refuse = |outcome: &mut Outcome, message: String| {
            outcome.refused.push(Refusal {
                key: key.to_owned(),
                message,
            });
        };
        let Some(record) = db.by_key(key) else {
            refuse(&mut outcome, format!("There is no page {key:?}."));
            continue;
        };
        if record.is_root() {
            refuse(
                &mut outcome,
                "The home page cannot be changed this way.".to_owned(),
            );
            continue;
        }
        if record.alt() != primary {
            refuse(
                &mut outcome,
                "Use the page in the primary language.".to_owned(),
            );
            continue;
        }
        if action == "delete" {
            let inside = chosen.iter().any(|other| {
                *other != key && key.starts_with(&format!("{}/", other.trim_end_matches('/')))
            });
            if inside {
                outcome.skipped.push(key.to_owned());
                continue;
            }
        }
        let result = match action {
            "delete" => motabhai_core::edit::delete(&db, key),
            "hide" => motabhai_core::edit::save(&db, key, &changes_of("true")),
            _ => motabhai_core::edit::save(&db, key, &changes_of("false")),
        };
        match result {
            Ok(()) => outcome.done.push(key.to_owned()),
            Err(problems) => {
                let message = problems
                    .iter()
                    .map(|p| p.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; ");
                refuse(&mut outcome, message);
            }
        }
    }
    if !outcome.done.is_empty() {
        site.mark_dirty();
    }
    axum::Json(outcome).into_response()
}
