#![allow(clippy::expect_used)]

//! libSceShare and libSceContentExport (AnyPS5 `Export.cpp`s, rps5e `content_export.rs`): the
//! policy and callback kept, no capture, one export session's start and end.

#[allow(dead_code)]
mod support;

use support::{fixture_memory, fixture_registry, query, vec_memory};

const SHARE: &str = "libSceShare";
const EXPORT: &str = "libSceContentExport";
const INIT2: &str = "0GnN4QCgIfs";
const TERM: &str = "+KDWny9Y-6k";

#[test]
fn share_keeps_its_policy_and_captures_nothing() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    let call = |nid, integers| query(&registry, SHARE, nid, integers, &memory);
    assert_eq!(call("nBDD66kiFW8", vec![0x10_0000, 700, 0]), 0);
    assert_eq!(call("5wjxESwX68I", vec![3]), 0);
    assert_eq!(call("YBiIdcDPrxs", vec![1]), 0);
    assert_eq!(call("Sygnk9dr5WQ", vec![0, 0]), 0x8196_0002);
    assert_eq!(call("Sygnk9dr5WQ", vec![0x4000, 7]), 0);
    assert_eq!(call("KnsfHKmZqFA", vec![0x4000]), 0);
    assert_eq!(call("ErH6tKS7fzE", vec![0, 0x1000]), 0x8196_0007);
    let mut request = [0; 4];
    vec_memory::read(&memory, 0x1000, &mut request).expect("request id");
    assert_eq!(i32::from_le_bytes(request), -1);
    assert_eq!(call("0IL1keINExQ", vec![]), 0);
}

/// ContentSearch and ContentDelete (AnyPS5): a block checked, one start, one end.
#[test]
fn gallery_search_and_delete_start_once_and_end() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    let search = |nid, integers| query(&registry, "libSceContentSearch", nid, integers, &memory);
    let delete = |nid, integers| query(&registry, "libSceContentDelete", nid, integers, &memory);
    vec_memory::write(&memory, 0x1000, &0x8000_u64.to_le_bytes()).expect("size");
    vec_memory::write(&memory, 0x1008, &0x4000_u64.to_le_bytes()).expect("heap");
    assert_eq!(search("1xSZodB2geA", vec![]), 0x809d_1001);
    assert_eq!(search("dPj4ZtRcIWk", vec![0]), 0x809d_1003);
    assert_eq!(
        search("dPj4ZtRcIWk", vec![0x1008 + 4]),
        0x809d_1003,
        "not 16 KiB"
    );
    assert_eq!(search("dPj4ZtRcIWk", vec![0x1000]), 0);
    assert_eq!(search("dPj4ZtRcIWk", vec![0]), 0x809d_1002, "checked first");
    assert_eq!(search("1xSZodB2geA", vec![]), 0);
    assert_eq!(
        delete("zoxb0wEChEM", vec![0x1008]),
        0x809d_5001,
        "heap at offset 8"
    );
    assert_eq!(delete("zoxb0wEChEM", vec![0x1000]), 0);
    assert_eq!(delete("zoxb0wEChEM", vec![0x1000]), 0x809d_5003);
    assert_eq!(delete("5XLSih32qHA", vec![]), 0);
    assert_eq!(delete("5XLSih32qHA", vec![]), 0x809d_5002);
}

#[test]
fn an_export_session_starts_once_and_ends() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    let call = |nid, integers| query(&registry, EXPORT, nid, integers, &memory);
    let mut block = [0_u8; 48];
    block[..8].copy_from_slice(&0x4000_u64.to_le_bytes());
    block[8..16].copy_from_slice(&0x5000_u64.to_le_bytes());
    vec_memory::write(&memory, 0x1000, &block).expect("block");
    assert_eq!(call(TERM, vec![]), 0x809d_3004);
    assert_eq!(call(INIT2, vec![0]), 0x809d_3016);
    assert_eq!(call(INIT2, vec![0x1000]), 0);
    assert_eq!(call(INIT2, vec![0x1000]), 0x809d_3016, "a second Init2");
    assert_eq!(call(TERM, vec![]), 0);
    block[40] = 1;
    vec_memory::write(&memory, 0x1000, &block).expect("block");
    assert_eq!(call(INIT2, vec![0x1000]), 0x809d_3016, "a reserved word");
}
