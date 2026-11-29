//! GitHub Pages: the output as a commit on a branch, pushed to a remote.
//!
//! The commit is made with git's plumbing, so neither the project's working
//! tree nor its branches are touched. Inside a git repository the commit
//! is written to that repository, which lets `remote` be one of its remotes
//! and lets `git push` use whatever credentials it has (as `actions/checkout`
//! sets up in GitHub Actions). Elsewhere a throwaway bare repository is used,
//! and `remote` must be a URL or a path.
//!
//! 1. If the remote has the branch, it is fetched; the new commit goes on
//!    top of it, so the branch's history is kept and the push is a fast
//!    forward. A branch that moved in the meantime makes the push fail
//!    rather than being overwritten.
//! 2. A private index (in a temporary directory) gets every output file,
//!    ignoring `.gitignore` rules, plus `.nojekyll` and, with `cname`, a
//!    `CNAME` file.
//! 3. If that tree is the branch's tree already, nothing is pushed.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use motabhai_core::{Error, Project, Result};

/// A GitHub Pages target's settings.
pub(crate) struct Pages<'a> {
    pub target: &'a str,
    pub remote: &'a str,
    pub branch: &'a str,
    pub cname: Option<&'a str>,
}

/// The identity commits get when git has none configured, as on a CI
/// runner.
const DEFAULT_NAME: &str = "motabhai";
const DEFAULT_EMAIL: &str = "motabhai@localhost";

pub(crate) fn deploy(
    project: &Project,
    pages: &Pages<'_>,
    output_dir: &Path,
) -> Result<crate::Deployed> {
    let scratch = tempfile::tempdir().map_err(|e| Error::io(std::env::temp_dir(), e))?;
    let git = Git {
        target: pages.target,
        dir: project.root().to_path_buf(),
        repository: None,
        index: scratch.path().join("index"),
        identity: identity(project.root()),
    };
    let repository = git.query(&["rev-parse", "--absolute-git-dir"]).ok();
    let git_dir = if let Some(dir) = &repository {
        PathBuf::from(dir)
    } else {
        let bare = scratch.path().join("repository.git");
        git.run(&["init", "--quiet", "--bare", &path_arg(&bare)])?;
        bare
    };
    let git = Git {
        repository: Some(git_dir),
        ..git
    };
    let remote = resolve_remote(&git, project, pages.remote, repository.is_some())?;
    let branch_ref = format!("refs/heads/{}", pages.branch);

    let listed = git.run(&["ls-remote", "--heads", &remote, &branch_ref])?;
    let parent = if listed.trim().is_empty() {
        None
    } else {
        git.run(&["fetch", "--quiet", "--no-tags", &remote, &branch_ref])?;
        Some(git.run(&["rev-parse", "--verify", "FETCH_HEAD^{commit}"])?)
    };

    let tree = git.tree(output_dir, pages.cname)?;
    if let Some(parent) = &parent
        && git.run(&["rev-parse", &format!("{parent}^{{tree}}")])? == tree
    {
        return Ok(crate::Deployed::UpToDate {
            branch: pages.branch.to_owned(),
        });
    }

    let mut message = format!("Deploy {}", project.config().project.name);
    if repository.is_some()
        && let Ok(head) = git.query(&["rev-parse", "--short", "HEAD"])
    {
        let _ = write!(message, "\n\nBuilt from {head}.");
    }
    let mut args = vec!["commit-tree", tree.as_str(), "-m", message.as_str()];
    if let Some(parent) = &parent {
        args.extend(["-p", parent.as_str()]);
    }
    let commit = git.run(&args)?;
    git.run(&[
        "push",
        "--quiet",
        &remote,
        &format!("{commit}:{branch_ref}"),
    ])?;
    Ok(crate::Deployed::Pushed {
        branch: pages.branch.to_owned(),
    })
}

/// The remote to fetch from and push to: a remote of the project's
/// repository by name, a URL as it is, or a path made absolute against the
/// project root.
fn resolve_remote(
    git: &Git<'_>,
    project: &Project,
    remote: &str,
    in_repository: bool,
) -> Result<String> {
    if in_repository && git.query(&["remote", "get-url", remote]).is_ok() {
        return Ok(remote.to_owned());
    }
    if is_url(remote) {
        return Ok(remote.to_owned());
    }
    let path = project.root().join(remote);
    if path.exists() {
        return Ok(path_arg(&path));
    }
    let reason = if in_repository {
        format!(
            "`{remote}` is not a remote of the project's git repository, nor a repository URL or path"
        )
    } else {
        format!(
            "the project is not in a git repository, so `remote` must be a repository URL or path, not `{remote}`"
        )
    };
    Err(Error::DeployFailed {
        target: git.target.to_owned(),
        reason,
    })
}

/// Whether a remote is written as a URL: `scheme://…`, or scp-like
/// `host:path` with the colon before any slash (but not a Windows drive).
fn is_url(remote: &str) -> bool {
    if remote.contains("://") {
        return true;
    }
    match remote.find(':') {
        Some(colon) => {
            let before = &remote[..colon];
            !before.contains(['/', '\\']) && before.len() > 1
        }
        None => false,
    }
}

