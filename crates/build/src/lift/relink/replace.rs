//! Replacing a build's files all together or not at all.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use crate::constants::relink as words;
use crate::lift::model::LiftError;

/// A new file, and the place it goes to.
pub type Move = (PathBuf, PathBuf);

/// Holds the files that exist so that no program can open or start them; they can still be
/// renamed and removed. Windows lets a running program's file be renamed, so a rename alone would
/// not notice a running game: this does, and names the file.
pub fn hold(files: &[PathBuf]) -> Result<Vec<File>, LiftError> {
    let mut held = Vec::new();
    for path in files.iter().filter(|path| path.exists()) {
        let mut options = OpenOptions::new();
        options.read(true).write(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_SHARE_DELETE: u32 = 4;
            options.share_mode(FILE_SHARE_DELETE);
        }
        held.push(options.open(path).map_err(|error| refused(path, &error))?);
    }
    Ok(held)
}

fn refused(path: &Path, error: &std::io::Error) -> LiftError {
    const SHARING_VIOLATION: i32 = 32;
    const USER_MAPPED_FILE: i32 = 1224;
    match error.raw_os_error() {
        Some(SHARING_VIOLATION | USER_MAPPED_FILE) => {
            LiftError(format!("{} {}", path.display(), words::IN_USE))
        }
        _ => LiftError(format!("{}: {error}", path.display())),
    }
}

/// Moves each new file to its place, in order. When one cannot be moved, every earlier one is
/// undone and the build is as it was.
pub fn swap(moves: &[Move]) -> Result<(), LiftError> {
    let mut done: Vec<&Move> = Vec::new();
    for one in moves {
        let (new, place) = one;
        if let Err(error) = put(new, place) {
            let mut message = format!("{}: {error}", place.display());
            for (_, place) in done.into_iter().rev() {
                if let Err(error) = restore(place) {
                    let backup = backup(place);
                    message.push_str(&format!(
                        "; {} was not put back ({error}): its old file is {}",
                        place.display(),
                        backup.display()
                    ));
                }
            }
            return Err(LiftError(message));
        }
        done.push(one);
    }
    for (_, place) in moves {
        let _ = std::fs::remove_file(backup(place));
    }
    Ok(())
}

/// Puts `new` in `place`, whose file becomes its backup; on failure `place` is as it was.
fn put(new: &Path, place: &Path) -> std::io::Result<()> {
    let backup = backup(place);
    let existed = place.exists();
    if existed {
        std::fs::rename(place, &backup)?;
    }
    std::fs::rename(new, place).map_err(|error| match existed {
        true => match std::fs::rename(&backup, place) {
            Ok(()) => error,
            Err(second) => std::io::Error::other(format!(
                "{error}; its old file is {} ({second})",
                backup.display()
            )),
        },
        false => error,
    })
}

fn restore(place: &Path) -> std::io::Result<()> {
    let backup = backup(place);
    match backup.exists() {
        true => std::fs::rename(backup, place),
        false => std::fs::remove_file(place),
    }
}

fn backup(place: &Path) -> PathBuf {
    let mut name = place.as_os_str().to_owned();
    name.push(format!(".psxrs-old-{}", std::process::id()));
    PathBuf::from(name)
}

#[cfg(test)]
#[path = "../tests/relink_replace.rs"]
mod tests;
