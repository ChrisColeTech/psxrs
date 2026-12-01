//! libSceNet sockets on a console with no network connected: a socket is an object with an
//! id, a kind and the local address it was bound to. No interface is up, so only the
//! wildcard and loopback addresses can be bound, and nothing is ever connected: a shutdown
//! answers "not connected". No host socket is opened.
//!
//! reference-matched: rps5e `ps5hle/src/net.rs:829-872` (families, the peer-to-peer
//! datagram type's rules, ids from 128 to 1023, a full table), `:875-896` (close),
//! `:689-707` (the address checks and their order), `:1413-1470` (bind; the peer-to-peer
//! virtual port rules), `:2038-2048` (shutdown). Where rps5e asks its host socket, the
//! answer here is the kernel's for a machine without an interface: an address no interface
//! has is `EADDRNOTAVAIL`, a second bind `EINVAL`, a taken port `EADDRINUSE`, a shutdown
//! of an unconnected socket `ENOTCONN` (FreeBSD `bind(2)`, `shutdown(2)`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Args, Registry, RegistryError, Value};

const LIB: &str = "libSceNet";
/// `SCE_NET_ERROR_*` is this base plus the BSD error number.
const BASE: u64 = 0x8041_0100;
const EBADF: u64 = 9;
const EACCES: u64 = 13;
const EFAULT: u64 = 14;
const EINVAL: u64 = 22;
const EMFILE: u64 = 24;
const EPROTONOSUPPORT: u64 = 43;
const EOPNOTSUPP: u64 = 45;
const EAFNOSUPPORT: u64 = 47;
const EADDRINUSE: u64 = 48;
const EADDRNOTAVAIL: u64 = 49;
const ENOTCONN: u64 = 57;
const AF_INET: u64 = 2;
const AF_INET6: u64 = 28;
const STREAM: u64 = 1;
const DATAGRAM: u64 = 2;
const DATAGRAM_P2P: u64 = 6;
const IDS: std::ops::Range<u32> = 128..1024;
/// The UDP port every peer-to-peer datagram socket shares; the virtual port tells them apart.
const P2P_PORT: u16 = 3658;
const P2P_RESERVED_PORT: u16 = 5353;
const P2P_PORTS_END: u16 = 32768;
const P2P_ADDRESS_BYTES: u64 = 16;
const LOOPBACK: [u8; 4] = [127, 0, 0, 1];

/// A bound local address: IPv4 address, port, and the virtual port of a peer-to-peer socket.
type Local = ([u8; 4], u16, u16);

struct Socket {
    kind: u64,
    local: Option<Local>,
}

type Shared = Arc<Mutex<BTreeMap<u32, Socket>>>;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let sockets = Shared::default();
    let shared = Arc::clone(&sockets);
    registry.register_with_arity(
        LIB,
        "Q4qBuN-c0ZM",
        "sceNetSocket",
        4,
        Arc::new(move |args| {
            let field = |index: usize| args.integer(index).unwrap_or(0) as u32 as u64;
            let (family, kind, protocol) = (field(1), field(2), field(3));
            if family != AF_INET && family != AF_INET6 {
                return Ok(Value::Integer(BASE + EAFNOSUPPORT));
            }
            if kind == DATAGRAM_P2P && (family != AF_INET || protocol != 0) {
                return Ok(Value::Integer(BASE + EPROTONOSUPPORT));
            }
            if ![STREAM, DATAGRAM, DATAGRAM_P2P].contains(&kind) {
                let what = format!("socket type {kind:#x}");
                return Err(RegistryError::new("sceNetSocket", what, "not carried"));
            }
            let mut sockets = lock(&shared);
            let Some(id) = IDS.into_iter().find(|id| !sockets.contains_key(id)) else {
                return Ok(Value::Integer(BASE + EMFILE));
            };
            sockets.insert(id, Socket { kind, local: None });
            Ok(Value::Integer(u64::from(id)))
        }),
    )?;
    let shared = Arc::clone(&sockets);
    registry.register_with_arity(
        LIB,
        "45ggEzakPJQ",
        "sceNetSocketClose",
        1,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0) as u32;
            let closed = lock(&shared).remove(&id).is_some();
            Ok(Value::Integer(if closed { 0 } else { BASE + EBADF }))
        }),
    )?;
    let shared = Arc::clone(&sockets);
    registry.register_with_arity(
        LIB,
        "bErx49PgxyY",
        "sceNetBind",
        3,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0) as u32;
            let address = args.integer(1).unwrap_or(0);
            let length = args.integer(2).unwrap_or(0) as u32 as u64;
            let answer = bind(args, &shared, id, address, length);
            Ok(Value::Integer(
                answer.map_or_else(|code| BASE + code, |()| 0),
            ))
        }),
    )?;
    registry.register_with_arity(
        LIB,
        "TSM6whtekok",
        "sceNetShutdown",
        2,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0) as u32;
            let how = args.integer(1).unwrap_or(0) as u32;
            let code = if !lock(&sockets).contains_key(&id) {
                EBADF
            } else if how > 2 {
                EINVAL
            } else {
                ENOTCONN
            };
            Ok(Value::Integer(BASE + code))
        }),
    )
}

