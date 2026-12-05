#![allow(clippy::expect_used)]

//! libSceTextToSpeech2 with no speech engine (AnyPS5 `Export.cpp`): every call answers
//! EOPNOTSUPP, and a status query writes nothing.

#[allow(dead_code)]
mod support;

use support::{fixture_memory, fixture_registry, query, vec_memory};

const NOT_SUPPORTED: u64 = 0x8002_002d;

#[test]
fn every_call_says_there_is_no_speech() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    vec_memory::write(&memory, 0x1000, &[0xaa; 4]).expect("status");
    let call = |nid, integers| query(&registry, "libSceTextToSpeech2", nid, integers, &memory);
    for nid in [
        "UOjiprYwVNw",
        "X0HZNbSiqyg",
        "8ntsRd07EQA",
        "2jiIxUmcsGo",
        "08JSg9p6bgQ",
        "t4e879M-cSw",
        "SoWHuVW0gpU",
    ] {
        assert_eq!(call(nid, vec![0x1000]), NOT_SUPPORTED, "{nid}");
    }
    let mut status = [0; 4];
    vec_memory::read(&memory, 0x1000, &mut status).expect("status");
    assert_eq!(status, [0xaa; 4]);
}
