//! The two socket-option layouts where BSD differs from what the guest layer normalized to
//! Winsock's (`options.rs`): `SO_LINGER` is two `u16`s there and two `int`s here, and
//! `SO_SNDTIMEO`/`SO_RCVTIMEO` are milliseconds there and a `timeval` here. Every other option is
//! passed straight through, level and name unchanged (both are BSD's).

use super::socket_wait_macos::{EIO, check};

/// Writes option `value` for socket `raw`'s `(level, name)`, converting the two layouts above.
pub(super) fn set(raw: libc::c_int, level: i32, name: i32, value: &[u8]) -> Result<(), u32> {
    // SAFETY: `linger` and `timeout` are plain data that outlive the call; `value` is kept
    // readable through `setsockopt`, and every pointer matches its option's layout.
    let result = unsafe {
        match (level, name) {
            // The guest wrote two `u16`s (Winsock `linger`); BSD wants two `int`s.
            (libc::SOL_SOCKET, libc::SO_LINGER) if value.len() >= 4 => {
                let linger = libc::linger {
                    l_onoff: i32::from(u16::from_le_bytes([value[0], value[1]])),
                    l_linger: i32::from(u16::from_le_bytes([value[2], value[3]])),
                };
                let (pointer, length) = (
                    std::ptr::from_ref(&linger).cast(),
                    size_of::<libc::linger>() as libc::socklen_t,
                );
                libc::setsockopt(raw, level, name, pointer, length)
            }
            // The guest wrote milliseconds (Winsock); BSD wants a `timeval`.
            (libc::SOL_SOCKET, libc::SO_SNDTIMEO | libc::SO_RCVTIMEO) if value.len() >= 4 => {
                let words = (value[0] as u32)
                    | (value[1] as u32) << 8
                    | (value[2] as u32) << 16
                    | (value[3] as u32) << 24;
                let timeout = libc::timeval {
                    tv_sec: (words / 1_000) as libc::time_t,
                    tv_usec: ((words % 1_000) * 1_000) as libc::suseconds_t,
                };
                let (pointer, length) = (
                    std::ptr::from_ref(&timeout).cast(),
                    size_of::<libc::timeval>() as libc::socklen_t,
                );
                libc::setsockopt(raw, level, name, pointer, length)
            }
            _ => libc::setsockopt(
                raw,
                level,
                name,
                value.as_ptr().cast(),
                value.len() as libc::socklen_t,
            ),
        }
    };
    check(result).map(drop)
}

/// Reads option `(level, name)` into `value`; the bytes written. `SO_LINGER` is returned in the
/// two-`u16` form the Windows arm wrote, so the guest layer reads it identically.
pub(super) fn option(
    raw: libc::c_int,
    level: i32,
    name: i32,
    value: &mut [u8],
) -> Result<usize, u32> {
    if (level, name) == (libc::SOL_SOCKET, libc::SO_LINGER) {
        // SAFETY: `linger` is plain data; all zero is a valid initial value.
        let mut linger: libc::linger = unsafe { std::mem::zeroed() };
        let mut length = size_of::<libc::linger>() as libc::socklen_t;
        // SAFETY: `linger` holds the option and `length` its size for the call.
        check(unsafe {
            libc::getsockopt(
                raw,
                level,
                name,
                std::ptr::from_mut(&mut linger).cast(),
                &mut length,
            )
        })?;
        let Some(four) = value.get_mut(..4) else {
            return Err(EIO);
        };
        four[..2].copy_from_slice(&(linger.l_onoff as u16).to_le_bytes());
        four[2..].copy_from_slice(&(linger.l_linger as u16).to_le_bytes());
        return Ok(4);
    }
    let mut length = value.len() as libc::socklen_t;
    // SAFETY: `value` is writable for `length` bytes, which the call overwrites.
    check(unsafe { libc::getsockopt(raw, level, name, value.as_mut_ptr().cast(), &mut length) })?;
    Ok(length as usize)
}
