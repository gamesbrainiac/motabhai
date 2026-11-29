//! Deploying a built site: `motabhai deploy`.
//!
//! A [`DeployTarget`] from `motabhai.toml` names where the output goes:
//!
//! - **GitHub Pages** (`github-pages`): the output becomes a new commit on
//!   top of a branch, `gh-pages` by default, with a `.nojekyll` file (and a
//!   `CNAME` for a custom domain), pushed to a remote without forcing. The
//!   commit is made in the project's own git repository when there is one,
//!   so a remote name such as `origin` and its credentials work as they do
//!   for `git push`. See [`git`](crate) below.
//! - **rsync** (`rsync`): `rsync` copies the output to a local or remote
//!   directory, deleting what the output no longer has unless told not to.
//! - **S3** (`s3`): files are uploaded to a bucket when their MD5 differs
//!   from the object's `ETag`, and objects under the prefix that the output
//!   no longer has are deleted. Requests are signed with AWS Signature
//!   Version 4 using `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` and, if
//!   set, `AWS_SESSION_TOKEN`.
//!
//! [`deploy`] publishes an output directory that is already built; the CLI
//! builds first.

use std::fmt;
use std::path::Path;

use motabhai_core::{DeployKind, DeployTarget, Project, Result};

mod git;
mod rsync;
mod s3;

/// What a deploy did.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Deployed {
    /// A new commit was pushed to this branch.
    Pushed {
        /// The branch.
        branch: String,
    },
    /// The branch already held exactly this output, so nothing was pushed.
    UpToDate {
        /// The branch.
        branch: String,
    },
    /// `rsync` copied the output.
    Synced,
    /// Files were uploaded to a bucket.
    Uploaded {
        /// Files uploaded because they were new or changed.
        uploaded: usize,
        /// Objects deleted because the output no longer has them.
        deleted: usize,
        /// Files left alone because the bucket already had them.
        unchanged: usize,
    },
}

impl fmt::Display for Deployed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pushed { branch } => write!(f, "pushed a new commit to {branch}"),
            Self::UpToDate { branch } => write!(f, "{branch} is already up to date"),
            Self::Synced => f.write_str("synced with rsync"),
            Self::Uploaded {
                uploaded,
                deleted,
                unchanged,
            } => write!(
                f,
                "{uploaded} uploaded, {deleted} deleted, {unchanged} unchanged"
            ),
        }
    }
}

/// Publishes `output_dir`, which holds a finished build of `project`, to
/// `target`.
///
/// # Errors
///
/// [`Error::MissingTool`](motabhai_core::Error::MissingTool) when `git` or
/// `rsync` is not installed,
/// [`Error::DeployCredentials`](motabhai_core::Error::DeployCredentials)
/// when an S3 target has no credentials, and
/// [`Error::DeployFailed`](motabhai_core::Error::DeployFailed) when a
/// command or request fails.
pub fn deploy(project: &Project, target: &DeployTarget, output_dir: &Path) -> Result<Deployed> {
    match &target.kind {
        DeployKind::GitHubPages {
            remote,
            branch,
            cname,
        } => git::deploy(
            project,
            &git::Pages {
                target: &target.name,
                remote,
                branch,
                cname: cname.as_deref(),
            },
            output_dir,
        ),
        DeployKind::Rsync {
            target: destination,
            delete,
            args,
        } => rsync::deploy(
            project,
            &target.name,
            destination,
            *delete,
            args,
            output_dir,
        ),
        DeployKind::S3 {
            bucket,
            region,
            endpoint,
            prefix,
            delete,
        } => s3::deploy(
            &s3::Bucket {
                target: &target.name,
                bucket,
                region,
                endpoint: endpoint.as_deref(),
                prefix,
                delete: *delete,
            },
            output_dir,
        ),
        _ => unreachable!("every deploy type is handled"),
    }
}

/// Checks what a deploy to `target` needs from the environment, so a
/// deploy that cannot work fails before the site is built: for now, that an
/// S3 target has credentials.
///
/// # Errors
///
/// [`Error::DeployCredentials`](motabhai_core::Error::DeployCredentials)
/// when an S3 target has no credentials.
pub fn check(target: &DeployTarget) -> Result<()> {
    if let DeployKind::S3 { .. } = target.kind {
        s3::Credentials::from_env(&target.name)?;
    }
    Ok(())
}

/// Every file under `dir`, as `/`-separated paths relative to it, sorted.
pub(crate) fn files(dir: &Path) -> Result<Vec<String>> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<()> {
        let entries = std::fs::read_dir(dir).map_err(|e| motabhai_core::Error::io(dir, e))?;
        for entry in entries {
            let entry = entry.map_err(|e| motabhai_core::Error::io(dir, e))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = format!("{prefix}{name}");
            let kind = entry
                .file_type()
                .map_err(|e| motabhai_core::Error::io(entry.path(), e))?;
            if kind.is_dir() {
                walk(&entry.path(), &format!("{path}/"), out)?;
            } else {
                out.push(path);
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out)?;
    out.sort();
    Ok(out)
}
