#![allow(clippy::expect_used, clippy::panic)]

//! The PS5's levels and layers in a swizzle mode (`model/tiling/mips.rs`), and the T#s that
//! name them (`model/gfx10/texture_shape.rs`). The element addresses are the console address
//! library's, as rps5e recorded them (`ps5gpu/src/tiling_layout.rs`, `ADDRLIB_VECTORS`): level,
//! x, y, slice and the byte address from the surface's start.

use gpu::model::gfx10::descriptors::Image;
use gpu::model::tiling::{Arrangement, Order, Surface, TileMode};

/// (volume, swizzle mode, element bytes, width, height, slices, levels, surface bytes, points)
type Vector = (bool, u32, u32, u32, u32, u32, u32, u64, &'static [[u64; 5]]);

const VECTORS: [Vector; 6] = [
    (false, 2, 1, 40, 20, 1, 3, 2304, &MODE_2),
    (false, 6, 8, 100, 60, 1, 7, 90112, &MODE_6),
    (false, 10, 4, 200, 150, 1, 6, 393216, &MODE_10),
    (true, 5, 4, 8, 8, 8, 2, 4096, &THICK_SMALL),
    (true, 5, 4, 33, 20, 12, 6, 131072, &THICK_4K),
    (true, 9, 8, 40, 24, 20, 6, 786432, &THICK_64K),
];

const MODE_2: [[u64; 5]; 6] = [
    [0, 0, 0, 0, 0x300],
    [0, 39, 19, 0, 0x81f],
    [0, 20, 6, 0, 0x42c],
    [1, 19, 9, 0, 0x293],
    [1, 10, 3, 0, 0x15a],
    [2, 9, 4, 0, 0x61],
];
const MODE_6: [[u64; 5]; 8] = [
    [0, 0, 0, 0, 0x6000],
    [0, 99, 59, 0, 0x154b8],
    [1, 49, 29, 0, 0x5d18],
    [2, 24, 14, 0, 0x1f80],
    [3, 11, 6, 0, 0xba8],
    [4, 5, 2, 0, 0x6c8],
    [5, 2, 0, 0, 0x520],
    [6, 0, 0, 0, 0x400],
];
const MODE_10: [[u64; 5]; 7] = [
    [0, 0, 0, 0, 0x20000],
    [0, 199, 149, 0, 0x584dc],
    [1, 99, 74, 0, 0x1e12c],
    [2, 49, 36, 0, 0xb844],
    [3, 24, 17, 0, 0x4e10],
    [4, 11, 8, 0, 0x230c],
    [5, 5, 3, 0, 0x10b4],
];
const THICK_SMALL: [[u64; 5]; 4] = [
    [0, 0, 0, 0, 0x800],
    [0, 7, 7, 7, 0xffc],
    [1, 0, 0, 0, 0x300],
    [1, 3, 3, 3, 0x3fc],
];
const THICK_4K: [[u64; 5]; 8] = [
    [0, 0, 0, 0, 0x6000],
    [0, 32, 19, 11, 0x1f0b8],
    [0, 16, 6, 6, 0x85a0],
    [1, 15, 9, 5, 0x4e5c],
    [2, 7, 4, 2, 0x13c4],
    [3, 3, 1, 0, 0x84c],
    [4, 1, 0, 0, 0x304],
    [5, 0, 0, 0, 0x200],
];
const THICK_64K: [[u64; 5]; 7] = [
    [0, 0, 0, 0, 0x20000],
    [0, 39, 23, 19, 0xb0bf8],
    [1, 19, 11, 9, 0x1e178],
    [2, 9, 5, 4, 0x9c28],
    [3, 4, 2, 1, 0x4310],
    [4, 1, 0, 0, 0x1008],
    [5, 0, 0, 0, 0xa00],
];

fn surface(volume: bool, mode: u32, bytes: u32, size: [u32; 3], levels: u32) -> Surface {
    let order = if volume { Order::Thick } else { Order::Thin };
    let arrangement = Arrangement::Swizzled { mode };
    let [width, height, slices] = size;
    Surface {
        mode: TileMode { arrangement, order },
        element_bytes: bytes,
        block: 1,
        width,
        height,
        pitch: width,
        depth: if volume { slices } else { 1 },
        layers: if volume { 1 } else { slices },
        levels,
        padded: false,
    }
}

#[test]
fn every_level_is_where_the_address_library_puts_it() {
    for (volume, mode, bytes, width, height, slices, levels, total, points) in VECTORS {
        let what = format!("mode {mode}, {bytes} bytes, {width} x {height} x {slices}");
        let surface = surface(volume, mode, bytes, [width, height, slices], levels);
        let layout = surface
            .layout()
            .unwrap_or_else(|error| panic!("{what}: {error}"));
        assert_eq!(layout.bytes, total, "{what}: its bytes");
        for &[level, x, y, slice, expected] in points {
            let placed = &layout.levels[level as usize];
            let at = [x, y, slice].map(|it| it as u32);
            let found = placed.offset + surface.element_offset(placed, at, 0);
            assert_eq!(found, expected, "{what}: level {level} at {at:?}");
        }
    }
}

#[test]
fn a_layer_holds_every_level_and_the_next_layer_follows() {
    // SW_4KB_S, 4-byte texels, 64 x 64, 3 layers of 4 levels: levels 2 and 3 (16 and 8 wide)
    // share the tail block, then level 1 (32 x 32, one block), then level 0 (four blocks).
    let surface = surface(false, 5, 4, [64, 64, 3], 4);
    let layout = surface.layout().expect("a layout");
    let offsets: Vec<u64> = layout.levels.iter().map(|it| it.offset).collect();
    assert_eq!(offsets, [0x2000, 0x1000, 0, 0]);
    assert_eq!(layout.levels[2].tail, [16, 0]);
    assert_eq!(layout.levels[3].tail, [8, 16]);
    assert_eq!(layout.levels[0].layer_bytes, 0x6000);
    assert_eq!(layout.bytes, 3 * 0x6000);
    let layer_two = surface.element_offset(&layout.levels[1], [0, 0, 2], 0);
    assert_eq!(layer_two, 2 * 0x6000);
}

fn t_sharp(kind: u32, size: [u32; 3], levels: (u32, u32, u32), base_layer: u32) -> [u32; 8] {
    let [width, height, depth] = size.map(|it| it - 1);
    let (first, last, held) = levels;
    [
        0x1000,
        77 << 20 | (width & 3) << 30,
        width >> 2 | height << 14,
        0xfac | first << 12 | last << 16 | 5 << 20 | kind << 28,
        depth | base_layer << 16,
        (held - 1) << 4,
        0,
        0,
    ]
}

#[test]
fn a_t_sharp_names_its_levels_and_layers() {
    let array = Image::from_words(t_sharp(13, [64, 64, 3], (1, 2, 4), 1)).expect("a 2D array");
    let texture = array.texture;
    assert_eq!(
        (texture.base_level, texture.last_level, texture.levels),
        (1, 2, 4)
    );
    assert_eq!(
        (texture.depth, texture.base_layer, texture.last_layer),
        (3, 1, 2)
    );
    // A view past the surface's last level ends at it.
    let past = Image::from_words(t_sharp(9, [64, 64, 1], (0, 9, 2), 0)).expect("a 2D image");
    assert_eq!(past.texture.last_level, 1);
    let line = Image::from_words(t_sharp(8, [256, 1, 1], (0, 0, 1), 0)).expect("a 1D image");
    assert_eq!(line.texture.kind, 8);
    let refused = [
        (t_sharp(8, [256, 2, 1], (0, 0, 1), 0), "in one dimension"),
        (t_sharp(9, [64, 64, 2], (0, 0, 1), 0), "of one layer"),
        (
            t_sharp(13, [64, 64, 2], (0, 0, 1), 2),
            "first layer is past",
        ),
        (t_sharp(9, [64, 64, 1], (2, 2, 2), 0), "first level is past"),
        (t_sharp(14, [64, 64, 1], (0, 2, 1), 0), "multisampled"),
        (t_sharp(11, [64, 32, 6], (0, 0, 1), 0), "not square"),
    ];
    // A multisampled image whose levels are all 0 is a plain 2D image.
    let plain = Image::from_words(t_sharp(14, [64, 64, 1], (0, 0, 1), 0)).expect("plain");
    assert_eq!(plain.texture.kind, 9);
    for (words, reason) in refused {
        let error = Image::from_words(words).expect_err(reason);
        assert!(error.contains(reason), "{error}");
    }
}
