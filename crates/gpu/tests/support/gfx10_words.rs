//! Synthetic gfx10 command words and programs. No title's data is here. The device tests and
//! the renderer's own tests both use this. `llvm-mc -mcpu=gfx1013` assembled the programs.
#![allow(dead_code)]

/// The toolkit's prologue, then three corners of a rectangle over the whole target: (1, -1),
/// (-1, -1) and (user word 0, 1), with user word 1 as z. **The corner is vertex 1, and the
/// program would put vertex 3 on it as well**, so drawing vertices 0 to 3 as a strip gives
/// the wrong shape. Attribute 0 is (1, 0), (0, 0) and (0, 1), so at the fourth corner it must be
/// (1, 1), and vertex 3 would give (0, 0). The instance is exported as the layer.
pub const RECTANGLE: [u32; 37] = [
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
    0x7e00_02f3, // v_mov_b32 v0, -1.0
    0x7e02_02f2, // v_mov_b32 v1, 1.0
    0x7e04_0280, // v_mov_b32 v2, 0
    0x7e0c_0208, // v_mov_b32 v6, s8
    0x7e0e_0209, // v_mov_b32 v7, s9
    0x7d84_0a80, // v_cmp_eq_u32 vcc, 0, v5
    0x0206_0300, // v_cndmask_b32 v3, v0, v1, vcc
    0x0214_0302, // v_cndmask_b32 v10, v2, v1, vcc
    0x7d84_0a82, // v_cmp_eq_u32 vcc, 2, v5
    0x0208_0300, // v_cndmask_b32 v4, v0, v1, vcc
    0x0216_0302, // v_cndmask_b32 v11, v2, v1, vcc
    0x0206_0d03, // v_cndmask_b32 v3, v3, v6, vcc
    0xf800_00cf, // exp pos0 v3, v4, v7, v1
    0x0107_0403,
    0xf800_08d4, // exp pos1 off, off, v8, off done
    0x0008_0000,
    0xf800_020f, // exp param0 v10, v11, v2, v1
    0x0102_0b0a,
    0xbf81_0000, // s_endpgm
    0xbf9f_0000, // s_code_end
    0xbf9f_0000,
];

/// Exports user words 0 to 3 as 16-bit floats.
pub const SOLID: [u32; 9] = [
    0x7e00_0200,
    0x7e02_0201,
    0x7e04_0202,
    0x7e06_0203,
    0x5e00_0300,
    0x5e02_0702,
    0xf800_1c0f,
    0x0000_0100,
    0xbf81_0000,
];

/// Exports attribute 0's x and y, then 0 and 1, as 32-bit floats. The same start as `SAMPLED`.
pub const ATTRIBUTE: [u32; 10] = [
    0xbefc_0300, // s_mov_b32 m0, s0
    0xc808_0000,
    0xc809_0001,
    0xc80c_0100,
    0xc80d_0101,
    0x7e08_0280,
    0x7e0a_02f2,
    0xf800_180f, // exp mrt0 v2, v3, v4, v5 done vm
    0x0504_0302,
    0xbf81_0000,
];

/// Turns lanes off before its export, so a pixel could be left out.
pub const KILLING: [u32; 4] = [0x7da8_0081, 0xf800_1c0f, 0x0000_0100, 0xbf81_0000];

/// A program as memory holds it: its code, the debug block and the footer.
pub fn program(code: &[u32], checksum: u32) -> Vec<u8> {
    let mut bytes: Vec<u8> = code.iter().flat_map(|word| word.to_le_bytes()).collect();
    let length = bytes.len() as u32;
    bytes.resize(bytes.len().next_multiple_of(16), 0);
    bytes.extend(*b"sl00 a debug block, which isn't code ");
    bytes.resize(bytes.len().next_multiple_of(16), 0);
    let mut footer = [0; 48];
    footer[..8].copy_from_slice(b"barefoot");
    footer[8..12].copy_from_slice(&checksum.to_le_bytes());
    footer[20..24].copy_from_slice(&length.to_le_bytes());
    bytes.extend(footer);
    bytes
}

pub fn packet(opcode: u32, body: &[u32]) -> Vec<u32> {
    let header = 3 << 30 | (body.len() as u32 - 1) << 16 | opcode << 8;
    [&[header], body].concat()
}

