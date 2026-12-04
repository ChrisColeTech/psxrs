//! Starting the lifted guest: `lift-image.exe` in the package folder, its standard input and
//! output the protocol's pipes.

use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use crate::constants::play;

/// Setup failures must reap the child too, before the protocol loop owns its shutdown.
pub(super) struct Image(Child);

impl std::ops::Deref for Image {
    type Target = Child;
    fn deref(&self) -> &Child {
        &self.0
    }
}

impl std::ops::DerefMut for Image {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.0
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Spawns the image. It reads the same switch as the run: it stops at the startup boundary
/// unless `continuing` tells it to go on into the game. `slots` names its import slots
/// (protocol 2); empty, it makes its calls over the pipe. `track` names its tracking block, or
/// is empty (`guest_track.rs`).
pub(super) fn spawn(
    root: &Path,
    continuing: bool,
    (slots, track): (&str, &str),
) -> Result<(Image, ChildStdin, ChildStdout), String> {
    let mut image = Command::new(root.join("lift-image.exe"));
    match slots.is_empty() {
        true => image.env_remove(crate::constants::slots::ENV),
        false => image.env(crate::constants::slots::ENV, slots),
    };
    match track.is_empty() {
        true => image.env_remove(crate::constants::track::ENV),
        false => image.env(crate::constants::track::ENV, track),
    };
    match continuing {
        true => image.env(play::CONTINUE_ENV, "1"),
        false => image.env_remove(play::CONTINUE_ENV),
    };
    let mut child = Image(
        image
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| error.to_string())?,
    );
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
