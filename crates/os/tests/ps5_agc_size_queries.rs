#![allow(clippy::expect_used)]

//! The AGC measure functions GTA VI imports answer their packets' bytes.

mod support;

use support::{fixture_memory, fixture_registry, query};

#[test]
fn each_measure_answers_its_packets_bytes() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    let size = |nid: &str, args: Vec<u64>| query(&registry, "libSceAgc", nid, args, &memory);
    let words = [
        ("+u6dKSLWM2o", 2),
        ("-vnlTPPXPrw", 8),
        ("ewobAQeMo5k", 8),
        ("QIXCsbipds0", 2),
        ("0ZOG0jc9nRg", 2),
        ("VEGu4dixjUg", 4),
        ("b-oySn+G2tE", 4),
        ("ou16V5hh5sg", 5),
        ("ozKzBP4aki4", 5),
        ("oz6zQq1JwCE", 9),
        ("da1Sm8-QDoU", 9),
        ("hL7C0IRpWZI", 8),
        ("Y-5vneiBtzk", 2),
    ];
    for (nid, words) in words {
        assert_eq!(size(nid, vec![0x38]), words * 4, "{nid}");
    }
    // a graphics event write takes an address for the events 0x38 and 0x39 only
    for (event, words) in [(0x38, 4), (0x39, 4), (0x3a, 2), (0x16, 2), (0x138, 4)] {
        assert_eq!(
            size("C4l9fB17t8w", vec![event]),
            words * 4,
            "event {event:#x}"
        );
    }
}
