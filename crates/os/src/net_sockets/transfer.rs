//! Data: send and receive (with an address for datagrams). FreeBSD's flags become Winsock's:
//! `MSG_OOB`, `MSG_PEEK` and `MSG_DONTROUTE` have the same bits, `MSG_WAITALL` is 0x40 on the
//! console and 8 on Winsock, `MSG_DONTWAIT` (0x80) is a readiness check with no wait first
//! (Winsock has no per-call flag), and `MSG_NOSIGNAL` (0x20000, which libSceNet always adds,
//! rps5e `ps5hle/net.rs:980`) needs nothing: Windows raises no signal. Other bits stop by name.

use std::time::Duration;

use super::address;
use super::{Answer, EAGAIN, EFAULT, Fail, Table};
use crate::services::platform::sockets_ready;
use crate::{Args, RegistryError};

const MSG_KEPT: u64 = 0x7;
const MSG_WAITALL: u64 = 0x40;
const MSG_DONTWAIT: u64 = 0x80;
const MSG_NOSIGNAL: u64 = 0x2_0000;
const HOST_WAITALL: i32 = 0x8;
/// The most one call moves; a stream gives the rest at the next call, as a short count may.
const MOST: u64 = 1 << 20;
const ETIMEDOUT: u32 = 60;
const EMSGSIZE: u32 = 40;

fn host_flags(call: &str, flags: u64) -> Result<(i32, bool), Fail> {
    let known = MSG_KEPT | MSG_WAITALL | MSG_DONTWAIT | MSG_NOSIGNAL;
    if flags & !known != 0 {
        let what = format!("{call}: flags {flags:#x}");
        return Err(Fail::Stop(RegistryError::new(
            "socket flags",
            what,
            "not carried",
        )));
    }
    let mut host = (flags & MSG_KEPT) as i32;
    if flags & MSG_WAITALL != 0 {
        host |= HOST_WAITALL;
    }
    Ok((host, flags & MSG_DONTWAIT != 0))
}

/// Winsock's time-out is BSD's `EAGAIN` once `SO_*TIMEO` has passed.
fn fail(code: u32) -> Fail {
    Fail::Errno(if code == ETIMEDOUT {
        EAGAIN
    } else {
        u64::from(code)
    })
}

/// Sends `length` bytes at `buffer`, to the guest address `to` (at, length) when given.
pub(crate) fn send(
    args: &dyn Args,
    table: &Table,
    id: u64,
    data: (u64, u64, u64),
    to: Option<(u64, u64)>,
) -> Answer {
    let (buffer, length, flags) = data;
    let socket = table.host(id, "send")?;
    let (flags, no_wait) = host_flags("send", flags)?;
    let target = match to {
        Some((at, size)) if at != 0 => {
            let (host, port, _) = address::read(args, at, size, 8)?;
            Some(address::destination(host, port)?)
        }
        _ => None,
    };
    if no_wait && !sockets_ready([&[], &[&*socket], &[]], Some(Duration::ZERO)).map_err(fail)?[1][0]
    {
        return Err(Fail::Errno(EAGAIN));
    }
    let mut bytes = vec![0u8; length.min(MOST) as usize];
    if !bytes.is_empty() {
        args.read_memory(buffer, &mut bytes)
            .map_err(|_| Fail::Errno(EFAULT))?;
    }
    socket
        .send(&bytes, flags, target)
        .map(|sent| sent as u64)
        .map_err(fail)
}

/// Receives at most `length` bytes into `buffer`; the sender's address goes to `from` (at,
/// length pointer) when given.
pub(crate) fn receive(
    args: &dyn Args,
    table: &Table,
    id: u64,
    data: (u64, u64, u64),
    from: Option<(u64, u64)>,
) -> Answer {
    let (buffer, length, flags) = data;
    let socket = table.host(id, "recv")?;
    let datagram = table
        .lock()
        .get(&(id as u32))
        .is_some_and(|s| s.kind == super::DATAGRAM);
    let (flags, no_wait) = host_flags("recv", flags)?;
    if no_wait && !sockets_ready([&[&*socket], &[], &[]], Some(Duration::ZERO)).map_err(fail)?[0][0]
    {
        return Err(Fail::Errno(EAGAIN));
    }
    let mut bytes = vec![0u8; length.min(MOST) as usize];
    let (read, sender) = match socket.receive(&mut bytes, flags) {
        Ok(received) => received,
        // A datagram longer than the buffer: BSD gives the buffer's worth and drops the rest.
        Err(EMSGSIZE) if datagram => (bytes.len(), None),
        Err(code) => return Err(fail(code)),
    };
    if read != 0 {
        args.write_memory(buffer, &bytes[..read])
            .map_err(|_| Fail::Errno(EFAULT))?;
    }
    if let (Some((at, length_at)), Some(sender)) = (from, sender)
        && at != 0
    {
        address::write(args, at, length_at, sender)?;
    }
    Ok(read as u64)
}
