#![allow(clippy::expect_used)]

//! Tiled addresses against the references' own code. `data/tiling_reference.tsv` holds, per
//! mode and element size, checksums of element addresses (each one xored in, then multiplied
//! by the FNV prime) over a 512 x 256 surface, x fastest, then y, then slice: every element of
//! one slice, and every fifth x and third y of eight slices. They were made by running
//! shadPS4Plus's `host_shaders/tiling.comp` with the parameters of its `tiling.cpp`, both
//! compiled unchanged as C++ outside this repository. Its first column was also made with
//! AnyPS5-ps4's `referenceGcnAddress` (no thick mode): equal, except 16-byte display elements,
//! where AMD's address library (Mesa `addrlib1.cpp`) has shadPS4Plus's order.

use gpu::model::descriptors::Texture;
use gpu::model::tiling::{Surface, TileMode};

const REFERENCE: &str = include_str!("data/tiling_reference.tsv");

fn surface(mode: u32, element_bytes: u32) -> Surface {
    Surface {
        mode: TileMode::from_index(mode).expect("mode"),
        element_bytes,
        block: 1,
        width: 512,
        height: 256,
        pitch: 512,
        depth: 1,
        layers: 1,
        levels: 1,
        padded: false,
    }
}

fn checksum(surface: &Surface, swizzle: u32) -> u64 {
    let layout = surface.layout().expect("layout");
    let level = layout.levels[0];
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let (across, down) = if level.slices == 1 { (1, 1) } else { (5, 3) };
    for slice in 0..level.slices {
        for y in (0..level.rows).step_by(down) {
            for x in (0..level.columns).step_by(across) {
                let offset = surface.element_offset(&level, [x, y, slice], swizzle);
                hash = (hash ^ offset).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    hash
}

#[test]
fn every_tiled_mode_places_elements_where_the_references_do() {
    let mut rows = 0;
    for line in REFERENCE.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        let number = |index: usize| fields[index].parse::<u32>().expect("number");
        let wanted = |index: usize| u64::from_str_radix(fields[index], 16).expect("checksum");
        let (mode, bytes) = (number(0), number(1));
        let one = surface(mode, bytes);
        let eight = match one.mode.thickness() {
            1 => Surface { layers: 8, ..one },
            _ => Surface { depth: 8, ..one },
        };
        assert_eq!(checksum(&one, 0), wanted(2), "mode {mode}, {bytes} bytes");
        assert_eq!(checksum(&eight, 0), wanted(3), "mode {mode}, {bytes}: 8");
        let swizzled = checksum(&eight, 5 << 3);
        assert_eq!(swizzled, wanted(4), "mode {mode}, {bytes}: bank swizzle");
        rows += 1;
    }
    assert_eq!(rows, 55, "eleven modes, five element sizes");
}

/// The swizzle is in the address's low bits (8 pipes, then the banks); a pipe swizzle changes
/// the pipe bits (8 to 10) alone, as AMD's address library applies it.
#[test]
fn the_address_carries_the_swizzle_of_a_2d_mode() {
    let tiled = surface(14, 4);
    let (address, swizzle) = tiled.split_swizzle(0x12_3400_2d00).expect("swizzle");
    assert_eq!((address, swizzle), (0x12_3400_0000, 0x2d));
    let level = tiled.layout().expect("layout").levels[0];
    for at in [[0, 0, 0], [77, 131, 0], [511, 255, 0]] {
        let plain = tiled.element_offset(&level, at, 0);
        assert_eq!(tiled.element_offset(&level, at, 5), plain ^ 5 << 8);
    }
    let micro = surface(13, 4);
    let kept = micro.split_swizzle(0x2d00).expect("no swizzle");
    assert_eq!(kept, (0x2d00, 0), "a 1D address is an address");
    let chain = Surface { levels: 3, ..tiled };
    assert!(chain.split_swizzle(0x2d00).is_err());
}

/// Levels of a 2D mode below one macro tile are 1D, and every level holds all its layers.
/// The expected places are AnyPS5-ps4's published ones (`tests/TextureTiling.cpp:243-272`).
#[test]
fn levels_follow_each_other() {
    let chain = Surface {
        width: 256,
        pitch: 256,
        levels: 4,
        ..surface(10, 4)
    };
    let levels = chain.layout().expect("layout").levels;
    let tiled: Vec<bool> = levels.iter().map(|level| level.macro_tiled).collect();
    assert_eq!(tiled, [true, true, false, false]);
    assert_eq!(levels[1].offset, 256 * 256 * 4);
    assert_eq!(levels[2].offset, levels[1].offset + 128 * 128 * 4);
    assert_eq!((levels[1].pitch, levels[2].pitch), (128, 64));
    let array = Surface {
        width: 16,
        height: 16,
        pitch: 16,
        layers: 3,
        levels: 3,
        ..surface(13, 4)
    };
    let layout = array.layout().expect("layout");
    assert_eq!(layout.bytes, 4608);
    let offsets: Vec<u64> = layout.levels.iter().map(|level| level.offset).collect();
    assert_eq!(offsets, [0, 3072, 3840]);
    let slices: Vec<u64> = layout
        .levels
        .iter()
        .map(|level| level.slice_bytes)
        .collect();
    assert_eq!(slices, [1024, 256, 256]);
}

/// Sizes a tool wrote into a title's GNF headers: a cube's six faces take eight slices and a
/// level is padded to a power of two when the descriptor says so (bit 25 of word 3).
#[test]
fn padded_cubes_have_eight_slices() {
    let words = |padded: u32| {
        let sizes = 127 | 127 << 14;
        let third = 0xfac | 7 << 16 | 13 << 20 | padded << 25 | 11 << 28;
        [0, 35 << 20, sizes, third, 127 << 13, 5 << 13, 0, 0]
    };
    let bytes = |padded| {
        let texture = Texture::from_words(words(padded));
        let surface = texture.surface().expect("a cube");
        assert_eq!(texture.shown_layers(&surface).expect("faces"), (0, 6));
        surface.layout().expect("layout").bytes
    };
    let one = 8192 + 2048 + 5 * 512 + 512;
    assert_eq!((bytes(0), bytes(1)), (one * 6, one * 8));
}

#[test]
fn what_is_not_built_is_refused_by_name() {
    for mode in [6, 7, 11, 12, 15, 16, 17, 18, 20, 25, 30] {
        let refusal = TileMode::from_index(mode).expect_err("not built");
        let named = format!("tile mode {mode} ");
        assert!(refusal.to_string().contains(&named), "{refusal}");
    }
    let refused = |words: [u32; 8], reason: &str| {
        let refusal = Texture::from_words(words).surface().expect_err(reason);
        assert!(refusal.to_string().contains(reason), "{refusal}");
    };
    let third = 13 << 20 | 9 << 28;
    refused([0, 10 << 20, 0, third, 0, 0, 1 << 24, 0], "PS4 Pro");
    refused([0, 8 << 20, 0, third, 0, 0, 0, 0], "data format 8 ");
    refused(
        [0, 10 << 20, 0, 13 << 20 | 14 << 28, 0, 0, 0, 0],
        "type 14 ",
    );
    let too_many = Surface {
        levels: 11,
        ..surface(13, 4)
    };
    assert!(too_many.layout().is_err(), "512 texels have ten levels");
}
