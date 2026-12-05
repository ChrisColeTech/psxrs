//! A vertex program with the toolkit's prologue that draws one triangle with perspective, for
//! the interpolation tests (`gfx10_draw`, `gfx10_half_interpolation`).

/// The toolkit's prologue, then one triangle that covers the target, with corners (-1, 1),
/// (-1, -3) and (3, 1) and w = 1 + the vertex index. Parameter 0's x is the index, and its y
/// is 1 at vertex 1 and 0 at the others.
pub const PERSPECTIVE: [u32; 36] = [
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
    0x3600_0a81, // v_and_b32 v0, 1, v5
    0x3602_0a82, // v_and_b32 v1, 2, v5
    0x7e00_0b00, // v_cvt_f32_i32 v0, v0
    0x7e02_0b01, // v_cvt_f32_i32 v1, v1
    0x7e04_0b05, // v_cvt_f32_i32 v2, v5
    0xd541_0003, // v_mad_f32 v3, v1, 2.0, -1.0
    0x03cd_e901,
    0xd541_0004, // v_mad_f32 v4, v0, -4.0, 1.0
    0x03c9_ef00,
    0x060c_04f2, // v_add_f32 v6, 1.0, v2
    0x1006_0d03, // v_mul_f32 v3, v3, v6
    0x1008_0d04, // v_mul_f32 v4, v4, v6
    0x7e0e_0280, // v_mov_b32 v7, 0
    0xf800_08cf, // exp pos0, v3, v4, v7, v6 done
    0x0607_0403,
    0xf800_020f, // exp param0, v2, v0, v7, v6
    0x0607_0002,
    0xbf81_0000, // s_endpgm
    0xbf9f_0000, // s_code_end
    0xbf9f_0000,
];

/// Where `exp param0` starts, and its two words.
pub const PARAMETER_EXPORT: usize = 31;
pub const EXPORT_WORDS: usize = 2;

/// How near a pixel center is to each corner on the screen (the second at (-1, -3), the
/// third at (3, 1)), then each over its w (1, 2, 3): the weights of a value at the corners,
/// with perspective, and without.
pub fn weights([x, y]: [f32; 2]) -> ([f32; 3], [f32; 3]) {
    let (second, third) = ((1.0 - y) / 4.0, (x + 1.0) / 4.0);
    let screen = [1.0 - second - third, second, third];
    let over_w = [screen[0], screen[1] / 2.0, screen[2] / 3.0];
    let sum: f32 = over_w.iter().sum();
    (over_w.map(|weight| weight / sum), screen)
}
