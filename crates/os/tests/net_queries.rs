#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

#[test]
fn net_ctl_get_info_validates_and_reports_not_connected_over_cleared_info() {
    let registry = fixture_registry();
    let memory = fixture_memory(512);
    let mut filled = memory.lock().expect("info memory");
    filled.iter_mut().for_each(|byte| *byte = 0xff);
    drop(filled);
    assert_eq!(
        query(
            &registry,
            "libSceNetCtl",
            "obuxdTiwkF8",
            vec![12, 0x1020],
            &memory
        ),
        0x8041_2108
    );
    assert!(
        memory.lock().expect("cleared memory")[0x20..0x120]
            .iter()
            .all(|byte| *byte == 0)
    );
    assert_eq!(
        query(
            &registry,
            "libSceNetCtl",
            "obuxdTiwkF8",
            vec![0, 0x1020],
            &memory
        ),
        0x8041_2106
    );
    assert_eq!(
        query(
            &registry,
            "libSceNetCtl",
            "obuxdTiwkF8",
            vec![22, 0x1020],
            &memory
        ),
        0x8041_2106
    );
    assert_eq!(
        query(
            &registry,
            "libSceNetCtl",
            "obuxdTiwkF8",
            vec![12, 0],
            &memory
        ),
        0x8041_2107
    );
}

#[test]
fn net_inet_ntop_formats_addresses_and_refuses_narrow_outputs() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    {
        let mut raw = memory.lock().expect("address memory");
        raw[0..4].copy_from_slice(&[192, 168, 10, 7]);
        raw[16..32].copy_from_slice(&[
            0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0xff, 0x00, 0, 0, 0, 1,
        ]);
    }
    assert_eq!(
        query(
            &registry,
            "libSceNet",
            "9vA2aW+CHuA",
            vec![2, 0x1000, 0x1020, 16],
            &memory
        ),
        0x1020
    );
    assert_eq!(
        &memory.lock().expect("ipv4 text")[0x20..0x2d],
        b"192.168.10.7\0"
    );
    assert_eq!(
        query(
            &registry,
            "libSceNet",
            "9vA2aW+CHuA",
            vec![28, 0x1010, 0x1020, 46],
            &memory
        ),
        0x1020
    );
    {
        let text = &memory.lock().expect("ipv6 text")[0x20..0x42];
        assert_eq!(
            &text[..text.iter().position(|byte| *byte == 0).expect("nul") + 1],
            b"2001:db8::ff00:0:1\0"
        );
    }
    assert_eq!(
        query(
            &registry,
            "libSceNet",
            "9vA2aW+CHuA",
            vec![2, 0x1000, 0x1020, 12],
            &memory
        ),
        0
    );
    assert_eq!(
        query(
            &registry,
            "libSceNet",
            "9vA2aW+CHuA",
            vec![2, 0x1000, 0x1020, 0],
            &memory
        ),
        0
    );
    assert_eq!(
        query(
            &registry,
            "libSceNet",
            "9vA2aW+CHuA",
            vec![7, 0x1000, 0x1020, 64],
            &memory
        ),
        0
    );
}
