#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use support::{fixture_memory, fixture_registry, query};

const NET: &str = "libSceNet";
const SOCKET: &str = "Q4qBuN-c0ZM";
const CLOSE: &str = "45ggEzakPJQ";
const BIND: &str = "bErx49PgxyY";
const SHUTDOWN: &str = "TSM6whtekok";
const BASE: u64 = 0x8041_0100;
const EBADF: u64 = BASE + 9;
const EINVAL: u64 = BASE + 22;

/// A guest `sockaddr_in` at `offset`: length, family, port and address in network order,
/// then the virtual port of a peer-to-peer socket.
fn address(
    memory: &Arc<Mutex<Vec<u8>>>,
    offset: usize,
    family: u8,
    host: [u8; 4],
    ports: [u16; 2],
) {
    let mut memory = memory.lock().expect("memory");
    let raw = &mut memory[offset..offset + 16];
    raw.fill(0);
    raw[0] = 16;
    raw[1] = family;
    raw[2..4].copy_from_slice(&ports[0].to_be_bytes());
    raw[4..8].copy_from_slice(&host);
    raw[8..10].copy_from_slice(&ports[1].to_be_bytes());
}

/// Sockets are objects with ids from 128, the lowest free first; the family and the
/// peer-to-peer type's rules are checked; a closed id is a bad descriptor.
#[test]
fn sockets_are_objects_with_ids() {
    let registry = fixture_registry();
    let memory = fixture_memory(64);
    let socket = |family: u64, kind: u64, protocol: u64| {
        let integers = vec![0x1000, family, kind, protocol];
        query(&registry, NET, SOCKET, integers, &memory)
    };
    let close = |id: u64| query(&registry, NET, CLOSE, vec![id], &memory);

    assert_eq!(socket(1, 1, 0), BASE + 47);
    assert_eq!(socket(28, 6, 0), BASE + 43);
    assert_eq!(socket(2, 6, 17), BASE + 43);
    assert_eq!(socket(2, 1, 0), 128);
    assert_eq!(socket(2, 2, 0), 129);
    assert_eq!(socket(28, 1, 6), 130);
    assert_eq!(socket(2, 6, 0), 131);
    assert_eq!(close(129), 0);
    assert_eq!(close(129), EBADF);
    assert_eq!(close(0), EBADF);
    assert_eq!(socket(2, 2, 0), 129);
    for id in 132..1024 {
        assert_eq!(socket(2, 2, 0), id);
    }
    assert_eq!(socket(2, 2, 0), BASE + 24);
    assert_eq!(close(1023), 0);
    assert_eq!(socket(2, 1, 0), 1023);
}

/// A type that is neither a stream, a datagram nor a peer-to-peer datagram stops by name.
#[test]
fn a_socket_type_that_is_not_carried_stops_by_name() {
    let registry = fixture_registry();
    let args = support::QueryArgs {
        integers: vec![0, 2, 3, 0],
        memory: fixture_memory(16),
    };
    let call = os::Call {
        backend: os::Backend::Native,
        thread: 1,
        module: NET,
        nid: SOCKET,
        caller: 0x4000,
        args: &args,
    };
    let error = registry.call(call).expect_err("a raw socket");
    assert!(error.to_string().contains("socket type 0x3"), "{error}");
}

/// No interface is up: the wildcard and loopback addresses bind, any other does not; a
/// port is taken once per socket type; a socket binds once; nothing is connected, so a
/// shutdown says so.
#[test]
fn binding_follows_a_machine_without_an_interface() {
    let registry = fixture_registry();
    let memory = fixture_memory(64);
    let socket = |kind: u64| query(&registry, NET, SOCKET, vec![0, 2, kind, 0], &memory);
    let bind =
        |id: u64, at: u64, length: u64| query(&registry, NET, BIND, vec![id, at, length], &memory);
    let shutdown = |id: u64, how: u64| query(&registry, NET, SHUTDOWN, vec![id, how], &memory);
    let (stream, datagram, other, p2p) = (socket(1), socket(2), socket(2), socket(6));

    address(&memory, 0, 2, [0; 4], [9000, 0]);
    assert_eq!(bind(stream, 0, 16), BASE + 14);
    assert_eq!(bind(999, 0x1000, 16), EBADF);
    assert_eq!(bind(stream, 0x1000, 1), EINVAL);
    assert_eq!(bind(stream, 0x9000, 16), BASE + 14);
    assert_eq!(bind(stream, 0x1000, 7), EINVAL);
    address(&memory, 16, 28, [0; 4], [9000, 0]);
    assert_eq!(bind(stream, 0x1010, 16), BASE + 45);
    address(&memory, 16, 1, [0; 4], [9000, 0]);
    assert_eq!(bind(stream, 0x1010, 16), BASE + 47);
    address(&memory, 16, 2, [192, 168, 1, 20], [9000, 0]);
    assert_eq!(bind(stream, 0x1010, 16), BASE + 49);

    assert_eq!(bind(datagram, 0x1000, 16), 0);
    assert_eq!(bind(datagram, 0x1000, 16), EINVAL);
    assert_eq!(bind(other, 0x1000, 16), BASE + 48);
    // A stream socket's ports are its own; port 0 asks for any port and is never taken.
    assert_eq!(bind(stream, 0x1000, 8), 0);
    address(&memory, 16, 2, [127, 0, 0, 1], [0, 0]);
    assert_eq!(bind(other, 0x1010, 16), 0);

    // Peer to peer: the shared UDP port 3658 and a virtual port below 32768 that is not 5353.
    address(&memory, 32, 2, [0; 4], [3658, 0]);
    assert_eq!(bind(p2p, 0x1020, 8), EINVAL);
    assert_eq!(bind(p2p, 0x1020, 16), BASE + 45);
    address(&memory, 32, 2, [0; 4], [9000, 40]);
    assert_eq!(bind(p2p, 0x1020, 16), EINVAL);
    address(&memory, 32, 2, [0; 4], [3658, 5353]);
    assert_eq!(bind(p2p, 0x1020, 16), BASE + 13);
    address(&memory, 32, 2, [0; 4], [3658, 32768]);
    assert_eq!(bind(p2p, 0x1020, 16), BASE + 13);
    address(&memory, 32, 2, [0; 4], [3658, 40]);
    assert_eq!(bind(p2p, 0x1020, 16), 0);
    let second = socket(6);
    assert_eq!(bind(second, 0x1020, 16), BASE + 48);

    assert_eq!(shutdown(999, 2), EBADF);
    assert_eq!(shutdown(stream, 3), EINVAL);
    assert_eq!(shutdown(stream, 2), BASE + 57);
    assert_eq!(shutdown(datagram, 0), BASE + 57);
}
