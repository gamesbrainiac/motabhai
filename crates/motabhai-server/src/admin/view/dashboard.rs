//! The dashboard, the build status the shell shows, and the deploy page.

use std::fmt::Write as _;
use std::time::SystemTime;

use minijinja::value::Serde;
use minijinja::{Value as Context, context};
use motabhai_core::{Database, DeployKind, DeployTarget, Record, record_key};
use serde::Serialize;

use super::shell::{Section, shell};
use super::{edit_url, label, query_value};
use crate::admin::changes::Changes;
use crate::deploy::{Progress, Run};
use crate::site::{Outcome, Site, Status};

/// How many recently changed pages the dashboard lists.
const RECENT: usize = 8;

/// How many hidden pages the dashboard lists.
const HIDDEN: usize = 50;

/// A moment as RFC 3339 in UTC, which scripts show in local time.
fn timestamp(at: SystemTime) -> Option<String> {
    motabhai_core::jiff::Timestamp::try_from(at).ok().map(|t| {
        t.round(motabhai_core::jiff::Unit::Second)
            .unwrap_or(t)
            .to_string()
    })
}

/// The build status as the top bar, the dashboard and the status stream
/// show it.
#[derive(Debug, Serialize)]
pub(crate) struct BuildStatus {
    /// `pending`, `building`, `built` or `failed`.
    state: &'static str,
    /// A word or two for the top bar.
    label: &'static str,
    /// A sentence: how long the last build took and what it did.
    summary: String,
    /// When the last build ended.
    finished: Option<String>,
    /// The last build's error report, if it failed.
    report: Option<String>,
}

pub(crate) fn build_status(status: &Status) -> BuildStatus {
    let state = if status.building {
        "building"
    } else {
        match status.outcome {
            Outcome::Pending => "pending",
            Outcome::Built { .. } => "built",
            Outcome::Failed(_) => "failed",
        }
    };
    let label = match state {
        "building" => "Building…",
        "pending" => "Not built yet",
        "built" => "Built",
        _ => "Build failed",
    };
    let millis = status.millis;
    let summary = match &status.outcome {
        Outcome::Pending => "The first build has not finished yet.".to_owned(),
        Outcome::Built {
            rebuilt,
            unchanged,
            removed,
        } => {
            let mut text =
                format!("Built in {millis} ms: {rebuilt} rebuilt, {unchanged} unchanged");
            if *removed > 0 {
                let _ = write!(text, ", {removed} removed");
            }
            text.push('.');
            text
        }
        Outcome::Failed(_) => format!(
            "Build failed after {millis} ms. The site still serves the last build that worked."
        ),
    };
    BuildStatus {
        state,
        label,
        summary,
        finished: status.finished.and_then(timestamp),
        report: match &status.outcome {
            Outcome::Failed(report) => Some(report.clone()),
            _ => None,
        },
    }
}

/// `url` without a user name or password in it.
fn without_credentials(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let end = rest.find('/').unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    format!("{scheme}://{host}{path}")
}

/// Where a target publishes to, as the admin shows it: never a password
/// or token, even one written into a URL.
pub(crate) fn destination(target: &DeployTarget) -> String {
    match &target.kind {
        DeployKind::GitHubPages { remote, branch, .. } => {
            format!("{}, branch {branch}", without_credentials(remote))
        }
        DeployKind::Rsync { target, .. } => without_credentials(target),
        DeployKind::S3 {
            bucket,
            prefix,
            endpoint,
            ..
        } => match endpoint {
            Some(endpoint) => format!(
                "s3://{bucket}/{prefix} at {}",
                without_credentials(endpoint)
            ),
            None => format!("s3://{bucket}/{prefix}"),
        },
        _ => String::new(),
    }
}

fn kind(target: &DeployTarget) -> &'static str {
    match target.kind {
        DeployKind::GitHubPages { .. } => "GitHub Pages",
        DeployKind::Rsync { .. } => "rsync",
        DeployKind::S3 { .. } => "S3",
        _ => "",
    }
}

#[derive(Debug, Serialize)]
struct Stat {
    key: String,
    label: String,
    count: usize,
}

#[derive(Debug, Serialize)]
struct PageLink {
    label: String,
    url: String,
    /// The language, for a translation.
    language: Option<String>,
    changed: Option<String>,
}

