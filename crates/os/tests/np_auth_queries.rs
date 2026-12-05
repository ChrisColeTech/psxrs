#![allow(clippy::expect_used)]

//! libSceNpAuth signed out (rps5e `np_auth.rs`, AnyPS5 `Export.cpp`): requests made, used once
//! and deleted; the parameter checks; the poll's RUNNING, then SIGNED_OUT or ABORTED.

#[allow(dead_code)]
mod support;

use support::{fixture_memory, fixture_registry, query, vec_memory};

const CREATE: &str = "N+mr7GjTvr8";
const DELETE: &str = "H8wG9Bk-nPc";
const ABORT: &str = "cE7wIsqXdZ8";
const POLL: &str = "gjSyfzSsDcE";
const CODE: &str = "KI4dHLlTNl0";
const TOKEN: &str = "RdsFVsgSpZY";
const INVALID_ARGUMENT: u64 = 0x8055_0301;
const INVALID_SIZE: u64 = 0x8055_0302;
const ABORTED: u64 = 0x8055_0304;
const REQUEST_MAX: u64 = 0x8055_0305;
const REQUEST_NOT_FOUND: u64 = 0x8055_0306;
const SIGNED_OUT: u64 = 0x8055_0006;
const ASYNC: u64 = 0x1000;
const PARAM: u64 = 0x1020;
const OUT: u64 = 0x1080;
const RESULT: u64 = 0x10c0;

#[test]
fn requests_complete_signed_out_through_the_poll() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    let call = |nid, integers| query(&registry, "libSceNpAuth", nid, integers, &memory);
    let put = |address, bytes: &[u8]| vec_memory::write(&memory, address, bytes).expect("put");
    let result = || {
        let mut bytes = [0u8; 4];
        vec_memory::read(&memory, RESULT, &mut bytes).expect("result");
        u64::from(u32::from_le_bytes(bytes))
    };
    assert_eq!(call(CREATE, vec![0]), INVALID_ARGUMENT);
    put(ASYNC, &23u64.to_le_bytes());
    assert_eq!(call(CREATE, vec![ASYNC]), INVALID_SIZE);
    put(ASYNC, &24u64.to_le_bytes());
    let first = call(CREATE, vec![ASYNC]);
    assert_eq!(first, 0x1000_0001);
    // A token parameter: size, user id, client id, client secret, scope.
    let mut token = [0u8; 40];
    token[..8].copy_from_slice(&40u64.to_le_bytes());
    token[8..12].copy_from_slice(&0x1000_0000u32.to_le_bytes());
    for at in [16, 24, 32] {
        token[at..at + 8].copy_from_slice(&0x1100u64.to_le_bytes());
    }
    put(PARAM, &token);
    assert_eq!(
        call(POLL, vec![first, RESULT]),
        1,
        "running before the call"
    );
    assert_eq!(call(TOKEN, vec![first, PARAM, 0]), INVALID_ARGUMENT);
    assert_eq!(call(TOKEN, vec![0, PARAM, OUT]), INVALID_ARGUMENT);
    assert_eq!(call(TOKEN, vec![first + 1, PARAM, OUT]), REQUEST_NOT_FOUND);
    let before = memory.lock().expect("memory").clone();
    assert_eq!(call(TOKEN, vec![first, PARAM, OUT]), 0);
    assert_eq!(
        *memory.lock().expect("memory"),
        before,
        "no token is written"
    );
    assert_eq!(
        call(TOKEN, vec![first, PARAM, OUT]),
        INVALID_ARGUMENT,
        "used"
    );
    assert_eq!(
        call(POLL, vec![first, RESULT]),
        1,
        "the first poll after it"
    );
    assert_eq!(call(POLL, vec![first, RESULT]), 0);
    assert_eq!(
        result(),
        INVALID_ARGUMENT,
        "the second call's result is kept"
    );
    assert_eq!(call(DELETE, vec![first]), 0);
    assert_eq!(call(DELETE, vec![first]), REQUEST_NOT_FOUND);

    // A code parameter (32 bytes), on an aborted request; a user id of -1 is refused.
    let second = call(CREATE, vec![ASYNC]);
    assert_eq!(second, 0x1000_0001, "the lowest free slot");
    let mut code = [0u8; 32];
    code.copy_from_slice(&token[..32]);
    code[..8].copy_from_slice(&32u64.to_le_bytes());
    code[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    put(PARAM, &code);
    assert_eq!(call(CODE, vec![second, PARAM, OUT, 0]), INVALID_ARGUMENT);
    put(PARAM + 8, &0x1000_0000u32.to_le_bytes());
    assert_eq!(call(ABORT, vec![second]), 0);
    assert_eq!(call(CODE, vec![second, PARAM, OUT, 0]), 0);
    assert_eq!(call(POLL, vec![second, RESULT]), 1);
    assert_eq!(call(POLL, vec![second, RESULT]), 0);
    assert_eq!(result(), ABORTED);

    // Signed out without an abort.
    let third = call(CREATE, vec![ASYNC]);
    assert_eq!(call(CODE, vec![third, PARAM, OUT, 0]), 0);
    assert_eq!(call(POLL, vec![third, RESULT]), 1);
    assert_eq!(call(POLL, vec![third, RESULT]), 0);
    assert_eq!(result(), SIGNED_OUT);
    for _ in 2..16 {
        assert_ne!(call(CREATE, vec![ASYNC]), REQUEST_MAX);
    }
    assert_eq!(call(CREATE, vec![ASYNC]), REQUEST_MAX);
}
