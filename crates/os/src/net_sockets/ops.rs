//! Socket life: create, close, bind, connect, the local address, shutdown. Each answers the
//! value or the BSD errno; the library forms (`libnet.rs`, `posix.rs`) turn that into their
//! own return conventions.
//!
//! reference-matched: rps5e `ps5hle/net.rs:829-872` (families, the peer-to-peer type's rules),
//! `:1413-1470` (bind; the peer-to-peer virtual port rules), `:2038-2048` (shutdown).

use std::sync::Arc;

use super::address::{self, INET_BYTES};
use super::{AF_INET, AF_INET6, Answer, DATAGRAM, DATAGRAM_P2P, EBADF, EINVAL, Fail, STREAM};
use super::{Socket, Table};
use crate::services::platform::HostSocket;
use crate::{Args, RegistryError};

const EINPROGRESS: u64 = 36;
const EPROTONOSUPPORT: u64 = 43;
const EAFNOSUPPORT: u64 = 47;
const ENOTCONN: u64 = 57;
const INET_MIN: u64 = 8;

pub(crate) fn socket(table: &Table, name: String, family: u64, kind: u64, protocol: u64) -> Answer {
    if family != AF_INET && family != AF_INET6 {
        return Err(Fail::Errno(EAFNOSUPPORT));
    }
    if kind == DATAGRAM_P2P && (family != AF_INET || protocol != 0) {
        return Err(Fail::Errno(EPROTONOSUPPORT));
    }
    let host = match kind {
        STREAM | DATAGRAM => {
            let opened = HostSocket::open(family == AF_INET6, kind == STREAM, protocol as i32);
            Some(Arc::new(
                opened.map_err(|errno| Fail::Errno(u64::from(errno)))?,
            ))
        }
        DATAGRAM_P2P => None,
        _ => {
            let what = format!("socket type {kind:#x}");
            return Err(Fail::Stop(RegistryError::new(
                "socket",
                what,
                "not carried",
            )));
        }
    };
    table.insert(Socket {
        name,
        family,
        kind,
        host,
        local: None,
        nonblocking: false,
        timeouts: [0; 2],
    })
}

pub(crate) fn close(table: &Table, id: u64) -> Answer {
    let closed = table.lock().remove(&(id as u32)).is_some();
    if closed {
        Ok(0)
    } else {
        Err(Fail::Errno(EBADF))
    }
}

fn errno(code: u32) -> Fail {
    Fail::Errno(u64::from(code))
}

pub(crate) fn bind(args: &dyn Args, table: &Table, id: u64, at: u64, length: u64) -> Answer {
    let (kind, family) = {
        let sockets = table.lock();
        let socket = sockets.get(&(id as u32)).ok_or(Fail::Errno(EBADF))?;
        (socket.kind, socket.family)
    };
    if at == 0 {
        return Err(Fail::Errno(super::EFAULT));
    }
    let p2p = kind == DATAGRAM_P2P;
    let needed = if p2p { INET_BYTES } else { INET_MIN };
    let (host, port, virtual_port) = address::read(args, at, length, needed)?;
    if family == AF_INET6 {
        return Err(Fail::Errno(EAFNOSUPPORT));
    }
    if p2p {
        return super::p2p::bind(table, id, (host, port, virtual_port));
    }
    let target = address::local_host(host, port)?;
    let socket = table.host(id, "bind")?;
    socket.bind(target).map_err(errno)?;
    let bound = socket.address(false).map_err(errno)?.port();
    if let Some(entry) = table.lock().get_mut(&(id as u32)) {
        entry.local = Some((host, bound, 0));
    }
    Ok(0)
}

pub(crate) fn connect(args: &dyn Args, table: &Table, id: u64, to: u64, length: u64) -> Answer {
    let socket = table.host(id, "connect")?;
    let nonblocking = table
        .lock()
        .get(&(id as u32))
        .is_some_and(|s| s.nonblocking);
    let (host, port, _) = address::read(args, to, length, INET_MIN)?;
    let target = address::destination(host, port)?;
    match socket.connect(target) {
        Ok(()) => Ok(0),
        // Winsock's WSAEWOULDBLOCK is BSD's EINPROGRESS for a connection under way.
        Err(35) if nonblocking => Err(Fail::Errno(EINPROGRESS)),
        Err(code) => Err(errno(code)),
    }
}

/// `getsockname`: the bound address as the guest gave it (a peer-to-peer socket's virtual port
/// after it when there is room), the host's for an implicit bind, zeros when unbound.
pub(crate) fn local_name(
    args: &dyn Args,
    table: &Table,
    id: u64,
    at: u64,
    length_at: u64,
) -> Answer {
    let (family, local, host, p2p) = {
        let sockets = table.lock();
        let socket = sockets.get(&(id as u32)).ok_or(Fail::Errno(EBADF))?;
        (
            socket.family,
            socket.local,
            socket.host.clone(),
            socket.kind == DATAGRAM_P2P,
        )
    };
    let value = match (local, host) {
        (Some((ip, port, _)), _) => std::net::SocketAddr::from((ip, port)),
        (None, Some(host)) => host.address(false).unwrap_or(address::unbound(family)),
        (None, None) => address::unbound(family),
    };
    let mut room = [0u8; 4];
    if length_at != 0 {
        args.read_memory(length_at, &mut room)
            .map_err(|_| Fail::Errno(super::EFAULT))?;
    }
    address::write(args, at, length_at, value)?;
    let room = u32::from_le_bytes(room);
    if let (true, Some((_, _, virtual_port)), 10..) = (p2p, local, room) {
        args.write_memory(at + 8, &virtual_port.to_be_bytes())
            .map_err(|_| Fail::Errno(super::EFAULT))?;
    }
    Ok(0)
}

pub(crate) fn shutdown(table: &Table, id: u64, how: u64) -> Answer {
    let host = table
        .lock()
        .get(&(id as u32))
        .ok_or(Fail::Errno(EBADF))?
        .host
        .clone();
    if how > 2 {
        return Err(Fail::Errno(EINVAL));
    }
    match host {
        Some(socket) => socket.shutdown(how as i32).map(|()| 0).map_err(errno),
        // A peer-to-peer socket is never connected.
        None => Err(Fail::Errno(ENOTCONN)),
    }
}
