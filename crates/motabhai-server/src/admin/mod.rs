//! The admin UI: forms generated from the models that write content files
//! back through `motabhai_core::edit`.
//!
//! Every page is rendered on the server from templates embedded in the
//! binary. Forms work without JavaScript; htmx (also embedded) only makes
//! the flow block buttons and the ID suggestion update in place.
//!
//! Each request loads the site afresh, so the admin always shows what is on
//! disk, including hand edits. After a write the site is marked dirty, so
//! the next page request (such as the preview) waits for the rebuild.
//!
//! The admin writes files, so it answers only requests that name this
//! machine in `Host` (against DNS rebinding), and refuses writes that a
//! browser says come from another site (against cross-site forms).

mod form;
mod view;

use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use motabhai_core::edit::{self, EditProblem};
use motabhai_core::{Database, Project, Resolved};
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};

use crate::site::{Site, plain_report};

/// Where the admin UI is served.
pub const ADMIN_PATH: &str = "/admin/";

/// The largest attachment upload, in bytes.
const UPLOAD_LIMIT: usize = 256 * 1024 * 1024;

/// What a query value escapes: enough to keep `&`, `=`, `#`, `+` and `%`
/// from changing its meaning, leaving `/` and `:` readable.
const QUERY: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'&')
    .add(b'+')
    .add(b'<')
    .add(b'=')
    .add(b'>')
    .add(b'?')
    .add(b'`');

/// A value made safe to put in a query string.
pub(crate) fn query_value(text: &str) -> String {
    utf8_percent_encode(text, QUERY).to_string()
}

/// The admin page editing the record `key`.
pub(crate) fn edit_url(key: &str) -> String {
    format!("{ADMIN_PATH}edit?key={}", query_value(key))
}

pub(crate) fn router(site: Arc<Site>) -> Router<Arc<Site>> {
    Router::new()
        .route("/admin", get(|| async { see_other(ADMIN_PATH) }))
        .route("/admin/", get(tree))
        .route("/admin/edit", get(edit_page).post(edit_post))
        .route("/admin/new", get(new_page).post(new_post))
        .route("/admin/slug", get(slug))
        .route("/admin/move", get(move_page).post(move_post))
        .route("/admin/delete", get(delete_page).post(delete_post))
        .route(
            "/admin/attachments",
            post(upload).layer(DefaultBodyLimit::max(UPLOAD_LIMIT)),
        )
        .route("/admin/attachments/delete", post(remove_attachment))
        .route("/admin/themes", get(themes_page).post(themes_post))
        .route("/admin/jump", get(jump))
        .route("/admin/static/{file}", get(asset))
        .layer(middleware::from_fn(guard))
        .with_state(site)
}

// Safety.

/// Refuses requests that do not name this machine, and writes from other
/// sites.
async fn guard(request: Request, next: Next) -> Response {
    let headers = request.headers();
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    if !is_local_host(&host) {
        return forbidden("the admin answers only requests for localhost");
    }
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    if !reads && !same_origin(headers, &host) {
        return forbidden("the admin refuses changes sent from other sites");
    }
    next.run(request).await
}

/// Whether a `Host` header names this machine: `localhost`, a loopback
/// address, with or without a port.
fn is_local_host(host: &str) -> bool {
    let name = if let Some(rest) = host.strip_prefix('[') {
        rest.split(']').next().unwrap_or_default()
    } else {
        host.rsplit_once(':').map_or(host, |(name, _)| name)
    };
    name.eq_ignore_ascii_case("localhost")
        || name
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

fn same_origin(headers: &HeaderMap, host: &str) -> bool {
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    if let Some(site) = header("sec-fetch-site")
        && !matches!(site, "same-origin" | "none")
    {
        return false;
    }
    match header("origin") {
        None => true,
        Some(origin) => origin == format!("http://{host}"),
    }
}

fn forbidden(message: &str) -> Response {
    let mut response = Response::new(Body::from(format!("{message}\n")));
    *response.status_mut() = StatusCode::FORBIDDEN;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}

// Responses.

fn see_other(location: &str) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = StatusCode::SEE_OTHER;
    if let Ok(value) = HeaderValue::from_str(location) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    response
}

