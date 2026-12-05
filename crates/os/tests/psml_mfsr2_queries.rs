#![allow(clippy::expect_used)]

//! libScePsml's MFSR2 on a base PS5: Init is UNSUPPORTED_CONSOLE, every other call
//! NOT_INITIALIZED, and nothing is written (rps5e `psml.rs`).

#[allow(dead_code)]
mod support;

use support::{fixture_memory, fixture_registry, query};

const CALLS: [&str; 8] = [
    "1ic5q-kdOsc",
    "gMduXCLYrNg",
    "0GAw7SmkwII",
    "5z2gBlqxJ+0",
    "m9JLPc3wOQw",
    "lrJwpLjKXRc",
    "ZLL31lzzxr4",
    "Kyy1baXgaVU",
];

#[test]
fn a_base_console_has_no_mfsr2() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    let call = |nid, integers| query(&registry, "libScePsml_mfsr2", nid, integers, &memory);
    memory.lock().expect("memory").fill(0x5a);
    let before = memory.lock().expect("memory").clone();
    assert_eq!(call("o+NM86gEwFE", vec![]), 0x8a8a_0012);
    for nid in CALLS {
        assert_eq!(
            call(nid, vec![0x1000, 0x1040, 0x1080]),
            0x8a8a_0001,
            "{nid}"
        );
    }
    assert_eq!(*memory.lock().expect("memory"), before);
}
