#![allow(clippy::expect_used)]
#![cfg(windows)]

//! The socket table over real host sockets: libSceNet ids from 128, the peer-to-peer type's
//! rules, a console with no network connected (only the loopback binds), the libSceNet errno
//! slot, the offline resolver and the socket list.

#[allow(dead_code)]
mod support;

mod net_fixture;

use net_fixture::{BASE, Fixture, NET};

#[test]
fn ids_count_from_128_and_types_are_checked() {
    let f = Fixture::new();
    let socket = |family, kind, protocol| f.net("Q4qBuN-c0ZM", vec![0, family, kind, protocol]);
    assert_eq!(socket(1, 1, 0), BASE + 47);
    assert_eq!(socket(28, 6, 0), BASE + 43);
    assert_eq!(socket(2, 1, 0), 128);
    assert_eq!(socket(2, 2, 0), 129);
    assert_eq!(socket(28, 1, 6), 130);
    assert_eq!(socket(2, 6, 0), 131);
    assert_eq!(f.net("45ggEzakPJQ", vec![129]), 0);
    assert_eq!(f.net("45ggEzakPJQ", vec![129]), BASE + 9);
    assert_eq!(socket(2, 2, 0), 129);
    // The errno slot holds the last failure's errno.
    let slot = f.net("HQOwnfMGipQ", vec![]);
    assert_eq!(f.word(slot), 9);
    let raw = vec![0, 2, 3, 0];
    let error = f.call(NET, "Q4qBuN-c0ZM", raw).expect_err("a raw socket");
    assert!(error.to_string().contains("socket type 0x3"), "{error}");
}

#[test]
fn only_the_loopback_binds_and_peer_to_peer_rules_hold() {
    let f = Fixture::new();
    let socket = |kind| f.net("Q4qBuN-c0ZM", vec![0, 2, kind, 0]);
    let bind = |id, at, length| f.net("bErx49PgxyY", vec![id, at, length]);
    let (stream, datagram, p2p) = (socket(1), socket(2), socket(6));
    f.address(0x1100, 2, [0; 4], [0, 0]);
    assert_eq!(bind(stream, 0, 16), BASE + 14);
    assert_eq!(bind(999, 0x1100, 16), BASE + 9);
    assert_eq!(bind(stream, 0x1100, 1), BASE + 22);
    f.address(0x1110, 28, [0; 4], [0, 0]);
    assert_eq!(bind(stream, 0x1110, 16), BASE + 45);
    f.address(0x1110, 2, [192, 168, 1, 20], [0, 0]);
    assert_eq!(bind(stream, 0x1110, 16), BASE + 49);
    assert_eq!(bind(datagram, 0x1100, 16), 0);
    assert_eq!(bind(datagram, 0x1100, 16), BASE + 22, "a socket binds once");
    f.address(0x1110, 2, [127, 0, 0, 1], [0, 0]);
    assert_eq!(bind(stream, 0x1110, 16), 0);
    f.address(0x1120, 2, [0; 4], [3658, 0]);
    assert_eq!(bind(p2p, 0x1120, 8), BASE + 22);
    assert_eq!(bind(p2p, 0x1120, 16), BASE + 45);
    f.address(0x1120, 2, [0; 4], [3658, 5353]);
    assert_eq!(bind(p2p, 0x1120, 16), BASE + 13);
    f.address(0x1120, 2, [0; 4], [3658, 40]);
    assert_eq!(bind(p2p, 0x1120, 16), 0);
    assert_eq!(bind(socket(6), 0x1120, 16), BASE + 48);
    assert_eq!(f.net("TSM6whtekok", vec![999, 2]), BASE + 9);
    assert_eq!(f.net("TSM6whtekok", vec![stream, 3]), BASE + 22);
    assert_eq!(f.net("TSM6whtekok", vec![p2p, 2]), BASE + 57);
    let receive = vec![p2p, 0x1200, 4, 0];
    let error = f.call(NET, "9wO9XrMsNhc", receive).expect_err("p2p data");
    assert!(error.to_string().contains("peer-to-peer"), "{error}");
}

#[test]
fn the_resolver_knows_literals_only_and_sock_info_lists_sockets() {
    let f = Fixture::new();
    let pool = f.net("dgJBaeJnGpo", vec![0x1000, 0x4000, 0]);
    f.put(0x1100, b"resolver\0");
    let resolver = f.net("C4UgDHHPvdw", vec![0x1100, pool, 0]);
    assert_eq!(resolver, 0);
    let ntoa = |timeout| vec![resolver, 0x1200, 0x1300, timeout, 0, 0];
    f.put(0x1200, b"10.0.0.7\0");
    assert_eq!(f.net("Nd91WaWmG2w", ntoa(0)), 0);
    assert_eq!(f.get(0x1300, 4), vec![10, 0, 0, 7]);
    f.put(0x1200, b"example.com\0");
    assert_eq!(f.net("Nd91WaWmG2w", ntoa(0)), 0x8041_01e1, "no DNS");
    assert_eq!(f.net("Nd91WaWmG2w", ntoa(5)), BASE + 22, "under a second");
    assert_eq!(f.net("kJlYH5uMAWI", vec![resolver]), 0);
    assert_eq!(f.net("kJlYH5uMAWI", vec![resolver]), BASE + 9);
    let pton = |family| f.net("8Kcp5d-q1Uo", vec![family, 0x1200, 0x1300]);
    assert_eq!(pton(2), 0, "not a literal");
    f.put(0x1200, b"::1\0");
    assert_eq!(pton(28), 1);
    assert_eq!(f.get(0x1300, 16)[15], 1);
    assert_eq!(f.net("6Oc0bLsIYe0", vec![0x1300, 0]), 0);
    assert_eq!(f.get(0x1300, 6), vec![0; 6]);
    f.put(0x1100, b"telemetry\0");
    let id = f.net("Q4qBuN-c0ZM", vec![0x1100, 2, 2, 0]);
    let info = |socket, at, flags| f.net("hLuXdjHnhiI", vec![socket, at, 1, flags]);
    assert_eq!(info(u64::from(u32::MAX), 0, 0), 1);
    assert_eq!(info(id, 0x1400, 0), 1);
    assert_eq!(&f.get(0x1400, 9), b"telemetry");
    assert_eq!(f.word(0x1400 + 36), id as u32);
    assert_eq!(f.get(0x1400 + 40, 1)[0], 2);
    assert_eq!(info(id, 0x1400, 1), BASE + 22);
}
