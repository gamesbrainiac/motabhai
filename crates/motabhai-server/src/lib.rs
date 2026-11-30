//! The dev server: serves the output directory, keeps it up to date while
//! files change, and reloads the browser.
//!
//! - **Builds** are the incremental builds of `motabhai-build`, into the
//!   same output directory and build state as `motabhai build`.
//! - **Watching**: changes under the input directories or to
//!   `motabhai.toml` mark the site dirty. Once events have been quiet for a
//!   moment, the watcher rebuilds.
//! - **On demand**: a request that arrives while the site is dirty, or
//!   while a build runs, waits for that build, so a page is never served
//!   from before a change the server has seen.
//! - **Live reload**: every HTML response gets a small script that listens
//!   for server-sent events on [`EVENTS_PATH`] and reloads the page when a
//!   build changes something.
//! - **The admin UI** is served under [`ADMIN_PATH`], and every page gets
//!   an edit button leading to its form. It writes files, so it is served
//!   only on a loopback address such as the default `127.0.0.1`.
//! - **Build status**: the admin shows how the last build went and streams
//!   changes to it, so nothing needs the terminal.
//! - **Deploys** started from the admin run `motabhai deploy` while builds
//!   wait (see the `deploy` module).
//! - **Errors** are printed to the terminal and shown over every page as an
//!   overlay until a build succeeds. The previous output stays served
//!   underneath.

mod admin;
mod deploy;
mod http;
mod site;
mod watch;

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;

use motabhai_core::{Error, Project, Result};

use crate::site::Site;

pub use admin::ADMIN_PATH;

/// Where the live reload script listens for events.
pub const EVENTS_PATH: &str = "/__motabhai/events";

/// How to serve a project.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Options {
    /// The address to listen on.
    pub host: IpAddr,
    /// The port to listen on; 0 picks a free one.
    pub port: u16,
    /// The directory to build into and serve.
    pub output_dir: PathBuf,
}

impl Options {
    /// Options for serving into `output_dir` on `host:port`.
    #[must_use]
    pub fn new(host: IpAddr, port: u16, output_dir: PathBuf) -> Self {
        Self {
            host,
            port,
            output_dir,
        }
    }
}

/// Serves `project` until the process is stopped. Prints the URL to
/// standard output once the server is listening.
pub fn serve(project: &Project, options: &Options) -> Result<()> {
    motabhai_build::check_output_dir(project, &options.output_dir)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| Error::io(project.root(), e))?;
    runtime.block_on(run(project, options))
}

async fn run(project: &Project, options: &Options) -> Result<()> {
    let admin = options.host.is_loopback();
    let site = Arc::new(Site::new(project, options.output_dir.clone(), admin));
    // Watching starts before the first build, so no change is missed.
    let _watcher = watch::start(&site)?;
    let address = SocketAddr::new(options.host, options.port);
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|e| Error::io(format!("{address}"), e))?;
    let address = listener
        .local_addr()
        .map_err(|e| Error::io(format!("{address}"), e))?;
    println!("serving at http://{address}{}", site.base_path());
    if admin {
        println!("admin at http://{address}{ADMIN_PATH}");
    } else {
        println!("the admin UI is off: it is served only on a loopback address such as 127.0.0.1");
    }

    let first = site.clone();
    tokio::task::spawn_blocking(move || first.rebuild());

    axum::serve(listener, http::router(site))
        .await
        .map_err(|e| Error::io(format!("{address}"), e))
}
