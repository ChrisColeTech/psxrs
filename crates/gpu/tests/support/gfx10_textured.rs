//! Synthetic programs and descriptors for an indexed, textured PS5 draw. `llvm-mc
//! -mcpu=gfx1013` assembled the programs. It is used with `gfx10_words` and `gfx10_title`.
#![allow(dead_code)]

use crate::title::Title;
use crate::words;

/// The toolkit's prologue, then a fetch of its own: user words 0 and 1 point to two V#s. A
/// position comes from the first and attribute 0 from the second, both by vertex index.
pub const FETCH: [u32; 34] = [
    0xbfa0_0001,
    0x93eb_ff03,
    0x0008_0008,
    0x8700_ff03,
    0x0000_00ff,
    0x8f6a_8c6b,
    0x887c_6a00,
    0xbf80_0000,
    0xbf90_0009,
    0x81ea_6bc0,
    0x90fe_6ac1,
    0xf800_0941,
    0x0000_0000,
    0x81ea_00c0,
    0xbf8c_ff0f,
    0x90fe_6ac1,
    0xf408_0104, // s_load_dwordx4 s[4:7], s[8:9], null
    0xfa00_0000,
    0xf408_0304, // s_load_dwordx4 s[12:15], s[8:9], 0x10
    0xfa00_0010,
    0xbf8c_c07f,
    0xe00c_2000, // buffer_load_format_xyzw v[0:3], v5, s[4:7], 0 idxen
    0x8001_0005,
    0xe004_2000, // buffer_load_format_xy v[10:11], v5, s[12:15], 0 idxen
    0x8003_0a05,
    0xbf8c_3f70,
    0xf800_08cf, // exp pos0 v0, v1, v2, v3 done
    0x0302_0100,
    0xf800_020f, // exp param0 v10, v11, v10, v11
    0x0b0a_0b0a,
    0xbf81_0000,
    0xbf9f_0000, // s_code_end
    0xbf9f_0000,
    0xbf9f_0000,
];

/// Samples the texture at attribute 0 and exports it as 16-bit floats. User words 0 to 7 are
/// its T# and 8 to 11 its S#.
pub const SAMPLED: [u32; 13] = [
    0xbefc_030c, // s_mov_b32 m0, s12
    0xc808_0000,
    0xc809_0001,
    0xc80c_0100,
    0xc80d_0101,
    0xf080_0f08, // image_sample v[0:3], v[2:3], s[0:7], s[8:11] dmask:0xf dim:2D
    0x0040_0002,
    0xbf8c_3f70,
    0x5e00_0300,
    0x5e02_0702,
    0xf800_1c0f,
    0x0000_0100,
    0xbf81_0000,
];

const FETCH_AT: u64 = 0x6000;
const SAMPLED_AT: u64 = 0x6400;
const TABLE: u64 = 0x6800;
const INDICES: u64 = 0x6902;
const ATTRIBUTES: u64 = 0x6a01;
/// How far each vertex is from the next, in both buffers. Neither is a multiple of 4, and the
/// attributes also start at an odd address.
const POSITION_STRIDE: u32 = 18;
const ATTRIBUTE_STRIDE: u32 = 7;
/// The quad's first vertex. What is before it covers nothing.
const FIRST: u32 = 5;
/// What the hardware adds to each index.
pub const OFFSET: u32 = 2;

/// The T# of an 8-bit RGBA texture of this size, one level, with these channel selects (three
/// bits each, red first) and swizzle mode.
pub fn texture(address: u64, (width, height): (u32, u32), selects: u32, swizzle: u32) -> [u32; 8] {
    let (width, height) = (width - 1, height - 1);
    let second = (address >> 40) as u32 | 56 << 20 | (width & 3) << 30;
    let third = selects | swizzle << 20 | 9 << 28;
    // Neither reference reads these bits of word 5.
    let unread = 7 << 20;
    let size = width >> 2 | height << 14;
    [(address >> 8) as u32, second, size, third, 0, unread, 0, 0]
}

