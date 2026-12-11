//! A synthetic guest that fills a 1024 x 1024 target with one texture, with programs written
//! here (no title file): a full-screen triangle whose coordinates run 0 to 1 from the top
//! left, and a pixel program that samples at a given layer (or depth) and level. The program
//! encodings are the shader crate's tests' (`llvm-mc -mcpu=bonaire` output).

#![allow(dead_code, clippy::expect_used)]

#[path = "scene/memory.rs"]
mod memory;

use gpu::model::tiling::{Surface, SurfaceLayout};
use os::{CommandBuffer, GraphicsHost};

pub use memory::{BASE, Memory};

pub const SIZE: u32 = 1024;
pub const SCREEN: u64 = 0x200_0000;
pub const OTHER: u64 = 0x300_0000;
/// Where textures start; programs and packets are below.
pub const TEXTURES: u64 = BASE + 0x1_0000;

pub const VERTEX: [u32; 17] = [
    0x3602_0081, // v_and_b32 v1, 1, v0
    0x2c04_0081, // v_lshrrev_b32 v2, 1, v0
    0x7e02_0d01, // v_cvt_f32_u32 v1, v1
    0x7e04_0d02, // v_cvt_f32_u32 v2, v2
    0x1002_02f4, // v_mul_f32 v1, 2.0, v1
    0x1004_04f4, // v_mul_f32 v2, 2.0, v2
    0xd282_0003, // v_mad_f32 v3, v1, 2.0, -1.0
    0x03cd_e901,
    0xd282_0004, // v_mad_f32 v4, v2, 2.0, -1.0
    0x03cd_e902,
    0x7e0a_0280, // v_mov_b32 v5, 0
    0x7e0c_02f2, // v_mov_b32 v6, 1.0
    0xf800_08cf, // exp pos0 v3, v4, v5, v6 done
    0x0605_0403,
    0xf800_020f, // exp param0 v1, v2, v5, v6
    0x0605_0201,
    0xbf81_0000, // s_endpgm
];

/// Samples `v[2:5]`: the coordinates, then `rest` (a layer or depth first, where the texture
/// has one, then the level).
pub fn pixel(rest: [f32; 2], layered: bool) -> Vec<u32> {
    let [first, second] = rest.map(f32::to_bits);
    vec![
        0xbefc_030c, // s_mov_b32 m0, s12
        0xc808_0000, // v_interp_p1_f32 v2, v0, attr0.x
        0xc809_0001, // v_interp_p2_f32 v2, v1, attr0.x
        0xc80c_0100, // v_interp_p1_f32 v3, v0, attr0.y
        0xc80d_0101, // v_interp_p2_f32 v3, v1, attr0.y
        0x7e08_02ff, // v_mov_b32 v4, literal
        first,
        0x7e0a_02ff, // v_mov_b32 v5, literal
        second,
        // image_sample_l v[0:3], v[2:5], s[0:7], s[8:11] dmask:0xf (da)
        0xf090_0f00 | u32::from(layered) << 14,
        0x0040_0002,
        0xf800_180f, // exp mrt0 v0, v1, v2, v3 done vm
        0x0302_0100,
        0xbf81_0000, // s_endpgm
    ]
}

/// Samples at the coordinates; the level is the hardware's own choice.
pub fn own_level() -> Vec<u32> {
    let mut words = pixel([0.0; 2], false);
    words[9] = 0xf080_0f00; // image_sample v[0:3], v[2:3], s[0:7], s[8:11] dmask:0xf
    words
}

/// A program as a title's file holds one: the prologue says where the binary-info record is.
pub fn program(code: &[u32]) -> Vec<u32> {
    let literal = code.len() as u32 / 2 + 2;
    let mut words = [&[0xbeeb_03ff, literal], code].concat();
    words.resize((literal as usize + 1) * 2, 0);
    let length = (code.len() as u32 + 2) * 4;
    let signature = [*b"OrbS", [b'h', b'd', b'r', 7]].map(u32::from_le_bytes);
    words.extend(signature);
    words.extend([length << 8 | 1 << 2, 0, code[0] ^ length, 0, 0x1234_5678]);
    words
}

pub fn operation(opcode: u32, body: &[u32]) -> Vec<u32> {
    let header = 3 << 30 | (body.len() as u32 - 1) << 16 | opcode << 8;
    [&[header], body].concat()
}

pub fn set(register: u32, values: &[u32]) -> Vec<u32> {
    let (opcode, base) = match register {
        0xa000..0xc000 => (0x69, 0xa000),
        0xc000.. => (0x79, 0xc000),
        _ => (0x76, 0x2c00),
    };
    operation(opcode, &[&[register - base], values].concat())
}

