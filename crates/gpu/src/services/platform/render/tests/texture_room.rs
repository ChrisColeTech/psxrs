//! CPU-only: a held texture counts its image's memory with its source bytes.

use super::cost;

#[test]
fn a_held_texture_costs_its_source_and_its_image() {
    assert_eq!(cost(4096, 65536), 69632);
    assert_eq!(cost(0, 65536), 65536, "a kept texture's image still counts");
    assert_eq!(cost(1, u64::MAX), u64::MAX, "never wraps");
}
