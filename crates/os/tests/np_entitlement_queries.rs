#![allow(clippy::expect_used)]

//! libSceNpEntitlementAccess, signed out with no add-on (AnyPS5 `Export.cpp`, rps5e
//! `np_entitlement.rs`): initialize once, the flags, no add-on, requests SIGNED_OUT.

#[allow(dead_code)]
mod support;

use support::{fixture_memory, fixture_registry, query, vec_memory};

const INITIALIZE: &str = "jO8DM8oyego";
const TRIALS: &str = "y7JD1gfwyfA";
const LIST: &str = "TFyU+KFBv54";
const INFO: &str = "xddD23+8TfQ";
const TRANSACTION: &str = "IQtb-TaIjSM";
const CONSUME: &str = "eOxGbG3sPb0";
const POLL: &str = "69u+XqsoNd0";
const ABORT: &str = "HFcQl9TMcFQ";
const DELETE: &str = "Z0eQj8m7XA8";
const NOT_INITIALIZED: u64 = 0x817d_0001;
const PARAMETER: u64 = 0x817d_0002;
const SIGNED_OUT: u64 = 0x8055_0006;
const INIT: u64 = 0x1000;
const BOOT: u64 = 0x1020;
const OUT: u64 = 0x1040;

#[test]
fn signed_out_with_the_full_game_and_no_add_on() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    let call = |nid, integers| {
        query(
            &registry,
            "libSceNpEntitlementAccess",
            nid,
            integers,
            &memory,
        )
    };
    assert_eq!(call(TRIALS, vec![OUT]), NOT_INITIALIZED);
    assert_eq!(call(CONSUME, vec![]), NOT_INITIALIZED);
    vec_memory::write(&memory, INIT, &[1]).expect("reserved");
    assert_eq!(
        call(INITIALIZE, vec![INIT, BOOT]),
        PARAMETER,
        "reserved bytes"
    );
    vec_memory::write(&memory, INIT, &[0]).expect("reserved");
    vec_memory::write(&memory, BOOT, &[0xff; 32]).expect("boot");
    assert_eq!(call(INITIALIZE, vec![0, BOOT]), PARAMETER);
    assert_eq!(call(INITIALIZE, vec![INIT, BOOT]), 0);
    let mut boot = [0xff; 32];
    vec_memory::read(&memory, BOOT, &mut boot).expect("boot");
    assert_eq!(boot, [0; 32], "the boot parameter is cleared");
    assert_eq!(call(INITIALIZE, vec![INIT, BOOT]), 0x817d_0003);
    vec_memory::write(&memory, OUT, &[0xff; 64]).expect("out");
    assert_eq!(call(TRIALS, vec![OUT]), 0);
    assert_eq!(call(LIST, vec![0, OUT + 4, 1, OUT]), 0);
    let mut out = [0xff; 32];
    vec_memory::read(&memory, OUT, &mut out).expect("list");
    assert_eq!(out, [0; 32], "no hits and a cleared record");
    vec_memory::write(&memory, OUT, b"ADDON0001\0").expect("label");
    assert_eq!(call(INFO, vec![0, OUT, OUT + 0x20]), 0x817d_0007);
    assert_eq!(call(TRANSACTION, vec![OUT]), SIGNED_OUT);
    assert_eq!(call(TRANSACTION, vec![0]), PARAMETER);
    assert_eq!(call(CONSUME, vec![]), SIGNED_OUT);
    assert_eq!(call(POLL, vec![1]), SIGNED_OUT);
    assert_eq!(call(ABORT, vec![1]), 0x817d_0015);
    assert_eq!(call(DELETE, vec![1]), 0x817d_0015);
}
