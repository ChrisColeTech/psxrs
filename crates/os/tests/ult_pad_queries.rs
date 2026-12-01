#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod support;

use std::sync::{Arc, Mutex};

use support::{fixture_memory, fixture_registry, query, vec_memory};

fn word(memory: &Arc<Mutex<Vec<u8>>>, address: u64) -> u64 {
    let mut bytes = [0u8; 8];
    vec_memory::read(memory, address, &mut bytes).expect("word");
    u64::from_le_bytes(bytes)
}

/// The ulthread runtime's size rule and its object checks (the thread calls need a backend).
#[test]
fn ult_runtime_sizes_and_states() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x2000);
    let ult = |nid: &str, args: Vec<u64>| query(&registry, "libSceUlt", nid, args, &memory);
    assert_eq!(ult("hZIg1EWGsHM", vec![]), 0);
    assert_eq!(
        ult("grs2pbc2awM", vec![0x40, 3]),
        0x40 * 256 + 3 * 16 * 1024
    );
    assert_eq!(ult("jw9FkZBXo-g", vec![0, 0, 0x40, 3]), 0x8081_0001);
    vec_memory::write(&memory, 0x1000, &[0xff; 16]).expect("fill");
    assert_eq!(ult("jw9FkZBXo-g", vec![0x1000, 0, 0x40, 3]), 0);
    assert_eq!(word(&memory, 0x1000), 0, "the runtime object is cleared");
    assert_eq!(ult("vIuen2qlRmo", vec![0x1004]), 0x8081_0002);
    assert_eq!(ult("vIuen2qlRmo", vec![0]), 0x8081_0001);
    assert_eq!(ult("gCeAI57LGgI", vec![0x1800, 0]), 0x8081_0006);
    assert_eq!(ult("-gxcs521SvA", vec![0x1800]), 0x8081_0006);
    assert_eq!(ult("-gxcs521SvA", vec![0x1000]), 0);
    assert_eq!(ult("-gxcs521SvA", vec![0x1000]), 0x8081_0006);
}
