//! Winsock's start and errors, and `select` over host sockets. Winsock's `WSAE*` codes are
//! 10000 plus the BSD number they were taken from (`winerror.h`), so that is the errno; a code
//! outside that range is `EIO`. Its `FD_SET` is a count and an array of up to 64 sockets, not a
//! bitmap, and `select`'s first argument is ignored (`winsock2.h`).

use std::sync::OnceLock;
use std::time::Duration;

use windows_sys::Win32::Networking::WinSock as ws;

use super::sockets::HostSocket;

const EINVAL: u32 = 22;
const SET_SIZE: usize = 64;
pub(super) const EIO: u32 = 5;
const WSA_BASE: i32 = 10_000;
const WSA_END: i32 = 10_100;
/// `MAKEWORD(2, 2)`: Winsock 2.2.
const VERSION: u16 = 0x0202;

fn errno_of(code: i32) -> u32 {
    if (WSA_BASE..WSA_END).contains(&code) {
        (code - WSA_BASE) as u32
    } else {
        EIO
    }
}

/// The errno of the last failed Winsock call on this thread.
pub(super) fn last_errno() -> u32 {
    // SAFETY: no arguments; reads this thread's last Winsock error.
    errno_of(unsafe { ws::WSAGetLastError() })
}

pub(super) fn check(result: i32) -> Result<i32, u32> {
    if result == ws::SOCKET_ERROR {
        Err(last_errno())
    } else {
        Ok(result)
    }
}

/// Winsock starts once per process; a failed start makes every socket call fail with its code.
pub(super) fn started() -> Result<(), u32> {
    static START: OnceLock<i32> = OnceLock::new();
    let code = *START.get_or_init(|| {
        // SAFETY: WSADATA is plain data; all zero is valid and the call fills it.
        let mut data: ws::WSADATA = unsafe { std::mem::zeroed() };
        // SAFETY: `data` is writable for the call.
        unsafe { ws::WSAStartup(VERSION, &mut data) }
    });
    if code == 0 {
        Ok(())
    } else {
        Err(errno_of(code))
    }
}

fn set_of(sockets: &[&HostSocket]) -> Result<ws::FD_SET, u32> {
    if sockets.len() > SET_SIZE {
        return Err(EINVAL);
    }
    let mut set = ws::FD_SET {
        fd_count: sockets.len() as u32,
        fd_array: [0; SET_SIZE],
    };
    for (slot, socket) in set.fd_array.iter_mut().zip(sockets) {
        *slot = socket.raw();
    }
    Ok(set)
}

fn marks(set: &ws::FD_SET, sockets: &[&HostSocket]) -> Vec<bool> {
    let count = (set.fd_count as usize).min(SET_SIZE);
    let left = &set.fd_array[..count];
    sockets
        .iter()
        .map(|socket| left.contains(&socket.raw()))
        .collect()
}

/// Which of the sockets in each list can be read, written or have an exception, waiting at
/// most `timeout` (`None`: until one does); each list holds at most 64 sockets (`FD_SETSIZE`).
/// An empty wait (no socket in any list) is the caller's to refuse.
pub(crate) fn ready(
    sets: [&[&HostSocket]; 3],
    timeout: Option<Duration>,
) -> Result<[Vec<bool>; 3], u32> {
    let mut read = set_of(sets[0])?;
    let mut write = set_of(sets[1])?;
    let mut except = set_of(sets[2])?;
    let limit = timeout.map(|timeout| ws::TIMEVAL {
        tv_sec: timeout.as_secs().min(i32::MAX as u64) as i32,
        tv_usec: timeout.subsec_micros() as i32,
    });
    let limit_pointer = limit
        .as_ref()
        .map_or(std::ptr::null(), |limit| limit as *const ws::TIMEVAL);
    // SAFETY: the three sets and the limit are valid for the call; Winsock rewrites each set
    // to the sockets that are ready.
    check(unsafe { ws::select(0, &mut read, &mut write, &mut except, limit_pointer) })?;
    Ok([
        marks(&read, sets[0]),
        marks(&write, sets[1]),
        marks(&except, sets[2]),
    ])
}
