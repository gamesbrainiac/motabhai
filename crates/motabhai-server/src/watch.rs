//! Watching the project and rebuilding after changes.

use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use motabhai_core::{Error, Result};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::site::Site;

/// How long events must stop for before a rebuild starts. Editors and
/// `git checkout` write several files in a burst.
const QUIET: Duration = Duration::from_millis(50);

/// Starts watching the project root. Watching stops when the returned
/// watcher is dropped.
pub(crate) fn start(site: &Arc<Site>) -> Result<RecommendedWatcher> {
    let (sender, events) = mpsc::channel();
    let to_error = |e: notify::Error| Error::io(site.root(), std::io::Error::other(e));
    let mut watcher = notify::recommended_watcher(move |event| {
        let _ = sender.send(event);
    })
    .map_err(to_error)?;
    watcher
        .watch(site.root(), RecursiveMode::Recursive)
        .map_err(to_error)?;
    let site = site.clone();
    std::thread::spawn(move || debounce(&site, &events));
    Ok(watcher)
}

fn debounce(site: &Site, events: &mpsc::Receiver<notify::Result<Event>>) {
    while let Ok(event) = events.recv() {
        if !relevant(site, &event) {
            continue;
        }
        site.mark_dirty();
        loop {
            match events.recv_timeout(QUIET) {
                Ok(event) => {
                    if relevant(site, &event) {
                        site.mark_dirty();
                    }
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        site.rebuild();
    }
}

/// Whether an event can change the build. Reads are not changes (the build
/// itself reads every input), and the output directory and build state are
/// the build's own writes. An error or an event without paths, such as a
/// request to rescan, may hide any change.
fn relevant(site: &Site, event: &notify::Result<Event>) -> bool {
    match event {
        Err(_) => true,
        Ok(event) if matches!(event.kind, EventKind::Access(_)) => false,
        Ok(event) if event.paths.is_empty() => true,
        Ok(event) => event.paths.iter().any(|path| site.is_input(path)),
    }
}
