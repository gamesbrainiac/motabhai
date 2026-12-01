//! Running a notebook's cells: the admin's four endpoints in front of the
//! private Jupyter Server (`crate::jupyter`), and what the edit page says
//! about running.
//!
//! All four are behind the admin's guard and take the record as `?key=`:
//!
//! - `POST /admin/notebook/run` with the form fields `code` (the code to
//!   run, as the editor has it) and `cell` (a token the page chooses; not
//!   used by the server): a stream of server-sent events (see below).
//! - `POST /admin/notebook/interrupt`: interrupts the notebook's running
//!   cell, if one runs; 204.
//! - `POST /admin/notebook/restart`: restarts the notebook's kernel, if it
//!   has one, ending a running cell's events; 204.
//! - `GET /admin/notebook/status`: whether its cells can run, as JSON:
//!   `{"can_run":true}` or `{"can_run":false,"reason":..,"message":..}`
//!   with the details of the refusal below.
//!
//! Any other method is 405 (axum's method routing). Every request goes
//! through [`check`], the one place that decides whether code may run, in
//! this order (the guard and the loopback address come first, as the
//! admin is not served at all off loopback): the dev server listens on
//! loopback (`not_loopback`, 403), `[notebook] execute = true`
//! (`not_enabled`, 403: nothing at all is invoked when it is off), the
//! record exists (`not_found`, 404), it is a notebook (`not_notebook`,
//! 422), Jupyter is found (`jupyter_not_found`, 503, with `command`), and
//! the notebook's kernel is installed (`kernel_not_installed`, 503, with
//! `kernel` and `kernels`). Refusals are compact JSON with `reason` first,
//! then `message`, then the details. Checking calls the Jupyter program
//! only with probes (see `crate::jupyter`), and only once `execute` is on.
//! Interrupt and restart start nothing: with no kernel for the notebook
//! they do nothing.
//!
//! The events of a run, each `data` one line of JSON:
//!
//! - `status`: `{"state":"running"}` when the code is sent to the kernel,
//!   with `"restarted":true` when the kernel is new since the notebook's
//!   last run (it was restarted, stopped for being idle, or died); last,
//!   `{"state":"ok"|"error"|"interrupted","execution_count":<n>}`. A run
//!   ended by a restart ends with `{"state":"interrupted","reason":"restarted"}`.
//! - `output`: `{"index":<n>,"html":"..","raw":{..}}`: the cell's output
//!   at `index` (from 0) is now `raw`, an nbformat output object, which the
//!   page keeps to save; `html` is it rendered and sanitised as the edit
//!   page renders stored outputs. An index seen before replaces that
//!   output: stream text is merged into the stream output before it, as
//!   nbformat stores it, and `update_display_data` updates outputs by
//!   display id. Images in `html` are `<img src="nb-<hash>.png">` (or
//!   `.jpg`), the file names the build would write; the page makes
//!   addresses for them from the bytes in `raw`.
//! - `clear`: `{}`: the outputs so far are cleared (`clear_output`; with
//!   `wait`, just before the next output); indexes start again from 0.
//! - `problem`: `{"reason":"..","message":".."}`, and the stream ends:
//!   `jupyter_failed` (Jupyter could not start; the message has its last
//!   error output), `jupyter_exited`, `kernel_failed` (the kernel could not
//!   be started), `kernel_died` (it stopped during the run; the next run
//!   makes a new one).
//!
//! The stream ends after the last `status` or a `problem`. A page that
//! goes away does not stop the run; Interrupt does.

use std::convert::Infallible;
use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use motabhai_core::db::CONTENT_DIR;
use motabhai_core::{Database, Format, Record, Value as FieldValue};
use motabhai_render::notebook::{Context, render_output};
use serde::Serialize;
use tokio_stream::StreamExt as _;
use tokio_stream::wrappers::ReceiverStream;

use super::respond::{self, load};
use crate::jupyter::{Found, RunEvent, Target};
use crate::site::Site;

pub(super) fn routes() -> Router<Arc<Site>> {
    Router::new()
        .route("/admin/notebook/run", post(run))
        .route("/admin/notebook/interrupt", post(interrupt))
        .route("/admin/notebook/restart", post(restart))
        .route("/admin/notebook/status", get(status))
}

