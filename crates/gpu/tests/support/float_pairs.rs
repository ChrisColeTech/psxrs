//! Draws into a synthetic target of two 32-bit floats, and its texels read back through the
//! texture path. Each read draws one byte of a channel into each of the screen's channels
//! (`v_cvt_f32_ubyte`), so every bit of every texel is compared.

#![allow(dead_code)]

use gpu::Host;
use os::{CommandBuffer, GraphicsHost};

use crate::scene::{
    BASE, Memory, SCREEN, SIZE, VERTEX, draw_with, operation, own_level, place, screen, set, state,
};

pub const PAIRS: u64 = 0x400_0000;
/// Data format 11, number type 7: the info word's format bits.
pub const INFO: u32 = 11 << 2 | 7 << 8;
/// Clamped, point filters, the first level only.
pub const POINT: [u32; 4] = [0x92, 0, 0, 0];
const END: u32 = 0xbf81_0000;

/// A draw into the target: what it writes with, where, and its other registers.
pub struct Draw {
    pub pixel: Vec<u32>,
    pub user: Vec<u32>,
    /// `SPI_SHADER_COL_FORMAT`, then the target and shader masks.
    pub format: u32,
    pub masks: [u32; 2],
    /// Left, top, right, bottom.
    pub area: [u32; 4],
    /// `v_mov_b32 v5, ...`: the vertices' z.
    pub z: u32,
    /// Registers written last.
    pub registers: Vec<(u32, u32)>,
}

/// Exports the user data as the red and green channels, over the whole target.
pub fn flat(values: [u32; 2]) -> Draw {
    Draw {
        // v_mov_b32 v0, s0; v_mov_b32 v1, s1; exp mrt0 v0, v1 done vm
        pixel: vec![0x7e00_0200, 0x7e02_0201, 0xf800_1803, 0x0000_0100, END],
        user: values.to_vec(),
        format: 2,
        masks: [0xf, 0x3],
        area: [0, 0, SIZE, SIZE],
        z: 0x7e0a_0280,
        registers: Vec::new(),
    }
}

/// Exports the user data's four halves, as a compressed export.
pub fn halves(values: [u16; 4]) -> Draw {
    let [red, green, blue, alpha] = values.map(u32::from);
    Draw {
        // ... exp mrt0 v0, v0, v1, v1 done compr vm
        pixel: vec![0x7e00_0200, 0x7e02_0201, 0xf800_1c0f, 0x0000_0100, END],
        format: 4,
        masks: [0xf, 0xf],
        ..flat([red | green << 16, blue | alpha << 16])
    }
}

/// Exports x * -2 and y * 4, where x and y are the pixel's centre.
pub fn ramps() -> Draw {
    Draw {
        // v_mul_f32 v2, -2.0, v2; v_mul_f32 v3, 4.0, v3; exp mrt0 v2, v3 done vm
        pixel: vec![0x1004_04f5, 0x1006_06f6, 0xf800_1803, 0x0000_0302, END],
        // The program starts with barycentrics in v0 and v1, then x and y.
        registers: vec![(0xa1b3, 0x302)],
        ..flat([0; 2])
    }
}

/// Submits the draw, and answers with its refusal.
pub fn submit(host: &Host, memory: &Memory, draw: &Draw) -> Result<(), String> {
    let mut vertex = VERTEX;
    vertex[10] = draw.z;
    let mut words = state(memory, PAIRS, (&vertex, &[]), (&draw.pixel, &draw.user));
    let [target, shader] = draw.masks;
    let [left, top, right, bottom] = draw.area;
    words.extend(set(0xa31c, &[INFO, 14]));
    words.extend(set(0xa08e, &[target, shader]));
    words.extend(set(0xa1c5, &[draw.format]));
    words.extend(set(
        0xa081,
        &[1 << 31 | top << 16 | left, bottom << 16 | right],
    ));
    for (register, value) in &draw.registers {
        words.extend(set(*register, &[*value]));
    }
    words.extend(operation(0x2d, &[3, 2]));
    // The next draw, into the screen, starts from no scissor and no depth target.
    words.extend(set(0xa081, &[1 << 31, SIZE << 16 | SIZE]));
    words.extend(set(0xa010, &[0]));
    let none = CommandBuffer {
        address: 0,
        bytes: 0,
    };
    let commands = place(memory, BASE + 0x2000, &words);
    let done = host.submit(&[(commands, none)], memory);
    done.map(drop).map_err(|error| error.to_string())
}

