//! CPU-only: a held texture counts its image's memory with its source bytes.

use super::super::single_use;
use super::cost;

#[test]
fn a_held_texture_costs_its_source_and_its_image() {
    assert_eq!(cost(4096, 65536), 69632);
    assert_eq!(cost(0, 65536), 65536, "a kept texture's image still counts");
    assert_eq!(cost(1, u64::MAX), u64::MAX, "never wraps");
}

#[test]
fn texture_room_includes_the_source_when_admitting_a_single_hit() {
    let mut uses = 0;
    let mut released = 0;
    let mut check = |bytes, limit| {
        single_use(bytes, limit, &mut uses, || {
            released += 1;
            Ok(())
        })
    };
    let image = 65536;
    let held = cost(4096, image);
    assert_eq!(check(held, image).ok(), Some(false));
    assert_eq!(check(held, held - 1).ok(), Some(false));
    assert_eq!(check(held, held).ok(), Some(true));
    assert_eq!(check(held, held + 1).ok(), Some(true));
    assert_eq!(check(cost(1, u64::MAX), u64::MAX - 1).ok(), Some(false));
    assert_eq!((released, uses), (2, 2));
}