fn html(status: StatusCode, body: String) -> Response {
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn page(status: StatusCode, name: &str, context: &minijinja::Value) -> Response {
    match view::render(name, context) {
        Ok(body) => html(status, body),
        Err(error) => html(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("<pre>{}</pre>", view::escape(&format!("{error:#}"))),
        ),
    }
}

fn not_found(message: &str) -> Response {
    page(
        StatusCode::NOT_FOUND,
        "message.html",
        &minijinja::context! { title => "Not found", message => message },
    )
}

/// The site, loaded afresh, or a page showing why it does not load.
fn load(site: &Site) -> Result<Database, Box<Response>> {
    let loaded = Project::open(site.root()).and_then(|project| Database::load(&project));
    loaded.map_err(|error| {
        Box::new(page(
            StatusCode::INTERNAL_SERVER_ERROR,
            "broken.html",
            &minijinja::context! { report => plain_report(&error) },
        ))
    })
}

/// The status of a page that shows refused input again.
const REFUSED: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;

// The tree.

async fn tree(State(site): State<Arc<Site>>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    page(StatusCode::OK, "tree.html", &view::tree(&site, &db))
}

// Editing.

#[derive(Debug, serde::Deserialize)]
struct KeyQuery {
    key: String,
    saved: Option<String>,
}

async fn edit_page(State(site): State<Arc<Site>>, Query(query): Query<KeyQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    if db.by_key(&query.key).is_none() {
        return not_found(&format!("There is no record {:?}.", query.key));
    }
    let draft = match edit::draft(&db, &query.key) {
        Ok(draft) => draft,
        Err(problems) => return problem_page(&problems),
    };
    let context = view::edit(&site, &db, &query.key, &draft, &[], query.saved.is_some());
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
        return not_found(&format!("There is no record {:?}.", query.key));
    };
    let Some(model) = db.model(record.model()) else {
        return not_found(&format!("There is no model {:?}.", record.model()));
    };
    let submitted = form::decode(model, &pairs);
    if let Some(action) = &submitted.action {
        let mut changes = submitted.changes;
        form::apply_action(action, &pairs, &mut changes);
        let context = view::edit(&site, &db, &query.key, &changes, &[], false);
        return page(StatusCode::OK, "edit.html", &context);
    }
    match edit::save(&db, &query.key, &submitted.changes) {
        Ok(()) => {
            site.mark_dirty();
            see_other(&format!("{}&saved", edit_url(&query.key)))
        }
        Err(problems) => {
            let context = view::edit(&site, &db, &query.key, &submitted.changes, &problems, false);
            page(REFUSED, "edit.html", &context)
        }
    }
}

