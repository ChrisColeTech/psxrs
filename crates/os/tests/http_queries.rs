#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use support::{fixture_memory, fixture_registry, query};

const SSL: &str = "libSceSsl";
const HTTP: &str = "libSceHttp";
const INVALID_ID: u64 = 0x8043_1100;
const INVALID_VALUE: u64 = 0x8043_11fe;
const OUT_OF_MEMORY: u64 = 0x8043_1022;
const BEFORE_SEND: u64 = 0x8043_1065;
const TIMEOUT: u64 = 0x8043_1068;

fn text(memory: &Arc<Mutex<Vec<u8>>>, offset: usize, value: &str) {
    let mut memory = memory.lock().expect("memory");
    memory[offset..offset + value.len()].copy_from_slice(value.as_bytes());
    memory[offset + value.len()] = 0;
}

fn word(memory: &Arc<Mutex<Vec<u8>>>, offset: usize) -> u32 {
    let memory = memory.lock().expect("memory");
    u32::from_le_bytes(memory[offset..offset + 4].try_into().expect("four bytes"))
}

/// An SSL context is an object: ids are 0x20000 plus a slot handed out in rotation, there
/// are thirty-two, and an ended one is gone.
#[test]
fn ssl_contexts_are_kept() {
    let registry = fixture_registry();
    let memory = fixture_memory(16);
    let init = |size: u64| query(&registry, SSL, "hdpVEUDFW3s", vec![size], &memory);
    let term = |id: u64| query(&registry, SSL, "0K1yQ6Lv-Yc", vec![id], &memory);
    assert_eq!(init(0), 0x8002_0016);
    assert_eq!(init(0x4_0000), 0x2_0000);
    assert_eq!(term(0x2_0000), 0);
    assert_eq!(term(0x2_0000), 0x8095_f006);
    assert_eq!(term(0), 0x8095_f006);
    assert_eq!(term(0x3_0000), 0x8095_f006);
    // The ended slot is not the next one made.
    assert_eq!(init(0x4_0000), 0x2_0001);
    for slot in 2..32 {
        assert_eq!(init(0x1000), 0x2_0000 + slot);
    }
    assert_eq!(init(0x1000), 0x2_0000);
    assert_eq!(init(0x1000), 0x8095_f008);
}

