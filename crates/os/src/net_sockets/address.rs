//! Guest socket addresses (FreeBSD's `sockaddr_in`: length, family, port and address in network
//! order, eight zero bytes, then a peer-to-peer socket's virtual port in place of the first two;
//! `sockaddr_in6`: 28 bytes) and the route a console with no network connected has: the
//! loopback network only.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4};

use super::{AF_INET, AF_INET6, Answer, EFAULT, EINVAL, Fail};
use crate::Args;

const EOPNOTSUPP: u64 = 45;
const EAFNOSUPPORT: u64 = 47;
const EADDRNOTAVAIL: u64 = 49;
const ENETUNREACH: u64 = 51;
pub(crate) const INET_BYTES: u64 = 16;
const INET6_BYTES: u64 = 28;

/// The IPv4 address, port and virtual port at `address`, checked as libSceNet does: a null
/// address `EFAULT`, a length under 2 `EINVAL`, IPv6 `EOPNOTSUPP`, another family
/// `EAFNOSUPPORT`, then a length under `needed` `EINVAL` (rps5e `ps5hle/net.rs:689-707`).
pub(crate) fn read(
    args: &dyn Args,
    address: u64,
    length: u64,
    needed: u64,
) -> Result<([u8; 4], u16, u16), Fail> {
    if address == 0 {
        return Err(Fail::Errno(EFAULT));
    }
    if length < 2 {
        return Err(Fail::Errno(EINVAL));
    }
    let mut raw = [0u8; INET_BYTES as usize];
    args.read_memory(address, &mut raw[..2])
        .map_err(|_| Fail::Errno(EFAULT))?;
    match u64::from(raw[1]) {
        AF_INET => {}
        AF_INET6 => return Err(Fail::Errno(EOPNOTSUPP)),
        _ => return Err(Fail::Errno(EAFNOSUPPORT)),
    }
    if length < needed {
        return Err(Fail::Errno(EINVAL));
    }
    let used = needed.min(INET_BYTES) as usize;
    args.read_memory(address, &mut raw[..used])
        .map_err(|_| Fail::Errno(EFAULT))?;
    let host = [raw[4], raw[5], raw[6], raw[7]];
    let port = u16::from_be_bytes([raw[2], raw[3]]);
    Ok((host, port, u16::from_be_bytes([raw[8], raw[9]])))
}

/// The host address a local bind takes: the loopback for the wildcard or a loopback address;
/// no other interface is up.
pub(crate) fn local_host(host: [u8; 4], port: u16) -> Result<SocketAddr, Fail> {
    let ip = Ipv4Addr::from(host);
    if !ip.is_unspecified() && !ip.is_loopback() {
        return Err(Fail::Errno(EADDRNOTAVAIL));
    }
    Ok(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)))
}

/// The host address a destination takes: the wildcard means this host (BSD), a loopback
/// address is itself, and anything else has no route.
pub(crate) fn destination(host: [u8; 4], port: u16) -> Result<SocketAddr, Fail> {
    let ip = Ipv4Addr::from(host);
    if ip.is_unspecified() {
        return Ok(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)));
    }
    if !ip.is_loopback() {
        return Err(Fail::Errno(ENETUNREACH));
    }
    Ok(SocketAddr::V4(SocketAddrV4::new(ip, port)))
}

/// Writes `value` as a guest `sockaddr` at `address`, at most the `socklen_t` at
/// `length_at` bytes of it, and sets that length to the address's full size (FreeBSD
/// `getsockname(2)`, `recvfrom(2)`).
pub(crate) fn write(args: &dyn Args, address: u64, length_at: u64, value: SocketAddr) -> Answer {
    if address == 0 || length_at == 0 {
        return Err(Fail::Errno(EINVAL));
    }
    let mut length = [0u8; 4];
    args.read_memory(length_at, &mut length)
        .map_err(|_| Fail::Errno(EFAULT))?;
    let room = u64::from(u32::from_le_bytes(length));
    let mut raw = [0u8; INET6_BYTES as usize];
    raw[2..4].copy_from_slice(&value.port().to_be_bytes());
    let size = match value {
        SocketAddr::V4(v4) => {
            raw[4..8].copy_from_slice(&v4.ip().octets());
            (INET_BYTES, AF_INET)
        }
        SocketAddr::V6(v6) => {
            raw[4..8].copy_from_slice(&v6.flowinfo().to_be_bytes());
            raw[8..24].copy_from_slice(&v6.ip().octets());
            raw[24..28].copy_from_slice(&v6.scope_id().to_le_bytes());
            (INET6_BYTES, AF_INET6)
        }
    };
    raw[0] = size.0 as u8;
    raw[1] = size.1 as u8;
    let shown = room.min(size.0) as usize;
    args.write_memory(address, &raw[..shown])
        .map_err(|_| Fail::Errno(EFAULT))?;
    args.write_memory(length_at, &(size.0 as u32).to_le_bytes())
        .map_err(|_| Fail::Errno(EFAULT))?;
    Ok(0)
}

/// The unbound address of a family: all zeros, port 0.
pub(crate) fn unbound(family: u64) -> SocketAddr {
    if family == AF_INET6 {
        SocketAddr::new(Ipv6Addr::UNSPECIFIED.into(), 0)
    } else {
        SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), 0)
    }
}
