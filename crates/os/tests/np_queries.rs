#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use support::{fixture_memory, fixture_registry, query};

const NP: &str = "libSceNpManager";
const CREATE_ASYNC: &str = "eiqMCt9UshI";
const DELETE: &str = "S7QTn72PrDw";
const ABORT: &str = "OzKvTvg3ZYU";
const POLL: &str = "uqcPJLWL08M";
const WAIT: &str = "jyi5p9XWUSs";
const AVAILABILITY: &str = "8Z2Jc5GvGDI";
const PLUS: &str = "r6MyYJkryz8";
const PARENTAL: &str = "m9L3O6yst-U";
const USER: u64 = 0x1000_0000;
const INVALID_ARGUMENT: u64 = 0x8055_0003;
const SIGNED_OUT: u64 = 0x8055_0006;
const NOT_FOUND: u64 = 0x8055_0014;
const INVALID_ID: u64 = 0x8055_0015;

type Memory = Arc<Mutex<Vec<u8>>>;

fn word(memory: &Memory, offset: usize) -> u32 {
    let memory = memory.lock().expect("memory");
    u32::from_le_bytes(memory[offset..offset + 4].try_into().expect("four bytes"))
}

fn put(memory: &Memory, offset: usize, value: u64) {
    memory.lock().expect("memory")[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

/// A request is an object: ids from 0x20000001, the lowest free one first, thirty-two at
/// most; one that was never used has no result, and a deleted one is gone.
#[test]
fn requests_are_objects_with_ids_and_a_limit() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, NP, nid, integers, &memory);
    put(&memory, 0, 24);
    put(&memory, 0x20, 16);

    assert_eq!(call(CREATE_ASYNC, vec![0]), INVALID_ARGUMENT);
    assert_eq!(call(CREATE_ASYNC, vec![0x1020]), 0x8055_0011);
    assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x2000_0001);
    assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x2000_0002);
    assert_eq!(call(POLL, vec![0x2000_0001, 0]), INVALID_ARGUMENT);
    assert_eq!(call(POLL, vec![0x2000_0001, 0x1040]), INVALID_ID);
    assert_eq!(call(POLL, vec![0x2000_0003, 0x1040]), NOT_FOUND);
    assert_eq!(call(POLL, vec![0x2000_0000, 0x1040]), NOT_FOUND);
    assert_eq!(call(DELETE, vec![0x2000_0001]), 0);
    assert_eq!(call(DELETE, vec![0x2000_0001]), NOT_FOUND);
    assert_eq!(call(ABORT, vec![0x2000_0001]), NOT_FOUND);
    assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x2000_0001);
    for id in 3..=32 {
        assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x2000_0000 + id);
    }
    assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x8055_0013);
    assert_eq!(call(DELETE, vec![0x2000_0020]), 0);
    assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x2000_0020);
}