/// Why cells cannot run, as the endpoints and the edit page say it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Refusal {
    /// The code: `not_loopback`, `not_enabled`, `not_authorised`,
    /// `not_found`, `not_notebook`, `jupyter_not_found` or
    /// `kernel_not_installed`.
    pub reason: &'static str,
    /// For a person.
    pub message: String,
    /// The `jupyter` setting, for `jupyter_not_found`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The notebook's kernel, for `kernel_not_installed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kernel: Option<String>,
    /// The installed kernels, for `kernel_not_installed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kernels: Option<Vec<String>>,
    #[serde(skip)]
    status: StatusCode,
}

/// The request header that carries the page's run key.
pub(crate) const RUN_KEY_HEADER: &str = "x-motabhai-run";

impl Refusal {
    fn not_enabled() -> Self {
        Self::new(
            "not_enabled",
            StatusCode::FORBIDDEN,
            "Running cells is not turned on for this site: add `[notebook] execute = true` \
             to motabhai.toml."
                .to_owned(),
        )
    }

    fn not_authorised() -> Self {
        Self::new(
            "not_authorised",
            StatusCode::FORBIDDEN,
            "This request does not carry the run key of the admin's edit page, so nothing \
             was run. Reload the page and try again."
                .to_owned(),
        )
    }

    fn new(reason: &'static str, status: StatusCode, message: String) -> Self {
        Self {
            reason,
            message,
            command: None,
            kernel: None,
            kernels: None,
            status,
        }
    }

    fn response(&self) -> Response {
        json(self.status, &self)
    }
}

