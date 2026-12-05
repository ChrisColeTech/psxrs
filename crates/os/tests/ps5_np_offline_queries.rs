#![allow(clippy::expect_used)]

//! NP libraries with no network service behind them (AnyPS5, rps5e): GameIntent receives no
//! intent.

#[allow(dead_code)]
mod support;

use support::{fixture_memory, fixture_registry, query, vec_memory};

const INTENT: &str = "libSceNpGameIntent";

#[test]
fn no_game_intent_is_ever_received() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x4200));
    let call = |nid, integers| query(&registry, INTENT, nid, integers, &memory);
    let (receive, property) = ("jEIXUAr9XE8", "rPl0INNc-M8");
    assert_eq!(call(receive, vec![0x1000]), 0x8055_3802);
    assert_eq!(call("m87BHxt-H60", vec![0]), 0x8055_3804);
    assert_eq!(call("m87BHxt-H60", vec![0x1000]), 0);
    assert_eq!(call(receive, vec![0x1000]), 0x8055_3804, "size not set");
    vec_memory::write(&memory, 0x1000, &0x4140u64.to_le_bytes()).expect("size");
    vec_memory::write(&memory, 0x1008, &[7; 0x200]).expect("stale info");
    assert_eq!(call(receive, vec![0x1000]), 0x8055_3806);
    let mut info = vec![0; 0x140];
    vec_memory::read(&memory, 0x1000, &mut info).expect("info");
    assert_eq!(&info[8..12], &(-1i32).to_le_bytes());
    assert!(info[0xc..0x2d].iter().all(|byte| *byte == 0));
    assert!(
        info[0x2d..0x134].iter().all(|byte| *byte == 7),
        "reserved kept"
    );
    vec_memory::write(&memory, 0x5000, b"key\0").expect("key");
    assert_eq!(call(property, vec![0x1000, 0x5000, 0x5010, 0]), 0x8055_3804);
    assert_eq!(call(property, vec![0x1000, 0x5003, 0x5010, 8]), 0x8055_3804);
    vec_memory::write(&memory, 0x5010, &[9]).expect("value");
    assert_eq!(call(property, vec![0x1000, 0x5000, 0x5010, 8]), 0x8055_3807);
    let mut value = [9];
    vec_memory::read(&memory, 0x5010, &mut value).expect("value");
    assert_eq!(value, [0]);
    assert_eq!(call("0HBYxYAjmf0", vec![]), 0);
    assert_eq!(call(property, vec![0x1000, 0x5000, 0x5010, 8]), 0x8055_3802);
}
