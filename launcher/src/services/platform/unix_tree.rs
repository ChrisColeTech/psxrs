//! Unix: a build in its own process group, so Cancel (and the launcher ending) ends everything it
//! started. [`prepare_tree`] gives the child a group of its own before it runs; [`Tree`] signals that
//! whole group.

use std::process::Command;

/// Before spawn: the child's own process group (its id is the group's id).
pub fn prepare_tree(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0);
}

/// A started run stopped with everything it started: a process group, sent SIGTERM and, after
/// `grace`, SIGKILL.
pub struct Tree {
    pgid: i32,
}

impl Tree {
    pub fn adopt(child: &std::process::Child) -> Tree {
        Tree {
            pgid: child.id() as i32,
        }
    }

    pub fn terminate(&self, grace: std::time::Duration) {
        let pgid = self.pgid;
        // SAFETY: `kill` takes a signal for a process group: an integer group id with no Rust
        // reference; a group that is already gone just makes the call fail.
        unsafe {
            libc::kill(-pgid, libc::SIGTERM);
        }
        std::thread::spawn(move || {
            std::thread::sleep(grace);
            // SAFETY: the same group id, owned by value here; SIGKILL either ends the remaining
            // group or reports a miss to a caller that ignores it.
            unsafe {
                libc::kill(-pgid, libc::SIGKILL);
            }
        });
    }
}
