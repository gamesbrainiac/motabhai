//! rsync: the output copied to a directory, on this machine or a server.

use std::path::Path;
use std::process::{Command, Stdio};

use motabhai_core::{Error, Project, Result};

/// Runs `rsync -rltz [--delete] <args> <output>/ <destination>` in the
/// project root, so a relative local destination is relative to it.
pub(crate) fn deploy(
    project: &Project,
    target: &str,
    destination: &str,
    delete: bool,
    args: &[String],
    output_dir: &Path,
) -> Result<crate::Deployed> {
    // The trailing separator copies the directory's contents, not the
    // directory itself.
    let mut source = output_dir.as_os_str().to_owned();
    source.push("/");
    let mut command = Command::new("rsync");
    command.arg("-rltz");
    if delete {
        command.arg("--delete");
    }
    let output = command
        .args(args)
        .arg(source)
        .arg(destination)
        .current_dir(project.root())
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::MissingTool {
                    tool: "rsync".to_owned(),
                    target: target.to_owned(),
                }
            } else {
                Error::DeployFailed {
                    target: target.to_owned(),
                    reason: format!("rsync did not start: {e}"),
                }
            }
        })?;
    if output.status.success() {
        return Ok(crate::Deployed::Synced);
    }
    Err(Error::DeployFailed {
        target: target.to_owned(),
        reason: format!(
            "rsync failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ),
    })
}
