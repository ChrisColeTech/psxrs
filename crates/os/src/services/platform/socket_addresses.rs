//! Winsock's `SOCKADDR_IN` and `SOCKADDR_IN6` as bytes: the family as a little-endian word
//! (`AF_INET` 2, `AF_INET6` 23 on Windows), the port in network order, then the address
//! (`ws2def.h`, `ws2ipdef.h`).

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};

const AF_INET: u16 = 2;
const AF_INET6: u16 = 23;
const V4_BYTES: i32 = 16;
const V6_BYTES: i32 = 28;

/// The address as Winsock bytes and their length.
pub(super) fn encode(address: SocketAddr) -> ([u8; 32], i32) {
    let mut bytes = [0u8; 32];
    bytes[2..4].copy_from_slice(&address.port().to_be_bytes());
    match address {
        SocketAddr::V4(v4) => {
            bytes[0..2].copy_from_slice(&AF_INET.to_le_bytes());
            bytes[4..8].copy_from_slice(&v4.ip().octets());
            (bytes, V4_BYTES)
        }
        SocketAddr::V6(v6) => {
            bytes[0..2].copy_from_slice(&AF_INET6.to_le_bytes());
            bytes[4..8].copy_from_slice(&v6.flowinfo().to_be_bytes());
            bytes[8..24].copy_from_slice(&v6.ip().octets());
            bytes[24..28].copy_from_slice(&v6.scope_id().to_le_bytes());
            (bytes, V6_BYTES)
        }
    }
}

/// The address Winsock wrote, if the bytes hold one.
pub(super) fn decode(bytes: &[u8]) -> Option<SocketAddr> {
    let family = u16::from_le_bytes(bytes.get(0..2)?.try_into().ok()?);
    let port = u16::from_be_bytes(bytes.get(2..4)?.try_into().ok()?);
    match family {
        AF_INET => {
            let octets: [u8; 4] = bytes.get(4..8)?.try_into().ok()?;
            Some(SocketAddr::V4(SocketAddrV4::new(
                Ipv4Addr::from(octets),
                port,
            )))
        }
        AF_INET6 => {
            let flow = u32::from_be_bytes(bytes.get(4..8)?.try_into().ok()?);
            let octets: [u8; 16] = bytes.get(8..24)?.try_into().ok()?;
            let scope = u32::from_le_bytes(bytes.get(24..28)?.try_into().ok()?);
            let ip = Ipv6Addr::from(octets);
            Some(SocketAddr::V6(SocketAddrV6::new(ip, port, flow, scope)))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_round_trip_in_winsock_layout() {
        let v4: SocketAddr = "127.0.0.1:9000".parse().expect("v4");
        let (bytes, length) = encode(v4);
        assert_eq!(length, 16);
        assert_eq!(&bytes[..8], &[2, 0, 0x23, 0x28, 127, 0, 0, 1]);
        assert_eq!(decode(&bytes[..16]), Some(v4));
        let v6: SocketAddr = "[::1]:80".parse().expect("v6");
        let (bytes, length) = encode(v6);
        assert_eq!((length, bytes[0]), (28, 23));
        assert_eq!(decode(&bytes[..28]), Some(v6));
        assert_eq!(decode(&[9, 0, 0, 0]), None);
    }
}