/// The T# of a linear 8-bit texture of one channel, with the title's selects: that channel,
/// zero, zero and one.
pub fn plane(address: u64, size: (u32, u32)) -> [u32; 8] {
    let mut words = texture(address, size, 4 | 1 << 9, 0);
    words[1] -= 55 << 20;
    words
}

/// The title's S#: clamp to edge, linear filters.
pub const LINEAR: [u32; 4] = [0x92, 0x00ff_f000, 0x0950_0000, 0];

fn buffer(address: u64, stride: u32, format: u32) -> [u32; 4] {
    let high = (address >> 32) as u32 | stride << 16;
    // Many more records than there are, as in the title. Range check 0 stops at the last.
    [address as u32, high, 0x4_0000, 0xfac | format << 12]
}

/// The quad's corners as shares of the target: top left, top right, bottom left, bottom right.
pub const CORNERS: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];

/// Puts the quad's positions (x, y, z, w) in memory, and answers where. **The last one ends
/// exactly where the memory does,** so reading even one byte past it is an error.
pub fn positions(title: &Title, corners: [[f32; 4]; 4]) -> u64 {
    let count = FIRST + corners.len() as u32;
    let bytes = u64::from((count - 1) * POSITION_STRIDE + 16);
    let positions = title.memory_end() - bytes;
    for (vertex, position) in (FIRST..).zip(corners) {
        let place = positions + u64::from(vertex * POSITION_STRIDE);
        title.put(place, &bytes_of(&position.map(f32::to_bits)));
    }
    positions
}

/// Puts the programs, the vertices and the indices in memory. The quad covers the whole
/// target, with (0, 0) at its top left.
pub fn prepare(title: &Title) {
    title.put(FETCH_AT, &words::program(&FETCH, 5));
    title.put(SAMPLED_AT, &words::program(&SAMPLED, 6));
    let corners = CORNERS.map(|[x, y]| [2.0 * x - 1.0, 1.0 - 2.0 * y, 0.5, 1.0]);
    let positions = positions(title, corners);
    for (vertex, [x, y]) in (FIRST..).zip(CORNERS) {
        let unit = |value: f32| (value as u16).wrapping_mul(u16::MAX).to_le_bytes();
        let place = ATTRIBUTES + u64::from(vertex * ATTRIBUTE_STRIDE);
        title.put(place, &[unit(x), unit(y)].concat());
    }
    // 32_32_32_32_FLOAT and 16_16_UNORM.
    let position = buffer(positions, POSITION_STRIDE, 77);
    let attribute = buffer(ATTRIBUTES, ATTRIBUTE_STRIDE, 23);
    title.put(TABLE, &bytes_of(&[position, attribute].concat()));
    let first = (FIRST - OFFSET) as u16;
    let quad = [0, 1, 2, 2, 1, 3].map(|index: u16| (first + index).to_le_bytes());
    title.put(INDICES, quad.as_flattened());
}

fn bytes_of(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// The draw's state: both programs, this T#, the indices, and a hardware index offset.
pub fn state(texture: [u32; 8]) -> Vec<u32> {
    let user = [&texture[..], &LINEAR].concat();
    state_with(words::pixel(SAMPLED_AT, 6, 4, &user))
}

/// As `state`, with the words that bind another pixel program.
pub fn state_with(pixel: Vec<u32>) -> Vec<u32> {
    [
        words::vertex(FETCH_AT, 5, &[TABLE as u32, 0]),
        pixel,
        words::context(0x191, &[0]),
        // No layer export, one position export, and triangles.
        words::context(0x207, &[0]),
        words::context(0x1c3, &[4]),
        words::context(0x29b, &[2]),
        words::config(0x242, 4),
        words::config(0x24a, OFFSET),
        // 16 bits, with the bit the title sets.
        words::packet(0x7a, &[0x2000_0243, 0x400]),
        words::packet(0x26, &[INDICES as u32, 0]),
    ]
    .concat()
}

/// `DRAW_INDEX_OFFSET_2` of all six.
pub fn indexed() -> Vec<u32> {
    words::packet(0x35, &[6, 0, 6, 0])
}
