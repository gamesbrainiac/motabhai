//! The dashboard, the build status stream, and deploying.

use std::convert::Infallible;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use motabhai_core::{Database, Project};
use tokio_stream::StreamExt;
use tokio_stream::wrappers::WatchStream;

use super::changes;
use super::respond::{load, not_found, open, page, see_other};
use super::view::{self, Section};
use crate::site::Site;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/admin/", get(dashboard))
        .route("/admin/events", get(events))
        .route("/admin/deploy", get(deploy_page).post(deploy))
        .route("/admin/deploy/events", get(deploy_events))
}

async fn dashboard(State(site): State<Arc<Site>>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let root = site.root().to_path_buf();
    let changes = changes::changes(&root, Some(&db));
    page(
        StatusCode::OK,
        "dashboard.html",
        &view::dashboard(&site, &db, changes),
    )
}

/// Server-sent events: `status` with the build status as JSON, now and
/// after every change.
async fn events(State(site): State<Arc<Site>>) -> impl IntoResponse {
    let stream = WatchStream::new(site.watch_status()).map(|status| {
        Ok::<_, Infallible>(
            Event::default()
                .event("status")
                .json_data(view::build_status(&status))
                .unwrap_or_default(),
        )
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

#[derive(Debug, serde::Deserialize)]
struct TargetQuery {
    target: String,
}

/// Starts deploying to a target of the site's config, and leads to the
/// page showing its output.
async fn deploy(State(site): State<Arc<Site>>, Query(query): Query<TargetQuery>) -> Response {
    let project = match open(&site) {
        Ok(project) => project,
        Err(response) => return *response,
    };
    let Some(target) = project.config().deploy_target(&query.target) else {
        return not_found(
            &site,
            None,
            &format!("There is no deploy target {:?}.", query.target),
        );
    };
    let destination = view::destination(target);
    match site.deploys().start(&site, &target.name, destination) {
        Ok(_) => see_other("/admin/deploy"),
        Err(running) => page(
            StatusCode::CONFLICT,
            "message.html",
            &minijinja::context! {
                shell => shell_of(&site, &project),
                title => "A deploy is running",
                message => format!(
                    "A deploy to {} is already running. Wait for it to end, then deploy again.",
                    running.target
                ),
            },
        ),
    }
}

fn shell_of(site: &Site, project: &Project) -> minijinja::Value {
    let db = Database::load(project).ok();
    view::shell(site, db.as_ref(), Section::Dashboard, None)
}

/// The deploy running now, or the last one, with its output so far.
async fn deploy_page(State(site): State<Arc<Site>>) -> Response {
    let db = Project::open(site.root())
        .ok()
        .and_then(|project| Database::load(&project).ok());
    page(
        StatusCode::OK,
        "deploy.html",
        &view::deploy(&site, db.as_ref(), site.deploys().last().as_deref()),
    )
}

#[derive(Debug, serde::Deserialize)]
struct FromQuery {
    /// How many bytes of the output the page already shows.
    #[serde(default)]
    from: usize,
}

/// Server-sent events of the last deploy: `progress` after every change,
/// with what it printed since the last one and its state, as JSON.
async fn deploy_events(State(site): State<Arc<Site>>, Query(query): Query<FromQuery>) -> Response {
    let Some(run) = site.deploys().last() else {
        return not_found(&site, None, "No deploy has run since the server started.");
    };
    let mut sent = query.from;
    let target = run.target.clone();
    let stream = WatchStream::new(run.subscribe()).map(move |progress| {
        let new = progress.output.get(sent..).unwrap_or_default();
        let data = view::deploy_progress(&target, &progress, new);
        sent = progress.output.len();
        Ok::<_, Infallible>(
            Event::default()
                .event("progress")
                .json_data(data)
                .unwrap_or_default(),
        )
    });
    Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response()
}
