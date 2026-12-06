use super::keys_of;
use crate::model::gfx10::surfaces::{Format, Layout, Target};

/// GTA VI's 3840 x 2160 scene target and its keys (u5/u6): 40 key blocks, 0x28000 bytes.
fn scene(format: Format) -> Target {
    Target {
        address: 0xfb_dd08_0000,
        layout: Layout {
            width: 3840,
            height: 2160,
            swizzle: 27,
            format,
            htile: 0xfb_df06_0000,
            stencil: 0,
            levels: 1,
            level: 0,
        },
    }
}

const COLOR: Format = Format::Color {
    data: 10,
    number: 0,
    order: 0,
};

/// Only a range inside a colour target's keys is that target's keys; its texels, a range that
/// runs past the keys, and a depth surface's HTILE are not.
#[test]
fn a_range_is_a_targets_keys_only_inside_them() {
    let targets = [scene(COLOR)];
    let found = keys_of(&targets, 0xfb_df06_0000, 0x28000).expect("the keys");
    assert_eq!(found.address, 0xfb_dd08_0000);
    assert!(
        keys_of(&targets, 0xfb_df06_1000, 0x1000).is_some(),
        "a part"
    );
    assert!(
        keys_of(&targets, 0xfb_df06_0000, 0x28001).is_none(),
        "past them"
    );
    assert!(
        keys_of(&targets, 0xfb_dd08_0000, 0x1000).is_none(),
        "texels"
    );
    assert!(
        keys_of(&[scene(Format::Depth(3))], 0xfb_df06_0000, 4).is_none(),
        "HTILE"
    );
}
