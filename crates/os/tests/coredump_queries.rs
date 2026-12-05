#![allow(clippy::expect_used)]

//! libSceCoredump outside a core dump (AnyPS5 `Coredump.cpp`, rps5e `misc_services.rs`): one
//! handler a process, the handler-only calls NOT_IN_COREDUMP_HANDLER, the argument checks.

#[allow(dead_code)]
mod support;

use support::{fixture_memory, fixture_registry, query, vec_memory};

const REGISTER: &str = "8zLSfEfW5AU";
const UNREGISTER: &str = "fFkhOgztiCA";
const DATA_TYPE: &str = "Uxqkdta7wEg";
const WRITE_DATA: &str = "Dbbkj6YHWdo";
const ATTACH: &str = "DoKHmUw1yiQ";
const STRING: &str = "32KQRUK13kI";
const TEXT: &str = "dei8oUx6DbU";
const INVALID: u64 = 0x8118_0000;
const NOT_IN_HANDLER: u64 = 0x8118_0003;

#[test]
fn a_handler_is_kept_and_the_handler_calls_answer_outside_one() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    let call = |nid, integers| query(&registry, "libSceCoredump", nid, integers, &memory);
    assert_eq!(call(UNREGISTER, vec![]), 0x8118_0001);
    assert_eq!(call(REGISTER, vec![0, 0x4000, 0]), INVALID);
    assert_eq!(call(REGISTER, vec![0x4000, 0x3fff, 0]), INVALID);
    assert_eq!(call(REGISTER, vec![0x4000, 0x2000_0000, 0]), INVALID);
    assert_eq!(call(REGISTER, vec![0x4000, 0x4000, 7]), 0);
    assert_eq!(call(REGISTER, vec![0x5000, 0x4000, 7]), 0x8118_0002);
    assert_eq!(call(UNREGISTER, vec![]), 0);
    assert_eq!(call(DATA_TYPE, vec![3]), 0);
    assert_eq!(call(WRITE_DATA, vec![0x1000, 8]), NOT_IN_HANDLER);
    assert_eq!(call(WRITE_DATA, vec![0, 8]), INVALID);
    assert_eq!(call(ATTACH, vec![0, 0x1000, 8]), NOT_IN_HANDLER);
    assert_eq!(
        call(ATTACH, vec![0, 0x1000, u64::MAX]),
        0,
        "a negative size"
    );
    assert_eq!(call(STRING, vec![15, 0x1000, 256]), 0);
    assert_eq!(call(STRING, vec![16, 0x1000, 0]), INVALID);
    assert_eq!(call(STRING, vec![0, 0, 0]), INVALID);
    vec_memory::write(&memory, 0x1000, b"line\n").expect("text");
    assert_eq!(call(TEXT, vec![0x1000, 5]), 0);
}