pub fn context(register: u32, values: &[u32]) -> Vec<u32> {
    packet(0x69, &[&[register], values].concat())
}

pub fn shader(register: u32, values: &[u32]) -> Vec<u32> {
    packet(0x76, &[&[register], values].concat())
}

pub fn config(register: u32, value: u32) -> Vec<u32> {
    packet(0x79, &[register, value])
}

/// `DRAW_INDEX_AUTO`.
pub fn draw(count: u32) -> Vec<u32> {
    packet(0x2d, &[count, 2])
}

/// Binds the vertex program, with its user words.
pub fn vertex(address: u64, checksum: u32, user: &[u32]) -> Vec<u32> {
    let count = user.len() as u32;
    [
        shader(0xc8, &[(address >> 8) as u32, (address >> 40) as u32]),
        shader(0x80, &[checksum]),
        shader(0x8a, &[0x622c_0042, 3 << 16 | count << 1]),
        if user.is_empty() {
            Vec::new()
        } else {
            shader(0x8c, user)
        },
    ]
    .concat()
}

/// Binds the pixel program, with its user words. It exports colour in `format`.
pub fn pixel(address: u64, checksum: u32, format: u32, user: &[u32]) -> Vec<u32> {
    let count = user.len() as u32;
    [
        shader(8, &[(address >> 8) as u32, (address >> 40) as u32]),
        shader(6, &[checksum]),
        shader(0xa, &[0x022c_0000, count << 1]),
        if user.is_empty() {
            Vec::new()
        } else {
            shader(0xc, user)
        },
        context(0x1b3, &[2, 2]),
        context(0x1b6, &[1]),
        context(0x1b8, &[0x0100_0000]),
        context(0x1c4, &[0, format]),
        context(0x203, &[0x10]),
    ]
    .concat()
}

/// A rectangle list over a `width` x `height` target. y points up, and clip-space depth is 0
/// to w.
pub fn rectangles(width: u32, height: u32) -> Vec<u32> {
    let (w, h) = (width as f32 / 2.0, height as f32 / 2.0);
    let viewport = [w, w, -h, h, 1.0, 0.0].map(f32::to_bits);
    [
        config(0x242, 7),
        context(0x29b, &[3]),
        context(0x2d5, &[0x0200_2000]),
        context(0x1c3, &[0x44]),
        context(0x207, &[0x0124_0000]),
        context(0x10f, &viewport),
        context(0x94, &[0x8000_0000, height << 16 | width]),
        context(0xb4, &[0, 1f32.to_bits()]),
        context(0x204, &[1 << 19]),
    ]
    .concat()
}

/// Colour target 0: 8-bit unorm, all four channels written.
pub fn color(address: u64, (width, height): (u32, u32), swizzle: u32, order: u32) -> Vec<u32> {
    [
        context(0x318, &[(address >> 8) as u32]),
        context(0x390, &[(address >> 40) as u32]),
        context(0x31c, &[0x8028 | order << 11]),
        context(0x3b0, &[(width - 1) << 14 | (height - 1)]),
        context(0x3b8, &[0x4dc0_0000 | swizzle << 14]),
        context(0x8e, &[0xf, 0xf]),
    ]
    .concat()
}

/// No colour is written.
pub fn no_color() -> Vec<u32> {
    [context(0x8e, &[0, 0]), context(0x203, &[0])].concat()
}

/// The depth and stencil surface, with HTILE when its address isn't 0.
pub fn depth(address: u64, stencil: u64, (width, height): (u32, u32), htile: u64) -> Vec<u32> {
    let bases = [address, stencil, address, stencil].map(|base| (base >> 8) as u32);
    let info = 0x8000_0183 | if htile == 0 { 0 } else { 1 << 29 };
    [
        context(0x10, &[&[info, 0x2000_0181], &bases[..]].concat()),
        context(0x5, &[(htile >> 8) as u32]),
        context(0x7, &[(height - 1) << 16 | (width - 1)]),
    ]
    .concat()
}

/// Clears depth and stencil where the next draws cover.
pub fn clears(depth: f32, stencil: u32) -> Vec<u32> {
    [context(0, &[3]), context(0xa, &[stencil, depth.to_bits()])].concat()
}
