//! What git says about the site, for the dashboard's changes panel.
//!
//! Git is optional: where it is not installed, or the site is not in a
//! repository, [`changes`] is `None` and the panel is left out. Only
//! commands that read are run, with optional locks off, so not even the
//! index's cached file times are written.

use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};

use motabhai_core::Database;
use serde::Serialize;

/// The repository's state, as far as the site is concerned.
#[derive(Debug, Serialize)]
pub(crate) struct Changes {
    /// The branch checked out, or `detached at <commit>`.
    branch: String,
    /// The last commit, if there is one.
    commit: Option<Commit>,
    /// The site's files with uncommitted changes.
    files: Vec<Changed>,
}

#[derive(Debug, Serialize)]
struct Commit {
    hash: String,
    subject: String,
    /// When it was made, as git says it: `3 hours ago`.
    when: String,
}

#[derive(Debug, Serialize)]
struct Changed {
    /// The path from the project root.
    path: String,
    /// `modified`, `new`, `deleted` or `renamed`.
    change: &'static str,
    /// The admin page that edits the file, if there is one.
    url: Option<String>,
}

/// The directories, besides `motabhai.toml`, whose changes are listed.
const LISTED: &[&str] = &["content/", "models/", "templates/", "databags/"];

/// Runs a git command that only reads, in `root`. `None` when git is not
/// installed or the command fails.
fn git(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .args(args)
        .current_dir(root)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The repository's state, or `None` where git is not installed or the
/// project root is not in a repository. `db` is the loaded site, whose
/// records' files link to their forms.
pub(crate) fn changes(root: &Path, db: Option<&Database>) -> Option<Changes> {
    // Where the project is inside the repository: `site/`, or empty at the top.
    let prefix = git(root, &["rev-parse", "--show-prefix"])?
        .trim()
        .to_owned();
    let branch = git(root, &["symbolic-ref", "--short", "-q", "HEAD"])
        .map(|b| b.trim().to_owned())
        .filter(|b| !b.is_empty())
        .or_else(|| {
            git(root, &["rev-parse", "--short", "HEAD"])
                .map(|hash| format!("detached at {}", hash.trim()))
        })
        .unwrap_or_default();
    let commit = git(root, &["log", "-1", "--format=%h%x00%s%x00%cr"]).and_then(|line| {
        let mut parts = line.trim_end().splitn(3, '\0');
        Some(Commit {
            hash: parts.next()?.to_owned(),
            subject: parts.next()?.to_owned(),
            when: parts.next()?.to_owned(),
        })
    });
    let status = git(
        root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--",
            ".",
        ],
    )?;
    let forms = db.map_or_else(HashMap::new, |db| forms(root, db));
    let mut files = Vec::new();
    let mut entries = status.split('\0').filter(|e| !e.is_empty());
    while let Some(entry) = entries.next() {
        let (Some(code), Some(path)) = (entry.get(..2), entry.get(3..)) else {
            continue;
        };
        // A rename or copy is followed by the path it came from.
        if code.contains(['R', 'C']) {
            entries.next();
        }
        let Some(path) = path.strip_prefix(&prefix) else {
            continue;
        };
        if path != motabhai_core::CONFIG_FILE && !LISTED.iter().any(|dir| path.starts_with(dir)) {
            continue;
        }
        let change = if code == "??" {
            "new"
        } else if code.contains('D') {
            "deleted"
        } else if code.contains('R') {
            "renamed"
        } else if code.contains('A') {
            "new"
        } else {
            "modified"
        };
        let url = forms
            .get(path)
            .cloned()
            .or_else(|| databag_form(root, path));
        files.push(Changed {
            path: path.to_owned(),
            change,
            url,
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Some(Changes {
        branch,
        commit,
        files,
    })
}

/// The form of each record's file and attachment, by its path from `root`
/// with `/` separators.
fn forms(root: &Path, db: &Database) -> HashMap<String, String> {
    let relative = |path: &Path| {
        path.strip_prefix(root).ok().map(|p| {
            p.components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        })
    };
    let primary = &db.config().primary().code;
    let mut forms = HashMap::new();
    for record in db.records() {
        let url = super::edit_url(record.key());
        // A language without its own file shows the primary record's.
        let source = match record.alt_source() {
            Some(source) => source,
            None if record.alt() == primary => record.source(),
            None => continue,
        };
        if let Some(path) = relative(source.path()) {
            forms.insert(path, url.clone());
        }
        if record.alt() == primary {
            for attachment in record.attachments() {
                if let Some(path) = relative(&attachment.file) {
                    forms.insert(path, url.clone());
                }
            }
        }
    }
    forms
}

/// The editor of a databag's file that still exists.
fn databag_form(root: &Path, path: &str) -> Option<String> {
    let name = path.strip_prefix("databags/")?.strip_suffix(".toml")?;
    root.join(path).is_file().then(|| {
        format!(
            "{}databags/edit?name={}",
            super::ADMIN_PATH,
            super::query_value(name)
        )
    })
}
