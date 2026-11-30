#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const PARAMETER: u64 = 0x80a1_0003;
const SAFE_AREA: &str = "1n37q1Bvc5Y";

/// The 132-byte info is written whole: `ratio` 1.0, the reserved bytes zeroed over whatever the
/// caller left there; a null pointer is the parameter error.
#[test]
fn safe_area_info_reports_full_ratio_and_zeroes_the_rest() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    memory.lock().expect("memory")[..0x90].fill(0xee);
    let call = |args| query(&registry, "libSceSystemService", SAFE_AREA, args, &memory);
    assert_eq!(call(vec![0x1000]), 0);
    let bytes = memory.lock().expect("memory").clone();
    assert_eq!(
        f32::from_le_bytes(bytes[..4].try_into().expect("ratio")),
        1.0
    );
    assert!(bytes[4..132].iter().all(|byte| *byte == 0));
    assert_eq!(bytes[132], 0xee);
    assert_eq!(call(vec![0]), PARAMETER);
}
