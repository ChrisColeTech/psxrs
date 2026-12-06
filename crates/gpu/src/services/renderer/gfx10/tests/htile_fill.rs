//! Which ranges are a drawn depth surface's HTILE that a dispatch may rewrite (`htile_fill.rs`).

use super::{htile_of, wrote};
use crate::model::gfx10::surfaces::{DEPTH_BLOCKS, Format, Layout, Rendered, Target};

const DEPTH: u64 = 0xfb_c2da_0000;
const HTILE: u64 = 0xfb_c41a_0000;

/// GTA VI's 2048 x 2048 surface (m4): its HTILE is 0x40000 bytes.
fn surface(format: Format) -> Target {
    Target {
        address: DEPTH,
        layout: Layout {
            width: 2048,
            height: 2048,
            swizzle: DEPTH_BLOCKS,
            format,
            htile: HTILE,
            stencil: 0xfb_c3da_0000,
            levels: 1,
            level: 0,
        },
    }
}

/// Inside the HTILE of a surface whose depth no draw wrote, and nothing else.
#[test]
fn only_the_htile_of_a_surface_whose_depth_was_not_written_is_opened() {
    let mut rendered = Rendered::default();
    rendered.add(surface(Format::Depth(3)));
    let found = htile_of(&rendered, HTILE, 0x4_0000).expect("its HTILE");
    assert_eq!(found.address, DEPTH);
    assert!(
        htile_of(&rendered, HTILE + 0x1000, 0x10).is_some(),
        "a part"
    );
    assert!(htile_of(&rendered, HTILE, 0x4_0001).is_none(), "past it");
    assert!(
        htile_of(&rendered, DEPTH, 0x10).is_none(),
        "the depth plane"
    );
    // A colour target's DCC keys are `dcc_fill`'s.
    let mut colour = Rendered::default();
    let format = Format::Color {
        data: 10,
        number: 0,
        order: 0,
    };
    colour.add(surface(format));
    assert!(htile_of(&colour, HTILE, 0x10).is_none(), "keys");
    // Once a draw wrote its depth, its HTILE in memory isn't the console's.
    wrote(&mut rendered, DEPTH);
    wrote(&mut rendered, DEPTH);
    assert_eq!(rendered.depth_written, vec![DEPTH]);
    assert!(htile_of(&rendered, HTILE, 0x4_0000).is_none(), "written");
}