/// A T# of the target's top-left `width` x `height` texels.
pub fn texture(width: u32, height: u32) -> [u32; 8] {
    [
        (PAIRS >> 8) as u32,
        11 << 20 | 7 << 26,
        (width - 1) | (height - 1) << 14,
        0xfac | 14 << 20 | 9 << 28,
        (SIZE - 1) << 13,
        0,
        0,
        0,
    ]
}

/// Samples the texture over the screen, then draws the sampled channel's bytes: its low three,
/// or its high one.
fn bytes(channel: u32, high: bool) -> Vec<u32> {
    let mut code = own_level()[..11].to_vec();
    let from = if high { [3, 3, 3] } else { [0, 1, 2] };
    for (register, byte) in (4..).zip(from) {
        // v_cvt_f32_ubyte<byte> v<register>, v<channel>; v_mul_f32 ..., 1/255, ...
        code.push(0x7e00_0100 | register << 17 | (0x11 + byte) << 9 | channel);
        let scale = (1.0f32 / 255.0).to_bits();
        code.extend([0x1000_00ff | register << 17 | register << 9, scale]);
    }
    // v_mov_b32 v7, 1.0; exp mrt0 v4, v5, v6, v7 done vm
    code.extend([0x7e0e_02f2, 0xf800_180f, 0x0706_0504, END]);
    code
}

/// Each screen pixel's sampled red and green, as their bits.
pub fn read(host: &Host, memory: &Memory, texture: [u32; 8], sampler: [u32; 4]) -> Vec<[u32; 2]> {
    let [red, green] = [0, 1].map(|channel| {
        let [low, high] = [false, true].map(|high| {
            let code = bytes(channel, high);
            draw_with(host, memory, SCREEN, (texture, sampler), &code);
            screen(host, memory)
        });
        assert_eq!(low.len(), (SIZE * SIZE) as usize, "a whole frame");
        let words = low.iter().zip(&high);
        let word = words.map(|(low, high)| u32::from_le_bytes([low[0], low[1], low[2], high[0]]));
        word.collect::<Vec<u32>>()
    });
    red.into_iter()
        .zip(green)
        .map(|(red, green)| [red, green])
        .collect()
}

/// Every texel of the target, by its own texel.
pub fn texels(host: &Host, memory: &Memory) -> Vec<[u32; 2]> {
    read(host, memory, texture(SIZE, SIZE), POINT)
}

/// Every texel must be what `expected` says for its x and y. A NaN may be any NaN.
pub fn check(found: &[[u32; 2]], what: &str, expected: impl Fn(u32, u32) -> [u32; 2]) {
    let same = |found: u32, wanted: u32| match f32::from_bits(wanted).is_nan() {
        true => f32::from_bits(found).is_nan(),
        false => found == wanted,
    };
    let places = (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| (x, y)));
    let wrong: Vec<_> = found
        .iter()
        .zip(places)
        .filter(|([red, green], (x, y))| {
            let [wanted_red, wanted_green] = expected(*x, *y);
            !same(*red, wanted_red) || !same(*green, wanted_green)
        })
        .map(|(found, (x, y))| (x, y, *found, expected(x, y)))
        .collect();
    let first = wrong.first();
    assert!(
        wrong.is_empty(),
        "{what}: {} wrong, first {first:x?}",
        wrong.len()
    );
}
