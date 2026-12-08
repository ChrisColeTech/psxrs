#![allow(clippy::expect_used)]

use super::super::socket_wait_macos::check;
use super::HostSocket;

/// A loopback stream socket pair moves bytes both ways, like the guest's sockets would.
#[test]
fn loopback_pair_round_trips() {
    let listener = HostSocket::open(false, true, 0).expect("open stream");
    listener
        .bind("127.0.0.1:0".parse().expect("addr"))
        .expect("bind");
    // SAFETY: plain integers; the backlog is how many connects may wait.
    let done = unsafe { libc::listen(listener.raw, 1) };
    let _ = check(done).expect("listen");
    let server_addr = listener.address(false).expect("local addr");

    let client = HostSocket::open(false, true, 0).expect("open client");
    client.connect(server_addr).expect("connect");
    let sent = client.send(b"m2", 0, None).expect("send");
    assert_eq!(sent, 2);

    let mut from = [0u8; 64];
    let mut size = from.len() as libc::socklen_t;
    // SAFETY: `from` is writable for `size`, which the call overwrites.
    let accepted = unsafe { libc::accept(listener.raw, from.as_mut_ptr().cast(), &mut size) };
    let server = HostSocket {
        raw: check(accepted).expect("accept"),
    };

    let mut buffer = [0u8; 8];
    let (read, _) = server.receive(&mut buffer, 0).expect("receive");
    assert_eq!(read, 2);
    assert_eq!(&buffer[..2], b"m2");
    let back = server.send(b"ok", 0, None).expect("send");
    assert_eq!(back, 2);
    let mut buffer = [0u8; 8];
    let (read, _) = client.receive(&mut buffer, 0).expect("receive back");
    assert_eq!(&buffer[..read], b"ok");
}
