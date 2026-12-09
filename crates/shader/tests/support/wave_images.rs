//! Image reads in the wave model (docs/waves/M7.md §14), as gfx7 compute programs, bytes as
//! `llvm-mc -arch=amdgcn -mcpu=bonaire` encodes them. Each of the 64 lanes reads texel
//! (`lane & 7`, `lane >> 3`) of an 8 x 8 RGBA8 unorm texture and stores the four channels at
//! byte `16 * lane`. User SGPRs: the output V# in 0-3, the T# in 4-11, the S# in 12-15.
//! Shared by `shader`'s `wave_model_images.rs` and `gpu`'s device test.

/// `COMPUTE_PGM_RSRC2`: sixteen user SGPRs.
pub const IMAGE_RESOURCES: u32 = 16 << 1;
pub const SIDE: u32 = 8;
/// Texels per row in memory, and the T#'s tile mode (linear aligned).
pub const PITCH: u32 = 64;
const LINEAR_ALIGNED: u32 = 8;

const COORDINATES: [u32; 2] = [
    0x3602_0087, // v_and_b32 v1, 7, v0
    0x2c04_0083, // v_lshrrev_b32 v2, 3, v0
];
pub const STORE: [u32; 4] = [
    0x3406_0084, // v_lshlrev_b32 v3, 4, v0
    0xe078_1000, // buffer_store_dwordx4 v[4:7], v3, s[0:3], 0 offen
    0x8000_0403,
    0xbf81_0000, // s_endpgm
];

/// `image_load v[4:7], v[1:2], s[4:11] dmask:0xf unorm`.
pub const LOAD: [u32; 2] = [0xf000_1f00, 0x0001_0401];
/// `image_load_mip v[4:7], v[1:3], s[4:11] dmask:0xf unorm`, level 0 in v3.
pub const LOAD_MIP: [u32; 3] = [
    0x7e06_0280, // v_mov_b32 v3, 0
    0xf004_1f00,
    0x0001_0401,
];
/// `image_sample_lz v[4:7], v[1:2], s[4:11], s[12:15] dmask:0xf`, at the texel's centre.
pub const SAMPLE_LZ: [u32; 2] = [0xf09c_0f00, 0x0061_0401];
/// `image_sample_lz_o v[4:7], v[1:3], s[4:11], s[12:15] dmask:0xf`: the packed offset in
/// v1, the coordinates in v2 and v3 (the failed Second Son program's form).
pub const SAMPLE_LZ_O: [u32; 2] = [0xf0dc_0f00, 0x0061_0401];
/// `image_gather4_lz v[4:7], v[1:2], s[4:11], s[12:15] dmask:0x1`, at the texel's far corner.
pub const GATHER4_LZ: [u32; 2] = [0xf11c_0100, 0x0061_0401];
/// `image_sample` (an implicit level, which a compute program has no rule for).
pub const SAMPLE: [u32; 2] = [0xf080_0f00, 0x0061_0401];

/// Lane `l` stores (l / 255, 1, -, 1) at its texel: `image_store v[4:6], v[1:2], s[4:11]
/// dmask:0xb unorm`, so blue (not in the mask) is 0.
pub const STORE_TEXEL: [u32; 10] = [
    0x3602_0087, // v_and_b32 v1, 7, v0
    0x2c04_0083, // v_lshrrev_b32 v2, 3, v0
    0x7e08_0d00, // v_cvt_f32_u32 v4, v0
    0x1008_08ff, // v_mul_f32 v4, 1/255, v4
    0x3b80_8081,
    0x7e0a_02f2, // v_mov_b32 v5, 1.0
    0x7e0c_02f2, // v_mov_b32 v6, 1.0
    0xf020_1b00,
    0x0001_0401,
    0xbf81_0000, // s_endpgm
];

/// The bytes lane `l`'s store leaves at its texel.
pub fn stored_texel(lane: u32) -> [u8; 4] {
    [lane as u8, 0xff, 0, 0xff]
}

/// Normalized coordinates: `(v + add) / 8` for v1 and v2; `add` is 0.5 (`0xf0`) or 1.0
/// (`0xf2`).
fn normalized(add: u32) -> Vec<u32> {
    vec![
        0x7e02_0d01,       // v_cvt_f32_u32 v1, v1
        0x7e04_0d02,       // v_cvt_f32_u32 v2, v2
        0x0602_0200 | add, // v_add_f32 v1, add, v1
        0x0604_0400 | add, // v_add_f32 v2, add, v2
        0x1002_02ff,       // v_mul_f32 v1, 0.125, v1
        0x3e00_0000,
        0x1004_04ff, // v_mul_f32 v2, 0.125, v2
        0x3e00_0000,
    ]
}

/// The whole program around one read.
pub fn image_program(read: &[u32]) -> Vec<u32> {
    let mut words = COORDINATES.to_vec();
    match read.first().map(|it| it >> 18 & 0x7f) {
        Some(0x27) => words.extend(normalized(0xf0)),
        Some(0x47) => words.extend(normalized(0xf2)),
        _ => {}
    }
    words.extend_from_slice(read);
    words.extend(STORE);
    words
}

/// The T# of the 8 x 8 RGBA8 unorm 2D texture at `base`.
pub fn texture(base: u64) -> [u32; 8] {
    let address = base >> 8;
    let (format, number) = (10, 0);
    [
        address as u32,
        (address >> 32) as u32 & 0x3f | format << 20 | number << 26,
        (SIDE - 1) | (SIDE - 1) << 14,
        4 | 5 << 3 | 6 << 6 | 7 << 9 | LINEAR_ALIGNED << 20 | 9 << 28,
        (PITCH - 1) << 13,
        0,
        0,
        0,
    ]
}

/// The S#: clamped to the edge, point filtered, level 0 only.
pub fn sampler() -> [u32; 4] {
    [2 | 2 << 3 | 2 << 6, 0, 0, 0]
}

/// Texel (x, y)'s bytes.
pub fn texel(x: u32, y: u32) -> [u8; 4] {
    [(x * 32) as u8, (y * 32) as u8, (x + 8 * y) as u8, 0xff]
}

/// The 64 lanes' results of `read`, four floats each.
pub fn expected(read: &[u32]) -> Vec<[f32; 4]> {
    let unorm = |byte: u8| f32::from(byte) / 255.0;
    let red = |x: u32, y: u32| unorm(texel(x.min(SIDE - 1), y.min(SIDE - 1))[0]);
    let gather = read.first().is_some_and(|it| it >> 18 & 0x7f == 0x47);
    (0..64)
        .map(|lane| {
            let (x, y) = (lane & 7, lane >> 3);
            match gather {
                // Vulkan's and GCN's order: (x, y+1), (x+1, y+1), (x+1, y), (x, y).
                true => [red(x, y + 1), red(x + 1, y + 1), red(x + 1, y), red(x, y)],
                false => texel(x, y).map(unorm),
            }
        })
        .collect()
}
