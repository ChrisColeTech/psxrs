#![allow(clippy::expect_used)]

//! The PS5's `_T`, `_X`, render and depth swizzle modes (`model/tiling/equations.rs`): offsets
//! inside a block, as the console's own tiler (`libSceAgcGpuAddress`) gives them, recorded by
//! rps5e (`ps5gpu/src/tiling.rs`, `SYSTEM_TILER_VECTORS`): (mode, element bytes, x, y, offset).
//! The coordinates reach past the block, so the XOR terms are exercised.

use gpu::model::tiling::Swizzle;

const VECTORS: [(u32, u32, u32, u32, u64); 24] = [
    (17, 1, 100, 77, 0x34d4),
    (17, 4, 127, 63, 0xb2fc),
    (17, 16, 37, 19, 0x9b70),
    (18, 8, 300, 450, 0x26c0),
    (21, 1, 129, 200, 0xb81),
    (21, 4, 100, 77, 0x6d0),
    (21, 16, 300, 450, 0xb20),
    (22, 8, 37, 19, 0xcd8),
    (24, 1, 100, 77, 0x3532),
    (24, 2, 300, 450, 0x41b0),
    (24, 4, 16, 0, 0x2200),
    (24, 8, 129, 200, 0x908),
    (24, 16, 5, 3, 0x20b0),
    (25, 2, 129, 200, 0xc202),
    (25, 4, 37, 19, 0x20b4),
    (25, 8, 100, 77, 0xa090),
    (26, 1, 300, 450, 0x524c),
    (26, 16, 100, 77, 0x8620),
    (27, 1, 37, 19, 0xa9d),
    (27, 2, 100, 77, 0x6558),
    (27, 4, 0, 8, 0x1100),
    (27, 4, 100, 77, 0xd5d0),
    (27, 8, 300, 450, 0x21c0),
    (27, 16, 129, 200, 0x4910),
];

#[test]
fn every_mode_places_elements_as_the_consoles_tiler() {
    for (mode, bytes, x, y, expected) in VECTORS {
        let swizzle = Swizzle::new(mode, bytes, false).expect("a mode with a rule");
        let found = swizzle.inside([x, y, 0]) % swizzle.block_bytes();
        assert_eq!(found, expected, "mode {mode}, {bytes} bytes, ({x}, {y})");
    }
}

#[test]
fn an_xor_mode_takes_the_addresses_offset_in_its_block() {
    let at = 0x12_3450_0000 + 0x3400;
    assert_eq!(Swizzle::address_xor(27, at), 0x3400);
    assert_eq!(Swizzle::address_xor(21, at), 0x400);
    assert_eq!(Swizzle::address_xor(9, at), 0);
}
