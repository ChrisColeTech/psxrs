//! macOS: processes by `proc_pidpath`, SIGTERM with `kill`, a detached start in its own process
//! group.

use crate::model::game::Game;
use crate::model::path_text as paths;
use std::collections::BTreeMap;
use std::process::Command;

/// The executable `pid` runs, as an absolute path; empty when the pid is gone or not readable.
pub fn process_path(pid: u32) -> String {
    // SAFETY: the kernel writes the path into a buffer of its own maximum size, held for the whole
    // call; a length of 0 or less means the pid is gone or hidden, so no bytes are read.
    unsafe {
        let mut buf = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        let len = libc::proc_pidpath(
            pid as libc::c_int,
            buf.as_mut_ptr().cast(),
            buf.len() as u32,
        );
        if len <= 0 {
            return String::new();
        }
        String::from_utf8_lossy(&buf[..len as usize]).into_owned()
    }
}

/// The absolute executable path of every process running now, empty ones dropped.
pub fn running_process_paths() -> Vec<String> {
    running_pids()
        .into_iter()
        .filter_map(|pid| {
            let path = process_path(pid);
            (!path.is_empty()).then_some(path)
        })
        .collect()
}

pub fn find_running_games(games: &[Game]) -> BTreeMap<String, u32> {
    let mut result = BTreeMap::new();
    for pid in running_pids() {
        let path = process_path(pid);
        if path.is_empty() {
            continue;
        }
        for g in games {
            if paths::same_path(&path, &g.executable()) && !result.contains_key(&g.id) {
                result.insert(g.id.clone(), pid);
            }
        }
    }
    result
}

/// Every process id on the machine now; empty when the kernel will not list them.
fn running_pids() -> Vec<u32> {
    // SAFETY: asks the kernel for the number of process ids, then copies them into a buffer sized
    // to hold that many; a count that grows before the second call is simply truncated.
    unsafe {
        let count = libc::proc_listallpids(std::ptr::null_mut(), 0);
        if count <= 0 {
            return Vec::new();
        }
        let mut ids = vec![0 as libc::pid_t; count as usize];
        let bytes = (ids.len() * std::mem::size_of::<libc::pid_t>()) as libc::c_int;
        let written = libc::proc_listallpids(ids.as_mut_ptr().cast(), bytes);
        ids.truncate((written.max(0) as usize).min(ids.len()));
        ids.into_iter().map(|id| id as u32).collect()
    }
}

pub fn request_close(pid: u32, executable: &str) -> bool {
    if pid == 0 {
        return false;
    }
    let path = process_path(pid);
    if path.is_empty() || !paths::same_path(&path, executable) {
        return false;
    }
    // SAFETY: sends SIGTERM to the process whose executable path was just re-checked to match.
    unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) == 0 }
}

pub fn detach(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0);
}
