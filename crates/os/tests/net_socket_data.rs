#![allow(clippy::expect_used)]
#![cfg(windows)]

//! libScePosix's BSD socket calls moving real data over the host's loopback: datagrams with
//! `select`, a stream connected to a host listener, options read back, no route off the
//! loopback.

#[allow(dead_code)]
mod support;

mod net_fixture;

use net_fixture::{Fixture, POSIX};

#[test]
fn datagrams_cross_the_loopback_and_select_sees_them() {
    let f = Fixture::new();
    let a = f.posix("TU-d9PfIHPM", vec![2, 2, 0]).expect("a");
    let b = f.posix("TU-d9PfIHPM", vec![2, 2, 0]).expect("b");
    f.address(0x1100, 2, [127, 0, 0, 1], [0, 0]);
    assert_eq!(f.posix("KuOmgKoqCdY", vec![b, 0x1100, 16]), Ok(0));
    let port = f.port(b);
    assert_ne!(port, 0);
    // Nothing to read yet: select with a zero time-out reports nothing.
    let bit = (1u64 << (b % 64)).to_le_bytes();
    let word = 0x1200 + (b / 64) * 8;
    let select = vec![b + 1, 0x1200, 0, 0, 0x1300];
    f.put(word, &bit);
    assert_eq!(f.posix("T8fER+tIGgk", select.clone()), Ok(0));
    assert_eq!(f.get(word, 8), vec![0; 8], "the set says nothing is ready");
    f.address(0x1110, 2, [127, 0, 0, 1], [port, 0]);
    f.put(0x1400, b"hello");
    let send = vec![a, 0x1400, 5, 0, 0x1110, 16];
    assert_eq!(f.posix("oBr313PppNE", send), Ok(5));
    f.put(word, &bit);
    f.put(0x1300, &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(f.posix("T8fER+tIGgk", select), Ok(1));
    assert_eq!(f.get(word, 8), bit.to_vec());
    f.put(0x1530, &16u32.to_le_bytes());
    let receive = vec![b, 0x1500, 64, 0, 0x1520, 0x1530];
    assert_eq!(f.posix("lUk6wrGXyMw", receive), Ok(5));
    assert_eq!(f.get(0x1500, 5), b"hello");
    assert_eq!(f.get(0x1520, 2), vec![16, 2], "the sender's address");
    // Non-blocking with nothing waiting: EAGAIN. Off the loopback: no route.
    assert_eq!(f.posix("Ez8xjo9UF4E", vec![b, 0x1500, 64, 0x80]), Err(35));
    f.address(0x1110, 2, [8, 8, 8, 8], [53, 0]);
    let off = vec![a, 0x1400, 5, 0, 0x1110, 16];
    assert_eq!(f.posix("oBr313PppNE", off), Err(51));
}

#[test]
fn streams_connect_over_the_loopback_and_options_round_trip() {
    let f = Fixture::new();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listener");
    let port = listener.local_addr().expect("port").port();
    let client = f.posix("TU-d9PfIHPM", vec![2, 1, 0]).expect("client");
    f.address(0x1100, 2, [127, 0, 0, 1], [port, 0]);
    assert_eq!(f.posix("XVL8So3QJUk", vec![client, 0x1100, 16]), Ok(0));
    let (mut server, _) = listener.accept().expect("accept");
    f.put(0x1400, b"ping");
    let send = vec![client, 0x1400, 4, 0x2_0000, 0, 0];
    assert_eq!(f.posix("oBr313PppNE", send), Ok(4));
    let mut got = [0u8; 4];
    std::io::Read::read_exact(&mut server, &mut got).expect("server read");
    assert_eq!(&got, b"ping");
    std::io::Write::write_all(&mut server, b"pong").expect("server write");
    assert_eq!(f.posix("Ez8xjo9UF4E", vec![client, 0x1500, 4, 0x40]), Ok(4));
    assert_eq!(f.get(0x1500, 4), b"pong");
    // SO_RCVTIMEO (1.5 s) reads back as the timeval given; TCP_NODELAY as an int.
    let timeval = [1, 0, 0, 0, 0, 0, 0, 0, 0x20, 0xa1, 0x07, 0, 0, 0, 0, 0];
    f.put(0x1600, &timeval);
    let set = vec![client, 0xffff, 0x1006, 0x1600, 16];
    assert_eq!(f.posix("fFxGkxF2bVo", set), Ok(0));
    f.put(0x1620, &16u32.to_le_bytes());
    let get = vec![client, 0xffff, 0x1006, 0x1610, 0x1620];
    assert_eq!(f.posix("6O8EwYOgH9Y", get), Ok(0));
    assert_eq!(f.get(0x1610, 16), timeval.to_vec());
    f.put(0x1600, &1u32.to_le_bytes());
    assert_eq!(f.posix("fFxGkxF2bVo", vec![client, 6, 1, 0x1600, 4]), Ok(0));
    f.put(0x1620, &4u32.to_le_bytes());
    let get = vec![client, 6, 1, 0x1610, 0x1620];
    assert_eq!(f.posix("6O8EwYOgH9Y", get), Ok(0));
    assert_ne!(f.word(0x1610), 0);
    let lowat = vec![client, 0xffff, 0x1003, 0x1600, 4];
    let error = f.call(POSIX, "fFxGkxF2bVo", lowat).expect_err("lowat");
    assert!(error.to_string().contains("option 0x1003"), "{error}");
    assert_eq!(f.posix("TUuiYS2kE8s", vec![client, 2]), Ok(0));
}
