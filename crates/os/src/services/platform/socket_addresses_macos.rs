//! The host's BSD socket addresses as bytes: `sockaddr_in` (16 bytes) or `sockaddr_in6` (28
//! bytes), each with a leading length byte then the family (AF_INET 2 / AF_INET6 30), the port
//! in network order, then the address. This is the host-side marshalling of a `SocketAddr`; the
//! guest's own wire layout is `net_sockets/address.rs`.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};

const AF_INET: u8 = 2;
const AF_INET6: u8 = 30;
const V4_BYTES: usize = 16;
const V6_BYTES: usize = 28;

/// The address as BSD `sockaddr_in`/`sockaddr_in6` bytes and their length.
pub(super) fn encode(address: SocketAddr) -> ([u8; 64], libc::socklen_t) {
    let mut bytes = [0u8; 64];
    match address {
        SocketAddr::V4(v4) => {
            bytes[0] = V4_BYTES as u8;
            bytes[1] = AF_INET;
            bytes[2..4].copy_from_slice(&address.port().to_be_bytes());
            bytes[4..8].copy_from_slice(&v4.ip().octets());
            (bytes, V4_BYTES as libc::socklen_t)
        }
        SocketAddr::V6(v6) => {
            bytes[0] = V6_BYTES as u8;
            bytes[1] = AF_INET6;
            bytes[2..4].copy_from_slice(&address.port().to_be_bytes());
            bytes[4..8].copy_from_slice(&v6.flowinfo().to_be_bytes());
            bytes[8..24].copy_from_slice(&v6.ip().octets());
            bytes[24..28].copy_from_slice(&v6.scope_id().to_ne_bytes());
            (bytes, V6_BYTES as libc::socklen_t)
        }
    }
}

/// The address a BSD call wrote, if the first `length` bytes hold one.
pub(super) fn decode(bytes: &[u8], length: usize) -> Option<SocketAddr> {
    let length = length.min(bytes.len());
    match bytes.get(1).copied()? {
        AF_INET if length >= V4_BYTES => {
            let port = u16::from_be_bytes(bytes.get(2..4)?.try_into().ok()?);
            let octets: [u8; 4] = bytes.get(4..8)?.try_into().ok()?;
            Some(SocketAddr::V4(SocketAddrV4::new(
                Ipv4Addr::from(octets),
                port,
            )))
        }
        AF_INET6 if length >= V6_BYTES => {
            let port = u16::from_be_bytes(bytes.get(2..4)?.try_into().ok()?);
            let flowinfo = u32::from_be_bytes(bytes.get(4..8)?.try_into().ok()?);
            let octets: [u8; 16] = bytes.get(8..24)?.try_into().ok()?;
            let scope = u32::from_ne_bytes(bytes.get(24..28)?.try_into().ok()?);
            let ip = Ipv6Addr::from(octets);
            Some(SocketAddr::V6(SocketAddrV6::new(ip, port, flowinfo, scope)))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_round_trip_in_bsd_layout() {
        let v4: SocketAddr = "127.0.0.1:9000".parse().expect("v4");
        let (bytes, length) = encode(v4);
        assert_eq!(length, 16);
        assert_eq!(&bytes[..8], &[16, 2, 0x23, 0x28, 127, 0, 0, 1]);
        assert_eq!(decode(&bytes, length as usize), Some(v4));
        let v6: SocketAddr = "[::1]:80".parse().expect("v6");
        let (bytes, length) = encode(v6);
        assert_eq!(length, 28);
        assert_eq!(bytes[1], 30);
        assert_eq!(decode(&bytes, length as usize), Some(v6));
        assert_eq!(decode(&[16, 9, 0, 0], 4), None);
    }
}