/// Draws the texture over the BGRA target at `target`: `rest` follows its coordinates.
pub fn draw(host: &gpu::Host, memory: &Memory, target: u64, texture: [u32; 8], rest: [f32; 2]) {
    let layered = matches!(texture[3] >> 28, 11 | 13);
    // Clamped, point filters, every level allowed.
    let sampler = [0x92, 0xfff << 12, 1 << 26, 0];
    draw_with(
        host,
        memory,
        target,
        (texture, sampler),
        &pixel(rest, layered),
    );
}

/// Draws the texture over the target through a sampler and a pixel program.
pub fn draw_with(
    host: &gpu::Host,
    memory: &Memory,
    target: u64,
    (texture, sampler): ([u32; 8], [u32; 4]),
    pixel: &[u32],
) {
    let resources = [&texture[..], &sampler].concat();
    draw_programs(host, memory, target, (&VERTEX, &[]), (pixel, &resources));
}

/// Draws three vertices over the target with two programs, each with its user data.
pub fn draw_programs(
    host: &gpu::Host,
    memory: &Memory,
    target: u64,
    vertex: (&[u32], &[u32]),
    pixel: (&[u32], &[u32]),
) {
    let mut words = state(memory, target, vertex, pixel);
    // Three vertices, counted by the draw itself.
    words.extend(operation(0x2d, &[3, 2]));
    let none = CommandBuffer {
        address: 0,
        bytes: 0,
    };
    let commands = place(memory, BASE + 0x2000, &words);
    host.submit(&[(commands, none)], memory).expect("submit");
}

/// Writes a command buffer's words at `address`.
pub fn place(memory: &Memory, address: u64, words: &[u32]) -> CommandBuffer {
    memory.words(address, words);
    let bytes = words.len() as u32 * 4;
    CommandBuffer { address, bytes }
}

/// The packets before a draw over the target with two programs, each with its user data.
pub fn state(
    memory: &Memory,
    target: u64,
    (vertex_code, vertex_user): (&[u32], &[u32]),
    (pixel_code, pixel_user): (&[u32], &[u32]),
) -> Vec<u32> {
    let (vertex, fragment) = (BASE, BASE + 0x1000);
    memory.words(vertex, &program(vertex_code));
    memory.words(fragment, &program(pixel_code));
    let bind = |base: u32, address: u64, user: &[u32]| {
        let head = [(address >> 8) as u32, 0, 0, (user.len() as u32) << 1];
        set(base, &[&head, user].concat())
    };
    let half = (SIZE as f32 / 2.0).to_bits();
    let tiles = SIZE * SIZE / 64 - 1;
    let color = 10 << 2 | 1 << 11;
    [
        set(
            0xa318,
            &[(target >> 8) as u32, SIZE / 8 - 1, tiles, 0, color, 10],
        ),
        set(0xa08e, &[0xf]),
        set(0xa202, &[0xcc_0010]),
        set(0xa10f, &[half, half, half, half, 1f32.to_bits(), 0]),
        set(0xa206, &[0x3f]),
        set(0xa204, &[1 << 19]),
        set(0xa205, &[0]),
        set(0xa200, &[0]),
        set(0xa1e0, &[0]),
        // Pixel input 0 is parameter 0; the program gets perspective-centre barycentrics.
        set(0xa191, &[0]),
        set(0xa1b3, &[2]),
        set(0xc242, &[4]),
        bind(0x2c48, vertex, vertex_user),
        bind(0x2c08, fragment, pixel_user),
    ]
    .concat()
}

/// The screen's red, green and blue, row after row.
pub fn screen(host: &gpu::Host, memory: &Memory) -> Vec<[u8; 3]> {
    let surface = os::Surface {
        address: SCREEN,
        width: SIZE,
        height: SIZE,
        pitch: SIZE,
        pixel_format: 0x8000_0000,
        tiled: true,
    };
    host.present(Some(&surface), memory).expect("present");
    let (_, _, bgra) = host.last_frame().expect("a frame");
    let texels = bgra.as_chunks::<4>().0.iter();
    texels.map(|texel| [texel[2], texel[1], texel[0]]).collect()
}

/// Writes every stored level of the surface at `address`, its elements given by level, x, y
/// and slice.
pub fn tile(
    memory: &Memory,
    address: u64,
    surface: &Surface,
    element: &dyn Fn(usize, u32, u32, u32) -> Vec<u8>,
) -> SurfaceLayout {
    let layout = surface.layout().expect("layout");
    let mut bytes = vec![0xee; layout.bytes as usize];
    for (index, level) in layout.levels.iter().enumerate() {
        for slice in 0..level.slices {
            for y in 0..level.rows {
                for x in 0..level.columns {
                    let place = surface.element_offset(level, [x, y, slice], 0);
                    let start = (level.offset + place) as usize;
                    let texel = element(index, x, y, slice);
                    bytes[start..start + texel.len()].copy_from_slice(&texel);
                }
            }
        }
    }
    memory.put(address, &bytes);
    layout
}
