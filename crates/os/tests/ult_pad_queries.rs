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

/// A pad port opens after init and reads as a pad that is not connected.
#[test]
fn pad_port_reads_not_connected() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x200);
    let pad = |nid: &str, args: Vec<u64>| query(&registry, "libScePad", nid, args, &memory);
    assert_eq!(pad("xk0AcarP3V4", vec![1, 0, 0, 0]), 0x8092_0005);
    assert_eq!(pad("hv1luiJrqQM", vec![]), 0);
    assert_eq!(pad("xk0AcarP3V4", vec![0xffff_ffff, 0, 0, 0]), 0x8092_0008);
    assert_eq!(pad("xk0AcarP3V4", vec![1, 3, 0, 0]), 0x8092_0007);
    assert_eq!(pad("YndgXqQVV7c", vec![1, 0x1000]), 0x8092_0003);
    assert_eq!(pad("xk0AcarP3V4", vec![1, 0, 0, 0]), 1);
    vec_memory::write(&memory, 0x1000, &[0xff; 120]).expect("fill");
    assert_eq!(pad("YndgXqQVV7c", vec![1, 0x1000]), 0);
    assert_eq!(
        word(&memory, 0x1000),
        0x8080_8080_0000_0000,
        "no buttons, centred sticks"
    );
    let data = memory.lock().expect("m")[..120].to_vec();
    assert_eq!(data[76], 0, "not connected");
    assert_eq!(data[24..28], 1.0f32.to_le_bytes(), "identity orientation");
    assert_eq!(pad("gjP9-KQzoUk", vec![1, 0x1080]), 0);
    assert_eq!(word(&memory, 0x1080) >> 32, 1920 | 950 << 16);
    assert_eq!(
        memory.lock().expect("m")[0x8c],
        0,
        "information: not connected"
    );
    assert_eq!(pad("clVvL4ZDntw", vec![1, 1]), 0);
    assert_eq!(pad("clVvL4ZDntw", vec![2, 1]), 0x8092_0003);
    assert_eq!(pad("6ncge5+l5Qs", vec![1]), 0);
    assert_eq!(pad("YndgXqQVV7c", vec![1, 0x1000]), 0x8092_0003);
}
