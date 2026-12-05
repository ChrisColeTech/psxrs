#![allow(clippy::expect_used)]

//! libSceSharePlay (AnyPS5 `libSceSharePlay/Export.cpp`): one initialization, its heap
//! checked, the prohibition checked while it lasts.

#[allow(dead_code)]
mod support;

use support::{fixture_memory, fixture_registry, query};

const INITIALIZE: &str = "isruqthpYcw";
const TERMINATE: &str = "UaLjloJinow";
const PROHIBIT: &str = "co2NCj--pnc";

#[test]
fn share_play_is_initialized_once_and_checks_its_arguments() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    let call = |nid, integers| query(&registry, "libSceSharePlay", nid, integers, &memory);
    assert_eq!(call(PROHIBIT, vec![1]), 0x810e_0004);
    assert_eq!(call(TERMINATE, vec![]), 0x810e_0004);
    assert_eq!(call(INITIALIZE, vec![0x1000, 0x17ff]), 0x810e_0001);
    assert_eq!(call(INITIALIZE, vec![0x1000, 0x1800]), 0);
    assert_eq!(call(INITIALIZE, vec![0, 0]), 0x810e_0003);
    assert_eq!(call(PROHIBIT, vec![2]), 0);
    assert_eq!(call(PROHIBIT, vec![3]), 0x810e_0001);
    assert_eq!(call(PROHIBIT, vec![u64::MAX]), 0x810e_0001);
    assert_eq!(call(TERMINATE, vec![]), 0);
    assert_eq!(call(INITIALIZE, vec![0, 0]), 0);
}
