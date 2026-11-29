//! The themes page: choosing the theme in `motabhai.toml`.

use std::sync::Arc;

use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;

use super::respond::{REFUSED, open, page, see_other};
use super::view;
use crate::site::Site;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new().route("/admin/themes", get(themes_page).post(themes_post))
}

#[derive(Debug, serde::Deserialize)]
struct ThemesQuery {
    saved: Option<String>,
}

async fn themes_page(State(site): State<Arc<Site>>, Query(query): Query<ThemesQuery>) -> Response {
    match open(&site) {
        Ok(project) => page(
            StatusCode::OK,
            "themes.html",
            &view::themes(&site, &project, query.saved.is_some(), None),
        ),
        Err(response) => *response,
    }
}

async fn themes_post(
    State(site): State<Arc<Site>>,
    axum::Form(pairs): axum::Form<Vec<(String, String)>>,
) -> Response {
    let project = match open(&site) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    let chosen = pairs
        .iter()
        .find(|(name, _)| name == "theme")
        .map_or("", |(_, value)| value.as_str());
    let refuse = |code: &str, message: String| {
        page(
            REFUSED,
            "themes.html",
            &view::themes(&site, &project, false, Some((code, &message))),
        )
    };
    if !motabhai_core::installed_themes(project.root())
        .iter()
        .any(|theme| theme == chosen)
    {
        let message = if chosen.is_empty() {
            "Choose a theme.".to_owned()
        } else {
            format!("There is no theme {chosen:?} in themes/.")
        };
        return refuse("motabhai::admin::unknown_theme", message);
    }
    match motabhai_core::set_theme(project.root(), chosen) {
        Ok(()) => {
            site.mark_dirty();
            see_other("/admin/themes?saved")
        }
        Err(error) => refuse("motabhai::admin::write", error.to_string()),
    }
}