fn problem_page(problems: &[EditProblem]) -> Response {
    page(
        REFUSED,
        "message.html",
        &minijinja::context! { title => "Cannot do that", problems => minijinja::Value::from(minijinja::value::Serde(view::problems(problems))) },
    )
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
        return page(StatusCode::OK, "choose.html", &view::choose(&db));
    };
    match view::new(
        &db,
        parent,
        query.model.as_deref(),
        "",
        &edit::Changes::default(),
        &[],
    ) {
        Some(context) => page(StatusCode::OK, "new.html", &context),
        None => not_found(&format!("There is no record {parent:?}.")),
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
        return not_found("A new record needs a parent.");
    };
    let Some(parent) = db.by_key(parent_key) else {
        return not_found(&format!("There is no record {parent_key:?}."));
    };
    let (_, default) = edit::child_models(&db, parent);
    let Some(model_id) = query.model.as_deref().or(default) else {
        return problem_page(&[]);
    };
    let Some(model) = db.model(model_id) else {
        return not_found(&format!("There is no model {model_id:?}."));
    };
    let submitted = form::decode(model, &pairs);
    let id = form::first(&pairs, "_id").unwrap_or_default();
    if let Some(action) = &submitted.action {
        let mut changes = submitted.changes;
        form::apply_action(action, &pairs, &mut changes);
        return match view::new(&db, parent_key, Some(model_id), id, &changes, &[]) {
            Some(context) => page(StatusCode::OK, "new.html", &context),
            None => not_found("That record is gone."),
        };
    }
    match edit::create(&db, parent_key, id, model_id, &submitted.changes) {
        Ok(key) => {
            site.mark_dirty();
            see_other(&edit_url(&key))
        }
        Err(problems) => {
            match view::new(
                &db,
                parent_key,
                Some(model_id),
                id,
                &submitted.changes,
                &problems,
            ) {
                Some(context) => page(REFUSED, "new.html", &context),
                None => not_found("That record is gone."),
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
    match view::moving(&db, &query.key, None, None, &[]) {
        Some(context) => page(StatusCode::OK, "move.html", &context),
        None => not_found(&format!("There is no record {:?}.", query.key)),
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
        Err(problems) => match view::moving(&db, &query.key, Some(parent), Some(id), &problems) {
            Some(context) => page(REFUSED, "move.html", &context),
            None => not_found(&format!("There is no record {:?}.", query.key)),
        },
    }
}

// Deleting.

async fn delete_page(State(site): State<Arc<Site>>, Query(query): Query<KeyQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    match view::deleting(&db, &query.key, &[]) {
        Some(context) => page(StatusCode::OK, "delete.html", &context),
        None => not_found(&format!("There is no record {:?}.", query.key)),
    }
}

async fn delete_post(State(site): State<Arc<Site>>, Query(query): Query<KeyQuery>) -> Response {
    let db = match load(&site) {
        Ok(db) => db,
        Err(response) => return *response,
    };
    let Some(record) = db.by_key(&query.key) else {
        return not_found(&format!("There is no record {:?}.", query.key));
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
        Err(problems) => match view::deleting(&db, &query.key, &problems) {
            Some(context) => page(REFUSED, "delete.html", &context),
            None => not_found(&format!("There is no record {:?}.", query.key)),
        },
    }
}

// Themes.

#[derive(Debug, serde::Deserialize)]
struct ThemesQuery {
    saved: Option<String>,
}

/// The project, loaded afresh, or a page showing why it does not load.
fn open(site: &Site) -> Result<Project, Box<Response>> {
    Project::open(site.root()).map_err(|error| {
        Box::new(page(
            StatusCode::INTERNAL_SERVER_ERROR,
            "broken.html",
            &minijinja::context! { report => plain_report(&error) },
        ))
    })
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

// Attachments.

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
        return not_found(&format!("There is no record {:?}.", query.key));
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
        return see_other(&format!("{}#attachments", edit_url(&query.key)));
    }
    let draft = edit::draft(&db, &query.key).unwrap_or_default();
    let context = view::edit(&site, &db, &query.key, &draft, &problems, false);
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
            see_other(&format!("{}#attachments", edit_url(&query.key)))
        }
        Err(problems) => {
            if db.by_key(&query.key).is_none() {
                return not_found(&format!("There is no record {:?}.", query.key));
            }
            let draft = edit::draft(&db, &query.key).unwrap_or_default();
            let context = view::edit(&site, &db, &query.key, &draft, &problems, false);
            page(REFUSED, "edit.html", &context)
        }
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

// Embedded files.

async fn asset(axum::extract::Path(file): axum::extract::Path<String>) -> Response {
    let (content_type, body): (&str, &'static [u8]) = match file.as_str() {
        "htmx.min.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("static/htmx.min.js"),
        ),
        "admin.css" => (
            "text/css; charset=utf-8",
            include_bytes!("static/admin.css"),
        ),
        "admin.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("static/admin.js"),
        ),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let mut response = Response::new(Body::from(body));
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response
}
