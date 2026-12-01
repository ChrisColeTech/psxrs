#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use support::{fixture_memory, fixture_registry, query, vec_memory};

const WEB_API: &str = "libSceNpWebApi";
const USER: u64 = 0x1000_0000;
const INVALID_ARGUMENT: u64 = 0x8055_2902;
const LIB_CONTEXT_NOT_FOUND: u64 = 0x8055_2904;
const USER_CONTEXT_NOT_FOUND: u64 = 0x8055_2905;
const REQUEST_NOT_FOUND: u64 = 0x8055_2906;
const NOT_SIGNED_IN: u64 = 0x8055_2907;
const INIT: &str = "G3AnLNdRBjE";
const TERM: &str = "asz3TtIqGF8";
const CREATE_CONTEXT: &str = "zk6c65xoyO0";
const DELETE_CONTEXT: &str = "XUjdsSTTZ3U";
const CREATE_REQUEST: &str = "rdgs5Z1MyFw";
const DELETE_REQUEST: &str = "noQgleu+KLE";
const SET_TIMEOUT: &str = "qWcbJkBj1Lg";
const SEND: &str = "KjNeZ-29ysQ";
const READ: &str = "CQtPRSF6Ds8";
const CHECK_TIMEOUT: &str = "gVNNyxf-1Sg";
const PARSE_NP_ID: &str = "or0e885BlXo";

fn bytes(memory: &Arc<Mutex<Vec<u8>>>, address: u64, count: usize) -> Vec<u8> {
    let mut out = vec![0; count];
    vec_memory::read(memory, address, &mut out).expect("fixture read");
    out
}

/// A user context is an object under a library context, one per user, for the local user
/// only; its id is the library context's id over a counter.
#[test]
fn user_contexts_live_under_a_library_context() {
    let registry = fixture_registry();
    let memory = fixture_memory(16);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, WEB_API, nid, integers, &memory);
    // Burst's call before any library context: (1, the local user).
    assert_eq!(call(CREATE_CONTEXT, vec![1, USER]), 0x8055_2903);
    assert_eq!(call(INIT, vec![0x1_0000, 0x8000]), 1);
    assert_eq!(call(INIT, vec![0x1_0000, 0x8000]), 2);
    assert_eq!(call(CREATE_CONTEXT, vec![1, 0xffff_ffff]), INVALID_ARGUMENT);
    assert_eq!(call(CREATE_CONTEXT, vec![1, USER + 1]), 0x8096_0105);
    assert_eq!(call(CREATE_CONTEXT, vec![1, USER]), 0x1_0001);
    assert_eq!(call(CREATE_CONTEXT, vec![1, USER]), 0x8055_290a);
    assert_eq!(call(CREATE_CONTEXT, vec![2, USER]), 0x2_0002);
    assert_eq!(call(DELETE_CONTEXT, vec![0x3_0001]), LIB_CONTEXT_NOT_FOUND);
    assert_eq!(call(DELETE_CONTEXT, vec![0x1_0002]), USER_CONTEXT_NOT_FOUND);
    assert_eq!(call(DELETE_CONTEXT, vec![0x1_0001]), 0);
    assert_eq!(call(DELETE_CONTEXT, vec![0x1_0001]), USER_CONTEXT_NOT_FOUND);
    // The user may have a context again; the counter goes on.
    assert_eq!(call(CREATE_CONTEXT, vec![1, USER]), 0x1_0003);
    // A library context takes its user contexts with it.
    assert_eq!(call(TERM, vec![2]), 0);
    assert_eq!(call(DELETE_CONTEXT, vec![0x2_0002]), LIB_CONTEXT_NOT_FOUND);
}

