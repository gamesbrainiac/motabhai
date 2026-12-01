//! The admin UI: forms generated from the models that write content files
//! back through `motabhai_core::edit`.
//!
//! Every page is rendered on the server from templates embedded in the
//! binary, and needs JavaScript: htmx (also embedded) updates the flow
//! block buttons and the ID suggestion in place, and the admin's own ES
//! modules (`static/admin.js` and `static/js/`) add the rest. Every change
//! to the site is still a plain form POST answered with a redirect or a
//! page showing the refusal, and scripts call the same endpoints.
//!
//! Each request loads the site afresh, so the admin always shows what is on
//! disk, including hand edits. After a write the site is marked dirty, so
//! the next page request (such as the preview) waits for the rebuild.
//!
//! The code is split by area. Each area module exposes its `routes()`,
//! which [`router`] merges behind the [`guard`](guard::guard):
//!
//! - `dashboard`: the dashboard, the build status stream, and deploying
//! - `tree`: the Pages screen, and the sidebar tree's branches and filter
//! - `pages`: editing, creating, moving and deleting records
//! - `media`: every attachment of the site, and their thumbnails
//! - `notebook`: the images of notebook outputs shown on the edit page
//! - `execute`: running a notebook's cells (`/admin/notebook/run` and the
//!   rest), through the private Jupyter Server of `crate::jupyter`
//! - `search`: the command palette's search of pages and actions
//! - `preview`: the page a record would have if its form were saved now
//! - `attachments`: uploading and deleting a record's files
//! - `databags`: listing, editing, creating and deleting databags
//! - `themes`: choosing the theme
//! - `assets`: the embedded scripts, styles and vendored files
//!
//! `changes` asks git what changed, `respond` builds responses shared by all of them, `form` reads submitted
//! forms, and `view` builds what the templates show.

mod assets;
mod attachments;
mod changes;
mod dashboard;
mod databags;
mod execute;
mod form;
mod guard;
mod media;
mod notebook;
pub(crate) use notebook::OutputCache;
mod pages;
mod preview;
mod respond;
mod search;
mod themes;
mod tree;
mod view;

use std::sync::Arc;

use axum::Router;
use axum::middleware;
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};

use crate::site::Site;

/// Where the admin UI is served.
pub const ADMIN_PATH: &str = "/admin/";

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

/// The query of the pages that act on one record.
#[derive(Debug, serde::Deserialize)]
struct KeyQuery {
    key: String,
    saved: Option<String>,
    /// `media` when the request came from the media library, which the
    /// answer then goes back to.
    back: Option<String>,
}

pub(crate) fn router(site: Arc<Site>) -> Router<Arc<Site>> {
    Router::new()
        .merge(dashboard::routes())
        .merge(tree::routes())
        .merge(pages::routes())
        .merge(preview::routes())
        .merge(search::routes())
        .merge(media::routes())
        .merge(notebook::routes())
        .merge(execute::routes())
        .merge(attachments::routes())
        .merge(databags::routes())
        .merge(themes::routes())
        .merge(assets::routes())
        .layer(middleware::from_fn(guard::guard))
        .with_state(site)
}
