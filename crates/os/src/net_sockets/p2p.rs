//! The peer-to-peer datagram socket's bind: the shared UDP port 3658 and a virtual port below
//! 32768 that is not 5353, each virtual port once. reference-matched: rps5e
//! `ps5hle/net.rs:1413-1470`.

use super::{Answer, DATAGRAM_P2P, EBADF, EINVAL, Fail, Local, Table, address};

const EACCES: u64 = 13;
const EOPNOTSUPP: u64 = 45;
const EADDRINUSE: u64 = 48;
const P2P_PORT: u16 = 3658;
const P2P_RESERVED_PORT: u16 = 5353;
const P2P_PORTS_END: u16 = 32768;

pub(crate) fn bind(table: &Table, id: u64, local: Local) -> Answer {
    let (host, port, virtual_port) = local;
    match virtual_port {
        0 => return Err(Fail::Errno(EOPNOTSUPP)),
        _ if port != P2P_PORT => return Err(Fail::Errno(EINVAL)),
        P2P_RESERVED_PORT | P2P_PORTS_END.. => return Err(Fail::Errno(EACCES)),
        _ => {}
    }
    address::local_host(host, port)?;
    let mut sockets = table.lock();
    let socket = sockets.get(&(id as u32)).ok_or(Fail::Errno(EBADF))?;
    if socket.local.is_some() {
        return Err(Fail::Errno(EINVAL));
    }
    let taken = sockets.values().any(|other| {
        other.kind == DATAGRAM_P2P && other.local.is_some_and(|bound| bound.2 == virtual_port)
    });
    if taken {
        return Err(Fail::Errno(EADDRINUSE));
    }
    if let Some(socket) = sockets.get_mut(&(id as u32)) {
        socket.local = Some(local);
    }
    Ok(0)
}