/// The file a record's own text is in, if it has one: a translation
/// without its own file has none.
fn own_file<'a>(db: &Database, record: &'a Record) -> Option<&'a std::path::Path> {
    match record.alt_source() {
        Some(source) => Some(source.path()),
        None if record.alt() == db.config().primary().code => Some(record.source().path()),
        None => None,
    }
}

pub(crate) fn dashboard(site: &Site, db: &Database, changes: Option<Changes>) -> Context {
    let config = db.config();
    let primary = &config.primary().code;
    let pages: Vec<&Record> = db.records().filter(|r| r.alt() == primary).collect();
    let mut stats = vec![
        Stat {
            key: "pages".to_owned(),
            label: "Pages".to_owned(),
            count: pages.len(),
        },
        Stat {
            key: "hidden".to_owned(),
            label: "Hidden".to_owned(),
            count: pages.iter().filter(|r| r.is_hidden()).count(),
        },
    ];
    if config.is_multilingual() {
        for alt in config.alternatives.iter().filter(|a| !a.primary) {
            let missing = pages
                .iter()
                .filter(|r| {
                    db.by_key(&record_key(r.path(), &alt.code, primary))
                        .is_none_or(|t| t.alt_source().is_none())
                })
                .count();
            stats.push(Stat {
                key: format!("missing-{}", alt.code),
                label: format!("Not translated into {}", alt.name),
                count: missing,
            });
        }
    }

    let mut by_time: Vec<(SystemTime, &Record)> = db
        .records()
        .filter_map(|r| {
            let modified = std::fs::metadata(own_file(db, r)?).ok()?.modified().ok()?;
            Some((modified, r))
        })
        .collect();
    by_time.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.key().cmp(b.1.key())));
    let recent: Vec<PageLink> = by_time
        .into_iter()
        .take(RECENT)
        .map(|(at, r)| PageLink {
            label: label(r),
            url: edit_url(r.key()),
            language: (r.alt() != primary).then(|| r.alt().to_owned()),
            changed: timestamp(at),
        })
        .collect();
    let hidden_pages: Vec<&&Record> = pages.iter().filter(|r| r.is_hidden()).collect();
    let hidden: Vec<PageLink> = hidden_pages
        .iter()
        .take(HIDDEN)
        .map(|r| PageLink {
            label: label(r),
            url: edit_url(r.key()),
            language: None,
            changed: None,
        })
        .collect();

    let targets: Vec<Context> = config
        .deploy
        .iter()
        .map(|t| {
            let destination = destination(t);
            context! {
                name => t.name.clone(),
                kind => kind(t),
                confirm => format!("Deploy the site to {} ({destination})?", t.name),
                destination => destination,
                action => format!("/admin/deploy?target={}", query_value(&t.name)),
            }
        })
        .collect();

    context! {
        shell => shell(site, Some(db), Section::Dashboard, None),
        stats => Context::from(Serde(stats)),
        recent => Context::from(Serde(recent)),
        hidden => Context::from(Serde(hidden)),
        hidden_more => hidden_pages.len().saturating_sub(HIDDEN),
        changes => Context::from(Serde(changes)),
        targets => targets,
        last_deploy => site.deploys().last().map(|run| context! {
            target => run.target.clone(),
            state => run.progress().state(),
        }),
    }
}

/// What the deploy page and its stream say about a deploy's state.
#[derive(Debug, Serialize)]
pub(crate) struct DeployProgress<'a> {
    state: &'static str,
    title: String,
    /// What it printed since the last event.
    output: &'a str,
}

pub(crate) fn deploy_progress<'a>(
    target: &str,
    progress: &Progress,
    output: &'a str,
) -> DeployProgress<'a> {
    let title = match progress.succeeded {
        None => format!("Deploying to {target}…"),
        Some(true) => format!("Deployed to {target}."),
        Some(false) => format!("The deploy to {target} failed."),
    };
    DeployProgress {
        state: progress.state(),
        title,
        output,
    }
}

/// The deploy page: the deploy running now or the last one, if any.
pub(crate) fn deploy(site: &Site, db: Option<&Database>, run: Option<&Run>) -> Context {
    let run = run.map(|run| {
        let progress = run.progress();
        let shown = deploy_progress(&run.target, &progress, &progress.output);
        context! {
            target => run.target.clone(),
            destination => run.destination.clone(),
            started => timestamp(run.started),
            state => shown.state,
            title => shown.title,
            output => progress.output.clone(),
            events => format!("/admin/deploy/events?from={}", progress.output.len()),
        }
    });
    context! {
        shell => shell(site, db, Section::Dashboard, None),
        run => run,
    }
}
