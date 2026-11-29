//! `[hooks]`: shell commands run before and after a build.
//!
//! [`build`](crate::build) itself never runs hooks; `motabhai build` and
//! `motabhai deploy` call [`run`] around it, and `motabhai serve` does not,
//! so a hook that writes into the project cannot start a loop of rebuilds.

use std::path::Path;
use std::process::{Command, Stdio};

use motabhai_core::{Error, Project, Result};

/// The environment variable holding the project root, for hooks.
pub const ROOT_VAR: &str = "MOTABHAI_ROOT";

/// The environment variable holding the output directory, for hooks.
pub const OUTPUT_VAR: &str = "MOTABHAI_OUTPUT";

/// Runs one hook `command` through the shell (`sh -c`, or `cmd /C` on
/// Windows) in the project root, with [`ROOT_VAR`] and [`OUTPUT_VAR`] set.
/// Its output goes to this process's standard output and error.
///
/// # Errors
///
/// [`Error::HookFailed`] if the shell cannot start or the command exits
/// with a status other than 0.
pub fn run(project: &Project, command: &str, output_dir: &Path) -> Result<()> {
    let mut shell = if cfg!(windows) {
        let mut shell = Command::new("cmd");
        shell.arg("/C");
        shell
    } else {
        let mut shell = Command::new("sh");
        shell.arg("-c");
        shell
    };
    let status = shell
        .arg(command)
        .current_dir(project.root())
        .env(ROOT_VAR, project.root())
        .env(OUTPUT_VAR, output_dir)
        .stdin(Stdio::null())
        .status();
    let failed = |status: String| Error::HookFailed {
        command: command.to_owned(),
        status,
    };
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(failed(match status.code() {
            Some(code) => format!("exit status {code}"),
            None => "ended by a signal".to_owned(),
        })),
        Err(e) => Err(failed(format!("the shell did not start: {e}"))),
    }
}