/// Each question to the network uses up its request and completes as signed out: the call
/// answers 0 for an asynchronous request and the poll (or wait) hands the code over; a
/// second use is refused, an aborted request says so, and arguments are checked first.
#[test]
fn a_signed_out_user_gets_signed_out_through_the_poll() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, NP, nid, integers, &memory);
    put(&memory, 0, 24);
    let request = || call(CREATE_ASYNC, vec![0x1000]);
    // The Plus parameter at 0x1040: its size, the user, and the feature asked about.
    put(&memory, 0x40, 56);
    put(&memory, 0x48, USER);
    put(&memory, 0x50, 1);
    memory.lock().expect("memory")[0x80..0x90].fill(0xee);

    let first = request();
    assert_eq!(call(AVAILABILITY, vec![first, USER]), 0);
    assert_eq!(call(POLL, vec![first, 0x1080]), 0);
    assert_eq!(u64::from(word(&memory, 0x80)), SIGNED_OUT);
    assert_eq!(word(&memory, 0x84), 0xeeee_eeee);
    assert_eq!(call(AVAILABILITY, vec![first, USER]), INVALID_ARGUMENT);
    assert_eq!(call(WAIT, vec![first, 0x1084]), 0);
    assert_eq!(u64::from(word(&memory, 0x84)), INVALID_ARGUMENT);
    assert_eq!(call(AVAILABILITY, vec![0x2000_0009, USER]), NOT_FOUND);

    let plus = request();
    assert_eq!(call(PLUS, vec![0, 0x1040, 0x1090]), INVALID_ARGUMENT);
    assert_eq!(call(PLUS, vec![plus, 0, 0x1090]), INVALID_ARGUMENT);
    assert_eq!(call(PLUS, vec![plus, 0x1040, 0]), INVALID_ARGUMENT);
    put(&memory, 0x50, 4);
    assert_eq!(call(PLUS, vec![plus, 0x1040, 0x1090]), INVALID_ARGUMENT);
    put(&memory, 0x40, 48);
    assert_eq!(call(PLUS, vec![plus, 0x1040, 0x1090]), 0x8055_0011);
    put(&memory, 0x40, 56);
    put(&memory, 0x50, 3);
    // None of the refusals used the request up.
    assert_eq!(call(POLL, vec![plus, 0x1080]), INVALID_ID);
    assert_eq!(call(PLUS, vec![plus, 0x1040, 0x1090]), 0);
    assert_eq!(call(POLL, vec![plus, 0x1080]), 0);
    assert_eq!(u64::from(word(&memory, 0x80)), SIGNED_OUT);
    assert_eq!(word(&memory, 0x90), 0, "the Plus result is not written");

    let parental = request();
    assert_eq!(
        call(PARENTAL, vec![parental, USER, 0, 0x10a0]),
        INVALID_ARGUMENT
    );
    assert_eq!(
        call(PARENTAL, vec![parental, USER, 0x1098, 0]),
        INVALID_ARGUMENT
    );
    assert_eq!(call(ABORT, vec![parental]), 0);
    assert_eq!(
        call(PARENTAL, vec![parental, USER, 0x1098, 0x10a0]),
        0x8055_0012
    );
    assert_eq!(call(POLL, vec![parental, 0x1080]), 0);
    assert_eq!(word(&memory, 0x80), 0x8055_0012);
    // Aborting a completed request changes nothing.
    assert_eq!(call(ABORT, vec![first]), 0);
    assert_eq!(call(POLL, vec![first, 0x1080]), 0);
    assert_eq!(u64::from(word(&memory, 0x80)), INVALID_ARGUMENT);
}

/// The account's ids are cleared and answered `SIGNED_OUT`.
#[test]
fn account_ids_are_cleared_and_signed_out() {
    let registry = fixture_registry();
    let memory = fixture_memory(128);
    memory.lock().expect("memory").fill(0xff);
    let call = |nid: &str, out: u64| query(&registry, NP, nid, vec![USER, out], &memory);
    assert_eq!(call("p-o74CnoNzY", 0), INVALID_ARGUMENT);
    assert_eq!(call("p-o74CnoNzY", 0x9000), 0x8002_000e);
    assert_eq!(call("p-o74CnoNzY", 0x1008), SIGNED_OUT);
    assert_eq!(call("rbknaUjpqWo", 0), INVALID_ARGUMENT);
    assert_eq!(call("rbknaUjpqWo", 0x1040), SIGNED_OUT);
    let memory = memory.lock().expect("memory");
    assert!(memory[0x08..0x2c].iter().all(|byte| *byte == 0));
    assert!(memory[0x40..0x48].iter().all(|byte| *byte == 0));
    assert_eq!(
        (memory[0x07], memory[0x2c], memory[0x48]),
        (0xff, 0xff, 0xff)
    );
}