/// A JSON answer that is never cached.
fn json(status: StatusCode, body: &impl Serialize) -> Response {
    let text = serde_json::to_string(body).unwrap_or_else(|_| "{}".to_owned());
    let mut response = Response::new(Body::from(text));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The kernel a notebook record's notebook names, or the site's default.
fn kernel_of(db: &Database, record: &Record) -> String {
    let body = db
        .model(record.model())
        .and_then(|m| m.body_field())
        .map_or("body", |f| f.name.as_str());
    let named = match record.get(body).as_deref() {
        Some(FieldValue::Notebook(notebook)) => notebook
            .metadata()
            .and_then(|m| m.get("kernelspec"))
            .and_then(|k| k.get("name"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        _ => None,
    };
    named.unwrap_or_else(|| db.config().notebook.kernel.clone())
}

/// Whether the record `key` of the site `db` may run code now, and where:
/// every check, in the order the module documentation gives, the first
/// that fails answering. Calls the Jupyter program only with probes, and
/// only once running is on. Blocks (probes run the program).
pub(crate) fn check(site: &Site, db: &Database, key: &str) -> Result<Target, Refusal> {
    if !site.admin() {
        return Err(Refusal::new(
            "not_loopback",
            StatusCode::FORBIDDEN,
            "Cells run only when the dev server listens on a loopback address such as 127.0.0.1."
                .to_owned(),
        ));
    }
    let config = &db.config().notebook;
    if !config.execute {
        return Err(Refusal::not_enabled());
    }
    let Some(record) = db.by_key(key) else {
        return Err(Refusal::new(
            "not_found",
            StatusCode::NOT_FOUND,
            format!("There is no record {key:?}."),
        ));
    };
    if record.format() != Format::Notebook {
        return Err(Refusal::new(
            "not_notebook",
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("The record {key:?} is not a notebook."),
        ));
    }
    let root = site.root();
    let jupyter = config.program(root);
    let Found::Yes { kernels } = site.jupyter().probe(&jupyter) else {
        let mut refusal = Refusal::new(
            "jupyter_not_found",
            StatusCode::SERVICE_UNAVAILABLE,
            format!(
                "Jupyter was not found: `{}` is not a working Jupyter Server 2 with nbconvert. \
                 Install Jupyter, or set `[notebook] jupyter` to the jupyter program.",
                config.jupyter
            ),
        );
        refusal.command = Some(config.jupyter.clone());
        return Err(refusal);
    };
    let kernel = kernel_of(db, record);
    if !kernels.contains(&kernel) {
        let installed = if kernels.is_empty() {
            "none".to_owned()
        } else {
            kernels.join(", ")
        };
        let mut refusal = Refusal::new(
            "kernel_not_installed",
            StatusCode::SERVICE_UNAVAILABLE,
            format!(
                "The notebook's kernel \"{kernel}\" is not installed. Installed kernels: {installed}."
            ),
        );
        refusal.kernel = Some(kernel);
        refusal.kernels = Some(kernels);
        return Err(refusal);
    }
    let content = root.join(CONTENT_DIR);
    let file = motabhai_core::edit::record_file(db, record);
    let path = file
        .strip_prefix(&content)
        .unwrap_or_else(|_| Path::new(file.file_name().unwrap_or_default()))
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    Ok(Target {
        program: jupyter,
        content,
        session_key: format!("{}:{}", record.alt(), record.path()),
        path,
        kernel,
    })
}

/// What the edit page of a notebook record says about running its cells.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct RunView {
    pub can_run: bool,
    /// The refusal's code, when cells cannot run.
    pub reason: String,
    /// The refusal's message, when cells cannot run.
    pub message: String,
    /// The run key, while running is on (whether or not Jupyter and the
    /// kernel are there); empty otherwise.
    pub run_key: String,
}

/// Whether the cells of the notebook record `key` can run, for its edit
/// page: [`check`], off the async workers' backs.
pub(crate) fn run_view(site: &Site, db: &Database, key: &str) -> RunView {
    let run_key = if site.admin() && db.config().notebook.execute {
        site.run_key().unwrap_or_default().to_owned()
    } else {
        String::new()
    };
    match tokio::task::block_in_place(|| check(site, db, key)) {
        Ok(_) => RunView {
            can_run: true,
            run_key,
            ..RunView::default()
        },
        Err(refusal) => RunView {
            can_run: false,
            reason: refusal.reason.to_owned(),
            message: refusal.message,
            run_key,
        },
    }
}

/// The Jupyter program the site `db` wants running: `None` when it does
/// not let cells run.
fn wanted(site: &Site, db: &Database) -> Option<std::path::PathBuf> {
    let config = &db.config().notebook;
    (site.admin() && config.execute).then(|| config.program(site.root()))
}

/// Stops the site's Jupyter, in the background, when `db` no longer wants
/// it: running turned off, or `jupyter` naming another program. Every
/// admin page that loads the site calls this; stopping runs nothing, so
/// it needs no run key.
pub(super) fn settle(site: &Site, db: &Database) {
    let wanted = wanted(site, db);
    if !site.jupyter().unwanted(wanted.as_deref()) {
        return;
    }
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        let jupyter = site.jupyter().clone();
        runtime.spawn(async move {
            jupyter.retire(wanted.as_deref()).await;
        });
    }
}

/// Whether `headers` carry the site's run key.
fn has_run_key(site: &Site, headers: &HeaderMap) -> bool {
    site.is_run_key(headers.get(RUN_KEY_HEADER).map(HeaderValue::as_bytes))
}

#[derive(Debug, serde::Deserialize)]
struct KeyParam {
    #[serde(default)]
    key: String,
}

#[derive(Debug, serde::Deserialize)]
struct RunForm {
    #[serde(default)]
    code: String,
}

/// Why a request may not run code: a refusal, or a page saying why the
/// site does not load.
enum Refused {
    Refusal(Refusal),
    Broken(Box<Response>),
}

impl Refused {
    fn response(self) -> Response {
        match self {
            Self::Refusal(refusal) => refusal.response(),
            Self::Broken(response) => *response,
        }
    }
}

/// Loads the site and runs [`check`] for `key` on a blocking thread. With
/// `headers` (a request that runs, interrupts or restarts), the run key is
/// required too, right after `execute` is found on.
async fn checked(
    site: &Arc<Site>,
    key: String,
    headers: Option<HeaderMap>,
) -> Result<Target, Refused> {
    let site = site.clone();
    let checked = tokio::task::spawn_blocking(move || {
        let db = load(&site).map_err(Refused::Broken)?;
        if let Some(headers) = headers
            && site.admin()
            && db.config().notebook.execute
            && !has_run_key(&site, &headers)
        {
            return Err(Refused::Refusal(Refusal::not_authorised()));
        }
        check(&site, &db, &key).map_err(Refused::Refusal)
    })
    .await;
    checked.unwrap_or_else(|_| Err(broken()))
}

fn broken() -> Refused {
    Refused::Broken(Box::new(StatusCode::INTERNAL_SERVER_ERROR.into_response()))
}

async fn run(
    State(site): State<Arc<Site>>,
    Query(query): Query<KeyParam>,
    headers: HeaderMap,
    axum::Form(form): axum::Form<RunForm>,
) -> Response {
    let target = match checked(&site, query.key, Some(headers)).await {
        Ok(target) => target,
        Err(refused) => return refused.response(),
    };
    let (sender, receiver) = tokio::sync::mpsc::channel(256);
    tokio::spawn(site.jupyter().clone().run(target, form.code, sender));
    let events = ReceiverStream::new(receiver).map(|event| Ok::<_, Infallible>(sse(&event)));
    let mut response = Sse::new(events)
        .keep_alive(KeepAlive::default())
        .into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// A run's event as a server-sent event.
fn sse(event: &RunEvent) -> Event {
    let (name, data) = match event {
        RunEvent::Output { index, raw } => {
            // Image addresses are left as the file names; see the module
            // documentation.
            let html = render_output(raw, &Context::new()).html;
            (
                "output",
                serde_json::json!({"index": index, "html": html, "raw": raw}),
            )
        }
        RunEvent::Append { index, text } => (
            "output",
            serde_json::json!({"index": index, "append": text}),
        ),
        RunEvent::Clear => ("clear", serde_json::json!({})),
        RunEvent::Status(status) => ("status", status.clone()),
        RunEvent::Problem { reason, message } => (
            "problem",
            serde_json::json!({"reason": reason, "message": message}),
        ),
    };
    Event::default().event(name).data(data.to_string())
}

/// What interrupt and restart do with running turned off since the page
/// was made: stop the site's Jupyter, if one still runs, which ends a
/// running cell. Answers `None` when running is on (go on as usual).
async fn stop_only(site: &Arc<Site>, headers: &HeaderMap) -> Option<Response> {
    let db = {
        let site = site.clone();
        match tokio::task::spawn_blocking(move || {
            respond::load_quiet(&site).map_err(Refused::Broken)
        })
        .await
        {
            Ok(Ok(db)) => db,
            Ok(Err(refused)) => return Some(refused.response()),
            Err(_) => return Some(broken().response()),
        }
    };
    if !site.admin() || db.config().notebook.execute {
        return None;
    }
    if site.jupyter().serving().is_none() {
        return Some(Refusal::not_enabled().response());
    }
    if !has_run_key(site, headers) {
        return Some(Refusal::not_authorised().response());
    }
    site.jupyter().retire(None).await;
    Some(StatusCode::NO_CONTENT.into_response())
}

async fn interrupt(
    State(site): State<Arc<Site>>,
    Query(query): Query<KeyParam>,
    headers: HeaderMap,
) -> Response {
    if let Some(response) = stop_only(&site, &headers).await {
        return response;
    }
    match checked(&site, query.key, Some(headers)).await {
        Ok(target) => {
            site.jupyter().interrupt(&target.session_key).await;
            StatusCode::NO_CONTENT.into_response()
        }
        Err(refused) => refused.response(),
    }
}

async fn restart(
    State(site): State<Arc<Site>>,
    Query(query): Query<KeyParam>,
    headers: HeaderMap,
) -> Response {
    if let Some(response) = stop_only(&site, &headers).await {
        return response;
    }
    match checked(&site, query.key, Some(headers)).await {
        Ok(target) => {
            site.jupyter().restart(&target.session_key).await;
            StatusCode::NO_CONTENT.into_response()
        }
        Err(refused) => refused.response(),
    }
}

#[derive(Debug, Serialize)]
struct StatusBody {
    can_run: bool,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    refusal: Option<Refusal>,
}

/// `{"can_run":true}`, or the refusal as `can_run: false` with status
/// 200, except that a record that does not exist or is not a notebook is
/// refused as the other endpoints refuse it.
async fn status(State(site): State<Arc<Site>>, Query(query): Query<KeyParam>) -> Response {
    match checked(&site, query.key, None).await {
        Ok(_) => json(
            StatusCode::OK,
            &StatusBody {
                can_run: true,
                refusal: None,
            },
        ),
        Err(Refused::Refusal(refusal))
            if !matches!(refusal.reason, "not_found" | "not_notebook") =>
        {
            json(
                StatusCode::OK,
                &StatusBody {
                    can_run: false,
                    refusal: Some(refusal),
                },
            )
        }
        Err(refused) => refused.response(),
    }
}