/// The whole chain a title builds, offline: a context needs a live pool and SSL context;
/// templates, connections and requests are made under a live parent; a sent request times
/// out and the response calls say so with cleared outputs; deleted ids are invalid.
#[test]
fn http_objects_work_and_a_request_times_out() {
    let registry = fixture_registry();
    let memory = fixture_memory(512);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, HTTP, nid, integers, &memory);
    let pool = query(
        &registry,
        "libSceNet",
        "dgJBaeJnGpo",
        vec![0, 0x4000, 0],
        &memory,
    );
    let ssl = query(&registry, SSL, "hdpVEUDFW3s", vec![0x4_0000], &memory);
    text(&memory, 0, "psxrs-test/1.0");
    text(&memory, 0x20, "example.invalid");
    text(&memory, 0x40, "https");
    text(&memory, 0x60, "https://example.invalid/ranking");
    text(&memory, 0xa0, "");

    const INIT: &str = "A9cVMUtEp4Y";
    assert_eq!(call(INIT, vec![pool, ssl, 0]), INVALID_VALUE);
    assert_eq!(call(INIT, vec![pool + 1, ssl, 0x1_0000]), OUT_OF_MEMORY);
    assert_eq!(call(INIT, vec![pool, ssl + 1, 0x1_0000]), OUT_OF_MEMORY);
    let context = call(INIT, vec![pool, ssl, 0x1_0000]);
    assert_eq!(context, 0x1_0000);

    const TEMPLATE: &str = "0gYjPTR-6cY";
    assert_eq!(
        call(TEMPLATE, vec![context + 1, 0x1000, 1, 1]),
        OUT_OF_MEMORY
    );
    let template = call(TEMPLATE, vec![context, 0x1000, 1, 1]);
    assert_eq!(template, 0x3_0000);

    const CONNECTION: &str = "Kiwv9r4IZCc";
    const CONNECTION_URL: &str = "qgxDBjorUxs";
    assert_eq!(
        call(CONNECTION, vec![template, 0, 0x1040, 443, 1]),
        INVALID_VALUE
    );
    assert_eq!(
        call(CONNECTION, vec![template, 0x1020, 0, 443, 1]),
        INVALID_VALUE
    );
    assert_eq!(
        call(CONNECTION, vec![template, 0x9000, 0x1040, 443, 1]),
        0x8002_000e
    );
    assert_eq!(
        call(CONNECTION, vec![context, 0x1020, 0x1040, 443, 1]),
        OUT_OF_MEMORY
    );
    let connection = call(CONNECTION, vec![template, 0x1020, 0x1040, 443, 1]);
    assert_eq!(connection, 0x4_0000);
    assert_eq!(call(CONNECTION_URL, vec![template, 0, 1]), 0x8043_3060);
    assert_eq!(call(CONNECTION_URL, vec![template, 0x10a0, 1]), 0x8043_3060);
    assert_eq!(call(CONNECTION_URL, vec![template, 0x1060, 1]), 0x4_0001);

    const REQUEST: &str = "Aeu5wVKkF9w";
    assert_eq!(call(REQUEST, vec![connection, 8, 0x1060, 0]), 0x8043_106b);
    assert_eq!(call(REQUEST, vec![connection, 0, 0, 0]), INVALID_VALUE);
    assert_eq!(call(REQUEST, vec![connection, 0, 0x10a0, 0]), OUT_OF_MEMORY);
    assert_eq!(call(REQUEST, vec![template, 0, 0x1060, 0]), OUT_OF_MEMORY);
    let request = call(REQUEST, vec![connection, 0, 0x1060, 0]);
    assert_eq!(request, 0x5_0000);

    const STATUS: &str = "0a2TBNfE3BU";
    const LENGTH: &str = "yuO2H2Uvnos";
    const READ: &str = "P5pdoykPYTk";
    memory.lock().expect("memory")[0x100..0x120].fill(0xee);
    assert_eq!(call(STATUS, vec![request, 0]), INVALID_VALUE);
    assert_eq!(call(STATUS, vec![request, 0x1100]), BEFORE_SEND);
    assert_eq!(word(&memory, 0x100), 0);
    assert_eq!(call(READ, vec![request, 0x1110, 16]), BEFORE_SEND);
    assert_eq!(call("1e2BNwI-XzE", vec![connection, 0, 0]), INVALID_ID);
    assert_eq!(call("1e2BNwI-XzE", vec![request, 0, 0]), TIMEOUT);
    assert_eq!(call(STATUS, vec![request, 0x1104]), TIMEOUT);
    assert_eq!(word(&memory, 0x104), 0);
    assert_eq!(call(LENGTH, vec![request, 0, 0x1110]), INVALID_VALUE);
    assert_eq!(call(LENGTH, vec![request + 1, 0x1108, 0x1110]), INVALID_ID);
    assert_eq!((word(&memory, 0x108), word(&memory, 0x110)), (0, 0));
    assert_eq!(call(LENGTH, vec![request, 0x1108, 0x1110]), TIMEOUT);
    assert_eq!(word(&memory, 0x108), u32::MAX);
    assert_eq!((word(&memory, 0x110), word(&memory, 0x114)), (0, 0));
    assert_eq!(call(READ, vec![request, 0, 16]), INVALID_VALUE);
    assert_eq!(call(READ, vec![request, 0x1118, 8]), TIMEOUT);
    assert_eq!(word(&memory, 0x118), 0xeeee_eeee, "no body is written");

    assert_eq!(call("qe7oZ+v4PWA", vec![request]), 0);
    assert_eq!(call("qe7oZ+v4PWA", vec![request]), INVALID_ID);
    assert_eq!(call(STATUS, vec![request, 0x1100]), INVALID_ID);
    assert_eq!(call("P6A3ytpsiYc", vec![template]), INVALID_ID);
    assert_eq!(call("P6A3ytpsiYc", vec![connection]), 0);
    assert_eq!(call("4I8vEpuEhZ8", vec![template]), 0);
    assert_eq!(
        call(CONNECTION_URL, vec![template, 0x1060, 1]),
        OUT_OF_MEMORY
    );
    // With the last context every object goes: the second connection's id is dead.
    let later = call(TEMPLATE, vec![context, 0x1000, 1, 1]);
    assert_eq!(later, 0x3_0000);
    assert_eq!(call("Ik-KpLTlf7Q", vec![context]), 0);
    assert_eq!(call("Ik-KpLTlf7Q", vec![context]), INVALID_ID);
    assert_eq!(call("P6A3ytpsiYc", vec![0x4_0001]), INVALID_ID);
    assert_eq!(call("4I8vEpuEhZ8", vec![later]), INVALID_ID);
}