/// libSceNpMatching2 starts and ends, hands out context ids 1 to 10 in rotation with the
/// `A` flag, and a context never starts: the start's name lookup times out and what needs
/// a started context says it is not.
#[test]
fn matching_contexts_exist_and_never_start() {
    const M2: &str = "libSceNpMatching2";
    const NOT_INITIALIZED: u64 = 0x8055_0c03;
    const CREATE: &str = "ajvzc8e2upo";
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, M2, nid, integers, &memory);
    let half = |offset: usize| word(&memory, offset) & 0xffff;
    put(&memory, 0x20, 0x30);
    put(&memory, 0x48, 0x10);

    assert_eq!(call(CREATE, vec![0x1040, 0x1080]), NOT_INITIALIZED);
    assert_eq!(call("7vjNQ6Z1op0", vec![0x101, 0]), NOT_INITIALIZED);
    assert_eq!(call("Mqp3lJ+sjy4", vec![]), NOT_INITIALIZED);
    assert_eq!(call("10t3e5+JPnU", vec![0]), 0x8055_0c0a);
    assert_eq!(call("10t3e5+JPnU", vec![0x1040]), 0x8055_0c0a);
    assert_eq!(call("10t3e5+JPnU", vec![0x1000]), 0);
    assert_eq!(call("10t3e5+JPnU", vec![0x1000]), 0x8055_0c02);

    assert_eq!(call(CREATE, vec![0, 0x1080]), 0x8055_0c0a);
    assert_eq!(call(CREATE, vec![0x1040, 0]), 0x8055_0c0a);
    assert_eq!(call(CREATE, vec![0x1000, 0x1080]), 0x8055_0c0a);
    assert_eq!(call(CREATE, vec![0x1040, 0x1080]), 0);
    assert_eq!(half(0x80), 0x101);
    assert_eq!(call("fQQfP87I7hs", vec![0x5000, 0]), 0);
    assert_eq!(call("p+2EnxmaAMM", vec![0x101, 0x5000, 0]), 0);
    assert_eq!(call("0UMeWRGnZKA", vec![0x102, 0x5000, 0]), 0x8055_0c0b);
    assert_eq!(call("7vjNQ6Z1op0", vec![0x101, 0]), 0x8041_01e2);
    assert_eq!(call("-f6M4caNe8k", vec![0x101]), 0x8055_0c08);
    assert_eq!(call("-f6M4caNe8k", vec![0x102]), 0x8055_0c0b);
    assert_eq!(call("LhCPctIICxQ", vec![0x101, 0]), 0x8055_0c0a);
    assert_eq!(call("LhCPctIICxQ", vec![0x101, 0x1090]), 0x8055_0c08);
    assert_eq!(call("LhCPctIICxQ", vec![0x102, 0x1090]), 0x8055_0c06);

    // Requests: the request and id pointers, the leading id, then the context.
    const WORLDS: &str = "rJNPJqDCpiI";
    const LEAVE: &str = "BD6kfx442Do";
    assert_eq!(call(WORLDS, vec![0x101, 0, 0, 0x10a0]), 0x8055_0c0a);
    assert_eq!(call(WORLDS, vec![0x101, 0x1060, 0, 0x10a0]), 0x8055_0c0c);
    assert_eq!(call(LEAVE, vec![0x101, 0x1060, 0, 0x10a0]), 0x8055_0c0f);
    put(&memory, 0x60, 7);
    assert_eq!(call(WORLDS, vec![0x102, 0x1060, 0, 0x10a0]), 0x8055_0c06);
    assert_eq!(call(LEAVE, vec![0x101, 0x1060, 0, 0x10a0]), 0x8055_0c3a);
    memory.lock().expect("memory")[0xb0..0xb4].fill(0xee);
    let status = |context: u64| call("tHD5FPFXtu4", vec![context, 7, 1, 0x10b0, 0, 0]);
    assert_eq!(status(0x102), 0x8055_0c0b);
    assert_eq!(status(0x101), 0);
    assert_eq!(word(&memory, 0xb0), 0);

    // Ids rotate: a destroyed id is not the next one made; ten contexts at most.
    assert_eq!(call("Nz-ZE7ur32I", vec![0x101]), 0);
    assert_eq!(call("Nz-ZE7ur32I", vec![0x101]), 0x8055_0c0b);
    for id in 2..=10 {
        assert_eq!(call(CREATE, vec![0x1040, 0x1080]), 0);
        assert_eq!(u64::from(half(0x80)), 0x100 + id);
    }
    assert_eq!(call(CREATE, vec![0x1040, 0x1080]), 0);
    assert_eq!(half(0x80), 0x101);
    assert_eq!(call(CREATE, vec![0x1040, 0x1080]), 0x8055_0c04);
    assert_eq!(call("Mqp3lJ+sjy4", vec![]), 0);
    assert_eq!(call("-f6M4caNe8k", vec![0x101]), NOT_INITIALIZED);
}
