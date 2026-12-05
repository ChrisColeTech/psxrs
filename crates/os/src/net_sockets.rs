//! The guest's sockets, one table for libSceNet's `sceNetSocket` ids and libScePosix's
//! `socket` descriptors (on the console both are descriptors of the one process table:
//! `sceNetSocket` is the `socketex` system call). Each stream or datagram socket is a real
//! host socket (`services/platform/sockets.rs`); the peer-to-peer datagram type (6) is a
//! logical socket multiplexed by a virtual port, kept here, that carries no data yet.
//!
//! The console runs with no network connected (`sceNetCtlGetState` answers disconnected), so
//! the host socket only ever reaches this machine's loopback: a wildcard or loopback bind binds
//! the host's loopback, any other local address is `EADDRNOTAVAIL`, and a destination off the
//! loopback network is `ENETUNREACH` (FreeBSD's answer with no route). Ids run from 128 to 1023
//! (rps5e `ps5hle/net.rs` header: they fit a guest `fd_set` above the file descriptors, which
//! count from 3).

mod address;
mod errno_slots;
mod info;
mod libnet;
mod ops;
mod options;
mod p2p;
mod posix;
mod resolver;
mod select;
mod transfer;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::services::platform::HostSocket;
use crate::{Registry, RegistryError};
pub(crate) use posix::{CLOSE, INTERNAL};
pub(crate) use resolver::read_text;

pub(crate) const EBADF: u64 = 9;
pub(crate) const EFAULT: u64 = 14;
pub(crate) const EINVAL: u64 = 22;
pub(crate) const EAGAIN: u64 = 35;
pub(crate) const AF_INET: u64 = 2;
pub(crate) const AF_INET6: u64 = 28;
pub(crate) const STREAM: u64 = 1;
pub(crate) const DATAGRAM: u64 = 2;
pub(crate) const DATAGRAM_P2P: u64 = 6;
const IDS: std::ops::Range<u32> = 128..1024;

/// A bound local address as the guest gave it: IPv4 address, port, and the virtual port of a
/// peer-to-peer socket.
pub(crate) type Local = ([u8; 4], u16, u16);

pub(crate) struct Socket {
    pub(crate) name: String,
    pub(crate) family: u64,
    pub(crate) kind: u64,
    /// The host socket; none for a peer-to-peer one.
    pub(crate) host: Option<Arc<HostSocket>>,
    pub(crate) local: Option<Local>,
    pub(crate) nonblocking: bool,
    /// The guest's `SO_SNDTIMEO` and `SO_RCVTIMEO` in microseconds (0: none).
    pub(crate) timeouts: [u64; 2],
}

/// Why a socket call did not succeed: a BSD errno the guest is given, or a stop by name.
pub(crate) enum Fail {
    Errno(u64),
    Stop(RegistryError),
}

impl From<RegistryError> for Fail {
    fn from(error: RegistryError) -> Self {
        Self::Stop(error)
    }
}

pub(crate) type Answer = Result<u64, Fail>;

#[derive(Clone, Default)]
pub(crate) struct Table(Arc<Mutex<BTreeMap<u32, Socket>>>);

impl Table {
    /// The table holds whole entries under any panic: every change is one insert or removal.
    pub(crate) fn lock(&self) -> MutexGuard<'_, BTreeMap<u32, Socket>> {
        match self.0.lock() {
            Ok(sockets) => sockets,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Adds a socket under the lowest free id; `EMFILE` when every id is taken.
    pub(crate) fn insert(&self, socket: Socket) -> Answer {
        let mut sockets = self.lock();
        let id = IDS
            .into_iter()
            .find(|id| !sockets.contains_key(id))
            .ok_or(Fail::Errno(24))?;
        sockets.insert(id, socket);
        Ok(u64::from(id))
    }

    /// Socket `id`'s host socket, so a blocking call does not hold the table.
    pub(crate) fn host(&self, id: u64, call: &str) -> Result<Arc<HostSocket>, Fail> {
        let sockets = self.lock();
        let socket = sockets.get(&(id as u32)).ok_or(Fail::Errno(EBADF))?;
        socket.host.clone().ok_or_else(|| {
            let what = format!("peer-to-peer socket {id}");
            Fail::Stop(RegistryError::new(
                "net socket",
                format!("{call}: {what}"),
                "peer-to-peer datagrams travel through no host socket yet",
            ))
        })
    }
}

/// libSceNet's and libScePosix's socket calls over one table, and libSceNet's resolver over
/// its memory pools.
pub(crate) fn register(
    registry: &mut Registry,
    pools: crate::startup_net_pool::Shared,
) -> Result<(), RegistryError> {
    let table = Table::default();
    let slots = errno_slots::Slots::default();
    libnet::register(registry, &table, &slots)?;
    resolver::register(registry, pools, &slots)?;
    posix::register(registry, &table)
}
