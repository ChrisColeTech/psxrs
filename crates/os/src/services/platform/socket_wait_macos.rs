//! BSD `poll` over host sockets, and the call-level helpers. macOS sockets already answer in the
//! BSD errno (there is no Winsock `WSAE*` offset, and no startup step), so a failure's errno
//! passes through unchanged.

use std::time::Duration;

use super::sockets::HostSocket;

/// `poll(2)`'s event bits (not exported by `libc` on Apple): `poll.h`.
const POLLIN: i16 = 0x0001;
const POLLOUT: i16 = 0x0004;
const POLLERR: i16 = 0x0008;
const POLLHUP: i16 = 0x0010;
const POLLNVAL: i16 = 0x0020;
/// A failure whose code does not map to a known errno.
pub(super) const EIO: u32 = 5;

/// The errno of the last failed call on this thread.
pub(super) fn last_errno() -> u32 {
    std::io::Error::last_os_error()
        .raw_os_error()
        .unwrap_or(EIO as i32) as u32
}

/// A glibc/Bsd-style call result: `-1` is a failure carrying `last_errno`.
pub(super) fn check(result: i32) -> Result<i32, u32> {
    if result == -1 {
        Err(last_errno())
    } else {
        Ok(result)
    }
}

/// A `send`/`recv`-style call result (`ssize_t`): `-1` is a failure carrying `last_errno`.
pub(super) fn check_size(result: libc::ssize_t) -> Result<libc::ssize_t, u32> {
    if result == -1 {
        Err(last_errno())
    } else {
        Ok(result)
    }
}

fn done(revents: i16, which: usize) -> bool {
    match which {
        0 => revents & (POLLIN | POLLERR | POLLHUP) != 0,
        1 => revents & (POLLOUT | POLLERR | POLLHUP) != 0,
        _ => revents & (POLLERR | POLLHUP | POLLNVAL) != 0,
    }
}

/// Which of the sockets in each list can be read, written or has an exception, waiting at most
/// `timeout` (`None`: until one does). An empty wait is the caller's to refuse.
pub(crate) fn ready(
    sets: [&[&HostSocket]; 3],
    timeout: Option<Duration>,
) -> Result<[Vec<bool>; 3], u32> {
    let mut fds = Vec::new();
    for (which, set) in sets.iter().enumerate() {
        for socket in *set {
            fds.push(libc::pollfd {
                fd: socket.raw(),
                events: match which {
                    0 => POLLIN,
                    1 => POLLOUT,
                    _ => 0,
                },
                revents: 0,
            });
        }
    }
    let millis = timeout.map_or(-1, |wait| wait.as_millis().min(i32::MAX as u128) as i32);
    let pointer = if fds.is_empty() {
        std::ptr::null_mut()
    } else {
        fds.as_mut_ptr()
    };
    // SAFETY: the fds are valid for the call; `poll` fills each `revents`.
    if unsafe { libc::poll(pointer, fds.len() as libc::nfds_t, millis) } == -1 {
        return Err(last_errno());
    }
    let mut at = 0;
    let mut result = [Vec::new(), Vec::new(), Vec::new()];
    for (which, set) in sets.iter().enumerate() {
        result[which] = fds[at..at + set.len()]
            .iter()
            .map(|fd| done(fd.revents, which))
            .collect();
        at += set.len();
    }
    Ok(result)
}