/// A path as a command-line argument.
fn path_arg(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Runs `git` in the project root, against one repository and a private
/// index.
struct Git<'a> {
    target: &'a str,
    dir: PathBuf,
    repository: Option<PathBuf>,
    index: PathBuf,
    /// Environment variables naming a committer, for a git with none
    /// configured.
    identity: Vec<(&'static str, &'static str)>,
}

/// The variables that give commits an author and committer when git has no
/// `user.name` or `user.email` configured and the environment sets none.
fn identity(dir: &Path) -> Vec<(&'static str, &'static str)> {
    let configured = |key: &str, vars: &[&str]| {
        vars.iter()
            .any(|v| std::env::var_os(v).is_some_and(|v| !v.is_empty()))
            || Command::new("git")
                .args(["config", "--get", key])
                .current_dir(dir)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
    };
    let mut vars = Vec::new();
    if !configured("user.name", &["GIT_AUTHOR_NAME", "GIT_COMMITTER_NAME"]) {
        vars.extend([
            ("GIT_AUTHOR_NAME", DEFAULT_NAME),
            ("GIT_COMMITTER_NAME", DEFAULT_NAME),
        ]);
    }
    if !configured(
        "user.email",
        &["GIT_AUTHOR_EMAIL", "GIT_COMMITTER_EMAIL", "EMAIL"],
    ) {
        vars.extend([
            ("GIT_AUTHOR_EMAIL", DEFAULT_EMAIL),
            ("GIT_COMMITTER_EMAIL", DEFAULT_EMAIL),
        ]);
    }
    vars
}

impl Git<'_> {
    fn command(&self) -> Command {
        let mut command = Command::new("git");
        // Output files are stored exactly as built, whatever the user's
        // line ending settings.
        command.args(["-c", "core.autocrlf=false", "-c", "core.safecrlf=false"]);
        if let Some(repository) = &self.repository {
            command.arg("--git-dir").arg(repository);
        }
        command
            .current_dir(&self.dir)
            .env("GIT_INDEX_FILE", &self.index)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null());
        command.envs(self.identity.iter().copied());
        command
    }

    /// Runs git and returns its trimmed standard output, failing the deploy
    /// if it does not succeed.
    fn run(&self, args: &[&str]) -> Result<String> {
        self.output(self.command().args(args), args, None)
    }

    /// Like [`Git::run`], with `input` on standard input.
    fn run_with_input(&self, args: &[&str], input: &[u8]) -> Result<String> {
        self.output(self.command().args(args), args, Some(input))
    }

    /// Runs git, with an error that callers treat as an answer rather than
    /// a failure.
    fn query(&self, args: &[&str]) -> Result<String> {
        let output = self
            .command()
            .args(args)
            .stderr(Stdio::null())
            .output()
            .map_err(|e| self.spawn_error(&e))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
        } else {
            Err(self.failed(format!("`git {}` failed", args.join(" "))))
        }
    }

    /// Runs `command`, which was given `args` after the options every
    /// command gets.
    fn output(&self, command: &mut Command, args: &[&str], input: Option<&[u8]>) -> Result<String> {
        command
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|e| self.spawn_error(&e))?;
        if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
            stdin
                .write_all(input)
                .map_err(|e| self.failed(format!("could not write to git: {e}")))?;
        }
        let output = child
            .wait_with_output()
            .map_err(|e| self.failed(format!("git did not finish: {e}")))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned());
        }
        Err(self.failed(format!(
            "`git {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }

    fn spawn_error(&self, error: &std::io::Error) -> Error {
        if error.kind() == std::io::ErrorKind::NotFound {
            Error::MissingTool {
                tool: "git".to_owned(),
                target: self.target.to_owned(),
            }
        } else {
            self.failed(format!("git did not start: {error}"))
        }
    }

    fn failed(&self, reason: String) -> Error {
        Error::DeployFailed {
            target: self.target.to_owned(),
            reason,
        }
    }

    /// Writes the tree of the output plus `.nojekyll` (and `CNAME`) to the
    /// repository and returns its ID.
    fn tree(&self, output_dir: &Path, cname: Option<&str>) -> Result<String> {
        let args = ["add", "--all", "--force", "."];
        let mut add = self.command();
        add.arg("--work-tree")
            .arg(output_dir)
            .current_dir(output_dir)
            .args(args);
        self.output(&mut add, &args, None)?;
        let mut extra = vec![(".nojekyll", String::new())];
        if let Some(cname) = cname {
            extra.push(("CNAME", format!("{cname}\n")));
        }
        for (name, text) in extra {
            let blob = self.run_with_input(&["hash-object", "-w", "--stdin"], text.as_bytes())?;
            self.run(&[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("100644,{blob},{name}"),
            ])?;
        }
        self.run(&["write-tree"])
    }
}
