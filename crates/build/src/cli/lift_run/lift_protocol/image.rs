//! Starting the lifted guest: `lift-image.exe` in the package folder, its standard input and
//! output the protocol's pipes.

use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use crate::constants::play;

/// Spawns the image. It reads the same switch as the run: it stops at the startup boundary
/// unless `continuing` tells it to go on into the game.
pub(super) fn spawn(
    root: &Path,
    continuing: bool,
) -> Result<(Child, ChildStdin, ChildStdout), String> {
    let mut image = Command::new(root.join("lift-image.exe"));
    match continuing {
        true => image.env(play::CONTINUE_ENV, "1"),
        false => image.env_remove(play::CONTINUE_ENV),
    };
    let mut child = image
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "lift stdin missing".to_owned())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "lift stdout missing".to_owned())?;
    Ok((child, stdin, stdout))
}
