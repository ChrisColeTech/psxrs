//! A dispatch that stores into a depth target's stencil plane is refused; one that only loads
//! it, or stores elsewhere, is not. With no device.

use shader::{BoundMemory, MemoryRange};

use super::first_store;
use crate::model::gfx10::surfaces::{DEPTH_BLOCKS, Format, Layout, Rendered, Target};

const DEPTH: u64 = 0xfb_c2da_0000;
const STENCIL: u64 = 0xfb_c3da_0000;
const HTILE: u64 = 0xfb_c41a_0000;

fn depth() -> Target {
    let layout = Layout {
        width: 2048,
        height: 2048,
        swizzle: DEPTH_BLOCKS,
        format: Format::Depth(3),
        htile: HTILE,
        stencil: STENCIL,
        levels: 1,
        level: 0,
    };
    Target {
        address: DEPTH,
        layout,
    }
}

fn binding(binding: u32, address: u64, bytes: u64) -> BoundMemory {
    let range = MemoryRange { address, bytes };
    BoundMemory { binding, range }
}

#[test]
fn a_store_into_the_stencil_plane_is_refused_and_a_load_or_another_store_is_not() {
    let mut rendered = Rendered::default();
    rendered.add(depth());
    let plane = |address, bytes| rendered.stencil_plane_in(address, bytes);
    let bindings = [
        binding(0, 0x1000, 0x100),
        binding(1, STENCIL, 0x40_0000),
        binding(2, DEPTH, 0x1000),
    ];
    // Binding 1 is in the plane: refused when the module stores through it...
    let found = first_store(&bindings, |it| it == 1, plane);
    assert_eq!(found, Some((1, depth())));
    // ...not when it only loads (stores go through 0 and 2, which are not in the plane: the
    // depth plane is the memory check's, and is refused there)...
    assert_eq!(first_store(&bindings, |it| it == 0 || it == 2, plane), None);
    // ...and a plane that was read back is still refused for a store: the device's copy
    // would go stale.
    rendered.stencil_synced(DEPTH);
    let plane = |address, bytes| rendered.stencil_plane_in(address, bytes);
    assert_eq!(
        first_store(&bindings, |it| it == 1, plane),
        Some((1, depth()))
    );
}