/// Binds socket `id` to the guest `sockaddr_in` at `address`: a length byte, the family, the
/// port and the address in network order, then a peer-to-peer socket's virtual port.
fn bind(args: &dyn Args, sockets: &Shared, id: u32, address: u64, length: u64) -> Result<(), u64> {
    if address == 0 {
        return Err(EFAULT);
    }
    let kind = lock(sockets).get(&id).ok_or(EBADF)?.kind;
    if length < 2 {
        return Err(EINVAL);
    }
    let mut raw = [0u8; P2P_ADDRESS_BYTES as usize];
    args.read_memory(address, &mut raw[..2])
        .map_err(|_| EFAULT)?;
    match u64::from(raw[1]) {
        AF_INET => {}
        AF_INET6 => return Err(EOPNOTSUPP),
        _ => return Err(EAFNOSUPPORT),
    }
    let p2p = kind == DATAGRAM_P2P;
    if length < if p2p { P2P_ADDRESS_BYTES } else { 8 } {
        return Err(EINVAL);
    }
    let used = if p2p { raw.len() } else { 8 };
    args.read_memory(address, &mut raw[..used])
        .map_err(|_| EFAULT)?;
    let host = [raw[4], raw[5], raw[6], raw[7]];
    let port = u16::from_be_bytes([raw[2], raw[3]]);
    let virtual_port = u16::from_be_bytes([raw[8], raw[9]]);
    if p2p {
        match virtual_port {
            0 => return Err(EOPNOTSUPP),
            _ if port != P2P_PORT => return Err(EINVAL),
            P2P_RESERVED_PORT | P2P_PORTS_END.. => return Err(EACCES),
            _ => {}
        }
    }
    let mut sockets = lock(sockets);
    if sockets.get(&id).ok_or(EBADF)?.local.is_some() {
        return Err(EINVAL);
    }
    // No interface is up: only the wildcard and loopback addresses exist.
    if host != [0; 4] && host != LOOPBACK {
        return Err(EADDRNOTAVAIL);
    }
    let local = (host, port, virtual_port);
    let taken = |other: &Socket| {
        let same_kind = other.kind == kind;
        same_kind
            && other
                .local
                .is_some_and(|bound| (bound.1, bound.2) == (port, virtual_port))
    };
    if port != 0 && sockets.values().any(taken) {
        return Err(EADDRINUSE);
    }
    if let Some(socket) = sockets.get_mut(&id) {
        socket.local = Some(local);
    }
    Ok(())
}

/// The table holds whole entries under any panic: every change is one insert or removal.
fn lock(sockets: &Shared) -> MutexGuard<'_, BTreeMap<u32, Socket>> {
    match sockets.lock() {
        Ok(sockets) => sockets,
        Err(poisoned) => poisoned.into_inner(),
    }
}