/// A request is an object under a user context; its send finds the user signed out, and
/// there is never a response to read.
#[test]
fn a_sent_request_finds_the_user_signed_out() {
    const GROUP: u64 = 0x1000;
    const PATH: u64 = 0x1010;
    const CONTENT: u64 = 0x1020;
    const OUT: u64 = 0x1040;
    let registry = fixture_registry();
    let memory = fixture_memory(0x60);
    vec_memory::write(&memory, OUT, &[0xff; 16]).expect("fill");
    let call = |nid: &str, integers: Vec<u64>| query(&registry, WEB_API, nid, integers, &memory);
    let create = |context: u64, method: u64, content: u64, out: u64| {
        call(
            CREATE_REQUEST,
            vec![context, GROUP, PATH, method, content, out],
        )
    };
    assert_eq!(call(INIT, vec![0x1_0000, 0x8000]), 1);
    assert_eq!(call(CREATE_CONTEXT, vec![1, USER]), 0x1_0001);
    let context = 0x1_0001u64;

    assert_eq!(
        call(CREATE_REQUEST, vec![context, 0, PATH, 0, 0, OUT]),
        INVALID_ARGUMENT
    );
    assert_eq!(
        call(CREATE_REQUEST, vec![context, GROUP, 0, 0, 0, OUT]),
        INVALID_ARGUMENT
    );
    assert_eq!(create(context, 0, 0x9000, OUT), INVALID_ARGUMENT);
    // A content length with no content type.
    vec_memory::write(&memory, CONTENT, &5u64.to_le_bytes()).expect("content");
    assert_eq!(create(context, 1, CONTENT, OUT), 0x8055_2908);
    vec_memory::write(&memory, CONTENT + 8, &GROUP.to_le_bytes()).expect("content type");
    assert_eq!(create(context, 4, CONTENT, OUT), INVALID_ARGUMENT);
    assert_eq!(create(0x1_0002, 1, CONTENT, OUT), USER_CONTEXT_NOT_FOUND);
    assert_eq!(create(0x5_0001, 1, CONTENT, OUT), LIB_CONTEXT_NOT_FOUND);
    assert_eq!(bytes(&memory, OUT, 16), [0xff; 16], "no refusal writes");
    assert_eq!(create(context, 1, CONTENT, OUT), 0);
    let first = context << 32 | 1;
    assert_eq!(bytes(&memory, OUT, 8), first.to_le_bytes());
    assert_eq!(bytes(&memory, OUT + 8, 8), [0xff; 8]);
    assert_eq!(create(context, 3, 0, OUT + 8), 0);
    let second = context << 32 | 2;
    assert_eq!(bytes(&memory, OUT + 8, 8), second.to_le_bytes());
    // An id that cannot be written leaves no request behind.
    assert_eq!(create(context, 0, 0, 0x9000), INVALID_ARGUMENT);
    assert_eq!(
        call(DELETE_REQUEST, vec![context << 32 | 3]),
        REQUEST_NOT_FOUND
    );

    assert_eq!(
        call(SET_TIMEOUT, vec![context << 32 | 9, 1]),
        REQUEST_NOT_FOUND
    );
    assert_eq!(
        call(SEND, vec![context << 32 | 9, 0, 0, 0]),
        REQUEST_NOT_FOUND
    );
    assert_eq!(call(SEND, vec![first, 0, 0, 0]), NOT_SIGNED_IN);
    assert_eq!(call(READ, vec![first, 0, 16]), INVALID_ARGUMENT);
    assert_eq!(call(READ, vec![first, OUT, 0]), INVALID_ARGUMENT);
    assert_eq!(
        call(READ, vec![context << 32 | 9, OUT, 8]),
        REQUEST_NOT_FOUND
    );
    // No HTTP request stands behind it: libSceHttp's "invalid id".
    assert_eq!(call(READ, vec![first, OUT, 8]), 0x8043_1100);
    assert_eq!(
        bytes(&memory, OUT, 8),
        first.to_le_bytes(),
        "nothing is read"
    );

    // A request with a timeout runs out after its send; one that was never sent does not.
    assert_eq!(call(SET_TIMEOUT, vec![first, 1]), 0);
    assert_eq!(call(SET_TIMEOUT, vec![second, 1]), 0);
    assert_eq!(call(SEND, vec![first, 0, 0, 0]), NOT_SIGNED_IN);
    std::thread::sleep(std::time::Duration::from_millis(3));
    assert_eq!(call(CHECK_TIMEOUT, vec![]), 0);
    assert_eq!(call(READ, vec![first, OUT, 8]), 0x8055_2909);
    assert_eq!(call(READ, vec![second, OUT, 8]), 0x8043_1100);

    assert_eq!(call(DELETE_REQUEST, vec![first]), 0);
    assert_eq!(call(DELETE_REQUEST, vec![first]), REQUEST_NOT_FOUND);
    assert_eq!(call(DELETE_CONTEXT, vec![context]), 0);
    assert_eq!(call(DELETE_REQUEST, vec![second]), USER_CONTEXT_NOT_FOUND);
}

/// `handle@option` in base64 becomes the 36-byte id: the handle, the option without its
/// separators, and the first reserved byte set.
#[test]
fn an_np_id_is_parsed_from_its_json_text() {
    const TEXT: u64 = 0x1000;
    const OUT: u64 = 0x1040;
    let registry = fixture_registry();
    let memory = fixture_memory(0x80);
    let call = |integers: Vec<u64>| query(&registry, WEB_API, PARSE_NP_ID, integers, &memory);
    // "asuka_01@a8.us/ps4", padded.
    vec_memory::write(&memory, TEXT, b"YXN1a2FfMDFAYTgudXMvcHM0\0").expect("text");
    vec_memory::write(&memory, OUT, &[0xff; 40]).expect("fill");
    assert_eq!(call(vec![0, OUT]), 0x8055_0003);
    assert_eq!(call(vec![TEXT, 0x9000]), 0x8055_0003);
    assert_eq!(call(vec![TEXT, 0]), 0);
    assert_eq!(bytes(&memory, OUT, 4), [0xff; 4]);
    assert_eq!(call(vec![TEXT, OUT]), 0);
    let mut expected = [0u8; 36];
    expected[..8].copy_from_slice(b"asuka_01");
    expected[20..27].copy_from_slice(b"a8usps4");
    expected[28] = 1;
    assert_eq!(bytes(&memory, OUT, 36), expected);
    assert_eq!(bytes(&memory, OUT + 36, 4), [0xff; 4]);
    // No option, and padding that ends the text: "ab".
    vec_memory::write(&memory, TEXT, b"YWI=zz\0").expect("text");
    assert_eq!(call(vec![TEXT, OUT]), 0);
    let mut expected = [0u8; 36];
    expected[..2].copy_from_slice(b"ab");
    expected[28] = 1;
    assert_eq!(bytes(&memory, OUT, 36), expected);
}
