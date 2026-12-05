//! `sceNetGetSockInfo(s, info, n, flags)`: 0xa0-byte `SceNetSockInfo` records (name[32], the
//! process id, the socket, its type, priority 0x10 and policy 0, the receive and send queues,
//! local and peer IPv4 addresses and ports, state, flags, the buffer sizes). `s` < 0 lists
//! every IPv4 socket, at most `n`; with no buffer it answers how many there are. Flags other
//! than TIME_WAIT (0x40) are `EINVAL`; an IPv6 socket asked for by number `EAFNOSUPPORT`.
//! reference-matched: rps5e `ps5hle/net.rs:1900-2030` (layout, measured priority and policy,
//! the checks and their order). Winsock has no count of unsent bytes; a loopback send is
//! delivered at once, so the send queue reads 0.

use super::{AF_INET6, Answer, EBADF, EFAULT, EINVAL, Fail, Socket, Table};
use crate::Args;

const RECORD: usize = 0xa0;
const TIME_WAIT: u64 = 0x40;
const SELF: u32 = 0x1;
const NONBLOCK: u32 = 0x20_0000;
const EAFNOSUPPORT: u64 = 47;
const SOL_SOCKET: i32 = 0xffff;
const SO_SNDBUF: i32 = 0x1001;
const SO_RCVBUF: i32 = 0x1002;

fn record(id: u32, socket: &Socket) -> [u8; RECORD] {
    let mut b = [0u8; RECORD];
    let name = socket.name.as_bytes();
    let n = name.len().min(31);
    b[..n].copy_from_slice(&name[..n]);
    b[32..36].copy_from_slice(&std::process::id().to_le_bytes());
    b[36..40].copy_from_slice(&id.to_le_bytes());
    b[40] = socket.kind as u8;
    b[0x2a] = 0x10;
    let (mut local, mut peer) = (None, None);
    if let Some(host) = &socket.host {
        let queued = host.queued().unwrap_or(0);
        b[44..48].copy_from_slice(&queued.to_le_bytes());
        local = host.address(false).ok();
        peer = host.address(true).ok();
        let size = |name| {
            let mut value = [0u8; 4];
            host.option(SOL_SOCKET, name, &mut value)
                .map_or(0, |_| u32::from_le_bytes(value))
        };
        b[0x64..0x68].copy_from_slice(&size(SO_RCVBUF).to_le_bytes());
        b[0x68..0x6c].copy_from_slice(&size(SO_SNDBUF).to_le_bytes());
    }
    let ipv4 = |address: std::net::SocketAddr| match address.ip() {
        std::net::IpAddr::V4(v4) => v4.octets(),
        std::net::IpAddr::V6(_) => [0; 4],
    };
    if let Some((ip, port, _)) = socket.local {
        b[52..56].copy_from_slice(&ip);
        b[60..62].copy_from_slice(&port.to_be_bytes());
    } else if let Some(address) = local {
        b[52..56].copy_from_slice(&ipv4(address));
        b[60..62].copy_from_slice(&address.port().to_be_bytes());
    }
    if let Some(address) = peer {
        b[56..60].copy_from_slice(&ipv4(address));
        b[62..64].copy_from_slice(&address.port().to_be_bytes());
    }
    b[68..72].copy_from_slice(&u32::from(peer.is_some()).to_le_bytes());
    let flags = SELF | if socket.nonblocking { NONBLOCK } else { 0 };
    b[72..76].copy_from_slice(&flags.to_le_bytes());
    b
}

pub(crate) fn sock_info(
    args: &dyn Args,
    table: &Table,
    socket: i32,
    at: u64,
    rest: [u64; 2],
) -> Answer {
    let [count, flags] = rest;
    let count = count as u32 as i32;
    if flags as u32 as u64 & !TIME_WAIT != 0 {
        return Err(Fail::Errno(EINVAL));
    }
    let sockets = table.lock();
    let listed: Vec<u32> = sockets
        .iter()
        .filter(|(_, s)| s.family != AF_INET6)
        .map(|(&id, _)| id)
        .collect();
    if at == 0 {
        return if socket < 0 {
            Ok(listed.len() as u64)
        } else {
            Err(Fail::Errno(EINVAL))
        };
    }
    if count < 1 {
        return Err(Fail::Errno(EINVAL));
    }
    let chosen = if socket < 0 {
        listed
    } else {
        let entry = sockets.get(&(socket as u32)).ok_or(Fail::Errno(EBADF))?;
        if entry.family == AF_INET6 {
            return Err(Fail::Errno(EAFNOSUPPORT));
        }
        vec![socket as u32]
    };
    let mut written = 0u64;
    for id in chosen.into_iter().take(count as usize) {
        let Some(entry) = sockets.get(&id) else {
            continue;
        };
        let bytes = record(id, entry);
        let place = at + written * RECORD as u64;
        args.write_memory(place, &bytes)
            .map_err(|_| Fail::Errno(EFAULT))?;
        written += 1;
    }
    Ok(written)
}
